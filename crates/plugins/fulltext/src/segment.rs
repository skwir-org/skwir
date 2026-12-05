//! The index's files (ADR-090, `docs/invariants/indexes.md`, "Formats"):
//! segments, each written once, and the list of them, written whole each
//! time it changes.
//!
//! A segment (`<number>.seg`, layout 2) is a header, its document table,
//! its summary, its directory and its posting lists:
//!
//! - the lists, each the documents holding a trigram in ascending order as
//!   delta varints, one after the other in their trigrams' order, cut in
//!   blocks of [`LIST_BLOCK`] bytes (a list may span several);
//! - the directory, each trigram (`u32`, ascending) with where its list
//!   starts (`u32`), in blocks of [`DIR_BLOCK`] trigrams;
//! - the summary: each directory block's first trigram, where its first
//!   list starts and its hash, then each list block's hash (BLAKE3);
//! - the header: the layout's version, every array's width, the blocks'
//!   sizes, the sections' lengths, the hashes of the table and of the
//!   summary, and a check of itself.
//!
//! A segment of another layout, cut short or damaged is never read as
//! one. Its table is read when the index opens; its summary when a search
//! or a merge first needs it, and kept while the index is open. A search
//! reads from the file, by offset, only the directory blocks and the list
//! blocks holding the trigrams it asks, and checks each against its hash;
//! the index keeps the lists its searches read, [`RECENT_BYTES`] at most,
//! the least lately asked let go of first. A block not as written makes
//! the segment damaged ([`Why::Damaged`]: a search then names every file
//! of it, and the index is built again). A merge reads its segments'
//! blocks one after the other, a block of each at a time, its file opened
//! for each read and closed after it (a merge of many segments holds one
//! file open at most), and keeps none. Nothing is memory-mapped (no mmap
//! dependency, and no unsafe).
//!
//! The list (`index`) names the segments, each with its length and its
//! table's hash, and keeps their tombstones (documents removed or
//! replaced since, by number) and what was renamed (a document's path
//! since), so a segment's file is never written again; a merge folds both
//! into a new segment. Its last 32 bytes hash what comes before.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(crate) const SEGMENT_MAGIC: &[u8; 8] = b"skwirtri";
pub(crate) const LIST_MAGIC: &[u8; 8] = b"skwirtrl";
/// The layout's version: a file of another is not read. Layout 2
/// (2026-12-05) keeps the posting lists and the directory in hashed
/// blocks, read by offset; layout 1 hashed the lists as one.
pub(crate) const LAYOUT: u32 = 2;
/// The width in bytes of each fixed-width array or field: a trigram, a
/// posting list's offset, a document's number (in tombstones), a file's
/// size, its modification time, its text's length, a segment's number.
pub(crate) const WIDTHS: [u8; 8] = [4, 4, 4, 8, 8, 8, 8, 0];
/// The bytes of a block of posting lists: what a search reads at least of
/// a list, checked whole.
pub(crate) const LIST_BLOCK: u32 = 64 << 10;
/// The trigrams of a block of the directory, eight bytes each (4 KiB):
/// what a search reads to find one trigram's list.
pub(crate) const DIR_BLOCK: u32 = 512;
/// The most bytes a block may hold, as a header says: what one read holds
/// at most.
const BLOCK_MAX: u32 = 16 << 20;
/// The list's name in the index's folder.
pub(crate) const LIST: &str = "index";
/// A segment file's extension.
pub(crate) const SEGMENT_EXT: &str = "seg";
/// What a file written beside its place is named first.
pub(crate) const STAGED: &str = ".tmp-";
/// A header's bytes: magic, layout, widths, documents, trigrams, the
/// blocks' sizes, the table's, the summary's, the directory's, the lists'
/// and the text's lengths, two hashes and the header's own check.
pub(crate) const HEADER: usize = 8 + 4 + 8 + 4 * 4 + 8 * 5 + 32 * 2 + 8;
/// A directory block's line in the summary: its first trigram, where its
/// first list starts, its hash.
const SUMMARY_LINE: u64 = 4 + 4 + 32;
/// The most the list may be read as.
const LIST_MAX: u64 = 1 << 30;

/// Why an index opened empty, or must be built again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Of another layout or widths: an older or newer Skwir's.
    Other,
    /// Cut short, damaged, or naming a segment that is not there as named.
    Damaged,
    /// It could not be read (permissions, the disk).
    Unreadable(io::ErrorKind),
}

impl Why {
    fn of(error: &io::Error) -> Why {
        match error.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData => {
                Why::Damaged
            }
            kind => Why::Unreadable(kind),
        }
    }
}

/// A file's version as the index read it: its size and modification time
/// (nanoseconds since the epoch), as `fields::Identity` holds them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Version {
    pub size: u64,
    pub modified: u64,
}

/// One document of a segment's table.
#[derive(Clone, Debug)]
pub(crate) struct DocEntry {
    /// Its path under the root, as `OsStr::as_encoded_bytes` gives it.
    pub path: Arc<[u8]>,
    /// Its file's kept identity (`FileId::kept_as`).
    pub identity: Arc<[u8]>,
    pub version: Version,
    /// The bytes of its text.
    pub text: u64,
    /// Where each part after the first begins, as delta varints.
    pub parts: Box<[u8]>,
}

/// The sizes of the blocks a segment is written in: [`LIST_BLOCK`] and
/// [`DIR_BLOCK`], but in a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Blocks {
    /// The bytes of a block of posting lists.
    pub list: u32,
    /// The trigrams of a block of the directory.
    pub dir: u32,
}

impl Default for Blocks {
    fn default() -> Blocks {
        Blocks {
            list: LIST_BLOCK,
            dir: DIR_BLOCK,
        }
    }
}

impl Blocks {
    /// Blocks of these sizes, each at least one and at most what a header
    /// may say.
    pub fn of(list: u32, dir: u32) -> Blocks {
        Blocks {
            list: list.clamp(1, BLOCK_MAX),
            dir: dir.clamp(1, BLOCK_MAX / 8),
        }
    }
}

/// A segment's trigrams and their posting lists, as a segment is built
/// before it is written.
#[derive(Debug, Default)]
pub(crate) struct Postings {
    keys: Vec<u32>,
    offs: Vec<u32>,
    post: Vec<u8>,
}

/// The documents of an encoded posting list, ascending; a list cut short
/// ends where it can be read.
pub(crate) fn list_docs(mut bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
    let mut last = 0u32;
    std::iter::from_fn(move || {
        let (v, n) = varint(bytes)?;
        bytes = &bytes[n..];
        last = last.saturating_add(v as u32);
        Some(last)
    })
}

/// Builds posting lists from (trigram, document) pairs given in any order.
pub(crate) fn postings(mut pairs: Vec<u64>) -> io::Result<Postings> {
    pairs.sort_unstable();
    let mut p = Postings::default();
    let (mut key, mut last) = (u32::MAX, 0u32);
    for pair in pairs {
        let (t, d) = ((pair >> 32) as u32, pair as u32);
        if t == key {
            put_varint(&mut p.post, u64::from(d - last));
        } else {
            p.keys.push(t);
            p.offs.push(p.post.len() as u32);
            put_varint(&mut p.post, u64::from(d));
            key = t;
        }
        last = d;
    }
    if u32::try_from(p.post.len()).is_err() {
        return Err(io::Error::other("posting lists past 4 GiB"));
    }
    p.offs.push(p.post.len() as u32);
    Ok(p)
}

/// Builds posting lists trigram by trigram, in ascending order, each
/// list's documents ascending: what a merge writes.
#[derive(Default)]
pub(crate) struct ListWriter {
    p: Postings,
    last: Option<u32>,
}

impl ListWriter {
    pub fn start(&mut self, tri: u32) {
        self.p.keys.push(tri);
        self.p.offs.push(self.p.post.len() as u32);
        self.last = None;
    }

    pub fn push(&mut self, doc: u32) {
        let delta = self.last.map_or(doc, |l| doc - l);
        put_varint(&mut self.p.post, u64::from(delta));
        self.last = Some(doc);
    }

    /// Takes back a trigram started that no document holds.
    pub fn end(&mut self) {
        if self.last.is_none() {
            self.p.keys.pop();
            self.p.offs.pop();
        }
    }

    pub fn finish(mut self) -> io::Result<Postings> {
        if u32::try_from(self.p.post.len()).is_err() {
            return Err(io::Error::other("posting lists past 4 GiB"));
        }
        self.p.offs.push(self.p.post.len() as u32);
        Ok(self.p)
    }
}

pub(crate) fn varint(b: &[u8]) -> Option<(u64, usize)> {
    let mut v = 0u64;
    for (i, &x) in b.iter().enumerate().take(10) {
        v |= u64::from(x & 0x7f) << (7 * i);
        if x & 0x80 == 0 {
            return Some((v, i + 1));
        }
    }
    None
}

pub(crate) fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// Where each part of `text` after the first begins, as delta varints.
pub(crate) fn parts_of(text: &[u8]) -> Box<[u8]> {
    let mut out = Vec::new();
    parts_into(text, 0, &mut 0, &mut out);
    out.into_boxed_slice()
}

/// [`parts_of`] of `text`, `from` bytes into a text whose last part began at
/// `last`: what it appends to `out`, `last` moved on. A text read in pieces
/// is said as joined.
pub(crate) fn parts_into(text: &[u8], from: u64, last: &mut u64, out: &mut Vec<u8>) {
    for at in memchr::memchr_iter(crate::plan::PART, text) {
        let start = from + at as u64 + 1;
        put_varint(out, start - *last);
        *last = start;
    }
}

/// Bytes read in order, every read checked: `None` past the end.
struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.bytes.len() {
            return None;
        }
        let (head, rest) = self.bytes.split_at(n);
        self.bytes = rest;
        Some(head)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_le_bytes)
    }

    fn varint(&mut self) -> Option<u64> {
        let (v, n) = varint(self.bytes)?;
        self.bytes = &self.bytes[n..];
        Some(v)
    }

    fn sized(&mut self) -> Option<&'a [u8]> {
        let n = usize::try_from(self.varint()?).ok()?;
        self.take(n)
    }
}

fn put_sized(out: &mut Vec<u8>, bytes: &[u8]) {
    put_varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

fn hash(bytes: &[u8]) -> [u8; 32] {
    *blake3::hash(bytes).as_bytes()
}

/// What a segment's file holds, as the index keeps it: its table read,
/// its summary read when first needed, its blocks read when asked.
#[derive(Debug)]
pub(crate) struct Segment {
    pub number: u64,
    pub file: PathBuf,
    pub file_bytes: u64,
    pub docs: Vec<DocEntry>,
    /// The bytes of its documents' text.
    pub text: u64,
    pub table_hash: [u8; 32],
    keys: u32,
    blocks: Blocks,
    summary_at: u64,
    summary_len: u64,
    summary_hash: [u8; 32],
    dir_at: u64,
    lists_at: u64,
    lists_len: u64,
    summary: OnceLock<Summary>,
}

/// What finds a segment's blocks, and checks them: read when first
/// needed.
#[derive(Debug)]
struct Summary {
    /// Each directory block's first trigram, and where its first list
    /// starts.
    firsts: Vec<(u32, u32)>,
    dir_hashes: Vec<[u8; 32]>,
    list_hashes: Vec<[u8; 32]>,
}

/// What a segment's file holds, counted: for a measurement.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shape {
    pub docs: u64,
    /// Its distinct trigrams.
    pub trigrams: u64,
    /// The bytes of its documents' text.
    pub text: u64,
    /// The bytes of its document table.
    pub table: u64,
    /// The bytes that find a trigram's list: the trigrams and their lists'
    /// offsets.
    pub directory: u64,
    /// The bytes a search reads of it before any of its directory or its
    /// lists: its blocks' first trigrams and hashes.
    pub summary: u64,
    /// The bytes of the posting lists themselves.
    pub lists: u64,
}

/// Read `len` bytes of `file` at `at`.
fn read_at(file: &mut File, at: u64, len: u64) -> Result<Vec<u8>, Why> {
    let mut buf = vec![0; usize::try_from(len).map_err(|_| Why::Damaged)?];
    file.seek(SeekFrom::Start(at))
        .and_then(|_| file.read_exact(&mut buf))
        .map_err(|e| Why::of(&e))?;
    Ok(buf)
}

impl Segment {
    pub fn shape(&self) -> Shape {
        Shape {
            docs: self.docs.len() as u64,
            trigrams: u64::from(self.keys),
            text: self.text,
            table: self.summary_at - HEADER as u64,
            directory: self.lists_at - self.dir_at,
            summary: self.summary_len,
            lists: self.lists_len,
        }
    }

    fn dir_blocks(&self) -> usize {
        (self.keys as usize).div_ceil(self.blocks.dir as usize)
    }

    fn list_blocks(&self) -> usize {
        usize::try_from(self.lists_len.div_ceil(u64::from(self.blocks.list))).unwrap_or(usize::MAX)
    }

    /// Its summary, read and checked the first time: an error when it
    /// cannot be read (not kept: a later call reads again) or is not as
    /// written ([`Why::Damaged`]).
    fn summary(&self, file: &mut File) -> Result<&Summary, Why> {
        if let Some(summary) = self.summary.get() {
            return Ok(summary);
        }
        let bytes = read_at(file, self.summary_at, self.summary_len)?;
        if hash(&bytes) != self.summary_hash {
            return Err(Why::Damaged);
        }
        let summary = decode_summary(
            &bytes,
            self.dir_blocks(),
            self.list_blocks(),
            self.lists_len,
        )
        .ok_or(Why::Damaged)?;
        Ok(self.summary.get_or_init(|| summary))
    }

    fn open_file(&self) -> Result<File, Why> {
        skwir_core::fs::file::open_regular(&self.file).map_err(|e| Why::of(&e))
    }

    /// Its file, opened for a merge: gone (its root forgotten, its folder
    /// taken, while the merge read without the index's lock) is the system
    /// refusing, not damage: the merge is let go of, the index kept.
    fn open_merged(&self) -> Result<File, Why> {
        skwir_core::fs::file::open_regular(&self.file).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => Why::Unreadable(io::ErrorKind::NotFound),
            _ => Why::of(&e),
        })
    }

    /// Its posting lists, looked up trigram by trigram: what a search
    /// reads, the lists it reads kept in `recent`.
    pub fn lists<'a>(&'a self, recent: &'a Recent) -> Result<Lists<'a>, Why> {
        let mut file = None;
        let summary = match self.summary.get() {
            Some(summary) => summary,
            None => self.summary(file.insert(self.open_file()?))?,
        };
        Ok(Lists {
            seg: self,
            summary,
            recent,
            file,
            dirs: std::collections::HashMap::new(),
            last: LastBlock::default(),
        })
    }

    /// Its posting lists one after the other, in their trigrams' order,
    /// each block read once and none kept: what a merge reads. Its file is
    /// opened for each read and closed after it, so that a merge of
    /// however many segments holds one file open at most.
    pub fn stream(&self) -> Result<Stream<'_>, Why> {
        let summary = match self.summary.get() {
            Some(summary) => summary,
            None => self.summary(&mut self.open_merged()?)?,
        };
        Ok(Stream {
            seg: self,
            summary,
            dir: Vec::new(),
            next_dir: 0,
            at: 0,
            last: LastBlock::default(),
        })
    }

    /// Where the lists of directory block `j` end: where the next block's
    /// begin, or the lists' end.
    fn dir_end(&self, summary: &Summary, j: usize) -> u64 {
        summary
            .firsts
            .get(j + 1)
            .map_or(self.lists_len, |f| u64::from(f.1))
    }

    /// Directory block `j`, read and checked: its trigrams and where their
    /// lists start, eight bytes each ([`entry`]). What a lookup relies on
    /// is checked again (trigrams ascending, from the summary's first to
    /// below the next block's, starts ascending within the block's
    /// lists), so that nothing read can make a search panic.
    fn read_dir(&self, summary: &Summary, file: &mut File, j: usize) -> Result<Vec<u8>, Why> {
        let per = self.blocks.dir as usize;
        let first = j * per;
        let n = per.min((self.keys as usize).saturating_sub(first));
        let bytes = read_at(file, self.dir_at + first as u64 * 8, n as u64 * 8)?;
        if summary.dir_hashes.get(j) != Some(&hash(&bytes)) {
            return Err(Why::Damaged);
        }
        let n = bytes.len() / 8;
        let next = summary.firsts.get(j + 1).map(|f| f.0);
        let ordered = n > 0
            && Some(&entry(&bytes, 0)) == summary.firsts.get(j)
            && (1..n).all(|i| {
                let (a, b) = (entry(&bytes, i - 1), entry(&bytes, i));
                a.0 < b.0 && a.1 <= b.1
            })
            && {
                let last = entry(&bytes, n - 1);
                u64::from(last.1) <= self.dir_end(summary, j) && next.is_none_or(|k| last.0 < k)
            };
        if ordered {
            Ok(bytes)
        } else {
            Err(Why::Damaged)
        }
    }

    /// List block `i`, read and checked.
    fn read_list_block(&self, summary: &Summary, file: &mut File, i: u64) -> Result<Vec<u8>, Why> {
        let size = u64::from(self.blocks.list);
        let start = i * size;
        let len = size.min(self.lists_len.saturating_sub(start));
        let bytes = read_at(file, self.lists_at + start, len)?;
        let expected = usize::try_from(i)
            .ok()
            .and_then(|i| summary.list_hashes.get(i));
        if expected == Some(&hash(&bytes)) {
            Ok(bytes)
        } else {
            Err(Why::Damaged)
        }
    }
}

/// The `i`th trigram of a directory block, and where its list starts.
fn entry(block: &[u8], i: usize) -> (u32, u32) {
    let e = &block[i * 8..i * 8 + 8];
    (
        u32::from_le_bytes([e[0], e[1], e[2], e[3]]),
        u32::from_le_bytes([e[4], e[5], e[6], e[7]]),
    )
}

/// A segment's summary, whose hash was checked: what a lookup relies on
/// is checked again (directory blocks' first trigrams ascending, where
/// their lists start ascending, from the lists' start to at most their
/// end).
fn decode_summary(bytes: &[u8], dirs: usize, lists: usize, lists_len: u64) -> Option<Summary> {
    let mut r = Reader { bytes };
    let mut firsts = Vec::with_capacity(dirs.min(bytes.len() / 40));
    let mut dir_hashes = Vec::with_capacity(firsts.capacity());
    for _ in 0..dirs {
        firsts.push((r.u32()?, r.u32()?));
        dir_hashes.push(r.array::<32>()?);
    }
    let list_hashes = (0..lists)
        .map(|_| r.array::<32>())
        .collect::<Option<Vec<_>>>()?;
    let ordered = r.bytes.is_empty()
        && firsts.first().is_none_or(|f| f.1 == 0)
        && firsts
            .windows(2)
            .all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1)
        && firsts.last().is_none_or(|f| u64::from(f.1) <= lists_len);
    ordered.then_some(Summary {
        firsts,
        dir_hashes,
        list_hashes,
    })
}

/// The posting lists an index's searches read lately, checked, by
/// segment and trigram (empty where no document of the segment holds
/// it): kept while the index is open, [`RECENT_BYTES`] at most, the least
/// lately asked let go of first. A search typed letter by letter asks the
/// same lists again and reads none of them twice; a merge keeps none.
#[derive(Default)]
pub(crate) struct Recent {
    held: parking_lot::Mutex<RecentLists>,
}

impl std::fmt::Debug for Recent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let held = self.held.lock();
        f.debug_struct("Recent")
            .field("lists", &held.lists.len())
            .field("bytes", &held.bytes)
            .finish()
    }
}

#[derive(Default)]
struct RecentLists {
    /// Each list kept, and when it was last asked.
    lists: std::collections::HashMap<(u64, u32), (Arc<[u8]>, u64)>,
    /// The lists kept by when they were last asked.
    by_use: std::collections::BTreeMap<u64, (u64, u32)>,
    /// What counts the asking.
    now: u64,
    bytes: usize,
}

/// What [`Recent`] holds at most of an index's lists.
pub(crate) const RECENT_BYTES: usize = 16 << 20;
/// What a list kept takes beside its bytes, counted against
/// [`RECENT_BYTES`]: its place in the map (key, value and control byte at
/// the map's load) and in the order of use, and its `Arc`'s counts, some
/// 100 to 150 bytes; an empty list costs as much.
const RECENT_ENTRY: usize = 128;

impl RecentLists {
    fn drop_list(&mut self, key: (u64, u32)) {
        if let Some((list, used)) = self.lists.remove(&key) {
            self.by_use.remove(&used);
            self.bytes -= list.len() + RECENT_ENTRY;
        }
    }
}

impl Recent {
    /// The list of `tri` in `segment` where it is kept, asked now.
    fn get(&self, segment: u64, tri: u32) -> Option<Arc<[u8]>> {
        let mut held = self.held.lock();
        let RecentLists {
            lists, by_use, now, ..
        } = &mut *held;
        let (list, used) = lists.get_mut(&(segment, tri))?;
        by_use.remove(used);
        *now += 1;
        *used = *now;
        by_use.insert(*now, (segment, tri));
        Some(Arc::clone(list))
    }

    fn put(&self, segment: u64, tri: u32, list: Arc<[u8]>) {
        let mut held = self.held.lock();
        held.drop_list((segment, tri));
        held.now += 1;
        let now = held.now;
        held.bytes += list.len() + RECENT_ENTRY;
        held.lists.insert((segment, tri), (list, now));
        held.by_use.insert(now, (segment, tri));
        while held.bytes > RECENT_BYTES {
            let Some((_, first)) = held.by_use.first_key_value().map(|(u, k)| (*u, *k)) else {
                break;
            };
            held.drop_list(first);
        }
    }

    /// Let go of what is kept of `segment`: merged away.
    pub fn forget(&self, segment: u64) {
        let mut held = self.held.lock();
        let gone: Vec<(u64, u32)> = held
            .lists
            .keys()
            .filter(|(s, _)| *s == segment)
            .copied()
            .collect();
        for key in gone {
            held.drop_list(key);
        }
    }

    /// The bytes it holds, its lists' and what each takes beside them.
    pub fn bytes(&self) -> usize {
        self.held.lock().bytes
    }
}

/// The list block last read, by its number: read again only for another.
#[derive(Default)]
struct LastBlock {
    number: Option<u64>,
    bytes: Arc<[u8]>,
}

/// Append to `out` the bytes of the lists at `range`, from the list blocks
/// of `size` bytes holding them: `last` the block last read, `read` reads
/// list block `i` and checks it.
fn gather(
    range: Range<u64>,
    size: u64,
    last: &mut LastBlock,
    out: &mut Vec<u8>,
    mut read: impl FnMut(u64) -> Result<Arc<[u8]>, Why>,
) -> Result<(), Why> {
    let mut at = range.start;
    while at < range.end {
        let i = at / size;
        if last.number != Some(i) {
            last.bytes = read(i)?;
            last.number = Some(i);
        }
        let base = i * size;
        let to = range.end.min(base + last.bytes.len() as u64);
        if to <= at {
            return Err(Why::Damaged);
        }
        out.extend_from_slice(&last.bytes[(at - base) as usize..(to - base) as usize]);
        at = to;
    }
    Ok(())
}

/// A segment's posting lists, looked up trigram by trigram for one
/// search: its file opened only where a list is not kept, the directory
/// blocks it read kept until the search ends.
pub(crate) struct Lists<'a> {
    seg: &'a Segment,
    summary: &'a Summary,
    recent: &'a Recent,
    file: Option<File>,
    dirs: std::collections::HashMap<usize, Vec<u8>>,
    last: LastBlock,
}

impl Lists<'_> {
    /// Where `tri`'s list lies among the lists: `None` where no document
    /// holds it.
    fn range(&mut self, tri: u32) -> Result<Option<Range<u64>>, Why> {
        let (seg, summary) = (self.seg, self.summary);
        let Some(j) = summary
            .firsts
            .partition_point(|f| f.0 <= tri)
            .checked_sub(1)
        else {
            return Ok(None);
        };
        let block = match self.dirs.entry(j) {
            std::collections::hash_map::Entry::Occupied(block) => block.into_mut(),
            std::collections::hash_map::Entry::Vacant(vacant) => {
                let file = match &mut self.file {
                    Some(file) => file,
                    None => self.file.insert(seg.open_file()?),
                };
                vacant.insert(seg.read_dir(summary, file, j)?)
            }
        };
        let n = block.len() / 8;
        let (mut e, mut past) = (0, n);
        while e < past {
            let mid = e + (past - e) / 2;
            if entry(block, mid).0 < tri {
                e = mid + 1;
            } else {
                past = mid;
            }
        }
        if e == n || entry(block, e).0 != tri {
            return Ok(None);
        }
        let end = if e + 1 < n {
            u64::from(entry(block, e + 1).1)
        } else {
            seg.dir_end(summary, j)
        };
        Ok(Some(u64::from(entry(block, e).1)..end))
    }

    /// The list of `tri`, encoded (empty where no document holds it):
    /// kept, or read from its blocks, checked, and kept.
    fn list(&mut self, tri: u32) -> Result<Arc<[u8]>, Why> {
        if let Some(list) = self.recent.get(self.seg.number, tri) {
            return Ok(list);
        }
        let list: Arc<[u8]> = match self.range(tri)? {
            None => Arc::from([]),
            Some(range) => {
                let (seg, summary) = (self.seg, self.summary);
                let file = &mut self.file;
                let mut bytes =
                    Vec::with_capacity(usize::try_from(range.end - range.start).unwrap_or(0));
                gather(
                    range,
                    u64::from(seg.blocks.list),
                    &mut self.last,
                    &mut bytes,
                    |i| {
                        let file = match file {
                            Some(file) => file,
                            None => file.insert(seg.open_file()?),
                        };
                        Ok(seg.read_list_block(summary, file, i)?.into())
                    },
                )?;
                bytes.into()
            }
        };
        self.recent.put(self.seg.number, tri, Arc::clone(&list));
        Ok(list)
    }

    /// What reading `tri`'s list costs, in bytes: none where no document
    /// holds it. Its directory block is read, not the list.
    pub fn cost(&mut self, tri: u32) -> Result<u64, Why> {
        if let Some(list) = self.recent.get(self.seg.number, tri) {
            return Ok(list.len() as u64);
        }
        Ok(self.range(tri)?.map_or(0, |r| r.end - r.start))
    }

    /// The documents holding `tri`, ascending.
    pub fn docs(&mut self, tri: u32) -> Result<Vec<u32>, Why> {
        Ok(list_docs(&self.list(tri)?).collect())
    }
}

/// A segment's posting lists one after the other, in their trigrams'
/// order: a directory block and a list block held at a time, and no file.
pub(crate) struct Stream<'a> {
    seg: &'a Segment,
    summary: &'a Summary,
    /// The directory block read.
    dir: Vec<u8>,
    /// The number of the next directory block to read.
    next_dir: usize,
    /// The next trigram of `dir`.
    at: usize,
    last: LastBlock,
}

impl Stream<'_> {
    /// The next trigram, its list's bytes put in `list`: `None` past the
    /// last.
    pub fn next(&mut self, list: &mut Vec<u8>) -> Result<Option<u32>, Why> {
        while self.at >= self.dir.len() / 8 {
            if self.next_dir >= self.summary.firsts.len() {
                return Ok(None);
            }
            self.dir =
                self.seg
                    .read_dir(self.summary, &mut self.seg.open_merged()?, self.next_dir)?;
            self.next_dir += 1;
            self.at = 0;
        }
        let (key, start) = entry(&self.dir, self.at);
        let end = if (self.at + 1) * 8 < self.dir.len() {
            u64::from(entry(&self.dir, self.at + 1).1)
        } else {
            self.seg.dir_end(self.summary, self.next_dir - 1)
        };
        self.at += 1;
        list.clear();
        let (seg, summary) = (self.seg, self.summary);
        let size = u64::from(seg.blocks.list);
        gather(u64::from(start)..end, size, &mut self.last, list, |i| {
            Ok(seg
                .read_list_block(summary, &mut seg.open_merged()?, i)?
                .into())
        })?;
        Ok(Some(key))
    }
}

/// The path of segment `number` in `dir`.
pub(crate) fn segment_path(dir: &Path, number: u64) -> PathBuf {
    dir.join(format!("{number:016x}.{SEGMENT_EXT}"))
}

/// The number of the segment file named `name`, if it is one.
pub(crate) fn segment_number(name: &std::ffi::OsStr) -> Option<u64> {
    let name = name.to_str()?;
    let hex = name.strip_suffix(SEGMENT_EXT)?.strip_suffix('.')?;
    (hex.len() == 16)
        .then(|| u64::from_str_radix(hex, 16).ok())
        .flatten()
}

fn encode_table(docs: &[DocEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    for d in docs {
        put_sized(&mut out, &d.path);
        put_sized(&mut out, &d.identity);
        out.extend_from_slice(&d.version.size.to_le_bytes());
        out.extend_from_slice(&d.version.modified.to_le_bytes());
        out.extend_from_slice(&d.text.to_le_bytes());
        put_sized(&mut out, &d.parts);
    }
    out
}

fn decode_table(bytes: &[u8], docs: usize) -> Option<Vec<DocEntry>> {
    let mut r = Reader { bytes };
    let mut out = Vec::with_capacity(docs.min(bytes.len() / 8));
    for _ in 0..docs {
        out.push(DocEntry {
            path: r.sized()?.into(),
            identity: r.sized()?.into(),
            version: Version {
                size: r.u64()?,
                modified: r.u64()?,
            },
            text: r.u64()?,
            parts: r.sized()?.into(),
        });
    }
    r.bytes.is_empty().then_some(out)
}

/// Whether a write makes the index's folder where it is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Folder {
    /// Made: an index written for the first time, or written anew.
    Make,
    /// Not made again: a merge's, whose folder was there when it began,
    /// and is gone only where its root was forgotten meanwhile.
    Kept,
}

/// Write a file of `dir` whole under `name`: beside it, then in its place.
fn write_beside(dir: &Path, name: &Path, parts: &[&[u8]], folder: Folder) -> io::Result<()> {
    if folder == Folder::Make {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = tempfile::Builder::new().prefix(STAGED).tempfile_in(dir)?;
    for part in parts {
        tmp.write_all(part)?;
    }
    skwir_core::fs::file::take_place(tmp, name)
}

/// Write segment `number` of `docs` and `postings` into `dir`, in blocks
/// of `blocks`' sizes, the folder made as `folder` says.
pub(crate) fn write(
    dir: &Path,
    number: u64,
    docs: Vec<DocEntry>,
    postings: Postings,
    blocks: Blocks,
    folder: Folder,
) -> io::Result<Segment> {
    let table = encode_table(&docs);
    let Postings { keys, offs, post } = postings;
    let per = blocks.dir as usize;
    let mut directory = Vec::with_capacity(keys.len() * 8);
    let mut summary = Vec::with_capacity(
        keys.len().div_ceil(per) * SUMMARY_LINE as usize
            + post.len().div_ceil(blocks.list as usize) * 32,
    );
    for (j, chunk) in keys.chunks(per).enumerate() {
        let at = directory.len();
        for (k, key) in chunk.iter().enumerate() {
            directory.extend_from_slice(&key.to_le_bytes());
            directory.extend_from_slice(&offs[j * per + k].to_le_bytes());
        }
        summary.extend_from_slice(&chunk[0].to_le_bytes());
        summary.extend_from_slice(&offs[j * per].to_le_bytes());
        summary.extend_from_slice(&hash(&directory[at..]));
    }
    for block in post.chunks(blocks.list as usize) {
        summary.extend_from_slice(&hash(block));
    }
    let text: u64 = docs.iter().map(|d| d.text).sum();
    let (table_hash, summary_hash) = (hash(&table), hash(&summary));
    let mut head = Vec::with_capacity(HEADER);
    head.extend_from_slice(SEGMENT_MAGIC);
    head.extend_from_slice(&LAYOUT.to_le_bytes());
    head.extend_from_slice(&WIDTHS);
    head.extend_from_slice(
        &u32::try_from(docs.len())
            .map_err(io::Error::other)?
            .to_le_bytes(),
    );
    head.extend_from_slice(&(keys.len() as u32).to_le_bytes());
    head.extend_from_slice(&blocks.list.to_le_bytes());
    head.extend_from_slice(&blocks.dir.to_le_bytes());
    for len in [table.len(), summary.len(), directory.len(), post.len()] {
        head.extend_from_slice(&(len as u64).to_le_bytes());
    }
    head.extend_from_slice(&text.to_le_bytes());
    head.extend_from_slice(&table_hash);
    head.extend_from_slice(&summary_hash);
    let check = hash(&head);
    head.extend_from_slice(&check[..8]);
    debug_assert_eq!(head.len(), HEADER);
    let file = segment_path(dir, number);
    write_beside(
        dir,
        &file,
        &[&head, &table, &summary, &directory, &post],
        folder,
    )?;
    let summary_at = (HEADER + table.len()) as u64;
    let dir_at = summary_at + summary.len() as u64;
    let lists_at = dir_at + directory.len() as u64;
    Ok(Segment {
        number,
        file,
        file_bytes: lists_at + post.len() as u64,
        docs,
        text,
        table_hash,
        keys: keys.len() as u32,
        blocks,
        summary_at,
        summary_len: summary.len() as u64,
        summary_hash,
        dir_at,
        lists_at,
        lists_len: post.len() as u64,
        // Read again when a search or a merge needs it, as for a segment
        // opened.
        summary: OnceLock::new(),
    })
}

/// Read segment `number` of `dir`'s header and table: it must be
/// `file_bytes` long and its table hash `table_hash`, as the list says.
pub(crate) fn read(
    dir: &Path,
    number: u64,
    file_bytes: u64,
    table_hash: [u8; 32],
) -> Result<Segment, Why> {
    let path = segment_path(dir, number);
    let mut file = skwir_core::fs::file::open_regular(&path).map_err(|e| Why::of(&e))?;
    let len = file.metadata().map_err(|e| Why::of(&e))?.len();
    if len != file_bytes {
        return Err(Why::Damaged);
    }
    let mut head = [0u8; HEADER];
    read_exact(&mut file, &mut head)?;
    let mut r = Reader { bytes: &head };
    if r.array::<8>().as_ref() != Some(SEGMENT_MAGIC) {
        return Err(Why::Damaged);
    }
    if r.u32() != Some(LAYOUT) || r.array::<8>() != Some(WIDTHS) {
        return Err(Why::Other);
    }
    let fields = (|| {
        let counts = (r.u32()?, r.u32()?, r.u32()?, r.u32()?);
        let lengths = (r.u64()?, r.u64()?, r.u64()?, r.u64()?, r.u64()?);
        let hashes = (r.array::<32>()?, r.array::<32>()?, r.array::<8>()?);
        Some((counts, lengths, hashes))
    })();
    let Some((
        (docs, keys, list_block, dir_block),
        (table_len, summary_len, dir_len, lists_len, text),
        (table_hash_read, summary_hash, check),
    )) = fields
    else {
        return Err(Why::Damaged);
    };
    if hash(&head[..HEADER - 8])[..8] != check || table_hash_read != table_hash {
        return Err(Why::Damaged);
    }
    let blocks_said =
        (1..=BLOCK_MAX).contains(&list_block) && (1..=BLOCK_MAX / 8).contains(&dir_block);
    if !blocks_said {
        return Err(Why::Damaged);
    }
    let blocks = Blocks {
        list: list_block,
        dir: dir_block,
    };
    // Every list holds a document at least, a byte; none past 4 GiB, as
    // the directory says where each starts in a `u32`.
    let sized = dir_len == u64::from(keys) * 8
        && summary_len
            == u64::from(keys.div_ceil(dir_block)) * SUMMARY_LINE
                + lists_len.div_ceil(u64::from(list_block)) * 32
        && lists_len >= u64::from(keys)
        && (keys > 0 || lists_len == 0)
        && u32::try_from(lists_len).is_ok();
    let whole = [table_len, summary_len, dir_len, lists_len]
        .into_iter()
        .try_fold(HEADER as u64, u64::checked_add);
    if !sized || whole != Some(len) {
        return Err(Why::Damaged);
    }
    let mut table = vec![0; usize::try_from(table_len).map_err(|_| Why::Damaged)?];
    read_exact(&mut file, &mut table)?;
    if hash(&table) != table_hash {
        return Err(Why::Damaged);
    }
    let docs = decode_table(&table, docs as usize).ok_or(Why::Damaged)?;
    if docs.iter().map(|d| d.text).sum::<u64>() != text {
        return Err(Why::Damaged);
    }
    let summary_at = HEADER as u64 + table_len;
    let dir_at = summary_at + summary_len;
    Ok(Segment {
        number,
        file: path,
        file_bytes,
        docs,
        text,
        table_hash,
        keys,
        blocks,
        summary_at,
        summary_len,
        summary_hash,
        dir_at,
        lists_at: dir_at + dir_len,
        lists_len,
        summary: OnceLock::new(),
    })
}

fn read_exact(file: &mut File, buf: &mut [u8]) -> Result<(), Why> {
    file.read_exact(buf).map_err(|e| Why::of(&e))
}

/// A segment as the list names it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Listed {
    pub number: u64,
    pub file_bytes: u64,
    pub table_hash: [u8; 32],
    /// Its documents removed or replaced since it was written, ascending.
    pub dead: Vec<u32>,
    /// Its documents renamed since, with their paths now.
    pub renamed: Vec<(u32, Arc<[u8]>)>,
}

/// What the list holds: the next segment's number and the segments.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct List {
    pub next: u64,
    pub segments: Vec<Listed>,
}

pub(crate) fn encode_list(list: &List) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(LIST_MAGIC);
    out.extend_from_slice(&LAYOUT.to_le_bytes());
    out.extend_from_slice(&WIDTHS);
    out.extend_from_slice(&list.next.to_le_bytes());
    out.extend_from_slice(&(list.segments.len() as u32).to_le_bytes());
    for s in &list.segments {
        out.extend_from_slice(&s.number.to_le_bytes());
        out.extend_from_slice(&s.file_bytes.to_le_bytes());
        out.extend_from_slice(&s.table_hash);
        out.extend_from_slice(&(s.dead.len() as u32).to_le_bytes());
        for d in &s.dead {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&(s.renamed.len() as u32).to_le_bytes());
        for (d, path) in &s.renamed {
            out.extend_from_slice(&d.to_le_bytes());
            put_sized(&mut out, path);
        }
    }
    let sum = hash(&out);
    out.extend_from_slice(&sum);
    out
}

pub(crate) fn decode_list_file(bytes: &[u8]) -> Result<List, Why> {
    let Some((body, sum)) = bytes.split_last_chunk::<32>() else {
        return Err(Why::Damaged);
    };
    if hash(body) != *sum {
        return Err(Why::Damaged);
    }
    let mut r = Reader { bytes: body };
    if r.array::<8>().as_ref() != Some(LIST_MAGIC) {
        return Err(Why::Damaged);
    }
    if r.u32() != Some(LAYOUT) || r.array::<8>() != Some(WIDTHS) {
        return Err(Why::Other);
    }
    let list = (|| {
        let next = r.u64()?;
        let n = r.u32()?;
        let mut segments = Vec::new();
        for _ in 0..n {
            let number = r.u64()?;
            let file_bytes = r.u64()?;
            let table_hash = r.array::<32>()?;
            let dead: Option<Vec<u32>> = (0..r.u32()?).map(|_| r.u32()).collect();
            let mut renamed = Vec::new();
            for _ in 0..r.u32()? {
                renamed.push((r.u32()?, Arc::from(r.sized()?)));
            }
            segments.push(Listed {
                number,
                file_bytes,
                table_hash,
                dead: dead?,
                renamed,
            });
        }
        r.bytes.is_empty().then_some(List { next, segments })
    })();
    list.ok_or(Why::Damaged)
}

/// Read the list of `dir`, with its stamp ([`list_stamp`]): `Ok(None)`
/// when there is none.
pub(crate) fn read_list(dir: &Path) -> Result<Option<(List, [u8; 32])>, Why> {
    match skwir_core::fs::file::read_regular(&dir.join(LIST), LIST_MAX) {
        Ok(bytes) => {
            let list = decode_list_file(&bytes)?;
            Ok(bytes.last_chunk::<32>().map(|stamp| (list, *stamp)))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Why::of(&e)),
    }
}

/// Write the list of `dir`: its length, and its stamp.
pub(crate) fn write_list(dir: &Path, list: &List) -> io::Result<(u64, [u8; 32])> {
    let bytes = encode_list(list);
    write_beside(dir, &dir.join(LIST), &[&bytes], Folder::Make)?;
    let stamp = bytes.last_chunk::<32>().copied().unwrap_or_default();
    Ok((bytes.len() as u64, stamp))
}

/// The list of `dir` written again as layout `layout` says it, its hash
/// made again: what an older or later release's list reads as, the list's
/// own format being the same (for a test).
pub(crate) fn relabel_list(dir: &Path, layout: u32) -> io::Result<()> {
    let path = dir.join(LIST);
    let mut bytes = std::fs::read(&path)?;
    if bytes.len() < LIST_MAGIC.len() + 4 + 32 {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    bytes.truncate(bytes.len() - 32);
    bytes[8..12].copy_from_slice(&layout.to_le_bytes());
    let sum = hash(&bytes);
    bytes.extend_from_slice(&sum);
    write_beside(dir, &path, &[&bytes], Folder::Make)
}

/// What tells one list of `dir` from another: the hash that ends it, read
/// alone. `None` when there is no list, or none that can be read.
pub(crate) fn list_stamp(dir: &Path) -> Option<[u8; 32]> {
    let mut file = skwir_core::fs::file::open_regular(&dir.join(LIST)).ok()?;
    file.seek(SeekFrom::End(-32)).ok()?;
    let mut stamp = [0; 32];
    file.read_exact(&mut stamp).ok()?;
    Some(stamp)
}

#[cfg(test)]
mod recent_tests {
    use super::*;

    /// Past its bound, the list asked least lately goes first: one asked
    /// again stays.
    #[test]
    fn the_list_asked_least_lately_goes_first() {
        let recent = Recent::default();
        let mib: Arc<[u8]> = vec![0; 1 << 20].into();
        let fit = RECENT_BYTES / (mib.len() + RECENT_ENTRY);
        for tri in 0..fit as u32 {
            recent.put(1, tri, Arc::clone(&mib));
        }
        assert!(recent.bytes() <= RECENT_BYTES);
        assert!(recent.get(1, 0).is_some());
        recent.put(2, 0, Arc::clone(&mib));
        assert!(recent.bytes() <= RECENT_BYTES);
        assert!(recent.get(1, 0).is_some());
        assert!(recent.get(1, 1).is_none());
        assert!(recent.get(2, 0).is_some());
        recent.forget(1);
        assert_eq!(recent.bytes(), mib.len() + RECENT_ENTRY);
        assert!(recent.get(2, 0).is_some());
    }
}
