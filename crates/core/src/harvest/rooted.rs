//! An index for each root the harvest reads, kept for a plugin
//! ([`Rooted`]): the index of contents (`fulltext`) and the index of
//! meaning (`semantic`) both keep one, and what they must agree on with
//! the harvest is kept here, once (`docs/invariants/indexes.md`, "One
//! index a root").
//!
//! Each root's index is in a folder of the plugin's corner of the cache,
//! named by the root's key (`Harvest::key_of`: a drive's by its identity,
//! wherever it is mounted), which says what root it is of ([`KeptFor`]): a
//! folder whose root is no longer indexed is removed as a run begins
//! ([`InScope::lets_go`]). An index is opened when a run or a search first
//! needs it, and let go of after it goes unused a while, on a thread that
//! sweeps while any is open. What it is told outside a run and has not
//! written (a plan's renames and removals) is kept while it is let go of
//! and given back as it opens again. What it holds of a root is proved by
//! a mark beside it ([`HOLDS`]), written once a run over the root ended
//! and its index was saved: without it (the cache deleted, the index
//! found damaged), the harvest hands it every file again and no search
//! rests on it.
//!
//! A root whose index is forgotten (Forget the Index, a drive its owner
//! forgot), or whose drive went or is another, is shut out until the next
//! run begins: nothing makes, marks or finds its index meanwhile, where a
//! run reading it would make it again as the drive's.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use parking_lot::{Mutex, RwLock};

use super::{Harvest, InScope, KeptFor};
use crate::cancel::CancelToken;

/// What says an index holds what the harvest read of its root.
pub const HOLDS: &str = "holds";

/// What a folder of the corner taken away is named before it is removed,
/// and what one being made is named until it says its root.
const GONE: &str = ".gone-";
const NEW: &str = ".new-";

/// An index of one root, as [`Rooted`] keeps it.
pub trait RootIndex: Send + Sync + Sized + 'static {
    /// What it was told outside a run and did not write (a plan's renames
    /// and removals): kept while it is let go of, given back as it opens.
    type Unwritten: Unwritten;
    /// What every index of the plugin opens with, given once as the plugin
    /// starts them ([`Rooted::start`]): the model whose vectors an index
    /// keeps, say. `()` where an index needs nothing but its folder.
    type Context: Send + Sync + 'static;

    /// The index kept in `folder`: empty where there is none, or where it
    /// is of a layout before or damaged (then [`RootIndex::is_damaged`]).
    fn open(folder: &Path, context: &Self::Context) -> Self;
    /// Read again where another Skwir wrote it since.
    fn reopen_if_changed(&mut self);
    /// Write what it holds.
    ///
    /// # Errors
    /// Where it could not be written.
    fn flush(&mut self) -> std::io::Result<()>;
    /// Hold nothing: written so by the next [`RootIndex::flush`].
    fn clear(&mut self);
    /// Whether it holds nothing.
    fn is_empty(&self) -> bool;
    /// Whether it was found of a layout before, or damaged: to be built
    /// again from every file, and no search rests on it.
    fn is_damaged(&self) -> bool;
    /// Whether it holds what a run handed it and did not write yet: never
    /// let go of then.
    fn has_buffered(&self) -> bool;
    /// What it holds in memory and has not written, in bytes.
    fn pending_bytes(&self) -> u64;
    /// What it was told outside a run and did not write, taken from it.
    fn take_unwritten(&mut self) -> Self::Unwritten;
    /// `unwritten` told to it again, as it opens.
    fn replay(&mut self, unwritten: Self::Unwritten);
    /// Write nothing more: it is let go of, and its folder may go.
    fn let_go(&mut self);

    /// What it does once a run over its root ended, after it was saved and
    /// marked as holding what was read, taking its lock as it needs (a
    /// merge, searches reading it meanwhile). Nothing by default.
    ///
    /// # Errors
    /// `InvalidData` where it found itself damaged: it is emptied, to be
    /// built again; any other leaves it as it is, for the next run.
    fn after_run(index: &RwLock<Self>, cancel: &CancelToken) -> std::io::Result<()> {
        let _ = (index, cancel);
        Ok(())
    }
}

/// What an index was told outside a run and did not write.
pub trait Unwritten: Default + Send + 'static {
    fn is_empty(&self) -> bool;
    /// `later`'s after these.
    fn extend(&mut self, later: Self);
}

/// An index open, and when it was last asked for.
struct Open<I> {
    index: Arc<RwLock<I>>,
    used: Instant,
    /// Its folder: never removed while it is open.
    folder: PathBuf,
    /// Whether its folder says what root it is of, as the scope says now
    /// ([`Rooted::record`]).
    recorded: bool,
}

/// The indexes of the roots the harvest reads, for one plugin, each behind
/// its own lock.
pub struct Rooted<I: RootIndex> {
    /// The plugin's id: its sweeping thread's name, what its logs say.
    name: &'static str,
    /// How long an index stays open unused.
    idle: Duration,
    open: Mutex<HashMap<PathBuf, Open<I>>>,
    /// Whether the plugin is on: off, no index is opened, and what the
    /// harvest hands it is refused (read again once it is back on).
    on: AtomicBool,
    /// Whether a thread is to let go of the indexes unused.
    sweeping: AtomicBool,
    /// Where they are: the plugin's corner of the cache.
    folder: Mutex<Option<PathBuf>>,
    /// What its indexes open with, from [`Rooted::start`].
    context: Mutex<Option<Arc<I::Context>>>,
    /// What they may take on disk, all together.
    room: AtomicU64,
    /// The plugin's while it is on: what an index does after a run stops
    /// when it is turned off.
    lifetime: Mutex<CancelToken>,
    /// What the indexes let go of were told outside a run and did not
    /// write, by folder (a drive's by its own, whatever path it is at):
    /// given back to each opened again, written by the next run.
    kept: Mutex<HashMap<PathBuf, I::Unwritten>>,
    /// The roots in scope, as the last run told them (`Indexer::roots`):
    /// what a folder records of its root. Before any run, nothing is
    /// recorded (a drive's would be taken for the settings').
    scope: Mutex<Option<Arc<InScope>>>,
    /// The roots whose index was forgotten since the last run began (Forget
    /// the Index, a drive its owner forgot): no run makes or marks it again
    /// until the next begins, where one reading it meanwhile would make it
    /// again, saying it is the drive's.
    forgotten: Mutex<HashSet<PathBuf>>,
    /// The roots whose drive went or is another since the last run began:
    /// no index of theirs is found either (their key now names another
    /// drive's), until the next run begins.
    retaken: Mutex<HashSet<PathBuf>>,
    /// The harvest, whose keys name the folders (`Harvest::key_of`: a
    /// drive's by its identity).
    harvest: Mutex<Weak<Harvest>>,
}

impl<I: RootIndex> Rooted<I> {
    /// The indexes of the plugin `name`, let go of once unused for `idle`;
    /// off until [`Rooted::start`].
    pub fn new(name: &'static str, idle: Duration) -> Self {
        Rooted {
            name,
            idle,
            open: Mutex::default(),
            on: AtomicBool::new(false),
            sweeping: AtomicBool::new(false),
            folder: Mutex::default(),
            context: Mutex::default(),
            room: AtomicU64::new(u64::MAX),
            lifetime: Mutex::default(),
            kept: Mutex::default(),
            scope: Mutex::default(),
            forgotten: Mutex::default(),
            retaken: Mutex::default(),
            harvest: Mutex::new(Weak::new()),
        }
    }

    /// On, the indexes in `folder` (the plugin's corner of the cache),
    /// each opened with `context`, named by `harvest`'s keys, what they do
    /// after a run cancelled with `lifetime`.
    pub fn start(
        &self,
        folder: PathBuf,
        context: I::Context,
        harvest: Weak<Harvest>,
        lifetime: CancelToken,
    ) {
        *self.folder.lock() = Some(folder);
        *self.context.lock() = Some(Arc::new(context));
        *self.harvest.lock() = harvest;
        *self.lifetime.lock() = lifetime;
        self.on.store(true, Ordering::Release);
    }

    /// Off: nothing more opened, what the harvest hands refused, what an
    /// index does after a run stopped, and every index let go of
    /// unwritten: written here, outside the user's lock, it could write
    /// over what another Skwir's run wrote. What a run buffered is not yet
    /// in its record (its checkpoints write first); what plans told an
    /// index outside a run is kept, given back as it opens once on again,
    /// as when it is let go of unused (the harvest's record may follow a
    /// rename it was told). The scope is told again by the next run once
    /// it is back on.
    pub fn stop(&self) {
        self.on.store(false, Ordering::Release);
        // Before the indexes are let go of: what is handed back after
        // would be the old index's.
        self.lifetime.lock().cancel();
        let open = std::mem::take(&mut *self.open.lock());
        for (_, open) in open {
            // One a run still holds keeps nothing: the harvest reads again
            // what it was told for an index registered anew.
            if let Some(mut index) = open.index.try_write() {
                let unwritten = index.take_unwritten();
                if !unwritten.is_empty() {
                    self.kept
                        .lock()
                        .entry(open.folder.clone())
                        .or_default()
                        .extend(unwritten);
                }
            }
        }
        self.scope.lock().take();
    }

    /// Every index open let go of, unwritten.
    pub fn drop_open(&self) {
        self.open.lock().clear();
    }

    /// What the indexes may take on disk, all together.
    pub fn set_room(&self, bytes: u64) {
        self.room.store(bytes, Ordering::Relaxed);
    }

    /// The room left (`Indexer::room_left`): every root's index counts,
    /// open or not.
    pub fn room_left(&self) -> u64 {
        self.room
            .load(Ordering::Relaxed)
            .saturating_sub(self.bytes())
    }

    /// The folder of `root`'s index, named by its key: the harvest's
    /// (`Harvest::key_of`: a drive's by its identity, wherever it is
    /// mounted), else the last run's scope's, else the folder's own.
    pub fn folder_of(&self, root: &Path) -> Option<PathBuf> {
        let folder = self.folder.lock().clone()?;
        let harvest = self.harvest.lock().upgrade();
        let scope = self.scope.lock().clone();
        let key = match (harvest, scope) {
            (Some(harvest), _) => harvest.key_of(root),
            (None, Some(scope)) => scope.key_of(root),
            (None, None) => super::root_key(root),
        };
        Some(folder.join(key?))
    }

    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }

    /// The index of `root` where it is open, its use noted.
    fn opened(&self, root: &Path) -> Option<Arc<RwLock<I>>> {
        let mut open = self.open.lock();
        let open = open.get_mut(root)?;
        open.used = Instant::now();
        Some(Arc::clone(&open.index))
    }

    /// `root`'s index, opened where it is not yet; `None` while the
    /// plugin is off. Says nothing of its root: only a run does
    /// ([`Rooted::of_in_run`]).
    pub fn of(self: &Arc<Self>, root: &Path) -> Option<Arc<RwLock<I>>> {
        if !self.is_on() {
            return None;
        }
        if let Some(index) = self.opened(root) {
            return Some(index);
        }
        let folder = self.folder_of(root)?;
        self.open_at(root, folder)
    }

    /// `root`'s index in `folder`, opened where it is not yet; `None`
    /// where the plugin never started them.
    fn open_at(self: &Arc<Self>, root: &Path, folder: PathBuf) -> Option<Arc<RwLock<I>>> {
        let context = self.context.lock().clone()?;
        let mut fresh = I::open(&folder, &context);
        let index = {
            let mut open = self.open.lock();
            match open.entry(root.to_owned()) {
                std::collections::hash_map::Entry::Occupied(open) => Arc::clone(&open.get().index),
                std::collections::hash_map::Entry::Vacant(vacant) => {
                    // What it was told before it was let go of, under the
                    // lock it was kept under.
                    if let Some(unwritten) = self.kept.lock().remove(&folder) {
                        fresh.replay(unwritten);
                    }
                    let index = Arc::new(RwLock::new(fresh));
                    vacant.insert(Open {
                        index: Arc::clone(&index),
                        used: Instant::now(),
                        folder,
                        recorded: false,
                    });
                    index
                }
            }
        };
        self.let_go_later();
        Some(index)
    }

    /// `root`'s index as a run opens it: its folder made where there is
    /// none, saying what root it is of from the first (no folder is made
    /// that says nothing), and one there saying so as this run's scope
    /// does (one written by 0.9.0 included). `None` where its folder could
    /// not be made: what the run hands it is read again by the next.
    pub fn of_in_run(self: &Arc<Self>, root: &Path) -> Option<Arc<RwLock<I>>> {
        if self.forgotten.lock().contains(root) {
            return None;
        }
        if !self.is_on() {
            return None;
        }
        // Taken alone: `folder_of` locks the scope again.
        let scope = self.scope.lock().clone();
        let Some(scope) = scope.filter(|scope| scope.names(root)) else {
            let index = self.of(root)?;
            self.record(root);
            return Some(index);
        };
        // The run's folder by the run's key, whatever is at the path now (a
        // drive put there meanwhile is another's).
        let folder = self.folder.lock().clone()?.join(scope.key_of(root)?);
        let open = self.open.lock().get(root).map(|open| open.folder.clone());
        match open {
            Some(open) if open != folder => return None,
            Some(_) => {}
            None => {
                if !made(&folder, &scope.kept_for(root), self.name) {
                    return None;
                }
            }
        }
        let index = self.open_at(root, folder)?;
        self.record(root);
        Some(index)
    }

    /// Make the folder of `root`'s index, open, say what root it is of
    /// (`KeptFor`), as the scope this run told says it: once while it is
    /// open, where its folder is on disk; nothing for a root that scope
    /// does not name. Only in a run (`of_in_run`, `ended`, `holds`): what
    /// another open (a search, a plan) would write from a scope since
    /// changed could take a drive for the settings' root.
    fn record(&self, root: &Path) {
        let Some(scope) = self.scope.lock().clone().filter(|scope| scope.names(root)) else {
            return;
        };
        let folder = match self.open.lock().get(root) {
            Some(open) if !open.recorded => open.folder.clone(),
            _ => return,
        };
        if !folder.is_dir() {
            return;
        }
        let kept = scope.kept_for(root);
        // A drive's says so only in the folder its identity names.
        if let Some(volume) = &kept.volume
            && folder.file_name() != Some(OsStr::new(&super::volume_key(volume)))
        {
            return;
        }
        if KeptFor::read(&folder).as_ref() != Some(&kept)
            && let Err(error) = kept.write(&folder)
        {
            tracing::debug!(%error, index = self.name, "an index does not say its root");
            return;
        }
        if let Some(open) = self.open.lock().get_mut(root) {
            open.recorded = true;
        }
    }

    /// The roots in scope as a run begins (`Indexer::roots`), nothing while
    /// the plugin is off: kept to be recorded, every open index to say its
    /// root again as this run's scope does. Under the user's lock
    /// (`InScope::sweeps`), every folder whose root is no longer indexed
    /// removed (`InScope::lets_go`), and one that says nothing (made by
    /// 0.9.0) whose root is not in scope and whose index is of a layout
    /// before or empty (built again from every file anyway: nothing lost);
    /// what earlier removals left (`.gone-…`, `.new-…`) removed. An index
    /// open is let go of first, unwritten, unless held (a search) or
    /// writing: then it stays until the next run.
    pub fn roots(&self, scope: &InScope) {
        if !self.is_on() {
            return;
        }
        *self.scope.lock() = Some(Arc::new(scope.clone()));
        self.forgotten.lock().clear();
        self.retaken.lock().clear();
        for open in self.open.lock().values_mut() {
            open.recorded = false;
        }
        if !scope.sweeps() {
            return;
        }
        let Some(folder) = self.folder.lock().clone() else {
            return;
        };
        let context = self.context.lock().clone();
        let Ok(entries) = std::fs::read_dir(&folder) else {
            return;
        };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(GONE) || name.starts_with(NEW) {
                remove(&path, self.name);
                continue;
            }
            if name.starts_with('.') {
                continue;
            }
            let kept = KeptFor::read(&path);
            let goes = match &kept {
                Some(kept) => scope.lets_go(&name, Some(kept)),
                None => {
                    !scope.is_live(&name)
                        && !self.is_open(&path)
                        && context.as_deref().is_some_and(|c| stale::<I>(&path, c))
                }
            };
            if !goes {
                continue;
            }
            let Some(gone) = self.take_away(&path) else {
                continue;
            };
            remove(&gone, self.name);
            // What plans told its index goes with it.
            self.kept.lock().remove(&path);
        }
    }

    /// Whether the index in `folder` is open here.
    fn is_open(&self, folder: &Path) -> bool {
        self.open.lock().values().any(|open| open.folder == folder)
    }

    /// Take `folder` out of the indexes' corner, under the open indexes'
    /// lock: renamed aside (`.gone-…`), so that no index is opened there
    /// meanwhile and its removal, which may take a while, holds no lock.
    /// Its index, where it is open, is let go of first, unwritten; `None`,
    /// and nothing done, where a search holds it, it is writing, or the
    /// rename fails (Windows, a file another program holds: the next run).
    fn take_away(&self, folder: &Path) -> Option<PathBuf> {
        let mut open = self.open.lock();
        let opened = open
            .iter()
            .find(|(_, open)| open.folder == folder)
            .map(|(root, open)| {
                let idle = Arc::strong_count(&open.index) == 1
                    && open
                        .index
                        .try_write()
                        .is_some_and(|index| !index.has_buffered());
                (root.clone(), idle)
            });
        let gone = aside(folder, GONE)?;
        match opened {
            Some((_, false)) => return None,
            Some((root, true)) => {
                if let Some(taken) = open.remove(&root) {
                    taken.index.write().let_go();
                }
            }
            None => {}
        }
        match std::fs::rename(folder, &gone) {
            Ok(()) => Some(gone),
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    tracing::debug!(%error, index = self.name, "an index of a folder no longer indexed not removed");
                }
                None
            }
        }
    }

    /// The drive `owner` names `volume` is no longer kept, by its owner's
    /// word (`Indexer::forget_asked`): every folder that says it is of it,
    /// under any key, removed, its index let go of unwritten (waited for
    /// where held), and no run makes it again before the next begins. By
    /// its folder, never its path, which may hold another drive now; never
    /// one of a root the settings name (the next run says it is theirs).
    pub fn forget_asked(&self, owner: &str, volume: &str, named: &[PathBuf]) {
        let Some(folder) = self.folder.lock().clone() else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(&folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(kept) = KeptFor::read(&path)
                .filter(|kept| kept.is_of(owner, volume) && !named.contains(&kept.path))
            else {
                continue;
            };
            let opened = {
                let mut open = self.open.lock();
                let root = open
                    .iter()
                    .find(|(_, open)| open.folder == path)
                    .map(|(root, _)| root.clone());
                if let Some(root) = &root {
                    self.forgotten.lock().insert(root.clone());
                }
                root.and_then(|root| open.remove(&root))
            };
            self.forgotten.lock().insert(kept.path.clone());
            let mut held = opened.as_ref().map(|open| open.index.write());
            if let Some(index) = held.as_mut() {
                index.let_go();
            }
            let gone = aside(&path, GONE).filter(|gone| match std::fs::rename(&path, gone) {
                Ok(()) => true,
                Err(error) => {
                    tracing::debug!(%error, index = self.name, "an index of a drive forgotten not removed");
                    false
                }
            });
            drop(held);
            if let Some(gone) = gone {
                remove(&gone, self.name);
            }
            self.kept.lock().remove(&path);
        }
    }

    /// `root` no longer indexed, or its index forgotten: let go of
    /// unwritten with what it was told, its mark taken away under its lock
    /// (no search rests on it after), and its folder removed. The next run
    /// over it, under the user's lock, finds it holding nothing and reads
    /// every file again; nothing of it is done again on what another Skwir
    /// writes there since.
    pub fn forget_root(&self, root: &Path) {
        self.forgotten.lock().insert(root.to_owned());
        let open = self.open.lock().remove(root);
        // Its folder: the one open, else the one its key names now.
        let folder = open
            .as_ref()
            .map(|open| open.folder.clone())
            .or_else(|| self.folder_of(root));
        if let Some(folder) = &folder {
            self.kept.lock().remove(folder);
        }
        let mut held = open.as_ref().map(|open| open.index.write());
        // Writes nothing more: nothing under way makes its folder again.
        if let Some(index) = held.as_mut() {
            index.let_go();
        }
        self.mark(root, false);
        let gone = folder.and_then(|folder| {
            let gone = aside(&folder, GONE)?;
            match std::fs::rename(&folder, &gone) {
                Ok(()) => Some(gone),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => {
                    tracing::debug!(%error, index = self.name, "an index not removed");
                    None
                }
            }
        });
        drop(held);
        if let Some(gone) = gone {
            remove(&gone, self.name);
        }
    }

    /// The drive at `root` went, or another is there now
    /// (`Indexer::let_go`): its index, open, let go of, what plans told it
    /// kept for its own folder (given back when that drive's index opens
    /// again), never handed to the next.
    pub fn let_go(&self, root: &Path) {
        // Never made, marked, taken for the run nor found again before the
        // next run begins: the drive at that path is another now.
        self.forgotten.lock().insert(root.to_owned());
        self.retaken.lock().insert(root.to_owned());
        let Some(open) = self.open.lock().remove(root) else {
            return;
        };
        if let Some(mut index) = open.index.try_write() {
            let unwritten = index.take_unwritten();
            if !unwritten.is_empty() {
                self.kept
                    .lock()
                    .entry(open.folder.clone())
                    .or_default()
                    .extend(unwritten);
            }
        }
    }

    /// The index of `root` where one is open or on disk, unopened else;
    /// none for a root let go of since the last run began (its key now is
    /// another drive's).
    pub fn existing(self: &Arc<Self>, root: &Path) -> Option<Arc<RwLock<I>>> {
        if !self.is_on() || self.retaken.lock().contains(root) {
            return None;
        }
        if let Some(index) = self.opened(root) {
            return Some(index);
        }
        self.folder_of(root)?
            .is_dir()
            .then(|| self.of(root))
            .flatten()
    }

    /// Let go of the indexes once unused for `idle`, on a thread of its
    /// own while any is open.
    fn let_go_later(self: &Arc<Self>) {
        if self.sweeping.swap(true, Ordering::AcqRel) {
            return;
        }
        let weak = Arc::downgrade(self);
        let spawned = std::thread::Builder::new()
            .name(format!("skwir-{}-idle", self.name))
            .spawn(move || {
                loop {
                    let Some(wait) = weak.upgrade().map(|indexes| indexes.next_unused()) else {
                        return;
                    };
                    std::thread::sleep(wait);
                    let Some(indexes) = weak.upgrade() else {
                        return;
                    };
                    if !indexes.let_go_unused(indexes.idle) {
                        indexes.sweeping.store(false, Ordering::Release);
                        // One opened as it ended: carry on.
                        if indexes.open.lock().is_empty()
                            || indexes.sweeping.swap(true, Ordering::AcqRel)
                        {
                            return;
                        }
                    }
                }
            });
        if spawned.is_err() {
            self.sweeping.store(false, Ordering::Release);
        }
    }

    /// How long until an index open may be let go of: until the first
    /// goes unused for `idle`; one unused already but held (a run, a
    /// search) is asked again `idle` later.
    fn next_unused(&self) -> Duration {
        let now = Instant::now();
        self.open
            .lock()
            .values()
            .map(|open| {
                let left = (open.used + self.idle).saturating_duration_since(now);
                if left.is_zero() { self.idle } else { left }
            })
            .min()
            .unwrap_or(self.idle)
    }

    /// Let go of the indexes unused for `idle` that no one holds and that
    /// buffer nothing (a run's, which writes them): what they were told
    /// outside a run and did not write is kept apart, given back as each
    /// is opened again. Whether some are still open.
    pub fn let_go_unused(&self, idle: Duration) -> bool {
        let mut open = self.open.lock();
        let before = open.len();
        open.retain(|_, open| {
            if open.used.elapsed() < idle || Arc::strong_count(&open.index) > 1 {
                return true;
            }
            let Some(mut index) = open.index.try_write() else {
                return true;
            };
            if index.has_buffered() {
                return true;
            }
            let unwritten = index.take_unwritten();
            if !unwritten.is_empty() {
                self.kept
                    .lock()
                    .entry(open.folder.clone())
                    .or_default()
                    .extend(unwritten);
            }
            false
        });
        let (let_go, still) = (open.len() < before, !open.is_empty());
        drop(open);
        if let_go {
            // What was freed here of what the harvest's thread and the
            // workers built stays with them until they release.
            crate::scheduler::release_now();
            crate::scheduler::release_on_workers();
        }
        still
    }

    /// What every index takes, open or not: their folders on disk, and
    /// what the open ones buffered.
    pub fn bytes(&self) -> u64 {
        let on_disk = self
            .folder
            .lock()
            .clone()
            .map_or(0, |folder| folder_bytes(&folder));
        let open: Vec<_> = self
            .open
            .lock()
            .values()
            .map(|open| Arc::clone(&open.index))
            .collect();
        let buffered: u64 = open.iter().map(|index| index.read().pending_bytes()).sum();
        on_disk + buffered
    }

    /// Whether `root`'s index holds what the harvest read: its mark, and
    /// nothing found damaged since.
    pub fn holds(self: &Arc<Self>, root: &Path) -> bool {
        self.marked(root)
            && self
                .existing(root)
                .is_some_and(|index| !index.read().is_damaged())
    }

    /// Whether `root`'s index is marked as holding what the harvest read.
    /// The mark is written and taken away under the index's lock: asked
    /// under it, it says what the index holds as it stands.
    pub fn marked(&self, root: &Path) -> bool {
        self.folder_of(root)
            .is_some_and(|folder| folder.join(HOLDS).is_file())
    }

    /// `root`'s index no longer said to hold what the harvest read (a
    /// search found it damaged): asked under its lock, so that the next
    /// run builds it again, even once it is let go of.
    pub fn unmark(&self, root: &Path) {
        self.mark(root, false);
    }

    fn mark(&self, root: &Path, holds: bool) {
        // The folder open (the run's), else the one its key names now.
        let open = self.open.lock().get(root).map(|open| open.folder.clone());
        let Some(folder) = open.or_else(|| self.folder_of(root)) else {
            return;
        };
        let mark = folder.join(HOLDS);
        // Forgotten since the run began: never said to hold anything.
        if holds && self.forgotten.lock().contains(root) {
            return;
        }
        let done = if holds {
            std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&mark, b""))
        } else {
            match std::fs::remove_file(&mark) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            }
        };
        if let Err(error) = done {
            tracing::debug!(%error, index = self.name, "an index's mark not written");
        }
    }

    /// What `root`'s index has written (`Indexer::checkpoint`): the
    /// harvest's record says next that those files were read.
    ///
    /// # Errors
    /// Where it could not be written, the plugin is off, or the root was
    /// let go of since the run began (its index forgotten, its drive gone
    /// or another there): what the run handed it may have gone with the
    /// index let go of, and is read again, never said read.
    pub fn checkpoint(self: &Arc<Self>, root: &Path) -> std::io::Result<()> {
        if !self.is_on() {
            return Err(std::io::Error::other(format!(
                "{} is turned off",
                self.name
            )));
        }
        if self.forgotten.lock().contains(root) || self.retaken.lock().contains(root) {
            return Err(std::io::Error::other(format!(
                "{}'s index of {} was let go of during the run",
                self.name,
                root.display()
            )));
        }
        let Some(index) = self.existing(root) else {
            return Ok(());
        };
        let mut index = index.write();
        index.reopen_if_changed();
        index.flush()
    }

    /// Whether `root`'s index holds what the harvest read, as a run starts
    /// (`Indexer::holds`), under the user's lock: what another Skwir wrote
    /// since is read first, and one there says what root it is of, as this
    /// run's scope does. One that does not hold it is emptied and written
    /// so at once: emptied in memory alone (a run cancelled before its
    /// first checkpoint), it would be emptied again on what another Skwir
    /// wrote since. While the plugin is off, it holds: the other indexes
    /// are not read again for it.
    pub fn holds_as_run_begins(self: &Arc<Self>, root: &Path) -> bool {
        if !self.is_on() {
            return true;
        }
        if let Some(index) = self.existing(root) {
            index.write().reopen_if_changed();
            self.record(root);
        }
        let holds = self.holds(root);
        if !holds && let Some(index) = self.existing(root) {
            let mut index = index.write();
            self.mark(root, false);
            index.clear();
            if let Err(error) = index.flush() {
                tracing::debug!(%error, index = self.name, "an index not emptied");
            }
        }
        holds
    }

    /// A run over `root` ended (`Indexer::ended`): its index saved and
    /// marked as holding what was read, then what it does after a run
    /// ([`RootIndex::after_run`]). One found damaged there is left to be
    /// built again: unmarked, then emptied, so that no search rests on
    /// what it no longer holds and the next run reads every file again.
    pub fn ended(self: &Arc<Self>, root: &Path) {
        let Some(index) = self.of_in_run(root) else {
            return;
        };
        {
            let mut index = index.write();
            index.reopen_if_changed();
            let saved = index.flush().is_ok() && !index.is_damaged();
            self.mark(root, saved);
            if !saved {
                return;
            }
        }
        self.record(root);
        let cancel = self.lifetime.lock().clone();
        match I::after_run(&index, &cancel) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
                tracing::debug!(%error, index = self.name, "an index found damaged after a run: to be built again");
                let mut index = index.write();
                self.mark(root, false);
                index.clear();
                if let Err(error) = index.flush() {
                    tracing::debug!(%error, index = self.name, "an index not emptied");
                }
            }
            // The system refused (no room, too many files open, a
            // permission): what it holds stands, done at the next run.
            Err(error) => {
                tracing::debug!(%error, index = self.name, "an index's work after a run left for the next");
            }
        }
    }
}

/// A name beside `folder`, in the indexes' corner, beginning `prefix`,
/// that no other takes.
fn aside(folder: &Path, prefix: &str) -> Option<PathBuf> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = folder.file_name()?.to_string_lossy();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    Some(folder.with_file_name(format!("{prefix}{name}-{}-{n}", std::process::id())))
}

/// Make `folder` where it is not, saying it is `kept`'s from the first:
/// made aside (`.new-…`) and renamed into place. Whether it is there.
fn made(folder: &Path, kept: &KeptFor, name: &str) -> bool {
    if folder.is_dir() {
        return true;
    }
    let Some(staged) = aside(folder, NEW) else {
        return false;
    };
    let done = std::fs::create_dir_all(&staged)
        .and_then(|()| kept.write(&staged))
        .and_then(|()| std::fs::rename(&staged, folder));
    match done {
        Ok(()) => true,
        Err(error) => {
            remove(&staged, name);
            // Made meanwhile: what it says is written as it opens.
            folder.is_dir() || {
                tracing::debug!(%error, index = name, "an index has no folder");
                false
            }
        }
    }
}

/// Remove `folder` and what it holds, where it is.
fn remove(folder: &Path, name: &str) {
    if let Err(error) = std::fs::remove_dir_all(folder)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::debug!(%error, index = name, "a folder of the indexes not removed");
    }
}

/// Whether the index in `folder`, which says nothing of its root, holds
/// nothing to keep: of a layout before (every one 0.9.0 wrote), damaged,
/// or empty. Built again from every file anyway, wherever its root is.
fn stale<I: RootIndex>(folder: &Path, context: &I::Context) -> bool {
    let index = I::open(folder, context);
    index.is_damaged() || index.is_empty()
}

/// The bytes of the files in the folders of `folder`: every root's index.
fn folder_bytes(folder: &Path) -> u64 {
    let Ok(roots) = std::fs::read_dir(folder) else {
        return 0;
    };
    roots
        .flatten()
        // Not what is being made or taken away.
        .filter(|root| !root.file_name().as_encoded_bytes().starts_with(b"."))
        .filter_map(|root| std::fs::read_dir(root.path()).ok())
        .flatten()
        .flatten()
        .filter_map(|file| file.metadata().ok())
        .filter(std::fs::Metadata::is_file)
        .map(|meta| meta.len())
        .sum()
}

#[cfg(test)]
mod tests;
