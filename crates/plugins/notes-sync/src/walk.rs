//! What a folder's files hold here (ADR-181, 8): a walk as a search's,
//! never through a link, never into a private folder or one the
//! exclusions keep from searches, a package a file; hidden files included
//! as the tag places count them. Each folder's notes are read in one batch
//! from every store the policy reads, as a listing reads them, each file
//! stat-ed so that what Skwir last wrote for it is merged as a listing
//! merges it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::entry::{Entry, EntryId, EntryKind, Value, keys};
use skwir_core::fs::{Dir, stat_entry};
use skwir_core::notes::{Attributes, Named, Notes, Policy};
use skwir_core::permissions::Checker;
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
    pub unread: BTreeSet<String>,
    /// The folders whose every file was looked at, by their paths.
    pub folders: BTreeSet<String>,
}

/// A file or folder found.
pub(crate) struct Found {
    pub path: PathBuf,
    pub notes: Values,
    pub seen: Seen,
    /// The stores that say its rating.
    pub raters: Vec<&'static str>,
    /// When it last changed, in milliseconds since 1970 ([`changed`]); 0
    /// where that is not known.
    pub changed: u64,
    /// When it was made here, its volume keeping that; 0 where not known.
    pub born: u64,
}

impl Found {
    /// When its notes were changed, one of them found changed after
    /// `since`: as it, or a file beside it that holds them (a sidecar),
    /// last was. `None` where none was since.
    pub(crate) fn noted(&self, app: &App, since: u64) -> Option<u64> {
        let beside = app.companions.existing(&self.path).into_iter();
        let times = beside.filter_map(|beside| {
            let meta = std::fs::symlink_metadata(&beside.path).ok()?;
            // A tool carrying it here gives it the time it was written at.
            let written = meta.modified().map_or(u64::MAX, millis);
            let changed = millis(skwir_core::fs::stat::changed(&beside.path, &meta)?);
            Some((changed, changed.min(written)))
        });
        let own = (self.changed, self.changed);
        let latest = |a: (u64, u64), b: (u64, u64)| (a.0.max(b.0), a.1.max(b.1));
        let (changed, noted) = times.fold(own, latest);
        (changed > since).then_some(noted)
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
    time(entry, keys::CHANGED)
}

fn time(entry: &Entry, key: &str) -> u64 {
    let at = entry.metadata.value(key);
    at.and_then(Value::as_time).map_or(0, millis)
}

/// A file's notes as a notes file keeps them, the comment as an edit of
/// Skwir's writes it.
pub(crate) fn values_of(notes: &Notes) -> Values {
    Values {
        tags: notes.tags.iter().map(|t| t.name.clone()).collect(),
        rating: notes.rating,
        comment: comment(notes.comment.as_deref()),
    }
}

/// The stores that say the rating of a file, as its notes were read.
pub(crate) fn raters(read: &skwir_core::notes::Read) -> Vec<&'static str> {
    let rate = read.each.iter().filter(|(_, notes)| notes.rating.is_some());
    rate.map(|(id, _)| *id).collect()
}

pub(crate) fn comment(text: Option<&str>) -> Option<String> {
    let text = text.map(str::trim).filter(|text| !text.is_empty());
    text.map(str::to_owned)
}

/// A file as its notes were read: what tells it from another put in its
/// place (restored, downloaded again, saved anew), which giving or removing
/// a note leaves as it is, and where its notes were read from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Seen {
    file: String,
    stores: String,
    /// Whether its volume tells one file from another; where it does not,
    /// it is known by its path alone.
    #[serde(default)]
    lasts: bool,
}

impl Seen {
    /// The mark of a file that went from its name here, its notes with it:
    /// another found there later is not the one that had them.
    pub(crate) fn gone() -> Self {
        Seen::default()
    }

    pub(crate) fn is_gone(&self) -> bool {
        self.file.is_empty()
    }

    /// Whether both are one file, wherever its notes were read from.
    pub(crate) fn same_file(&self, other: &Seen) -> bool {
        self.file == other.file
    }

    /// What tells the file from any other, wherever it goes.
    pub(crate) fn lasting(&self) -> Option<&str> {
        (self.lasts && !self.is_gone()).then_some(&self.file)
    }

    /// The file `entry`, stat-ed at `path`, its notes read with `policy`.
    /// Its inode number and its birth, where its volume keeps one (a number
    /// is used again, but for one that says which use it is): not its device, whose number a restart or a drive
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
        // NTFS counts in a number's high bits how often it was given: it is
        // enough. A birth is no part of the file there: one renamed to a
        // name let go of a moment ago is given the birth of the file that
        // had it (Windows' tunnelling, for 15 seconds).
        let counted = cfg!(windows) && id.lasts() && id.ino >> 48 != 0;
        let born = entry.metadata.value(keys::CREATED).and_then(Value::as_time);
        if let Some(at) = born
            .filter(|_| !counted)
            .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
        {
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
            lasts: id.lasts(),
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

/// Read the notes of what `root` holds with `policy`, as `reading` says: a
/// walk, or the files it names. Runs
/// where it is called (in `root`'s lane).
///
/// # Errors
/// When `root` is private, cannot be listed, or `cancel` stops the walk.
pub(crate) fn here(
    app: &App,
    root: &Path,
    policy: &Policy,
    cancel: &CancelToken,
    reading: &Reading,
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
    let mut ways = Ways {
        below: &below,
        found: HashMap::from([(String::new(), Some(root.to_owned()))]),
    };
    let mut folders: Vec<Folder> = match reading {
        Reading::Whole | Reading::Changed { .. } => vec![Folder {
            path: root.to_owned(),
            key: String::new(),
            wanted: None,
        }],
        Reading::These(these) => ways.folders(&mut private, these),
    };
    let mut first = true;
    while let Some(Folder {
        path: folder,
        key: folder_key,
        wanted,
    }) = folders.pop()
    {
        anyhow::ensure!(!cancel.is_cancelled(), cancelled());
        read_on();
        let listed = Dir::open(&folder).and_then(|dir| Ok((dir.read()?, dir)));
        let (names, dir) = match listed {
            Ok(listed) => listed,
            Err(error) if first && folder == root => {
                return Err(anyhow::Error::from(words!(
                    notes_sync_root_not_read = "{ $folder } could not be read: { $error }",
                    folder = root,
                    error = error.to_string(),
                    note = "An error: the folder whose notes are synced could not be listed. folder: its path; error: what the system said."
                )));
            }
            Err(error) => {
                tracing::debug!(%error, "notes-sync: a folder below the root not listed");
                continue;
            }
        };
        first = false;
        let mut batch: Vec<(String, Entry)> = Vec::new();
        for listed in names.flatten() {
            let path = folder.join(&listed.name);
            if !matches!(listed.kind, EntryKind::Directory | EntryKind::File) {
                // A link is never followed, nor a special file read.
                continue;
            }
            let key = relative(root, &path);
            if let Some(wanted) = &wanted
                && key.as_ref().is_none_or(|key| !wanted.contains(key))
            {
                continue;
            }
            if listed.kind == EntryKind::Directory {
                if below.leaves_out(&path) || private.holds(&path) {
                    continue;
                }
                // A package is a file as shown (ADR-158): its notes read,
                // never entered.
                if wanted.is_none() && !below.is_package(&path) {
                    folders.push(Folder {
                        key: key.clone().unwrap_or_default(),
                        path,
                        wanted: None,
                    });
                }
            } else if below.leaves_out_file(&path) {
                continue;
            }
            let mut entry = Entry::new(EntryId::UNKNOWN, listed.name, listed.kind);
            entry.hidden = listed.hidden;
            if stat_entry(&dir, &mut entry) && entry.kind == listed.kind {
                match key {
                    Some(key) => batch.push((key, entry)),
                    None => here.unnamed += 1,
                }
            }
        }
        if let Reading::Changed(since) = reading {
            since.keep(app, &folder, &folder_key, &mut batch);
        }
        if wanted.is_none() {
            here.folders.insert(folder_key);
        }
        let files: Vec<Named<'_>> = batch
            .iter()
            .map(|(_, entry)| {
                let is_folder = entry.kind == EntryKind::Directory;
                (entry.name.as_os_str(), Some(entry.id), is_folder)
            })
            .collect();
        let read = app.notes.read(&folder, &files, policy, None);
        for ((key, entry), read) in batch.iter().zip(read) {
            if read.attributes == Attributes::Unread {
                here.unread.insert(key.clone());
                continue;
            }
            let path = folder.join(&entry.name);
            let found = Found {
                changed: changed(entry),
                born: time(entry, keys::CREATED),
                notes: values_of(&read.notes),
                seen: Seen::of(&path, entry, read.attributes, policy),
                raters: raters(&read),
                path,
            };
            here.files.insert(key.clone(), found);
        }
    }
    Ok(here)
}

/// Which files' notes a sync reads.
#[derive(Debug)]
pub(crate) enum Reading {
    /// Every one's.
    Whole,
    /// Those that may have changed since the last such reading.
    Changed(Since),
    /// These alone.
    These(These),
}

impl Reading {
    /// Those named, whatever else is read.
    pub(crate) fn these(&self) -> Option<&These> {
        match self {
            Reading::Whole => None,
            Reading::Changed(since) => Some(&since.these),
            Reading::These(these) => Some(these),
        }
    }
}

/// Files named without a walk.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct These {
    /// By their paths, as a notes file keeps them.
    pub keys: BTreeSet<String>,
    /// Folders come or moved here, with all they hold.
    pub below: BTreeSet<String>,
    /// Those Skwir moved or renamed away, with all they hold.
    pub left: BTreeSet<String>,
}

impl These {
    /// Take what `other` names too.
    pub(crate) fn take(&mut self, other: These) {
        self.keys.extend(other.keys);
        self.below.extend(other.below);
        self.left.extend(other.left);
    }
}

/// Whether `key`, or a folder above it, is among `all`.
pub(crate) fn is_below(all: &BTreeSet<String>, key: &str) -> bool {
    if all.is_empty() {
        return false;
    }
    let mut above = key;
    loop {
        if all.contains(above) {
            return true;
        }
        match above.rsplit_once('/') {
            Some((parent, _)) => above = parent,
            None => return false,
        }
    }
}

/// What a walk that reads only what may have changed goes by. A note set
/// moves its file's change time, or that of the file beside it holding it;
/// one removed with that file moves its folder's.
#[derive(Debug, Default)]
pub(crate) struct Since {
    /// When the last walk began, in milliseconds since 1970.
    pub at: u64,
    /// The folders it listed: a file in another (come, or renamed above
    /// it) is read.
    pub folders: BTreeSet<String>,
    /// The files known to hold notes.
    pub noted: BTreeSet<String>,
    /// Those read whatever their times.
    pub these: These,
}

/// Times are kept to two seconds at the coarsest (FAT).
const COARSE: u64 = 2000;

impl Since {
    /// Keep of `batch`, what the folder `key` at `folder` holds, what may
    /// have changed.
    fn keep(&self, app: &App, folder: &Path, key: &str, batch: &mut Vec<(String, Entry)>) {
        let whole = |key: &str| is_below(&self.these.below, key);
        if !self.folders.contains(key) || whole(key) {
            return;
        }
        let recent = |at: u64| at.saturating_add(COARSE) >= self.at;
        let of = |path: &Path| {
            let meta = std::fs::symlink_metadata(path).ok()?;
            Some(millis(skwir_core::fs::stat::changed(path, &meta)?))
        };
        let moved = of(folder).is_none_or(recent);
        // The files beside others that changed, as `Companions::of` names
        // them: `x.xmp`, `.ts/x.json`.
        let mut beside: HashSet<PathBuf> = HashSet::new();
        for (_, entry) in batch.iter() {
            let name = Path::new(&entry.name);
            if entry.kind == EntryKind::Directory {
                if app.companions.is_folder(&entry.name)
                    && let Ok(held) = std::fs::read_dir(folder.join(name))
                {
                    let held = held.flatten();
                    let held = held.filter(|held| of(&held.path()).is_none_or(recent));
                    beside.extend(held.map(|held| name.join(held.file_name())));
                }
            } else if recent(changed(entry)) && app.companions.claims(&entry.name) {
                beside.insert(name.to_owned());
            }
        }
        batch.retain(|(key, entry)| {
            recent(changed(entry))
                || (moved && self.noted.contains(key))
                || self.these.keys.contains(key)
                || whole(key)
                || (!beside.is_empty()
                    && (app.companions.of(&entry.name).iter()).any(|at| beside.contains(at)))
        });
    }
}

/// A folder to list.
struct Folder {
    path: PathBuf,
    /// As a notes file names it; empty for the root.
    key: String,
    /// The files read in it, none of its folders entered; `None` for all.
    wanted: Option<HashSet<String>>,
}

/// Where the folders a notes file names are here. What other machines
/// write is no path to trust: each name on the way is one of a folder
/// here, never a link, `..` or what a walk would leave out.
struct Ways<'a> {
    below: &'a skwir_core::walks::Below,
    found: HashMap<String, Option<PathBuf>>,
}

impl Ways<'_> {
    /// What to list to read `these`.
    fn folders(&mut self, private: &mut Checker<'_>, these: &These) -> Vec<Folder> {
        let mut by_folder: BTreeMap<&str, HashSet<String>> = BTreeMap::new();
        for key in these.keys.iter().chain(&these.below) {
            let folder = key.rsplit_once('/').map_or("", |(folder, _)| folder);
            by_folder.entry(folder).or_default().insert(key.clone());
        }
        let mut folders = Vec::new();
        for (key, wanted) in by_folder {
            if let Some(path) = self.find(private, key) {
                folders.push(Folder {
                    path,
                    key: key.to_owned(),
                    wanted: Some(wanted),
                });
            }
        }
        for key in &these.below {
            if let Some(path) = self.find(private, key) {
                folders.push(Folder {
                    path,
                    key: key.clone(),
                    wanted: None,
                });
            }
        }
        folders
    }

    /// The folder `key` here, if there is one a walk would enter: from
    /// the root down, to the first that is not there. A path another
    /// machine wrote may name any number of them.
    fn find(&mut self, private: &mut Checker<'_>, key: &str) -> Option<PathBuf> {
        if let Some(found) = self.found.get(key) {
            return found.clone();
        }
        let mut above = self.found.get("").cloned().flatten()?;
        let ends = key.match_indices('/').map(|(at, _)| at);
        let mut from = 0;
        for end in ends.chain([key.len()]) {
            let (so_far, name) = (&key[..end], &key[from..end]);
            from = end + 1;
            let found = if let Some(found) = self.found.get(so_far) {
                found.clone()
            } else {
                let found = named_in(&above, name).filter(|path| {
                    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
                        && !self.below.leaves_out(path)
                        && !self.below.is_package(path)
                        && !private.holds(path)
                });
                self.found.insert(so_far.to_owned(), found.clone());
                found
            };
            above = found?;
        }
        Some(above)
    }
}

/// The entry of `folder` a notes file names `name`, however the disk
/// spells its accents.
fn named_in(folder: &Path, name: &str) -> Option<PathBuf> {
    if matches!(name, "" | "." | "..") || name.contains(std::path::is_separator) {
        return None;
    }
    let path = folder.join(name);
    if name.is_ascii() || std::fs::symlink_metadata(&path).is_ok() {
        return Some(path);
    }
    let names = std::fs::read_dir(folder).ok()?.flatten();
    let mut names = names.map(|entry| entry.file_name());
    let spelled = names.find(|n| n.to_str().is_some_and(|n| file::key(n) == name))?;
    Some(folder.join(spelled))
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
