//! The vectors of one root for one model (ADR-094, `docs/invariants/
//! indexes.md`, "Formats"): segments, each written once, and the list of
//! them, written whole each time it changes, in a folder of their own (the
//! plugin's `<cache>/semantic/models/<print>/<root key>/`, `print` the
//! model's: its pack's fingerprint and how chunks are made,
//! `vectors::Shape`).
//!
//! A file has rows: one of its own ([`Store::add`]), or one a passage of
//! its text ([`Store::add_files`]), each its passage's range and vector. A
//! row's name is its file's key (its path under the root, its components'
//! `OsStr::as_encoded_bytes` joined by `/`), and for a passage a NUL byte
//! and its range (two `u32`s, big-endian): a file's rows are one run among
//! names in order, before what is below it, and a NUL is in no name. A
//! file added again takes the place of every row of it, and its live rows
//! are always in one place, one segment or the rows added since: rows die
//! by whole files.
//!
//! A search is exact: the query's vector is compared with every live row
//! of every segment, the best `k` files kept, each at its best row's
//! score, and only the winners' names are read after. Its rows are cut in slices of [`SLICE_BLOCKS`] blocks (a
//! segment's last fewer, a segment never shared by two), which the
//! calling thread and the idle workers of its pool take in turn
//! (`scheduler::share`): each reads its rows from the file by blocks of
//! at most [`BLOCK`] bytes into a buffer (one a thread, lent from slice
//! to slice) and keeps its best `k` files in a heap of its own, and the
//! caller merges them. A file is scored by the slice where its run begins,
//! to its end (a segment says where its files begin, so that no name is
//! read to know it): each file is found once, by one slice, whatever
//! thread read it, and the best `k` files of the slices hold the best `k`
//! of all, since a file in none of them is beaten by `k` of its own
//! slice's. Where each row is a file's alone, nothing more is read. `int8` rows are scored by one portable code, compiled a
//! second time for AVX2 where the processor has it (`avx2`, `x86_64`
//! alone), each score the same to the bit. The caller never
//! waits for a slice no thread began: where no worker is free, or outside
//! a job, it reads every slice itself, and a store of one slice is read
//! there alone. Rows are ordered by score, then the later segment, then
//! the first row, a total order (a file's best row is the first of its
//! best): the answer is the same whatever thread read which slice, ties
//! included. A row that died (its file forgotten, or added again since) is
//! in a dead range of its segment, which the search skips as it scans: the
//! answer is the best `k` files by their live rows, exactly, and no dead
//! row takes the place of a live one. Nothing is
//! memory-mapped, and nothing of a segment is held between searches but
//! what the list says of it: while a search runs, a buffer a thread
//! reading it, a heap a slice being read, and each slice's best until
//! they are merged.
//!
//! A segment (`<number>.vec`) holds its rows in the order of their names'
//! bytes, in six parts, every number little-endian:
//!
//! - the header, [`HEADER`] bytes: [`MAGIC`], the model's fingerprint
//!   (32 bytes, zeros after it), the dimension (`u32`), the kind (`u8`: 0
//!   for `f32`, 1 for `int8`, then three zeros), the rows (`u32`), the
//!   files (`u32`), the names' bytes (`u64`), the filter's 64-bit words
//!   (`u64`), the hashes of the vectors, of the names, offsets and starts,
//!   and of the filter, and a check of itself (the first 8 bytes of its
//!   hash);
//! - the vectors, one row after the other: `dims` `f32`s, or an `f32`
//!   scale then `dims` signed bytes, each value the scale times its byte
//!   ([`Kind`]); hashed by blocks of [`BLOCK`] bytes' worth of whole rows
//!   (one at least), the last fewer, their hash the hash of the blocks'
//!   hashes in order, so that each slice of a search checks the blocks it
//!   reads;
//! - the names: each row's, one after the other;
//! - the offsets: where each row's name starts among the names (`u64`),
//!   then where the last ends;
//! - the starts: a bit a row (`u64` words, row `r` the bit `r % 64` of
//!   word `r / 64`, those past the rows clear), set where a file begins,
//!   as many as the files; read by a search only where the files are
//!   fewer than the rows;
//! - a Bloom filter ([`BLOOM_BITS`] bits a row) of the files' keys and of
//!   the folders above them, so that a path added again or forgotten is
//!   looked for, by halving the rows' names, only in a segment that may
//!   hold it. Read only to add or forget, the first time a path is looked
//!   for in the segment, and kept while the store is open; a search never
//!   reads it.
//!
//! Hashes are BLAKE3. The header, the names, the offsets and the starts
//! are checked when a store opens; the filter when it is read; the vectors when a
//! search or a merge first reads them whole, as it reads them, once for
//! the store's life. A segment found otherwise (of another model,
//! dimension or kind, cut short, missing, a hash that differs) is left
//! out, logged, and the store no longer holds all ([`Store::holds`]) until
//! it is cleared ([`Store::clear`]) and handed every file again.
//!
//! The list (`list`) names the model, the dimension and the kind, the next
//! segment's number, and each segment with its length, its header's
//! check, its rows and the rows of it dead since (a file forgotten or
//! added again), as ranges of row numbers; its last 32 bytes hash what
//! comes before. A segment's file is never written again: rows die in the
//! list, a search passes over them as it reads, and a merge writes the
//! live rows of several segments into a new one ([`Store::merge`]). A
//! caller that shares the store under a lock merges apart from it
//! ([`Store::merge_apart`]): the lock is taken to choose the segments and
//! to put the new one in their place, the rows that died in them
//! meanwhile dying in it, and searches, rows added and rows forgotten go
//! on while the merge reads and writes.
//!
//! A search below a path ([`Store::search_below`], [`Store::nearest`]) is
//! the search of the files there alone: a segment's rows under a folder
//! are one range, found by halving its names, and the slices that hold
//! none of them are not read, but in a segment not checked yet, read whole
//! once to check it. A file or a folder renamed takes its rows along
//! ([`Store::move_rows`]), their vectors as kept: nothing is embedded
//! again.
//!
//! One writer at a time (the harvest holds the user's lock). Another store
//! open on the folder sees what was written since once opened again
//! ([`Store::changed_on_disk`]); its search of a segment merged away
//! meanwhile fails to open it, and is asked again of the store opened
//! again.

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::ops::{DerefMut, Range};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as Atomic};

use anyhow::{Context, Result, anyhow, bail, ensure};
use parking_lot::Mutex;
use skwir_core::CancelToken;
use skwir_core::fs::file::read_exact_at;
use skwir_core::scheduler::{self, Priority};

/// A segment file's first bytes: `03` since it says which rows begin a
/// file (`02`: its vectors hashed by blocks).
pub const MAGIC: &[u8; 8] = b"SKWSEM03";
/// The number of the segments' format: [`MAGIC`]'s, advanced with it. A
/// caller that names a store's folder by it (`vectors::Shape`'s print)
/// opens a new folder where the format changed, and sweeps the old,
/// rather than finding its segments damaged.
pub const LAYOUT: u32 = 3;
/// The list's first bytes.
const LIST_MAGIC: &[u8; 8] = b"SKWSEML1";
/// The most bytes a fingerprint holds.
pub const FINGERPRINT: usize = 32;
/// A segment's header: magic, fingerprint, dimension, kind, rows, files,
/// the names' bytes, the filter's words, three hashes and its own check.
pub const HEADER: usize = 8 + FINGERPRINT + 4 + 4 + 8 + 8 + 8 + 32 * 3 + 8;
/// The most bytes a search or a merge reads of a segment's vectors at
/// once: whole rows, one at least. Part of the layout:
/// a segment's vectors are hashed by these blocks ([`MAGIC`] changes with
/// it). Smaller in this crate's tests, so that a few rows make many
/// blocks and slices.
pub const BLOCK: usize = if cfg!(test) { 1 << 12 } else { 1 << 20 };
/// The blocks of a segment a slice of a search reads ([`Store::search`]),
/// about 8 MiB. A slice costs some 25 µs beside its rows (its heap, its
/// best kept and merged, a turn of the shared counter; its buffer is
/// lent from the slice before): 100,000 rows of 256 `f32` read warm by
/// one thread took 18.9 ms in slices of one block, 16.4 ms of eight, and
/// 16.5 ms a segment a slice (`skwir-bench vectors --slice-blocks`,
/// 2026-12-08, a load of 10 on 20 threads), some 2 % of an 8 MiB slice
/// of `f32` and less of `int8`, slower a byte; and a million rows of 256
/// `int8` values still make some forty slices, for eight threads to share
/// evenly.
pub const SLICE_BLOCKS: usize = 8;
/// How many segments of one size merge into one ([`Store::merge`]): a
/// segment's tier is the logarithm of its live rows in this base, and a
/// tier holding this many is merged into one of the next. A row is written
/// again once each time its segment's rows are multiplied by this, and a
/// store keeps fewer than this a tier. A million rows flushed 2,048 at a
/// time (the harvest's checkpoint) wrote 2.9 times the store's bytes, in
/// 13 segments; 4 wrote 4.4 times (9 segments), 16 wrote 2.5 times (24)
/// (`skwir-bench vectors`, 2026-12-08).
pub const MERGE_WIDTH: usize = 8;
/// The segments past which the smallest are merged whatever their tiers:
/// more than the tiers keep of a hundred million rows (seven a tier, nine
/// tiers).
pub const MAX_SEGMENTS: usize = 64;
/// The most merges one call makes: each takes a segment away at least, or
/// every dead row, and a few end what is due (a tier's merge may fill the
/// next).
const MERGE_ROUNDS: usize = 256;
/// Bits of a segment's Bloom filter a row: with [`BLOOM_PROBES`], about
/// one path in two thousand not there is looked for in it all the same.
pub const BLOOM_BITS: u64 = 16;
/// Bits a path sets in a segment's Bloom filter.
const BLOOM_PROBES: u64 = 11;
/// The list's name in the store's folder.
const LIST: &str = "list";
/// A segment file's extension.
const EXT: &str = "vec";
/// What a file written beside its place is named first.
const STAGED: &str = ".tmp-";
/// The most the list may be read as.
const LIST_MAX: u64 = 1 << 30;
/// The most dimensions a vector may have.
const DIMS_MAX: usize = 1 << 16;
/// What a stream of a segment's names or offsets reads at once.
const STREAM: usize = 64 << 10;
/// The stores opened in this process, each told apart by its number.
static STORES: AtomicU64 = AtomicU64::new(0);

/// How a vector is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Its values as they are, four bytes each.
    F32,
    /// A scale (four bytes) and a signed byte a value, the largest value's
    /// size 127 times the scale: about a quarter of the room, and a score
    /// off by at most half a scale times the sum of the query's values'
    /// sizes.
    Int8,
}

impl Kind {
    /// The bytes of a row of `dims` values.
    pub fn row_bytes(self, dims: usize) -> usize {
        match self {
            Kind::F32 => dims * 4,
            Kind::Int8 => 4 + dims,
        }
    }

    fn tag(self) -> u8 {
        match self {
            Kind::F32 => 0,
            Kind::Int8 => 1,
        }
    }

    /// The values a row keeps: an `int8` value its scale times its byte.
    fn decode(self, row: &[u8]) -> Vec<f32> {
        match self {
            Kind::F32 => row
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect(),
            Kind::Int8 => {
                let scale = f32::from_le_bytes(*row.first_chunk::<4>().unwrap_or(&[0; 4]));
                row.get(4..)
                    .unwrap_or_default()
                    .iter()
                    .map(|b| scale * f32::from(b.cast_signed()))
                    .collect()
            }
        }
    }

    /// The row of `vector`, appended to `out`.
    fn encode(self, vector: &[f32], out: &mut Vec<u8>) {
        match self {
            Kind::F32 => {
                for x in vector {
                    out.extend_from_slice(&x.to_le_bytes());
                }
            }
            Kind::Int8 => {
                let top = vector.iter().fold(0f32, |m, x| m.max(x.abs()));
                let scale = top / 127.0;
                out.extend_from_slice(&scale.to_le_bytes());
                for x in vector {
                    let q = if scale > 0.0 {
                        (x / scale).round().clamp(-127.0, 127.0) as i8
                    } else {
                        0
                    };
                    out.push(q.cast_unsigned());
                }
            }
        }
    }
}

/// The values of `vector` as a row of `kind` keeps them, what a search
/// scores: for a measurement of what [`Kind::Int8`] costs.
pub fn as_kept(kind: Kind, vector: &[f32]) -> Vec<f32> {
    let mut row = Vec::with_capacity(kind.row_bytes(vector.len()));
    kind.encode(vector, &mut row);
    kind.decode(&row)
}

/// Lanes of the dot products: sums kept apart, which the compiler makes
/// one vector register's lanes (one sum in order cannot be).
const LANES: usize = 16;

/// The dot product of `row` (`f32`s, little-endian) with `query`.
#[inline]
fn dot_f32(row: &[u8], query: &[f32]) -> f32 {
    let (rows, row_tail) = row.as_chunks::<{ 4 * LANES }>();
    let (qs, q_tail) = query.as_chunks::<LANES>();
    let mut acc = [0f32; LANES];
    for (r, q) in rows.iter().zip(qs) {
        let (r, _) = r.as_chunks::<4>();
        for ((a, r), q) in acc.iter_mut().zip(r).zip(q) {
            *a += f32::from_le_bytes(*r) * q;
        }
    }
    let mut sum: f32 = acc.iter().sum();
    for (r, q) in row_tail.as_chunks::<4>().0.iter().zip(q_tail) {
        sum += f32::from_le_bytes(*r) * q;
    }
    sum
}

/// The score of an `int8` row (its scale, then its signed bytes) against
/// `query`: the scale times the bytes' dot product with it. Its sums are
/// made in one order (each of [`LANES`] lanes in turn, then the lanes in
/// turn, then the tail), which Rust never changes nor fuses: compiled for
/// AVX2's registers ([`avx2`]) as for SSE2's, each score is the same to
/// the bit.
#[inline(always)]
#[allow(clippy::inline_always)] // Inlined into the AVX2 entry, it is compiled for AVX2.
fn dot_int8(row: &[u8], query: &[f32]) -> f32 {
    let Some((scale, values)) = row.split_first_chunk::<4>() else {
        return 0.0;
    };
    let (rows, row_tail) = values.as_chunks::<LANES>();
    let (qs, q_tail) = query.as_chunks::<LANES>();
    let mut acc = [0f32; LANES];
    for (r, q) in rows.iter().zip(qs) {
        for ((a, r), q) in acc.iter_mut().zip(r).zip(q) {
            *a += f32::from(r.cast_signed()) * q;
        }
    }
    let mut sum: f32 = acc.iter().sum();
    for (r, q) in row_tail.iter().zip(q_tail) {
        sum += f32::from(r.cast_signed()) * q;
    }
    f32::from_le_bytes(*scale) * sum
}

/// A search or a merge cancelled: what it found is let go of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("cancelled")
    }
}

impl std::error::Error for Cancelled {}

/// The vectors of a root for one model: its segments as its list names
/// them, the rows added since the last [`flush`](Store::flush), and what
/// died since.
#[derive(Debug)]
pub struct Store {
    /// This store among those opened ([`STORES`]): a merge run apart is
    /// put in place by the store it was taken from alone.
    id: u64,
    folder: PathBuf,
    fingerprint: [u8; FINGERPRINT],
    dims: usize,
    kind: Kind,
    /// The next segment's number.
    next: u64,
    /// In the order of their numbers.
    segments: Vec<Segment>,
    /// Rows added since the last flush, a name once.
    pending: Vec<Pending>,
    /// Where each of them is, by its name.
    pending_at: HashMap<Box<[u8]>, usize>,
    /// The rows added of each file, by its key.
    pending_files: HashMap<Box<[u8]>, u32>,
    /// A list was read whole, or written since: what the segments hold is
    /// durable.
    listed: bool,
    /// What it was handed is not all here: a list or a segment that could
    /// not be read as one. Until [`Store::clear`].
    lost: bool,
    /// The list must be written again.
    changed: bool,
    /// Files to remove at the next write: segments merged away or not
    /// named, files staged and left.
    dropped: Vec<PathBuf>,
    /// The hash that ends the list read or written last.
    stamp: Option<[u8; 32]>,
    /// Bytes written since it opened: segments and lists.
    written: u64,
    /// Segments of a tier merged into one ([`MERGE_WIDTH`]).
    width: usize,
    /// Blocks a slice of a search reads ([`SLICE_BLOCKS`]).
    slice_blocks: usize,
    /// The code that scores `int8` rows.
    scoring: Scoring,
}

/// The code that scores `int8` rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scoring {
    /// The widest the processor runs: AVX2's where it has it.
    Widest,
    /// The portable code, whatever the processor (for a measurement).
    Portable,
}

/// A segment as the store keeps it.
#[derive(Debug)]
struct Segment {
    number: u64,
    file_bytes: u64,
    /// Its header's check, as the list says it.
    check: [u8; 8],
    rows: u32,
    /// Rows dead since it was written, as ranges: ascending, apart.
    dead: Vec<(u32, u32)>,
    dead_rows: u32,
    /// What its header says; `None` where it could not be read as one.
    shape: Option<Shape>,
    /// Its vectors were read whole and found as written.
    verified: AtomicBool,
    /// It was found otherwise than written: left out.
    damaged: AtomicBool,
    /// Its filter, read when a path is first looked for in it.
    bloom: Option<Vec<u64>>,
}

/// Where a segment's parts are, and what its vectors and its filter hash
/// to.
#[derive(Clone, Copy, Debug)]
struct Shape {
    /// The files its rows are of: as many as its rows where each is a
    /// file's alone, and its starts are then not read.
    files: u32,
    names_len: u64,
    bloom_words: u64,
    vectors_hash: [u8; 32],
    bloom_hash: [u8; 32],
}

/// Where a segment's parts after its vectors begin.
#[derive(Clone, Copy, Debug)]
struct Parts {
    names: u64,
    offsets: u64,
    starts: u64,
    bloom: u64,
}

impl Parts {
    /// Those of a segment of `rows` rows of `row_bytes` bytes, its names
    /// `names_len` bytes; `None` where they pass what a file may hold.
    fn of(rows: u32, row_bytes: usize, names_len: u64) -> Option<Parts> {
        let names = (row_bytes as u64)
            .checked_mul(u64::from(rows))?
            .checked_add(HEADER as u64)?;
        let offsets = names.checked_add(names_len)?;
        let starts = offsets.checked_add(8 * (u64::from(rows) + 1))?;
        let bloom = starts.checked_add(8 * starts_words(rows))?;
        Some(Parts {
            names,
            offsets,
            starts,
            bloom,
        })
    }
}

/// The words of a segment's starts: a bit a row.
fn starts_words(rows: u32) -> u64 {
    u64::from(rows).div_ceil(64)
}

/// Whether `words` are the starts of `rows` rows of `files` files: as many
/// bits set as files, the first row's, none past the rows.
fn starts_whole(words: &[u64], rows: u32, files: u32) -> bool {
    let ones: u64 = words.iter().map(|w| u64::from(w.count_ones())).sum();
    let tail = rows % 64;
    words.len() as u64 == starts_words(rows)
        && ones == u64::from(files)
        && words.first().is_none_or(|w| w & 1 == 1)
        && (tail == 0 || words.last().is_none_or(|w| w >> tail == 0))
}

/// What letting go of paths kills ([`Store::forget`]): rows of segments
/// written (each a segment's place and rows), and the rows added of files
/// by their keys and of folders by theirs and a `/`; or every row.
#[derive(Default)]
struct Gone {
    all: bool,
    runs: Vec<(usize, Range<u32>)>,
    keys: HashSet<Vec<u8>>,
    belows: HashSet<Vec<u8>>,
}

/// A row added and not flushed yet.
#[derive(Debug)]
struct Pending {
    /// Its name: its file's key, and its passage's range where it has one
    /// ([`passage_name`]).
    name: Box<[u8]>,
    row: Box<[u8]>,
}

impl Segment {
    fn live_rows(&self) -> u32 {
        self.rows - self.dead_rows
    }

    fn is_damaged(&self) -> bool {
        self.damaged.load(Atomic::Relaxed)
    }
}

/// Where a segment's names start (where its row `rows` would).
fn names_at(rows: u32, row_bytes: usize) -> u64 {
    HEADER as u64 + u64::from(rows) * row_bytes as u64
}

/// The rows of a block of rows of `row_bytes` bytes ([`BLOCK`]).
fn block_rows(row_bytes: usize) -> u32 {
    u32::try_from((BLOCK / row_bytes.max(1)).max(1)).unwrap_or(u32::MAX)
}

/// Whether rows `from..to` all died, among `dead` (ascending ranges,
/// apart: rows dead side by side are one range).
fn all_dead(dead: &[(u32, u32)], from: u32, to: u32) -> bool {
    let i = dead.partition_point(|&(_, e)| e <= from);
    dead.get(i).is_some_and(|&(s, e)| s <= from && e >= to)
}

/// The hash of a segment's vectors as they are written or read in order:
/// the hash of the hashes of its blocks of `block` bytes, the last fewer.
struct BlocksHash {
    all: blake3::Hasher,
    one: blake3::Hasher,
    block: usize,
    taken: usize,
}

impl BlocksHash {
    fn new(block: usize) -> BlocksHash {
        BlocksHash {
            all: blake3::Hasher::new(),
            one: blake3::Hasher::new(),
            block: block.max(1),
            taken: 0,
        }
    }

    fn update(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let n = (self.block - self.taken).min(bytes.len());
            self.one.update(&bytes[..n]);
            self.taken += n;
            bytes = &bytes[n..];
            if self.taken == self.block {
                self.end_block();
            }
        }
    }

    fn end_block(&mut self) {
        self.all.update(self.one.finalize().as_bytes());
        self.one.reset();
        self.taken = 0;
    }

    fn finalize(mut self) -> [u8; 32] {
        if self.taken > 0 {
            self.end_block();
        }
        *self.all.finalize().as_bytes()
    }
}

impl Store {
    /// The store kept in `folder` for the model `fingerprint` names, of
    /// vectors of `dims` values kept as `kind` says: empty where there is
    /// none. A list or a segment of another model, dimension or kind, or
    /// one damaged, is left out (logged), and the store says it does not
    /// hold all.
    ///
    /// # Errors
    /// A fingerprint longer than [`FINGERPRINT`] bytes, or no dimensions
    /// (or more than 65,536). What is on the disk never fails it.
    pub fn open(folder: &Path, fingerprint: &str, dims: usize, kind: Kind) -> Result<Store> {
        ensure!(
            fingerprint.len() <= FINGERPRINT,
            "a model's fingerprint is {FINGERPRINT} bytes at most"
        );
        ensure!(
            (1..=DIMS_MAX).contains(&dims),
            "a vector has 1 to {DIMS_MAX} values"
        );
        let mut print = [0u8; FINGERPRINT];
        print[..fingerprint.len()].copy_from_slice(fingerprint.as_bytes());
        let mut store = Store {
            id: STORES.fetch_add(1, Atomic::Relaxed),
            folder: folder.to_owned(),
            fingerprint: print,
            dims,
            kind,
            next: 0,
            segments: Vec::new(),
            pending: Vec::new(),
            pending_at: HashMap::new(),
            pending_files: HashMap::new(),
            listed: false,
            lost: false,
            changed: false,
            dropped: Vec::new(),
            stamp: None,
            written: 0,
            width: MERGE_WIDTH,
            slice_blocks: SLICE_BLOCKS,
            scoring: Scoring::Widest,
        };
        match read_list(folder) {
            Ok(None) => {}
            Ok(Some((list, stamp))) => {
                store.stamp = Some(stamp);
                if list.fingerprint == store.fingerprint
                    && list.dims == dims as u32
                    && list.kind == kind.tag()
                {
                    store.next = list.next;
                    store.listed = true;
                    for listed in list.segments {
                        let segment = store.open_segment(listed);
                        store.lost |= segment.is_damaged();
                        store.next = store.next.max(segment.number.saturating_add(1));
                        store.segments.push(segment);
                    }
                } else {
                    tracing::info!(
                        folder = %folder.display(),
                        "the vectors there are another model's: left out"
                    );
                    store.lost = true;
                    store.changed = true;
                }
            }
            Err(error) => {
                tracing::info!(%error, folder = %folder.display(), "the vectors' list could not be read");
                store.lost = true;
                store.changed = true;
                store.stamp = list_stamp(folder);
            }
        }
        store.segments.sort_unstable_by_key(|s| s.number);
        if let Ok(entries) = std::fs::read_dir(folder) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let number = segment_number(&name);
                let staged = name.as_encoded_bytes().starts_with(STAGED.as_bytes());
                let unnamed = number.is_some_and(|n| store.segments.iter().all(|s| s.number != n));
                if staged || unnamed {
                    if let Some(n) = number {
                        store.next = store.next.max(n.saturating_add(1));
                    }
                    store.dropped.push(entry.path());
                }
            }
        }
        Ok(store)
    }

    /// Segment `listed` of this store's folder, its header, names, offsets
    /// and filter checked: damaged where they are not as written, or of
    /// another model.
    fn open_segment(&self, listed: ListedSegment) -> Segment {
        let mut segment = Segment {
            number: listed.number,
            file_bytes: listed.file_bytes,
            check: listed.check,
            rows: listed.rows,
            dead_rows: listed.dead.iter().map(|(a, b)| b - a).sum(),
            dead: listed.dead,
            shape: None,
            verified: AtomicBool::new(false),
            damaged: AtomicBool::new(true),
            bloom: None,
        };
        match self.read_shape(&segment) {
            Ok(shape) => {
                segment.shape = Some(shape);
                segment.damaged = AtomicBool::new(false);
            }
            Err(error) => {
                tracing::info!(
                    %error,
                    segment = segment.number,
                    folder = %self.folder.display(),
                    "a segment of vectors left out"
                );
            }
        }
        segment
    }

    fn segment_path(&self, number: u64) -> PathBuf {
        segment_file(&self.folder, number)
    }

    /// What its segments' headers say of it, and its folder.
    fn form(&self) -> Form {
        Form {
            folder: self.folder.clone(),
            fingerprint: self.fingerprint,
            dims: self.dims,
            kind: self.kind,
        }
    }

    fn row_bytes(&self) -> usize {
        self.kind.row_bytes(self.dims)
    }

    /// The header of `segment` read and checked against the list and this
    /// store's model, and its names and offsets against their hash.
    fn read_shape(&self, segment: &Segment) -> Result<Shape> {
        let file = skwir_core::fs::file::open_regular(&self.segment_path(segment.number))?;
        let len = file.metadata()?.len();
        ensure!(len == segment.file_bytes, "its length is not the list's");
        let mut head = [0u8; HEADER];
        read_exact_at(&file, &mut head, 0)?;
        let header = Header::decode(&head).context("its header is damaged")?;
        ensure!(
            header.check == segment.check,
            "its header is not the list's"
        );
        ensure!(
            header.fingerprint == self.fingerprint
                && header.dims == self.dims as u32
                && header.kind == self.kind.tag(),
            "of another model, dimension or kind"
        );
        ensure!(header.rows == segment.rows, "its rows are not the list's");
        let parts = Parts::of(header.rows, self.row_bytes(), header.names_len)
            .context("its parts are not its length")?;
        ensure!(
            header
                .bloom_words
                .checked_mul(8)
                .and_then(|bytes| parts.bloom.checked_add(bytes))
                == Some(len),
            "its parts are not its length"
        );
        ensure!(header.bloom_words > 0, "it has no filter");
        // Its names, offsets and starts.
        let mut hasher = blake3::Hasher::new();
        let mut buf = vec![0u8; BLOCK];
        let mut at = parts.names;
        let end = parts.bloom;
        while at < end {
            let n = (end - at).min(BLOCK as u64) as usize;
            read_exact_at(&file, &mut buf[..n], at)?;
            hasher.update(&buf[..n]);
            at += n as u64;
        }
        ensure!(
            *hasher.finalize().as_bytes() == header.names_hash,
            "its names are damaged"
        );
        let mut first = [0u8; 8];
        let mut last = [0u8; 8];
        read_exact_at(&file, &mut first, parts.offsets)?;
        read_exact_at(&file, &mut last, parts.offsets + 8 * u64::from(header.rows))?;
        ensure!(
            u64::from_le_bytes(first) == 0 && u64::from_le_bytes(last) == header.names_len,
            "its offsets are damaged"
        );
        // Its starts, hashed with its names: as many as it says.
        let mut starts = vec![0u8; usize::try_from(8 * starts_words(header.rows))?];
        read_exact_at(&file, &mut starts, parts.starts)?;
        let words: Vec<u64> = starts
            .as_chunks::<8>()
            .0
            .iter()
            .map(|w| u64::from_le_bytes(*w))
            .collect();
        ensure!(
            starts_whole(&words, header.rows, header.files),
            "its starts are damaged"
        );
        Ok(Shape {
            files: header.files,
            names_len: header.names_len,
            bloom_words: header.bloom_words,
            vectors_hash: header.vectors_hash,
            bloom_hash: header.bloom_hash,
        })
    }

    /// Rows held: written and not dead, and added since.
    pub fn len(&self) -> u64 {
        self.segments
            .iter()
            .filter(|s| !s.is_damaged())
            .map(|s| u64::from(s.live_rows()))
            .sum::<u64>()
            + self.pending.len() as u64
    }

    /// Whether it holds no row.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The dimension of its vectors.
    pub fn dims(&self) -> usize {
        self.dims
    }

    /// How its vectors are kept.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Its segments, those left out included.
    pub fn segments(&self) -> usize {
        self.segments.len()
    }

    /// The bytes of its segments on the disk.
    pub fn bytes(&self) -> u64 {
        self.segments.iter().map(|s| s.file_bytes).sum()
    }

    /// The bytes it wrote since it opened: its segments, merges included,
    /// and its lists.
    pub fn written(&self) -> u64 {
        self.written
    }

    /// Its segments' files (for a measurement, to drop them from the page
    /// cache).
    pub fn files(&self) -> Vec<PathBuf> {
        self.segments
            .iter()
            .map(|s| self.segment_path(s.number))
            .collect()
    }

    /// Whether its list and every segment the list names are there and
    /// whole, as far as it read them: a segment's vectors are checked when
    /// a search or a merge first reads them. False where there is no list
    /// yet (nothing flushed), and from a list or a segment found damaged
    /// or of another model until [`clear`](Store::clear).
    pub fn holds(&self) -> bool {
        self.listed && !self.lost && !self.segments.iter().any(Segment::is_damaged)
    }

    /// Whether the list on the disk is no longer the one it read or wrote
    /// last: another store wrote since, and this one should be opened
    /// again.
    pub fn changed_on_disk(&self) -> bool {
        list_stamp(&self.folder) != self.stamp
    }

    /// Let go of every row, written and added: it holds nothing, whole once
    /// flushed. What a store that does not hold all is asked, before it is
    /// handed every file again.
    pub fn clear(&mut self) {
        let gone: Vec<PathBuf> = self.files();
        self.dropped.extend(gone);
        self.segments.clear();
        self.pending.clear();
        self.reindex_pending();
        self.lost = false;
        self.listed = false;
        self.changed = true;
    }

    /// Add `rows`, each a path under the root (relative) and its vector,
    /// its file's one row: a path added again (here, or written before)
    /// takes the place of every row held of it. Searched at once; durable
    /// from the next [`flush`](Store::flush).
    ///
    /// # Errors
    /// A path that is not under the root (absolute, or with `..`), a
    /// vector not of the store's dimension or with a value that is not a
    /// number: no row is added then. A read of a segment that fails.
    pub fn add(&mut self, rows: &[(PathBuf, Vec<f32>)]) -> Result<()> {
        let mut files = Vec::with_capacity(rows.len());
        for (path, vector) in rows {
            let key = key_under(path)?;
            let row = self.row_of(vector)?;
            files.push((key.clone(), vec![(key, row)]));
        }
        self.put(files)
    }

    /// Add the rows of `files`, each a path under the root (relative) and
    /// its passages: each the range of its bytes in the file's text and
    /// its vector. A file's rows take the place of every row held of it
    /// (here, or written before), passages or one row of its own; a file
    /// given no passage is let go of; a file given twice keeps its last.
    /// Searched at once; durable from the next [`flush`](Store::flush).
    ///
    /// # Errors
    /// As [`add`](Store::add), and a range that ends before it starts: no
    /// row is added then.
    pub fn add_files(&mut self, files: &[(PathBuf, Vec<(Range<u32>, Vec<f32>)>)]) -> Result<()> {
        let mut named = Vec::with_capacity(files.len());
        for (path, passages) in files {
            let key = key_under(path)?;
            let mut rows = Vec::with_capacity(passages.len());
            for (range, vector) in passages {
                ensure!(
                    range.start <= range.end,
                    "a passage of {} that ends before it starts",
                    path.display()
                );
                rows.push((passage_name(&key, range), self.row_of(vector)?));
            }
            named.push((key, rows));
        }
        self.put(named)
    }

    /// The row that keeps `vector`.
    ///
    /// # Errors
    /// A vector not of the store's dimension, or with a value that is not
    /// a number.
    fn row_of(&self, vector: &[f32]) -> Result<Box<[u8]>> {
        ensure!(
            vector.len() == self.dims,
            "a vector of {} values, where the store keeps {}",
            vector.len(),
            self.dims
        );
        ensure!(
            vector.iter().all(|x| x.is_finite()),
            "a vector with a value that is not a number"
        );
        let mut row = Vec::with_capacity(self.row_bytes());
        self.kind.encode(vector, &mut row);
        Ok(row.into_boxed_slice())
    }

    /// Each of `files` (its key, and its rows' names and rows) in place of
    /// every row held of it; of a file given twice, the last. Its rows
    /// written are found first, by halving names, and only then do they
    /// die and the rows given take their place.
    ///
    /// # Errors
    /// A read of a segment that fails: nothing changed then.
    fn put(&mut self, files: Vec<(Vec<u8>, Vec<(Vec<u8>, Box<[u8]>)>)>) -> Result<()> {
        let mut seen = HashSet::with_capacity(files.len());
        let mut files: Vec<_> = files
            .into_iter()
            .rev()
            .filter(|(key, _)| seen.insert(key.clone()))
            .collect();
        drop(seen);
        files.reverse();
        let runs = self.written_runs(files.iter().map(|(key, _)| key.as_slice()))?;
        self.place(files, runs);
        Ok(())
    }

    /// The runs of the files of `keys` in the segments written (each
    /// segment's place and rows), dead or not.
    ///
    /// # Errors
    /// A read of a segment that fails.
    fn written_runs<'k>(
        &mut self,
        keys: impl Iterator<Item = &'k [u8]>,
    ) -> Result<Vec<(usize, Range<u32>)>> {
        let mut files = Files::default();
        let mut runs = Vec::new();
        for key in keys {
            let hash = bloom_hash(key);
            for i in 0..self.segments.len() {
                if !self.may_hold(i, hash, &mut files) {
                    continue;
                }
                let file = files.get(self, i)?;
                if let Some(rows) = self.run_of(i, file, key)? {
                    runs.push((i, rows));
                }
            }
        }
        Ok(runs)
    }

    /// Whether segment `i` may hold a live row of the key or the folder
    /// `hash` is of: it is not left out, some of its rows live, and its
    /// filter (read the first time) has it.
    fn may_hold(&mut self, i: usize, hash: (u64, u64), files: &mut Files) -> bool {
        !self.segments[i].is_damaged()
            && self.segments[i].live_rows() > 0
            && self.load_bloom(i, files).is_none_or(|b| bloom_has(b, hash))
    }

    /// `runs` dead (each a segment's place and rows), then each of `files`
    /// (unique) in place of its rows added, then its rows added.
    fn place(
        &mut self,
        files: Vec<(Vec<u8>, Vec<(Vec<u8>, Box<[u8]>)>)>,
        runs: Vec<(usize, Range<u32>)>,
    ) {
        self.kill_runs(runs);
        let replaced: HashSet<&[u8]> = files
            .iter()
            .map(|(key, _)| key.as_slice())
            .filter(|key| self.pending_files.contains_key(*key))
            .collect();
        if !replaced.is_empty() {
            self.pending
                .retain(|p| !replaced.contains(file_key(&p.name)));
            drop(replaced);
            self.reindex_pending();
        }
        for (key, rows) in files {
            let mut added = 0;
            for (name, row) in rows {
                let name = name.into_boxed_slice();
                if let Some(&at) = self.pending_at.get(&name) {
                    self.pending[at].row = row;
                } else {
                    self.pending_at.insert(name.clone(), self.pending.len());
                    self.pending.push(Pending { name, row });
                    added += 1;
                }
            }
            if added > 0 {
                *self
                    .pending_files
                    .entry(key.into_boxed_slice())
                    .or_default() += added;
            }
        }
    }

    /// Rows of segments written dead: each a segment's place and rows.
    fn kill_runs(&mut self, runs: Vec<(usize, Range<u32>)>) {
        for (i, rows) in runs {
            let segment = &mut self.segments[i];
            let killed = kill(&mut segment.dead, rows.start, rows.end);
            segment.dead_rows += killed;
            self.changed |= killed > 0;
        }
    }

    /// The maps of the rows added made again from them.
    fn reindex_pending(&mut self) {
        self.pending_at = self
            .pending
            .iter()
            .enumerate()
            .map(|(i, p)| (p.name.clone(), i))
            .collect();
        self.pending_files.clear();
        for p in &self.pending {
            *self
                .pending_files
                .entry(file_key(&p.name).into())
                .or_default() += 1;
        }
    }

    /// Let go of `paths` (under the root: a file, or a folder and what is
    /// below it; the root itself, an empty path, is every row): their rows
    /// die at once, durably from the next [`flush`](Store::flush). Paths
    /// not under the root are passed over. Their rows written are found
    /// first, by halving names, and the rows added looked through once,
    /// whatever the paths.
    ///
    /// # Errors
    /// A read of a segment that fails: nothing is let go of then.
    pub fn forget(&mut self, paths: &[PathBuf]) -> Result<()> {
        let gone = self.find_gone(paths)?;
        self.let_go(gone);
        Ok(())
    }

    /// What letting go of `paths` kills, found and not killed yet.
    ///
    /// # Errors
    /// A read of a segment that fails.
    fn find_gone(&mut self, paths: &[PathBuf]) -> Result<Gone> {
        let mut files = Files::default();
        let mut gone = Gone::default();
        for path in paths {
            let Some(key) = key_of(path).filter(|key| !key.contains(&0)) else {
                continue;
            };
            if key.is_empty() {
                return Ok(Gone {
                    all: true,
                    ..Gone::default()
                });
            }
            let under = Under::at(key);
            gone.runs
                .extend(self.written_runs(std::iter::once(under.key.as_slice()))?);
            let hash = bloom_hash(&under.below);
            for i in 0..self.segments.len() {
                if !self.may_hold(i, hash, &mut files) {
                    continue;
                }
                let file = files.get(self, i)?;
                let from = self.lower_bound(i, file, &under.below)?;
                let to = self.lower_bound(i, file, &under.after)?;
                if from < to {
                    gone.runs.push((i, from..to));
                }
            }
            gone.keys.insert(under.key);
            gone.belows.insert(under.below);
        }
        Ok(gone)
    }

    /// What was found gone, dead: in the segments written, and among the
    /// rows added (looked through once).
    fn let_go(&mut self, gone: Gone) {
        if gone.all {
            for segment in &mut self.segments {
                segment.dead_rows += kill(&mut segment.dead, 0, segment.rows);
            }
            self.pending.clear();
            self.reindex_pending();
            self.changed = true;
            return;
        }
        self.kill_runs(gone.runs);
        if gone.keys.is_empty() || self.pending.is_empty() {
            return;
        }
        let before = self.pending.len();
        self.pending.retain(|p| {
            let key = file_key(&p.name);
            // The file itself, or a folder above it.
            let gone = gone.keys.contains(key)
                || key
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| **b == b'/')
                    .any(|(at, _)| gone.belows.contains(&key[..=at]));
            !gone
        });
        if self.pending.len() != before {
            self.reindex_pending();
        }
    }

    /// The rows of the file of `key` in segment `i`, dead or not: one run,
    /// its rows' names being in order; `None` where it has none.
    fn run_of(&self, i: usize, file: &File, key: &[u8]) -> Result<Option<Range<u32>>> {
        let rows = self.segments[i].rows;
        let from = self.lower_bound(i, file, key)?;
        if from >= rows || *file_key(&self.key_at(i, file, from)?) != *key {
            return Ok(None);
        }
        // Its end, galloping: one row more for a file of one row.
        let (mut lo, mut step) = (from + 1, 1u32);
        let mut hi = loop {
            let probe = from.saturating_add(step);
            if probe >= rows {
                break rows;
            }
            if *file_key(&self.key_at(i, file, probe)?) != *key {
                break probe;
            }
            lo = probe + 1;
            step = step.saturating_mul(2);
        };
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if *file_key(&self.key_at(i, file, mid)?) == *key {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        Ok(Some(from..lo))
    }

    /// The filter of segment `i`, read and checked the first time; `None`
    /// where it cannot be read. One found damaged is kept as a filter that
    /// may hold every path: each is then looked for in the segment by
    /// halving its names, slower and never wrong.
    fn load_bloom(&mut self, i: usize, files: &mut Files) -> Option<&[u64]> {
        if self.segments[i].bloom.is_none() {
            let segment = &self.segments[i];
            let shape = segment.shape?;
            let at = Parts::of(segment.rows, self.row_bytes(), shape.names_len)?.bloom;
            let mut bytes = vec![0u8; usize::try_from(shape.bloom_words * 8).ok()?];
            read_exact_at(files.get(self, i).ok()?, &mut bytes, at).ok()?;
            let words = if *blake3::hash(&bytes).as_bytes() == shape.bloom_hash {
                bytes
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .map(|w| u64::from_le_bytes(*w))
                    .collect()
            } else {
                tracing::info!(
                    segment = %self.segment_path(segment.number).display(),
                    "a segment's filter is damaged: its names are looked through"
                );
                vec![u64::MAX; bytes.len() / 8]
            };
            self.segments[i].bloom = Some(words);
        }
        self.segments[i].bloom.as_deref()
    }

    /// The name of row `row` of segment `i`.
    fn key_at(&self, i: usize, file: &File, row: u32) -> Result<Vec<u8>> {
        let segment = &self.segments[i];
        let shape = segment.shape.context("a segment left out")?;
        let names = names_at(segment.rows, self.row_bytes());
        let mut ends = [0u8; 16];
        read_exact_at(
            file,
            &mut ends,
            names + shape.names_len + 8 * u64::from(row),
        )?;
        let (start, end) = ends.split_at(8);
        let start = u64::from_le_bytes(start.try_into()?);
        let end = u64::from_le_bytes(end.try_into()?);
        ensure!(
            start <= end && end <= shape.names_len,
            "a segment's offsets are damaged"
        );
        let mut key = vec![0u8; usize::try_from(end - start)?];
        read_exact_at(file, &mut key, names + start)?;
        Ok(key)
    }

    /// The first row of segment `i` whose name is not before `key`.
    fn lower_bound(&self, i: usize, file: &File, key: &[u8]) -> Result<u32> {
        let (mut lo, mut hi) = (0u32, self.segments[i].rows);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if *self.key_at(i, file, mid)? < *key {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        Ok(lo)
    }

    /// Write the rows added since the last flush as a new segment, and the
    /// list (also where only rows died, or where there is none yet), each
    /// beside its place and then in it; remove what was let go of.
    ///
    /// # Errors
    /// A write that fails: the rows added stay added, the list as it was.
    pub fn flush(&mut self) -> Result<()> {
        if !self.pending.is_empty() {
            std::fs::create_dir_all(&self.folder)?;
            self.pending.sort_unstable_by(|a, b| a.name.cmp(&b.name));
            self.reindex_pending();
            let number = self.next;
            let form = self.form();
            let mut writer = Writer::new(&form, self.pending.len())?;
            for p in &self.pending {
                writer.push(&p.name, &p.row)?;
            }
            let segment = writer.finish(&form)?.place(&self.folder, number)?;
            self.written += segment.file_bytes;
            self.next = number + 1;
            self.segments.push(segment);
            self.pending.clear();
            self.reindex_pending();
            self.changed = true;
        }
        if self.changed || !self.listed {
            self.write_list()?;
        }
        self.remove_dropped();
        Ok(())
    }

    fn write_list(&mut self) -> Result<()> {
        std::fs::create_dir_all(&self.folder)?;
        let bytes = encode_list(self);
        let mut tmp = tempfile::Builder::new()
            .prefix(STAGED)
            .tempfile_in(&self.folder)?;
        tmp.write_all(&bytes)?;
        skwir_core::fs::file::take_place(tmp, &self.folder.join(LIST))?;
        self.written += bytes.len() as u64;
        self.stamp = bytes.last_chunk::<32>().copied();
        self.listed = true;
        self.changed = false;
        Ok(())
    }

    /// Remove the files let go of; one that cannot be removed now (open
    /// elsewhere, on Windows) is tried again at the next write.
    fn remove_dropped(&mut self) {
        self.dropped
            .retain(|path| match std::fs::remove_file(path) {
                Ok(()) => false,
                Err(e) => e.kind() != io::ErrorKind::NotFound,
            });
    }

    /// Whether [`merge`](Store::merge) has something to do.
    pub fn merge_due(&self) -> bool {
        self.merge_group().is_some()
    }

    /// Merge `width` segments of a tier at a time in place of
    /// [`MERGE_WIDTH`]: for a measurement of what each width writes.
    #[doc(hidden)]
    pub fn merge_width(&mut self, width: usize) {
        self.width = width.max(2);
    }

    /// Read `blocks` blocks a slice of a search in place of
    /// [`SLICE_BLOCKS`] (`usize::MAX`: a segment a slice): for a
    /// measurement of what a slice costs.
    #[doc(hidden)]
    pub fn slice_blocks(&mut self, blocks: usize) {
        self.slice_blocks = blocks.max(1);
    }

    /// Score `int8` rows by the portable code even where the processor has
    /// AVX2: for a measurement of what AVX2 gains.
    #[doc(hidden)]
    pub fn portable(&mut self, portable: bool) {
        self.scoring = if portable {
            Scoring::Portable
        } else {
            Scoring::Widest
        };
    }

    /// The code that scores its rows: `avx2` for `int8` rows where the
    /// processor has it (`x86_64` alone) and the store is not held to the
    /// portable code, `portable` otherwise. For a measurement.
    #[doc(hidden)]
    pub fn kernel(&self) -> &'static str {
        if self.kind == Kind::Int8 && self.scoring == Scoring::Widest && has_avx2() {
            "avx2"
        } else {
            "portable"
        }
    }

    /// The segments to merge into one now (their indexes, ascending), never
    /// one left out: one whose rows all died (let go of, unread); where
    /// dead rows pass a tenth of all, every segment holding some, written
    /// again without them; the smallest tier holding [`MERGE_WIDTH`]
    /// segments, its smallest that many; past [`MAX_SEGMENTS`], the
    /// smallest that many whatever their tiers.
    fn merge_group(&self) -> Option<Vec<usize>> {
        let healthy: Vec<usize> = (0..self.segments.len())
            .filter(|&i| !self.segments[i].is_damaged())
            .collect();
        if let Some(&i) = healthy.iter().find(|&&i| self.segments[i].live_rows() == 0) {
            return Some(vec![i]);
        }
        let rows: u64 = healthy
            .iter()
            .map(|&i| u64::from(self.segments[i].rows))
            .sum();
        let dead: u64 = healthy
            .iter()
            .map(|&i| u64::from(self.segments[i].dead_rows))
            .sum();
        if dead * 10 > rows {
            return Some(
                healthy
                    .into_iter()
                    .filter(|&i| self.segments[i].dead_rows > 0)
                    .collect(),
            );
        }
        let width = self.width;
        let tier = |rows: u32| {
            let (mut tier, mut rows) = (0u32, rows as usize);
            while rows >= width {
                rows /= width;
                tier += 1;
            }
            tier
        };
        let mut by_size: Vec<(u32, u32, usize)> = healthy
            .iter()
            .map(|&i| {
                let live = self.segments[i].live_rows();
                (tier(live), live, i)
            })
            .collect();
        by_size.sort_unstable();
        let mut group: Option<Vec<usize>> = by_size
            .chunk_by(|a, b| a.0 == b.0)
            .find(|same| same.len() >= width)
            .map(|same| same[..width].iter().map(|&(_, _, i)| i).collect());
        if group.is_none() && by_size.len() > MAX_SEGMENTS {
            group = Some(by_size[..width].iter().map(|&(_, _, i)| i).collect());
        }
        group.map(|mut group| {
            group.sort_unstable();
            group
        })
    }

    /// Merge segments while some are due ([`merge_due`](Store::merge_due)):
    /// the rows added are flushed first, then the live rows of the
    /// segments chosen are written into a new one, read a block of each at
    /// a time, and the list names it in their place. Whether it merged.
    /// For a caller that holds the store alone; one that shares it under a
    /// lock merges apart from it ([`merge_apart`](Store::merge_apart)).
    ///
    /// # Errors
    /// A read or a write that fails, a segment found damaged (left out
    /// from then on), or `cancel` ([`Cancelled`]): the segments stay as
    /// they were.
    pub fn merge(&mut self, cancel: &CancelToken) -> Result<bool> {
        let mut merged = false;
        for _ in 0..MERGE_ROUNDS {
            let Some(job) = self.merge_job()? else {
                break;
            };
            let done = job.run(cancel)?;
            if !self.merged(done)? {
                break;
            }
            merged = true;
        }
        Ok(merged)
    }

    /// Merge what is due as [`merge`](Store::merge) does, the store taken
    /// from `lock` (`None`: let go of, the merge ends) only to choose what
    /// it merges and to put each new segment in place: a merge's reads and
    /// writes are made without it, and searches, rows added and rows
    /// forgotten go on meanwhile. Whether it merged.
    ///
    /// # Errors
    /// As [`merge`](Store::merge). A store cleared meanwhile, or opened
    /// again, or whose segments merged were merged or let go of by
    /// another, is no error: the merge's segment goes, and what is due is
    /// merged at the next call.
    pub fn merge_apart<G>(lock: impl Fn() -> Option<G>, cancel: &CancelToken) -> Result<bool>
    where
        G: DerefMut<Target = Store>,
    {
        let mut merged = false;
        for _ in 0..MERGE_ROUNDS {
            let job = {
                let Some(mut store) = lock() else {
                    break;
                };
                let Some(job) = store.merge_job()? else {
                    break;
                };
                job
            };
            let done = job.run(cancel)?;
            let Some(mut store) = lock() else {
                break;
            };
            if cancel.is_cancelled() {
                return Err(Cancelled.into());
            }
            if !store.merged(done)? {
                break;
            }
            merged = true;
        }
        Ok(merged)
    }

    /// The rows added flushed, and the segments to merge into one now, if
    /// any, taken: what [`MergeJob::run`] reads and writes without the
    /// store, and [`merged`](Store::merged) puts in place.
    ///
    /// # Errors
    /// A write of the flush that fails.
    pub fn merge_job(&mut self) -> Result<Option<MergeJob>> {
        self.flush()?;
        let Some(group) = self.merge_group() else {
            return Ok(None);
        };
        let sources = group
            .iter()
            .map(|&i| {
                let segment = &self.segments[i];
                Ok(Taken {
                    number: segment.number,
                    rows: segment.rows,
                    dead: segment.dead.clone(),
                    shape: segment.shape.context("a segment left out")?,
                    verifying: !segment.verified.load(Atomic::Relaxed),
                })
            })
            .collect::<Result<Vec<Taken>>>()?;
        let live = group
            .iter()
            .map(|&i| u64::from(self.segments[i].live_rows()))
            .sum();
        Ok(Some(MergeJob {
            store: self.id,
            form: self.form(),
            sources,
            live,
        }))
    }

    /// The segment a merge taken from this store wrote, put in place of
    /// those it merged, and the list written: the rows that died in them
    /// since the merge was taken (forgotten, added again) die in it, and
    /// the rows added since stay added. Whether it was put in place: not
    /// where the merge was taken from another store, or one of its
    /// segments is no longer here (the store cleared, the segment merged
    /// by another); its file goes then.
    ///
    /// # Errors
    /// A segment the merge found damaged (left out from then on, as one
    /// found so meanwhile), or a write that fails: the segments stay as
    /// they were.
    pub fn merged(&mut self, merged: Merged) -> Result<bool> {
        let Merged {
            store,
            staged,
            sources,
        } = merged;
        if store != self.id {
            return Ok(false);
        }
        let mut at = Vec::with_capacity(sources.len());
        for source in &sources {
            match self
                .segments
                .binary_search_by_key(&source.number, |s| s.number)
            {
                Ok(i) => at.push(i),
                Err(_) => return Ok(false),
            }
        }
        if let Some(staged) = &staged {
            self.written += staged.segment.file_bytes;
        }
        let mut damaged = false;
        for (source, &i) in sources.iter().zip(&at) {
            let segment = &self.segments[i];
            if source.whole {
                segment.verified.store(true, Atomic::Relaxed);
            } else {
                tracing::info!(
                    segment = segment.number,
                    folder = %self.folder.display(),
                    "a segment of vectors is damaged: left out"
                );
                segment.damaged.store(true, Atomic::Relaxed);
            }
            damaged |= segment.is_damaged();
        }
        if damaged {
            bail!("a segment of vectors is damaged");
        }
        let mut segment = None;
        if let Some(mut staged) = staged {
            let mut died = Vec::new();
            for (source, &i) in sources.iter().zip(&at) {
                for (from, to) in died_since(&self.segments[i].dead, &source.dead) {
                    died.extend(
                        source.places[from as usize..to as usize]
                            .iter()
                            .copied()
                            .filter(|&row| row != u32::MAX),
                    );
                }
            }
            died.sort_unstable();
            let fresh = &mut staged.segment;
            for run in died.chunk_by(|a, b| a + 1 == *b) {
                fresh.dead_rows += kill(&mut fresh.dead, run[0], run[run.len() - 1] + 1);
            }
            if fresh.live_rows() > 0 {
                let number = self.next;
                segment = Some(staged.place(&self.folder, number)?);
                self.next = number + 1;
            }
        }
        at.sort_unstable_by(|a, b| b.cmp(a));
        for i in at {
            let old = self.segments.remove(i);
            self.dropped.push(self.segment_path(old.number));
        }
        if let Some(segment) = segment {
            // The latest number: after every other.
            self.segments.push(segment);
        }
        self.changed = true;
        self.write_list()?;
        self.remove_dropped();
        Ok(true)
    }

    /// The `k` files whose rows score highest against `query` (their dot
    /// product), highest first, each at its best row's score, with their
    /// paths under the root: every live row compared, exactly, in slices
    /// that the calling thread and the idle workers of its pool share (see
    /// the module's doc). A segment found damaged as it is read is left
    /// out of the answer. [`nearest`](Store::nearest) with the root, its
    /// passages' ranges left out.
    ///
    /// # Errors
    /// A query not of the store's dimension, a read that fails (a segment
    /// merged away by another store: open it again), or `cancel`, looked
    /// at between slices and between blocks ([`Cancelled`]).
    pub fn search(
        &self,
        query: &[f32],
        k: usize,
        cancel: &CancelToken,
    ) -> Result<Vec<(PathBuf, f32)>> {
        Ok(self
            .search_under(query, k, None, cancel)?
            .into_iter()
            .map(|n| (n.path, n.score))
            .collect())
    }

    /// The `k` best files at `below` (a path under the root: a file, or a
    /// folder) and under it, as [`search`](Store::search) has them: its
    /// answer with only those files, in its order, ties included. In one
    /// pass: rows are in the order of their names in each segment, so
    /// those under a folder are one range there, found by halving its
    /// names, and only the slices that hold them are read, where the
    /// segment is checked already; one not checked yet is read whole, to
    /// check it, where it holds some of them. The root (an empty path) is
    /// every file.
    ///
    /// # Errors
    /// As [`search`](Store::search), and a path that is not under the root
    /// (absolute, or with `..`).
    pub fn search_below(
        &self,
        query: &[f32],
        k: usize,
        below: &Path,
        cancel: &CancelToken,
    ) -> Result<Vec<(PathBuf, f32)>> {
        Ok(self
            .nearest(query, k, below, cancel)?
            .into_iter()
            .map(|n| (n.path, n.score))
            .collect())
    }

    /// The `k` best files at `below` and under it, as
    /// [`search_below`](Store::search_below) has them, each with the range
    /// of its best row's passage in its text, where its rows are passages
    /// ([`add_files`](Store::add_files)).
    ///
    /// # Errors
    /// As [`search_below`](Store::search_below).
    pub fn nearest(
        &self,
        query: &[f32],
        k: usize,
        below: &Path,
        cancel: &CancelToken,
    ) -> Result<Vec<Nearest>> {
        let under = Under::of(below)?;
        self.search_under(query, k, under.as_ref(), cancel)
    }

    /// The paths of the live files at `below` (a path under the root) and
    /// under it, written and added, each once, in the order the store
    /// keeps them (by the bytes of their components joined by `/`,
    /// whatever the system's separator), each made of its components (the
    /// system's separator between them): what a folder moved held, to be
    /// read again where it went. Only names are read, those of the rows
    /// there. The root (an empty path) is every file.
    ///
    /// # Errors
    /// A path that is not under the root (absolute, or with `..`), a read
    /// of a segment that fails.
    pub fn paths_below(&self, below: &Path) -> Result<Vec<PathBuf>> {
        let under = Under::of(below)?;
        let mut keys = Vec::new();
        for (i, segment) in self.segments.iter().enumerate() {
            if segment.is_damaged() || segment.live_rows() == 0 {
                continue;
            }
            let file = skwir_core::fs::file::open_regular(&self.segment_path(segment.number))?;
            let ranges = match &under {
                Some(under) => self.rows_under(i, &file, under)?,
                None => [0..segment.rows, 0..0],
            };
            for range in ranges {
                self.live_files(i, &file, range, &mut keys)?;
            }
        }
        keys.extend(
            self.pending
                .iter()
                .map(|p| file_key(&p.name))
                .filter(|key| under.as_ref().is_none_or(|u| u.holds(key)))
                .map(<[u8]>::to_vec),
        );
        keys.sort_unstable();
        keys.dedup();
        Ok(keys.iter().map(|key| path_of(key)).collect())
    }

    /// The keys of the files of the live rows `range` of segment `i`, each
    /// once, added to `keys`.
    fn live_files(
        &self,
        i: usize,
        file: &File,
        range: Range<u32>,
        keys: &mut Vec<Vec<u8>>,
    ) -> Result<()> {
        self.each_live(i, file, range, false, &mut |name, _| {
            let key = file_key(name);
            // A file's rows are one run.
            if keys.last().is_none_or(|last| **last != *key) {
                keys.push(key.to_vec());
            }
        })
    }

    /// `each` called with the name of every live row `range` of segment
    /// `i`, in order, and its row where `rows` (else nothing), its names
    /// (and vectors) read in order a buffer at a time.
    ///
    /// # Errors
    /// A read that fails, offsets found otherwise than written.
    fn each_live(
        &self,
        i: usize,
        file: &File,
        range: Range<u32>,
        rows: bool,
        each: &mut dyn FnMut(&[u8], &[u8]),
    ) -> Result<()> {
        let segment = &self.segments[i];
        if range.is_empty() || all_dead(&segment.dead, range.start, range.end) {
            return Ok(());
        }
        let shape = segment.shape.context("a segment left out")?;
        let row_bytes = self.row_bytes();
        let names = names_at(segment.rows, row_bytes);
        let offsets = names + shape.names_len;
        let mut first = [0u8; 8];
        read_exact_at(file, &mut first, offsets + 8 * u64::from(range.start))?;
        let mut start = u64::from_le_bytes(first);
        ensure!(start <= shape.names_len, "a segment's offsets are damaged");
        let mut ends = Stream::new(
            offsets + 8 * (u64::from(range.start) + 1),
            offsets + 8 * (u64::from(range.end) + 1),
            STREAM,
            false,
        );
        let mut text = Stream::new(names + start, offsets, STREAM, false);
        let mut vectors = Stream::new(
            names_at(range.start, row_bytes),
            names_at(range.end, row_bytes),
            STREAM,
            false,
        );
        let (mut end, mut name, mut row_read) = (Vec::new(), Vec::new(), Vec::new());
        let dead = &segment.dead;
        let mut d = dead.partition_point(|&(_, e)| e <= range.start);
        for row in range {
            ends.take(file, 8, &mut end)?;
            let to = u64::from_le_bytes(end[..].try_into()?);
            ensure!(
                start <= to && to <= shape.names_len,
                "a segment's offsets are damaged"
            );
            text.take(file, usize::try_from(to - start)?, &mut name)?;
            start = to;
            if rows {
                vectors.take(file, row_bytes, &mut row_read)?;
            }
            while d < dead.len() && dead[d].1 <= row {
                d += 1;
            }
            if dead.get(d).is_none_or(|&(s, _)| s > row) {
                each(&name, &row_read);
            }
        }
        Ok(())
    }

    /// The rows of segment `i` at `under`'s path and below it, dead or
    /// not, as two ranges: those of the file of its own name (one run),
    /// then those below it, the rows being in the order of their names;
    /// empty where there are none. A filter read already passes over a
    /// segment that holds neither; none is read here.
    fn rows_under(&self, i: usize, file: &File, under: &Under) -> Result<[Range<u32>; 2]> {
        let segment = &self.segments[i];
        let (own, below) = match &segment.bloom {
            Some(bloom) => (
                bloom_has(bloom, bloom_hash(&under.key)),
                bloom_has(bloom, bloom_hash(&under.below)),
            ),
            None => (true, true),
        };
        let mut rows = [0..0, 0..0];
        if own && let Some(run) = self.run_of(i, file, &under.key)? {
            rows[0] = run;
        }
        if below {
            let from = self.lower_bound(i, file, &under.below)?;
            let to = self.lower_bound(i, file, &under.after)?;
            rows[1] = from..to;
        }
        Ok(rows)
    }

    /// The live rows of the file at `path` (under the root), written and
    /// added, in the order of their passages: each its passage's range in
    /// the file's text (`0..0` for a row that is the file's alone,
    /// [`add`](Store::add)) and its vector as kept (an `int8` value its
    /// row's scale times its byte). The vectors of a segment that holds
    /// some are read whole first where they were not checked yet.
    ///
    /// # Errors
    /// A path that is not a file's under the root, a read that fails, a
    /// segment found damaged (left out from then on).
    pub fn rows_of(&self, path: &Path) -> Result<Vec<(Range<u32>, Vec<f32>)>> {
        let key = key_under(path)?;
        let mut rows = Vec::new();
        self.each_row(&Under::at(key.clone()), true, |name, row| {
            rows.push((range_of(name).unwrap_or(0..0), self.kind.decode(row)));
        })?;
        rows.sort_by_key(|(range, _)| (range.start, range.end));
        Ok(rows)
    }

    /// Move every live row at `from` (a path under the root: a file, or a
    /// folder and what is below it) to `to`, as a file or a folder renamed
    /// does: each keeps its bytes, its passage's range and its vector as
    /// kept, under its new name, and takes the place of what was held
    /// there; the rows at `from` die. Nothing is embedded again: what a
    /// passage of a text says does not change with its file's name. The
    /// vectors of a segment that holds some are read whole first where
    /// they were not checked yet; the rows moved are held in memory
    /// meanwhile. The rows moved, counted.
    ///
    /// From where nothing is held, nothing changes, what is at `to`
    /// included: a move told again as a store opens again
    /// (`vectors::Vectors`) finds what another Skwir read at `to` since,
    /// which stays; what a plan put in another's place is told gone first
    /// (a Replace trashes what was there, `op::clash`).
    ///
    /// # Errors
    /// A path that is not a file's under the root, a read that fails (the
    /// rows stay where they were), a segment found damaged.
    pub fn move_rows(&mut self, from: &Path, to: &Path) -> Result<u64> {
        let (from_key, to_key) = (key_under(from)?, key_under(to)?);
        if from_key == to_key {
            return Ok(0);
        }
        let mut moved: BTreeMap<Vec<u8>, Vec<(Vec<u8>, Box<[u8]>)>> = BTreeMap::new();
        self.each_row(&Under::at(from_key.clone()), false, |name, row| {
            let mut renamed = to_key.clone();
            renamed.extend_from_slice(&name[from_key.len()..]);
            moved
                .entry(file_key(&renamed).to_vec())
                .or_default()
                .push((renamed, row.into()));
        })?;
        // Found whole before anything dies: a read that fails changes
        // nothing.
        let gone = self.find_gone(&[from.to_owned()])?;
        let runs = self.written_runs(moved.keys().map(Vec::as_slice))?;
        let count = moved.values().map(|rows| rows.len() as u64).sum();
        self.let_go(gone);
        self.place(moved.into_iter().collect(), runs);
        Ok(count)
    }

    /// `each` called with the name and the row of every live row of the
    /// file at `under`'s path and, unless `own` alone, below it, written
    /// (the vectors of its segment checked first) and added.
    ///
    /// # Errors
    /// A read that fails, a segment found damaged.
    fn each_row(&self, under: &Under, own: bool, mut each: impl FnMut(&[u8], &[u8])) -> Result<()> {
        for (i, segment) in self.segments.iter().enumerate() {
            if segment.is_damaged() || segment.live_rows() == 0 {
                continue;
            }
            let file = skwir_core::fs::file::open_regular(&self.segment_path(segment.number))?;
            let mut ranges = self.rows_under(i, &file, under)?;
            if own {
                ranges[1] = 0..0;
            }
            if ranges
                .iter()
                .all(|r| r.is_empty() || all_dead(&segment.dead, r.start, r.end))
            {
                continue;
            }
            self.check_vectors(i, &file)?;
            for range in ranges {
                self.each_live(i, &file, range, true, &mut each)?;
            }
        }
        for p in &self.pending {
            let key = file_key(&p.name);
            if *key == *under.key || (!own && key.starts_with(&under.below)) {
                each(&p.name, &p.row);
            }
        }
        Ok(())
    }

    /// The vectors of segment `i` read whole and checked, where they were
    /// not yet.
    ///
    /// # Errors
    /// A read that fails, or vectors found otherwise than written (the
    /// segment left out from then on).
    fn check_vectors(&self, i: usize, file: &File) -> Result<()> {
        let segment = &self.segments[i];
        if segment.verified.load(Atomic::Relaxed) {
            return Ok(());
        }
        let shape = segment.shape.context("a segment left out")?;
        let row_bytes = self.row_bytes();
        let block = block_rows(row_bytes) as usize * row_bytes;
        let mut hasher = BlocksHash::new(block);
        let mut buf = vec![0u8; block];
        let (mut at, end) = (HEADER as u64, names_at(segment.rows, row_bytes));
        while at < end {
            let n = (end - at).min(block as u64) as usize;
            read_exact_at(file, &mut buf[..n], at)?;
            hasher.update(&buf[..n]);
            at += n as u64;
        }
        if hasher.finalize() == shape.vectors_hash {
            segment.verified.store(true, Atomic::Relaxed);
            Ok(())
        } else {
            tracing::info!(
                segment = segment.number,
                folder = %self.folder.display(),
                "a segment of vectors is damaged: left out"
            );
            segment.damaged.store(true, Atomic::Relaxed);
            bail!("a segment of vectors is damaged")
        }
    }

    /// The `k` best files, of every file or of those at `under` and below
    /// it.
    fn search_under(
        &self,
        query: &[f32],
        k: usize,
        under: Option<&Under>,
        cancel: &CancelToken,
    ) -> Result<Vec<Nearest>> {
        ensure!(
            query.len() == self.dims,
            "a query of {} values, where the store keeps {}",
            query.len(),
            self.dims
        );
        ensure!(
            query.iter().all(|x| x.is_finite()),
            "a query with a value that is not a number"
        );
        if k == 0 {
            return Ok(Vec::new());
        }
        let plan = Arc::new(self.plan(query, k, under)?);
        let ran = {
            let (shared, token) = (Arc::clone(&plan), cancel.clone());
            // Asked by someone who waits for its answer: before what the
            // pool does unasked.
            scheduler::share(plan.slices.len(), Priority::Visible, cancel, move |s| {
                let found = shared.slice(s, &token);
                *shared.found[s].lock() = Some(found);
            })
        };
        if !ran {
            return Err(Cancelled.into());
        }
        let mut top = Top::new(k, usize::MAX);
        for read in &plan.reads {
            let mut hasher = read.verifying.then(blake3::Hasher::new);
            let mut hits = Vec::new();
            for s in read.slices.clone() {
                let found = plan.found[s]
                    .lock()
                    .take()
                    .context("a slice of a search ended without its answer")??;
                if let Some(hasher) = &mut hasher {
                    for block in &found.blocks {
                        hasher.update(block);
                    }
                }
                hits.extend(found.hits);
            }
            let segment = &self.segments[read.at];
            if let Some(hasher) = hasher {
                if *hasher.finalize().as_bytes() == read.vectors_hash {
                    segment.verified.store(true, Atomic::Relaxed);
                } else {
                    tracing::info!(
                        segment = segment.number,
                        folder = %self.folder.display(),
                        "a segment of vectors is damaged: left out"
                    );
                    segment.damaged.store(true, Atomic::Relaxed);
                    continue;
                }
            }
            // A segment's best are kept apart until it is found whole.
            for hit in hits {
                top.offer(hit);
            }
        }
        self.offer_added(query, under, &mut top);
        let mut hits = top.into_hits();
        hits.sort_unstable_by(|a, b| b.cmp(a));
        let mut out = Vec::with_capacity(hits.len());
        let mut seen: HashSet<Vec<u8>> = HashSet::with_capacity(hits.len());
        for hit in hits {
            let name = if hit.segment == self.next {
                self.pending[hit.row as usize].name.to_vec()
            } else {
                // The segments are read in the order of their numbers.
                let read = plan
                    .reads
                    .binary_search_by_key(&hit.segment, |r| r.number)
                    .ok()
                    .map(|r| &plan.reads[r])
                    .context("a segment not read")?;
                self.key_at(read.at, &read.file, hit.row)?
            };
            let key = file_key(&name);
            // A file's live rows are in one place, its best once.
            let first = seen.insert(key.to_vec());
            debug_assert!(first, "a file's rows found in two places");
            if first {
                out.push(Nearest {
                    path: path_of(key),
                    score: hit.score,
                    range: range_of(&name),
                });
            }
        }
        Ok(out)
    }

    /// The best row of each file of the rows added (at `under` and below
    /// it), offered to `top`.
    fn offer_added(&self, query: &[f32], under: Option<&Under>, top: &mut Top) {
        let hit = |i: usize, p: &Pending| Hit {
            score: score(self.kind, &p.row, query),
            segment: self.next,
            row: i as u32,
        };
        let there = |p: &Pending| under.is_none_or(|u| u.holds(file_key(&p.name)));
        if self.pending_files.len() == self.pending.len() {
            // Each row a file's alone.
            for (i, p) in self.pending.iter().enumerate() {
                if there(p) {
                    top.offer(hit(i, p));
                }
            }
            return;
        }
        let mut best: HashMap<&[u8], Hit> = HashMap::with_capacity(self.pending_files.len());
        for (i, p) in self.pending.iter().enumerate() {
            if !there(p) {
                continue;
            }
            let hit = hit(i, p);
            best.entry(file_key(&p.name))
                .and_modify(|b| *b = (*b).max(hit))
                .or_insert(hit);
        }
        for hit in best.into_values() {
            top.offer(hit);
        }
    }

    /// What a search of the `k` best against `query` reads: every segment
    /// whole and found as written, its file opened, cut in slices of
    /// [`slice_blocks`](Store::slice_blocks) blocks, those whose rows all
    /// died left out once the segment is checked. Below a path (`under`),
    /// a segment that holds none of its rows is left out, and the rows of
    /// the others elsewhere are passed over as the dead are: whole files,
    /// as the dead are.
    ///
    /// # Errors
    /// A segment's file that cannot be opened, or its names read.
    fn plan(&self, query: &[f32], k: usize, under: Option<&Under>) -> Result<Plan> {
        let row_bytes = self.row_bytes();
        let block_rows = block_rows(row_bytes);
        let slice_rows =
            u32::try_from(u64::from(block_rows).saturating_mul(self.slice_blocks as u64))
                .unwrap_or(u32::MAX);
        let mut reads = Vec::new();
        let mut slices = Vec::new();
        for (at, segment) in self.segments.iter().enumerate() {
            let Some(shape) = segment.shape.filter(|_| !segment.is_damaged()) else {
                continue;
            };
            let verifying = !segment.verified.load(Atomic::Relaxed);
            if !verifying && segment.live_rows() == 0 {
                continue;
            }
            let file = skwir_core::fs::file::open_regular(&self.segment_path(segment.number))?;
            let mut dead = segment.dead.clone();
            if let Some(under) = under {
                let ranges = self.rows_under(at, &file, under)?;
                if ranges.iter().all(Range::is_empty) {
                    continue;
                }
                let mut from = 0;
                for range in ranges.into_iter().filter(|r| !r.is_empty()) {
                    kill(&mut dead, from, range.start);
                    from = range.end;
                }
                kill(&mut dead, from, segment.rows);
            }
            let first = slices.len();
            // From row 0 by whole slices, so that a slice's blocks are the
            // segment's, as hashed.
            let mut from = 0u32;
            while from < segment.rows {
                let to = from.saturating_add(slice_rows).min(segment.rows);
                if verifying || !all_dead(&dead, from, to) {
                    slices.push(Slice {
                        read: reads.len(),
                        from,
                        to,
                    });
                }
                from = to;
            }
            // Where a row is not a file's alone, where its files begin.
            let starts = if shape.files < segment.rows {
                Some(
                    Parts::of(segment.rows, row_bytes, shape.names_len)
                        .context("a segment's parts are not its length")?
                        .starts,
                )
            } else {
                None
            };
            reads.push(SegmentRead {
                at,
                number: segment.number,
                file,
                rows: segment.rows,
                starts,
                dead: dead.into_boxed_slice(),
                verifying,
                vectors_hash: shape.vectors_hash,
                slices: first..slices.len(),
            });
        }
        let found = (0..slices.len()).map(|_| Mutex::new(None)).collect();
        Ok(Plan {
            kind: self.kind,
            #[cfg(target_arch = "x86_64")]
            avx2: self.kernel() == "avx2",
            query: query.into(),
            k,
            row_bytes,
            block_rows,
            reads,
            slices,
            found,
            buffers: Mutex::new(Vec::new()),
        })
    }
}

/// Whether this processor has AVX2 ([`avx2`]): never, but on `x86_64`.
fn has_avx2() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        avx2::detected()
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

/// `int8` rows scored with AVX2's registers, twice as wide as the SSE2
/// every `x86_64` has: the portable code ([`Plan::scan`] with
/// [`dot_int8`]) compiled a second time for them, nothing written by
/// hand, its scores the same to the bit. Only on `x86_64`; every other
/// processor runs the portable code alone.
#[cfg(target_arch = "x86_64")]
mod avx2 {
    use std::sync::OnceLock;

    use anyhow::Result;
    use skwir_core::CancelToken;

    use super::{Found, Plan, dot_int8};

    /// Whether this processor has AVX2: asked once.
    pub(super) fn detected() -> bool {
        static AVX2: OnceLock<bool> = OnceLock::new();
        *AVX2.get_or_init(|| std::arch::is_x86_feature_detected!("avx2"))
    }

    /// Slice `s` of `int8` rows, scanned by the portable code with AVX2's
    /// registers where this processor has them.
    #[allow(unsafe_code)] // Code compiled for AVX2 asks only that the processor has it, which `detected` checks just before.
    pub(super) fn scan_int8(plan: &Plan, s: usize, cancel: &CancelToken) -> Result<Found> {
        if !detected() {
            return plan.scan(s, cancel, |row| dot_int8(row, &plan.query));
        }
        // SAFETY: the processor has AVX2 (`detected`), the one feature
        // `scan_int8_avx2` is compiled for.
        unsafe { scan_int8_avx2(plan, s, cancel) }
    }

    #[target_feature(enable = "avx2")]
    fn scan_int8_avx2(plan: &Plan, s: usize, cancel: &CancelToken) -> Result<Found> {
        plan.scan(s, cancel, |row| dot_int8(row, &plan.query))
    }
}

/// The score of `row` against `query`, kept as `kind` says.
fn score(kind: Kind, row: &[u8], query: &[f32]) -> f32 {
    match kind {
        Kind::F32 => dot_f32(row, query),
        Kind::Int8 => dot_int8(row, query),
    }
}

/// What a search reads, cut in slices, shared by the threads that take
/// them.
struct Plan {
    kind: Kind,
    /// Its `int8` rows are scored by the AVX2 entry ([`avx2`]).
    #[cfg(target_arch = "x86_64")]
    avx2: bool,
    query: Box<[f32]>,
    k: usize,
    row_bytes: usize,
    block_rows: u32,
    /// In the order of their segments' numbers.
    reads: Vec<SegmentRead>,
    /// Each segment's in the order of their rows, one segment's after
    /// another's.
    slices: Vec<Slice>,
    /// What each slice found, once it ran.
    found: Vec<Mutex<Option<Result<Found>>>>,
    /// Buffers of slices read, lent to the next: a thread reading several
    /// slices of a search fills one buffer, whose pages a fresh one of a
    /// megabyte would cost it at each slice (half a millisecond).
    buffers: Mutex<Vec<Vec<u8>>>,
}

/// A buffer of a plan's lent to a slice, given back when it ends.
struct Lent<'a> {
    plan: &'a Plan,
    buf: Vec<u8>,
}

impl Drop for Lent<'_> {
    fn drop(&mut self) {
        self.plan.buffers.lock().push(std::mem::take(&mut self.buf));
    }
}

/// A segment a search reads.
struct SegmentRead {
    /// Its place among the store's segments, and its number.
    at: usize,
    number: u64,
    file: File,
    rows: u32,
    /// Where its starts are in its file, where a row is not a file's
    /// alone: its rows are then scored by file ([`Plan::scan`]).
    starts: Option<u64>,
    /// Its dead rows as the search began: whole files.
    dead: Box<[(u32, u32)]>,
    /// Its vectors are checked as they are read: every block read, those
    /// whose rows all died too.
    verifying: bool,
    vectors_hash: [u8; 32],
    /// Its slices, among the plan's.
    slices: Range<usize>,
}

/// Rows `from..to` of a segment read: from a block's first row.
#[derive(Clone, Copy)]
struct Slice {
    read: usize,
    from: u32,
    to: u32,
}

/// What a slice found: the best row of each of its best `k` files, and the
/// hash of each block it read, in order, where its segment is checked.
struct Found {
    hits: Vec<Hit>,
    blocks: Vec<[u8; 32]>,
}

impl Plan {
    /// Slice `s` read and scored.
    fn slice(&self, s: usize, cancel: &CancelToken) -> Result<Found> {
        #[cfg(test)]
        tests::slice_begins();
        match self.kind {
            Kind::F32 => self.scan(s, cancel, |row| dot_f32(row, &self.query)),
            Kind::Int8 => {
                #[cfg(target_arch = "x86_64")]
                {
                    if self.avx2 {
                        return avx2::scan_int8(self, s, cancel);
                    }
                }
                self.scan(s, cancel, |row| dot_int8(row, &self.query))
            }
        }
    }

    /// Slice `s` read by blocks into one buffer, each live row scored by
    /// `score`, the best `k` files kept, each by its best row. A file's
    /// rows are one run (in the order of their names), scored by the slice
    /// where it begins, to its end, past the slice's where it goes on: a
    /// file is found once, by one slice, and its best row is the best of
    /// those it holds. Where each row is a file's alone (the segment's
    /// files are its rows), its starts are not read. The blocks of the
    /// slice's rows are hashed where its segment is checked, those after
    /// them never (their slice's are). Inlined where it is called, so that
    /// the AVX2 entry compiles it, and the scores within, for AVX2.
    #[inline(always)]
    #[allow(clippy::inline_always)] // Inlined into the AVX2 entry, it is compiled for AVX2.
    fn scan(&self, s: usize, cancel: &CancelToken, score: impl Fn(&[u8]) -> f32) -> Result<Found> {
        let Slice { read, from, to } = self.slices[s];
        let read = &self.reads[read];
        let row_bytes = self.row_bytes;
        // The rows scored: those of the files that begin in the slice.
        let (first, last, mut starts) = match read.starts {
            None => (from, to, None),
            Some(at) => {
                let mut bits = Starts::new(&read.file, at, read.rows);
                let first = bits.next(from)?.min(to);
                let last = if first < to { bits.next(to)? } else { to };
                (first, last, Some(bits))
            }
        };
        if first == last && !read.verifying {
            return Ok(Found {
                hits: Vec::new(),
                blocks: Vec::new(),
            });
        }
        // The blocks read: from the first scored, or the slice's first
        // where they are hashed.
        let read_from = if read.verifying {
            from
        } else {
            from + (first - from) / self.block_rows * self.block_rows
        };
        let read_to = if read.verifying { last.max(to) } else { last };
        let mut buf = Lent {
            plan: self,
            buf: self.buffers.lock().pop().unwrap_or_default(),
        };
        let size = self.block_rows.min(read_to - read_from) as usize * row_bytes;
        if buf.buf.len() < size {
            buf.buf.resize(size, 0);
        }
        let mut top = Top::new(self.k, (last - first) as usize);
        let mut blocks = Vec::new();
        // The best row of the file scored, and the row the next begins at.
        let mut best: Option<Hit> = None;
        let mut next = first;
        let dead = &read.dead;
        let mut d = dead.partition_point(|&(_, e)| e <= read_from);
        let mut row = read_from;
        while row < read_to {
            if cancel.is_cancelled() {
                return Err(Cancelled.into());
            }
            // A slice's blocks end at its end: its rows are whole blocks
            // from row 0.
            let end = row.saturating_add(self.block_rows).min(read_to);
            let hashed = read.verifying && row < to;
            while d < dead.len() && dead[d].1 <= row {
                d += 1;
            }
            let all_dead = dead.get(d).is_some_and(|&(s, e)| s <= row && e >= end);
            if all_dead && !hashed {
                row = end;
                continue;
            }
            let bytes = &mut buf.buf[..(end - row) as usize * row_bytes];
            read_exact_at(&read.file, bytes, names_at(row, row_bytes))?;
            if hashed {
                blocks.push(*blake3::hash(bytes).as_bytes());
            }
            let stop = end.min(last);
            let mut at = row.max(first);
            let mut j = d;
            while at < stop {
                while j < dead.len() && dead[j].1 <= at {
                    j += 1;
                }
                let live_end = match dead.get(j) {
                    Some(&(s, e)) if s <= at => {
                        at = e.min(stop);
                        continue;
                    }
                    Some(&(s, _)) => s.min(stop),
                    None => stop,
                };
                let lo = (at - row) as usize * row_bytes;
                let hi = (live_end - row) as usize * row_bytes;
                let rows = (at..live_end).zip(bytes[lo..hi].chunks_exact(row_bytes));
                if let Some(bits) = &mut starts {
                    for (r, bytes) in rows {
                        if r >= next {
                            // A file begins at `next` or after it, up to
                            // `r`, which is its: the last one's best is
                            // known.
                            if let Some(hit) = best.take() {
                                top.offer(hit);
                            }
                            next = bits.next(r + 1)?;
                        }
                        let s = score(bytes);
                        // Of two rows of a file that score alike, the
                        // first.
                        if s >= top.floor && best.is_none_or(|b| s > b.score) {
                            best = Some(Hit {
                                score: s,
                                segment: read.number,
                                row: r,
                            });
                        }
                    }
                } else {
                    for (r, bytes) in rows {
                        let s = score(bytes);
                        if s >= top.floor {
                            top.offer(Hit {
                                score: s,
                                segment: read.number,
                                row: r,
                            });
                        }
                    }
                }
                at = live_end;
            }
            row = end;
        }
        if let Some(hit) = best {
            top.offer(hit);
        }
        Ok(Found {
            hits: top.into_hits(),
            blocks,
        })
    }
}

/// The starts of a segment's rows (a bit a row, set where a file begins)
/// read from its file a few words at a time, as a slice asks.
struct Starts<'a> {
    file: &'a File,
    /// Where its words are in the file.
    at: u64,
    rows: u32,
    /// The words read, from word `first`.
    words: Vec<u64>,
    first: u32,
    bytes: Vec<u8>,
}

impl<'a> Starts<'a> {
    /// The words read at once: a file of more rows is rare, and a slice
    /// asks for the words of its rows and a few after them.
    const WORDS: u32 = 64;

    fn new(file: &'a File, at: u64, rows: u32) -> Starts<'a> {
        Starts {
            file,
            at,
            rows,
            words: Vec::new(),
            first: 0,
            bytes: Vec::new(),
        }
    }

    /// The first row at `row` or after it where a file begins; the rows'
    /// count where none does.
    ///
    /// # Errors
    /// A read that fails.
    fn next(&mut self, mut row: u32) -> Result<u32> {
        while row < self.rows {
            let w = row / 64;
            if w < self.first || w - self.first >= self.words.len() as u32 {
                self.load(w)?;
            }
            // The bits past the rows' are clear (`read_shape`).
            let word = self.words[(w - self.first) as usize] >> (row % 64);
            if word != 0 {
                return Ok(row + word.trailing_zeros());
            }
            row = (w + 1) * 64;
        }
        Ok(self.rows)
    }

    /// Words from word `w`.
    fn load(&mut self, w: u32) -> Result<()> {
        let n = Self::WORDS.min(self.rows.div_ceil(64) - w) as usize;
        self.bytes.resize(8 * n, 0);
        read_exact_at(self.file, &mut self.bytes, self.at + 8 * u64::from(w))?;
        self.words.clear();
        self.words.extend(
            self.bytes
                .as_chunks::<8>()
                .0
                .iter()
                .map(|b| u64::from_le_bytes(*b)),
        );
        self.first = w;
        Ok(())
    }
}

/// The files of a store's segments, opened as a call needs them.
#[derive(Default)]
struct Files(HashMap<u64, File>);

impl Files {
    fn get(&mut self, store: &Store, i: usize) -> Result<&File> {
        let number = store.segments[i].number;
        Ok(match self.0.entry(number) {
            std::collections::hash_map::Entry::Occupied(file) => file.into_mut(),
            std::collections::hash_map::Entry::Vacant(slot) => slot.insert(
                skwir_core::fs::file::open_regular(&store.segment_path(number))?,
            ),
        })
    }
}

/// A file a search found: its path under the root, its best row's score,
/// and that row's passage's range in its text, where its rows are
/// passages ([`Store::add_files`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Nearest {
    pub path: PathBuf,
    pub score: f32,
    pub range: Option<Range<u32>>,
}

/// A row in the running: its score and where it is.
#[derive(Clone, Copy, Debug)]
struct Hit {
    score: f32,
    /// Its segment's number (the next one's for a row added).
    segment: u64,
    row: u32,
}

impl Ord for Hit {
    /// The better is the greater: the higher score, then the later
    /// segment, then the first row.
    fn cmp(&self, other: &Self) -> Ordering {
        self.score
            .total_cmp(&other.score)
            .then(self.segment.cmp(&other.segment))
            .then(other.row.cmp(&self.row))
    }
}

impl PartialOrd for Hit {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Hit {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Hit {}

/// The best `k` rows seen, the worst on top.
struct Top {
    k: usize,
    heap: BinaryHeap<Reverse<Hit>>,
    /// The worst score kept once `k` are: what a row must reach.
    floor: f32,
}

impl Top {
    /// The best `k` of `rows` rows at most.
    fn new(k: usize, rows: usize) -> Top {
        Top {
            k,
            heap: BinaryHeap::with_capacity(k.min(rows).min(1 << 16) + 1),
            floor: f32::NEG_INFINITY,
        }
    }

    fn into_hits(self) -> Vec<Hit> {
        self.heap.into_iter().map(|Reverse(hit)| hit).collect()
    }

    fn offer(&mut self, hit: Hit) {
        if self.heap.len() < self.k {
            self.heap.push(Reverse(hit));
        } else if self.heap.peek().is_some_and(|worst| hit > worst.0) {
            self.heap.pop();
            self.heap.push(Reverse(hit));
        } else {
            return;
        }
        if self.heap.len() == self.k {
            self.floor = self.heap.peek().map_or(f32::NEG_INFINITY, |w| w.0.score);
        }
    }
}

/// The key of `path` under the root: its components' bytes joined by
/// `/`; `None` for a path that is not under it.
fn key_of(path: &Path) -> Option<Vec<u8>> {
    let mut key = Vec::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => {
                if !key.is_empty() {
                    key.push(b'/');
                }
                key.extend_from_slice(name.as_encoded_bytes());
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(key)
}

/// The path a key names.
fn path_of(key: &[u8]) -> PathBuf {
    key.split(|b| *b == b'/')
        .map(skwir_core::os_path::from_bytes_ref)
        .collect()
}

/// The two hashes a key sets its filter's bits by.
fn bloom_hash(key: &[u8]) -> (u64, u64) {
    let hash = blake3::hash(key);
    let bytes = hash.as_bytes();
    let word = |at: usize| {
        let mut w = [0u8; 8];
        w.copy_from_slice(&bytes[at..at + 8]);
        u64::from_le_bytes(w)
    };
    (word(0), word(8) | 1)
}

/// The words of a filter of `rows` rows.
fn bloom_words(rows: usize) -> usize {
    (rows as u64 * BLOOM_BITS).div_ceil(64).max(1) as usize
}

/// The bits `hash` sets in a filter of `words` words: each word's index
/// and the bit in it.
fn bloom_bits(words: usize, (a, b): (u64, u64)) -> impl Iterator<Item = (usize, u64)> {
    let m = words as u64 * 64;
    (0..BLOOM_PROBES).map(move |i| {
        let bit = a.wrapping_add(i.wrapping_mul(b)) % m;
        ((bit / 64) as usize, 1u64 << (bit % 64))
    })
}

fn bloom_has(words: &[u64], hash: (u64, u64)) -> bool {
    bloom_bits(words.len(), hash).all(|(w, bit)| words[w] & bit != 0)
}

/// Mark rows `from..to` dead among `dead` (ascending ranges, apart): how
/// many were not dead before.
fn kill(dead: &mut Vec<(u32, u32)>, from: u32, to: u32) -> u32 {
    if from >= to {
        return 0;
    }
    // The ranges that meet `from..to`, or touch it.
    let first = dead.partition_point(|&(_, e)| e < from);
    let last = dead.partition_point(|&(s, _)| s <= to);
    let (mut lo, mut hi, mut covered) = (from, to, 0);
    for &(s, e) in &dead[first..last] {
        covered += e.min(to).saturating_sub(s.max(from));
        lo = lo.min(s);
        hi = hi.max(e);
    }
    dead.splice(first..last, [(lo, hi)]);
    (to - from) - covered
}

/// A path under the root and what is below it, as their names are found
/// among a segment's.
struct Under {
    /// Its own key: the file's whose rows are its own.
    key: Vec<u8>,
    /// What every name below it starts with: its own and `/`.
    below: Vec<u8>,
    /// Every name below it sorts before this, and every other name after
    /// its own after it: no byte is between `/` and `0`.
    after: Vec<u8>,
}

impl Under {
    /// `None` for the root: every row.
    fn of(path: &Path) -> Result<Option<Under>> {
        let key = key_of(path)
            .filter(|key| !key.contains(&0))
            .ok_or_else(|| anyhow!("{} is not a path under the root", path.display()))?;
        Ok((!key.is_empty()).then(|| Under::at(key)))
    }

    /// The path of `key` (not empty) and what is below it.
    fn at(key: Vec<u8>) -> Under {
        let mut below = key.clone();
        below.push(b'/');
        let mut after = key.clone();
        after.push(b'/' + 1);
        Under { key, below, after }
    }

    /// Whether the file of `key` is its path or below it.
    fn holds(&self, key: &[u8]) -> bool {
        *key == *self.key || key.starts_with(&self.below)
    }
}

/// The key of `path`, a file under the root.
///
/// # Errors
/// A path that is not under the root (absolute, or with `..`), the root
/// itself, a name with a NUL byte (no system's).
fn key_under(path: &Path) -> Result<Vec<u8>> {
    key_of(path)
        .filter(|key| !key.is_empty() && !key.contains(&0))
        .ok_or_else(|| anyhow!("{} is not a path under the root", path.display()))
}

/// The bytes a passage's range adds to its file's key in a row's name: a
/// NUL, then its start and its end.
const PASSAGE: usize = 9;

/// The name of the row of a passage of the file of `key`: the key, a NUL
/// byte (in no name, and before `/`: a file's rows are one run, before
/// what is below it), then the passage's start and end in the file's text
/// (`u32`s, big-endian: its rows in the order of their passages).
fn passage_name(key: &[u8], range: &Range<u32>) -> Vec<u8> {
    let mut name = Vec::with_capacity(key.len() + PASSAGE);
    name.extend_from_slice(key);
    name.push(0);
    name.extend_from_slice(&range.start.to_be_bytes());
    name.extend_from_slice(&range.end.to_be_bytes());
    name
}

/// The key of the file a row's name is of: its bytes before a NUL.
fn file_key(name: &[u8]) -> &[u8] {
    name.iter()
        .position(|b| *b == 0)
        .map_or(name, |at| &name[..at])
}

/// The range of the passage a row's name says; `None` for a row that is a
/// file's alone ([`Store::add`]).
fn range_of(name: &[u8]) -> Option<Range<u32>> {
    let at = name.iter().position(|b| *b == 0)?;
    let tail = name.get(at + 1..)?;
    let (start, end) = tail.split_first_chunk::<4>()?;
    let end: &[u8; 4] = end.try_into().ok()?;
    Some(u32::from_be_bytes(*start)..u32::from_be_bytes(*end))
}

/// A segment's number, from its file's name.
fn segment_number(name: &std::ffi::OsStr) -> Option<u64> {
    let number = name.to_str()?.strip_suffix(EXT)?.strip_suffix('.')?;
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    number.parse().ok()
}

/// A segment's header, as read.
struct Header {
    fingerprint: [u8; FINGERPRINT],
    dims: u32,
    kind: u8,
    rows: u32,
    files: u32,
    names_len: u64,
    bloom_words: u64,
    vectors_hash: [u8; 32],
    names_hash: [u8; 32],
    bloom_hash: [u8; 32],
    check: [u8; 8],
}

impl Header {
    /// Its bytes, its check made of them.
    fn encode(&self) -> [u8; HEADER] {
        let mut out = Vec::with_capacity(HEADER);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.fingerprint);
        out.extend_from_slice(&self.dims.to_le_bytes());
        out.extend_from_slice(&[self.kind, 0, 0, 0]);
        out.extend_from_slice(&self.rows.to_le_bytes());
        out.extend_from_slice(&self.files.to_le_bytes());
        out.extend_from_slice(&self.names_len.to_le_bytes());
        out.extend_from_slice(&self.bloom_words.to_le_bytes());
        out.extend_from_slice(&self.vectors_hash);
        out.extend_from_slice(&self.names_hash);
        out.extend_from_slice(&self.bloom_hash);
        let check = blake3::hash(&out);
        out.extend_from_slice(&check.as_bytes()[..8]);
        let mut head = [0u8; HEADER];
        head.copy_from_slice(&out);
        head
    }

    fn decode(head: &[u8; HEADER]) -> Option<Header> {
        let (body, check) = head.split_last_chunk::<8>()?;
        if blake3::hash(body).as_bytes()[..8] != *check {
            return None;
        }
        let mut r = Reader { bytes: body };
        if r.array::<8>()? != *MAGIC {
            return None;
        }
        let fingerprint = r.array::<FINGERPRINT>()?;
        let dims = r.u32()?;
        let [kind, ..] = r.array::<4>()?;
        let rows = r.u32()?;
        let files = r.u32()?;
        Some(Header {
            fingerprint,
            dims,
            kind,
            rows,
            files,
            names_len: r.u64()?,
            bloom_words: r.u64()?,
            vectors_hash: r.array()?,
            names_hash: r.array()?,
            bloom_hash: r.array()?,
            check: *check,
        })
    }
}

/// Bytes read in order, every read checked: `None` past the end.
struct Reader<'a> {
    bytes: &'a [u8],
}

impl Reader<'_> {
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.bytes.split_first_chunk::<N>()?;
        self.bytes = rest;
        Some(*head)
    }

    fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_le_bytes)
    }
}

/// A segment as the list names it.
#[derive(Debug)]
struct ListedSegment {
    number: u64,
    file_bytes: u64,
    check: [u8; 8],
    rows: u32,
    dead: Vec<(u32, u32)>,
}

/// What the list holds.
struct List {
    fingerprint: [u8; FINGERPRINT],
    dims: u32,
    kind: u8,
    next: u64,
    segments: Vec<ListedSegment>,
}

fn encode_list(store: &Store) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(LIST_MAGIC);
    out.extend_from_slice(&store.fingerprint);
    out.extend_from_slice(&(store.dims as u32).to_le_bytes());
    out.extend_from_slice(&[store.kind.tag(), 0, 0, 0]);
    out.extend_from_slice(&store.next.to_le_bytes());
    out.extend_from_slice(&(store.segments.len() as u32).to_le_bytes());
    for s in &store.segments {
        out.extend_from_slice(&s.number.to_le_bytes());
        out.extend_from_slice(&s.file_bytes.to_le_bytes());
        out.extend_from_slice(&s.check);
        out.extend_from_slice(&s.rows.to_le_bytes());
        out.extend_from_slice(&(s.dead.len() as u32).to_le_bytes());
        for (from, to) in &s.dead {
            out.extend_from_slice(&from.to_le_bytes());
            out.extend_from_slice(&to.to_le_bytes());
        }
    }
    let sum = blake3::hash(&out);
    out.extend_from_slice(sum.as_bytes());
    out
}

fn decode_list(bytes: &[u8]) -> Option<List> {
    let (body, sum) = bytes.split_last_chunk::<32>()?;
    if blake3::hash(body).as_bytes() != sum {
        return None;
    }
    let mut r = Reader { bytes: body };
    if r.array::<8>()? != *LIST_MAGIC {
        return None;
    }
    let fingerprint = r.array::<FINGERPRINT>()?;
    let dims = r.u32()?;
    let [kind, ..] = r.array::<4>()?;
    let next = r.u64()?;
    let n = r.u32()?;
    let mut segments = Vec::new();
    for _ in 0..n {
        let number = r.u64()?;
        let file_bytes = r.u64()?;
        let check = r.array::<8>()?;
        let rows = r.u32()?;
        let ranges = r.u32()?;
        let mut dead = Vec::new();
        let mut last: Option<u32> = None;
        for _ in 0..ranges {
            let (from, to) = (r.u32()?, r.u32()?);
            // Ascending, apart, within the segment.
            if last.is_some_and(|l| from <= l) || from >= to || to > rows {
                return None;
            }
            last = Some(to);
            dead.push((from, to));
        }
        segments.push(ListedSegment {
            number,
            file_bytes,
            check,
            rows,
            dead,
        });
    }
    r.bytes.is_empty().then_some(List {
        fingerprint,
        dims,
        kind,
        next,
        segments,
    })
}

/// The list of `folder` with its stamp (the hash that ends it): `None`
/// where there is none.
fn read_list(folder: &Path) -> Result<Option<(List, [u8; 32])>> {
    match skwir_core::fs::file::read_regular(&folder.join(LIST), LIST_MAX) {
        Ok(bytes) => {
            let list = decode_list(&bytes).context("the list is damaged")?;
            let stamp = bytes.last_chunk::<32>().copied().unwrap_or_default();
            Ok(Some((list, stamp)))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// The hash that ends the list of `folder`, read alone: `None` where there
/// is none.
fn list_stamp(folder: &Path) -> Option<[u8; 32]> {
    let mut file = skwir_core::fs::file::open_regular(&folder.join(LIST)).ok()?;
    file.seek(SeekFrom::End(-32)).ok()?;
    let mut stamp = [0; 32];
    file.read_exact(&mut stamp).ok()?;
    Some(stamp)
}

/// The path of segment `number` in `folder`.
fn segment_file(folder: &Path, number: u64) -> PathBuf {
    folder.join(format!("{number}.{EXT}"))
}

/// What a store's segments' headers say of it (its model, dimension and
/// kind), and the folder they are written in.
#[derive(Clone, Debug)]
struct Form {
    folder: PathBuf,
    fingerprint: [u8; FINGERPRINT],
    dims: usize,
    kind: Kind,
}

impl Form {
    fn row_bytes(&self) -> usize {
        self.kind.row_bytes(self.dims)
    }
}

/// A segment written whole beside its place, not named yet.
#[derive(Debug)]
struct Staged {
    file: tempfile::NamedTempFile,
    /// Its number not given yet.
    segment: Segment,
}

impl Staged {
    /// Put in its place as segment `number` of `folder`.
    fn place(self, folder: &Path, number: u64) -> Result<Segment> {
        skwir_core::fs::file::take_place(self.file, &segment_file(folder, number))?;
        Ok(Segment {
            number,
            ..self.segment
        })
    }
}

/// Segments to merge into one, taken from a store ([`Store::merge_job`]),
/// read and written apart from it ([`MergeJob::run`]).
#[derive(Debug)]
pub struct MergeJob {
    /// The number of the store it was taken from.
    store: u64,
    form: Form,
    /// In the order of their numbers.
    sources: Vec<Taken>,
    /// Their live rows as it was taken.
    live: u64,
}

/// A segment as a merge took it.
#[derive(Debug)]
struct Taken {
    number: u64,
    rows: u32,
    /// Its dead rows as it was taken.
    dead: Vec<(u32, u32)>,
    shape: Shape,
    /// Its vectors are checked as they are read.
    verifying: bool,
}

/// A merge's segment, written beside its place, for [`Store::merged`].
#[derive(Debug)]
pub struct Merged {
    store: u64,
    /// `None` where no row lived, or a segment was found damaged.
    staged: Option<Staged>,
    /// In the order of the segments merged.
    sources: Vec<Moved>,
}

/// What a merge did of a segment's rows.
#[derive(Debug)]
struct Moved {
    number: u64,
    /// Its vectors were found as written, or were checked before.
    whole: bool,
    /// Its dead rows as the merge took it.
    dead: Vec<(u32, u32)>,
    /// Each row's place in the merge's segment: `u32::MAX` for one not
    /// written there (dead as the merge took it); empty where none was
    /// written.
    places: Vec<u32>,
}

impl MergeJob {
    /// The live rows of its segments, read a block of each at a time and
    /// checked where they were not yet, written in the order of their
    /// names into a new segment beside its place, and where each row
    /// went: some 14 bytes a row in memory (the new segment's offsets and
    /// filter, each row's place), the rows read and written a buffer at a
    /// time. No store is needed: a caller that shares one under a lock
    /// runs it without the lock.
    ///
    /// # Errors
    /// A read or a write that fails, or `cancel`, looked at every 4,096
    /// rows ([`Cancelled`]): what it wrote goes.
    pub fn run(self, cancel: &CancelToken) -> Result<Merged> {
        let MergeJob {
            store,
            form,
            sources: taken,
            live,
        } = self;
        if live == 0 {
            // Every row died: nothing to read.
            return Ok(Merged {
                store,
                staged: None,
                sources: taken
                    .into_iter()
                    .map(|t| Moved {
                        number: t.number,
                        whole: true,
                        dead: t.dead,
                        places: Vec::new(),
                    })
                    .collect(),
            });
        }
        let row_bytes = form.row_bytes();
        let mut sources = Vec::with_capacity(taken.len());
        for t in &taken {
            sources.push(Source::open(&form, t)?);
        }
        let mut places: Vec<Vec<u32>> = taken
            .iter()
            .map(|t| vec![u32::MAX; t.rows as usize])
            .collect();
        let mut writer = Writer::new(&form, usize::try_from(live)?)?;
        let mut last = Vec::new();
        let mut done = 0u32;
        loop {
            // The source whose row comes first by name; of two with one
            // name (a row that should have died), the later segment's.
            let mut best: Option<usize> = None;
            for (s, source) in sources.iter().enumerate() {
                if source.ended {
                    continue;
                }
                best = match best {
                    Some(b) => match source.key.cmp(&sources[b].key) {
                        Ordering::Less => Some(s),
                        Ordering::Equal if source.number > sources[b].number => Some(s),
                        _ => Some(b),
                    },
                    None => Some(s),
                };
            }
            let Some(b) = best else {
                break;
            };
            if done.is_multiple_of(4096) && cancel.is_cancelled() {
                return Err(Cancelled.into());
            }
            writer.push(&sources[b].key, &sources[b].row)?;
            if let Some(row) = sources[b].row_at {
                places[b][row as usize] = done;
            }
            done += 1;
            #[cfg(test)]
            tests::merge_wrote(u64::from(done));
            last.clear();
            last.extend_from_slice(&sources[b].key);
            for source in &mut sources {
                if !source.ended && source.key == last {
                    source.advance(row_bytes)?;
                }
            }
        }
        let mut whole = Vec::with_capacity(sources.len());
        for source in &mut sources {
            whole.push(source.finish()?);
        }
        let staged = if done > 0 && whole.iter().all(|w| *w) {
            Some(writer.finish(&form)?)
        } else {
            None
        };
        Ok(Merged {
            store,
            staged,
            sources: taken
                .into_iter()
                .zip(whole)
                .zip(places)
                .map(|((t, whole), places)| Moved {
                    number: t.number,
                    whole,
                    dead: t.dead,
                    places,
                })
                .collect(),
        })
    }
}

/// The rows dead in `now` that were not in `then` (each ascending ranges,
/// apart), as ranges, ascending.
fn died_since(now: &[(u32, u32)], then: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut j = 0;
    for &(start, end) in now {
        let mut at = start;
        while at < end {
            // The first range of `then` that ends after `at`.
            while j < then.len() && then[j].1 <= at {
                j += 1;
            }
            match then.get(j) {
                Some(&(s, e)) if s <= at => at = e.min(end),
                Some(&(s, _)) if s < end => {
                    out.push((at, s));
                    at = s;
                }
                _ => {
                    out.push((at, end));
                    at = end;
                }
            }
        }
    }
    out
}

/// A segment being written: its vectors after a header left blank, its
/// names in a file of their own until the end, its offsets, starts and
/// filter in memory (ten bytes a row and a bit).
struct Writer {
    main: BufWriter<tempfile::NamedTempFile>,
    names: BufWriter<File>,
    offsets: Vec<u64>,
    starts: Vec<u64>,
    bloom: Vec<u64>,
    names_len: u64,
    rows: u32,
    files: u32,
    vectors: BlocksHash,
    /// The name written last, and its file's key.
    last: Vec<u8>,
    last_file: Vec<u8>,
}

impl Writer {
    /// A writer of a segment of a store of `form`, of `rows` rows at most.
    fn new(form: &Form, rows: usize) -> Result<Writer> {
        let mut main = BufWriter::with_capacity(
            BLOCK,
            tempfile::Builder::new()
                .prefix(STAGED)
                .tempfile_in(&form.folder)?,
        );
        main.write_all(&[0; HEADER])?;
        let names = BufWriter::with_capacity(STREAM, tempfile::tempfile_in(&form.folder)?);
        let mut offsets = Vec::with_capacity(rows + 1);
        offsets.push(0);
        Ok(Writer {
            main,
            names,
            offsets,
            starts: Vec::with_capacity(rows.div_ceil(64)),
            bloom: vec![0; bloom_words(rows)],
            names_len: 0,
            rows: 0,
            files: 0,
            vectors: BlocksHash::new(block_rows(form.row_bytes()) as usize * form.row_bytes()),
            last: Vec::new(),
            last_file: Vec::new(),
        })
    }

    /// Add a row; rows come in the order of their names, each once. A row
    /// whose file is not the last row's begins a file: its start is set,
    /// and the filter takes the file's key and each folder above it not
    /// taken yet (the folder's name and a `/`).
    fn push(&mut self, name: &[u8], row: &[u8]) -> Result<()> {
        debug_assert!(self.rows == 0 || *name > *self.last);
        self.main.write_all(row)?;
        self.vectors.update(row);
        self.names.write_all(name)?;
        self.names_len += name.len() as u64;
        self.offsets.push(self.names_len);
        if self.rows.is_multiple_of(64) {
            self.starts.push(0);
        }
        let key = file_key(name);
        if self.rows == 0 || *key != *self.last_file {
            self.starts[(self.rows / 64) as usize] |= 1 << (self.rows % 64);
            self.files += 1;
            let words = self.bloom.len();
            for (w, bit) in bloom_bits(words, bloom_hash(key)) {
                self.bloom[w] |= bit;
            }
            // The folders the last file was not in: those past the bytes
            // the two keys share.
            let shared = key
                .iter()
                .zip(&self.last_file)
                .take_while(|(a, b)| a == b)
                .count();
            let from = key[..shared]
                .iter()
                .rposition(|b| *b == b'/')
                .map_or(0, |at| at + 1);
            for (at, _) in key
                .iter()
                .enumerate()
                .skip(from)
                .filter(|(_, b)| **b == b'/')
            {
                for (w, bit) in bloom_bits(words, bloom_hash(&key[..=at])) {
                    self.bloom[w] |= bit;
                }
            }
            self.last_file.clear();
            self.last_file.extend_from_slice(key);
        }
        self.last.clear();
        self.last.extend_from_slice(name);
        self.rows = self
            .rows
            .checked_add(1)
            .context("a segment of 4 billion rows")?;
        Ok(())
    }

    /// The segment written whole, beside its place.
    fn finish(self, form: &Form) -> Result<Staged> {
        let Writer {
            mut main,
            names,
            offsets,
            starts,
            bloom,
            names_len,
            rows,
            files,
            vectors,
            last: _,
            last_file: _,
        } = self;
        let mut meta = blake3::Hasher::new();
        let mut filter = blake3::Hasher::new();
        let mut names = names.into_inner().map_err(io::IntoInnerError::into_error)?;
        names.seek(SeekFrom::Start(0))?;
        let mut buf = vec![0u8; STREAM];
        loop {
            let n = names.read(&mut buf)?;
            if n == 0 {
                break;
            }
            meta.update(&buf[..n]);
            main.write_all(&buf[..n])?;
        }
        write_words(&offsets, &mut meta, &mut main)?;
        write_words(&starts, &mut meta, &mut main)?;
        write_words(&bloom, &mut filter, &mut main)?;
        let header = Header {
            fingerprint: form.fingerprint,
            dims: form.dims as u32,
            kind: form.kind.tag(),
            rows,
            files,
            names_len,
            bloom_words: bloom.len() as u64,
            vectors_hash: vectors.finalize(),
            names_hash: *meta.finalize().as_bytes(),
            bloom_hash: *filter.finalize().as_bytes(),
            check: [0; 8],
        };
        let head = header.encode();
        let mut tmp = main.into_inner().map_err(io::IntoInnerError::into_error)?;
        let file_bytes = tmp.seek(SeekFrom::End(0))?;
        tmp.seek(SeekFrom::Start(0))?;
        tmp.write_all(&head)?;
        let mut check = [0u8; 8];
        check.copy_from_slice(&head[HEADER - 8..]);
        let segment = Segment {
            number: 0,
            file_bytes,
            check,
            rows,
            dead: Vec::new(),
            dead_rows: 0,
            shape: Some(Shape {
                files,
                names_len,
                bloom_words: bloom.len() as u64,
                vectors_hash: header.vectors_hash,
                bloom_hash: header.bloom_hash,
            }),
            // Written from what was in memory, or read and checked.
            verified: AtomicBool::new(true),
            damaged: AtomicBool::new(false),
            bloom: Some(bloom),
        };
        Ok(Staged { file: tmp, segment })
    }
}

/// `words` written to `out`, little-endian, and hashed by `hasher`.
fn write_words(words: &[u64], hasher: &mut blake3::Hasher, out: &mut impl Write) -> Result<()> {
    for chunk in words.chunks(STREAM / 8) {
        let bytes: Vec<u8> = chunk.iter().flat_map(|w| w.to_le_bytes()).collect();
        hasher.update(&bytes);
        out.write_all(&bytes)?;
    }
    Ok(())
}

/// A part of a segment read in order, a buffer at a time, hashed where
/// asked.
struct Stream {
    at: u64,
    end: u64,
    size: usize,
    buf: Vec<u8>,
    pos: usize,
    /// Its hash by blocks of `size` bytes, where asked.
    hasher: Option<BlocksHash>,
}

impl Stream {
    fn new(at: u64, end: u64, size: usize, hash: bool) -> Stream {
        Stream {
            at,
            end,
            size: size.max(1),
            buf: Vec::new(),
            pos: 0,
            hasher: hash.then(|| BlocksHash::new(size)),
        }
    }

    /// The next `n` bytes, into `out`.
    fn take(&mut self, file: &File, n: usize, out: &mut Vec<u8>) -> Result<()> {
        out.clear();
        while out.len() < n {
            if self.pos == self.buf.len() {
                let len = (self.end - self.at).min(self.size as u64) as usize;
                ensure!(len > 0, "a segment read past its part");
                self.buf.resize(len, 0);
                read_exact_at(file, &mut self.buf, self.at)?;
                if let Some(hasher) = &mut self.hasher {
                    hasher.update(&self.buf);
                }
                self.at += len as u64;
                self.pos = 0;
            }
            let k = (n - out.len()).min(self.buf.len() - self.pos);
            out.extend_from_slice(&self.buf[self.pos..self.pos + k]);
            self.pos += k;
        }
        Ok(())
    }
}

/// A segment a merge reads: its rows in order, the dead passed over.
struct Source {
    number: u64,
    file: File,
    rows: u32,
    dead: Vec<(u32, u32)>,
    /// The row read last, its name and its vector: the next to write.
    row_at: Option<u32>,
    key: Vec<u8>,
    row: Vec<u8>,
    ended: bool,
    vectors: Stream,
    offsets: Stream,
    names: Stream,
    last_end: u64,
    scratch: Vec<u8>,
    vectors_hash: [u8; 32],
}

impl Source {
    fn open(form: &Form, segment: &Taken) -> Result<Source> {
        let shape = segment.shape;
        let file = skwir_core::fs::file::open_regular(&segment_file(&form.folder, segment.number))?;
        let row_bytes = form.row_bytes();
        let names = names_at(segment.rows, row_bytes);
        let offsets = names + shape.names_len;
        let verifying = segment.verifying;
        // A block hashed a read.
        let block = block_rows(row_bytes) as usize * row_bytes;
        let mut source = Source {
            number: segment.number,
            file,
            rows: segment.rows,
            dead: segment.dead.clone(),
            row_at: None,
            key: Vec::new(),
            row: Vec::new(),
            ended: false,
            vectors: Stream::new(HEADER as u64, names, block, verifying),
            offsets: Stream::new(
                offsets + 8,
                offsets + 8 * (u64::from(segment.rows) + 1),
                STREAM,
                false,
            ),
            names: Stream::new(names, offsets, STREAM, false),
            last_end: 0,
            scratch: Vec::new(),
            vectors_hash: shape.vectors_hash,
        };
        source.advance(row_bytes)?;
        Ok(source)
    }

    /// Read on to the next live row; past the last, ended.
    fn advance(&mut self, row_bytes: usize) -> Result<()> {
        loop {
            let next = self.row_at.map_or(0, |r| r + 1);
            if next >= self.rows {
                self.ended = true;
                self.key.clear();
                return Ok(());
            }
            self.row_at = Some(next);
            self.vectors.take(&self.file, row_bytes, &mut self.row)?;
            self.offsets.take(&self.file, 8, &mut self.scratch)?;
            let mut end = [0u8; 8];
            end.copy_from_slice(&self.scratch);
            let end = u64::from_le_bytes(end);
            ensure!(end >= self.last_end, "a segment's offsets are damaged");
            let len = usize::try_from(end - self.last_end)?;
            self.last_end = end;
            self.names.take(&self.file, len, &mut self.key)?;
            let at = self.dead.partition_point(|&(_, e)| e <= next);
            let dead = self.dead.get(at).is_some_and(|&(s, _)| s <= next);
            if !dead {
                return Ok(());
            }
        }
    }

    /// Whether its vectors, read to their end, are as written.
    fn finish(&mut self) -> Result<bool> {
        let Some(hasher) = self.vectors.hasher.take() else {
            return Ok(true);
        };
        ensure!(
            self.ended && self.vectors.at == self.vectors.end,
            "a segment not read to its end"
        );
        Ok(hasher.finalize() == self.vectors_hash)
    }
}

#[cfg(test)]
mod tests {
    use std::thread::ThreadId;
    use std::time::{Duration, Instant};

    use parking_lot::RwLock;
    use skwir_core::scheduler::Scheduler;

    use super::*;

    const PRINT: &str = "0123456789abcdef";

    /// How long each slice waits as it begins, in milliseconds, and the
    /// threads that began one: for the tests that prove slices are shared
    /// and cancelled (each test is a process of its own under nextest).
    static PAUSE_MS: AtomicU64 = AtomicU64::new(0);
    static THREADS: Mutex<Vec<ThreadId>> = Mutex::new(Vec::new());

    pub(super) fn slice_begins() {
        THREADS.lock().push(std::thread::current().id());
        let ms = PAUSE_MS.load(Atomic::Relaxed);
        if ms > 0 {
            std::thread::sleep(Duration::from_millis(ms));
        }
    }

    /// A folder on the disk the tests run on, never tmpfs.
    fn scratch() -> tempfile::TempDir {
        let base = std::env::home_dir()
            .expect("a home folder")
            .join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        tempfile::tempdir_in(base).unwrap()
    }

    /// `SplitMix64`: the same vectors at every run.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        /// A vector of length one.
        fn unit(&mut self, dims: usize) -> Vec<f32> {
            let mut v: Vec<f32> = (0..dims)
                .map(|_| (self.next() >> 40) as f32 / (1u64 << 23) as f32 - 1.0)
                .collect();
            let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
            for x in &mut v {
                *x /= norm;
            }
            v
        }
    }

    /// The best `k` of `rows` against `query`, scored as `kind` keeps
    /// them, in double precision.
    fn brute(
        rows: &BTreeMap<PathBuf, Vec<f32>>,
        kind: Kind,
        query: &[f32],
        k: usize,
    ) -> Vec<(PathBuf, f32)> {
        let mut all: Vec<(PathBuf, f64)> = rows
            .iter()
            .map(|(path, v)| {
                let kept = as_kept(kind, v);
                let s = kept
                    .iter()
                    .zip(query)
                    .map(|(a, b)| f64::from(*a) * f64::from(*b))
                    .sum();
                (path.clone(), s)
            })
            .collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        all.truncate(k);
        all.into_iter().map(|(p, s)| (p, s as f32)).collect()
    }

    /// `got` is `want`, scores within float error; where two scores tie
    /// within it, their order may differ.
    fn same(got: &[(PathBuf, f32)], want: &[(PathBuf, f32)]) {
        const EPS: f32 = 1e-5;
        assert_eq!(got.len(), want.len(), "{got:?} where {want:?}");
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            assert!((g.1 - w.1).abs() <= EPS, "score {i}: {} where {}", g.1, w.1);
            let tied = |j: usize| j < want.len() && (want[j].1 - w.1).abs() <= EPS;
            if g.0 != w.0 {
                assert!(
                    (i > 0 && tied(i - 1)) || tied(i + 1),
                    "row {i}: {:?} where {:?}",
                    g.0,
                    w.0
                );
            }
        }
    }

    fn name(i: usize) -> PathBuf {
        PathBuf::from(format!("dir-{}/file-{i}.txt", i % 7))
    }

    fn check_all(store: &Store, model: &BTreeMap<PathBuf, Vec<f32>>, rng: &mut Rng) {
        let none = CancelToken::new();
        for k in [1, 10, 50, 5000] {
            for _ in 0..4 {
                let q = rng.unit(store.dims());
                let got = store.search(&q, k, &none).unwrap();
                same(&got, &brute(model, store.kind(), &q, k));
            }
        }
        assert_eq!(store.len(), model.len() as u64);
    }

    /// Rows over three segments and some not flushed, some added again,
    /// a folder forgotten: the answer is the brute force's over what is
    /// live, for both kinds, before and after the store is opened again.
    #[test]
    fn the_answer_is_the_brute_forces() {
        for kind in [Kind::F32, Kind::Int8] {
            let dir = scratch();
            let dims = 37;
            let mut rng = Rng(7);
            let mut model = BTreeMap::new();
            let mut store = Store::open(dir.path(), PRINT, dims, kind).unwrap();
            assert!(!store.holds());
            for (from, to) in [(0, 400), (400, 700), (700, 1000)] {
                let rows: Vec<(PathBuf, Vec<f32>)> =
                    (from..to).map(|i| (name(i), rng.unit(dims))).collect();
                store.add(&rows).unwrap();
                model.extend(rows);
                store.flush().unwrap();
            }
            assert!(store.holds());
            // Added again: some written, some in the same segment twice.
            let again: Vec<(PathBuf, Vec<f32>)> = (0..1000)
                .step_by(13)
                .chain([5, 5])
                .map(|i| (name(i), rng.unit(dims)))
                .collect();
            store.add(&again).unwrap();
            model.extend(again);
            let more: Vec<(PathBuf, Vec<f32>)> =
                (1000..1100).map(|i| (name(i), rng.unit(dims))).collect();
            store.add(&more).unwrap();
            model.extend(more);
            store.forget(&[PathBuf::from("dir-3")]).unwrap();
            model.retain(|p, _| !p.starts_with("dir-3"));
            check_all(&store, &model, &mut rng);
            store.flush().unwrap();
            check_all(&store, &model, &mut rng);
            let store = Store::open(dir.path(), PRINT, dims, kind).unwrap();
            assert!(store.holds());
            check_all(&store, &model, &mut rng);
        }
    }

    /// An `int8` score is the `f32` one within half a scale times the
    /// query's values' sizes.
    #[test]
    fn an_int8_score_is_near_the_f32_one() {
        let mut rng = Rng(3);
        for _ in 0..200 {
            let v = rng.unit(256);
            let q = rng.unit(256);
            let exact: f32 = v.iter().zip(&q).map(|(a, b)| a * b).sum();
            let mut row = Vec::new();
            Kind::Int8.encode(&v, &mut row);
            let scale = f32::from_le_bytes(row[..4].try_into().unwrap());
            let bound = q.iter().map(|x| x.abs()).sum::<f32>() * scale / 2.0 + 1e-5;
            let got = dot_int8(&row, &q);
            assert!(
                (got - exact).abs() <= bound,
                "{got} where {exact} (±{bound})"
            );
            let mut row = Vec::new();
            Kind::F32.encode(&v, &mut row);
            assert!((dot_f32(&row, &q) - exact).abs() < 1e-5);
        }
    }

    /// A row added again, or forgotten (alone, or with its folder), is
    /// never found under what it was, written or not, before and after
    /// the store is opened again; names that only start alike stay.
    #[test]
    fn a_row_forgotten_or_replaced_never_comes_back() {
        let dir = scratch();
        let dims = 16;
        let mut rng = Rng(11);
        let none = CancelToken::new();
        let (v, w, u) = (rng.unit(dims), rng.unit(dims), rng.unit(dims));
        let mut store = Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap();
        let rows = |names: &[&str], v: &[f32]| -> Vec<(PathBuf, Vec<f32>)> {
            names
                .iter()
                .map(|n| (PathBuf::from(n), v.to_vec()))
                .collect()
        };
        store
            .add(&rows(
                &["a/x.txt", "a/sub/y.txt", "ab/c.txt", "a b/c.txt", "a"],
                &v,
            ))
            .unwrap();
        store.add(&rows(&["b/z.txt"], &w)).unwrap();
        store.flush().unwrap();
        let found = |store: &Store, q: &[f32]| -> Vec<(PathBuf, f32)> {
            store.search(q, 100, &none).unwrap()
        };
        assert_eq!(found(&store, &v).len(), 6);
        assert!((found(&store, &v)[0].1 - 1.0).abs() < 1e-5);
        // Added again, then again before a flush: one row, the last vector.
        store.add(&rows(&["a/x.txt"], &w)).unwrap();
        store.add(&rows(&["a/x.txt"], &u)).unwrap();
        let x = |hits: &[(PathBuf, f32)]| -> Vec<f32> {
            hits.iter()
                .filter(|(p, _)| p == Path::new("a/x.txt"))
                .map(|(_, s)| *s)
                .collect()
        };
        let uv: f32 = u.iter().zip(&v).map(|(a, b)| a * b).sum();
        assert_eq!(x(&found(&store, &v)).len(), 1);
        assert!((x(&found(&store, &v))[0] - uv).abs() < 1e-5);
        store.flush().unwrap();
        assert_eq!(x(&found(&store, &v)).len(), 1);
        assert!((x(&found(&store, &v))[0] - uv).abs() < 1e-5);
        assert_eq!(store.len(), 6);
        // A folder: what is below it and a file of its name, not "ab" nor
        // "a b".
        store.add(&rows(&["a/new.txt"], &v)).unwrap();
        store.forget(&[PathBuf::from("a")]).unwrap();
        let left = |store: &Store| -> Vec<PathBuf> {
            let mut paths: Vec<PathBuf> = found(store, &v).into_iter().map(|(p, _)| p).collect();
            paths.sort();
            paths
        };
        let want = vec![
            PathBuf::from("a b/c.txt"),
            PathBuf::from("ab/c.txt"),
            PathBuf::from("b/z.txt"),
        ];
        assert_eq!(left(&store), want);
        store.flush().unwrap();
        let mut store = Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap();
        assert_eq!(left(&store), want);
        assert_eq!(store.len(), 3);
        // A file alone, and a path not there.
        store
            .forget(&[PathBuf::from("ab/c.txt"), PathBuf::from("nowhere/x")])
            .unwrap();
        store.flush().unwrap();
        let store = Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap();
        assert_eq!(
            left(&store),
            want[..1]
                .iter()
                .chain(&want[2..])
                .cloned()
                .collect::<Vec<_>>()
        );
        assert!(store.holds());
    }

    /// Two segments written, the file of segment `number` changed by `harm`.
    fn harmed(harm: impl Fn(&Path)) -> (tempfile::TempDir, Vec<f32>) {
        let dir = scratch();
        let mut rng = Rng(5);
        let mut store = Store::open(dir.path(), PRINT, 8, Kind::F32).unwrap();
        let q = rng.unit(8);
        store.add(&[(PathBuf::from("first/a"), q.clone())]).unwrap();
        store.flush().unwrap();
        store
            .add(&[(PathBuf::from("second/b"), q.clone())])
            .unwrap();
        store.flush().unwrap();
        harm(&dir.path().join("0.vec"));
        (dir, q)
    }

    fn flip(path: &Path, at: impl Fn(u64) -> u64) {
        let mut bytes = std::fs::read(path).unwrap();
        let i = at(bytes.len() as u64) as usize;
        bytes[i] ^= 0x40;
        std::fs::write(path, bytes).unwrap();
    }

    /// A segment's filter damaged leaves the segment in, and its rows
    /// searched: the filter is read only to add or forget, and then found
    /// damaged, so every path is looked for among the segment's names. A
    /// filter wiped (it says no path is there) still lets a folder
    /// forgotten die.
    #[test]
    fn a_damaged_filter_is_looked_through() {
        let none = CancelToken::new();
        let (dir, q) = harmed(|p| {
            let mut bytes = std::fs::read(p).unwrap();
            let words = u64::from_le_bytes(bytes[64..72].try_into().unwrap());
            let len = bytes.len();
            bytes[len - 8 * words as usize..].fill(0);
            std::fs::write(p, bytes).unwrap();
        });
        let mut store = Store::open(dir.path(), PRINT, 8, Kind::F32).unwrap();
        assert!(store.holds());
        assert_eq!(store.search(&q, 10, &none).unwrap().len(), 2);
        assert!(store.holds());
        store.forget(&[PathBuf::from("first")]).unwrap();
        store.flush().unwrap();
        let store = Store::open(dir.path(), PRINT, 8, Kind::F32).unwrap();
        let paths: Vec<PathBuf> = store
            .search(&q, 10, &none)
            .unwrap()
            .into_iter()
            .map(|(p, _)| p)
            .collect();
        assert_eq!(paths, [PathBuf::from("second/b")]);
        assert!(store.holds());
        assert_eq!(store.len(), 1);
    }

    /// A segment damaged (its names, its offsets, its header, its vectors,
    /// cut short, gone) is never read as one: left out, and the store no
    /// longer holds all, its vectors' damage found by the first search
    /// that reads them; cleared, it holds again.
    #[test]
    fn a_damaged_segment_is_left_out() {
        let none = CancelToken::new();
        let only_second = |dir: &Path, q: &[f32], read_first: bool| {
            let mut store = Store::open(dir, PRINT, 8, Kind::F32).unwrap();
            assert_eq!(store.holds(), read_first);
            let hits = store.search(q, 10, &none).unwrap();
            let paths: Vec<PathBuf> = hits.into_iter().map(|(p, _)| p).collect();
            assert_eq!(paths, [PathBuf::from("second/b")]);
            assert!(!store.holds());
            assert_eq!(store.len(), 1);
            store.clear();
            store.flush().unwrap();
            assert!(store.holds());
            assert!(store.is_empty());
            let names: Vec<_> = std::fs::read_dir(dir)
                .unwrap()
                .flatten()
                .map(|e| e.file_name())
                .collect();
            assert_eq!(names, [std::ffi::OsString::from("list")]);
        };
        // Its names, its offsets (the last, before its starts' one word
        // and the filter's), its starts, its header.
        for at in [
            (|len| len - 8 * 4 - 4 - 2) as fn(u64) -> u64,
            |len| len - 16 - 3,
            |len| len - 8 - 8,
            |_| 20,
        ] {
            let (dir, q) = harmed(|p| flip(p, at));
            only_second(dir.path(), &q, false);
        }
        // Its vectors: found once read.
        let (dir, q) = harmed(|p| flip(p, |_| HEADER as u64 + 3));
        only_second(dir.path(), &q, true);
        // Cut short, gone.
        let (dir, q) = harmed(|p| {
            let len = std::fs::metadata(p).unwrap().len();
            std::fs::OpenOptions::new()
                .write(true)
                .open(p)
                .unwrap()
                .set_len(len - 1)
                .unwrap();
        });
        only_second(dir.path(), &q, false);
        let (dir, q) = harmed(|p| std::fs::remove_file(p).unwrap());
        only_second(dir.path(), &q, false);
        // The list: nothing read, every segment let go of at the next
        // write.
        let (dir, q) = harmed(|_| {});
        flip(&dir.path().join("list"), |len| len / 2);
        let mut store = Store::open(dir.path(), PRINT, 8, Kind::F32).unwrap();
        assert!(!store.holds());
        assert!(store.search(&q, 10, &none).unwrap().is_empty());
        store.clear();
        store.flush().unwrap();
        assert!(store.holds());
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names, [std::ffi::OsString::from("list")]);
    }

    /// Vectors of another model, dimension or kind are never read as the
    /// store's.
    #[test]
    fn another_models_vectors_are_refused() {
        let dir = scratch();
        let mut rng = Rng(9);
        let mut store = Store::open(dir.path(), PRINT, 8, Kind::F32).unwrap();
        store.add(&[(PathBuf::from("a"), rng.unit(8))]).unwrap();
        store.flush().unwrap();
        for (print, dims, kind) in [
            ("fedcba9876543210", 8, Kind::F32),
            (PRINT, 9, Kind::F32),
            (PRINT, 8, Kind::Int8),
        ] {
            let other = Store::open(dir.path(), print, dims, kind).unwrap();
            assert!(!other.holds());
            assert!(other.is_empty());
            let q = rng.unit(dims);
            assert!(other.search(&q, 5, &CancelToken::new()).unwrap().is_empty());
        }
        let store = Store::open(dir.path(), PRINT, 8, Kind::F32).unwrap();
        assert!(store.holds());
        assert_eq!(store.len(), 1);
        assert!(Store::open(dir.path(), &"x".repeat(33), 8, Kind::F32).is_err());
        assert!(Store::open(dir.path(), PRINT, 0, Kind::F32).is_err());
    }

    /// Segments of a tier are merged by eight; past a tenth of dead rows,
    /// those holding some, without them; one whose rows all died goes: the
    /// answers stay the brute force's, the files merged away go, and a
    /// merge cancelled leaves the store as it was.
    #[test]
    fn a_merge_keeps_the_live_rows_and_drops_the_dead() {
        let dir = scratch();
        let dims = 24;
        let mut rng = Rng(13);
        let mut model = BTreeMap::new();
        let mut store = Store::open(dir.path(), PRINT, dims, Kind::Int8).unwrap();
        for s in 0..12 {
            let rows: Vec<(PathBuf, Vec<f32>)> = (s * 50..s * 50 + 30 + s)
                .map(|i| (name(i), rng.unit(dims)))
                .collect();
            store.add(&rows).unwrap();
            model.extend(rows);
            store.flush().unwrap();
        }
        assert_eq!(store.segments(), 12);
        assert!(store.merge_due());
        let cancelled = CancelToken::new();
        cancelled.cancel();
        let err = store.merge(&cancelled).unwrap_err();
        assert!(err.downcast_ref::<Cancelled>().is_some());
        assert_eq!(store.segments(), 12);
        check_all(&store, &model, &mut rng);
        // Twelve of 30 to 41 rows, one tier: the eight smallest merged,
        // four left.
        assert!(store.merge(&CancelToken::new()).unwrap());
        assert_eq!(store.segments(), 1 + 12 - MERGE_WIDTH);
        assert!(!store.merge_due());
        check_all(&store, &model, &mut rng);
        let bytes = store.bytes();
        let forgotten: Vec<PathBuf> = model.keys().step_by(5).cloned().collect();
        store.forget(&forgotten).unwrap();
        for path in &forgotten {
            model.remove(path);
        }
        assert!(store.merge_due());
        assert!(store.merge(&CancelToken::new()).unwrap());
        assert_eq!(store.segments(), 1);
        assert!(store.bytes() < bytes);
        check_all(&store, &model, &mut rng);
        let mut names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        names.sort();
        assert_eq!(names.len(), 2, "{names:?}");
        // A segment whose rows all died goes.
        let rows: Vec<(PathBuf, Vec<f32>)> =
            (5000..5010).map(|i| (name(i), rng.unit(dims))).collect();
        store.add(&rows).unwrap();
        store.flush().unwrap();
        assert_eq!(store.segments(), 2);
        let paths: Vec<PathBuf> = rows.into_iter().map(|(p, _)| p).collect();
        store.forget(&paths).unwrap();
        assert!(store.merge(&CancelToken::new()).unwrap());
        assert_eq!(store.segments(), 1);
        let store = Store::open(dir.path(), PRINT, dims, Kind::Int8).unwrap();
        assert!(store.holds());
        check_all(&store, &model, &mut rng);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    /// A search cancelled ends, saying so.
    #[test]
    fn a_cancelled_search_ends() {
        let dir = scratch();
        let mut rng = Rng(1);
        let mut store = Store::open(dir.path(), PRINT, 8, Kind::F32).unwrap();
        let rows: Vec<(PathBuf, Vec<f32>)> = (0..100).map(|i| (name(i), rng.unit(8))).collect();
        store.add(&rows).unwrap();
        store.flush().unwrap();
        let cancel = CancelToken::new();
        cancel.cancel();
        let err = store.search(&rng.unit(8), 5, &cancel).unwrap_err();
        assert!(err.downcast_ref::<Cancelled>().is_some());
        assert_eq!(
            store
                .search(&rng.unit(8), 5, &CancelToken::new())
                .unwrap()
                .len(),
            5
        );
    }

    /// Names with letters of every kind, apostrophes, quotes and spaces
    /// (and bytes that are not UTF-8, where a name may hold them) come
    /// back as they were added, added or written, and after the store is
    /// opened again.
    #[test]
    fn names_come_back_as_written() {
        let dir = scratch();
        let dims = 32;
        let mut rng = Rng(17);
        #[allow(unused_mut)] // Pushed to on Unix.
        let mut paths: Vec<PathBuf> = [
            "l'été/notes d'août.txt",
            "\"quoted\" name.pdf",
            "  spaces  /x y ",
            "日本語/ファイル.txt",
            "emoji 🎉/a.b.c",
            "Ω/ω/ΣΣ",
            "a/b/c/d/e.txt",
            "back\\slash",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            paths.push(PathBuf::from(std::ffi::OsStr::from_bytes(
                b"caf\xe9/\xff.txt",
            )));
        }
        let rows: Vec<(PathBuf, Vec<f32>)> =
            paths.iter().map(|p| (p.clone(), rng.unit(dims))).collect();
        let none = CancelToken::new();
        let check = |store: &Store| {
            for (path, v) in &rows {
                let hits = store.search(v, 1, &none).unwrap();
                assert_eq!(&hits[0].0, path);
                // Byte for byte where `/` is the only separator; on
                // Windows a path comes back with `\`.
                #[cfg(unix)]
                assert_eq!(hits[0].0.as_os_str(), path.as_os_str());
            }
        };
        let mut store = Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap();
        store.add(&rows).unwrap();
        check(&store);
        store.flush().unwrap();
        check(&store);
        check(&Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap());
        assert!(
            store
                .add(&[(PathBuf::from("/abs"), rng.unit(dims))])
                .is_err()
        );
        assert!(
            store
                .add(&[(PathBuf::from("../up"), rng.unit(dims))])
                .is_err()
        );
        assert!(store.add(&[(PathBuf::from("short"), rng.unit(3))]).is_err());
    }

    /// Dead ranges are joined where they meet, and count only rows not
    /// dead before.
    #[test]
    fn dead_ranges_join() {
        let mut dead = Vec::new();
        assert_eq!(kill(&mut dead, 5, 6), 1);
        assert_eq!(kill(&mut dead, 7, 9), 2);
        assert_eq!(kill(&mut dead, 6, 7), 1);
        assert_eq!(dead, [(5, 9)]);
        assert_eq!(kill(&mut dead, 0, 2), 2);
        assert_eq!(kill(&mut dead, 1, 12), 6);
        assert_eq!(dead, [(0, 12)]);
        assert_eq!(kill(&mut dead, 3, 4), 0);
        assert_eq!(kill(&mut dead, 20, 20), 0);
        assert_eq!(dead, [(0, 12)]);
    }

    /// The rows that died since are those dead now and not then: around,
    /// between and after the ranges dead then, none where none died, every
    /// one where none was dead.
    #[test]
    fn rows_dead_since_are_told_apart() {
        let then = [(2, 4), (6, 12), (20, 21)];
        assert_eq!(
            died_since(&[(0, 10), (15, 25)], &then),
            [(0, 2), (4, 6), (15, 20), (21, 25)]
        );
        assert!(died_since(&then, &then).is_empty());
        assert_eq!(died_since(&[(0, 30)], &[]), [(0, 30)]);
        assert!(died_since(&[], &then).is_empty());
        assert_eq!(
            died_since(&[(3, 7), (11, 22)], &then),
            [(4, 6), (12, 20), (21, 22)]
        );
    }

    /// An answer with its scores' bits: two answers alike are the same
    /// rows in the same order with the same scores.
    type Exact = Vec<(PathBuf, u32)>;

    fn exact(hits: Vec<(PathBuf, f32)>) -> Exact {
        hits.into_iter().map(|(p, s)| (p, s.to_bits())).collect()
    }

    /// A found file with its score's bits: two answers alike are the same
    /// files in the same order with the same scores and passages.
    type ExactFile = (PathBuf, u32, Option<Range<u32>>);

    fn exact_files(found: Vec<Nearest>) -> Vec<ExactFile> {
        found
            .into_iter()
            .map(|n| (n.path, n.score.to_bits(), n.range))
            .collect()
    }

    /// The best `k` files of `store` against `query`, every live row
    /// scored as the store scores it, one at a time, each file at its best
    /// row as the store orders rows: by score, then the later segment (the
    /// rows added last), then the first row.
    fn reference_files(store: &Store, query: &[f32], k: usize) -> Vec<ExactFile> {
        let row_bytes = store.row_bytes();
        let mut best: HashMap<Vec<u8>, (Hit, Vec<u8>)> = HashMap::new();
        let mut offer = |hit: Hit, name: Vec<u8>| {
            let key = file_key(&name).to_vec();
            let better = best.get(&key).is_none_or(|(b, _)| hit > *b);
            if better {
                best.insert(key, (hit, name));
            }
        };
        for (i, segment) in store.segments.iter().enumerate() {
            if segment.is_damaged() {
                continue;
            }
            let file =
                skwir_core::fs::file::open_regular(&store.segment_path(segment.number)).unwrap();
            for row in 0..segment.rows {
                if segment.dead.iter().any(|&(s, e)| s <= row && row < e) {
                    continue;
                }
                let mut bytes = vec![0u8; row_bytes];
                read_exact_at(&file, &mut bytes, names_at(row, row_bytes)).unwrap();
                let hit = Hit {
                    score: score(store.kind, &bytes, query),
                    segment: segment.number,
                    row,
                };
                offer(hit, store.key_at(i, &file, row).unwrap());
            }
        }
        for (i, p) in store.pending.iter().enumerate() {
            let hit = Hit {
                score: score(store.kind, &p.row, query),
                segment: store.next,
                row: i as u32,
            };
            offer(hit, p.name.to_vec());
        }
        let mut all: Vec<(Hit, Vec<u8>)> = best.into_values().collect();
        all.sort_by_key(|a| Reverse(a.0));
        all.truncate(k);
        all.into_iter()
            .map(|(hit, name)| {
                (
                    path_of(file_key(&name)),
                    hit.score.to_bits(),
                    range_of(&name),
                )
            })
            .collect()
    }

    /// The best `k` of `store` against `query`, as
    /// [`reference_files`] has them, without their passages.
    fn reference(store: &Store, query: &[f32], k: usize) -> Exact {
        reference_files(store, query, k)
            .into_iter()
            .map(|(path, score, _)| (path, score))
            .collect()
    }

    /// `store`'s answer, asked from a job of `pool`: its slices shared
    /// with the pool's idle workers.
    fn in_pool(pool: &Scheduler, store: &Arc<Store>, query: &[f32], k: usize) -> Exact {
        let (tx, rx) = std::sync::mpsc::channel();
        let (store, query) = (Arc::clone(store), query.to_vec());
        pool.spawn(Priority::Normal, "test", CancelToken::new(), move || {
            let hits = store.search(&query, k, &CancelToken::new());
            drop(store);
            tx.send(hits.map(exact).map_err(|e| e.to_string())).unwrap();
        });
        rx.recv_timeout(Duration::from_secs(120)).unwrap().unwrap()
    }

    /// A store of four segments and rows added since, rows dead among them
    /// (a folder forgotten, files added again), whose vectors are drawn
    /// from five: many rows tie, within a segment and across them.
    fn tied_store(dir: &Path, kind: Kind, dims: usize) -> (Store, Vec<Vec<f32>>) {
        let mut rng = Rng(23);
        let palette: Vec<Vec<f32>> = (0..5).map(|_| rng.unit(dims)).collect();
        let mut store = Store::open(dir, PRINT, dims, kind).unwrap();
        let mut i = 0;
        for size in [1500, 700, 1100, 300] {
            let rows: Vec<(PathBuf, Vec<f32>)> = (i..i + size)
                .map(|n| (name(n), palette[(rng.next() % 5) as usize].clone()))
                .collect();
            store.add(&rows).unwrap();
            store.flush().unwrap();
            i += size;
        }
        let again: Vec<(PathBuf, Vec<f32>)> = (0..i)
            .step_by(17)
            .map(|n| (name(n), palette[n % 5].clone()))
            .collect();
        store.add(&again).unwrap();
        store.forget(&[PathBuf::from("dir-4")]).unwrap();
        (store, palette)
    }

    /// The answer read in slices, by the caller alone or shared with a
    /// pool's workers, by slices of one block or of whole segments, is the
    /// reference's to the bit, ties included: whatever thread read what,
    /// the same rows in the same order.
    #[test]
    fn slices_answer_as_one_thread_does_ties_included() {
        let pool = Scheduler::new(4);
        for (kind, dims) in [(Kind::F32, 100), (Kind::Int8, 100)] {
            let dir = scratch();
            let (store, palette) = tied_store(dir.path(), kind, dims);
            let mut rng = Rng(29);
            let queries: Vec<Vec<f32>> = palette
                .iter()
                .take(2)
                .cloned()
                .chain((0..2).map(|_| rng.unit(dims)))
                .collect();
            let slices = store.plan(&queries[0], 1, None).unwrap().slices.len();
            assert!(slices > 8, "{slices} slices");
            let mut store = Arc::new(store);
            for blocks in [SLICE_BLOCKS, 1, usize::MAX] {
                Arc::get_mut(&mut store).unwrap().slice_blocks(blocks);
                for q in &queries {
                    for k in [1, 7, 100, 1000, 10_000] {
                        let want = reference(&store, q, k);
                        assert_eq!(want.len(), k.min(store.len() as usize));
                        let here = exact(store.search(q, k, &CancelToken::new()).unwrap());
                        assert_eq!(here, want, "{kind:?}, {blocks} blocks, k {k}, here");
                        let shared = in_pool(&pool, &store, q, k);
                        assert_eq!(shared, want, "{kind:?}, {blocks} blocks, k {k}, shared");
                    }
                }
            }
            // Ties cut by `k`: the best of a query in the palette are its
            // own rows, all of one score.
            let top = reference(&store, &queries[0], 1000);
            assert!(top[..100].iter().all(|(_, s)| *s == top[0].1));
        }
    }

    /// A search asked from a job is read by more than one thread, each
    /// slice once, while the caller reads slices too.
    #[test]
    fn slices_are_shared_with_the_idle_workers() {
        let dir = scratch();
        let (store, palette) = tied_store(dir.path(), Kind::F32, 100);
        let slices = store.plan(&palette[0], 10, None).unwrap().slices.len();
        let want = reference(&store, &palette[0], 10);
        let store = Arc::new(store);
        // No worker stood in for one held: four threads at most.
        let pool = Scheduler::without_stand_ins(4);
        PAUSE_MS.store(20, Atomic::Relaxed);
        THREADS.lock().clear();
        assert_eq!(in_pool(&pool, &store, &palette[0], 10), want);
        let threads = std::mem::take(&mut *THREADS.lock());
        assert_eq!(threads.len(), slices, "each slice once");
        let distinct: HashSet<ThreadId> = threads.iter().copied().collect();
        assert!(
            (2..=4).contains(&distinct.len()),
            "{} threads",
            distinct.len()
        );
        assert!(!distinct.contains(&std::thread::current().id()));
    }

    /// `int8` rows scored by the AVX2 entry and by the portable code give
    /// the same answer to the bit, every row's score compared: dimensions
    /// that fill the lanes and that leave a tail, and values of every
    /// size, whose sums made in another order differ.
    #[cfg(target_arch = "x86_64")]
    #[test]
    fn avx2_scores_as_the_portable_code_to_the_bit() {
        if !has_avx2() {
            eprintln!("this processor has no AVX2: only the portable code runs here");
            return;
        }
        let none = CancelToken::new();
        let mut rng = Rng(37);
        // A value from 2^-20 to 2^21 in size, either sign.
        let wide = |rng: &mut Rng, dims: usize| -> Vec<f32> {
            (0..dims)
                .map(|_| {
                    let size = 2f32.powi((rng.next() % 41) as i32 - 20);
                    let sign = if rng.next().is_multiple_of(2) {
                        1.0
                    } else {
                        -1.0
                    };
                    sign * size * (1.0 + (rng.next() >> 41) as f32 / (1u64 << 23) as f32)
                })
                .collect()
        };
        let mut reordered = 0;
        for dims in [1, 2, 15, 16, 17, 31, 33, 64, 100, 255, 256, 257, 300] {
            let dir = scratch();
            let mut store = Store::open(dir.path(), PRINT, dims, Kind::Int8).unwrap();
            let rows: Vec<(PathBuf, Vec<f32>)> = (0..400)
                .map(|i| {
                    let v = if i % 2 == 0 {
                        rng.unit(dims)
                    } else {
                        wide(&mut rng, dims)
                    };
                    (name(i), v)
                })
                .collect();
            store.add(&rows).unwrap();
            store.flush().unwrap();
            for q in 0..6 {
                let query = if q % 2 == 0 {
                    rng.unit(dims)
                } else {
                    wide(&mut rng, dims)
                };
                store.portable(false);
                assert_eq!(store.kernel(), "avx2");
                let by_avx2 = exact(store.search(&query, 1000, &none).unwrap());
                store.portable(true);
                assert_eq!(store.kernel(), "portable");
                let portable = exact(store.search(&query, 1000, &none).unwrap());
                assert_eq!(by_avx2.len(), 400);
                assert_eq!(by_avx2, portable, "{dims} values, query {q}");
                // The order of the sums tells: added one by one, many
                // scores differ in their last bits.
                for (_, v) in &rows {
                    let mut row = Vec::new();
                    Kind::Int8.encode(v, &mut row);
                    let scale = f32::from_le_bytes(row[..4].try_into().unwrap());
                    let one_by_one = scale
                        * row[4..]
                            .iter()
                            .zip(&query)
                            .fold(0f32, |sum, (b, x)| sum + f32::from(b.cast_signed()) * x);
                    reordered +=
                        usize::from(one_by_one.to_bits() != dot_int8(&row, &query).to_bits());
                }
            }
        }
        assert!(reordered > 1000, "{reordered} scores change with the order");
    }

    /// Where every other worker of the pool is held, the caller reads
    /// every slice alone and answers: it never waits for a slice no thread
    /// began.
    #[test]
    fn a_busy_pool_leaves_every_slice_to_the_caller() {
        let dir = scratch();
        let (store, palette) = tied_store(dir.path(), Kind::F32, 100);
        let want = reference(&store, &palette[0], 10);
        let store = Arc::new(store);
        let pool = Scheduler::without_stand_ins(2);
        let (release, held) = std::sync::mpsc::channel::<()>();
        let (began, holding) = std::sync::mpsc::channel();
        pool.spawn(Priority::Visible, "hold", CancelToken::new(), move || {
            began.send(()).unwrap();
            let _ = held.recv();
        });
        holding.recv_timeout(Duration::from_secs(60)).unwrap();
        THREADS.lock().clear();
        let answer = in_pool(&pool, &store, &palette[0], 10);
        let threads: HashSet<ThreadId> = THREADS.lock().iter().copied().collect();
        drop(release);
        assert_eq!(answer, want);
        assert_eq!(threads.len(), 1, "the caller alone");
    }

    /// A search cancelled while its slices are read ends at the next slice
    /// or block, saying so, having read fewer than all.
    #[test]
    fn a_search_cancelled_midway_ends() {
        let dir = scratch();
        let (store, palette) = tied_store(dir.path(), Kind::F32, 100);
        let slices = store.plan(&palette[0], 10, None).unwrap().slices.len();
        PAUSE_MS.store(30, Atomic::Relaxed);
        THREADS.lock().clear();
        let cancel = CancelToken::new();
        let later = cancel.clone();
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            later.cancel();
        });
        let t = Instant::now();
        let err = store.search(&palette[0], 10, &cancel).unwrap_err();
        canceller.join().unwrap();
        assert!(err.downcast_ref::<Cancelled>().is_some(), "{err}");
        assert!(THREADS.lock().len() < slices);
        assert!(t.elapsed() < Duration::from_millis(30 * slices as u64));
    }

    /// A block damaged in a segment's last slice, read by a worker, leaves
    /// the segment out of the answer, and the store no longer holds all;
    /// another segment answers.
    #[test]
    fn a_damaged_block_in_any_slice_is_found() {
        let dir = scratch();
        let dims = 8;
        let mut rng = Rng(31);
        let q = rng.unit(dims);
        let mut store = Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap();
        let rows: Vec<(PathBuf, Vec<f32>)> = (0..2000).map(|i| (name(i), q.clone())).collect();
        store.add(&rows).unwrap();
        store.flush().unwrap();
        store
            .add(&[(PathBuf::from("other/x"), rng.unit(dims))])
            .unwrap();
        store.flush().unwrap();
        let row_bytes = Kind::F32.row_bytes(dims);
        flip(&dir.path().join("0.vec"), |_| names_at(1999, row_bytes) + 3);
        let store = Arc::new(Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap());
        assert!(store.holds());
        assert!(store.plan(&q, 1, None).unwrap().reads[0].slices.len() > 1);
        let pool = Scheduler::new(4);
        let hits = in_pool(&pool, &store, &q, 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, PathBuf::from("other/x"));
        assert!(!store.holds());
    }

    thread_local! {
        /// What a test does while a merge on this thread writes its
        /// segment: called with the rows written so far, after each.
        static WHILE_MERGING: std::cell::RefCell<Option<Box<dyn FnMut(u64)>>> =
            const { std::cell::RefCell::new(None) };
    }

    pub(super) fn merge_wrote(rows: u64) {
        WHILE_MERGING.with(|hook| {
            if let Some(hook) = hook.borrow_mut().as_mut() {
                hook(rows);
            }
        });
    }

    fn while_merging(hook: impl FnMut(u64) + 'static) {
        WHILE_MERGING.with(|h| *h.borrow_mut() = Some(Box::new(hook)));
    }

    /// The files of `dir` written beside their place and not in it yet.
    fn staged(dir: &Path) -> usize {
        std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .as_encoded_bytes()
                    .starts_with(STAGED.as_bytes())
            })
            .count()
    }

    /// The files of `dir` are the list and `store`'s segments alone.
    fn holds_its_files_alone(dir: &Path, store: &Store) {
        let mut names: Vec<std::ffi::OsString> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        names.sort();
        let mut want: Vec<std::ffi::OsString> = store
            .files()
            .iter()
            .map(|p| p.file_name().unwrap().to_owned())
            .chain([LIST.into()])
            .collect();
        want.sort();
        assert_eq!(names, want);
    }

    /// Twelve segments of one tier: a merge is due.
    fn due(
        dir: &Path,
        kind: Kind,
        dims: usize,
        rng: &mut Rng,
    ) -> (Store, BTreeMap<PathBuf, Vec<f32>>) {
        let mut model = BTreeMap::new();
        let mut store = Store::open(dir, PRINT, dims, kind).unwrap();
        for s in 0..12 {
            let rows: Vec<(PathBuf, Vec<f32>)> = (s * 50..s * 50 + 30 + s)
                .map(|i| (name(i), rng.unit(dims)))
                .collect();
            store.add(&rows).unwrap();
            model.extend(rows);
            store.flush().unwrap();
        }
        assert!(store.merge_due());
        (store, model)
    }

    /// A merge apart takes the store's lock only to choose what it merges
    /// and to put its segment in place: while it reads and writes (its
    /// segment staged in the folder), a search and a writer have the lock
    /// at once.
    #[test]
    fn a_merge_apart_holds_no_lock_while_it_reads_and_writes() {
        let dir = scratch();
        let dims = 16;
        let mut rng = Rng(41);
        let (store, model) = due(dir.path(), Kind::Int8, dims, &mut rng);
        let lock = Arc::new(RwLock::new(store));
        let seen = Arc::new(AtomicU64::new(0));
        let (held, folder, q, count) = (
            Arc::clone(&lock),
            dir.path().to_owned(),
            rng.unit(dims),
            Arc::clone(&seen),
        );
        while_merging(move |rows| {
            if rows % 50 != 1 {
                return;
            }
            assert!(
                staged(&folder) > 0,
                "the segment is written beside its place"
            );
            let store = held
                .try_read()
                .expect("a search waits for no merge reading and writing");
            assert_eq!(store.search(&q, 5, &CancelToken::new()).unwrap().len(), 5);
            drop(store);
            assert!(held.try_write().is_some(), "nor does a writer");
            count.fetch_add(1, Atomic::Relaxed);
        });
        let merged = Store::merge_apart(|| Some(lock.write()), &CancelToken::new()).unwrap();
        while_merging(|_| {});
        assert!(merged);
        assert!(seen.load(Atomic::Relaxed) > 1);
        let store = lock.read();
        assert_eq!(store.segments(), 1 + 12 - MERGE_WIDTH);
        check_all(&store, &model, &mut rng);
        holds_its_files_alone(dir.path(), &store);
    }

    /// A row of the model, drawn.
    fn pick(model: &BTreeMap<PathBuf, Vec<f32>>, rng: &mut Rng) -> Option<PathBuf> {
        let len = model.len() as u64;
        (len > 0).then(|| {
            model
                .keys()
                .nth((rng.next() % len) as usize)
                .unwrap()
                .clone()
        })
    }

    /// One change a merge races with: a row added, one added again, a file
    /// forgotten, a folder forgotten, a flush.
    fn change(
        store: &mut Store,
        model: &mut BTreeMap<PathBuf, Vec<f32>>,
        rng: &mut Rng,
        dims: usize,
    ) {
        match rng.next() % 12 {
            0..=2 => {
                let path = name(1000 + (rng.next() % 1000) as usize);
                let v = rng.unit(dims);
                store.add(&[(path.clone(), v.clone())]).unwrap();
                model.insert(path, v);
            }
            3..=6 => {
                if let Some(path) = pick(model, rng) {
                    let v = rng.unit(dims);
                    store.add(&[(path.clone(), v.clone())]).unwrap();
                    model.insert(path, v);
                }
            }
            7..=9 => {
                if let Some(path) = pick(model, rng) {
                    store.forget(std::slice::from_ref(&path)).unwrap();
                    model.remove(&path);
                }
            }
            10 => {
                let folder = PathBuf::from(format!("dir-{}", rng.next() % 7));
                store.forget(std::slice::from_ref(&folder)).unwrap();
                model.retain(|p, _| !p.starts_with(&folder));
            }
            _ => store.flush().unwrap(),
        }
    }

    /// Rows added, added again and forgotten (files, folders) while a
    /// merge apart writes, among the rows it has written and those it has
    /// not reached, some flushed: the store answers as the brute force
    /// over what lives, before and after it is opened again, and its
    /// folder holds its list and segments alone.
    #[test]
    fn a_merge_apart_keeps_what_changed_meanwhile() {
        for (seed, kind) in [
            (1, Kind::F32),
            (2, Kind::Int8),
            (3, Kind::F32),
            (4, Kind::Int8),
        ] {
            let dir = scratch();
            let dims = 12;
            let mut rng = Rng(seed);
            let (mut store, mut model) = due(dir.path(), kind, dims, &mut rng);
            // Rows dead and rows added before it begins.
            let forgotten: Vec<PathBuf> = model.keys().step_by(9).cloned().collect();
            store.forget(&forgotten).unwrap();
            let forgotten: HashSet<PathBuf> = forgotten.into_iter().collect();
            model.retain(|p, _| !forgotten.contains(p));
            let added: Vec<(PathBuf, Vec<f32>)> =
                (900..920).map(|i| (name(i), rng.unit(dims))).collect();
            store.add(&added).unwrap();
            model.extend(added);
            let lock = Arc::new(RwLock::new(store));
            let model = Arc::new(Mutex::new(model));
            let acts = Arc::new(AtomicU64::new(0));
            let (held, kept, acted) = (Arc::clone(&lock), Arc::clone(&model), Arc::clone(&acts));
            let mut ops = Rng(seed + 100);
            while_merging(move |_| {
                if acted.load(Atomic::Relaxed) >= 12 || !ops.next().is_multiple_of(40) {
                    return;
                }
                acted.fetch_add(1, Atomic::Relaxed);
                let mut store = held.try_write().expect("the merge holds no lock");
                let mut model = kept.lock();
                for _ in 0..4 {
                    change(&mut store, &mut model, &mut ops, dims);
                }
            });
            let merged = Store::merge_apart(|| Some(lock.write()), &CancelToken::new());
            while_merging(|_| {});
            assert!(merged.unwrap());
            assert!(acts.load(Atomic::Relaxed) >= 4, "changed while merging");
            let model = model.lock().clone();
            let mut store = lock.write();
            check_all(&store, &model, &mut rng);
            store.flush().unwrap();
            holds_its_files_alone(dir.path(), &store);
            let store = Store::open(dir.path(), PRINT, dims, kind).unwrap();
            assert!(store.holds());
            check_all(&store, &model, &mut rng);
        }
    }

    /// A store cleared, or its root forgotten, while a merge apart writes:
    /// what the merge wrote is never put in place, its file goes, and the
    /// row added since stays.
    #[test]
    fn a_merge_apart_of_a_store_cleared_meanwhile_lets_its_segment_go() {
        for cleared in [true, false] {
            let dir = scratch();
            let dims = 8;
            let mut rng = Rng(43);
            let (store, _) = due(dir.path(), Kind::F32, dims, &mut rng);
            let lock = Arc::new(RwLock::new(store));
            let (held, v) = (Arc::clone(&lock), rng.unit(dims));
            while_merging(move |rows| {
                if rows == 10 {
                    let mut store = held.write();
                    if cleared {
                        store.clear();
                    } else {
                        store.forget(&[PathBuf::new()]).unwrap();
                    }
                    store.add(&[(PathBuf::from("after/x"), v.clone())]).unwrap();
                }
            });
            let merged = Store::merge_apart(|| Some(lock.write()), &CancelToken::new());
            while_merging(|_| {});
            assert_eq!(merged.unwrap(), !cleared, "cleared: {cleared}");
            let mut store = lock.write();
            assert_eq!(store.len(), 1);
            store.flush().unwrap();
            holds_its_files_alone(dir.path(), &store);
            assert_eq!(store.segments(), 1);
            let store = Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap();
            assert!(store.holds());
            assert_eq!(
                store.paths_below(Path::new("")).unwrap(),
                [PathBuf::from("after/x")]
            );
        }
    }

    /// A merge apart cancelled while it writes, or finding a segment
    /// damaged, leaves the segments as they were, nothing it wrote in the
    /// folder; the damaged segment is left out, and the store no longer
    /// holds all.
    #[test]
    fn a_merge_apart_cancelled_or_damaged_leaves_the_segments() {
        let dir = scratch();
        let dims = 8;
        let mut rng = Rng(47);
        let (store, model) = due(dir.path(), Kind::F32, dims, &mut rng);
        let lock = RwLock::new(store);
        let cancel = CancelToken::new();
        let later = cancel.clone();
        while_merging(move |rows| {
            if rows == 20 {
                later.cancel();
            }
        });
        let err = Store::merge_apart(|| Some(lock.write()), &cancel).unwrap_err();
        while_merging(|_| {});
        assert!(err.downcast_ref::<Cancelled>().is_some(), "{err}");
        let store = lock.into_inner();
        assert_eq!(store.segments(), 12);
        holds_its_files_alone(dir.path(), &store);
        check_all(&store, &model, &mut rng);
        drop(store);
        // Segment 0, among the eight smallest, its vectors not read yet.
        flip(&dir.path().join("0.vec"), |_| HEADER as u64 + 5);
        let lock = RwLock::new(Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap());
        assert!(lock.read().holds());
        assert!(Store::merge_apart(|| Some(lock.write()), &CancelToken::new()).is_err());
        let store = lock.into_inner();
        assert!(!store.holds());
        assert_eq!(store.segments(), 12);
        holds_its_files_alone(dir.path(), &store);
    }

    /// Names that sort among a folder's rows or beside them: a file of
    /// the folder's name, names that start alike, folders within.
    const BESIDE: [&str; 11] = [
        "dir-1",
        "dir-1.txt",
        "dir-1 x/f",
        "dir-1!/f",
        "dir-10/f",
        "dir-1/sub",
        "dir-1/sub.txt",
        "dir-1/sub/deep/f",
        "dir-1/sub/x",
        "dir-1/\u{e9}/\u{fc}",
        "dir-0/z",
    ];

    /// `tied_store`, flushed, with the names [`BESIDE`] written, and some
    /// of them added again since.
    fn tied_beside(dir: &Path, kind: Kind, dims: usize) -> (Store, Vec<Vec<f32>>) {
        let (mut store, palette) = tied_store(dir, kind, dims);
        let rows: Vec<(PathBuf, Vec<f32>)> = BESIDE
            .iter()
            .enumerate()
            .map(|(i, n)| (PathBuf::from(n), palette[i % 2].clone()))
            .collect();
        store.add(&rows).unwrap();
        store.flush().unwrap();
        store.add(&rows[3..7]).unwrap();
        (store, palette)
    }

    /// Whether `path` is `below` or under it, as a caller filters a whole
    /// answer.
    fn is_under(path: &Path, below: &Path) -> bool {
        let below: PathBuf = below
            .components()
            .filter(|c| *c != Component::CurDir)
            .collect();
        path.starts_with(below)
    }

    /// Paths a search below is asked of: a folder, one within it, a file,
    /// a file of a folder's name, one forgotten, one not there, the root,
    /// written otherwise.
    const BELOW: [&str; 10] = [
        "dir-1",
        "dir-1/sub",
        "dir-1/file-8.txt",
        "dir-1.txt",
        "dir-4",
        "nowhere",
        "",
        "dir-1/",
        "./dir-1/sub",
        "dir-1/\u{e9}",
    ];

    /// `store`'s answer below `below`, asked from a job of `pool`.
    fn below_in_pool(
        pool: &Scheduler,
        store: &Arc<Store>,
        query: &[f32],
        k: usize,
        below: &str,
    ) -> Exact {
        let (tx, rx) = std::sync::mpsc::channel();
        let (store, query, below) = (Arc::clone(store), query.to_vec(), PathBuf::from(below));
        pool.spawn(Priority::Normal, "test", CancelToken::new(), move || {
            let hits = store.search_below(&query, k, &below, &CancelToken::new());
            drop(store);
            tx.send(hits.map(exact).map_err(|e| e.to_string())).unwrap();
        });
        rx.recv_timeout(Duration::from_secs(120)).unwrap().unwrap()
    }

    /// Below a path, the answer is the whole store's answer with only the
    /// rows at that path or under it, to the bit, ties included: by the
    /// caller alone or shared with a pool's workers, by slices of one
    /// block or eight, its segments checked already or read first.
    #[test]
    fn a_search_below_is_the_search_of_the_rows_there() {
        let pool = Scheduler::new(4);
        for (kind, dims) in [(Kind::F32, 100), (Kind::Int8, 100)] {
            let dir = scratch();
            let (store, palette) = tied_beside(dir.path(), kind, dims);
            let mut rng = Rng(53);
            let queries: Vec<Vec<f32>> = [palette[0].clone(), palette[1].clone(), rng.unit(dims)]
                .into_iter()
                .collect();
            let mut store = Arc::new(store);
            for opened in [false, true] {
                if opened {
                    Arc::get_mut(&mut store).unwrap().flush().unwrap();
                    store = Arc::new(Store::open(dir.path(), PRINT, dims, kind).unwrap());
                }
                for blocks in [1, SLICE_BLOCKS] {
                    Arc::get_mut(&mut store).unwrap().slice_blocks(blocks);
                    for q in &queries {
                        let every = reference(&store, q, usize::MAX);
                        for below in BELOW {
                            for k in [1, 7, 100, 10_000] {
                                let want: Exact = every
                                    .iter()
                                    .filter(|(p, _)| is_under(p, Path::new(below)))
                                    .take(k)
                                    .cloned()
                                    .collect();
                                let at = format!(
                                    "{kind:?}, opened {opened}, {blocks} blocks, {below:?}, k {k}"
                                );
                                let here = store
                                    .search_below(q, k, Path::new(below), &CancelToken::new())
                                    .unwrap();
                                assert_eq!(exact(here), want, "{at}, here");
                                let shared = below_in_pool(&pool, &store, q, k, below);
                                assert_eq!(shared, want, "{at}, shared");
                            }
                        }
                    }
                }
            }
            // Ties cut by `k` below a folder too.
            let top: Exact = reference(&store, &queries[0], usize::MAX)
                .into_iter()
                .filter(|(p, _)| p.starts_with("dir-1"))
                .take(50)
                .collect();
            assert!(top.iter().all(|(_, s)| *s == top[0].1));
            for bad in ["/dir-1", "../dir-1", "dir-1/../x"] {
                assert!(
                    store
                        .search_below(&queries[0], 5, Path::new(bad), &CancelToken::new())
                        .is_err()
                );
            }
        }
    }

    /// A search below a path reads, in one pass, only the slices that hold
    /// its rows, each once, where its segments are checked; where one is
    /// not yet, it reads it whole to check it, and passes over every
    /// segment that holds none of its rows.
    #[test]
    fn a_search_below_reads_the_rows_there_alone() {
        let dir = scratch();
        let dims = 100;
        let (mut store, palette) = tied_beside(dir.path(), Kind::F32, dims);
        store.flush().unwrap();
        store.slice_blocks(1);
        let q = &palette[0];
        let all = store.plan(q, 10, None).unwrap().slices.len();
        let slices_below = |store: &Store, below: &str| -> usize {
            THREADS.lock().clear();
            let hits = store
                .search_below(q, 10, Path::new(below), &CancelToken::new())
                .unwrap();
            assert!(!hits.is_empty());
            THREADS.lock().len()
        };
        // A seventh of the rows, and at most a slice at each end of the
        // rows of each segment, which their blocks cut.
        let rows = store.paths_below(Path::new("dir-1")).unwrap().len();
        let block_rows = block_rows(store.row_bytes()) as usize;
        let read = slices_below(&store, "dir-1");
        assert!(
            read <= rows / block_rows + 2 * store.segments(),
            "{read} slices of {all}, {rows} rows"
        );
        assert!(read * 4 < all, "{read} slices of {all}");
        // A file in one segment: a slice.
        assert_eq!(slices_below(&store, "dir-1/file-8.txt"), 1);
        // Opened again: the one segment that holds the file, read whole;
        // then that slice alone.
        let store = Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap();
        let first = store.plan(q, 10, None).unwrap().reads[0].slices.len();
        assert_eq!(slices_below(&store, "dir-1/file-8.txt"), first);
        assert_eq!(slices_below(&store, "dir-1/file-8.txt"), 1);
    }

    /// The paths of the live rows at a path or under it, written and
    /// added, in the order the store keeps them (their components joined
    /// by `/`, on every system: Windows' separator sorts otherwise); none
    /// for a path not there or forgotten; every one for the root.
    #[test]
    fn paths_below_are_the_live_rows_there() {
        let dir = scratch();
        let (mut store, palette) = tied_beside(dir.path(), Kind::Int8, 16);
        store
            .forget(&[
                PathBuf::from("dir-1/sub/x"),
                PathBuf::from("dir-1/file-1.txt"),
            ])
            .unwrap();
        let every: Vec<PathBuf> = reference(&store, &palette[0], usize::MAX)
            .into_iter()
            .map(|(p, _)| p)
            .collect();
        for below in BELOW {
            let mut want: Vec<PathBuf> = every
                .iter()
                .filter(|p| is_under(p, Path::new(below)))
                .cloned()
                .collect();
            want.sort_by_key(|p| key_of(p).unwrap());
            assert_eq!(
                store.paths_below(Path::new(below)).unwrap(),
                want,
                "{below:?}"
            );
        }
        assert_eq!(
            store.paths_below(Path::new("")).unwrap().len() as u64,
            store.len()
        );
        assert!(store.paths_below(Path::new("dir-4")).unwrap().is_empty());
        for bad in ["/dir-1", "../dir-1"] {
            assert!(store.paths_below(Path::new(bad)).is_err());
        }
    }

    /// Passages `0..n` of a file, `100` bytes apart, each `80` long, their
    /// vectors drawn by `draw`.
    fn passages(n: usize, mut draw: impl FnMut() -> Vec<f32>) -> Vec<(Range<u32>, Vec<f32>)> {
        (0..n as u32)
            .map(|j| (j * 100..j * 100 + 80, draw()))
            .collect()
    }

    /// Files of many passages (one of more rows than a slice reads of its
    /// starts at once, and than any slice holds), files of one row of
    /// their own, over three segments and rows added since: files added
    /// again (written, and added), one given no passage, a folder
    /// forgotten; their vectors drawn from five, so that many rows tie,
    /// within a file and across files.
    fn passage_store(dir: &Path, kind: Kind, dims: usize) -> (Store, Vec<Vec<f32>>) {
        let mut rng = Rng(61);
        let palette: Vec<Vec<f32>> = (0..5).map(|_| rng.unit(dims)).collect();
        let mut store = Store::open(dir, PRINT, dims, kind).unwrap();
        let files = |range: Range<usize>, n: &dyn Fn(usize) -> usize, rng: &mut Rng| {
            range
                .map(|i| {
                    let path = name(i);
                    (
                        path,
                        passages(n(i), || palette[(rng.next() % 5) as usize].clone()),
                    )
                })
                .collect::<Vec<_>>()
        };
        store
            .add_files(&files(0..60, &|i| i * 7 % 37 + 1, &mut rng))
            .unwrap();
        store.flush().unwrap();
        let mut second = files(60..100, &|i| i * 5 % 23 + 1, &mut rng);
        second.push((
            PathBuf::from("dir-2/big.txt"),
            passages(4200, || palette[(rng.next() % 5) as usize].clone()),
        ));
        store.add_files(&second).unwrap();
        store.flush().unwrap();
        let own: Vec<(PathBuf, Vec<f32>)> = (100..140)
            .map(|i| (name(i), palette[i % 5].clone()))
            .collect();
        store.add(&own).unwrap();
        store.flush().unwrap();
        store
            .add_files(&files(140..160, &|i| i % 9 + 1, &mut rng))
            .unwrap();
        let again: Vec<usize> = (0..160).step_by(11).collect();
        let again: Vec<_> = again
            .iter()
            .flat_map(|&i| files(i..i + 1, &|i| i % 4 + 1, &mut rng))
            .collect();
        store.add_files(&again).unwrap();
        store.add_files(&files(141..142, &|_| 3, &mut rng)).unwrap();
        store.add_files(&[(name(5), Vec::new())]).unwrap();
        store.forget(&[PathBuf::from("dir-4")]).unwrap();
        (store, palette)
    }

    /// `store`'s files below `below`, asked from a job of `pool`.
    fn nearest_in_pool(
        pool: &Scheduler,
        store: &Arc<Store>,
        query: &[f32],
        k: usize,
        below: &str,
    ) -> Vec<ExactFile> {
        let (tx, rx) = std::sync::mpsc::channel();
        let (store, query, below) = (Arc::clone(store), query.to_vec(), PathBuf::from(below));
        pool.spawn(Priority::Normal, "test", CancelToken::new(), move || {
            let found = store.nearest(&query, k, &below, &CancelToken::new());
            drop(store);
            tx.send(found.map(exact_files).map_err(|e| e.to_string()))
                .unwrap();
        });
        rx.recv_timeout(Duration::from_secs(120)).unwrap().unwrap()
    }

    /// Where a file's rows are passages, the answer is the best `k` files,
    /// each at its best row (the first of its best) with that row's
    /// passage, to the bit, ties included: the reference's, whatever
    /// thread read what, by slices of one block (a file's rows over many),
    /// eight or a segment, below a path or not, its segments checked
    /// already or read first; each file once; and `paths_below` names each
    /// file once.
    #[test]
    fn files_answer_as_the_reference_ties_included() {
        let pool = Scheduler::new(4);
        let none = CancelToken::new();
        for (kind, dims) in [(Kind::F32, 100), (Kind::Int8, 100)] {
            let dir = scratch();
            let (store, palette) = passage_store(dir.path(), kind, dims);
            assert!(store.pending_files.len() < store.pending.len());
            let mut rng = Rng(67);
            let queries: Vec<Vec<f32>> = [palette[0].clone(), palette[1].clone(), rng.unit(dims)]
                .into_iter()
                .collect();
            let mut store = Arc::new(store);
            for opened in [false, true] {
                if opened {
                    Arc::get_mut(&mut store).unwrap().flush().unwrap();
                    store = Arc::new(Store::open(dir.path(), PRINT, dims, kind).unwrap());
                }
                let every: Vec<Vec<ExactFile>> = queries
                    .iter()
                    .map(|q| reference_files(&store, q, usize::MAX))
                    .collect();
                // Each file once, some at a passage after their first.
                let mut paths: Vec<PathBuf> = every[0].iter().map(|(p, ..)| p.clone()).collect();
                assert!(
                    every[0]
                        .iter()
                        .any(|(.., r)| r.as_ref().is_some_and(|r| r.start > 0))
                );
                assert!(every[0].iter().any(|(.., r)| r.is_none()));
                paths.sort_by_key(|p| key_of(p).unwrap());
                let unique = paths.len();
                paths.dedup();
                assert_eq!(paths.len(), unique);
                assert_eq!(store.paths_below(Path::new("")).unwrap(), paths);
                assert!(paths.contains(&PathBuf::from("dir-2/big.txt")));
                assert!(!paths.contains(&name(5)));
                for blocks in [1, SLICE_BLOCKS, usize::MAX] {
                    Arc::get_mut(&mut store).unwrap().slice_blocks(blocks);
                    for (q, every) in queries.iter().zip(&every) {
                        for below in BELOW {
                            for k in [1, 7, 10_000] {
                                let want: Vec<ExactFile> = every
                                    .iter()
                                    .filter(|(p, ..)| is_under(p, Path::new(below)))
                                    .take(k)
                                    .cloned()
                                    .collect();
                                let at = format!(
                                    "{kind:?}, opened {opened}, {blocks} blocks, {below:?}, k {k}"
                                );
                                let here = store.nearest(q, k, Path::new(below), &none).unwrap();
                                assert_eq!(exact_files(here), want, "{at}, here");
                                let shared = nearest_in_pool(&pool, &store, q, k, below);
                                assert_eq!(shared, want, "{at}, shared");
                                if k != 7 {
                                    continue;
                                }
                                let paths: Exact =
                                    want.iter().map(|(p, s, _)| (p.clone(), *s)).collect();
                                let below_search =
                                    store.search_below(q, k, Path::new(below), &none).unwrap();
                                assert_eq!(exact(below_search), paths, "{at}, search_below");
                                if below.is_empty() {
                                    let search = store.search(q, k, &none).unwrap();
                                    assert_eq!(exact(search), paths, "{at}, search");
                                }
                            }
                        }
                    }
                }
            }
            // Ties cut by `k`: the best of a query in the palette are rows
            // of many files, all of one score.
            let top = reference_files(&store, &queries[0], 50);
            assert!(top.iter().all(|(_, s, _)| *s == top[0].1));
        }
    }

    /// The format's number is its magic's.
    #[test]
    fn the_layout_is_the_magics_number() {
        assert_eq!(MAGIC[..6], *b"SKWSEM");
        let digits = std::str::from_utf8(&MAGIC[6..]).unwrap();
        assert_eq!(digits.parse::<u32>().unwrap(), LAYOUT);
    }

    /// The starts of a segment are whole where as many bits are set as it
    /// has files, the first row's among them, none past its rows.
    #[test]
    fn starts_are_checked() {
        assert!(starts_whole(&[], 0, 0));
        assert!(starts_whole(&[1], 1, 1));
        assert!(starts_whole(&[0b1011], 4, 3));
        assert!(starts_whole(&[1, 1 << 63], 128, 2));
        assert!(!starts_whole(&[1], 0, 0), "a word too many");
        assert!(!starts_whole(&[], 1, 1), "a word too few");
        assert!(!starts_whole(&[0b1010], 4, 2), "the first row begins none");
        assert!(!starts_whole(&[0b1011], 4, 2), "a file more");
        assert!(!starts_whole(&[0b1011], 4, 4), "a file fewer");
        assert!(!starts_whole(&[0b1_0001], 4, 2), "a bit past the rows");
        assert!(!starts_whole(&[1, 0b11], 65, 3), "a bit past the rows");
    }

    /// A file's rows take the place of every row it had, written or added,
    /// passages or one of its own; given twice, the last; given none, it
    /// is let go of. Files whose names sort beside its rows (a byte 1, a
    /// space, a dot, a file below it, a `0`) keep theirs. A call with a
    /// passage that ends before it starts, a name with a NUL or a path
    /// not under the root changes nothing.
    #[test]
    fn a_files_rows_take_the_place_of_all_it_had() {
        let dims = 8;
        let mut rng = Rng(71);
        let none = CancelToken::new();
        let v: Vec<Vec<f32>> = (0..12).map(|_| rng.unit(dims)).collect();
        let names = ["a", "a\u{1}", "a b", "a.txt", "a/x", "a0", "b"];
        let all: Vec<(PathBuf, Vec<(Range<u32>, Vec<f32>)>)> = names
            .iter()
            .enumerate()
            .map(|(i, n)| {
                (
                    PathBuf::from(n),
                    vec![(0..10, v[i].clone()), (10..20, v[i + 1].clone())],
                )
            })
            .collect();
        for flushed in [false, true] {
            let dir = scratch();
            let mut store = Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap();
            let flush = |store: &mut Store| {
                if flushed {
                    store.flush().unwrap();
                }
            };
            store.add_files(&all).unwrap();
            flush(&mut store);
            assert_eq!(store.len(), 14);
            let three = vec![
                (0..5, v[9].clone()),
                (5..9, v[10].clone()),
                (9..9, v[11].clone()),
            ];
            store
                .add_files(&[(PathBuf::from("a"), three.clone())])
                .unwrap();
            flush(&mut store);
            assert_eq!(store.len(), 15);
            assert_eq!(store.rows_of(Path::new("a")).unwrap(), three);
            for (n, (_, rows)) in names.iter().zip(&all).skip(1) {
                assert_eq!(store.rows_of(Path::new(n)).unwrap(), *rows, "{n:?}");
            }
            store.add(&[(PathBuf::from("a"), v[0].clone())]).unwrap();
            flush(&mut store);
            assert_eq!(
                store.rows_of(Path::new("a")).unwrap(),
                [(0..0, v[0].clone())]
            );
            assert_eq!(store.len(), 13);
            store
                .add_files(&[
                    (PathBuf::from("a"), three.clone()),
                    (PathBuf::from("a"), vec![(1..2, v[1].clone())]),
                ])
                .unwrap();
            flush(&mut store);
            assert_eq!(
                store.rows_of(Path::new("a")).unwrap(),
                [(1..2, v[1].clone())]
            );
            let len = store.len();
            for refused in [
                vec![
                    (PathBuf::from("b"), Vec::new()),
                    // Written as a struct: clippy refuses `5..4`.
                    (
                        PathBuf::from("c"),
                        vec![(Range { start: 5, end: 4 }, v[0].clone())],
                    ),
                ],
                vec![
                    (PathBuf::from("b"), Vec::new()),
                    (PathBuf::from("a\0b"), three.clone()),
                ],
                vec![
                    (PathBuf::from("b"), Vec::new()),
                    (PathBuf::from("/c"), three.clone()),
                ],
                vec![
                    (PathBuf::from("b"), Vec::new()),
                    (PathBuf::from(""), three.clone()),
                ],
                vec![
                    (PathBuf::from("b"), Vec::new()),
                    (PathBuf::from("c"), vec![(0..1, v[0][..3].to_vec())]),
                ],
            ] {
                assert!(store.add_files(&refused).is_err(), "{refused:?}");
            }
            assert!(store.add(&[(PathBuf::from("a\0b"), v[0].clone())]).is_err());
            assert_eq!(store.len(), len);
            assert_eq!(store.rows_of(Path::new("b")).unwrap(), all[6].1);
            store
                .add_files(&[(PathBuf::from("a b"), Vec::new())])
                .unwrap();
            assert!(store.rows_of(Path::new("a b")).unwrap().is_empty());
            store.forget(&[PathBuf::from("a")]).unwrap();
            flush(&mut store);
            let left = ["a\u{1}", "a.txt", "a0", "b"].map(PathBuf::from);
            assert_eq!(store.paths_below(Path::new("")).unwrap(), left);
            assert_eq!(store.len(), 8);
            // Each file once, at its best passage.
            let found = store.nearest(&v[4], 10, Path::new(""), &none).unwrap();
            assert_eq!(found[0].path, PathBuf::from("a.txt"));
            assert_eq!(found[0].range, Some(10..20));
            let mut paths: Vec<PathBuf> = found.into_iter().map(|n| n.path).collect();
            paths.sort_by_key(|p| key_of(p).unwrap());
            assert_eq!(paths, left);
            if flushed {
                let store = Store::open(dir.path(), PRINT, dims, Kind::F32).unwrap();
                assert_eq!(store.paths_below(Path::new("")).unwrap(), left);
                assert_eq!(store.rows_of(Path::new("a0")).unwrap(), all[5].1);
            }
        }
    }

    /// A file's rows come back in the order of their passages, each its
    /// range and its vector as kept: an `f32` one as given, an `int8` one
    /// within half its scale of it; one of its own with an empty range;
    /// written, added, or read from a segment not checked yet (checked
    /// first). Its vectors damaged, the segment is left out.
    #[test]
    fn rows_of_a_file_come_back_as_kept() {
        for kind in [Kind::F32, Kind::Int8] {
            let dir = scratch();
            let dims = 24;
            let mut rng = Rng(79);
            let mut store = Store::open(dir.path(), PRINT, dims, kind).unwrap();
            let f = passages(9, || rng.unit(dims));
            let mut shuffled = f.clone();
            shuffled.reverse();
            let own = rng.unit(dims);
            store
                .add_files(&[(PathBuf::from("dir/f"), shuffled)])
                .unwrap();
            store.add(&[(PathBuf::from("dir/g"), own.clone())]).unwrap();
            let kept = |rows: &[(Range<u32>, Vec<f32>)]| -> Vec<(Range<u32>, Vec<f32>)> {
                rows.iter()
                    .map(|(r, v)| (r.clone(), as_kept(kind, v)))
                    .collect()
            };
            let check = |store: &Store| {
                let rows = store.rows_of(Path::new("dir/f")).unwrap();
                assert_eq!(rows, kept(&f));
                for ((_, got), (_, given)) in rows.iter().zip(&f) {
                    let scale = given.iter().fold(0f32, |m, x| m.max(x.abs())) / 127.0;
                    for (a, b) in got.iter().zip(given) {
                        match kind {
                            Kind::F32 => assert_eq!(a.to_bits(), b.to_bits()),
                            Kind::Int8 => assert!((a - b).abs() <= scale / 2.0 + 1e-6),
                        }
                    }
                }
                assert_eq!(
                    store.rows_of(Path::new("dir/g")).unwrap(),
                    kept(&[(0..0, own.clone())])
                );
                assert!(store.rows_of(Path::new("dir")).unwrap().is_empty());
                assert!(store.rows_of(Path::new("nowhere")).unwrap().is_empty());
            };
            check(&store);
            store.flush().unwrap();
            check(&store);
            let store = Store::open(dir.path(), PRINT, dims, kind).unwrap();
            assert!(!store.segments[0].verified.load(Atomic::Relaxed));
            check(&store);
            assert!(store.segments[0].verified.load(Atomic::Relaxed));
            assert!(store.rows_of(Path::new("/dir/f")).is_err());
            assert!(store.rows_of(Path::new("")).is_err());
            flip(&dir.path().join("0.vec"), |_| HEADER as u64 + 5);
            let store = Store::open(dir.path(), PRINT, dims, kind).unwrap();
            assert!(store.rows_of(Path::new("dir/f")).is_err());
            assert!(!store.holds());
            assert!(store.rows_of(Path::new("dir/f")).unwrap().is_empty());
        }
    }

    /// A file or a folder moved takes its rows along, written and added:
    /// each its passage and its vector's bytes, so that every answer is
    /// the same to the bit, its paths renamed; what was at the place it
    /// went is let go of, and files beside it (a name it begins, one that
    /// begins it) stay. Moved to itself, or from nowhere, nothing changes.
    #[test]
    fn rows_moved_keep_their_vectors_to_the_bit() {
        for kind in [Kind::F32, Kind::Int8] {
            for flushed in [false, true] {
                let dir = scratch();
                let dims = 16;
                let mut rng = Rng(73);
                let none = CancelToken::new();
                let mut store = Store::open(dir.path(), PRINT, dims, kind).unwrap();
                let names = [
                    "dir-1/a",
                    "dir-1/b/c",
                    "dir-1/b/d",
                    "dir-1.txt",
                    "dir-10/e",
                    "moved/a",
                    "moved/dir/old",
                    "other/f",
                ];
                let files: Vec<(PathBuf, Vec<(Range<u32>, Vec<f32>)>)> = names
                    .iter()
                    .enumerate()
                    .map(|(i, n)| (PathBuf::from(n), passages(i % 3 + 1, || rng.unit(dims))))
                    .collect();
                store.add_files(&files).unwrap();
                if flushed {
                    store.flush().unwrap();
                }
                let added = passages(2, || rng.unit(dims));
                store
                    .add_files(&[(PathBuf::from("dir-1/b/new"), added)])
                    .unwrap();
                let rows = |store: &Store, path: &str| store.rows_of(Path::new(path)).unwrap();
                let before: HashMap<&str, Vec<(Range<u32>, Vec<f32>)>> = names
                    .iter()
                    .chain(&["dir-1/b/new"])
                    .map(|n| (*n, rows(&store, n)))
                    .collect();
                let queries: Vec<Vec<f32>> = (0..4).map(|_| rng.unit(dims)).collect();
                let answers = |store: &Store| -> Vec<Vec<ExactFile>> {
                    queries
                        .iter()
                        .map(|q| {
                            let mut found =
                                exact_files(store.nearest(q, 100, Path::new(""), &none).unwrap());
                            found.sort_by(|a, b| a.0.cmp(&b.0));
                            found
                        })
                        .collect()
                };
                let then = answers(&store);
                let len = store.len();
                let moving = |store: &mut Store, from: &str, to: &str| {
                    store.move_rows(Path::new(from), Path::new(to)).unwrap()
                };
                assert_eq!(moving(&mut store, "dir-1/a", "dir-1/a"), 0);
                assert_eq!(moving(&mut store, "nowhere", "dir-1/a"), 0);
                assert_eq!(answers(&store), then);
                assert_eq!(
                    moving(&mut store, "dir-1/a", "moved/a"),
                    before["dir-1/a"].len() as u64
                );
                assert_eq!(
                    moving(&mut store, "dir-1", "moved/dir"),
                    ["b/c", "b/d", "b/new"]
                        .iter()
                        .map(|n| before[format!("dir-1/{n}").as_str()].len() as u64)
                        .sum::<u64>()
                );
                let renamed = |path: &Path| -> PathBuf {
                    if path == Path::new("dir-1/a") {
                        PathBuf::from("moved/a")
                    } else if let Ok(rest) = path.strip_prefix("dir-1") {
                        Path::new("moved/dir").join(rest)
                    } else {
                        path.to_owned()
                    }
                };
                let want: Vec<Vec<ExactFile>> = then
                    .iter()
                    .map(|found| {
                        let mut found: Vec<ExactFile> = found
                            .iter()
                            .filter(|(p, ..)| p != Path::new("moved/a"))
                            .map(|(p, s, r)| (renamed(p), *s, r.clone()))
                            .collect();
                        found.sort_by(|a, b| a.0.cmp(&b.0));
                        found
                    })
                    .collect();
                assert_eq!(answers(&store), want);
                assert_eq!(rows(&store, "moved/a"), before["dir-1/a"]);
                for n in ["b/c", "b/d", "b/new"] {
                    assert_eq!(
                        rows(&store, &format!("moved/dir/{n}")),
                        before[format!("dir-1/{n}").as_str()]
                    );
                }
                for n in ["dir-1.txt", "dir-10/e", "moved/dir/old", "other/f"] {
                    assert_eq!(rows(&store, n), before[n], "{n}");
                }
                assert!(store.paths_below(Path::new("dir-1")).unwrap().is_empty());
                assert_eq!(store.len(), len - before["moved/a"].len() as u64);
                assert!(
                    store
                        .move_rows(Path::new("/dir-1"), Path::new("x"))
                        .is_err()
                );
                assert!(store.move_rows(Path::new("x"), Path::new("")).is_err());
                store.flush().unwrap();
                let store = Store::open(dir.path(), PRINT, dims, kind).unwrap();
                assert_eq!(answers(&store), want);
            }
        }
    }

    /// The files of a model: each its passages.
    type Passages = BTreeMap<PathBuf, Vec<(Range<u32>, Vec<f32>)>>;

    /// The answers of `store` are the brute force's over `model`'s files,
    /// each at its best passage, as kept, in double precision; it holds
    /// their rows and names each once.
    fn check_files(store: &Store, model: &Passages, rng: &mut Rng) {
        let none = CancelToken::new();
        for k in [1, 10, 50, 5000] {
            for _ in 0..4 {
                let q = rng.unit(store.dims());
                let found = store.nearest(&q, k, Path::new(""), &none).unwrap();
                let mut want: Vec<(PathBuf, f32, Range<u32>)> = model
                    .iter()
                    .map(|(path, rows)| {
                        let (range, s) = rows
                            .iter()
                            .map(|(r, v)| {
                                let s: f64 = as_kept(store.kind(), v)
                                    .iter()
                                    .zip(&q)
                                    .map(|(a, b)| f64::from(*a) * f64::from(*b))
                                    .sum();
                                (r.clone(), s)
                            })
                            .max_by(|a, b| a.1.total_cmp(&b.1))
                            .unwrap();
                        (path.clone(), s as f32, range)
                    })
                    .collect();
                want.sort_by(|a, b| b.1.total_cmp(&a.1));
                want.truncate(k);
                let got: Vec<(PathBuf, f32)> =
                    found.iter().map(|n| (n.path.clone(), n.score)).collect();
                let paths: Vec<(PathBuf, f32)> =
                    want.iter().map(|(p, s, _)| (p.clone(), *s)).collect();
                same(&got, &paths);
                for (n, (p, _, r)) in found.iter().zip(&want) {
                    if n.path == *p {
                        assert_eq!(n.range.as_ref(), Some(r), "{p:?}");
                    }
                }
            }
        }
        let rows: usize = model.values().map(Vec::len).sum();
        assert_eq!(store.len(), rows as u64);
        assert_eq!(store.paths_below(Path::new("")).unwrap().len(), model.len());
    }

    /// One change a merge races with, of files of passages: a file added,
    /// one added again (more passages or fewer), one forgotten, a folder
    /// forgotten, a file moved, a flush.
    fn change_files(store: &mut Store, model: &mut Passages, rng: &mut Rng, dims: usize) {
        let pick = |model: &Passages, rng: &mut Rng| {
            let len = model.len() as u64;
            (len > 0).then(|| {
                model
                    .keys()
                    .nth((rng.next() % len) as usize)
                    .unwrap()
                    .clone()
            })
        };
        match rng.next() % 14 {
            0..=2 => {
                let path = name(1000 + (rng.next() % 1000) as usize);
                let rows = passages(1 + (rng.next() % 6) as usize, || rng.unit(dims));
                store.add_files(&[(path.clone(), rows.clone())]).unwrap();
                model.insert(path, rows);
            }
            3..=6 => {
                if let Some(path) = pick(model, rng) {
                    let rows = passages(1 + (rng.next() % 6) as usize, || rng.unit(dims));
                    store.add_files(&[(path.clone(), rows.clone())]).unwrap();
                    model.insert(path, rows);
                }
            }
            7..=8 => {
                if let Some(path) = pick(model, rng) {
                    store.forget(std::slice::from_ref(&path)).unwrap();
                    model.remove(&path);
                }
            }
            9 => {
                let folder = PathBuf::from(format!("dir-{}", rng.next() % 7));
                store.forget(std::slice::from_ref(&folder)).unwrap();
                model.retain(|p, _| !p.starts_with(&folder));
            }
            10..=11 => {
                if let Some(path) = pick(model, rng) {
                    let to = name(2000 + (rng.next() % 1000) as usize);
                    store.move_rows(&path, &to).unwrap();
                    let rows = model.remove(&path).unwrap();
                    model.insert(to, rows);
                }
            }
            _ => store.flush().unwrap(),
        }
    }

    /// Files of passages added, added again, moved and forgotten while a
    /// merge apart writes: the store answers as the brute force over the
    /// files that live, before and after it is opened again, and its
    /// folder holds its list and segments alone.
    #[test]
    fn a_merge_apart_keeps_the_passages_changed_meanwhile() {
        for (seed, kind) in [(5, Kind::F32), (6, Kind::Int8), (7, Kind::F32)] {
            let dir = scratch();
            let dims = 12;
            let mut rng = Rng(seed);
            let mut model = Passages::new();
            let mut store = Store::open(dir.path(), PRINT, dims, kind).unwrap();
            for s in 0..12 {
                let files: Vec<(PathBuf, Vec<(Range<u32>, Vec<f32>)>)> = (s * 50..s * 50 + 25 + s)
                    .map(|i| (name(i), passages(i % 5 + 1, || rng.unit(dims))))
                    .collect();
                store.add_files(&files).unwrap();
                model.extend(files);
                store.flush().unwrap();
            }
            assert!(store.merge_due());
            let lock = Arc::new(RwLock::new(store));
            let model = Arc::new(Mutex::new(model));
            let acts = Arc::new(AtomicU64::new(0));
            let (held, kept, acted) = (Arc::clone(&lock), Arc::clone(&model), Arc::clone(&acts));
            let mut ops = Rng(seed + 100);
            while_merging(move |_| {
                if acted.load(Atomic::Relaxed) >= 12 || !ops.next().is_multiple_of(40) {
                    return;
                }
                acted.fetch_add(1, Atomic::Relaxed);
                let mut store = held.try_write().expect("the merge holds no lock");
                let mut model = kept.lock();
                for _ in 0..4 {
                    change_files(&mut store, &mut model, &mut ops, dims);
                }
            });
            let merged = Store::merge_apart(|| Some(lock.write()), &CancelToken::new());
            while_merging(|_| {});
            assert!(merged.unwrap());
            assert!(acts.load(Atomic::Relaxed) >= 4, "changed while merging");
            let model = model.lock().clone();
            let mut store = lock.write();
            check_files(&store, &model, &mut rng);
            store.flush().unwrap();
            holds_its_files_alone(dir.path(), &store);
            let store = Store::open(dir.path(), PRINT, dims, kind).unwrap();
            assert!(store.holds());
            check_files(&store, &model, &mut rng);
        }
    }
}
