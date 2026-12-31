//! A few small files read out of a SquashFS image (version 4), as an
//! AppImage carries one after its program: its desktop entry and its
//! icon, without running it nor mounting anything. Reads the folders on
//! the way and the files asked for, nothing else.
//!
//! The image is untrusted: every size it says is bounded before anything
//! is allocated for it, every offset checked by reading, links are
//! followed inside the image and a few times at most. Images squeezed with
//! gzip or zstd are read (what `appimagetool` makes); one squeezed
//! otherwise (xz, lzo, lz4) is told so, and its application is known by
//! its file's name alone.

use std::collections::HashMap;
use std::io::{self, Read, Seek, SeekFrom};
use std::rc::Rc;

use skwir_core::CancelToken;

/// The most a metadata block holds.
const METADATA: usize = 8192;
/// The largest data block the format allows.
const LARGEST_BLOCK: u32 = 1024 * 1024;
/// The largest folder listing read.
const LISTING: usize = 1024 * 1024;
/// How many links are followed on the way to a file.
const HOPS: usize = 8;
/// The most names on the way to a file, its links' included.
const PARTS: usize = 64;
/// What is unpacked of one image at most, whatever is asked of it: its
/// entry, its icons and the folders to them are a fraction of this, and an
/// image made to be read for ever ends here.
const BUDGET: usize = 64 * 1024 * 1024;
/// No fragment, as an inode says it.
const NO_FRAGMENT: u32 = u32::MAX;

fn bad(what: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

/// An image inside `source`, from `at`.
pub struct Image<R> {
    source: R,
    at: u64,
    block_size: u32,
    compression: u16,
    root: u64,
    inodes: u64,
    folders: u64,
    fragments: u64,
    /// What may still be unpacked.
    left: usize,
    /// The folders listed, by where: each is read once.
    listed: HashMap<(u32, u16, u32), Names>,
    cancel: CancelToken,
}

/// The names a folder holds, each with its inode's reference.
type Names = Rc<Vec<(String, u64)>>;

/// What an inode is, as far as it is read here.
enum Node {
    Folder {
        block: u32,
        offset: u16,
        size: u32,
    },
    File {
        start: u64,
        size: u64,
        fragment: u32,
        offset: u32,
        blocks: Vec<u32>,
    },
    Link(String),
    Other,
}

/// Where metadata is read on from: blocks one after another, each
/// unpacked as it is reached.
struct Metadata<'a, R> {
    image: &'a mut Image<R>,
    next: u64,
    block: Vec<u8>,
    at: usize,
}

impl<R: Read + Seek> Metadata<'_, R> {
    fn take<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut out = [0u8; N];
        self.fill(&mut out)?;
        Ok(out)
    }

    fn fill(&mut self, mut out: &mut [u8]) -> io::Result<()> {
        while !out.is_empty() {
            if self.at >= self.block.len() {
                let (block, next) = self.image.metadata_block(self.next)?;
                if block.is_empty() {
                    return Err(bad("an empty block"));
                }
                (self.block, self.next, self.at) = (block, next, 0);
            }
            let n = out.len().min(self.block.len() - self.at);
            let (now, rest) = out.split_at_mut(n);
            now.copy_from_slice(&self.block[self.at..self.at + n]);
            self.at += n;
            out = rest;
        }
        Ok(())
    }

    fn u16(&mut self) -> io::Result<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> io::Result<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn u64(&mut self) -> io::Result<u64> {
        self.take().map(u64::from_le_bytes)
    }
    fn skip(&mut self, n: usize) -> io::Result<()> {
        let mut left = vec![0u8; n];
        self.fill(&mut left)
    }
}

impl<R: Read + Seek> Image<R> {
    /// The image `source` holds from `at`.
    ///
    /// # Errors
    /// When there is none, or `Unsupported` for one squeezed in a way that
    /// is not read.
    pub fn open(mut source: R, at: u64, cancel: &CancelToken) -> io::Result<Self> {
        source.seek(SeekFrom::Start(at))?;
        let mut head = [0u8; 96];
        source.read_exact(&mut head)?;
        let u16_at = |i: usize| u16::from_le_bytes([head[i], head[i + 1]]);
        let u32_at =
            |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
        let u64_at = |i: usize| u64::from(u32_at(i)) | u64::from(u32_at(i + 4)) << 32;
        if &head[..4] != b"hsqs" || u16_at(28) != 4 {
            return Err(bad("no image"));
        }
        let (block_size, compression) = (u32_at(12), u16_at(20));
        if block_size == 0 || block_size > LARGEST_BLOCK {
            return Err(bad("the image's block size"));
        }
        if !matches!(compression, 1 | 6) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "squeezed in a way that is not read",
            ));
        }
        Ok(Image {
            source,
            at,
            block_size,
            compression,
            root: u64_at(32),
            inodes: u64_at(64),
            folders: u64_at(72),
            fragments: u64_at(80),
            left: BUDGET,
            listed: HashMap::new(),
            cancel: cancel.clone(),
        })
    }

    /// Take `size` bytes to unpack from what is left of the image's.
    fn spend(&mut self, size: usize) -> io::Result<()> {
        if self.cancel.is_cancelled() {
            return Err(io::Error::other(skwir_core::op::Cancelled));
        }
        self.left = self
            .left
            .checked_sub(size)
            .ok_or_else(|| bad("more to read than such an image has"))?;
        Ok(())
    }

    /// `size` bytes at `from` in the image.
    fn bytes(&mut self, from: u64, size: usize) -> io::Result<Vec<u8>> {
        let at = self.at.checked_add(from).ok_or_else(|| bad("an offset"))?;
        self.source.seek(SeekFrom::Start(at))?;
        let mut out = vec![0u8; size];
        self.source.read_exact(&mut out)?;
        Ok(out)
    }

    /// `packed` unpacked, `most` bytes at most.
    fn unpack(&self, packed: &[u8], most: usize) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        let limit = most as u64 + 1;
        if self.compression == 1 {
            flate2::read::ZlibDecoder::new(packed)
                .take(limit)
                .read_to_end(&mut out)?;
        } else {
            ruzstd::decoding::StreamingDecoder::new(packed)
                .map_err(io::Error::other)?
                .take(limit)
                .read_to_end(&mut out)?;
        }
        if out.len() > most {
            return Err(bad("a block larger than it may be"));
        }
        Ok(out)
    }

    /// The metadata block at `from`, and where the next begins.
    fn metadata_block(&mut self, from: u64) -> io::Result<(Vec<u8>, u64)> {
        self.spend(METADATA)?;
        let head = self.bytes(from, 2)?;
        let head = u16::from_le_bytes([head[0], head[1]]);
        let size = usize::from(head & 0x7fff);
        if size > METADATA {
            return Err(bad("a metadata block's size"));
        }
        let stored = self.bytes(from + 2, size)?;
        let next = from + 2 + size as u64;
        if head & 0x8000 == 0 {
            Ok((self.unpack(&stored, METADATA)?, next))
        } else {
            Ok((stored, next))
        }
    }

    /// Metadata of the table at `table`, from `offset` in its block at
    /// `block`.
    fn metadata(&mut self, table: u64, block: u64, offset: u16) -> io::Result<Metadata<'_, R>> {
        let from = table.checked_add(block).ok_or_else(|| bad("an offset"))?;
        let (bytes, next) = self.metadata_block(from)?;
        Ok(Metadata {
            image: self,
            next,
            block: bytes,
            at: usize::from(offset),
        })
    }

    /// What the inode `reference` names is.
    fn node(&mut self, reference: u64) -> io::Result<Node> {
        let (table, block_size) = (self.inodes, u64::from(self.block_size));
        #[expect(clippy::cast_possible_truncation, reason = "its low 16 bits")]
        let offset = reference as u16;
        let mut meta = self.metadata(table, reference >> 16, offset)?;
        let kind = meta.u16()?;
        meta.skip(14)?;
        let file = |meta: &mut Metadata<'_, R>, start, size: u64, fragment, offset| {
            let whole = size / block_size;
            let rest = u64::from(fragment == NO_FRAGMENT && !size.is_multiple_of(block_size));
            // The files read here are small: a list longer than they have
            // is not read, and `read` refuses the size.
            let count = usize::try_from(whole + rest)
                .unwrap_or(usize::MAX)
                .min(4096);
            let mut blocks = Vec::with_capacity(count);
            for _ in 0..count {
                blocks.push(meta.u32()?);
            }
            Ok(Node::File {
                start,
                size,
                fragment,
                offset,
                blocks,
            })
        };
        match kind {
            1 => {
                let block = meta.u32()?;
                meta.skip(4)?;
                let size = u32::from(meta.u16()?);
                let offset = meta.u16()?;
                Ok(Node::Folder {
                    block,
                    offset,
                    size,
                })
            }
            8 => {
                meta.skip(4)?;
                let size = meta.u32()?;
                let block = meta.u32()?;
                meta.skip(6)?;
                let offset = meta.u16()?;
                Ok(Node::Folder {
                    block,
                    offset,
                    size,
                })
            }
            2 => {
                let start = u64::from(meta.u32()?);
                let (fragment, offset) = (meta.u32()?, meta.u32()?);
                let size = u64::from(meta.u32()?);
                file(&mut meta, start, size, fragment, offset)
            }
            9 => {
                let (start, size) = (meta.u64()?, meta.u64()?);
                meta.skip(12)?;
                let (fragment, offset) = (meta.u32()?, meta.u32()?);
                meta.skip(4)?;
                file(&mut meta, start, size, fragment, offset)
            }
            3 | 10 => {
                meta.skip(4)?;
                let size = usize::try_from(meta.u32()?).unwrap_or(usize::MAX);
                if size > 4096 {
                    return Err(bad("a link's length"));
                }
                let mut to = vec![0u8; size];
                meta.fill(&mut to)?;
                String::from_utf8(to)
                    .map(Node::Link)
                    .map_err(|_| bad("a link's name"))
            }
            _ => Ok(Node::Other),
        }
    }

    /// The names a folder holds, each with its inode's reference.
    fn listing(&mut self, block: u32, offset: u16, size: u32) -> io::Result<Names> {
        if let Some(names) = self.listed.get(&(block, offset, size)) {
            return Ok(Rc::clone(names));
        }
        // Three bytes more than it holds, for the `.` and `..` it has not.
        let mut left = usize::try_from(size)
            .unwrap_or(usize::MAX)
            .saturating_sub(3);
        if left > LISTING {
            return Err(bad("a folder's size"));
        }
        let mut out = Vec::new();
        if left == 0 {
            return Ok(Rc::new(out));
        }
        let table = self.folders;
        let mut meta = self.metadata(table, u64::from(block), offset)?;
        while left >= 12 {
            let (count, start) = (meta.u32()?, u64::from(meta.u32()?));
            meta.skip(4)?;
            left -= 12;
            if count > 255 {
                return Err(bad("a folder's entries"));
            }
            for _ in 0..=count {
                let at = u64::from(meta.u16()?);
                meta.skip(4)?;
                let length = usize::from(meta.u16()?) + 1;
                if length > 256 || length + 8 > left {
                    return Err(bad("a name's length"));
                }
                let mut name = vec![0u8; length];
                meta.fill(&mut name)?;
                left -= length + 8;
                out.push((
                    String::from_utf8_lossy(&name).into_owned(),
                    start << 16 | at,
                ));
            }
        }
        let out = Rc::new(out);
        self.listed.insert((block, offset, size), Rc::clone(&out));
        Ok(out)
    }

    /// The names in the folder at `path` (`""`, the image's top), none
    /// where there is none.
    ///
    /// # Errors
    /// When the image does not read.
    pub fn names(&mut self, path: &str) -> io::Result<Vec<String>> {
        let mut at = self.root;
        let mut wanted = parts(path).into_iter();
        loop {
            let Node::Folder {
                block,
                offset,
                size,
            } = self.node(at)?
            else {
                return Ok(Vec::new());
            };
            let names = self.listing(block, offset, size)?;
            let Some(name) = wanted.next() else {
                return Ok(names.iter().map(|(name, _)| name.clone()).collect());
            };
            match names.iter().find(|(there, _)| *there == name) {
                Some(&(_, reference)) => at = reference,
                None => return Ok(Vec::new()),
            }
        }
    }

    /// The bytes of the file at `path` from the image's top, links
    /// followed inside it, `most` at most; `None` where there is none.
    ///
    /// # Errors
    /// When the image does not read, or the file is larger.
    pub fn read(&mut self, path: &str, most: usize) -> io::Result<Option<Vec<u8>>> {
        let mut wanted = parts(path);
        for _ in 0..HOPS {
            if wanted.len() > PARTS {
                return Err(bad("a path longer than such a path is"));
            }
            let mut at = self.root;
            let mut done: Vec<String> = Vec::new();
            let mut link = None;
            while let Some(name) = wanted.get(done.len()).cloned() {
                let Node::Folder {
                    block,
                    offset,
                    size,
                } = self.node(at)?
                else {
                    return Ok(None);
                };
                let names = self.listing(block, offset, size)?;
                let Some(&(_, reference)) = names.iter().find(|(there, _)| *there == name) else {
                    return Ok(None);
                };
                if let Node::Link(to) = self.node(reference)? {
                    link = Some(to);
                    break;
                }
                at = reference;
                done.push(name);
            }
            let Some(to) = link else {
                return match self.node(at)? {
                    Node::File {
                        start,
                        size,
                        fragment,
                        offset,
                        blocks,
                    } => self
                        .file(start, size, fragment, offset, &blocks, most)
                        .map(Some),
                    _ => Ok(None),
                };
            };
            // From the link's folder, or the image's top.
            let rest = wanted.split_off(done.len() + 1);
            wanted = if to.starts_with('/') {
                Vec::new()
            } else {
                done
            };
            for part in to.split('/') {
                match part {
                    "" | "." => {}
                    // Never above the image's top.
                    ".." => drop(wanted.pop()),
                    name => wanted.push(name.to_owned()),
                }
            }
            wanted.extend(rest);
        }
        Ok(None)
    }

    /// A file's bytes: its blocks one after another, then its end, in a
    /// fragment shared with others.
    fn file(
        &mut self,
        start: u64,
        size: u64,
        fragment: u32,
        offset: u32,
        blocks: &[u32],
        most: usize,
    ) -> io::Result<Vec<u8>> {
        let size = usize::try_from(size)
            .ok()
            .filter(|size| *size <= most)
            .ok_or_else(|| bad("a file larger than such a file is"))?;
        let mut out = Vec::with_capacity(size);
        let mut from = start;
        for &block in blocks {
            let stored = block & 0x00ff_ffff;
            if stored == 0 {
                // Zeros, kept as none.
                let zeros = (self.block_size as usize).min(size.saturating_sub(out.len()));
                out.resize(out.len() + zeros, 0);
            } else {
                out.extend(self.data(from, block)?);
                from += u64::from(stored);
            }
            if out.len() > size {
                return Err(bad("more than its size says"));
            }
        }
        if fragment != NO_FRAGMENT && out.len() < size {
            // 512 entries of 16 bytes a block, whose places are a table.
            let index = u64::from(fragment);
            let place = self
                .fragments
                .checked_add(index / 512 * 8)
                .ok_or_else(|| bad("an offset"))?;
            let place = self.bytes(place, 8)?;
            let place = u64::from_le_bytes(place.try_into().map_err(|_| bad("a fragment"))?);
            let within = u16::try_from(index % 512 * 16).map_err(|_| bad("a fragment"))?;
            let mut meta = self.metadata(place, 0, within)?;
            let (at, stored) = (meta.u64()?, meta.u32()?);
            let shared = self.data(at, stored)?;
            let begin = offset as usize;
            let end = begin + (size - out.len());
            out.extend(shared.get(begin..end).ok_or_else(|| bad("a fragment"))?);
        }
        if out.len() != size {
            return Err(bad("less than its size says"));
        }
        Ok(out)
    }

    /// The data block at `from`, `block` its stored size and whether it is
    /// stored as it is.
    fn data(&mut self, from: u64, block: u32) -> io::Result<Vec<u8>> {
        self.spend(self.block_size as usize)?;
        let size = (block & 0x00ff_ffff) as usize;
        if size > LARGEST_BLOCK as usize {
            return Err(bad("a block's size"));
        }
        let stored = self.bytes(from, size)?;
        if block & 0x0100_0000 == 0 {
            self.unpack(&stored, self.block_size as usize)
        } else {
            Ok(stored)
        }
    }
}

/// A path's names, from the image's top.
fn parts(path: &str) -> Vec<String> {
    path.split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every byte unpacked is taken from the image's own bound, a folder
    /// read once counted once, and a cancel ends it.
    #[test]
    fn an_image_is_unpacked_no_further_than_its_bound() {
        let bytes = crate::fixtures::appimage("Garden", "1.0");
        let open = |cancel: &CancelToken| {
            let source = io::Cursor::new(bytes.clone());
            Image::open(source, crate::fixtures::elf().len() as u64, cancel).unwrap()
        };
        let mut image = open(&CancelToken::new());
        assert!(image.names("").unwrap().contains(&"garden.png".to_owned()));
        let first = BUDGET - image.left;
        assert!(first > 0);
        image.left = METADATA;
        image.read("garden.png", 1 << 20).unwrap_err();
        let long = "a/".repeat(PARTS + 1);
        open(&CancelToken::new()).read(&long, 10).unwrap_err();
        let cancel = CancelToken::new();
        let mut image = open(&cancel);
        cancel.cancel();
        image.names("").unwrap_err();
    }
}
