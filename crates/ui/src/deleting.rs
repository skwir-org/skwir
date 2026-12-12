//! What a permanent deletion takes, listed in the question asked before it
//! (`Shell::apply_user_plan`): each item by the name and in the folder the
//! user knows it by (an item of a trash as it was named, where it came
//! from), its picture as the views draw it, what it is, what it weighs or
//! holds, and the companion files that go with it; under them, where they
//! are and what they hold in all.
//!
//! The rows are the plan's, made from its paths when it asks; a worker
//! reads the rest (what each is and its picture, a trash's records, the
//! companions), then
//! counts what each holds (`fs::count::count_each`), handing over what it
//! has every `count::REPORT_EVERY`. Only the rows on screen are drawn: an
//! emptied trash lists thousands. Closing the question stops the worker.

use crate::sides::Sides;
use crate::sizes::TextSizes;
use crate::sizes::sized;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyElement, Context, SharedString, UniformListScrollHandle, Window, div, prelude::*, px,
};
use skwir_core::entry::keys;
use skwir_core::fs::count::{self, Count};
use skwir_core::op::{Change, PlanId};
use skwir_core::os_path::SaidPath;
use skwir_core::words;
use skwir_core::words::{List, Name, Size, Words};
use skwir_core::{CancelToken, EntryKind, Plan};
use skwir_platform::calendar::Calendar;

use crate::controls;
use crate::elements::adaptive::AdaptiveRow;
use crate::elements::clip::clipped;
use crate::icons::Pictured;
use crate::modal::{ListMove, Rows};
use crate::prompts::Confirmed;
use crate::shell::Shell;
use crate::theme::Theme;

/// A row's height, and the rows shown before the list scrolls.
const ROWS: Rows = Rows {
    height: 24.,
    shown: 8,
};

/// The width of the folder each row is in, where they are not all in one.
const FOLDER: f32 = 200.;

/// A row's picture, in pixels: a list's smallest icons.
const PICTURE: u16 = 16;

/// What a row is, once read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// What is not a folder or a link (a pipe too), and its size.
    File(u64),
    Folder,
    /// The link goes, never what it leads to.
    Link,
    /// Not there any more: there is nothing to delete.
    Gone,
}

/// What the worker reads of a row before it counts.
struct Facts {
    kind: Kind,
    /// Its picture, as the views draw it: none where it is not there.
    picture: Option<Pictured>,
    /// Where a trash says its item was put there from.
    from: Option<PathBuf>,
    /// The companion files deleted with it.
    companions: Vec<PathBuf>,
}

/// What the worker hands over.
enum Found {
    /// What rows are.
    Read(Vec<(usize, Facts)>),
    /// What the folders among the rows hold, counted so far, and what all
    /// of it holds; `done` once the count is over.
    Counted {
        folders: Vec<(usize, Count)>,
        total: Count,
        done: bool,
    },
}

struct Row {
    name: SharedString,
    /// The folder it is in, written as the address takes it (`~/…`); for
    /// an item of a trash, the one it came from once read.
    folder: Option<SaidPath>,
    /// In a trash: its name and folder are what its record says.
    trashed: bool,
    /// What a step that deletes nothing says it does: shown as it is.
    other: bool,
    kind: Option<Kind>,
    picture: Option<Pictured>,
    /// The companion files deleted with it.
    companions: Vec<PathBuf>,
    /// What a folder holds, its companions with it, counted so far.
    count: Option<Count>,
}

/// The rows of a question before a permanent deletion, and what is known
/// of them so far.
pub struct Deleting {
    plan: PlanId,
    rows: Vec<Row>,
    /// The folder every row is in, known when asked: said once, under the
    /// list, rather than on each row.
    one_folder: Option<SaidPath>,
    /// Each row says its folder: they are not all in one.
    folders: bool,
    /// The rows that are folders counted by themselves, once the count is
    /// over: a folder counts what it holds, not itself.
    root_folders: usize,
    total: Count,
    counted: bool,
    home: Option<PathBuf>,
    /// Each remote's mount and address: a folder there is said by its
    /// address, not the mount's path (ADR-077).
    remotes: Vec<(PathBuf, skwir_core::Location)>,
    /// Where the server keeps every row deleted, when one does and all are
    /// there (a cloud's own trash, ADR-086): what the question says
    /// rather than that they are gone for good.
    kept_in: Option<Words>,
    scroll: UniformListScrollHandle,
    cancel: CancelToken,
}

impl Drop for Deleting {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// `dir` written as the address takes it: the home folder as `~`, a
/// remote's folder as its address (`sftp://me@host/docs`); its controls
/// shown wherever it goes, never obeyed.
fn written(
    dir: &Path,
    home: Option<&Path>,
    remotes: &[(PathBuf, skwir_core::Location)],
) -> SaidPath {
    if let Some((point, address)) = remotes.iter().find(|(point, _)| dir.starts_with(point))
        && let Ok(below) = dir.strip_prefix(point)
    {
        return SaidPath::address(&skwir_core::remotes::address_below(address, below));
    }
    skwir_core::os_path::from_home_given(dir, home)
}

/// Its name as a row draws it alone, its controls shown (`DrawnName`).
fn name_of(path: &Path) -> SharedString {
    path.file_name()
        .map_or_else(
            || crate::views::entry::DrawnName::of_path(path),
            crate::views::entry::DrawnName::of,
        )
        .into()
}

impl Deleting {
    /// The rows of `plan`, from its paths alone, and the paths the worker
    /// reads, by row.
    fn of(
        plan: &Plan,
        remotes: Vec<(PathBuf, skwir_core::Location)>,
        kept_by: &[(PathBuf, Words)],
        cancel: CancelToken,
    ) -> (Self, Vec<(usize, PathBuf)>) {
        let home = skwir_core::os_path::home();
        let mut rows = Vec::with_capacity(plan.len());
        let mut paths = Vec::with_capacity(plan.len());
        // A folder is written once for the rows one after another in it.
        let mut last: Option<(PathBuf, SaidPath)> = None;
        for (at, step) in plan.steps.iter().enumerate() {
            let path = match step.describe() {
                Change::Delete { path } => path,
                other => {
                    rows.push(Row {
                        // In the reader's language, its paths as paths
                        // are said; its `Display` is a log's English.
                        name: other.words(None).say().into(),
                        folder: None,
                        trashed: false,
                        other: true,
                        kind: None,
                        picture: None,
                        companions: Vec::new(),
                        count: None,
                    });
                    continue;
                }
            };
            // Read from the path alone: what its record says comes later.
            let trashed = skwir_core::op::trash_info_of(&path).is_some();
            let folder = path.parent().filter(|_| !trashed).map(|dir| match &last {
                Some((was, said)) if was == dir => said.clone(),
                _ => {
                    let said = written(dir, home.as_deref(), &remotes);
                    last = Some((dir.to_path_buf(), said.clone()));
                    said
                }
            });
            rows.push(Row {
                name: name_of(&path),
                folder,
                trashed,
                other: false,
                kind: None,
                picture: None,
                companions: Vec::new(),
                count: None,
            });
            paths.push((at, path));
        }
        // One trash of a server keeps them all, or they are said gone: the
        // server's by where it is mounted.
        let kept: Vec<Option<usize>> = paths
            .iter()
            .map(|(_, path)| {
                kept_by
                    .iter()
                    .position(|(point, _)| path.starts_with(point))
            })
            .collect();
        let kept_in = match kept.first() {
            Some(Some(first)) if kept.iter().all(|k| *k == Some(*first)) => {
                Some(kept_by[*first].1.clone())
            }
            _ => None,
        };
        let mut known = rows.iter().filter(|r| !r.trashed && !r.other);
        let first = known.next().and_then(|r| r.folder.clone());
        let same = known.all(|r| r.folder == first);
        let trashed = rows.iter().filter(|r| r.trashed).count();
        let (one_folder, folders) = match (trashed, same) {
            (0, true) => (first, false),
            // Where an item of a trash came from is read later: several
            // say theirs, one says it under the list.
            (1, true) if rows.len() == 1 => (None, false),
            _ => (None, rows.len() > 1),
        };
        let deleting = Deleting {
            plan: plan.id,
            rows,
            one_folder,
            folders,
            root_folders: 0,
            total: Count::default(),
            counted: paths.is_empty(),
            home,
            remotes,
            kept_in,
            scroll: UniformListScrollHandle::new(),
            cancel,
        };
        (deleting, paths)
    }

    /// What is asked: the item deleted by its name when there is one (an
    /// item of a trash only once its record is read, so by a count), else
    /// how many, the plan's other steps left out (what a trash command
    /// moves to the trash beside what it deletes on a remote); then what
    /// the plan's maker could tell of what stays.
    fn question(&self, note: Option<&Words>) -> Words {
        let deleted: Vec<&Row> = self.rows.iter().filter(|r| !r.other).collect();
        let rows = if deleted.is_empty() {
            self.rows.iter().collect()
        } else {
            deleted
        };
        let trash = !rows.is_empty() && rows.iter().all(|r| r.trashed);
        let named = match rows.as_slice() {
            [one] if !one.trashed && !one.other => Some(Name(one.name.to_string())),
            _ => None,
        };
        let count = rows.len();
        let asked = match (&self.kept_in, named) {
            (Some(kept_in), Some(name)) => words!(
                deleting_kept_one = "Delete { $name }? It goes to { $trash }; Skwir cannot put \
                                     it back.",
                name = name,
                trash = kept_in.clone(),
                note = "Asked before deleting on a server that keeps what is deleted in a \
                        trash of its own; trash: that trash, as the server names it (Google \
                        Drive's trash), words said inside a sentence that carry their own \
                        determiner: add no article before it."
            ),
            (Some(kept_in), None) => words!(
                deleting_kept = "{ $count ->
                    [one] Delete { $count } item? It goes to { $trash }; Skwir cannot put it \
                        back.
                   *[other] Delete { $count } items? They go to { $trash }; Skwir cannot put \
                        them back.
                }",
                count = count,
                trash = kept_in.clone(),
                note = "Asked before deleting on a server that keeps what is deleted in a \
                        trash of its own; trash: that trash, as the server names it (Google \
                        Drive's trash), words said inside a sentence that carry their own \
                        determiner: add no article before it."
            ),
            (None, Some(name)) => words!(
                deleting_one = "Delete { $name } permanently? This cannot be undone.",
                name = name,
                note = "Asked before deleting a file or folder for good."
            ),
            (None, None) if trash => words!(
                deleting_from_trash = "{ $count ->
                    [one] Delete { $count } item from the trash permanently? This cannot be \
                        undone.
                   *[other] Delete { $count } items from the trash permanently? This cannot be \
                        undone.
                }",
                count = count,
                note = "Asked before deleting items of a trash for good."
            ),
            (None, None) => words!(
                deleting_items = "{ $count ->
                    [one] Delete { $count } item permanently? This cannot be undone.
                   *[other] Delete { $count } items permanently? This cannot be undone.
                }",
                count = count,
                note = "Asked before deleting items for good."
            ),
        };
        match note {
            Some(note) => words!(
                deleting_noted = "{ $asked } { $then }.",
                asked = asked,
                then = note.clone(),
                note = "The question asked before deleting, then what the action could tell of \
                        what stays (1 of these has other names: its file stays)."
            ),
            None => asked,
        }
    }

    fn take(&mut self, found: Found) {
        match found {
            Found::Read(facts) => {
                for (at, facts) in facts {
                    let row = &mut self.rows[at];
                    if let Some(from) = &facts.from {
                        row.name = name_of(from);
                        row.folder = from
                            .parent()
                            .map(|dir| written(dir, self.home.as_deref(), &self.remotes));
                    }
                    row.kind = Some(facts.kind);
                    row.picture = facts.picture;
                    row.companions = facts.companions;
                }
            }
            Found::Counted {
                folders,
                total,
                done,
            } => {
                for (at, count) in folders {
                    self.rows[at].count = Some(count);
                }
                self.total = total;
                if done {
                    // Those counted by themselves: one inside another is
                    // among what that one holds.
                    self.root_folders = self
                        .rows
                        .iter()
                        .filter(|r| r.kind == Some(Kind::Folder) && r.count.is_some())
                        .count();
                    self.counted = true;
                }
            }
        }
    }

    /// What a row weighs or holds, as it is known so far.
    fn weight(&self, row: &Row) -> Words {
        match row.kind {
            None => Words::default(),
            Some(Kind::Gone) => words!(
                deleting_not_there = "not there",
                note = "On a row of what a deletion takes: it is gone already."
            ),
            Some(Kind::Link) => words!(
                deleting_link = "link",
                note = "On a row of what a deletion takes: it is a link (the link goes, not \
                        what it leads to)."
            ),
            Some(Kind::File(bytes)) => words!(
                deleting_size = "{ $size }",
                size = Size(bytes),
                note = "On a row of what a deletion takes: the file's size, alone."
            ),
            Some(Kind::Folder) => match row.count {
                // Inside another folder listed: counted there.
                None if self.counted => words!(
                    deleting_folder = "folder",
                    note = "On a row of what a deletion takes: a folder counted with the \
                            folder above it, also deleted."
                ),
                None => Words::as_written("…"),
                Some(c) if !c.done => words!(
                    deleting_folder_counting = "{ $count ->
                        [one] { $count } file
                       *[other] { $count } files
                    }…",
                    count = c.files,
                    note = "On a folder's row of what a deletion takes, while what it holds is \
                            counted: how many files so far."
                ),
                Some(c) if c.files == 0 && c.folders == 0 => words!(
                    deleting_folder_empty = "empty",
                    note = "On a folder's row of what a deletion takes: it holds nothing."
                ),
                Some(c) if at_least(&c) => words!(
                    deleting_folder_at_least = "at least { $size } · { $count ->
                        [one] { $count } file
                       *[other] { $count } files
                    }",
                    size = Size(c.size),
                    count = c.files,
                    note = "On a folder's row of what a deletion takes: what it holds, of which \
                            some could not be read or is on another drive."
                ),
                Some(c) => words!(
                    deleting_folder_holds = "{ $size } · { $count ->
                        [one] { $count } file
                       *[other] { $count } files
                    }",
                    size = Size(c.size),
                    count = c.files,
                    note = "On a folder's row of what a deletion takes: what it holds."
                ),
            },
        }
    }

    /// What the mark after a row's name says when pointed at: the
    /// companion files that go with it, each where it is, as the address
    /// writes it. None when none goes.
    fn deleted_with(&self, row: &Row) -> Option<SharedString> {
        if row.companions.is_empty() {
            return None;
        }
        // One path a line, each as the address writes it, its controls
        // shown: a block of paths, as written, not a list said in words.
        let paths: Vec<String> = row
            .companions
            .iter()
            .map(|path| written(path, self.home.as_deref(), &self.remotes).controls_shown())
            .collect();
        let said = words!(
            deleting_deleted_with = "{ $count ->
                [one] Deleted with it:
               *[other] Deleted with it:
            }
                { $paths }",
            count = paths.len(),
            paths = paths.join("\n"),
            note = "When pointed at the mark after a name in what a deletion takes: the \
                    companion files deleted with it (its notes, its sidecars), how many, then \
                    one path a line, as written."
        );
        Some(said.say().into())
    }

    /// Under the list: where the rows are, when one folder holds them all,
    /// and what they hold in all, or how far the count is.
    fn summary(&self) -> Words {
        let all_trashed = self.rows.iter().all(|r| r.trashed);
        let in_trash = || {
            words!(
                deleting_in_trash = "In the trash",
                note = "Under what a deletion takes: where its items are."
            )
        };
        let place = match self.rows.as_slice() {
            [one] if one.trashed => Some(match &one.folder {
                Some(from) => words!(
                    deleting_in_trash_from = "In the trash, from { $folder }",
                    folder = from,
                    note = "Under what a deletion takes: an item of the trash, and the folder \
                            it was put there from, as the address writes it (~/Documents)."
                ),
                None => in_trash(),
            }),
            _ if all_trashed => Some(in_trash()),
            _ => self.one_folder.as_ref().map(|dir| {
                words!(
                    deleting_in_folder = "In { $folder }",
                    folder = dir,
                    note = "Under what a deletion takes: the folder all its items are in, as \
                            the address writes it (~/Documents)."
                )
            }),
        };
        match (place, self.held()) {
            (Some(place), None) => place,
            (Some(place), Some(held)) => words!(
                deleting_summary = "{ $place } · { $held }",
                place = place,
                held = held,
                note = "Under what a deletion takes: where its items are (In ~/Documents), then \
                        what they hold in all (2.6 kB in 4 files)."
            ),
            (None, held) => held.unwrap_or_default(),
        }
    }

    /// What the rows hold in all, once counted; how far the count is
    /// until then. None where it holds nothing to say.
    fn held(&self) -> Option<Words> {
        let total = &self.total;
        if !self.counted {
            return Some(if total.size > 0 {
                words!(
                    deleting_counting_so_far = "Counting… { $size } so far",
                    size = Size(total.size),
                    note = "Under what a deletion takes, while what it holds is counted: how \
                            much so far."
                )
            } else {
                words!(
                    deleting_counting = "Counting…",
                    note = "Under what a deletion takes, while what it holds is counted."
                )
            });
        }
        let folders = total.folders as usize + self.root_folders;
        let at_least = at_least(total);
        Some(match (total.files as usize, folders) {
            (0, 0) if self.rows.iter().all(|r| r.kind == Some(Kind::Gone)) => words!(
                deleting_already_gone = "Already gone",
                note = "Under what a deletion takes: none of it is there any more."
            ),
            (0, 0) => return None,
            (0, folders) if at_least => words!(
                deleting_at_least_empty_folders = "At least { $folders ->
                    [one] { $folders } empty folder
                   *[other] { $folders } empty folders
                }",
                folders = folders,
                note = "Under what a deletion takes: what it holds in all, of which some could \
                        not be read or is on another drive."
            ),
            (0, folders) => words!(
                deleting_empty_folders = "{ $folders ->
                    [one] { $folders } empty folder
                   *[other] { $folders } empty folders
                }",
                folders = folders,
                note = "Under what a deletion takes: what it holds in all."
            ),
            (files, 0) if at_least => words!(
                deleting_at_least_files = "At least { $size } in { $files ->
                    [one] { $files } file
                   *[other] { $files } files
                }",
                size = Size(total.size),
                files = files,
                note = "Under what a deletion takes: what it holds in all, of which some could \
                        not be read or is on another drive."
            ),
            (files, 0) => words!(
                deleting_files = "{ $size } in { $files ->
                    [one] { $files } file
                   *[other] { $files } files
                }",
                size = Size(total.size),
                files = files,
                note = "Under what a deletion takes: what it holds in all."
            ),
            (files, folders) if at_least => words!(
                deleting_at_least_files_folders = "At least { $size } in { $files ->
                    [one] { $files } file
                   *[other] { $files } files
                } and { $folders ->
                    [one] { $folders } folder
                   *[other] { $folders } folders
                }",
                size = Size(total.size),
                files = files,
                folders = folders,
                note = "Under what a deletion takes: what it holds in all, of which some could \
                        not be read or is on another drive."
            ),
            (files, folders) => words!(
                deleting_files_folders = "{ $size } in { $files ->
                    [one] { $files } file
                   *[other] { $files } files
                } and { $folders ->
                    [one] { $folders } folder
                   *[other] { $folders } folders
                }",
                size = Size(total.size),
                files = files,
                folders = folders,
                note = "Under what a deletion takes: what it holds in all."
            ),
        })
    }
}

/// What a count says less than there is of: not over, something it could
/// not read, or a drive mounted inside, which the walk leaves out.
fn at_least(count: &Count) -> bool {
    count.lower_bound() || count.other_drives > 0
}

/// Read what each of `paths` is, then count what they hold, telling
/// `send` as it goes, until `cancel` stops it. Each is pictured by
/// `pictured`, from its stat (`Pictured::listed`).
fn read(
    paths: &[(usize, PathBuf)],
    companions: &skwir_core::companions::Companions,
    cancel: &CancelToken,
    pictured: impl Fn(&skwir_core::Entry, &Path) -> Pictured,
    send: impl Fn(Found),
) {
    let calendar = Calendar::system();
    // An emptied trash's items are all in one folder, opened once, and
    // its records (a Mac's, Finder's one file for all) read once.
    let mut statter = skwir_core::fs::Statter::default();
    let mut reading = skwir_platform::trash::Reading::default();
    let mut facts = Vec::new();
    let mut last = Instant::now();
    // What is counted: each path, then its companions; for each root the
    // path whose deletion takes it, and for each path its roots and, for a
    // folder, its row, whose count is shown.
    let mut roots: Vec<PathBuf> = Vec::with_capacity(paths.len());
    let mut owner: Vec<usize> = Vec::with_capacity(paths.len());
    let mut taken: Vec<(Option<usize>, Range<usize>)> = Vec::with_capacity(paths.len());
    for (row, path) in paths {
        if cancel.is_cancelled() {
            return;
        }
        // What it is and its picture, from one stat; where its folder
        // cannot be opened, what it is as a stat of the path says.
        let entry = statter.stat(path);
        let kind = match &entry {
            Some(e) => match e.kind {
                EntryKind::Symlink => Kind::Link,
                EntryKind::Directory => Kind::Folder,
                _ => Kind::File(
                    e.metadata
                        .value(keys::SIZE)
                        .and_then(skwir_core::Value::as_u64)
                        .unwrap_or(0),
                ),
            },
            None => match std::fs::symlink_metadata(path) {
                Ok(meta) if meta.file_type().is_symlink() => Kind::Link,
                Ok(meta) if meta.is_dir() => Kind::Folder,
                Ok(meta) => Kind::File(meta.len()),
                Err(_) => Kind::Gone,
            },
        };
        let picture = entry.as_ref().map(|e| pictured(e, path));
        let found = if kind == Kind::Gone {
            Vec::new()
        } else {
            companions
                .existing(path)
                .into_iter()
                .map(|c| c.path)
                .collect()
        };
        let start = roots.len();
        if kind != Kind::Gone {
            roots.push(path.clone());
        }
        roots.extend(found.iter().cloned());
        owner.resize(roots.len(), taken.len());
        taken.push(((kind == Kind::Folder).then_some(*row), start..roots.len()));
        facts.push((
            *row,
            Facts {
                kind,
                picture,
                from: reading.item(path, &calendar).and_then(|t| t.original),
                companions: found,
            },
        ));
        if last.elapsed() >= count::REPORT_EVERY {
            send(Found::Read(std::mem::take(&mut facts)));
            last = Instant::now();
        }
    }
    send(Found::Read(facts));

    // What each root holds so far, and the folders among the rows whose
    // count changed since it was last said. A folder none of whose roots
    // has a count is not said: not reached yet, or (once the count is
    // over) counted with a folder holding it.
    let mut each: Vec<Option<Count>> = vec![None; roots.len()];
    let mut changed: Vec<usize> = Vec::new();
    let said = |each: &[Option<Count>], changed: &mut Vec<usize>, done: bool| {
        let folders = changed
            .drain(..)
            .filter_map(|at| {
                let (row, range) = &taken[at];
                let (row, roots) = ((*row)?, &each[range.clone()]);
                roots
                    .iter()
                    .any(Option::is_some)
                    .then(|| (row, held(roots)))
            })
            .collect();
        Found::Counted {
            folders,
            total: held(each),
            done,
        }
    };
    let mut last = Instant::now();
    let counted = count::count_each(&roots, cancel, count::REPORT_EVERY, |at, now| {
        each[at] = Some(*now);
        let row = owner[at];
        if changed.last() != Some(&row) {
            changed.push(row);
        }
        if last.elapsed() >= count::REPORT_EVERY {
            send(said(&each, &mut changed, false));
            last = Instant::now();
        }
    });
    if cancel.is_cancelled() {
        return;
    }
    // Every folder once more: one counted with another says so now.
    changed = (0..taken.len())
        .filter(|&at| taken[at].0.is_some())
        .collect();
    send(said(&counted, &mut changed, true));
}

/// What `roots` hold together: done once each counted by itself is.
fn held(roots: &[Option<Count>]) -> Count {
    let mut all = Count {
        done: true,
        ..Count::default()
    };
    for count in roots.iter().flatten() {
        all.add(count);
        all.done &= count.done;
    }
    all
}

impl Shell {
    /// Ask before applying `plan`, which Undo cannot take back, listing
    /// what it deletes.
    pub fn confirm_deleting(&mut self, plan: Plan, window: &mut Window, cx: &mut Context<Self>) {
        let cancel = self.app.lifetime().child();
        let known = self.app.registry.remotes.all();
        let trashes: Vec<(PathBuf, Words)> = known
            .iter()
            .filter_map(|known| Some((known.point.clone(), known.trash.clone()?)))
            .collect();
        let remotes = known
            .into_iter()
            .filter_map(|known| Some((known.point, known.address?)))
            .collect();
        let (listed, paths) = Deleting::of(&plan, remotes, &trashes, cancel.clone());
        let question = listed.question(plan.note.as_ref());
        let id = plan.id;
        self.open_confirm(question, Confirmed::Apply(plan), window, cx);
        if let Some(confirm) = self.confirm.as_mut() {
            confirm.listed = Some(listed);
        }
        if paths.is_empty() {
            return;
        }
        let companions = Arc::clone(&self.app.companions);
        let (tx, rx) = flume::unbounded();
        let token = cancel.clone();
        // In the lane of what it deletes, which lies together (a
        // selection's): a server that stopped answering holds its own alone
        // (ADR-077).
        let reads = skwir_core::fs::reach::Reads::first(paths.iter().map(|(_, path)| path));
        let app = self.app.weak();
        self.app.scheduler.spawn_reading(
            reads,
            skwir_core::scheduler::Priority::Visible,
            "deleting",
            cancel,
            move || {
                let Some(app) = app.upgrade() else { return };
                // A folder's own icon, as the pane listing it has it.
                let pictured = |e: &skwir_core::Entry, path: &Path| Pictured::listed(&app, e, path);
                read(&paths, &companions, &token, pictured, |found| {
                    let _ = tx.send(found);
                });
            },
        );
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(found) = rx.recv_async().await {
                let asking = this.update_in(cx, |shell, _, cx| {
                    let Some(listed) = shell.deleting_mut().filter(|l| l.plan == id) else {
                        return false;
                    };
                    listed.take(found);
                    cx.notify();
                    true
                });
                if !matches!(asking, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn deleting_mut(&mut self) -> Option<&mut Deleting> {
        self.confirm.as_mut()?.listed.as_mut()
    }

    /// Up, Down and the page keys while a question has the keyboard
    /// (`ui.list_move`): they scroll what it lists, and reach nothing
    /// behind it. False when none has it (a palette opened over it).
    pub(crate) fn confirm_move(
        &mut self,
        mv: ListMove,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(confirm) = self
            .confirm
            .as_ref()
            .filter(|c| c.focus.contains_focused(window, cx))
        else {
            return false;
        };
        if let Some(listed) = &confirm.listed {
            ROWS.scroll(&listed.scroll, mv, crate::sizes::Scale::of(window));
            cx.notify();
        }
        true
    }
}

/// The list of what is deleted, and the line under it.
pub fn render(
    listed: &Deleting,
    shell: &Shell,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let count = listed.rows.len();
    let list = ROWS.list(
        "deleting",
        count,
        &listed.scroll,
        theme,
        |shell, range, _, cx| rows(shell, range, cx),
        cx,
    );
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(list.role(gpui::Role::List).when(shell.a11y, |d| {
            d.aria_label(
                words!(
                    deleting_list = "What is deleted",
                    note = "What a screen reader calls the list of what a deletion takes."
                )
                .say(),
            )
            .aria_size_of_set(count)
        }))
        .child(
            div()
                .min_h(sized(16.))
                .text_body()
                .text_color(theme.text_muted)
                .truncate()
                .child(listed.summary().say()),
        )
        .into_any_element()
}

/// The rows in `range`, the only ones drawn, each with its picture (its
/// icon asked for once they are built).
fn rows(shell: &mut Shell, range: Range<usize>, cx: &mut Context<Shell>) -> Vec<AnyElement> {
    let Some(listed) = shell.confirm.as_ref().and_then(|c| c.listed.as_ref()) else {
        return Vec::new();
    };
    let icons = &mut shell.icons;
    let theme = cx.global::<Theme>();
    let built = range
        .filter_map(|at| {
            let row = listed.rows.get(at)?;
            let weight = listed.weight(row);
            let picture = row
                .picture
                .as_ref()
                .map(|picture| picture.picture(icons, PICTURE, theme));
            let folder = row.folder.clone().filter(|_| listed.folders);
            let said = shell.a11y.then(|| {
                let with = (!row.companions.is_empty()).then(|| {
                    let names = row.companions.iter().map(|c| Name(name_of(c).to_string()));
                    words!(
                        deleting_said_with = "{ $count ->
                            [one] deleted with it: { $names }
                           *[other] deleted with it: { $names }
                        }",
                        count = row.companions.len(),
                        names = List::and(names),
                        note = "What a screen reader hears of a row of what a deletion takes, \
                                after its name: how many companion files are deleted with it, \
                                and their names, a list. Begins in lower case."
                    )
                });
                let mut said = Words::as_written(row.name.to_string());
                let facts = [
                    folder.clone().map(SaidPath::alone),
                    with,
                    Some(weight.clone()),
                ];
                for fact in facts.into_iter().flatten().filter(|w| !w.is_empty()) {
                    said = words!(
                        deleting_said_and = "{ $said }, { $fact }",
                        said = said,
                        fact = fact,
                        note = "What a screen reader hears of a row of what a deletion takes, \
                                fact after fact: what it said so far (notes.txt), then the next \
                                (500 B)."
                    );
                }
                said.say()
            });
            let weight = weight.say();
            Some(
                div()
                    .id(("deleting-row", at))
                    .role(gpui::Role::ListItem)
                    .when_some(said, |d, said| d.aria_label(said).aria_position_in_set(at))
                    .w_full()
                    .h(sized(ROWS.height))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_body()
                    .text_color(if row.kind == Some(Kind::Gone) || row.other {
                        theme.text_muted
                    } else {
                        theme.text
                    })
                    .child(
                        div()
                            .size(px(f32::from(PICTURE)))
                            .flex_none()
                            .children(picture),
                    )
                    .child(name(at, &row.name, listed.deleted_with(row), theme))
                    .children(folder.map(|folder| {
                        clipped(
                            div()
                                .id(("deleting-folder", at))
                                .w(sized(FOLDER))
                                .flex_none()
                                .text_small()
                                .text_color(theme.text_muted)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis_middle(),
                            folder.controls_shown(),
                        )
                    }))
                    .child(
                        div()
                            .w(sized(120.))
                            .flex_none()
                            .text_small()
                            .text_color(theme.text_muted)
                            .text_end()
                            .truncate()
                            .child(weight),
                    )
                    .into_any_element(),
            )
        })
        .collect();
    let app = Arc::clone(&shell.app);
    shell.icons.request(&app);
    built
}

/// A row's name and, when companion files go with it, a mark after it
/// that says where they are when pointed at (`with`): "+ metadata" while
/// the whole name fits beside it, else "+", the name taking the room and
/// cut only once the mark is that small, in its middle as the views cut
/// names (the extension tells files apart).
fn name(at: usize, name: &SharedString, with: Option<SharedString>, theme: &Theme) -> AnyElement {
    let named = || {
        clipped(
            div()
                .id(("deleting-name", at))
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle(),
            name.clone(),
        )
    };
    let Some(with) = with else {
        return div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .child(named())
            .into_any_element();
    };
    let marked = |mark: SharedString| {
        let with = with.clone();
        div()
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .gap_1()
            .child(named())
            .child(
                controls::badge(mark, theme.text_muted, theme)
                    .id(("deleting-with", at))
                    .tooltip(move |_, cx| crate::toolbar::tooltip(with.clone(), cx)),
            )
            .into_any_element()
    };
    div()
        .flex_1()
        .min_w_0()
        .child(AdaptiveRow {
            variants: vec![
                marked(
                    words!(
                        deleting_with_metadata = "+ metadata",
                        note = "A mark after a name in what a deletion takes: companion files \
                                (its notes, its sidecars) are deleted with it. Where room is \
                                short, a bare + stands for it."
                    )
                    .say()
                    .into(),
                ),
                marked("+".into()),
            ],
            height: ROWS.height,
            chosen: None,
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};
    use std::path::{Path, PathBuf};

    use skwir_core::companions::{Companion, Companions};
    use skwir_core::op::{Delete, EntryRef, Operation, Trash};
    use skwir_core::words::Words;
    use skwir_core::{CancelToken, FileId, Plan};

    /// A remote's folder is said by its address, not its mount's path
    /// (ADR-077).
    #[test]
    fn a_remote_folder_is_said_by_its_address() {
        let point = PathBuf::from("/run/user/1000/skwir/remote/sshfs x");
        let remotes = [(
            point.clone(),
            skwir_core::Location::new("sftp", "//me@example.com/"),
        )];
        assert_eq!(
            written(&point.join("home/Two Words"), None, &remotes).controls_shown(),
            "sftp://me@example.com/home/Two Words"
        );
        assert_eq!(
            written(std::path::Path::new("/data"), None, &remotes).controls_shown(),
            "/data"
        );
        // Its controls shown there too, never obeyed.
        assert_eq!(
            written(&point.join("a\u{202e}gpj.exe"), None, &remotes).controls_shown(),
            "sftp://me@example.com/a⟨RLO⟩gpj.exe"
        );
    }

    /// Where the items asked about are is said with its controls shown,
    /// never obeyed: a folder `a` + U+202E + `gpj.exe` never reads
    /// `aexe.jpg`, under the list, on a row, or in what goes with an item.
    #[test]
    fn where_they_are_shows_its_controls() {
        let dir = PathBuf::from("/data/a\u{202e}gpj.exe");
        let shown = "/data/a⟨RLO⟩gpj.exe";
        let two = plan(vec![dir.join("x"), dir.join("y")]);
        let (listed, _) = Deleting::of(&two, Vec::new(), &[], CancelToken::new());
        let summary = listed.summary();
        assert_eq!(summary.english(), format!("In {shown} · Counting…"));
        assert!(!summary.say().contains('\u{202e}'), "{summary:?}");
        let apart = plan(vec![dir.join("x"), PathBuf::from("/elsewhere/y")]);
        let (mut listed, _) = Deleting::of(&apart, Vec::new(), &[], CancelToken::new());
        assert!(listed.folders);
        let folder = listed.rows[0].folder.as_ref().unwrap();
        assert_eq!(folder.controls_shown(), shown);
        assert_eq!(folder.clone().alone().say_plain(), shown);
        listed.rows[0].companions = vec![dir.join("x.xmp")];
        let with = listed.deleted_with(&listed.rows[0]).unwrap();
        assert!(with.contains("a⟨RLO⟩gpj.exe"), "{with}");
        assert!(!with.contains('\u{202e}'), "{with}");
    }

    use super::{Deleting, Kind, read, written};
    use crate::icons::Pictured;

    /// `x.xmp` beside `x`.
    struct Sidecar;

    impl Companion for Sidecar {
        fn id(&self) -> &'static str {
            "test"
        }
        fn of(&self, name: &OsStr) -> Vec<PathBuf> {
            let mut xmp = name.to_os_string();
            xmp.push(".xmp");
            vec![xmp.into()]
        }
        fn owner(&self, name: &OsStr) -> Option<OsString> {
            name.to_str()?.strip_suffix(".xmp").map(Into::into)
        }
    }

    fn delete(path: PathBuf) -> Box<dyn Operation> {
        Box::new(Delete {
            entry: EntryRef::new(FileId::new(1, 1), path),
        })
    }

    fn plan(paths: Vec<PathBuf>) -> Plan {
        Plan::with_steps(
            Words::as_written("delete permanently"),
            paths.into_iter().map(delete).collect(),
        )
    }

    /// The question names one item, counts several, and says which come
    /// from the trash; the folder they share is said once.
    #[test]
    fn the_question_names_what_it_deletes() {
        let dir = PathBuf::from("/data/it's a café");
        let one = plan(vec![dir.join("notes  draft.txt")]);
        let (listed, paths) = Deleting::of(&one, Vec::new(), &[], CancelToken::new());
        assert_eq!(
            listed.question(None).english(),
            "Delete “notes  draft.txt” permanently? This cannot be undone."
        );
        assert_eq!(paths.len(), 1);
        assert_eq!(
            listed.summary().english(),
            "In /data/it's a café · Counting…"
        );
        assert!(!listed.folders);

        let several = plan(vec![dir.join("a"), dir.join("b")]);
        let (listed, _) = Deleting::of(&several, Vec::new(), &[], CancelToken::new());
        assert_eq!(
            listed
                .question(Some(&Words::as_written(
                    "1 of these has other names: its file stays"
                )))
                .english(),
            "Delete 2 items permanently? This cannot be undone. \
             1 of these has other names: its file stays."
        );
        assert!(!listed.folders, "one folder holds them");

        let apart = plan(vec![dir.join("a"), PathBuf::from("/elsewhere/b")]);
        let (listed, _) = Deleting::of(&apart, Vec::new(), &[], CancelToken::new());
        assert!(listed.folders && listed.one_folder.is_none());

        // Items of a trash: by count, their folders read from their records.
        let trash = PathBuf::from("/data/.Trash-1000/files");
        let trashed = plan(vec![trash.join("a.txt"), trash.join("b.txt")]);
        let (listed, _) = Deleting::of(&trashed, Vec::new(), &[], CancelToken::new());
        assert_eq!(
            listed.question(None).english(),
            "Delete 2 items from the trash permanently? This cannot be undone."
        );
        assert!(listed.folders && listed.rows.iter().all(|r| r.folder.is_none()));

        // A trash command whose selection is partly on a remote, which
        // keeps no trash: what it deletes is asked about, the rest said.
        let mut mixed = plan(vec![dir.join("on the server.txt")]);
        mixed.steps.push(Box::new(Trash {
            entry: EntryRef::new(FileId::new(1, 2), dir.join("here.txt")),
        }));
        let (listed, _) = Deleting::of(&mixed, Vec::new(), &[], CancelToken::new());
        assert_eq!(
            listed
                .question(Some(&Words::as_written(
                    "It is in a network folder, which keeps no trash; the other item goes to the \
                     trash"
                )))
                .english(),
            "Delete “on the server.txt” permanently? This cannot be undone. \
             It is in a network folder, which keeps no trash; the other item goes to the trash."
        );
    }

    /// Deleted on a server that keeps a trash of its own (a cloud's), the
    /// question says where it goes, never that it is gone for good; one of
    /// them on a server that keeps none, it says so as ever.
    #[test]
    fn a_deletion_kept_in_a_servers_trash_says_where_it_goes() {
        let dir = PathBuf::from("/run/user/1/skwir/remote/rclone rclone:%2F%2Fphotos%2F");
        let trashes = vec![(dir.clone(), Words::as_written("Google Drive's trash"))];
        let one = plan(vec![dir.join("it's here.jpg")]);
        let (listed, _) = Deleting::of(&one, Vec::new(), &trashes, CancelToken::new());
        assert_eq!(
            listed.question(None).english(),
            "Delete “it's here.jpg”? It goes to Google Drive's trash; Skwir cannot put it back."
        );
        let two = plan(vec![dir.join("a"), dir.join("b")]);
        let (listed, _) = Deleting::of(&two, Vec::new(), &trashes, CancelToken::new());
        assert_eq!(
            listed.question(None).english(),
            "Delete 2 items? They go to Google Drive's trash; Skwir cannot put them back."
        );
        let mixed = plan(vec![dir.join("a"), PathBuf::from("/run/user/1/other/b")]);
        let (listed, _) = Deleting::of(&mixed, Vec::new(), &trashes, CancelToken::new());
        assert!(listed.question(None).english().contains("permanently"));
    }

    /// What the worker reads: what each is, its companions, what the
    /// folders hold; the line under the list adds it up.
    #[test]
    fn the_rows_say_what_each_is_and_holds() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("old  project");
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("src/main.rs"), vec![b'x'; 2000]).unwrap();
        std::fs::write(folder.join("README"), vec![b'x'; 48]).unwrap();
        let photo = tmp.path().join("it's a photo.jpg");
        std::fs::write(&photo, vec![b'p'; 500]).unwrap();
        std::fs::write(tmp.path().join("it's a photo.jpg.xmp"), vec![b'm'; 20]).unwrap();
        let empty = tmp.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        let gone = tmp.path().join("gone");
        // Inside the folder listed first: counted there.
        let inner = tmp.path().join("old  project/src");
        let all = plan(vec![folder.clone(), photo.clone(), empty, gone, inner]);
        let (mut listed, paths) = Deleting::of(&all, Vec::new(), &[], CancelToken::new());
        // Not all in one folder: each row says its own.
        assert!(listed.folders);
        assert_eq!(listed.summary().english(), "Counting…");
        let companions = Companions::default();
        companions.register("test", std::sync::Arc::new(Sidecar));
        let found = std::sync::Mutex::new(Vec::new());
        // The first folder as a pane lists it, with an icon its user gave it.
        let icon =
            |path: &Path| (path == folder.as_path()).then(|| std::sync::Arc::from("folder-music"));
        read(
            &paths,
            &companions,
            &CancelToken::new(),
            |e: &skwir_core::Entry, path: &Path| Pictured::given(e, path, icon(path)),
            |f| {
                found.lock().unwrap().push(f);
            },
        );
        for f in found.into_inner().unwrap() {
            listed.take(f);
        }
        assert!(listed.counted);
        let kinds: Vec<_> = listed.rows.iter().map(|r| r.kind).collect();
        assert_eq!(
            kinds,
            [
                Some(Kind::Folder),
                Some(Kind::File(500)),
                Some(Kind::Folder),
                Some(Kind::Gone),
                Some(Kind::Folder),
            ]
        );
        // Each pictured as the views picture it; what is not there, not.
        let pictured: Vec<_> = listed.rows.iter().map(|r| r.picture.is_some()).collect();
        assert_eq!(pictured, [true, true, true, false, true]);
        let entry = skwir_core::fs::stat_path(&photo).unwrap();
        assert_eq!(listed.rows[1].picture, Some(Pictured::of(&entry, &photo)));
        // A folder with its own icon as the pane has it, not its stat's.
        let stat = skwir_core::fs::stat_path(&folder).unwrap();
        assert_eq!(
            listed.rows[0].picture,
            Some(Pictured::given(&stat, &folder, icon(&folder)))
        );
        assert_ne!(listed.rows[0].picture, Some(Pictured::of(&stat, &folder)));
        let weights: Vec<_> = listed
            .rows
            .iter()
            .map(|r| listed.weight(r).english())
            .collect();
        assert_eq!(
            weights,
            [
                "2.0\u{a0}kB · 2 files",
                "500\u{a0}B",
                "empty",
                "not there",
                "folder"
            ]
        );
        let home = skwir_core::os_path::home();
        let xmp = tmp.path().join("it's a photo.jpg.xmp");
        assert_eq!(listed.rows[1].companions, std::slice::from_ref(&xmp));
        assert_eq!(
            listed.deleted_with(&listed.rows[1]).as_deref(),
            Some(
                format!(
                    "Deleted with it:\n{}",
                    written(&xmp, home.as_deref(), &[]).controls_shown()
                )
                .as_str()
            ),
            "the mark after its name says where its companions are"
        );
        assert_eq!(listed.deleted_with(&listed.rows[0]), None);
        // The companion goes too; the gone one is not there to count, so
        // the sum is no lower bound.
        assert_eq!(
            listed.summary().english(),
            "2.6\u{a0}kB in 4 files and 3 folders"
        );
        let place = written(tmp.path(), home.as_deref(), &[]);
        assert_eq!(listed.rows[1].folder.as_ref(), Some(&place));
        assert_eq!(listed.total.size, 2000 + 48 + 500 + 20);
    }

    /// An item of a trash is listed as it was named, from where it was
    /// put there, as its record says: the trash renamed it beside another
    /// of its name.
    #[test]
    fn an_item_of_a_trash_is_named_as_it_came() {
        let tmp = tempfile::tempdir().unwrap();
        let trash = tmp.path().join(".Trash-1000");
        std::fs::create_dir_all(trash.join("files")).unwrap();
        std::fs::create_dir_all(trash.join("info")).unwrap();
        let item = trash.join("files/it's a note~1.txt");
        std::fs::write(&item, b"note").unwrap();
        std::fs::write(
            trash.join("info/it's a note~1.txt.trashinfo"),
            "[Trash Info]\nPath=docs/caf%C3%A9/it%27s%20a%20note.txt\nDeletionDate=2026-10-19T10:00:00\n",
        )
        .unwrap();
        let (mut listed, paths) =
            Deleting::of(&plan(vec![item]), Vec::new(), &[], CancelToken::new());
        assert_eq!(
            listed.question(None).english(),
            "Delete 1 item from the trash permanently? This cannot be undone."
        );
        assert_eq!(listed.summary().english(), "In the trash · Counting…");
        let found = std::sync::Mutex::new(Vec::new());
        read(
            &paths,
            &Companions::default(),
            &CancelToken::new(),
            Pictured::of,
            |f| {
                found.lock().unwrap().push(f);
            },
        );
        for f in found.into_inner().unwrap() {
            listed.take(f);
        }
        assert_eq!(listed.rows[0].name.as_ref(), "it's a note.txt");
        let from = written(
            &tmp.path().join("docs/café"),
            skwir_core::os_path::home().as_deref(),
            &[],
        );
        assert_eq!(
            listed.summary().english(),
            format!(
                "In the trash, from {} · 4\u{a0}B in 1 file",
                from.controls_shown()
            )
        );
    }
}
