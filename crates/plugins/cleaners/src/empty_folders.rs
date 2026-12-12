//! `cleaners.empty_folders {root?, pane?}`: folders below a folder that
//! hold nothing at all, or only folders that hold nothing themselves, put
//! in the trash (ADR-095, 7).
//!
//! A folder holding anything else is kept, and every folder above it: a
//! file, a link, a pipe, a hidden file or folder, a name the exclusions
//! or the privacy keep a walk from (what it holds is not known), a folder
//! that could not be listed. What is hidden below the folder looked
//! through is never taken, however empty (`walk`): an application's
//! folders, which it may expect there. What is taken is the outermost
//! empty folder of each branch (`a` for an empty `a/b/c`, one step whose
//! trash holds the rest), never the root itself, never a folder on another
//! volume than the root's (one mounted below it, whose mount point
//! `builtin::mounted_there` would refuse to trash, and what is on it),
//! never a folder that is a place: one of Skwir's (`App::places_offered`:
//! the sidebar's, whatever plugin gives it, a saved place's folder too),
//! the user's own (the desktop's Music, Templates…, which are empty often)
//! or a bookmark, read from the desktop where the plugin that shows them
//! is off.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::Topic;
use skwir_core::entry::FileId;
use skwir_core::op::{AsSeen, EntryRef, Look, Operation, Plan, Seen, StepMark, Trash};
use skwir_core::os_path::PathArg;
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;

use crate::walk::{self, Met, Scope, Stats};

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Args {
    /// The folder looked through, with everything below it (never put in
    /// the trash itself); the pane's folder when omitted.
    #[serde(default)]
    root: Option<PathArg>,
    /// The pane whose folder is looked through when `root` is omitted; the
    /// active pane when omitted.
    #[serde(default)]
    pane: Option<PaneId>,
}

/// The command's name.
const NAME: &str = "cleaners.empty_folders";

pub(crate) fn register(app: &App, lifetime: &CancelToken, scans: &crate::Scans) {
    let (lifetime, scans) = (lifetime.clone(), scans.clone());
    app.commands
        .register::<Args, _>(
            crate::ID,
            Topic::Files,
            NAME,
            words!(
                cleaners_empty_folders = "Find empty folders to trash",
                note = "A command's title (the palette, F1's list): look below a folder for folders that hold nothing, and offer to put them in the trash."
            ),
            words!(
                cleaners_empty_folders_description = "Folders below a folder that hold nothing at all, not even a hidden file, or only empty folders, put in the trash, the outermost of each (plan, reviewed). The folder itself, what is hidden in it and every folder that is a place (the sidebar's, the desktop's own, a bookmark) are kept",
                note = "What the command Find empty folders to trash does, read by agents and in F1's list of actions."
            ),
            move |args, app| {
                let root = crate::root_of(app, args.root, args.pane)?;
                let scope = Scope {
                    left_out: app.left_out(),
                    privacy: app.privacy(),
                    remote: false,
                };
                // Skwir's places as they are now, from memory.
                let shown: Vec<PathBuf> = app
                    .places_offered(false)
                    .into_iter()
                    .filter_map(|place| place.location.path())
                    .collect();
                crate::planned(
                    app,
                    &lifetime,
                    &scans,
                    crate::Cleaner {
                        command: NAME,
                        folder: Box::new(move || Ok(root)),
                        title: working,
                        make: Box::new(move |root, task, remote| {
                            let scope = scope.reached(remote);
                            plan(&scope, root, &places(shown), task.cancel_token())
                        }),
                    },
                )
            },
        )
        .plans();
}

/// The folders a person goes to by name, which stay however empty:
/// Skwir's places' (`shown`: every place's folder, a saved place's too),
/// and the desktop's own (`places::user_dirs`: Music, Templates, Public…)
/// and the bookmarks, read from their lists where the plugin that makes
/// them places is off. Reads those lists (on a worker).
fn places(shown: Vec<PathBuf>) -> HashSet<PathBuf> {
    shown
        .into_iter()
        .chain(
            skwir_platform::places::user_dirs()
                .into_iter()
                .map(|dir| dir.path),
        )
        .chain(
            skwir_platform::places::bookmarks()
                .into_iter()
                .map(|bookmark| bookmark.path),
        )
        .collect()
}

/// A folder the walk entered.
struct Folder {
    path: PathBuf,
    parent: Option<usize>,
    file: Option<FileId>,
    /// What a stat of it saw before it was listed (none for the root).
    look: Option<Look>,
    /// Whether it holds anything but empty folders, or must stay.
    holds: bool,
}

/// The plan of the empty folders below `root`, `kept` staying however
/// empty. In `root`'s lane.
///
/// # Errors
/// When the walk fails, or nothing is empty.
pub(crate) fn plan(
    scope: &Scope,
    root: &Path,
    kept: &HashSet<PathBuf>,
    cancel: &CancelToken,
) -> anyhow::Result<Plan> {
    let mut folders: Vec<Folder> = Vec::new();
    let mut device = None;
    let mut kept_places = 0;
    let stats = Stats {
        files: false,
        folders: true,
    };
    walk::walk(scope, root, stats, cancel, &mut |met| match met {
        Met::Folder {
            parent,
            path,
            dir,
            look,
        } => {
            let here = dir.device().ok();
            let root_device = *device.get_or_insert(here);
            // Another volume mounted here: never trashed whole.
            let mounted = here.is_none() || here != root_device;
            let place = parent.is_some() && kept.contains(path);
            kept_places += usize::from(place);
            folders.push(Folder {
                path: path.to_owned(),
                parent,
                file: dir.identity().ok(),
                look,
                holds: mounted || place,
            });
        }
        Met::Other { parent } => folders[parent].holds = true,
        Met::File { .. } => {}
    })?;
    // A folder is entered after the one holding it: from the last, each
    // folder that holds something says so to the one above it.
    for index in (0..folders.len()).rev() {
        if folders[index].holds
            && let Some(parent) = folders[index].parent
        {
            folders[parent].holds = true;
        }
    }
    // The outermost empty folders: each one the root holds, or one held
    // by a folder that holds something. The others empty go with them,
    // each seen as it was listed: the trash of the outermost relies on
    // them all staying empty (`op::seen`). A folder is entered after the
    // one holding it: what takes it is known when it is met.
    // Each with the empty folders inside it, which its trash takes too.
    let mut taken: Vec<(&Path, FileId, Seen, usize)> = Vec::new();
    let mut taken_by: Vec<Option<usize>> = vec![None; folders.len()];
    let mut within = 0;
    for (index, folder) in folders.iter().enumerate() {
        let Some(parent) = folder.parent else {
            continue;
        };
        if folder.holds {
            continue;
        }
        let seen = |seen: Seen| match folder.look {
            Some(look) => seen.with(folder.path.clone(), look),
            None => seen,
        };
        if let Some(outermost) = taken_by[parent] {
            within += 1;
            taken_by[index] = Some(outermost);
            let (_, _, kept, inside) = &mut taken[outermost];
            *kept = seen(std::mem::take(kept));
            *inside += 1;
        } else if let Some(file) = folder.file {
            taken_by[index] = Some(taken.len());
            taken.push((folder.path.as_path(), file, seen(Seen::new()), 0));
        }
    }
    taken.sort_unstable_by(|a, b| a.0.cmp(b.0));
    anyhow::ensure!(
        !taken.is_empty(),
        words!(
            cleaners_empty_none = "no empty folders below { $root }",
            root = root,
            note =
                "An error: a search for empty folders found none. root: the folder looked through."
        )
    );
    let mut sentences = Vec::new();
    if within > 0 {
        sentences.push(words!(
            cleaners_empty_within = "{ $count ->
                [one] { $count } empty folder within them goes with them.
               *[other] { $count } empty folders within them go with them.
            }",
            count = within,
            note = "Said in the review of a plan putting empty folders in the trash: folders holding only empty folders are taken whole, with those."
        ));
    }
    if kept_places > 0 {
        sentences.push(words!(
            cleaners_empty_places = "{ $count ->
                [one] { $count } folder that is a place (the sidebar's, your desktop's own, a bookmark) is kept, however empty.
               *[other] { $count } folders that are places (the sidebar's, your desktop's own, a bookmark) are kept, however empty.
            }",
            count = kept_places,
            note = "Said in the review of a plan putting empty folders in the trash: folders that are places are never taken: those of the sidebar's (a drive's, a server's, a saved place's), the desktop's own (Music, Templates, Public…) and bookmarked folders."
        ));
    }
    // Each sure (it holds nothing), its box in the review the user's to
    // keep one all the same.
    let steps: Vec<Box<dyn Operation>> = taken
        .into_iter()
        .map(|(path, file, seen, inside)| {
            let trash = Trash {
                entry: EntryRef::new(file, path.to_path_buf()).with_only_name(true),
            };
            let mark = StepMark::new(
                1.0,
                words!(
                    cleaners_empty_mark = "{ $inside ->
                        [0] It holds nothing
                        [one] It holds only { $inside } empty folder
                       *[other] It holds only { $inside } empty folders
                    }",
                    inside = inside,
                    note = "Said under a step of the review of a plan putting empty folders in the trash: why this folder goes. inside: how many empty folders it holds, which go with it."
                ),
            );
            Box::new(AsSeen::new(trash, seen).marked(mark)) as Box<dyn Operation>
        })
        .collect();
    // Titled again for the steps left out: the History counts what applied.
    let plan = Plan::with_steps(title(steps.len()), steps).titled_by(title);
    Ok(match crate::note_of(sentences) {
        Some(note) => plan.with_note(note),
        None => plan,
    })
}

fn title(count: usize) -> Words {
    words!(
        cleaners_empty_title = "{ $count ->
            [one] move { $count } empty folder to the trash
           *[other] move { $count } empty folders to the trash
        }",
        count = count,
        note = "An action's title: putting folders that hold nothing in the trash. Begins in lower case: said inside other words too (undo move 3 empty folders to the trash)."
    )
}

/// What Activity says while empty folders are looked for below `root`.
fn working(root: &Path) -> Words {
    words!(
        cleaners_empty_folders_working = "Find empty folders in { $folder }",
        folder = Name::of(root),
        note = "What the window's Activity panel says while folders that hold nothing are looked for, below a folder: folder is its name."
    )
}
