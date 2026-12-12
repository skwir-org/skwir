//! A copy's staging folder, and what a copy that ended without cleaning
//! up left.
//!
//! A copy, and a move across drives, is made in a folder in its
//! destination (`.skwir-copy-…`, one a plan's copies there share,
//! `StepContext::staging_for`) and renamed into place once whole
//! (`builtin::copy_staged`), so a partial copy never looks finished. Any
//! step that makes something in a destination does the same through
//! `StepContext::stage` (a plugin's: an archive extracted).
//! Stopped or failed, a copy removes what it made there, and the plan the
//! folder when it ends; a process that ends mid-copy
//! (a crash, a kill, a logout) cannot. So the folder holds a `lock` its
//! copy keeps locked while it runs, and a later skwir removes the folders
//! whose lock nobody holds ([`sweep`]): a copy into a folder sweeps it
//! before it stages there, and a run sweeps at its start the folders an
//! earlier one was copying into when it ended ([`UnderWay`]). A folder
//! whose copy still runs, in this skwir or another, keeps its lock; one
//! without a lock (being made) is left. Only where
//! this machine alone writes (`fs::volume::only_here`): a lock taken by
//! another machine on a shared drive is not seen here.
//!
//! On a remote, where another machine's copies stage too, a folder is
//! swept only if this machine noted it: a staging folder made there is
//! noted itself ([`UnderWay::mark`]), the note kept when the folder cannot
//! be removed (its server stopped answering mid-copy), and what such
//! notes name is removed when this machine reaches that remote again
//! ([`UnderWay::sweep_noted`]: a copy into that folder, its mount found
//! answering), in its lane.
//!
//! A staging folder this process lets go of and cannot remove stays
//! noted, wherever it is: only a folder removed forgets its notes. Not
//! found is no proof it went: its drive unmounted or pulled out, it is
//! there still, out of reach. On this machine's volumes, the folder it is
//! in is noted then (a destination's note, as a run's start reads them),
//! and swept by the next run's start, or as its volume comes back
//! ([`UnderWay::sweep_left_under`], `App::volumes_changed`).
//!
//! A large file a copy failed partway through (its server stopped
//! answering, its drive was pulled out) is kept instead, for Retry to go
//! on from ([`Partial`]): its folder stays, locked, and noted where it
//! is, until the retry places it or the stopped plan is let go; a process
//! that ends meanwhile leaves it to the sweeps. As its volume is let go of
//! (an unmount, `Executor::let_go_under`), its lock is let go of too and
//! the folder kept ([`Staging::let_go`]): nothing of Skwir's holds the
//! volume, and should it stay (the unmount refused), Retry takes the lock
//! again ([`Staging::hold_again`]) and goes on from what was kept, its
//! last part read back. Meanwhile this process sweeps it not ([`KEPT`]);
//! another skwir may, as it would once this one ended: a sweep removes a
//! lock's name while it holds it, before anything else of the folder, so
//! a lock taken again is known still the folder's by its name.
//!
//! What was placed out of a staging folder is never removed through it.
//! A volume may list an entry moved out of a folder in that folder still,
//! under its old name or its new, where removing it removes what was
//! moved: a phone through GVfs does (issue #37). So each placement out
//! of a staging folder of this process is noted by the rename that makes
//! it ([`moving`], every placement's: `sys::rename_noreplace`), and the
//! folder's removal leaves what is listed under those names, the folders
//! holding it with it ([`remove_staged`]): under its new name, unless it
//! is shown to be another entry than the one placed (a staged one whose
//! name a placed file took, `0`). A folder left so, holding nothing else,
//! is forgotten, for no sweep to remove it. On a remote,
//! each placement is written in the folder's note before it is made, for
//! a sweep of what a run that ended left to leave it too.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use super::sys;

/// What every staging folder's name begins with.
pub(crate) const PREFIX: &str = ".skwir-copy-";
/// The file a staging folder's copy keeps locked.
const LOCK: &str = "lock";

/// The names of the staging folders kept for Retry whose lock this
/// process let go of with their volume ([`Staging::let_go`]): what a copy
/// cut short left, theirs still, which no sweep here takes
/// ([`sweep`]). By name alone, which a staging folder's random end makes
/// its own, whatever path its folder is reached by (a link): two alike in
/// two folders would leave the other's to a later sweep, nothing more.
static KEPT: parking_lot::Mutex<std::collections::BTreeSet<std::ffi::OsString>> =
    parking_lot::Mutex::new(std::collections::BTreeSet::new());

/// What was placed out of each staging folder this process made, by the
/// folder as its plan names it ([`Staging::path`]): registered as it is
/// made, noted by the rename that places ([`moving`]), forgotten as it is
/// removed or let go of.
static PLACED: parking_lot::Mutex<std::collections::BTreeMap<PathBuf, Placed>> =
    parking_lot::Mutex::new(std::collections::BTreeMap::new());

/// What was placed out of one staging folder ([`PLACED`]).
#[derive(Default)]
struct Placed {
    /// By where each was in the folder, where it went.
    out: HashMap<PathBuf, PathBuf>,
    /// The folder's note, on a remote ([`UnderWay::mark`]): each placement
    /// written there before it is made ([`write_placed`]).
    note: Option<File>,
}

/// The most a note is read of ([`UnderWay::noted`]): a folder's path and
/// what was placed out of it, tens of bytes a file placed. A note longer
/// is left, and its folder with it.
const NOTE_MOST: u64 = 1 << 26;

/// The staging folders this test's process made.
#[cfg(test)]
pub(super) static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
thread_local! {
    /// What a test has happen as a lock let go of is about to be taken
    /// again, opened and not locked yet ([`take_lock`]): a sweep, here or
    /// in another skwir.
    static AS_TAKEN: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

/// How long a lock taken again waits for this process's own, let go of
/// with its volume, to be closed ([`Released`]): as long as a plan waits
/// for what this process keeps open to be let go of (`executor`'s).
const CLOSED_WITHIN: std::time::Duration = super::executor::LET_GO_WITHIN;

/// A staging folder in a destination, removed when dropped, its lock held
/// until then: what a step makes there is made in it and put in place
/// whole ([`Staging::place`]). It holds its lock, named `lock`: make what
/// is made in a folder of its own inside it.
pub struct Staging {
    /// Released before the folder goes: Windows removes no folder holding
    /// a file still open.
    lock: Option<File>,
    /// Its lock let go of with its volume, the folder kept ([`Self::let_go`]),
    /// until it is taken again ([`Self::hold_again`]).
    let_go: bool,
    /// The lock let go of, being closed off the caller's thread: told
    /// closed as it is ([`Released`]).
    closing: Option<crossbeam_channel::Receiver<()>>,
    /// `None` once removed.
    dir: Option<PathBuf>,
    /// On a remote, the note naming it ([`UnderWay::mark`]): forgotten
    /// once it is removed, kept should it stay.
    note: Option<Mark>,
    /// On this machine's volumes, where the folder it is in is noted
    /// should it stay as it goes ([`Self::stays`]), for the sweeps.
    noted_in: Option<UnderWay>,
}

/// A staging folder's lock let go of with its volume ([`Staging::let_go`]),
/// closed as it is dropped, off the caller's thread; its folder's
/// [`Staging::hold_again`] waits for it to be, or it would meet this
/// process's own lock.
pub(super) struct Released {
    /// Closed first: a struct's fields are dropped in order.
    _lock: File,
    /// Dropped once the lock is closed, which tells its folder so.
    _closed: crossbeam_channel::Sender<()>,
}

/// Where the staging folders in `dest_dir` are noted, on a remote
/// ([`UnderWay::mark`]): the path, where its text names a remote; else
/// as the mount table names it, a link on the way followed (`~/phone`),
/// which a sweep of the remote compares ([`UnderWay::sweep_noted`]).
/// `None` off a remote. Reads this machine's folders on the way: on a
/// worker.
pub(super) fn noted_as(dest_dir: &Path) -> Option<PathBuf> {
    if crate::fs::reach::of(dest_dir).is_some() {
        return Some(dest_dir.to_path_buf());
    }
    let listed = crate::fs::reach::as_listed(dest_dir);
    crate::fs::reach::of(&listed).is_some().then_some(listed)
}

/// What came of taking a staging folder's lock ([`take_lock`]).
enum Taken {
    Locked(File),
    /// Another holds it, or swept the folder (its lock's name gone): left
    /// to it.
    Theirs,
    /// Not reached: the folder gone, its volume away, its lock unreadable.
    Unreached,
}

impl Staging {
    /// A new one in `dest_dir`, noted in `under_way`: itself where that is
    /// a remote's folder, `dest_dir` should it stay elsewhere.
    pub(super) fn new(dest_dir: &Path, under_way: Option<&UnderWay>) -> io::Result<Self> {
        #[cfg(test)]
        MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut builder = tempfile::Builder::new();
        builder.prefix(PREFIX);
        if let Some(private) = sys::owner_only() {
            builder.permissions(private);
        }
        let dir = builder.tempdir_in(dest_dir)?.keep();
        let noted_at = noted_as(dest_dir);
        let remote = noted_at.is_some();
        let mut note = noted_at
            .zip(under_way)
            .zip(dir.file_name())
            .and_then(|((at, under_way), name)| under_way.mark(&at.join(name)));
        // Where what is placed cannot be written in the note, no note: a
        // sweep that knew not what was placed could remove it.
        let written = note
            .as_ref()
            .and_then(|note| note.as_file().try_clone().ok());
        if written.is_none() {
            note = None;
        }
        PLACED.lock().insert(
            dir.clone(),
            Placed {
                out: HashMap::new(),
                note: written,
            },
        );
        Ok(Self {
            lock: hold(&dir),
            let_go: false,
            closing: None,
            dir: Some(dir),
            note,
            noted_in: under_way.filter(|_| !remote).cloned(),
        })
    }

    /// Let go of the lock, which holds its volume busy, the folder and what
    /// it holds kept: what a copy cut short kept for Retry, as its volume
    /// is let go of (`Executor::let_go_under`). Noted as this process's
    /// first ([`KEPT`]), so no sweep here takes it once its lock is free.
    /// The lock is handed back, to be closed off the caller's thread (on
    /// FAT, mounted `flush`, a close waits a tenth of a second); `None`
    /// where none is held.
    pub(super) fn let_go(&mut self) -> Option<Released> {
        self.lock.as_ref()?;
        if let Some(name) = self.dir.as_deref().and_then(Path::file_name) {
            KEPT.lock().insert(name.to_os_string());
        }
        self.let_go = true;
        let (closed, closing) = crossbeam_channel::bounded(0);
        self.closing = Some(closing);
        Some(Released {
            _lock: self.lock.take()?,
            _closed: closed,
        })
    }

    /// This process's own lock let go of ([`Self::let_go`]) closed, or
    /// [`CLOSED_WITHIN`] gone by: whether it is.
    fn closed(&mut self) -> bool {
        self.closing.take().is_none_or(|closing| {
            closing.recv_timeout(CLOSED_WITHIN) != Err(crossbeam_channel::RecvTimeoutError::Timeout)
        })
    }

    /// Take again the lock let go of with its volume ([`Self::let_go`]),
    /// before a Retry goes on in the folder: false when the folder or its
    /// lock is not reached (gone, its volume not there now), or another
    /// holds it or swept it, the folder then forgotten. True for one never
    /// let go of. This process's own lock is closed first (on its thread),
    /// and the folder kept from this process's sweeps ([`KEPT`]) until it
    /// is locked again: never in between, or a sweep here would take it.
    /// I/O: the Retry's worker.
    pub(super) fn hold_again(&mut self) -> bool {
        if !self.let_go {
            return true;
        }
        if !self.closed() {
            // Its drive holds the close: not taken again (it starts that
            // file again), removed or noted as it is let go of.
            self.kept_no_more();
            return false;
        }
        let taken = self.dir.as_deref().map_or(Taken::Unreached, take_lock);
        self.kept_no_more();
        match taken {
            Taken::Locked(lock) => {
                self.lock = Some(lock);
                true
            }
            Taken::Theirs => {
                // Not this process's any more: left to whoever holds it.
                if let Some(dir) = self.dir.take() {
                    forget(&dir);
                }
                false
            }
            Taken::Unreached => false,
        }
    }

    /// Where the folder is now as the system knows it from the lock it
    /// holds (a link on the way resolved, `fs::dir::held_at`), asking
    /// nothing of its volume; `None` where it holds none.
    pub(super) fn held_at(&self) -> Option<PathBuf> {
        crate::fs::dir::held_at(self.lock.as_ref()?)?
            .parent()
            .map(Path::to_path_buf)
    }

    /// No longer kept unlocked by this process ([`KEPT`]).
    fn kept_no_more(&mut self) {
        if std::mem::take(&mut self.let_go)
            && let Some(name) = self.dir.as_deref().and_then(Path::file_name)
        {
            KEPT.lock().remove(name);
        }
    }

    pub fn path(&self) -> &Path {
        self.dir
            .as_deref()
            .expect("a staging folder is there until removed")
    }

    /// Remove it, what it holds included but what was placed out of it
    /// ([`remove_staged`]); noted where it stays ([`Self::stays`]). Not
    /// found, it is `Ok`, and noted all the same. Left holding only what
    /// was placed out of it, listed there still, it is `Ok`, and forgotten:
    /// a sweep would remove what was placed.
    fn remove_now(&mut self) -> io::Result<()> {
        drop(self.lock.take());
        let Some(dir) = self.dir.take() else {
            return Ok(());
        };
        // Its lock let go of closed first: Windows removes no folder
        // holding a file still open.
        self.closed();
        // Kept from this process's sweeps no more.
        if std::mem::take(&mut self.let_go)
            && let Some(name) = dir.file_name()
        {
            KEPT.lock().remove(name);
        }
        let placed = forget(&dir);
        match remove_staged(&dir, &placed) {
            Ok(Removed::Whole) => {
                drop(self.note.take());
                Ok(())
            }
            Ok(Removed::Placed) => {
                tracing::warn!(
                    "a staging folder stays: its volume lists in it still what was placed out of it"
                );
                drop(self.note.take());
                self.noted_in = None;
                Ok(())
            }
            Err(e) => {
                self.stays(&dir);
                if e.kind() == io::ErrorKind::NotFound {
                    tracing::info!("a staging folder out of reach is noted, to be swept");
                    Ok(())
                } else {
                    Err(e)
                }
            }
        }
    }

    /// The folder `dir` stays, or may, as it is let go of: not removed
    /// (its server stopped answering), or not found (its drive unmounted
    /// or pulled out, it is there still, out of reach). Noted, for a sweep
    /// to remove once it is reached again: on a remote its own note kept
    /// ([`UnderWay::sweep_noted`]), elsewhere the folder it is in noted, as
    /// a copy under way notes it ([`UnderWay::sweep_left`],
    /// [`UnderWay::sweep_left_under`]).
    fn stays(&mut self, dir: &Path) {
        if let Some(note) = self.note.take() {
            let _ = note.keep();
        }
        if let (Some(under_way), Some(in_dir)) = (self.noted_in.take(), dir.parent())
            && let Some(note) = under_way.mark(in_dir)
        {
            let _ = note.keep();
        }
    }

    /// Put `made`, made in this folder, at `target`, never over what is
    /// there.
    ///
    /// # Errors
    /// When `target` is taken, or the rename fails.
    pub fn place(&self, made: &Path, target: &Path) -> io::Result<()> {
        debug_assert!(made.starts_with(self.path()), "made in the staging folder");
        sys::rename_noreplace(made, target)
    }

    /// Put `made`, anywhere in what this folder holds, at `target`, never
    /// over what is there: an item of a folder made here (an archive's
    /// member, merged into a folder there). Taking a name out of a folder
    /// needs that folder open to its owner, and moving a folder to another
    /// needs the folder itself open (Unix: its `..` is written): what an
    /// archive made read-only is opened for the move (`opened`), the folder
    /// it leaves staying so (this folder goes whole), the one it moves
    /// getting its own permissions back once placed. Placed, it is `Ok`
    /// whatever becomes of those permissions (a warning says they could not
    /// be given back), so that what placed it notes it placed.
    ///
    /// # Errors
    /// When `target` is taken, or the move fails.
    pub fn place_within(&self, made: &Path, target: &Path) -> io::Result<()> {
        debug_assert!(made.starts_with(self.path()), "made in the staging folder");
        if let Some(parent) = made.parent().filter(|parent| *parent != self.path()) {
            opened(parent)?;
        }
        moved_opened(made, target)
    }

    /// Take `placed`, put out of this folder by [`Self::place_within`]
    /// (a merge placing the next item failed), back to `made` where it was
    /// made: opened for the move as it was placed, left so (this folder
    /// goes whole). On failure, given its permissions back where it stays.
    ///
    /// # Errors
    /// When `made` is taken, or the move fails.
    pub fn take_back(&self, placed: &Path, made: &Path) -> io::Result<()> {
        debug_assert!(
            made.starts_with(self.path()),
            "taken back into the staging folder"
        );
        let own = opened(placed)?;
        let back = sys::rename_noreplace(placed, made);
        if back.is_err()
            && let Some(own) = own
            && let Err(e) = std::fs::set_permissions(placed, own)
        {
            tracing::warn!("{} stays opened: {e}", placed.display());
        }
        back
    }

    /// Prepare this empty directory itself and publish it beside its
    /// staging name. A read-only directory cannot move between parents on
    /// Unix (updating `..` needs write access), but can be renamed within
    /// its parent with its final permissions already in place.
    #[cfg(unix)]
    pub(super) fn place_empty_directory(
        mut self,
        target: &Path,
        prepare: impl FnOnce(&Path) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        debug_assert_eq!(self.path().parent(), target.parent());
        // Unlink while still holding the lock, including through publication:
        // a sweep may already have opened it before its name disappears.
        match std::fs::remove_file(self.path().join(LOCK)) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        prepare(self.path())?;
        sys::rename_noreplace(self.path(), target)?;
        if let Some(dir) = self.dir.take() {
            forget(&dir);
        }
        drop(self.note.take());
        Ok(())
    }

    /// Remove the folder now, whatever its copy left in it.
    ///
    /// # Errors
    /// When something in it cannot be removed.
    pub fn remove(mut self) -> io::Result<()> {
        self.remove_now()
    }
}

/// What a copy cut short left in its staging folder, kept for Retry
/// (`Executor::retry`) to go on from: the folder, its lock held and its
/// notes kept, so no sweep takes it; removed with what it holds when let
/// go, as any staging folder. Its volume let go of, its lock is let go of
/// and the folder kept ([`Staging::let_go`]).
pub struct Partial {
    pub(super) staging: Staging,
    /// The destination's note as under way, on this machine's volumes.
    pub(super) mark: Option<Mark>,
    pub(super) dest_dir: PathBuf,
    /// Where its staging folder is as the system resolved it once kept
    /// ([`Staging::held_at`]): a destination reached through a link is on
    /// the volume the link leads to, which is what is let go of.
    pub(super) held_at: Option<PathBuf>,
    pub(super) kept: Kept,
}

impl Partial {
    /// Whether it is on the volume whose mount point is `tree`: by the
    /// path its plan named, or by where its folder is (a link on the way
    /// followed), as a listing's `holds` is told.
    pub(super) fn is_under(&self, tree: &Path) -> bool {
        self.dest_dir.starts_with(tree)
            || self
                .held_at
                .as_deref()
                .is_some_and(|held| held.starts_with(tree))
    }

    /// Whether it is on a remote, by either path (`fs::reach`, the table in
    /// memory).
    pub(super) fn on_remote(&self) -> bool {
        crate::fs::reach::of(&self.dest_dir).is_some()
            || self
                .held_at
                .as_deref()
                .is_some_and(|held| crate::fs::reach::of(held).is_some())
    }
}

/// What of a copy cut short is kept in its staging folder.
#[derive(Debug)]
pub(super) enum Kept {
    /// A step's copy, a large file or a folder's tree, of `src`.
    Copy {
        at: PathBuf,
        src: PathBuf,
        /// The file it was writing, the start of its source.
        cut: Option<Cut>,
    },
    /// A batch's (`transfer::batch`) of entries of the folder `from`.
    Batch(KeptBatch),
}

/// What a batch cut short made (`transfer::batch`): the folder it copied
/// into, where it did, the folder a tool keeps a file it was writing in
/// (rsync's `--partial-dir`), maybe never made, and the sources of the
/// files it laid out there as they were then (`transfer::Layout`): a file
/// it was writing is gone on from while its source is still so.
#[derive(Debug, Clone)]
pub(super) struct KeptBatch {
    pub(super) from: PathBuf,
    pub(super) into: Option<PathBuf>,
    pub(super) partial: PathBuf,
    pub(super) sources: std::collections::HashMap<PathBuf, Was>,
}

/// A source as a copy found it: its length, and when it was modified.
pub(super) type Was = (u64, Option<std::time::SystemTime>);

/// A file a copy writes byte by byte from its start: where, and its
/// source as it was then, its length and when it was modified.
#[derive(Debug)]
pub(super) struct Cut {
    pub(super) at: PathBuf,
    pub(super) len: u64,
    pub(super) modified: Option<std::time::SystemTime>,
}

impl std::fmt::Debug for Partial {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Partial")
            .field("dest_dir", &self.dest_dir)
            .field("kept", &self.kept)
            .finish_non_exhaustive()
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        if let Err(e) = self.remove_now() {
            tracing::warn!("a staging folder stays: {e}");
        }
    }
}

/// The lock of a staging folder `dir`: locked first, named `lock` only
/// then, so a sweep never finds the lock of a running copy free. `None`
/// where the filesystem takes no lock: the folder has none, and no sweep
/// removes it.
fn hold(dir: &Path) -> Option<File> {
    let file = tempfile::Builder::new()
        .prefix(".lock-")
        .tempfile_in(dir)
        .ok()?;
    file.as_file().try_lock().ok()?;
    file.persist(dir.join(LOCK)).ok()
}

/// The lock of the staging folder `dir`, taken again: locked by this
/// process, still the one the folder names (a sweep removes the name of
/// the lock it took before it lets go of it, [`sweep`]: one locked after
/// is the lock of a folder being removed).
fn take_lock(dir: &Path) -> Taken {
    let path = dir.join(LOCK);
    let Ok(lock) = crate::fs::file::open_regular(&path) else {
        return Taken::Unreached;
    };
    #[cfg(test)]
    if let Some(meanwhile) = AS_TAKEN.with_borrow_mut(Option::take) {
        meanwhile();
    }
    if lock.try_lock().is_err() || !still_named(&lock, &path) {
        return Taken::Theirs;
    }
    Taken::Locked(lock)
}

/// Whether `file`, opened from `path`, is what `path` names still.
fn still_named(file: &File, path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (file.metadata(), std::fs::symlink_metadata(path)) {
            (Ok(held), Ok(named)) => held.dev() == named.dev() && held.ino() == named.ino(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        // No sweep runs there (`fs::volume::only_here`): what was opened
        // is what is named.
        let _ = (file, path);
        true
    }
}

/// Remove a staging tree. Its folders may already have a copy's read-only
/// permissions: they are opened to their owner first, which is safe only
/// in a tree of our own making; one open already is left as it is, on a
/// volume that keeps no modes (a phone's MTP through GVfs refuses any).
pub(super) fn remove_tree(path: &Path) -> io::Result<()> {
    remove_but(path, &HashMap::new()).map(|_| ())
}

/// What removing a staging folder came to ([`remove_staged`]).
#[derive(Debug, PartialEq, Eq)]
enum Removed {
    Whole,
    /// It stays, holding nothing but what was placed out of it, listed
    /// there still.
    Placed,
}

/// Remove the staging folder `dir` as [`remove_tree`] does, but what was
/// placed out of it (`placed`: by where each was in it, where it went,
/// [`PLACED`]): an entry listed where one was, under its old name or its
/// new, is left, and the folders holding it with it. A volume that lists
/// an entry moved out of a folder there still removes the entry moved
/// when that is removed (a phone through GVfs, issue #37). Under its new
/// name, it is left unless it is shown to be another ([`may_be`]): a name
/// a placed file took may be one of the folder's own (`0`, `batch-2`),
/// whose entry would stay, and the folder with it, forgotten. Linear in
/// what it holds.
fn remove_staged(dir: &Path, placed: &HashMap<PathBuf, PathBuf>) -> io::Result<Removed> {
    let mut left = HashMap::with_capacity(placed.len() * 2);
    for within in placed.keys() {
        left.insert(dir.join(within), None);
    }
    for (within, to) in placed {
        let was = dir.join(within);
        if let (Some(folder), Some(name)) = (was.parent(), to.file_name()) {
            left.entry(folder.join(name)).or_insert(Some(to.as_path()));
        }
    }
    Ok(if remove_but(dir, &left)? {
        Removed::Placed
    } else {
        Removed::Whole
    })
}

/// Whether `listed`, an entry of a staging folder named as what was placed
/// at `placed` is, may be that entry listed where it was: unless its kind,
/// size or time is not that of what is at `placed`. Where `placed` cannot
/// be looked at, or is no path (a note's record cut short), it may be.
fn may_be(listed: &Path, placed: &Path) -> bool {
    let seconds = |meta: &std::fs::Metadata| {
        meta.modified()
            .ok()
            .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|at| at.as_secs())
    };
    let (Ok(listed), true, Ok(placed)) = (
        std::fs::symlink_metadata(listed),
        placed.is_absolute(),
        std::fs::symlink_metadata(placed),
    ) else {
        return true;
    };
    listed.file_type() == placed.file_type()
        && (listed.is_dir()
            || (listed.len() == placed.len() && seconds(&listed) == seconds(&placed)))
}

/// Remove the tree at `path` but the entries `left` names (each where it
/// may be what was placed at the path given, if one is: [`may_be`]): true
/// when it stays for them, its folder not removed once all else was.
fn remove_but(path: &Path, left: &HashMap<PathBuf, Option<&Path>>) -> io::Result<bool> {
    let metadata = std::fs::symlink_metadata(path)?;
    if !metadata.is_dir() {
        std::fs::remove_file(path)?;
        return Ok(false);
    }
    let mode = metadata.permissions();
    if !sys::open_to_owner(&mode) {
        sys::mode_kept(std::fs::set_permissions(path, sys::opened_to_owner(&mode)))?;
    }
    let mut stays = false;
    for entry in std::fs::read_dir(path)? {
        let entry = entry?.path();
        if let Some(placed) = left.get(&entry)
            && placed.is_none_or(|placed| may_be(&entry, placed))
        {
            stays = true;
            continue;
        }
        stays |= remove_but(&entry, left)?;
    }
    match std::fs::remove_dir(path) {
        Ok(()) => Ok(false),
        // Not empty, for what was left: so it stays.
        Err(_) if stays => Ok(true),
        Err(e) => Err(e),
    }
}

/// What was placed out of the staging folder `dir`, the folder forgotten
/// ([`PLACED`]).
fn forget(dir: &Path) -> HashMap<PathBuf, PathBuf> {
    PLACED
        .lock()
        .remove(dir)
        .map(|placed| placed.out)
        .unwrap_or_default()
}

/// Rename `from` to `to` by `rename`, noting what leaves a staging folder
/// of this process for elsewhere (placed) and what comes back into one
/// (taken back), for the folder's removal to leave what was placed
/// ([`remove_staged`]). On a remote, a placement is written in the
/// folder's note before it is made: a run that ends just after leaves it
/// noted. Every placement's rename is this one (`sys::rename_noreplace`).
/// The rename is made with no lock held: it may wait on a server.
pub(super) fn moving(
    from: &Path,
    to: &Path,
    rename: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    if !names_staging(from) && !names_staging(to) {
        return rename();
    }
    let out = {
        let mut placed = PLACED.lock();
        let out = inside(&placed, from).filter(|(folder, _)| !to.starts_with(folder));
        if let Some((folder, within)) = &out
            && let Some(entry) = placed.get_mut(folder)
        {
            write_placed(entry, b'+', within, to);
        }
        out
    };
    let renamed = rename();
    let mut placed = PLACED.lock();
    if let Some((folder, within)) = out
        && let Some(entry) = placed.get_mut(&folder)
    {
        if renamed.is_ok() {
            entry.out.insert(within, to.to_path_buf());
        } else {
            write_placed(entry, b'-', &within, Path::new(""));
        }
    }
    if renamed.is_ok()
        && let Some((folder, within)) = inside(&placed, to)
        && let Some(entry) = placed.get_mut(&folder)
        && entry.out.remove(&within).is_some()
    {
        write_placed(entry, b'-', &within, Path::new(""));
    }
    renamed
}

/// Whether a part of `path` is named as a staging folder is: what no
/// other rename's paths are, told without a lock.
fn names_staging(path: &Path) -> bool {
    path.components().any(|part| {
        matches!(part, Component::Normal(name) if name.as_encoded_bytes().starts_with(PREFIX.as_bytes()))
    })
}

/// The staging folder of this process `path` is in (never itself), and
/// where in it.
fn inside(
    placed: &std::collections::BTreeMap<PathBuf, Placed>,
    path: &Path,
) -> Option<(PathBuf, PathBuf)> {
    let folder = path.ancestors().skip(1).find(|a| placed.contains_key(*a))?;
    let within = path.strip_prefix(folder).ok()?.to_path_buf();
    Some((folder.to_path_buf(), within))
}

/// Write in a staging folder's note that what was at `within` in it is
/// placed at `to` (`+`), or is not (`-`: back, or never moved): a record
/// of its own after the folder's path ([`UnderWay::mark`]), its tag,
/// `within`, `0`, `to`, `0`, so that one cut short is known so
/// ([`placed_in`]). Where it cannot be written, the note says nothing
/// more, its folder named no more (emptied: a sweep forgets it): a sweep
/// that knew not what was placed could remove it.
fn write_placed(placed: &mut Placed, tag: u8, within: &Path, to: &Path) {
    let Some(note) = placed.note.as_mut() else {
        return;
    };
    let mut record = vec![tag];
    record.extend_from_slice(within.as_os_str().as_encoded_bytes());
    record.push(0);
    record.extend_from_slice(to.as_os_str().as_encoded_bytes());
    record.push(0);
    if let Err(e) = note.write_all(&record) {
        tracing::warn!("a staging folder's note is emptied, its folder left: {e}");
        let _ = note.set_len(0);
        placed.note = None;
    }
}

/// What a note says was placed out of its folder ([`write_placed`]), its
/// records after its folder's path: by where each was, where it went. A
/// record cut short (its run ended as it wrote), its `0`s not both
/// written, is left out: it was written before its placement began.
fn placed_in(records: &[u8]) -> HashMap<PathBuf, PathBuf> {
    let mut out = HashMap::new();
    let mut parts = records
        .split_inclusive(|b| *b == 0)
        .map_while(|part| part.strip_suffix(&[0]));
    while let (Some(at), Some(to)) = (parts.next(), parts.next()) {
        let Some((&tag, within)) = at.split_first() else {
            continue;
        };
        let within = PathBuf::from(crate::os_path::from_bytes(within.to_vec()));
        match tag {
            b'+' => {
                out.insert(
                    within,
                    PathBuf::from(crate::os_path::from_bytes(to.to_vec())),
                );
            }
            b'-' => {
                out.remove(&within);
            }
            _ => {}
        }
    }
    out
}

/// `path` opened to its owner where it is a folder that is not (an
/// archive's read-only one), so that it can move between folders and what
/// it holds can be taken out: what it was, to give back.
fn opened(path: &Path) -> io::Result<Option<std::fs::Permissions>> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_dir() || sys::open_to_owner(&meta.permissions()) {
        return Ok(None);
    }
    std::fs::set_permissions(path, sys::opened_to_owner(&meta.permissions()))?;
    Ok(Some(meta.permissions()))
}

/// `from` moved to `to`, never over what is there, opened for the move
/// ([`opened`]) and given its permissions back where it ends up: placed,
/// `Ok` all the same where they cannot be (said in a warning).
fn moved_opened(from: &Path, to: &Path) -> io::Result<()> {
    let own = opened(from)?;
    let moved = sys::rename_noreplace(from, to);
    if let Some(own) = own {
        let now = if moved.is_ok() { to } else { from };
        if let Err(e) = std::fs::set_permissions(now, own) {
            tracing::warn!("{} stays opened: {e}", now.display());
        }
    }
    moved
}

/// Remove the staging folders in `dir` that copies which ended mid-way
/// left: those whose lock nobody holds. Only where this machine alone
/// writes. Reads `dir` and mountinfo: on a worker.
pub fn sweep(dir: &Path) {
    if !crate::fs::volume::only_here(dir) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let ours = entry
            .file_name()
            .as_encoded_bytes()
            .starts_with(PREFIX.as_bytes());
        if !ours || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        // Kept for Retry by this process, its lock let go of with its
        // volume (`Staging::let_go`).
        if KEPT.lock().contains(&entry.file_name()) {
            continue;
        }
        let folder = entry.path();
        let lock_at = folder.join(LOCK);
        let Ok(lock) = crate::fs::file::open_regular(&lock_at) else {
            continue;
        };
        if lock.try_lock().is_err() {
            continue;
        }
        // Its copy is gone. Its lock's name goes first, while it is held:
        // whoever opened it meanwhile (a Retry taking again what it let go
        // of, `Staging::hold_again`) and locks it once let go of finds it
        // named no more. Then released, as `Staging::remove` does.
        if std::fs::remove_file(&lock_at).is_err() {
            continue;
        }
        drop(lock);
        // The folder is a destination's, and its name a private path.
        match remove_tree(&folder) {
            Ok(()) => tracing::info!("removed what a copy cut short had left"),
            Err(e) => tracing::warn!("what a copy cut short left stays: {e}"),
        }
    }
}

/// The folders copies are under way in, noted in skwir's cache for the
/// next run to [`sweep`] should this one end mid-copy: a file per folder
/// and plan, holding the folder's path, locked while the plan runs and
/// removed when it ends. The cache may go at any time: what it held is
/// then swept only by the next copy into those folders.
#[derive(Clone, Debug)]
pub struct UnderWay {
    dir: PathBuf,
}

/// A folder noted as under way, until dropped.
pub(super) type Mark = tempfile::NamedTempFile;

impl UnderWay {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Note that a plan stages copies in `dest_dir`. `None` when the cache
    /// cannot keep it.
    pub(super) fn mark(&self, dest_dir: &Path) -> Option<Mark> {
        std::fs::create_dir_all(&self.dir).ok()?;
        let mut mark = tempfile::Builder::new()
            .prefix("copy-")
            .tempfile_in(&self.dir)
            .ok()?;
        // Locked before it says anything: a sweep never reads half of it.
        // The path ends with a `0`, before what is placed out of it
        // ([`write_placed`]).
        mark.as_file().try_lock().ok()?;
        let mut path = dest_dir.as_os_str().as_encoded_bytes().to_vec();
        path.push(0);
        mark.write_all(&path).ok()?;
        Some(mark)
    }

    /// Sweep the folders an earlier run was copying into when it ended,
    /// and those staging folders were in that stayed out of reach as they
    /// were let go of (`Staging::stays`), and forget them; one on a drive
    /// not there now is kept for later. A note still locked is a running
    /// plan's. On a worker.
    pub fn sweep_left(&self) {
        self.sweep_here(|_| true);
    }

    /// [`Self::sweep_left`] of the folders under the mount points `points`,
    /// mounted just now (a drive come back, `App::volumes_changed`). Reads
    /// them: on a worker.
    pub fn sweep_left_under(&self, points: &[PathBuf]) {
        self.sweep_here(|folder| points.iter().any(|point| folder.starts_with(point)));
    }

    /// Sweep the folders on this machine's volumes the notes name that
    /// `wanted` takes, those there now, and forget them.
    fn sweep_here(&self, wanted: impl Fn(&Path) -> bool) {
        for (note, folder, _) in self.noted() {
            // One on a remote, by its path or through a link, is not looked
            // at here, where its server may not answer (ADR-077): swept
            // once reached ([`Self::sweep_noted`]).
            if !wanted(&folder) || crate::fs::reach::holding(&folder).is_some() {
                continue;
            }
            if folder.is_absolute() && folder.is_dir() {
                sweep(&folder);
                let _ = std::fs::remove_file(&note);
            } else if !folder.is_absolute() {
                // Not a note this module wrote.
                let _ = std::fs::remove_file(&note);
            }
        }
    }

    /// Remove the staging folders this machine noted on a remote, under
    /// `within`, that their copies left (their runs ended: their notes
    /// and locks are free), and forget them; one that cannot be reached
    /// is kept for later. Only what a note names: another machine's
    /// copies stage there too, their locks not seen here. Reads that
    /// remote: in its lane.
    pub fn sweep_noted(&self, within: &Path) {
        for (note, folder, records) in self.noted() {
            if !folder.starts_with(within)
                || crate::fs::reach::of(&folder).is_none()
                || !folder
                    .file_name()
                    .is_some_and(|n| n.as_encoded_bytes().starts_with(PREFIX.as_bytes()))
            {
                continue;
            }
            match std::fs::symlink_metadata(&folder) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(_) => continue,
                Ok(_) => {
                    // Its copy runs still, in another skwir of this machine.
                    let held = crate::fs::file::open_regular(&folder.join(LOCK))
                        .is_ok_and(|lock| lock.try_lock().is_err());
                    if held {
                        continue;
                    }
                    match remove_staged(&folder, &placed_in(&records)) {
                        Ok(Removed::Whole) => {
                            tracing::info!("removed what a copy cut short had left on a remote");
                        }
                        Ok(Removed::Placed) => tracing::warn!(
                            "a staging folder on a remote stays: its volume lists in it still what was placed out of it"
                        ),
                        Err(e) => {
                            tracing::warn!("what a copy cut short left on a remote stays: {e}");
                            continue;
                        }
                    }
                }
            }
            let _ = std::fs::remove_file(&note);
        }
    }

    /// Whether a note names a folder under `within` (read here only).
    pub fn notes_under(&self, within: &Path) -> bool {
        self.noted()
            .iter()
            .any(|(_, folder, _)| folder.starts_with(within))
    }

    /// Each note no running plan holds, with the folder it names and what
    /// it says was placed out of that folder ([`placed_in`]). One longer
    /// than [`NOTE_MOST`] is left.
    fn noted(&self) -> Vec<(PathBuf, PathBuf, Vec<u8>)> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(mut note) = crate::fs::file::open_regular(&path) else {
                continue;
            };
            if note.try_lock().is_err() {
                continue;
            }
            let mut bytes = Vec::new();
            if (&mut note)
                .take(NOTE_MOST + 1)
                .read_to_end(&mut bytes)
                .is_err()
                || bytes.len() as u64 > NOTE_MOST
            {
                continue;
            }
            let records = match bytes.iter().position(|b| *b == 0) {
                Some(end) => {
                    let records = bytes.split_off(end + 1);
                    bytes.pop();
                    records
                }
                None => Vec::new(),
            };
            out.push((
                path,
                PathBuf::from(crate::os_path::from_bytes(bytes)),
                records,
            ));
        }
        out
    }
}

// The sweep's tests need Linux's devices and locks.
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// A folder on the disk the tests run on (never tmpfs: it has no
    /// device, so nothing there is swept).
    fn scratch() -> tempfile::TempDir {
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        tempfile::tempdir_in(base).unwrap()
    }

    /// What a copy leaves when its process ends mid-way: a staging folder
    /// whose lock nobody holds, part of the copy in it, read-only.
    fn cut_short(dest: &Path) -> PathBuf {
        let mut staging = Staging::new(dest, None).unwrap();
        drop(staging.lock.take());
        let left = staging.dir.take().unwrap();
        let entry = left.join("entry");
        std::fs::create_dir(&entry).unwrap();
        std::fs::write(entry.join("photo 1.jpg"), b"part").unwrap();
        let mut read_only = std::fs::metadata(&entry).unwrap().permissions();
        read_only.set_readonly(true);
        std::fs::set_permissions(&entry, read_only).unwrap();
        left
    }

    #[test]
    fn a_sweep_removes_what_a_copy_cut_short_left_and_nothing_else() {
        let tmp = scratch();
        let dest = tmp.path();
        assert!(crate::fs::volume::only_here(dest), "a disk of this machine");
        let left = cut_short(dest);
        let running = Staging::new(dest, None).unwrap();
        // Being made: nothing tells it is over.
        let unlocked = dest.join(".skwir-copy-being-made");
        std::fs::create_dir(&unlocked).unwrap();
        // The user's own, named alike.
        let theirs = dest.join(".skwir-copy-notes.txt");
        std::fs::write(&theirs, b"mine").unwrap();

        sweep(dest);
        assert!(!left.exists(), "its copy is gone");
        assert!(running.path().join(LOCK).is_file(), "its copy runs");
        assert!(unlocked.is_dir() && theirs.is_file());

        let path = running.path().to_path_buf();
        running.remove().unwrap();
        assert!(!path.exists());
    }

    /// A read-only folder an archive made, placed out of the staging
    /// folder with its own permissions, is taken back into it all the same
    /// (a merge that failed after it), and goes with it.
    #[test]
    fn a_read_only_folder_placed_is_taken_back() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = scratch();
        let staging = Staging::new(tmp.path(), None).unwrap();
        let made = staging.path().join("archive/sealed");
        std::fs::create_dir_all(&made).unwrap();
        std::fs::write(made.join("inside.txt"), b"inside").unwrap();
        std::fs::set_permissions(&made, std::fs::Permissions::from_mode(0o555)).unwrap();
        std::fs::set_permissions(
            made.parent().unwrap(),
            std::fs::Permissions::from_mode(0o555),
        )
        .unwrap();

        let placed = tmp.path().join("it's sealed");
        staging.place_within(&made, &placed).unwrap();
        let bits = std::fs::metadata(&placed).unwrap().permissions().mode() & 0o777;
        assert_eq!(bits, 0o555, "its own permissions back");
        staging.take_back(&placed, &made).unwrap();
        assert!(!placed.exists());
        assert!(made.join("inside.txt").is_file());
        staging.remove().unwrap();
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_directory_restore_keeps_its_lock_through_read_only_publication() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = scratch();
        let staging = Staging::new(tmp.path(), None).unwrap();
        // A sweep may have opened the marker just before it is unlinked.
        let opened = crate::fs::file::open_regular(&staging.path().join(LOCK)).unwrap();
        let target = tmp.path().join("restored");
        staging
            .place_empty_directory(&target, |path| {
                assert!(opened.try_lock().is_err(), "the old marker stays locked");
                assert!(!path.join(LOCK).exists());
                sweep(tmp.path());
                assert!(path.is_dir(), "a running publication is not swept");
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o500))?;
                Ok(())
            })
            .unwrap();
        assert_eq!(std::fs::read_dir(&target).unwrap().count(), 0);
        assert_eq!(
            std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o500
        );
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
    }

    /// On a remote, a staging folder is noted itself: one its plan could
    /// not remove (its server stopped answering; here, a folder above it
    /// refusing) keeps its note, which a run's start leaves alone and
    /// which is swept once the remote is reached. Another machine's,
    /// which no note here names, is never touched.
    #[test]
    fn what_a_copy_left_on_a_remote_is_swept_once_it_is_reached() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = scratch();
        let dest = tmp.path().join("server");
        std::fs::create_dir(&dest).unwrap();
        crate::fs::reach::pretend_remote(&dest);
        let cache = tmp.path().join("cache");
        let under_way = UnderWay::new(cache.clone());
        let theirs = {
            let mut staging = Staging::new(&dest, None).unwrap();
            drop(staging.lock.take());
            staging.dir.take().unwrap()
        };

        let staging = Staging::new(&dest, Some(&under_way)).unwrap();
        let ours = staging.path().to_path_buf();
        std::fs::write(ours.join("part"), b"half").unwrap();
        std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o555)).unwrap();
        drop(staging);
        std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(ours.exists(), "it could not be removed");
        under_way.sweep_left();
        assert!(
            ours.exists() && under_way.notes_under(&dest),
            "left for later"
        );

        under_way.sweep_noted(&dest);
        assert!(!ours.exists(), "swept once reached");
        assert!(theirs.exists(), "another machine's left");
        assert!(!under_way.notes_under(&dest), "and forgotten");

        // One its plan removes is forgotten at once.
        let staging = Staging::new(&dest, Some(&under_way)).unwrap();
        staging.remove().unwrap();
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 0);
    }

    /// What a copy placed out of its staging folder and its volume lists
    /// there still (a phone through GVfs lists a file moved under its new
    /// name where it was, and removing that removes the file: issue #37;
    /// here a link of its own, under its new name and its old) is left as
    /// the folder is removed, and the folder with it, forgotten: no note
    /// for a sweep to remove it by. All else of the folder goes.
    #[test]
    fn what_was_placed_out_of_a_staging_folder_is_never_removed_through_it() {
        let tmp = scratch();
        let dest = tmp.path().join("phone");
        std::fs::create_dir(&dest).unwrap();
        crate::fs::reach::pretend_remote(&dest);
        let cache = tmp.path().join("cache");
        let under_way = UnderWay::new(cache.clone());
        let staging = Staging::new(&dest, Some(&under_way)).unwrap();
        let folder = staging.path().to_path_buf();
        std::fs::write(folder.join("0"), b"placed").unwrap();
        std::fs::write(folder.join("1"), b"half").unwrap();
        let placed = dest.join("it's placed.txt");
        staging.place(&folder.join("0"), &placed).unwrap();
        let (new, old) = (folder.join("it's placed.txt"), folder.join("0"));
        std::fs::hard_link(&placed, &new).unwrap();
        std::fs::hard_link(&placed, &old).unwrap();

        staging.remove().unwrap();
        assert!(new.is_file() && old.is_file(), "left where it is listed");
        assert_eq!(std::fs::read(&placed).unwrap(), b"placed");
        assert!(!folder.join("1").exists() && !folder.join(LOCK).exists());
        assert!(!under_way.notes_under(&dest), "forgotten");
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 0);
        assert!(PLACED.lock().get(&folder).is_none());
    }

    /// A run that ended after a copy was placed (here, its lock let go of
    /// and its note kept, as a process that ends leaves them) leaves its
    /// note saying so: the sweep of the remote leaves what was placed
    /// where the folder lists it still, removes the rest, a copy taken
    /// back into it included, and forgets the note.
    #[test]
    fn a_sweep_leaves_what_a_run_that_ended_placed() {
        let tmp = scratch();
        let dest = tmp.path().join("phone");
        std::fs::create_dir(&dest).unwrap();
        crate::fs::reach::pretend_remote(&dest);
        let under_way = UnderWay::new(tmp.path().join("cache"));
        let mut staging = Staging::new(&dest, Some(&under_way)).unwrap();
        let folder = staging.path().to_path_buf();
        for (name, bytes) in [("0", "placed"), ("1", "half"), ("2", "back")] {
            std::fs::write(folder.join(name), bytes).unwrap();
        }
        let placed = dest.join("it's placed.txt");
        staging.place(&folder.join("0"), &placed).unwrap();
        let back = dest.join("taken back.txt");
        staging.place(&folder.join("2"), &back).unwrap();
        staging.take_back(&back, &folder.join("2")).unwrap();
        let ghost = folder.join("it's placed.txt");
        std::fs::hard_link(&placed, &ghost).unwrap();
        // The run ends.
        drop(staging.lock.take());
        let _ = staging.note.take().unwrap().keep();
        staging.dir = None;
        forget(&folder);
        drop(staging);

        under_way.sweep_noted(&dest);
        assert!(ghost.is_file(), "left where it is listed");
        assert_eq!(std::fs::read(&placed).unwrap(), b"placed");
        for gone in ["1", "2", LOCK] {
            assert!(!folder.join(gone).exists(), "{gone}");
        }
        assert!(!under_way.notes_under(&dest), "forgotten");
    }

    /// A note's records read back as they were written ([`write_placed`]),
    /// the note cut at each of its bytes as a run that ends as it writes
    /// leaves it: what was placed is what the records written whole say, a
    /// placement taken back one no more; a record cut short, in its place
    /// in the folder or in where it went, is left out (it was written
    /// before its rename).
    #[test]
    fn a_note_says_what_was_placed() {
        let tmp = scratch();
        let under_way = UnderWay::new(tmp.path().join("cache"));
        let dest = tmp.path().join("phone");
        let note = under_way.mark(&dest.join(".skwir-copy-noted")).unwrap();
        let mut placed = Placed {
            out: HashMap::new(),
            note: Some(note.as_file().try_clone().unwrap()),
        };
        let records = [
            (b'+', "0", dest.join("it's a.jpg")),
            (b'+', "1", dest.join("b")),
            (b'-', "1", PathBuf::new()),
            (b'+', "batch-2/c\nd", dest.join("c\nd")),
            (b'+', "3", dest.join("a longer name.txt")),
        ];
        let mut ends = Vec::new();
        for (tag, within, to) in &records {
            write_placed(&mut placed, *tag, Path::new(within), to);
            ends.push(note.as_file().metadata().unwrap().len());
        }
        let bytes = std::fs::read(note.path()).unwrap();
        // What `noted` reads: the records after the folder's path.
        let header = bytes.iter().position(|b| *b == 0).unwrap() + 1;
        assert_eq!(
            &bytes[..header - 1],
            dest.join(".skwir-copy-noted")
                .as_os_str()
                .as_encoded_bytes()
        );
        for cut in header..=bytes.len() {
            let mut whole = HashMap::new();
            for ((tag, within, to), &end) in records.iter().zip(&ends) {
                if end > cut as u64 {
                    break;
                }
                if *tag == b'+' {
                    whole.insert(PathBuf::from(within), to.clone());
                } else {
                    whole.remove(Path::new(within));
                }
            }
            assert_eq!(placed_in(&bytes[header..cut]), whole, "cut at {cut}");
        }
    }

    /// A file placed under a name the staging folder has for one of its
    /// own (`3`, numbered files), on a volume that lists nothing moved out
    /// of a folder there: the folder's own entry of that name, another
    /// than the one placed (what a copy cut short left of a file), goes
    /// with the folder, which is never left forgotten.
    #[test]
    fn a_name_a_placed_file_takes_in_its_staging_folder_leaves_nothing() {
        let tmp = scratch();
        let dest = tmp.path().join("numbered");
        std::fs::create_dir(&dest).unwrap();
        let staging = Staging::new(&dest, None).unwrap();
        let folder = staging.path().to_path_buf();
        std::fs::write(folder.join("0"), b"placed whole").unwrap();
        std::fs::write(folder.join("3"), b"half").unwrap();
        let placed = dest.join("3");
        staging.place(&folder.join("0"), &placed).unwrap();
        staging.remove().unwrap();
        assert!(!folder.exists(), "removed whole");
        assert_eq!(std::fs::read(&placed).unwrap(), b"placed whole");
        assert!(PLACED.lock().get(&folder).is_none());
    }

    /// A staging folder let go of with its volume, out of reach as it goes
    /// (its drive unmounted: here, its folder moved away), is noted: a
    /// run's start keeps the note while the drive is away, and the folder
    /// is swept once its drive is back. One removed leaves no note.
    #[test]
    fn a_staging_folder_its_drive_took_away_is_swept_once_it_is_back() {
        let tmp = scratch();
        let (stick, away) = (tmp.path().join("stick"), tmp.path().join("unplugged"));
        let dest = stick.join("l'été");
        std::fs::create_dir_all(&dest).unwrap();
        let cache = tmp.path().join("cache");
        let under_way = UnderWay::new(cache.clone());
        let mut staging = Staging::new(&dest, Some(&under_way)).unwrap();
        let kept = staging.path().to_path_buf();
        std::fs::write(kept.join("0"), b"part").unwrap();
        drop(staging.let_go());
        std::fs::rename(&stick, &away).unwrap();
        drop(staging);
        assert!(under_way.notes_under(&dest), "noted as it went");
        under_way.sweep_left();
        assert!(under_way.notes_under(&dest), "kept while its drive is away");

        std::fs::rename(&away, &stick).unwrap();
        assert!(kept.is_dir());
        under_way.sweep_left_under(&[tmp.path().join("elsewhere")]);
        assert!(kept.is_dir(), "another drive's coming leaves it");
        under_way.sweep_left_under(std::slice::from_ref(&stick));
        assert!(!kept.exists(), "swept as its drive is back");
        assert!(!under_way.notes_under(&dest), "and forgotten");

        let staging = Staging::new(&dest, Some(&under_way)).unwrap();
        drop(staging);
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 0);
    }

    /// A lock let go of with its volume is taken again before the folder
    /// is kept from this process's sweeps no more: a sweep meanwhile (a
    /// copy into the same folder) leaves it.
    #[test]
    fn a_lock_taken_again_is_kept_from_a_sweep_meanwhile() {
        let tmp = scratch();
        let mut staging = Staging::new(tmp.path(), None).unwrap();
        drop(staging.let_go());
        let dest = tmp.path().to_path_buf();
        AS_TAKEN.set(Some(Box::new(move || sweep(&dest))));
        assert!(staging.hold_again(), "held again");
        assert!(staging.path().join(LOCK).is_file(), "not swept meanwhile");
        sweep(tmp.path());
        assert!(staging.path().is_dir(), "held");
        let name = staging.path().file_name().unwrap().to_os_string();
        assert!(!KEPT.lock().contains(&name), "kept no more");
        staging.remove().unwrap();
    }

    /// A Retry taking the lock again before this process's own let go of
    /// is closed (off the caller's thread) waits for it, rather than take
    /// it for another's.
    #[test]
    fn a_lock_taken_again_waits_for_its_own_to_be_closed() {
        let tmp = scratch();
        let mut staging = Staging::new(tmp.path(), None).unwrap();
        let released = staging.let_go().unwrap();
        let closing = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            drop(released);
        });
        assert!(staging.hold_again(), "its own, closed meanwhile");
        closing.join().unwrap();
        let path = staging.path().to_path_buf();
        staging.remove().unwrap();
        assert!(!path.exists());
    }

    /// A lock taken again just as another skwir sweeps the folder (it
    /// took the lock, removed its name, let go of it) is not held: the
    /// folder is left to that sweep.
    #[test]
    fn a_lock_another_sweep_took_is_not_held_again() {
        let tmp = scratch();
        let mut staging = Staging::new(tmp.path(), None).unwrap();
        drop(staging.let_go());
        let folder = staging.path().to_path_buf();
        let theirs = folder.clone();
        AS_TAKEN.set(Some(Box::new(move || {
            let at = theirs.join(LOCK);
            let lock = crate::fs::file::open_regular(&at).unwrap();
            lock.try_lock().unwrap();
            std::fs::remove_file(&at).unwrap();
            drop(lock);
        })));
        assert!(!staging.hold_again(), "theirs");
        drop(staging);
        assert!(folder.is_dir(), "left to their sweep");
        remove_tree(&folder).unwrap();
    }

    #[test]
    fn a_run_sweeps_the_folders_an_earlier_one_was_copying_into() {
        let tmp = scratch();
        let (dest, gone) = (tmp.path().join("stick"), tmp.path().join("unplugged"));
        std::fs::create_dir(&dest).unwrap();
        let earlier = UnderWay::new(tmp.path().join("cache"));
        let later = UnderWay::new(tmp.path().join("cache"));

        // Still running: its note is locked, and stays.
        let running = earlier.mark(&dest).unwrap();
        let left = cut_short(&dest);
        later.sweep_left();
        assert!(left.exists() && running.path().exists());
        drop(running);
        assert_eq!(
            std::fs::read_dir(tmp.path().join("cache")).unwrap().count(),
            0
        );

        // Ended mid-copy: its notes stay unlocked.
        let (_, note) = earlier.mark(&dest).unwrap().keep().unwrap();
        let (_, away) = earlier.mark(&gone).unwrap().keep().unwrap();
        later.sweep_left();
        assert!(!left.exists(), "swept");
        assert!(!note.exists(), "and forgotten");
        assert!(away.exists(), "kept until its drive is back");
    }
}
