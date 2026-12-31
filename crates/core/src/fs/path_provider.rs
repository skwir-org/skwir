//! The `path` scheme: stream a directory, stat lazily, watch for changes.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crossbeam_channel::Receiver;
use parking_lot::{Mutex, RwLock};

use crate::cancel::CancelToken;
use crate::entry::{Entry, EntryId, EntryKind, FileId};
use crate::hashing;
use crate::location::{
    EventSink, ListingEvent, Location, LocationProvider, Needs, OpenContext, OpenLocation,
    PATH_SCHEME,
};
use crate::scheduler::{Lane, Priority};

use super::beneath::Beneath;
use super::dir::Dir;
use super::stat::{Stated, stat_entry_as};
use super::watch;

/// Provider for filesystem paths.
#[derive(Debug, Default)]
pub struct PathProvider;

impl LocationProvider for PathProvider {
    fn scheme(&self) -> &str {
        PATH_SCHEME
    }

    fn open(&self, location: &Location, ctx: OpenContext) -> anyhow::Result<Arc<dyn OpenLocation>> {
        let path = location
            .path()
            .ok_or_else(|| {
                anyhow::Error::new(crate::words!(
                    fs_not_a_path = "not a path: { $location }",
                    location = location.to_string(),
                    note = "Said to an agent or a script: what was given to open as a folder is no path (an address, as written)."
                ))
            })?;
        // Never the process's working folder: a relative path is its
        // caller's to read from the folder it was typed in
        // (`App::navigate`).
        let path = crate::os_path::absolute(&path)?.to_path_buf();
        Ok(PathLocation::open(location.clone(), path, ctx))
    }

    /// Words search a folder and its subfolders.
    fn searchable(&self, _location: &Location) -> bool {
        true
    }
}

struct Shared {
    /// Where the directory is now: it follows the directory when it moves.
    dir: RwLock<PathBuf>,
    /// Where the system resolves it (a link on the way followed, a name
    /// as its volume keeps it): as it was opened, then where it was
    /// followed to ([`Shared::follow_self`]). The volume it holds, a read
    /// of it too (`Held`); what a plan of Skwir's spelling it so tells
    /// ([`told_moved`]).
    at: RwLock<PathBuf>,
    /// When it was opened: what a Recycle Bin's records say was put there
    /// since may be it ([`recycled_from`]).
    #[cfg(any(windows, all(test, target_os = "linux")))]
    opened_at: std::time::SystemTime,
    /// The directory, held open or opened for each read: names are
    /// stat-ed relative to it.
    folder: RwLock<Folder>,
    /// The folder's own file: with each name, what its entries are told
    /// apart by (`EntryId::in_folder`); its device, theirs until stat-ed.
    id: FileId,
    names: Mutex<Names>,
    /// Every name of the folder is in `names`: a batch can ask them.
    listed: std::sync::atomic::AtomicBool,
    /// Never sent on directly: through [`Shared::send`], which refuses
    /// once it is lost (and by [`Shared::lose`], under the same lock).
    tx: EventSink,
    ctx: OpenContext,
    watcher: Mutex<Option<watch::WatchHandle>>,
    /// The watch of the folders above it, for their moves
    /// (`watch::watch_above`).
    above: Mutex<Option<watch::WatchHandle>>,
    /// Gone from where it was while a step of a plan of Skwir's that may
    /// say where it went ran: asked again once a step ends
    /// ([`Shared::waits_for_a_plan`]).
    waiting: std::sync::atomic::AtomicBool,
    /// Where its work runs: its remote's lane, told by the folder's path or
    /// its device once opened (ADR-077), the shared one on this machine.
    lane: Lane,
    /// Changes the watcher told and not applied yet, and whether a worker
    /// applies them: a worker at a time, changes told meanwhile taken as
    /// one when it is done with the ones before.
    changes: Mutex<(Option<watch::Changes>, bool)>,
    /// The names the watcher last said another program writes still
    /// (ADR-135, `keys::WRITING`): what a stat of them made since (a row
    /// hydrated) is marked with too, and what a rescan, which says nothing
    /// of it, tells again unmarked.
    writing: Mutex<std::collections::HashSet<std::ffi::OsString>>,
    /// Where its listing keeps it: let go of from there once lost
    /// ([`Shared::lose`]), so a refresh opens the folder again from its
    /// path rather than list a directory that is gone.
    slot: std::sync::Weak<Mutex<Option<Arc<Shared>>>>,
    /// How its listing opens it: what was asked of it once handed on
    /// ([`Shared::hand_over`]) is asked of the folder its listing opens
    /// after it.
    opening: std::sync::Weak<Mutex<Opening>>,
    /// Counts the stats made of its entries: each takes the next
    /// ([`Shared::ticket`]) just before it reads, so of two stats of one
    /// entry the one begun later has the higher (`Names::newest`).
    tickets: super::Tickets,
    /// How many times where it is was asked again since it was last
    /// watched where it is shown (`Shared::ask_again`; 0: it is).
    #[cfg(not(target_os = "linux"))]
    adrift: std::sync::atomic::AtomicU32,
    /// How many times it was opened from its path for a read: what the
    /// tests count.
    #[cfg(test)]
    opens: std::sync::atomic::AtomicUsize,
    /// Called as a listing is about to read the folder (`None`), then with
    /// the first name it read (its first names read with it): where a test
    /// holds it while names move.
    #[cfg(test)]
    listing_at: Mutex<Option<ListingAt>>,
    /// Called as a hydration has stat-ed its batch, before what it found is
    /// applied: where a test holds it, as a slow server would.
    #[cfg(test)]
    hydration_at: Mutex<Option<Box<dyn FnMut() + Send>>>,
    /// Called as a folder gone has looked whether a step of a plan of
    /// Skwir's that may say where it went runs, before it looks at what one
    /// said: where a test ends a plan ([`Shared::waits_for_a_plan`]).
    #[cfg(test)]
    between_looks: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// Whether it was lost, and how: [`LISTED`] not, [`HANDED_ON`],
    /// [`TRASHED`] (followed still), [`LOST_MISSING`] or [`LOST_LEFT`] (its
    /// volume let go of, which a deletion told after does not say over).
    /// Changed only under the names' lock, which every event it sends is
    /// sent under ([`Shared::send`]): nothing it sends reaches its listing
    /// once lost.
    lost: std::sync::atomic::AtomicU8,
    /// Where a plan of Skwir's said it went, or that it was put in the
    /// trash, it or a folder above it ([`told_moved`]): asked first where
    /// it is next, by its identity.
    plan_said: Mutex<Option<PlanSaid>>,
    /// Let go of by a step of Skwir's while it held its folder
    /// ([`SteppedAway`]): held again once it is read where it is now
    /// ([`Shared::hold_again`]).
    rehold: std::sync::atomic::AtomicBool,
    /// Let go of by a step of Skwir's, or opened below a folder one let go
    /// of ([`SteppedAway`]): what changed meanwhile was not read, so it is
    /// read again once no step lets go of it ([`read_again`]).
    to_read_again: std::sync::atomic::AtomicBool,
    /// Where it is shown and where its system resolves it, counted among
    /// the folders listed ([`LISTINGS`]) while it lives.
    counted: Counted,
}

/// What a plan of Skwir's said of a folder listed, or of a folder above it
/// ([`told_moved`]).
enum PlanSaid {
    /// Renamed or swapped: where it is now, if it is still the folder.
    At(PathBuf),
    /// Moved, or brought back from a trash: where it is now, the folder
    /// itself, or, moved to another volume or brought back from a trash on
    /// another filesystem (copied, then deleted where it was), the folder
    /// the plan made of it there.
    Moved(PathBuf),
    /// Put in the trash.
    Trashed,
}

/// The folders listed now, each told what a plan of Skwir's did to it or
/// to a folder above it ([`told_moved`]); let go of as each is.
static LISTED_NOW: Mutex<Vec<std::sync::Weak<Shared>>> = Mutex::new(Vec::new());

/// The executors whose plans [`told_moved`] tells of: a folder gone from
/// where it was waits while one of them runs a step that may say where it
/// went ([`Shared::waits_for_a_plan`]).
static EXECUTORS: Mutex<Vec<std::sync::Weak<crate::op::Executor>>> = Mutex::new(Vec::new());

/// Follow what `executor`'s plans move, each step as it lands
/// (`Executor::follow_steps`): the folders listed told ([`told_moved`]),
/// and each folder that waits for a step asked again as one ends
/// ([`step_ended`]). Once, by `App::new`.
pub(crate) fn follow_plans_of(executor: &Arc<crate::op::Executor>) {
    {
        let mut executors = EXECUTORS.lock();
        executors.retain(|executor| executor.strong_count() > 0);
        executors.push(Arc::downgrade(executor));
    }
    executor.follow_steps(Arc::new(follow_run));
}

/// What follows one run's steps (`Executor::follow_steps`): what is held
/// at or below a folder a step moves or removes let go of before it
/// applies, where that is refused otherwise ([`SteppedAway`], Windows),
/// and taken up again as it lands or ends; each step that landed told to
/// the folders listed ([`told_moved`]), the folder holding what it moved
/// resolved once a run (a plan moving many files from one folder asks it
/// once), and the folders it worked in ([`WorkedIn`]); each step's end asks again the folders that waited for it
/// ([`step_ended`]).
fn follow_run() -> Box<dyn Fn(crate::op::Stepped<'_>)> {
    use crate::op::Stepped;
    let resolved = Resolved::default();
    let away: std::cell::RefCell<Option<SteppedAway>> = std::cell::RefCell::default();
    let worked_in = std::cell::RefCell::new(WorkedIn::default());
    Box::new(move |stepped| match stepped {
        Stepped::Applying(change) => {
            worked_in.borrow_mut().tell_when_due();
            // A step before that told no end (none does): taken up first.
            drop(away.borrow_mut().take());
            if LETS_GO.load(Ordering::Relaxed) {
                *away.borrow_mut() = SteppedAway::let_go(change, |holding| resolved.of(holding));
            }
        }
        Stepped::Landed(change) => {
            let mut away = away.borrow_mut().take();
            if let Some(away) = &mut away {
                away.watch_again(change, |holding| resolved.of(holding));
                away.end();
            }
            told_moved(std::slice::from_ref(change), |holding| resolved.of(holding));
            let mut worked_in = worked_in.borrow_mut();
            worked_in.note(change);
            worked_in.tell_when_due();
            // Its listings read again.
            drop(away);
        }
        Stepped::Ended => {
            // Failed or cancelled: taken up again where it was.
            drop(away.borrow_mut().take());
            step_ended();
        }
    })
}

/// Where the system resolves each folder holding what a run's steps move
/// (a link on the way followed), asked once a folder a run.
#[derive(Default)]
struct Resolved(std::cell::RefCell<hashing::Map<PathBuf, Option<PathBuf>>>);

impl Resolved {
    fn of(&self, holding: &Path) -> Option<PathBuf> {
        if let Some(known) = self.0.borrow().get(holding) {
            return known.clone();
        }
        let found = crate::os_path::canonical(holding).ok();
        self.0
            .borrow_mut()
            .insert(holding.to_path_buf(), found.clone());
        found
    }
}

/// Whether what is held at or below a folder is let go of before a step
/// of Skwir's renames, moves, swaps, puts in a trash or removes it
/// ([`SteppedAway`]): Windows refuses that while anything below the folder
/// is open, whatever the handle shares, and its watches and the folders
/// listings hold are open (ADR-149, amended 2026-12-15). Linux's inotify
/// and a Mac's `FSEvents` hold nothing, and a folder held there blocks
/// nothing: off there, unless a test asks ([`let_go_before_steps`]).
static LETS_GO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(cfg!(windows));

/// For tests on any system: what is held at or below a folder a step of
/// Skwir's moves or removes is let go of first, as on Windows
/// ([`SteppedAway`]). Process-wide: in core's own tests, it refuses in a
/// process other tests share (`locale::alone_in_process`).
#[doc(hidden)]
pub fn let_go_before_steps() {
    crate::locale::alone_in_process("whether steps let go of the folders they move");
    LETS_GO.store(true, Ordering::Relaxed);
}

/// The folders steps of Skwir's let go of now ([`SteppedAway`]), by the
/// step's own number, each as its system compares names: a listing at or
/// below one reads nothing and holds nothing until it is taken up again
/// (`Shared::letting_go`), one opened meanwhile too.
static AWAY: Mutex<Vec<(u64, Vec<PathBuf>)>> = Mutex::new(Vec::new());
/// How many are in [`AWAY`], read without its lock: no step lets go of
/// anything most of the time, and each read of a folder asks.
static AWAY_NOW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Numbers the steps that let go ([`AWAY`]).
static AWAY_NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Whether one of `spellings` (each as its system compares names) is at
/// or below a folder a step of Skwir's lets go of now ([`AWAY`]): one
/// load while none is. From memory.
fn stepped_away(spellings: &[PathBuf]) -> bool {
    if AWAY_NOW.load(Ordering::Acquire) == 0 {
        return false;
    }
    AWAY.lock().iter().any(|(_, folders)| {
        spellings
            .iter()
            .any(|path| folders.iter().any(|folder| path.starts_with(folder)))
    })
}

/// Where each folder listed is shown and where its system resolves it
/// ([`Shared::dir`], [`Shared::at`]), as its system compares names, each
/// counted at it and every folder above it ([`Counted`]): whether a step
/// of Skwir's must let go of a listing at or below what it moves is one
/// look ([`SteppedAway::let_go`]).
static LISTINGS: std::sync::LazyLock<Mutex<Beneath>> = std::sync::LazyLock::new(Mutex::default);

/// A folder listed's spellings counted among [`LISTINGS`] while it lives,
/// moved with it: where it is shown first, then where its system resolves
/// it where that differs, each as its system compares names.
struct Counted(RwLock<Vec<PathBuf>>);

impl Counted {
    fn new(dir: &Path, at: &Path) -> Self {
        let spellings = spellings(dir, at);
        let mut listed = LISTINGS.lock();
        for spelling in &spellings {
            listed.add(spelling);
        }
        Counted(RwLock::new(spellings))
    }

    /// It is shown at `dir` now, which its system resolves as `at`.
    fn moved(&self, dir: &Path, at: &Path) {
        let now = spellings(dir, at);
        let mut spellings = self.0.write();
        let mut listed = LISTINGS.lock();
        for spelling in spellings.iter() {
            listed.remove(spelling);
        }
        for spelling in &now {
            listed.add(spelling);
        }
        *spellings = now;
    }

    /// Where it is shown, as its system compares names.
    fn shown(&self) -> PathBuf {
        self.0.read().first().cloned().unwrap_or_default()
    }

    /// Whether it is at or below one of `folders` (compared already).
    fn below_any(&self, folders: &[PathBuf]) -> bool {
        self.0
            .read()
            .iter()
            .any(|path| folders.iter().any(|folder| path.starts_with(folder)))
    }

    /// Whether a step of Skwir's lets go of it now ([`AWAY`]).
    fn stepped_away(&self) -> bool {
        AWAY_NOW.load(Ordering::Acquire) != 0 && stepped_away(&self.0.read())
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        let spellings = std::mem::take(self.0.get_mut());
        let mut listed = LISTINGS.lock();
        for spelling in &spellings {
            listed.remove(spelling);
        }
    }
}

/// `dir`, then `at` where it differs, each as its system compares names.
fn spellings(dir: &Path, at: &Path) -> Vec<PathBuf> {
    let dir = crate::os_path::as_compared(dir).into_owned();
    let at = crate::os_path::as_compared(at).into_owned();
    if dir == at { vec![dir] } else { vec![dir, at] }
}

/// Whether anything of Skwir's holds, lists or watches a folder at or
/// below `folder` (as its system compares names): a listing
/// ([`LISTINGS`]), a folder held ([`HELD`]), a watch of any kind
/// (`watch::any_below`). Three looks.
fn kept_at_or_below(folder: &Path) -> bool {
    LISTINGS.lock().holds(folder) || HELD.lock().holds(folder) || watch::any_below(folder)
}

/// How many steps let go of something below what they move: what a test
/// of a plan that should let go of nothing counts.
#[cfg(test)]
static LET_GO_OF: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// What a step of a plan of Skwir's let go of before it renamed, moved,
/// swapped, put in a trash or removed a folder (ADR-149, amended
/// 2026-12-15): Windows refuses that while anything below the folder is
/// open, whatever the handle shares. Before it applies, every watch at or
/// below the folder ends (`watch::let_go_below`, which a watch made there
/// meanwhile waits for), and every listing there holds nothing, reading
/// nothing (`Shared::letting_go`), so no read opens it meanwhile; the step
/// waits until the system closed them all, [`crate::op::LET_GO_WITHIN`]
/// at most, as Eject does (ADR-149, 16), then fails as it would where one
/// is slower. Once it landed, each watch is watched again where the step
/// put its folder, told that its folder went where it was removed or put
/// in a trash ([`SteppedAway::watch_again`]); ended otherwise (failed,
/// cancelled), where it was, as it is dropped; each listing there is read
/// again, held again where it was held, where it is now ([`read_again`],
/// `Shared::hold_again`). What a step moves is never read to tell a folder
/// from a file: each is looked up, as the plan spells it and as its system
/// resolves the folder holding it (asked once a folder a run), in what
/// counts the listings, the folders held and the watches at and above
/// each folder ([`kept_at_or_below`]), a look each; where none is, it lets
/// go of nothing, marks nothing and reads nothing again: a plan of many
/// files in a folder not shown costs that look a step. A folder first
/// opened below what a step moves just as that look found nothing (a
/// listing begun, a watch started) may hold it as the step applies, which
/// then fails as it did before Skwir let go: a race accepted, as a look
/// that waited for every opening would cost each step more.
struct SteppedAway {
    /// Its number among [`AWAY`].
    away: u64,
    /// What takes its watches up again (`watch::take_up_below`); none on
    /// Linux, whose watches hold nothing.
    watches: Option<u64>,
}

impl SteppedAway {
    /// Let go of what is held at or below what `change` moves or removes:
    /// on the run's thread, before the step applies, waiting for the system
    /// to close it, [`crate::op::LET_GO_WITHIN`] at most. `None` for a
    /// change that moves nothing (a copy, a folder made), or where nothing
    /// is at or below what it moves ([`kept_at_or_below`], a look a
    /// spelling); linear in the folders listed and the watches otherwise.
    fn let_go(
        change: &crate::op::Change,
        resolve: impl Fn(&Path) -> Option<PathBuf>,
    ) -> Option<Self> {
        use crate::op::Change;
        let moved: Vec<&Path> = match change {
            Change::Rename { from, .. } | Change::Move { from, .. } => vec![from],
            Change::Swap { a, b } => vec![a, b],
            Change::Trash { path } | Change::Delete { path } | Change::Remove { path } => {
                vec![path]
            }
            _ => return None,
        };
        // As the plan spells it, and through no link: a folder shown
        // through one, held where its system resolves it, is let go of too.
        let mut compared: Vec<PathBuf> = Vec::with_capacity(moved.len() * 2);
        for path in moved {
            compared.push(crate::os_path::as_compared(path).into_owned());
            if let (Some(holding), Some(name)) = (path.parent(), path.file_name())
                && let Some(holding) = resolve(holding)
            {
                let resolved = crate::os_path::as_compared(&holding.join(name)).into_owned();
                if !compared.contains(&resolved) {
                    compared.push(resolved);
                }
            }
        }
        if !compared.iter().any(|folder| kept_at_or_below(folder)) {
            return None;
        }
        #[cfg(test)]
        LET_GO_OF.fetch_add(1, Ordering::Relaxed);
        let deadline = std::time::Instant::now() + crate::op::LET_GO_WITHIN;
        // Marked first, then the listings looked at: one opened meanwhile
        // finds the mark once it is listed (`open_folder`).
        let away = AWAY_NEXT.fetch_add(1, Ordering::Relaxed);
        {
            let mut marked = AWAY.lock();
            marked.push((away, compared.clone()));
            AWAY_NOW.store(marked.len(), Ordering::Release);
        }
        let mut folders = compared.clone();
        for shared in listed_now() {
            if !shared.counted.below_any(&compared) {
                continue;
            }
            shared.let_go_for_a_step();
            // Its watch is of where it is shown, which may be through a
            // link into what moves.
            let shown = shared.counted.shown();
            if !folders.iter().any(|folder| shown.starts_with(folder)) {
                folders.push(shown);
            }
        }
        // What it moves or removes, as the plan spells it and as its system
        // resolves the folder holding it, and where each listing let go of
        // is shown.
        let (watches, unwatched) = watch::let_go_below(&folders, deadline);
        // Its watches let go of, the listings' folders, each closed by the
        // last read that holds it.
        let unheld = wait_let_go_below(&compared, deadline);
        if !(unwatched && unheld) {
            tracing::warn!(
                unwatched,
                unheld,
                "what Skwir holds below a folder a step moves was not let go of in time"
            );
        }
        Some(SteppedAway { away, watches })
    }

    /// Watch again what it let go of once its step landed (`change`), each
    /// where its folder is now: where it was while it is there still (the
    /// step moved only what was beside it, or failed partway); where the
    /// step put it once gone from there, told that its folder went where
    /// the step removed it or put it in a trash. A swap puts another
    /// folder where each was: each is where the swap put it. A step that
    /// did not land takes them up where they were, as this is dropped.
    /// Before the listings it let go of read again ([`read_again`]), and
    /// before the step is told to the folders listed
    /// ([`told_moved`]): a listing that follows its folder there watches it
    /// where it is, never below a folder let go of still (where the watch
    /// it makes would wait, and be moved with them). One look at each
    /// folder let go of, on the run's thread.
    fn watch_again(
        &mut self,
        change: &crate::op::Change,
        resolve: impl Fn(&Path) -> Option<PathBuf>,
    ) {
        let Some(watches) = self.watches.take() else {
            return;
        };
        let swapped = matches!(change, crate::op::Change::Swap { .. });
        let moved = Moved::of(
            std::slice::from_ref(change),
            crate::os_path::as_compared,
            resolve,
        );
        watch::take_up_below(watches, |dir| {
            if !swapped && is_folder(dir) {
                return Some(dir.to_path_buf());
            }
            match moved.said_of(&[dir.to_path_buf()], crate::os_path::as_compared) {
                Some(PlanSaid::At(now) | PlanSaid::Moved(now)) => Some(now),
                Some(PlanSaid::Trashed) => None,
                // Removed, or not there by the name it was watched by (a
                // link into what moved): gone, for its owner to ask where.
                None if !is_folder(dir) => None,
                None => Some(dir.to_path_buf()),
            }
        });
    }

    /// Its mark taken out ([`AWAY`]): the listings it let go of may read
    /// again, before what the step said of where it went is applied
    /// ([`told_moved`]).
    fn end(&self) {
        let mut marked = AWAY.lock();
        marked.retain(|(id, _)| *id != self.away);
        AWAY_NOW.store(marked.len(), Ordering::Release);
    }
}

impl Drop for SteppedAway {
    /// Whatever ends it (its step landed, failed, was cancelled, or its
    /// run went): its watches not taken up yet are taken up where they
    /// were, its mark taken out, and its listings read again
    /// ([`read_again`]).
    fn drop(&mut self) {
        if let Some(watches) = self.watches.take() {
            watch::take_up_below(watches, |dir| Some(dir.to_path_buf()));
        }
        self.end();
        read_again();
    }
}

/// The listings a step of Skwir's let go of ([`SteppedAway`]), or opened
/// below a folder one let go of, read again once no step lets go of them
/// any more: each told a rescan, as what changed meanwhile was not read,
/// and held again where it was held once it is read where it is now
/// (`Shared::hold_again`). Linear in the folders listed.
fn read_again() {
    for shared in listed_now() {
        if shared.to_read_again.load(Ordering::Acquire)
            && !shared.letting_go()
            && shared.to_read_again.swap(false, Ordering::AcqRel)
        {
            shared.changed(watch::Changes {
                rescan: true,
                ..watch::Changes::default()
            });
        }
    }
}

/// The executors [`follow_plans_of`] was given, still there.
fn executors() -> Vec<Arc<crate::op::Executor>> {
    EXECUTORS
        .lock()
        .iter()
        .filter_map(std::sync::Weak::upgrade)
        .collect()
}

/// The folders listed now, still there.
fn listed_now() -> Vec<Arc<Shared>> {
    LISTED_NOW
        .lock()
        .iter()
        .filter_map(std::sync::Weak::upgrade)
        .collect()
}

/// A step of a plan of Skwir's ended, whatever it did (nothing: failed,
/// cancelled; `Stepped::Ended`): each folder that waited for one
/// ([`Shared::waits_for_a_plan`]) asks again where it is, and is read
/// again. Linear in the folders listed.
fn step_ended() {
    for shared in listed_now() {
        if shared.waiting.swap(false, Ordering::SeqCst) {
            shared.changed(watch::Changes {
                moved: true,
                rescan: true,
                ..watch::Changes::default()
            });
        }
    }
}

/// Tell each folder listed at or below what a step of a plan of Skwir's
/// moved, renamed, swapped, put in the trash or brought back from it, as
/// the step lands ([`follow_run`]): a plan knows where a folder it moved
/// went, which no watch tells on every volume (a folder read by its path,
/// held by nothing, its folders above watched for their moves, which do
/// not say where; a server's), and the shown folder moves with a folder
/// above it.
/// Each folder so told is asked where it is, as when its watch tells it
/// moved ([`Shared::follow_self`]), what the plan said taken only where it
/// names the folder still (its identity), or where a move made the folder
/// anew on another volume; one that waited for the plan
/// ([`Shared::waits_for_a_plan`]) is read again too, as is each that waits
/// once the step ends ([`step_ended`]). A folder is told however it and
/// the plan spell it ([`Moved`]): where it is shown or where its system
/// resolves it, a link on the way followed ([`Shared::at`]), compared as
/// its system compares names. Linear in the changes and the folders
/// listed: each looks up the folders above it in a map of what moved, and
/// each folder holding what moved is resolved (`resolve`) once; none while
/// no folder is listed.
fn told_moved(changes: &[crate::op::Change], resolve: impl Fn(&Path) -> Option<PathBuf>) {
    let listed = listed_now();
    if listed.is_empty() {
        return;
    }
    // The folders holding what moved, which the plan leaves in place, are
    // the plan's: it just worked there.
    let moved = Moved::of(changes, crate::os_path::as_compared, resolve);
    if moved.from.is_empty() {
        return;
    }
    for shared in listed {
        let spellings = [shared.dir(), shared.at()];
        let Some(said) = moved.said_of(&spellings, crate::os_path::as_compared) else {
            continue;
        };
        *shared.plan_said.lock() = Some(said);
        let waited = shared.waiting.swap(false, Ordering::SeqCst);
        shared.changed(watch::Changes {
            moved: true,
            rescan: waited,
            ..watch::Changes::default()
        });
    }
}

/// How often a run tells the folders its steps work in.
const WORKED_IN_WINDOW: Duration = Duration::from_secs(1);

/// The folders a run's steps worked in (a name made, moved, copied, put in
/// the trash or removed there), by the folder holding each, told to those
/// listed so that they read its row again: no watch of the folder above
/// tells a change inside a folder it holds (inotify, `FSEvents`), and the
/// row's time is what a folder's cover is kept by (ADR-177, 5). The first
/// is told at once, then what gathered at most once a
/// [`WORKED_IN_WINDOW`], and the rest as the run ends (dropped): a plan of
/// a hundred thousand copies into one folder makes its cover a few times,
/// not at every copy.
#[derive(Default)]
struct WorkedIn {
    rows: hashing::Map<PathBuf, std::collections::HashSet<OsString>>,
    told: Option<Instant>,
}

impl WorkedIn {
    fn note(&mut self, change: &crate::op::Change) {
        use crate::op::Change;
        let [one, other] = match change {
            Change::Rename { from, to } | Change::Move { from, to } => [Some(from), Some(to)],
            Change::Copy { to, .. } | Change::Link { to, .. } => [Some(to), None],
            Change::Swap { a, b } => [Some(a), Some(b)],
            Change::Trash { path }
            | Change::Restore { path }
            | Change::Delete { path }
            | Change::Create { path, .. }
            | Change::Remove { path } => [Some(path), None],
            Change::Metadata { .. } => return,
        };
        for path in [one, other].into_iter().flatten() {
            let Some(folder) = path.parent() else {
                continue;
            };
            let (Some(above), Some(name)) = (folder.parent(), folder.file_name()) else {
                continue;
            };
            let above = crate::os_path::as_compared(above);
            if let Some(names) = self.rows.get_mut(&*above) {
                if !names.contains(name) {
                    names.insert(name.to_owned());
                }
            } else {
                let names = std::iter::once(name.to_owned()).collect();
                self.rows.insert(above.into_owned(), names);
            }
        }
    }

    /// Tell what gathered, where the last time is long enough ago.
    fn tell_when_due(&mut self) {
        if self.told.is_none_or(|at| at.elapsed() >= WORKED_IN_WINDOW) {
            self.tell();
        }
    }

    fn tell(&mut self) {
        if self.rows.is_empty() {
            return;
        }
        self.told = Some(Instant::now());
        let rows = std::mem::take(&mut self.rows);
        for shared in listed_now() {
            let dir = shared.dir();
            if let Some(names) = rows.get(&*crate::os_path::as_compared(&dir)) {
                shared.changed(watch::Changes {
                    names: names.clone(),
                    ..watch::Changes::default()
                });
            }
        }
    }
}

impl Drop for WorkedIn {
    fn drop(&mut self) {
        self.tell();
    }
}

/// Where a plan put what it moved: a move may make it anew there.
#[derive(Clone, Copy)]
enum To<'a> {
    /// Renamed or swapped: there, the same folder.
    At(&'a Path),
    /// Moved, or brought back from a trash: there, or made anew there
    /// where it crossed to another filesystem.
    Moved(&'a Path),
    Trash,
}

/// What a plan of Skwir's moved, renamed, swapped, put in the trash or
/// brought back from it ([`told_moved`]), by where each was, as its system
/// compares paths (`key`, `os_path::as_compared`: a pane reached as
/// `…\docs` is told of `…\Docs` on Windows and a Mac): as the plan spells
/// it, and as the system resolves the folder holding it (`resolve`, asked
/// once a folder), so a folder shown through a link is told of a plan
/// that spells it through none, and the other way.
struct Moved<'a> {
    from: hashing::Map<PathBuf, To<'a>>,
}

impl<'a> Moved<'a> {
    fn of(
        changes: &'a [crate::op::Change],
        key: impl Fn(&Path) -> Cow<'_, Path>,
        resolve: impl Fn(&Path) -> Option<PathBuf>,
    ) -> Self {
        use crate::op::Change;
        let mut said: Vec<(&'a Path, To<'a>)> = Vec::new();
        for change in changes {
            match change {
                Change::Rename { from, to } => said.push((from, To::At(to))),
                Change::Move { from, to } => said.push((from, To::Moved(to))),
                Change::Swap { a, b } => {
                    said.push((a, To::At(b)));
                    said.push((b, To::At(a)));
                }
                Change::Trash { path } => said.push((path, To::Trash)),
                // Brought back where it was put in the trash from: a folder
                // listed there, put in the trash, is there again, moved
                // back, or made anew there from a trash on another
                // filesystem (copied back, then deleted from the trash).
                Change::Restore { path } => said.push((path, To::Moved(path))),
                _ => {}
            }
        }
        let mut from = hashing::Map::default();
        let mut resolved: hashing::Map<&Path, Option<PathBuf>> = hashing::Map::default();
        for (was, to) in said {
            if let (Some(holding), Some(name)) = (was.parent(), was.file_name())
                && let Some(holding) = resolved.entry(holding).or_insert_with(|| resolve(holding))
            {
                from.insert(key(&holding.join(name)).into_owned(), to);
            }
            from.insert(key(was).into_owned(), to);
        }
        Moved { from }
    }

    /// What it says of a folder at one of `spellings`, or of a folder above
    /// it, the nearest: where it is now, or that it was put in the trash.
    fn said_of(
        &self,
        spellings: &[PathBuf],
        key: impl Fn(&Path) -> Cow<'_, Path>,
    ) -> Option<PlanSaid> {
        spellings.iter().find_map(|dir| {
            let compared = key(dir);
            let (from, to) = compared
                .ancestors()
                .find_map(|at| self.from.get_key_value(at))?;
            // Compared name by name: what is below it, as `dir` spells it.
            let below: PathBuf = dir.components().skip(from.components().count()).collect();
            Some(match *to {
                To::At(to) => PlanSaid::At(joined(to, &below)),
                To::Moved(to) => PlanSaid::Moved(joined(to, &below)),
                To::Trash => PlanSaid::Trashed,
            })
        })
    }
}

/// `path` with `below` under it; `path` itself for nothing below (where
/// `Path::join` would end it with a separator).
fn joined(path: &Path, below: &Path) -> PathBuf {
    if below.as_os_str().is_empty() {
        path.to_path_buf()
    } else {
        path.join(below)
    }
}

/// Whether a folder is at `path`, links followed.
fn is_folder(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.is_dir())
}

/// Of `before`, where a folder read by its path was, what moved: the
/// first folder above it still there, the name in it that moved (the
/// folder itself, or a folder above it), and what was below that name
/// (nothing for the folder itself). Where `before` is there still (the
/// folder, or another in its place), the folder itself.
fn moved_in(before: &Path) -> Option<(&Path, &OsStr, &Path)> {
    let mut moved = before;
    let mut folder = moved.parent()?;
    if !is_folder(before) {
        while !is_folder(folder) {
            moved = folder;
            folder = moved.parent()?;
        }
    }
    Some((folder, moved.file_name()?, before.strip_prefix(moved).ok()?))
}

/// How a folder listed is held (ADR-149, amended).
enum Folder {
    /// Held open, counted among the folders held ([`wait_let_go`]):
    /// followed wherever it moves on its volume.
    Held(Arc<(Dir, Held)>),
    /// Opened for each read, nothing of it held between: on a volume the
    /// user may let go of while it is shown (`fs::volume::lets_go`: a
    /// removable drive, one mounted for the user, a remote), or one whose
    /// unmount was announced (`OpenLocation::hold_nothing`), whose
    /// unmount nothing of Skwir's refuses as busy. Followed where a plan
    /// of Skwir's moved it ([`told_moved`]), or where it, or a folder above
    /// it, was renamed within its folder, found there by its identity
    /// (which its watch, holding no mount, keeps the system from
    /// forgetting).
    ByPath,
}

/// Where a folder listed is now, as far as its system tells
/// (`Shared::found`).
enum Found {
    /// At this path, which names it.
    At(PathBuf),
    /// Put in a trash ([`in_a_trash`]), by whoever put it there: its rows
    /// gone, as a folder deleted's, and said so ([`Went::Trashed`]), but
    /// followed still ([`Shared::trashed`]).
    Trashed,
    /// Removed, or moved where it is not followed.
    Gone,
    /// Moved by a plan of Skwir's to another volume, made anew there (a
    /// copy, then a deletion where it was): the folder at this path is
    /// another, shown in its place ([`Went::Copied`]).
    Copied(PathBuf),
    /// Not known now: the path its system gives it cannot be asked (its
    /// server does not answer, a folder above it may not be looked in).
    /// Nothing is said of it until it can, asked again a while later
    /// (`Shared::ask_again`). Never on Linux, whose path is
    /// the kernel's own, asked nothing (`Shared::names_it`).
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    NotKnown,
}

/// How a folder shown went where it is not followed: what its pane says
/// in place of its files.
#[derive(Clone, Debug, PartialEq)]
enum Went {
    /// Removed, or moved where it is not followed: "deleted or no longer
    /// available".
    Gone,
    /// Put in a trash: "moved to the trash", whoever put it there (Skwir,
    /// another application, a shell).
    Trashed,
    /// Moved by a plan of Skwir's to another volume ([`Found::Copied`]):
    /// the folder made there is shown in its place, in its place in the
    /// history (`ListingEvent::Redirect`).
    Copied(PathBuf),
}

/// Whether `path` is in a trash of the user's, by the names trashes have:
/// in an item of freedesktop's trash (`files/<name>` of the home trash, of
/// a volume's `.Trash-<uid>` or `.Trash/<uid>`), of Windows' Recycle Bin
/// (`$R…` in `$Recycle.Bin\<SID>`), of a Mac's (`~/.Trash`, a volume's
/// `.Trashes/<uid>`, iCloud Drive's). Reads nothing, but where the home
/// trash's links lead, looked up once.
fn in_a_trash(path: &Path) -> bool {
    path.ancestors().any(|at| {
        crate::op::records::record_of(at).is_some()
            || at
                .parent()
                .is_some_and(|trash| crate::op::mac_trash::folder(trash).is_some())
    })
}

/// Whether the Recycle Bin folder `bin` (`$Recycle.Bin\<SID>` at the top
/// of a volume) holds what was named `name` in the folder at `folder`, put
/// there since `since`: as its records say where each item came from and
/// when (`$I…`, beside its item, `records::parse_recycle_record`), only
/// those written since read; the folder compared by its identity, the
/// name as Windows compares names (`os_path::same_name_any_case`).
#[cfg(any(windows, all(test, target_os = "linux")))]
fn recycled_from(bin: &Path, folder: &Path, name: &OsStr, since: std::time::SystemTime) -> bool {
    /// A record is a path and three numbers: 64 KiB is more than any.
    const RECORD_AT_MOST: u64 = 64 * 1024;
    // FAT keeps a file's time to two seconds.
    let since = since.checked_sub(Duration::from_secs(2)).unwrap_or(since);
    let Ok(records) = std::fs::read_dir(bin) else {
        return false;
    };
    let identity = |path: &Path| {
        std::fs::metadata(path)
            .ok()
            .and_then(|meta| super::stat::identity(path, &meta))
    };
    let mut folder_is = None;
    records.flatten().any(|record| {
        let written = record
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| at >= since);
        if !written || !record.file_name().as_encoded_bytes().starts_with(b"$I") {
            return false;
        }
        let Some((from, deleted)) = crate::fs::file::read_regular(&record.path(), RECORD_AT_MOST)
            .ok()
            .and_then(|bytes| crate::op::records::parse_recycle_record(&bytes))
        else {
            return false;
        };
        deleted.is_none_or(|at| at >= since)
            && from
                .file_name()
                .is_some_and(|from| crate::os_path::same_name_any_case(from, name))
            && from.parent().is_some_and(|above| {
                let folder_is = *folder_is.get_or_insert_with(|| identity(folder));
                folder_is.is_some() && identity(above) == folder_is
            })
    })
}

/// Whether `path` is in NTFS's own folder, `\$Extend` at the root of its
/// volume (its change journal, its quotas, what a deletion with POSIX
/// semantics keeps while open, `\$Extend\$Deleted`): never a user's.
#[cfg(windows)]
fn in_ntfs_own(path: &Path) -> bool {
    use std::path::Component;
    path.components()
        .find(|part| matches!(part, Component::Normal(_)))
        .is_some_and(|first| first.as_os_str().eq_ignore_ascii_case("$Extend"))
}

/// How many times a folder found moved is watched again where it is found,
/// moving again meanwhile, before it is said there
/// ([`watched_where_it_stays`]): a folder moved on and on is said where
/// it was found last, not watched there.
#[cfg(any(not(target_os = "linux"), test))]
const FOLLOWED_AT_MOST: u32 = 4;

/// How long after a folder that moved was not found, or not watched where
/// it went, where it is is asked again (`Shared::ask_again`): a few times,
/// ever later, then no more until it is refreshed.
#[cfg(not(target_os = "linux"))]
const ASKED_AGAIN: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(5),
    Duration::from_secs(30),
];

/// What following a folder found moved comes to
/// ([`watched_where_it_stays`]).
#[cfg(any(not(target_os = "linux"), test))]
#[derive(Debug, PartialEq)]
enum Followed {
    Gone,
    /// Put in a trash meanwhile.
    Trashed,
    /// Moved by a plan of Skwir's to another volume meanwhile
    /// ([`Found::Copied`]).
    Copied(PathBuf),
    /// Where it stays, watched there.
    Watched(PathBuf),
    /// Where it was found last, not watched there: the system refused, or
    /// it moved on and on.
    Unwatched(PathBuf),
}

/// Follow a folder found moved to `now`: watched there (`watch`, whether
/// the system took it), then asked where it is (`found`), until it stays
/// where it was watched, [`FOLLOWED_AT_MOST`] watches at most. Not known
/// once watched, it is where it was found.
#[cfg(any(not(target_os = "linux"), test))]
fn watched_where_it_stays(
    mut now: PathBuf,
    mut watch: impl FnMut(&Path) -> bool,
    mut found: impl FnMut() -> Found,
) -> Followed {
    let mut rounds = 1;
    loop {
        let watched = watch(&now);
        let again = match found() {
            Found::At(again) => again,
            Found::Trashed => return Followed::Trashed,
            Found::Gone => return Followed::Gone,
            Found::Copied(to) => return Followed::Copied(to),
            Found::NotKnown => now.clone(),
        };
        if again == now {
            return if watched {
                Followed::Watched(now)
            } else {
                Followed::Unwatched(now)
            };
        }
        if rounds == FOLLOWED_AT_MOST {
            return Followed::Unwatched(again);
        }
        now = again;
        rounds += 1;
    }
}

/// The folder as one read finds it: the one held, or opened from its path
/// for this read alone, counted among the folders held meanwhile.
enum Opened {
    Held(Arc<(Dir, Held)>),
    Now { dir: Dir, _held: Held },
}

impl std::ops::Deref for Opened {
    type Target = Dir;
    fn deref(&self) -> &Dir {
        match self {
            Opened::Held(held) => &held.0,
            Opened::Now { dir, .. } => dir,
        }
    }
}

/// Where a test holds a listing (`Shared::listing_at`).
#[cfg(test)]
type ListingAt = Box<dyn FnMut(Option<&OsStr>) + Send>;

/// A folder listed, not lost ([`Shared::lost`]).
const LISTED: u8 = 0;
/// A folder handed on to the listing that opened its path again
/// ([`Shared::hand_on`]): its rows are that one's, and it says nothing more.
const HANDED_ON: u8 = 1;
/// A folder put in a trash ([`Shared::trashed`]): its rows gone, and said
/// so, it is followed still, and listed again once brought back
/// ([`Shared::back_from_trash`]). Lost to whatever is lost by more.
const TRASHED: u8 = 2;
/// A folder lost as deleted ([`Shared::lose`]).
const LOST_MISSING: u8 = 3;
/// A folder lost with its volume ([`Shared::lose`], ADR-149).
const LOST_LEFT: u8 = 4;

/// The names of the listed entries, both ways, so a watcher event finds its
/// entry without walking the directory.
///
/// An entry is its file under its name in this folder
/// (`EntryId::in_folder`, ADR-049): two names of one file are two. Its
/// file is what a stat reports (`fs::stat::id_of`, which operations
/// resolve against). A listing streams before it stats, so it names an
/// entry's file by the directory's device and `d_ino`; the two differ only
/// for a mount point or a subvolume root. Hydration finds out, re-keys the
/// entry (renamed from the provisional id to the real one, so its row
/// keeps its selection) and keeps an alias, so a later re-listing uses the
/// real id straight away.
#[derive(Default)]
struct Names {
    by_id: hashing::Map<EntryId, OsString>,
    by_name: hashing::Map<OsString, EntryId>,
    /// Provisional (device, `d_ino`) ids to the id a stat reports.
    aliases: hashing::Map<EntryId, EntryId>,
    /// `aliases` the other way, the latest provisional id of each: where a
    /// folder's stats never agree with its listing, every entry is re-keyed,
    /// and a walk of `aliases` for each was the folder's size squared.
    aliased: hashing::Map<EntryId, EntryId>,
    /// The entries stat-ed since they were listed: what a listing again
    /// (F5, a watcher's rescan) stats again, its metadata kept meanwhile.
    /// The others were never asked for, and a refresh does not read the
    /// whole folder for them. Each with what was last told of it
    /// (`Told`, `Names::newest`): what a stat begun before found is not
    /// told after it.
    stated: hashing::Map<EntryId, u64>,
    /// Answered unread unasked of the folder (`hydrate`: a drive Windows
    /// lets go of, a folder not there to read), with as much as each was
    /// asked to be read: what a listing again (the rescan once a drive is
    /// watched again, its removal refused) asks for again, as it does what
    /// was stat-ed. A row answered unread counts as read: nothing else
    /// asks for it again.
    unread: hashing::Map<EntryId, Needs>,
    /// Asked for before this listing named them (rows of the one it was
    /// opened again in place of, `reopen`), with how soon and how much:
    /// read once it is listed, every id a hydration is given being
    /// answered.
    early: Vec<(Vec<EntryId>, Priority, Needs)>,
    /// Which read of each name was applied last, while a read that may
    /// hold an older one is under way (`fs::Newest`): one begun before it,
    /// applied after, is left out, so of two reads of a name (a stat, or a
    /// listing's, whose names share its ticket) the one begun later
    /// stands, gone or unread too.
    newest: super::Newest<OsString>,
    /// Ids a hydration re-keyed to (a provisional id, a file another took
    /// the place of) whose rename is not told yet, with the id their row
    /// is still told under: whatever tells one of them first tells it
    /// renamed from that (`Names::newest`), so a row keeps its selection
    /// whichever stat of it is told, and in whatever order.
    untold: hashing::Map<EntryId, EntryId>,
}

impl Names {
    /// Record `name` under `id`. Returns the id the name belonged to
    /// before, which is now stale.
    fn insert(&mut self, id: EntryId, name: OsString) -> Option<EntryId> {
        if let Some(old) = self.by_id.insert(id, name.clone())
            && old != name
            && self.by_name.get(&old) == Some(&id)
        {
            self.by_name.remove(&old);
        }
        match self.by_name.insert(name, id) {
            Some(prev) if prev != id => {
                self.by_id.remove(&prev);
                self.stated.remove(&prev);
                self.unread.remove(&prev);
                self.untold.remove(&prev);
                Some(prev)
            }
            _ => None,
        }
    }

    fn remove_id(&mut self, id: EntryId) -> Option<OsString> {
        self.stated.remove(&id);
        self.unread.remove(&id);
        self.untold.remove(&id);
        let name = self.by_id.remove(&id)?;
        self.by_name.remove(&name);
        Some(name)
    }

    fn remove_name(&mut self, name: &OsStr) -> Option<EntryId> {
        let id = self.by_name.remove(name)?;
        self.by_id.remove(&id);
        self.stated.remove(&id);
        self.unread.remove(&id);
        self.untold.remove(&id);
        Some(id)
    }

    /// The id a directory entry is listed under.
    fn listing_id(&self, provisional: EntryId) -> EntryId {
        self.aliases
            .get(&provisional)
            .copied()
            .unwrap_or(provisional)
    }

    /// `old` turned out to be `new` when stat-ed: its row, told under
    /// `old` (or what `old` was re-keyed from, not told yet), is told
    /// renamed by whatever tells `new` first (`untold`).
    fn rekey(&mut self, old: EntryId, new: EntryId) {
        let told_as = self.untold.get(&old).copied().unwrap_or(old);
        if let Some(name) = self.remove_id(old) {
            self.insert(new, name);
            if told_as != new {
                self.untold.insert(new, told_as);
            }
        }
        let provisional = self
            .aliased
            .remove(&old)
            .filter(|from| self.aliases.get(from) == Some(&old))
            .unwrap_or(old);
        if provisional == new {
            self.aliases.remove(&provisional);
        } else {
            if let Some(before) = self.aliases.insert(provisional, new)
                && self.aliased.get(&before) == Some(&provisional)
            {
                self.aliased.remove(&before);
            }
            self.aliased.insert(new, provisional);
        }
    }

    fn ids(&self) -> Vec<EntryId> {
        self.by_id.keys().copied().collect()
    }

    /// `event`, what stats found (`Added`, `Updated`, `Renamed`; `tickets`
    /// the ticket each entry's stat took, by its id), without what a stat
    /// begun later told already: of two stats of an entry, the one begun
    /// later stands, whichever is told last (a hydration's, its providers
    /// slow, told after the watcher's of a file written meanwhile, would
    /// leave its row as it was then, marked written for good). Each entry
    /// kept is noted as told (`Told`). An entry kept whose rename is not
    /// told yet (`untold`) is told renamed, whatever told it: the row keeps
    /// its place and its selection. A rename whose entry is left out takes
    /// out the row it renames, where one is left: the entry it would become
    /// was told already, renamed so. With what is to be read again: an
    /// entry the providers filled, left out for a stat alone begun later
    /// (an order's reading) that told less than it would have.
    fn newest(
        &mut self,
        event: ListingEvent,
        tickets: &hashing::Map<EntryId, u64>,
    ) -> (Vec<ListingEvent>, Vec<EntryId>) {
        let mut again = Vec::new();
        let mut newest = |e: &Entry| {
            let Some(&ticket) = tickets.get(&e.id) else {
                return true;
            };
            // Not its now: `as_now` leaves it out, and nothing is noted.
            if !self.by_id.contains_key(&e.id) {
                return true;
            }
            let filled = e.metadata.is_filled();
            let told = self.stated.get(&e.id).copied().map(Told);
            match told {
                Some(told) if told.ticket() > ticket => {
                    if filled && !told.filled() {
                        again.push(e.id);
                    }
                    false
                }
                // The providers' fields a row holds stay under a stat alone
                // (`Listing::upsert`): filled still.
                _ => {
                    let filled = filled || told.is_some_and(Told::filled);
                    self.stated.insert(e.id, Told::of(ticket, filled).0);
                    true
                }
            }
        };
        let mut events = match event {
            ListingEvent::Added(mut batch) => {
                batch.retain(|e| newest(e));
                vec![ListingEvent::Added(batch)]
            }
            ListingEvent::Updated(mut batch) => {
                batch.retain(|e| newest(e));
                vec![ListingEvent::Updated(batch)]
            }
            ListingEvent::Renamed(pairs) => {
                let (kept, left): (Vec<_>, Vec<_>) =
                    pairs.into_iter().partition(|(_, e)| newest(e));
                let gone = left.into_iter().map(|(old, _)| old).collect();
                vec![ListingEvent::Renamed(kept), ListingEvent::Removed(gone)]
            }
            other => vec![other],
        };
        if !self.untold.is_empty() {
            let carried = self.carry_renames(&mut events);
            if !carried.is_empty() {
                events.push(ListingEvent::Renamed(carried));
            }
        }
        (events, again)
    }

    /// The entries `events` tell whose rename is not told yet (`untold`),
    /// taken out of an `Added` or `Updated` and returned as renamed from
    /// the id their row is told under; a rename from another id told too.
    /// Each told so is no longer untold.
    fn carry_renames(&mut self, events: &mut [ListingEvent]) -> Vec<(EntryId, Entry)> {
        let mut carried = Vec::new();
        for event in events {
            match event {
                ListingEvent::Added(batch) | ListingEvent::Updated(batch) => {
                    for e in std::mem::take(batch) {
                        match self.untold_of(e.id) {
                            Some(old) => carried.push((old, e)),
                            None => batch.push(e),
                        }
                    }
                }
                ListingEvent::Renamed(pairs) => {
                    for (from, e) in pairs.iter() {
                        if let Some(old) = self.untold_of(e.id)
                            && old != *from
                        {
                            carried.push((old, e.clone()));
                        }
                    }
                }
                _ => {}
            }
        }
        carried
    }

    /// The id the row of `id`, listed now, is still told under (`untold`),
    /// told renamed from now on.
    fn untold_of(&mut self, id: EntryId) -> Option<EntryId> {
        if !self.by_id.contains_key(&id) {
            return None;
        }
        self.untold.remove(&id)
    }
}

/// What was last told of an entry (`Names::stated`): the ticket of the
/// stat it came from, and whether its row is filled by the metadata
/// providers since, in one number (the ticket, then a bit).
#[derive(Clone, Copy)]
struct Told(u64);

impl Told {
    fn of(ticket: u64, filled: bool) -> Self {
        Told(ticket << 1 | u64::from(filled))
    }

    fn ticket(self) -> u64 {
        self.0 >> 1
    }

    fn filled(self) -> bool {
        self.0 & 1 == 1
    }
}

/// What a listing keeps of `previous` (the ids noted when it was asked
/// for, on a refresh) and what is gone: those it did not see, and every id
/// a name it listed belonged to before (`replaced`), which no other name
/// holds now. One name, one row: an id the watcher added after `previous`
/// was noted, its file numbered anew by its FUSE program since, would
/// otherwise stay beside the new one.
fn gone_after(
    previous: Option<Vec<EntryId>>,
    seen: &[EntryId],
    replaced: Vec<EntryId>,
) -> (Vec<EntryId>, Vec<EntryId>) {
    let seen: hashing::Set<EntryId> = seen.iter().copied().collect();
    let (kept, mut gone): (Vec<EntryId>, Vec<EntryId>) = previous
        .unwrap_or_default()
        .into_iter()
        .partition(|id| seen.contains(id));
    // Asked of a set: a folder its FUSE program numbered anew has every id
    // replaced and every one gone, and a look along `gone` for each was the
    // folder's size squared.
    let mut going: hashing::Set<EntryId> = gone.iter().copied().collect();
    for id in replaced {
        if !seen.contains(&id) && going.insert(id) {
            gone.push(id);
        }
    }
    (kept, gone)
}

/// `event` as a listing of folders alone takes it (ADR-154): what is no
/// folder (a link to one is one) is not added, and an entry that is no
/// longer a folder, or a name that now holds a file, is told removed. An
/// entry that became a folder under the same id (a link pointed elsewhere)
/// is added at the next listing, as updates to what a listing lacks are
/// ignored.
fn folders_alone(event: ListingEvent) -> Vec<ListingEvent> {
    match event {
        ListingEvent::Added(mut batch) => {
            batch.retain(Entry::is_dir);
            if batch.is_empty() {
                Vec::new()
            } else {
                vec![ListingEvent::Added(batch)]
            }
        }
        ListingEvent::Updated(batch) => {
            let (folders, others): (Vec<Entry>, Vec<Entry>) =
                batch.into_iter().partition(Entry::is_dir);
            let mut out = Vec::with_capacity(2);
            if !folders.is_empty() {
                out.push(ListingEvent::Updated(folders));
            }
            if !others.is_empty() {
                out.push(ListingEvent::Removed(
                    others.into_iter().map(|e| e.id).collect(),
                ));
            }
            out
        }
        ListingEvent::Renamed(pairs) => {
            let (folders, others): (Vec<(EntryId, Entry)>, Vec<(EntryId, Entry)>) =
                pairs.into_iter().partition(|(_, e)| e.is_folder_on_disk());
            let mut out = Vec::with_capacity(2);
            if !folders.is_empty() {
                out.push(ListingEvent::Renamed(folders));
            }
            if !others.is_empty() {
                out.push(ListingEvent::Removed(
                    others.into_iter().map(|(was, _)| was).collect(),
                ));
            }
            out
        }
        event => vec![event],
    }
}

/// `event` as `names` holds it now: an entry no longer the one its name
/// holds is not added (nor updated), an id that is again is not removed,
/// and a rename whose ends changed since is what is left of it. Sent under
/// the names' lock (`Shared::send`), each worker's events leave in
/// the order of what it did to the names, whatever order the workers end
/// in.
fn as_now(names: &Names, event: ListingEvent) -> Vec<ListingEvent> {
    let current = |id: &EntryId| names.by_id.contains_key(id);
    let some = |event: ListingEvent, empty: bool| if empty { None } else { Some(event) };
    match event {
        ListingEvent::Added(mut batch) => {
            batch.retain(|e| current(&e.id));
            let empty = batch.is_empty();
            some(ListingEvent::Added(batch), empty)
                .into_iter()
                .collect()
        }
        ListingEvent::Updated(mut batch) => {
            batch.retain(|e| current(&e.id));
            let empty = batch.is_empty();
            some(ListingEvent::Updated(batch), empty)
                .into_iter()
                .collect()
        }
        ListingEvent::Removed(mut ids) => {
            ids.retain(|id| !current(id));
            let empty = ids.is_empty();
            some(ListingEvent::Removed(ids), empty)
                .into_iter()
                .collect()
        }
        ListingEvent::Unreadable(mut ids) => {
            ids.retain(current);
            let empty = ids.is_empty();
            some(ListingEvent::Unreadable(ids), empty)
                .into_iter()
                .collect()
        }
        ListingEvent::Renamed(pairs) => {
            let (mut renamed, mut added, mut removed) = (Vec::new(), Vec::new(), Vec::new());
            for (old, new) in pairs {
                match (current(&old), current(&new.id)) {
                    (false, true) => renamed.push((old, new)),
                    (true, true) => added.push(new),
                    (false, false) => removed.push(old),
                    (true, false) => {}
                }
            }
            let (no_removed, no_renamed, no_added) =
                (removed.is_empty(), renamed.is_empty(), added.is_empty());
            [
                some(ListingEvent::Removed(removed), no_removed),
                some(ListingEvent::Renamed(renamed), no_renamed),
                some(ListingEvent::Added(added), no_added),
            ]
            .into_iter()
            .flatten()
            .collect()
        }
        other => vec![other],
    }
}

/// An open directory.
pub struct PathLocation {
    location: Location,
    dir: PathBuf,
    /// The folder held open as the system resolved it at its latest open
    /// (a link on the way followed, which may lead elsewhere once it is
    /// opened again): what is compared with a volume's mount point
    /// (`OpenLocation::holds`).
    held: Arc<RwLock<Option<PathBuf>>>,
    ctx: OpenContext,
    tx: EventSink,
    shared: Arc<Mutex<Option<Arc<Shared>>>>,
    opening: Arc<Mutex<Opening>>,
    rx: Receiver<ListingEvent>,
}

/// What a folder's listing does about opening it: whether an open is
/// under way, and whether it looks again once done whether its path leads
/// to the folder it holds (`OpenLocation::reopen` asked meanwhile); what
/// was asked to be read while it held none; and what was decided of its
/// volume, which an open under way is held to as it ends, as the folder it
/// opened is (ADR-149).
#[derive(Default)]
struct Opening {
    under_way: bool,
    again: bool,
    /// What was asked to be read (`OpenLocation::hydrate`, `read`) while
    /// no folder was held, an open under way: asked of the folder it opens
    /// once it holds it, never dropped while its rows show.
    wanted: Vec<(Vec<EntryId>, Priority, Needs)>,
    /// Its volume is about to be let go of (`OpenLocation::hold_nothing`):
    /// every folder it opens from then on is read by its path, one an open
    /// under way finds too, until a volume is mounted there again
    /// (`reopen`).
    hold_nothing: bool,
    /// Its volume was let go of (`OpenLocation::volume_gone`): what an
    /// open under way finds is lost at once, saying this, and what it
    /// fails with says this instead. Forgotten as it is asked to open again
    /// (a refresh, a volume mounted there).
    gone: Option<crate::ListingError>,
}

/// Open the folder at `dir` and hold it in `slot`, for its listing to
/// list: on a worker, in `lane`. Held to what `opening` decided of its
/// volume meanwhile (`hold_nothing`, `gone`), looked at once it is in
/// `slot`, as what decides looks at `slot` once it decided: one of the two
/// sees the other, and an open under way never holds a volume let go of
/// nor shows a folder of one gone. `None` when cancelled.
fn open_folder(
    dir: &Path,
    ctx: &OpenContext,
    tx: &EventSink,
    slot: &Arc<Mutex<Option<Arc<Shared>>>>,
    opening: &Arc<Mutex<Opening>>,
    held: &RwLock<Option<PathBuf>>,
    lane: Lane,
) -> anyhow::Result<Option<Arc<Shared>>> {
    // Opening/stat-ing a sleeping disk and installing a watch are I/O.
    // Publish the handle first, then stream entries on this worker.
    let folder = Dir::open(dir)?;
    if ctx.cancel.is_cancelled() {
        return Ok(None);
    }
    let id = folder.identity()?;
    if ctx.cancel.is_cancelled() {
        return Ok(None);
    }
    let lane = if lane.is_shared() {
        super::reach::of_device(id.dev).map_or(lane, |remote| remote.lane())
    } else {
        lane
    };
    // Where it is held, by the folder's path the system
    // knows: `~/Music` a link into a drive is held there.
    let at = folder.path_now().unwrap_or_else(|| dir.to_path_buf());
    // A volume the user may let go of is never held between reads
    // (ADR-149, amended): an unmount by any program finds it free. Nor one
    // about to be let go of.
    let hold_nothing = opening.lock().hold_nothing;
    let folder = if lane.is_shared() && !hold_nothing && !super::volume::lets_go(&at) {
        Folder::Held(Arc::new((folder, Held::new(dir, &at))))
    } else {
        Folder::ByPath
    };
    let counted = Counted::new(dir, &at);
    let shared = Arc::new(Shared {
        dir: RwLock::new(dir.to_path_buf()),
        at: RwLock::new(at),
        #[cfg(any(windows, all(test, target_os = "linux")))]
        opened_at: std::time::SystemTime::now(),
        folder: RwLock::new(folder),
        id,
        names: Mutex::new(Names::default()),
        listed: std::sync::atomic::AtomicBool::new(false),
        tx: tx.clone(),
        ctx: ctx.clone(),
        watcher: Mutex::new(None),
        above: Mutex::new(None),
        waiting: std::sync::atomic::AtomicBool::new(false),
        lane,
        changes: Mutex::new((None, false)),
        writing: Mutex::new(std::collections::HashSet::new()),
        slot: Arc::downgrade(slot),
        opening: Arc::downgrade(opening),
        tickets: super::Tickets::default(),
        #[cfg(not(target_os = "linux"))]
        adrift: std::sync::atomic::AtomicU32::new(0),
        #[cfg(test)]
        opens: std::sync::atomic::AtomicUsize::new(0),
        #[cfg(test)]
        listing_at: Mutex::new(None),
        #[cfg(test)]
        hydration_at: Mutex::new(None),
        #[cfg(test)]
        between_looks: Mutex::new(None),
        lost: std::sync::atomic::AtomicU8::new(LISTED),
        plan_said: Mutex::new(None),
        rehold: std::sync::atomic::AtomicBool::new(false),
        to_read_again: std::sync::atomic::AtomicBool::new(false),
        counted,
    });
    {
        let mut listed = LISTED_NOW.lock();
        listed.retain(|shared| shared.strong_count() > 0);
        listed.push(Arc::downgrade(&shared));
    }
    // Below a folder a step of Skwir's lets go of (Windows): held by
    // nothing until it is taken up again. Looked at once it is listed, as a
    // step marks what it lets go of, then looks at the folders listed: one
    // of the two sees the other.
    if shared.counted.stepped_away() {
        shared.let_go_for_a_step();
    }
    // Watched before it is listed, so nothing changed
    // meanwhile is missed; the folders above it too, for their moves.
    shared.watch(dir);
    shared.watch_above(&shared.at());
    {
        let mut slot = slot.lock();
        if ctx.cancel.is_cancelled() {
            return Ok(None);
        }
        // A folder put in a trash, followed till now, gives way.
        if let Some(before) = slot.replace(Arc::clone(&shared)) {
            before.replaced();
            let_go(ctx, before);
        }
        // What its listing says it holds, the folder held now.
        *held.write() = Some(shared.at());
    }
    // Decided while it opened, and asked of it: held to it now.
    let (hold_nothing, gone, wanted) = {
        let mut opening = opening.lock();
        (
            opening.hold_nothing,
            opening.gone.clone(),
            std::mem::take(&mut opening.wanted),
        )
    };
    if hold_nothing {
        shared.hold_nothing();
    }
    if let Some(gone) = gone {
        // What was asked goes with its rows.
        shared.lose(gone);
        return Ok(Some(shared));
    }
    for (ids, priority, needs) in wanted {
        shared.ask(&ids, priority, needs);
    }
    Ok(Some(shared))
}

/// Ask what the listing holds now (`slot`) to read `needs` of `ids`, or,
/// while it opens one, the one it opens once it holds it
/// (`Opening::wanted`): every id a hydration is given is answered
/// (AGENTS.md, "Entries arrive before metadata") by the listing whose rows
/// they are. Nothing while it holds none and opens none: lost, its rows
/// went with it.
fn hydrate_held(
    slot: &Mutex<Option<Arc<Shared>>>,
    opening: &Mutex<Opening>,
    ids: Vec<EntryId>,
    priority: Priority,
    needs: Needs,
) {
    let held = {
        let mut opening = opening.lock();
        let held = slot.lock().clone().filter(|held| !held.is_lost());
        if held.is_none() && opening.under_way {
            opening.wanted.push((ids, priority, needs));
            return;
        }
        held
    };
    if let Some(held) = held {
        held.ask(&ids, priority, needs);
    }
}

impl PathLocation {
    fn open(location: Location, dir: PathBuf, ctx: OpenContext) -> Arc<Self> {
        let (tx, rx) = ctx.channel();
        let this = Arc::new(Self {
            location,
            dir,
            held: Arc::default(),
            ctx,
            tx,
            rx,
            shared: Arc::new(Mutex::new(None)),
            opening: Arc::default(),
        });
        this.start_open();
        this
    }

    fn start_open(&self) {
        {
            let mut opening = self.opening.lock();
            if self.ctx.cancel.is_cancelled() || opening.under_way {
                return;
            }
            opening.under_way = true;
            // Asked anew: what is at its path now is what it shows.
            opening.gone = None;
        }
        self.spawn_open(false);
    }

    /// Open the folder from its path and list it on a worker, in its
    /// lane. `again` (`reopen`): only where its path leads to another
    /// folder than the one it holds now (`Shared::is_at`), the entries
    /// that one listed handed on to be taken out once the new one is
    /// listed, those it lists no more; a folder opened since the mount that
    /// asks it was made is left as it is, never listed twice. Asked again
    /// meanwhile (`Opening::again`), it looks again once done.
    fn spawn_open(&self, again: bool) {
        let dir = self.dir.clone();
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        let slot = Arc::clone(&self.shared);
        let opening = Arc::clone(&self.opening);
        let held = Arc::clone(&self.held);
        // A remote that stopped answering holds its own lane (ADR-077):
        // told by the path, a link on the way followed (`~/tablet`), and by
        // the folder's device once opened.
        self.ctx.scheduler.spawn_reading(
            super::reach::Reads::path(&dir),
            Priority::Visible,
            "fs.open",
            ctx.cancel.clone(),
            move || {
                let lane = crate::scheduler::running_lane().unwrap_or(Lane::SHARED);
                let mut again = again;
                loop {
                    // Opened again (a volume mounted at or above it): only
                    // where its path leads elsewhere than the folder held.
                    let mut previous = None;
                    let opens = !again || {
                        let held_now = slot.lock().clone();
                        match held_now {
                            Some(held_now) if held_now.is_at(&held_now.dir()) => false,
                            Some(held_now) => {
                                let taken = {
                                    let mut slot = slot.lock();
                                    slot.take_if(|it| Arc::ptr_eq(it, &held_now))
                                };
                                if let Some(taken) = taken {
                                    previous = taken.hand_on();
                                    let_go(&ctx, taken);
                                }
                                true
                            }
                            None => true,
                        }
                    };
                    let result = if opens {
                        open_folder(&dir, &ctx, &tx, &slot, &opening, &held, lane)
                    } else {
                        Ok(None)
                    };
                    match result {
                        Ok(Some(shared)) if !shared.is_lost() => {
                            shared.list(&ctx.cancel, previous.take(), true);
                        }
                        // Lost as it opened (its volume gone meanwhile):
                        // what was listed before goes with it.
                        Ok(Some(_)) => {
                            if let Some(ids) = previous.take() {
                                tx.send(ListingEvent::Removed(ids));
                            }
                        }
                        Ok(None) => {}
                        Err(error) => {
                            if !ctx.cancel.is_cancelled() {
                                // What was listed before is not there any
                                // more: never left beside the failure.
                                if let Some(ids) = previous.take() {
                                    tx.send(ListingEvent::Removed(ids));
                                }
                                // Its volume gone says over what the open
                                // met after, and a folder put in a trash,
                                // followed still, over nothing at its path.
                                let gone = opening.lock().gone.clone();
                                let trashed =
                                    slot.lock().as_ref().is_some_and(|held| held.is_trashed());
                                match gone {
                                    Some(gone) => {
                                        tx.send(ListingEvent::Error(gone));
                                    }
                                    None if trashed => {}
                                    None => {
                                        tx.send(ListingEvent::Error(crate::ListingError::of(
                                            error,
                                        )));
                                    }
                                }
                            }
                        }
                    }
                    let mut state = opening.lock();
                    if state.again && !ctx.cancel.is_cancelled() {
                        // Asked again meanwhile: its path may lead
                        // elsewhere since it was opened.
                        state.again = false;
                        again = true;
                        continue;
                    }
                    // What was decided of its volume stays; what was asked
                    // of a folder that did not open went with its rows.
                    state.under_way = false;
                    state.wanted = Vec::new();
                    return;
                }
            },
        );
    }

    /// List the folder held again, or, where none is or it was put in a
    /// trash, open its path again: one put in a trash is followed still
    /// until another is opened in its place (`open_folder`).
    fn start_listing(&self, previous: Option<Vec<EntryId>>) {
        let Some(s) = self.shared.lock().clone().filter(|s| !s.is_lost()) else {
            self.start_open();
            return;
        };
        let cancel = self.ctx.cancel.child();
        self.ctx.scheduler.spawn_in(
            s.lane,
            Priority::Visible,
            "fs.list",
            cancel.clone(),
            move || {
                s.list(&cancel, previous, false);
            },
        );
    }
}

/// The folders held open by their listings, each by where it was opened
/// and where the system says it is (a link on the way followed: `~/Music`
/// into a drive), as its system compares names, counted at each and every
/// folder above it: a listing closed lets go of its folder a moment later,
/// on a worker (`OpenLocation::close`), and what unmounts a volume waits
/// for that ([`wait_let_go`]), one look a folder.
static HELD: std::sync::LazyLock<parking_lot::Mutex<Beneath>> =
    std::sync::LazyLock::new(parking_lot::Mutex::default);
static LET_GO: parking_lot::Condvar = parking_lot::Condvar::new();

/// A folder counted in [`HELD`] while it lives, by its spellings.
struct Held(Vec<PathBuf>);

impl Held {
    fn new(opened: &Path, at: &Path) -> Self {
        let spellings = spellings(opened, at);
        let mut held = HELD.lock();
        for spelling in &spellings {
            held.add(spelling);
        }
        Held(spellings)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut held = HELD.lock();
        for spelling in &self.0 {
            held.remove(spelling);
        }
        LET_GO.notify_all();
    }
}

/// Wait until no listing holds a folder at or below `path` open, for at
/// most `at_most`; whether none does. What lets go of a mount asks it
/// after leaving the folders shown there (`App::release`): until their
/// descriptors are closed, the system refuses to unmount it as busy.
pub fn wait_let_go(path: &Path, at_most: Duration) -> bool {
    let folders = [crate::os_path::as_compared(path).into_owned()];
    wait_let_go_below(&folders, std::time::Instant::now() + at_most)
}

/// Wait until no listing holds a folder at or below one of `folders` (as
/// its system compares names, compared so already) open, until
/// `deadline` at most; whether none does. What a step of Skwir's moves is
/// waited for so (`SteppedAway`).
fn wait_let_go_below(folders: &[PathBuf], deadline: std::time::Instant) -> bool {
    let mut held = HELD.lock();
    while folders.iter().any(|folder| held.holds(folder)) {
        if LET_GO.wait_until(&mut held, deadline).timed_out() {
            return !folders.iter().any(|folder| held.holds(folder));
        }
    }
    true
}

/// How many spellings of folders listings hold open are at or below
/// `folder` (one a folder held where it is shown as its system resolves
/// it): what a test of letting go counts.
#[cfg(test)]
fn held_below(folder: &Path) -> usize {
    HELD.lock().count(&crate::os_path::as_compared(folder))
}

impl Shared {
    /// Send what an event says, as the names hold it now, under their
    /// lock (`as_now`), unless it was lost: every event of a folder listed
    /// goes through here, and what loses it ([`Shared::lose`],
    /// [`Shared::hand_on`]) does so under the same lock, so nothing it
    /// sends (a `Complete` after the stats a listing makes first, an entry
    /// a change found) reaches its listing after it was lost, nor says
    /// over why. The listing, the watcher's changes and hydration run at
    /// once (two at a time in a remote's lane): each changes the names
    /// under the lock and sends after, so without it one worker's events
    /// could reach the pane after another's that changed the names later,
    /// and a name keep two rows where a FUSE program numbers its file anew
    /// (sshfs). False when no one listens, or once it is lost.
    fn send(&self, event: ListingEvent) -> bool {
        let names = self.names.lock();
        if self.is_lost() {
            return false;
        }
        as_now(&names, event)
            .into_iter()
            .flat_map(|event| self.as_listed(event))
            .all(|event| self.tx.send(event))
    }

    /// `event` as the pane it is opened for lists: every entry, or folders
    /// alone (`OpenContext::folders_only`, the Folders pane, ADR-154).
    fn as_listed(&self, event: ListingEvent) -> Vec<ListingEvent> {
        if self.ctx.folders_only {
            folders_alone(event)
        } else {
            vec![event]
        }
    }

    /// [`Shared::send`] of what stats found, `tickets` the ticket each
    /// entry's stat took, by its id: what a stat begun later told already
    /// is left out (`Names::newest`), under the lock it is decided by.
    /// What is to be read again, the providers' fields of it not told.
    #[must_use]
    fn send_stated(
        &self,
        event: ListingEvent,
        tickets: &hashing::Map<EntryId, u64>,
    ) -> Vec<EntryId> {
        let mut names = self.names.lock();
        if self.is_lost() {
            return Vec::new();
        }
        let (newest, again) = names.newest(event, tickets);
        for event in newest {
            for event in as_now(&names, event)
                .into_iter()
                .flat_map(|event| self.as_listed(event))
            {
                if !self.tx.send(event) {
                    return Vec::new();
                }
            }
        }
        again
    }

    /// Whether its folder is on a drive whose watches are let go of now
    /// (`watch::letting_go`: Windows' Eject asked, never on Linux), or at
    /// or below a folder a step of Skwir's lets go of
    /// ([`SteppedAway`]), by its path or where the system resolved it:
    /// nothing of it is read meanwhile, which would hold it. From memory.
    fn letting_go(&self) -> bool {
        if self.counted.stepped_away() {
            return true;
        }
        let (dir, at) = (self.dir(), self.at());
        watch::letting_go(&dir) || watch::letting_go(&at)
    }

    /// The next stat's ticket, taken just before it reads: after what was
    /// changed before it (the names the watcher says are written), so a
    /// stat with a higher one read them as they are now.
    fn ticket(&self) -> u64 {
        self.tickets.take()
    }

    /// A read of stats begins (a hydration's batch, the watcher's
    /// changes): counted until the guard is dropped, so what a stat found
    /// is noted applied while another read may hold one begun before it
    /// (`Names::applies`). Taken before its first ticket, dropped after
    /// its last event is sent, no names' guard held then.
    fn reading(&self) -> super::Reading<'_, Names, OsString> {
        super::Reading::begin(&self.names, |names| &mut names.newest, &self.tickets)
    }

    fn dir(&self) -> PathBuf {
        self.dir.read().clone()
    }

    /// Where the system resolves it ([`Shared::at`]).
    fn at(&self) -> PathBuf {
        self.at.read().clone()
    }

    /// What a test does where a listing reads (`listing_at`), taken out
    /// while it runs: it may wait for what the watcher applies.
    #[cfg(test)]
    fn at_listing(&self, name: Option<&OsStr>) {
        let hook = self.listing_at.lock().take();
        if let Some(mut hook) = hook {
            hook(name);
            *self.listing_at.lock() = Some(hook);
        }
    }

    /// Its listing failed with `error`. What was handed on to it to take
    /// out (`taken`: rows of the folder it was opened again in place of,
    /// `reopen`) goes first, those it did not list again, never shown
    /// beside the failure: sent through the gate, as the names hold them
    /// now (`as_now`), a `Removed` takes out no id this listing named
    /// before it failed, those of a batch not sent yet included. A
    /// refresh's own rows stay, the files it read still shown under it.
    fn fail(&self, error: &std::io::Error, taken: Option<Vec<EntryId>>) {
        if let Some(ids) = taken {
            self.send(ListingEvent::Removed(ids));
        }
        self.send(ListingEvent::Error(crate::ListingError::of_io(error)));
    }

    /// Stream the directory in batches. `previous` (on refresh) lets us emit
    /// `Removed` for entries that disappeared; the entries that stayed are
    /// stat-ed again afterwards, since the listing keeps their old metadata.
    /// `handed_on`: `previous` are another folder's rows, handed on by
    /// the listing it was opened again in place of (`reopen`), taken out
    /// with a failure too; a refresh's are its own, kept beside it.
    fn list(
        self: &Arc<Self>,
        cancel: &CancelToken,
        previous: Option<Vec<EntryId>>,
        handed_on: bool,
    ) {
        if cancel.is_cancelled() || self.is_lost() {
            return;
        }
        let first = previous.is_none();
        let folder = match self.opened() {
            Ok(folder) => folder,
            Err(e) => {
                self.fail(&e, previous.filter(|_| handed_on));
                return;
            }
        };
        // A read of every name, as a stat is of one (`Names::applies`): its
        // one ticket taken before the folder is read, so a stat of a name
        // begun after it, the watcher's or a hydration's, told already,
        // stands over what this read finds of the name, and this read over
        // a stat begun before it, told after. Dropped once what it found is
        // applied.
        let reading = self.reading();
        let ticket = self.ticket();
        #[cfg(test)]
        self.at_listing(None);
        let mut dir = match folder.read() {
            Ok(d) => d,
            Err(e) => {
                self.fail(&e, previous.filter(|_| handed_on));
                return;
            }
        };
        let mut batch = Vec::with_capacity(self.ctx.batch_size);
        let mut seen: Vec<EntryId> = Vec::new();
        // Ids a name listed belonged to before: a file its FUSE program
        // numbered anew since (sshfs, once the kernel forgot it).
        let mut replaced: Vec<EntryId> = Vec::new();
        // What tells the folder's made-up numbers apart, as its stats do.
        let mount = folder.mount().unwrap_or(0);
        #[cfg(test)]
        let mut first_read = true;
        while !cancel.is_cancelled() {
            let Some(ent) = dir.next() else {
                break;
            };
            // Lost meanwhile (`Shared::lose`, `reopen`): what it would
            // send is no listing's any more.
            if cancel.is_cancelled() || self.is_lost() {
                return;
            }
            let ent = match ent {
                Ok(e) => e,
                Err(e) => {
                    self.fail(&e, previous.filter(|_| handed_on));
                    return;
                }
            };
            #[cfg(test)]
            if std::mem::take(&mut first_read) {
                self.at_listing(Some(&ent.name));
            }
            let id = {
                let mut names = self.names.lock();
                // A read of the name begun after this one told already (a
                // rename, `mv f g; mv g f`, told while a long listing ran):
                // what it found stands, the file it found there kept.
                if !names.newest.applies(&ent.name, ticket) {
                    seen.extend(names.by_name.get(&ent.name).copied());
                    continue;
                }
                // Provisional: the stat names it (`stat_entry`).
                let file = FileId::new(self.id.dev, super::stat::on_mount(ent.ino, mount));
                let id = names.listing_id(EntryId::in_folder(file, self.id, &ent.name));
                replaced.extend(names.insert(id, ent.name.clone()));
                id
            };
            seen.push(id);
            let mut entry = Entry::new(id, ent.name, ent.kind);
            entry.hidden = ent.hidden;
            // A link is followed now, not at hydration: whether it leads to
            // a folder decides where it sorts, and rows off screen are not
            // hydrated.
            if entry.is_link() {
                entry.target = crate::fs::stat::follow(&folder, entry.name.as_os_str());
            }
            batch.push(entry);
            if batch.len() >= self.ctx.batch_size {
                let full = std::mem::replace(&mut batch, Vec::with_capacity(self.ctx.batch_size));
                if !self.send(ListingEvent::Added(full)) {
                    return;
                }
            }
        }
        if cancel.is_cancelled() || self.is_lost() {
            return;
        }
        if !batch.is_empty() && !self.send(ListingEvent::Added(batch)) {
            return;
        }
        let (kept, gone) = gone_after(previous, &seen, replaced);
        // What was stat-ed is stat-ed again, as far as it was read: what
        // the providers filled (a row drawn) read by them again, what only
        // a stat read (an order's reading, ADR-121) stat-ed alone, never
        // the whole folder's providers at each refresh or rescan. So is
        // what was answered unread unasked of the folder, as far as it was
        // asked. The rest still waits to be asked for.
        let (mut filled, mut stat_only) = (Vec::new(), Vec::new());
        {
            let mut names = self.names.lock();
            for id in kept {
                let told = names.stated.get(&id).copied().map(Told);
                let unread = names.unread.remove(&id);
                if told.is_some_and(Told::filled) || unread >= Some(Needs::Providers) {
                    filled.push(id);
                } else if told.is_some() || unread.is_some() {
                    stat_only.push(id);
                }
            }
        }
        if !gone.is_empty() {
            let mut names = self.names.lock();
            // A row this read did not see, whose name a read begun after it
            // found there since: it stays, as found.
            let gone: Vec<EntryId> = gone
                .into_iter()
                .filter(|id| match names.by_id.get(id).cloned() {
                    Some(name) => names.newest.applies(&name, ticket),
                    None => true,
                })
                .collect();
            for id in &gone {
                names.remove_id(*id);
            }
            drop(names);
            if !gone.is_empty() {
                self.send(ListingEvent::Removed(gone));
            }
        }
        drop(reading);
        // Every name known now: what was asked before it was is read.
        let early = {
            let mut names = self.names.lock();
            self.listed.store(true, Ordering::Release);
            std::mem::take(&mut names.early)
        };
        // The pane's order reads what a stat finds (a date, a size, an
        // owner) or what the providers say (tags, a rating): every entry
        // is read that far before the listing completes, so the folder
        // appears whole in that order, in its groups, rather than moving
        // as rows are read (ADR-120, amended). No further: for an order by
        // a stat, what the providers say is read of the rows drawn, as in
        // any listing (ADR-121, amended 2026-11-24). Its names are all
        // known now, which the metadata providers read beside it.
        if first && self.ctx.reads > Needs::Nothing {
            for chunk in seen.chunks(self.ctx.batch_size.max(1)) {
                if cancel.is_cancelled() {
                    return;
                }
                // Handed on meanwhile: the next listing reads what its
                // order wants. In the folder this listing opened: read by
                // its path, it is opened once.
                let _ = self.hydrate_in(&folder, chunk, Priority::Visible, self.ctx.reads);
            }
        }
        self.send(ListingEvent::Complete);
        for (ids, priority, needs) in early {
            self.ask(&ids, priority, needs);
        }
        if !filled.is_empty() {
            self.ask(&filled, Priority::Background, Needs::Providers);
        }
        if !stat_only.is_empty() {
            let needs = if self.ctx.reads >= Needs::Providers {
                Needs::Providers
            } else {
                Needs::Stat
            };
            self.ask(&stat_only, Priority::Background, needs);
        }
    }

    /// Run the metadata providers on a batch, with the folder's names once
    /// they are all known.
    fn fill(&self, dir: &Path, entries: &mut [Entry]) {
        if self.listed.load(std::sync::atomic::Ordering::Acquire) {
            let listed = |name: &std::ffi::OsStr| self.names.lock().by_name.contains_key(name);
            self.ctx.metadata.fill_listed(dir, &listed, entries);
        } else {
            self.ctx.metadata.fill(dir, entries);
        }
    }

    /// Read `needs` of `ids` in batches, a job each in its lane: what a
    /// job finds handed on is asked of the folder its listing holds after
    /// it ([`Shared::hand_over`]).
    fn ask(self: &Arc<Self>, ids: &[EntryId], priority: Priority, needs: Needs) {
        for chunk in ids.chunks(self.ctx.batch_size.max(1)) {
            let (s, ids) = (Arc::clone(self), chunk.to_vec());
            self.ctx.scheduler.spawn_in(
                self.lane,
                priority,
                "fs.stat",
                self.ctx.cancel.child(),
                move || {
                    if let Some(ids) = s.hydrate(&ids, priority, needs) {
                        s.hand_over(ids, priority, needs);
                    }
                },
            );
        }
    }

    /// What was asked of it once it was handed on, asked of the folder its
    /// listing holds or opens now.
    fn hand_over(&self, ids: Vec<EntryId>, priority: Priority, needs: Needs) {
        if let (Some(slot), Some(opening)) = (self.slot.upgrade(), self.opening.upgrade()) {
            hydrate_held(&slot, &opening, ids, priority, needs);
        }
    }

    /// Answer `ids` (`Updated`, `Removed`, `Unreadable`), as far as
    /// `needs` reads (`hydrate_in`), those it does not name yet read once
    /// it is listed. What it could not answer as it was handed on to the
    /// folder its listing opened again (`reopen`), for that one to answer:
    /// never dropped while their rows show. Nothing once lost: its rows
    /// went with it.
    fn hydrate(&self, ids: &[EntryId], priority: Priority, needs: Needs) -> Option<Vec<EntryId>> {
        match self.lost.load(Ordering::Acquire) {
            LISTED => {}
            HANDED_ON => return Some(ids.to_vec()),
            _ => return None,
        }
        // Not there to read now (its volume going), or not to be read (a
        // drive Windows lets go of, `letting_go`): answered, its rows as
        // listed.
        let folder = if self.letting_go() {
            None
        } else {
            self.opened().ok()
        };
        let Some(folder) = folder else {
            // Asked for again by the listing again that follows (`unread`).
            let unread: Vec<EntryId> = {
                let mut names = self.names.lock();
                let unread: Vec<EntryId> = ids
                    .iter()
                    .copied()
                    .filter(|id| names.by_id.contains_key(id))
                    .collect();
                for id in &unread {
                    let asked = names.unread.entry(*id).or_insert(needs);
                    *asked = (*asked).max(needs);
                }
                unread
            };
            if !unread.is_empty() {
                self.send(ListingEvent::Unreadable(unread));
            }
            return self.handed_on(ids);
        };
        self.hydrate_in(&folder, ids, priority, needs)
    }

    /// [`Shared::hydrate`] in `folder` as a read already found it (the
    /// listing's own, which stats every entry before it completes): a
    /// folder read by its path is opened once for that read, never once
    /// for each batch of it. Each entry is stat-ed, and filled by the
    /// metadata providers where `needs` reads what they say: an order by
    /// a stat alone waits for no more (ADR-121, amended 2026-11-24), what
    /// they say read when its row is drawn (`hydrate`).
    fn hydrate_in(
        &self,
        folder: &Dir,
        ids: &[EntryId],
        priority: Priority,
        needs: Needs,
    ) -> Option<Vec<EntryId>> {
        if self.is_lost() {
            return self.handed_on(ids);
        }
        // Dropped last, after what this read sends.
        let _reading = self.reading();
        let mut stated = Vec::with_capacity(ids.len());
        // What a stat found gone or could not read: its id, its name, its
        // stat's ticket.
        let (mut gone, mut unread) = (Vec::new(), Vec::new());
        let mut early = Vec::new();
        for &id in ids {
            if self.ctx.cancel.is_cancelled() {
                return None;
            }
            let name = {
                let names = self.names.lock();
                let name = names.by_id.get(&id).cloned();
                // Not listed yet (a row of the folder it opened again in
                // place of): read once it is.
                if name.is_none() && !self.listed.load(Ordering::Acquire) {
                    early.push(id);
                }
                name
            };
            let Some(name) = name else {
                continue;
            };
            let mut e = Entry::new(id, name, EntryKind::Unknown);
            let ticket = self.ticket();
            match stat_entry_as(folder, &mut e) {
                Stated::Found => {
                    // Written still as the watcher last said: a stat of it
                    // says so too, rather than drop its mark until told.
                    if !e.is_folder_on_disk() && self.writing.lock().contains(&e.name) {
                        e.metadata.set(
                            crate::entry::keys::WRITING,
                            crate::entry::Value::Bool(true),
                            crate::entry::Provenance::Filesystem,
                        );
                    }
                    stated.push((id, e, ticket));
                }
                Stated::Gone => gone.push((id, e.name, ticket)),
                // There, unread: answered, its row as listed.
                Stated::Unread => unread.push((id, e.name, ticket)),
            }
        }
        #[cfg(test)]
        {
            let hook = self.hydration_at.lock().take();
            if let Some(mut hook) = hook {
                hook();
            }
        }
        let (mut updated, mut rekeyed): (Vec<Entry>, Vec<Entry>) = (Vec::new(), Vec::new());
        // Ids a stat found another file under: a provisional one, or a
        // file another took the place of (an editor saving).
        let mut stale = Vec::new();
        // Each entry's stat's ticket, noted as told once it is
        // (`send_stated`), and what is to be read again.
        let mut tickets = hashing::Map::default();
        let mut again = Vec::new();
        // Left out behind a read begun later that told its row less than
        // this one would (a listing's, which stats nothing; a stat alone
        // where the providers were asked): read again, as asked, or its
        // row stays unread for good, its asker waiting on this answer.
        let mut behind = Vec::new();
        // Of two stats of a name, the one begun later stands, whatever
        // each found (`Names::applies`): a file the watcher found back
        // since is not taken out by a stat that found it gone before.
        let (gone, unread) = {
            let mut names = self.names.lock();
            let fills = needs >= Needs::Providers;
            let mut left_out = |names: &Names, id: EntryId, ticket: u64| {
                let told = names.stated.get(&id).copied().map(Told);
                let as_much = told.is_some_and(|t| t.ticket() >= ticket && (t.filled() || !fills));
                if names.by_id.contains_key(&id) && !as_much {
                    behind.push(id);
                }
            };
            for (id, e, ticket) in stated {
                if !names.newest.applies(&e.name, ticket) {
                    left_out(&names, id, ticket);
                    continue;
                }
                if e.id == id {
                    tickets.insert(id, ticket);
                    updated.push(e);
                } else if names.by_id.contains_key(&id) {
                    names.rekey(id, e.id);
                    tickets.insert(e.id, ticket);
                    stale.push(id);
                    rekeyed.push(e);
                }
            }
            let mut kept = |names: &mut Names, (id, name, ticket): (EntryId, OsString, u64)| {
                let stands = names.newest.applies(&name, ticket);
                if !stands {
                    left_out(names, id, ticket);
                }
                stands.then_some(id)
            };
            let gone: Vec<EntryId> = gone
                .into_iter()
                .filter_map(|read| kept(&mut names, read))
                .collect();
            for id in &gone {
                names.remove_id(*id);
            }
            let unread: Vec<EntryId> = unread
                .into_iter()
                .filter_map(|read| kept(&mut names, read))
                .collect();
            (gone, unread)
        };
        let dir = self.dir();
        let fills = needs >= Needs::Providers;
        if !updated.is_empty() {
            if fills {
                self.fill(&dir, &mut updated);
            }
            again.extend(self.send_stated(ListingEvent::Updated(updated), &tickets));
        }
        if !gone.is_empty() {
            self.send(ListingEvent::Removed(gone));
        }
        if !unread.is_empty() {
            self.send(ListingEvent::Unreadable(unread));
        }
        // The row under the name is the file found there, in its place
        // and its selection.
        if !rekeyed.is_empty() {
            if fills {
                self.fill(&dir, &mut rekeyed);
            }
            again.extend(self.send_stated(
                ListingEvent::Renamed(stale.into_iter().zip(rekeyed).collect()),
                &tickets,
            ));
        }
        // Filled, and left out for a stat alone begun later: read again,
        // its row filled as asked.
        if !again.is_empty() {
            let _ = self.hydrate(&again, priority, Needs::Providers);
        }
        // Each read again takes a ticket later than the read it was left
        // out behind: this ends.
        if !behind.is_empty() {
            let _ = self.hydrate(&behind, priority, needs);
        }
        if !early.is_empty() {
            let mut names = self.names.lock();
            if self.listed.load(Ordering::Acquire) {
                // Listed meanwhile: read now (handed on, all of `ids` are
                // asked again below).
                drop(names);
                let _ = self.hydrate(&early, priority, needs);
            } else {
                names.early.push((early, priority, needs));
            }
        }
        self.handed_on(ids)
    }

    /// `ids` where it was handed on (`hand_on`) as it answered them: what
    /// it sent of them since may have been refused, so all are asked again
    /// of the next folder.
    fn handed_on(&self, ids: &[EntryId]) -> Option<Vec<EntryId>> {
        (self.lost.load(Ordering::Acquire) == HANDED_ON).then(|| ids.to_vec())
    }

    /// The directory itself moved: find where through its descriptor, which
    /// followed it, and tell its holder, which shows it there
    /// (`ListingEvent::Moved`). A directory that is gone, or was put in a
    /// trash, is not followed: how it went, for its listing to say
    /// ([`Shared::lose_as`]). Off Linux it is watched again where it went, and read again
    /// (a rescan): a Mac's watch is of a path (`FSEvents`), Windows' of the
    /// folder holding it too, both left where it was; inotify's follows the
    /// folder itself. Not known where it is now, or not watched there, it
    /// is asked again a while later, and watched again where it is
    /// ([`Shared::ask_again`]). The folders above it where it went are
    /// watched in place of those where it was. Whether it is read now:
    /// not while it waits for a plan of Skwir's to say where it went
    /// ([`Shared::waits_for_a_plan`]).
    fn follow_self(self: &Arc<Self>) -> Result<bool, Went> {
        let before = self.dir();
        let now = match self.found_since(&before) {
            Found::At(now) => now,
            Found::Trashed => return Err(Went::Trashed),
            Found::Copied(to) => return Err(Went::Copied(to)),
            Found::Gone if self.waits_for_a_plan() => return Ok(false),
            Found::Gone => return Err(Went::Gone),
            Found::NotKnown => {
                #[cfg(not(target_os = "linux"))]
                self.ask_again();
                return Ok(true);
            }
        };
        #[cfg(target_os = "linux")]
        if now == before {
            return Ok(true);
        }
        // Where it is shown and watched there, nothing to do; not watched
        // there (its watch refused before), watched again.
        #[cfg(not(target_os = "linux"))]
        let now = {
            if now == before && self.adrift.load(Ordering::Relaxed) == 0 {
                return Ok(true);
            }
            self.watch_where_it_is(&before, now)?
        };
        if now != before {
            self.dir.write().clone_from(&now);
            let at = self.resolved(&now);
            self.watch_above(&at);
            self.counted.moved(&now, &at);
            *self.at.write() = at;
        }
        #[cfg(not(target_os = "linux"))]
        self.changed(watch::Changes {
            rescan: true,
            ..watch::Changes::default()
        });
        if now != before {
            self.send(ListingEvent::Moved(now));
        }
        Ok(true)
    }

    /// Whether the folder, gone from where it was (removed, or moved where
    /// it cannot be found), waits for a step of a plan of Skwir's under way
    /// that may say where it went ([`Shared::step_may_tell_it`]): one that
    /// moves, renames, swaps, puts in a trash or brings back the folder or
    /// a folder above it, which says where it went as it lands
    /// ([`told_moved`]), where a move to another volume copies it, then
    /// deletes it where it was. It waits as long as that step runs, however
    /// long (a folder of many files copied onto a slow drive), and is asked
    /// again as it ends, whatever it did ([`step_ended`]); a step that
    /// tells nothing of it (a deletion) is not waited for. Told already
    /// (the step landed as it was looked for), it waits for what it was
    /// told.
    fn waits_for_a_plan(self: &Arc<Self>) -> bool {
        // Before the steps are looked at: one that ends after finds it
        // waiting (`step_ended`).
        self.waiting.store(true, Ordering::SeqCst);
        // The steps under way first, then what one said: a step says where
        // it moved the folder (`told_moved`) before it is left out of those
        // under way (`Executor::steps_under_way`), so one gone when looked
        // at has said it by the time what it said is looked at. The other
        // way round, a step telling and ending between the two looks was
        // missed, the folder said deleted where the step said it went.
        let meets = self.step_may_tell_it();
        #[cfg(test)]
        {
            let hook = self.between_looks.lock().take();
            if let Some(hook) = hook {
                hook();
            }
        }
        if meets || self.plan_said.lock().is_some() {
            return true;
        }
        self.waiting.store(false, Ordering::SeqCst);
        false
    }

    /// Whether a step of a plan of Skwir's under way may say where the
    /// folder went: one that would tell it as it lands ([`told_moved`]),
    /// however the two spell it ([`Moved`]): what it moves, renames,
    /// swaps, puts in a trash or brings back is the folder or a folder
    /// above it. Not one elsewhere on its volume, nor one that removes it,
    /// which can tell it nothing.
    fn step_may_tell_it(&self) -> bool {
        let steps: Vec<crate::op::Change> = executors()
            .iter()
            .flat_map(|executor| executor.steps_under_way())
            .collect();
        if steps.is_empty() {
            return false;
        }
        let moved = Moved::of(&steps, crate::os_path::as_compared, |holding| {
            crate::os_path::canonical(holding).ok()
        });
        moved
            .said_of(&[self.dir(), self.at()], crate::os_path::as_compared)
            .is_some()
    }

    /// Where the system resolves `dir`, where the folder is now: links
    /// above it followed, as what moves is a folder it is in.
    fn resolved(&self, dir: &Path) -> PathBuf {
        let held = match &*self.folder.read() {
            Folder::Held(held) => Some(Arc::clone(held)),
            Folder::ByPath => None,
        };
        held.and_then(|held| held.0.path_now())
            .or_else(|| crate::os_path::canonical(dir).ok())
            .unwrap_or_else(|| dir.to_path_buf())
    }

    /// Watch the directory found moved to `now` there, before it is said
    /// there, so that nothing done to it there once said goes untold (what
    /// changed before the new watch began is read again): off Linux, where
    /// a watch is of a path (a Mac's `FSEvents`, Windows' of the folder
    /// holding it too). Moved again meanwhile, it is not where it was
    /// watched (notify refuses a path that names nothing, and a watch of a
    /// path it left tells nothing of it), so where it is is asked again
    /// once watched, until it stays ([`watched_where_it_stays`]). Not
    /// watched where it is then (the system refusing, the folder moving on
    /// and on), it is never left to a Mac's watch of where it was, while
    /// Windows' still follows it by its handle, what it holds told; and
    /// where it is is asked again a while later ([`Shared::ask_again`]).
    /// Where it is then (spelled as `before` was reached), or how it went.
    #[cfg(not(target_os = "linux"))]
    fn watch_where_it_is(self: &Arc<Self>, before: &Path, now: PathBuf) -> Result<PathBuf, Went> {
        let followed =
            watched_where_it_stays(now, |at| self.watch(at), || self.found_since(before));
        match followed {
            Followed::Gone => Err(Went::Gone),
            Followed::Trashed => Err(Went::Trashed),
            Followed::Copied(to) => Err(Went::Copied(to)),
            Followed::Watched(now) => {
                self.adrift.store(0, Ordering::Relaxed);
                Ok(now)
            }
            Followed::Unwatched(now) => {
                tracing::warn!("a folder that moved is not watched where it went");
                #[cfg(not(windows))]
                drop(self.watcher.lock().take());
                self.ask_again();
                Ok(now)
            }
        }
    }

    /// Ask again a while later where the directory is ([`ASKED_AGAIN`]),
    /// as if its watch told it moved: not known now (its server not
    /// answering, a folder it went into that may not be looked in, a Mac's
    /// privacy rules), or not watched where it went. Only a few times,
    /// then it is left where it was found last until it is refreshed.
    #[cfg(not(target_os = "linux"))]
    fn ask_again(self: &Arc<Self>) {
        let round = self.adrift.fetch_add(1, Ordering::Relaxed);
        let Some(&wait) = usize::try_from(round)
            .ok()
            .and_then(|round| ASKED_AGAIN.get(round))
        else {
            return;
        };
        let shared = Arc::downgrade(self);
        let cancel = self.ctx.cancel.clone();
        let asked = std::thread::Builder::new()
            .name("skwir-moved".into())
            .spawn(move || {
                let cancelled = cancel.subscribe();
                if cancelled.receiver().recv_timeout(wait).is_ok() {
                    return;
                }
                if let Some(shared) = shared.upgrade() {
                    shared.changed(watch::Changes {
                        moved: true,
                        ..watch::Changes::default()
                    });
                }
            });
        if let Err(error) = asked {
            tracing::warn!("where a folder that moved is is not asked again: {error}");
        }
    }

    /// Where the directory is now ([`Shared::found`]), spelled as `before`,
    /// where it is shown, was reached as far as the two share a folder
    /// ([`spelled_as`]), or `before` itself while it names
    /// the folder still, which the system's path may spell otherwise (in
    /// another case, by a short name, through a junction or a link above
    /// it): that is no move. Asked whenever it may have moved (Windows:
    /// the folder holding it overflowing), it is shown where it was. Put in
    /// a trash, from outside one, it is gone ([`Found::Trashed`]); moved
    /// within a trash or out of it, it moved.
    fn found_since(&self, before: &Path) -> Found {
        match self.found() {
            Found::At(now) => {
                let now = spelled_as(before, now);
                if now != before && self.names_still(before) {
                    Found::At(before.to_path_buf())
                } else if in_a_trash(&now) && !in_a_trash(before) {
                    Found::Trashed
                } else {
                    Found::At(now)
                }
            }
            other => other,
        }
    }

    /// Whether `before`, where the directory is shown, names it still,
    /// links followed (what it was reached by).
    fn names_still(&self, before: &Path) -> bool {
        std::fs::metadata(before)
            .ok()
            .and_then(|meta| super::stat::identity(before, &meta))
            == Some(self.id)
    }

    /// Where the directory is now, as its system says: a directory held,
    /// by what holds it, removed first of all (`Dir::is_unlinked`: Windows
    /// marks one deleted while held, then names it at a path of NTFS's own,
    /// `\$Extend\$Deleted`, where a deletion with POSIX semantics moved it,
    /// which is no place the folder went, and which [`Shared::names_it`]
    /// refuses too); one read by its path, where a plan of Skwir's said it
    /// went first ([`told_moved`]), then by its identity where it, or a
    /// folder above it, was renamed, or in its volume's trash
    /// ([`Shared::found_by_path`]), the folder's lock let go of first: that
    /// reads the folders above it, on a remote's server maybe, and what
    /// lets go of a volume (`hold_nothing`, on the window's thread) waits
    /// for it. Either, gone from where it was where a plan of Skwir's moved
    /// it, made anew where it went: moved to another volume
    /// ([`Found::Copied`]).
    fn found(&self) -> Found {
        let said = self.plan_said.lock().take();
        let held = match &*self.folder.read() {
            Folder::Held(held) => Some(Arc::clone(held)),
            Folder::ByPath => None,
        };
        let Some(held) = held else {
            match said {
                Some(PlanSaid::At(now) | PlanSaid::Moved(now)) if self.names_still(&now) => {
                    return Found::At(now);
                }
                Some(PlanSaid::Moved(now)) if !self.names_still(&self.dir()) && is_folder(&now) => {
                    return Found::Copied(now);
                }
                Some(PlanSaid::Trashed) if !self.names_still(&self.dir()) => return Found::Trashed,
                _ => {}
            }
            return self.found_by_path();
        };
        // Copied by the plan, and deleted where it was: to another volume,
        // or to a trash on another filesystem (a btrfs subvolume's files
        // to the home trash).
        if held.0.is_unlinked() {
            return match said {
                Some(PlanSaid::Moved(now)) if is_folder(&now) => Found::Copied(now),
                Some(PlanSaid::Trashed) => Found::Trashed,
                _ => Found::Gone,
            };
        }
        held.0
            .path_now()
            .map_or(Found::Gone, |now| self.names_it(now))
    }

    /// Whether `now`, the path the system gives the directory held, names
    /// it. Linux's is the kernel's own, " (deleted)" after a removed one's
    /// (`Dir::path_now` leaves that out). Elsewhere a path is asked whether
    /// it names this folder (`stat::identity`): a Mac gives a removed
    /// folder its last path (`F_GETPATH`; GitHub's runner, 2026-12-13: a
    /// folder moved, then removed, never said gone). Only nothing there,
    /// or another file, is the folder gone: a path that cannot be asked
    /// now (a server not answering, a folder above it that may not be
    /// looked in) says nothing of it. On Windows a path in NTFS's own
    /// folder (`\$Extend`, where a deletion with POSIX semantics keeps
    /// what is still open) is no place a folder went, whatever it names.
    // Linux asks nothing of it.
    #[cfg_attr(target_os = "linux", allow(clippy::unused_self))]
    fn names_it(&self, now: PathBuf) -> Found {
        #[cfg(target_os = "linux")]
        {
            Found::At(now)
        }
        #[cfg(not(target_os = "linux"))]
        {
            use std::io::ErrorKind;
            #[cfg(windows)]
            if in_ntfs_own(&now) {
                return Found::Gone;
            }
            match std::fs::symlink_metadata(&now) {
                Ok(meta) => match super::stat::identity(&now, &meta) {
                    Some(id) if id == self.id => Found::At(now),
                    Some(_) => Found::Gone,
                    None => Found::NotKnown,
                },
                Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                    Found::Gone
                }
                Err(_) => Found::NotKnown,
            }
        }
    }

    /// Whether the directory was removed. inotify cannot say so while we
    /// hold it open (the inode outlives its name until we close it), but a
    /// removed directory has no links left; its children's removal is the
    /// event that brings us here. A Mac's APFS may count a removed folder's
    /// links still: there a folder whose last path (`F_GETPATH`) names
    /// another file now, or nothing, is removed too (GitHub's runner,
    /// 2026-12-13: a folder moved, then removed before its new watch began,
    /// never said gone); one that cannot be asked now is not
    /// ([`Shared::names_it`]).
    fn is_unlinked(&self, folder: &Opened) -> bool {
        match folder {
            #[cfg(target_os = "macos")]
            Opened::Held(held) => {
                held.0.is_unlinked()
                    || held
                        .0
                        .path_now()
                        .is_some_and(|now| matches!(self.names_it(now), Found::Gone))
            }
            #[cfg(not(target_os = "macos"))]
            Opened::Held(held) => held.0.is_unlinked(),
            // Read by its path: another folder there now is this one gone.
            Opened::Now { dir, .. } => dir.identity().is_ok_and(|id| id != self.id),
        }
    }

    /// The folder as a read finds it: the one held, or opened from its
    /// path now.
    fn opened(&self) -> std::io::Result<Opened> {
        if let Folder::Held(held) = &*self.folder.read() {
            return Ok(Opened::Held(Arc::clone(held)));
        }
        let dir = self.dir();
        #[cfg(test)]
        self.opens.fetch_add(1, Ordering::Relaxed);
        let opened = Dir::open(&dir)?;
        // Counted by where the system resolved it too: a read through a
        // link holds the volume the link leads to.
        let held = Held::new(&dir, &self.at());
        Ok(Opened::Now {
            dir: opened,
            _held: held,
        })
    }

    /// Where a folder read by its path is now: where it was while it
    /// names it still; on a Mac and Windows, where its volume says the
    /// file of its number is ([`Shared::asked_of_its_volume`]), wherever
    /// it went on it; where it, or a folder above it, was renamed within the folder
    /// that held it ([`moved_in`]: the first folder above it still there),
    /// found there by its identity; in its volume's trash
    /// ([`Shared::trashed_on_its_volume`]). Gone otherwise (moved elsewhere,
    /// removed): a watch tells that a folder moved, never where.
    fn found_by_path(&self) -> Found {
        let before = self.dir();
        if self.names_still(&before) {
            return Found::At(before);
        }
        let Some((folder, moved, below)) = moved_in(&before) else {
            return Found::Gone;
        };
        #[cfg(any(target_os = "macos", windows))]
        if let Some(now) = self.asked_of_its_volume(folder) {
            return Found::At(now);
        }
        if let Some(name) = self.named_in(folder, below, |_| true) {
            return Found::At(joined(&folder.join(name), below));
        }
        if self.trashed_on_its_volume(&before, folder, moved, below) {
            Found::Trashed
        } else {
            Found::Gone
        }
    }

    /// Where the volume `folder` is on says this folder is now, by its
    /// number, while that path names it (its identity): a Mac's
    /// (`Dir::path_of`, `fsgetpath`: APFS and HFS+ keep a map of their
    /// files' numbers), Windows' (`win::path_of`, `OpenFileById`: NTFS),
    /// nothing held after. `None` where the volume cannot say (one that
    /// keeps no such map: FAT and exFAT, a server's, probably), or it is no
    /// more.
    #[cfg(any(target_os = "macos", windows))]
    fn asked_of_its_volume(&self, folder: &Path) -> Option<PathBuf> {
        #[cfg(target_os = "macos")]
        let now = Dir::open(folder).ok()?.path_of(self.id.ino).ok()?;
        #[cfg(windows)]
        let now =
            super::win::path_of(&super::win::open(folder, false, true).ok()?, self.id.ino).ok()?;
        self.names_still(&now).then_some(now)
    }

    /// Whether a folder read by its path, gone from `before`, was put in
    /// its volume's trash, or the folder above it that `moved` names in
    /// `folder`, what is `below` it in it: a trash at the top of its volume
    /// (`reach::volume_of`, from memory) holds it. On every Unix,
    /// freedesktop's (`.Trash-<uid>/files`, `.Trash/<uid>/files`) and a
    /// Mac's (`.Trashes/<uid>`), a drive going from one system to another,
    /// under its name or one that begins with it (a name taken there is
    /// given a number, or a time); on Windows, its Recycle Bin
    /// ([`Shared::in_its_recycle_bin`]).
    fn trashed_on_its_volume(
        &self,
        before: &Path,
        folder: &Path,
        moved: &OsStr,
        below: &Path,
    ) -> bool {
        if in_a_trash(before) {
            return false;
        }
        let Some(top) = super::reach::volume_of(before) else {
            return false;
        };
        #[cfg(windows)]
        {
            self.in_its_recycle_bin(&top, folder, moved, below)
        }
        #[cfg(unix)]
        {
            // Where a folder came from is told by name here.
            let _ = folder;
            let uid = rustix::process::getuid().as_raw().to_string();
            let trashes = [
                top.join(format!(".Trash-{uid}")).join("files"),
                top.join(".Trash").join(&uid).join("files"),
                top.join(".Trashes").join(&uid),
            ];
            let named = |held: &OsStr| {
                held.as_encoded_bytes()
                    .starts_with(moved.as_encoded_bytes())
            };
            trashes
                .iter()
                .any(|trash| self.named_in(trash, below, named).is_some())
        }
    }

    /// Whether the Recycle Bin at the top of the volume `top` holds this
    /// folder, or the folder above it that `moved` names in `folder`, what
    /// is `below` it in it. A drive Windows calls fixed keeps one (a USB
    /// disk, which Skwir reads by its path); a stick, a card and a share
    /// keep none: there it was deleted. Each user's that may be read
    /// (`$Recycle.Bin\<SID>`: a user's alone on NTFS, anyone's on FAT, a
    /// folder put there by another being in the trash too): by its identity
    /// among its items (`$R…`), else by what its records say was put there
    /// from `folder` under that name since it was opened
    /// ([`recycled_from`]), as a volume that numbers a folder anew as it
    /// moves keeps it (FAT, exFAT: the folder itself put there is another
    /// file to it; what is below a folder above put there is not).
    #[cfg(any(windows, all(test, target_os = "linux")))]
    fn in_its_recycle_bin(&self, top: &Path, folder: &Path, moved: &OsStr, below: &Path) -> bool {
        let Ok(bins) = std::fs::read_dir(top.join("$Recycle.Bin")) else {
            return false;
        };
        let item = |name: &OsStr| name.as_encoded_bytes().starts_with(b"$R");
        bins.flatten()
            .filter(|bin| bin.file_name().as_encoded_bytes().starts_with(b"S-"))
            .any(|bin| {
                let bin = bin.path();
                self.named_in(&bin, below, item).is_some()
                    || recycled_from(&bin, folder, moved, self.opened_at)
            })
    }

    /// The name in the folder at `folder`, of the names `takes` takes, that
    /// is this folder, or holds it at `below`, by its identity; `None`
    /// where none is or does.
    fn named_in(
        &self,
        folder: &Path,
        below: &Path,
        takes: impl Fn(&OsStr) -> bool,
    ) -> Option<OsString> {
        let held = Dir::open(folder).ok()?;
        let mut names = held.read().ok()?;
        names.find_map(|ent| {
            let ent = ent.ok()?;
            if !matches!(ent.kind, EntryKind::Directory | EntryKind::Unknown) || !takes(&ent.name) {
                return None;
            }
            let found = if below.as_os_str().is_empty() {
                let mut e = Entry::new(EntryId::UNKNOWN, ent.name.clone(), EntryKind::Unknown);
                stat_entry_as(&held, &mut e) == Stated::Found && e.file() == self.id
            } else {
                self.names_still(&folder.join(&ent.name).join(below))
            };
            found.then_some(ent.name)
        })
    }

    /// Hold nothing of it from now on: its volume is about to be let go
    /// of (ADR-149, amended). What it held closes in the shared lane.
    fn hold_nothing(&self) {
        // Held by nothing for good, whatever a step let go of.
        self.rehold.store(false, Ordering::Release);
        let before = std::mem::replace(&mut *self.folder.write(), Folder::ByPath);
        if let Folder::Held(held) = before {
            self.ctx.scheduler.spawn_in(
                Lane::SHARED,
                Priority::Background,
                "fs.close",
                CancelToken::new(),
                move || drop(held),
            );
        }
    }

    /// A step of Skwir's is about to move or remove it, or a folder above
    /// it ([`SteppedAway`]): what it holds is let go of, here, and it is
    /// read again once the step is done with it ([`read_again`]), held
    /// again where it held its folder ([`Shared::hold_again`]). A read
    /// under way holds the folder until it ends, which the step waits for
    /// ([`wait_let_go_below`]).
    fn let_go_for_a_step(&self) {
        self.to_read_again.store(true, Ordering::Release);
        let before = std::mem::replace(&mut *self.folder.write(), Folder::ByPath);
        if let Folder::Held(held) = before {
            self.rehold.store(true, Ordering::Release);
            drop(held);
        }
    }

    /// Held again where it is now, if it held its folder before a step of
    /// Skwir's let go of it ([`Shared::let_go_for_a_step`]): read where it
    /// is first (`apply_changes`, after where it went is asked), on its
    /// worker. Not while a step lets go of it still, nor once its volume
    /// is about to be let go of (`hold_nothing`); where its path names
    /// another folder now, or none, it is left read by its path, for what
    /// reads it next to say so.
    fn hold_again(&self) {
        if !self.rehold.load(Ordering::Acquire) || self.letting_go() {
            return;
        }
        let dir = self.dir();
        let Ok(folder) = Dir::open(&dir) else {
            return;
        };
        if folder.identity().ok() != Some(self.id) {
            return;
        }
        let at = folder.path_now().unwrap_or_else(|| dir.clone());
        {
            let mut held = self.folder.write();
            if !matches!(*held, Folder::ByPath) || !self.rehold.swap(false, Ordering::AcqRel) {
                return;
            }
            *held = Folder::Held(Arc::new((folder, Held::new(&dir, &at))));
        }
        // A step that began to let go of it meanwhile looked at the folder
        // before it was held: let go of again.
        if self.counted.stepped_away() {
            self.let_go_for_a_step();
        }
    }

    /// The folder is gone: said so, once no plan of Skwir's that may say
    /// where it went runs ([`Shared::waits_for_a_plan`]).
    fn lose_self(self: &Arc<Self>) {
        if self.waits_for_a_plan() {
            return;
        }
        self.lose_as(Went::Gone);
    }

    /// The folder went as `went` says, which its listing says in place of
    /// its files, followed still where it was put in a trash
    /// ([`Shared::trashed`]), or shows where it went made anew
    /// ([`Shared::shown_at`]).
    fn lose_as(self: &Arc<Self>, went: Went) {
        match went {
            Went::Copied(to) => self.shown_at(to),
            Went::Gone => self.lose(crate::ListingError::missing(crate::words!(
                fs_folder_gone = "This folder was deleted or is no longer available.",
                note = "Shown in place of a folder's files: the folder shown went away (deleted, or its drive or server let go)."
            ))),
            Went::Trashed => self.trashed(crate::ListingError::missing(crate::words!(
                fs_folder_trashed = "This folder was moved to the trash.",
                note = "Shown in place of a folder's files: the folder shown was put in the trash (the Recycle Bin on Windows), by Skwir, another application or a command."
            ))),
        }
    }

    /// Put in a trash: its rows go and its listing says so (`error`), as a
    /// folder lost's, but it is kept, its watch and what holds it, and
    /// followed ([`Shared::from_trash`]): brought back (an Undo, Restore,
    /// another program), it is listed again ([`Shared::back_from_trash`]).
    /// Its listing lets go of it as it opens another folder in its place
    /// (a refresh finding one at its path), closes, or its volume is let go
    /// of ([`Shared::lose`]).
    fn trashed(self: &Arc<Self>, error: crate::ListingError) {
        let mut names = self.names.lock();
        if self.lost.load(Ordering::Acquire) != LISTED {
            return;
        }
        self.lost.store(TRASHED, Ordering::Release);
        self.listed.store(false, Ordering::Release);
        let ids = std::mem::take(&mut *names).ids();
        if !ids.is_empty() {
            self.tx.send(ListingEvent::Removed(ids));
        }
        self.tx.send(ListingEvent::Error(error));
    }

    /// What its watches, or a plan of Skwir's, told of a folder put in a
    /// trash ([`Shared::trashed`]): where it is asked, as when it moved.
    /// Brought back out of the trash, it is listed again there
    /// ([`Shared::back_from_trash`]); brought back as a copy, from a trash
    /// on another filesystem (a plan's restore, its undo), the folder made
    /// there is shown ([`Shared::shown_at`]), as one moved to another
    /// volume is: an Undo means the same on every filesystem. Anything
    /// else (in a trash still, removed with the trash emptied, not found
    /// where its volume cannot name it) leaves it as it is, its message as
    /// true as it was, and a refresh opening its path again.
    fn from_trash(self: &Arc<Self>, c: &watch::Changes) {
        if !(c.moved || c.deleted || c.rescan) {
            return;
        }
        match self.found_since(&self.dir()) {
            Found::At(_) => self.back_from_trash(),
            Found::Copied(to) => self.shown_at(to),
            _ => {}
        }
    }

    /// Brought back from the trash: listed again where it came back to, as
    /// it was opened, by its listing while it still holds it. Its listing
    /// then shows it there (`ListingEvent::Moved` where that is elsewhere),
    /// its rows read anew, and `Complete` ends what it said.
    fn back_from_trash(self: &Arc<Self>) {
        let Some(slot) = self.slot.upgrade() else {
            return;
        };
        {
            let slot = slot.lock();
            if !slot.as_ref().is_some_and(|held| Arc::ptr_eq(held, self)) {
                return;
            }
            let _names = self.names.lock();
            if self.lost.load(Ordering::Acquire) != TRASHED {
                return;
            }
            self.lost.store(LISTED, Ordering::Release);
        }
        match self.follow_self() {
            Ok(true) => self.list(&self.ctx.cancel.child(), None, false),
            // Gone again meanwhile: what a plan under way says, or not.
            Ok(false) => {}
            Err(went) => self.lose_as(went),
        }
    }

    /// Whether it was put in a trash, and is followed still
    /// ([`Shared::trashed`]).
    fn is_trashed(&self) -> bool {
        self.lost.load(Ordering::Acquire) == TRASHED
    }

    /// Lost to the folder its listing opened in its place (a folder put in
    /// a trash, a refresh finding another at its path): nothing more of it
    /// is sent.
    fn replaced(&self) {
        let _names = self.names.lock();
        if !matches!(self.lost.load(Ordering::Acquire), LOST_MISSING | LOST_LEFT) {
            self.lost.store(LOST_MISSING, Ordering::Release);
        }
    }

    /// Whether it was lost ([`Shared::lose`]) or handed on
    /// ([`Shared::hand_on`]): nothing of it is sent any more.
    fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Acquire) != LISTED
    }

    /// The folder is gone, or its volume was let go of: its entries go,
    /// its listing fails with `error`, and its listing lets go of it, its
    /// directory and its watch closed in the shared lane, so a refresh
    /// opens the folder again from its path. Its volume gone is said over
    /// a deletion told before, never the other way, and either over a trash
    /// ([`Shared::trashed`]); one handed on says nothing. Said under the
    /// names' lock, as every event it sends ([`Shared::send`]): what
    /// another worker sends after is refused, and two losses told at once
    /// leave the stronger last.
    fn lose(self: &Arc<Self>, error: crate::ListingError) {
        let rank = if error.kind == crate::location::Failure::Left {
            LOST_LEFT
        } else {
            LOST_MISSING
        };
        let first = {
            let mut names = self.names.lock();
            let before = self.lost.load(Ordering::Acquire);
            if before == HANDED_ON || before >= rank {
                return;
            }
            self.lost.store(rank, Ordering::Release);
            if before == LISTED {
                let ids = std::mem::take(&mut *names).ids();
                if !ids.is_empty() {
                    self.tx.send(ListingEvent::Removed(ids));
                }
            }
            self.tx.send(ListingEvent::Error(error));
            // Put in a trash, it was kept: let go of now.
            matches!(before, LISTED | TRASHED)
        };
        if first {
            self.let_go_of_self();
        }
    }

    /// Moved by a plan of Skwir's to another volume, or brought back from
    /// a trash on another filesystem, made anew at `to` ([`Found::Copied`]):
    /// its listing shows the folder there in its place, in its place in the
    /// history (`ListingEvent::Redirect`, the last it sends), and lets go
    /// of this one, as of one lost.
    fn shown_at(self: &Arc<Self>, to: PathBuf) {
        {
            let _names = self.names.lock();
            if !matches!(self.lost.load(Ordering::Acquire), LISTED | TRASHED) {
                return;
            }
            self.lost.store(LOST_MISSING, Ordering::Release);
            self.tx
                .send(ListingEvent::Redirect(Location::from_path(to)));
        }
        self.let_go_of_self();
    }

    /// Taken out of its listing, which opens its path again on a refresh,
    /// and let go of: its directory and its watch closed in the shared lane.
    fn let_go_of_self(self: &Arc<Self>) {
        let taken = self.slot.upgrade().and_then(|slot| {
            let mut slot = slot.lock();
            slot.as_ref()
                .is_some_and(|held| Arc::ptr_eq(held, self))
                .then(|| slot.take())
                .flatten()
        });
        if let Some(taken) = taken {
            let_go(&self.ctx, taken);
        }
    }

    /// Hand it on to the listing that opens its path again
    /// (`OpenLocation::reopen`): nothing more of it is sent, under the
    /// lock every event it sends is sent under. The entries it listed, for
    /// the next listing to take out those it lists no more; `None` when it
    /// was lost before, its entries gone with it.
    fn hand_on(&self) -> Option<Vec<EntryId>> {
        let early = {
            let mut names = self.names.lock();
            if self.is_lost() {
                return None;
            }
            self.lost.store(HANDED_ON, Ordering::Release);
            (names.ids(), std::mem::take(&mut names.early))
        };
        // What was asked of it and not read yet, asked of the next one.
        let (ids, early) = early;
        for (asked, priority, needs) in early {
            self.hand_over(asked, priority, needs);
        }
        Some(ids)
    }

    /// Whether `dir` leads to this folder still, and its watch goes on:
    /// what a volume mounted at or above it (`reopen`) leaves as it is.
    /// Opens `dir`: on a worker, in its lane.
    fn is_at(&self, dir: &Path) -> bool {
        !self.is_lost()
            && self.watcher.lock().is_some()
            && Dir::open(dir)
                .and_then(|folder| folder.identity())
                .is_ok_and(|id| id == self.id)
    }

    /// Watch the folder at `dir`, in place of any watch before. The watcher
    /// holds the listing weakly: closing it lets go of both. Whether it is
    /// watched there: where the system refuses (`dir` names nothing now,
    /// its watches are used up), the watch before is kept.
    fn watch(self: &Arc<Self>, dir: &Path) -> bool {
        let weak = Arc::downgrade(self);
        match watch::watch(dir, Duration::from_millis(50), &self.ctx.cancel, move |c| {
            if let Some(s) = weak.upgrade() {
                s.changed(c);
            }
        }) {
            Ok(watcher) => {
                *self.watcher.lock() = Some(watcher);
                true
            }
            Err(error) => {
                tracing::warn!("watch unavailable: {error}");
                false
            }
        }
    }

    /// Watch the folders above the folder, which the system resolves at
    /// `at`, for their moves, in place of those watched before: one that
    /// moves moves it ([`Shared::follow_self`]).
    fn watch_above(self: &Arc<Self>, at: &Path) {
        let weak = Arc::downgrade(self);
        match watch::watch_above(at, Duration::from_millis(50), &self.ctx.cancel, move |c| {
            if let Some(s) = weak.upgrade() {
                s.changed(c);
            }
        }) {
            Ok(above) => *self.above.lock() = Some(above),
            Err(error) => tracing::warn!("the folders above a folder are not watched: {error}"),
        }
    }

    /// Changes the watcher told, on its thread: handed to a worker.
    fn changed(self: &Arc<Self>, c: watch::Changes) {
        {
            let mut changes = self.changes.lock();
            match &mut changes.0 {
                Some(before) => before.merge(c),
                None => changes.0 = Some(c),
            }
            if std::mem::replace(&mut changes.1, true) {
                return;
            }
        }
        let s = Arc::clone(self);
        self.ctx.scheduler.spawn_in(
            self.lane,
            Priority::Visible,
            "fs.changes",
            self.ctx.cancel.clone(),
            move || {
                loop {
                    let c = {
                        let mut changes = s.changes.lock();
                        let Some(c) = changes.0.take() else {
                            changes.1 = false;
                            return;
                        };
                        c
                    };
                    s.apply_changes(c);
                }
            },
        );
    }

    fn apply_changes(self: &Arc<Self>, c: watch::Changes) {
        let trashed = match self.lost.load(Ordering::Acquire) {
            LISTED => false,
            TRASHED => true,
            _ => return,
        };
        // A drive Windows lets go of (its Eject asked, ADR-149, 16): what
        // its watch told before it was let go of is not read there, which
        // would hold the drive. Should the drive stay, the rescan it is told
        // once watched again covers it; gone, it is told its folder went.
        if self.letting_go() {
            return;
        }
        // Its filesystem let go of by its automounter, unused a while
        // (ADR-149): no folder going, as it is mounted again as it is
        // looked up. Nothing of its path is read now (that would mount it);
        // it stays shown, read by its path, its watch ended with the
        // filesystem, and a mount made there again opens it anew (`is_at`).
        if c.unmounted && super::reach::on_demand(&self.dir()) {
            drop(self.watcher.lock().take());
            return;
        }
        if trashed {
            self.from_trash(&c);
            return;
        }
        // Told moved too (a plan of Skwir's said where it went, a watch
        // that it moved before it went): where it is is asked.
        if c.deleted && !c.moved {
            self.lose_self();
            return;
        }
        if c.moved {
            match self.follow_self() {
                Ok(true) => {}
                // Waits for a plan to say where it went: nothing read now.
                Ok(false) => return,
                Err(went) => {
                    self.lose_as(went);
                    return;
                }
            }
        }
        // Let go of for a step of Skwir's: held again where it is now.
        self.hold_again();
        // Opened once for what follows: read by its path, the folder there
        // now tells whether this one went.
        let folder = match self.opened() {
            Ok(folder) => folder,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.lose_self();
                return;
            }
            // Not there to read now: its watch or the mounts say what
            // comes next.
            Err(_) => return,
        };
        if self.is_unlinked(&folder) {
            self.lose_self();
            return;
        }
        if c.itself {
            self.send(ListingEvent::Changed);
        }
        if c.rescan {
            let prev = self.names.lock().ids();
            // A rescan says nothing of what is written still, and a name
            // re-listed keeps what its row held: those marked are told
            // again, unmarked, as any change of them is.
            let marked = std::mem::take(&mut *self.writing.lock());
            self.list(&self.ctx.cancel.child(), Some(prev), false);
            if !marked.is_empty() {
                self.apply_changes(watch::Changes {
                    names: marked,
                    ..watch::Changes::default()
                });
            }
            return;
        }
        let mut added = Vec::new();
        let mut removed = Vec::new();
        // Names another file took (a rename onto them), each with the id
        // it held.
        let mut replaced = Vec::new();
        // A companion keeps its file's notes (ADR-028: a Mac's `._x`, a
        // sidecar): when it changes, the file's notes did.
        let writing = c.writing;
        {
            let mut marked = self.writing.lock();
            for name in &c.names {
                if writing.contains(name) {
                    marked.insert(name.clone());
                } else {
                    marked.remove(name);
                }
            }
        }
        let mut told = c.names;
        let owners: Vec<std::ffi::OsString> = told
            .iter()
            .filter_map(|n| self.ctx.companions.owner(n))
            .collect();
        told.extend(owners);
        let renamed = &c.renamed;
        // Dropped last, after what this read sends.
        let _reading = self.reading();
        // Each entry's stat's ticket (`send_stated`): taken after what is
        // written was noted above, as a hydration's after it reads it.
        let mut tickets = hashing::Map::default();
        // Reads `name`; where it was told renamed, what it leads to is
        // read after (`leads`), and a listed file gone under it is looked
        // for (`gone`). False once cancelled.
        let mut read = |name: &OsString, leads: &mut Vec<OsString>, gone: &mut Vec<FileId>| {
            if self.ctx.cancel.is_cancelled() {
                return false;
            }
            let mut e = Entry::new(EntryId::UNKNOWN, name.clone(), EntryKind::Unknown);
            let ticket = self.ticket();
            let mut stated = stat_entry_as(&folder, &mut e);
            if stated == Stated::Unread {
                // There, unread: what is listed of it stays.
                return true;
            }
            let told_renamed = renamed.contains(name);
            // A volume that takes a name for another (its case, on a Mac
            // and Windows) finds a file renamed by its old name: told so,
            // that name is gone, and the one the file is stored under is
            // read after, so that the two pair (`pair_changes`).
            if stated == Stated::Found
                && told_renamed
                && let Some(stored) = super::stat::stored_in(&folder, name)
                && stored != *name
            {
                stated = Stated::Gone;
                leads.push(stored);
            }
            // Another program writes it still (ADR-135).
            if writing.contains(name) && !e.is_folder_on_disk() {
                e.metadata.set(
                    crate::entry::keys::WRITING,
                    crate::entry::Value::Bool(true),
                    crate::entry::Provenance::Filesystem,
                );
            }
            let mut names = self.names.lock();
            // A stat of it begun later applied already (a hydration's that
            // found it gone, or another file there): it stands.
            if !names.newest.applies(name, ticket) {
                return true;
            }
            if stated == Stated::Found {
                // A rename onto this name leaves the id it replaced stale.
                if let Some(stale) = names.insert(e.id, name.clone()) {
                    removed.push(stale);
                    replaced.push((stale, e.id));
                }
                tickets.insert(e.id, ticket);
                added.push(e);
            } else if let Some(id) = names.remove_name(name) {
                removed.push(id);
                if told_renamed && cfg!(target_os = "macos") {
                    gone.push(id.file);
                }
            }
            true
        };
        let (mut leads, mut gone) = (Vec::new(), Vec::new());
        for name in &told {
            if !read(name, &mut leads, &mut gone) {
                return;
            }
        }
        // A Mac tells a rename's two names alone, the second maybe in a
        // later window: a file gone under a name told renamed is looked
        // for where it is now (`Dir::path_of`), and its new name here read
        // too, so that the two pair. Not where its program makes inode
        // numbers up, which the volume never gave.
        #[cfg(target_os = "macos")]
        if !gone.is_empty() && folder.mount().is_ok_and(|mount| mount == 0) {
            leads.extend(gone.iter().filter_map(|file| {
                let now = folder.path_of(file.ino).ok()?;
                now.file_name().map(OsStr::to_os_string)
            }));
        }
        // Each once, neither told (read already) nor listed: what a name
        // told led to, which did not change itself.
        if !leads.is_empty() {
            let mut once = std::collections::HashSet::new();
            {
                let names = self.names.lock();
                leads.retain(|name| {
                    !told.contains(name)
                        && !names.by_name.contains_key(name)
                        && once.insert(name.clone())
                });
            }
            for name in &leads {
                if !read(name, &mut Vec::new(), &mut Vec::new()) {
                    return;
                }
            }
        }
        let (removed, mut renamed, mut added) = pair_changes(removed, added, replaced);
        if !removed.is_empty() {
            self.send(ListingEvent::Removed(removed));
        }
        // Changed entries arrive stat-ed; give providers their turn so
        // fields such as tags survive the update.
        if !renamed.is_empty() {
            let (olds, mut news): (Vec<EntryId>, Vec<Entry>) = renamed.drain(..).unzip();
            self.fill(&self.dir(), &mut news);
            let again = self.send_stated(
                ListingEvent::Renamed(olds.into_iter().zip(news).collect()),
                &tickets,
            );
            self.ask(&again, Priority::Visible, Needs::Providers);
        }
        if !added.is_empty() {
            self.fill(&self.dir(), &mut added);
            let again = self.send_stated(ListingEvent::Added(added), &tickets);
            self.ask(&again, Priority::Visible, Needs::Providers);
        }
    }
}

/// Where a folder that was at `before` is `now` (a path its system
/// resolved: links followed, each name as the volume keeps it, by its long
/// name on Windows), spelled as `before` was reached as far as the two
/// share a folder: the nearest folder above `before` still there that is
/// one above `now` too, known by its identity. Renamed, or a folder above
/// it renamed, it keeps the address it was reached by (through a link, a
/// short name, another case), as a step of Skwir's says it. Stats the
/// folders above `now`, then those above `before` until one is among
/// them: linear in their depth, on the listing's worker.
fn spelled_as(before: &Path, now: PathBuf) -> PathBuf {
    if before.parent() == now.parent() {
        return now;
    }
    let id = |p: &Path| {
        std::fs::metadata(p)
            .ok()
            .and_then(|meta| super::stat::identity(p, &meta))
    };
    // The nearest of each identity: one folder at two depths is none of
    // a path's.
    let mut above_now: hashing::Map<crate::entry::FileId, &Path> = hashing::Map::default();
    for is_in in now.ancestors().skip(1) {
        if let Some(folder) = id(is_in) {
            above_now.entry(folder).or_insert(is_in);
        }
    }
    let shared = before.ancestors().skip(1).find_map(|was_in| {
        let is_in = *above_now.get(&id(was_in)?)?;
        Some((was_in, now.strip_prefix(is_in).ok()?))
    });
    match shared {
        Some((was_in, below)) => joined(was_in, below),
        None => now,
    }
}

/// What a batch of a watcher's changes sends, from the ids that went
/// (`removed`), the entries that came (`added`) and the names another file
/// took (`replaced`: the id each held, and the one it holds now): what
/// still went, the renames, and what still came. Each id and entry is
/// found by a map, never by a walk of the others: a bulk rename lands
/// thousands of changes in one batch.
fn pair_changes(
    mut removed: Vec<EntryId>,
    mut added: Vec<Entry>,
    replaced: Vec<(EntryId, EntryId)>,
) -> (Vec<EntryId>, Vec<(EntryId, Entry)>, Vec<Entry>) {
    let arrived: hashing::Set<EntryId> = added.iter().map(|e| e.id).collect();
    removed.retain(|id| !arrived.contains(id));
    // A file renamed within the folder is gone under its old name and come
    // under its new one: a rename, so its row keeps its place and its
    // selection.
    let mut renamed = renames(&mut removed, &mut added);
    // A name another file took is its row still, unless its file was
    // renamed: an editor saves by writing a new file and renaming it onto
    // the name (gedit, Kate, VS Code), and what was selected there stays
    // so, as in Dolphin and Nautilus. A file renamed onto it from beside it
    // is both.
    if !replaced.is_empty() {
        let mut removed_at: hashing::Map<EntryId, usize> = hashing::Map::default();
        for (i, id) in removed.iter().enumerate() {
            removed_at.entry(*id).or_insert(i);
        }
        let mut added_at: hashing::Map<EntryId, usize> = hashing::Map::default();
        for (i, e) in added.iter().enumerate() {
            added_at.entry(e.id).or_insert(i);
        }
        let mut renamed_at: hashing::Map<EntryId, usize> = hashing::Map::default();
        for (i, (_, e)) in renamed.iter().enumerate() {
            renamed_at.entry(e.id).or_insert(i);
        }
        let mut went = vec![false; removed.len()];
        let mut came: Vec<Option<Entry>> = added.into_iter().map(Some).collect();
        for (stale, now) in replaced {
            let Some(r) = removed_at.remove(&stale) else {
                continue;
            };
            went[r] = true;
            let entry = match added_at.remove(&now).and_then(|a| came[a].take()) {
                Some(entry) => entry,
                None => match renamed_at.get(&now) {
                    Some(&at) => renamed[at].1.clone(),
                    None => continue,
                },
            };
            renamed_at.entry(now).or_insert(renamed.len());
            renamed.push((stale, entry));
        }
        let mut went = went.into_iter();
        removed.retain(|_| !went.next().unwrap_or(false));
        added = came.into_iter().flatten().collect();
    }
    (removed, renamed, added)
}

/// The renames among a batch's changes, taken out of `removed` and
/// `added`: a file one of whose names went and one came. A file that lost
/// or gained several names at once is left as it is: which name became
/// which cannot be told. What is left keeps its order.
fn renames(removed: &mut Vec<EntryId>, added: &mut Vec<Entry>) -> Vec<(EntryId, Entry)> {
    let count =
        |files: &mut hashing::Map<FileId, usize>, file| *files.entry(file).or_default() += 1;
    let (mut gone, mut came) = (hashing::Map::default(), hashing::Map::default());
    for id in removed.iter() {
        count(&mut gone, id.file);
    }
    for e in added.iter() {
        count(&mut came, e.file());
    }
    let one = |files: &hashing::Map<FileId, usize>, file| files.get(&file) == Some(&1);
    // Where each file gone under one name went: found by its file, not by a
    // walk of `removed` for each one that came.
    let mut gone_at: hashing::Map<FileId, usize> = removed
        .iter()
        .enumerate()
        .filter(|(_, id)| one(&gone, id.file))
        .map(|(i, id)| (id.file, i))
        .collect();
    let mut went = vec![false; removed.len()];
    let mut renamed = Vec::new();
    let mut left = Vec::with_capacity(added.len());
    for e in std::mem::take(added) {
        let file = e.file();
        match gone_at.remove(&file).filter(|_| one(&came, file)) {
            Some(at) => {
                went[at] = true;
                renamed.push((removed[at], e));
            }
            None => left.push(e),
        }
    }
    *added = left;
    let mut went = went.into_iter();
    removed.retain(|_| !went.next().unwrap_or(false));
    renamed
}

impl OpenLocation for PathLocation {
    fn location(&self) -> &Location {
        &self.location
    }

    fn holds(&self) -> Option<PathBuf> {
        Some(self.held.read().clone().unwrap_or_else(|| self.dir.clone()))
    }

    fn lane(&self) -> Option<Lane> {
        self.shared.lock().as_ref().map(|shared| shared.lane)
    }

    fn events(&self) -> &Receiver<ListingEvent> {
        &self.rx
    }

    /// A job per batch: a request for a whole folder (a sort by size asks
    /// for every entry) is stat-ed by several workers at once, and its
    /// answers arrive a batch at a time, each an event the UI applies
    /// within a frame, not one holding them all.
    /// Asked while it opens its folder again (`reopen`), of the one it
    /// opens: every id is answered (`hydrate_held`).
    fn hydrate(&self, ids: &[EntryId], priority: Priority) {
        self.read(ids, Needs::Providers, priority);
    }

    /// As `hydrate`, its entries filled by the metadata providers only
    /// where `needs` reads what they say: an order by a date is made once
    /// its entries are stat-ed (ADR-121, amended 2026-11-24).
    fn read(&self, ids: &[EntryId], needs: Needs, priority: Priority) {
        if ids.is_empty() {
            return;
        }
        hydrate_held(&self.shared, &self.opening, ids.to_vec(), priority, needs);
    }

    fn path_of(&self, id: EntryId) -> Option<PathBuf> {
        let shared = self.shared.lock().clone()?;
        let name = shared.names.lock().by_id.get(&id).cloned()?;
        Some(shared.dir().join(name))
    }

    fn refresh(&self) {
        let previous = self.shared.lock().as_ref().map(|s| s.names.lock().ids());
        self.start_listing(previous);
    }

    /// Lost with its volume, an open under way too: told in `Opening`
    /// first, then the folder held looked at, as an open looks at `Opening`
    /// once it holds its folder (`open_folder`).
    fn volume_gone(&self, error: crate::ListingError) {
        self.opening.lock().gone = Some(error.clone());
        let shared = self.shared.lock().clone();
        match shared {
            Some(shared) => shared.lose(error),
            // Lost already, never opened, or an open under way, which is
            // lost as it ends: said now all the same, which says more than
            // a deletion told before.
            None => {
                self.tx.send(ListingEvent::Error(error));
            }
        }
    }

    /// Holds nothing from now on, what an open under way finds too: told
    /// in `Opening` first, then the folder held looked at (`volume_gone`).
    fn hold_nothing(&self) -> bool {
        self.opening.lock().hold_nothing = true;
        if let Some(shared) = self.shared.lock().clone() {
            shared.hold_nothing();
        }
        true
    }

    /// A volume was mounted at or above it (ADR-149): where its path
    /// leads to another folder now than the one it holds (the mount's
    /// own, an empty mount point's no more), or its watch ended with a
    /// filesystem, what it held is handed on and the folder opened again
    /// from its path, the entries it listed taken out as the new ones are
    /// listed (no empty frame between); one opened since the mount was made
    /// (by the sidebar's Mount, which shows it) is left as it is. Looked
    /// at on a worker, in its lane.
    fn reopen(&self) {
        {
            let mut opening = self.opening.lock();
            if self.ctx.cancel.is_cancelled() {
                return;
            }
            // A volume mounted there: what it is now decides.
            opening.gone = None;
            opening.hold_nothing = false;
            // The open under way may have found the folder before: it
            // looks again once done.
            if opening.under_way {
                opening.again = true;
                return;
            }
            opening.under_way = true;
        }
        self.spawn_open(true);
    }

    fn close(&self) {
        self.ctx.cancel.cancel();
        if let Some(shared) = self.shared.lock().take() {
            let_go(&self.ctx, shared);
        }
    }
}

/// Let go of a folder held open: its watcher and its directory closed off
/// the UI, and out of the remote's lane: a server that stopped answering
/// holds its lane, and closing reads nothing of it.
fn let_go(ctx: &OpenContext, shared: Arc<Shared>) {
    ctx.scheduler.spawn_in(
        Lane::SHARED,
        Priority::Background,
        "fs.close",
        CancelToken::new(),
        move || drop(shared),
    );
}

impl Drop for PathLocation {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plan of many copies into one folder tells the folder above it at
    /// once, then once a window, never at each copy.
    #[test]
    fn a_long_plan_tells_the_folder_above_at_a_pace() {
        let copied = |name: usize| crate::op::Change::Copy {
            from: PathBuf::from("/a/x"),
            to: PathBuf::from(format!("/shown/inner/{name}")),
        };
        let mut worked_in = WorkedIn::default();
        worked_in.note(&copied(0));
        worked_in.tell_when_due();
        let first = worked_in.told.expect("told at once");
        assert!(worked_in.rows.is_empty());
        for at in 1..1000 {
            worked_in.note(&copied(at));
        }
        worked_in.told = Some(Instant::now());
        worked_in.tell_when_due();
        assert_eq!(worked_in.rows.len(), 1, "gathered, one folder");
        // A window later, or as the run ends.
        worked_in.told = first.checked_sub(WORKED_IN_WINDOW);
        worked_in.tell_when_due();
        assert!(worked_in.rows.is_empty());
    }

    /// Following a folder found moved: watched where it went, then asked
    /// where it is, until it stays where it was watched; its watch refused,
    /// or moving on and on, said where it was found last, not watched;
    /// gone meanwhile, gone. (The listing's tests of a folder moved are
    /// of the whole, which a race may take either way: they cover, this
    /// tests each way.)
    #[test]
    fn a_folder_moved_is_watched_where_it_stays() {
        let at = |name: &str| PathBuf::from("shown").join(name);
        let follow = |refused: &[bool], found: Vec<Found>| {
            let mut watched = Vec::new();
            let mut refused = refused.iter().copied();
            let mut found = found.into_iter();
            let followed = watched_where_it_stays(
                at("b"),
                |path| {
                    watched.push(path.to_path_buf());
                    !refused.next().unwrap_or(false)
                },
                || found.next().expect("asked no more than told"),
            );
            (followed, watched)
        };
        // Stays where it went.
        assert_eq!(
            follow(&[], vec![Found::At(at("b"))]),
            (Followed::Watched(at("b")), vec![at("b")])
        );
        // Moved on before its watch there began: watched where it went next.
        assert_eq!(
            follow(&[], vec![Found::At(at("c")), Found::At(at("c"))]),
            (Followed::Watched(at("c")), vec![at("b"), at("c")])
        );
        // Not known once watched: where it was found.
        assert_eq!(
            follow(&[], vec![Found::NotKnown]),
            (Followed::Watched(at("b")), vec![at("b")])
        );
        // Its watch refused: said there, not watched.
        assert_eq!(
            follow(&[true], vec![Found::At(at("b"))]),
            (Followed::Unwatched(at("b")), vec![at("b")])
        );
        // Gone meanwhile, or put in a trash.
        assert_eq!(
            follow(&[], vec![Found::At(at("c")), Found::Gone]).0,
            Followed::Gone
        );
        assert_eq!(
            follow(&[], vec![Found::At(at("c")), Found::Trashed]).0,
            Followed::Trashed
        );
        // Moving on and on: given up on, where it was found last.
        let on = (0..10).map(|n| Found::At(at(&n.to_string()))).collect();
        let (followed, watched) = follow(&[], on);
        assert_eq!(watched.len(), FOLLOWED_AT_MOST as usize);
        assert_eq!(
            followed,
            Followed::Unwatched(at(&(FOLLOWED_AT_MOST - 1).to_string()))
        );
    }

    /// A path in a trash, by the names trashes have on each system, whether
    /// the item or a folder in it; never a folder merely named so.
    #[test]
    fn a_path_in_a_trash_is_told_by_the_names_trashes_have() {
        let at = Path::new("/a volume");
        let item = at.join(".Trash-1000").join("files").join("it's here");
        assert!(in_a_trash(&item));
        assert!(in_a_trash(&item.join("below, été")));
        assert!(in_a_trash(
            &at.join(".Trash").join("1000").join("files").join("x")
        ));
        assert!(!in_a_trash(&at.join(".Trash-1000").join("x")));
        assert!(!in_a_trash(&at.join("Trash").join("files").join("x")));
        assert!(!in_a_trash(&at.join("files").join("x")));
        let bin = at.join("$Recycle.Bin").join("S-1-5-21-1-2-3-1001");
        assert_eq!(in_a_trash(&bin.join("$RABC123")), cfg!(windows));
        assert!(!in_a_trash(&bin.join("desktop.ini")));
        #[cfg(target_os = "macos")]
        {
            let uid = rustix::process::getuid().as_raw().to_string();
            let trashes = at.join(".Trashes").join(uid);
            assert!(in_a_trash(&trashes.join("it's here 10.23.45")));
            assert!(!in_a_trash(&trashes));
            let home = dirs::home_dir().unwrap();
            assert!(in_a_trash(&home.join(".Trash").join("x")));
            assert!(!in_a_trash(&home.join(".Trash")));
        }
    }

    /// A folder read by its path (a remote's, as pretended), held by
    /// nothing, whose folder above a plan of Skwir's moves elsewhere on its
    /// volume is shown where it went: the plan tells it, as no watch can.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_read_by_its_path_follows_a_folder_above_moved_by_a_plan() {
        let tmp = tempfile::tempdir().unwrap();
        let volume = tmp.path().join("a server");
        let above = volume.join("it's above, été");
        let shown = above.join("shown");
        let elsewhere = volume.join("elsewhere");
        std::fs::create_dir_all(&shown).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        crate::fs::reach::pretend_remote(&volume);
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &shown, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = open.shared.lock().clone().expect("listed");
        assert!(matches!(*shared.folder.read(), Folder::ByPath));

        let mut plan = crate::op::Plan::new(crate::words::Words::as_written("move"));
        plan.push(crate::op::Move {
            entry: crate::op::EntryRef::from_path(above.clone()).unwrap(),
            dest_dir: elsewhere.clone(),
            new_name: None,
        });
        let done = app.executor.execute_blocking(&plan, app.lifetime());
        assert!(
            done.error.is_none() && done.applied == 1,
            "{:?}",
            done.error
        );
        let now = elsewhere.join("it's above, été").join("shown");
        let told = events_until(&open.rx, |e| {
            matches!(e, ListingEvent::Moved(_) | ListingEvent::Error(_))
        });
        assert!(
            matches!(told.last(), Some(ListingEvent::Moved(at)) if *at == now),
            "{told:?}"
        );
        open.close();
    }

    /// What a plan moved is told to a folder however the two spell it: in
    /// any case where its system compares names so (Windows, a Mac; here
    /// as there, by the key given), where it is shown or where its system
    /// resolves it, and as the plan spells it or through no link.
    #[test]
    fn what_a_plan_moved_is_told_however_it_is_spelled() {
        use crate::op::Change;
        fn any_case(path: &Path) -> Cow<'_, Path> {
            Cow::Owned(crate::os_path::folded(path, false))
        }
        let none = |_: &Path| None;
        let renamed = [Change::Rename {
            from: PathBuf::from("/v/Docs, été"),
            to: PathBuf::from("/v/Papers"),
        }];
        let typed = [PathBuf::from("/v/DOCS, ÉTÉ/below/it's shown")];
        let moved = Moved::of(&renamed, any_case, none);
        assert!(matches!(
            moved.said_of(&typed, any_case),
            Some(PlanSaid::At(now)) if now == Path::new("/v/Papers/below/it's shown")
        ));
        let moved = Moved::of(&renamed, crate::os_path::as_compared, none);
        assert_eq!(
            moved.said_of(&typed, crate::os_path::as_compared).is_some(),
            cfg!(any(windows, target_os = "macos"))
        );

        let through = [Change::Move {
            from: PathBuf::from("/v/a link/shown"),
            to: PathBuf::from("/v/elsewhere/shown"),
        }];
        let resolve =
            |holding: &Path| (holding == Path::new("/v/a link")).then(|| "/v/real".into());
        let moved = Moved::of(&through, crate::os_path::as_compared, resolve);
        let at = [
            PathBuf::from("/v/another link/shown"),
            PathBuf::from("/v/real/shown"),
        ];
        assert!(matches!(
            moved.said_of(&at, crate::os_path::as_compared),
            Some(PlanSaid::Moved(now)) if now == Path::new("/v/elsewhere/shown")
        ));
        let elsewhere = [
            PathBuf::from("/v/realm/shown"),
            PathBuf::from("/v/real/shown, too"),
        ];
        assert!(
            moved
                .said_of(&elsewhere, crate::os_path::as_compared)
                .is_none()
        );
    }

    /// A folder read by its path (a remote's, as pretended) follows a plan
    /// of Skwir's that moves it elsewhere on its volume however the two
    /// spell it: shown through a link, moved by a plan that spells it
    /// through none, and the other way.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_read_by_its_path_follows_a_plan_spelling_it_through_a_link_or_none() {
        let tmp = tempfile::tempdir().unwrap();
        let volume = tmp.path().join("a server");
        let real = volume.join("real, été");
        let link = volume.join("it's a link");
        let elsewhere = volume.join("elsewhere");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        crate::fs::reach::pretend_remote(&volume);
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        for (name, shown_in, moved_in) in [
            ("shown through it", &link, &real),
            ("moved through it", &real, &link),
        ] {
            std::fs::create_dir(real.join(name)).unwrap();
            let open = opened_here(&app, &shown_in.join(name), Needs::Nothing);
            events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
            let shared = open.shared.lock().clone().expect("listed");
            assert!(matches!(*shared.folder.read(), Folder::ByPath));

            let mut plan = crate::op::Plan::new(crate::words::Words::as_written("move"));
            plan.push(crate::op::Move {
                entry: crate::op::EntryRef::from_path(moved_in.join(name)).unwrap(),
                dest_dir: elsewhere.clone(),
                new_name: None,
            });
            let done = app.executor.execute_blocking(&plan, app.lifetime());
            assert!(
                done.error.is_none() && done.applied == 1,
                "{name}: {:?}",
                done.error
            );
            let told = events_until(&open.rx, |e| {
                matches!(e, ListingEvent::Moved(_) | ListingEvent::Error(_))
            });
            assert!(
                matches!(told.last(), Some(ListingEvent::Moved(at)) if *at == elsewhere.join(name)),
                "{name}: {told:?}"
            );
            let at = crate::os_path::canonical(elsewhere.join(name)).unwrap();
            assert_eq!(shared.at(), at, "{name}");
            open.close();
        }
    }

    /// A folder shown through a link above it, a folder between the two
    /// renamed by another program: shown where it went through the link
    /// still, as it was reached ([`spelled_as`]), never as its system
    /// resolves it (a Mac's `/var` is a link to `/private/var`; Windows
    /// names a short name long).
    #[cfg(unix)]
    #[test]
    fn a_folder_shown_through_a_link_stays_so_once_a_folder_above_it_is_renamed() {
        let tmp = tempfile::tempdir().unwrap();
        let real = tmp.path().join("real, été");
        let link = tmp.path().join("it's a link");
        std::fs::create_dir_all(real.join("above").join("shown")).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &link.join("above").join("shown"), Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));

        std::fs::rename(real.join("above"), real.join("renamed, été")).unwrap();
        let told = events_until(&open.rx, |e| {
            matches!(e, ListingEvent::Moved(_) | ListingEvent::Error(_))
        });
        let now = link.join("renamed, été").join("shown");
        assert!(
            matches!(told.last(), Some(ListingEvent::Moved(at)) if *at == now),
            "{told:?}"
        );
        open.close();
    }

    /// A step that holds its plan's run, touching the tree `at` alone (its
    /// footprint), until it is let go: then it does `then` and says it
    /// made `change`, or fails having changed nothing.
    #[derive(Clone)]
    struct Gated {
        at: PathBuf,
        change: crate::op::Change,
        gate: Arc<(Mutex<Option<bool>>, parking_lot::Condvar)>,
        holds: Arc<std::sync::atomic::AtomicBool>,
        then: Arc<dyn Fn() + Send + Sync>,
    }

    impl std::fmt::Debug for Gated {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("Gated")
        }
    }

    impl Gated {
        fn new(
            at: &Path,
            change: crate::op::Change,
            then: impl Fn() + Send + Sync + 'static,
        ) -> Self {
            Gated {
                at: at.to_path_buf(),
                change,
                gate: Arc::default(),
                holds: Arc::default(),
                then: Arc::new(then),
            }
        }

        /// Run in a plan of `app`'s, until it holds the run.
        fn run(&self, app: &crate::App) {
            let mut plan = crate::op::Plan::new(crate::words::Words::as_written("gated"));
            plan.push(self.clone());
            app.executor.execute(plan, CancelToken::new());
            let deadline = std::time::Instant::now() + Duration::from_secs(20);
            while !self.holds.load(Ordering::Acquire) {
                assert!(std::time::Instant::now() < deadline, "the plan runs");
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        /// Let the run go on: `applies`, or fails.
        fn let_go(&self, applies: bool) {
            *self.gate.0.lock() = Some(applies);
            self.gate.1.notify_all();
        }
    }

    impl crate::op::Operation for Gated {
        fn kind(&self) -> &'static str {
            "gated"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        fn describe(&self) -> crate::op::Change {
            self.change.clone()
        }
        fn check(&self, _: &crate::op::StepContext) -> crate::op::StepStatus {
            crate::op::StepStatus::Pending { reversible: false }
        }
        fn apply(
            &self,
            _: &crate::op::StepContext,
        ) -> anyhow::Result<Option<Box<dyn crate::op::Operation>>> {
            self.holds.store(true, Ordering::Release);
            let applies = {
                let mut gate = self.gate.0.lock();
                loop {
                    if let Some(applies) = *gate {
                        break applies;
                    }
                    self.gate.1.wait(&mut gate);
                }
            };
            anyhow::ensure!(applies, "refused");
            (self.then)();
            Ok(None)
        }
        fn clone_box(&self) -> Box<dyn crate::op::Operation> {
            Box::new(self.clone())
        }
        fn footprint(
            &self,
            _: &crate::op::footprint::Volumes,
        ) -> Option<crate::op::footprint::Footprint> {
            Some(crate::op::footprint::Footprint::default().made(&self.at))
        }
    }

    /// Wait until `done`, 20 s at most, saying `what` otherwise.
    fn held_until(what: &str, done: impl Fn() -> bool) {
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(std::time::Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Whether `shared` holds its folder open.
    fn holds(shared: &Shared) -> bool {
        matches!(*shared.folder.read(), Folder::Held(_))
    }

    /// Write a file named `name` into `dir`, and wait for `rx`'s listing to
    /// list it: what shows its folder is watched there.
    fn appears(rx: &Receiver<ListingEvent>, dir: &Path, name: &str) {
        std::fs::write(dir.join(name), b"1").unwrap();
        let told = events_until(
            rx,
            |e| matches!(e, ListingEvent::Added(batch) if batch.iter().any(|e| e.name == name)),
        );
        assert!(
            matches!(told.last(), Some(ListingEvent::Added(_))),
            "{name} listed: {told:?}"
        );
    }

    /// The folder shown, and one kept above it (as the columns view keeps
    /// it), both held, below a folder a step of Skwir's renames (ADR-149,
    /// amended 2026-12-15): as the step applies, no listing holds a folder
    /// at or below it, nor does a watch watch one, which Windows would
    /// refuse the rename for (Linux's watches hold nothing, and are not
    /// counted; Windows' are, under Wine). Once it landed, the folder shown
    /// is shown where it went, held again there, and watched there.
    #[test]
    fn what_is_held_below_a_folder_a_step_moves_is_let_go_of_first() {
        use crate::op::Change;
        super::let_go_before_steps();
        let tmp = tempfile::tempdir().unwrap();
        let above = tmp.path().join("it's above, été");
        let dir = above.join("shown");
        let renamed = tmp.path().join("renamed, été");
        std::fs::create_dir_all(&dir).unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &dir, Needs::Nothing);
        let kept = opened_here(&app, &above, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        events_until(&kept.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = open.shared.lock().clone().expect("listed");
        assert!(holds(&shared));
        assert_eq!(held_below(&above), 2);
        // Off Linux, its watches hold what they watch.
        if cfg!(not(target_os = "linux")) {
            assert!(watch::live_below(&above) >= 2, "watched");
        }

        let (from, to) = (above.clone(), renamed.clone());
        let step = Gated::new(
            &above,
            Change::Rename {
                from: above.clone(),
                to: renamed.clone(),
            },
            move || std::fs::rename(&from, &to).unwrap(),
        );
        step.run(&app);
        // As it applies.
        assert_eq!(held_below(&above), 0, "no folder held below it");
        assert_eq!(watch::live_below(&above), 0, "no folder watched below it");
        assert!(!holds(&shared));
        step.let_go(true);

        let now = renamed.join("shown");
        let told = events_until(&open.rx, |e| {
            matches!(e, ListingEvent::Moved(_) | ListingEvent::Error(_))
        });
        assert!(
            matches!(told.last(), Some(ListingEvent::Moved(at)) if *at == now),
            "{told:?}"
        );
        held_until("held again where it went", || holds(&shared));
        held_until("both held again", || held_below(&renamed) == 2);
        assert_eq!(held_below(&above), 0);
        if cfg!(not(target_os = "linux")) {
            assert!(watch::live_below(&now) > 0, "watched where it went");
        }
        appears(&open.rx, &now, "new, été");
        open.close();
        kept.close();
    }

    /// A step that fails having let go of what is held below the folder it
    /// moves takes it up again where it was: the folder shown is read
    /// again, held again, and watched there.
    #[test]
    fn what_a_step_that_failed_let_go_of_is_taken_up_where_it_was() {
        use crate::op::Change;
        super::let_go_before_steps();
        let tmp = tempfile::tempdir().unwrap();
        let above = tmp.path().join("it's above, été");
        let dir = above.join("shown");
        std::fs::create_dir_all(&dir).unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &dir, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = open.shared.lock().clone().expect("listed");
        assert!(holds(&shared));
        if cfg!(not(target_os = "linux")) {
            assert!(watch::live_below(&above) > 0, "watched");
        }

        let step = Gated::new(
            &above,
            Change::Rename {
                from: above.clone(),
                to: tmp.path().join("never, été"),
            },
            || {},
        );
        step.run(&app);
        assert_eq!(held_below(&above), 0, "no folder held below it");
        assert_eq!(watch::live_below(&above), 0, "no folder watched below it");
        step.let_go(false);

        held_until("held again where it was", || holds(&shared));
        assert_eq!(shared.dir(), dir);
        if cfg!(not(target_os = "linux")) {
            assert!(watch::live_below(&dir) > 0, "watched where it was");
        }
        appears(&open.rx, &dir, "new, été");
        open.close();
    }

    /// A plan of many files in a folder nothing of Skwir's lists, holds or
    /// watches lets go of nothing, marks nothing and reads nothing again: a
    /// look a step. A step renaming a folder above one shown still lets go
    /// of it.
    #[test]
    fn a_plan_of_files_in_a_folder_not_shown_lets_go_of_nothing() {
        use crate::op::{EntryRef, Plan, Rename};
        super::let_go_before_steps();
        let tmp = tempfile::tempdir().unwrap();
        let quiet = tmp.path().join("it's quiet, été");
        let top = tmp.path().join("top, été");
        let dir = top.join("shown");
        std::fs::create_dir_all(&quiet).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        let mut plan = Plan::new(crate::words::Words::as_written("rename"));
        for n in 0..2000 {
            let file = quiet.join(format!("{n}, été"));
            std::fs::write(&file, b"").unwrap();
            plan.push(Rename {
                entry: EntryRef::from_path(file).unwrap(),
                new_name: format!("{n}, renamed").into(),
            });
        }
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &dir, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));

        let done = app.executor.execute_blocking(&plan, app.lifetime());
        assert!(
            done.error.is_none() && done.applied == 2000,
            "{:?}",
            done.error
        );
        assert_eq!(LET_GO_OF.load(Ordering::Relaxed), 0, "nothing let go of");
        assert_eq!(AWAY_NOW.load(Ordering::Acquire), 0, "nothing marked");

        let mut plan = Plan::new(crate::words::Words::as_written("rename"));
        plan.push(Rename {
            entry: EntryRef::from_path(top.clone()).unwrap(),
            new_name: "renamed, été".into(),
        });
        let done = app.executor.execute_blocking(&plan, app.lifetime());
        assert!(
            done.error.is_none() && done.applied == 1,
            "{:?}",
            done.error
        );
        assert_eq!(
            LET_GO_OF.load(Ordering::Relaxed),
            1,
            "what is shown below it let go of"
        );
        open.close();
    }

    /// The error a listing tells next, within `within`; `None` for none.
    #[cfg(target_os = "linux")]
    fn error_within(rx: &Receiver<ListingEvent>, within: Duration) -> Option<String> {
        let deadline = std::time::Instant::now() + within;
        loop {
            let left = deadline.checked_duration_since(std::time::Instant::now())?;
            if let ListingEvent::Error(error) = rx.recv_timeout(left).ok()? {
                return Some(error.message.english());
            }
        }
    }

    /// A folder read by its path (a remote's, as pretended) found gone while
    /// a plan of Skwir's that moved it runs, the plan telling where it went
    /// and ending just after the folder looked at the plans under way, is
    /// shown where the plan said, never said deleted: it looks at what the
    /// plan said after.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_gone_never_misses_what_a_plan_ending_meanwhile_said() {
        use crate::op::Change;
        let tmp = tempfile::tempdir().unwrap();
        let volume = tmp.path().join("a server");
        let dir = volume.join("it's shown, été");
        let elsewhere = volume.join("elsewhere");
        let now = elsewhere.join("it's shown, été");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        crate::fs::reach::pretend_remote(&volume);
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &dir, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = open.shared.lock().clone().expect("listed");
        assert!(matches!(*shared.folder.read(), Folder::ByPath));

        let moved = Change::Move {
            from: dir.clone(),
            to: now.clone(),
        };
        let plan = Gated::new(&dir, moved, || {});
        plan.run(&app);
        // The plan moved it (here as it holds), and ends as the folder,
        // told by its watch, has looked at the plans under way.
        let (go, executor) = (plan.clone(), Arc::clone(&app.executor));
        *shared.between_looks.lock() = Some(Box::new(move || {
            go.let_go(true);
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            while executor.runs_where(|_| true) {
                assert!(std::time::Instant::now() < deadline, "the plan ends");
                std::thread::sleep(Duration::from_millis(5));
            }
        }));
        std::fs::rename(&dir, &now).unwrap();
        let told = events_until(&open.rx, |e| {
            matches!(e, ListingEvent::Moved(_) | ListingEvent::Error(_))
        });
        assert!(
            matches!(told.last(), Some(ListingEvent::Moved(at)) if *at == now),
            "{told:?}"
        );
        assert!(shared.between_looks.lock().is_none(), "it looked");
        open.close();
    }

    /// A folder read by its path (a remote's, as pretended) that another
    /// program deletes while a plan of Skwir's runs waits only for a step
    /// that may say where it went, one moving a folder above it, as long as
    /// that step runs, however long, asked again meanwhile: said gone as it
    /// ends, whatever it did. A step elsewhere on its volume, or one
    /// deleting what holds it, is not waited for.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_read_by_its_path_gone_waits_only_for_a_step_that_may_tell_it() {
        use crate::op::Change;
        let tmp = tempfile::tempdir().unwrap();
        let volume = tmp.path().join("a server");
        let above = volume.join("it's above, été");
        let elsewhere = volume.join("elsewhere");
        std::fs::create_dir_all(&above).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        crate::fs::reach::pretend_remote(&volume);
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let shown = |name: &str| {
            let dir = above.join(name);
            std::fs::create_dir(&dir).unwrap();
            let open = opened_here(&app, &dir, Needs::Nothing);
            events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
            let shared = open.shared.lock().clone().expect("listed");
            assert!(matches!(*shared.folder.read(), Folder::ByPath));
            (dir, open, shared)
        };
        let moving_above = || {
            let moved = Change::Move {
                from: above.clone(),
                to: volume.join("moved"),
            };
            Gated::new(&above, moved, || {})
        };
        let gone = "This folder was deleted or is no longer available.";

        // A step elsewhere, and one deleting what holds it: said gone at
        // once.
        let elsewhere_moved = Change::Move {
            from: elsewhere.join("x"),
            to: elsewhere.join("y"),
        };
        let deleting = Change::Delete {
            path: above.clone(),
        };
        for (name, step) in [
            ("one", Gated::new(&elsewhere, elsewhere_moved, || {})),
            ("two", Gated::new(&above, deleting, || {})),
        ] {
            let (dir, open, _) = shown(name);
            step.run(&app);
            std::fs::remove_dir(&dir).unwrap();
            assert_eq!(
                error_within(&open.rx, Duration::from_secs(5)).as_deref(),
                Some(gone),
                "{name}"
            );
            step.let_go(false);
            open.close();
        }

        // A step moving a folder above it that fails: it waits as long as
        // the step runs, asked again meanwhile; said gone as it ends.
        let (dir, open, shared) = shown("three");
        let step = moving_above();
        step.run(&app);
        std::fs::remove_dir(&dir).unwrap();
        assert_eq!(
            error_within(&open.rx, Duration::from_millis(1500)),
            None,
            "it waits"
        );
        shared.changed(watch::Changes {
            moved: true,
            ..watch::Changes::default()
        });
        assert_eq!(
            error_within(&open.rx, Duration::from_millis(300)),
            None,
            "asked again, it waits"
        );
        step.let_go(false);
        assert_eq!(
            error_within(&open.rx, Duration::from_secs(5)).as_deref(),
            Some(gone)
        );
        open.close();

        // One that lands, saying where it moved what is not there: said
        // gone as it lands.
        let (dir, open, _) = shown("four");
        let step = moving_above();
        step.run(&app);
        std::fs::remove_dir(&dir).unwrap();
        assert_eq!(
            error_within(&open.rx, Duration::from_millis(300)),
            None,
            "it waits"
        );
        step.let_go(true);
        assert_eq!(
            error_within(&open.rx, Duration::from_secs(5)).as_deref(),
            Some(gone)
        );
        open.close();
    }

    /// A folder a plan of Skwir's moves to another volume, copied there,
    /// then deleted where it was, is shown where it went, as the folder
    /// made there: held open or read by its path, the folder itself moved
    /// or a folder above it.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_moved_to_another_volume_by_a_plan_is_shown_where_it_went() {
        let tmp = tempfile::tempdir().unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let there = tmp.path().join("there");
        std::fs::create_dir(&there).unwrap();
        let remote = tmp.path().join("a server");
        std::fs::create_dir(&remote).unwrap();
        crate::fs::reach::pretend_remote(&remote);
        for (n, (volume, moved_above)) in [
            (tmp.path().to_path_buf(), false),
            (tmp.path().to_path_buf(), true),
            (remote.clone(), false),
            (remote.clone(), true),
        ]
        .into_iter()
        .enumerate()
        {
            let moved = volume.join(format!("it's moved {n}, été"));
            let dir = if moved_above {
                moved.join("shown")
            } else {
                moved.clone()
            };
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("f"), b"1").unwrap();
            let open = opened_here(&app, &dir, Needs::Nothing);
            events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
            let held = matches!(
                *open.shared.lock().clone().expect("listed").folder.read(),
                Folder::Held(_)
            );
            assert_eq!(held, volume != remote);
            let to = there.join(moved.file_name().unwrap());
            let (from, made) = (moved.clone(), to.clone());
            let plan = Gated::new(
                &moved,
                crate::op::Change::Move {
                    from: moved.clone(),
                    to: to.clone(),
                },
                // Copied, then deleted where it was.
                move || {
                    let copy = if moved_above {
                        made.join("shown")
                    } else {
                        made.clone()
                    };
                    std::fs::create_dir_all(&copy).unwrap();
                    std::fs::write(copy.join("f"), b"1").unwrap();
                    std::fs::remove_dir_all(&from).unwrap();
                },
            );
            plan.run(&app);
            plan.let_go(true);
            let now = if moved_above { to.join("shown") } else { to };
            let told = events_until(&open.rx, |e| {
                matches!(e, ListingEvent::Redirect(_) | ListingEvent::Error(_))
            });
            assert!(
                matches!(told.last(), Some(ListingEvent::Redirect(at)) if *at == Location::from_path(&now)),
                "{n}: {told:?}"
            );
            open.close();
        }
    }

    /// A folder a plan of Skwir's moves to another volume, its first item,
    /// is shown where it went as its step lands, while the plan moves the
    /// next: never said deleted while the others move, however long.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_moved_by_a_plan_is_shown_where_it_went_as_its_step_lands() {
        use crate::op::Change;
        let tmp = tempfile::tempdir().unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let there = tmp.path().join("there");
        std::fs::create_dir(&there).unwrap();
        let dir = tmp.path().join("it's moved first, été");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("f"), b"1").unwrap();
        let open = opened_here(&app, &dir, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let to = there.join(dir.file_name().unwrap());
        let (from, made) = (dir.clone(), to.clone());
        let moved = Change::Move {
            from: dir.clone(),
            to: to.clone(),
        };
        // Copied, then deleted where it was.
        let first = Gated::new(&dir, moved, move || {
            std::fs::create_dir_all(&made).unwrap();
            std::fs::write(made.join("f"), b"1").unwrap();
            std::fs::remove_dir_all(&from).unwrap();
        });
        first.let_go(true);
        let next = Change::Move {
            from: tmp.path().join("next"),
            to: there.join("next"),
        };
        let second = Gated::new(&there.join("next"), next, || {});
        let mut plan = crate::op::Plan::new(crate::words::Words::as_written("move both"));
        plan.push(first.clone());
        plan.push(second.clone());
        app.executor.execute(plan, CancelToken::new());
        let told = events_until(&open.rx, |e| {
            matches!(e, ListingEvent::Redirect(_) | ListingEvent::Error(_))
        });
        assert!(
            matches!(told.last(), Some(ListingEvent::Redirect(at)) if *at == Location::from_path(&to)),
            "{told:?}"
        );
        // The next step is held still: the plan runs on.
        assert!(
            app.executor.runs_where(|_| true),
            "while the plan moves the next"
        );
        second.let_go(true);
        open.close();
    }

    /// A folder read by its path (a remote's, as pretended) that a plan of
    /// Skwir's puts in its volume's trash is said moved there and followed
    /// still, a refresh meanwhile finding nothing at its path saying so
    /// still: brought back by a plan (an Undo, Restore), it is listed
    /// again, its message gone.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_read_by_its_path_put_in_the_trash_is_listed_again_once_brought_back() {
        use crate::op::Change;
        let tmp = tempfile::tempdir().unwrap();
        let volume = tmp.path().join("a server");
        let uid = rustix::process::getuid().as_raw();
        let trash = volume.join(format!(".Trash-{uid}")).join("files");
        let dir = volume.join("it's shown, été");
        std::fs::create_dir_all(&trash).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("f"), b"1").unwrap();
        crate::fs::reach::pretend_remote(&volume);
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &dir, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = open.shared.lock().clone().expect("listed");
        assert!(matches!(*shared.folder.read(), Folder::ByPath));
        let item = trash.join("it's shown, été.2");

        let (from, to) = (dir.clone(), item.clone());
        let put = Gated::new(&dir, Change::Trash { path: dir.clone() }, move || {
            std::fs::rename(&from, &to).unwrap();
        });
        put.run(&app);
        put.let_go(true);
        assert_eq!(
            error_within(&open.rx, Duration::from_secs(5)).as_deref(),
            Some("This folder was moved to the trash.")
        );
        open.refresh();
        assert_eq!(
            error_within(&open.rx, Duration::from_millis(500)),
            None,
            "what it said stands"
        );

        let (from, to) = (item.clone(), dir.clone());
        let back = Gated::new(&dir, Change::Restore { path: dir.clone() }, move || {
            std::fs::rename(&from, &to).unwrap();
        });
        back.run(&app);
        back.let_go(true);
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        assert!(
            told.iter().any(
                |e| matches!(e, ListingEvent::Added(rows) if rows.iter().any(|r| r.name == "f"))
            ),
            "{told:?}"
        );
        assert!(
            !told.iter().any(|e| matches!(e, ListingEvent::Error(_))),
            "{told:?}"
        );
        assert!(Arc::ptr_eq(&open.shared.lock().clone().unwrap(), &shared));
        open.close();
    }

    /// A folder read by its path (a remote's, as pretended) put in its
    /// volume's trash, under a name of its own there, is said moved to the
    /// trash; one moved elsewhere on its volume, gone, as before.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_read_by_its_path_put_in_its_volumes_trash_is_said_so() {
        let tmp = tempfile::tempdir().unwrap();
        let volume = tmp.path().join("a server");
        let uid = rustix::process::getuid().as_raw();
        let trash = volume.join(format!(".Trash-{uid}")).join("files");
        let elsewhere = volume.join("elsewhere");
        std::fs::create_dir_all(&trash).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        crate::fs::reach::pretend_remote(&volume);
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let said = |name: &str, to: PathBuf| {
            let shown = volume.join(name);
            std::fs::create_dir(&shown).unwrap();
            let open = opened_here(&app, &shown, Needs::Nothing);
            events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
            let shared = open.shared.lock().clone().expect("listed");
            assert!(matches!(*shared.folder.read(), Folder::ByPath));
            std::fs::rename(&shown, to).unwrap();
            let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Error(_)));
            open.close();
            match told.last() {
                Some(ListingEvent::Error(error)) => error.message.english(),
                _ => unreachable!(),
            }
        };
        assert_eq!(
            said("it's trashed, été", trash.join("it's trashed, été.2")),
            "This folder was moved to the trash."
        );
        assert_eq!(
            said("it's moved", elsewhere.join("it's moved")),
            "This folder was deleted or is no longer available."
        );
    }

    /// A folder read by its path (a USB disk on Windows, a remote's as
    /// pretended here) is found in its volume's Recycle Bin, each user's
    /// (`$Recycle.Bin\<SID>`): itself or a folder above it among the items
    /// (`$R…`) by its identity, or, as a volume that numbers a folder anew
    /// as it moves keeps it (FAT, exFAT), by what the records say was put
    /// there from the folder above it under its name, in any case, since it
    /// was opened. Not by a record written before, nor of another folder or
    /// name, nor a record that is none.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_read_by_its_path_is_found_in_a_recycle_bin() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let tmp = tempfile::tempdir().unwrap();
        let volume = tmp.path().join("a USB disk");
        let bin = volume.join("$Recycle.Bin").join("S-1-5-21-1-2-3-1001");
        let above = volume.join("above, été");
        let shown = above.join("it's shown");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&shown).unwrap();
        crate::fs::reach::pretend_remote(&volume);
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &shown, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = open.shared.lock().clone().expect("listed");
        assert!(matches!(*shared.folder.read(), Folder::ByPath));
        let in_bin = |folder: &Path, moved: &str, below: &str| {
            shared.in_its_recycle_bin(&volume, folder, OsStr::new(moved), Path::new(below))
        };
        // Windows 10's record: its version, its item's size, when (100 ns
        // since 1601), its path's length in UTF-16 units with its end, its
        // path.
        let record = |name: &str, from: &Path, at: SystemTime| {
            let path: Vec<u16> = from.to_string_lossy().encode_utf16().chain([0]).collect();
            let secs = at.duration_since(UNIX_EPOCH).unwrap().as_secs() + 11_644_473_600;
            let mut bytes = Vec::new();
            bytes.extend(2u64.to_le_bytes());
            bytes.extend(0u64.to_le_bytes());
            bytes.extend((secs * 10_000_000).to_le_bytes());
            bytes.extend(u32::try_from(path.len()).unwrap().to_le_bytes());
            for unit in path {
                bytes.extend(unit.to_le_bytes());
            }
            let record = bin.join(name);
            std::fs::write(&record, bytes).unwrap();
            let file = std::fs::File::options().write(true).open(&record).unwrap();
            file.set_times(std::fs::FileTimes::new().set_accessed(at).set_modified(at))
                .unwrap();
        };
        assert!(!in_bin(&above, "it's shown", ""), "nothing there");

        std::fs::rename(&above, bin.join("$RAB12CD")).unwrap();
        assert!(
            in_bin(&volume, "above, été", "it's shown"),
            "above, by identity"
        );
        std::fs::rename(bin.join("$RAB12CD"), &above).unwrap();
        std::fs::rename(&shown, bin.join("$REF34GH")).unwrap();
        assert!(in_bin(&above, "it's shown", ""), "itself, by identity");

        // Numbered anew as it moved: another folder to its identity. The
        // new one is made before the old goes, so it cannot take the number
        // the old one let go of (ext4 gives a freed inode at once).
        std::fs::create_dir(bin.join("$RGH56IJ")).unwrap();
        std::fs::remove_dir(bin.join("$REF34GH")).unwrap();
        assert!(!in_bin(&above, "it's shown", ""), "no record");
        let hour = Duration::from_secs(3600);
        record(
            "$IKL78MN",
            &above.join("it's shown"),
            SystemTime::now() - hour,
        );
        record("$IOP90QR", &volume.join("it's shown"), SystemTime::now());
        record(
            "$IST12UV",
            &above.join("it's shown, too"),
            SystemTime::now(),
        );
        std::fs::write(bin.join("$IJUNK"), b"no record").unwrap();
        assert!(
            !in_bin(&above, "it's shown", ""),
            "before, elsewhere, another"
        );
        record("$IGH56IJ", &above.join("IT'S SHOWN"), SystemTime::now());
        assert!(in_bin(&above, "it's shown", ""), "by its record");
        open.close();
    }

    /// A folder read by its path (a remote's, as pretended), held by
    /// nothing, follows a folder above it that another program renames
    /// within its folder: the folders above are watched for their moves,
    /// and it is found below the one renamed by its identity. One above
    /// moved elsewhere is said gone (no watch says where), one put in its
    /// volume's trash moved to the trash.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_read_by_its_path_follows_a_folder_above_renamed_in_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let volume = tmp.path().join("a server");
        let uid = rustix::process::getuid().as_raw();
        let trash = volume.join(format!(".Trash-{uid}")).join("files");
        let elsewhere = volume.join("elsewhere");
        std::fs::create_dir_all(&trash).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        crate::fs::reach::pretend_remote(&volume);
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let told = |name: &str, to: &Path| {
            let above = volume.join(name);
            let shown = above.join("between").join("shown");
            std::fs::create_dir_all(&shown).unwrap();
            let open = opened_here(&app, &shown, Needs::Nothing);
            events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
            let shared = open.shared.lock().clone().expect("listed");
            assert!(matches!(*shared.folder.read(), Folder::ByPath));
            std::fs::rename(&above, to).unwrap();
            let told = events_until(&open.rx, |e| {
                matches!(e, ListingEvent::Moved(_) | ListingEvent::Error(_))
            });
            open.close();
            match told.last() {
                Some(ListingEvent::Moved(at)) => Ok(at.clone()),
                Some(ListingEvent::Error(error)) => Err(error.message.english()),
                _ => unreachable!(),
            }
        };
        let renamed = volume.join("renamed, été");
        assert_eq!(
            told("it's above", &renamed),
            Ok(renamed.join("between").join("shown"))
        );
        assert_eq!(
            told("moved", &elsewhere.join("moved")),
            Err("This folder was deleted or is no longer available.".to_owned())
        );
        assert_eq!(
            told("trashed", &trash.join("trashed.2")),
            Err("This folder was moved to the trash.".to_owned())
        );
    }

    /// A Mac and Windows find a folder read by its path (its volume about
    /// to be let go of) wherever a folder above it moved it on its volume:
    /// the volume says where the file of its number is (`fsgetpath`,
    /// `OpenFileById`).
    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn a_folder_read_by_its_path_is_found_by_its_number_wherever_a_folder_above_moved_it() {
        let tmp = tempfile::tempdir().unwrap();
        let above = tmp.path().join("it's above, été");
        let shown = above.join("shown");
        let elsewhere = tmp.path().join("elsewhere");
        std::fs::create_dir_all(&shown).unwrap();
        std::fs::create_dir(&elsewhere).unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &shown, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        assert!(open.hold_nothing());
        let shared = open.shared.lock().clone().expect("listed");
        assert!(matches!(*shared.folder.read(), Folder::ByPath));

        // Windows refuses to rename or move a folder while a folder below
        // it is open, whatever the handle shares, and the watch of the
        // folder shown holds it open: no one moves it there (Wine lets it
        // be moved).
        match std::fs::rename(&above, elsewhere.join("it's above, été")) {
            Err(refused)
                if cfg!(windows) && refused.kind() == std::io::ErrorKind::PermissionDenied =>
            {
                eprintln!("Windows refuses to move a folder above one shown: {refused}");
                open.close();
                return;
            }
            moved => moved.unwrap(),
        }
        let now = elsewhere.join("it's above, été").join("shown");
        let told = events_until(&open.rx, |e| {
            matches!(e, ListingEvent::Moved(_) | ListingEvent::Error(_))
        });
        let resolved = |path: &Path| std::fs::canonicalize(path).unwrap();
        assert!(
            matches!(told.last(), Some(ListingEvent::Moved(at)) if resolved(at) == resolved(&now)),
            "{told:?}"
        );
        open.close();
    }

    /// NTFS's own folder, at the root of a volume however it is written,
    /// is no place a folder went; a folder of that name elsewhere is.
    #[cfg(windows)]
    #[test]
    fn ntfs_own_folder_is_no_place_a_folder_went() {
        assert!(in_ntfs_own(Path::new(
            r"C:\$Extend\$Deleted\0001000000002E12"
        )));
        assert!(in_ntfs_own(Path::new(r"\\?\D:\$EXTEND\it's here")));
        assert!(!in_ntfs_own(Path::new(r"C:\Users\someone\$Extend")));
        assert!(!in_ntfs_own(Path::new(r"C:\$Extended, été")));
    }

    /// The events of `open` until one `done` says ends them, 20 s at most.
    #[cfg(target_os = "linux")]
    fn until(
        open: &Arc<dyn crate::location::OpenLocation>,
        done: impl Fn(&ListingEvent) -> bool,
    ) -> Vec<ListingEvent> {
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        let mut seen = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let event = open.events().recv_timeout(left).expect("told in time");
            let end = done(&event);
            seen.push(event);
            if end {
                return seen;
            }
        }
    }

    /// `dir` opened as a pane opens it, the listing itself at hand.
    fn opened_here(app: &crate::App, dir: &Path, reads: Needs) -> Arc<PathLocation> {
        opened_on(app, app.scheduler.clone(), dir, reads)
    }

    /// `dir` opened as a pane opens it, its work on `scheduler`.
    fn opened_on(
        app: &crate::App,
        scheduler: crate::scheduler::Scheduler,
        dir: &Path,
        reads: Needs,
    ) -> Arc<PathLocation> {
        let ctx = OpenContext {
            scheduler,
            cancel: CancelToken::new(),
            batch_size: 64,
            waker: None,
            metadata: Arc::clone(&app.metadata),
            fields: Arc::clone(&app.fields),
            hints: Arc::clone(&app.hints),
            names: Arc::clone(&app.names),
            companions: Arc::clone(&app.companions),
            hidden_shown: false,
            reads,
            folders_only: false,
        };
        PathLocation::open(Location::from_path(dir), dir.to_path_buf(), ctx)
    }

    /// The events `rx` holds until one `done` says ends them, 20 s at most.
    fn events_until(
        rx: &Receiver<ListingEvent>,
        done: impl Fn(&ListingEvent) -> bool,
    ) -> Vec<ListingEvent> {
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        let mut seen = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let event = rx.recv_timeout(left).expect("told in time");
            let end = done(&event);
            seen.push(event);
            if end {
                return seen;
            }
        }
    }

    /// A Mac tells a rename's names alone, the second maybe in a later
    /// window: told the name gone alone, the folder asks where its file
    /// went, and the two pair as a rename, the row kept. Asked at once,
    /// inside the window its own watch gathers what it is told in.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_name_renamed_told_alone_pairs_with_where_its_file_went() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("it's renamed");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("old's.txt"), "a").unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &dir, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = open.shared.lock().clone().expect("listed");
        std::fs::rename(dir.join("old's.txt"), dir.join("new's.txt")).unwrap();
        let renamed = std::collections::HashSet::from([OsString::from("old's.txt")]);
        shared.apply_changes(watch::Changes {
            names: renamed.clone(),
            renamed,
            ..watch::Changes::default()
        });
        let told = events_until(&open.rx, |e| {
            matches!(e, ListingEvent::Renamed(_) | ListingEvent::Removed(_))
        });
        assert!(
            matches!(
                told.last(),
                Some(ListingEvent::Renamed(pairs))
                    if pairs.len() == 1 && pairs[0].1.name == OsStr::new("new's.txt")
            ),
            "{told:?}"
        );
        open.close();
    }

    /// A rename that changes only a name's case is a rename, where the
    /// volume takes one case for another (a Mac's, Windows'), whose old
    /// name still finds the file: one row, renamed, and the old name told
    /// again brings back no row of its own. Told its old name alone (a
    /// Mac tells each name of a rename alone), it is a rename there too.
    /// Everywhere: where names are taken as they are (Linux), the old name
    /// is gone and the two pair by their file.
    #[test]
    fn a_rename_of_its_case_alone_is_one_row_renamed() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("it's cased");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("It's.TXT"), "a").unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &dir, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = open.shared.lock().clone().expect("listed");
        let listed = |shared: &Shared| -> Vec<OsString> {
            let mut names: Vec<OsString> = shared.names.lock().by_name.keys().cloned().collect();
            names.sort();
            names
        };
        let was = shared.names.lock().by_name[OsStr::new("It's.TXT")];
        let told = |names: &[&str]| -> std::collections::HashSet<OsString> {
            names.iter().map(OsString::from).collect()
        };
        let renamed_to = |shared: &Arc<Shared>, names: &[&str], to: &str| {
            shared.apply_changes(watch::Changes {
                names: told(names),
                renamed: told(names),
                ..watch::Changes::default()
            });
            let sent = events_until(&open.rx, |e| {
                matches!(
                    e,
                    ListingEvent::Renamed(_) | ListingEvent::Removed(_) | ListingEvent::Added(_)
                )
            });
            match sent.last() {
                Some(ListingEvent::Renamed(pairs)) if pairs.len() == 1 => {
                    assert_eq!(pairs[0].1.name, OsStr::new(to), "{sent:?}");
                    pairs[0].clone()
                }
                _ => panic!("{to}: {sent:?}"),
            }
        };

        // A name given another case. Wine renames none so (its files are
        // Linux's, whose name in another case is the same to it): through
        // a name of its own, to the same end.
        let recase = |from: &str, to: &str| {
            if crate::system::under_wine("a rename of a name's case alone") {
                std::fs::rename(dir.join(from), dir.join("recased")).unwrap();
                std::fs::rename(dir.join("recased"), dir.join(to)).unwrap();
            } else {
                std::fs::rename(dir.join(from), dir.join(to)).unwrap();
            }
        };

        // Both names told at once, as Windows and Linux tell them.
        recase("It's.TXT", "it's.txt");
        let (old, now) = renamed_to(&shared, &["It's.TXT", "it's.txt"], "it's.txt");
        assert_eq!(old, was);
        assert_eq!(now.file(), was.file, "the same file");
        assert_eq!(listed(&shared), [OsString::from("it's.txt")]);
        // Its old name told again: no row comes back under it.
        shared.apply_changes(watch::Changes {
            names: told(&["It's.TXT"]),
            renamed: told(&["It's.TXT"]),
            ..watch::Changes::default()
        });
        assert_eq!(listed(&shared), [OsString::from("it's.txt")]);

        // Told its old name alone, as a Mac tells it first: where the old
        // name still finds the file, what it is stored under is read too.
        if cfg!(any(target_os = "macos", windows)) {
            recase("it's.txt", "IT'S.txt");
            let (old, _) = renamed_to(&shared, &["it's.txt"], "IT'S.txt");
            assert_eq!(old.file, was.file);
            assert_eq!(listed(&shared), [OsString::from("IT'S.txt")]);
        }
        open.close();
    }

    /// A folder lost says nothing more (ADR-149): what a worker of it
    /// still sends after (the `Complete` a first listing sends once it
    /// stat-ed every entry, an entry a change found) is refused, never
    /// saying over why it was lost; its volume gone says over a deletion
    /// told before, never the other way; one handed on to the listing that
    /// opened its path again says nothing at all.
    #[test]
    fn a_folder_lost_says_nothing_more() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("it's lost, été");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &dir, Needs::Providers);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = open.shared.lock().clone().expect("listed");

        shared.lose(crate::ListingError::missing(
            crate::words::Words::as_written("deleted"),
        ));
        shared.lose(crate::ListingError::left(crate::words::Words::as_written(
            "unmounted",
        )));
        shared.lose(crate::ListingError::missing(
            crate::words::Words::as_written("deleted, told after"),
        ));
        assert!(!shared.send(ListingEvent::Complete), "refused once lost");
        assert!(!shared.send(ListingEvent::Added(vec![Entry::new(
            EntryId::UNKNOWN,
            "late.txt",
            EntryKind::File,
        )])));
        let told: Vec<ListingEvent> = open.rx.try_iter().collect();
        let kinds: Vec<_> = told
            .iter()
            .filter_map(|e| match e {
                ListingEvent::Error(error) => Some(error.kind),
                ListingEvent::Complete | ListingEvent::Added(_) => panic!("told after: {e:?}"),
                _ => None,
            })
            .collect();
        assert_eq!(
            kinds,
            [
                crate::location::Failure::Missing,
                crate::location::Failure::Left
            ]
        );
        assert!(matches!(told.first(), Some(ListingEvent::Removed(ids)) if ids.len() == 1));
        assert!(open.shared.lock().is_none(), "let go of by its listing");

        // Handed on: nothing more, not even a loss.
        let again = opened_here(&app, &dir, Needs::Nothing);
        events_until(&again.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = again.shared.lock().clone().expect("listed");
        assert_eq!(shared.hand_on().map(|ids| ids.len()), Some(1));
        shared.lose(crate::ListingError::left(crate::words::Words::as_written(
            "unmounted",
        )));
        assert!(!shared.send(ListingEvent::Complete));
        assert!(again.rx.try_iter().next().is_none(), "nothing said");
        open.close();
        again.close();
    }

    /// A scheduler of one worker, held by a job until the sender it gives
    /// is dropped or sent to: what is asked of it meanwhile waits.
    fn held_scheduler() -> (crate::scheduler::Scheduler, std::sync::mpsc::Sender<()>) {
        let scheduler = crate::scheduler::Scheduler::new(1);
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let (taken, started) = std::sync::mpsc::channel::<()>();
        scheduler.spawn_in(
            Lane::SHARED,
            Priority::Visible,
            "test.hold",
            CancelToken::new(),
            move || {
                let _ = taken.send(());
                let _ = wait.recv_timeout(Duration::from_secs(20));
            },
        );
        started
            .recv_timeout(Duration::from_secs(20))
            .expect("the worker holds");
        (scheduler, release)
    }

    /// A folder whose volume goes while it is opened (ADR-149): what the
    /// open finds is lost at once, saying its volume went, never listed
    /// after; one whose volume is about to be let go of holds nothing of
    /// it once opened.
    #[test]
    fn an_open_under_way_is_held_to_what_was_decided_of_its_volume() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("it's opening, été");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();

        let (scheduler, release) = held_scheduler();
        let open = opened_on(&app, scheduler, &dir, Needs::Nothing);
        open.volume_gone(crate::ListingError::left(crate::words::Words::as_written(
            "unmounted",
        )));
        drop(release);
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Error(_)));
        assert!(
            matches!(told.last(), Some(ListingEvent::Error(e)) if e.kind == crate::location::Failure::Left)
        );
        // The open ends lost: nothing listed after, its folder let go of.
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while open.opening.lock().under_way {
            assert!(std::time::Instant::now() < deadline, "never opened");
            std::thread::sleep(Duration::from_millis(5));
        }
        for event in open.rx.try_iter() {
            assert!(
                matches!(&event, ListingEvent::Error(e) if e.kind == crate::location::Failure::Left),
                "told after: {event:?}"
            );
        }
        assert!(open.shared.lock().is_none());
        open.close();

        let (scheduler, release) = held_scheduler();
        let open = opened_on(&app, scheduler, &dir, Needs::Nothing);
        assert!(open.hold_nothing());
        drop(release);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = open.shared.lock().clone().expect("listed");
        assert!(matches!(*shared.folder.read(), Folder::ByPath), "held");
        open.close();
    }

    /// A folder opened again as a volume is mounted at or above it
    /// (ADR-149) is listed again only where its path leads elsewhere now:
    /// one opened since the mount was made, which a pane shows once its
    /// Mount is done, is left as it is, never listed twice.
    #[test]
    fn a_folder_opened_again_where_its_path_leads_to_it_is_left_as_it_is() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("it's mounted, été");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &dir, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let before = open.shared.lock().clone().expect("listed");
        open.reopen();
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while open.opening.lock().under_way {
            assert!(std::time::Instant::now() < deadline, "never looked");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(open.rx.try_iter().next().is_none(), "listed again");
        let after = open.shared.lock().clone().expect("held still");
        assert!(Arc::ptr_eq(&before, &after));
        open.close();
    }

    /// What is asked to be read of a folder as it is opened again in place
    /// (its watch ended, `reopen`) is answered by the folder opened, never
    /// dropped with the one handed on: its rows show still, and what asked
    /// asks no more (AGENTS.md, "a hydration answers every id it is
    /// given").
    #[test]
    fn a_hydration_asked_as_a_folder_is_opened_again_is_answered() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("it's read, été");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let scheduler = crate::scheduler::Scheduler::new(1);
        let open = opened_on(&app, scheduler.clone(), &dir, Needs::Nothing);
        let listed = events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let ids: Vec<EntryId> = listed
            .iter()
            .filter_map(|e| match e {
                ListingEvent::Added(entries) => Some(entries.iter().map(|e| e.id)),
                _ => None,
            })
            .flatten()
            .collect();
        assert_eq!(ids.len(), 1);
        // Its watch ended (its filesystem let go of on demand, VC-4): a
        // volume mounted there opens it again, the same folder.
        drop(open.shared.lock().as_ref().unwrap().watcher.lock().take());
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let (taken, started) = std::sync::mpsc::channel::<()>();
        scheduler.spawn_in(
            Lane::SHARED,
            Priority::Visible,
            "test.hold",
            CancelToken::new(),
            move || {
                let _ = taken.send(());
                let _ = wait.recv_timeout(Duration::from_secs(20));
            },
        );
        started.recv_timeout(Duration::from_secs(20)).unwrap();
        // Opened again first, then read: the folder asked is handed on by
        // then.
        open.reopen();
        open.hydrate(&ids, Priority::Background);
        drop(release);
        let told = events_until(
            &open.rx,
            |e| matches!(e, ListingEvent::Updated(entries) if entries.iter().any(|e| e.id == ids[0])),
        );
        assert!(
            !told.iter().any(|e| matches!(e, ListingEvent::Removed(_))),
            "{told:?}"
        );
        open.close();
    }

    /// A folder opened again whose listing fails once it is open (read by
    /// its path, it cannot be read again) takes out the rows it was handed
    /// on, another folder's, never left beside its failure; a refresh that
    /// fails keeps its own, the files it read still shown under the error.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_listing_that_fails_takes_out_only_what_was_handed_on() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let volume = tmp.path().join("a server");
        let shown = volume.join("it's shown, été");
        std::fs::create_dir_all(&shown).unwrap();
        std::fs::write(shown.join("a.txt"), "a").unwrap();
        crate::fs::reach::pretend_remote(&volume);
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &shown, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let shared = open.shared.lock().clone().expect("listed");
        assert!(matches!(*shared.folder.read(), Folder::ByPath));
        // Read by its path, it cannot be opened for its listing now.
        std::fs::set_permissions(&shown, std::fs::Permissions::from_mode(0o000)).unwrap();
        if Dir::open(&shown).is_ok() {
            // As root, whom no mode refuses: nothing to try here.
            std::fs::set_permissions(&shown, std::fs::Permissions::from_mode(0o755)).unwrap();
            return;
        }
        let another = EntryId::in_folder(FileId::new(1, 2), FileId::new(1, 3), OsStr::new("b"));

        shared.list(&CancelToken::new(), Some(vec![another]), true);
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Error(_)));
        assert!(
            told.iter()
                .any(|e| matches!(e, ListingEvent::Removed(ids) if *ids == [another])),
            "{told:?}"
        );

        shared.list(&CancelToken::new(), Some(vec![another]), false);
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Error(_)));
        assert!(
            !told.iter().any(|e| matches!(e, ListingEvent::Removed(_))),
            "{told:?}"
        );
        std::fs::set_permissions(&shown, std::fs::Permissions::from_mode(0o755)).unwrap();
        open.close();
    }

    /// A listing that fails part way takes out only the rows handed on it
    /// did not list again: one it named before it failed (the same folder
    /// opened again, its ids the same) stays, whether sent or not.
    #[test]
    fn a_listing_that_fails_part_way_keeps_what_it_listed_again() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("it's listed, été");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &dir, Needs::Nothing);
        let listed: Vec<EntryId> = events_until(&open.rx, |e| matches!(e, ListingEvent::Complete))
            .iter()
            .filter_map(|e| match e {
                ListingEvent::Added(entries) => Some(entries.iter().map(|e| e.id)),
                _ => None,
            })
            .flatten()
            .collect();
        let shared = open.shared.lock().clone().expect("listed");
        let another = EntryId::in_folder(FileId::new(1, 2), FileId::new(1, 3), OsStr::new("b"));
        let mut taken = listed.clone();
        taken.push(another);
        shared.fail(&std::io::Error::other("broken"), Some(taken));
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Error(_)));
        assert!(
            told.iter()
                .any(|e| matches!(e, ListingEvent::Removed(ids) if *ids == [another])),
            "{told:?}"
        );
        open.close();
    }

    /// A folder opened again whose path leads nowhere now takes out what
    /// it listed before, never left beside its failure (ADR-149).
    #[cfg(unix)]
    #[test]
    fn a_folder_opened_again_that_fails_takes_out_what_it_listed() {
        let tmp = tempfile::tempdir().unwrap();
        let first = tmp.path().join("first");
        std::fs::create_dir(&first).unwrap();
        std::fs::write(first.join("it's one.txt"), "1").unwrap();
        let link = tmp.path().join("it leads, été");
        std::os::unix::fs::symlink(&first, &link).unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &link, Needs::Nothing);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(tmp.path().join("nowhere"), &link).unwrap();
        open.reopen();
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Error(_)));
        assert!(
            told.iter()
                .any(|e| matches!(e, ListingEvent::Removed(ids) if ids.len() == 1)),
            "{told:?}"
        );
        open.close();
    }

    /// Run in a user and mount namespace of the test's own, where it
    /// mounts as root (`a_folder_mounted_on_demand_stays_as_its_mount_expires`).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_follows_its_mount_expiring() {
        if !crate::testing::in_namespace() {
            crate::testing::as_root_in_a_namespace(
                "fs::path_provider::tests::a_folder_mounted_on_demand_stays_as_its_mount_expires",
            );
        }
    }

    /// A folder whose filesystem an automounter lets go of, unused a while
    /// (autofs, systemd's idle timeout: ADR-149), stays shown, saying
    /// nothing went, its watch ended with it; one on any other mount let go
    /// of is gone. Does nothing outside its namespace.
    #[cfg(target_os = "linux")]
    #[test]
    // Tests' own, on Linux: no console window to keep away.
    #[allow(clippy::disallowed_methods)]
    fn a_folder_mounted_on_demand_stays_as_its_mount_expires() {
        use std::process::Command;
        if !crate::testing::in_namespace() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let shown_on = |name: &str, on_demand: bool| {
            let point = tmp.path().join(name);
            std::fs::create_dir(&point).unwrap();
            assert!(
                Command::new("mount")
                    .args(["-t", "tmpfs", "skwir-test"])
                    .arg(&point)
                    .status()
                    .unwrap()
                    .success()
            );
            let shown = point.join("it's shown, été");
            std::fs::create_dir(&shown).unwrap();
            std::fs::write(shown.join("a.txt"), "a").unwrap();
            // Read by its path, as a remote's folder is: nothing of it held.
            crate::fs::reach::pretend_remote(&point);
            if on_demand {
                crate::fs::reach::pretend_on_demand(&point);
            }
            let open = opened_here(&app, &shown, Needs::Nothing);
            events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
            assert!(
                open.shared
                    .lock()
                    .as_ref()
                    .unwrap()
                    .watcher
                    .lock()
                    .is_some()
            );
            (point, open)
        };
        let umount = |point: &Path| {
            assert!(
                Command::new("umount")
                    .arg(point)
                    .status()
                    .unwrap()
                    .success()
            );
        };

        let (point, open) = shown_on("an automounted share", true);
        umount(&point);
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while open
            .shared
            .lock()
            .as_ref()
            .unwrap()
            .watcher
            .lock()
            .is_some()
        {
            assert!(
                std::time::Instant::now() < deadline,
                "its watch never ended"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let told: Vec<ListingEvent> = open.rx.try_iter().collect();
        assert!(
            !told
                .iter()
                .any(|e| matches!(e, ListingEvent::Error(_) | ListingEvent::Removed(_))),
            "{told:?}"
        );
        open.close();

        let (point, open) = shown_on("a drive", false);
        umount(&point);
        events_until(&open.rx, |e| matches!(e, ListingEvent::Error(_)));
        open.close();
    }

    /// What stats found is told only if no stat begun later was: an older
    /// stat after a newer is left out, read again where only it was
    /// filled by the providers (the newer a stat alone, for an order); a
    /// rename left out takes out the row it renames; what no stat found
    /// here (no ticket) and what is no entry's now pass as they are.
    #[test]
    fn of_two_stats_the_later_begun_stands() {
        let id = |ino| EntryId {
            file: FileId::new(1, ino),
            at: 0,
        };
        let entry = |ino, filled: bool| {
            let mut e = Entry::new(id(ino), format!("it's {ino}, été"), EntryKind::File);
            e.metadata.set(
                crate::entry::keys::SIZE,
                crate::entry::Value::UInt(ino),
                crate::entry::Provenance::Filesystem,
            );
            if filled {
                e.metadata.mark_filled();
            }
            e
        };
        let mut names = Names::default();
        for ino in 1..=3 {
            names.insert(id(ino), format!("it's {ino}, été").into());
        }
        let tickets = |of: &[(u64, u64)]| -> hashing::Map<EntryId, u64> {
            of.iter().map(|&(ino, ticket)| (id(ino), ticket)).collect()
        };
        let told = |(events, again): (Vec<ListingEvent>, Vec<EntryId>)| {
            let ids: Vec<EntryId> = events
                .iter()
                .flat_map(|e| match e {
                    ListingEvent::Updated(batch) | ListingEvent::Added(batch) => {
                        batch.iter().map(|e| e.id).collect::<Vec<_>>()
                    }
                    _ => Vec::new(),
                })
                .collect();
            (ids, again)
        };
        // A stat alone begun later told first: the filled one after it is
        // left out, and read again.
        let newer = names.newest(
            ListingEvent::Updated(vec![entry(1, false)]),
            &tickets(&[(1, 7)]),
        );
        assert_eq!(told(newer), (vec![id(1)], vec![]));
        let older = names.newest(
            ListingEvent::Updated(vec![entry(1, true), entry(2, true)]),
            &tickets(&[(1, 5), (2, 6)]),
        );
        assert_eq!(told(older), (vec![id(2)], vec![id(1)]), "1 read again");
        // Filled told, a stat alone after it from before: left out, as
        // the row holds more.
        let older = names.newest(
            ListingEvent::Updated(vec![entry(2, false)]),
            &tickets(&[(2, 4)]),
        );
        assert_eq!(told(older), (vec![], vec![]));
        // Later still: told, and filled still (the row keeps its fields).
        let later = names.newest(
            ListingEvent::Added(vec![entry(2, false)]),
            &tickets(&[(2, 9)]),
        );
        assert_eq!(told(later), (vec![id(2)], vec![]));
        assert!(Told(names.stated[&id(2)]).filled());
        // No ticket, or no entry's now: as they are, nothing noted.
        let bare = names.newest(
            ListingEvent::Added(vec![entry(3, false), entry(4, false)]),
            &tickets(&[(4, 1)]),
        );
        assert_eq!(told(bare).0, [id(3), id(4)]);
        assert!(!names.stated.contains_key(&id(3)) && !names.stated.contains_key(&id(4)));
        // A rename from a stat begun before the one told: its row goes.
        let (events, _) = names.newest(
            ListingEvent::Renamed(vec![(id(9), entry(2, true))]),
            &tickets(&[(2, 8)]),
        );
        assert!(
            matches!(&events[..], [ListingEvent::Renamed(kept), ListingEvent::Removed(gone)]
                if kept.is_empty() && gone == &[id(9)]),
            "{events:?}"
        );
    }

    /// An entry a hydration re-keyed whose rename is not told yet is told
    /// renamed by whatever tells it first: the watcher's stat of its name,
    /// begun later, told before the hydration's rename, renames the row
    /// (its place and its selection kept), and the rename left out after
    /// it takes out nothing left.
    #[test]
    fn a_rename_left_out_is_told_by_the_stat_that_left_it_out() {
        let id = |ino| EntryId {
            file: FileId::new(1, ino),
            at: 0,
        };
        let name = "it's saved, été";
        let entry = |ino| Entry::new(id(ino), name, EntryKind::File);
        let (old, new) = (id(1), id(2));
        let mut names = Names::default();
        names.insert(old, name.into());
        let mut listing = crate::Listing::default();
        listing.apply(ListingEvent::Added(vec![entry(1)]));
        // The hydration's stat (5) found another file under the name: its
        // row re-keyed, under the names' lock, then filled.
        names.rekey(old, new);
        // The watcher's stat of the name (6) is told first.
        let tickets = |ticket| std::iter::once((new, ticket)).collect::<hashing::Map<_, _>>();
        let (events, _) = names.newest(ListingEvent::Added(vec![entry(2)]), &tickets(6));
        for event in events.into_iter().flat_map(|e| as_now(&names, e)) {
            listing.apply(event);
        }
        assert_eq!(listing.take_renamed(), vec![(old, new)], "renamed");
        // The hydration's rename, from a stat begun before, told after.
        let (events, _) = names.newest(ListingEvent::Renamed(vec![(old, entry(2))]), &tickets(5));
        for event in events.into_iter().flat_map(|e| as_now(&names, e)) {
            listing.apply(event);
        }
        let rows: Vec<EntryId> = listing.iter().map(|e| e.id).collect();
        assert_eq!(rows, vec![new], "one row, renamed");
        assert!(listing.take_renamed().is_empty());
        assert!(names.untold.is_empty());
    }

    /// While Windows lets go of a drive (its Eject asked, ADR-149, 16), a
    /// folder listed there reads nothing of it: a row asked for is answered
    /// unread, as where it cannot be opened. The removal refused, the
    /// rescan told once it is watched again shows what changed meanwhile,
    /// and reads the row answered unread.
    #[cfg(windows)]
    #[test]
    fn a_drive_being_let_go_of_is_read_no_more_until_it_stays() {
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let dir = tmp.path().join("on a stick, l'été");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("it's there.txt"), "x").unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &dir, Needs::Nothing);
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let id = told
            .iter()
            .find_map(|e| match e {
                ListingEvent::Added(batch) => batch.first().map(|e| e.id),
                _ => None,
            })
            .expect("listed");
        let volume = crate::fs::reach::volume_of(&dir).expect("a drive");
        assert!(watch::let_go_on(&volume, Duration::from_secs(5)));
        assert!(watch::letting_go(&dir));
        open.hydrate(&[id], Priority::Visible);
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Unreadable(_)));
        assert!(
            !told.iter().any(|e| matches!(e, ListingEvent::Updated(_))),
            "nothing read: {told:?}"
        );
        // Its removal refused: watched again, and read again.
        std::fs::write(dir.join("it's new.txt"), "y").unwrap();
        watch::watch_again_on(&volume);
        assert!(!watch::letting_go(&dir));
        events_until(
            &open.rx,
            |e| matches!(e, ListingEvent::Added(batch) if batch.iter().any(|e| e.name == "it's new.txt")),
        );
        let told = events_until(
            &open.rx,
            |e| matches!(e, ListingEvent::Updated(batch) if batch.iter().any(|e| e.id == id)),
        );
        let read = told.iter().rev().find_map(|e| match e {
            ListingEvent::Updated(batch) => batch.iter().find(|e| e.id == id),
            _ => None,
        });
        assert!(
            read.is_some_and(|e| e.metadata.is_hydrated()
                && e.metadata.get(crate::entry::keys::UNREAD).is_none()),
            "read again: {read:?}"
        );
        open.close();
    }

    /// A metadata provider that, once armed, holds the next fill it is
    /// asked until let go: a hydration whose providers are slow.
    #[cfg(target_os = "linux")]
    struct SlowFill {
        armed: std::sync::atomic::AtomicBool,
        entered: Mutex<std::sync::mpsc::Sender<()>>,
        release: Mutex<std::sync::mpsc::Receiver<()>>,
    }

    #[cfg(target_os = "linux")]
    impl crate::metadata::MetadataProvider for SlowFill {
        fn id(&self) -> &'static str {
            "held"
        }
        fn fill(&self, _: &Path, _: &mut [Entry]) {
            if self.armed.swap(false, Ordering::SeqCst) {
                let _ = self.entered.lock().send(());
                let _ = self.release.lock().recv_timeout(Duration::from_secs(20));
            }
        }
    }

    /// Of two stats of an entry, the one begun later stands, whichever is
    /// told last: a row hydrated while its file is written, its providers
    /// slow, is told after the watcher's stat of the file closed, and its
    /// mark and its size as they were then are left out; the row is marked
    /// no more, at its last size (ADR-135).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_stat_told_after_a_later_one_is_left_out() {
        use crate::entry::{Value, keys};
        use std::io::Write as _;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("l'été, written");
        std::fs::create_dir(&dir).unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let (entered, on_entered) = std::sync::mpsc::channel();
        let (release, on_release) = std::sync::mpsc::channel();
        let held = Arc::new(SlowFill {
            armed: std::sync::atomic::AtomicBool::new(false),
            entered: Mutex::new(entered),
            release: Mutex::new(on_release),
        });
        app.metadata.register("held", held.clone());
        let scheduler = crate::scheduler::Scheduler::new(4);
        let open = opened_on(&app, scheduler.clone(), &dir, Needs::Nothing);
        let mut listing = crate::Listing::default();
        let name = "it's coming.part";
        // Applies what comes until `done` holds of the row.
        let until = |listing: &mut crate::Listing, done: &dyn Fn(&Entry) -> bool| {
            let deadline = std::time::Instant::now() + Duration::from_secs(20);
            while !listing.iter().find(|e| e.name == name).is_some_and(done) {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                listing.apply(open.rx.recv_timeout(left).expect("told"));
            }
        };
        let marked = |e: &Entry| e.metadata.value(keys::WRITING) == Some(&Value::Bool(true));
        let size = |e: &Entry| e.metadata.value(keys::SIZE).cloned();

        for event in events_until(&open.rx, |e| matches!(e, ListingEvent::Complete)) {
            listing.apply(event);
        }
        let mut file = std::fs::File::create(dir.join(name)).unwrap();
        file.write_all(b"the first part").unwrap();
        until(&mut listing, &marked);
        let id = listing.iter().find(|e| e.name == name).unwrap().id;
        // Its row hydrated while it is written: stat-ed, marked, then held
        // in its providers.
        held.armed.store(true, Ordering::SeqCst);
        open.hydrate(&[id], Priority::Visible);
        on_entered
            .recv_timeout(Duration::from_secs(20))
            .expect("the hydration reached its providers");
        // Written on and closed meanwhile: the watcher's stat says so.
        file.write_all(b", and the rest").unwrap();
        drop(file);
        let last = Some(Value::UInt(28));
        until(&mut listing, &|e| !marked(e) && size(e) == last);
        // The hydration let go: told last, from a stat begun before.
        release.send(()).unwrap();
        assert!(scheduler.wait_idle(Duration::from_secs(20)));
        for event in open.rx.try_iter() {
            listing.apply(event);
        }
        let row = listing.iter().find(|e| e.name == name).unwrap();
        assert!(!marked(row), "marked no more");
        assert_eq!(size(row), last, "at its last size");
        open.close();
    }

    /// A row's first hydration left out behind a refresh's listing begun
    /// after it, which stats nothing (F5 while a slow server answers it):
    /// it is read again, its row hydrated, where it stayed unread for good,
    /// its asker waiting on that answer.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_hydration_left_out_behind_a_listing_is_read_again() {
        use crate::entry::keys;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("l'été, slow");
        std::fs::create_dir(&dir).unwrap();
        let name = "it's twelve bytes";
        std::fs::write(dir.join(name), b"twelve bytes").unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let scheduler = crate::scheduler::Scheduler::new(4);
        let open = opened_on(&app, scheduler.clone(), &dir, Needs::Nothing);
        let mut listing = crate::Listing::default();
        for event in events_until(&open.rx, |e| matches!(e, ListingEvent::Complete)) {
            listing.apply(event);
        }
        let id = listing.iter().find(|e| e.name == name).unwrap().id;
        // Its first hydration stat-ed it, then held before it applies what
        // it found, as one whose server answers the rest slowly.
        let (at, on_at) = std::sync::mpsc::channel::<()>();
        let (go, on_go) = std::sync::mpsc::channel::<()>();
        let shared = open.shared.lock().clone().expect("listed");
        *shared.hydration_at.lock() = Some(Box::new(move || {
            at.send(()).unwrap();
            on_go.recv_timeout(Duration::from_secs(20)).expect("let go");
        }));
        open.hydrate(&[id], Priority::Visible);
        on_at
            .recv_timeout(Duration::from_secs(20))
            .expect("the hydration stat-ed it");
        // F5 meanwhile: listed again, bare.
        open.refresh();
        for event in events_until(&open.rx, |e| matches!(e, ListingEvent::Complete)) {
            listing.apply(event);
        }
        // The hydration let go, its answer left out behind the listing.
        go.send(()).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        let size = |listing: &crate::Listing| {
            listing
                .iter()
                .find(|e| e.name == name)
                .and_then(|e| e.metadata.value(keys::SIZE).cloned())
        };
        while size(&listing).is_none() {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match open.rx.recv_timeout(left) {
                Ok(event) => {
                    listing.apply(event);
                }
                Err(_) => break,
            }
        }
        assert_eq!(
            size(&listing),
            Some(crate::entry::Value::UInt(12)),
            "read again, hydrated"
        );
        assert!(scheduler.wait_idle(Duration::from_secs(20)));
        open.close();
    }

    /// A refresh read while a name moves away and back (F5 during `mv b
    /// b2; mv b2 b`, told by the watcher meanwhile) shows what the watcher
    /// found since: the name it read, gone since, is not shown, and the row
    /// it did not see, back since, stays.
    #[test]
    fn a_refresh_keeps_what_was_found_of_a_name_since_it_began() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("l'été, moving");
        std::fs::create_dir(&dir).unwrap();
        let (a, b, c, moved) = ("it's a", "it's b, été", "it's c", "it's b, moved");
        for name in [a, b, c] {
            std::fs::write(dir.join(name), name).unwrap();
        }
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let scheduler = crate::scheduler::Scheduler::new(4);
        let open = opened_on(&app, scheduler.clone(), &dir, Needs::Nothing);
        let mut listing = crate::Listing::default();
        for event in events_until(&open.rx, |e| matches!(e, ListingEvent::Complete)) {
            listing.apply(event);
        }
        let shown = |listing: &crate::Listing| -> Vec<String> {
            let mut names: Vec<String> = listing
                .iter()
                .map(|e| e.name.to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        // Applies what comes until the names shown are `want`.
        let until = |listing: &mut crate::Listing, want: &[&str]| {
            let deadline = std::time::Instant::now() + Duration::from_secs(20);
            while shown(listing) != want {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                listing.apply(open.rx.recv_timeout(left).expect("told"));
            }
        };
        until(&mut listing, &[a, b, c]);
        // The refresh held where it reads, the watcher applying meanwhile.
        let (at, on_at) = std::sync::mpsc::channel::<Option<OsString>>();
        let (go, on_go) = std::sync::mpsc::channel::<()>();
        let shared = open.shared.lock().clone().expect("listed");
        *shared.listing_at.lock() = Some(Box::new(move |name| {
            at.send(name.map(OsStr::to_os_string)).unwrap();
            on_go.recv_timeout(Duration::from_secs(20)).expect("let go");
        }));
        open.refresh();
        // About to read the folder: the name moves away, told.
        assert_eq!(on_at.recv_timeout(Duration::from_secs(20)).unwrap(), None);
        std::fs::rename(dir.join(b), dir.join(moved)).unwrap();
        until(&mut listing, &[a, moved, c]);
        go.send(()).unwrap();
        // Read as it was then (the name moved), then moved back, told.
        assert!(
            on_at
                .recv_timeout(Duration::from_secs(20))
                .unwrap()
                .is_some()
        );
        std::fs::rename(dir.join(moved), dir.join(b)).unwrap();
        until(&mut listing, &[a, b, c]);
        go.send(()).unwrap();
        for event in events_until(&open.rx, |e| matches!(e, ListingEvent::Complete)) {
            listing.apply(event);
        }
        assert!(scheduler.wait_idle(Duration::from_secs(20)));
        for event in open.rx.try_iter() {
            listing.apply(event);
        }
        assert_eq!(shown(&listing), [a, b, c], "as the watcher found them");
        open.close();
    }

    /// A folder opened for an order by a stat (a date) is complete once
    /// every entry is stat-ed, none filled by the metadata providers, which
    /// are not asked: an order that reads no more waits for no more
    /// (ADR-121, amended 2026-11-24). For an order by what they say (a
    /// rating), every entry is filled before it completes; asked for a row,
    /// an entry is filled whatever the order.
    #[test]
    fn a_folder_is_read_as_far_as_its_order_reads_before_it_completes() {
        use std::sync::atomic::AtomicUsize;
        /// Counts the entries it is asked to fill.
        struct Count(Arc<AtomicUsize>);
        impl crate::metadata::MetadataProvider for Count {
            fn id(&self) -> &'static str {
                "count"
            }
            fn fill(&self, _: &Path, entries: &mut [Entry]) {
                self.0.fetch_add(entries.len(), Ordering::SeqCst);
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("many, l'été");
        std::fs::create_dir(&dir).unwrap();
        for i in 0..150 {
            std::fs::write(dir.join(format!("it's {i}.txt")), "x").unwrap();
        }
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let asked = Arc::new(AtomicUsize::new(0));
        app.metadata
            .register("count", Arc::new(Count(Arc::clone(&asked))));
        let read = |told: &[ListingEvent]| -> (usize, usize) {
            let updated = told.iter().filter_map(|e| match e {
                ListingEvent::Updated(entries) => Some(entries),
                _ => None,
            });
            let all: Vec<&Entry> = updated.flatten().collect();
            assert!(all.iter().all(|e| e.metadata.is_hydrated()), "stat-ed");
            let filled = all.iter().filter(|e| e.metadata.is_filled()).count();
            (all.len(), filled)
        };

        let open = opened_here(&app, &dir, Needs::Stat);
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        assert_eq!(read(&told), (150, 0), "stat-ed, none filled");
        assert_eq!(asked.load(Ordering::SeqCst), 0, "no provider asked");
        // A row drawn asks for the rest.
        let ids: Vec<EntryId> = told
            .iter()
            .filter_map(|e| match e {
                ListingEvent::Updated(entries) => Some(entries.iter().map(|e| e.id)),
                _ => None,
            })
            .flatten()
            .take(2)
            .collect();
        open.hydrate(&ids, Priority::Visible);
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Updated(_)));
        assert_eq!(read(&told), (2, 2), "filled once asked for");
        // A refresh reads again each entry as far as it was read: the two
        // filled by the providers again, the rest stat-ed alone.
        assert!(app.scheduler.wait_idle(Duration::from_secs(20)));
        let before = asked.load(Ordering::SeqCst);
        open.refresh();
        let mut told = Vec::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while read(&told).0 < 150 {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            told.push(open.rx.recv_timeout(left).expect("read again in time"));
        }
        assert!(app.scheduler.wait_idle(Duration::from_secs(20)));
        told.extend(open.rx.try_iter());
        assert_eq!(read(&told), (150, 2), "as far as each was read");
        assert_eq!(asked.load(Ordering::SeqCst) - before, 2, "two filled again");
        open.close();

        let open = opened_here(&app, &dir, Needs::Providers);
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        assert_eq!(read(&told), (150, 150), "every entry filled first");
        open.close();
    }

    /// A folder read by its path (a remote's, as pretended) is opened once
    /// for a read: the listing's own stats of every entry, made before it
    /// completes for a pane whose order reads them, read in the folder the
    /// listing opened, never once more for each batch (ADR-149).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_read_by_its_path_is_opened_once_a_read() {
        let tmp = tempfile::tempdir().unwrap();
        let volume = tmp.path().join("a server");
        let shown = volume.join("many, été");
        std::fs::create_dir_all(&shown).unwrap();
        for i in 0..300 {
            std::fs::write(shown.join(format!("it's {i}.txt")), "x").unwrap();
        }
        crate::fs::reach::pretend_remote(&volume);
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = opened_here(&app, &shown, Needs::Providers);
        let told = events_until(&open.rx, |e| matches!(e, ListingEvent::Complete));
        let updated: usize = told
            .iter()
            .filter_map(|e| match e {
                ListingEvent::Updated(entries) => Some(entries.len()),
                _ => None,
            })
            .sum();
        assert_eq!(updated, 300, "every entry read before it completes");
        let shared = open.shared.lock().clone().expect("listed");
        assert!(matches!(*shared.folder.read(), Folder::ByPath));
        assert_eq!(shared.opens.load(Ordering::Relaxed), 1, "opened once");
        open.close();
    }

    /// A folder on a volume the user may let go of (here a remote, as
    /// pretended) is read by its path, held between reads by nothing
    /// that would refuse its unmount (ADR-149, amended); renamed within
    /// its folder it is found there by its identity and followed, what is
    /// made in it after told all the same; moved elsewhere, it is gone.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_the_user_may_let_go_of_is_held_by_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let volume = tmp.path().join("a server");
        let shown = volume.join("it's shown, été");
        std::fs::create_dir_all(&shown).unwrap();
        std::fs::write(shown.join("a.txt"), "a").unwrap();
        crate::fs::reach::pretend_remote(&volume);
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let open = app.open_location(&Location::from_path(&shown)).unwrap();
        until(&open, |e| matches!(e, ListingEvent::Complete));
        assert!(
            wait_let_go(&volume, Duration::from_secs(20)),
            "nothing of it held between reads"
        );
        // Renamed within its folder: followed.
        let renamed = volume.join("renamed, l'été");
        std::fs::rename(&shown, &renamed).unwrap();
        let moved = until(&open, |e| matches!(e, ListingEvent::Moved(_)));
        assert!(
            matches!(moved.last(), Some(ListingEvent::Moved(to)) if *to == renamed),
            "{moved:?}"
        );
        std::fs::write(renamed.join("b.txt"), "b").unwrap();
        until(
            &open,
            |e| matches!(e, ListingEvent::Added(added) if added.iter().any(|e| e.name == "b.txt")),
        );
        // Moved elsewhere: not followed, gone.
        let elsewhere = tmp.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        std::fs::rename(&renamed, elsewhere.join("it")).unwrap();
        let gone = until(&open, |e| matches!(e, ListingEvent::Error(_)));
        assert!(
            matches!(gone.last(), Some(ListingEvent::Error(e)) if e.kind == crate::location::Failure::Missing),
            "{gone:?}"
        );
        open.close();
    }

    #[test]
    fn a_name_listed_anew_leaves_no_row_beside_it() {
        let folder = FileId::new(1, 2);
        let id =
            |ino, name: &str| EntryId::in_folder(FileId::new(1, ino), folder, OsStr::new(name));
        let (kept_file, gone_file) = (id(10, "kept.txt"), id(11, "gone.txt"));
        // "a folder" noted under 20; the watcher added it under 21 after
        // the refresh noted what it starts from; the listing finds it as
        // 22, sshfs having numbered it anew meanwhile.
        let (noted, added_since, listed) =
            (id(20, "a folder"), id(21, "a folder"), id(22, "a folder"));
        let (kept, gone) = gone_after(
            Some(vec![kept_file, gone_file, noted]),
            &[kept_file, listed],
            vec![added_since],
        );
        assert_eq!(kept, [kept_file]);
        assert_eq!(gone, [gone_file, noted, added_since], "one name, one row");
        // A first listing notes nothing: what a name held before still goes.
        let (kept, gone) = gone_after(None, &[listed], vec![added_since]);
        assert!(kept.is_empty());
        assert_eq!(gone, [added_since]);
        // An id seen under another name stays.
        let (_, gone) = gone_after(Some(vec![]), &[added_since], vec![added_since]);
        assert!(gone.is_empty());
    }

    /// What may take the square of a folder's size takes far longer than
    /// this; what takes its size, a fraction of it, unoptimized.
    const LINEAR_WITHIN: Duration = Duration::from_secs(5);

    /// A folder its FUSE program numbered anew: every name's id replaced,
    /// and every id noted before gone, each once.
    #[test]
    fn a_folder_numbered_anew_goes_in_one_pass() {
        let folder = FileId::new(1, 2);
        let n = 100_000;
        let id = |ino| EntryId::in_folder(FileId::new(1, ino), folder, OsStr::new("a"));
        let before: Vec<EntryId> = (0..n).map(id).collect();
        let now: Vec<EntryId> = (n..2 * n).map(id).collect();
        let started = std::time::Instant::now();
        let (kept, gone) = gone_after(Some(before.clone()), &now, before.clone());
        assert!(started.elapsed() < LINEAR_WITHIN, "{:?}", started.elapsed());
        assert!(kept.is_empty());
        assert_eq!(gone, before, "each once, in order");
    }

    fn named(ino: u64, name: &str) -> Entry {
        let id = EntryId::in_folder(FileId::new(1, ino), FileId::new(1, 2), OsStr::new(name));
        Entry::new(id, name, EntryKind::File)
    }

    /// A bulk rename and as many editors saving, in one batch: each paired
    /// by a map, nothing left over.
    #[test]
    fn a_batch_of_renames_pairs_in_one_pass() {
        let n = 50_000;
        let (mut removed, mut added, mut replaced) = (Vec::new(), Vec::new(), Vec::new());
        let mut expected = std::collections::HashMap::new();
        for i in 0..n {
            // Renamed: one name went, one came.
            let (old, new) = (named(i, &format!("old {i}")), named(i, &format!("new {i}")));
            expected.insert(old.id, new.id);
            removed.push(old.id);
            added.push(new);
            // Saved over: the name held one file, now another.
            let (stale, saved) = (
                named(n + i, &format!("saved {i}")),
                named(2 * n + i, &format!("saved {i}")),
            );
            expected.insert(stale.id, saved.id);
            removed.push(stale.id);
            replaced.push((stale.id, saved.id));
            added.push(saved);
        }
        let started = std::time::Instant::now();
        let (removed, renamed, added) = pair_changes(removed, added, replaced);
        assert!(started.elapsed() < LINEAR_WITHIN, "{:?}", started.elapsed());
        assert!(removed.is_empty() && added.is_empty());
        assert_eq!(renamed.len(), expected.len());
        for (old, new) in &renamed {
            assert_eq!(expected.get(old), Some(&new.id));
        }
    }

    /// Each file takes the name of the next: each row follows its file,
    /// and the last name's row follows the file that took it.
    #[test]
    fn a_name_taken_by_its_neighbour_follows_both() {
        let (n0, n1, n2) = (named(0, "n0"), named(1, "n1"), named(2, "n2"));
        let (to_n1, to_n2) = (named(0, "n1"), named(1, "n2"));
        let (removed, renamed, added) = pair_changes(
            vec![n0.id, n1.id, n2.id],
            vec![to_n1.clone(), to_n2.clone()],
            vec![(n1.id, to_n1.id), (n2.id, to_n2.id)],
        );
        assert!(removed.is_empty() && added.is_empty());
        let pairs: Vec<(EntryId, EntryId)> = renamed.iter().map(|(old, e)| (*old, e.id)).collect();
        assert_eq!(
            pairs,
            [(n0.id, to_n1.id), (n1.id, to_n2.id), (n2.id, to_n2.id)]
        );
    }

    /// A folder whose stats never agree with its listing: every entry
    /// re-keyed, each alias found by its target, followed when re-keyed
    /// again, gone once the stat agrees.
    #[test]
    fn every_entry_re_keyed_finds_its_alias_by_its_target() {
        let folder = FileId::new(1, 2);
        let n = 50_000;
        let id =
            |ino: u64, name: &str| EntryId::in_folder(FileId::new(1, ino), folder, name.as_ref());
        let mut names = Names::default();
        let listed: Vec<(EntryId, String)> = (0..n)
            .map(|i| {
                let name = i.to_string();
                (id(i, &name), name)
            })
            .collect();
        for (provisional, name) in &listed {
            names.insert(*provisional, name.into());
        }
        let started = std::time::Instant::now();
        for (i, (provisional, name)) in listed.iter().enumerate() {
            names.rekey(*provisional, id(n + i as u64, name));
        }
        for (i, (_, name)) in listed.iter().enumerate() {
            names.rekey(id(n + i as u64, name), id(2 * n + i as u64, name));
        }
        assert!(started.elapsed() < LINEAR_WITHIN, "{:?}", started.elapsed());
        for (i, (provisional, name)) in listed.iter().enumerate() {
            assert_eq!(names.listing_id(*provisional), id(2 * n + i as u64, name));
        }
        // The stat agrees with the listing again: no alias left for it.
        let (first, name) = &listed[0];
        names.rekey(id(2 * n, name), *first);
        assert_eq!(names.listing_id(*first), *first);
        assert_eq!(names.aliases.len(), listed.len() - 1);
        assert_eq!(names.aliased.len(), listed.len() - 1);
        assert_eq!(names.by_name.get(OsStr::new(name.as_str())), Some(first));
    }

    /// The pane's rows after `events`, from `rows`.
    fn shown(mut rows: Vec<EntryId>, events: Vec<ListingEvent>) -> Vec<EntryId> {
        for event in events {
            match event {
                ListingEvent::Added(batch) => {
                    for e in batch {
                        if !rows.contains(&e.id) {
                            rows.push(e.id);
                        }
                    }
                }
                ListingEvent::Removed(ids) => rows.retain(|id| !ids.contains(id)),
                ListingEvent::Renamed(pairs) => {
                    for (old, new) in pairs {
                        rows.retain(|id| *id != old);
                        rows.push(new.id);
                    }
                }
                _ => {}
            }
        }
        rows
    }

    #[test]
    fn workers_ending_out_of_order_leave_a_name_one_row() {
        let folder = FileId::new(1, 2);
        let name = OsStr::new("a folder");
        let id = |ino| EntryId::in_folder(FileId::new(1, ino), folder, name);
        let entry = |id| Entry::new(id, name, EntryKind::Directory);
        let (shown_first, by_watcher, by_listing) = (id(20), id(21), id(22));
        let mut names = Names::default();
        names.insert(shown_first, name.into());
        // The watcher stats it anew (sshfs numbered it 21) and notes so;
        // before it sends, a refresh's listing finds it as 22, sends that
        // and what the name held before; then the watcher sends.
        let stale = names.insert(by_watcher, name.into());
        assert_eq!(stale, Some(shown_first));
        let replaced = names.insert(by_listing, name.into());
        assert_eq!(replaced, Some(by_watcher));
        let mut events = as_now(&names, ListingEvent::Added(vec![entry(by_listing)]));
        events.extend(as_now(&names, ListingEvent::Removed(vec![by_watcher])));
        events.extend(as_now(&names, ListingEvent::Removed(vec![shown_first])));
        events.extend(as_now(&names, ListingEvent::Added(vec![entry(by_watcher)])));
        assert_eq!(
            shown(vec![shown_first], events),
            [by_listing],
            "one name, one row"
        );

        // A rename whose new end went since is its old end's removal; one
        // whose old end came back is the new end's arrival.
        let (old, new) = (id(30), id(31));
        let pairs = || ListingEvent::Renamed(vec![(old, entry(new))]);
        let events = as_now(&names, pairs());
        assert!(matches!(&events[..], [ListingEvent::Removed(ids)] if *ids == [old]));
        names.insert(old, "old".into());
        names.insert(new, "new".into());
        let events = as_now(&names, pairs());
        assert!(matches!(&events[..], [ListingEvent::Added(batch)] if batch[0].id == new));
        names.remove_id(old);
        let events = as_now(&names, pairs());
        assert!(matches!(&events[..], [ListingEvent::Renamed(pairs)] if pairs[0].0 == old));
    }
}
