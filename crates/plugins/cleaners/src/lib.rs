//! skwir plugin: cleaners (ADR-095, 7). Duplicate files, empty folders and
//! old downloads found below a folder, each answered as a plan whose steps
//! put what was found in the trash, never delete it: whoever asked reviews
//! it before it applies, and Undo brings it all back. No model: what is
//! found is found by rules a person can check (the same bytes, nothing
//! inside, not modified for so many days). Nothing is read until a
//! command is asked.
//!
//! Each command walks below its folder as searches do (`walk`): never
//! through a link, never into a private folder nor one the exclusions keep
//! from searches, in its folder's lane where it is a remote's (ADR-077).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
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
use skwir_core::words;
use skwir_core::words::{Arg, List, Words};
use skwir_core::workspace::PaneId;

mod duplicates;
mod empty_folders;
mod stale_downloads;
mod walk;

#[cfg(test)]
mod tests;

/// The plugin's id: the owner of its commands, its settings' namespace.
pub const ID: &str = "cleaners";

/// The plugin. It keeps only its lifetime: what a command asked of it
/// still makes stops once it is turned off.
#[derive(Default)]
pub struct CleanersPlugin {
    lifetime: Mutex<Option<CancelToken>>,
}

impl Plugin for CleanersPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> Words {
        words!(
            cleaners_plugin_title = "Cleaners",
            note = "A plugin's name on the Plugins page: it finds duplicate files, empty folders and old downloads, and offers to put them in the trash."
        )
    }

    fn description(&self) -> Words {
        words!(
            cleaners_plugin_description = "Finds duplicate files, empty folders and old downloads, and offers to put them in the trash: you review what it found before anything moves",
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
        duplicates::register(app, &lifetime);
        empty_folders::register(app, &lifetime);
        stale_downloads::register(app, &lifetime);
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

/// What a command makes its plan with, below the folder found.
type Make = Box<dyn FnOnce(&Path, &CancelToken) -> anyhow::Result<Plan> + Send>;

/// The plan `make` makes below the folder `folder` finds. It stops when
/// the job asking it is let go of (`scheduler::job_token`: the window's
/// Cancel) or the plugin is turned off (`lifetime`). Never made on the
/// window's thread, where nothing may wait: asked there, it is made on a
/// worker and proposed for review, or what went wrong is said.
///
/// # Errors
/// What `make` answers, or that it was stopped.
fn planned(
    app: &App,
    lifetime: &CancelToken,
    folder: Folder,
    make: Make,
) -> anyhow::Result<Outcome> {
    if scheduler::on_window_thread() {
        let cancel = lifetime.child();
        let weak = app.weak();
        let job = cancel.clone();
        app.scheduler
            .spawn(Priority::Normal, "cleaners", cancel, move || {
                let Some(app) = weak.upgrade() else { return };
                let answer = made(&app, &job, folder, make);
                if job.is_cancelled() {
                    return;
                }
                match answer {
                    Ok(plan) => app.propose(plan),
                    Err(error) => app.notify(NotifyLevel::Error, Words::of_error(error)),
                }
            });
        return Ok(Outcome::Done);
    }
    let cancel =
        scheduler::job_token().map_or_else(|| lifetime.child(), |job| job.linked(lifetime));
    // What a cleaner found is the user's to look over before anything goes
    // to the trash, wherever it was asked from (ADR-095).
    made(app, &cancel, folder, make).map(|plan| Outcome::Plan(plan.asking_review()))
}

/// The plan `make` makes below the folder `folder` finds, in that
/// folder's lane (its remote's, ADR-077): on this thread where that is the
/// shared lane or the one it runs in already (a plan the window makes, on
/// a worker of its pane's lane), else on a worker of that lane, waited
/// for. A folder whose things cannot be put in the trash is refused before
/// anything below it is read.
///
/// # Errors
/// What `folder` and `make` answer, a folder that keeps no trash, or that
/// it was stopped.
fn made(app: &App, cancel: &CancelToken, folder: Folder, make: Make) -> anyhow::Result<Plan> {
    let folder = folder()?;
    // From the mount table in memory: nothing is read.
    anyhow::ensure!(
        !skwir_core::op::keeps_no_trash(&folder),
        words!(
            cleaners_no_trash_there = "{ $folder } is in a network folder a program mounts, which keeps no trash: what a cleaner finds goes to the trash",
            folder = folder.as_path(),
            note = "An error: a cleaner (duplicates, empty folders, old downloads) was asked of a server's folder mounted by a program (sshfs, rclone, GVfs), where nothing can be put in a trash. folder: its path."
        )
    );
    anyhow::ensure!(
        skwir_core::op::in_trash(&folder).is_none(),
        words!(
            cleaners_in_trash = "{ $folder } is in the trash",
            folder = folder.as_path(),
            note = "An error: a cleaner (duplicates, empty folders, old downloads) was asked of a folder inside a trash. folder: its path."
        )
    );
    let lane = reach::lane(&folder);
    if lane == Lane::SHARED || scheduler::running_lane() == Some(lane) {
        return make(&folder, cancel);
    }
    let (tx, rx) = mpsc::sync_channel(1);
    let job = cancel.clone();
    app.scheduler.spawn_in(
        lane,
        Priority::Normal,
        "cleaners",
        cancel.clone(),
        move || {
            let _ = tx.send(make(&folder, &job));
        },
    );
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(answer) => return answer,
            Err(mpsc::RecvTimeoutError::Timeout) if !cancel.is_cancelled() => {}
            // Cancelled, or skipped by the scheduler once cancelled.
            Err(_) => anyhow::bail!(walk::cancelled()),
        }
    }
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
