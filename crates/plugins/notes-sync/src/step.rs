//! The step writing a notes file (ADR-181, 5), last of a sync's plan, and
//! its inverse. It writes only over what the sync read (a file changed
//! since is a conflict: sync again), and moves the base, for each file
//! whose notes here are then the merged ones: one whose step failed or was
//! left out is merged again at the next sync.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use skwir_core::cache::CacheSlot;
use skwir_core::notes::{NoteStores, Policy};
use skwir_core::op::{Change, Operation, StepContext, StepStatus, Tenses};
use skwir_core::words;
use skwir_core::words::{Name, Words};

use crate::file::{self, NotesFile};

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
    #[serde(with = "skwir_core::os_path")]
    pub file: PathBuf,
    #[serde(with = "skwir_core::os_path")]
    pub folder: PathBuf,
    pub text: String,
    pub read: Option<String>,
    /// The files below the folder the merge decided, as the notes file
    /// names them: the base takes their merged notes.
    pub present: Vec<String>,
    /// Those among them whose notes a step before this one changes: the
    /// base takes theirs only where they hold them once it ran.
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

/// The key a base is kept by: the notes file and the folder.
fn base_key(file: &Path, folder: &Path) -> Vec<u8> {
    let mut key = b"base\0".to_vec();
    key.extend_from_slice(file.as_os_str().as_encoded_bytes());
    key.push(0);
    key.extend_from_slice(folder.as_os_str().as_encoded_bytes());
    key
}

/// The base of `folder`'s notes in `file`: what both held at this
/// machine's last sync, `None` where none is known (never synced, or the
/// cache deleted). On a worker, in the folder's lane.
pub(crate) fn base(slot: &CacheSlot, file: &Path, folder: &Path) -> Option<NotesFile> {
    let bytes = slot.of(folder).get(&base_key(file, folder))?;
    file::parse(&bytes).ok()
}

/// Keep `base` as the base of `folder`'s notes in `file`.
pub(crate) fn keep_base(slot: &CacheSlot, file: &Path, folder: &Path, base: &NotesFile) {
    let key = base_key(file, folder);
    if let Err(error) = slot.of(folder).put(&key, file::write(base).as_bytes()) {
        tracing::warn!(%error, "notes-sync: the base of a folder's notes was not kept");
    }
}

/// Where the base takes the merged notes of each of `present`, those of
/// `changed` only where the file holds them now (`now`).
pub(crate) fn moved_base(
    base: Option<NotesFile>,
    merged: &NotesFile,
    present: &[String],
    now: &HashMap<String, Option<file::Line>>,
) -> NotesFile {
    let mut base = base.unwrap_or_default();
    for key in present {
        let target = merged.lines.get(key).filter(|line| !line.is_empty());
        if let Some(here) = now.get(key)
            && !crate::merge::same(here.as_ref(), target)
        {
            continue;
        }
        match target {
            Some(line) => {
                let mut line = line.clone();
                line.rest.clear();
                base.lines.insert(key.clone(), line);
            }
            None => {
                base.lines.remove(key);
            }
        }
    }
    base
}

impl WriteNotes {
    fn held(&self) -> anyhow::Result<&Held> {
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

    /// What its file holds now, compared with what the sync read.
    fn now(&self) -> Result<Option<Vec<u8>>, StepStatus> {
        if !self.file.parent().is_some_and(Path::is_dir) {
            return Err(StepStatus::Conflict {
                reason: gone_folder(&self.file),
            });
        }
        let now = bytes_of(&self.file).map_err(|e| StepStatus::Conflict {
            reason: Words::of_error(e.into()),
        })?;
        if now.as_deref().map(hash) != self.read {
            return Err(StepStatus::Conflict {
                reason: changed_since(&self.file),
            });
        }
        Ok(now)
    }

    /// The notes of `changed` here now, read again in a batch a folder.
    fn read_again(&self, held: &Held) -> HashMap<String, Option<file::Line>> {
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
            for ((changed, _), read) in entries.iter().zip(read) {
                now.insert(changed.key.clone(), crate::walk::line_of(&read.notes));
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
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        match self.now() {
            Ok(_) => StepStatus::Pending { reversible: true },
            Err(status) => status,
        }
    }
    fn apply(&self, _ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let held = self.held()?;
        let was = match self.now() {
            Ok(was) => was,
            Err(StepStatus::Conflict { reason }) => return Err(anyhow::Error::msg(reason)),
            Err(_) => anyhow::bail!("notes-sync: the notes file was not read"),
        };
        // The same bytes are not written again: a sync tool would take
        // the file for changed.
        if was.as_deref() != Some(self.text.as_bytes()) {
            skwir_core::notes::raw::replace(&self.file, self.text.as_bytes())?;
        }
        let merged = file::parse(self.text.as_bytes()).map_err(anyhow::Error::msg)?;
        let now = self.read_again(held);
        let base = moved_base(
            base(&held.slot, &self.file, &self.folder),
            &merged,
            &self.present,
            &now,
        );
        keep_base(&held.slot, &self.file, &self.folder, &base);
        let was = was.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        Ok(Some(Box::new(PutBack {
            was,
            again: self.clone(),
        })))
    }
}

/// The inverse of [`WriteNotes`]: the notes file put back as the step
/// found it (`was`; `None`, there was none), where it is still as the
/// step left it. The base stays: the files' notes here go back with the
/// plan, and the next sync finds both sides as they were.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct PutBack {
    pub was: Option<String>,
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
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        match bytes_of(&self.again.file) {
            Ok(now) if now.as_deref() == Some(self.again.text.as_bytes()) => {
                StepStatus::Pending { reversible: true }
            }
            Ok(now) if now.as_deref() == self.was.as_deref().map(str::as_bytes) => {
                StepStatus::AlreadyDone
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
        match &self.was {
            Some(text) => skwir_core::notes::raw::replace(&self.again.file, text.as_bytes())?,
            None => match std::fs::remove_file(&self.again.file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            },
        }
        let mut again = self.again.clone();
        again.read = self.was.as_deref().map(|was| hash(was.as_bytes()));
        Ok(Some(Box::new(again)))
    }
}
