//! A root's vectors as the harvest keeps every plugin's index of a root
//! (`harvest::RootIndex`, `docs/invariants/indexes.md`, "One index a
//! root"): the store of the root for the model in use ([`Store`]), what
//! it was told outside a run and did not write, and what a run handed it
//! and it did not write yet.
//!
//! A vector is made of a file's path below its root alone (`chunk`): what
//! is kept at a path is right wherever a file is there, whoever wrote it,
//! wherever the root is mounted.
//!
//! What plans tell it (a file or a folder renamed or moved within the
//! root, one let go of behind a rename that waits) is noted, never read
//! where it is told, and made by whoever uses the index next with the
//! model at hand, under its lock (`Vectors::apply`): a run handing it
//! files, a search, a run's checkpoint or end. So the harvest's record
//! follows a rename (no file read again for any index) and the index holds
//! what the record says, or says it does not (damaged, to be built
//! again). What it let go of outside a run and did not write is given
//! back as it opens again, under the locks every index of the plugin
//! shares, noted alike: made once it is used, kept where a file is at its
//! path then (one read there since by another Skwir).

use std::io;
use std::path::{Path, PathBuf};

use parking_lot::{RwLock, RwLockWriteGuard};
use skwir_core::cancel::CancelToken;
use skwir_core::harvest::{HOLDS, RootIndex};

use crate::chunk;
use crate::model::{Embed, vector_of};
use crate::store::{Kind, Store};

/// What a root's vectors are made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// Each file's name after its folders' (`chunk::of_path`): one row a
    /// file, made of its path, so made again when it moves.
    Names,
    /// The passages of each file's text (`chunk::passages`): rows a file,
    /// each with its passage's range in the text, which a move carries
    /// as they are (`Store::move_rows`).
    Passages,
}

/// How a root's vectors are kept for a model: what tells them from
/// another's, their length and how their values are kept. The context
/// each root's store is opened with (`RootIndex::Context`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    /// The model's fingerprint, how its chunks are made (`chunk::VERSION`,
    /// or `chunk::PASSAGES_VERSION` and how much of a text is read) and
    /// how the store lays them out (`store::LAYOUT`): what its store keeps
    /// in each segment, and the name of the folder its roots' stores are
    /// in, so another opens a folder of its own and the one before is
    /// removed.
    pub print: String,
    /// The model's fingerprint alone (its pack's).
    pub model: String,
    pub dims: usize,
    pub kind: Kind,
    pub tier: Tier,
}

impl Shape {
    /// The shape of a model whose fingerprint is `model` (its pack's),
    /// making vectors of `dims` values, kept as int8 (ADR-094 as amended
    /// 2026-12-08: the user's choice).
    pub fn of(model: &str, dims: usize) -> Shape {
        Shape {
            print: format!(
                "{model}-c{}-s{}",
                crate::chunk::VERSION,
                crate::store::LAYOUT
            ),
            model: model.to_owned(),
            dims,
            kind: Kind::Int8,
            tier: Tier::Names,
        }
    }

    /// The shape of the passages of files' texts, their first `kib`
    /// KiB, made by the model this shape's names are: a cut made
    /// otherwise, or another length read, is another index, every file's
    /// text embedded again.
    pub fn passages(&self, kib: u32) -> Shape {
        let model = &self.model;
        Shape {
            print: format!(
                "{model}-p{}-{kib}k-s{}",
                crate::chunk::PASSAGES_VERSION,
                crate::store::LAYOUT
            ),
            model: model.clone(),
            dims: self.dims,
            kind: Kind::Int8,
            tier: Tier::Passages,
        }
    }
}

/// A path let go of outside a run: as it is now, and under its root.
#[derive(Clone, Debug)]
struct Gone {
    path: PathBuf,
    rel: PathBuf,
}

/// A change told by a plan, or given back as the store opened again.
#[derive(Clone, Debug)]
enum Change {
    /// What was kept at `from` and below it (paths under the root) is at
    /// `to` now: made again of its new paths.
    Moved { from: PathBuf, to: PathBuf },
    /// What was kept at a path goes. `look`: given back as the store
    /// opened again, kept where a file is at its path now (read there
    /// since by another Skwir).
    Gone { gone: Gone, look: bool },
}

impl Change {
    /// As given back once the store opened again.
    fn given_back(self) -> Change {
        match self {
            Change::Gone { gone, .. } => Change::Gone { gone, look: true },
            moved @ Change::Moved { .. } => moved,
        }
    }
}

/// What a root's vectors were told outside a run and did not write.
#[derive(Debug, Default)]
pub struct Unwritten(Vec<Change>);

impl skwir_core::harvest::Unwritten for Unwritten {
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn extend(&mut self, later: Self) {
        self.0.extend(later.0);
    }
}

/// The vectors of one root for the model in use.
#[derive(Debug)]
pub struct Vectors {
    folder: PathBuf,
    shape: Shape,
    /// `None` where the shape was refused (no dimensions): damaged, no
    /// search rests on it.
    store: Option<Store>,
    /// Rows handed by a run and not written.
    buffered: u64,
    /// Rows made of what plans told ([`Vectors::apply`]) and not written:
    /// held in memory, so counted in its room, never kept from being let
    /// go of (the changes that made them are told again as it opens).
    made: u64,
    /// The changes told it made since it last wrote: told again where it
    /// opens again.
    since_written: Vec<Change>,
    /// The changes told it and not made yet: made once the model is at
    /// hand ([`Vectors::apply`]), in their order.
    pending: Vec<Change>,
    /// Why what it holds is not what the harvest's record says, where it
    /// is not: damaged until emptied to be built again.
    rebuild: Option<Rebuild>,
    /// Whether it held a list as it opened, was marked as holding what the
    /// harvest read, or wrote since: what it lacks then is damage, where a
    /// store with no list yet is only new.
    listed: bool,
    /// Its folder is let go of: it writes nothing more.
    let_go: bool,
}

/// Why an index is to be built again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rebuild {
    /// Changes told it could not be made.
    Unfollowed,
    /// Another Skwir wrote its list while rows handed here waited to be
    /// written: its flushes fail rather than write over the other's.
    WrittenElsewhere,
}

impl Vectors {
    /// The vectors kept in `folder` for `shape`: empty where there are
    /// none, left out (logged) where of another model or damaged.
    pub fn open(folder: &Path, shape: &Shape) -> Vectors {
        let store = match Store::open(folder, &shape.print, shape.dims, shape.kind) {
            Ok(store) => Some(store),
            Err(error) => {
                tracing::warn!(%error, folder = %folder.display(), "vectors not opened");
                None
            }
        };
        let listed = store.as_ref().is_some_and(Store::holds) || folder.join(HOLDS).is_file();
        Vectors {
            folder: folder.to_owned(),
            shape: shape.clone(),
            store,
            buffered: 0,
            made: 0,
            since_written: Vec::new(),
            pending: Vec::new(),
            rebuild: None,
            listed,
            let_go: false,
        }
    }

    /// The rows it holds.
    pub fn rows(&self) -> u64 {
        self.store.as_ref().map_or(0, Store::len)
    }

    /// Whether another Skwir wrote its list since it last read or wrote it.
    pub fn changed_on_disk(&self) -> bool {
        self.store.as_ref().is_some_and(Store::changed_on_disk)
    }

    /// Keep `rows`, each a path under the root and its vector, in place of
    /// what was kept at their paths: written at the next flush.
    ///
    /// # Errors
    /// A vector of another length, a path not under the root, a read of a
    /// segment that fails: none is kept then.
    pub fn add(&mut self, rows: &[(PathBuf, Vec<f32>)]) -> anyhow::Result<()> {
        let store = self.store.as_mut().ok_or_else(Self::refused)?;
        store.add(rows)?;
        self.buffered += rows.len() as u64;
        Ok(())
    }

    /// Keep `files`' passages, each file a path under the root and its
    /// rows (a passage's range in its text and its vector), in place of
    /// every row kept of it: none, and it is let go of. Written at the
    /// next flush.
    ///
    /// # Errors
    /// As [`Store::add_files`]: none is kept then.
    pub fn add_files(
        &mut self,
        files: &[(PathBuf, Vec<(std::ops::Range<u32>, Vec<f32>)>)],
    ) -> anyhow::Result<()> {
        let store = self.store.as_mut().ok_or_else(Self::refused)?;
        store.add_files(files)?;
        self.buffered += files.iter().map(|(_, rows)| rows.len() as u64).sum::<u64>();
        Ok(())
    }

    /// The rows kept of the file at `rel` (under the root), as kept: its
    /// passages' ranges and vectors, in the text's order.
    ///
    /// # Errors
    /// As [`Store::rows_of`]; none where its shape was refused.
    pub fn rows_of(&self, rel: &Path) -> anyhow::Result<Vec<(std::ops::Range<u32>, Vec<f32>)>> {
        self.store.as_ref().ok_or_else(Self::refused)?.rows_of(rel)
    }

    /// What was kept at `from` and below it (absolute, under `root`) is at
    /// `to` now, renamed or moved by a plan: noted, made once the model is
    /// at hand ([`Vectors::apply`]). Nothing is read.
    pub fn rename(&mut self, root: &Path, from: &Path, to: &Path) {
        let (Ok(from), Ok(to)) = (from.strip_prefix(root), to.strip_prefix(root)) else {
            return;
        };
        if from.as_os_str().is_empty() || to.as_os_str().is_empty() {
            return;
        }
        self.pending.push(Change::Moved {
            from: from.to_owned(),
            to: to.to_owned(),
        });
    }

    /// Whether changes told wait for the model ([`Vectors::apply`]).
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Make the changes told and given back, in their order, with `model`:
    /// what a file or a folder moved held, made again of its new paths;
    /// what went, let go of (kept where a file is at its path now, for
    /// what was given back). A name the model fails on is left out alone,
    /// as a run leaves it.
    ///
    /// # Errors
    /// A read of a segment that fails, or the model's file ([`Unread`]):
    /// what waited is let go of and it is damaged, to be built again (the
    /// harvest's record followed what it was told).
    ///
    /// [`Unread`]: crate::model::Unread
    pub fn apply(&mut self, model: &dyn Embed) -> anyhow::Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let pending = std::mem::take(&mut self.pending);
        let made = self.make(pending, model);
        if made.is_err() {
            self.rebuild.get_or_insert(Rebuild::Unfollowed);
        }
        made
    }

    fn make(&mut self, pending: Vec<Change>, model: &dyn Embed) -> anyhow::Result<()> {
        let store = self.store.as_mut().ok_or_else(Self::refused)?;
        // Removals one after another let go of together.
        let mut gone: Vec<PathBuf> = Vec::new();
        for change in pending {
            match change {
                Change::Gone { gone: g, look } => {
                    if !look || std::fs::symlink_metadata(&g.path).is_err() {
                        gone.push(g.rel.clone());
                        self.since_written.push(Change::Gone {
                            gone: g,
                            look: true,
                        });
                    }
                }
                Change::Moved { from, to } => {
                    if !gone.is_empty() {
                        store.forget(&std::mem::take(&mut gone))?;
                    }
                    // A passage says what it said wherever its file is.
                    if self.shape.tier == Tier::Passages {
                        self.made += store.move_rows(&from, &to)?;
                        self.since_written.push(Change::Moved { from, to });
                        continue;
                    }
                    let held = store.paths_below(&from)?;
                    if !held.is_empty() {
                        store.forget(std::slice::from_ref(&from))?;
                        let mut rows = Vec::with_capacity(held.len());
                        for old in held {
                            let Ok(rest) = old.strip_prefix(&from) else {
                                continue;
                            };
                            let new = if rest.as_os_str().is_empty() {
                                to.clone()
                            } else {
                                to.join(rest)
                            };
                            if let Some(vector) = vector_of(model, &chunk::of_path(&new), &new)? {
                                rows.push((new, vector));
                            }
                        }
                        store.add(&rows)?;
                        self.made += rows.len() as u64;
                    }
                    self.since_written.push(Change::Moved { from, to });
                }
            }
        }
        if !gone.is_empty() {
            store.forget(&gone)?;
        }
        Ok(())
    }

    /// Let go of what is kept at `paths` (absolute, under `root`) and below
    /// them: kept to be told again where it is let go of unwritten; after
    /// what waits for the model where some does (a file renamed, then
    /// removed).
    ///
    /// # Errors
    /// A read of a segment that fails.
    pub fn forget(&mut self, root: &Path, paths: &[PathBuf]) -> anyhow::Result<()> {
        let gone: Vec<Gone> = paths
            .iter()
            .filter_map(|path| {
                let rel = path.strip_prefix(root).ok()?;
                (!rel.as_os_str().is_empty()).then(|| Gone {
                    path: path.clone(),
                    rel: rel.to_owned(),
                })
            })
            .collect();
        if gone.is_empty() {
            return Ok(());
        }
        if !self.pending.is_empty() {
            self.pending.extend(
                gone.into_iter()
                    .map(|gone| Change::Gone { gone, look: false }),
            );
            return Ok(());
        }
        let store = self.store.as_mut().ok_or_else(Self::refused)?;
        let rels: Vec<PathBuf> = gone.iter().map(|g| g.rel.clone()).collect();
        store.forget(&rels)?;
        self.since_written.extend(
            gone.into_iter()
                .map(|gone| Change::Gone { gone, look: true }),
        );
        Ok(())
    }

    /// The `k` rows nearest `query`, best first, with their paths under the
    /// root.
    ///
    /// # Errors
    /// As [`Store::search`]; none where its shape was refused.
    pub fn search(
        &self,
        query: &[f32],
        k: usize,
        cancel: &CancelToken,
    ) -> anyhow::Result<Vec<(PathBuf, f32)>> {
        self.store
            .as_ref()
            .ok_or_else(Self::refused)?
            .search(query, k, cancel)
    }

    /// The `k` rows at `below` (a path under the root, empty for the whole
    /// root) and under it nearest `query`, best first, in one pass.
    ///
    /// # Errors
    /// As [`Store::search_below`]; none where its shape was refused.
    pub fn search_below(
        &self,
        query: &[f32],
        k: usize,
        below: &Path,
        cancel: &CancelToken,
    ) -> anyhow::Result<Vec<(PathBuf, f32)>> {
        self.store
            .as_ref()
            .ok_or_else(Self::refused)?
            .search_below(query, k, below, cancel)
    }

    fn refused() -> anyhow::Error {
        anyhow::anyhow!("vectors of a shape refused")
    }

    /// Open it again from disk, what it was told since it wrote and what
    /// waits made again once the model is at hand.
    fn reopen(&mut self) {
        let mut again: Vec<Change> = std::mem::take(&mut self.since_written);
        again.append(&mut self.pending);
        let rebuild = self.rebuild;
        *self = Vectors::open(&self.folder, &self.shape);
        self.rebuild = rebuild;
        self.pending = again;
    }
}

/// An error of the store as the harvest's index takes it.
fn io_error(error: &anyhow::Error) -> io::Error {
    io::Error::other(format!("{error:#}"))
}

impl RootIndex for Vectors {
    type Unwritten = Unwritten;
    type Context = Shape;

    fn open(folder: &Path, shape: &Shape) -> Self {
        Vectors::open(folder, shape)
    }

    /// Opened again where another Skwir wrote it since: never with rows a
    /// run handed it and it did not write, which the store opened again
    /// would lose. A run holding the user's lock, no other writes
    /// meanwhile; one that runs without it (`wait_for_lock` gave none) and
    /// finds another's list there fails its next flush instead: the files
    /// it handed are read again.
    fn reopen_if_changed(&mut self) {
        if self.let_go || !self.changed_on_disk() {
            return;
        }
        if self.buffered > 0 {
            tracing::debug!(folder = %self.folder.display(), "vectors written elsewhere while a run hands them rows");
            self.rebuild = Some(Rebuild::WrittenElsewhere);
            return;
        }
        self.reopen();
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.let_go {
            return Ok(());
        }
        if self.rebuild == Some(Rebuild::WrittenElsewhere)
            || (self.buffered > 0 && self.changed_on_disk())
        {
            self.rebuild = Some(Rebuild::WrittenElsewhere);
            return Err(io::Error::other(
                "vectors written by another Skwir meanwhile: left to it",
            ));
        }
        let store = self
            .store
            .as_mut()
            .ok_or_else(|| io_error(&Vectors::refused()))?;
        store.flush().map_err(|error| io_error(&error))?;
        self.buffered = 0;
        self.made = 0;
        self.since_written.clear();
        self.listed = true;
        Ok(())
    }

    fn clear(&mut self) {
        if let Some(store) = self.store.as_mut() {
            store.clear();
        }
        self.buffered = 0;
        self.made = 0;
        // Never done again on what another Skwir writes since: a clear is
        // written at once by its caller, or not at all.
        self.since_written.clear();
        self.pending.clear();
        // Emptied to be built again: written over whatever is there.
        self.rebuild = None;
    }

    fn is_empty(&self) -> bool {
        self.store.as_ref().is_none_or(Store::is_empty)
    }

    fn is_damaged(&self) -> bool {
        match &self.store {
            None => true,
            Some(store) => self.rebuild.is_some() || (self.listed && !store.holds()),
        }
    }

    fn has_buffered(&self) -> bool {
        self.buffered > 0
    }

    fn pending_bytes(&self) -> u64 {
        let row = self.shape.kind.row_bytes(self.shape.dims) as u64;
        (self.buffered + self.made) * row
    }

    fn take_unwritten(&mut self) -> Unwritten {
        let mut unwritten = std::mem::take(&mut self.since_written);
        unwritten.extend(self.pending.drain(..).map(Change::given_back));
        Unwritten(unwritten)
    }

    /// Noted, under the locks every index of the plugin shares: made once
    /// it is used ([`Vectors::apply`]), no file looked at here.
    fn replay(&mut self, unwritten: Unwritten) {
        self.pending.extend(unwritten.0);
    }

    fn let_go(&mut self) {
        self.let_go = true;
    }

    /// Its segments merged where due, apart from its lock
    /// ([`Store::merge_apart`]): taken only to choose what is merged and
    /// to put the merged segment in place, so searches and plans go on
    /// while some 26 MB are read and written for 100,000 rows. A segment
    /// found damaged there builds it again (`InvalidData`); a merge
    /// cancelled or refused by the system leaves it as it is, merged at the
    /// next run; one let go of meanwhile ends.
    fn after_run(index: &RwLock<Self>, cancel: &CancelToken) -> io::Result<()> {
        {
            let index = index.read();
            if index.let_go || !index.store.as_ref().is_some_and(Store::merge_due) {
                return Ok(());
            }
        }
        let held = || {
            let guard = index.write();
            if guard.let_go {
                return None;
            }
            RwLockWriteGuard::try_map(guard, |vectors| vectors.store.as_mut()).ok()
        };
        match Store::merge_apart(held, cancel) {
            Ok(_) => Ok(()),
            Err(error) if index.read().store.as_ref().is_some_and(|s| !s.holds()) => Err(
                io::Error::new(io::ErrorKind::InvalidData, format!("{error:#}")),
            ),
            Err(error) => Err(io_error(&error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape() -> Shape {
        Shape::of("test", 4)
    }

    /// The stand-in model, of vectors as long as [`shape`]'s.
    fn stand_in() -> crate::model::tests::Words {
        crate::model::tests::Words {
            dims: 4,
            alike: Vec::new(),
        }
    }

    fn unit(i: usize) -> Vec<f32> {
        let mut v = vec![0.0; 4];
        v[i % 4] = 1.0;
        v
    }

    /// New, it is no damage: empty, holding nothing a search rests on, and
    /// whole once written; a list another wrote since is read again; one
    /// damaged after it was written is damage.
    #[test]
    fn new_vectors_are_whole_once_written_and_damage_is_told() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("root key");
        let mut vectors = Vectors::open(&folder, &shape());
        assert!(!vectors.is_damaged() && vectors.is_empty());
        vectors.add(&[(PathBuf::from("a/b.txt"), unit(0))]).unwrap();
        assert!(vectors.has_buffered());
        assert_eq!(vectors.pending_bytes(), 8);
        RootIndex::flush(&mut vectors).unwrap();
        assert!(!vectors.has_buffered() && !vectors.is_damaged());

        let mut other = Vectors::open(&folder, &shape());
        other.add(&[(PathBuf::from("c “é”.txt"), unit(1))]).unwrap();
        RootIndex::flush(&mut other).unwrap();
        assert!(vectors.changed_on_disk());
        vectors.reopen_if_changed();
        assert_eq!(vectors.rows(), 2);

        // Another model's, marked as holding what was read: damage.
        std::fs::write(folder.join(HOLDS), b"").unwrap();
        let another = Vectors::open(&folder, &Shape::of("another", 4));
        assert!(another.is_damaged());
    }

    /// Let go of outside a run and opened again, a removal is told again
    /// where no file is at its path, never where one is there now.
    #[test]
    fn a_removal_told_again_spares_a_file_there_now() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let folder = tmp.path().join("index");
        let mut vectors = Vectors::open(&folder, &shape());
        vectors
            .add(&[
                (PathBuf::from("gone.txt"), unit(0)),
                (PathBuf::from("back.txt"), unit(1)),
                (PathBuf::from("kept.txt"), unit(2)),
            ])
            .unwrap();
        RootIndex::flush(&mut vectors).unwrap();
        vectors
            .forget(&root, &[root.join("gone.txt"), root.join("back.txt")])
            .unwrap();
        assert_eq!(vectors.rows(), 1);
        let unwritten = vectors.take_unwritten();
        // A file at one of the paths again meanwhile.
        std::fs::write(root.join("back.txt"), b"x").unwrap();
        let mut again = Vectors::open(&folder, &shape());
        assert_eq!(again.rows(), 3);
        again.replay(unwritten);
        let mut held: Vec<PathBuf> = again
            .search(&[1.0, 1.0, 1.0, 1.0], 10, &CancelToken::new())
            .unwrap()
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        held.sort();
        assert_eq!(
            held,
            [
                PathBuf::from("back.txt"),
                PathBuf::from("gone.txt"),
                PathBuf::from("kept.txt")
            ],
            "made as it was given back"
        );
        again.apply(&stand_in()).unwrap();
        let mut held: Vec<PathBuf> = again
            .search(&[1.0, 1.0, 1.0, 1.0], 10, &CancelToken::new())
            .unwrap()
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        held.sort();
        assert_eq!(held, [PathBuf::from("back.txt"), PathBuf::from("kept.txt")]);
        // Still to be written by the next run.
        assert!(!again.take_unwritten().0.is_empty());
    }

    /// Written by another Skwir while rows handed here wait to be written
    /// (a run without the user's lock), its list is never written over:
    /// the flush fails, and what the other wrote stays.
    #[test]
    fn a_list_written_elsewhere_meanwhile_is_never_written_over() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("index");
        let mut here = Vectors::open(&folder, &shape());
        here.add(&[(PathBuf::from("here.txt"), unit(0))]).unwrap();
        let mut other = Vectors::open(&folder, &shape());
        other
            .add(&[(PathBuf::from("other “é”.txt"), unit(1))])
            .unwrap();
        RootIndex::flush(&mut other).unwrap();
        here.reopen_if_changed();
        assert!(RootIndex::flush(&mut here).is_err());
        let fresh = Vectors::open(&folder, &shape());
        let held: Vec<PathBuf> = fresh
            .search(&[1.0, 1.0, 1.0, 1.0], 10, &CancelToken::new())
            .unwrap()
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        assert_eq!(held, [PathBuf::from("other “é”.txt")]);
        // Emptied to be built again, it writes.
        here.clear();
        RootIndex::flush(&mut here).unwrap();
    }

    /// Given back as it opens again, under the locks every index of the
    /// plugin shares (`Rooted`'s), what it let go of unwritten is only
    /// noted: no file is looked at there (a look may wait for good on a
    /// server that stopped answering), however many.
    #[test]
    fn what_it_let_go_of_is_given_back_without_a_look_at_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        let folder = tmp.path().join("index");
        let mut vectors = Vectors::open(&folder, &shape());
        let rows: Vec<(PathBuf, Vec<f32>)> = (0..1000)
            .map(|i| (PathBuf::from(format!("d/{i} “é”.txt")), unit(i)))
            .collect();
        vectors.add(&rows).unwrap();
        RootIndex::flush(&mut vectors).unwrap();
        let paths: Vec<PathBuf> = rows.iter().map(|(rel, _)| root.join(rel)).collect();
        vectors.forget(&root, &paths).unwrap();
        let unwritten = vectors.take_unwritten();
        let mut again = Vectors::open(&folder, &shape());
        again.replay(unwritten);
        assert_eq!(again.rows(), 1000, "done as it was given back");
        assert!(again.has_pending());
        // Used: made then, no file being at those paths.
        again.apply(&stand_in()).unwrap();
        assert_eq!(again.rows(), 0);
        assert!(!again.has_pending() && !again.is_damaged());
    }

    /// A file and a folder renamed are followed once the model is at
    /// hand, made again of their new paths; a removal told behind them
    /// is made after them; a rename that cannot be made leaves it
    /// damaged, to be built again.
    #[test]
    fn renames_are_made_in_their_order_once_the_model_is_at_hand() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        let mut vectors = Vectors::open(&tmp.path().join("index"), &Shape::of("renames", 64));
        let model = crate::model::tests::Words {
            dims: 64,
            alike: Vec::new(),
        };
        let row = |rel: &str| {
            let rel = PathBuf::from(rel);
            let vector = model.embed(&chunk::of_path(&rel)).unwrap().unwrap();
            (rel, vector)
        };
        vectors
            .add(&[row("a/one.txt"), row("a/b/two.txt"), row("three.txt")])
            .unwrap();
        vectors.rename(&root, &root.join("three.txt"), &root.join("four.txt"));
        vectors.rename(&root, &root.join("a"), &root.join("c/a"));
        vectors
            .forget(&root, &[root.join("c/a/b/two.txt")])
            .unwrap();
        assert!(vectors.has_pending());
        vectors.apply(&model).unwrap();
        for rel in ["c/a/one.txt", "four.txt"] {
            let (rel, vector) = row(rel);
            let best = vectors
                .search(&vector, 1, &CancelToken::new())
                .unwrap()
                .remove(0);
            assert_eq!(best.0, rel);
            assert!((best.1 - 1.0).abs() < 0.05, "{best:?}");
        }
        assert_eq!(vectors.rows(), 2);
        assert!(!vectors.has_pending() && !vectors.is_damaged());
        // What was made is told again where it opens anew.
        assert_eq!(vectors.take_unwritten().0.len(), 3);

        // One that cannot be made (a path the store refuses).
        vectors.rename(&root, &root.join("../four.txt"), &root.join("five.txt"));
        assert!(vectors.apply(&model).is_err() && vectors.is_damaged());
        vectors.clear();
        assert!(!vectors.is_damaged());
    }

    /// Let go of, it writes nothing more: its folder is not made again.
    #[test]
    fn let_go_of_it_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("index");
        let mut vectors = Vectors::open(&folder, &shape());
        vectors.add(&[(PathBuf::from("a"), unit(0))]).unwrap();
        vectors.let_go();
        RootIndex::flush(&mut vectors).unwrap();
        assert!(!folder.exists());
    }

    /// What renames told it made and did not write is held in memory:
    /// counted in its room as the rows a run hands it are, a name's made
    /// again and a passage's carried, yet never keeping it from being let
    /// go of (the renames are told again as it opens); none once written.
    #[test]
    fn rows_made_of_renames_count_in_its_room_until_written() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        for shape in [shape(), shape().passages(64)] {
            let mut vectors = Vectors::open(&tmp.path().join(&shape.print), &shape);
            let rows = match shape.tier {
                Tier::Names => {
                    vectors
                        .add(&[
                            (PathBuf::from("a/one.txt"), unit(0)),
                            (PathBuf::from("a/two.txt"), unit(1)),
                        ])
                        .unwrap();
                    2
                }
                Tier::Passages => {
                    vectors
                        .add_files(&[
                            (
                                PathBuf::from("a/one.txt"),
                                vec![(0..4, unit(0)), (4..8, unit(1))],
                            ),
                            (PathBuf::from("a/two.txt"), vec![(0..3, unit(2))]),
                        ])
                        .unwrap();
                    3
                }
            };
            RootIndex::flush(&mut vectors).unwrap();
            assert_eq!(vectors.pending_bytes(), 0);
            vectors.rename(&root, &root.join("a"), &root.join("b"));
            vectors.apply(&stand_in()).unwrap();
            let row = shape.kind.row_bytes(shape.dims) as u64;
            assert_eq!(vectors.pending_bytes(), rows * row, "{:?}", shape.tier);
            assert!(!vectors.has_buffered());
            RootIndex::flush(&mut vectors).unwrap();
            assert_eq!(vectors.pending_bytes(), 0, "{:?}", shape.tier);
            assert_eq!(vectors.rows(), rows);
        }
    }
}
