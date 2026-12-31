//! What this machine last knew of a folder's notes (ADR-181, 4): each
//! file's line, which file it was, and what was offered it. Kept in
//! Skwir's cache: without it a folder is synced as the first time, its own
//! notes file still saying what is known.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use skwir_core::cache::CacheSlot;

use crate::edits::Untold;
use crate::file::{self, Line, NotesFile, Values};
use crate::merge::{self, Refused};
use crate::turn::Turn;
use crate::walk::Seen;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Base {
    pub lines: BTreeMap<String, Line>,
    pub seen: BTreeMap<String, Seen>,
    /// The notes files' lines that plans made since would give files here,
    /// each until the base knows as much: a plan may stop once it gave
    /// some ([`merge::given`]), and be applied after another was made.
    pub offered: BTreeMap<String, Vec<Line>>,
    /// What files here were offered and do not hold ([`Refused`]).
    pub refused: BTreeMap<String, Refused>,
    /// When the last sync that looked at every file began, in milliseconds
    /// since 1970; 0 for never.
    pub synced: u64,
    /// The folders it listed.
    pub folders: BTreeSet<String>,
    /// Files whose notes went missing here, removed by nobody Skwir knows
    /// of, that a sync nobody looked over left waiting.
    pub waiting: BTreeSet<String>,
    /// Files whose notes could not be read, asked again each time.
    pub unread: BTreeSet<String>,
    /// Files whose notes a sync gave last: said of their names, by machines
    /// where another file may have that name by now.
    pub given: BTreeSet<String>,
    /// The shared folder this machine's notes file was last written in.
    pub place: Option<PathBuf>,
}

/// What a sync found, to be known once it is done.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Learned {
    /// Each file's line, as a notes file writes them.
    #[serde(with = "as_text")]
    pub lines: BTreeMap<String, Line>,
    pub seen: BTreeMap<String, Seen>,
    /// When the sync began, where it looked at every file; else 0.
    pub synced: u64,
    /// The folders it then listed.
    pub folders: BTreeSet<String>,
    /// What it left ([`Base::waiting`], [`Base::unread`]).
    pub left: Option<Waiting>,
    /// The files known under another name before, by the present one: what
    /// they refused goes with them.
    #[serde(default)]
    pub moved: BTreeMap<String, String>,
    /// The files changed here since, their notes no more those given.
    #[serde(default)]
    pub ours: BTreeSet<String>,
    /// The user's edits it told ([`crate::edits`]): each file's, until a
    /// time.
    #[serde(default)]
    pub edits: BTreeMap<String, u64>,
}

/// The files a sync left, to be asked again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Waiting {
    pub waiting: BTreeSet<String>,
    pub unread: BTreeSet<String>,
}

impl Learned {
    /// `known` is known of the file `key`, seen as `seen`, which holds
    /// `now`. Which file it is, once its notes are as known: until then,
    /// what it lacks may still be what it lost, and what it has beside an
    /// old copy's.
    pub(crate) fn know(&mut self, key: &str, known: Line, now: &Values, seen: &Seen) {
        if known.is_empty() {
            return;
        }
        if merge::holds(now, &known) {
            self.seen.insert(key.to_owned(), seen.clone());
        }
        self.lines.insert(key.to_owned(), known);
    }
}

/// Lines kept in data as the text of a notes file.
pub(crate) mod as_text {
    use super::{BTreeMap, Deserialize, Line, NotesFile, file};
    use serde::{Deserializer, Serializer};

    pub(crate) fn serialize<S: Serializer>(
        lines: &BTreeMap<String, Line>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&super::text(lines))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<String, Line>, D::Error> {
        let text = String::deserialize(deserializer)?;
        let file: NotesFile = file::parse(text.as_bytes())
            .map_err(|wrong| serde::de::Error::custom(wrong.english()))?;
        Ok(file.lines)
    }
}

fn text(lines: &BTreeMap<String, Line>) -> String {
    file::write(&NotesFile {
        lines: lines.clone(),
        ..NotesFile::default()
    })
}

/// A [`Base`] as the cache keeps it.
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    #[serde(with = "as_text")]
    lines: BTreeMap<String, Line>,
    /// A file's first line offered in the first, its second in the second.
    offered: Vec<String>,
    #[serde(with = "as_text")]
    refused: BTreeMap<String, Line>,
    refused_here: BTreeMap<String, Values>,
    seen: BTreeMap<String, Seen>,
    synced: u64,
    #[serde(default)]
    folders: BTreeSet<String>,
    #[serde(default)]
    left: Waiting,
    #[serde(default)]
    given: BTreeSet<String>,
    #[serde(with = "skwir_core::os_path::opt")]
    place: Option<PathBuf>,
}

impl Base {
    /// What a sync found is known: the later of each note, so that one
    /// planned before another and applied after it takes nothing back.
    pub(crate) fn learn(&mut self, learned: &Learned) {
        let took = |(to, from)| Some((String::clone(to), self.refused.remove(from)?));
        let moved: Vec<(String, Refused)> = learned.moved.iter().filter_map(took).collect();
        self.refused.extend(moved);
        for (key, from) in &learned.moved {
            self.given.remove(from);
            self.given.remove(key);
        }
        self.given.retain(|key| !learned.ours.contains(key));
        for (key, line) in &learned.lines {
            let known = self.lines.entry(key.clone()).or_default();
            known.take(line.clone());
            if let Some(offered) = self.offered.get_mut(key) {
                offered.retain(|line| merge::is_later(line, known));
                if offered.is_empty() {
                    self.offered.remove(key);
                }
            }
        }
        self.seen.extend(learned.seen.clone());
        // One later than now is a clock's since set right.
        let ahead = learned.synced > 0 && self.synced > crate::walk::now();
        if learned.synced > self.synced || ahead {
            self.synced = learned.synced;
            self.folders.clone_from(&learned.folders);
        }
        if let Some(left) = &learned.left {
            self.waiting.clone_from(&left.waiting);
            self.unread.clone_from(&left.unread);
        }
    }

    /// A plan is made that would give the file `key` what the notes files'
    /// line `line` says.
    pub(crate) fn offer(&mut self, key: &str, line: &Line) {
        let offered = self.offered.entry(key.to_owned()).or_default();
        if !offered.contains(line) {
            offered.push(line.clone());
        }
    }

    fn to_kept(&self) -> Kept {
        let most = self.offered.values().map(Vec::len).max().unwrap_or(0);
        let offered = (0..most).map(|at| {
            let lines = self.offered.iter();
            let lines =
                lines.filter_map(|(key, lines)| Some((key.clone(), lines.get(at)?.clone())));
            text(&lines.collect())
        });
        let refused = self.refused.iter();
        let (lines, here) = refused
            .map(|(key, r)| ((key.clone(), r.line.clone()), (key.clone(), r.here.clone())))
            .unzip();
        Kept {
            lines: self.lines.clone(),
            offered: offered.collect(),
            refused: lines,
            refused_here: here,
            seen: self.seen.clone(),
            synced: self.synced,
            folders: self.folders.clone(),
            left: Waiting {
                waiting: self.waiting.clone(),
                unread: self.unread.clone(),
            },
            given: self.given.clone(),
            place: self.place.clone(),
        }
    }

    fn from_kept(kept: Kept) -> Option<Base> {
        let mut offered: BTreeMap<String, Vec<Line>> = BTreeMap::new();
        for lines in &kept.offered {
            for (key, line) in file::parse(lines.as_bytes()).ok()?.lines {
                offered.entry(key).or_default().push(line);
            }
        }
        let mut here = kept.refused_here;
        let refused = kept.refused.into_iter().filter_map(|(key, line)| {
            let here = here.remove(&key)?;
            Some((key, Refused { line, here }))
        });
        Some(Base {
            refused: refused.collect(),
            lines: kept.lines,
            offered,
            seen: kept.seen,
            synced: kept.synced,
            folders: kept.folders,
            waiting: kept.left.waiting,
            unread: kept.left.unread,
            given: kept.given,
            place: kept.place,
        })
    }
}

/// The removals the steps of a plan told so far, by its run, until its
/// last step writes them all at once: a base kept for each of ten thousand
/// files would be written whole as often.
type Told = HashMap<u64, BTreeMap<String, Line>>;

/// Where the bases are kept, and what holds them while one is changed: a
/// sync and a plan's step may each be learning.
#[derive(Clone)]
pub(crate) struct Bases {
    pub slot: CacheSlot,
    pub changing: Arc<Mutex<()>>,
    pub told: Arc<Mutex<Told>>,
}

impl Bases {
    pub(crate) fn new(slot: CacheSlot) -> Self {
        Bases {
            slot,
            changing: Arc::default(),
            told: Arc::default(),
        }
    }

    /// By the settings' record (one removed and added again starts anew)
    /// and its folder.
    fn key(id: &str, folder: &Path) -> Vec<u8> {
        [
            b"base",
            id.as_bytes(),
            folder.as_os_str().as_encoded_bytes(),
        ]
        .join(&0)
    }

    /// The base of `folder`, empty where none is known (never synced, or
    /// the cache deleted). On a worker, in the folder's lane.
    pub(crate) fn get(&self, id: &str, folder: &Path) -> Base {
        let bytes = self.slot.of(folder).get(&Self::key(id, folder));
        bytes
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .and_then(Base::from_kept)
            .unwrap_or_default()
    }

    /// What the user's edits made of the notes of `folder`'s files, that no
    /// sync told yet.
    pub(crate) fn edits(&self, id: &str, folder: &Path) -> Untold {
        let bytes = self.slot.of(folder).get(&Self::edits_key(id, folder));
        let kept = bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        kept.unwrap_or_default()
    }

    fn edits_key(id: &str, folder: &Path) -> Vec<u8> {
        [b"edits\0".as_slice(), &Self::key(id, folder)].concat()
    }

    /// Change those of `folder`, and keep them where that changed them.
    pub(crate) fn edited(&self, id: &str, folder: &Path, change: impl FnOnce(&mut Untold)) {
        let _changing = self.changing.lock();
        let _turn = Turn::wait("base", Duration::from_secs(10), None);
        let was = self.edits(id, folder);
        let mut edits = was.clone();
        change(&mut edits);
        if edits == was {
            return;
        }
        let (slot, key) = (self.slot.of(folder), Self::edits_key(id, folder));
        let kept = if edits.is_empty() {
            slot.remove(&key)
        } else {
            slot.put(&key, &serde_json::to_vec(&edits).unwrap_or_default())
        };
        if let Err(error) = kept {
            tracing::warn!(%error, "notes-sync: what was edited in a folder was not kept");
        }
    }

    /// What is known of the tags' choices shared in `place`; `None` where
    /// they never were.
    pub(crate) fn tags(&self, place: &Path) -> Option<crate::tags::Known> {
        let bytes = self.slot.of(place).get(&Self::key("tags", place))?;
        serde_json::from_slice(&bytes).ok()
    }

    pub(crate) fn know_tags(&self, place: &Path, known: &crate::tags::Known) {
        let bytes = serde_json::to_vec(known).unwrap_or_default();
        let kept = self.slot.of(place).put(&Self::key("tags", place), &bytes);
        if let Err(error) = kept {
            tracing::warn!(%error, "notes-sync: what is known of the tags' choices was not kept");
        }
    }

    /// Change the base of `folder`, and keep it where that changed it.
    pub(crate) fn change<T>(
        &self,
        id: &str,
        folder: &Path,
        change: impl FnOnce(&mut Base) -> T,
    ) -> (T, Base) {
        let _changing = self.changing.lock();
        // Another Skwir of this machine keeps the same ones.
        let _turn = Turn::wait("base", Duration::from_secs(10), None);
        let was = self.get(id, folder);
        let mut base = was.clone();
        let out = change(&mut base);
        if base != was {
            let bytes = serde_json::to_vec(&base.to_kept()).unwrap_or_default();
            if let Err(error) = self.slot.of(folder).put(&Self::key(id, folder), &bytes) {
                tracing::warn!(%error, "notes-sync: what is known of a folder's notes was not kept");
            }
        }
        (out, base)
    }
}
