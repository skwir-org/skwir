//! `cleaners.duplicates {root?, pane?}`: files below a folder whose
//! contents are alike, each group's oldest copy kept and the others put
//! in the trash (ADR-095, 7).
//!
//! Files are grouped by size first; where a size holds two files or more,
//! each larger than both its ends is read there ([`GLANCE`] of each: a
//! folder of raw pictures of one size is told apart without reading them
//! whole), and only files alike in their size and both ends are asked
//! their contents: their hash (`keys::HASH`, BLAKE3), through the fields
//! (`App::fields`), which keep what was read on disk by the file's
//! identity, so a file read once (by the index, Properties, an earlier
//! run) is not read again; read in bulk (`Fields::answer_all_in_bulk`),
//! never held in the fields' memory. A file whose ends or hash could not be read is left out, and
//! the note says how many. How far the hashing went is Activity's.
//! Where nothing reads a file's hash (the Index plugin off), the command
//! says so before anything is walked.
//!
//! A file with several names (hard links) is one file (`FileId`): never a
//! duplicate of itself. Where it is a copy of another, every name of it
//! below the root is put in the trash, so what it holds goes; where it is
//! the copy kept, every name of it stays. Empty files are left out: every
//! empty file is alike, and none takes room.
//!
//! The copy kept is the one modified first; between copies modified at
//! the same moment, the one whose path is shortest, then the one whose
//! name comes first (by its bytes): what is chosen is the same at every
//! run.

use std::collections::HashMap;
use std::hash::Hasher as _;
use std::io::{Read as _, Seek as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::Topic;
use skwir_core::entry::{FileId, keys};
use skwir_core::fields::{self, Fields, Identity};
use skwir_core::op::{AsSeen, EntryRef, Look, Operation, Plan, Seen, StepMark, Trash};
use skwir_core::os_path::PathArg;
use skwir_core::task::Task;
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;

use crate::walk::{self, Met, Scope, Stats};

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Args {
    /// The folder looked through, with everything below it; the pane's
    /// folder when omitted.
    #[serde(default)]
    root: Option<PathArg>,
    /// The pane whose folder is looked through when `root` is omitted; the
    /// active pane when omitted.
    #[serde(default)]
    pane: Option<PaneId>,
}

/// The command's name.
const NAME: &str = "cleaners.duplicates";

pub(crate) fn register(app: &App, lifetime: &CancelToken, scans: &crate::Scans) {
    let (lifetime, scans) = (lifetime.clone(), scans.clone());
    app.commands
        .register::<Args, _>(
            crate::ID,
            Topic::Files,
            NAME,
            words!(
                cleaners_duplicates = "Find duplicates to trash",
                note = "A command's title (the palette, F1's list): look below a folder for files whose contents are alike, and offer to put all but one copy of each in the trash."
            ),
            words!(
                cleaners_duplicates_description = "Files below a folder whose contents are the same (by their hash): the oldest copy of each is kept, the others are put in the trash (plan, reviewed). Hard links are one file, never duplicates; empty files are left out",
                note = "What the command Find duplicates to trash does, read by agents and in F1's list of actions."
            ),
            move |args, app| {
                // Copies are told by their hashes, which another plugin
                // reads: none on, none is a copy, and nothing is walked.
                anyhow::ensure!(
                    app.fields.knows(keys::HASH),
                    words!(
                        cleaners_duplicates_no_hashes = "Duplicates are told by what files hold, which the Index plugin reads, and it is off: turn it on in Settings, Plugins",
                        note = "An error: duplicate files were asked for, and no plugin reads what files hold (their hashes): Index, a plugin's name, is off. Settings, Plugins is where it is turned on."
                    )
                );
                let root = crate::root_of(app, args.root, args.pane)?;
                let scope = Scope {
                    left_out: app.left_out(),
                    privacy: app.privacy(),
                    remote: false,
                };
                let fields = Arc::clone(&app.fields);
                crate::planned(
                    app,
                    &lifetime,
                    &scans,
                    crate::Cleaner {
                        command: NAME,
                        folder: Box::new(move || Ok(root)),
                        title: working,
                        make: Box::new(move |root, task, remote| {
                            plan(&fields, &scope.reached(remote), root, task)
                        }),
                    },
                )
            },
        )
        .plans();
}

/// A file the walk found: one of its names.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    pub path: PathBuf,
    /// Its file, size and modification time (`fields::Identity`).
    pub identity: Identity,
    /// Whether the file had no other name when it was stat-ed.
    pub only_name: bool,
    /// What its stat saw: what its plan's step is held to, and the steps
    /// that keep it (`op::seen`).
    pub look: Look,
}

impl Found {
    pub(crate) fn file(&self) -> FileId {
        self.identity.0
    }

    fn size(&self) -> u64 {
        self.identity.1
    }

    pub(crate) fn modified(&self) -> u64 {
        self.identity.2
    }

    /// How names are ordered to choose one: the shortest path first, then
    /// by its name, then by the whole path (all by their bytes).
    pub(crate) fn order(&self) -> (usize, &[u8], &[u8]) {
        (
            self.path.as_os_str().len(),
            self.path
                .file_name()
                .map_or(&[][..], std::ffi::OsStr::as_encoded_bytes),
            self.path.as_os_str().as_encoded_bytes(),
        )
    }
}

/// What is read at each end of a file before its whole is hashed: files
/// of one size alike in both ends are hashed, others never. A file no
/// larger than both its ends is hashed at once, which reads no more.
pub(crate) const GLANCE: u64 = 64 * 1024;

/// A file with all its names found below the root.
#[derive(Debug)]
struct File {
    names: Vec<usize>,
}

/// What the groups of copies came to.
#[derive(Debug, Default)]
pub(crate) struct Duplicates {
    /// Each group: the name its kept copy is chosen by, then the names
    /// put in the trash, in the order they are said.
    pub groups: Vec<(usize, Vec<usize>)>,
    /// Files of one size with others whose ends or hash were not read.
    pub unread: usize,
    /// Empty files found (their names).
    pub empty: usize,
}

/// The groups of copies among `found`, their ends told by `ends` (the
/// same for files alike at both ends, [`GLANCE`] of each; `None` where
/// they were not read) and their contents by `hash` (the file's hash,
/// `None` where it was not read), asked only of files whose size another
/// file below the root has, the hash only of those alike at both ends;
/// `went` told how far the hashing went. Linear in what was found, but
/// for the reads, each asked once a file.
///
/// # Errors
/// When `cancel` stops it.
pub(crate) fn group(
    found: &[Found],
    mut ends: impl FnMut(&Found) -> Option<u64>,
    mut hash: impl FnMut(&Found) -> Option<String>,
    cancel: &CancelToken,
    went: &dyn Fn(f64),
) -> anyhow::Result<Duplicates> {
    let mut out = Duplicates::default();
    // Names by size, then by file.
    let mut by_size: HashMap<u64, Vec<usize>> = HashMap::new();
    for (index, name) in found.iter().enumerate() {
        if name.size() == 0 {
            out.empty += 1;
        } else {
            by_size.entry(name.size()).or_default().push(index);
        }
    }
    let mut sizes: Vec<(u64, Vec<usize>)> = by_size.into_iter().collect();
    sizes.sort_unstable_by_key(|(size, _)| *size);
    // The files alike in their size and both ends, a group each.
    let mut alike: Vec<Vec<File>> = Vec::new();
    for (_, names) in sizes {
        let mut files: Vec<File> = Vec::new();
        let mut of_file: HashMap<FileId, usize> = HashMap::new();
        for index in names {
            let at = *of_file.entry(found[index].file()).or_insert_with(|| {
                files.push(File { names: Vec::new() });
                files.len() - 1
            });
            files[at].names.push(index);
        }
        if files.len() < 2 {
            continue;
        }
        let mut by_ends: HashMap<u64, Vec<File>> = HashMap::new();
        for mut file in files {
            anyhow::ensure!(!cancel.is_cancelled(), walk::cancelled());
            file.names
                .sort_unstable_by(|a, b| found[*a].order().cmp(&found[*b].order()));
            match ends(&found[file.names[0]]) {
                Some(key) => by_ends.entry(key).or_default().push(file),
                None => out.unread += 1,
            }
        }
        alike.extend(by_ends.into_values().filter(|files| files.len() > 1));
    }
    let asked = alike.iter().map(Vec::len).sum::<usize>();
    let mut hashed = 0_usize;
    for files in alike {
        let mut by_hash: HashMap<String, Vec<usize>> = HashMap::new();
        for (at, file) in files.iter().enumerate() {
            anyhow::ensure!(!cancel.is_cancelled(), walk::cancelled());
            match hash(&found[file.names[0]]) {
                Some(hash) => by_hash.entry(hash).or_default().push(at),
                None => out.unread += 1,
            }
            hashed += 1;
            #[allow(clippy::cast_precision_loss)] // A fraction shown.
            went(hashed as f64 / asked as f64);
        }
        for copies in by_hash.into_values().filter(|copies| copies.len() > 1) {
            let kept = copies
                .iter()
                .copied()
                .min_by(|a, b| {
                    let (a, b) = (&found[files[*a].names[0]], &found[files[*b].names[0]]);
                    (a.modified(), a.order()).cmp(&(b.modified(), b.order()))
                })
                .unwrap_or(copies[0]);
            let mut trashed: Vec<usize> = copies
                .iter()
                .filter(|&&at| at != kept)
                .flat_map(|&at| files[at].names.iter().copied())
                .collect();
            trashed.sort_unstable_by(|a, b| found[*a].path.cmp(&found[*b].path));
            out.groups.push((files[kept].names[0], trashed));
        }
    }
    out.groups
        .sort_unstable_by(|a, b| found[a.0].path.cmp(&found[b.0].path));
    Ok(out)
}

/// What tells apart the ends of the file `name`, [`GLANCE`] of each: the
/// same for files alike there, `0` for a file no larger than both, which
/// is not read here. Opened as the walk met it, never through a link.
/// `None` where it could not be read (gone, shorter than it was).
pub(crate) fn ends_of(name: &Found) -> Option<u64> {
    if name.size() <= 2 * GLANCE {
        return Some(0);
    }
    let read = || -> std::io::Result<u64> {
        let mut file = skwir_core::fs::file::open_regular_unfollowed(&name.path)?;
        let mut chunk = vec![0; usize::try_from(GLANCE).unwrap_or(usize::MAX)];
        // Within one run alone, where a key is compared: any hasher does,
        // two ends alike by chance being hashed whole.
        let mut hasher = std::hash::DefaultHasher::new();
        file.read_exact(&mut chunk)?;
        hasher.write(&chunk);
        file.seek(std::io::SeekFrom::Start(name.size() - GLANCE))?;
        file.read_exact(&mut chunk)?;
        hasher.write(&chunk);
        Ok(hasher.finish())
    };
    read()
        .inspect_err(|error| tracing::debug!(%error, "a file's ends not read"))
        .ok()
}

/// The plan of `root`'s duplicates, `task` saying how far the hashing
/// went. In `root`'s lane.
fn plan(fields: &Fields, scope: &Scope, root: &Path, task: &Task) -> anyhow::Result<Plan> {
    let cancel = task.cancel_token();
    let mut found: Vec<Found> = Vec::new();
    let stats = Stats {
        files: true,
        folders: false,
    };
    walk::walk(scope, root, stats, cancel, &mut |met| {
        if let Met::File { path, entry } = met
            && let Some(identity) = fields::identity_of_entry(&entry)
            && let Some(look) = Look::of(&entry)
        {
            found.push(Found {
                path,
                identity,
                only_name: entry.is_only_name(),
                look,
            });
        }
    })?;
    let duplicates = group(
        &found,
        |name| {
            let ends = ends_of(name);
            walk::read_on();
            ends
        },
        |name| {
            // Every file of a size shared below the root, once: kept on
            // disk, never in the fields' memory.
            let hash = fields
                .answer_all_in_bulk(&[keys::HASH], &name.path, Some(name.identity), cancel)
                .pop()
                .flatten()
                .flatten();
            walk::read_on();
            hash.and_then(|value| value.as_str().map(str::to_owned))
        },
        cancel,
        &|fraction| task.went(fraction),
    )?;
    plan_of(root, &found, &duplicates)
}

/// The plan of the groups found, or why there is none.
///
/// # Errors
/// When no group was found: what was left out said.
pub(crate) fn plan_of(
    root: &Path,
    found: &[Found],
    duplicates: &Duplicates,
) -> anyhow::Result<Plan> {
    // Each copy trashed as it was found, the copy kept too: one edited
    // since, or the one kept gone, and its step is left out (`op::seen`).
    // Each says which copy it is the same as: told by their bytes, it is
    // sure, and the review's box lets the user keep it all the same.
    let steps: Vec<Box<dyn Operation>> = duplicates
        .groups
        .iter()
        .flat_map(|(kept, trashed)| trashed.iter().map(move |trashed| (*kept, *trashed)))
        .map(|(kept, index)| {
            let (name, kept) = (&found[index], &found[kept]);
            let trash = Trash {
                entry: EntryRef::new(name.file(), name.path.clone()).with_only_name(name.only_name),
            };
            let seen = Seen::new()
                .with(name.path.clone(), name.look)
                .with(kept.path.clone(), kept.look);
            let mark = StepMark::new(
                1.0,
                words!(
                    cleaners_duplicate_mark = "The same as { $kept }, which is kept",
                    kept = kept.path.strip_prefix(root).unwrap_or(&kept.path),
                    note = "Said under a step of the review of a plan putting duplicate files in the trash: why this copy goes. kept: the copy kept, by its path below the folder looked through."
                ),
            );
            Box::new(AsSeen::new(trash, seen).marked(mark)) as Box<dyn Operation>
        })
        .collect();
    if steps.is_empty() {
        anyhow::bail!(match duplicates.unread {
            0 => words!(
                cleaners_duplicates_none = "no duplicates below { $root }",
                root = root,
                note = "An error: a search for duplicate files found none. root: the folder looked through."
            ),
            unread => words!(
                cleaners_duplicates_none_unread = "{ $count ->
                    [one] no duplicates below { $root }; { $count } file whose size another has could not be read
                   *[other] no duplicates below { $root }; { $count } files whose size others have could not be read
                }",
                root = root,
                count = unread,
                note = "An error: a search for duplicate files found none, but could not read some of the files it would have compared. root: the folder looked through; count: how many files."
            ),
        });
    }
    let kept: Vec<&Path> = duplicates
        .groups
        .iter()
        .map(|(kept, _)| found[*kept].path.as_path())
        .collect();
    let mut sentences = vec![words!(
        cleaners_duplicates_kept = "{ $groups ->
            [one] The copy modified first is kept: { $kept }.
           *[other] Of each group of copies, the one modified first is kept: { $kept }.
        }",
        groups = kept.len(),
        kept = crate::some_of(root, &kept),
        note = "Said in the review of a plan putting duplicate files in the trash: which copies stay. groups: how many groups of copies; kept: the copies kept, by their paths below the folder looked through."
    )];
    if duplicates.unread > 0 {
        sentences.push(words!(
            cleaners_duplicates_unread = "{ $count ->
                [one] { $count } file whose size another has could not be read, and is left out.
               *[other] { $count } files whose size others have could not be read, and are left out.
            }",
            count = duplicates.unread,
            note = "Said in the review of a plan putting duplicate files in the trash: files whose contents could not be compared (unreadable, or nothing reads their hash)."
        ));
    }
    if duplicates.empty > 0 {
        sentences.push(words!(
            cleaners_duplicates_empty = "{ $count ->
                [one] { $count } empty file is left out: every empty file is alike.
               *[other] { $count } empty files are left out: every empty file is alike.
            }",
            count = duplicates.empty,
            note = "Said in the review of a plan putting duplicate files in the trash: files of no size are never taken as copies of one another."
        ));
    }
    // Titled again for the steps left out: the History counts what applied.
    let plan = Plan::with_steps(title(steps.len()), steps).titled_by(title);
    Ok(match crate::note_of(sentences) {
        Some(note) => plan.with_note(note),
        None => plan,
    })
}

fn title(count: usize) -> Words {
    words!(
        cleaners_duplicates_title = "{ $count ->
            [one] move { $count } duplicate copy to the trash
           *[other] move { $count } duplicate copies to the trash
        }",
        count = count,
        note = "An action's title: putting copies of files found elsewhere in the trash. Begins in lower case: said inside other words too (undo move 3 duplicate copies to the trash)."
    )
}

/// What Activity says while duplicates are looked for below `root`.
fn working(root: &Path) -> Words {
    words!(
        cleaners_duplicates_working = "Find duplicates in { $folder }",
        folder = Name::of(root),
        note = "What the window's Activity panel says while duplicate files are looked for, below a folder: folder is its name."
    )
}
