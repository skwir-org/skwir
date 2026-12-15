//! Directory watching, coalesced into named changes.
//!
//! On Linux this talks to inotify directly: one instance for the process,
//! read by one thread, each folder watched a descriptor of it (`imp`), and
//! a second for the folders above those (`watch_above`). Adding a
//! non-recursive watch is one syscall with no thread round trip.
//! Registration still belongs on a worker: resolving a watched path can
//! wait for a sleeping drive. Elsewhere the `notify` crate is used, each
//! watch kept by its volume (`kept`): Windows' holds the folder it watches
//! open, so what hears that a drive is about to be removed lets go of the
//! watches on it ([`let_go_on`], ADR-149, 16), and a step of Skwir's that
//! moves or removes a folder lets go of those at or below it first
//! ([`let_go_below`], ADR-149 amended 2026-12-15).

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::cancel::CancelToken;

/// A coalesced change: the names in the watched directory that were touched.
// Independent facts gathered over one window, any number of which hold at
// once; a state machine would say less.
#[allow(clippy::struct_excessive_bools)]
#[derive(Default)]
pub struct Changes {
    pub names: HashSet<OsString>,
    /// Something changed that we could not attribute to a name: relist.
    pub rescan: bool,
    /// The watched directory's own attributes changed (its permissions,
    /// times, extended attributes: its tags), not what it holds.
    pub itself: bool,
    /// The watched directory itself moved elsewhere.
    pub moved: bool,
    /// The watched directory itself is gone (deleted, or its filesystem
    /// unmounted).
    pub deleted: bool,
    /// Its filesystem was unmounted (inotify's `IN_UNMOUNT`, Linux), not
    /// the directory deleted: `deleted` too, as the watch ends with it.
    /// What decides whether the folder went reads no path then: one
    /// mounted on demand (`reach::on_demand`) is mounted again by a
    /// lookup.
    pub unmounted: bool,
    /// Of `names`, those still being written as they are told (ADR-135):
    /// written to in the last `QUIET`, and on Linux not closed since. What
    /// another program writes (a download, a copy in a terminal) is marked
    /// so. A name told so is told again once it is written no more.
    pub writing: HashSet<OsString>,
    /// Of `names`, those told renamed, where the system tells each name
    /// of a rename alone (a Mac's watcher, Windows'): what went, or what
    /// came. Its old name and its new one may be told in two windows (a
    /// Mac's), so the folder's provider asks where a file gone so is now
    /// (`Dir::path_of`) to pair them; and an old name the volume still
    /// finds the file by (a rename of its case alone, a Mac's and
    /// Windows') is no name of it there (`stat::stored_in`).
    pub renamed: HashSet<OsString>,
}

impl Changes {
    /// What `later` says added to this: changes not applied yet, taken as
    /// one.
    pub fn merge(&mut self, later: Changes) {
        // What is told later says how it stands now.
        for name in &later.names {
            self.writing.remove(name);
        }
        self.names.extend(later.names);
        self.rescan |= later.rescan;
        self.itself |= later.itself;
        self.moved |= later.moved;
        self.deleted |= later.deleted;
        self.unmounted |= later.unmounted;
        self.writing.extend(later.writing);
        self.renamed.extend(later.renamed);
    }
}

/// How long after its last write a name is no longer said to be written
/// (ADR-135), told again then, written no more: where no close is told
/// (macOS, Windows), and on Linux of a write no close follows. inotify
/// tells a modification time given alone (`File::set_modified`, or
/// `utimensat` by its path, the access time left: no write) as it tells a
/// write (`IN_MODIFY`), and what gives it closes nothing it wrote with, or
/// opened nothing; a mark only a close ended would stay for good. Every
/// mark ends by itself: a close ends it sooner.
pub const QUIET: Duration = Duration::from_secs(2);

/// What is told of a folder's changes. It is called on the watcher's own
/// thread, which every folder shares: it hands the changes on (to a
/// worker) and returns, never reading the disk there.
pub type Deliver = Arc<dyn Fn(Changes) + Send + Sync>;

/// How long a name only written to (a download, a log growing) waits
/// before it is told, from its first write: a file written to all along
/// is told once a second, not at each of the watcher's windows, each
/// costing a stat, a row and a frame. Any other change of it (closed after
/// writing, renamed, removed) tells it at once, with what waited.
pub const WRITTEN_WINDOW: Duration = Duration::from_secs(1);

/// Keeps the watch alive; dropping it stops watching.
pub struct WatchHandle {
    _inner: Box<dyn std::any::Any + Send>,
}

/// Watch `dir` (non-recursive). Changes are coalesced over `window` and
/// handed to `deliver` until `cancel` fires or the handle drops; once the
/// folder is gone (`Changes::deleted`), nothing more is.
///
/// # Errors
/// When the folder cannot be watched (gone, or the system's watches are
/// used up).
pub fn watch(
    dir: &Path,
    window: Duration,
    cancel: &CancelToken,
    deliver: impl Fn(Changes) + Send + Sync + 'static,
) -> std::io::Result<WatchHandle> {
    imp::watch(dir, window, cancel, Arc::new(deliver))
}

/// Watch the folders above `dir` for their own moves: a folder above a
/// folder shown that moves (renamed, or moved elsewhere on its volume)
/// moves the folder shown with it, which its own watch does not tell on
/// Linux. Each move is told as `Changes::moved`, coalesced over `window`,
/// until `cancel` fires or the handle drops; nothing else is told, nor a
/// folder above gone (the folder below tells it, gone first). `dir` is
/// where the system resolved it, links followed: what moves is a folder
/// it is in. The root is not watched (it never moves), nor a folder above
/// that may not be read (the system watches only those), whose move goes
/// untold.
///
/// Linux watches each with inotify, an instance of their own (`imp`): a
/// folder both shown and above another keeps both watches, and one above
/// alone wakes nothing for what it holds; watches hold nothing (an unmount
/// ends them). Windows sees a folder's move in the folder holding it: each
/// folder above the one holding `dir` (watched for `dir`'s own name
/// already, `holding`), the drive's root too, is watched for the name of
/// the folder below it on the way, by a watcher of Skwir's own that reads
/// folders' names alone (`above`); each holds its folder, kept by its
/// volume as the folder's own watch is, let go of as a drive is to be
/// removed ([`let_go_on`]). A Mac watches nothing more: its watch of the
/// folder itself (`FSEvents`, its root) tells a folder above it moved.
///
/// # Errors
/// When no watch can be made (Linux: the system gave no instance).
pub fn watch_above(
    dir: &Path,
    window: Duration,
    cancel: &CancelToken,
    deliver: impl Fn(Changes) + Send + Sync + 'static,
) -> std::io::Result<WatchHandle> {
    #[cfg(target_os = "linux")]
    {
        let deliver: Deliver = Arc::new(deliver);
        imp::watch_above(dir, window, cancel, &deliver)
    }
    #[cfg(windows)]
    {
        let deliver: Deliver = Arc::new(deliver);
        Ok(imp::watch_above(dir, window, cancel, &deliver))
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (dir, window, cancel, deliver);
        Ok(WatchHandle {
            _inner: Box::new(()),
        })
    }
}

// The watches that hold their folder open, kept by volume (ADR-149, 16):
// the system's own elsewhere than Linux; compiled on Linux for its tests.
#[cfg(any(not(target_os = "linux"), test))]
mod kept;

// A watcher of notify's, its watches kept: what plugins follow.
mod watcher;
pub use watcher::KeptWatcher;

// Windows' watch of the folders above a folder (`watch_above`).
#[cfg(windows)]
mod above;

/// Let go of every folder watch on `volume` (a drive's root, as
/// `reach::volume_of` names it), waiting at most `at_most` until the
/// system let go of their folders: Windows' watch holds the folder it
/// watches open, so a drive about to be removed is let go of first
/// (ADR-149, 16). A watch made there from now on waits, holding nothing,
/// until [`watch_again_on`] or [`gone_on`]. Whether every one was.
/// Linux's watches hold nothing: true at once.
pub fn let_go_on(volume: &Path, at_most: Duration) -> bool {
    #[cfg(not(target_os = "linux"))]
    {
        imp::kept().let_go_on(volume, at_most)
    }
    #[cfg(target_os = "linux")]
    {
        let _ = (volume, at_most);
        true
    }
}

/// Whether the watches on the volume `path` is on are let go of now:
/// from [`let_go_on`] until [`watch_again_on`] or [`gone_on`], which end it
/// before they tell each watch its rescan or its folder gone. What reads
/// there meanwhile would hold the drive Windows is to remove. From memory,
/// nothing of `path` read. Never on Linux, whose watches hold nothing. (A
/// folder a step of Skwir's lets go of, the listings there ask of the
/// step's own mark, `path_provider`'s.)
pub fn letting_go(path: &Path) -> bool {
    #[cfg(not(target_os = "linux"))]
    {
        let kept = imp::kept();
        crate::fs::reach::volume_of(path).is_some_and(|volume| kept.letting_go(&volume))
    }
    #[cfg(target_os = "linux")]
    {
        let _ = path;
        false
    }
}

/// Whether a folder watch, of any kind ([`watch`], [`watch_above`],
/// [`Settled`], [`KeptWatcher`]), is at or below `folder`, as its system
/// compares names (`os_path::as_compared`, given so): one look, from
/// memory. Never on Linux, whose watches hold nothing.
pub(crate) fn any_below(folder: &Path) -> bool {
    #[cfg(not(target_os = "linux"))]
    {
        imp::kept().any_below(folder)
    }
    #[cfg(target_os = "linux")]
    {
        let _ = folder;
        false
    }
}

/// Let go of every folder watch at or below one of `folders` (each as its
/// system compares names, given so), waiting until `deadline` at most for the system
/// to let go of their folders: a step of a plan of Skwir's is about to
/// rename, move, swap, put in a trash or remove them, which Windows refuses
/// while anything below them is open, and its watch holds the folder it
/// watches (ADR-149, amended 2026-12-15). A watch made there from now on
/// waits, holding nothing, until [`take_up_below`]. What takes them up
/// again (`None` where nothing was to: Linux's hold nothing), and whether
/// every one was let go of.
pub(crate) fn let_go_below(
    folders: &[std::path::PathBuf],
    deadline: std::time::Instant,
) -> (Option<u64>, bool) {
    #[cfg(not(target_os = "linux"))]
    {
        let (away, all) = imp::kept().let_go_below(folders, deadline);
        (Some(away), all)
    }
    #[cfg(target_os = "linux")]
    {
        let _ = (folders, deadline);
        (None, true)
    }
}

/// Watch again what [`let_go_below`] let go of (`away`), each where `now`
/// says its folder is now, given where it was (where the step put it, or
/// where it was), told a rescan; or, where it says none (removed, put in a
/// trash), or it cannot be watched there, that its folder went. Starts each
/// watch on the calling thread.
pub(crate) fn take_up_below(away: u64, now: impl Fn(&Path) -> Option<std::path::PathBuf>) {
    #[cfg(not(target_os = "linux"))]
    imp::kept().take_up_below(away, now);
    #[cfg(target_os = "linux")]
    let _ = (away, now);
}

/// How many folder watches at or below `folder` watch now, holding their
/// folder: what a test of letting go counts. None on Linux, whose watches
/// hold nothing.
#[cfg(test)]
pub(crate) fn live_below(folder: &Path) -> usize {
    #[cfg(not(target_os = "linux"))]
    {
        imp::kept().live_below(folder)
    }
    #[cfg(target_os = "linux")]
    {
        let _ = folder;
        0
    }
}

/// Watch again what [`let_go_on`] let go of on `volume`, which stays (its
/// removal refused or cancelled): each told to read its folder again, as
/// what changed meanwhile was not told, or that the folder went where it
/// cannot be watched any more. Starts each watch on the calling thread.
pub fn watch_again_on(volume: &Path) {
    #[cfg(not(target_os = "linux"))]
    imp::kept().watch_again_on(volume);
    #[cfg(target_os = "linux")]
    let _ = volume;
}

/// `volume` went (a drive removed, the system said): each watch on it
/// ends and is told its folder went with its filesystem
/// (`Changes::unmounted`), as inotify tells Linux's. Nothing on Linux,
/// where inotify tells it.
pub fn gone_on(volume: &Path) {
    #[cfg(not(target_os = "linux"))]
    imp::kept().gone_on(volume);
    #[cfg(target_os = "linux")]
    let _ = volume;
}

/// Whether a folder watch is on `volume`, watching or let go of: what a
/// system's notices of the drive's removal are registered for while it is.
/// Never on Linux, whose watches hold nothing.
pub fn watches_on(volume: &Path) -> bool {
    #[cfg(not(target_os = "linux"))]
    {
        imp::kept().watches_on(volume)
    }
    #[cfg(target_os = "linux")]
    {
        let _ = volume;
        false
    }
}

/// Tell `told` the volume of each folder watch made or ended from now on,
/// on the thread that makes or ends it, where it must not block (what
/// registers for a drive's notices hands it on): the volumes watches are
/// on now. One at a time, until [`unfollow_volumes`]. Never told on Linux,
/// whose watches hold nothing.
pub fn follow_volumes(told: impl Fn(&Path) + Send + Sync + 'static) -> Vec<std::path::PathBuf> {
    #[cfg(not(target_os = "linux"))]
    {
        imp::kept().follow_volumes(Some(Arc::new(told)))
    }
    #[cfg(target_os = "linux")]
    {
        drop(told);
        Vec::new()
    }
}

/// Tell no one the volumes watched any more ([`follow_volumes`]).
pub fn unfollow_volumes() {
    #[cfg(not(target_os = "linux"))]
    imp::kept().follow_volumes(None);
}

#[cfg(target_os = "linux")]
mod imp {
    //! One inotify instance for the process and one thread reading it. An
    //! instance per folder cost a thread and a descriptor each, and the
    //! system gives a user 128 instances (`max_user_instances`), shared
    //! with every other program: a window with many folders open (a split,
    //! columns, tabs that stay listed) ran out, and its folders stopped
    //! following their changes. Two subscribers of one folder share its
    //! descriptor (inotify answers the same one for the same inode), which
    //! is removed with the last of them.
    //!
    //! The folders above those watched (`watch_above`) are watched by a
    //! second instance, for their own move alone: inotify keeps one mask a
    //! folder an instance, so a folder both shown and above another keeps
    //! both, and one above alone wakes this thread for nothing it holds.
    use std::collections::{BTreeMap, HashMap, HashSet};
    use std::ffi::OsString;
    use std::path::Path;
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};

    use inotify::{EventMask, Inotify, WatchDescriptor, WatchMask, Watches};
    use parking_lot::Mutex;
    use rustix::event::{PollFd, PollFlags};

    use super::{Changes, Deliver, QUIET, WRITTEN_WINDOW, WatchHandle};
    use crate::cancel::CancelToken;

    const MASK: WatchMask = WatchMask::CREATE
        .union(WatchMask::DELETE)
        .union(WatchMask::MODIFY)
        .union(WatchMask::ATTRIB)
        .union(WatchMask::CLOSE_WRITE)
        .union(WatchMask::MOVED_FROM)
        .union(WatchMask::MOVED_TO)
        .union(WatchMask::DELETE_SELF)
        .union(WatchMask::MOVE_SELF);

    /// What a folder above folders watched is watched for (`watch_above`):
    /// its own move alone, the folder itself, never a link in its place.
    const ABOVE: WatchMask = WatchMask::MOVE_SELF
        .union(WatchMask::ONLYDIR)
        .union(WatchMask::DONT_FOLLOW);

    struct Subscriber {
        id: u64,
        window: Duration,
        deliver: Deliver,
        cancel: CancelToken,
        /// What was gathered since the first change of its window, and
        /// when the window ends.
        pending: Option<(Changes, Instant)>,
        /// The names only written to since the first of them, and when
        /// they are told (`WRITTEN_WINDOW`): with `pending` when it is told
        /// first.
        written: Option<(HashSet<OsString>, Instant)>,
        /// The names written to and not closed since (ADR-135), each with
        /// when it last was: written no more once closed, gone, another
        /// file in its place, or quiet for `QUIET`.
        open: HashMap<OsString, Instant>,
        /// When `open` is next looked at for the names gone quiet: a look
        /// reads them all, so it comes no sooner than a quarter of `QUIET`
        /// after the one before.
        quiet_at: Option<Instant>,
    }

    impl Subscriber {
        fn gathered(&mut self, now: Instant) -> &mut Changes {
            let window = self.window;
            &mut self
                .pending
                .get_or_insert_with(|| (Changes::default(), now + window))
                .0
        }

        /// `name` was written to: being written until it is closed, gone,
        /// or quiet for `QUIET`. What sets a modification time alone is
        /// told as a write, and closes nothing it wrote with.
        fn writes(&mut self, name: &std::ffi::OsStr, now: Instant) {
            match self.open.get_mut(name) {
                Some(at) => *at = now,
                None => {
                    self.open.insert(name.to_os_string(), now);
                }
            }
            self.quiet_at.get_or_insert(now + QUIET);
            self.written(name, now);
        }

        /// The names quiet for `QUIET` since they were last written to,
        /// once it is time to look: written no more, to be told again.
        fn take_quiet(&mut self, now: Instant) -> Vec<OsString> {
            if self.quiet_at.is_none_or(|at| at > now) {
                return Vec::new();
            }
            let quiet: Vec<OsString> = self
                .open
                .extract_if(|_, at| *at + QUIET <= now)
                .map(|(name, _)| name)
                .collect();
            self.quiet_at = self
                .open
                .values()
                .min()
                .map(|at| (*at + QUIET).max(now + QUIET / 4));
            quiet
        }

        /// `name` was written to, and nothing else happened to it yet: it
        /// waits, unless it is told already.
        fn written(&mut self, name: &std::ffi::OsStr, now: Instant) {
            if self
                .pending
                .as_ref()
                .is_some_and(|(changes, _)| changes.names.contains(name))
            {
                return;
            }
            self.written
                .get_or_insert_with(|| (HashSet::new(), now + WRITTEN_WINDOW))
                .0
                .insert(name.to_os_string());
        }

        /// What it tells now, if anything: what its window gathered, with
        /// the names only written to, or those alone once they waited
        /// enough; and the names gone quiet, written no more.
        fn take_due(&mut self, now: Instant) -> Option<Changes> {
            let quiet = self.take_quiet(now);
            let mut changes = match self.take_names(now) {
                Some(changes) => changes,
                None if quiet.is_empty() => return None,
                None => Changes::default(),
            };
            changes.names.extend(quiet);
            changes.writing = changes
                .names
                .iter()
                .filter(|name| self.open.contains_key(*name))
                .cloned()
                .collect();
            Some(changes)
        }

        fn take_names(&mut self, now: Instant) -> Option<Changes> {
            if self.pending.as_ref().is_some_and(|(_, at)| *at <= now) {
                let (mut changes, _) = self.pending.take()?;
                if let Some((written, _)) = self.written.take() {
                    changes.names.extend(written);
                }
                return Some(changes);
            }
            if self.written.as_ref().is_some_and(|(_, at)| *at <= now) {
                let (names, _) = self.written.take()?;
                return Some(Changes {
                    names,
                    ..Changes::default()
                });
            }
            None
        }

        /// When it tells next.
        fn due(&self) -> Option<Instant> {
            let pending = self.pending.as_ref().map(|(_, at)| *at);
            let written = self.written.as_ref().map(|(_, at)| *at);
            pending
                .into_iter()
                .chain(written)
                .chain(self.quiet_at)
                .min()
        }
    }

    #[derive(Default)]
    struct State {
        next: u64,
        by_wd: HashMap<WatchDescriptor, Vec<Subscriber>>,
        /// Descriptors let go of so far (removed, or their folder gone).
        removals: u64,
        /// The watches being added, outside the lock, by the count of
        /// removals when each began: the kernel may give one a descriptor
        /// that goes before it is subscribed to.
        adding: BTreeMap<u64, usize>,
        /// The descriptors let go of while watches were added, with their
        /// removal's count: an add given one of them since it began adds
        /// again. Kept only while an add that began before runs, so a
        /// server that holds one add keeps a few numbers, never a watch.
        removed: Vec<(WatchDescriptor, u64)>,
    }

    struct Hub {
        /// The folders watched.
        folders: Instance,
        /// The folders above them, for their own moves (`watch_above`);
        /// `None` where the system gave no second instance.
        above: Option<Instance>,
    }

    /// An inotify instance's watches and who is told of each.
    struct Instance {
        /// The instance's watches, cloned to add one: adding resolves a
        /// path, which a sleeping drive or a server that stopped answering
        /// can hold, so no lock is held while it does (ADR-077), and no
        /// other folder waits behind it.
        watches: Watches,
        state: Mutex<State>,
    }

    impl Instance {
        fn new(inotify: &Inotify) -> Self {
            Instance {
                watches: inotify.watches(),
                state: Mutex::new(State::default()),
            }
        }

        /// Watch `dir` with `mask`, told to `deliver` over `window`.
        fn subscribe(
            &'static self,
            dir: &Path,
            mask: WatchMask,
            window: Duration,
            cancel: &CancelToken,
            deliver: Deliver,
        ) -> std::io::Result<Unsubscribe> {
            let mut since = self.state.lock().begin_add();
            let (added, mut state) = loop {
                let added = self.watches.clone().add(dir, mask);
                let mut state = self.state.lock();
                if state.end_add(since, added.as_ref().ok()) {
                    // Given the descriptor another watch of the folder had,
                    // let go of meanwhile: the kernel's own is a new one.
                    since = state.begin_add();
                    continue;
                }
                break (added, state);
            };
            let wd = added?;
            let id = state.next;
            state.next += 1;
            state.by_wd.entry(wd.clone()).or_default().push(Subscriber {
                id,
                window,
                deliver,
                cancel: cancel.clone(),
                pending: None,
                written: None,
                open: HashMap::new(),
                quiet_at: None,
            });
            Ok(Unsubscribe {
                instance: self,
                wd,
                id,
            })
        }
    }

    fn hub() -> std::io::Result<&'static Hub> {
        static HUB: OnceLock<&'static Hub> = OnceLock::new();
        static STARTING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        if let Some(hub) = HUB.get() {
            return Ok(hub);
        }
        let _starting = STARTING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(hub) = HUB.get() {
            return Ok(hub);
        }
        // Started on the first watch, tried again on the next if it could
        // not be (descriptors used up for now). The folders above follow
        // only where a second instance is given.
        let inotify = Inotify::init()?;
        let above = Inotify::init()
            .inspect_err(|error| {
                tracing::warn!("the folders above those shown are not watched: {error}");
            })
            .ok();
        let hub: &'static Hub = Box::leak(Box::new(Hub {
            folders: Instance::new(&inotify),
            above: above.as_ref().map(Instance::new),
        }));
        std::thread::Builder::new()
            .name("skwir-inotify".into())
            .spawn(move || run(inotify, above, hub))?;
        let _ = HUB.set(hub);
        Ok(hub)
    }

    pub fn watch(
        dir: &Path,
        window: Duration,
        cancel: &CancelToken,
        deliver: Deliver,
    ) -> std::io::Result<WatchHandle> {
        let watch = hub()?
            .folders
            .subscribe(dir, MASK, window, cancel, deliver)?;
        Ok(WatchHandle {
            _inner: Box::new(watch),
        })
    }

    /// Watch each folder above `dir` but the root for its own move
    /// (`super::watch_above`): one that cannot be (not readable, the
    /// system's watches used up) is left out, those above it still watched.
    pub fn watch_above(
        dir: &Path,
        window: Duration,
        cancel: &CancelToken,
        deliver: &Deliver,
    ) -> std::io::Result<WatchHandle> {
        let above = hub()?.above.as_ref().ok_or_else(|| {
            std::io::Error::other("the system gave no instance for the folders above")
        })?;
        let watches: Vec<Unsubscribe> = dir
            .ancestors()
            .skip(1)
            .filter(|folder| folder.parent().is_some())
            .filter_map(|folder| {
                above
                    .subscribe(
                        folder,
                        ABOVE,
                        window,
                        cancel,
                        std::sync::Arc::clone(deliver),
                    )
                    .ok()
            })
            .collect();
        Ok(WatchHandle {
            _inner: Box::new(watches),
        })
    }

    struct Unsubscribe {
        instance: &'static Instance,
        wd: WatchDescriptor,
        id: u64,
    }

    impl Drop for Unsubscribe {
        fn drop(&mut self) {
            let mut state = self.instance.state.lock();
            // Gone already when the folder was (its descriptor ignored).
            let Some(subscribers) = state.by_wd.get_mut(&self.wd) else {
                return;
            };
            subscribers.retain(|s| s.id != self.id);
            if subscribers.is_empty() {
                state.by_wd.remove(&self.wd);
                state.let_go(self.wd.clone());
                // By descriptor, which reads no path.
                let _ = self.instance.watches.clone().remove(self.wd.clone());
            }
        }
    }

    /// Wait until either instance has events, or `timeout` passes
    /// (forever when `None`). Whether each has events.
    fn wait(inotify: &Inotify, above: Option<&Inotify>, timeout: Option<Duration>) -> (bool, bool) {
        let mut fds: Vec<PollFd> = std::iter::once(inotify)
            .chain(above)
            .map(|fd| PollFd::new(fd, PollFlags::IN))
            .collect();
        let ts = timeout.map(|t| rustix::time::Timespec {
            tv_sec: i64::try_from(t.as_secs()).unwrap_or(i64::MAX),
            tv_nsec: i64::from(t.subsec_nanos()),
        });
        if !matches!(rustix::event::poll(&mut fds, ts.as_ref()), Ok(n) if n > 0) {
            return (false, false);
        }
        let ready = |fd: Option<&PollFd>| fd.is_some_and(|fd| !fd.revents().is_empty());
        (ready(fds.first()), ready(fds.get(1)))
    }

    /// The thread: it sleeps in poll(2) until an event comes or a window
    /// ends; no timer wakes it otherwise.
    fn run(mut inotify: Inotify, mut above: Option<Inotify>, hub: &'static Hub) {
        let mut buf = vec![0u8; 64 * 1024];
        let instances = || std::iter::once(&hub.folders).chain(&hub.above);
        loop {
            let next = instances().filter_map(|i| i.state.lock().next_due()).min();
            let timeout = next.map(|due| due.saturating_duration_since(Instant::now()));
            let (folders, folders_above) = wait(&inotify, above.as_ref(), timeout);
            let now = Instant::now();
            if folders {
                match inotify.read_events(&mut buf) {
                    Ok(events) => {
                        let mut state = hub.folders.state.lock();
                        for event in events {
                            state.absorb(&event.wd, event.mask, event.name, now);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => hub.folders.state.lock().rescan_all(now),
                }
            }
            if folders_above
                && let (Some(inotify), Some(instance)) = (above.as_mut(), hub.above.as_ref())
            {
                match inotify.read_events(&mut buf) {
                    Ok(events) => {
                        let mut state = instance.state.lock();
                        for event in events {
                            state.absorb_above(&event.wd, event.mask, now);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => instance.state.lock().moved_all(now),
                }
            }
            let now = Instant::now();
            let due: Vec<_> = instances()
                .flat_map(|i| i.state.lock().take_due(now))
                .collect();
            for (deliver, changes) in due {
                deliver(changes);
            }
        }
    }

    impl State {
        /// A watch begins to be added: the count it is known by.
        fn begin_add(&mut self) -> u64 {
            let since = self.removals;
            *self.adding.entry(since).or_default() += 1;
            since
        }

        /// The watch begun at `since` was added (as `wd`), or failed:
        /// whether its descriptor was let go of meanwhile, so it must be
        /// added again.
        fn end_add(&mut self, since: u64, wd: Option<&WatchDescriptor>) -> bool {
            let stale = wd.is_some_and(|wd| {
                self.removed
                    .iter()
                    .any(|(removed, at)| removed == wd && *at > since)
            });
            if let Some(count) = self.adding.get_mut(&since) {
                *count -= 1;
                if *count == 0 {
                    self.adding.remove(&since);
                }
            }
            match self.adding.keys().next() {
                Some(&oldest) => self.removed.retain(|(_, at)| *at > oldest),
                None => self.removed.clear(),
            }
            stale
        }

        /// What the kernel tells of a folder above folders watched
        /// (`watch_above`): its move, told each of them as theirs; its watch
        /// ended (its filesystem unmounted, which the folders below tell by
        /// their own watches), let go of, nothing told. Events lost, each
        /// is asked where it is.
        fn absorb_above(&mut self, wd: &WatchDescriptor, mask: EventMask, now: Instant) {
            if mask.contains(EventMask::Q_OVERFLOW) {
                self.moved_all(now);
                return;
            }
            if mask.contains(EventMask::IGNORED) {
                self.let_go(wd.clone());
                self.by_wd.remove(wd);
                return;
            }
            if mask.contains(EventMask::MOVE_SELF) {
                for s in self.by_wd.get_mut(wd).into_iter().flatten() {
                    s.gathered(now).moved = true;
                }
            }
        }

        /// What may have moved is not known (events lost): each folder
        /// below a folder watched for its move asks where it is.
        fn moved_all(&mut self, now: Instant) {
            for s in self.by_wd.values_mut().flatten() {
                s.gathered(now).moved = true;
            }
        }

        /// A descriptor is let go of: removed, or its folder gone.
        fn let_go(&mut self, wd: WatchDescriptor) {
            self.removals += 1;
            if !self.adding.is_empty() {
                self.removed.push((wd, self.removals));
            }
        }

        /// When the first window ends.
        fn next_due(&self) -> Option<Instant> {
            self.by_wd
                .values()
                .flatten()
                .filter_map(Subscriber::due)
                .min()
        }

        fn rescan_all(&mut self, now: Instant) {
            for s in self.by_wd.values_mut().flatten() {
                s.gathered(now).rescan = true;
                // Its closes may be among what was lost: nothing is known
                // to be written still until written again.
                s.open.clear();
                s.quiet_at = None;
            }
        }

        fn absorb(
            &mut self,
            wd: &WatchDescriptor,
            mask: EventMask,
            name: Option<&std::ffi::OsStr>,
            now: Instant,
        ) {
            if mask.contains(EventMask::Q_OVERFLOW) {
                self.rescan_all(now);
                return;
            }
            if mask.contains(EventMask::IGNORED) {
                // The kernel's no longer, whoever had it: a folder gone
                // as a watch of it was added.
                self.let_go(wd.clone());
            }
            let Some(subscribers) = self.by_wd.get_mut(wd) else {
                return;
            };
            for s in subscribers.iter_mut() {
                // Only written to: it waits (`WRITTEN_WINDOW`), being
                // written until closed, gone or quiet (`Subscriber::writes`).
                if let Some(name) = name
                    && mask.difference(EventMask::ISDIR) == EventMask::MODIFY
                {
                    s.writes(name, now);
                    continue;
                }
                // Written no more as it was: closed after writing, gone, or
                // another file in its place (a rename onto its name).
                if let Some(name) = name
                    && mask.intersects(
                        EventMask::CLOSE_WRITE
                            | EventMask::DELETE
                            | EventMask::MOVED_FROM
                            | EventMask::MOVED_TO,
                    )
                {
                    s.open.remove(name);
                    if s.open.is_empty() {
                        // Nothing left to go quiet: no wake for it.
                        s.quiet_at = None;
                    }
                }
                let changes = s.gathered(now);
                if mask.contains(EventMask::UNMOUNT) {
                    changes.unmounted = true;
                    changes.deleted = true;
                } else if mask.contains(EventMask::MOVE_SELF) {
                    changes.moved = true;
                } else if mask.intersects(EventMask::DELETE_SELF | EventMask::IGNORED) {
                    changes.deleted = true;
                } else if let Some(name) = name {
                    changes.names.insert(name.to_os_string());
                } else if mask.contains(EventMask::ATTRIB) {
                    changes.itself = true;
                }
                // Gone: told at once, as the window would end with nothing
                // more to come.
                if changes.deleted
                    && let Some((_, due)) = s.pending.as_mut()
                {
                    *due = now;
                }
            }
        }

        /// The changes whose window ended, and to whom. A folder gone is
        /// let go: its descriptor is no longer the kernel's.
        fn take_due(&mut self, now: Instant) -> Vec<(Deliver, Changes)> {
            let mut due = Vec::new();
            let mut gone = Vec::new();
            for (wd, subscribers) in &mut self.by_wd {
                for s in subscribers.iter_mut() {
                    if let Some(changes) = s.take_due(now) {
                        let deleted = changes.deleted;
                        if !s.cancel.is_cancelled() {
                            due.push((s.deliver.clone(), changes));
                        }
                        if deleted {
                            gone.push(wd.clone());
                        }
                    }
                }
            }
            for wd in gone {
                self.by_wd.remove(&wd);
            }
            due
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A watch given a descriptor let go of while it was added adds
        /// again; one let go of before it began, or with no add running,
        /// is not remembered.
        #[test]
        fn a_descriptor_let_go_of_during_an_add_is_added_again() {
            let root = tempfile::tempdir().unwrap();
            let inotify = Inotify::init().unwrap();
            let a = inotify.watches().add(root.path(), MASK).unwrap();
            let mut state = State::default();
            state.let_go(a.clone());
            assert!(state.removed.is_empty(), "no add ran");
            let since = state.begin_add();
            let later = state.begin_add();
            state.let_go(a.clone());
            assert!(state.end_add(since, Some(&a)), "let go of during the add");
            assert!(
                !state.removed.is_empty(),
                "an add that began before still runs"
            );
            let again = state.begin_add();
            assert!(!state.end_add(again, Some(&a)), "let go of before it began");
            assert!(state.end_add(later, Some(&a)));
            assert!(state.adding.is_empty());
            assert!(state.removed.is_empty(), "nothing kept once no add runs");
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use std::collections::HashSet;
    use std::ffi::{OsStr, OsString};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use crossbeam_channel::{Receiver, RecvTimeoutError, unbounded};
    use notify::event::ModifyKind;
    use notify::{EventKind, RecursiveMode, Watcher};

    use super::kept::{Kept, Live};
    use super::{Changes, Deliver, WRITTEN_WINDOW, WatchHandle};
    use crate::cancel::CancelToken;

    /// The watches kept by volume (`kept`): Windows' hold their folder.
    pub(super) fn kept() -> &'static Arc<Kept> {
        static KEPT: std::sync::OnceLock<Arc<Kept>> = std::sync::OnceLock::new();
        KEPT.get_or_init(|| Kept::new(start, crate::fs::reach::volume_of))
    }

    pub fn watch(
        dir: &Path,
        window: Duration,
        cancel: &CancelToken,
        deliver: Deliver,
    ) -> std::io::Result<WatchHandle> {
        kept().watch(dir, window, cancel, deliver)
    }

    /// Watch each folder above the one holding `dir`, the drive's root
    /// too, for the name of the folder below it on the way going (renamed,
    /// moved elsewhere, removed; by its long name or its short one,
    /// `holding::Named`), told as `dir` moved (`super::watch_above`);
    /// as that one's, what the watch lost, and its folder read no more
    /// (where `dir` is is asked). One that cannot be watched (not readable)
    /// is left out, those above it still watched.
    #[cfg(windows)]
    pub fn watch_above(
        dir: &Path,
        window: Duration,
        cancel: &CancelToken,
        deliver: &Deliver,
    ) -> WatchHandle {
        let names = super::holding::on_the_way(dir);
        let watches: Vec<WatchHandle> = dir
            .ancestors()
            .skip(2)
            .zip(names.into_iter().skip(1))
            .filter_map(|(folder, name)| {
                let name = name?;
                let deliver = Arc::clone(deliver);
                let told: Deliver = Arc::new(move |c: Changes| {
                    let going = c.names.iter().any(|told| name.is(told));
                    if going || c.rescan || c.deleted || c.moved {
                        deliver(Changes {
                            moved: true,
                            ..Changes::default()
                        });
                    }
                });
                kept()
                    .watch_with(Arc::new(super::above::start), folder, window, cancel, told)
                    .ok()
            })
            .collect();
        WatchHandle {
            _inner: Box::new(watches),
        }
    }

    /// Watch `dir` as notify does. Its thread that coalesces what is told
    /// ends once notify let go of what it tells to, which its Windows
    /// watcher does once it closed the folder's handle (its own thread
    /// cancels each read, waits for it, closes the handle, then drops its
    /// handler): `Live::ended` says so.
    fn start(
        dir: &Path,
        window: Duration,
        cancel: &CancelToken,
        deliver: &Deliver,
    ) -> std::io::Result<Live> {
        let cancel = cancel.clone();
        let deliver = Arc::clone(deliver);
        let renames = renames_wait(dir);
        let (raw_tx, raw_rx) = unbounded::<notify::Result<notify::Event>>();
        #[cfg(windows)]
        let folder = super::holding::Watched::of(dir);
        // A folder shown's own watch, kept (`kept`): notify's watchers are
        // made in this module alone (`clippy.toml`).
        #[allow(clippy::disallowed_methods)]
        let mut watcher = notify::recommended_watcher(move |res| {
            #[cfg(windows)]
            let Some(res) = super::holding::told(res, &folder) else {
                return;
            };
            let _ = raw_tx.send(res);
        })
        .map_err(std::io::Error::other)?;
        watcher
            .watch(dir, RecursiveMode::NonRecursive)
            .map_err(std::io::Error::other)?;
        #[cfg(windows)]
        super::holding::watch(&mut watcher, dir);
        // As opened, and as the system resolves it: macOS's FSEvents says
        // the resolved path of what it reports (`/private/tmp/x` for
        // `/tmp/x`, a folder reached through a link), Windows the one
        // given.
        let mut dirs = vec![dir.to_path_buf()];
        if let Ok(resolved) = crate::os_path::canonical(dir)
            && resolved != dir
        {
            dirs.push(resolved);
        }
        let dirs: Arc<[PathBuf]> = dirs.into();
        let (ends, ended) = crossbeam_channel::bounded::<()>(0);
        std::thread::Builder::new()
            .name("skwir-watch".into())
            .spawn(move || {
                coalesce(&raw_rx, &deliver, &dirs, window, renames, &cancel);
                drop(ends);
            })?;
        Ok(Live {
            watch: Box::new(watcher),
            ended,
        })
    }

    /// How long the window holding one name of a rename alone waits for
    /// the other, at most, where the volume cannot say where a file renamed
    /// is (`renames_wait`): told within it, the two pair as one rename.
    const RENAME_PARTNER: Duration = Duration::from_millis(250);

    /// How long a window holding a name renamed alone waits for its
    /// partner. A Mac tells each name of a rename alone, the first at
    /// once, and the other may come after the window: where the volume
    /// says where a file is by its number (`Dir::path_of`, asked of the
    /// folder's own), the provider finds the new name itself, and nothing
    /// waits; elsewhere (a server's), `RENAME_PARTNER`. Windows tells the
    /// two together. Asked as the watch starts, on its worker.
    fn renames_wait(dir: &Path) -> Duration {
        #[cfg(target_os = "macos")]
        {
            let answers = crate::fs::Dir::open(dir)
                .and_then(|folder| {
                    let own = folder.identity()?;
                    folder.path_of(own.ino)
                })
                .is_ok();
            if answers {
                Duration::ZERO
            } else {
                RENAME_PARTNER
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (dir, RENAME_PARTNER);
            Duration::ZERO
        }
    }

    /// What was gathered and not told yet: a window's changes, and the
    /// names only written to (`WRITTEN_WINDOW`), each with when it is told.
    struct Gathered {
        window: Duration,
        /// How long a window holding a name renamed alone waits for its
        /// partner, from its start (`renames_wait`).
        renames: Duration,
        pending: Option<(Changes, Instant)>,
        written: Option<(HashSet<OsString>, Instant)>,
        /// The names written to, by when they last were (ADR-135): being
        /// written until `QUIET` after, then told again.
        open: std::collections::HashMap<OsString, Instant>,
    }

    impl Gathered {
        fn changes(&mut self, now: Instant) -> &mut Changes {
            let window = self.window;
            &mut self
                .pending
                .get_or_insert_with(|| (Changes::default(), now + window))
                .0
        }

        /// `name` was written to, and nothing else happened to it yet: it
        /// waits, unless it is told already.
        fn written(&mut self, name: &OsStr, now: Instant) {
            self.open.insert(name.to_os_string(), now);
            if self
                .pending
                .as_ref()
                .is_some_and(|(changes, _)| changes.names.contains(name))
            {
                return;
            }
            self.written
                .get_or_insert_with(|| (HashSet::new(), now + WRITTEN_WINDOW))
                .0
                .insert(name.to_os_string());
        }

        /// When the window's changes are told: at its end, or, holding a
        /// name renamed whose partner did not come (an odd number of
        /// them), once the partner had `renames` to come.
        fn pending_due(&self) -> Option<Instant> {
            let (changes, at) = self.pending.as_ref()?;
            if changes.renamed.len() % 2 == 1 {
                Some(*at + self.renames.saturating_sub(self.window))
            } else {
                Some(*at)
            }
        }

        fn due(&self) -> Option<Instant> {
            let pending = self.pending_due();
            let written = self.written.as_ref().map(|(_, at)| *at);
            let quiet = self.open.values().map(|at| *at + super::QUIET).min();
            pending.into_iter().chain(written).chain(quiet).min()
        }

        /// What is told by `now` (`take_names`), with what of it is still
        /// being written; the names gone quiet told again, written no more.
        fn take(&mut self, now: Instant) -> Option<Changes> {
            let quiet: HashSet<OsString> = self
                .open
                .iter()
                .filter(|(_, at)| **at + super::QUIET <= now)
                .map(|(name, _)| name.clone())
                .collect();
            for name in &quiet {
                self.open.remove(name);
            }
            let mut changes = match self.take_names(now) {
                Some(changes) => changes,
                None if quiet.is_empty() => return None,
                None => Changes::default(),
            };
            changes.names.extend(quiet);
            changes.writing = changes
                .names
                .iter()
                .filter(|name| self.open.contains_key(*name))
                .cloned()
                .collect();
            Some(changes)
        }

        /// What is told by `now`: the window's changes with the names only
        /// written to, or those alone once they waited enough.
        fn take_names(&mut self, now: Instant) -> Option<Changes> {
            if self.pending_due().is_some_and(|at| at <= now) {
                let (mut changes, _) = self.pending.take()?;
                if let Some((written, _)) = self.written.take() {
                    changes.names.extend(written);
                }
                return Some(changes);
            }
            if self.written.as_ref().is_some_and(|(_, at)| *at <= now) {
                let (names, _) = self.written.take()?;
                return Some(Changes {
                    names,
                    ..Changes::default()
                });
            }
            None
        }
    }

    fn coalesce(
        raw: &Receiver<notify::Result<notify::Event>>,
        deliver: &Deliver,
        dirs: &[PathBuf],
        window: Duration,
        renames: Duration,
        cancel: &CancelToken,
    ) {
        let mut gathered = Gathered {
            window,
            renames,
            pending: None,
            written: None,
            open: std::collections::HashMap::new(),
        };
        loop {
            let ev = match gathered.due() {
                Some(due) => match raw.recv_deadline(due) {
                    Ok(ev) => Some(ev),
                    Err(RecvTimeoutError::Timeout) => None,
                    // The watcher dropped, its sender with it: it ends,
                    // telling nothing more. It was let go of (`Kept`): no
                    // one listens, or its volume is to be removed, where a
                    // name told would be read on the drive, and the rescan
                    // it is told once watched again covers what it missed.
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match raw.recv() {
                    Ok(ev) => Some(ev),
                    Err(_) => return,
                },
            };
            let now = Instant::now();
            if let Some(ev) = ev {
                absorb(&mut gathered, ev, dirs, now);
            }
            if let Some(changes) = gathered.take(now) {
                if cancel.is_cancelled() {
                    return;
                }
                deliver(changes);
            }
        }
    }

    /// What `ev` says of the folder watched, known by any of `dirs`. A
    /// file only written to waits (`Gathered::written`): macOS says so
    /// (`ModifyKind::Data`), Windows says a file changed (`ModifyKind::Any`,
    /// its attributes too, which then wait as long).
    fn absorb(
        gathered: &mut Gathered,
        ev: notify::Result<notify::Event>,
        dirs: &[PathBuf],
        now: Instant,
    ) {
        let Ok(ev) = ev else {
            gathered.changes(now).rescan = true;
            return;
        };
        if ev.need_rescan() {
            gathered.changes(now).rescan = true;
            return;
        }
        if matches!(ev.kind, EventKind::Access(_)) {
            return;
        }
        let written = matches!(
            ev.kind,
            EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Any)
        );
        let watched = |path: Option<&Path>| path.is_some_and(|p| dirs.iter().any(|d| d == p));
        for p in ev.paths {
            if watched(p.parent())
                && let Some(name) = p.file_name()
            {
                if written {
                    gathered.written(name, now);
                } else {
                    // Gone, or renamed away: written no more.
                    if matches!(
                        ev.kind,
                        EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_))
                    ) {
                        gathered.open.remove(name);
                    }
                    let changes = gathered.changes(now);
                    if matches!(ev.kind, EventKind::Modify(ModifyKind::Name(_))) {
                        changes.renamed.insert(name.to_os_string());
                    }
                    changes.names.insert(name.to_os_string());
                }
            } else if watched(Some(&p)) {
                match ev.kind {
                    EventKind::Modify(ModifyKind::Metadata(_)) => {
                        gathered.changes(now).itself = true;
                    }
                    // The folder itself renamed, moved or removed: a Mac's
                    // watch of its root says so (a folder above it renamed
                    // too), Windows' of the folder holding it (`holding`).
                    // Where it is now is asked of what holds it, which
                    // finds it gone too.
                    EventKind::Modify(ModifyKind::Name(_)) | EventKind::Remove(_) => {
                        gathered.changes(now).moved = true;
                    }
                    _ => gathered.changes(now).rescan = true,
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use notify::event::RenameMode;

        use super::*;

        /// One name of a rename told alone waits for the other where the
        /// volume cannot say where a file went, the two then told
        /// together; alone, once it waited enough; and nothing waits
        /// where the volume says it (no wait asked).
        #[test]
        fn a_name_renamed_alone_waits_a_moment_for_its_partner() {
            const WINDOW: Duration = Duration::from_millis(50);
            let dir = std::env::temp_dir().join("watched");
            let dirs = [dir.clone()];
            let renamed = |name: &str| {
                Ok(
                    notify::Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::Any)))
                        .add_path(dir.join(name)),
                )
            };
            let names = |names: &[&str]| -> HashSet<OsString> {
                names.iter().map(OsString::from).collect()
            };
            let gathered = |renames| Gathered {
                window: WINDOW,
                renames,
                pending: None,
                written: None,
                open: std::collections::HashMap::new(),
            };
            let mut g = gathered(RENAME_PARTNER);
            let t = Instant::now();
            absorb(&mut g, renamed("it's old"), &dirs, t);
            assert!(g.take(t + WINDOW).is_none(), "waits past its window");
            assert_eq!(g.due(), Some(t + RENAME_PARTNER));
            absorb(&mut g, renamed("new ü"), &dirs, t + WINDOW * 2);
            let told = g.take(t + WINDOW * 2).expect("told with its partner");
            assert_eq!(told.names, names(&["it's old", "new ü"]));
            assert_eq!(told.renamed, names(&["it's old", "new ü"]));

            let t = t + WINDOW * 3;
            absorb(&mut g, renamed("away"), &dirs, t);
            assert!(g.take(t + RENAME_PARTNER / 2).is_none());
            let told = g.take(t + RENAME_PARTNER).expect("told alone");
            assert_eq!(told.renamed, names(&["away"]));

            let mut g = gathered(Duration::ZERO);
            absorb(&mut g, renamed("away"), &dirs, t);
            assert!(g.take(t + WINDOW).is_some(), "at its window's end");
        }

        /// The folder watched, renamed or removed (a Mac's root changed,
        /// Windows' folder holding it telling its name went), is told
        /// moved, for its holder to find where; its attributes are itself;
        /// anything else said of it is read again.
        #[test]
        fn the_folder_watched_renamed_or_removed_is_told_moved() {
            const WINDOW: Duration = Duration::from_millis(50);
            let dir = std::env::temp_dir().join("it's watched, été");
            let dirs = [dir.clone()];
            let told = |kind: EventKind| {
                let mut g = Gathered {
                    window: WINDOW,
                    renames: Duration::ZERO,
                    pending: None,
                    written: None,
                    open: std::collections::HashMap::new(),
                };
                let t = Instant::now();
                absorb(
                    &mut g,
                    Ok(notify::Event::new(kind).add_path(dir.clone())),
                    &dirs,
                    t,
                );
                g.take(t + WINDOW)
            };
            for kind in [
                EventKind::Modify(ModifyKind::Name(RenameMode::From)),
                EventKind::Modify(ModifyKind::Name(RenameMode::Any)),
                EventKind::Remove(notify::event::RemoveKind::Folder),
                EventKind::Remove(notify::event::RemoveKind::Any),
            ] {
                let changes = told(kind).expect("told");
                assert!(changes.moved && !changes.rescan, "{kind:?}");
                assert!(changes.names.is_empty(), "{kind:?}");
            }
            let changes = told(EventKind::Modify(ModifyKind::Metadata(
                notify::event::MetadataKind::Any,
            )))
            .expect("told");
            assert!(changes.itself && !changes.moved);
            let times = told(EventKind::Modify(ModifyKind::Any));
            assert!(times.is_some_and(|c| c.rescan && !c.moved));
        }

        /// Windows: a folder reached in another case than the volume
        /// spells it is told moved when renamed, as the folder holding it
        /// tells it (`holding`); and that folder, however busy, tells
        /// nothing else of it: its watch overflowing, the folder maybe
        /// moved, never what it holds.
        #[cfg(windows)]
        #[test]
        fn the_folder_holding_tells_its_rename_and_nothing_else() {
            let tests = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
            std::fs::create_dir_all(&tests).unwrap();
            let root = tempfile::tempdir_in(tests).unwrap();
            let holding = root.path().join("Holding");
            let dir = holding.join("Shown, été");
            std::fs::create_dir_all(&dir).unwrap();
            let reached = root.path().join("HOLDING").join("SHOWN, ÉTÉ");
            let (tx, rx) = std::sync::mpsc::channel();
            let _watch = super::super::watch(
                &reached,
                Duration::from_millis(50),
                &CancelToken::new(),
                move |c| {
                    let _ = tx.send(c);
                },
            )
            .unwrap();
            for i in 0..2000 {
                std::fs::write(holding.join(format!("beside {i}")), b"x").unwrap();
            }
            // Nothing of what is beside it; its watch overflowing (as
            // Wine's never does), the folder maybe moved, never read again.
            while let Ok(told) = rx.recv_timeout(Duration::from_millis(500)) {
                assert!(
                    told.moved && !told.rescan && told.names.is_empty(),
                    "what is beside it told of it: {:?}, rescan {}",
                    told.names,
                    told.rescan
                );
            }
            std::fs::rename(&dir, holding.join("moved")).unwrap();
            let told = rx
                .recv_timeout(Duration::from_secs(5))
                .expect("its rename told");
            assert!(told.moved && !told.rescan);
        }
    }
}

/// Windows tells a folder watched nothing of its own rename: the folder
/// holding it does, watched by the folder's own watcher, its events told
/// apart (`HOLDING`): of what it tells, only the folder's own name going
/// (renamed, moved elsewhere, removed) is told, as the folder's own event
/// (`absorb`), for its listing to find where it is. Nothing else of that
/// folder is: what else it holds changing is not, and its watch
/// overflowing or failing, which a busy folder's does (a home with
/// `NTUSER.DAT`, `%TEMP%`, a folder beside being extracted into), never
/// reads the folder shown again whole: what it lost may have been the
/// folder's own rename (a thousand names moved into a folder beside it, it
/// among them), so it is told as the folder's going too, its listing
/// asking where it is, which costs a few questions of what holds it when
/// it went nowhere. Its handle lets the folder be renamed
/// (notify shares delete), and goes with the folder's, by its volume
/// (`Kept`). A drive's root has none, and a folder whose own cannot be
/// watched is followed as before: its move is seen at its next listing.
/// Its name is compared in any case, as NTFS compares names: the folder
/// holding it tells it as the volume spells it, which may not be as it was
/// reached (typed `…\downloads`); and by its short (8.3) name too, which a
/// change's record may hold in place of its long one
/// (`FILE_NOTIFY_INFORMATION`).
#[cfg(any(windows, test))]
mod holding {
    use std::ffi::{OsStr, OsString};
    use std::path::{Path, PathBuf};

    use notify::EventKind;
    use notify::event::ModifyKind;

    /// What the watch of the folder holding the one watched is told apart
    /// by (`WatchPathConfig::with_user_data`), its errors too.
    const HOLDING: u64 = 1;

    /// Watch the folder holding `dir` with `dir`'s own watcher, what it
    /// tells told apart ([`told`]). Where it cannot be, `dir` is watched
    /// alone.
    #[cfg(windows)]
    pub(super) fn watch(watcher: &mut impl notify::Watcher, dir: &Path) {
        if let Some(holding) = dir.parent() {
            let _ = watcher.watch_with(
                holding,
                notify::WatchPathConfig::new(notify::RecursiveMode::NonRecursive)
                    .with_user_data(HOLDING),
            );
        }
    }

    /// A folder's name as the folder holding it tells it: in any case
    /// ([`crate::os_path::same_name_any_case`]), or by its short (8.3)
    /// name, read as its watch starts (`win::short_path`).
    pub(super) struct Named {
        long: OsString,
        short: Option<OsString>,
    }

    impl Named {
        pub(super) fn new(long: &OsStr, short: Option<&OsStr>) -> Self {
            let short = short.filter(|short| !crate::os_path::same_name_any_case(short, long));
            Named {
                long: long.to_owned(),
                short: short.map(OsStr::to_owned),
            }
        }

        /// Whether a record's `told` names the folder.
        pub(super) fn is(&self, told: &OsStr) -> bool {
            crate::os_path::same_name_any_case(told, &self.long)
                || self
                    .short
                    .as_deref()
                    .is_some_and(|short| crate::os_path::same_name_any_case(told, short))
        }
    }

    /// The names of `dir` and of each folder on its way, as
    /// `dir.ancestors()` gives them (`None` for a drive's root, which has
    /// none): each with its short one, read of the whole path at once.
    #[cfg(windows)]
    pub(super) fn on_the_way(dir: &Path) -> Vec<Option<Named>> {
        let short = crate::fs::win::short_path(dir)
            .filter(|short| short.components().count() == dir.components().count());
        let mut shorts = short.iter().flat_map(|short| short.ancestors());
        dir.ancestors()
            .map(|at| {
                let short = shorts.next().and_then(Path::file_name);
                Some(Named::new(at.file_name()?, short))
            })
            .collect()
    }

    /// The folder watched, and its name as the folder holding it tells it.
    pub(super) struct Watched {
        dir: PathBuf,
        name: Option<Named>,
    }

    impl Watched {
        /// `dir`, its name read as its watch starts.
        #[cfg(windows)]
        pub(super) fn of(dir: &Path) -> Self {
            let short = crate::fs::win::short_path(dir);
            Watched {
                dir: dir.to_path_buf(),
                name: dir
                    .file_name()
                    .map(|long| Named::new(long, short.as_deref().and_then(Path::file_name))),
            }
        }
    }

    /// What `res`, told by the watcher of the folder `folder`, says of it:
    /// all of it, from its own watch; from the folder holding it, only its
    /// own name going, as its own event, and what that watch lost (its
    /// overflow, its errors) as it maybe gone: renamed, for its listing to
    /// ask where it is.
    pub(super) fn told(
        res: notify::Result<notify::Event>,
        folder: &Watched,
    ) -> Option<notify::Result<notify::Event>> {
        let dir = folder.dir.as_path();
        let holding = match &res {
            Ok(ev) => ev.user_data(),
            Err(e) => e.user_data(),
        } == Some(HOLDING);
        if !holding {
            return Some(res);
        }
        let going = |kind| Some(Ok(notify::Event::new(kind).add_path(dir.to_path_buf())));
        match res {
            Ok(ev) if ev.need_rescan() => going(EventKind::Modify(ModifyKind::Name(
                notify::event::RenameMode::Any,
            ))),
            Ok(ev) if tells_going(&ev, folder) => going(ev.kind),
            Ok(_) => None,
            Err(_) => going(EventKind::Modify(ModifyKind::Name(
                notify::event::RenameMode::Any,
            ))),
        }
    }

    /// Whether `ev`, told by the folder holding `folder`, says it renamed,
    /// moved elsewhere or removed: by its name ([`Named::is`]).
    /// Its rename in case alone is told by both names.
    fn tells_going(ev: &notify::Event, folder: &Watched) -> bool {
        let (Some(holding), Some(name)) = (folder.dir.parent(), folder.name.as_ref()) else {
            return false;
        };
        matches!(
            ev.kind,
            EventKind::Modify(ModifyKind::Name(_)) | EventKind::Remove(_)
        ) && ev.paths.iter().any(|path| {
            path.parent() == Some(holding) && path.file_name().is_some_and(|told| name.is(told))
        })
    }

    #[cfg(test)]
    mod tests {
        use notify::event::{CreateKind, Flag, RemoveKind, RenameMode};

        use super::*;

        /// Of what the folder holding the one watched tells, only that
        /// one's name going, in any case, is told, as its own event, and
        /// what it lost as that one maybe gone: never what else it holds
        /// or its own going. What the folder's own watch tells is told as
        /// it is.
        #[test]
        fn the_folder_holding_tells_only_its_folder_going() {
            let holding = Path::new("C:\\Users\\someone");
            let dir = holding.join("downloads, été");
            let short = OsStr::new("DOWNLO~1");
            let watched = |dir: &Path| Watched {
                dir: dir.to_path_buf(),
                name: dir.file_name().map(|long| Named::new(long, Some(short))),
            };
            let folder = watched(&dir);
            let from_holding = |kind: EventKind, path: &Path| {
                told(
                    Ok(notify::Event::new(kind)
                        .add_path(path.to_path_buf())
                        .set_user_data(HOLDING)),
                    &folder,
                )
                .map(Result::unwrap)
            };
            let renamed = EventKind::Modify(ModifyKind::Name(RenameMode::From));
            let removed = EventKind::Remove(RemoveKind::Folder);
            let going = |kind: EventKind, named: &str| {
                from_holding(kind, &holding.join(named)).is_some_and(|ev| {
                    ev.kind == kind && ev.paths == [dir.clone()] && ev.user_data().is_none()
                })
            };
            assert!(going(renamed, "downloads, été"));
            assert!(going(removed, "Downloads, ÉTÉ"), "its name in another case");
            assert!(going(renamed, "downlo~1"), "its short name");
            assert!(from_holding(removed, &holding.join("DOWNLO~2")).is_none());
            assert!(going(
                EventKind::Modify(ModifyKind::Name(RenameMode::To)),
                "DOWNLOADS, été"
            ));
            assert!(from_holding(removed, &holding.join("downloads, ete")).is_none());
            assert!(from_holding(renamed, &holding.join("downloads")).is_none());
            for kind in [
                EventKind::Modify(ModifyKind::Any),
                EventKind::Create(CreateKind::Folder),
            ] {
                assert!(from_holding(kind, &dir).is_none(), "{kind:?}");
            }
            // The folder holding it going, of its name: its own going.
            let twin = holding.with_file_name("downloads, été");
            let gone = notify::Event::new(removed)
                .add_path(twin.clone())
                .set_user_data(HOLDING);
            assert!(told(Ok(gone), &watched(&twin.join("downloads, été"))).is_none());
            // What it lost may have been the folder's rename: told as
            // the folder maybe gone, never as what it holds changing.
            let lost = |res| {
                told(res, &folder).map(Result::unwrap).is_some_and(|ev| {
                    matches!(ev.kind, EventKind::Modify(ModifyKind::Name(_)))
                        && ev.paths == [dir.clone()]
                        && !ev.need_rescan()
                })
            };
            let overflowed = notify::Event::new(EventKind::Other)
                .set_flag(Flag::Rescan)
                .set_user_data(HOLDING);
            assert!(lost(Ok(overflowed)), "its overflow");
            let failed = notify::Error::generic("gone").set_user_data(HOLDING);
            assert!(lost(Err(failed)), "its errors");

            let own = notify::Event::new(EventKind::Other).set_flag(Flag::Rescan);
            assert!(told(Ok(own), &folder).is_some_and(|ev| ev.unwrap().need_rescan()));
            let own =
                notify::Event::new(EventKind::Modify(ModifyKind::Any)).add_path(dir.join("a"));
            assert!(told(Ok(own), &folder).is_some());
            assert!(told(Err(notify::Error::generic("own")), &folder).is_some_and(|e| e.is_err()));
        }
    }
}

/// The longest a burst of changes is let settle ([`Settled`], the table
/// of mounts followed): one that goes on (a test suite mounting, a
/// container starting again and again, a tool writing its file all the
/// while) is told at least this often, never held back while it lasts.
pub(crate) const SETTLED_WITHIN: Duration = Duration::from_secs(2);

/// Files a plugin reads, followed: their changes (never their reads:
/// notify reports a file opened, and a watcher that rescans on that
/// rescans forever on its own reads) are let settle, then `then` runs
/// once, on a thread of the watcher's own that ends when it is dropped, so
/// no shared worker waits. A burst (a disk bringing several partitions)
/// makes one call, one at least every [`SETTLED_WITHIN`] while it lasts.
/// Its watches are kept ([`KeptWatcher`]): let go of where a drive is to be
/// removed or a step of Skwir's moves a folder above one, then watched
/// again, which runs `then` too, as what changed meanwhile was not told.
pub struct Settled {
    watcher: KeptWatcher,
}

impl Settled {
    /// Watch nothing yet: `relevant` says which of an event's paths count,
    /// and `then` answers whether to go on (false once the app is gone).
    /// `None` when the system gives no watcher.
    pub fn start(
        name: &str,
        settle: Duration,
        relevant: impl Fn(&Path) -> bool + Send + 'static,
        then: impl Fn() -> bool + Send + 'static,
    ) -> Option<Self> {
        let (tx, rx) = crossbeam_channel::unbounded::<()>();
        let handler = move |event: notify::Result<notify::Event>| {
            // What was not told (a watch let go of, watched again; the
            // system's queue overflowed) may be anything.
            if event.is_ok_and(|event| {
                !matches!(event.kind, notify::EventKind::Access(_))
                    && (event.need_rescan() || event.paths.iter().any(|path| relevant(path)))
            }) {
                let _ = tx.send(());
            }
        };
        let watcher = KeptWatcher::new(handler, notify::Config::default()).ok()?;
        std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                while rx.recv().is_ok() {
                    let ceiling = std::time::Instant::now() + SETTLED_WITHIN;
                    while let Some(left) = ceiling.checked_duration_since(std::time::Instant::now())
                        && rx.recv_timeout(settle.min(left)).is_ok()
                    {}
                    if !then() {
                        return;
                    }
                    crate::scheduler::release_now();
                }
            })
            .ok()?;
        Some(Settled { watcher })
    }

    /// Follow `path` (what is in it, not below). Whether it is followed: one
    /// not there yet is not.
    pub fn watch(&mut self, path: &Path) -> bool {
        use notify::Watcher as _;
        self.watcher
            .watch(path, notify::RecursiveMode::NonRecursive)
            .is_ok()
    }

    /// Follow `path` no more.
    pub fn unwatch(&mut self, path: &Path) {
        use notify::Watcher as _;
        let _ = self.watcher.unwatch(path);
    }
}

/// Windows' watch of the folders above a folder (`watch_above`), under
/// Wine too.
#[cfg(all(test, windows))]
mod above_tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::*;

    fn told_moved(rx: &mpsc::Receiver<Changes>, within: Duration) -> bool {
        let deadline = Instant::now() + within;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            match rx.recv_timeout(left) {
                Ok(c) if c.moved => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
        }
        false
    }

    /// A folder above the one holding the folder watched, renamed or moved
    /// away, is told as that folder moved; a folder made or removed beside
    /// one on the way is not. Let go of with its volume, nothing is told;
    /// watched again, it is told to ask where the folder is.
    #[test]
    fn a_folder_above_moved_is_told_to_the_folder_below() {
        let root = tempfile::tempdir().unwrap();
        let above = root.path().join("it's above, été");
        let shown = above.join("between").join("shown");
        std::fs::create_dir_all(&shown).unwrap();
        let (tx, rx) = mpsc::channel();
        let tx = parking_lot::Mutex::new(tx);
        let _watch = watch_above(&shown, Duration::ZERO, &CancelToken::new(), move |c| {
            let _ = tx.lock().send(c);
        })
        .unwrap();

        std::fs::create_dir(root.path().join("beside")).unwrap();
        std::fs::remove_dir(root.path().join("beside")).unwrap();
        assert!(!told_moved(&rx, Duration::from_millis(500)), "beside");

        let renamed = root.path().join("renamed");
        std::fs::rename(&above, &renamed).unwrap();
        assert!(told_moved(&rx, Duration::from_secs(5)), "renamed");

        let volume = crate::fs::reach::volume_of(root.path()).expect("a volume");
        assert!(let_go_on(&volume, Duration::from_secs(5)), "let go of");
        std::fs::rename(&renamed, &above).unwrap();
        assert!(!told_moved(&rx, Duration::from_millis(500)), "let go of");
        watch_again_on(&volume);
        assert!(told_moved(&rx, Duration::from_secs(5)), "watched again");
    }

    /// Each folder on the way is known by its short name too, where its
    /// volume keeps one (Wine makes one up for a long name): what a
    /// change's record may hold in place of its long one.
    #[test]
    fn a_folder_on_the_way_is_known_by_its_short_name() {
        let root = tempfile::tempdir().unwrap();
        let shown = root.path().join("it's a long name, été").join("shown");
        std::fs::create_dir_all(&shown).unwrap();
        let short = crate::fs::win::short_path(&shown).expect("its short path");
        assert_eq!(short.components().count(), shown.components().count());
        let names = holding::on_the_way(&shown);
        assert_eq!(names.len(), shown.ancestors().count());
        for ((long, short), name) in shown.ancestors().zip(short.ancestors()).zip(&names) {
            let (Some(long), Some(short)) = (long.file_name(), short.file_name()) else {
                assert!(name.is_none(), "a root has no name");
                continue;
            };
            let name = name.as_ref().expect("named");
            assert!(name.is(long) && name.is(short), "{long:?} as {short:?}");
        }
        assert!(!names[1].as_ref().unwrap().is(std::ffi::OsStr::new("shown")));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    const SOON: Duration = Duration::from_secs(5);

    fn watched(dir: &Path) -> (WatchHandle, mpsc::Receiver<Changes>) {
        let (tx, rx) = mpsc::channel();
        let tx = parking_lot::Mutex::new(tx);
        let handle = watch(
            dir,
            Duration::from_millis(10),
            &CancelToken::new(),
            move |c| {
                let _ = tx.lock().send(c);
            },
        )
        .unwrap();
        (handle, rx)
    }

    fn told(rx: &mpsc::Receiver<Changes>, name: &str) -> bool {
        let deadline = std::time::Instant::now() + SOON;
        while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
            match rx.recv_timeout(left) {
                Ok(c) if c.names.contains(std::ffi::OsStr::new(name)) => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
        }
        false
    }

    /// More folders than the system gives a user inotify instances (128 by
    /// default) are all followed: they share one.
    #[test]
    fn many_folders_are_followed_at_once() {
        let root = tempfile::tempdir().unwrap();
        let watches: Vec<_> = (0..300)
            .map(|i| {
                let dir = root.path().join(format!("d{i}"));
                std::fs::create_dir(&dir).unwrap();
                let (handle, rx) = watched(&dir);
                (dir, handle, rx)
            })
            .collect();
        for (dir, _, _) in &watches {
            std::fs::write(dir.join("new"), b"").unwrap();
        }
        for (dir, _, rx) in &watches {
            assert!(told(rx, "new"), "{} was not followed", dir.display());
        }
    }

    /// A burst that goes on (a file written all the while) is told at
    /// least every `SETTLED_WITHIN`, never held back while it lasts.
    #[test]
    fn a_burst_that_goes_on_is_told_while_it_lasts() {
        let root = tempfile::tempdir().unwrap();
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut settled = Settled::start(
            "skwir-test-settled",
            Duration::from_millis(300),
            |_| true,
            move || tx.send(()).is_ok(),
        )
        .unwrap();
        assert!(settled.watch(root.path()));
        let began = std::time::Instant::now();
        let mut told = false;
        while !told && began.elapsed() < SETTLED_WITHIN * 3 {
            std::fs::write(
                root.path().join("it's a log"),
                format!("{:?}", began.elapsed()),
            )
            .unwrap();
            told = rx.recv_timeout(Duration::from_millis(100)).is_ok();
        }
        assert!(told, "told while the burst went on");
        assert!(
            began.elapsed() >= Duration::from_millis(300),
            "it settled first"
        );
    }

    /// Two watches of one folder share its descriptor: either let go, the
    /// other still follows it; both let go, it can be watched again.
    #[test]
    fn a_folder_watched_twice_is_followed_until_both_let_go() {
        let root = tempfile::tempdir().unwrap();
        let (first, first_rx) = watched(root.path());
        let (second, second_rx) = watched(root.path());
        std::fs::write(root.path().join("a"), b"").unwrap();
        assert!(told(&first_rx, "a"));
        assert!(told(&second_rx, "a"));
        drop(first);
        std::fs::write(root.path().join("b"), b"").unwrap();
        assert!(told(&second_rx, "b"));
        drop(second);
        let (_again, again_rx) = watched(root.path());
        std::fs::write(root.path().join("c"), b"").unwrap();
        assert!(told(&again_rx, "c"));
    }

    /// A file only written to (a download) is told once a second, not at
    /// each window, as being written (ADR-135); closed, it is told at once,
    /// written no more.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_only_written_to_waits_and_its_close_is_told_at_once() {
        use std::io::Write as _;
        use std::time::Instant;
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let root = tempfile::tempdir_in(&base).unwrap();
        let mut file = std::fs::File::create(root.path().join("growing.part")).unwrap();
        let (_handle, rx) = watched(root.path());
        let named = |c: &Changes| c.names.contains(std::ffi::OsStr::new("growing.part"));
        let started = Instant::now();
        for _ in 0..10 {
            file.write_all(b"x").unwrap();
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut told = 0;
        let mut writing = 0;
        while let Some(left) =
            (started + Duration::from_millis(1300)).checked_duration_since(Instant::now())
        {
            match rx.recv_timeout(left) {
                Ok(c) if named(&c) => {
                    told += 1;
                    writing +=
                        usize::from(c.writing.contains(std::ffi::OsStr::new("growing.part")));
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        assert!(told <= 2, "told {told} times in a second of writes");
        // Told a second after the watcher's thread read the first write:
        // a thread started late (a loaded machine) tells it later, which
        // must come before the close, or what it says of the file then is
        // not what this test asks of the close's.
        if told == 0 {
            while let Ok(c) = rx.recv_timeout(SOON) {
                if named(&c) {
                    told += 1;
                    writing +=
                        usize::from(c.writing.contains(std::ffi::OsStr::new("growing.part")));
                    break;
                }
            }
        }
        assert!(told > 0, "its writes told");
        assert_eq!(writing, told, "told as being written");
        let closed = Instant::now();
        drop(file);
        let deadline = closed + SOON;
        let mut seen = None;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            match rx.recv_timeout(left) {
                Ok(c) if named(&c) => {
                    assert!(c.writing.is_empty(), "closed: written no more");
                    seen = Some(closed.elapsed());
                    break;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        let seen = seen.expect("its close is told");
        assert!(seen < WRITTEN_WINDOW, "told {seen:?} after its close");
    }

    /// A folder of its own on the home filesystem (nanosecond times, and
    /// not a tmpfs).
    fn home_dir() -> tempfile::TempDir {
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        tempfile::tempdir_in(&base).unwrap()
    }

    /// Waits until `name` is told written no more, after it was told at
    /// all: how long after `since`.
    fn told_written_no_more(
        rx: &mpsc::Receiver<Changes>,
        name: &str,
        since: std::time::Instant,
    ) -> Duration {
        let name = std::ffi::OsStr::new(name);
        let deadline = since + SOON;
        while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
            match rx.recv_timeout(left) {
                Ok(c) if c.names.contains(name) && !c.writing.contains(name) => {
                    return since.elapsed();
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        panic!("{} still told as being written", name.display());
    }

    /// A modification time given alone is no write, though inotify tells
    /// it as one (`IN_MODIFY`), and nothing is closed after it that wrote:
    /// given through a descriptor opened to read (`File::set_modified`, as
    /// a writer putting a file's time back did) or by its path
    /// (`utimensat`, as a copy gives its time), the name is told written
    /// no more within `QUIET` and a half.
    #[test]
    fn a_time_given_alone_is_written_no_more() {
        let root = home_dir();
        let by_descriptor = root.path().join("l'été (put back).jpg");
        let by_path = root.path().join("l'été (touched).jpg");
        for path in [&by_descriptor, &by_path] {
            std::fs::write(path, b"written and closed").unwrap();
        }
        let (_handle, rx) = watched(root.path());
        let past = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        let since = std::time::Instant::now();
        std::fs::File::open(&by_descriptor)
            .unwrap()
            .set_modified(past)
            .unwrap();
        let took = told_written_no_more(&rx, "l'été (put back).jpg", since);
        assert!(took < QUIET + QUIET / 2, "told {took:?} after");

        let since = std::time::Instant::now();
        let omit = rustix::fs::Timespec {
            tv_sec: 0,
            tv_nsec: rustix::fs::UTIME_OMIT,
        };
        rustix::fs::utimensat(
            rustix::fs::CWD,
            &by_path,
            &rustix::fs::Timestamps {
                last_access: omit,
                last_modification: rustix::fs::Timespec {
                    tv_sec: 1_700_000_000,
                    tv_nsec: 0,
                },
            },
            rustix::fs::AtFlags::empty(),
        )
        .unwrap();
        let took = told_written_no_more(&rx, "l'été (touched).jpg", since);
        assert!(took < QUIET + QUIET / 2, "told {took:?} after");
    }

    /// A file written to all along stays told as being written past
    /// `QUIET`: only a quiet `QUIET` long ends it.
    #[test]
    fn a_file_written_all_along_is_written_still_past_quiet() {
        use std::io::Write as _;
        let root = home_dir();
        let name = std::ffi::OsStr::new("it's coming.part");
        let mut file = std::fs::File::create(root.path().join(name)).unwrap();
        let (_handle, rx) = watched(root.path());
        let until = std::time::Instant::now() + QUIET + Duration::from_millis(800);
        let mut told = 0;
        while std::time::Instant::now() < until {
            file.write_all(b"x").unwrap();
            while let Ok(c) = rx.recv_timeout(Duration::from_millis(150)) {
                if c.names.contains(name) {
                    told += 1;
                    assert!(
                        c.writing.contains(name),
                        "told written no more as it is written"
                    );
                }
            }
        }
        assert!(told > 0, "told as it is written");
    }

    /// A name another file took (a file renamed onto it) is not the file
    /// written there before: told written no more at once, though the
    /// file that was there is open still.
    #[test]
    fn a_name_another_file_took_is_written_no_more() {
        use std::io::Write as _;
        let root = home_dir();
        let target = root.path().join("notes (Noël).txt");
        let beside = root.path().join(".notes (Noël).txt.new");
        let mut writer = std::fs::File::create(&target).unwrap();
        let (_handle, rx) = watched(root.path());
        writer.write_all(b"being written").unwrap();
        let named = std::ffi::OsStr::new("notes (Noël).txt");
        let deadline = std::time::Instant::now() + SOON;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let c = rx.recv_timeout(left).expect("told as being written");
            if c.names.contains(named) {
                assert!(c.writing.contains(named));
                break;
            }
        }
        // Written again just before: not quiet before `QUIET` from now.
        std::fs::write(&beside, b"in its place").unwrap();
        writer.write_all(b", still").unwrap();
        let since = std::time::Instant::now();
        std::fs::rename(&beside, &target).unwrap();
        let took = told_written_no_more(&rx, "notes (Noël).txt", since);
        assert!(took < QUIET / 2, "told {took:?} after the rename");
        drop(writer);
    }

    fn watched_above(dir: &Path) -> (WatchHandle, mpsc::Receiver<Changes>) {
        let (tx, rx) = mpsc::channel();
        let tx = parking_lot::Mutex::new(tx);
        let handle = watch_above(
            dir,
            Duration::from_millis(10),
            &CancelToken::new(),
            move |c| {
                let _ = tx.lock().send(c);
            },
        )
        .unwrap();
        (handle, rx)
    }

    fn told_moved(rx: &mpsc::Receiver<Changes>) -> bool {
        let deadline = std::time::Instant::now() + SOON;
        while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
            match rx.recv_timeout(left) {
                Ok(c) if c.moved => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
        }
        false
    }

    /// A folder above one watched that is renamed, or moved elsewhere, is
    /// told as the folder below moving; what a folder above holds is not
    /// told. A folder both watched and above another keeps both watches,
    /// the one let go of first whichever.
    #[test]
    fn a_folder_above_moved_is_told_to_the_folder_below() {
        let root = tempfile::tempdir().unwrap();
        let above = root.path().join("it's above, été");
        let shown = above.join("between").join("shown");
        std::fs::create_dir_all(&shown).unwrap();
        let (watch, rx) = watched(&above);
        let (_above, above_rx) = watched_above(&shown);
        std::fs::write(above.join("a file"), b"").unwrap();
        assert!(told(&rx, "a file"), "the folder watched still is");
        assert!(
            above_rx.recv_timeout(Duration::from_millis(300)).is_err(),
            "what a folder above holds is not told"
        );
        drop(watch);
        let renamed = root.path().join("renamed");
        std::fs::rename(&above, &renamed).unwrap();
        assert!(told_moved(&above_rx), "renamed");
        let elsewhere = root.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        std::fs::rename(renamed.join("between"), elsewhere.join("between")).unwrap();
        assert!(told_moved(&above_rx), "moved elsewhere");
    }

    #[test]
    fn a_folder_removed_says_so_once() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("gone");
        std::fs::create_dir(&dir).unwrap();
        let (_handle, rx) = watched(&dir);
        std::fs::remove_dir(&dir).unwrap();
        let deadline = std::time::Instant::now() + SOON;
        let mut deleted = false;
        while !deleted && std::time::Instant::now() < deadline {
            if let Ok(c) = rx.recv_timeout(Duration::from_millis(100)) {
                deleted = c.deleted;
            }
        }
        assert!(deleted);
        assert!(
            rx.recv_timeout(Duration::from_millis(200)).is_err(),
            "nothing more is told of a folder gone"
        );
    }
}
