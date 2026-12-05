//! The trigram index of one root (ADR-090): what its files read as text,
//! for `content:`. It names the files a pattern can match, never fewer,
//! and the searcher decides on each.
//!
//! Documents are buffered as they come ([`Index::add`]) and written as a
//! segment ([`Index::flush`]) once about [`SEGMENT_BYTES`] of text is
//! buffered, or when the caller chooses; a segment is written once and
//! never again. A document removed, replaced or renamed is told in the
//! list of segments (tombstones, paths since), and a merge
//! ([`merge_apart`]: written without the index's lock, so that searches
//! read it meanwhile) folds a segment whose tombstones pass a quarter of
//! it, or the smallest past [`MAX_SEGMENTS`], at most [`MERGE_BYTES`] of
//! text at once, into a new one in the background. Nothing is
//! global: an index is opened when a search or the harvest needs it and
//! let go of after; a search reads of each segment only the blocks of its
//! directory and of its posting lists that it needs (`segment`). One
//! writer at a time: the Skwir whose harvest runs holds the
//! user's lock while it writes, and another, whose index in memory is then
//! behind, opens it again when the list on disk changed
//! ([`Index::reopen_if_changed`]).

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::ops::Bound;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use skwir_core::CancelToken;

use crate::plan::{self, Pattern, Tq};
use crate::segment::{self, Blocks, DocEntry, List, Listed, Lists, Recent, Segment, Version, Why};

/// A segment holds about this much text: it bounds what building one
/// holds at once, and few segments keep the trigram tables each repeats
/// few.
pub const SEGMENT_BYTES: u64 = 32 << 20;
/// Trigrams of the buffered documents (four bytes each) past which they
/// are written whatever their text: writing a segment holds three times
/// them.
const PENDING_TRIGRAMS: usize = 8 << 20;
/// Segments past which the smallest are merged.
pub const MAX_SEGMENTS: usize = 16;
/// The text one merge of the smallest segments holds at most. A merge
/// reads its sources' posting lists a block of each at a time and builds
/// the new ones in memory, so this bounds what it holds, and how long the
/// index's lock is held to hand it back. Measured with layout 1 (which
/// read the sources' lists whole) on a home of 10.6 GB of text in 311
/// segments (2026-12-04): 21 merges in 25 s, 0.25 GB above the index
/// open, the lock held 0.26 s at most; all of them in one merge, 22 s,
/// 3.6 GB, the lock held 1.8 s. A root of more text than
/// [`MAX_SEGMENTS`] times this keeps more segments, each about this size,
/// and a text is merged about once.
pub const MERGE_BYTES: u64 = 16 * SEGMENT_BYTES;
/// Merges run in place at most this many times in one call.
const MERGES_AT_ONCE: usize = 64;

/// A file's text, to be indexed.
#[derive(Clone, Copy, Debug)]
pub struct Doc<'a> {
    /// Its path under the root.
    pub path: &'a Path,
    /// Its file's kept identity (`FileId::kept_as`), opaque here.
    pub identity: &'a [u8],
    pub version: Version,
    /// What `content:` matches of it: a document's text as `keys::TEXT`
    /// keeps it, its parts parted by a form feed (`fields::PART`), or a
    /// text file's bytes as the searcher reads them (not always UTF-8).
    pub text: &'a [u8],
}

/// A file's text handed piece by piece as the harvest reads it (a text file
/// read to its end, never held whole), made into what [`Index::add`] keeps
/// of a text: its trigrams, its length and where its parts begin, the same
/// as of the pieces joined (its parts within its first `fields::TEXT_MAX`).
pub(crate) struct Streaming {
    tris: plan::Trigrams,
    len: u64,
    parts: Vec<u8>,
    /// Where the last part began.
    last: u64,
}

impl Streaming {
    pub(crate) fn new() -> Streaming {
        Streaming {
            tris: plan::Trigrams::new(),
            len: 0,
            parts: Vec::new(),
            last: 0,
        }
    }

    /// The next piece of the text.
    pub(crate) fn piece(&mut self, text: &[u8]) {
        self.tris.feed(text);
        // Its parts within the first `TEXT_MAX`, as much as a document's
        // text holds: bounded whatever the text's length (a file of form
        // feeds).
        let within = usize::try_from(PARTS_WITHIN.saturating_sub(self.len))
            .map_or(text.len(), |within| within.min(text.len()));
        segment::parts_into(&text[..within], self.len, &mut self.last, &mut self.parts);
        self.len += text.len() as u64;
    }

    /// What the pieces made, for [`Index::add_streamed`].
    pub(crate) fn finish(self) -> Streamed {
        Streamed(parking_lot::Mutex::new(Some(Made {
            tris: self.tris.finish(),
            len: self.len,
            parts: self.parts.into_boxed_slice(),
        })))
    }
}

/// Where in a text read piece by piece its parts are recorded: within what
/// the text field holds of a document's text.
const PARTS_WITHIN: u64 = skwir_core::fields::TEXT_MAX as u64;

/// What [`Streaming`] made of a text, until [`Index::add_streamed`] takes
/// it: shared with the batch the harvest hands, it is moved out, not
/// copied, so its trigrams are held once.
#[derive(Debug)]
pub(crate) struct Streamed(parking_lot::Mutex<Option<Made>>);

#[derive(Debug)]
struct Made {
    /// Its distinct trigrams, sorted.
    tris: Vec<u32>,
    len: u64,
    parts: Box<[u8]>,
}

/// The files a pattern can match under the root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Candidates {
    /// Any: the plan narrows nothing (no trigram is left of it), or the
    /// search was cancelled. The caller scans.
    All,
    /// These, by their paths under the root; every other file indexed
    /// cannot match.
    Some(Vec<PathBuf>),
}

/// Where a document is: a segment's, or the buffer's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Stored { seg: u64, doc: u32 },
    Pending(u32),
}

/// A segment as the index holds it now: what its file says, with the
/// documents removed and renamed since.
#[derive(Debug)]
struct Live {
    seg: Arc<Segment>,
    /// One bit a document: removed or replaced.
    dead: Vec<u64>,
    dead_count: usize,
    dead_text: u64,
    /// Documents' paths since they were renamed.
    renamed: HashMap<u32, Arc<[u8]>>,
}

impl Live {
    fn new(seg: Arc<Segment>) -> Live {
        Live {
            dead: vec![0; seg.docs.len().div_ceil(64)],
            dead_count: 0,
            dead_text: 0,
            renamed: HashMap::new(),
            seg,
        }
    }

    fn is_dead(&self, d: u32) -> bool {
        is_set(&self.dead, d)
    }

    fn kill(&mut self, d: u32) {
        if !self.is_dead(d) {
            self.dead[d as usize / 64] |= 1 << (d % 64);
            self.dead_count += 1;
            self.dead_text += self.seg.docs[d as usize].text;
            self.renamed.remove(&d);
        }
    }

    fn path(&self, d: u32) -> &Arc<[u8]> {
        self.renamed
            .get(&d)
            .unwrap_or(&self.seg.docs[d as usize].path)
    }

    fn live_text(&self) -> u64 {
        self.seg.text - self.dead_text
    }

    /// Whether its tombstones and renames pass a quarter of it.
    fn dirty(&self) -> bool {
        (self.dead_count + self.renamed.len()) * 4 > self.seg.docs.len()
    }

    fn listed(&self) -> Listed {
        let dead = (0..self.seg.docs.len() as u32)
            .filter(|&d| self.is_dead(d))
            .collect();
        let mut renamed: Vec<(u32, Arc<[u8]>)> =
            self.renamed.iter().map(|(&d, p)| (d, p.clone())).collect();
        renamed.sort_unstable_by_key(|(d, _)| *d);
        Listed {
            number: self.seg.number,
            file_bytes: self.seg.file_bytes,
            table_hash: self.seg.table_hash,
            dead,
            renamed,
        }
    }
}

fn is_set(bits: &[u64], d: u32) -> bool {
    bits.get(d as usize / 64)
        .is_some_and(|w| w & (1 << (d % 64)) != 0)
}

#[derive(Debug)]
struct PendingDoc {
    entry: DocEntry,
    /// Its trigrams in the buffer's.
    tris: Range<usize>,
    dead: bool,
}

/// A document as an op found it. Done again on what another Skwir wrote
/// since, an op touches only that same document (its file, at its
/// version), never one written at its path since.
#[derive(Clone, Debug)]
struct Seen {
    path: Arc<[u8]>,
    identity: Arc<[u8]>,
    version: Version,
}

/// What was done to the index since its list was last written, done
/// again on it as another Skwir wrote it ([`Index::reopen_if_changed`]),
/// or as it is opened again after it was let go of ([`Unwritten`]).
#[derive(Clone, Debug)]
enum Op {
    /// Documents removed.
    Kill(Vec<Seen>),
    /// Documents moved, each to its path now.
    Move(Vec<(Seen, Arc<[u8]>)>),
}

/// What an index was told since its list was last written, taken out of
/// it to be kept while it is let go of, then given to it opened again
/// ([`Index::take_unwritten`], [`Index::replay`]): small, a few paths.
#[derive(Debug, Default)]
pub struct Unwritten(Vec<Op>);

impl Unwritten {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `later`'s after these.
    pub fn extend(&mut self, later: Unwritten) {
        self.0.extend(later.0);
    }
}

/// Documents added since the last segment was written.
#[derive(Debug, Default)]
struct Pending {
    docs: Vec<PendingDoc>,
    /// Each document's distinct trigrams, sorted, one after the other.
    tris: Vec<u32>,
    /// Their text, the replaced ones' included.
    text: u64,
    /// A map of every trigram, while documents are added.
    seen: Option<Box<[u64]>>,
}

/// The trigram index of one root's files, kept in a folder of its own.
#[derive(Debug)]
pub struct Index {
    dir: PathBuf,
    /// The next segment's number.
    next: u64,
    segments: BTreeMap<u64, Live>,
    pending: Pending,
    /// Every document by its path now.
    paths: BTreeMap<Arc<[u8]>, Slot>,
    /// Every document by its file's identity.
    identities: HashMap<Arc<[u8]>, Vec<Slot>>,
    /// Files to remove once the list no longer names them.
    dropped: Vec<PathBuf>,
    /// Whether the list on disk is behind.
    /// Let go of with its folder (forgotten, taken away): writes nothing
    /// more, so that no merge, flush or save makes its folder again.
    let_go: bool,
    changed: bool,
    list_bytes: u64,
    /// Why it opened empty.
    opened: Option<Why>,
    /// A segment's posting lists were found damaged since.
    damaged: AtomicBool,
    /// [`MERGE_BYTES`], but in a test or a measurement.
    merge_bytes: u64,
    /// The sizes of the blocks its segments are written in.
    blocks: Blocks,
    /// The blocks its searches read lately, kept while it is open.
    recent: Recent,
    /// The stamp of the list on disk as it last read or wrote it
    /// (`segment::list_stamp`): `None` where there was none.
    stamp: Option<[u8; 32]>,
    /// What was removed, forgotten and renamed since.
    since_saved: Vec<Op>,
}

fn bytes_of(path: &Path) -> &[u8] {
    path.as_os_str().as_encoded_bytes()
}

fn path_of_bytes(bytes: &[u8]) -> Cow<'_, Path> {
    match skwir_core::os_path::from_bytes_ref(bytes) {
        Cow::Borrowed(s) => Cow::Borrowed(Path::new(s)),
        Cow::Owned(s) => Cow::Owned(PathBuf::from(s)),
    }
}

impl Index {
    fn empty(dir: &Path) -> Index {
        Index {
            dir: dir.to_owned(),
            next: 0,
            segments: BTreeMap::new(),
            pending: Pending::default(),
            paths: BTreeMap::new(),
            identities: HashMap::new(),
            dropped: Vec::new(),
            let_go: false,
            changed: false,
            list_bytes: 0,
            opened: None,
            damaged: AtomicBool::new(false),
            merge_bytes: MERGE_BYTES,
            blocks: Blocks::default(),
            recent: Recent::default(),
            stamp: None,
            since_saved: Vec::new(),
        }
    }

    /// Merge at most `bytes` of text at once, in place of
    /// [`MERGE_BYTES`]: for a test at its scale, or a measurement.
    #[doc(hidden)]
    pub fn merge_at_most(&mut self, bytes: u64) {
        self.merge_bytes = bytes;
    }

    /// Write its segments in blocks of `list` bytes of posting lists and
    /// `dir` trigrams of the directory, in place of the layout's: for a
    /// test, which reads lists across many blocks.
    #[doc(hidden)]
    pub fn blocks_of(&mut self, list: u32, dir: u32) {
        self.blocks = Blocks::of(list, dir);
    }

    /// The index kept in `dir`: empty where there is none, and where it
    /// cannot be read as written (another layout, damaged, unreadable:
    /// [`Index::rebuild_because`] says why), to be built again. Reads its
    /// list and its segments' tables, not their posting lists; never
    /// panics. Segment files the list does not name (a write cut short,
    /// an index that opened empty) and files a write left beside them
    /// are removed once a list is written.
    pub fn open(dir: &Path) -> Index {
        let mut index = match Self::read(dir) {
            Ok(Some(index)) => index,
            Ok(None) => Index::empty(dir),
            Err(why) => {
                tracing::debug!(?why, "the text index opened empty");
                let mut index = Index::empty(dir);
                index.opened = Some(why);
                index.changed = true;
                // The list it could not read is not one another Skwir wrote
                // since.
                index.stamp = segment::list_stamp(dir);
                index
            }
        };
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if name
                    .as_encoded_bytes()
                    .starts_with(segment::STAGED.as_bytes())
                {
                    index.dropped.push(entry.path());
                    continue;
                }
                let Some(number) = segment::segment_number(&name) else {
                    continue;
                };
                if !index.segments.contains_key(&number) {
                    index.dropped.push(entry.path());
                    index.next = index.next.max(number.saturating_add(1));
                }
            }
        }
        index
    }

    fn read(dir: &Path) -> Result<Option<Index>, Why> {
        let Some((list, stamp)) = segment::read_list(dir)? else {
            return Ok(None);
        };
        let mut index = Index::empty(dir);
        index.stamp = Some(stamp);
        index.next = list.next;
        index.list_bytes = segment::encode_list(&list).len() as u64;
        for listed in list.segments {
            if listed.number >= list.next || index.segments.contains_key(&listed.number) {
                return Err(Why::Damaged);
            }
            let seg = segment::read(dir, listed.number, listed.file_bytes, listed.table_hash)?;
            let docs = seg.docs.len();
            let mut live = Live::new(Arc::new(seg));
            for d in listed.dead {
                if d as usize >= docs || live.is_dead(d) {
                    return Err(Why::Damaged);
                }
                live.kill(d);
            }
            for (d, path) in listed.renamed {
                if d as usize >= docs || live.is_dead(d) {
                    return Err(Why::Damaged);
                }
                live.renamed.insert(d, path);
            }
            for d in 0..docs as u32 {
                if live.is_dead(d) {
                    continue;
                }
                let slot = Slot::Stored {
                    seg: listed.number,
                    doc: d,
                };
                if index.paths.insert(live.path(d).clone(), slot).is_some() {
                    return Err(Why::Damaged);
                }
                index
                    .identities
                    .entry(live.seg.docs[d as usize].identity.clone())
                    .or_default()
                    .push(slot);
            }
            index.segments.insert(listed.number, live);
        }
        Ok(Some(index))
    }

    /// Write the list of the index kept in `dir` again as layout `layout`
    /// says it: an index another release wrote, for a test.
    ///
    /// # Errors
    /// When the list cannot be read or written.
    #[doc(hidden)]
    pub fn relabel(dir: &Path, layout: u32) -> io::Result<()> {
        segment::relabel_list(dir, layout)
    }

    /// Why the index must be built again: it opened empty for this, or a
    /// segment's posting lists were found damaged since (a search then
    /// named every file of that segment). `None` for an index as written,
    /// or none yet.
    pub fn rebuild_because(&self) -> Option<Why> {
        self.opened
            .or_else(|| self.damaged.load(Ordering::Relaxed).then_some(Why::Damaged))
    }

    /// Forget every document; the next [`Index::flush`] writes an empty
    /// list and removes every segment: to build it again. Never kept to
    /// be done again ([`Index::reopen_if_changed`], [`Index::take_unwritten`]):
    /// what its caller does not write at once, opening it again undoes.
    /// Let go of it with its folder (its root forgotten, its folder taken
    /// away), under its lock: it writes nothing more (no flush, save or
    /// merge makes the folder again), whoever still holds it.
    pub fn let_go(&mut self) {
        self.let_go = true;
    }

    pub fn clear(&mut self) {
        self.dropped
            .extend(self.segments.values().map(|l| l.seg.file.clone()));
        self.segments.clear();
        self.recent = Recent::default();
        self.pending = Pending::default();
        self.paths.clear();
        self.identities.clear();
        self.changed = true;
        self.opened = None;
        self.damaged.store(false, Ordering::Relaxed);
        // Never done again on what another Skwir wrote since: a clear is
        // written at once by its caller, or not at all.
        self.since_saved.clear();
    }

    /// Whether the list on disk is not the one it last read or wrote:
    /// another Skwir wrote it since.
    pub fn changed_on_disk(&self) -> bool {
        segment::list_stamp(&self.dir) != self.stamp
    }

    /// Open it again from disk where another Skwir wrote its list since
    /// this one last read or wrote it ([`Index::changed_on_disk`]), so
    /// that this one neither answers from what it no longer holds nor
    /// writes over what the other wrote: what it buffered is kept, and
    /// what was removed, forgotten or renamed here since it last wrote is
    /// done again. Whether it was opened again.
    pub fn reopen_if_changed(&mut self) -> bool {
        if !self.changed_on_disk() {
            return false;
        }
        let mut fresh = Index::open(&self.dir);
        fresh.merge_bytes = self.merge_bytes;
        fresh.blocks = self.blocks;
        fresh.replay_ops(std::mem::take(&mut self.since_saved));
        fresh.adopt(std::mem::take(&mut self.pending));
        *self = fresh;
        true
    }

    /// What it was told since its list was last written, taken out: kept
    /// while it is let go of, given back with [`Index::replay`].
    pub fn take_unwritten(&mut self) -> Unwritten {
        Unwritten(std::mem::take(&mut self.since_saved))
    }

    /// Do again what an earlier opening of it was told and did not write:
    /// on the same documents only (their files, at the versions seen), so
    /// that what another Skwir wrote at their paths since stands.
    pub fn replay(&mut self, unwritten: Unwritten) {
        self.replay_ops(unwritten.0);
    }

    fn replay_ops(&mut self, ops: Vec<Op>) {
        for op in ops {
            match op {
                Op::Kill(seen) => {
                    let mut done = Vec::new();
                    for s in seen {
                        if let Some(slot) = self.matching(&s) {
                            self.paths.remove(&*s.path);
                            self.kill(slot);
                            done.push(s);
                        }
                    }
                    if !done.is_empty() {
                        self.since_saved.push(Op::Kill(done));
                    }
                }
                Op::Move(moves) => {
                    let mut done = Vec::new();
                    for (s, to) in moves {
                        // Another document at its new path now: left as it
                        // is, the next run reads the file where it is.
                        let Some(slot) = self.matching(&s) else {
                            continue;
                        };
                        if self.paths.contains_key(&*to) {
                            continue;
                        }
                        self.paths.remove(&*s.path);
                        self.place(slot, to.clone());
                        done.push((s, to));
                    }
                    if !done.is_empty() {
                        self.since_saved.push(Op::Move(done));
                    }
                }
            }
        }
    }

    /// The document at `seen`'s path where it is the one `seen` saw.
    fn matching(&self, seen: &Seen) -> Option<Slot> {
        let slot = *self.paths.get(&*seen.path)?;
        let entry = self.entry_of(slot);
        (entry.identity == seen.identity && entry.version == seen.version).then_some(slot)
    }

    /// The document in `slot` as it is at `path`.
    fn seen(&self, path: &Arc<[u8]>, slot: Slot) -> Seen {
        let entry = self.entry_of(slot);
        Seen {
            path: path.clone(),
            identity: entry.identity.clone(),
            version: entry.version,
        }
    }

    /// Put the document in `slot`, its path taken out, at `to`.
    fn place(&mut self, slot: Slot, to: Arc<[u8]>) {
        match slot {
            Slot::Stored { seg, doc } => {
                if let Some(live) = self.segments.get_mut(&seg) {
                    if live.seg.docs[doc as usize].path == to {
                        live.renamed.remove(&doc);
                    } else {
                        live.renamed.insert(doc, to.clone());
                    }
                    self.changed = true;
                }
            }
            Slot::Pending(i) => self.pending.docs[i as usize].entry.path = to.clone(),
        }
        self.paths.insert(to, slot);
    }

    /// Take the documents `pending` buffered, in place of what is indexed
    /// at their paths.
    fn adopt(&mut self, pending: Pending) {
        for p in pending.docs {
            if p.dead {
                continue;
            }
            if let Some(slot) = self.paths.remove(&*p.entry.path) {
                self.kill(slot);
            }
            let start = self.pending.tris.len();
            self.pending
                .tris
                .extend_from_slice(&pending.tris[p.tris.clone()]);
            let slot = Slot::Pending(self.pending.docs.len() as u32);
            self.identities
                .entry(p.entry.identity.clone())
                .or_default()
                .push(slot);
            self.paths.insert(p.entry.path.clone(), slot);
            self.pending.text += p.entry.text;
            self.pending.docs.push(PendingDoc {
                entry: p.entry,
                tris: start..self.pending.tris.len(),
                dead: false,
            });
        }
    }

    /// Whether it buffers documents not written yet: only within a run,
    /// which writes them. What it was told since its list was written is
    /// [`Index::take_unwritten`]'s.
    pub fn has_buffered(&self) -> bool {
        self.pending.docs.iter().any(|p| !p.dead)
    }

    /// Index `doc`, replacing what was indexed at its path. Buffered:
    /// [`Index::flush`] writes it, once [`Index::flush_due`] says so or
    /// when the caller chooses.
    pub fn add(&mut self, doc: Doc<'_>) {
        let seen = self
            .pending
            .seen
            .get_or_insert_with(|| vec![0; plan::SEEN_WORDS].into_boxed_slice());
        let start = self.pending.tris.len();
        plan::trigrams_into(doc.text, seen, &mut self.pending.tris);
        let parts = segment::parts_of(doc.text);
        self.push_doc(
            doc.path,
            doc.identity,
            doc.version,
            doc.text.len() as u64,
            parts,
            start,
        );
    }

    /// [`Index::add`] of a text read piece by piece ([`Streaming`]): the
    /// same document as `add` of the pieces joined, at `path` under the
    /// root, of the file `identity` at `version`. What it made is taken:
    /// added again, nothing is added.
    pub(crate) fn add_streamed(
        &mut self,
        path: &Path,
        identity: &[u8],
        version: Version,
        text: &Streamed,
    ) {
        let Some(text) = text.0.lock().take() else {
            return;
        };
        // Its trigrams, found as it was read: moved, not copied, where the
        // buffer holds none.
        let start = self.pending.tris.len();
        if start == 0 {
            self.pending.tris = text.tris;
        } else {
            self.pending.tris.extend_from_slice(&text.tris);
        }
        self.push_doc(path, identity, version, text.len, text.parts, start);
    }

    /// Buffer the document at `path`, replacing what was indexed there: its
    /// text's length and parts, its trigrams those the buffer holds from
    /// `start`.
    fn push_doc(
        &mut self,
        path: &Path,
        identity: &[u8],
        version: Version,
        len: u64,
        parts: Box<[u8]>,
        start: usize,
    ) {
        let path: Arc<[u8]> = bytes_of(path).into();
        if let Some(slot) = self.paths.remove(&*path) {
            // Done again where the document added is let go of unwritten.
            let seen = self.seen(&path, slot);
            self.since_saved.push(Op::Kill(vec![seen]));
            self.kill(slot);
        }
        let identity: Arc<[u8]> = match self.identities.get_key_value(identity) {
            Some((kept, _)) => kept.clone(),
            None => identity.into(),
        };
        let slot = Slot::Pending(self.pending.docs.len() as u32);
        self.identities
            .entry(identity.clone())
            .or_default()
            .push(slot);
        self.paths.insert(path.clone(), slot);
        self.pending.text += len;
        self.pending.docs.push(PendingDoc {
            entry: DocEntry {
                path,
                identity,
                version,
                text: len,
                parts,
            },
            tris: start..self.pending.tris.len(),
            dead: false,
        });
    }

    /// Whether the buffer holds a segment's worth: time to flush.
    pub fn flush_due(&self) -> bool {
        self.pending.text >= SEGMENT_BYTES || self.pending.tris.len() >= PENDING_TRIGRAMS
    }

    /// Mark the document in `slot` removed, and forget its identity there;
    /// its path is the caller's to forget.
    fn kill(&mut self, slot: Slot) {
        let identity = match slot {
            Slot::Stored { seg, doc } => {
                let Some(live) = self.segments.get_mut(&seg) else {
                    return;
                };
                live.kill(doc);
                self.changed = true;
                live.seg.docs[doc as usize].identity.clone()
            }
            Slot::Pending(i) => {
                let p = &mut self.pending.docs[i as usize];
                p.dead = true;
                p.entry.identity.clone()
            }
        };
        if let Some(slots) = self.identities.get_mut(&identity) {
            slots.retain(|s| *s != slot);
            if slots.is_empty() {
                self.identities.remove(&identity);
            }
        }
    }

    fn entry_of(&self, slot: Slot) -> &DocEntry {
        match slot {
            Slot::Stored { seg, doc } => &self.segments[&seg].seg.docs[doc as usize],
            Slot::Pending(i) => &self.pending.docs[i as usize].entry,
        }
    }

    fn path_of_slot(&self, slot: Slot) -> &Arc<[u8]> {
        match slot {
            Slot::Stored { seg, doc } => self.segments[&seg].path(doc),
            Slot::Pending(i) => &self.pending.docs[i as usize].entry.path,
        }
    }

    /// The paths indexed at `path` or below it, as a folder holds them.
    fn at_or_below(&self, path: &Path) -> Vec<Arc<[u8]>> {
        let prefix = bytes_of(path);
        self.paths
            .range::<[u8], _>((Bound::Included(prefix), Bound::Unbounded))
            .take_while(|(k, _)| k.starts_with(prefix))
            .filter(|(k, _)| path_of_bytes(k).starts_with(path))
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// Remove what is indexed at `path`, and below it for a folder: the
    /// number of files removed.
    pub fn remove(&mut self, path: &Path) -> usize {
        let gone = self.at_or_below(path);
        let mut seen = Vec::with_capacity(gone.len());
        for key in &gone {
            if let Some(slot) = self.paths.remove(&**key) {
                seen.push(self.seen(key, slot));
                self.kill(slot);
            }
        }
        if !seen.is_empty() {
            self.since_saved.push(Op::Kill(seen));
        }
        gone.len()
    }

    /// Remove what is indexed of the files of these identities, wherever
    /// they are: the number of files removed.
    pub fn forget(&mut self, identities: &[&[u8]]) -> usize {
        let mut seen = Vec::new();
        for identity in identities {
            let Some(slots) = self.identities.remove(*identity) else {
                continue;
            };
            for slot in slots {
                let path = self.path_of_slot(slot).clone();
                seen.push(self.seen(&path, slot));
                self.paths.remove(&path);
                self.kill(slot);
            }
        }
        let gone = seen.len();
        if !seen.is_empty() {
            self.since_saved.push(Op::Kill(seen));
        }
        gone
    }

    /// `from` moved to `to`, a file or a folder: what is indexed at and
    /// below it is there now, its text kept, and what was indexed there
    /// before is removed. The number of files moved.
    pub fn rename(&mut self, from: &Path, to: &Path) -> usize {
        let keys = self.at_or_below(from);
        let (from, to) = (bytes_of(from), bytes_of(to));
        // Every moved path out first: a new path may be an old one's.
        let moved: Vec<(Arc<[u8]>, Slot)> = keys
            .into_iter()
            .filter_map(|k| self.paths.remove(&*k).map(|slot| (k, slot)))
            .collect();
        let (mut killed, mut done) = (Vec::new(), Vec::with_capacity(moved.len()));
        for (old, slot) in &moved {
            let new: Arc<[u8]> = [to, &old[from.len()..]].concat().into();
            if let Some(other) = self.paths.remove(&*new) {
                killed.push(self.seen(&new, other));
                self.kill(other);
            }
            done.push((self.seen(old, *slot), new.clone()));
            self.place(*slot, new);
        }
        // What it replaced first, so that done again its new path is free.
        if !killed.is_empty() {
            self.since_saved.push(Op::Kill(killed));
        }
        if !done.is_empty() {
            self.since_saved.push(Op::Move(done));
        }
        moved.len()
    }

    /// The version of the file indexed at `path`: what the harvest
    /// compares, so a file read at this version is not read again.
    pub fn version_of(&self, path: &Path) -> Option<Version> {
        self.paths
            .get(bytes_of(path))
            .map(|&slot| self.entry_of(slot).version)
    }

    /// Every file indexed, by its path under the root, with its version.
    pub fn files(&self) -> impl Iterator<Item = (Cow<'_, Path>, Version)> + '_ {
        self.paths
            .iter()
            .map(|(k, &slot)| (path_of_bytes(k), self.entry_of(slot).version))
    }

    /// How many files are indexed.
    pub fn len(&self) -> usize {
        self.paths.len()
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// How many segments it has on disk.
    pub fn segments(&self) -> usize {
        self.segments.len()
    }

    /// What each segment on disk holds, counted: for a measurement.
    #[doc(hidden)]
    pub fn shapes(&self) -> Vec<segment::Shape> {
        self.segments.values().map(|l| l.seg.shape()).collect()
    }

    /// The bytes of the blocks its searches read that it keeps: for a
    /// measurement.
    #[doc(hidden)]
    pub fn recent_bytes(&self) -> usize {
        self.recent.bytes()
    }

    /// What it takes: its files on disk, and what the buffer will.
    pub fn bytes(&self) -> u64 {
        let stored: u64 = self.segments.values().map(|l| l.seg.file_bytes).sum();
        stored + self.list_bytes + self.pending_bytes()
    }

    /// What the buffer will take on disk once written.
    pub fn pending_bytes(&self) -> u64 {
        let docs: u64 = self
            .pending
            .docs
            .iter()
            .map(|p| {
                (p.entry.path.len() + p.entry.identity.len() + p.entry.parts.len() + 40) as u64
            })
            .sum();
        docs + 4 * self.pending.tris.len() as u64
    }

    /// The files under the root that can match `pattern`: every file
    /// indexed whose text can hold a match, those it cannot told apart
    /// by their trigrams, each segment's lists read by block as the plan
    /// needs them. [`Candidates::All`] when the pattern narrows nothing,
    /// or when `cancel` is cancelled. A segment whose posting lists cannot
    /// be read as written names all of its files (and one damaged is told
    /// by [`Index::rebuild_because`]): never fewer than match.
    pub fn candidates(&self, pattern: &Pattern, cancel: &CancelToken) -> Candidates {
        let tq = pattern.query();
        if *tq == Tq::All {
            return Candidates::All;
        }
        let mut out = Vec::new();
        for live in self.segments.values() {
            if cancel.is_cancelled() {
                return Candidates::All;
            }
            let docs = match live
                .seg
                .lists(&self.recent)
                .and_then(|mut lists| eval(&mut lists, tq))
            {
                Ok(docs) => docs,
                Err(why) => {
                    tracing::debug!(?why, "a text index segment's lists");
                    if why == Why::Damaged {
                        self.damaged.store(true, Ordering::Relaxed);
                    }
                    None
                }
            };
            let docs: Box<dyn Iterator<Item = u32>> = match docs {
                Some(docs) => Box::new(docs.into_iter()),
                None => Box::new(
                    (0..live.seg.docs.len() as u32).filter(|&d| live.seg.docs[d as usize].text > 0),
                ),
            };
            for d in docs {
                if (d as usize) < live.seg.docs.len() && !live.is_dead(d) {
                    out.push(path_of_bytes(live.path(d)).into_owned());
                }
            }
        }
        for p in &self.pending.docs {
            if !p.dead && plan::holds(tq, &self.pending.tris[p.tris.clone()]) {
                out.push(path_of_bytes(&p.entry.path).into_owned());
            }
        }
        Candidates::Some(out)
    }

    /// Write what was added as a segment, and the list of segments with
    /// what was removed and renamed. On failure what is in memory stays,
    /// to be written by a later call; nothing on disk changed but a file
    /// beside it, removed.
    pub fn flush(&mut self) -> io::Result<()> {
        if self.let_go {
            return Ok(());
        }
        let live: Vec<usize> = (0..self.pending.docs.len())
            .filter(|&i| !self.pending.docs[i].dead)
            .collect();
        if live.is_empty() {
            self.pending = Pending::default();
            return if self.changed { self.save() } else { Ok(()) };
        }
        let number = self.next;
        let mut pairs =
            Vec::with_capacity(live.iter().map(|&i| self.pending.docs[i].tris.len()).sum());
        let mut docs = Vec::with_capacity(live.len());
        for (j, &i) in live.iter().enumerate() {
            let p = &self.pending.docs[i];
            pairs.extend(
                self.pending.tris[p.tris.clone()]
                    .iter()
                    .map(|&t| u64::from(t) << 32 | j as u64),
            );
            docs.push(p.entry.clone());
        }
        let seg = segment::write(
            &self.dir,
            number,
            docs,
            segment::postings(pairs)?,
            self.blocks,
            segment::Folder::Make,
        )?;
        let file = seg.file.clone();
        self.segments.insert(number, Live::new(Arc::new(seg)));
        self.next = number + 1;
        if let Err(e) = self.save() {
            self.segments.remove(&number);
            self.next = number;
            let _ = std::fs::remove_file(file);
            return Err(e);
        }
        for (j, &i) in live.iter().enumerate() {
            let (old, new) = (
                Slot::Pending(i as u32),
                Slot::Stored {
                    seg: number,
                    doc: j as u32,
                },
            );
            let p = &self.pending.docs[i];
            if let Some(slot) = self.paths.get_mut(&*p.entry.path) {
                *slot = new;
            }
            if let Some(slots) = self.identities.get_mut(&*p.entry.identity) {
                slots
                    .iter_mut()
                    .filter(|s| **s == old)
                    .for_each(|s| *s = new);
            }
        }
        self.pending = Pending::default();
        Ok(())
    }

    /// Write the list as the index stands, then remove what it no longer
    /// names.
    fn save(&mut self) -> io::Result<()> {
        if self.let_go {
            return Ok(());
        }
        let list = List {
            next: self.next,
            segments: self.segments.values().map(Live::listed).collect(),
        };
        (self.list_bytes, self.stamp) =
            segment::write_list(&self.dir, &list).map(|(bytes, stamp)| (bytes, Some(stamp)))?;
        self.changed = false;
        self.since_saved.clear();
        for file in self.dropped.drain(..) {
            if let Err(error) = std::fs::remove_file(&file)
                && error.kind() != io::ErrorKind::NotFound
            {
                tracing::debug!(%error, "removing a text index segment");
            }
        }
        Ok(())
    }

    /// Whether segments are to be merged: one's tombstones and renames
    /// pass a quarter of it, or there are more than [`MAX_SEGMENTS`] and
    /// two of them hold no more than [`MERGE_BYTES`] together.
    pub fn merge_due(&self) -> bool {
        self.merge_group().is_some()
    }

    /// The segments to merge into one now: past [`MAX_SEGMENTS`], the
    /// smallest, as many as hold no more than [`MERGE_BYTES`] of text
    /// together, two at least; else one whose tombstones pass a quarter
    /// of it, written again without them.
    fn merge_group(&self) -> Option<Vec<u64>> {
        if self.segments.len() > MAX_SEGMENTS {
            let mut by_text: Vec<(u64, u64)> = self
                .segments
                .values()
                .map(|l| (l.live_text(), l.seg.number))
                .collect();
            by_text.sort_unstable();
            let (mut group, mut text) = (Vec::new(), 0u64);
            for (t, n) in by_text {
                if text + t > self.merge_bytes {
                    break;
                }
                group.push(n);
                text += t;
            }
            if group.len() > 1 {
                group.sort_unstable();
                return Some(group);
            }
        }
        self.segments
            .values()
            .find(|l| l.dirty())
            .map(|l| vec![l.seg.number])
    }

    /// A merge due, taken from the index to run without it
    /// ([`Merge::run`], on a worker, the caller's lock let go of), then
    /// handed back ([`Index::merged`]). `None` when none is due.
    pub fn merge_job(&mut self) -> Option<Merge> {
        let group = self.merge_group()?;
        let number = self.next;
        self.next += 1;
        Some(Merge {
            dir: self.dir.clone(),
            number,
            blocks: self.blocks,
            sources: group
                .iter()
                .map(|n| {
                    let live = &self.segments[n];
                    Source {
                        seg: live.seg.clone(),
                        dead: live.dead.clone(),
                        renamed: live.renamed.clone(),
                    }
                })
                .collect(),
        })
    }

    /// Take a merge's segment in place of those it merged: what was
    /// removed or renamed of them meanwhile is told of it. Discarded when
    /// one of them is gone since (another merge, a clear).
    pub fn merged(&mut self, merged: Merged) -> io::Result<()> {
        let Merged {
            number,
            segment,
            sources,
        } = merged;
        if self.let_go || sources.iter().any(|(n, _)| !self.segments.contains_key(n)) {
            if let Some(seg) = segment {
                let _ = std::fs::remove_file(&seg.file);
            }
            return Ok(());
        }
        let mut fresh = segment.map(|s| Live::new(Arc::new(s)));
        for (n, map) in &sources {
            let Some(old) = self.segments.remove(n) else {
                continue;
            };
            self.recent.forget(*n);
            self.dropped.push(old.seg.file.clone());
            for (d, &new) in map.iter().enumerate() {
                let Some(fresh) = fresh.as_mut().filter(|_| new != u32::MAX) else {
                    continue;
                };
                let d = d as u32;
                if old.is_dead(d) {
                    // Removed meanwhile: its path and identity are gone.
                    fresh.kill(new);
                    continue;
                }
                let now = old.path(d);
                if *now != fresh.seg.docs[new as usize].path {
                    fresh.renamed.insert(new, now.clone());
                }
                let (was, is) = (
                    Slot::Stored { seg: *n, doc: d },
                    Slot::Stored {
                        seg: number,
                        doc: new,
                    },
                );
                if let Some(slot) = self.paths.get_mut(&**now) {
                    *slot = is;
                }
                if let Some(slots) = self.identities.get_mut(&*old.seg.docs[d as usize].identity) {
                    slots
                        .iter_mut()
                        .filter(|s| **s == was)
                        .for_each(|s| *s = is);
                }
            }
        }
        if let Some(fresh) = fresh {
            self.segments.insert(number, fresh);
        }
        // Its number is not taken again, whatever was opened meanwhile.
        self.next = self.next.max(number + 1);
        self.changed = true;
        self.save()
    }

    /// Merge what is due, in place: for a caller that holds the index
    /// alone (a test). Whether a merge was made; stops when `cancel` is.
    /// Where searches read it meanwhile, [`merge_apart`].
    pub fn merge(&mut self, cancel: &CancelToken) -> io::Result<bool> {
        let mut merged = false;
        for _ in 0..MERGES_AT_ONCE {
            let Some(job) = self.merge_job() else {
                break;
            };
            let Some(done) = job.run(cancel)? else {
                break;
            };
            self.merged(done)?;
            merged = true;
        }
        Ok(merged)
    }
}

/// Merge what is due in the index `lock` gives, its lock let go of
/// while each merge is written ([`Index::merge_job`] and
/// [`Index::merged`] under it, [`Merge::run`] without): searches read the
/// index meanwhile, and wait only while a merge is taken or handed back.
/// At most `MERGES_AT_ONCE` merges; how many were made. Stops when
/// `cancel` is, a merge written then let go of.
///
/// # Errors
/// When a segment merged cannot be read (`InvalidData` where one is
/// damaged: the index is to be built again; another kind where the
/// system refused, the index kept as it is), or the merged segment or the
/// list is not written.
pub fn merge_apart<G>(lock: impl Fn() -> G, cancel: &CancelToken) -> io::Result<usize>
where
    G: std::ops::DerefMut<Target = Index>,
{
    let mut merged = 0;
    for _ in 0..MERGES_AT_ONCE {
        let Some(job) = lock().merge_job() else {
            break;
        };
        let Some(done) = job.run(cancel)? else {
            break;
        };
        let mut index = lock();
        if cancel.is_cancelled() {
            done.discard();
            break;
        }
        index.merged(done)?;
        merged += 1;
    }
    Ok(merged)
}

/// A segment as a merge took it.
#[derive(Debug)]
struct Source {
    seg: Arc<Segment>,
    dead: Vec<u64>,
    renamed: HashMap<u32, Arc<[u8]>>,
}

/// Segments to merge into one, taken from the index ([`Index::merge_job`]).
#[derive(Debug)]
pub struct Merge {
    dir: PathBuf,
    number: u64,
    blocks: Blocks,
    sources: Vec<Source>,
}

/// A merge's segment, written, for [`Index::merged`].
#[derive(Debug)]
pub struct Merged {
    number: u64,
    /// `None` when none of the documents merged lives.
    segment: Option<Segment>,
    /// Each source's number, and its documents' numbers in the new
    /// segment (`u32::MAX` for those removed).
    sources: Vec<(u64, Vec<u32>)>,
}

impl Merged {
    /// Let go of a merge not taken: its segment's file removed.
    fn discard(self) {
        if let Some(seg) = self.segment {
            let _ = std::fs::remove_file(&seg.file);
        }
    }
}

impl Merge {
    /// Write the merged segment, its documents those that live, their
    /// trigrams the sources' posting lists, read block by block: no text
    /// is read. `None` when `cancel` was cancelled first; an error when a
    /// source cannot be read (one damaged: the index is to be built
    /// again).
    pub fn run(self, cancel: &CancelToken) -> io::Result<Option<Merged>> {
        if cancel.is_cancelled() {
            return Ok(None);
        }
        let mut maps = Vec::with_capacity(self.sources.len());
        let mut docs = Vec::new();
        for s in &self.sources {
            let mut map = vec![u32::MAX; s.seg.docs.len()];
            for (d, slot) in map.iter_mut().enumerate() {
                if is_set(&s.dead, d as u32) {
                    continue;
                }
                *slot = docs.len() as u32;
                let mut entry = s.seg.docs[d].clone();
                if let Some(path) = s.renamed.get(&(d as u32)) {
                    entry.path = path.clone();
                }
                docs.push(entry);
            }
            maps.push(map);
        }
        let sources = self
            .sources
            .iter()
            .map(|s| s.seg.number)
            .zip(maps)
            .collect::<Vec<_>>();
        if docs.is_empty() {
            return Ok(Some(Merged {
                number: self.number,
                segment: None,
                sources,
            }));
        }
        // Each source's lists one after the other, a block of each held at
        // a time and no file: the union of their trigrams in order (the
        // least of the heads first), each trigram's documents from each
        // source in turn, numbered anew. A source none of whose documents
        // lives is not read.
        let mut heads = Vec::with_capacity(self.sources.len());
        for (s, (_, map)) in self.sources.iter().zip(&sources) {
            if map.iter().all(|&new| new == u32::MAX) {
                continue;
            }
            heads.push(Head {
                stream: s.seg.stream().map_err(unread)?,
                list: Vec::new(),
                map,
            });
        }
        let mut next = std::collections::BinaryHeap::with_capacity(heads.len());
        for (i, head) in heads.iter_mut().enumerate() {
            if let Some(key) = head.stream.next(&mut head.list).map_err(unread)? {
                next.push(std::cmp::Reverse((key, i)));
            }
        }
        let mut w = segment::ListWriter::default();
        let mut n = 0usize;
        while let Some(&std::cmp::Reverse((key, _))) = next.peek() {
            if n.is_multiple_of(4096) && cancel.is_cancelled() {
                return Ok(None);
            }
            n += 1;
            w.start(key);
            // The sources holding it, in their order.
            while let Some(&std::cmp::Reverse((k, i))) = next.peek()
                && k == key
            {
                next.pop();
                let head = &mut heads[i];
                for d in segment::list_docs(&head.list) {
                    if let Some(&new) = head.map.get(d as usize)
                        && new != u32::MAX
                    {
                        w.push(new);
                    }
                }
                if let Some(key) = head.stream.next(&mut head.list).map_err(unread)? {
                    next.push(std::cmp::Reverse((key, i)));
                }
            }
            w.end();
        }
        drop(heads);
        let postings = w.finish()?;
        if cancel.is_cancelled() {
            return Ok(None);
        }
        // Never in a folder made again: one gone was taken meanwhile.
        let segment = segment::write(
            &self.dir,
            self.number,
            docs,
            postings,
            self.blocks,
            segment::Folder::Kept,
        )?;
        Ok(Some(Merged {
            number: self.number,
            segment: Some(segment),
            sources,
        }))
    }
}

/// A source of a merge as it is read: its lists one after the other, the
/// list of its least trigram not merged yet, and its documents' numbers
/// in the merge.
struct Head<'a> {
    stream: segment::Stream<'a>,
    list: Vec<u8>,
    map: &'a [u32],
}

/// A source that cannot be read as written, as a merge says it: damaged
/// is `InvalidData` (the index is built again); refused by the system,
/// its file gone included, the system's kind (the index kept).
fn unread(why: Why) -> io::Error {
    match why {
        Why::Unreadable(kind) => io::Error::from(kind),
        _ => io::Error::new(io::ErrorKind::InvalidData, "a damaged text index segment"),
    }
}

/// The documents of a segment `tq` names: `None` for all of them. Its
/// lists are read as asked, the shortest first.
fn eval(lists: &mut Lists<'_>, tq: &Tq) -> Result<Option<Vec<u32>>, Why> {
    Ok(match tq {
        Tq::All => None,
        Tq::Tri(t) => Some(lists.docs(*t)?),
        Tq::And(v) => {
            // The shortest lists first: each intersection is no longer.
            let mut costed = Vec::with_capacity(v.len());
            for q in v {
                costed.push((cost(lists, q)?, q));
            }
            costed.sort_by_key(|(c, _)| *c);
            let mut acc: Option<Vec<u32>> = None;
            for (_, q) in costed {
                if let Some(list) = eval(lists, q)? {
                    let next = match acc {
                        None => list,
                        Some(a) => intersect(&a, &list),
                    };
                    let empty = next.is_empty();
                    acc = Some(next);
                    if empty {
                        break;
                    }
                }
            }
            acc
        }
        Tq::Or(v) => {
            let mut out = Vec::new();
            for q in v {
                let Some(docs) = eval(lists, q)? else {
                    return Ok(None);
                };
                out.extend(docs);
            }
            out.sort_unstable();
            out.dedup();
            Some(out)
        }
    })
}

/// What reading `tq`'s lists costs, in bytes.
fn cost(lists: &mut Lists<'_>, tq: &Tq) -> Result<u64, Why> {
    Ok(match tq {
        Tq::All => u64::MAX,
        Tq::Tri(t) => lists.cost(*t)?,
        Tq::And(v) => {
            let mut least = u64::MAX;
            for q in v {
                least = least.min(cost(lists, q)?);
            }
            least
        }
        Tq::Or(v) => {
            let mut sum = 0u64;
            for q in v {
                sum = sum.saturating_add(cost(lists, q)?);
            }
            sum
        }
    })
}

fn intersect(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                out.push(a[i]);
                i += 1;
                j += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod streamed {
    use super::*;

    /// A made-up text the same at every run: words of every case, accents
    /// and other scripts, lines, a form feed now and then.
    fn text(seed: u64, len: usize) -> Vec<u8> {
        const WORDS: [&str; 12] = [
            "Café",
            "naïve",
            "ZEBRA",
            "quartz",
            "\u{c}",
            "日本語",
            " ",
            "\n",
            "x",
            "ÉTÉ",
            "zeppelin",
            "aa",
        ];
        let mut state = seed;
        let mut out = Vec::with_capacity(len + 16);
        while out.len() < len {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            out.extend_from_slice(WORDS[usize::try_from(state % 12).unwrap()].as_bytes());
        }
        out
    }

    /// `text` cut in pieces at made-up places (anywhere, a character cut
    /// too: what is handed is bytes).
    fn pieces(text: &[u8], seed: u64) -> Vec<&[u8]> {
        let mut state = seed | 1;
        let mut out = Vec::new();
        let mut at = 0;
        while at < text.len() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let len = usize::try_from(state % 7_000).unwrap().min(text.len() - at);
            out.push(&text[at..at + len]);
            at += len;
        }
        out
    }

    /// A text made into a document piece by piece is the document `add`
    /// makes of all of it: its trigrams, its length, its parts, and what
    /// patterns name of it, written or not.
    #[test]
    fn a_text_streamed_is_indexed_as_the_whole_text_is() {
        for seed in 1..=6u64 {
            let text = text(seed, 300_000 + 1_000 * usize::try_from(seed).unwrap());
            let mut streaming = Streaming::new();
            for piece in pieces(&text, seed * 31) {
                streaming.piece(piece);
            }
            let streamed = streaming.finish().0.into_inner().unwrap();
            let mut seen = vec![0; plan::SEEN_WORDS];
            let mut tris = Vec::new();
            plan::trigrams_into(&text, &mut seen, &mut tris);
            assert_eq!(streamed.tris, tris);
            assert_eq!(streamed.len, text.len() as u64);
            assert_eq!(streamed.parts, segment::parts_of(&text));
        }
        // Parts past the first `TEXT_MAX` are not recorded: of a text of
        // form feeds alone, as many as within it.
        let feeds = vec![plan::PART; 3 << 20];
        let mut streaming = Streaming::new();
        for piece in feeds.chunks(1 << 20) {
            streaming.piece(piece);
        }
        let made = streaming.finish().0.into_inner().unwrap();
        let within = usize::try_from(PARTS_WITHIN).unwrap();
        assert_eq!(made.parts, segment::parts_of(&feeds[..within]));
        assert_eq!(made.len, 3 << 20);
        let tmp = tempfile::tempdir().unwrap();
        let (mut whole, mut piecewise) = (
            Index::open(&tmp.path().join("whole")),
            Index::open(&tmp.path().join("pieces")),
        );
        let version = |text: &[u8]| Version {
            size: text.len() as u64,
            modified: 7,
        };
        let texts: Vec<Vec<u8>> = (1..=8).map(|seed| text(seed, 40_000)).collect();
        for (i, text) in texts.iter().enumerate() {
            let path = PathBuf::from(format!("l'été/f{i}.txt"));
            let identity = format!("1:{i}").into_bytes();
            whole.add(Doc {
                path: &path,
                identity: &identity,
                version: version(text),
                text,
            });
            let mut streaming = Streaming::new();
            for piece in pieces(text, i as u64) {
                streaming.piece(piece);
            }
            piecewise.add_streamed(&path, &identity, version(text), &streaming.finish());
        }
        let docs = |index: &Index| {
            index
                .pending
                .docs
                .iter()
                .map(|p| {
                    let e = &p.entry;
                    (
                        (e.path.clone(), e.identity.clone(), e.version, e.text),
                        e.parts.clone(),
                        index.pending.tris[p.tris.clone()].to_vec(),
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(docs(&whole), docs(&piecewise));
        let cancel = CancelToken::new();
        let answers = |index: &Index| {
            ["zeppelin", "café\u{c}naïve", "日本", "x\nzebra", "quartzaa"]
                .iter()
                .map(|word| {
                    let pattern = Pattern::new(&regex_syntax::escape(word), false);
                    match index.candidates(&pattern, &cancel) {
                        Candidates::All => panic!("every file named"),
                        Candidates::Some(mut paths) => {
                            paths.sort();
                            paths
                        }
                    }
                })
                .collect::<Vec<_>>()
        };
        let before = answers(&whole);
        assert_eq!(before, answers(&piecewise));
        whole.flush().unwrap();
        piecewise.flush().unwrap();
        assert_eq!(answers(&whole), before);
        assert_eq!(answers(&piecewise), before);
    }
}
