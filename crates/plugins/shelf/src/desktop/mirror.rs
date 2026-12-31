//! What the desktop's shelf held when it was last read, beside what
//! Skwir's holds: the difference is what is still to be told, either way.
//!
//! No list of changes is kept. A file taken off here is an item the
//! desktop holds with nothing here for it ([`State::asked`]); one renamed
//! here, an item whose path is no longer its row's; one shelved here, a
//! row the desktop holds nothing for. What is read of the desktop is laid
//! over both under the shelf's one lock ([`State::merge`]), after which
//! nothing differs but what the user did meanwhile: a change taken from
//! one side is never told back to it, and what a program that ended or
//! hung was not told is still there to tell the next one.

use std::collections::{HashMap, HashSet};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use skwir_core::entry::{Entry, EntryId};
use skwir_core::fs::Tickets;
use skwir_core::location::ListingEvent;
use skwir_core::op::Follow;

use crate::{ShelfItem, State};

/// The desktop's items, by its ids for them, as last read.
#[derive(Default)]
pub(crate) struct Mirror {
    held: HashMap<u64, Held>,
    /// The desktop's items each of Skwir's is, by its place: several where
    /// the desktop holds one file twice.
    of_place: HashMap<u64, Vec<u64>>,
    /// The places of what the desktop was given and did not take: Skwir's
    /// alone, not given again to the same desktop.
    refused: HashSet<u64>,
    /// Where a plan put what is not shown (then [`At::Missing`]), by the
    /// desktop's ids: still to be told.
    away: HashMap<u64, PathBuf>,
}

struct Held {
    path: PathBuf,
    at: At,
}

/// What Skwir has for an item of the desktop's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    /// The item shelved at this place. None there any more: the user took
    /// it off, which is still to be told.
    Place(u64),
    /// Being looked at, to be shelved as what it is.
    Read,
    /// Nothing is there (a drive unplugged, a file another program took),
    /// or an entry shelved here by another path (through a linked folder):
    /// not shown, and left to the desktop, which holds what is away.
    Missing,
}

/// A place nothing is ever shelved at.
const NOWHERE: u64 = u64::MAX;

/// Whether the interface has a URI for `path`: a file's, never the root's.
/// One refused has all it is told with refused.
fn has_uri(path: &Path) -> bool {
    path.is_absolute()
        && path.parent().is_some()
        && !path
            .as_os_str()
            .as_bytes()
            .split(|&byte| byte == b'/')
            .any(|part| part == b"." || part == b"..")
}

/// What the desktop is still to be told.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Asked {
    /// Shelved here, each with its place.
    pub(super) added: Vec<(PathBuf, u64)>,
    /// Taken off here, by the desktop's ids.
    pub(super) off: Vec<u64>,
    /// Renamed or moved here: the desktop's id, its path there, and here.
    pub(super) moved: Vec<(u64, PathBuf, PathBuf)>,
    /// Whether the desktop answered all of it: what it then still holds
    /// otherwise, it means to.
    pub(super) answered: bool,
}

impl Asked {
    pub(super) fn is_empty(&self) -> bool {
        self.added.is_empty() && self.off.is_empty() && self.moved.is_empty()
    }
}

impl Mirror {
    /// How many items of the desktop's are known, none still looked at.
    #[cfg(test)]
    pub(super) fn looked(&self) -> Option<usize> {
        let looked = !self.held.values().any(|held| held.at == At::Read);
        looked.then_some(self.held.len())
    }

    fn link(&mut self, place: u64, id: u64) {
        self.of_place.entry(place).or_default().push(id);
    }

    fn unlink(&mut self, place: u64, id: u64) {
        if let Some(ids) = self.of_place.get_mut(&place) {
            ids.retain(|&held| held != id);
            if ids.is_empty() {
                self.of_place.remove(&place);
            }
        }
    }

    /// What a read found gone from `place` is missing, not taken off.
    fn missing(&mut self, place: u64) {
        for id in self.of_place.remove(&place).unwrap_or_default() {
            if let Some(held) = self.held.get_mut(&id) {
                held.at = At::Missing;
            }
        }
    }
}

impl State {
    /// Take off `ids`, whose files a read found gone. Not the user's
    /// doing: the desktop keeps them, as its drive may come back.
    pub(crate) fn lose(&mut self, ids: &[EntryId]) {
        for id in ids {
            if let Some(place) = self.items.place_of(*id) {
                self.mirror.missing(place);
            }
        }
        self.forget(ids);
    }

    /// What is not shown, for want of its file or as it is still looked
    /// at, followed through a plan's changes as the rows are: trashed or
    /// deleted, it is taken off; put elsewhere, the desktop is told, and it
    /// is looked at there once that is what the desktop says. Returns what
    /// is back where the desktop has it, to be looked at now.
    pub(crate) fn follow_missing(&mut self, follow: &Follow<'_>) -> Vec<(u64, PathBuf)> {
        let Mirror { held, away, .. } = &mut self.mirror;
        let mut back = Vec::new();
        for (&id, held) in held {
            if matches!(held.at, At::Place(_)) {
                continue;
            }
            let was = away.get(&id).unwrap_or(&held.path);
            match follow.through(was).at {
                None => {
                    away.remove(&id);
                    held.at = At::Place(NOWHERE);
                }
                Some(at) if at == held.path => {
                    if away.remove(&id).is_some() {
                        held.at = At::Read;
                        back.push((id, at));
                    }
                }
                Some(at) if at != *was => {
                    away.insert(id, at);
                    // What a look under way finds is of the name it had.
                    held.at = At::Missing;
                }
                Some(_) => {}
            }
        }
        back
    }

    /// `ids` are under other names now: one the desktop did not take under
    /// the last is told again.
    pub(crate) fn renamed(&mut self, ids: impl IntoIterator<Item = EntryId>) {
        for id in ids {
            if let Some(place) = self.items.place_of(id) {
                self.mirror.refused.remove(&place);
            }
        }
    }

    /// Nothing of the desktop's shelf is known any more; what is on
    /// Skwir's stays there.
    pub(super) fn let_go(&mut self) {
        self.mirror = Mirror::default();
    }

    /// What the desktop is still to be told: how what it held when last
    /// read differs from what is shelved here now.
    pub(super) fn asked(&self) -> Asked {
        let mut asked = Asked::default();
        for (&id, held) in &self.mirror.held {
            let At::Place(place) = held.at else { continue };
            match self.items.at_place(place) {
                None => asked.off.push(id),
                Some(slot) if slot.item.path != held.path && has_uri(&slot.item.path) => {
                    asked
                        .moved
                        .push((id, held.path.clone(), slot.item.path.clone()));
                }
                Some(_) => {}
            }
        }
        asked
            .moved
            .extend(self.mirror.away.iter().filter_map(|(id, at)| {
                let held = self.mirror.held.get(id)?;
                (held.at == At::Missing).then(|| (*id, held.path.clone(), at.clone()))
            }));
        asked.off.sort_unstable();
        asked.moved.sort_unstable();
        asked.added = self
            .items
            .places()
            .filter(|(place, slot)| {
                !self.mirror.of_place.contains_key(place)
                    && !self.mirror.refused.contains(place)
                    && has_uri(&slot.item.path)
            })
            .map(|(place, slot)| (slot.item.path.clone(), place))
            .collect();
        asked
    }

    /// Lay what the desktop holds now, `said`, over the shelf. `asked` is
    /// what it was asked before it said so. `known`: it is the program
    /// last read, whose items gone from it were taken off; another's (the
    /// desktop started again, its shelf turned on again) are two shelves
    /// joined, losing nothing of either.
    ///
    /// Returns what is new there, to be looked at ([`State::found`]), and
    /// the rows whose file the desktop says is elsewhere, to be read again
    /// there.
    pub(super) fn merge(
        &mut self,
        said: Vec<(u64, PathBuf)>,
        asked: &Asked,
        known: bool,
        tickets: &Tickets,
    ) -> Merged {
        let added: HashMap<&Path, u64> = asked
            .added
            .iter()
            .map(|(path, place)| (path.as_path(), *place))
            .collect();
        let off: HashSet<u64> = asked.off.iter().copied().collect();
        let moved: HashMap<u64, &Path> = asked
            .moved
            .iter()
            .map(|(id, _, to)| (*id, to.as_path()))
            .collect();
        let mut merged = Merged::default();
        let mut before = std::mem::take(&mut self.mirror.held);
        let mut held = HashMap::with_capacity(said.len());
        if !known {
            self.mirror.refused.clear();
        }
        // By path only where the desktop holds what no row is known for.
        let mut by_path: Option<HashMap<PathBuf, u64>> = None;
        let mut place_at = |items: &crate::Items, path: &Path| {
            by_path
                .get_or_insert_with(|| {
                    items
                        .places()
                        .map(|(place, slot)| (slot.item.path.clone(), place))
                        .collect()
                })
                .get(path)
                .copied()
        };
        let mut elsewhere = Vec::new();
        for (id, path) in said {
            // An id is the program's own: another's may be another item's.
            let was = match before.remove(&id) {
                Some(was) if known || was.path == path => Some(was),
                Some(was) => {
                    if let At::Place(place) = was.at {
                        self.mirror.unlink(place, id);
                    }
                    None
                }
                None => None,
            };
            let reading = matches!(&was, Some(w) if w.at == At::Read && w.path == path);
            let at = match was {
                Some(Held {
                    at: At::Place(place),
                    path: was,
                }) => match self.items.at_place(place) {
                    // Taken off here, and kept there though it was asked:
                    // it is on the shelf.
                    None if asked.answered && off.contains(&id) => {
                        self.mirror.unlink(place, id);
                        At::Read
                    }
                    None => At::Place(place),
                    Some(slot) if was == path => {
                        if asked.answered
                            && slot.item.path != path
                            && moved.get(&id) == Some(&slot.item.path.as_path())
                        {
                            // It does not follow files: the old name off,
                            // the new one on.
                            self.mirror.unlink(place, id);
                            At::Place(NOWHERE)
                        } else {
                            At::Place(place)
                        }
                    }
                    Some(slot) => {
                        // Moved there; what was moved here since is told.
                        if slot.item.path == was {
                            elsewhere.push((place, path.clone()));
                        }
                        At::Place(place)
                    }
                },
                Some(Held { at, path: was }) => match place_at(&self.items, &path) {
                    Some(place) => {
                        self.mirror.link(place, id);
                        At::Place(place)
                    }
                    None if was == path => at,
                    None => At::Read,
                },
                // What was shelved here is its row's, wherever that is
                // now, or taken off since.
                None => match added
                    .get(path.as_path())
                    .copied()
                    .or_else(|| place_at(&self.items, &path))
                {
                    Some(place) => {
                        self.mirror.link(place, id);
                        At::Place(place)
                    }
                    None => At::Read,
                },
            };
            if at == At::Read && !reading {
                merged.read.push((id, path.clone()));
            }
            held.insert(id, Held { path, at });
        }
        // Taken off there. In a program not read before, only not told yet.
        let mut lost = Vec::new();
        for (id, was) in before {
            if let At::Place(place) = was.at {
                self.mirror.unlink(place, id);
                if known
                    && !self.mirror.of_place.contains_key(&place)
                    && let Some(slot) = self.items.at_place(place)
                {
                    lost.push(slot.item.id);
                }
            }
        }
        self.mirror.held = held;
        if asked.answered {
            let mirror = &mut self.mirror;
            // Followed, or not to be: either way it was told.
            mirror
                .away
                .retain(|id, at| moved.get(id) != Some(&at.as_path()));
            for (_, place) in &asked.added {
                if !mirror.of_place.contains_key(place) {
                    mirror.refused.insert(*place);
                }
            }
        }
        let (items, mirror) = (&self.items, &mut self.mirror);
        mirror.away.retain(|id, _| mirror.held.contains_key(id));
        mirror
            .of_place
            .retain(|place, _| items.at_place(*place).is_some());
        mirror
            .refused
            .retain(|place| items.at_place(*place).is_some());
        self.forget(&lost);
        let mut renamed = Vec::new();
        for (place, path) in elsewhere {
            let Some(slot) = self.items.at_place_mut(place) else {
                continue;
            };
            renamed.extend(slot.put(&path));
            merged.moved.push((slot.item.id, path));
        }
        self.changed(merged.moved.iter().map(|(id, _)| *id), tickets);
        if !renamed.is_empty() {
            self.broadcast(&ListingEvent::Added(renamed));
        }
        merged
    }

    /// What looking at items of the desktop's found: each a row of its
    /// own, or one shelved meanwhile; nothing there, or an entry shelved
    /// here by another path, it is not shown.
    pub(super) fn found(&mut self, looked: Vec<(u64, PathBuf, Option<Entry>)>, tickets: &Tickets) {
        let mut by_path: HashMap<PathBuf, u64> = self
            .items
            .places()
            .map(|(place, slot)| (slot.item.path.clone(), place))
            .collect();
        let mut added = Vec::new();
        for (id, path, entry) in looked {
            // Gone from the desktop, or moved there, since it was asked.
            if !matches!(self.mirror.held.get(&id), Some(h) if h.at == At::Read && h.path == path) {
                continue;
            }
            let shelved = by_path.get(&path).copied();
            let place = shelved.or_else(|| {
                let entry = entry?;
                let item = ShelfItem {
                    id: entry.id,
                    path: path.clone(),
                    name: entry.name.clone(),
                    kind: entry.kind,
                };
                let place = self.items.push(item, entry.metadata.is_filled())?;
                added.push(entry);
                by_path.insert(path, place);
                Some(place)
            });
            let at = place.map_or(At::Missing, |place| {
                self.mirror.link(place, id);
                At::Place(place)
            });
            if let Some(held) = self.mirror.held.get_mut(&id) {
                held.at = at;
            }
        }
        if !added.is_empty() {
            self.changed(added.iter().map(|e| e.id), tickets);
            self.broadcast(&ListingEvent::Added(added));
            self.publish_count();
        }
    }

    /// The desktop's items whose file was not there, to be looked at again.
    pub(super) fn missing(&mut self) -> Vec<(u64, PathBuf)> {
        let mut missing = Vec::new();
        for (&id, held) in &mut self.mirror.held {
            if held.at == At::Missing {
                held.at = At::Read;
                missing.push((id, held.path.clone()));
            }
        }
        missing
    }
}

/// What a merge leaves to be read, off the shelf's lock.
#[derive(Debug, Default)]
pub(super) struct Merged {
    /// New on the desktop: its id and path.
    pub(super) read: Vec<(u64, PathBuf)>,
    /// Rows the desktop moved, where they are now.
    pub(super) moved: Vec<(EntryId, PathBuf)>,
}
