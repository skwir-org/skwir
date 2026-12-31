//! The steps a sync's plan ends with (ADR-181, 5). [`Settle`], the last:
//! what this machine knows of the files moves to what they hold now, and
//! its notes file in the shared folder says it. It takes the later of each
//! note, so it conflicts with nothing: a sync planned before another and
//! applied after it takes nothing back. [`Tell`], one before it for each
//! file whose notes went missing here though nobody removed them in Skwir:
//! only once looked over are they removed everywhere.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use serde::{Deserialize, Serialize};
use skwir_core::app::App;
use skwir_core::entry::{Entry, EntryId, EntryKind};
use skwir_core::notes::{Attributes, Named, NoteStores, Policy};
use skwir_core::op::footprint::{Footprint, Volumes};
use skwir_core::op::{Change, Operation, StepContext, StepStatus, Tenses};
use skwir_core::words;
use skwir_core::words::{Name, Words};

use crate::base::{Base, Bases, Learned, as_text};
use crate::file::{Line, Stamped, Values};
use crate::merge::{self, Refused};
use crate::place::{self, Place};
use crate::walk::{Seen, now, raters, values_of};

pub(crate) const SETTLE: &str = "settle_synced_notes";
pub(crate) const UNSETTLE: &str = "unsettle_synced_notes";
pub(crate) const TELL: &str = "tell_notes_removed";
pub(crate) const UNTELL: &str = "untell_notes_removed";

/// What a step that gives no file its notes touches: records of the
/// plugin's own (what it knows, this machine's files in the sync folder
/// `place`, which take the later of each note), in any order with
/// another's. So a sync keeps no other action waiting, and no Undo from
/// what came before it.
pub(crate) fn kept_in(place: &Path) -> Footprint {
    Footprint::default().read(place).record_in(crate::ID)
}

/// What a step needs of the plugin that is no data of its own: the stores
/// that read a file's notes again, and where bases are kept.
#[derive(Clone)]
pub(crate) struct Held {
    pub app: Weak<App>,
    pub notes: Arc<NoteStores>,
    pub bases: Bases,
}

impl Held {
    /// # Errors
    /// When the app is going.
    pub(crate) fn app(&self) -> anyhow::Result<Arc<App>> {
        let app = self.app.upgrade();
        app.ok_or_else(|| anyhow::anyhow!("notes-sync: a step without its app"))
    }
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Held")
    }
}

/// A folder synced: its record in the settings, the shared folder, and the
/// names it and this machine have there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Of {
    pub id: String,
    #[serde(with = "skwir_core::os_path")]
    pub folder: PathBuf,
    #[serde(with = "skwir_core::os_path")]
    pub place: PathBuf,
    pub name: String,
    pub machine: String,
}

impl Of {
    pub(crate) fn place(&self) -> Place<'_> {
        Place {
            dir: &self.place,
            name: &self.name,
            machine: &self.machine,
        }
    }

    /// Know what a sync found, `more` with it, then say it ([`Of::tell`]).
    pub(crate) fn learn(
        &self,
        held: &Held,
        learned: &Learned,
        more: impl FnOnce(&mut Base),
    ) -> anyhow::Result<()> {
        let told = self.tell(held, |base| {
            base.learn(learned);
            more(base);
        });
        // Known, whether or not it could be said yet.
        self.edits_told(held, learned);
        told
    }

    /// The user's edits a sync told are no more to tell.
    fn edits_told(&self, held: &Held, learned: &Learned) {
        if !learned.edits.is_empty() {
            held.bases.edited(&self.id, &self.folder, |untold| {
                crate::edits::forget(untold, &learned.edits);
            });
        }
    }

    /// Change what is known of the folder, then say it in this machine's
    /// notes file. Known first: where the file cannot be written, the next
    /// sync writes it.
    pub(crate) fn tell<T>(
        &self,
        held: &Held,
        change: impl FnOnce(&mut Base) -> T,
    ) -> anyhow::Result<T> {
        let (out, base) = held.bases.change(&self.id, &self.folder, change);
        self.place().write(&base.lines)?;
        if base.place.as_ref() != Some(&self.place) {
            let place = Some(self.place.clone());
            held.bases
                .change(&self.id, &self.folder, |base| base.place = place);
        }
        Ok(out)
    }

    /// Whether the shared folder can be written in, or made.
    fn check(&self) -> StepStatus {
        if self.place.is_dir() || self.place.parent().is_some_and(Path::is_dir) {
            StepStatus::Pending { reversible: true }
        } else {
            StepStatus::Conflict {
                reason: Words::of_error(place::gone(&self.place)),
            }
        }
    }
}

pub(crate) fn plugin(held: Option<&Held>) -> anyhow::Result<&Held> {
    held.ok_or_else(|| anyhow::anyhow!("notes-sync: a step without its plugin"))
}

/// A file here whose notes a step of the plan changes: its path as the
/// notes files name it, where it is, and what it held as the plan was
/// made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Changed {
    pub key: String,
    #[serde(with = "skwir_core::os_path")]
    pub path: PathBuf,
    pub had: Values,
}

/// Know what the sync found, and what each file it gave notes holds now;
/// say it in this machine's notes file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Settle {
    pub of: Of,
    /// The run of the sync, which its [`Tell`]s name.
    pub run: u64,
    /// What the files here already hold as merged.
    pub learned: Learned,
    /// The files whose notes a step before this one changes: read again,
    /// what they hold of `told` is known.
    pub changed: Vec<Changed>,
    /// What the steps before give them.
    #[serde(with = "as_text")]
    pub told: BTreeMap<String, Line>,
    pub policy: Policy,
    #[serde(skip)]
    pub held: Option<Held>,
}

/// A file's notes, read again.
struct Again {
    now: Values,
    raters: Vec<&'static str>,
    seen: Seen,
}

impl skwir_core::op::Kind for Settle {
    const KIND: &'static str = SETTLE;
}

impl Settle {
    /// The notes of `changed` here now, read again in a batch a folder.
    fn read_again(&self, stores: &NoteStores) -> HashMap<String, Again> {
        let mut by_folder: HashMap<&Path, Vec<&Changed>> = HashMap::new();
        for changed in &self.changed {
            if let Some(parent) = changed.path.parent() {
                by_folder.entry(parent).or_default().push(changed);
            }
        }
        let mut now = HashMap::new();
        for (folder, changed) in by_folder {
            let Ok(dir) = skwir_core::fs::Dir::open(folder) else {
                continue;
            };
            let entries: Vec<(&Changed, Entry)> = changed
                .into_iter()
                .filter_map(|changed| {
                    let name = changed.path.file_name()?.to_owned();
                    let mut entry = Entry::new(EntryId::UNKNOWN, name, EntryKind::File);
                    skwir_core::fs::stat_entry(&dir, &mut entry).then_some((changed, entry))
                })
                .collect();
            let named: Vec<Named<'_>> = entries
                .iter()
                .map(|(_, e)| {
                    let folder = e.kind == EntryKind::Directory;
                    (e.name.as_os_str(), Some(e.id), folder)
                })
                .collect();
            let read = stores.read(folder, &named, &self.policy, None);
            for ((changed, entry), read) in entries.iter().zip(read) {
                if read.attributes != Attributes::Unread {
                    let seen = Seen::of(&changed.path, entry, read.attributes, &self.policy);
                    let again = Again {
                        now: values_of(&read.notes),
                        raters: raters(&read),
                        seen,
                    };
                    now.insert(changed.key.clone(), again);
                }
            }
        }
        now
    }
}

impl skwir_core::op::Effect for Settle {
    fn footprint(&self, _: &Volumes) -> Option<Footprint> {
        Some(kept_in(&self.of.place))
    }
    fn describe(&self) -> Change {
        let folder = || Name(self.of.name.clone());
        Change::Metadata {
            path: self.of.place().own(),
            field: "notes-sync.file".into(),
            words: Some(Tenses {
                will: words!(
                    notes_sync_settle_will =
                        "share the notes of { $folder } with your other machines",
                    folder = folder(),
                    note = "The last step of a sync's plan, in its review: this machine's notes file in the sync folder is written. Begins in lower case. folder: the synced folder's name."
                ),
                did: words!(
                    notes_sync_settle_did =
                        "shared the notes of { $folder } with your other machines",
                    folder = folder(),
                    note = "What a step did, said once its plan ran. Begins in lower case."
                ),
                already: None,
            }),
        }
    }
    fn held(&self) -> usize {
        // A line of either is some hundred bytes.
        (self.learned.lines.len() + self.told.len()) * 200
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        self.of.check()
    }
    fn apply(&self, _ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let held = plugin(self.held.as_ref())?;
        let read = self.read_again(&held.notes);
        let removed = held.bases.told.lock().remove(&self.run);
        let removed = removed.unwrap_or_default();
        let mut learned = self.learned.clone();
        let was = self.of.tell(held, |base| {
            let mut was = Known::default();
            let changed = self.changed.iter().map(|changed| &changed.key);
            for key in changed.chain(removed.keys()) {
                if let Some(line) = base.lines.get(key) {
                    was.lines.insert(key.clone(), line.clone());
                }
                if let Some(seen) = base.seen.get(key) {
                    was.seen.insert(key.clone(), seen.clone());
                }
            }
            let never = Line::default();
            let mut given = Vec::new();
            for Changed { key, had, .. } in &self.changed {
                let told = self.told.get(key).unwrap_or(&never);
                let Some(Again { now, raters, seen }) = read.get(key) else {
                    continue;
                };
                let known = learned.lines.remove(key);
                let known = known.or_else(|| base.lines.get(key).cloned());
                let known = known.unwrap_or_default();
                let now = &merge::as_told(now, [told.rating.value, known.rating.value], |rating| {
                    held.notes.rating_read(raters, rating)
                });
                let known = merge::moved(&known, told, now);
                learned.know(key, known, now, seen);
                if merge::holds(now, told) {
                    base.refused.remove(key);
                    given.push(key.clone());
                } else {
                    // Left out of the review, or its step failed.
                    let (line, here) = (told.clone(), had.clone());
                    base.refused.insert(key.clone(), Refused { line, here });
                }
            }
            base.learn(&learned);
            base.given.extend(given);
            for (key, line) in &removed {
                base.lines
                    .entry(key.clone())
                    .or_default()
                    .take(line.clone());
            }
            was
        });
        self.of.edits_told(held, &self.learned);
        let was = was?;
        Ok(Some(Box::new(Unsettle {
            was,
            removed,
            again: self.clone(),
        })))
    }
}

/// What was known of some files.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Known {
    #[serde(with = "as_text")]
    pub lines: BTreeMap<String, Line>,
    pub seen: BTreeMap<String, Seen>,
}

/// The inverse of [`Settle`]: the files' notes here go back with the plan,
/// and are kept so. Not a change made here, told to the other machines:
/// what they said was refused, until either side says something new. What
/// this machine told them stays told, but for the notes its [`Tell`]s
/// removed there: they are given back, as a change made now.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Unsettle {
    pub was: Known,
    #[serde(with = "as_text")]
    pub removed: BTreeMap<String, Line>,
    pub again: Settle,
}

impl skwir_core::op::Kind for Unsettle {
    const KIND: &'static str = UNSETTLE;
}

impl skwir_core::op::Effect for Unsettle {
    fn footprint(&self, _: &Volumes) -> Option<Footprint> {
        Some(kept_in(&self.again.of.place))
    }
    fn describe(&self) -> Change {
        let folder = || Name(self.again.of.name.clone());
        Change::Metadata {
            path: self.again.of.place().own(),
            field: "notes-sync.file".into(),
            words: Some(Tenses {
                will: words!(
                    notes_sync_unsettle_will = "keep the notes of { $folder } as they were here",
                    folder = folder(),
                    note = "A step undoing a sync: what the other machines said is not given to this machine's files again by itself. Begins in lower case. folder: the synced folder's name."
                ),
                did: words!(
                    notes_sync_unsettle_did = "kept the notes of { $folder } as they were here",
                    folder = folder(),
                    note =
                        "What a step undoing a sync did, said once it ran. Begins in lower case."
                ),
                already: None,
            }),
        }
    }
    fn held(&self) -> usize {
        self.was.lines.len() * 200 + skwir_core::op::Effect::held(&self.again)
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        if self.removed.is_empty() {
            StepStatus::Pending { reversible: true }
        } else {
            self.again.of.check()
        }
    }
    fn apply(&self, _ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let Settle { of, told, .. } = &self.again;
        let held = plugin(self.again.held.as_ref())?;
        let back = |base: &mut Base| {
            for Changed { key, had, .. } in &self.again.changed {
                let Some(told) = told.get(key) else { continue };
                // Something newer was said of it since.
                if (base.lines.get(key)).is_some_and(|known| merge::is_later(known, told)) {
                    continue;
                }
                put_back(&mut base.lines, key, self.was.lines.get(key));
                put_back(&mut base.seen, key, self.was.seen.get(key));
                base.offered.remove(key);
                let (line, here) = (told.clone(), had.clone());
                base.refused.insert(key.clone(), Refused { line, here });
            }
            for (key, removed) in &self.removed {
                if let Some(was) = self.was.lines.get(key) {
                    give_back(base.lines.entry(key.clone()).or_default(), was, removed);
                }
            }
        };
        if self.removed.is_empty() {
            held.bases.change(&of.id, &of.folder, back);
        } else {
            of.tell(held, back)?;
        }
        Ok(Some(Box::new(self.again.clone())))
    }
}

/// `known` with the notes `removed` names as they were (`was`), a change
/// made now.
fn give_back(known: &mut Line, was: &Line, removed: &Line) {
    let at = now();
    for tag in removed.tags.keys() {
        if let Some(was) = was.tags.get(tag) {
            let known = known.tags.entry(tag.clone()).or_insert_with(|| was.clone());
            known.given = Stamped::changed(was.given.value, at, known.given.at);
        }
    }
    if removed.rating.at > 0 {
        known.rating = Stamped::changed(was.rating.value, at, known.rating.at);
    }
    if removed.comment.at > 0 {
        known.comment = Stamped::changed(was.comment.value.clone(), at, known.comment.at);
    }
}

fn put_back<T: Clone>(all: &mut BTreeMap<String, T>, key: &str, was: Option<&T>) {
    match was {
        Some(was) => {
            all.insert(key.to_owned(), was.clone());
        }
        None => {
            all.remove(key);
        }
    }
}

/// Tell every machine that notes missing here are removed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Tell {
    pub of: Of,
    pub run: u64,
    #[serde(with = "skwir_core::os_path")]
    pub path: PathBuf,
    /// The file's line, saying those removed alone.
    #[serde(with = "as_text")]
    pub removed: BTreeMap<String, Line>,
    #[serde(skip)]
    pub held: Option<Held>,
}

impl skwir_core::op::Kind for Tell {
    const KIND: &'static str = TELL;
}

impl skwir_core::op::Effect for Tell {
    fn footprint(&self, _: &Volumes) -> Option<Footprint> {
        Some(kept_in(&self.of.place))
    }
    fn describe(&self) -> Change {
        let name = || Name::of(&self.path);
        let mut tags: Vec<&String> = Vec::new();
        let mut others = false;
        for line in self.removed.values() {
            tags.extend(line.tags.values().map(|tag| &tag.name));
            others |= line.rating.at > 0 || line.comment.at > 0;
        }
        let list = || words::List::and(tags.iter().map(|tag| Name((*tag).clone())));
        let words = if others {
            Tenses {
                will: words!(
                    notes_sync_tell_will =
                        "remove the notes { $name } has no more from your other machines",
                    name = name(),
                    note = "A step of a sync, in its review: a file's rating, comment or tags are gone here, removed outside Skwir: they would be removed on the other machines too. Begins in lower case. name: the file's name."
                ),
                did: words!(
                    notes_sync_tell_did =
                        "removed the notes { $name } has no more from your other machines",
                    name = name(),
                    note =
                        "What a step of a sync did, said once its plan ran. Begins in lower case."
                ),
                already: None,
            }
        } else {
            Tenses {
                will: words!(
                    notes_sync_tell_tags_will =
                        "take { $tags } off { $name } on your other machines too",
                    tags = list(),
                    name = name(),
                    note = "A step of a sync, in its review: tags are gone from a file here, removed outside Skwir: they would be removed on the other machines too. Begins in lower case. tags: their names, as a list; name: the file's."
                ),
                did: words!(
                    notes_sync_tell_tags_did =
                        "took { $tags } off { $name } on your other machines too",
                    tags = list(),
                    name = name(),
                    note =
                        "What a step of a sync did, said once its plan ran. Begins in lower case."
                ),
                already: None,
            }
        };
        Change::Metadata {
            path: self.path.clone(),
            field: "notes-sync.removed".into(),
            words: Some(words),
        }
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        self.of.check()
    }
    fn apply(&self, _ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let held = plugin(self.held.as_ref())?;
        let mut told = held.bases.told.lock();
        let told = told.entry(self.run).or_default();
        for (key, line) in &self.removed {
            told.entry(key.clone()).or_default().take(line.clone());
        }
        let again = self.clone();
        Ok(Some(Box::new(Untell { again })))
    }
}

/// The inverse of [`Tell`], which says what [`Unsettle`] did for its file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Untell {
    pub again: Tell,
}

impl skwir_core::op::Kind for Untell {
    const KIND: &'static str = UNTELL;
}

impl skwir_core::op::Effect for Untell {
    fn footprint(&self, _: &Volumes) -> Option<Footprint> {
        Some(kept_in(&self.again.of.place))
    }
    fn describe(&self) -> Change {
        let name = || Name::of(&self.again.path);
        Change::Metadata {
            path: self.again.path.clone(),
            field: "notes-sync.removed".into(),
            words: Some(Tenses {
                will: words!(
                    notes_sync_untell_will = "give { $name } its notes back on your other machines",
                    name = name(),
                    note = "A step undoing a sync that removed a file's notes on the other machines. Begins in lower case. name: the file's name."
                ),
                did: words!(
                    notes_sync_untell_did = "gave { $name } its notes back on your other machines",
                    name = name(),
                    note =
                        "What a step undoing a sync did, said once it ran. Begins in lower case."
                ),
                already: None,
            }),
        }
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        StepStatus::Pending { reversible: true }
    }
    fn apply(&self, _ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        Ok(Some(Box::new(self.again.clone())))
    }
}
