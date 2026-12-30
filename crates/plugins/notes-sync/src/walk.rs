//! What a folder's files hold here (ADR-181, 8): a walk as a search's,
//! never through a link, never into a private folder or one the
//! exclusions keep from searches, a package a file; hidden files included
//! as the tag places count them. Each folder's notes are read in one batch
//! from every store the policy reads, as a listing reads them, each file
//! stat-ed so that what Skwir last wrote for it is merged as a listing
//! merges it.

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::entry::{Entry, EntryId, EntryKind};
use skwir_core::fs::{Dir, stat_entry};
use skwir_core::notes::{Named, Notes, Policy};
use skwir_core::scheduler::{self, Lane};
use skwir_core::words;

use crate::file::{self, Line};

/// What the walk found below the folder.
#[derive(Default)]
pub(crate) struct Here {
    /// Every file and folder below it, by its path as a notes file keeps
    /// it, and where it is.
    pub paths: HashMap<String, PathBuf>,
    /// The notes of those that have some.
    pub notes: BTreeMap<String, Line>,
    /// Names that are not UTF-8, which a notes file cannot name.
    pub unnamed: usize,
}

/// A file's notes as a notes file keeps them; `None` for none.
pub(crate) fn line_of(notes: &Notes) -> Option<Line> {
    let line = Line {
        tags: notes.tags.iter().map(|t| t.name.clone()).collect(),
        rating: notes.rating,
        comment: notes.comment.clone().filter(|c| !c.is_empty()),
        rest: serde_json::Map::new(),
    };
    (!line.is_empty()).then_some(line)
}

/// `path` relative to `root` as a notes file names it: names joined by
/// `/`, NFC. `None` where a name is not UTF-8.
pub(crate) fn relative(root: &Path, path: &Path) -> Option<String> {
    let below = path.strip_prefix(root).ok()?;
    let names: Option<Vec<&str>> = below.iter().map(OsStr::to_str).collect();
    Some(file::key(&names?.join("/")))
}

/// Walk `root`, reading the notes of what it holds with `policy`. Runs
/// where it is called (in `root`'s lane).
///
/// # Errors
/// When `root` is private, cannot be listed, or `cancel` stops the walk.
pub(crate) fn here(
    app: &App,
    root: &Path,
    policy: &Policy,
    cancel: &CancelToken,
) -> anyhow::Result<Here> {
    let privacy = app.privacy();
    let mut private = privacy.checker();
    anyhow::ensure!(
        !private.holds(root),
        words!(
            notes_sync_root_private = "{ $folder } is private: nothing in it is read",
            folder = root,
            note = "An error: a folder whose notes are kept in a notes file is one the Exclusions page keeps private. folder: its path."
        )
    );
    let remote = skwir_core::fs::reach::holding(root).is_some();
    let below = app.left_out().below(root, !remote);
    let mut here = Here::default();
    let mut folders: Vec<PathBuf> = vec![root.to_owned()];
    let mut first = true;
    while let Some(folder) = folders.pop() {
        anyhow::ensure!(!cancel.is_cancelled(), cancelled());
        read_on();
        let listed = Dir::open(&folder).and_then(|dir| Ok((dir.read()?, dir)));
        let (names, dir) = match listed {
            Ok(listed) => listed,
            Err(error) if first => {
                return Err(anyhow::Error::from(words!(
                    notes_sync_root_not_read = "{ $folder } could not be read: { $error }",
                    folder = root,
                    error = error.to_string(),
                    note = "An error: the folder whose notes are kept in a notes file could not be listed. folder: its path; error: what the system said."
                )));
            }
            Err(error) => {
                tracing::debug!(%error, "notes-sync: a folder below the root not listed");
                continue;
            }
        };
        first = false;
        let mut batch: Vec<Entry> = Vec::new();
        for listed in names.flatten() {
            let path = folder.join(&listed.name);
            match listed.kind {
                EntryKind::Directory => {
                    if below.leaves_out(&path) || private.holds(&path) {
                        continue;
                    }
                    // A package is a file as shown (ADR-158): its notes
                    // read, never entered.
                    if !below.is_package(&path) {
                        folders.push(path);
                    }
                }
                EntryKind::File => {
                    if below.leaves_out_file(&path) {
                        continue;
                    }
                }
                // A link is never followed, nor a special file read.
                _ => continue,
            }
            let mut entry = Entry::new(EntryId::UNKNOWN, listed.name, listed.kind);
            entry.hidden = listed.hidden;
            if stat_entry(&dir, &mut entry) && entry.kind == listed.kind {
                batch.push(entry);
            }
        }
        let mut keyed: Vec<(String, usize)> = Vec::new();
        for (at, entry) in batch.iter().enumerate() {
            let path = folder.join(&entry.name);
            match relative(root, &path) {
                Some(key) => {
                    here.paths.insert(key.clone(), path);
                    keyed.push((key, at));
                }
                None => here.unnamed += 1,
            }
        }
        let files: Vec<Named<'_>> = keyed
            .iter()
            .map(|(_, at)| {
                let entry = &batch[*at];
                (
                    entry.name.as_os_str(),
                    Some(entry.id),
                    entry.kind == EntryKind::Directory,
                )
            })
            .collect();
        let read = app.notes.read(&folder, &files, policy, None);
        for ((key, _), read) in keyed.into_iter().zip(read) {
            if let Some(line) = line_of(&read.notes) {
                here.notes.insert(key, line);
            }
        }
    }
    Ok(here)
}

/// A read below the root came back: in a remote's lane, its job says so
/// (`scheduler::progress`), as a cleaner's walk does.
fn read_on() {
    if scheduler::running_lane().is_some_and(|lane| lane != Lane::SHARED) {
        scheduler::progress();
    }
}

/// The error of a walk stopped before its end.
pub(crate) fn cancelled() -> skwir_core::words::Words {
    words!(
        notes_sync_cancelled = "stopped before the end",
        note = "An error: a sync of a folder's notes was stopped while it read the folder, by the user or as Skwir closed."
    )
}
