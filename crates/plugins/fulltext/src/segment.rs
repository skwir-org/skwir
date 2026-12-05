//! The index's files (ADR-090, `docs/invariants/indexes.md`, "Formats"):
//! segments, each written once, and the list of them, written whole each
//! time it changes.
//!
//! A segment (`<number>.seg`) is a header, its document table, then its
//! trigrams sorted (`u32` each), the offsets of their posting lists (`u32`
//! each, one more than the trigrams) and the lists, each the documents
//! holding the trigram in ascending order as delta varints. The header
//! holds the layout's version, every array's width, the sections' lengths
//! and a hash of each (BLAKE3): a segment of another layout, cut short or
//! damaged is never read as one. Its table is read when the index opens;
//! its posting lists when a search first needs them, read from the file
//! (memory-mapping would spare the copy: there is no mmap dependency in
//! the tree yet).
//!
//! The list (`index`) names the segments, each with its length and its
//! table's hash, and keeps their tombstones (documents removed or
//! replaced since, by number) and what was renamed (a document's path
//! since), so a segment's file is never written again; a merge folds both
//! into a new segment. Its last 32 bytes hash what comes before.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) const SEGMENT_MAGIC: &[u8; 8] = b"skwirtri";
pub(crate) const LIST_MAGIC: &[u8; 8] = b"skwirtrl";
/// The layout's version: a file of another is not read.
pub(crate) const LAYOUT: u32 = 1;
/// The width in bytes of each fixed-width array or field: a trigram, a
/// posting list's offset, a document's number (in tombstones), a file's
/// size, its modification time, its text's length, a segment's number.
pub(crate) const WIDTHS: [u8; 8] = [4, 4, 4, 8, 8, 8, 8, 0];
/// The list's name in the index's folder.
pub(crate) const LIST: &str = "index";
/// A segment file's extension.
pub(crate) const SEGMENT_EXT: &str = "seg";
/// What a file written beside its place is named first.
pub(crate) const STAGED: &str = ".tmp-";
/// A header's bytes: magic, layout, widths, documents, trigrams, the
/// table's and the lists' lengths, the text's, two hashes and the
/// header's own check.
const HEADER: usize = 8 + 4 + 8 + 4 + 4 + 8 + 8 + 8 + 32 + 32 + 8;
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

/// A segment's trigrams and their posting lists.
#[derive(Debug, Default)]
pub(crate) struct Postings {
    keys: Vec<u32>,
    offs: Vec<u32>,
    post: Vec<u8>,
}

impl Postings {
    /// The posting list of `tri`, encoded: empty where no document holds it.
    pub fn list(&self, tri: u32) -> &[u8] {
        match self.keys.binary_search(&tri) {
            Ok(k) => &self.post[self.offs[k] as usize..self.offs[k + 1] as usize],
            Err(_) => &[],
        }
    }

    /// The documents holding `tri`, ascending.
    pub fn docs(&self, tri: u32) -> Vec<u32> {
        decode_list(self.list(tri))
    }

    pub fn keys(&self) -> &[u32] {
        &self.keys
    }

    /// The list of the `k`th trigram.
    pub fn list_at(&self, k: usize) -> &[u8] {
        &self.post[self.offs[k] as usize..self.offs[k + 1] as usize]
    }

    pub fn bytes(&self) -> usize {
        self.keys.len() * 4 + self.offs.len() * 4 + self.post.len()
    }
}

/// The documents of an encoded posting list, ascending; a list cut short
/// ends where it can be read.
pub(crate) fn decode_list(mut bytes: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut last = 0u32;
    while let Some((v, n)) = varint(bytes) {
        bytes = &bytes[n..];
        last = last.saturating_add(v as u32);
        out.push(last);
    }
    out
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
    let mut last = 0u64;
    for at in memchr::memchr_iter(crate::plan::PART, text) {
        let start = at as u64 + 1;
        put_varint(&mut out, start - last);
        last = start;
    }
    out.into_boxed_slice()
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
/// its posting lists read when first needed.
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
    lists_at: u64,
    lists_len: u64,
    lists_hash: [u8; 32],
    postings: std::sync::OnceLock<Postings>,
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
    /// The bytes of the posting lists themselves.
    pub lists: u64,
}

impl Segment {
    pub fn shape(&self) -> Shape {
        let directory = (u64::from(self.keys) * 2 + 1) * 4;
        Shape {
            docs: self.docs.len() as u64,
            trigrams: u64::from(self.keys),
            text: self.text,
            table: self.lists_at - HEADER as u64,
            directory,
            lists: self.lists_len - directory,
        }
    }

    /// Its posting lists, read and checked the first time: an error when
    /// they cannot be read (not kept: a later call reads again) or are not
    /// as written ([`Why::Damaged`]).
    pub fn postings(&self) -> Result<&Postings, Why> {
        if let Some(p) = self.postings.get() {
            return Ok(p);
        }
        let read = || -> io::Result<Vec<u8>> {
            let mut file = skwir_core::fs::file::open_regular(&self.file)?;
            file.seek(SeekFrom::Start(self.lists_at))?;
            let mut buf = vec![0; usize::try_from(self.lists_len).map_err(io::Error::other)?];
            file.read_exact(&mut buf)?;
            Ok(buf)
        };
        let bytes = read().map_err(|e| Why::of(&e))?;
        if hash(&bytes) != self.lists_hash {
            return Err(Why::Damaged);
        }
        let p = decode_postings(&bytes, self.keys as usize).ok_or(Why::Damaged)?;
        Ok(self.postings.get_or_init(|| p))
    }
}

/// The posting lists of a segment, whose hash was checked: what a search
/// relies on is checked again (trigrams ascending, offsets ascending
/// within the lists), and a document past the table is skipped where it
/// is read, so that nothing read can make a search panic.
fn decode_postings(bytes: &[u8], keys: usize) -> Option<Postings> {
    let mut r = Reader { bytes };
    let keys_bytes = r.take(keys.checked_mul(4)?)?;
    let offs_bytes = r.take(keys.checked_add(1)?.checked_mul(4)?)?;
    let post = r.bytes.to_vec();
    let keys: Vec<u32> = keys_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    let offs: Vec<u32> = offs_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    let ordered = keys.windows(2).all(|w| w[0] < w[1])
        && offs.windows(2).all(|w| w[0] <= w[1])
        && offs.first() == Some(&0)
        && offs.last().map(|&o| o as usize) == Some(post.len());
    ordered.then_some(Postings { keys, offs, post })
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

/// Write a file of `dir` whole under `name`: beside it, then in its place.
fn write_beside(dir: &Path, name: &Path, parts: &[&[u8]]) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut tmp = tempfile::Builder::new().prefix(STAGED).tempfile_in(dir)?;
    for part in parts {
        tmp.write_all(part)?;
    }
    skwir_core::fs::file::take_place(tmp, name)
}

/// Write segment `number` of `docs` and `postings` into `dir`.
pub(crate) fn write(
    dir: &Path,
    number: u64,
    docs: Vec<DocEntry>,
    postings: Postings,
) -> io::Result<Segment> {
    let table = encode_table(&docs);
    let mut lists = Vec::with_capacity(postings.bytes());
    for k in &postings.keys {
        lists.extend_from_slice(&k.to_le_bytes());
    }
    for o in &postings.offs {
        lists.extend_from_slice(&o.to_le_bytes());
    }
    lists.extend_from_slice(&postings.post);
    let text: u64 = docs.iter().map(|d| d.text).sum();
    let (table_hash, lists_hash) = (hash(&table), hash(&lists));
    let mut head = Vec::with_capacity(HEADER);
    head.extend_from_slice(SEGMENT_MAGIC);
    head.extend_from_slice(&LAYOUT.to_le_bytes());
    head.extend_from_slice(&WIDTHS);
    head.extend_from_slice(
        &u32::try_from(docs.len())
            .map_err(io::Error::other)?
            .to_le_bytes(),
    );
    head.extend_from_slice(&(postings.keys.len() as u32).to_le_bytes());
    head.extend_from_slice(&(table.len() as u64).to_le_bytes());
    head.extend_from_slice(&(lists.len() as u64).to_le_bytes());
    head.extend_from_slice(&text.to_le_bytes());
    head.extend_from_slice(&table_hash);
    head.extend_from_slice(&lists_hash);
    let check = hash(&head);
    head.extend_from_slice(&check[..8]);
    debug_assert_eq!(head.len(), HEADER);
    let file = segment_path(dir, number);
    write_beside(dir, &file, &[&head, &table, &lists])?;
    let file_bytes = (HEADER + table.len() + lists.len()) as u64;
    let segment = Segment {
        number,
        file,
        file_bytes,
        docs,
        text,
        table_hash,
        keys: postings.keys.len() as u32,
        lists_at: (HEADER + table.len()) as u64,
        lists_len: lists.len() as u64,
        lists_hash,
        postings: std::sync::OnceLock::new(),
    };
    // Not kept: read again when a search or a merge needs them, so that
    // what a run writes is not held for as long as the index is open.
    drop(postings);
    Ok(segment)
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
        Some((
            r.u32()?,
            r.u32()?,
            r.u64()?,
            r.u64()?,
            r.u64()?,
            r.array::<32>()?,
            r.array::<32>()?,
            r.array::<8>()?,
        ))
    })();
    let Some((docs, keys, table_len, lists_len, text, table_hash_read, lists_hash, check)) = fields
    else {
        return Err(Why::Damaged);
    };
    if hash(&head[..HEADER - 8])[..8] != check || table_hash_read != table_hash {
        return Err(Why::Damaged);
    }
    let lists_min = (u64::from(keys) * 2 + 1) * 4;
    let whole = (HEADER as u64)
        .checked_add(table_len)
        .and_then(|n| n.checked_add(lists_len));
    if whole != Some(len) || lists_len < lists_min {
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
    Ok(Segment {
        number,
        file: path,
        file_bytes,
        docs,
        text,
        table_hash,
        keys,
        lists_at: HEADER as u64 + table_len,
        lists_len,
        lists_hash,
        postings: std::sync::OnceLock::new(),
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
    write_beside(dir, &dir.join(LIST), &[&bytes])?;
    let stamp = bytes.last_chunk::<32>().copied().unwrap_or_default();
    Ok((bytes.len() as u64, stamp))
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
