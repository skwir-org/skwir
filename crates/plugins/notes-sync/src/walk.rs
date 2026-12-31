//! What a folder's files hold here (ADR-181, 8): a walk as a search's,
//! never through a link, never into a private folder or one the
//! exclusions keep from searches, a package a file; hidden files included
//! as the tag places count them. Each folder's notes are read in one batch
//! from every store the policy reads, as a listing reads them, each file
//! stat-ed so that what Skwir last wrote for it is merged as a listing
//! merges it.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::entry::{Entry, EntryId, EntryKind, Value, keys};
use skwir_core::fs::{Dir, stat_entry};
use skwir_core::notes::{Attributes, Named, Notes, Policy};
use skwir_core::scheduler::{self, Lane};
use skwir_core::words;

use crate::file::{self, Values};

/// What the walk found below the folder.
#[derive(Default)]
pub(crate) struct Here {
    /// Every file and folder below it, by its path as a notes file keeps
    /// it.
    pub files: BTreeMap<String, Found>,
    /// Names that are not UTF-8, which a notes file cannot name.
    pub unnamed: usize,
    /// Files whose notes could not be read: in no way without notes.
    pub unread: usize,
}

/// A file or folder found.
pub(crate) struct Found {
    pub path: PathBuf,
    pub notes: Values,
    pub seen: Seen,
    /// When it last changed, in milliseconds since 1970 ([`changed`]); 0
    /// where that is not known.
    pub changed: u64,
}

impl Found {
    /// When its notes were changed, one of them found changed: as it, or a
    /// file beside it that holds them (a sidecar), last changed.
    pub(crate) fn noted(&self, app: &App) -> u64 {
        let beside = app.companions.existing(&self.path).into_iter();
        let times = beside.filter_map(|beside| {
            let meta = std::fs::symlink_metadata(&beside.path).ok()?;
            Some(millis(skwir_core::fs::stat::changed(&beside.path, &meta)?))
        });
        times.fold(self.changed, u64::max)
    }
}

/// Now, in milliseconds since 1970, as a notes file writes a time.
pub(crate) fn now() -> u64 {
    millis(std::time::SystemTime::now())
}

fn millis(at: std::time::SystemTime) -> u64 {
    let since = at.duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
}

/// When `entry`, stat-ed, last changed: its bytes, its attributes or its
/// name. A note given or removed is at the latest then.
fn changed(entry: &Entry) -> u64 {
    let at = entry.metadata.value(keys::CHANGED);
    at.and_then(Value::as_time).map_or(0, millis)
}

/// A file's notes as a notes file keeps them, the comment as an edit of
/// Skwir's writes it.
pub(crate) fn values_of(notes: &Notes) -> Values {
    let comment = notes.comment.as_deref().map(str::trim);
    Values {
        tags: notes.tags.iter().map(|t| t.name.clone()).collect(),
        rating: notes.rating,
        comment: comment.filter(|c| !c.is_empty()).map(str::to_owned),
    }
}

/// A file as its notes were read: what tells it from another put in its
/// place (restored, downloaded again, saved anew), which giving or removing
/// a note leaves as it is, and where its notes were read from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Seen {
    file: String,
    stores: String,
}

impl Seen {
    /// The file `entry`, stat-ed at `path`, its notes read with `policy`.
    /// Its inode number and its birth, where its volume keeps one (a number
    /// is used again): not its device, whose number a restart or a drive
    /// plugged in again changes, nor its time, as writing to it in place
    /// loses no note.
    pub(crate) fn of(path: &Path, entry: &Entry, attributes: Attributes, policy: &Policy) -> Self {
        let mut hash = blake3::Hasher::new();
        let id = entry.id.file;
        if id.lasts() {
            hash.update(&id.ino.to_le_bytes());
        } else {
            hash.update(path.as_os_str().as_encoded_bytes());
        }
        let born = entry.metadata.value(keys::CREATED).and_then(Value::as_time);
        if let Some(at) = born.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()) {
            hash.update(&at.as_nanos().to_le_bytes());
        }
        let mut stores: Vec<&str> = policy.read.iter().map(String::as_str).collect();
        stores.sort_unstable();
        if attributes == Attributes::Refused {
            stores.push("(no attributes)");
        }
        Seen {
            file: hash.finalize().to_hex()[..16].to_owned(),
            stores: stores.join(" "),
        }
    }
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
    // The names of an encrypted drive's files, and their notes, in the
    // clear in a file kept elsewhere: not made unasked (ADR-172).
    anyhow::ensure!(
        !privacy.volumes().iter().any(|at| root.starts_with(at)),
        words!(
            notes_sync_root_encrypted = "{ $folder } is on an encrypted drive or in a vault: a notes file would hold its files' names and notes unencrypted",
            folder = root,
            note = "An error: why the notes of a folder are not kept in a notes file. folder: its path."
        )
    );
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
        for ((key, at), read) in keyed.into_iter().zip(read) {
            if read.attributes == Attributes::Unread {
                here.unread += 1;
                continue;
            }
            let path = folder.join(&batch[at].name);
            let entry = &batch[at];
            let found = Found {
                changed: changed(entry),
                notes: values_of(&read.notes),
                seen: Seen::of(&path, entry, read.attributes, policy),
                path,
            };
            here.files.insert(key, found);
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
