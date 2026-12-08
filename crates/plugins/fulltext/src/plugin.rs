//! The plugin (ADR-090): an index of contents per root of the harvest,
//! fed by it (`harvest::Indexer`), asked by searches through the hints of
//! `content` (`hints::CONTENT`), with the harvest's proof where it holds
//! all that the harvest read.
//!
//! An index is opened when the harvest or a search first needs it, from
//! the plugin's corner of the cache (a folder per root,
//! `harvest::root_key`, which says what root it is of, `harvest::KeptFor`:
//! a folder whose root is no longer indexed is removed as a run begins,
//! `InScope::lets_go`), and let go of a few minutes after its last use,
//! the lists its searches read with it ([`IDLE`]). Every use first opens it again
//! where another Skwir wrote it since (`Index::reopen_if_changed`). What
//! it holds of
//! a root is proved by a mark beside it, written once a run over the root
//! ended and its index was saved: without it (deleted with the cache,
//! found damaged), the harvest hands it every file again
//! (`Indexer::holds`) and no search rests on it.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::{Mutex, RwLock};
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::coverage::{Coverage, Proof};
use skwir_core::entry::{Value, keys};
use skwir_core::fields::Fields;
use skwir_core::harvest::{Harvest, Harvested, InScope, Indexer, KeptFor, Status};
use skwir_core::hints::{CONTENT, HintProvider};
use skwir_core::plugin::{Group, Plugin};
use skwir_core::settings::{SettingSpec, page, section};
use skwir_core::words;

use crate::{Candidates, Doc, Index, Pattern, Version};

/// The plugin's id.
pub const ID: &str = "fulltext";
const ROOM_MB: &str = "fulltext.mb";
/// What says an index holds what the harvest read of its root.
const HOLDS: &str = "holds";
/// The share of an index's files past which its answer gives way to the
/// walk: each file it names is read again to be matched, and past about
/// a tenth of them that costs more than the search's own walk (measured
/// on a home of 2.4 M files, 2026-12-01: "error", 9.6 % of them named,
/// 6.9 s against the walk's 17.1 s; "the", 18 %, 39 s against 23 s).
const GIVES_WAY_PAST: usize = 10;
/// Files named that are read again quickly whatever share of the index
/// they are: an answer naming no more never gives way.
const NAMED_AT_LEAST: usize = 1_000;

/// How long an index stays open unused: let go of after, and the lists
/// its searches read with it (ADR-090), as the tags index lets go of its
/// pieces.
const IDLE: Duration = Duration::from_secs(180);

/// The plugin: the indexes of the roots, opened as needed.
#[derive(Default)]
pub struct FulltextPlugin {
    indexes: Arc<Indexes>,
}

/// An index open, and when it was last asked for.
struct Open {
    index: Arc<RwLock<Index>>,
    used: Instant,
    /// Its folder: never removed while it is open.
    folder: PathBuf,
    /// Whether its folder says what root it is of, as the scope says now
    /// ([`Indexes::record`]).
    recorded: bool,
}

/// The indexes of the roots the harvest reads, each behind its own lock.
#[derive(Default)]
struct Indexes {
    open: Mutex<HashMap<PathBuf, Open>>,
    /// Whether the plugin is on: off, no index is opened, and what the
    /// harvest hands it is refused (read again once it is back on).
    on: AtomicBool,
    /// Whether a thread is to let go of the indexes unused.
    sweeping: AtomicBool,
    /// Where they are: the plugin's corner of the cache.
    folder: Mutex<Option<PathBuf>>,
    /// What they may take on disk, all together.
    room: std::sync::atomic::AtomicU64,
    /// The plugin's while it is on: a merge stops when it is turned off.
    lifetime: Mutex<CancelToken>,
    /// What the indexes let go of were told outside a run and did not
    /// write (a plan's renames and removals), by folder (a drive's by its
    /// own, whatever path it is at): given back to each opened again,
    /// written by the next run.
    kept: Mutex<HashMap<PathBuf, crate::index::Unwritten>>,
    /// The roots in scope, as the last run told them (`Indexer::roots`):
    /// what a folder records of its root. Before any run, nothing is
    /// recorded (a drive's would be taken for the settings').
    scope: Mutex<Option<Arc<InScope>>>,
    /// The roots whose index was forgotten since the last run began (Forget
    /// the Index, a drive its owner forgot): no run makes or marks it again
    /// until the next begins, where one reading it meanwhile would make it
    /// again, saying it is the drive's.
    forgotten: Mutex<std::collections::HashSet<PathBuf>>,
    /// The roots whose drive went or is another since the last run began:
    /// no index of theirs is found either (their key now names another
    /// drive's), until the next run begins.
    retaken: Mutex<std::collections::HashSet<PathBuf>>,
    /// The harvest, whose keys name the folders (`Harvest::key_of`: a
    /// drive's by its identity).
    harvest: Mutex<std::sync::Weak<Harvest>>,
}

impl Indexes {
    /// The folder of `root`'s index, named by its key: the harvest's
    /// (`Harvest::key_of`: a drive's by its identity, wherever it is
    /// mounted), else the last run's scope's, else the folder's own.
    fn folder_of(&self, root: &Path) -> Option<PathBuf> {
        let folder = self.folder.lock().clone()?;
        let harvest = self.harvest.lock().upgrade();
        let scope = self.scope.lock().clone();
        let key = match (harvest, scope) {
            (Some(harvest), _) => harvest.key_of(root),
            (None, Some(scope)) => scope.key_of(root),
            (None, None) => skwir_core::harvest::root_key(root),
        };
        Some(folder.join(key?))
    }

    fn is_on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }

    /// The index of `root` where it is open, its use noted.
    fn opened(&self, root: &Path) -> Option<Arc<RwLock<Index>>> {
        let mut open = self.open.lock();
        let open = open.get_mut(root)?;
        open.used = Instant::now();
        Some(Arc::clone(&open.index))
    }

    /// `root`'s index, opened where it is not yet; `None` while the
    /// plugin is off. Says nothing of its root: only a run does
    /// ([`Indexes::of_in_run`]).
    fn of(self: &Arc<Self>, root: &Path) -> Option<Arc<RwLock<Index>>> {
        if !self.is_on() {
            return None;
        }
        if let Some(index) = self.opened(root) {
            return Some(index);
        }
        let folder = self.folder_of(root)?;
        Some(self.open_at(root, folder))
    }

    /// `root`'s index in `folder`, opened where it is not yet.
    fn open_at(self: &Arc<Self>, root: &Path, folder: PathBuf) -> Arc<RwLock<Index>> {
        let mut fresh = Index::open(&folder);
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
        index
    }

    /// `root`'s index as a run opens it: its folder made where there is
    /// none, saying what root it is of from the first (no folder is made
    /// that says nothing), and one there saying so as this run's scope
    /// does (one written by 0.9.0 included). `None` where its folder could
    /// not be made: what the run hands it is read again by the next.
    fn of_in_run(self: &Arc<Self>, root: &Path) -> Option<Arc<RwLock<Index>>> {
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
                if !made(&folder, &scope.kept_for(root)) {
                    return None;
                }
            }
        }
        let index = self.open_at(root, folder);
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
            && folder.file_name() != Some(OsStr::new(&skwir_core::harvest::volume_key(volume)))
        {
            return;
        }
        if KeptFor::read(&folder).as_ref() != Some(&kept)
            && let Err(error) = kept.write(&folder)
        {
            tracing::debug!(%error, "an index of contents does not say its root");
            return;
        }
        if let Some(open) = self.open.lock().get_mut(root) {
            open.recorded = true;
        }
    }

    /// The roots in scope as a run begins: kept to be recorded, every open
    /// index to say its root again as this run's scope does. Under the
    /// user's lock (`InScope::sweeps`), every folder whose root is no longer
    /// indexed removed (`InScope::lets_go`), and one that says nothing
    /// (made by 0.9.0) whose root is not in scope and whose index is of a
    /// layout before or empty (built again from every file anyway: nothing
    /// lost); what earlier removals left (`.gone-…`, `.new-…`) removed. An
    /// index open is let go of first, unwritten, unless held (a search) or
    /// writing: then it stays until the next run.
    fn sweep(&self, scope: &InScope) {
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
                remove(&path);
                continue;
            }
            if name.starts_with('.') {
                continue;
            }
            let kept = KeptFor::read(&path);
            let goes = match &kept {
                Some(kept) => scope.lets_go(&name, Some(kept)),
                None => !scope.is_live(&name) && !self.is_open(&path) && stale(&path),
            };
            if !goes {
                continue;
            }
            let Some(gone) = self.take_away(&path) else {
                continue;
            };
            remove(&gone);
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
                    tracing::debug!(%error, "an index of contents of a folder no longer indexed not removed");
                }
                None
            }
        }
    }

    /// The drive `owner` names `volume` is no longer kept, by its owner's
    /// word: every folder that says it is of it, under any key, removed,
    /// its index let go of unwritten (waited for where held), and no run
    /// makes it again before the next begins. By its folder, never its
    /// path, which may hold another drive now; never one of a root the
    /// settings name (the next run says it is theirs).
    fn forget_asked(&self, owner: &str, volume: &str, named: &[PathBuf]) {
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
                    tracing::debug!(%error, "an index of contents of a drive forgotten not removed");
                    false
                }
            });
            drop(held);
            if let Some(gone) = gone {
                remove(&gone);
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
    fn forget_root(&self, root: &Path) {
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
        // Writes nothing more: no merge under way makes its folder again.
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
                    tracing::debug!(%error, "an index of contents not removed");
                    None
                }
            }
        });
        drop(held);
        if let Some(gone) = gone {
            remove(&gone);
        }
    }

    /// The drive at `root` went, or another is there now: its index, open,
    /// let go of, what plans told it kept for its own folder (given back
    /// when that drive's index opens again), never handed to the next.
    fn let_go(&self, root: &Path) {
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
    fn existing(self: &Arc<Self>, root: &Path) -> Option<Arc<RwLock<Index>>> {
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

    /// Let go of the indexes once unused for [`IDLE`], on a thread of its
    /// own while any is open.
    fn let_go_later(self: &Arc<Self>) {
        if self.sweeping.swap(true, Ordering::AcqRel) {
            return;
        }
        let weak = Arc::downgrade(self);
        let spawned = std::thread::Builder::new()
            .name("skwir-fulltext-idle".into())
            .spawn(move || {
                loop {
                    let Some(wait) = weak.upgrade().map(|indexes| indexes.next_unused()) else {
                        return;
                    };
                    std::thread::sleep(wait);
                    let Some(indexes) = weak.upgrade() else {
                        return;
                    };
                    if !indexes.let_go_unused(IDLE) {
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
    /// goes unused for [`IDLE`]; one unused already but held (a run, a
    /// search) is asked again [`IDLE`] later.
    fn next_unused(&self) -> Duration {
        let now = Instant::now();
        self.open
            .lock()
            .values()
            .map(|open| {
                let left = (open.used + IDLE).saturating_duration_since(now);
                if left.is_zero() { IDLE } else { left }
            })
            .min()
            .unwrap_or(IDLE)
    }

    /// Let go of the indexes unused for `idle` that no one holds and that
    /// buffer no document (a run's, which writes them): what they were
    /// told outside a run and did not write is kept apart, given back as
    /// each is opened again. Whether some are still open.
    fn let_go_unused(&self, idle: Duration) -> bool {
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
            skwir_core::scheduler::release_now();
        }
        still
    }

    /// What every index takes, open or not: their folders on disk, and
    /// what the open ones buffered.
    fn bytes(&self) -> u64 {
        let on_disk = self
            .folder
            .lock()
            .clone()
            .map_or(0, |folder| folder_bytes(&folder));
        let buffered: u64 = self
            .all()
            .iter()
            .map(|(_, index)| index.read().pending_bytes())
            .sum();
        on_disk + buffered
    }

    /// Whether `root`'s index holds what the harvest read: its mark, and
    /// nothing found damaged since.
    fn holds(self: &Arc<Self>, root: &Path) -> bool {
        self.marked(root)
            && self
                .existing(root)
                .is_some_and(|index| index.read().rebuild_because().is_none())
    }

    /// Whether `root`'s index is marked as holding what the harvest read.
    /// The mark is written and taken away under the index's lock: asked
    /// under it, it says what the index holds as it stands.
    fn marked(&self, root: &Path) -> bool {
        self.folder_of(root)
            .is_some_and(|folder| folder.join(HOLDS).is_file())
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
            tracing::debug!(%error, "an index's mark not written");
        }
    }

    /// A run over `root` ended: its index saved and marked as holding
    /// what was read, then merged where due, searches reading it
    /// meanwhile. A merge that fails (a segment found damaged) leaves it
    /// to be built again: unmarked, then emptied, so that no search rests
    /// on what it no longer holds and the next run reads every file again.
    fn ended(self: &Arc<Self>, root: &Path) {
        let Some(index) = self.of_in_run(root) else {
            return;
        };
        {
            let mut index = index.write();
            index.reopen_if_changed();
            let saved = index.flush().is_ok() && index.rebuild_because().is_none();
            self.mark(root, saved);
            if !saved {
                return;
            }
        }
        self.record(root);
        let cancel = self.lifetime.lock().clone();
        match crate::merge_apart(|| index.write(), &cancel) {
            Ok(_) => {}
            // A segment found damaged: built again.
            Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
                tracing::debug!(%error, "an index of contents not merged: to be built again");
                let mut index = index.write();
                self.mark(root, false);
                index.clear();
                if let Err(error) = index.flush() {
                    tracing::debug!(%error, "an index of contents not emptied");
                }
            }
            // The system refused (no room, too many files open, a
            // permission): what it holds stands, merged at the next run.
            Err(error) => {
                tracing::debug!(%error, "an index of contents not merged: merged at the next run");
            }
        }
    }

    /// Every index open, by root.
    fn all(&self) -> Vec<(PathBuf, Arc<RwLock<Index>>)> {
        self.open
            .lock()
            .iter()
            .map(|(root, open)| (root.clone(), Arc::clone(&open.index)))
            .collect()
    }
}

/// What a folder of the indexes' corner taken away is named before it is
/// removed, and what one being made is named until it says its root.
const GONE: &str = ".gone-";
const NEW: &str = ".new-";

/// A name beside `folder`, in the indexes' corner, beginning `prefix`,
/// that no other takes.
fn aside(folder: &Path, prefix: &str) -> Option<PathBuf> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let name = folder.file_name()?.to_string_lossy();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    Some(folder.with_file_name(format!("{prefix}{name}-{}-{n}", std::process::id())))
}

/// Make `folder` where it is not, saying it is `kept`'s from the first:
/// made aside (`.new-…`) and renamed into place. Whether it is there.
fn made(folder: &Path, kept: &KeptFor) -> bool {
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
            remove(&staged);
            // Made meanwhile: what it says is written as it opens.
            folder.is_dir() || {
                tracing::debug!(%error, "an index of contents has no folder");
                false
            }
        }
    }
}

/// Remove `folder` and what it holds, where it is.
fn remove(folder: &Path) {
    if let Err(error) = std::fs::remove_dir_all(folder)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::debug!(%error, "a folder of the indexes of contents not removed");
    }
}

/// Whether the index in `folder`, which says nothing of its root, holds
/// nothing to keep: of a layout before (every one 0.9.0 wrote), damaged,
/// or empty. Built again from every file anyway, wherever its root is.
fn stale(folder: &Path) -> bool {
    let index = Index::open(folder);
    index.rebuild_because().is_some() || index.is_empty()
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

impl Plugin for FulltextPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> words::Words {
        words!(fulltext_plugin_title = "Index of Contents")
    }

    fn description(&self) -> words::Words {
        words!(
            fulltext_plugin_description = "Searches by content answer at once in the folders indexed: an index of the words their files hold"
        )
    }

    fn group(&self) -> Option<Group> {
        Some(Group::Finding)
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Read])
    }

    fn register(&self, app: &App) {
        *self.indexes.folder.lock() = Some(app.cache.namespace(ID).folder("roots"));
        *self.indexes.harvest.lock() = Arc::downgrade(&app.harvest);
        *self.indexes.lifetime.lock() = app.lifetime().child();
        self.indexes.on.store(true, Ordering::Release);
        app.settings.declare(
            SettingSpec::integer(
                ROOM_MB,
                words!(
                    fulltext_room_mb = "Room for the index of contents",
                    note = "A setting's title on the Index page: how many megabytes the index of the words files hold may take in the cache."
                ),
                (
                    words!(fulltext_room_mb_description_first = "In megabytes, in the cache."),
                    words!(
                        fulltext_room_mb_description_more = "Past it, nothing more is read for it until room is made.",
                        note = "What a setting's description says after its first sentence, in its tooltip."
                    ),
                ),
                256,
                (16, 65_536),
            )
            .page(page::INDEX)
            .section(section::CONTENTS_INDEX),
        );
        self.follow_room(app);
        app.harvest.register(
            ID,
            Arc::new(Contents {
                indexes: Arc::clone(&self.indexes),
                fields: Arc::clone(&app.fields),
            }),
        );
        app.hints.register(
            ID,
            Arc::new(Hints {
                indexes: Arc::clone(&self.indexes),
                harvest: Arc::clone(&app.harvest),
            }),
        );
    }

    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys.iter().any(|key| key == ROOM_MB) {
            self.follow_room(app);
        }
    }

    fn on_disable(&self, _app: &App) {
        // Nothing more opened, and what the harvest hands it refused.
        self.indexes.on.store(false, Ordering::Release);
        // A merge under way let go of, before the indexes are: one handed
        // back after would be the old index's.
        self.indexes.lifetime.lock().cancel();
        // Let go of unwritten: what a run buffered is not yet in its record
        // (its checkpoints write first), and what plans changed outside a
        // run the next run finds again. Written here, outside the user's
        // lock, it could write over what another Skwir's run wrote.
        self.indexes.open.lock().clear();
        // Told again by the next run once it is back.
        self.indexes.scope.lock().take();
    }
}

impl FulltextPlugin {
    fn follow_room(&self, app: &App) {
        let mb = app.settings.get::<i64>(ROOM_MB).unwrap_or(256).max(16);
        self.indexes.room.store(
            u64::try_from(mb).unwrap_or(256) << 20,
            std::sync::atomic::Ordering::Relaxed,
        );
    }
}

/// A text file's text taken as the harvest reads it, to its end
/// ([`Indexer::text_sink`]): what the index keeps of it, made piece by
/// piece.
struct Sink(crate::index::Streaming);

impl skwir_core::harvest::TextSink for Sink {
    fn piece(&mut self, text: &str) {
        self.0.piece(text.as_bytes());
    }

    fn finish(self: Box<Self>) -> Arc<dyn std::any::Any + Send + Sync> {
        Arc::new(self.0.finish())
    }
}

/// The harvest's side: what it reads is added to the root's index.
struct Contents {
    indexes: Arc<Indexes>,
    fields: Arc<Fields>,
}

impl Indexer for Contents {
    fn id(&self) -> &'static str {
        ID
    }

    /// Its segments' layout: another, and the next run walks (the index,
    /// of another layout, is built again from every file anyway).
    fn version(&self) -> u32 {
        crate::segment::LAYOUT
    }

    fn keys(&self) -> &'static [&'static str] {
        &[keys::TEXT]
    }

    /// What reads as text: a document a reader gives the text of, a text
    /// file by its type, a file whose name says nothing (its bytes tell).
    fn wants(&self, name: &OsStr, size: u64) -> bool {
        if size == 0 {
            return false;
        }
        if self.fields.read_by_reader(keys::TEXT, name) {
            return true;
        }
        match skwir_platform::mime::by_name(name) {
            None => true,
            Some(mime) => skwir_platform::mime::is_kind(&mime, skwir_platform::mime::Kind::Text),
        }
    }

    /// A text file is read to its end, its trigrams found as it is read:
    /// what the index keeps of a text needs never all of it at once.
    fn text_sink(&self) -> Option<Box<dyn skwir_core::harvest::TextSink>> {
        Some(Box::new(Sink(crate::index::Streaming::new())))
    }

    /// Refused while the plugin is off: the harvest reads them again.
    fn index(&self, root: &Path, batch: &[Harvested], _cancel: &CancelToken) -> anyhow::Result<()> {
        let index = self.indexes.of_in_run(root).ok_or_else(|| {
            if self.indexes.is_on() {
                anyhow::anyhow!("no folder for the index of {}", root.display())
            } else {
                anyhow::anyhow!("the index of contents is turned off")
            }
        })?;
        let mut index = index.write();
        index.reopen_if_changed();
        for file in batch {
            let Ok(rel) = file.path.strip_prefix(root) else {
                continue;
            };
            // Its text read as a stream: what the sink made of it.
            if let Some(text) = file
                .streamed(ID)
                .and_then(|made| made.downcast_ref::<crate::index::Streamed>())
            {
                let identity = file.identity.0.kept_as(&file.path);
                let version = Version {
                    size: file.identity.1,
                    modified: file.identity.2,
                };
                index.add_streamed(rel, &identity, version, text);
                if index.flush_due() {
                    index.flush()?;
                }
                continue;
            }
            match file.get(keys::TEXT).and_then(Value::as_str) {
                Some(text) => {
                    let identity = file.identity.0.kept_as(&file.path);
                    index.add(Doc {
                        path: rel,
                        identity: &identity,
                        version: Version {
                            size: file.identity.1,
                            modified: file.identity.2,
                        },
                        text: text.as_bytes(),
                    });
                }
                // No text (a binary file, an empty document): nothing of
                // it is kept.
                None => {
                    index.remove(rel);
                }
            }
            if index.flush_due() {
                index.flush()?;
            }
        }
        Ok(())
    }

    /// What it was handed, written: the harvest's record says next that
    /// those files were read.
    fn checkpoint(&self, root: &Path) -> anyhow::Result<()> {
        if !self.indexes.is_on() {
            anyhow::bail!("the index of contents is turned off");
        }
        let Some(index) = self.indexes.existing(root) else {
            return Ok(());
        };
        let mut index = index.write();
        index.reopen_if_changed();
        index.flush()?;
        Ok(())
    }

    /// The whole root forgotten (`Harvest::forget_root`): its index let go
    /// of unwritten, unmarked and removed, never a removal kept to be done
    /// again on what another Skwir reads there since.
    fn forget(&self, root: &Path, paths: &[PathBuf]) {
        if paths.iter().any(|path| root.starts_with(path)) {
            self.indexes.forget_root(root);
            return;
        }
        let Some(index) = self.indexes.existing(root) else {
            return;
        };
        let mut index = index.write();
        index.reopen_if_changed();
        for path in paths {
            if let Ok(rel) = path.strip_prefix(root) {
                index.remove(rel);
            }
        }
    }

    /// A file moved keeps its document at its new path (`Index::rename`),
    /// so the harvest's record may follow it too: it is not read again.
    fn follows_renames(&self) -> bool {
        true
    }

    fn rename(&self, root: &Path, from: &Path, to: &Path) {
        let Some(index) = self.indexes.existing(root) else {
            return;
        };
        if let (Ok(from), Ok(to)) = (from.strip_prefix(root), to.strip_prefix(root)) {
            let mut index = index.write();
            index.reopen_if_changed();
            index.rename(from, to);
        }
    }

    /// Every root's index counts, open or not.
    fn room_left(&self) -> u64 {
        self.indexes
            .room
            .load(Ordering::Relaxed)
            .saturating_sub(self.indexes.bytes())
    }

    /// Saved, marked as holding what was read, and merged where due.
    fn ended(&self, root: &Path, _status: &Status) {
        self.indexes.ended(root);
    }

    /// The roots this run's indexes say they are of; the folders of roots
    /// no longer indexed removed, under the user's lock the run holds;
    /// nothing while the plugin is off.
    fn roots(&self, scope: &InScope) {
        if self.indexes.is_on() {
            self.indexes.sweep(scope);
        }
    }

    /// The drive's folders removed, under every key: its owner's word.
    fn forget_asked(&self, owner: &str, volume: &str, named: &[PathBuf]) {
        self.indexes.forget_asked(owner, volume, named);
    }

    /// The drive at `root` went or is another: its index let go of.
    fn let_go(&self, root: &Path) {
        self.indexes.let_go(root);
    }

    /// Asked as a run starts, under the user's lock: what another Skwir
    /// wrote since is read first. While the plugin is off, nothing is
    /// asked of it: the other indexes are not read again for it.
    fn holds(&self, root: &Path) -> bool {
        if !self.indexes.is_on() {
            return true;
        }
        if let Some(index) = self.indexes.existing(root) {
            index.write().reopen_if_changed();
            // One there says what root it is of, as this run's scope does
            // (one written by 0.9.0 included).
            self.indexes.record(root);
        }
        let holds = self.indexes.holds(root);
        if !holds && let Some(index) = self.indexes.existing(root) {
            // Read again from nothing, and written so at once, under the
            // user's lock the run holds: an index emptied in memory alone
            // (a run cancelled before its first checkpoint) would be
            // emptied again on what another Skwir wrote since.
            let mut index = index.write();
            self.indexes.mark(root, false);
            index.clear();
            if let Err(error) = index.flush() {
                tracing::debug!(%error, "an index of contents not emptied");
            }
        }
        holds
    }
}

/// The searches' side: what may match a `content:` term, and how far that
/// can be trusted.
struct Hints {
    indexes: Arc<Indexes>,
    harvest: Arc<Harvest>,
}

impl HintProvider for Hints {
    fn id(&self) -> &'static str {
        ID
    }

    /// Every file of an index under `root`, or holding it, that may hold
    /// `value` (a regular expression), and every file there the harvest
    /// could not read (too large, a read that failed), which the search
    /// greps as a walk would; `None` where no index is there, or where the
    /// pattern narrows nothing.
    fn candidates(
        &self,
        key: &str,
        value: &str,
        root: &Path,
        cancel: &CancelToken,
    ) -> Option<Vec<PathBuf>> {
        if key != CONTENT {
            return None;
        }
        let pattern = Pattern::new(value, true);
        if !pattern.narrows() {
            return None;
        }
        let mut found = Vec::new();
        let mut said = false;
        for index_root in self.roots_meeting(root) {
            // Not opened where it holds nothing yet.
            if !self.indexes.marked(&index_root) {
                continue;
            }
            let Some(shared) = self.indexes.existing(&index_root) else {
                continue;
            };
            // Written by another Skwir since: read again, so that no file
            // it named is looked for in a segment it let go of.
            if shared.read().changed_on_disk() {
                shared.write().reopen_if_changed();
            }
            let index = shared.read();
            // Again under the lock, under which the mark is taken away.
            if !self.indexes.marked(&index_root) || index.rebuild_because().is_some() {
                continue;
            }
            let answer = index.candidates(&pattern, cancel);
            let (len, damaged) = (index.len(), index.rebuild_because().is_some());
            drop(index);
            if damaged {
                // A segment found damaged (its files named, never fewer):
                // unmarked under its lock, so that the next run builds it
                // again, even once it is let go of.
                let _held = shared.write();
                self.indexes.mark(&index_root, false);
            }
            match answer {
                Candidates::All => return None,
                Candidates::Some(paths) => {
                    // What it holds nothing of may match: the search reads
                    // it too, which counts as what it names does.
                    let unread = self.harvest.unread_files_below(&index_root, root);
                    // So many that the walk answers sooner: nothing said.
                    if paths.len() + unread.len() > (len / GIVES_WAY_PAST).max(NAMED_AT_LEAST) {
                        return None;
                    }
                    said = true;
                    found.extend(
                        paths
                            .into_iter()
                            .map(|rel| index_root.join(rel))
                            .filter(|path| path.starts_with(root)),
                    );
                    found.extend(unread);
                }
            }
        }
        said.then_some(found)
    }

    /// None: the files under `root` the harvest could not read are named
    /// among the candidates, and the search greps them (`candidates`).
    fn unread(&self, _key: &str, _root: &Path) -> u64 {
        0
    }

    /// The harvest's proof of the root holding `root`, where its index
    /// holds what the harvest read; its holes below `root`.
    fn coverage(&self, key: &str, root: &Path) -> Option<Coverage> {
        if key != CONTENT {
            return None;
        }
        let (index_root, status) = self.harvest.covering(ID, root)?;
        if !self.indexes.holds(&index_root) {
            return None;
        }
        let proof = match status.proof {
            Proof::NotCovered(_) => return None,
            proof => proof,
        };
        // A search inside a folder the harvest left out: nothing there is
        // covered.
        if status.holes.iter().any(|hole| root.starts_with(&hole.path)) {
            return None;
        }
        Some(Coverage {
            names: proof,
            attrs: proof,
            holes: status
                .holes
                .into_iter()
                .filter(|hole| hole.path.starts_with(root))
                .collect(),
        })
    }
}

impl Hints {
    /// The roots the harvest knows that hold `root` or lie under it,
    /// whether their index is open now or not.
    fn roots_meeting(&self, root: &Path) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if let Some((holding, _)) = self.harvest.covering(ID, root) {
            roots.push(holding);
        }
        for index_root in self.harvest.roots() {
            if index_root.starts_with(root) && !roots.contains(&index_root) {
                roots.push(index_root);
            }
        }
        roots
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The indexes in a folder of the test's own, the plugin on, and a
    /// root to index.
    fn indexes() -> (tempfile::TempDir, Arc<Indexes>, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir(&root).unwrap();
        let indexes = Arc::new(Indexes::default());
        *indexes.folder.lock() = Some(tmp.path().join("cache"));
        indexes.on.store(true, Ordering::Release);
        (tmp, indexes, root)
    }

    /// `segments` segments of ten files each, written.
    fn fill(index: &RwLock<Index>, from: usize, segments: usize) {
        let mut index = index.write();
        for i in from..from + segments * 10 {
            let path = PathBuf::from(format!("d{}/f{i:03}.txt", i % 7));
            let text = format!("needle {i} in a synthetic text");
            index.add(Doc {
                path: &path,
                identity: format!("1:{i}").as_bytes(),
                version: Version {
                    size: text.len() as u64,
                    modified: 7,
                },
                text: text.as_bytes(),
            });
            if i % 10 == 9 {
                index.flush().unwrap();
            }
        }
    }

    /// A run's end merges what is due; a merge that finds a segment
    /// damaged leaves the index unmarked and empty, to be read again,
    /// never marked as holding what it no longer holds.
    #[test]
    fn a_merge_that_fails_leaves_the_index_to_be_built_again() {
        let (_tmp, indexes, root) = indexes();
        let index = indexes.of(&root).unwrap();
        fill(&index, 0, MAX_SEGMENTS_PAST);
        indexes.ended(&root);
        assert!(indexes.holds(&root));
        assert_eq!(index.read().segments(), 1);

        fill(&index, 1_000, MAX_SEGMENTS_PAST);
        let folder = indexes.folder_of(&root).unwrap();
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|x| x == "seg") {
                // The last byte is in its posting lists, read by a merge.
                let mut bytes = std::fs::read(&path).unwrap();
                let last = bytes.len() - 1;
                bytes[last] ^= 0x01;
                std::fs::write(&path, bytes).unwrap();
            }
        }
        // Opened again: a segment written keeps its lists in memory, one
        // opened reads them when first needed.
        indexes.open.lock().clear();
        let index = indexes.of(&root).unwrap();
        indexes.ended(&root);
        assert!(!indexes.marked(&root));
        assert!(!indexes.holds(&root));
        assert!(index.read().is_empty());
        let segs = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "seg"))
            .count();
        assert_eq!(segs, 0);
        assert!(Index::open(&folder).is_empty());
    }

    /// A merge the system refuses (here a segment it may not read) keeps
    /// the index as it is, marked: merged at the next run, never read again
    /// whole. Not where permissions are not asked (root).
    #[cfg(unix)]
    #[test]
    fn a_merge_refused_keeps_the_index() {
        use std::os::unix::fs::PermissionsExt;
        let (_tmp, indexes, root) = indexes();
        let index = indexes.of(&root).unwrap();
        fill(&index, 0, MAX_SEGMENTS_PAST);
        let folder = indexes.folder_of(&root).unwrap();
        let seg = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "seg"))
            .unwrap();
        let mode = |mode| std::fs::set_permissions(&seg, std::fs::Permissions::from_mode(mode));
        // Once the index is open: one opened from a segment it may not
        // read opens empty, to be built again.
        mode(0o000).unwrap();
        if std::fs::read(&seg).is_ok() {
            mode(0o644).unwrap();
            return;
        }
        indexes.ended(&root);
        mode(0o644).unwrap();
        assert!(indexes.holds(&root));
        assert_eq!(index.read().len(), MAX_SEGMENTS_PAST * 10);
        assert_eq!(index.read().segments(), MAX_SEGMENTS_PAST);
        assert!(index.read().merge_due());
        // The next run's end merges it.
        indexes.ended(&root);
        assert!(indexes.holds(&root));
        assert_eq!(index.read().segments(), 1);
        assert_eq!(index.read().len(), MAX_SEGMENTS_PAST * 10);
    }

    /// Damage a search finds unmarks the index: the next run builds it
    /// again, even once the index was let go of in between.
    #[test]
    fn damage_a_search_finds_unmarks_the_index() {
        let (tmp, indexes, root) = indexes();
        fill(&indexes.of(&root).unwrap(), 0, 1);
        indexes.ended(&root);
        assert!(indexes.holds(&root));
        let folder = indexes.folder_of(&root).unwrap();
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|x| x == "seg") {
                // The last byte is in its posting lists.
                let mut bytes = std::fs::read(&path).unwrap();
                let last = bytes.len() - 1;
                bytes[last] ^= 0x01;
                std::fs::write(&path, bytes).unwrap();
            }
        }
        let harvest = Arc::new(Harvest::gated(Arc::new(
            skwir_core::registry::OwnerGate::default(),
        )));
        let cache = skwir_core::cache::Cache::new(tmp.path().join("harvest"));
        harvest.read_back(std::slice::from_ref(&root), &cache.namespace("harvest"));
        let hints = Hints {
            indexes: Arc::clone(&indexes),
            harvest,
        };
        let named = hints
            .candidates(CONTENT, "needle", &root, &CancelToken::new())
            .unwrap();
        assert_eq!(named.len(), 10, "every file of the segment");
        assert!(!indexes.marked(&root));
        indexes.open.lock().clear();
        assert!(!indexes.holds(&root));
    }

    /// Turned off, the plugin lets go of a merge under way: the index
    /// stays as it was, marked.
    #[test]
    fn a_merge_stops_when_the_plugin_is_turned_off() {
        let (_tmp, indexes, root) = indexes();
        let index = indexes.of(&root).unwrap();
        fill(&index, 0, MAX_SEGMENTS_PAST);
        indexes.lifetime.lock().cancel();
        indexes.ended(&root);
        assert!(indexes.holds(&root));
        assert_eq!(index.read().segments(), MAX_SEGMENTS_PAST);
    }

    /// Segments enough for a merge.
    const MAX_SEGMENTS_PAST: usize = crate::MAX_SEGMENTS + 4;

    /// Turned off, nothing is opened: what the harvest hands it is
    /// refused, never written to an index let go of.
    #[test]
    fn turned_off_it_opens_nothing() {
        let (_tmp, indexes, root) = indexes();
        fill(&indexes.of(&root).unwrap(), 0, 1);
        indexes.on.store(false, Ordering::Release);
        indexes.open.lock().clear();
        assert!(indexes.of(&root).is_none());
        assert!(indexes.existing(&root).is_none());
        assert!(indexes.open.lock().is_empty());
        indexes.ended(&root);
        assert!(!indexes.marked(&root));
    }

    /// An index unused is let go of, but not one someone holds, nor one
    /// holding what is not written yet.
    #[test]
    fn an_index_unused_is_let_go_of() {
        let (tmp, indexes, root) = indexes();
        let other = tmp.path().join("other");
        std::fs::create_dir(&other).unwrap();
        fill(&indexes.of(&root).unwrap(), 0, 1);
        let held = indexes.of(&other).unwrap();
        assert!(indexes.let_go_unused(Duration::ZERO));
        assert_eq!(indexes.all().len(), 1, "the one held stays");
        drop(held);
        // Buffered, not written: it stays until a run writes it.
        let index = indexes.of(&other).unwrap();
        index.write().add(Doc {
            path: Path::new("new.txt"),
            identity: b"1:9",
            version: Version {
                size: 3,
                modified: 7,
            },
            text: b"new",
        });
        drop(index);
        assert!(indexes.let_go_unused(Duration::ZERO));
        indexes.of(&other).unwrap().write().flush().unwrap();
        assert!(!indexes.let_go_unused(Duration::ZERO));
        assert!(indexes.all().is_empty());
        // Opened again, it holds what was written.
        assert_eq!(indexes.of(&root).unwrap().read().len(), 10);
    }

    /// Two Skwirs over one cache: what each opens of a root.
    fn second(tmp: &Path) -> Arc<Indexes> {
        let indexes = Arc::new(Indexes::default());
        *indexes.folder.lock() = Some(tmp.join("cache"));
        indexes.on.store(true, Ordering::Release);
        indexes
    }

    /// A root forgotten here while another Skwir reads it again: nothing of
    /// the forget is done again on what the other wrote, which this one
    /// then holds whole, and writes so.
    #[test]
    fn a_root_forgotten_never_empties_what_another_read_since() {
        let (tmp, a, root) = indexes();
        let b = second(tmp.path());
        fill(&b.of(&root).unwrap(), 0, 2);
        b.ended(&root);
        assert!(a.holds(&root));
        assert_eq!(a.of(&root).unwrap().read().len(), 20);
        // Here: Forget the Index.
        a.forget_root(&root);
        assert!(!a.marked(&root));
        assert!(a.all().is_empty());
        assert!(!a.folder_of(&root).unwrap().exists());
        // There, its next run: holding nothing, read again, written.
        let index = b.of(&root).unwrap();
        index.write().reopen_if_changed();
        assert!(!b.holds(&root));
        index.write().clear();
        drop(index);
        fill(&b.of(&root).unwrap(), 0, 2);
        b.ended(&root);
        // Here again: a search, then a run's end.
        assert!(a.holds(&root));
        assert_eq!(a.of(&root).unwrap().read().len(), 20);
        a.ended(&root);
        assert!(a.holds(&root));
        assert_eq!(Index::open(&a.folder_of(&root).unwrap()).len(), 20);
    }

    /// An index told of a plan's rename outside a run is let go of all the
    /// same, and told again as it is opened again.
    #[test]
    fn an_index_told_outside_a_run_is_let_go_of_and_told_again() {
        let (_tmp, indexes, root) = indexes();
        fill(&indexes.of(&root).unwrap(), 0, 1);
        indexes
            .of(&root)
            .unwrap()
            .write()
            .rename(Path::new("d0/f000.txt"), Path::new("moved.txt"));
        assert!(!indexes.let_go_unused(Duration::ZERO));
        assert!(indexes.all().is_empty());
        let index = indexes.of(&root).unwrap();
        let index = index.read();
        assert!(index.version_of(Path::new("moved.txt")).is_some());
        assert!(index.version_of(Path::new("d0/f000.txt")).is_none());
        assert_eq!(index.len(), 10);
    }

    /// One unused but held (a run, a search) is asked again an idle
    /// period later, never every second.
    #[test]
    fn one_held_is_asked_again_an_idle_period_later() {
        let (_tmp, indexes, root) = indexes();
        let held = indexes.of(&root).unwrap();
        indexes.open.lock().get_mut(&root).unwrap().used =
            Instant::now().checked_sub(2 * IDLE).unwrap();
        assert!(indexes.let_go_unused(IDLE));
        assert_eq!(indexes.next_unused(), IDLE);
        drop(held);
        assert!(!indexes.let_go_unused(IDLE));
    }

    /// A plan's rename keeps the document at its new path, so the
    /// harvest's record may follow it: the file is not read again.
    #[test]
    fn a_rename_keeps_its_document_and_is_followed() {
        let (tmp, indexes, root) = indexes();
        let cache = skwir_core::cache::Cache::new(tmp.path().join("fields"));
        let contents = Contents {
            indexes: Arc::clone(&indexes),
            fields: Arc::new(Fields::new(cache.namespace("fields"))),
        };
        assert!(contents.follows_renames());
        fill(&indexes.of(&root).unwrap(), 0, 1);
        let version = indexes
            .of(&root)
            .unwrap()
            .read()
            .version_of(Path::new("d0/f000.txt"));
        assert!(version.is_some());
        contents.rename(&root, &root.join("d0"), &root.join("e0"));
        let index = indexes.of(&root).unwrap();
        let index = index.read();
        assert_eq!(index.version_of(Path::new("e0/f000.txt")), version);
        assert!(index.version_of(Path::new("d0/f000.txt")).is_none());
        assert_eq!(index.len(), 10);
    }

    /// A search from above an indexed root asks its index whether it is
    /// open now or not: the roots are the harvest's, not the indexes open.
    #[test]
    fn a_search_above_asks_every_root_below() {
        let (tmp, indexes, root) = indexes();
        let harvest = Arc::new(Harvest::gated(Arc::new(
            skwir_core::registry::OwnerGate::default(),
        )));
        let cache = skwir_core::cache::Cache::new(tmp.path().join("harvest"));
        harvest.read_back(std::slice::from_ref(&root), &cache.namespace("harvest"));
        let hints = Hints {
            indexes: Arc::clone(&indexes),
            harvest,
        };
        assert!(indexes.all().is_empty());
        assert_eq!(hints.roots_meeting(tmp.path()), vec![root.clone()]);
        assert!(
            hints
                .roots_meeting(&tmp.path().join("elsewhere"))
                .is_empty()
        );
    }

    /// A run that finds the index not holding what it read empties it,
    /// written at once; cancelled before its first checkpoint, then run
    /// again after another Skwir built the index whole, it keeps what the
    /// other built.
    #[test]
    fn a_run_cancelled_after_emptying_keeps_what_another_built() {
        let (tmp, a, root) = indexes();
        let b = second(tmp.path());
        let contents = |indexes: &Arc<Indexes>| Contents {
            indexes: Arc::clone(indexes),
            fields: Arc::new(Fields::new(
                skwir_core::cache::Cache::new(tmp.path().join("fields")).namespace("fields"),
            )),
        };
        // Here: a run finds it unmarked, empties it, is cancelled.
        fill(&a.of(&root).unwrap(), 0, 1);
        assert!(!contents(&a).holds(&root));
        assert_eq!(a.of(&root).unwrap().read().len(), 0);
        // There: built whole, marked.
        assert!(!contents(&b).holds(&root));
        fill(&b.of(&root).unwrap(), 0, 2);
        b.ended(&root);
        // Here again: its next run holds what the other built.
        assert!(contents(&a).holds(&root));
        assert_eq!(a.of(&root).unwrap().read().len(), 20);
        a.ended(&root);
        assert!(a.holds(&root));
        assert_eq!(Index::open(&a.folder_of(&root).unwrap()).len(), 20);
    }

    /// The room left counts every root's index on disk, open or not.
    #[test]
    fn the_room_counts_indexes_not_open() {
        let (_tmp, indexes, root) = indexes();
        assert_eq!(indexes.bytes(), 0);
        fill(&indexes.of(&root).unwrap(), 0, 2);
        let open = indexes.bytes();
        assert!(open > 0);
        indexes.open.lock().clear();
        assert_eq!(indexes.bytes(), open);
    }

    /// The harvest's side of `indexes`, as a run tells it the roots.
    fn contents(indexes: &Arc<Indexes>, tmp: &Path) -> Contents {
        Contents {
            indexes: Arc::clone(indexes),
            fields: Arc::new(Fields::new(
                skwir_core::cache::Cache::new(tmp.join("fields")).namespace("fields"),
            )),
        }
    }

    /// The scope of the settings' `roots` alone, nothing asked.
    fn settings(roots: &[&Path]) -> InScope {
        let roots: Vec<PathBuf> = roots.iter().map(|r| r.to_path_buf()).collect();
        InScope::new(&roots, Vec::new())
    }

    /// The drive `stick`, its owner skwird, by the identity "uuid-stick".
    fn drive(stick: &Path) -> Vec<(Arc<str>, Vec<(PathBuf, String)>)> {
        vec![(
            "skwird".into(),
            vec![(stick.to_path_buf(), "uuid-stick".to_owned())],
        )]
    }

    /// A run's index of `root`: written, marked, let go of.
    fn indexed(indexes: &Arc<Indexes>, root: &Path) -> PathBuf {
        fill(&indexes.of(root).unwrap(), 0, 1);
        indexes.ended(root);
        indexes.open.lock().remove(root);
        indexes.folder_of(root).unwrap()
    }

    /// A folder of the cache as though an index of `kept`'s root had been
    /// kept there under `key`: what a root that cannot be stat-ed now left.
    fn left_by(indexes: &Indexes, key: &str, kept: Option<&KeptFor>) -> PathBuf {
        let folder = indexes.folder.lock().clone().unwrap().join(key);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("1.seg"), b"synthetic").unwrap();
        if let Some(kept) = kept {
            kept.write(&folder).unwrap();
        }
        folder
    }

    /// A root taken out of the indexed folders: its index's folder is
    /// removed as the next run begins, never while it is open, and the
    /// room counts only what stays.
    #[test]
    fn a_root_no_longer_indexed_loses_its_folder_at_the_next_run() {
        let (tmp, indexes, root) = indexes();
        let other = tmp.path().join("other");
        std::fs::create_dir(&other).unwrap();
        let contents = contents(&indexes, tmp.path());
        contents.roots(&settings(&[&root, &other]));
        let kept = indexed(&indexes, &root);
        let gone = indexed(&indexes, &other);
        assert_eq!(
            KeptFor::read(&gone),
            Some(KeptFor {
                path: other.clone(),
                asked_by: None,
                volume: None,
            })
        );
        let both = indexes.bytes();
        // Taken out while a search holds its index: kept until let go of.
        let held = indexes.of(&other).unwrap();
        contents.roots(&settings(&[&root]));
        assert!(gone.is_dir());
        // Unheld, it is let go of first.
        drop(held);
        contents.roots(&settings(&[&root]));
        assert!(!gone.exists());
        assert!(indexes.opened(&other).is_none());
        assert!(kept.is_dir());
        assert!(indexes.bytes() < both);
        assert_eq!(indexes.of(&root).unwrap().read().len(), 10);
        // Turned off, nothing is removed.
        indexes.open.lock().clear();
        indexes.on.store(false, Ordering::Release);
        contents.roots(&settings(&[]));
        assert!(kept.is_dir());
    }

    /// A root that cannot be stat-ed now (a folder on a drive unplugged)
    /// keeps its index while it is in scope; out of scope, it goes all the
    /// same. A drive's, keyed by its identity, stays while it is away, its
    /// owner saying nothing or keeping it, and goes once its owner keeps it
    /// no more; a copy of it under another key (a device number, before)
    /// goes at once.
    #[test]
    fn a_root_that_cannot_be_stat_ed_keeps_its_folder_while_in_scope() {
        let (tmp, indexes, root) = indexes();
        let contents = contents(&indexes, tmp.path());
        let stick = tmp.path().join("STICK");
        let on_stick = stick.join("Documents");
        let drive_kept = KeptFor {
            path: stick.clone(),
            asked_by: Some("skwird".into()),
            volume: Some("uuid-stick".into()),
        };
        let folder = KeptFor {
            path: on_stick.clone(),
            asked_by: None,
            volume: None,
        };
        let drives = left_by(
            &indexes,
            &skwir_core::harvest::volume_key("uuid-stick"),
            Some(&drive_kept),
        );
        let copy = left_by(
            &indexes,
            "0123456789abcdef0123456789abcdef",
            Some(&drive_kept),
        );
        let folders = left_by(&indexes, "fedcba9876543210fedcba9876543210", Some(&folder));
        let settings_and = |asked| InScope::new(&[root.clone(), on_stick.clone()], asked);
        // Asked while mounted, unplugged since: kept, as a folder on it the
        // settings name; its copy under a device number goes.
        contents.roots(&settings_and(drive(&stick)));
        assert!(drives.is_dir() && folders.is_dir());
        assert!(!copy.exists());
        // Away: asked by none, its owner saying nothing or keeping it.
        contents.roots(&settings_and(Vec::new()));
        contents.roots(&settings_and(Vec::new()).forgot("skwird", vec!["uuid-other".into()]));
        assert!(drives.is_dir() && folders.is_dir());
        // The folder on it out of the settings: removed, stat-ed or not.
        contents.roots(&settings(&[&root]));
        assert!(drives.is_dir());
        assert!(!folders.exists());
        // Forgotten by Skwir's word: gone.
        contents.roots(&settings(&[&root]).forgot("skwird", vec!["uuid-stick".into()]));
        assert!(!drives.exists());
    }

    /// A drive's index is named by its identity: the same drive at another
    /// mount point (another device number) finds the one index it has; two
    /// drives taking turns at one mount point keep two.
    #[test]
    fn a_drive_keeps_one_index_by_its_identity_wherever_it_is_mounted() {
        let (tmp, indexes, _root) = indexes();
        let contents = contents(&indexes, tmp.path());
        let first = tmp.path().join("first");
        let second = tmp.path().join("second");
        std::fs::create_dir(&first).unwrap();
        std::fs::create_dir(&second).unwrap();
        let at = |path: &Path, id: &str| {
            InScope::new(
                &[],
                vec![("skwird".into(), vec![(path.to_path_buf(), id.to_owned())])],
            )
        };
        contents.roots(&at(&first, "uuid-1"));
        let one = indexed(&indexes, &first);
        contents.roots(&at(&second, "uuid-1"));
        assert_eq!(indexes.folder_of(&second), Some(one.clone()));
        assert_eq!(indexes.of(&second).unwrap().read().len(), 10);
        indexes.open.lock().clear();
        contents.roots(&at(&second, "uuid-2"));
        let two = indexed(&indexes, &second);
        assert_ne!(one, two);
        contents.roots(&at(&second, "uuid-2"));
        assert!(one.is_dir() && two.is_dir());
    }

    /// A folder that says its root is one still indexed, now another folder
    /// (a key that can be computed and differs), is removed; so is a former
    /// root's now below a root (Documents/Work, then Documents).
    #[test]
    fn a_folder_of_a_root_in_scope_under_another_key_is_removed() {
        let (tmp, indexes, root) = indexes();
        let contents = contents(&indexes, tmp.path());
        let before = left_by(
            &indexes,
            "00000000000000000000000000000000",
            Some(&KeptFor {
                path: root.clone(),
                asked_by: None,
                volume: None,
            }),
        );
        let below = root.join("sub");
        std::fs::create_dir(&below).unwrap();
        let below_key = skwir_core::harvest::root_key(&below).unwrap();
        let below_kept = left_by(
            &indexes,
            &below_key,
            Some(&KeptFor {
                path: below.clone(),
                asked_by: None,
                volume: None,
            }),
        );
        contents.roots(&settings(&[&root, &below]));
        assert!(!before.exists());
        assert!(below_kept.is_dir());
        // Below a root, no longer one itself: its index is never opened
        // again, let go of.
        contents.roots(&settings(&[&root]));
        assert!(!below_kept.exists());
    }

    /// A folder written by 0.9.0 says nothing of its root: one of a root in
    /// scope says it once a run opens it; one of a root out of scope goes
    /// where its index is of a layout before or empty (built again from
    /// every file anyway), and stays where it is of this layout.
    #[test]
    fn a_folder_that_says_no_root_says_one_once_opened_or_goes() {
        let (tmp, indexes, root) = indexes();
        let contents = contents(&indexes, tmp.path());
        // Written before any run told the roots: nothing said.
        let folder = indexed(&indexes, &root);
        assert_eq!(KeptFor::read(&folder), None);
        let empty = left_by(&indexes, "11111111111111111111111111111111", None);
        let before = left_by(&indexes, "22222222222222222222222222222222", None);
        std::fs::write(before.join("index"), b"a list of a layout before").unwrap();
        contents.roots(&settings(&[]));
        assert!(folder.is_dir());
        assert!(!empty.exists() && !before.exists());
        contents.roots(&settings(&[&root]));
        assert_eq!(KeptFor::read(&folder), None);
        assert!(contents.holds(&root));
        assert_eq!(
            KeptFor::read(&folder),
            Some(KeptFor {
                path: root.clone(),
                asked_by: None,
                volume: None,
            })
        );
    }

    /// A drive kept keeps its index while it is away and its owner names
    /// it no more, and when plugged in again before its owner answers
    /// (skwird ended meanwhile): only its owner's word lets go of it.
    #[test]
    fn a_drive_kept_keeps_its_index_until_its_owner_forgets_it() {
        let (tmp, indexes, _root) = indexes();
        let contents = contents(&indexes, tmp.path());
        let stick = tmp.path().join("STICK");
        let away = tmp.path().join("away");
        std::fs::create_dir(&stick).unwrap();
        contents.roots(&InScope::new(&[], drive(&stick)));
        let folder = indexed(&indexes, &stick);
        assert_eq!(
            KeptFor::read(&folder).map(|kept| (kept.asked_by, kept.volume)),
            Some((Some("skwird".to_owned()), Some("uuid-stick".to_owned())))
        );
        // Unplugged: its owner names it no more.
        std::fs::rename(&stick, &away).unwrap();
        contents.roots(&InScope::new(&[], Vec::new()));
        assert!(folder.is_dir());
        // Plugged in again, its owner silent: still kept.
        std::fs::rename(&away, &stick).unwrap();
        contents.roots(&InScope::new(&[], Vec::new()));
        assert!(folder.is_dir());
        // Its owner's word.
        contents.forget_asked("skwird", "uuid-stick", &[]);
        assert!(!folder.exists());
    }

    /// Opened outside a run (a plan's change on it) from a scope since
    /// changed, an index says nothing new of its root: a drive's stays a
    /// drive's, and is kept while it is away.
    #[test]
    fn an_index_opened_outside_a_run_says_nothing_new_of_its_root() {
        let (tmp, indexes, _root) = indexes();
        let contents = contents(&indexes, tmp.path());
        let stick = tmp.path().join("STICK");
        std::fs::create_dir(&stick).unwrap();
        contents.roots(&InScope::new(&[], drive(&stick)));
        let folder = indexed(&indexes, &stick);
        // The last run saw it away; plugged in again, a plan deletes a file
        // on it before the next run.
        contents.roots(&InScope::new(&[], Vec::new()));
        contents.forget(&stick, &[stick.join("d0/f000.txt")]);
        assert_eq!(
            KeptFor::read(&folder).and_then(|kept| kept.asked_by),
            Some("skwird".to_owned())
        );
        // Unplugged again: the next run keeps it.
        std::fs::rename(&stick, tmp.path().join("away")).unwrap();
        contents.roots(&InScope::new(&[], Vec::new()));
        assert!(folder.is_dir());
    }

    /// What a removal or a making left (`.gone-…`, `.new-…`) is never
    /// counted in the room, and goes at the next run.
    #[test]
    fn what_a_removal_left_goes_at_the_next_run() {
        let (tmp, indexes, root) = indexes();
        let contents = contents(&indexes, tmp.path());
        let corner = indexes.folder.lock().clone().unwrap();
        let left: Vec<PathBuf> = [".gone-0123-1-0", ".new-4567-1-0"]
            .iter()
            .map(|name| corner.join(name))
            .collect();
        for folder in &left {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join("1.seg"), [0u8; 1000]).unwrap();
        }
        assert_eq!(indexes.bytes(), 0);
        contents.roots(&settings(&[&root]));
        assert!(left.iter().all(|folder| !folder.exists()));
    }

    /// A folder removed for a root still indexed under another key keeps
    /// what plans told that root's index; one of a root out of scope lets
    /// it go.
    #[test]
    fn what_plans_told_a_root_still_indexed_stays() {
        let (tmp, indexes, root) = indexes();
        let contents = contents(&indexes, tmp.path());
        let gone = tmp.path().join("gone");
        let said = |path: &Path| KeptFor {
            path: path.to_path_buf(),
            asked_by: None,
            volume: None,
        };
        let before = left_by(
            &indexes,
            "00000000000000000000000000000000",
            Some(&said(&root)),
        );
        let out = left_by(
            &indexes,
            "ffffffffffffffffffffffffffffffff",
            Some(&said(&gone)),
        );
        // Kept by folder: the root's own, and the two that go.
        let own = indexes.folder_of(&root).unwrap();
        for folder in [&own, &before, &out] {
            indexes
                .kept
                .lock()
                .insert(folder.clone(), crate::index::Unwritten::default());
        }
        contents.roots(&settings(&[&root]));
        assert!(!before.exists() && !out.exists());
        assert!(indexes.kept.lock().contains_key(&own));
        assert!(!indexes.kept.lock().contains_key(&before));
        assert!(!indexes.kept.lock().contains_key(&out));
    }

    /// A drive its owner's word forgot goes at the next run, unplugged as
    /// it is; nothing forgotten of it, it stays.
    #[test]
    fn a_drive_its_owner_forgot_goes_at_the_next_run() {
        let (tmp, indexes, _root) = indexes();
        let contents = contents(&indexes, tmp.path());
        let stick = tmp.path().join("STICK");
        std::fs::create_dir(&stick).unwrap();
        contents.roots(&InScope::new(&[], drive(&stick)));
        let folder = indexed(&indexes, &stick);
        std::fs::rename(&stick, tmp.path().join("away")).unwrap();
        let forgot = |ids: &[&str]| {
            InScope::new(&[], Vec::new())
                .forgot("skwird", ids.iter().map(|id| (*id).to_owned()).collect())
        };
        // Nothing forgotten, or another drive: kept, away as it is.
        contents.roots(&forgot(&[]));
        contents.roots(&forgot(&["uuid-other"]));
        assert!(folder.is_dir());
        contents.roots(&forgot(&["uuid-stick"]));
        assert!(!folder.exists());
    }

    /// Another drive put at a drive's mount point: the index open of the
    /// first is let go of (never the second's), and no folder is said to be
    /// a drive's but the one its identity names.
    #[test]
    fn another_drive_at_the_same_point_never_takes_the_first_ones_index() {
        let (tmp, indexes, _root) = indexes();
        let contents = contents(&indexes, tmp.path());
        let point = tmp.path().join("STICK");
        std::fs::create_dir(&point).unwrap();
        let at = |id: &str| {
            InScope::new(
                &[],
                vec![("skwird".into(), vec![(point.clone(), id.to_owned())])],
            )
        };
        contents.roots(&at("uuid-1"));
        let one = indexed(&indexes, &point);
        assert!(indexes.of(&point).is_some());
        // The harvest says the drive at that path is another: let go of.
        contents.let_go(&point);
        assert!(indexes.opened(&point).is_none());
        contents.roots(&at("uuid-2"));
        let two = indexed(&indexes, &point);
        assert_ne!(one, two);
        assert_eq!(
            KeptFor::read(&one).and_then(|kept| kept.volume),
            Some("uuid-1".to_owned())
        );
        assert_eq!(
            KeptFor::read(&two).and_then(|kept| kept.volume),
            Some("uuid-2".to_owned())
        );
        // Open under the first's folder while the scope says the second's:
        // never taken for the run, nor said to be the second's.
        indexes.open.lock().clear();
        contents.roots(&at("uuid-1"));
        assert!(indexes.of(&point).is_some());
        contents.roots(&at("uuid-2"));
        assert!(indexes.of_in_run(&point).is_none());
        assert_eq!(
            KeptFor::read(&one).and_then(|kept| kept.volume),
            Some("uuid-1".to_owned())
        );
    }

    /// A root whose index is forgotten while a run reads it (Forget the
    /// Index, a drive its owner forgot) is not made again, nor marked,
    /// before the next run begins.
    #[test]
    fn a_root_forgotten_during_a_run_is_not_made_again_until_the_next() {
        let (tmp, indexes, root) = indexes();
        let contents = contents(&indexes, tmp.path());
        contents.roots(&settings(&[&root]));
        let folder = indexed(&indexes, &root);
        assert!(indexes.of_in_run(&root).is_some());
        contents.forget(&root, std::slice::from_ref(&root));
        assert!(!folder.exists());
        assert!(indexes.of_in_run(&root).is_none());
        indexes.mark(&root, true);
        assert!(!folder.exists());
        // The next run reads it again.
        contents.roots(&settings(&[&root]));
        assert!(indexes.of_in_run(&root).is_some());
        assert!(folder.is_dir());
    }

    /// Its version is its segments' layout.
    #[test]
    fn its_version_is_its_layout() {
        let (tmp, indexes, _root) = indexes();
        assert_eq!(
            contents(&indexes, tmp.path()).version(),
            crate::segment::LAYOUT
        );
    }
}
