//! skwir plugin: cleaners (ADR-095, 7). Duplicate files, pictures that
//! look alike, empty folders and old downloads found below a folder, each
//! answered as a plan whose steps put what was found in the trash, never
//! delete it: whoever asked reviews it before it applies, and Undo brings
//! it all back. No model: what is found is found by rules a person can
//! check (the same bytes, looks a few bits apart, nothing inside, not
//! modified for so many days). Nothing is read until a command is asked.
//!
//! Each command walks below its folder as searches do (`walk`): never
//! through a link, never into a private folder nor one the exclusions keep
//! from searches, in its folder's lane where it is a remote's (ADR-077).
//! A look through may take minutes (every copy's bytes are hashed): it is
//! a task in Activity, with Cancel, and asked in a window it runs while
//! the window goes on, its plan proposed for review once it ends
//! (`planned`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use parking_lot::Mutex;
use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::command::Outcome;
use skwir_core::fs::reach;
use skwir_core::op::Plan;
use skwir_core::os_path::{self, PathArg};
use skwir_core::plugin::{Group, Plugin};
use skwir_core::scheduler::{self, Lane, Priority};
use skwir_core::task::Task;
use skwir_core::words;
use skwir_core::words::{Arg, List, Words};
use skwir_core::workspace::PaneId;

mod alike;
mod clean_up;
mod duplicates;
mod empty_folders;
mod similar;
mod stale_downloads;
mod walk;

#[cfg(test)]
mod tests;

/// The plugin's id: the owner of its commands, its settings' namespace.
pub const ID: &str = "cleaners";

/// The plugin. It keeps its lifetime, what a command asked of it still
/// makes stopping once it is turned off, and the scans under way.
#[derive(Default)]
pub struct CleanersPlugin {
    lifetime: Mutex<Option<CancelToken>>,
    scans: Scans,
}

impl CleanersPlugin {
    /// How many scans are under way: what a test waits to see end.
    #[cfg(test)]
    pub(crate) fn scanning(&self) -> usize {
        self.scans.0.lock().len()
    }
}

/// The scans under way, each by its command and folder: one asked again
/// of a folder it looks through already is refused (`Scans::begin`).
#[derive(Clone, Default)]
struct Scans(Arc<Mutex<HashSet<(&'static str, PathBuf)>>>);

impl Scans {
    /// A scan by `command` of `folder` begins, ended as what it answers
    /// goes; `None` where one looks through it already.
    fn begin(&self, command: &'static str, folder: &Path) -> Option<Scanning> {
        let key = (command, folder.to_owned());
        self.0.lock().insert(key.clone()).then(|| Scanning {
            scans: self.clone(),
            key,
        })
    }
}

/// A scan under way, ended when dropped.
struct Scanning {
    scans: Scans,
    key: (&'static str, PathBuf),
}

impl Drop for Scanning {
    fn drop(&mut self) {
        self.scans.0.lock().remove(&self.key);
    }
}

impl Plugin for CleanersPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> Words {
        words!(
            cleaners_plugin_title = "Cleaners",
            note = "A plugin's name on the Plugins page: it finds duplicate files, similar pictures, empty folders and old downloads, and offers to put them in the trash."
        )
    }

    fn description(&self) -> Words {
        words!(
            cleaners_plugin_description = "Finds duplicate files, similar pictures, empty folders and old downloads, and offers to put them in the trash: you review what it found before anything moves",
            note = "What the Cleaners plugin does, under its name on the Plugins page."
        )
    }

    fn group(&self) -> Option<Group> {
        Some(Group::Tools)
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::{Capabilities, Capability};
        // Duplicates are told by what files hold (their hash, read through
        // the fields); its plans change files.
        Capabilities::of(&[Capability::Read, Capability::Write])
    }

    fn register(&self, app: &App) {
        let lifetime = app.lifetime().child();
        if let Some(before) = self.lifetime.lock().replace(lifetime.clone()) {
            before.cancel();
        }
        duplicates::register(app, &lifetime, &self.scans);
        similar::register(app, &lifetime, &self.scans);
        empty_folders::register(app, &lifetime, &self.scans);
        stale_downloads::register(app, &lifetime, &self.scans);
        clean_up::register(app);
    }

    fn on_disable(&self, _app: &App) {
        if let Some(lifetime) = self.lifetime.lock().take() {
            lifetime.cancel();
        }
    }
}

/// The folder a command looks through: `root` where it is given (an
/// absolute path, `os_path::absolute`), else the folder `pane` shows (the
/// active pane's when none is named).
///
/// # Errors
/// A relative `root`, or a pane that shows no folder.
fn root_of(app: &App, root: Option<PathArg>, pane: Option<PaneId>) -> anyhow::Result<PathBuf> {
    match root {
        Some(root) => Ok(os_path::absolute(&root)?.to_owned()),
        None => app.pane_dir(app.pane_or_active(pane)),
    }
}

/// Where a command looks: found on whichever thread its plan is made (a
/// pane's folder, or the Downloads folder, read from the desktop's list).
type Folder = Box<dyn FnOnce() -> anyhow::Result<PathBuf> + Send>;

/// What a command makes its plan with, below the folder found, as the
/// task Activity shows (`Task`: what stops it, how far it went), told
/// whether a remote holds that folder (`fs::reach::holding`, asked once).
type Make = Box<dyn FnOnce(&Path, &Task, bool) -> anyhow::Result<Plan> + Send>;

/// What a command asks of a cleaner.
struct Cleaner {
    /// The command's name: one scan of a folder by each at a time.
    command: &'static str,
    /// Where it looks.
    folder: Folder,
    /// What Activity says it does there, by the folder found: "Find
    /// duplicates in “Photos”".
    title: fn(&Path) -> Words,
    /// The plan it makes there.
    make: Make,
}

/// Why a cleaner made no plan.
enum Stop {
    /// It looks through that folder already: said, as no error.
    UnderWay(Words),
    Failed(anyhow::Error),
}

impl From<anyhow::Error> for Stop {
    fn from(error: anyhow::Error) -> Self {
        Stop::Failed(error)
    }
}

impl From<Stop> for anyhow::Error {
    fn from(stop: Stop) -> Self {
        match stop {
            Stop::UnderWay(said) => said.into(),
            Stop::Failed(error) => error,
        }
    }
}

/// The plan a cleaner makes, for review. Its look through is a task of
/// its own in Activity, with Cancel (`App::tasks`), stopped also when the
/// plugin is turned off (`lifetime`); one asked again of a folder its
/// command looks through already is refused, saying so (`scans`). Asked
/// in a window (on its thread, or as a plan it makes on a worker:
/// `app::asking_pane`), it runs on a thread of its own while the window
/// goes on, nothing waiting behind it, and what it found is proposed for
/// review once it ends, or what stopped it is said. Not on the scheduler's
/// pool: a scan may read for minutes, which a worker held would take from
/// every folder and preview. Asked elsewhere (an agent, a script), it is
/// made where it is asked, the caller's job stopping it too
/// (`scheduler::job_token`), and answered as a plan that asks for review.
///
/// # Errors
/// Asked elsewhere: what `cleaner` answers, that it is under way already,
/// or that it was stopped; in a window, a thread that could not start.
fn planned(
    app: &App,
    lifetime: &CancelToken,
    scans: &Scans,
    cleaner: Cleaner,
) -> anyhow::Result<Outcome> {
    if scheduler::on_window_thread() || skwir_core::app::asking_pane().is_some() {
        let cancel = lifetime.child();
        let weak = app.weak();
        let scans = scans.clone();
        std::thread::Builder::new()
            .name("cleaners".into())
            .spawn(move || {
                let Some(app) = weak.upgrade() else { return };
                let answer = made(&app, &cancel, &scans, cleaner);
                if cancel.is_cancelled() {
                    return;
                }
                match answer {
                    // What a cleaner found is the user's to look over
                    // before anything goes to the trash (ADR-095); the scan
                    // ends once it is proposed.
                    Ok((plan, _scanning)) => app.propose(plan.asking_review()),
                    Err(Stop::UnderWay(said)) => app.notify(NotifyLevel::Info, said),
                    Err(Stop::Failed(error)) => {
                        app.notify(NotifyLevel::Error, Words::of_error(error));
                    }
                }
            })?;
        return Ok(Outcome::Done);
    }
    let cancel =
        scheduler::job_token().map_or_else(|| lifetime.child(), |job| job.linked(lifetime));
    let (plan, _scanning) = made(app, &cancel, scans, cleaner)?;
    Ok(Outcome::Plan(plan.asking_review()))
}

/// The plan `cleaner` makes below the folder it finds, with the scan it
/// is (`Scanning`, under way until let go of), in that folder's lane (its
/// remote's, ADR-077): on this thread where that is the shared lane or
/// the one it runs in already, else on a worker of that lane, waited for.
/// Shown in Activity from the moment its folder is known to its end,
/// Cancel there stopping it (`cancel`). A folder whose things cannot be
/// put in the trash, or one its command looks through already, is refused
/// before anything below it is read.
///
/// # Errors
/// What `cleaner` answers, a folder that keeps no trash, a scan of it
/// under way, or that it was stopped.
fn made(
    app: &App,
    cancel: &CancelToken,
    scans: &Scans,
    cleaner: Cleaner,
) -> Result<(Plan, Scanning), Stop> {
    let Cleaner {
        command,
        folder,
        title,
        make,
    } = cleaner;
    let folder = folder()?;
    // Asked once, a link on the way followed, its own too: whether it
    // keeps a trash, the lane it is read in, what its walk probes.
    let remote = reach::holding(&folder);
    trashable(&folder, remote.as_deref())?;
    let Some(scanning) = scans.begin(command, &folder) else {
        return Err(Stop::UnderWay(words!(
            cleaners_under_way =
                "{ $task } is under way already: what it finds is proposed for review once it ends",
            task = title(&folder),
            note = "Said where a cleaner (duplicates, similar pictures, empty folders, old downloads) is asked again of a folder it looks through already. task: what it does, as Activity names it (Find duplicates in “Photos”)."
        )));
    };
    // Gone from Activity once the plan is made, or given up.
    let task = Arc::new(app.tasks.start(title(&folder), cancel.clone()));
    let lane = remote.as_ref().map_or(Lane::SHARED, |remote| remote.lane());
    let remote = remote.is_some();
    if lane == Lane::SHARED || scheduler::running_lane() == Some(lane) {
        return Ok((make(&folder, &task, remote)?, scanning));
    }
    let (tx, rx) = mpsc::sync_channel(1);
    let held = Arc::clone(&task);
    app.scheduler.spawn_in(
        lane,
        Priority::Normal,
        "cleaners",
        cancel.clone(),
        move || {
            let _ = tx.send(make(&folder, &held, remote));
        },
    );
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(answer) => return Ok((answer?, scanning)),
            Err(mpsc::RecvTimeoutError::Timeout) if !cancel.is_cancelled() => {}
            // Cancelled, or skipped by the scheduler once cancelled.
            Err(_) => return Err(Stop::Failed(walk::cancelled().into())),
        }
    }
}

/// Refuse `folder` where what a cleaner finds cannot go to the trash:
/// held by a remote (`remote`, asked of the mount table, the links on the
/// way followed, the folder's own too: `~/tablet`, a link into a tablet's
/// mount, holds the tablet's files) whose program keeps none.
///
/// # Errors
/// A folder that keeps no trash, or one inside a trash.
fn trashable(folder: &Path, remote: Option<&reach::Remote>) -> anyhow::Result<()> {
    anyhow::ensure!(
        remote.is_none_or(reach::Remote::by_kernel),
        words!(
            cleaners_no_trash_there = "{ $folder } is in a network folder a program mounts, which keeps no trash: what a cleaner finds goes to the trash",
            folder = folder,
            note = "An error: a cleaner (duplicates, similar pictures, empty folders, old downloads) was asked of a server's folder mounted by a program (sshfs, rclone, GVfs), where nothing can be put in a trash. folder: its path."
        )
    );
    anyhow::ensure!(
        skwir_core::op::in_trash(folder).is_none(),
        words!(
            cleaners_in_trash = "{ $folder } is in the trash",
            folder = folder,
            note = "An error: a cleaner (duplicates, similar pictures, empty folders, old downloads) was asked of a folder inside a trash. folder: its path."
        )
    );
    Ok(())
}

/// How many things a note names before it counts the rest.
const NAMED: usize = 3;

/// `paths` as a list a note says, the first [`NAMED`] by their paths
/// below `root`, then how many more.
fn some_of(root: &Path, paths: &[&Path]) -> List {
    let mut items: Vec<Arg> = paths
        .iter()
        .take(NAMED)
        .map(|path| Arg::from(path.strip_prefix(root).unwrap_or(path)))
        .collect();
    if paths.len() > NAMED {
        items.push(Arg::from(words!(
            cleaners_more = "{ $count ->
                [one] { $count } more
               *[other] { $count } more
            }",
            count = paths.len() - NAMED,
            note = "The last item of a list of files or folders a cleaner's plan names: how many more it does not name."
        )));
    }
    List::and(items)
}

/// A plan's note made of its sentences, each whole, in their order: three
/// at most (what a cleaner says).
fn note_of(mut sentences: Vec<Words>) -> Option<Words> {
    debug_assert!(sentences.len() <= 3, "a note of three sentences at most");
    let third = (sentences.len() > 2).then(|| sentences.remove(2));
    let second = (sentences.len() > 1).then(|| sentences.remove(1));
    let first = sentences.pop()?;
    Some(match (second, third) {
        (None, _) => first,
        (Some(second), None) => words!(
            cleaners_note_two = "{ $first } { $second }",
            first = first,
            second = second,
            note = "Two sentences of what the review says of a cleaner's plan, one after the other: each is a whole sentence of its own."
        ),
        (Some(second), Some(third)) => words!(
            cleaners_note_three = "{ $first } { $second } { $third }",
            first = first,
            second = second,
            third = third,
            note = "Three sentences of what the review says of a cleaner's plan, one after the other: each is a whole sentence of its own."
        ),
    })
}
