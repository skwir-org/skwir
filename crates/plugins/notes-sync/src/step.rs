//! The step writing a notes file (ADR-181, 5), last of a sync's plan, its
//! inverse, and the base it moves: what this machine last knew of each
//! file's notes. It writes only over what the sync read (a file changed
//! since is a conflict: sync again), and moves the base for each note a
//! file here then has as merged: a file whose step was left out is merged
//! again at the next sync. Where it does not run at all, what the plan
//! gave the files is known by what the base says was offered them.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use skwir_core::cache::CacheSlot;
use skwir_core::notes::{Attributes, NoteStores, Policy};
use skwir_core::op::{Change, Operation, StepContext, StepStatus, Tenses};
use skwir_core::words;
use skwir_core::words::{Name, Words};

use crate::file::{self, Line, NotesFile, Values};
use crate::merge;
use crate::walk::{Seen, values_of};

pub(crate) const WRITE: &str = "write_notes_file";
pub(crate) const PUT_BACK: &str = "put_back_notes_file";

/// The largest notes file read: a line a file, a million files.
pub(crate) const LIMIT: u64 = 512 << 20;

/// What a step needs of the plugin that is no data of its own: the stores
/// that read a file's notes again, and where bases are kept.
#[derive(Clone)]
pub(crate) struct Held {
    pub notes: Arc<NoteStores>,
    pub slot: CacheSlot,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Held")
    }
}

/// A file here whose notes a step of the plan changes: its path as the
/// notes file names it, and where it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Changed {
    pub key: String,
    #[serde(with = "skwir_core::os_path")]
    pub path: PathBuf,
}

/// Write the notes file `file` of the folder `folder` as `text`, over what
/// the sync read (`read`, its hash; `None` for no file).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct WriteNotes {
    /// The record of the settings it is a sync of: its base is kept by it.
    pub id: String,
    #[serde(with = "skwir_core::os_path")]
    pub file: PathBuf,
    #[serde(with = "skwir_core::os_path")]
    pub folder: PathBuf,
    pub text: String,
    pub read: Option<String>,
    /// The files here that held the merged notes as they were read, as the
    /// notes file names them: the base takes them.
    pub present: BTreeMap<String, Seen>,
    /// Those whose notes a step before this one changes: read again, the
    /// base takes what they hold of the merged notes.
    pub changed: Vec<Changed>,
    pub policy: Policy,
    #[serde(skip)]
    pub held: Option<Held>,
}

impl skwir_core::op::Kind for WriteNotes {
    const KIND: &'static str = WRITE;
}

/// The hash a step compares a notes file by.
pub(crate) fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// What `file` holds now: `None` for no file.
///
/// # Errors
/// When it is there and cannot be read.
pub(crate) fn bytes_of(file: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match skwir_core::fs::file::read_regular(file, LIMIT) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// What this machine last knew of a folder's notes: each file's line, its
/// changes counted, and the file it was then.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Base {
    pub notes: NotesFile,
    pub seen: BTreeMap<String, Seen>,
    /// The notes file's lines that plans made since would give files here,
    /// each until the base knows as much: a plan may stop, or its last step
    /// be left out, once it gave some ([`merge::given`]), and be applied
    /// after another was made.
    pub offered: BTreeMap<String, Vec<Line>>,
}

/// A [`Base`] as the cache keeps it.
#[derive(Serialize, Deserialize)]
struct Kept<'a> {
    notes: String,
    /// A file's first line offered in the first, its second in the second.
    offered: Vec<String>,
    seen: std::borrow::Cow<'a, BTreeMap<String, Seen>>,
}

impl Base {
    /// The file `key`, seen as `seen`, holds `now`, `merged` being what the
    /// merge said of it: each note it has as merged is known so.
    pub(crate) fn learn(&mut self, merged: &NotesFile, key: &str, now: &Values, seen: &Seen) {
        let never = Line::default();
        let line = merged.lines.get(key).unwrap_or(&never);
        let known = self.notes.lines.get(key).unwrap_or(&never);
        let known = merge::moved(known, line, now);
        if known.is_empty() {
            return;
        }
        self.know(key, known, now, seen);
    }

    /// `known` is what is known of the file `key`, seen as `seen`, which
    /// holds `now`. Which file it is, once it has all that is known: until
    /// then, what it lacks may still be what it lost. What was offered it
    /// and is known now is no offer any more.
    pub(crate) fn know(&mut self, key: &str, known: Line, now: &Values, seen: &Seen) {
        if !merge::lacks(now, &known) {
            self.seen.insert(key.to_owned(), seen.clone());
        }
        if let Some(offered) = self.offered.get_mut(key) {
            offered.retain(|line| merge::is_later(line, &known));
            if offered.is_empty() {
                self.offered.remove(key);
            }
        }
        self.notes.lines.insert(key.to_owned(), known);
    }

    /// A plan is made that would give the file `key` what the notes file's
    /// line `line` says.
    pub(crate) fn offer(&mut self, key: &str, line: &Line) {
        let offered = self.offered.entry(key.to_owned()).or_default();
        if !offered.contains(line) {
            offered.push(line.clone());
        }
    }

    fn text(&self) -> String {
        let most = self.offered.values().map(Vec::len).max().unwrap_or(0);
        let offered = (0..most).map(|at| {
            let lines = self.offered.iter();
            file::write(&NotesFile {
                lines: lines
                    .filter_map(|(key, lines)| Some((key.clone(), lines.get(at)?.clone())))
                    .collect(),
                ..NotesFile::default()
            })
        });
        let kept = Kept {
            notes: file::write(&self.notes),
            offered: offered.collect(),
            seen: std::borrow::Cow::Borrowed(&self.seen),
        };
        serde_json::to_string(&kept).unwrap_or_default()
    }
}

/// Where a base is kept: the settings' record (one removed and added again
/// starts anew), its notes file and its folder.
#[derive(Clone, Copy)]
pub(crate) struct BaseAt<'a> {
    pub slot: &'a CacheSlot,
    pub id: &'a str,
    pub file: &'a Path,
    pub folder: &'a Path,
}

impl BaseAt<'_> {
    fn key(&self) -> Vec<u8> {
        [
            b"base",
            self.id.as_bytes(),
            self.file.as_os_str().as_encoded_bytes(),
            self.folder.as_os_str().as_encoded_bytes(),
        ]
        .join(&0)
    }

    /// The base as text, `None` where none is known (never synced, or the
    /// cache deleted). On a worker, in the folder's lane.
    fn text(&self) -> Option<String> {
        let bytes = self.slot.of(self.folder).get(&self.key())?;
        String::from_utf8(bytes).ok()
    }

    pub(crate) fn get(&self) -> Option<Base> {
        let kept: Kept<'_> = serde_json::from_str(&self.text()?).ok()?;
        let mut offered: BTreeMap<String, Vec<Line>> = BTreeMap::new();
        for lines in &kept.offered {
            for (key, line) in file::parse(lines.as_bytes()).ok()?.lines {
                offered.entry(key).or_default().push(line);
            }
        }
        Some(Base {
            notes: file::parse(kept.notes.as_bytes()).ok()?,
            offered,
            seen: kept.seen.into_owned(),
        })
    }

    /// Keep `base`; `None` forgets it.
    fn put(&self, base: Option<&str>) {
        let slot = self.slot.of(self.folder);
        let kept = match base {
            Some(text) => slot.put(&self.key(), text.as_bytes()),
            None => slot.remove(&self.key()),
        };
        if let Err(error) = kept {
            tracing::warn!(%error, "notes-sync: the base of a folder's notes was not kept");
        }
    }

    pub(crate) fn keep(&self, base: &Base) {
        self.put(Some(&base.text()));
    }
}

/// Write `text` as the notes file `file`: where it leads, for a link (a
/// notes file kept in another folder), never over the link.
fn replace(file: &Path, text: &str) -> std::io::Result<()> {
    let link = std::fs::symlink_metadata(file).is_ok_and(|m| m.is_symlink());
    let target = if link {
        std::fs::canonicalize(file)?
    } else {
        file.to_owned()
    };
    skwir_core::notes::raw::replace(&target, text.as_bytes())
}

impl WriteNotes {
    fn held_of_plugin(&self) -> anyhow::Result<&Held> {
        self.held
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("notes-sync: a step without its plugin"))
    }

    fn tenses(&self) -> Tenses {
        let (folder, file) = (|| Name::of(&self.folder), || Name::of(&self.file));
        Tenses {
            will: words!(
                notes_sync_write_will = "keep the notes of { $folder } in { $file }",
                folder = folder(),
                file = file(),
                note = "A step of a plan, in its review: the notes file of a folder is written with the notes of its files merged. Begins in lower case. folder, file: their names."
            ),
            did: words!(
                notes_sync_write_did = "kept the notes of { $folder } in { $file }",
                folder = folder(),
                file = file(),
                note = "What a step did, said once its plan ran. Begins in lower case."
            ),
            already: None,
        }
    }

    fn base_at<'a>(&'a self, held: &'a Held) -> BaseAt<'a> {
        BaseAt {
            slot: &held.slot,
            id: &self.id,
            file: &self.file,
            folder: &self.folder,
        }
    }

    /// What its file holds now, which must be what the sync read; or what
    /// this step writes, a write that landed told as failed.
    fn now(&self) -> anyhow::Result<Option<Vec<u8>>> {
        anyhow::ensure!(
            self.file.parent().is_some_and(Path::is_dir),
            gone_folder(&self.file)
        );
        let now = bytes_of(&self.file)?;
        anyhow::ensure!(
            now.as_deref().map(hash) == self.read || now.as_deref() == Some(self.text.as_bytes()),
            changed_since(&self.file)
        );
        Ok(now)
    }

    /// The notes of `changed` here now, read again in a batch a folder.
    fn read_again(&self, held: &Held) -> HashMap<String, (Values, Seen)> {
        let mut by_folder: HashMap<PathBuf, Vec<&Changed>> = HashMap::new();
        for changed in &self.changed {
            if let Some(parent) = changed.path.parent() {
                by_folder
                    .entry(parent.to_owned())
                    .or_default()
                    .push(changed);
            }
        }
        let mut now = HashMap::new();
        for (folder, changed) in by_folder {
            let Ok(dir) = skwir_core::fs::Dir::open(&folder) else {
                continue;
            };
            let entries: Vec<(&Changed, skwir_core::entry::Entry)> = changed
                .into_iter()
                .filter_map(|changed| {
                    let name = changed.path.file_name()?.to_owned();
                    let mut entry = skwir_core::entry::Entry::new(
                        skwir_core::entry::EntryId::UNKNOWN,
                        name,
                        skwir_core::entry::EntryKind::File,
                    );
                    skwir_core::fs::stat_entry(&dir, &mut entry).then_some((changed, entry))
                })
                .collect();
            let named: Vec<skwir_core::notes::Named<'_>> = entries
                .iter()
                .map(|(_, e)| {
                    (
                        e.name.as_os_str(),
                        Some(e.id),
                        e.kind == skwir_core::entry::EntryKind::Directory,
                    )
                })
                .collect();
            let read = held.notes.read(&folder, &named, &self.policy, None);
            for ((changed, entry), read) in entries.iter().zip(read) {
                if read.attributes != Attributes::Unread {
                    let seen = Seen::of(&changed.path, entry, read.attributes, &self.policy);
                    now.insert(changed.key.clone(), (values_of(&read.notes), seen));
                }
            }
        }
        now
    }
}

/// Why a step cannot write a notes file whose folder is not there: a
/// server's folder not mounted, a drive not plugged in. Never made: a
/// folder made where a mount is missing is a folder on this disk.
fn gone_folder(file: &Path) -> Words {
    words!(
        notes_sync_folder_gone = "the folder holding { $file } is not there: connect its server or plug in its drive, then sync again",
        file = Name::of(file),
        note = "Why a notes file cannot be written. file: its name."
    )
}

/// Why a step leaves a notes file another machine wrote since the sync.
fn changed_since(file: &Path) -> Words {
    words!(
        notes_sync_changed_since = "{ $file } changed since it was read: sync again",
        file = Name::of(file),
        note = "Why a notes file is not written: it changed (another machine synced) after this sync read it. file: its name."
    )
}

impl skwir_core::op::Effect for WriteNotes {
    fn describe(&self) -> Change {
        Change::Metadata {
            path: self.file.clone(),
            field: "notes-sync.file".into(),
            words: Some(self.tenses()),
        }
    }
    fn held(&self) -> usize {
        self.text.len()
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        match self.now() {
            Ok(_) => StepStatus::Pending { reversible: true },
            Err(error) => StepStatus::Conflict {
                reason: Words::of_error(error),
            },
        }
    }
    fn apply(&self, _ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let held = self.held_of_plugin()?;
        let merged = file::parse(self.text.as_bytes()).map_err(anyhow::Error::msg)?;
        let was = self.now()?;
        // The same bytes are not written again: a sync tool would take
        // the file for changed.
        if was.as_deref() != Some(self.text.as_bytes()) {
            replace(&self.file, &self.text)?;
        }
        let at = self.base_at(held);
        let base_was = at.text();
        let mut base = at.get().unwrap_or_default();
        for (key, seen) in &self.present {
            let held = merged.lines.get(key).map(Line::values);
            base.learn(&merged, key, &held.unwrap_or_default(), seen);
        }
        for (key, (now, seen)) in self.read_again(held) {
            base.learn(&merged, &key, &now, &seen);
        }
        at.keep(&base);
        Ok(Some(Box::new(PutBack {
            // It was parsed as the sync read it: UTF-8.
            was: was.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()),
            base_was,
            again: self.clone(),
        })))
    }
}

/// The inverse of [`WriteNotes`]: the notes file put back as the step
/// found it, where it is still as the step left it, and the base as it was:
/// the files' notes here go back with the plan, and the next sync finds
/// everything as this one did.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct PutBack {
    /// What the notes file held; `None`, there was none.
    pub was: Option<String>,
    pub base_was: Option<String>,
    pub again: WriteNotes,
}

impl skwir_core::op::Kind for PutBack {
    const KIND: &'static str = PUT_BACK;
}

impl skwir_core::op::Effect for PutBack {
    fn describe(&self) -> Change {
        let file = || Name::of(&self.again.file);
        Change::Metadata {
            path: self.again.file.clone(),
            field: "notes-sync.file".into(),
            words: Some(Tenses {
                will: words!(
                    notes_sync_put_back_will = "put { $file } back as it was",
                    file = file(),
                    note = "A step undoing a sync: the notes file is put back as it was. Begins in lower case."
                ),
                did: words!(
                    notes_sync_put_back_did = "put { $file } back as it was",
                    file = file(),
                    note =
                        "What a step undoing a sync did, said once it ran. Begins in lower case."
                ),
                already: None,
            }),
        }
    }
    fn held(&self) -> usize {
        let kept = |text: &Option<String>| text.as_ref().map_or(0, String::len);
        kept(&self.was) + kept(&self.base_was) + self.again.text.len()
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        match bytes_of(&self.again.file) {
            // As the step left it, or put back by another hand: the base
            // still goes back.
            Ok(now)
                if now.as_deref() == Some(self.again.text.as_bytes())
                    || now.as_deref() == self.was.as_deref().map(str::as_bytes) =>
            {
                StepStatus::Pending { reversible: true }
            }
            Ok(_) => StepStatus::Conflict {
                reason: changed_since(&self.again.file),
            },
            Err(e) => StepStatus::Conflict {
                reason: Words::of_error(e.into()),
            },
        }
    }
    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        if let StepStatus::Conflict { reason } = skwir_core::op::Effect::check(self, ctx) {
            return Err(anyhow::Error::msg(reason));
        }
        let held = self.again.held_of_plugin()?;
        match &self.was {
            Some(text) => replace(&self.again.file, text)?,
            None => match std::fs::remove_file(&self.again.file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            },
        }
        self.again.base_at(held).put(self.base_was.as_deref());
        Ok(Some(Box::new(self.again.clone())))
    }
}
