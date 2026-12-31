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
//!
//! Of what differs, the desktop is told only the paths it may be
//! ([`Told`]): a file on an encrypted drive is Skwir's alone, and one
//! moved into such a drive is taken off the desktop's shelf.

use std::collections::{HashMap, HashSet};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use skwir_core::entry::{Entry, EntryId};
use skwir_core::fs::Tickets;
use skwir_core::location::ListingEvent;
use skwir_core::op::Follow;

use super::service::{Became, Holds};
use super::told::Told;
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
    /// What the desktop could not look at, its drive not answering.
    late: Late,
    /// Which paths it may be told.
    pub(super) told: Told,
}

/// What is asked again later ([`State::ask_late`]), and holds back nothing
/// meanwhile.
#[derive(Default)]
struct Late {
    /// To be added, by their places.
    added: HashSet<u64>,
    /// To be followed, by the desktop's ids.
    moved: HashSet<u64>,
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
pub(super) fn has_uri(path: &Path) -> bool {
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
        let ids = self.of_place.entry(place).or_default();
        if !ids.contains(&id) {
            ids.push(id);
        }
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

    /// Nothing is known of the item `id` any more.
    fn drop_item(&mut self, id: u64) {
        self.away.remove(&id);
        if let Some(Held {
            at: At::Place(place),
            ..
        }) = self.held.remove(&id)
        {
            self.unlink(place, id);
        }
    }
}

/// What a plan's changes did to what is not shown.
pub(crate) struct FollowedMissing {
    /// Back where the desktop has it: to be looked at now.
    pub(crate) back: Vec<(u64, PathBuf)>,
    /// Something is to be told of it, or no longer.
    pub(crate) told: bool,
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
    /// is looked at there once that is what the desktop says.
    pub(crate) fn follow_missing(&mut self, follow: &Follow<'_>) -> FollowedMissing {
        let Mirror {
            held, away, late, ..
        } = &mut self.mirror;
        let (mut back, mut told) = (Vec::new(), false);
        for (&id, held) in held {
            if matches!(held.at, At::Place(_)) {
                continue;
            }
            let was = away.get(&id).unwrap_or(&held.path);
            match follow.through(was).at {
                None => {
                    away.remove(&id);
                    held.at = At::Place(NOWHERE);
                    told = true;
                }
                Some(at) if at == held.path => {
                    if away.remove(&id).is_some() {
                        told = true;
                        held.at = At::Read;
                        back.push((id, at));
                    }
                }
                Some(at) if at != *was => {
                    away.insert(id, at);
                    late.moved.remove(&id);
                    told = true;
                    // What a look under way finds is of the name it had.
                    held.at = At::Missing;
                }
                Some(_) => {}
            }
        }
        FollowedMissing { back, told }
    }

    /// `ids` are under other names now: one the desktop did not take under
    /// the last is told again.
    pub(crate) fn renamed(&mut self, ids: impl IntoIterator<Item = EntryId>) {
        for id in ids {
            if let Some(place) = self.items.place_of(id) {
                let mirror = &mut self.mirror;
                mirror.refused.remove(&place);
                mirror.late.added.remove(&place);
                for id in mirror.of_place.get(&place).into_iter().flatten() {
                    mirror.late.moved.remove(id);
                }
            }
        }
    }

    /// Nothing of the desktop's shelf is known any more; what is on
    /// Skwir's stays there.
    pub(super) fn let_go(&mut self) {
        self.mirror = Mirror::default();
    }

    /// Every path the desktop is still to be told, were it to be told all,
    /// that nobody looked at yet, with the round they are looked at in.
    pub(super) fn unlooked(&mut self) -> (u64, Vec<PathBuf>) {
        let (items, mirror) = (&self.items, &mut self.mirror);
        let Mirror {
            held,
            of_place,
            refused,
            away,
            told,
            ..
        } = mirror;
        let mut paths: HashSet<&Path> = away.values().map(PathBuf::as_path).collect();
        paths.extend(held.values().filter_map(|held| {
            let At::Place(place) = held.at else {
                return None;
            };
            let path = items.at_place(place)?.item.path.as_path();
            (path != held.path).then_some(path)
        }));
        paths.extend(
            items
                .places()
                .filter(|(place, _)| !of_place.contains_key(place) && !refused.contains(place))
                .map(|(_, slot)| slot.item.path.as_path()),
        );
        paths.retain(|path| has_uri(path));
        told.unlooked(&paths)
    }

    /// What the desktop is still to be told: how what it held when last
    /// read differs from what is shelved here now, as far as it may be
    /// told ([`Told`]) and its drives answer ([`Late`]).
    pub(super) fn asked(&self) -> Asked {
        let mirror = &self.mirror;
        let mut asked = Asked::default();
        let mut elsewhere = |id: u64, held: &Held, now: &Path| {
            if mirror.told.is_private(now) {
                asked.off.push(id);
            } else if mirror.told.may(now) && !mirror.late.moved.contains(&id) {
                asked.moved.push((id, held.path.clone(), now.to_owned()));
            }
        };
        let mut off = Vec::new();
        for (&id, held) in &mirror.held {
            let At::Place(place) = held.at else { continue };
            match self.items.at_place(place) {
                None => off.push(id),
                Some(slot) if slot.item.path != held.path => {
                    elsewhere(id, held, &slot.item.path);
                }
                Some(_) => {}
            }
        }
        for (&id, now) in &mirror.away {
            if let Some(held) = mirror.held.get(&id).filter(|held| held.at == At::Missing) {
                elsewhere(id, held, now);
            }
        }
        asked.off.append(&mut off);
        asked.off.sort_unstable();
        asked.moved.sort_unstable();
        asked.added = self
            .items
            .places()
            .filter(|(place, slot)| {
                !mirror.of_place.contains_key(place)
                    && !mirror.refused.contains(place)
                    && !mirror.late.added.contains(place)
                    && mirror.told.may(&slot.item.path)
            })
            .map(|(place, slot)| (slot.item.path.clone(), place))
            .collect();
        asked
    }

    /// `off` are about to be taken off there. One shelved here still (moved
    /// where the desktop may not be told of) is Skwir's alone from now on:
    /// gone there, were the answer lost, it is not taken off here.
    pub(super) fn taking_off(&mut self, off: &[u64]) {
        for id in off {
            if let Some(held) = self.mirror.held.get_mut(id)
                && let At::Place(place) = std::mem::replace(&mut held.at, At::Place(NOWHERE))
            {
                self.mirror.unlink(place, *id);
            }
        }
    }

    /// The desktop took `off` as it was asked: what it lists of it still,
    /// it means to have.
    pub(super) fn taken_off(&mut self, off: &[u64]) {
        for id in off {
            self.mirror.drop_item(*id);
        }
    }

    /// What became there of files moved here.
    pub(super) fn followed(&mut self, moved: &[(u64, PathBuf, PathBuf)], became: &[Became]) {
        let mirror = &mut self.mirror;
        for ((id, _, to), became) in moved.iter().zip(became) {
            if *became == Became::Unreachable {
                mirror.late.moved.insert(*id);
                continue;
            }
            // Followed, or not to be: either way it was told.
            if mirror.away.get(id) == Some(to) {
                mirror.away.remove(id);
            }
            let Some(held) = mirror.held.get_mut(id) else {
                continue;
            };
            match (became, held.at) {
                // One not shown is looked at once it is listed there.
                (_, At::Read | At::Missing) => {}
                // Where no item was, the list shows it gone or elsewhere.
                (Became::Held(_) | Became::Unheld, At::Place(_)) => held.path.clone_from(to),
                // It does not follow this one: the old name off, the new
                // one on.
                (_, At::Place(place)) => {
                    held.at = At::Place(NOWHERE);
                    mirror.unlink(place, *id);
                }
            }
        }
    }

    /// What became there of files shelved here. Returns those it took
    /// without saying as which item.
    pub(super) fn given(
        &mut self,
        added: &[(PathBuf, u64)],
        became: &[Became],
    ) -> Vec<(PathBuf, u64)> {
        let mirror = &mut self.mirror;
        let mut unnamed = Vec::new();
        for ((path, place), became) in added.iter().zip(became) {
            match *became {
                Became::Held(0) => unnamed.push((path.clone(), *place)),
                Became::Held(id) => {
                    mirror.drop_item(id);
                    let (path, at) = (path.clone(), At::Place(*place));
                    mirror.held.insert(id, Held { path, at });
                    mirror.link(*place, id);
                }
                Became::Unreachable => {
                    mirror.late.added.insert(*place);
                }
                Became::Unheld | Became::Refused => {
                    mirror.refused.insert(*place);
                }
            }
        }
        unnamed
    }

    /// Whether something waits for a drive the desktop had no answer from.
    pub(super) fn is_late(&self) -> bool {
        !self.mirror.late.added.is_empty() || !self.mirror.late.moved.is_empty()
    }

    /// Ask again of what waits for a drive.
    pub(super) fn ask_late(&mut self) {
        self.mirror.late = Late::default();
    }

    /// Lay what the desktop holds now, `holds`, over the shelf. `given` is
    /// what it was given and never answered of. `known`: it is the program
    /// last read, whose items gone from it were taken off, unless it lists
    /// only a part of them; another's (the desktop started again, its shelf
    /// turned on again) are two shelves joined, losing nothing of either.
    ///
    /// Returns what is new there, to be looked at ([`State::found`]), and
    /// the rows whose file the desktop says is elsewhere, to be read again
    /// there.
    pub(super) fn merge(
        &mut self,
        holds: Holds,
        given: &[(PathBuf, u64)],
        known: bool,
        tickets: &Tickets,
    ) -> Merged {
        let given: HashMap<&Path, u64> = given
            .iter()
            .map(|(path, place)| (path.as_path(), *place))
            .collect();
        let mut merged = Merged::default();
        let mut before = std::mem::take(&mut self.mirror.held);
        let mut held = HashMap::with_capacity(holds.items.len());
        if !known {
            self.mirror.refused.clear();
            self.mirror.late = Late::default();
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
        for (id, path) in holds.items {
            // An id is the program's own: another's may be another item's.
            let was = match before.remove(&id) {
                Some(was) if known || was.path == path => Some(was),
                Some(was) => {
                    if let At::Place(place) = was.at {
                        self.mirror.unlink(place, id);
                    }
                    self.mirror.away.remove(&id);
                    None
                }
                None => None,
            };
            let reading = matches!(&was, Some(w) if w.at == At::Read && w.path == path);
            let at = match was {
                Some(Held {
                    at: At::Place(place),
                    path: was,
                }) => {
                    // Moved there; what was moved or taken off here since is
                    // still to be told.
                    if was != path
                        && self
                            .items
                            .at_place(place)
                            .is_some_and(|slot| slot.item.path == was)
                    {
                        elsewhere.push((place, path.clone()));
                    }
                    At::Place(place)
                }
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
                None => match given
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
        // Taken off there. In a program not read before, only not told yet;
        // in a list cut short, perhaps only not listed.
        let mut lost = Vec::new();
        for (id, was) in before {
            if known && holds.cut {
                held.insert(id, was);
                continue;
            }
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
        let (items, mirror) = (&self.items, &mut self.mirror);
        let shelved = |place: &u64| items.at_place(*place).is_some();
        mirror.away.retain(|id, _| mirror.held.contains_key(id));
        mirror.late.moved.retain(|id| mirror.held.contains_key(id));
        mirror.of_place.retain(|place, _| shelved(place));
        mirror.refused.retain(shelved);
        mirror.late.added.retain(shelved);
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
        // Asked once for each drive's: of what was looked at alone.
        let mut by_path: HashMap<PathBuf, u64> = {
            let paths: HashSet<&Path> = looked.iter().map(|(_, path, _)| path.as_path()).collect();
            self.items
                .places()
                .filter(|(_, slot)| paths.contains(slot.item.path.as_path()))
                .map(|(place, slot)| (slot.item.path.clone(), place))
                .collect()
        };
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

    /// The desktop's items whose file was not there, to be looked at again;
    /// so is what it was not told as nothing was there.
    pub(super) fn missing(&mut self) -> Vec<(u64, PathBuf)> {
        self.mirror.told.away_again();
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
