//! Panes, selection, and focus: the state every view and command reads.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use indexmap::IndexSet;

use crate::cancel::CancelToken;
use crate::entry::{Entry, EntryId};
use crate::grouping::FoldedGroups;
use crate::location::{Listing, Location, OpenLocation, SortSpec};
use crate::orders::{Order, Orders};

/// Identifier of a pane within the workspace.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct PaneId(pub u32);

/// Identifier of a tab within the workspace.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct TabId(pub u32);

/// Identifier of a window within the workspace (ADR-122): what a UI draws
/// its tabs in.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct WindowId(pub u32);

/// Panes shown together (ADR-018): one, or two when split, in the order
/// they are laid out. The tabs not shown are dormant (`Pane::suspend`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub id: TabId,
    pub panes: Vec<PaneId>,
    /// The pane commands act on while this tab is shown.
    pub active: PaneId,
    /// When another tab of its window was last shown in its place, as a
    /// count that only grows (`Workspace::set_active_tab`); 0 for one never
    /// left: what `Workspace::tabs_by_use` orders the tabs not shown by.
    left: u64,
}

/// Multi-selection with an anchor (for range selection) and a cursor (keyboard focus).
///
/// The items were either picked (toggled, added, a range, all) or they follow
/// the cursor (an arrow or a click selects the one item reached). The
/// standard keys never ask; a key scheme's moves do (`SelectMode::Follow`,
/// `SelectMode::Pick`, ADR-024): a move carries a selection that follows the
/// cursor along and leaves a picked one where it is.
#[derive(Clone, Debug, Default)]
pub struct Selection {
    items: IndexSet<EntryId>,
    pub anchor: Option<EntryId>,
    pub cursor: Option<EntryId>,
    picked: bool,
    sweep: Option<Sweep>,
    /// Stamped from one process-wide counter whenever the items change, so
    /// two selections never share a nonzero stamp; 0 is an untouched one.
    revision: u64,
    /// Stamped as `revision` is, but only when a selection is chosen: see
    /// [`Selection::chosen`].
    chosen: u64,
}

/// A range held while the cursor moves (yazi's visual mode): what lies
/// between `from` and the cursor is selected, or with `unset` deselected,
/// over the items picked when it began. Any change to the selection other
/// than a move ends it; [`Selection::sweep_end`] keeps what it covers.
#[derive(Clone, Debug)]
struct Sweep {
    from: EntryId,
    unset: bool,
    base: IndexSet<EntryId>,
    /// The order it was last drawn over (held, so it is told by identity),
    /// with where `from` and the cursor were in it: a step over the same
    /// order changes only what lies between where the cursor was and where
    /// it is (`Selection::follow_at`).
    drawn: Option<(Arc<[EntryId]>, usize, usize)>,
}

/// How many times a sweep was drawn whole, for the tests that count them.
#[cfg(test)]
static SWEEPS_DRAWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

static SELECTION_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Counts the times a pane's location shown (`Pane::shown`) may have
/// changed: opened, let go of, reopened, its history stepped or a step
/// put in place (a folder moved, a redirect). With the workspace's
/// revision, what keys a reading of what the tabs show
/// (`Workspace::tabs_shown`).
static SHOWN_MOVES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A pane's location shown may have changed (`SHOWN_MOVES`).
fn shown_moved() {
    SHOWN_MOVES.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
}

impl Selection {
    /// Changes whenever the selected items may have changed: a summary of
    /// the selection (counts, sizes) keyed on it with the listing's version
    /// is recomputed only when needed.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Changes whenever someone chose another selection (a click, a key, a
    /// command), not when it only followed its entries (renamed, gone, no
    /// longer shown: `rekey`, `retain`). What waits on the selection as it
    /// was (what a plan made or renamed, shown once listed) gives way to a
    /// choice, never to a follow.
    pub fn chosen(&self) -> u64 {
        self.chosen
    }

    /// The items changed by a choice.
    fn touch(&mut self) {
        self.followed();
        self.chosen = self.revision;
    }

    /// The items changed by following what they are (a rename, an entry
    /// gone or no longer shown), no one choosing.
    fn followed(&mut self) {
        self.revision = SELECTION_REVISION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    /// Whether the items were picked rather than following the cursor.
    pub fn picked(&self) -> bool {
        self.picked
    }

    /// `Some(unset)` while a sweep lasts: whether it deselects.
    pub fn sweeping(&self) -> Option<bool> {
        self.sweep.as_ref().map(|sweep| sweep.unset)
    }

    /// Deselect everything. The cursor stays where it was, so the keyboard
    /// carries on from there; a new location resets the whole selection.
    pub fn clear(&mut self) {
        self.touch();
        self.items.clear();
        self.anchor = None;
        self.picked = false;
        self.sweep = None;
    }

    /// Select `ids`. One item follows the cursor; several were picked.
    pub fn set(&mut self, ids: impl IntoIterator<Item = EntryId>) {
        self.touch();
        self.items = ids.into_iter().collect();
        self.anchor = self.items.first().copied();
        self.cursor = self.items.last().copied();
        self.picked = self.items.len() > 1;
        self.sweep = None;
    }

    pub fn add(&mut self, id: EntryId) {
        self.touch();
        self.items.insert(id);
        self.cursor = Some(id);
        self.anchor.get_or_insert(id);
        self.picked = true;
        self.sweep = None;
    }

    pub fn toggle(&mut self, id: EntryId) {
        self.touch();
        if !self.items.shift_remove(&id) {
            self.items.insert(id);
            self.anchor.get_or_insert(id);
        }
        self.cursor = Some(id);
        self.picked = !self.items.is_empty();
        self.sweep = None;
    }

    /// Toggle each of `ids`, in one pass over the selection: a shift per
    /// id was the whole selection's each.
    pub fn toggle_all(&mut self, ids: &[EntryId]) {
        if ids.len() <= 16 {
            for id in ids {
                self.toggle(*id);
            }
            return;
        }
        let Some(&last) = ids.last() else { return };
        self.touch();
        let toggled: std::collections::HashSet<EntryId> = ids.iter().copied().collect();
        let added: Vec<EntryId> = ids
            .iter()
            .copied()
            .filter(|id| !self.items.contains(id))
            .collect();
        self.items.retain(|id| !toggled.contains(id));
        for id in added {
            self.items.insert(id);
            self.anchor.get_or_insert(id);
        }
        self.cursor = Some(last);
        self.picked = !self.items.is_empty();
        self.sweep = None;
    }

    /// Add `added` and take out `removed`, as one change: what changed of a
    /// selection being drawn (a rubber band), where setting the whole of it
    /// again was a pass over every item for every move of the pointer. The
    /// rest stays in its order. The cursor goes to the last added; the
    /// anchor stays while it is selected, else goes to the first item. As
    /// with [`Selection::set`], several items were picked.
    pub fn change(&mut self, added: &[EntryId], removed: &[EntryId]) {
        self.touch();
        self.sweep = None;
        if removed.len() > 16 {
            let gone: crate::hashing::Set<EntryId> = removed.iter().copied().collect();
            self.items.retain(|id| !gone.contains(id));
        } else {
            for id in removed {
                self.items.shift_remove(id);
            }
        }
        self.items.extend(added.iter().copied());
        if self
            .anchor
            .is_none_or(|anchor| !self.items.contains(&anchor))
        {
            self.anchor = self.items.first().copied();
        }
        if let Some(&last) = added.last() {
            self.cursor = Some(last);
        }
        self.picked = self.items.len() > 1;
    }

    /// Pick `id`, or unpick it if it was picked. A selection that followed
    /// the cursor is not a pick, so the first pick starts from nothing;
    /// unpicking the last item gives the selection back to the cursor.
    pub fn pick(&mut self, id: EntryId) {
        self.touch();
        self.sweep = None;
        if !self.picked {
            self.items.clear();
            self.anchor = None;
        }
        if !self.items.shift_remove(&id) {
            self.items.insert(id);
            self.anchor.get_or_insert(id);
        }
        self.cursor = Some(id);
        self.picked = !self.items.is_empty();
        if !self.picked {
            self.items.insert(id);
            self.anchor = Some(id);
        }
    }

    /// Move the cursor to `id`, `order` being the pane's sorted order: a
    /// sweep covers up to it, what is in `ways` passed over ([`Ways`]), a
    /// selection that follows the cursor moves with it, a picked one stays.
    pub fn follow(&mut self, id: EntryId, order: &[EntryId], ways: Ways<'_>) {
        if self.sweep.is_some() {
            self.cursor = Some(id);
            self.redraw_sweep(order, ways);
        } else if self.picked {
            self.cursor = Some(id);
        } else {
            self.set([id]);
        }
    }

    /// Hold a range from the cursor while it moves: selecting, or with
    /// `unset` deselecting, over what was picked. Without a cursor there is
    /// nothing to start from.
    pub fn sweep_start(&mut self, unset: bool, order: &[EntryId], ways: Ways<'_>) {
        let Some(from) = self.cursor else { return };
        let base = if self.picked {
            self.items.clone()
        } else {
            IndexSet::new()
        };
        self.sweep = Some(Sweep {
            from,
            unset,
            base,
            drawn: None,
        });
        self.redraw_sweep(order, ways);
    }

    /// [`Selection::sweep_start`], the cursor at `at` in `order` (the pane's,
    /// as its view has it): the steps that follow over that order
    /// ([`Selection::follow_at`]) change only what they cross.
    pub fn sweep_start_at(
        &mut self,
        unset: bool,
        at: usize,
        order: &Arc<[EntryId]>,
        ways: Ways<'_>,
    ) {
        let Some(from) = self.cursor else { return };
        if order.get(at) != Some(&from) {
            return self.sweep_start(unset, order, ways);
        }
        self.sweep_start(unset, &order[at..=at], ways);
        if let Some(sweep) = &mut self.sweep {
            sweep.drawn = Some((Arc::clone(order), at, at));
        }
    }

    /// [`Selection::follow`], `id` being at `at` in `order`: during a sweep
    /// begun or last drawn over that same order, only what lies between
    /// where the cursor was and where it is changes. A step of a sweep over
    /// a whole folder searched the order for both ends and made the whole
    /// selection again, at each key held down. Another order, or an `at`
    /// that is not `id`'s, draws it whole, as `follow` does.
    pub fn follow_at(&mut self, id: EntryId, at: usize, order: &Arc<[EntryId]>, ways: Ways<'_>) {
        let drawn = self.sweep.as_ref().and_then(|sweep| {
            let (drawn, from_at, last) = sweep.drawn.as_ref()?;
            (Arc::ptr_eq(drawn, order) && order.get(at) == Some(&id)).then_some((*from_at, *last))
        });
        let Some((from_at, last)) = drawn else {
            self.follow(id, order, ways);
            // Drawn whole over this order: the next steps need not be.
            let cursor = order.get(at).filter(|here| **here == id).map(|_| at);
            if let (Some(sweep), Some(at)) = (&mut self.sweep, cursor) {
                sweep.drawn = order
                    .iter()
                    .position(|x| *x == sweep.from)
                    .map(|from_at| (Arc::clone(order), from_at, at));
            }
            return;
        };
        self.cursor = Some(id);
        let Some(sweep) = &mut self.sweep else { return };
        let span = |c: usize| (from_at.min(c), from_at.max(c));
        let ((lo0, hi0), (lo1, hi1)) = (span(last), span(at));
        // Both hold `from`: what one holds and not the other lies below
        // both or above both.
        let below = &order[lo0.min(lo1)..lo0.max(lo1)];
        let above = &order[hi0.min(hi1) + 1..=hi0.max(hi1)];
        let (mut entered, mut left): (Vec<EntryId>, Vec<EntryId>) = (Vec::new(), Vec::new());
        (if lo1 < lo0 { &mut entered } else { &mut left }).extend_from_slice(below);
        (if hi1 > hi0 { &mut entered } else { &mut left }).extend_from_slice(above);
        // What enters the range is selected (or deselected); what leaves it
        // is as it was before the sweep.
        let (add, take): (Vec<EntryId>, Vec<EntryId>) = if sweep.unset {
            let back = left
                .into_iter()
                .filter(|id| sweep.base.contains(id))
                .collect();
            (back, entered)
        } else {
            let back = left
                .into_iter()
                .filter(|id| !sweep.base.contains(id))
                .collect();
            entered.retain(|id| ways.is_none_or(|ways| !ways.contains(id)));
            (entered, back)
        };
        if take.len() > 16 {
            let take: crate::hashing::Set<EntryId> = take.into_iter().collect();
            self.items.retain(|id| !take.contains(id));
        } else {
            for id in &take {
                self.items.shift_remove(id);
            }
        }
        self.items.extend(add);
        sweep.drawn = Some((Arc::clone(order), from_at, at));
        self.anchor = Some(sweep.from);
        self.picked = true;
        self.touch();
    }

    /// End the sweep, keeping what it covers.
    pub fn sweep_end(&mut self) {
        if self.sweep.take().is_some() {
            self.picked = !self.items.is_empty();
        }
    }

    fn redraw_sweep(&mut self, order: &[EntryId], ways: Ways<'_>) {
        #[cfg(test)]
        SWEEPS_DRAWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some(sweep) = &mut self.sweep else { return };
        sweep.drawn = None;
        let cursor = self.cursor.unwrap_or(sweep.from);
        let pos = |id: EntryId| order.iter().position(|x| *x == id);
        let range: &[EntryId] = match (pos(sweep.from), pos(cursor)) {
            (Some(a), Some(b)) => &order[a.min(b)..=a.max(b)],
            _ => std::slice::from_ref(&sweep.from),
        };
        let mut items = sweep.base.clone();
        if sweep.unset {
            // One pass: a shift per id swept was the whole selection's each.
            let swept: std::collections::HashSet<&EntryId> = range.iter().collect();
            items.retain(|id| !swept.contains(id));
        } else {
            items.extend(
                range
                    .iter()
                    .copied()
                    .filter(|id| ways.is_none_or(|ways| !ways.contains(id))),
            );
        }
        self.anchor = Some(sweep.from);
        self.items = items;
        self.picked = true;
        self.touch();
    }

    pub fn remove(&mut self, id: EntryId) {
        self.touch();
        self.items.shift_remove(&id);
        if self.anchor == Some(id) {
            self.anchor = self.items.first().copied();
        }
        if self.cursor == Some(id) {
            self.cursor = self.items.last().copied();
        }
        self.picked &= !self.items.is_empty();
        self.sweep = None;
    }

    pub fn contains(&self, id: EntryId) -> bool {
        self.items.contains(&id)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = EntryId> + '_ {
        self.items.iter().copied()
    }

    /// Follow entries renamed (`Listing::take_renamed`, each id before and
    /// after, in the order they were): what was selected of them stays
    /// selected, in its place, the cursor and the anchor on it. Renamed
    /// twice (A to B, then B to C), it follows both.
    pub fn rekey(&mut self, renamed: &[(EntryId, EntryId)]) {
        if renamed.is_empty() {
            return;
        }
        // Where each id ends: taken from the last rename back, an id
        // renamed is where what it was renamed to ends.
        let mut ends: crate::hashing::Map<EntryId, EntryId> = crate::hashing::Map::default();
        for (before, after) in renamed.iter().rev() {
            let end = ends.get(after).copied().unwrap_or(*after);
            ends.insert(*before, end);
        }
        let now = |id: EntryId| ends.get(&id).copied().unwrap_or(id);
        if self.items.iter().any(|id| now(*id) != *id) {
            self.items = self.items.iter().map(|id| now(*id)).collect();
            self.followed();
        }
        self.anchor = self.anchor.map(now);
        self.cursor = self.cursor.map(now);
        if let Some(sweep) = &mut self.sweep {
            sweep.from = now(sweep.from);
            sweep.base = sweep.base.iter().map(|id| now(*id)).collect();
            sweep.drawn = None;
        }
    }

    /// Drop ids that no longer exist in the listing.
    pub fn retain_in(&mut self, listing: &Listing) {
        self.retain(|id| listing.get(id).is_some());
    }

    /// Drop the ids `holds` no longer knows: what the pane no longer shows.
    pub fn retain(&mut self, holds: impl Fn(EntryId) -> bool) {
        let before = self.items.len();
        self.items.retain(|id| holds(*id));
        if self.items.len() != before {
            self.followed();
        }
        if self.anchor.is_some_and(|a| !holds(a)) {
            self.anchor = self.items.first().copied();
        }
        if self.cursor.is_some_and(|c| !holds(c)) {
            self.cursor = self.items.last().copied();
        }
        if let Some(sweep) = &mut self.sweep {
            if holds(sweep.from) {
                sweep.base.retain(|id| holds(*id));
                sweep.drawn = None;
            } else {
                self.sweep = None;
            }
        }
        self.picked &= !self.items.is_empty();
    }

    /// Drop the ids `holds` no longer knows, as `retain` does; a cursor
    /// whose entry went goes to its neighbour in `order`, what was shown
    /// before: the first entry after it still shown, else the last before
    /// it (`back`: before it first, as a folder closed in place takes the
    /// cursor that was inside it). A selection the change emptied selects
    /// the neighbour, as an arrow reaching it would: Delete pressed again
    /// takes the next file, as in Dolphin and Nautilus. A folder in `ways`
    /// is no next file ([`Ways`]): it is passed over, and when the cursor
    /// has nowhere else to go (a folder closed), it is not selected. A
    /// cursor `order` does not hold falls back as `retain` has it.
    pub fn retain_near(
        &mut self,
        holds: impl Fn(EntryId) -> bool,
        order: &[EntryId],
        back: bool,
        ways: Ways<'_>,
    ) {
        let lost = self.cursor.filter(|cursor| !holds(*cursor));
        let had = !self.items.is_empty();
        self.retain(&holds);
        let Some(at) = lost.and_then(|lost| order.iter().position(|id| *id == lost)) else {
            return;
        };
        let way = |id: EntryId| ways.is_some_and(|ways| ways.contains(&id));
        let found = |id: EntryId| holds(id) && !way(id);
        let after =
            |here: &dyn Fn(EntryId) -> bool| order[at + 1..].iter().copied().find(|id| here(*id));
        let before =
            |here: &dyn Fn(EntryId) -> bool| order[..at].iter().rev().copied().find(|id| here(*id));
        let near = if back {
            before(&holds).or_else(|| after(&holds))
        } else {
            after(&found)
                .or_else(|| before(&found))
                .or_else(|| after(&holds))
                .or_else(|| before(&holds))
        };
        let Some(near) = near else { return };
        self.cursor = Some(near);
        if had && self.items.is_empty() && !way(near) {
            self.followed();
            self.items.insert(near);
            self.anchor = Some(near);
        }
    }

    /// Select `ids`, as `set` does, as what a plan the user asked put or
    /// renamed, once listed (`Pane::select_made`, `Pane::show_renamed`):
    /// no one chose it, so `chosen` stays. What waits on the selection as
    /// the user left it (another plan's end, a follow under way) still
    /// acts and selects its own in turn; only a choice wins over it.
    pub fn select_followed(&mut self, ids: &[EntryId]) {
        if ids.is_empty() {
            return;
        }
        self.followed();
        self.items = ids.iter().copied().collect();
        self.anchor = self.items.first().copied();
        self.cursor = self.items.last().copied();
        self.picked = self.items.len() > 1;
        self.sweep = None;
    }
}

/// The folders drawn among a pane's rows only as the way to what a search
/// found (`Pane::ways`, ADR-127): only naming one selects it (a click, an
/// arrow, the end of a range). What passes over rows (Select All, Invert,
/// a range, a sweep, a rubber band: `Pane::covered`) and what picks a
/// neighbour leave them, or a Delete would take a whole folder unseen,
/// files the search never found included.
pub type Ways<'a> = Option<&'a crate::hashing::Set<EntryId>>;

/// A location a pane keeps open beside the one it shows, with its listing
/// kept current: what its view shows next to it (the columns of the folders
/// above), and what going there again adopts instead of listing it anew.
pub struct Kept {
    pub location: Location,
    /// The folder it is, for a path location: how an opened folder finds
    /// its listing.
    path: Option<PathBuf>,
    /// Closed when the kept location goes, unless it was taken to be shown.
    open: Option<Arc<dyn OpenLocation>>,
    pub listing: Listing,
    /// The order its folder remembers (ADR-132): a column beside the pane
    /// is sorted so, else as the pane's own (`Pane::sorting_of`), so no
    /// column moves as the pane goes from one to the next.
    order: Option<Order>,
    /// What the sorter knows of its entries, where its order is not the
    /// pane's and wants keys (`Pane::column_keys_wanted`), and what they
    /// were made for.
    keys: Option<crate::grouping::Keys>,
    keys_for: Option<KeysFor>,
    /// What the pane's hidden files switch said when it was opened, where
    /// what it lists follows it (`Pane::listed_hidden`).
    listed_hidden: Option<bool>,
}

impl Kept {
    fn new(open: Arc<dyn OpenLocation>, listing: Listing, order: Option<Order>) -> Self {
        let location = listing.address(open.as_ref()).clone();
        Kept {
            path: location.path(),
            location,
            open: Some(open),
            listing,
            order,
            keys: None,
            keys_for: None,
            listed_hidden: None,
        }
    }

    /// Listed as the pane's switch `listed` said (`Pane::listed_hidden`).
    fn listed_as(mut self, listed: Option<bool>) -> Self {
        self.listed_hidden = listed;
        self
    }

    /// Whether what it lists is on the volume at `path`: the folder it
    /// holds or names, or the one it is found below (a search's).
    fn is_on(&self, path: &Path) -> bool {
        let open = self.open.as_ref();
        open.and_then(|open| open.holds())
            .or_else(|| self.path.clone())
            .is_some_and(|at| at.starts_with(path))
            || open
                .and_then(|open| open.found_under())
                .is_some_and(|root| root.starts_with(path))
    }

    /// The location and its listing, to be shown: they go on as they were.
    fn into_shown(mut self) -> (Arc<dyn OpenLocation>, Listing) {
        let open = self.open.take().expect("a kept location is open");
        (open, std::mem::take(&mut self.listing))
    }

    /// Apply its pending events, like the shown listing's.
    fn pump(&mut self, budget: std::time::Duration) -> usize {
        let Some(open) = &self.open else { return 0 };
        self.listing.drain(open.events(), budget)
    }

    /// Events wait to be applied: not those of a listing filled elsewhere,
    /// whose jobs take them, nor of one sorted elsewhere, whose order
    /// comes first; each wakes the window (ADR-120, ADR-121). What such a
    /// job left to be taken counts: its one wake may have been spent.
    fn backlog(&self) -> bool {
        self.listing.has_result()
            || (!self.listing.is_held()
                && !self.listing.is_sorting()
                && self
                    .open
                    .as_ref()
                    .is_some_and(|open| !open.events().is_empty()))
    }

    /// Follow the folder it lists where it moved (`Listing::take_moved`):
    /// where it was reached before and now.
    fn follow_moved(&mut self) -> Option<(Location, Location)> {
        let open = self.open.as_ref()?;
        let (_, now) = self.listing.take_moved()?;
        if !open.location().is_path() {
            return None;
        }
        let before = std::mem::replace(&mut self.location, now.clone());
        self.path = now.path();
        Some((before, now))
    }

    /// It is at `now`, moved with a folder above it.
    fn relocate(&mut self, now: Location) {
        self.path = now.path();
        self.listing.relocate(now.clone());
        self.location = now;
    }
}

/// Where `path` is once the folder `from` moved to `to`: itself, or what
/// is under it, moved with it; `None` when it is elsewhere.
/// Why a tab asked for is not acted on: it is not open.
fn no_tab() -> crate::words::Words {
    crate::words!(
        workspace_no_tab = "no such tab",
        note = "A tab asked for by id (by an agent, a script, a key) is not open."
    )
}

fn moved_path(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;
    Some(if rest.as_os_str().is_empty() {
        to.to_path_buf()
    } else {
        to.join(rest)
    })
}

impl Drop for Kept {
    fn drop(&mut self) {
        if let Some(open) = self.open.take() {
            open.close();
        }
    }
}

/// How long a search the pane left is kept unseen (ADR-166, the user's
/// choice): let go of at the first sync after.
pub const SEARCH_KEPT: std::time::Duration = std::time::Duration::from_secs(600);

/// How many results the searches left may hold in all, every pane's
/// (ADR-166, 7): past it, the one left longest ago is let go of first,
/// but the one left last is kept whatever its size.
pub const SEARCHES_KEPT_HITS: usize = 200_000;

/// What a pane's tab sleeping does with what it shows (ADR-166, 8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Asleep {
    /// Closes it: it is listed again when shown.
    #[default]
    LetsGo,
    /// Keeps it as a search left, its walk going on.
    KeepsSearch,
}

/// A search the pane left, kept open with what it found while Back,
/// Forward or its words typed again may show it (ADR-166): its walk goes
/// on to its end, and shown again it is drawn as it stands, then found
/// again in place (`OpenLocation::shown_again`).
struct SearchLeft {
    kept: Kept,
    /// When the pane left it.
    since: std::time::Instant,
}

/// A folder, or a place (a tag's), opened in place under the one shown
/// (ADR-025): where it leads, the entry it opens at, and the one opened
/// whose listing has that entry (`None`: the shown listing's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    pub location: Location,
    pub at: EntryId,
    pub within: Option<Location>,
    /// The entry of the shown listing it is under, the folders it was
    /// opened inside followed up: in the Folders pane, the root it is open
    /// under (ADR-155, 8). Its own `at` where `within` is `None`.
    pub root: EntryId,
}

/// The folders a pane opened in place, with their listings: a walk over
/// them, shallowest first, never without their listing. Many opened among
/// many kept (a deep tree), each is found by a map made for the walk
/// rather than a search of them all.
fn opened<'a>(
    kept: &'a [Kept],
    expanded: &'a [Opened],
) -> impl Iterator<Item = (&'a Opened, &'a Kept)> + 'a {
    let by_location: Option<HashMap<&Location, &Kept>> =
        (expanded.len() * kept.len() > 64).then(|| kept.iter().map(|k| (&k.location, k)).collect());
    expanded.iter().filter_map(move |o| {
        let kept = match &by_location {
            Some(map) => map.get(&o.location).copied(),
            None => kept.iter().find(|k| k.location == o.location),
        }?;
        Some((o, kept))
    })
}

/// Each entry of the folders opened in place, by the opened folder and
/// the kept listing that hold it: indexes into `Pane::expanded` and
/// `Pane::kept`, the shallowest first where several hold one.
struct OpenedIndex(HashMap<EntryId, (usize, usize)>);

/// How many times an `OpenedIndex` was made, for the tests that count them.
#[cfg(test)]
static OPENED_INDEXES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl OpenedIndex {
    fn of(kept: &[Kept], expanded: &[Opened]) -> Self {
        #[cfg(test)]
        OPENED_INDEXES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut held = HashMap::new();
        for (e, o) in expanded.iter().enumerate() {
            let Some(k) = kept.iter().position(|k| k.location == o.location) else {
                continue;
            };
            for entry in kept[k].listing.iter() {
                held.entry(entry.id).or_insert((e, k));
            }
        }
        OpenedIndex(held)
    }
}

/// The order last computed for a pane with folders opened in place, and
/// what it was computed from: the orders of the listings it interleaves
/// (compared by identity, as `Listing::sorted` keeps one until it changes)
/// and the set of folders opened.
struct OrderCache {
    expanded: u64,
    from: Vec<Arc<[EntryId]>>,
    order: Arc<[EntryId]>,
}

/// What a pane's keys were made for: the sort's criterion, the group's,
/// and what else they answer from ([`KeysMadeAt`]).
pub(crate) type KeysFor = (
    crate::location::SortKey,
    Option<crate::location::SortKey>,
    KeysMadeAt,
);

/// What keys answer from beyond their criteria, made again once either
/// moves: the sorters' revision (a sorter turned on or off), and the
/// words' (`words::revision`, ADR-139: the language, the units sizes are
/// said in, the dates' shape), in which their groups' headings are said
/// and by whose collation those are ordered.
pub(crate) type KeysMadeAt = (u64, u64);

/// The groups of a pane's order (`Pane::groups`), and what they were made
/// from, compared by identity.
struct GroupsCache {
    order: Arc<[EntryId]>,
    spans: Arc<[crate::grouping::Span]>,
    groups: Arc<[crate::grouping::Span]>,
}

/// What names a group folded (ADR-131, 2): as it is kept
/// (`Group::kept_as`), so it stays folded as keys are made again, in
/// another language or on another day, and from one run to the next; none
/// for the entries whose group is not read yet.
type FoldKey = Option<Arc<str>>;

fn fold_key(group: Option<&crate::grouping::Group>) -> FoldKey {
    group.map(crate::grouping::Group::kept_as)
}

/// The longest the window holds what it showed while what replaces it is
/// made (ADR-120, amended; ADR-163): the files of the folder left while the
/// one gone to gets ready (`Pane::drawn_entry`), a tab left while the one
/// shown is made, the file left in the preview (skwir-ui's `tabs::HOLD`),
/// all changing together. The user's bound.
pub const HOLD: std::time::Duration = std::time::Duration::from_millis(150);

/// How long the files of the folder left stay drawable at most
/// (`DrawnLeft`): the window's hold begins after the pane moved, at its
/// first sync, and lasts `HOLD`; twice that bounds it whatever the window
/// does, which lets them go as it draws the folder gone to (`App::drawn`).
const LEFT_DRAWN: std::time::Duration = std::time::Duration::from_millis(300);

/// What the window draws of a folder the pane left and let go of (ADR-163:
/// `Pane::drawn_left`), until `until` or until the window draws another
/// (`App::drawn`): its listing, and those of the folders opened in place
/// it was drawn with, their locations closed.
#[derive(Debug)]
struct DrawnLeft {
    listings: Vec<Listing>,
    until: std::time::Instant,
}

impl DrawnLeft {
    fn new() -> Self {
        DrawnLeft {
            listings: Vec::new(),
            until: std::time::Instant::now() + LEFT_DRAWN,
        }
    }

    /// Whether its time to be drawn is over.
    fn over(&self) -> bool {
        std::time::Instant::now() >= self.until
    }
}

/// What a pane asks to read of its entries on demand (ADR-131, 4): for
/// one listing of its order (its own, a folder's it opened in place),
/// each entry with where it is, its identity when the listing knows it,
/// and the fields it lacks.
pub struct FieldsAsked {
    pub pane: PaneId,
    pub listing: u64,
    pub cancel: CancelToken,
    pub entries: Vec<(
        EntryId,
        PathBuf,
        Option<crate::fields::Identity>,
        Vec<&'static str>,
    )>,
}

/// What a pane asked to read on demand of one listing of its order
/// (`Pane::fields_to_read`): the fields, the providers' revision and the
/// listing's fields version it rests on, the listing's version then (what
/// came or changed since is asked next), and the token of its reading.
#[derive(Clone)]
struct FieldsAt {
    listing: u64,
    fields: Vec<&'static str>,
    revision: u64,
    fields_version: u64,
    version: u64,
    cancel: CancelToken,
}

/// What was read on demand of one entry (`Pane::take_fields`): the field,
/// the identity of the file read, and what it says (`Value::Bool(false)`
/// where nothing).
pub(crate) type FieldRead = (
    EntryId,
    &'static str,
    Option<crate::fields::Identity>,
    crate::entry::Value,
);

/// Write what `states` says into the entries of `listing`, the folder at
/// `level` below its root (ADR-134): the entries it names, found by their
/// names; the rest of a folder new or ignored whole; and, where the answer
/// is whole, every other entry as the last commit has it
/// (`Value::Bool(false)`). What a partial answer did not reach is left as
/// it was, never said as committed: known as it was, or not known. Only
/// what differs from what an entry holds reaches `set_fields`: a listing
/// is written whole once, its first answer, then what changes. Whether
/// any changed.
fn take_vcs(listing: &mut Listing, states: &crate::vcs::States, level: &str) -> bool {
    use crate::entry::{Value, keys};
    use crate::vcs::{Known, State};
    let known = |state: Option<State>| state.map_or(Known::Committed, Known::Is);
    let value = |known: Known| match known {
        Known::Is(state) => Value::Text(state.word().into()),
        Known::Committed | Known::Not => Value::Bool(false),
    };
    let mut values = Vec::new();
    let mut said = crate::hashing::Set::<EntryId>::default();
    for name in states.named_at(level) {
        let path = if level.is_empty() {
            name.clone()
        } else {
            format!("{level}/{name}")
        };
        for e in listing.named(OsStr::new(name.as_str())) {
            let state = states.of(&path, e.is_dir());
            if state.is_none() && !states.is_whole() {
                continue;
            }
            said.insert(e.id);
            if State::known(e) != known(state) {
                values.push((e.id, keys::VCS, value(known(state))));
            }
        }
    }
    let rest = match states.default_at(level) {
        Some(state) => Some(Known::Is(state)),
        None if states.is_whole() => Some(Known::Committed),
        None => None,
    };
    if let Some(rest) = rest {
        values.extend(
            listing
                .iter()
                .filter(|e| !said.contains(&e.id) && State::known(e) != rest)
                .map(|e| (e.id, keys::VCS, value(rest))),
        );
    }
    !values.is_empty() && listing.set_fields(values)
}

/// What a pane asks its folder's version control (ADR-134,
/// `Pane::states_to_read`): the folder its listing shows, to say of its
/// entries and of those of the folders it opened in place, and the folders
/// above it its view shows too (a columns view's), which the answer may
/// cover. `asking` tells this asking from the next: only the latest one's
/// answer is taken.
pub struct StatesAsked {
    pub pane: PaneId,
    pub listing: u64,
    pub asking: u64,
    pub folder: PathBuf,
    pub above: Vec<PathBuf>,
    /// The folders it opened in place below (`StatesProvider::states`).
    pub opened: Vec<PathBuf>,
    pub cancel: CancelToken,
}

/// Where something a plan brings into a pane's folder stands in what the
/// pane shows (`Pane::stands`, ADR-135).
#[derive(Clone, Debug)]
pub struct Stand {
    /// The place in the listing's order (`Pane::listed_order`) of the
    /// first entry after it; the order's length past the last.
    pub at: usize,
    /// Its place among what is brought, as the order would have them.
    pub among: usize,
    /// The group it would be in, where the pane groups.
    pub group: Option<Arc<crate::grouping::Group>>,
}

/// What the keys of what arrives in a listing were made for
/// (`Pane::keying`, ADR-135): the sort of its order shown, whether hidden
/// names are shown, and the filter as it stood. Keys made for one hold
/// while it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keying {
    sort: crate::grouping::SortStamp,
    show_hidden: bool,
    filter: u64,
}

/// What a pane last asked of the version control: its listing; its
/// listings' names (the shown one's, the opened ones' and the columns'
/// above, summed with their ids); the folders it opened in place; the
/// providers' revision; and the generation of the answer it holds.
type StatesAt = (u64, u64, u64, u64, u64);

/// An answer of the version control a pane keeps while a sort holds a
/// listing it writes (`Pane::take_states`): its listing, its asking, and
/// what it said.
type StatesHeld = (u64, u64, Option<(&'static str, crate::vcs::States)>);

/// How often files written in a pane's folders ask its version control
/// again at most: a file written each second (a log, a download) would
/// read the whole folder's state each second. The first write after a
/// quiet while asks at once.
const STATES_WRITTEN_PACE: std::time::Duration = std::time::Duration::from_secs(5);

/// What to do with a pane's groups (`group_fold`).
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FoldMode {
    /// Fold it if it is open, else open it.
    #[default]
    Toggle,
    Fold,
    Unfold,
    /// Fold every group but it.
    FoldOthers,
    /// Open every group.
    UnfoldAll,
}

/// The groups a pane folded, for the criterion it groups by then: kept
/// while it groups by it, forgotten when it groups by another.
#[derive(Debug, Default)]
struct Folds {
    by: Option<crate::location::SortKey>,
    groups: crate::hashing::Set<FoldKey>,
    /// Moved at each change: what the order and the views made of the
    /// folds is made again.
    version: u64,
}

impl Folds {
    /// As they are kept, in a pane that groups by `by`: none where none is
    /// folded, or they are another criterion's.
    fn kept(&self, by: Option<crate::location::SortKey>) -> Option<FoldedGroups> {
        let by = by.filter(|by| self.by == Some(*by) && !self.groups.is_empty())?;
        let name = |key: &FoldKey| key.as_deref().unwrap_or_default().to_owned();
        Some(FoldedGroups {
            by,
            groups: self.groups.iter().map(name).collect(),
        })
    }
}

/// The order shown and its groups with folded groups' entries left out,
/// and what they were made from, compared by identity.
struct FoldCache {
    from: Arc<[EntryId]>,
    spans_from: Arc<[crate::grouping::Span]>,
    version: u64,
    order: Arc<[EntryId]>,
    spans: Arc<[crate::grouping::Span]>,
    /// The entries left out.
    folded: Arc<crate::hashing::Set<EntryId>>,
}

/// The groups of `order`, which holds entries of `top` (`is_top`) in
/// `top`'s order, some left out, and entries of folders opened in place
/// after the folder: each of `top`'s by its span of `top` (`spans`), each
/// other in the group of the entry before it. `None` when `order` is not
/// in `top`'s order. Linear in both.
fn groups_within(
    order: &[EntryId],
    top: &[EntryId],
    spans: &[crate::grouping::Span],
    is_top: impl Fn(EntryId) -> bool,
) -> Option<Vec<crate::grouping::Span>> {
    let mut at = 0;
    let mut span = 0;
    let mut lost = false;
    let groups = crate::grouping::spans_of(order, |_, id| {
        if lost || !is_top(id) {
            return None;
        }
        while top.get(at).is_some_and(|&t| t != id) {
            at += 1;
        }
        if at == top.len() {
            lost = true;
            return None;
        }
        while spans.get(span).is_some_and(|s| s.start + s.len <= at) {
            span += 1;
        }
        Some(spans.get(span).and_then(|s| s.group.clone()))
    });
    (!lost).then_some(groups)
}

/// What [`Pane::show_renamed`] found of entries the user renamed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShownRenamed {
    /// The first of them a hidden name took out of sight, where hidden
    /// files were hidden: they are shown now.
    pub unhid: Option<EntryId>,
    /// Those the pane shows, for the view to bring into view.
    pub shown: Vec<EntryId>,
    /// Those it does not show still: the filter or a folded group leaves
    /// them out.
    pub left_out: Vec<EntryId>,
}

/// How a name waiting to be selected is selected once listed
/// (`Pane::reveal`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Revealing {
    /// Asked for by its name (a path typed, a jump): a hidden one turns
    /// hidden files on; forgotten once the listing is complete without it.
    Asked,
    /// Listed a moment after the listing is complete: kept until it is.
    Coming,
    /// The way back down, gone up from it: selected only if shown, its
    /// group opened where it is folded.
    WayDown,
}

/// One pane: an open location, its listing, selection, and history.
pub struct Pane {
    /// Which pane it is, for good: the workspace finds it by it
    /// (`Workspace::pane`, which checks the pane its index finds), so it is
    /// never written once the pane is made.
    pub id: PaneId,
    pub open: Option<Arc<dyn OpenLocation>>,
    location_lifetime: CancelToken,
    /// The location shown as such, through its tab's sleep (`suspend`,
    /// `reopen`, which `location_lifetime` ends): see
    /// [`Pane::shown_lifetime`].
    shown_lifetime: CancelToken,
    /// The newest work asked to show a location here once it is ready:
    /// see [`Pane::going`].
    going: CancelToken,
    /// What the pane's switch said when a location that follows it was
    /// opened (`LocationProvider::follows_hidden`); none for any other.
    listed_hidden: Option<bool>,
    pub listing: Listing,
    /// The locations the pane's view asked to keep (`App::keep_locations`).
    kept: Vec<Kept>,
    /// The location navigation just left, until the view says whether it
    /// keeps it: entering a folder makes the one left a column beside it.
    left: Option<Kept>,
    /// The listing the window draws as the pane's files (`App::drawn`):
    /// the pane's own, or, while the window gets the folder gone to ready
    /// (ADR-120, amended; ADR-163), the folder left's, kept drawable
    /// whatever the pane does meanwhile (`drawn_entry`). `None` until a
    /// window says, and where none draws it (a script's app).
    drawn: Option<u64>,
    /// What the window draws of a folder left and let go of, for the view
    /// to draw meanwhile (`drawn_entry`): only the listing it draws
    /// (`drawn`) and the folders opened in place with it, their locations
    /// closed, until the window draws another, [`LEFT_DRAWN`] at most, let
    /// go of at the first sync after.
    drawn_left: Option<DrawnLeft>,
    pub selection: Selection,
    /// Sort and hidden-file settings, as asked; views render
    /// `listing.order_shown(sort)`, the order before while a worker makes
    /// this one (ADR-121).
    pub sort: SortSpec,
    /// The pane's own order, set aside while the place it shows remembers
    /// one of its own (ADR-132), which `sort` shows then; back once it
    /// shows a place that remembers none (`show_order`). None while it
    /// shows its own.
    own: Option<Order>,
    /// The groups the pane itself folded, set aside while it shows a place
    /// with an order or folds of its own (`arrive_folds`). None while it
    /// shows its own.
    own_folds: Option<Folds>,
    /// How its entries are arranged where the place shown says nothing of
    /// it (folders first, where hidden entries stand): the user's settings
    /// in their windows, the dialogs' own in theirs (ADR-145), given by
    /// the workspace (`Workspace::set_arranged`, `push_pane`).
    arranged: crate::location::Arranged,
    /// The order the place shown remembers, or asks (`located`), shown in
    /// `sort`: what it says of the arrangement stands over `arranged`
    /// (ADR-132, amended 2026-12-16).
    kept_order: Option<Order>,
    /// Whether `sort` shows the order the location shown asks
    /// (`LocationProvider::order`: a search by meaning's), which nothing
    /// remembers: set aside in `own` as a remembered order sets the pane's
    /// own aside, but a sort chosen meanwhile is not that location's to
    /// remember (`keeps_order` is false), and goes with it.
    located: bool,
    /// The view the place shown remembers (ADR-132), which the shell shows
    /// in place of the pane's own where both are views a folder may
    /// remember; none where it remembers none.
    place_view: Option<Arc<str>>,
    /// The view the location shown asks (`LocationProvider::view`), where
    /// the place remembers none.
    asked_view: Option<Arc<str>>,
    /// What the sorter knows of the entries for `sort` (ADR-130): made by
    /// `App::make_keys_again` whenever `sort` needs them; every listing the
    /// pane shows is sorted with them (`sorting`).
    keys: Option<crate::grouping::Keys>,
    /// What `keys` were made for: the criteria, and the sorters' and the
    /// words' revisions then; none while the sort needs none.
    keys_for: Option<KeysFor>,
    pub history: Vec<Location>,
    /// Index into `history` of the current location.
    pub history_pos: usize,
    /// The searches left that Back and Forward may show again, at most the
    /// nearest each side of the step shown (ADR-166, `keep_only`), and the
    /// one shown while its tab sleeps (`suspend`).
    searches_left: Vec<SearchLeft>,
    /// What its tab's sleep does with what it shows, told as it is shown
    /// (`App::open_in`): a search (`LocationProvider::searches`) is kept
    /// (ADR-166, 8).
    asleep: Asleep,
    /// By step of `history`, what the pane had there when it left it: the
    /// entry the cursor was on, which Back and Forward select again
    /// (`go_to`), and what filtered it, which they show it with (ADR-109).
    left_at: Vec<StepLeft>,
    /// The names to select once the listing has them, and how; see
    /// [`Pane::reveal`] and [`Pane::reveal_names`].
    reveal: Option<(Vec<OsString>, Revealing)>,
    /// The listing's names when the reveal last looked for its names: it
    /// looks again only once they change, not at every pump.
    reveal_looked: Option<u64>,
    /// Which opened folder holds each entry the pane shows beside its own
    /// listing's, made when first asked and forgotten when the folders
    /// opened, the listings kept or theirs change: asked for every row
    /// drawn, a deep tree's lookups searched every opened folder.
    opened_index: parking_lot::Mutex<Option<OpenedIndex>>,
    /// The selection a dormant pane had, given back once its listing is
    /// complete again (see [`Pane::suspend`]).
    restore: Option<Selection>,
    /// Folders (and places) opened in place under the one shown (the
    /// tree view), each after the one it is in. Their listings are kept
    /// beside the shown one (`App::open_expanded`, `keep_only`), and their
    /// entries are the pane's as much as the shown listing's: in
    /// [`Pane::order`], selectable, found by [`Pane::entry`] and
    /// [`Pane::path_of`]. Navigation closes them; dormancy keeps them,
    /// like the sort.
    expanded: Vec<Opened>,
    /// Changes with the set of folders opened.
    expanded_version: u64,
    /// Entries a view draws beside what the pane lists (Usage's blocks
    /// inside the folder's own entries, ADR-116), lent by the view while
    /// it draws them: shown, so selected and acted on as the listing's,
    /// found by [`Pane::entry`] and [`Pane::path_of`], but in no order:
    /// Select all, a range, the filter and the counts are the listing's.
    /// Navigation and dormancy let them go; the view lends them again.
    lent: Lent,
    /// Changes whenever what the opened folders show may have changed: the
    /// set, or one of their listings.
    tree_version: u64,
    /// Changes when the entries the opened folders show may have: the set,
    /// or one of their listings' names or what it shows
    /// (`Listing::names_version`, `Listing::shown_version`). Their metadata
    /// leaves it alone.
    tree_members_version: u64,
    /// The selection as last looked over: see `retain_changed`.
    retained: Option<Retained>,
    order_cache: parking_lot::Mutex<Option<OrderCache>>,
    /// The groups of the order last shown (`groups`): the order and the
    /// listing's spans they were made from, and the groups.
    groups_cache: parking_lot::Mutex<Option<GroupsCache>>,
    /// The groups folded (ADR-131, 2), and the order and groups made of
    /// them last.
    folds: Folds,
    fold_cache: parking_lot::Mutex<Option<FoldCache>>,
    /// Whether the view shown draws its groups' headings, where a folded
    /// group stays as its heading (`PaneView::draws_headings`): only then do
    /// folds take their entries out of the order. Under a view that draws
    /// none (Usage, the map, the board) every file stays shown; the folds
    /// are kept for when one is drawn again.
    folds_drawn: bool,
    /// What was asked to read on demand of each listing of its order
    /// (`fields_to_read`), with the token of its reading, cancelled when it
    /// rests on something else or the listing leaves the order.
    fields_asked: Vec<FieldsAt>,
    /// What was last asked of the version control (`states_to_read`),
    /// with the files written then and when, the token of its reading, the
    /// asking it was (`StatesAsked::asking`), and who said what its
    /// entries hold, with its answer's key (`vcs::Answer::key`): what
    /// tells it changed.
    states_asked: Option<(StatesAt, u64, std::time::Instant)>,
    /// When an asking the pace held back is due (`states_due`).
    states_due: Option<std::time::SystemTime>,
    /// An answer taken while a listing it writes was held by a sort, kept
    /// until the order is back (`take_held_states`): its listing, its
    /// asking, and what it said.
    states_held: Option<StatesHeld>,
    states_reading: Option<CancelToken>,
    states_asking: u64,
    /// The provider that said what the entries are, its answer's key, and
    /// what it keeps going while the answer is shown (`vcs::Hold`): let go
    /// of with the answer.
    states_said: Option<(&'static str, u64, crate::vcs::Hold)>,
    /// What its view shows that is read on demand (a column of when each
    /// picture was taken, `show_fields`): read as what its sort reads is.
    fields_shown: Vec<&'static str>,
    /// The order `order` last gave, what is shown: where a cursor whose
    /// entry leaves the view goes from (`Selection::retain_near`).
    shown: parking_lot::Mutex<Option<Arc<[EntryId]>>>,
    /// What is typed in the address field before Enter searches, or what
    /// Quick filters chose: only the entries it keeps are shown
    /// (`Pane::order`). Showing another location keeps its lens (ADR-107)
    /// and lets go of the rest.
    filter: Option<Arc<str>>,
    /// The filter as the filter's reader read it (ADR-098), a test of
    /// what the listing knows; `None`: names that hold the text.
    read: Option<Arc<ReadFilter>>,
    /// Changes with what the filter shows: a view keys what it drew on it.
    filter_version: u64,
    /// Changes with the test itself: what is cached of the entries
    /// (`FilterCache`, `RetainKey`) holds until then. An answer about a
    /// folder moves only `filter_version`, the entries it names applied in
    /// the cache (`Pane::take_leads`).
    filter_tested: u64,
    /// The pane's lens (ADR-107): its filter's, or the one the location
    /// holds in its own terms (a search's).
    lens: Option<Lens>,
    /// What another program's dialog takes (ADR-141, 6), apart from the
    /// filter the user types: both hold.
    admits: Option<Admits>,
    /// The agent's call that put its location in a dormant pane (a tab
    /// opened behind, `tab.new`): opened later, on the window's thread, it
    /// is opened as that call (`permissions::as_agent`), so a location
    /// that asks before it acts for an agent (a server connected) asks.
    asked_by: Option<crate::permissions::Privacy>,
    /// The filtered order, the order it filtered (by identity), the
    /// filter's version and, while it reads metadata, the listings' (a file's
    /// metadata arriving decides whether it is shown), and the order.
    filter_cache: parking_lot::Mutex<Option<FilterCache>>,
    /// What was found of the folders the lens leaves standing.
    leading: Leading,
    /// When the filter was last replaced by hand: one replaced again at
    /// once is being typed.
    filter_replaced_at: Option<std::time::Instant>,
    /// A search laid out as a tree.
    found: FoundTree,
    /// The renames the pane followed (`follow_renamed`), each id before
    /// and after: what keeps one of its entries elsewhere (the window's
    /// player) reads those since it last looked (`renames_since`).
    renames: Renames,
    /// Whether it is its window's Folders pane (ADR-154): outside the
    /// window's tabs, listing folders alone (`OpenContext::folders_only`),
    /// taking no file (`admits`).
    folders: bool,
    /// The Folders pane's walks down to a folder (ADR-154): each folder on
    /// the way opened in place as its listing has it.
    walks: Vec<Walk>,
    /// Folders the Folders pane had open, waiting for the user to open the
    /// one above them under the root they were under (a drive's, a
    /// server's, ADR-154, 10; ADR-155, 8): opened then.
    waiting: Vec<Waiting>,
    /// The place key of each root something was open under, as a start
    /// gave it or the places named it: what the window remembers a folder
    /// under once its place is gone (a drive unplugged, ADR-149).
    pub(crate) root_keys: HashMap<EntryId, String>,
    /// The folders opened in place for an agent's call, not listed yet:
    /// each is opened as that call (`App::open_expanded`), whenever it is
    /// (a walk goes on at the pumps after the call). Taken as it opens.
    opened_as: HashMap<Location, crate::permissions::Privacy>,
    /// The agent's call the walk taken now goes on for (`advance_walks`):
    /// what it opens and releases is that call's.
    walking_as: Option<crate::permissions::Privacy>,
    /// The folders kept from the last start (`waiting`) that a folder
    /// opened for an agent's call released, until each is opened: refused
    /// to the agent, they are the user's still and wait again.
    released_to_agent: HashMap<PathBuf, Option<EntryId>>,
}

/// A walk of the Folders pane down to a folder (ADR-154): the root holding
/// it, then each folder on the way, opened in place as the listing of the
/// one above has it; the last selected (the folder the files show) or
/// opened in place (as it was left).
#[derive(Clone)]
pub(crate) struct Walk {
    pub(crate) to: PathBuf,
    pub(crate) select: bool,
    /// Under which root it goes.
    pub(crate) under: Under,
    /// The agent's call it goes on for, queued in that call or released by
    /// a folder that call opened: what it opens is opened as that call.
    pub(crate) asked_by: Option<crate::permissions::Privacy>,
}

/// Under which root a walk of the Folders pane goes (ADR-155, 7 and 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    /// The deepest root holding the folder, open or not: a section's
    /// tree following the files (ADR-154, 8), an agent's reveal.
    Any,
    /// The deepest root open holding it, or, for a walk that selects, the
    /// root that is the folder: the files followed under the places, what
    /// a start reopens. None open: the walk goes nowhere.
    Open,
    /// This root, the row of a place unfolded.
    Root(EntryId),
}

/// A folder the Folders pane had open, waiting for the user to open the
/// one above it, and the root it was open under, if known (ADR-155, 8).
type Waiting = (PathBuf, Option<EntryId>);

/// What of `waiting` opening `folder` in place under `root` releases
/// (ADR-154, 10), and what still waits: a folder below it on its volume
/// (`reach::volume_of`, the table in memory, nothing read), kept under
/// that root (ADR-155, 8). A drive or a server mounted below it keeps its
/// folders waiting for its own root, or a folder of its own above them,
/// to be opened: opening `/`, restored at the start, wakes no other disk
/// and reads no server; a folder kept under Home waits for Home, not for
/// another place holding it. The folder opened waits no more.
fn released_by(
    waiting: Vec<Waiting>,
    folder: &Path,
    root: EntryId,
) -> (Vec<Waiting>, Vec<Waiting>) {
    let volume = crate::fs::reach::volume_of(folder);
    waiting
        .into_iter()
        .filter(|(waits, _)| waits != folder)
        .partition(|(waits, under)| {
            waits.starts_with(folder)
                && under.is_none_or(|under| under == root)
                && crate::fs::reach::volume_of(waits) == volume
        })
}

/// How far a walk went.
enum Walked {
    /// Reached.
    Done,
    /// Never to be reached as things are: a folder on the way is gone (or
    /// named otherwise, on a volume that ignores case), or could not be
    /// opened or listed.
    Unreached,
    /// A listing on the way is not there or not complete yet.
    Wait,
    /// No root shown holds it.
    Rootless,
}

/// The renames a pane followed, the latest [`RENAMES_KEPT`], and how many it
/// ever followed, which numbers them.
#[derive(Debug, Default)]
struct Renames {
    kept: VecDeque<(EntryId, EntryId)>,
    followed: u64,
}

impl Renames {
    /// `renamed` followed: counted, and only the latest kept, so a rename
    /// of a whole folder leaves no room for all of it held for the pane's
    /// life.
    fn note(&mut self, renamed: &[(EntryId, EntryId)]) {
        self.followed += renamed.len() as u64;
        let newest = &renamed[renamed.len().saturating_sub(RENAMES_KEPT)..];
        let over = (self.kept.len() + newest.len()).saturating_sub(RENAMES_KEPT);
        self.kept.drain(..over);
        self.kept.extend(newest.iter().copied());
    }
}

/// The renames a pane keeps for what follows them from beside it: one
/// reader that looks less often than a folder renames this many loses the
/// oldest.
const RENAMES_KEPT: usize = 1024;

/// A search laid out as the tree of its folders (`found_tree`), while a
/// view shows it so.
#[derive(Default)]
struct FoundTree {
    wanted: bool,
    made: Option<crate::found_tree::Made>,
    made_times: u64,
    /// The flat order the tree shown was made of, and one being made of.
    from: Option<Arc<[EntryId]>>,
    working: bool,
    answer: Arc<parking_lot::Mutex<Option<FoundAnswer>>>,
    /// The folders on the way read so far.
    known: Arc<parking_lot::Mutex<HashMap<PathBuf, Entry>>>,
    /// The folders closed in it, and how many times that changed.
    folded: crate::hashing::Set<EntryId>,
    folds: u64,
    cancel: CancelToken,
    /// The rows shown, what they were made of.
    shown: parking_lot::Mutex<Option<FoundShown>>,
}

/// The flat order a tree was made of, and the tree.
pub type FoundAnswer = (Arc<[EntryId]>, FoundMade);

/// A tree made, on its way to the pane.
#[derive(Debug)]
pub struct FoundMade(pub(crate) crate::found_tree::Made);

/// A tree's rows as shown, and what made them.
struct FoundShown {
    /// What says that a row may be gone from what was found: never a hit
    /// arriving, which waits for the next tree.
    gone: (u64, u64, u64),
    folds: u64,
    made: u64,
    order: Arc<[EntryId]>,
}

/// A pane's search to lay out as a tree, on a worker.
pub struct FoundAsked {
    pub pane: PaneId,
    pub open: Arc<dyn OpenLocation>,
    pub root: PathBuf,
    pub flat: Arc<[EntryId]>,
    pub ascending: bool,
    pub answer: Arc<parking_lot::Mutex<Option<FoundAnswer>>>,
    pub known: Arc<parking_lot::Mutex<HashMap<PathBuf, Entry>>>,
    pub cancel: CancelToken,
}

impl std::fmt::Debug for FoundAsked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FoundAsked")
            .field("pane", &self.pane)
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl FoundAsked {
    /// Make the tree and leave it for the pane's next pump: whether there
    /// is one to take.
    pub fn run(&self) -> bool {
        let hits: Vec<(EntryId, PathBuf)> = self
            .flat
            .iter()
            .filter_map(|id| Some((*id, self.open.path_of(*id)?)))
            .collect();
        let mut statter = crate::fs::Statter::default();
        let made = crate::found_tree::make(
            &self.root,
            &hits,
            self.ascending,
            &mut |path| statter.stat(path),
            &mut self.known.lock(),
            &|| self.cancel.is_cancelled(),
        );
        let Some(made) = made else { return false };
        *self.answer.lock() = Some((Arc::clone(&self.flat), FoundMade(made)));
        true
    }
}

impl FoundTree {
    fn reset(&mut self) {
        self.cancel.cancel();
        *self = FoundTree {
            wanted: self.wanted,
            ..FoundTree::default()
        };
    }

    /// The tree when it is the one shown.
    fn shown(&self) -> Option<&crate::found_tree::Made> {
        self.made.as_ref().filter(|_| self.wanted)
    }
}

/// The id a tree lends its folders on the way under.
const FOUND_TREE: &str = "found-tree";

/// How long a lens being typed waits before folders are looked into: each
/// key would read another lens.
const TYPED_LENS_WAITS: std::time::Duration = std::time::Duration::from_millis(300);

/// How long the view stays as it was when a lens comes, for the first
/// answers about its folders: most come at once, and the view then changes
/// once. What takes longer comes after, as a search's results do.
pub(crate) const VIEW_KEPT: std::time::Duration = std::time::Duration::from_millis(150);

/// What a pane found out of the folders it shows under its lens: a folder
/// shows once a search of it found something (`LeadsAsked`), as a search's
/// results come. The slow answers are the folders that lead nowhere, a
/// search of one ending only at its last file, and those change nothing
/// on the screen. A folder that cannot be looked into stands from the
/// start (`Pane::folders_to_ask`).
#[derive(Default)]
struct Leading {
    /// The folders asked about, answered or not, each with the ask that
    /// last did: an answer from any other is out of date.
    asked: crate::hashing::Map<EntryId, u64>,
    /// Those not found to lead anywhere, or not yet: not shown.
    unproved: crate::hashing::Set<EntryId>,
    /// Answers waiting for the next pump: a folder, its ask, whether it
    /// leads anywhere.
    answers: LeadsAnswers,
    /// Ends with the lens, the location, or the pane.
    cancel: CancelToken,
    /// What the folders were last looked over at.
    looked: Option<LeadingKey>,
    /// Each listing's version the rows were last looked over at.
    at: Vec<(u64, u64)>,
    /// The rows being looked over for folders to ask about.
    pass: Option<LeadsPass>,
    /// The lens was typed: what is asked of it waits a moment.
    typed: bool,
    /// The folders asked about still to be answered.
    waiting: crate::hashing::Set<EntryId>,
    /// Every folder is to be asked about, not only those new here.
    again: bool,
    /// Folders to ask about again, by name: what a plan changed is below
    /// them (`Pane::ask_again_above`).
    again_of: crate::hashing::Set<EntryId>,
    /// What is asked next is looked at, never remembered by an index: a
    /// plan's changes, F5.
    fresh: bool,
    /// The asks under way, by number.
    jobs: crate::hashing::Map<u64, LeadsJob>,
    asks: u64,
    /// Folders left out or shown since what is shown was last looked over.
    moved: Vec<EntryId>,
    /// What folders still being asked about were renamed to, while their
    /// answers come under the id they went out with.
    renamed: crate::hashing::Map<EntryId, EntryId>,
    /// The view as it was, until the first answers come.
    kept: Option<KeptView>,
}

/// An ask under way: ended when every folder it was asked about was asked
/// about again.
struct LeadsJob {
    cancel: CancelToken,
    /// How many of its folders are still its to answer.
    left: usize,
}

/// A look over the rows for the folders to ask about (`Pane::folders_to_ask`),
/// at most `PUMP_BUDGET` at a time: a folder of folders (`/nix/store`) has
/// hundreds of thousands.
struct LeadsPass {
    rows: Arc<[EntryId]>,
    /// The next row to look at.
    next: usize,
    ask: u64,
    /// Every row asked about, not only those new here.
    again: bool,
    /// The rows to ask about again by name.
    named: crate::hashing::Set<EntryId>,
    /// The folders opened in place: what is opened stands until nothing is
    /// found in it (`Pane::folders_to_ask`).
    opened: crate::hashing::Set<EntryId>,
    /// What it found to ask about.
    folders: Vec<(EntryId, PathBuf)>,
    /// Whether the folders it has not reached yet are kept from showing.
    hiding: Hiding,
    fresh: bool,
}

/// Whether folders not reached yet by a look over the rows are shown.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hiding {
    /// Not a first look (`Leading::again`, what arrived): nothing moves.
    Never,
    /// A first look of a location or a lens: should it take more than one
    /// pump, the folders it has not reached yet do not show meanwhile.
    Soon,
    Now,
}

/// What a pane went on showing while a new lens's first answers came.
struct KeptView {
    filter: Option<Arc<str>>,
    read: Option<Arc<ReadFilter>>,
    unproved: crate::hashing::Set<EntryId>,
    until: std::time::Instant,
}

impl Leading {
    /// Forget the folders' answers: the work under way ends with them.
    fn reset(&mut self) {
        self.cancel.cancel();
        *self = Leading::default();
    }

    /// Ask about every folder again, answers given standing until new ones
    /// come; what was still being looked into is looked into anew.
    fn start_again(&mut self) {
        self.cancel.cancel();
        self.cancel = CancelToken::new();
        self.answers = Arc::default();
        self.waiting.clear();
        self.jobs.clear();
        self.pass = None;
        self.renamed.clear();
        self.again = true;
    }

    /// The filter entries are shown by: the one kept while it is, or
    /// `text` as `read` tests it.
    fn filter<'a>(
        &'a self,
        text: Option<&'a str>,
        read: Option<&'a ReadFilter>,
    ) -> Option<Test<'a>> {
        match &self.kept {
            Some(kept) => Test::of(
                kept.filter.as_deref(),
                kept.read.as_deref(),
                &kept.unproved,
                None,
            ),
            None => Test::of(
                text,
                read,
                &self.unproved,
                self.pass
                    .as_ref()
                    .is_some_and(|p| p.hiding == Hiding::Now)
                    .then_some(&self.asked),
            ),
        }
    }

    /// `id` is asked about by `ask`: what asked before it no longer has
    /// to answer it, and goes once it has nothing left to answer.
    fn asked_by(&mut self, id: EntryId, ask: u64) {
        let before = self.asked.insert(id, ask);
        if let Some(before) = before.filter(|before| *before != ask)
            && let Some(job) = self.jobs.get_mut(&before)
        {
            job.left = job.left.saturating_sub(1);
            if job.left == 0 {
                job.cancel.cancel();
                self.jobs.remove(&before);
            }
        }
    }

    /// A folder renamed keeps what was found of it: a new name is no new
    /// folder to prove. Its answers, still under its id, follow it.
    fn rekey(&mut self, renamed: &[(EntryId, EntryId)]) {
        for (before, after) in renamed {
            if let Some(ask) = self.asked.remove(before) {
                self.asked.insert(*after, ask);
                self.renamed.insert(*before, *after);
                if self.waiting.remove(before) {
                    self.waiting.insert(*after);
                }
                if self.unproved.remove(before) {
                    self.unproved.insert(*after);
                }
                // Renamed again: what was to come under the first id ends
                // up here too.
                for end in self.renamed.values_mut() {
                    if *end == *before {
                        *end = *after;
                    }
                }
            }
        }
    }

    /// An answer came for `id`, by `ask`: whether it is the one awaited.
    fn answered(&mut self, id: EntryId, ask: u64) -> bool {
        if self.asked.get(&id) != Some(&ask) {
            return false;
        }
        self.waiting.remove(&id);
        if let Some(job) = self.jobs.get_mut(&ask) {
            job.left = job.left.saturating_sub(1);
            if job.left == 0 {
                self.jobs.remove(&ask);
            }
        }
        true
    }
}

/// A folder, the ask that asked (`LeadsJob`), and whether it leads anywhere.
pub type LeadsAnswers = Arc<parking_lot::Mutex<Vec<(EntryId, u64, bool)>>>;

/// The folders on the way to what a plan changed, each with the folder
/// holding it and its name, once each: what a pane's lens may have
/// something new below (`Pane::ask_again_above`). A pane shows a folder by
/// the path it reached it at: changes named through another (a link's) ask
/// nothing there, as a search's check of a plan's changes.
pub(crate) struct FoldersAbove<'a> {
    by_folder: crate::hashing::Map<&'a Path, crate::hashing::Set<&'a OsStr>>,
}

impl<'a> FoldersAbove<'a> {
    pub(crate) fn of(changes: &'a [crate::op::Change]) -> Self {
        let mut by_folder: crate::hashing::Map<&Path, crate::hashing::Set<&OsStr>> =
            crate::hashing::Map::default();
        for path in changes.iter().flat_map(crate::op::Change::paths) {
            let mut at = path;
            while let (Some(parent), Some(name)) = (at.parent(), at.file_name()) {
                // Seen: so was every folder above it.
                if !by_folder.entry(parent).or_default().insert(name) {
                    break;
                }
                at = parent;
            }
        }
        FoldersAbove { by_folder }
    }
}

/// What decides which folders a pane has to ask about.
#[derive(Clone, Copy, PartialEq, Eq)]
struct LeadingKey {
    listing: (u64, u64),
    tree: u64,
    show_hidden: bool,
}

/// Folders to look into for what a pane's lens keeps
/// (`Pane::folders_to_ask`): whether each leads to something
/// (`registry::LeadsBelow`), answered by a worker.
#[derive(Debug)]
pub struct LeadsAsked {
    pub pane: PaneId,
    pub words: Arc<str>,
    pub folders: Vec<(EntryId, PathBuf)>,
    pub show_hidden: bool,
    pub answers: LeadsAnswers,
    /// What says which ask an answer is from.
    pub ask: u64,
    pub cancel: CancelToken,
    /// How long to wait first: a lens being typed changes at each key.
    pub wait: std::time::Duration,
    /// The view is kept until the first answers come (`VIEW_KEPT`).
    pub keeps_view: bool,
    /// Walked, an index's memory set aside: what changed is looked at
    /// (a plan's changes, F5).
    pub fresh: bool,
}

/// The filtered order, and what made it: what the filter keeps of every
/// entry listed, tested again only for those that arrived or changed since
/// (`Listing::updated_since`), so a narrowing that reads metadata tests a
/// batch of it rather than the whole folder at each batch.
struct FilterCache {
    /// The version of the filter's test it tested with.
    filter: u64,
    /// Each listing tested, the shown one's then the opened folders', by
    /// its id, with the version it was tested at.
    at: Vec<(u64, u64)>,
    /// The entries listed that the filter keeps, of every listing in `at`
    /// (with some that went since, until it is made again).
    kept: crate::hashing::Set<EntryId>,
    /// The folders it keeps that the lens does not keep by themselves:
    /// shown only as the way to what is below (`Pane::only_leads`), asked
    /// of the lens once per change of each, never per row drawn.
    dimmed: crate::hashing::Set<EntryId>,
    /// The order filtered (by identity), and what it kept of it.
    from: Arc<[EntryId]>,
    order: Arc<[EntryId]>,
    /// What it kept moved since `order` was made (answers about folders).
    stale: bool,
}

/// Test again, for `cache`, what arrived in `listings` or changed there
/// since it was made: whether what it keeps moved. `None` when it is not
/// theirs (another filter, other listings), when one no longer keeps what
/// changed that far back, or when it holds many more entries than are
/// listed (those that went since): it is made again.
fn retest(
    cache: &mut FilterCache,
    filter: u64,
    listings: &[&Listing],
    keeps: impl Fn(&Entry) -> bool,
    dims: impl Fn(&Entry) -> bool,
) -> Option<bool> {
    let listed: usize = listings.iter().map(|l| l.len()).sum();
    if cache.filter != filter
        || cache.kept.len() > 2 * listed + 1024
        || cache.at.len() != listings.len()
        || cache
            .at
            .iter()
            .zip(listings)
            .any(|((id, _), l)| *id != l.id())
    {
        return None;
    }
    let mut moved = false;
    for ((_, at), listing) in cache.at.iter_mut().zip(listings) {
        if *at == listing.version() {
            continue;
        }
        for id in listing.updated_since(*at)? {
            let entry = listing.get(id);
            moved |= if entry.is_some_and(&keeps) {
                cache.kept.insert(id)
            } else {
                cache.kept.remove(&id)
            };
            if entry.is_some_and(&dims) {
                cache.dimmed.insert(id);
            } else {
                cache.dimmed.remove(&id);
            }
        }
        *at = listing.version();
    }
    Some(moved)
}

/// What decides which entries a pane shows, metadata aside: the selection
/// is looked over again after a pump only once one of these moved
/// (`Pane::retain_changed`), or, while a filter reads metadata, for what
/// changed of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RetainKey {
    /// The listing shown, and its `shown_version`.
    listing: (u64, u64),
    tree: u64,
    filter: u64,
    show_hidden: bool,
    /// The selection as it was looked over.
    selection: u64,
    /// What a view lent (`Lent::version`).
    lent: u64,
}

/// The selection as last looked over (`Pane::retain_changed`): what decided
/// it, and each listing's version then (the shown one's first).
struct Retained {
    key: RetainKey,
    at: Vec<(u64, u64)>,
}

/// A pane's lens (ADR-107): what filters it that the listing can decide
/// of a file (a kind, an extension, a tag, a date, a size, a rating),
/// kept as the pane shows other locations until it is taken off (a
/// pill's ×, Escape). A folder, the trash or a tag's place is filtered
/// by it (`Pane::carry`); a search holds it in its own terms
/// (`LocationProvider::lensed`). What it means is its reader's (the query
/// plugin's): the core keeps its words and asks its test of each file.
/// A folder is shown once a search of it found what it keeps, so what is
/// under it can be reached (`Pane::folders_to_ask`).
#[derive(Clone)]
pub struct Lens {
    /// Its words, in its reader's language (`kind:image modified:2024`).
    pub words: Arc<str>,
    /// The facets it sets (`kind`, `modified`), which Quick filters do
    /// not offer again.
    pub set: Vec<String>,
    /// Whether a file is shown. One it cannot tell yet (its metadata is
    /// still to come) is not, until it can.
    pub keeps: Arc<dyn Fn(&Entry) -> bool + Send + Sync>,
    /// Whether it asks what the files' metadata says (a tag, a size): a
    /// kind or an extension is read from the name.
    pub metadata: bool,
    /// When its words read otherwise (`modified:today` at midnight): it
    /// is read again then (`App::read_filters_again`).
    pub next_change: Option<std::time::SystemTime>,
}

impl std::fmt::Debug for Lens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lens")
            .field("words", &self.words)
            .finish_non_exhaustive()
    }
}

impl Lens {
    /// Whether `entry` is shown: a folder always is.
    pub fn shows(&self, entry: &Entry) -> bool {
        entry.is_dir() || (self.keeps)(entry)
    }
}

/// What of the pane's lens a location whose own terms hold one (a search)
/// is asked to take (`LocationProvider::lensed`, ADR-107).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bring {
    /// The pane's lens, added to its terms: a facet they set is their own.
    Added,
    /// Nothing: its terms say its lens whole (typed, kept, or a step of
    /// the history shown again as it was, ADR-109).
    Nothing,
}

/// How a location takes the lens a pane brings into it
/// (`LocationProvider::lensed`).
#[derive(Clone, Debug)]
pub enum Lensed {
    /// The pane filters what it lists by the lens (a folder, the trash, a
    /// tag's place): the lens's words are its filter.
    Filters(Option<Lens>),
    /// The location's own terms hold it (a search): the pane filters
    /// nothing, and this is its lens.
    Holds(Option<Lens>),
    /// A location that holds none, shown as it was left or kept
    /// (ADR-109): filtered by that text as its reader reads it (`None`:
    /// names), or by nothing.
    AsLeft(Option<(Arc<str>, Option<ReadFilter>)>),
}

/// What filtered a step of a pane's history when the pane left it
/// (`Pane::filter_at`, ADR-109): its text, and whether its reader read a
/// lens in it, which only that reader can tell: with no reader, a filter
/// that held one shows nothing, one of names its names (ADR-107 rule 9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepFilter {
    pub text: Arc<str>,
    pub lens: bool,
}

/// What the pane had at a step of its history when it left it.
#[derive(Clone, Debug, Default)]
pub(crate) struct StepLeft {
    /// The entry the cursor was on.
    cursor: Option<EntryId>,
    /// What filtered it: a search's own terms say the rest.
    filter: Option<StepFilter>,
}

impl StepLeft {
    pub(crate) fn filter(&self) -> Option<&StepFilter> {
        self.filter.as_ref()
    }
}

/// What words typed over a folder keep, as the filter's reader read them
/// (ADR-098, the query plugin's): a test of what the listing knows, never
/// of the file. A word finds names, of folders too; any other term holds
/// for files, and a folder shows for what a search of it finds, as a lens
/// keeps them.
#[derive(Clone)]
pub struct ReadFilter {
    /// Whether an entry is shown. A file it cannot tell yet (its metadata
    /// is still to come) is not, until it can.
    pub keeps: Arc<dyn Fn(&Entry) -> bool + Send + Sync>,
    /// What only a search can tell (what files contain, where they were
    /// taken), left out until Enter: said where the count is.
    pub waits: Vec<crate::words::Words>,
    /// Whether it asks what the files' metadata says: the pane asks for
    /// every file's.
    pub metadata: bool,
    /// What of it is a lens (ADR-107), kept when the pane shows another
    /// location; the rest (words that find names) goes.
    pub lens: Option<Lens>,
    /// When its words read otherwise (`modified:today` at midnight): it
    /// is read again then (`App::read_filters_again`).
    pub next_change: Option<std::time::SystemTime>,
}

impl std::fmt::Debug for ReadFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadFilter")
            .field("waits", &self.waits)
            .field("lens", &self.lens)
            .finish_non_exhaustive()
    }
}

impl ReadFilter {
    /// The filter a lens is alone: what a pane brings into a location
    /// that does not hold it.
    pub fn of_lens(lens: Lens) -> Self {
        let keeps = Arc::clone(&lens.keeps);
        ReadFilter {
            keeps: Arc::new(move |entry| entry.is_dir() || keeps(entry)),
            waits: Vec::new(),
            metadata: lens.metadata,
            next_change: lens.next_change,
            lens: Some(lens),
        }
    }
}

/// Whether a pane shows an entry, by its id: listed by `listing` or one
/// opened in place (`kept`, `expanded`), shown by its listing (hidden
/// files, companions), and kept by the filter (its lens with it).
fn shows<'a>(
    listing: &'a Listing,
    kept: &'a [Kept],
    expanded: &'a [Opened],
    lent: &'a Lent,
    filter: Option<TextFilter<'a>>,
    sort: SortSpec,
) -> impl Fn(EntryId) -> bool + 'a {
    let top = listing.shows(sort);
    let opened: Vec<_> = opened(kept, expanded)
        .map(|(_, k)| (&k.listing, k.listing.shows(sort)))
        .collect();
    move |id| {
        let found = std::iter::once((listing, &top as &dyn Fn(EntryId) -> bool))
            .chain(
                opened
                    .iter()
                    .map(|(l, shows)| (*l, shows as &dyn Fn(EntryId) -> bool)),
            )
            .find_map(|(l, shows)| l.get(id).map(|e| (e, shows(id))));
        match found {
            Some((e, true)) => filter.as_ref().is_none_or(|f| f.keeps(e)),
            Some((_, false)) => false,
            // What a view draws is shown while it lends it, whatever
            // filters the listing: the view drew it.
            None => lent.entries.contains_key(&id),
        }
    }
}

/// An entry a view lends the pane ([`Pane::lend`], ADR-116): the entry as
/// the view knows it, where it is, and what the view saw of it.
#[derive(Clone, Debug)]
pub struct Loaned {
    pub entry: Entry,
    pub path: PathBuf,
    /// What the view saw of it as it drew it (its size and its last
    /// change, say), as one number: lent again as it was seen, it keeps
    /// what was read of it; seen otherwise, it is read again once
    /// selected.
    pub seen: u64,
}

/// Entries a view draws beside what the pane lists, lent while it draws
/// them (ADR-116): each by its id, with where it is.
#[derive(Default)]
struct Lent {
    /// The view that lent them (`ViewSpec::id`): they go with it, its
    /// plugin turned off (`App::unregister_owner`).
    by: Option<Arc<str>>,
    entries: crate::hashing::Map<EntryId, Loan>,
    /// The entries lent of each file: what [`Pane::entry_at`] finds one
    /// by, with its path.
    of_file: crate::hashing::Map<crate::FileId, Vec<EntryId>>,
    /// Changes at each lending that changes what is lent and as the pane
    /// lets go of it, never as what is lent is read
    /// (`Pane::lent_version`): never back to a version a view was told.
    version: u64,
}

/// An entry lent, where it is, what the view saw of it, and whether it
/// was read since it was lent as seen: one lent again as it was seen
/// keeps its reading; one seen otherwise keeps what was read of it, read
/// again once selected.
struct Loan {
    entry: Entry,
    path: PathBuf,
    seen: u64,
    read: bool,
    /// The version (`Lent::version`) it was last to be read since: a
    /// reading asked before it is of an entry seen otherwise, and is not
    /// taken as its own.
    since: u64,
}

impl Lent {
    /// Nothing lent any more: another location shown, the pane dormant.
    fn let_go(&mut self) {
        self.by = None;
        self.entries.clear();
        self.of_file.clear();
        self.version += 1;
    }

    /// Index what is lent by file, for `Pane::entry_at`.
    fn index(&mut self) {
        self.of_file.clear();
        for id in self.entries.keys() {
            self.of_file.entry(id.file).or_default().push(*id);
        }
    }

    /// `id` no longer lent (found gone).
    fn remove(&mut self, id: EntryId) -> bool {
        if self.entries.remove(&id).is_none() {
            return false;
        }
        if let Some(ids) = self.of_file.get_mut(&id.file) {
            ids.retain(|other| *other != id);
            if ids.is_empty() {
                self.of_file.remove(&id.file);
            }
        }
        true
    }
}

/// The entries lent before that went (`gone`), each with the one lent in
/// its place among those that came, as a listing pairs them
/// (`ListingEvent::Renamed`): a file of one name gone under it and come
/// under another (renamed, or moved within what the view draws), else a
/// name another file took (an editor saving writes a new file and renames
/// it onto the name). What the pane keeps by entry follows each pair.
fn lent_renamed(gone: impl Iterator<Item = EntryId>, came: &[EntryId]) -> Vec<(EntryId, EntryId)> {
    use crate::hashing::{Map, Set};
    // Each file by how many of its names went or came, and the last.
    let count = |ids: &mut dyn Iterator<Item = EntryId>| {
        let mut files: Map<crate::FileId, (usize, EntryId)> = Map::default();
        for id in ids {
            let seen = files.entry(id.file).or_insert((0, id));
            seen.0 += 1;
            seen.1 = id;
        }
        files
    };
    let gone: Vec<EntryId> = gone.collect();
    let went = count(&mut gone.iter().copied());
    let arrived = count(&mut came.iter().copied());
    let mut renamed = Vec::new();
    let mut paired: Set<EntryId> = Set::default();
    for &new in came {
        if let (Some((1, old)), Some((1, _))) = (went.get(&new.file), arrived.get(&new.file)) {
            renamed.push((*old, new));
            paired.insert(*old);
            paired.insert(new);
        }
    }
    let mut named: Map<u64, EntryId> = gone
        .iter()
        .filter(|id| !paired.contains(id))
        .map(|id| (id.at, *id))
        .collect();
    for &new in came.iter().filter(|id| !paired.contains(id)) {
        if let Some(old) = named.remove(&new.at) {
            renamed.push((old, new));
        }
    }
    renamed
}

/// What another program's dialog takes (ADR-141, 6): the files its
/// filter in use admits (`takes`); a folder always shows, the way to them.
/// Set on the pane apart from its filter (`Pane::set_admits`), which the
/// user types while choosing: both hold. What it does not take is left
/// out, or shown dimmed where it `dims` (a dialog choosing folders: its
/// files say where one is, and none is chosen; ADR-144, 9).
#[derive(Clone)]
pub struct Admits {
    pub takes: Arc<dyn Fn(&Entry) -> bool + Send + Sync>,
    pub dims: bool,
}

impl Admits {
    /// What the filter takes, the rest left out.
    pub fn taking(takes: impl Fn(&Entry) -> bool + Send + Sync + 'static) -> Admits {
        Admits {
            takes: Arc::new(takes),
            dims: false,
        }
    }

    /// Folders alone taken, files shown dimmed (ADR-144, 9).
    pub fn folders() -> Admits {
        Admits {
            takes: Arc::new(|_| false),
            dims: true,
        }
    }

    /// Whether `entry` is taken: a folder always.
    fn takes(&self, entry: &Entry) -> bool {
        entry.is_dir() || (self.takes)(entry)
    }

    /// Whether `entry` shows: taken, or dimmed.
    fn admits(&self, entry: &Entry) -> bool {
        self.dims || self.takes(entry)
    }
}

impl std::fmt::Debug for Admits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Admits")
    }
}

/// The pane's filters as they are asked of each entry: the text's test,
/// and what a dialog admits.
struct TextFilter<'a> {
    test: Option<Test<'a>>,
    admits: Option<&'a Admits>,
}

impl<'a> TextFilter<'a> {
    fn of(test: Option<Test<'a>>, admits: Option<&'a Admits>) -> Option<Self> {
        (test.is_some() || admits.is_some()).then_some(TextFilter { test, admits })
    }

    fn keeps(&self, entry: &Entry) -> bool {
        self.test.as_ref().is_none_or(|test| test.keeps(entry))
            && self.admits.is_none_or(|admits| admits.admits(entry))
    }
}

/// The pane's filters, of its fields: borrowed apart from the rest of it.
fn filters<'a>(
    leading: &'a Leading,
    text: Option<&'a str>,
    read: Option<&'a ReadFilter>,
    admits: Option<&'a Admits>,
) -> Option<TextFilter<'a>> {
    TextFilter::of(leading.filter(text, read), admits)
}

/// The pane's filter as it is asked of each entry: its reader's test, or
/// names that hold the text.
enum Test<'a> {
    Names(NameFilter),
    /// Its reader's test, the folders not found to lead anywhere, and,
    /// while a first look over the rows takes more than a pump, those it
    /// has reached: a folder it has not does not show yet.
    Read(
        &'a ReadFilter,
        &'a crate::hashing::Set<EntryId>,
        Option<&'a crate::hashing::Map<EntryId, u64>>,
    ),
}

impl<'a> Test<'a> {
    fn of(
        text: Option<&'a str>,
        read: Option<&'a ReadFilter>,
        unproved: &'a crate::hashing::Set<EntryId>,
        reached: Option<&'a crate::hashing::Map<EntryId, u64>>,
    ) -> Option<Self> {
        match (text, read) {
            (Some(_), Some(read)) => Some(Test::Read(read, unproved, reached)),
            (Some(text), None) => Some(Test::Names(NameFilter::new(text))),
            (None, _) => None,
        }
    }

    fn keeps(&self, entry: &Entry) -> bool {
        match self {
            // Either name of a folder the system shows by its own
            // (ADR-139, 16), or of a tag's place by its label (ADR-175).
            Test::Names(names) => {
                names.holds(&entry.name)
                    || (entry.drawn_name() != entry.name && names.holds(entry.drawn_name()))
            }
            Test::Read(read, unproved, reached) => {
                let waits = unproved.contains(&entry.id)
                    || reached.is_some_and(|reached| {
                        entry.kind == crate::entry::EntryKind::Directory
                            && !entry.is_place()
                            && !entry.is_package()
                            && !reached.contains_key(&entry.id)
                    });
                (read.keeps)(entry)
                    && (!waits || read.lens.as_ref().is_none_or(|lens| (lens.keeps)(entry)))
            }
        }
    }
}

/// Whether folder `entry` is shown only as the way to what `lens` keeps.
fn dimmed(lens: &Lens, entry: &Entry) -> bool {
    entry.is_dir() && !entry.is_place() && !(lens.keeps)(entry)
}

/// Whether the pane shows `entry`: the filter keeps it.
fn shown(filter: Option<&TextFilter>, entry: &Entry) -> bool {
    filter.is_none_or(|f| f.keeps(entry))
}

/// Whether `name` holds `filter`: anywhere in it, case ignored unless the
/// filter has a capital. For many names, make a [`NameFilter`] once.
pub fn name_holds(name: &OsStr, filter: &str) -> bool {
    NameFilter::new(filter).holds(name)
}

/// A name filter made once for the names it is asked about (every entry of
/// a folder at each keystroke): the words a search finds names with
/// (`name_match`, in both their forms), case ignored unless the text has a
/// capital. An ASCII name is then compared byte by byte, without an
/// allocation.
pub struct NameFilter {
    words: crate::name_match::NameMatch,
}

impl NameFilter {
    pub fn new(text: &str) -> Self {
        NameFilter {
            words: crate::name_match::NameMatch::words(text, text.chars().any(char::is_uppercase)),
        }
    }

    /// Whether `name` holds it: anywhere in it, case ignored unless it has
    /// a capital, composed or decomposed.
    pub fn holds(&self, name: &OsStr) -> bool {
        self.words.matches(name)
    }
}

impl Pane {
    fn new(id: PaneId) -> Self {
        Pane {
            id,
            open: None,
            location_lifetime: CancelToken::new(),
            shown_lifetime: CancelToken::new(),
            going: CancelToken::new(),
            listed_hidden: None,
            listing: Listing::default(),
            kept: Vec::new(),
            left: None,
            drawn: None,
            drawn_left: None,
            selection: Selection::default(),
            sort: SortSpec::default(),
            own: None,
            own_folds: None,
            arranged: crate::location::Arranged::default(),
            kept_order: None,
            located: false,
            place_view: None,
            asked_view: None,
            keys: None,
            keys_for: None,
            history: Vec::new(),
            history_pos: 0,
            searches_left: Vec::new(),
            asleep: Asleep::LetsGo,
            left_at: Vec::new(),
            reveal: None,
            reveal_looked: None,
            opened_index: parking_lot::Mutex::new(None),
            restore: None,
            expanded: Vec::new(),
            expanded_version: 0,
            lent: Lent::default(),
            tree_version: 0,
            tree_members_version: 0,
            retained: None,
            order_cache: parking_lot::Mutex::new(None),
            groups_cache: parking_lot::Mutex::new(None),
            folds: Folds::default(),
            fold_cache: parking_lot::Mutex::new(None),
            folds_drawn: true,
            fields_asked: Vec::new(),
            states_asked: None,
            states_due: None,
            states_held: None,
            states_reading: None,
            states_asking: 0,
            states_said: None,
            fields_shown: Vec::new(),
            shown: parking_lot::Mutex::new(None),
            filter: None,
            read: None,
            filter_version: 0,
            filter_tested: 0,
            lens: None,
            admits: None,
            asked_by: None,
            filter_cache: parking_lot::Mutex::new(None),
            leading: Leading::default(),
            filter_replaced_at: None,
            found: FoundTree::default(),
            renames: Renames::default(),
            folders: false,
            walks: Vec::new(),
            waiting: Vec::new(),
            root_keys: HashMap::new(),
            opened_as: HashMap::new(),
            walking_as: None,
            released_to_agent: HashMap::new(),
        }
    }

    /// A pane that will show `location` when its tab is shown: dormant
    /// until then, with a history of that one location.
    fn dormant(id: PaneId, location: Location, sort: SortSpec) -> Self {
        let mut pane = Pane::new(id);
        pane.history.push(location);
        pane.sort = sort;
        pane.asked_by = crate::permissions::agent_call();
        pane
    }

    /// A window's Folders pane (ADR-154): it shows `roots`, the window's
    /// roots, and takes folders alone. Dormant until it is shown.
    fn folders(id: PaneId, roots: Location) -> Self {
        let mut pane = Pane::new(id);
        pane.history.push(roots);
        pane.folders = true;
        pane.admits = Some(Admits::taking(|_| false));
        pane
    }

    /// Whether it is its window's Folders pane (ADR-154): no tab's, listing
    /// folders alone.
    pub fn is_folders(&self) -> bool {
        self.folders
    }

    /// The agent's call its location waits to be opened as, once: see
    /// `asked_by`.
    pub(crate) fn take_asked_by(&mut self) -> Option<crate::permissions::Privacy> {
        self.asked_by.take()
    }

    /// Put back what `take_asked_by` took, the opening having failed.
    pub(crate) fn set_asked_by(&mut self, asked_by: Option<crate::permissions::Privacy>) {
        self.asked_by = asked_by;
    }

    /// Go on from the current step of `history` to `location`: the steps
    /// ahead go, and `left`, the entry the cursor was on, is kept for Back
    /// to select again.
    pub(crate) fn go_on(&mut self, location: Location, left: Option<EntryId>) {
        shown_moved();
        if !self.history.is_empty() {
            self.remember_left(self.history_pos, left);
            self.history.truncate(self.history_pos + 1);
        }
        self.left_at.truncate(self.history.len());
        self.history.push(location);
        self.history_pos = self.history.len() - 1;
    }

    /// Put `location` in place of the current step of `history`: where
    /// the location shown said it is reached (`ListingEvent::Redirect`).
    pub(crate) fn replace_here(&mut self, location: Location) {
        shown_moved();
        if let Some(step) = self.history.get_mut(self.history_pos) {
            *step = location;
        } else {
            self.history.push(location);
            self.history_pos = self.history.len() - 1;
        }
    }

    /// Take step `from` of `history` back, as if it had never been gone
    /// to: the step before, `location`, the one now shown, is current
    /// again, and the one taken back goes with those ahead of it. The entry
    /// the cursor was on when that step was left is selected again once the
    /// listing has it. A history that changed since `from` was read (a
    /// navigation from elsewhere meanwhile, an agent's) no longer has it
    /// there: what is shown is a step of its own, `left` kept for the step
    /// left, as `go_to` does.
    pub(crate) fn take_step_back(
        &mut self,
        from: usize,
        location: &Location,
        left: Option<EntryId>,
    ) {
        let Some(before) = from.checked_sub(1) else {
            return;
        };
        shown_moved();
        if self.history_pos != from || self.history.get(before) != Some(location) {
            self.go_on(location.clone(), left);
            return;
        }
        self.history.truncate(self.history_pos);
        self.left_at.truncate(self.history.len());
        self.history_pos = before;
        let again = self.left_at.get(before).and_then(|s| s.cursor).map(|id| {
            let mut selection = Selection::default();
            selection.set([id]);
            selection
        });
        self.set_restore(again);
    }

    /// Go to step `pos` of `history` (Back, Forward), which is `location`,
    /// the one now shown: `left`, the entry the cursor was on, is kept for
    /// the step left, and the entry the cursor was on when `pos` was left
    /// is selected again once the listing has it, as a link followed and
    /// gone back from expects. A history that changed since `pos` was read
    /// (a navigation from elsewhere meanwhile, an agent's) no longer has it
    /// there: what is shown is a step of its own.
    pub(crate) fn go_to(&mut self, pos: usize, location: &Location, left: Option<EntryId>) {
        shown_moved();
        if self.history.get(pos) != Some(location) {
            self.go_on(location.clone(), left);
            return;
        }
        self.remember_left(self.history_pos, left);
        self.history_pos = pos;
        let again = self.left_at.get(pos).and_then(|s| s.cursor).map(|id| {
            let mut selection = Selection::default();
            selection.set([id]);
            selection
        });
        self.set_restore(again);
    }

    fn remember_left(&mut self, pos: usize, left: Option<EntryId>) {
        self.left_at_mut(pos).cursor = left;
    }

    fn left_at_mut(&mut self, pos: usize) -> &mut StepLeft {
        if self.left_at.len() <= pos {
            self.left_at.resize(pos + 1, StepLeft::default());
        }
        &mut self.left_at[pos]
    }

    /// What filters the step shown, as Back and Forward show it again
    /// (ADR-109): its filter's text, and whether its reader read a lens in
    /// it. A search's own terms say the rest: `None` over one.
    fn step_filter(&self) -> Option<StepFilter> {
        self.filter.as_ref().map(|text| StepFilter {
            text: Arc::clone(text),
            lens: self.read.as_ref().is_some_and(|r| r.lens.is_some()),
        })
    }

    /// What filtered step `pos` of `history` when the pane left it, or
    /// filters it now for the step shown (ADR-109).
    pub fn filter_at(&self, pos: usize) -> Option<StepFilter> {
        if pos == self.history_pos {
            return self.step_filter();
        }
        self.left_at.get(pos).and_then(|s| s.filter.clone())
    }

    /// The step shown is left for another location: what filters it is
    /// kept for Back and Forward (ADR-109). Asked as every location is
    /// shown, before it takes the lens (`App::open_in`).
    pub(crate) fn leave_step(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let filter = self.step_filter();
        self.left_at_mut(self.history_pos).filter = filter;
    }

    /// What every step had when left, the step shown's filter as it is
    /// now: what a tab closed keeps (`App::close_tab`).
    pub(crate) fn steps_left(&self) -> Vec<StepLeft> {
        let mut steps = self.left_at.clone();
        steps.resize(self.history.len(), StepLeft::default());
        if let Some(here) = steps.get_mut(self.history_pos) {
            here.filter = self.step_filter();
        }
        steps
    }

    /// Give a pane what its steps had when left (`steps_left`): a tab
    /// closed, opened again. The step shown's filter is the caller's to
    /// set, read by its reader (`filter_as_left`).
    pub(crate) fn set_steps_left(&mut self, steps: Vec<StepLeft>) {
        self.left_at = steps;
    }

    /// Work tied to this location stops immediately on navigation or pane close.
    pub fn location_lifetime(&self) -> CancelToken {
        self.location_lifetime.child()
    }

    /// Work that waits on the location the pane shows through its tab's
    /// sleep, which ends `location_lifetime` (`suspend`): it stops once
    /// the pane shows another location (`replace_open`) or closes. What
    /// waits for the tab to be shown again to show what it found (a
    /// reveal, `Shell::wait_reveal`) lives by it.
    pub fn shown_lifetime(&self) -> CancelToken {
        self.shown_lifetime.child()
    }

    /// Work asked now that will show a location here once it is ready (a
    /// volume unlocked and mounted): its showing is the pane's, its own
    /// work (the mount) is not. The newest asked alone shows: asking ends
    /// the one before, and so does the pane showing another location
    /// (navigation, Back, Forward) or closing, as `shown_lifetime` (a
    /// tab's sleep does not). Shown through `App::navigate_going`.
    pub fn going(&mut self) -> CancelToken {
        self.going.cancel();
        self.going = self.shown_lifetime.child();
        self.going.clone()
    }

    /// Show `open` with `listing` (a new one, or a kept one going on as it
    /// was), and the lens as it takes it (`lensed`, ADR-107). The location
    /// shown before waits in `left` for the view to keep it or let it go
    /// (`App::keep_locations`); whatever waited there goes.
    pub(crate) fn replace_open(
        &mut self,
        open: Arc<dyn OpenLocation>,
        listing: Listing,
        lensed: Lensed,
    ) {
        shown_moved();
        self.location_lifetime.cancel();
        self.location_lifetime = CancelToken::new();
        self.shown_lifetime.cancel();
        self.shown_lifetime = CancelToken::new();
        // What the window could draw no more goes, whether or not a window
        // draws this pane: a tab not shown says nothing (`drawn`).
        self.drawn_left.take_if(|drawn| drawn.over());
        let old_listing = std::mem::replace(&mut self.listing, listing);
        // Left while the window draws it: the folders opened in place in
        // it are drawn with it, until the window draws another (ADR-163).
        if self.drawn == Some(old_listing.id()) {
            self.opened_to_drawn();
        }
        // What waited to be kept or let go of goes (two steps quicker than
        // a sync), kept for the window where it is what it draws.
        if let Some(left) = self.left.take() {
            self.let_go_of(left);
        }
        // The folder left keeps the order it was shown in, if it remembers
        // one: as a column, it does not move.
        let order = self.keeps_order().then(|| Order::of(self.sort));
        self.left = self
            .open
            .replace(open)
            .map(|old| Kept::new(old, old_listing, order).listed_as(self.listed_hidden));
        // Nothing of the old location survives, the cursor included.
        self.selection = Selection::default();
        self.reveal = None;
        self.restore = None;
        if !self.expanded.is_empty() {
            self.expanded.clear();
            self.expanded_changed();
        }
        self.lent.let_go();
        // Each folder listed is asked about anew, under the lens it takes.
        self.leading.reset();
        self.found.reset();
        // The words that found names go; the lens stays, as a filter or
        // in the location's own terms.
        self.take_lens(lensed);
    }

    /// The lens as the location shown takes it: its filter, or its own.
    fn take_lens(&mut self, lensed: Lensed) {
        match lensed {
            Lensed::Filters(lens) => self.carry(lens),
            Lensed::Holds(lens) => {
                self.set_filter(None, None);
                self.lens = lens;
            }
            Lensed::AsLeft(filter) => self.filter_as_left(filter),
        }
    }

    /// Filter the pane by what filtered a step when it was left, or a
    /// place when it was kept (ADR-109): `text` as `read` tests it, else
    /// by its names (`None`: show everything). Its test is the one given,
    /// even for the text the pane filters by already, as `carry` reads a
    /// lens: read again where it is shown, a date says the day it is
    /// read on.
    pub(crate) fn filter_as_left(&mut self, filter: Option<(Arc<str>, Option<ReadFilter>)>) {
        let Some((text, read)) = filter else {
            self.carry(None);
            return;
        };
        self.filter = Some(text);
        self.read = read.map(Arc::new);
        self.lens = self.read.as_ref().and_then(|r| r.lens.clone());
        self.filter_changed();
    }

    /// Filter the pane by `lens` alone (`None`: show everything): what a
    /// location that does not hold a lens is shown with, a tab or a split
    /// opened from a pane with that pane's. Its test is the one given,
    /// even for the words the pane filters by already: read again where a
    /// location is shown, a date says the day it is read on.
    pub(crate) fn carry(&mut self, lens: Option<Lens>) {
        let Some(lens) = lens else {
            self.set_filter(None, None);
            // One a location held (a search's) goes too.
            self.lens = None;
            return;
        };
        self.filter = Some(Arc::clone(&lens.words));
        self.read = Some(Arc::new(ReadFilter::of_lens(lens)));
        self.lens = self.read.as_ref().and_then(|r| r.lens.clone());
        self.filter_changed();
    }

    /// Open the location a dormant pane shows again (`suspend`): what it
    /// kept while it slept stays (the folders opened in place, which the
    /// caller opens again, the filter), the selection comes back through
    /// `set_restore`; a location holding its lens (a search) holds it again.
    pub(crate) fn reopen(&mut self, open: Arc<dyn OpenLocation>, listing: Listing, lensed: Lensed) {
        shown_moved();
        self.location_lifetime.cancel();
        self.location_lifetime = CancelToken::new();
        self.listing = listing;
        self.open = Some(open);
        self.left = None;
        self.drawn_left = None;
        self.selection = Selection::default();
        self.reveal = None;
        self.restore = None;
        if !self.expanded.is_empty() {
            self.expanded_changed();
        }
        self.leading.reset();
        self.found.reset();
        if let Lensed::Holds(_) = lensed {
            self.take_lens(lensed);
        }
    }

    /// What the switch said as a location that follows it was opened.
    pub(crate) fn set_listed_hidden(&mut self, listed: Option<bool>) {
        self.listed_hidden = listed;
    }

    /// The location to open again because the switch moved since it was
    /// opened: asked once, so one that cannot open is not asked for again.
    fn take_listed_for_other_hidden(&mut self) -> Option<Location> {
        let moved = self.open.is_some()
            && self
                .listed_hidden
                .is_some_and(|listed| listed != self.sort.show_hidden);
        if !moved {
            return None;
        }
        self.listed_hidden = Some(self.sort.show_hidden);
        self.location().cloned()
    }

    /// What the pane's names must hold to be shown, if anything.
    pub fn filter(&self) -> Option<&str> {
        self.filter.as_deref()
    }

    /// Changes with the filter: a view keys what it drew on it beside the
    /// listing's version.
    pub fn filter_version(&self) -> u64 {
        self.filter_version
    }

    /// The filter as its reader read it: its parts, what waits for a
    /// search; `None` while names are filtered by the text, or nothing is.
    pub fn read_filter(&self) -> Option<&ReadFilter> {
        self.read.as_deref()
    }

    /// Show only the entries `text` keeps (empty or `None`: all), as
    /// `read` tests them, else those whose name holds it. What is selected
    /// and no longer shown is deselected, as a hidden file is: a Delete
    /// must not take what cannot be seen.
    pub(crate) fn set_filter(&mut self, text: Option<&str>, read: Option<ReadFilter>) {
        let text = text.map(str::trim).filter(|t| !t.is_empty());
        if self.filter.as_deref() == text {
            return;
        }
        let before = (self.filter.take(), self.read.take());
        self.filter = text.map(Arc::from);
        self.read = text.and(read).map(Arc::new);
        self.lens = self.read.as_ref().and_then(|r| r.lens.clone());
        self.filter_replaced(before);
    }

    /// The filter's text read again by `read`, the reader there is now
    /// (a plugin that reads filters turned on or off): `None` filters by
    /// names, its text kept, unless the pane has a lens, which only its
    /// reader could tell: then nothing is filtered, and a lens the location
    /// held goes too.
    pub(crate) fn read_filter_again(&mut self, read: Option<ReadFilter>) {
        if read.is_none() && self.lens.is_some() {
            self.lens = None;
            if self.filter.take().is_some() {
                self.read = None;
                self.filter_changed();
            }
            return;
        }
        if self.filter.is_none() {
            return;
        }
        let before = (self.filter.clone(), self.read.take());
        self.read = read.map(Arc::new);
        self.lens = self.read.as_ref().and_then(|r| r.lens.clone());
        self.filter_replaced(before);
    }

    /// The pane's lens (ADR-107), if it has one: its filter's, or the one
    /// the location shown holds (a search's terms).
    pub fn lens(&self) -> Option<&Lens> {
        self.lens.as_ref()
    }

    /// Whether some of the entries are not shown: the pane is filtered.
    pub fn is_filtered(&self) -> bool {
        self.filter.is_some()
    }

    /// The filter as each entry is asked of it.
    fn text_filter(&self) -> Option<TextFilter<'_>> {
        filters(
            &self.leading,
            self.filter.as_deref(),
            self.read.as_deref(),
            self.admits.as_ref(),
        )
    }

    /// Show only what another program's dialog takes (ADR-141, 6), or all
    /// again (`None`); what is selected and no longer shown is deselected,
    /// as the filter does.
    pub fn set_admits(&mut self, admits: Option<Admits>) {
        let same = match (&self.admits, &admits) {
            (Some(a), Some(b)) => Arc::ptr_eq(&a.takes, &b.takes) && a.dims == b.dims,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.admits = admits;
        self.filter_changed();
    }

    /// What another program's dialog takes here, if one does.
    pub fn admits(&self) -> Option<&Admits> {
        self.admits.as_ref()
    }

    fn filter_changed(&mut self) {
        self.leading.reset();
        self.filter_test_moved();
        self.retain_shown();
    }

    /// What decides whether an entry is shown moved: what was kept of
    /// the entries is made again.
    fn filter_test_moved(&mut self) {
        self.filter_version += 1;
        self.filter_tested += 1;
    }

    /// The filter of the location shown replaced `before`: what the pane
    /// shows stays as it was for a moment when folders are to be looked
    /// into, so a lens lands whole. A lens changing again at once is
    /// being typed: it waits for the keys to stop, and the view with it.
    fn filter_replaced(&mut self, before: (Option<Arc<str>>, Option<Arc<ReadFilter>>)) {
        let now = std::time::Instant::now();
        let typed = self
            .filter_replaced_at
            .replace(now)
            .is_some_and(|at| now.duration_since(at) < TYPED_LENS_WAITS);
        let was_kept = self.leading.kept.take();
        let unproved = std::mem::take(&mut self.leading.unproved);
        let kept = self.may_look_below().then(|| {
            let wait = if typed {
                TYPED_LENS_WAITS
            } else {
                std::time::Duration::ZERO
            };
            let until = now + wait + VIEW_KEPT;
            match was_kept {
                Some(kept) => KeptView { until, ..kept },
                None => KeptView {
                    filter: before.0,
                    read: before.1,
                    unproved,
                    until,
                },
            }
        });
        self.leading.reset();
        self.leading.kept = kept;
        self.leading.typed = typed;
        self.filter_test_moved();
        self.retain_shown();
    }

    /// Whether the lens may have folders here to look into. Quick to ask:
    /// a pane with none filters at once.
    fn may_look_below(&self) -> bool {
        self.read.as_ref().is_some_and(|r| r.lens.is_some())
            && self.open.is_some()
            && !self.listing.is_held()
            && self.location().is_some_and(Location::is_path)
            && self.listings().any(|listing| {
                listing
                    .iter()
                    .any(|e| e.kind == crate::entry::EntryKind::Directory)
            })
    }

    /// The folders of the pane's lens still to be asked about: those it
    /// lists, listed by a folder, each once, and not shown until a search
    /// found something in them; one opened in place stands until a search
    /// finds nothing in it, or what is opened under it would stand where
    /// it is not. A place (a tag's), the trash or a search has no folders to
    /// look into; a link is never gone through; a remote folder is never
    /// walked unasked (ADR-077): each of those stands. Looked over at most
    /// `PUMP_BUDGET` at a time. Asked again after a change
    /// (`ask_again_above`, `ask_about_folders_again`, hidden files shown),
    /// what is shown staying until the answers come; what a name filters
    /// out is not asked about at all.
    fn folders_to_ask(&mut self) -> Option<LeadsAsked> {
        let read = Arc::clone(self.read.as_ref()?);
        let lens = read.lens.clone()?;
        if self.open.is_none() || self.listing.is_held() {
            return None;
        }
        // A search, the trash, a tag's place: none of its rows is a folder
        // to look into.
        if self.expanded.is_empty() && !self.location().is_some_and(Location::is_path) {
            return None;
        }
        if self.leading.pass.is_none() {
            self.leading.pass = self.look_over_rows();
        }
        let mut pass = self.leading.pass.take()?;
        let deadline = std::time::Instant::now() + PUMP_BUDGET;
        let mut looked = 0_usize;
        while let Some(&id) = pass.rows.get(pass.next) {
            // Asking the clock costs as much as a row.
            looked += 1;
            if looked.is_multiple_of(64) && std::time::Instant::now() >= deadline {
                break;
            }
            pass.next += 1;
            self.ask_of_row(id, &read, &mut pass);
        }
        if pass.next < pass.rows.len() {
            if pass.hiding == Hiding::Soon {
                pass.hiding = Hiding::Now;
                self.filter_test_moved();
            }
            self.leading.pass = Some(pass);
            return None;
        }
        // What it kept from showing shows: a row it passed over without a
        // question (a folder no folder lists) included.
        if pass.hiding == Hiding::Now {
            self.filter_test_moved();
        }
        if pass.folders.is_empty() {
            return None;
        }
        let cancel = self.leading.cancel.child();
        self.leading.jobs.insert(
            pass.ask,
            LeadsJob {
                cancel: cancel.clone(),
                left: pass.folders.len(),
            },
        );
        let wait = if std::mem::take(&mut self.leading.typed) {
            TYPED_LENS_WAITS
        } else {
            std::time::Duration::ZERO
        };
        Some(LeadsAsked {
            pane: self.id,
            words: lens.words,
            folders: pass.folders,
            show_hidden: self.sort.show_hidden,
            answers: Arc::clone(&self.leading.answers),
            ask: pass.ask,
            cancel,
            wait,
            keeps_view: self.leading.kept.is_some(),
            fresh: pass.fresh,
        })
    }

    /// What of the rows is to be looked over, if anything moved since they
    /// last were: what came since, unless every folder is asked again or
    /// the listings are others than those looked at.
    fn look_over_rows(&mut self) -> Option<LeadsPass> {
        let key = LeadingKey {
            listing: (self.listing.id(), self.listing.names_version()),
            tree: self.tree_members_version,
            show_hidden: self.sort.show_hidden,
        };
        let looked = self.leading.looked.replace(key);
        if looked.is_some_and(|before| before.show_hidden != key.show_hidden) {
            self.leading.start_again();
        }
        let again = std::mem::take(&mut self.leading.again);
        let named = std::mem::take(&mut self.leading.again_of);
        if looked == Some(key) && !again && named.is_empty() {
            return None;
        }
        let fresh = std::mem::take(&mut self.leading.fresh);
        let at = self.listings_at();
        let before = std::mem::replace(&mut self.leading.at, at.clone());
        let same_listings = !again
            && looked.is_some()
            && before.len() == at.len()
            && before.iter().zip(&at).all(|(a, b)| a.0 == b.0);
        let arrived = || -> Option<Vec<EntryId>> {
            let mut rows = Vec::new();
            for (listing, (_, then)) in self.listings().zip(&before) {
                rows.extend(listing.updated_since(*then)?);
            }
            Some(rows)
        };
        let rows: Arc<[EntryId]> = match same_listings.then(arrived).flatten() {
            Some(mut rows) => {
                rows.extend(named.iter().copied());
                rows.into()
            }
            None => self.unfiltered_order(),
        };
        self.leading.asks += 1;
        let opened = self.expanded.iter().map(|o| o.at).collect();
        Some(LeadsPass {
            rows,
            next: 0,
            ask: self.leading.asks,
            again,
            named,
            opened,
            folders: Vec::new(),
            hiding: if looked.is_none() {
                Hiding::Soon
            } else {
                Hiding::Never
            },
            fresh,
        })
    }

    /// Whether row `id` is a folder to ask about, in `pass`.
    fn ask_of_row(&mut self, id: EntryId, read: &ReadFilter, pass: &mut LeadsPass) {
        let Some(entry) = self.entry(id) else {
            return;
        };
        let first = !self.leading.asked.contains_key(&id);
        if entry.kind != crate::entry::EntryKind::Directory
            || entry.is_place()
            || entry.is_package()
            || !(first || pass.again || pass.named.contains(&id))
            || !(read.keeps)(entry)
            || !self.listed_by_a_folder(id)
        {
            return;
        }
        // Once a pass, whatever names it: a row that came anew and a
        // folder a plan changed below may be one (a plan's change reads
        // its folder's row again, ADR-177), and a folder asked twice
        // would be looked into twice and its job never end.
        if self.leading.asked.get(&id) == Some(&pass.ask) {
            return;
        }
        let Some(path) = self.path_of(id) else {
            return;
        };
        // A remote's folder, as memory tells it; one it cannot tell (a
        // link on its way where a stat's device does not say) is named by
        // what looks into it, which lets a remote's stand
        // (`App::find_where_folders_lead`).
        let stands = crate::fs::reach::lane_known(&path, Some(entry.file()))
            .is_some_and(|lane| !lane.is_shared());
        self.leading.asked_by(id, pass.ask);
        if !stands {
            if first && !pass.opened.contains(&id) {
                self.leading.unproved.insert(id);
            }
            self.leading.waiting.insert(id);
            pass.folders.push((id, path));
        }
        if first {
            self.leading.moved.push(id);
        }
    }

    /// Whether the listing holding `id` is a folder's, on disk.
    fn listed_by_a_folder(&self, id: EntryId) -> bool {
        self.holder(id).is_some_and(Location::is_path)
    }

    /// Take the answers that came about the folders: whether what the
    /// pane shows changed. What moved is applied in what the filter kept,
    /// so nothing but the folders named is tested again.
    fn take_leads(&mut self) -> bool {
        let answers = std::mem::take(&mut *self.leading.answers.lock());
        let mut moved = std::mem::take(&mut self.leading.moved);
        for (id, ask, leads) in answers {
            let id = self.leading.renamed.get(&id).copied().unwrap_or(id);
            if !self.leading.answered(id, ask) {
                continue;
            }
            let changed = if leads {
                self.leading.unproved.remove(&id)
            } else {
                self.leading.unproved.insert(id)
            };
            if changed {
                moved.push(id);
            }
        }
        if self.leading.waiting.is_empty() {
            self.leading.renamed.clear();
        }
        if let Some(kept) = &self.leading.kept {
            let answered = self.leading.waiting.is_empty()
                && self.leading.pass.is_none()
                && self.leading.looked.is_some();
            if !answered && std::time::Instant::now() < kept.until {
                return false;
            }
            self.leading.kept = None;
            self.filter_test_moved();
            self.retain_shown();
            return true;
        }
        if moved.is_empty() {
            return false;
        }
        self.folders_moved(&moved);
        true
    }

    /// `moved`, folders, show or no longer do: what the filter kept is told
    /// so, and nothing else is tested again; what is selected of them and
    /// no longer shown leaves the selection.
    fn folders_moved(&mut self, moved: &[EntryId]) {
        self.filter_version += 1;
        let filter = self.text_filter();
        let filter = filter.as_ref();
        if let Some(cache) = self
            .filter_cache
            .lock()
            .as_mut()
            .filter(|cache| cache.filter == self.filter_tested)
        {
            for id in moved {
                if self.entry(*id).is_some_and(|e| shown(filter, e)) {
                    cache.kept.insert(*id);
                } else {
                    cache.kept.remove(id);
                }
            }
            cache.stale = true;
        }
        if moved
            .iter()
            .any(|id| self.selection.contains(*id) && self.leading.unproved.contains(id))
        {
            self.retain_shown();
        }
    }

    /// Something changed files, or the pane was asked to look again (F5):
    /// every folder is asked about again, from the files themselves, what
    /// is shown staying as it is until the answers come.
    pub(crate) fn ask_about_folders_again(&mut self) {
        self.leading.start_again();
        self.leading.fresh = true;
    }

    /// A plan changed what is below `above`: the folders this pane lists on
    /// the way there are asked about again, from the files themselves,
    /// the others' looks going on. Whether any is.
    pub(crate) fn ask_again_above(&mut self, above: &FoldersAbove<'_>) -> bool {
        if self.read.as_ref().is_none_or(|r| r.lens.is_none()) || self.open.is_none() {
            return false;
        }
        let mut named = Vec::new();
        let top = self
            .location()
            .and_then(Location::path)
            .map(|at| (at, &self.listing));
        let kept = opened(&self.kept, &self.expanded)
            .filter_map(|(_, k)| Some((k.path.clone()?, &k.listing)));
        for (folder, listing) in top.into_iter().chain(kept) {
            let Some(below) = above.by_folder.get(folder.as_path()) else {
                continue;
            };
            named.extend(
                below
                    .iter()
                    .filter_map(|name| listing.find_by_name(name))
                    .filter(|e| e.kind == crate::entry::EntryKind::Directory)
                    .map(|e| e.id),
            );
        }
        if named.is_empty() {
            return false;
        }
        self.leading.again_of.extend(named);
        self.leading.fresh = true;
        true
    }

    /// Whether folders are still being looked into for the pane's lens:
    /// more may yet show.
    pub fn looks_below(&self) -> bool {
        (!self.leading.waiting.is_empty() || self.leading.pass.is_some())
            && self.leading.kept.is_none()
    }

    /// Show a search as the tree of its folders, or as it comes: what the
    /// view shown does (`PaneView::lays_found_out_as_tree`).
    pub(crate) fn set_found_as_tree(&mut self, wanted: bool) -> bool {
        if self.found.wanted == wanted {
            return false;
        }
        self.found.reset();
        self.found.wanted = wanted;
        if !wanted {
            self.lent.let_go();
        }
        self.tree_version += 1;
        self.tree_members_version += 1;
        true
    }

    /// Whether the view shown lays a search out as a tree.
    pub fn wants_found_tree(&self) -> bool {
        self.found.wanted
    }

    /// What its view shows that is read on demand (`keys::READ_ON_DEMAND`):
    /// a column, or a caption under the grid's names. Read for its files
    /// as what the sort reads is (`fields_to_read`). Whether it changed.
    pub fn show_fields(&mut self, fields: &[&'static str]) -> bool {
        if self.fields_shown == fields {
            return false;
        }
        self.fields_shown = fields.to_vec();
        true
    }

    /// What `show_fields` last said its view shows.
    pub fn fields_shown(&self) -> &[&'static str] {
        &self.fields_shown
    }

    /// How many it found, when a tree shows them among the folders on the
    /// way: what says how many counts those alone.
    pub fn found_count(&self) -> Option<usize> {
        self.found.shown().map(|_| self.flat_order().len())
    }

    /// Whether the pane shows a tree of what it found.
    pub fn is_found_tree(&self) -> bool {
        self.found.shown().is_some()
    }

    /// The tree to make of the order now, one at a time: each one made
    /// says when it is done, so a search streaming is laid out as fast as
    /// the worker goes, and never behind by more than one.
    fn found_tree_asked(&mut self) -> Option<FoundAsked> {
        if !self.found.wanted || self.found.working || self.open.is_none() {
            return None;
        }
        let open = Arc::clone(self.open.as_ref()?);
        let root = open.found_under()?.to_path_buf();
        let flat = self.flat_order();
        if self
            .found
            .from
            .as_ref()
            .is_some_and(|f| Arc::ptr_eq(f, &flat))
            || (flat.is_empty() && self.found.made.is_none())
        {
            return None;
        }
        self.found.working = true;
        Some(FoundAsked {
            pane: self.id,
            open,
            root,
            flat,
            ascending: self.sort.ascending,
            answer: Arc::clone(&self.found.answer),
            known: Arc::clone(&self.found.known),
            cancel: self.found.cancel.child(),
        })
    }

    /// Take the tree made: whether what the pane shows changed.
    fn take_found_tree(&mut self) -> bool {
        let Some((flat, FoundMade(mut made))) = self.found.answer.lock().take() else {
            return false;
        };
        self.found.working = false;
        self.found.from = Some(flat);
        if !self.found.wanted {
            return false;
        }
        let ways = std::mem::take(&mut made.ways);
        self.lend(FOUND_TREE, ways);
        self.found.made = Some(made);
        self.found.made_times += 1;
        self.tree_version += 1;
        self.tree_members_version += 1;
        true
    }

    /// `flat` as the tree shows it: what went since it was made left out,
    /// what is under a closed folder too. New hits wait for the next tree,
    /// so a search streaming costs nothing here: the rows are made again
    /// when a row may be gone (`gone`), the folds change, or a tree comes.
    fn found_order(&self, flat: Arc<[EntryId]>) -> Arc<[EntryId]> {
        let Some(tree) = self.found.shown() else {
            return flat;
        };
        let gone = (
            self.listing.shown_version(),
            self.filter_version,
            if self.read.as_ref().is_some_and(|read| read.metadata) {
                self.listing.version()
            } else {
                0
            },
        );
        let mut shown = self.found.shown.lock();
        if let Some(s) = shown.as_ref()
            && s.gone == gone
            && s.folds == self.found.folds
            && s.made == self.found.made_times
        {
            return Arc::clone(&s.order);
        }
        let hit: crate::hashing::Set<EntryId> = flat.iter().copied().collect();
        let mut order = Vec::with_capacity(tree.order.len());
        let mut folded: Option<u32> = None;
        for &id in tree.order.iter() {
            let depth = tree.depth.get(&id).copied().unwrap_or(0);
            if folded.is_some_and(|at| depth > at) {
                continue;
            }
            folded = None;
            if hit.contains(&id) || tree.way_ids.contains(&id) {
                order.push(id);
                if self.found.folded.contains(&id) {
                    folded = Some(depth);
                }
            }
        }
        let order: Arc<[EntryId]> = order.into();
        *shown = Some(FoundShown {
            gone,
            folds: self.found.folds,
            made: self.found.made_times,
            order: Arc::clone(&order),
        });
        order
    }

    /// Open or close folder `at` of the tree of what was found; whether
    /// it moved. `end_folding` once all were.
    pub(crate) fn fold(&mut self, at: EntryId, folded: bool) -> bool {
        let Some(tree) = self.found.shown() else {
            return false;
        };
        if !tree.parents.contains(&at) {
            return false;
        }
        if folded {
            self.found.folded.insert(at)
        } else {
            self.found.folded.remove(&at)
        }
    }

    /// Folders of the tree opened or closed: the cursor inside a folder
    /// closed goes back to it.
    pub(crate) fn end_folding(&mut self) {
        let before = self.shown.lock().clone();
        self.found.folds += 1;
        self.tree_version += 1;
        self.tree_members_version += 1;
        let order = self.order();
        let shown: crate::hashing::Set<EntryId> = order.iter().copied().collect();
        let holds = |id: EntryId| shown.contains(&id);
        let ways = self.found.shown().map(|tree| &tree.way_ids);
        match before {
            Some(before) => self.selection.retain_near(holds, &before, true, ways),
            None => self.selection.retain(holds),
        }
    }

    /// Close every folder of the tree of what was found.
    fn fold_all(&mut self) -> bool {
        let Some(parents) = self.found.shown().map(|tree| tree.parents.clone()) else {
            return false;
        };
        self.found.folded = parents;
        self.end_folding();
        true
    }

    /// Whether `id` is a folder shown only as the way to what a search
    /// found: only naming it selects it ([`Ways`]).
    pub fn is_way(&self, id: EntryId) -> bool {
        self.found
            .shown()
            .is_some_and(|tree| tree.way_ids.contains(&id))
    }

    /// The folders shown only as the way to what a search found.
    pub fn ways(&self) -> Ways<'_> {
        self.found.shown().map(|tree| &tree.way_ids)
    }

    /// The selection to change, with what it takes only by name.
    pub(crate) fn selecting(&mut self) -> (&mut Selection, Ways<'_>) {
        let ways = self.found.shown().map(|tree| &tree.way_ids);
        (&mut self.selection, ways)
    }

    /// What a gesture passing over `rows` takes of them (Select All,
    /// Invert, a range, a rubber band): the one place that leaves out what
    /// only naming selects ([`Ways`]). `named`: the one a gesture ends on
    /// (a range), taken as asked.
    pub fn covered(
        &self,
        rows: impl IntoIterator<Item = EntryId>,
        named: Option<EntryId>,
    ) -> Vec<EntryId> {
        let ways = self.ways();
        rows.into_iter()
            .filter(|id| Some(*id) == named || ways.is_none_or(|ways| !ways.contains(id)))
            .collect()
    }

    /// Whether folder `id` can be opened in place. In the tree of what
    /// was found, only one with something found under it.
    pub fn opens_here(&self, id: EntryId) -> bool {
        self.found
            .shown()
            .is_none_or(|tree| tree.parents.contains(&id))
    }

    /// Whether folder `id` is shown only as the way to what the pane's
    /// filter keeps below it: drawn dimmed. Whether it is, is the lens's
    /// to say of it, known at once and not moved by what a look below it
    /// finds, read from the order made (`FilterCache`): no plugin is asked
    /// per row drawn.
    pub fn only_leads(&self, id: EntryId) -> bool {
        if self.is_way(id) {
            return true;
        }
        let Some(lens) = self.lens_shown() else {
            return false;
        };
        if let Some(cache) = self
            .filter_cache
            .lock()
            .as_ref()
            .filter(|cache| cache.filter == self.filter_tested)
        {
            return cache.dimmed.contains(&id);
        }
        self.entry(id).is_some_and(|e| dimmed(lens, e))
    }

    /// Whether `id` shows dimmed as what a dialog choosing folders does
    /// not take (`Admits::dims`, ADR-144, 9): drawn as a folder that only
    /// leads is (`only_leads`), and said apart from one, as what cannot be
    /// chosen there.
    pub fn untaken(&self, id: EntryId) -> bool {
        self.admits
            .as_ref()
            .filter(|admits| admits.dims)
            .is_some_and(|admits| self.entry(id).is_some_and(|e| !admits.takes(e)))
    }

    /// Show hidden files, or no longer: those selected leave the
    /// selection as they leave the view, so nothing acts on a file the
    /// user cannot see.
    pub(crate) fn set_show_hidden(&mut self, show: bool) {
        self.sort.show_hidden = show;
        self.retain_shown();
    }

    /// Fold what the place it has just come to folds, `folded`: those the
    /// place remembers, or a saved search's. Its own are set aside while it
    /// shows a place with an order or folds of its own, and back in any
    /// other. After `show_order` or `show_located`, which say whose order
    /// it shows.
    pub(crate) fn arrive_folds(&mut self, folded: Option<FoldedGroups>) {
        if folded.is_some() {
            self.set_folds_aside();
        }
        if self.own.is_some() || folded.is_some() {
            self.show_folds(folded);
        } else {
            self.show_own_folds();
        }
    }

    /// Set its own folds aside, unless they are already: nothing is folded
    /// until the place shown says what is.
    fn set_folds_aside(&mut self) {
        if self.own_folds.is_none() {
            let version = self.folds.version + 1;
            let none = Folds {
                version,
                ..Folds::default()
            };
            self.own_folds = Some(std::mem::replace(&mut self.folds, none));
        }
    }

    /// Its own folds again, where they were set aside.
    fn show_own_folds(&mut self) {
        if let Some(own) = self.own_folds.take() {
            self.folds = Folds {
                version: self.folds.version + 1,
                ..own
            };
            self.retain_shown();
        }
    }

    /// The groups folded now, as they are kept; none where none is.
    pub fn folded_groups(&self) -> Option<FoldedGroups> {
        self.folds.kept(self.sort.group_key())
    }

    /// Its own folds, whatever the place shown folds: what its tab keeps,
    /// as it keeps its own order (`own_sort`).
    pub fn own_folded_groups(&self) -> Option<FoldedGroups> {
        let own = self.own_folds.as_ref().unwrap_or(&self.folds);
        own.kept(self.own_sort().group_key())
    }

    /// Fold `folded` and nothing else, where the pane groups by their
    /// criterion; nothing otherwise.
    pub(crate) fn show_folds(&mut self, folded: Option<FoldedGroups>) {
        let by = self.sort.group_key();
        let groups: crate::hashing::Set<FoldKey> = folded
            .filter(|folded| Some(folded.by) == by)
            .into_iter()
            .flat_map(|folded| folded.groups)
            .map(|name| (!name.is_empty()).then(|| Arc::from(name)))
            .collect();
        if self.folds.by != by || self.folds.groups != groups {
            self.folds = Folds {
                by,
                groups,
                version: self.folds.version + 1,
            };
            self.retain_shown();
        }
    }

    /// Whether the place shown remembers its order (ADR-132): `sort` is
    /// that place's, the pane's own set aside.
    pub fn keeps_order(&self) -> bool {
        self.own.is_some() && !self.located
    }

    /// The pane's own sort: what it shows where no place remembers an
    /// order, what its tab keeps and a tab opened from it starts with.
    pub fn own_sort(&self) -> SortSpec {
        self.sort_with(None)
    }

    /// What it shows with `kept`, the order of a place that remembers
    /// one, else its own: arranged as `kept` says, else as it is given.
    pub(crate) fn sort_with(&self, kept: Option<Order>) -> SortSpec {
        let given = self.arranged.on(self.sort);
        kept.or(self.own)
            .map_or(given, |order| order.applied(given))
    }

    /// How it arranges its entries where the place shown says nothing of
    /// it: the user's settings, or the dialogs' own.
    pub fn arranged(&self) -> crate::location::Arranged {
        self.arranged
    }

    /// Arrange its entries as `arranged` where the place shown says
    /// nothing of it: shown at once where it says nothing, the order made
    /// again on a worker (ADR-121).
    pub(crate) fn set_arranged(&mut self, arranged: crate::location::Arranged) {
        self.arranged = arranged;
        self.sort = match self.kept_order {
            Some(order) => order.applied(arranged.on(self.sort)),
            None => arranged.on(self.sort),
        };
    }

    /// Show the order of the place it shows: `kept`, the one that place
    /// remembers, its own set aside meanwhile with what it folded, and
    /// `view`, the view it remembers; none, its own again.
    pub(crate) fn show_order(&mut self, kept: Option<Order>, view: Option<Arc<str>>) {
        let sort = self.sort_with(kept);
        let had_own = self.own.is_some();
        self.own = kept.map(|_| self.own.unwrap_or_else(|| Order::sorted(self.sort)));
        self.kept_order = kept;
        self.place_view = view.filter(|_| kept.is_some());
        self.sort = sort;
        self.located = false;
        // Its folds go with its order, whatever it groups by meanwhile.
        match (had_own, self.own.is_some()) {
            (false, true) => self.set_folds_aside(),
            (true, false) => self.show_own_folds(),
            _ => {}
        }
    }

    /// Show `order`, the one the location shown asks where nothing
    /// remembers one (`LocationProvider::order`), as a remembered order is
    /// shown, its own set aside, but never remembered: what the user sorts
    /// it by meanwhile is not written for that location, and the pane's
    /// own comes back once it shows another (`show_order`).
    pub(crate) fn show_located(&mut self, order: Order) {
        self.show_order(Some(order), None);
        self.located = true;
    }

    /// Whether it shows the order its location asks
    /// (`LocationProvider::order`), not one remembered nor its own.
    pub fn shows_located(&self) -> bool {
        self.located
    }

    /// The view the place shown remembers (ADR-132), else the one its
    /// location asks (`LocationProvider::view`), if any.
    pub fn place_view(&self) -> Option<&Arc<str>> {
        self.place_view.as_ref().or(self.asked_view.as_ref())
    }

    /// The view the location shown asks (`LocationProvider::view`),
    /// whatever it is shown in.
    pub fn asked_view(&self) -> Option<&Arc<str>> {
        self.asked_view.as_ref()
    }

    /// The location shown asks to be shown in `view` where nothing
    /// remembers one, or in none.
    pub(crate) fn ask_view(&mut self, view: Option<&'static str>) {
        self.asked_view = view.map(Arc::from);
    }

    /// The sort of a column beside the pane (ADR-132): its folder's, the
    /// one it remembers, else the pane's own; a folder opened in place is
    /// in the pane's order, as what it holds is shown among the pane's.
    fn column_spec(&self, kept: &Kept) -> SortSpec {
        if self.expanded.iter().any(|o| o.location == kept.location) {
            return self.sort;
        }
        kept.order.map_or_else(
            || self.own_sort(),
            |order| order.applied(self.arranged.on(self.sort)),
        )
    }

    /// How a location kept beside the pane is sorted (`column_spec`), with
    /// the keys made for it: the pane's where its sort is the pane's.
    fn sorting_of(&self, kept: &Kept) -> crate::grouping::Sort {
        let spec = self.column_spec(kept);
        let wanted = (spec.key, spec.group_key());
        let keys = if !spec.needs_keys() {
            None
        } else if self
            .keys_for
            .is_some_and(|(key, group, _)| (key, group) == wanted)
        {
            self.keys.clone()
        } else {
            kept.keys.clone().filter(|_| {
                kept.keys_for
                    .is_some_and(|(key, group, _)| (key, group) == wanted)
            })
        };
        let mut sort = crate::grouping::Sort {
            spec,
            keys,
            folders: None,
        };
        if sort.wants_folders()
            && let Some(open) = &kept.open
        {
            let open = Arc::clone(open);
            sort.folders = Some(crate::grouping::Folders(Arc::new(move |id| {
                open.path_of(id)?.parent().map(Path::to_path_buf)
            })));
        }
        sort
    }

    /// How the location `at`, kept beside the pane (a column), is sorted:
    /// as its folder remembers, else as the pane's own (ADR-132); the
    /// pane's sort where nothing is kept there.
    pub fn kept_sorting(&self, at: &Location) -> crate::grouping::Sort {
        self.kept
            .iter()
            .find(|k| &k.location == at)
            .map_or_else(|| self.sorting(), |kept| self.sorting_of(kept))
    }

    /// The columns whose order wants keys the pane's do not answer, and
    /// what for: those whose keys are not that yet, or all of them
    /// (`all`, the keys made again everywhere).
    pub(crate) fn column_keys_wanted(
        &self,
        revision: KeysMadeAt,
        all: bool,
    ) -> Vec<(Location, KeysFor)> {
        self.kept
            .iter()
            .filter_map(|kept| {
                let spec = self.column_spec(kept);
                let wanted = (spec.key, spec.group_key(), revision);
                (spec.needs_keys()
                    && self.keys_wanted_for(revision) != Some(wanted)
                    && (all || kept.keys_for != Some(wanted)))
                .then(|| (kept.location.clone(), wanted))
            })
            .collect()
    }

    /// Sort the column at `at` with `keys`, made for `made_for`, while it
    /// still wants them.
    pub(crate) fn set_column_keys(
        &mut self,
        at: &Location,
        keys: Option<crate::grouping::Keys>,
        made_for: KeysFor,
    ) {
        let revision = made_for.2;
        let still = self
            .column_keys_wanted(revision, true)
            .into_iter()
            .any(|(there, wanted)| &there == at && wanted == made_for);
        if let Some(kept) = self.kept.iter_mut().find(|k| &k.location == at)
            && still
        {
            kept.keys = keys;
            kept.keys_for = Some(made_for);
        }
    }

    /// When the first of its keys, the columns' too, answers otherwise
    /// (`Keys::next_change`: the date groups at midnight).
    pub(crate) fn keys_next_change(&self) -> Option<std::time::SystemTime> {
        self.keys
            .iter()
            .chain(self.kept.iter().filter_map(|k| k.keys.as_ref()))
            .filter_map(|keys| keys.next_change)
            .min()
    }

    /// What its columns remember of their order, as `orders` says now.
    fn columns_remember(&mut self, orders: &Orders) {
        for kept in self.kept.iter_mut().chain(self.left.as_mut()) {
            kept.order = orders.of(&kept.location);
        }
    }

    /// Let go of what the pane shows while its tab is not shown (ADR-018):
    /// the open location, its listing and watcher, the locations kept
    /// beside it, and the work tied to it. The history, the sort and the
    /// selection stay; the selection comes back when the pane is shown
    /// again and its listing is complete. What it let go of closes here
    /// (`OpenLocation::close`, under the lock). A search shown is kept as
    /// a search left is, its walk going on, and so are those left
    /// (ADR-166, 4, amended): shown again, it is drawn as it stands, then
    /// found again in place.
    pub(crate) fn suspend(&mut self) {
        let Some(open) = self.open.take() else {
            return;
        };
        shown_moved();
        let listing = std::mem::take(&mut self.listing);
        if std::mem::take(&mut self.asleep) == Asleep::KeepsSearch {
            self.searches_left.push(SearchLeft {
                kept: Kept::new(open, listing, None).listed_as(self.listed_hidden),
                since: std::time::Instant::now(),
            });
        } else {
            open.close();
        }
        self.location_lifetime.cancel();
        self.location_lifetime = CancelToken::new();
        let selection = std::mem::take(&mut self.selection);
        if !selection.is_empty() {
            self.restore = Some(selection);
        }
        self.shown.lock().take();
        self.reveal = None;
        self.leading.reset();
        self.found.reset();
        // Each closes as it drops.
        self.kept.clear();
        self.opened_moved();
        self.left = None;
        self.drawn_left = None;
        self.lent.let_go();
    }

    /// [`Pane::suspend`] with nothing going on meanwhile, the window gone
    /// while actions finish without it (ADR-115): a search shown is closed
    /// with those left, and the work tied to what the pane shows ends
    /// (`shown_lifetime`: Usage's measure, a reveal waiting). A window
    /// opened again lists what it shows anew.
    pub(crate) fn suspend_whole(&mut self) {
        self.asleep = Asleep::LetsGo;
        self.suspend();
        for search in std::mem::take(&mut self.searches_left) {
            self.let_go_of(search.kept);
        }
        self.end_shown_work();
    }

    /// End the work tied to what the pane shows, its tab's sleep or not
    /// (`shown_lifetime`).
    fn end_shown_work(&mut self) {
        self.shown_lifetime.cancel();
        self.shown_lifetime = CancelToken::new();
    }

    /// The selection to give back once the listing is complete.
    pub(crate) fn set_restore(&mut self, selection: Option<Selection>) {
        self.restore = selection.filter(|s| !s.is_empty());
    }

    /// Take the selection a dormant pane keeps, to open it again.
    pub(crate) fn take_restore_selection(&mut self) -> Option<Selection> {
        self.restore.take()
    }

    /// Whether the pane waits for its tab to be shown to open its location.
    pub fn is_dormant(&self) -> bool {
        self.open.is_none() && !self.history.is_empty()
    }

    /// The location the pane shows, or will show once its tab is shown.
    pub fn shown(&self) -> Option<&Location> {
        self.location()
            .or_else(|| self.history.get(self.history_pos))
    }

    /// Whether a selection is waiting for the listing to be complete.
    pub fn restoring(&self) -> bool {
        self.restore.is_some()
    }

    /// The selection it has, or will have again once it is shown.
    pub fn kept_selection(&self) -> &Selection {
        match &self.restore {
            Some(restore) if self.selection.is_empty() => restore,
            _ => &self.selection,
        }
    }

    /// Give back the selection kept while dormant, once the listing is
    /// complete: before that, the entries it names may not have arrived.
    /// A selection made in the meantime wins; a listing that failed ends
    /// the wait.
    fn take_restore(&mut self) {
        if self.restore.is_none() {
            return;
        }
        if self.listing.error().is_some() {
            self.restore = None;
            return;
        }
        if !self.listing.is_complete() {
            return;
        }
        let Some(mut restore) = self.restore.take() else {
            return;
        };
        if self.selection.is_empty() {
            restore.retain_in(&self.listing);
            restore.touch();
            self.selection = restore;
        }
    }

    /// The location just left, when it is `location`, taken out: one that
    /// redirected to the one shown (`App::follow_redirect`), spent.
    pub(crate) fn take_left(&mut self, location: &Location) -> Option<Arc<dyn OpenLocation>> {
        if self.left.as_ref().is_some_and(|k| &k.location == location) {
            return self.left.take().map(|k| k.into_shown().0);
        }
        None
    }

    /// The kept location `location`, taken out to be shown. One whose
    /// listing failed (its folder gone, its volume let go of: ADR-149) is
    /// taken out and closed, never shown as it is: what shows it opens it
    /// anew, as it does one listed for the other setting of the hidden
    /// files switch.
    pub(crate) fn take_kept(
        &mut self,
        location: &Location,
    ) -> Option<(Arc<dyn OpenLocation>, Listing)> {
        let kept = if self.left.as_ref().is_some_and(|k| &k.location == location) {
            self.left.take()?
        } else {
            let i = self.kept.iter().position(|k| &k.location == location)?;
            let kept = self.kept.remove(i);
            self.opened_moved();
            kept
        };
        self.shown_from(kept)
    }

    /// `kept`, taken out of what the pane keeps, to be shown as it stands:
    /// `None`, and let go of, where its listing failed, or where it was
    /// listed for the other setting of the hidden files switch (a search
    /// that does not say follows it): it is opened anew.
    fn shown_from(&mut self, kept: Kept) -> Option<(Arc<dyn OpenLocation>, Listing)> {
        if kept
            .listed_hidden
            .is_some_and(|listed| listed != self.sort.show_hidden)
        {
            self.let_go_of(kept);
            return None;
        }
        let (open, mut listing) = kept.into_shown();
        // What it was told since it was last pumped (the folder left is
        // not): a failure it was told is seen.
        listing.drain(open.events(), PUMP_BUDGET);
        if listing.failure().is_some() {
            open.close();
            return None;
        }
        Some((open, listing))
    }

    /// Keep exactly the locations of `wanted` (the one shown aside): the
    /// one just left stays if it is wanted, the others go. Returns the
    /// wanted ones that are not open yet, for the caller to open.
    /// The folders opened in place are always wanted.
    pub(crate) fn keep_only(
        &mut self,
        wanted: &[Location],
        searches: &[Location],
    ) -> Vec<Location> {
        let wanted: Vec<Location> = wanted
            .iter()
            .cloned()
            .chain(self.expanded.iter().map(|o| o.location.clone()))
            .collect();
        // Asked of each folder kept: a set, however many are opened in place.
        let wanted_set: crate::hashing::Set<&Location> = wanted.iter().collect();
        self.keep_searches(searches);
        let before = self.kept.len();
        match self.left.take() {
            Some(left) if wanted_set.contains(&left.location) => self.kept.push(left),
            // A search left that Back or Forward reaches (ADR-166).
            Some(left) if searches.contains(&left.location) => {
                self.searches_left.push(SearchLeft {
                    kept: left,
                    since: std::time::Instant::now(),
                });
            }
            // While the window gets the folder gone to ready (ADR-120,
            // ADR-163: filled, the preview with it), the view may draw the
            // files of the one left (`Pane::drawn_entry`): its listing
            // stays, its location is closed, so nothing of it is read or
            // sent any more.
            Some(left) => self.let_go_of(left),
            None => {}
        }
        self.drawn_left.take_if(|drawn| drawn.over());
        let pushed = self.kept.len() > before;
        // A column the window still draws as the pane's files (entered,
        // then gone elsewhere within the hold) stays drawable as it goes.
        if let Some(i) = self
            .kept
            .iter()
            .position(|k| self.drawn == Some(k.listing.id()) && !wanted_set.contains(&k.location))
        {
            let drawn = self.kept.remove(i);
            self.let_go_of(drawn);
        }
        self.kept.retain(|k| wanted_set.contains(&k.location));
        // Asked at each sync of the window: which opened folder holds which
        // entry is made again only when what is kept changed.
        if pushed || self.kept.len() != before {
            self.opened_moved();
        }
        let shown = self.location();
        let kept: crate::hashing::Set<&Location> = self.kept.iter().map(|k| &k.location).collect();
        wanted
            .iter()
            .filter(|w| Some(*w) != shown && !kept.contains(w))
            .cloned()
            .collect()
    }

    /// The folders opened in place whose listing is not kept yet, for the
    /// caller to open.
    pub(crate) fn unopened(&self) -> Vec<Location> {
        let kept: crate::hashing::Set<&Location> = self.kept.iter().map(|k| &k.location).collect();
        self.expanded
            .iter()
            .filter(|o| !kept.contains(&o.location))
            .map(|o| o.location.clone())
            .collect()
    }

    /// `unopened`, each with the agent's call it is to be opened as, if
    /// one opened it in place (taken: opened once as that call).
    pub(crate) fn take_unopened(&mut self) -> Vec<(Location, Option<crate::permissions::Privacy>)> {
        self.unopened()
            .into_iter()
            .map(|location| {
                let asker = self.opened_as.remove(&location);
                (location, asker)
            })
            .collect()
    }

    /// Close `location`, opened in place for an agent's call that may not
    /// open it: shown open, it would be listed as the user's own at the
    /// next opening of what is unopened.
    pub(crate) fn refused_in_place(&mut self, location: &Location) {
        self.close_where(|o| &o.location == location);
        let Some(path) = location.path() else {
            return;
        };
        // The agent's walks through it end there: one to the folder the
        // files show, unreached, marks nothing (ADR-154, 8).
        let (through, rest): (Vec<Walk>, Vec<Walk>) = std::mem::take(&mut self.walks)
            .into_iter()
            .partition(|w| w.asked_by.is_some() && w.to.starts_with(&path));
        self.walks = rest;
        if through.iter().any(|w| w.select) {
            self.selection.clear();
        }
        // What the agent's opening released of the folders kept from the
        // last start, this one and those below it, is the user's still:
        // it waits again for the user, and the window remembers it.
        let (back, kept): (Vec<Waiting>, Vec<Waiting>) =
            std::mem::take(&mut self.released_to_agent)
                .into_iter()
                .partition(|(released, _)| released.starts_with(&path));
        self.released_to_agent = kept.into_iter().collect();
        self.wait_for(back);
    }

    /// Every listing the pane holds: whether companions are shown changed.
    pub(crate) fn companions_changed(&mut self) {
        self.listing.companions_changed();
        for kept in &mut self.kept {
            kept.listing.companions_changed();
        }
        self.tree_version += 1;
        self.tree_members_version += 1;
        self.retain_shown();
    }

    /// Keep of the searches left those `searches` names (the nearest each
    /// side of the step shown, `App::searches_to_keep`), each while it was
    /// not unseen longer than [`SEARCH_KEPT`]: the others close as they
    /// drop, but one the window still draws, kept for it (`let_go_of`).
    fn keep_searches(&mut self, searches: &[Location]) {
        if self.searches_left.is_empty() {
            return;
        }
        let (kept, gone): (Vec<SearchLeft>, Vec<SearchLeft>) =
            std::mem::take(&mut self.searches_left)
                .into_iter()
                .partition(|s| {
                    searches.contains(&s.kept.location) && s.since.elapsed() < SEARCH_KEPT
                });
        self.searches_left = kept;
        for search in gone {
            self.let_go_of(search.kept);
        }
    }

    /// The search left at `location`, taken out to be shown again
    /// (ADR-166), as `take_kept` takes a kept location (`shown_from`).
    pub(crate) fn take_search_left(
        &mut self,
        location: &Location,
    ) -> Option<(Arc<dyn OpenLocation>, Listing)> {
        let i = self
            .searches_left
            .iter()
            .position(|s| &s.kept.location == location)?;
        let left = self.searches_left.remove(i);
        self.shown_from(left.kept)
    }

    /// Let go of the search left at `location`, kept for the window where
    /// it draws it (`let_go_of`).
    fn let_go_of_search(&mut self, location: &Location) {
        if let Some(i) = self
            .searches_left
            .iter()
            .position(|s| &s.kept.location == location)
        {
            let search = self.searches_left.remove(i);
            self.let_go_of(search.kept);
        }
    }

    /// Tell whether what the pane shows is a search, which its tab keeps
    /// while it sleeps (`asleep`).
    pub(crate) fn set_shows_search(&mut self, search: bool) {
        self.asleep = if search {
            Asleep::KeepsSearch
        } else {
            Asleep::LetsGo
        };
    }

    /// Let go of the searches left unseen longer than [`SEARCH_KEPT`]:
    /// `keep_searches` does it for a pane shown, this for one asleep too,
    /// which goes through no `keep_only`.
    fn forget_unseen_searches(&mut self) {
        if self
            .searches_left
            .iter()
            .all(|s| s.since.elapsed() < SEARCH_KEPT)
        {
            return;
        }
        let (kept, gone): (Vec<SearchLeft>, Vec<SearchLeft>) =
            std::mem::take(&mut self.searches_left)
                .into_iter()
                .partition(|s| s.since.elapsed() < SEARCH_KEPT);
        self.searches_left = kept;
        for search in gone {
            self.let_go_of(search.kept);
        }
    }

    /// The searches the pane keeps left (ADR-166): what the tests look at.
    pub fn searches_left(&self) -> impl Iterator<Item = &Location> {
        self.searches_left.iter().map(|s| &s.kept.location)
    }

    pub(crate) fn add_kept(
        &mut self,
        open: Arc<dyn OpenLocation>,
        listing: Listing,
        order: Option<Order>,
    ) {
        // Opened: no refusal gives it back to the user's waiting.
        if let Some(path) = open.location().path() {
            self.released_to_agent.remove(&path);
        }
        self.kept.push(Kept::new(open, listing, order));
        self.opened_moved();
    }

    /// The window draws `listing` as the pane's files (ADR-163): what it
    /// drew before, kept for it while it got the folder gone to ready, goes
    /// (`drawn_entry`), and `listing` stays drawable whatever the pane goes
    /// to, until the window draws another.
    pub fn drawn(&mut self, listing: u64) {
        if self.drawn != Some(listing) {
            self.drawn = Some(listing);
            self.drawn_left = None;
        }
    }

    /// Whether the window can still draw the files of `listing`
    /// (`drawn_entry`): the pane's own, or the one it draws (`drawn`) where
    /// the pane moved on from it, kept for it.
    pub fn can_draw(&self, listing: u64) -> bool {
        listing == self.listing.id()
            || (self.drawn == Some(listing)
                && (self.drawn_kept().is_some()
                    || self
                        .drawn_left()
                        .is_some_and(|left| left.iter().any(|l| l.id() == listing))))
    }

    /// The listing the window draws (`drawn`) where the pane keeps it
    /// though it shows another: the folder left, waiting to be kept or let
    /// go of, or kept beside it (a column above, `keep_only`).
    fn drawn_kept(&self) -> Option<&Listing> {
        let drawn = self.drawn.filter(|drawn| *drawn != self.listing.id())?;
        self.left
            .iter()
            .chain(&self.kept)
            .chain(self.searches_left.iter().map(|s| &s.kept))
            .map(|kept| &kept.listing)
            .find(|listing| listing.id() == drawn)
    }

    /// What the window draws of a folder left and let go of (`DrawnLeft`),
    /// while it may.
    fn drawn_left(&self) -> Option<&[Listing]> {
        self.drawn_left
            .as_ref()
            .filter(|drawn| !drawn.over())
            .map(|drawn| drawn.listings.as_slice())
    }

    /// Let go of `kept`, which the pane neither shows nor keeps any more:
    /// closed as it drops, its listing kept for the window where it is the
    /// one it draws (`drawn`), [`LEFT_DRAWN`] at most.
    fn let_go_of(&mut self, mut kept: Kept) {
        if self.drawn == Some(kept.listing.id()) {
            self.keep_drawn(std::mem::take(&mut kept.listing));
        }
    }

    /// The folders opened in place in the listing the window draws, which
    /// the pane leaves: let go of, their listings kept for the window with
    /// it (`drawn_left`).
    fn opened_to_drawn(&mut self) {
        if self.expanded.is_empty() {
            return;
        }
        let opened: crate::hashing::Set<&Location> =
            self.expanded.iter().map(|o| &o.location).collect();
        let (drawn, kept): (Vec<Kept>, Vec<Kept>) = std::mem::take(&mut self.kept)
            .into_iter()
            .partition(|k| opened.contains(&k.location));
        self.kept = kept;
        self.opened_moved();
        for mut opened in drawn {
            self.keep_drawn(std::mem::take(&mut opened.listing));
        }
    }

    /// Keep `listing` for the window alone (`drawn_left`).
    fn keep_drawn(&mut self, listing: Listing) {
        self.drawn_left.take_if(|drawn| drawn.over());
        self.drawn_left
            .get_or_insert_with(DrawnLeft::new)
            .listings
            .push(listing);
    }

    /// Whether anything is kept or waiting to be: `keep_only` has work.
    pub fn keeps_any(&self) -> bool {
        !self.kept.is_empty()
            || !self.searches_left.is_empty()
            || self.left.is_some()
            || self.drawn_left.is_some()
            || !self.expanded.is_empty()
    }

    /// The listing of a location kept beside the one shown.
    pub fn kept(&self, location: &Location) -> Option<&Listing> {
        self.kept
            .iter()
            .find(|k| &k.location == location)
            .map(|k| &k.listing)
    }

    /// Where a place listed by the kept location `location` leads (a tag
    /// in a column of the tags above): plugin code, called under the
    /// caller's lock, like `path_of`.
    pub fn kept_location_of(&self, location: &Location, id: EntryId) -> Option<Location> {
        self.kept
            .iter()
            .find(|k| &k.location == location)?
            .open
            .as_ref()?
            .location_of(id)
    }

    /// Select the entry called `name` as soon as the listing has it: how a
    /// jump to a file, or a script, opens its folder with the file selected
    /// without waiting for the listing. Call it right after navigating;
    /// the next navigation forgets it, and so does a listing that
    /// completes without that name.
    pub fn reveal(&mut self, name: OsString) {
        self.reveal_as(vec![name], Revealing::Asked);
    }

    /// `reveal` several names at once (another program's Show in Folder
    /// naming files of one folder, ADR-140): all selected as soon as the
    /// listing has them all, or those it has once it is complete.
    pub fn reveal_names(&mut self, names: Vec<OsString>) {
        if !names.is_empty() {
            self.reveal_as(names, Revealing::Asked);
        }
    }

    /// `reveal` an entry that its location lists a moment after it is
    /// complete (a tag just made, listed by a worker): the name is kept
    /// until it is listed or the pane shows another location.
    pub fn reveal_coming(&mut self, name: OsString) {
        self.reveal_as(vec![name], Revealing::Coming);
    }

    /// `reveal` the way back down, gone up from it (`App::way_down`):
    /// selected only if shown, so a hidden folder left turns no hidden
    /// files on and a folder the filter leaves out is not selected; one in
    /// a folded group opens it (`open_folds_among`), as the selection
    /// asked of it.
    pub fn reveal_way_down(&mut self, name: OsString) {
        self.reveal_as(vec![name], Revealing::WayDown);
    }

    fn reveal_as(&mut self, names: Vec<OsString>, how: Revealing) {
        self.reveal = Some((names, how));
        self.reveal_looked = None;
        self.take_reveal();
    }

    /// Select what the reveal waits for once the listing has it all, or,
    /// once complete, what of it the listing has. Looks again only when
    /// the listing's names moved, or it completed: a name each, through
    /// its index.
    fn take_reveal(&mut self) {
        let Some((names, how)) = &self.reveal else {
            return;
        };
        let how = *how;
        let complete = self.listing.is_complete();
        let version = Some(self.listing.names_version());
        let looked = std::mem::replace(&mut self.reveal_looked, version) == version;
        if looked && !complete {
            return;
        }
        let found: Vec<EntryId> = names
            .iter()
            .filter_map(|name| self.listing.find_by_name(name).map(|e| e.id))
            .collect();
        if found.len() == names.len() || (complete && !found.is_empty()) {
            let chosen: Vec<EntryId> = if how == Revealing::WayDown {
                // Its group folded, it is opened (ADR-131, 2): the folder
                // gone up from stays shown and selected, and the columns
                // view keeps its column.
                self.open_folds_among(&found);
                found.into_iter().filter(|id| self.is_shown(*id)).collect()
            } else {
                found
            };
            if !chosen.is_empty() {
                self.select_revealed(&chosen);
            }
            self.reveal = None;
        } else if complete && how != Revealing::Coming {
            self.reveal = None;
        }
    }

    /// Select `ids` alone, entries asked for by their names (a path typed,
    /// a jump, a link followed): a choice. A hidden one turns hidden files
    /// on in the pane, and one in a folded group opens it
    /// (`open_folds_among`), or it would be selected unseen and let go of
    /// at once (`retain_shown`). Whether it turned hidden files on.
    pub fn select_revealed(&mut self, ids: &[EntryId]) -> bool {
        let unhide = self.show_hidden_among(ids);
        self.open_folds_among(ids);
        self.selection.set(ids.iter().copied());
        unhide
    }

    /// Select `ids` alone, what a plan the user asked just put there (a
    /// new folder, what was pasted, what an undo brought back), as
    /// `select_revealed` does but as no choice (`Selection::select_followed`):
    /// the next plan's end, waiting on the selection as the user left it,
    /// selects its own in turn. Whether it turned hidden files on.
    pub fn select_made(&mut self, ids: &[EntryId]) -> bool {
        let unhide = self.show_hidden_among(ids);
        self.open_folds_among(ids);
        self.selection.select_followed(ids);
        unhide
    }

    /// Open the folded groups that hold one of `ids` (ADR-131, 2): a
    /// selection asked of a folded group's files opens it first, as one
    /// of a hidden file turns hidden files on (`show_hidden_among`), so
    /// nothing is selected unseen. Whether it opened one. The folded
    /// groups' entries are walked only when one of `ids` is among them.
    pub(crate) fn open_folds_among(&mut self, ids: &[EntryId]) -> bool {
        if !self.any_folded() {
            return false;
        }
        let folded = self.folded_entries();
        let asked: crate::hashing::Set<EntryId> = ids
            .iter()
            .copied()
            .filter(|id| folded.contains(id))
            .collect();
        if asked.is_empty() {
            return false;
        }
        let unfolded = self.found_order(self.flat_order());
        let spans = self.groups_of(&unfolded);
        let mut opened = false;
        for span in spans.iter() {
            let key = fold_key(span.group.as_deref());
            let holds = || {
                unfolded
                    .get(span.start..span.start + span.len)
                    .is_some_and(|entries| entries.iter().any(|id| asked.contains(id)))
            };
            if self.folds.groups.contains(&key) && holds() {
                self.folds.groups.remove(&key);
                opened = true;
            }
        }
        if opened {
            self.folds.version += 1;
        }
        opened
    }

    /// Whether `id` is shown but for its group being folded: what a
    /// selection asked of it shows (`open_folds_among`).
    pub(crate) fn is_folded_away(&self, id: EntryId) -> bool {
        self.folded_entries().contains(&id)
    }

    /// Turn hidden files on where one of `ids` is hidden, and they are not
    /// shown: whether it did.
    fn show_hidden_among(&mut self, ids: &[EntryId]) -> bool {
        let unhide = !self.sort.show_hidden
            && ids
                .iter()
                .any(|id| self.listing.get(*id).is_some_and(crate::Entry::is_hidden));
        if unhide {
            self.set_show_hidden(true);
        }
        unhide
    }

    /// Show entries the user just renamed (`ids`, under the names they
    /// have now), once the pane followed them (`follow_renamed`): a hidden
    /// name the rename gave turns hidden files on, as for what is made
    /// (`select_made`), and where no one chose another selection since the
    /// plan was asked (`asked`, `Selection::chosen` then), those the pane
    /// shows are the selection, as no choice (`Selection::select_followed`):
    /// what a rename, an undo or a redo renamed is selected, what was
    /// selected besides let go, and the next plan's end selects its own in
    /// turn. Those the filter or a folded group leaves out stay out, never
    /// selected unseen. The window says what was turned on and what is
    /// still not shown, and brings the rest into view.
    pub fn show_renamed(&mut self, ids: &[EntryId], asked: Option<u64>) -> ShownRenamed {
        let hidden = ids
            .iter()
            .copied()
            .find(|id| self.listing.get(*id).is_some_and(crate::Entry::is_hidden));
        let unhid = hidden.filter(|_| !self.sort.show_hidden);
        if unhid.is_some() {
            self.set_show_hidden(true);
        }
        let (shown, left_out): (Vec<EntryId>, Vec<EntryId>) = {
            let holds = self.shown_test();
            ids.iter().copied().partition(|id| holds(*id))
        };
        if asked == Some(self.selection.chosen()) {
            self.selection.select_followed(&shown);
        }
        ShownRenamed {
            unhid,
            shown,
            left_out,
        }
    }

    /// Whether listing events are waiting to be applied, the kept
    /// locations' included.
    pub fn backlog(&self) -> bool {
        self.listing.has_result()
            || !self.listing.is_held()
                && !self.listing.is_sorting()
                && self
                    .open
                    .as_ref()
                    .is_some_and(|open| !open.events().is_empty())
            || self.kept.iter().any(Kept::backlog)
            || self.leading.pass.is_some()
    }

    /// The jobs for workers that what the pane shows wants: its
    /// listing's and the folders' it keeps beside it. A folder filled
    /// elsewhere while events wait for it (ADR-120), sorted in the pane's
    /// order once whole; an order asked anew of a listing shown (ADR-121).
    /// The window's thread builds no folder it opens, nor sorts one anew.
    pub fn jobs_wanted(&mut self) -> Vec<crate::location::ListingJob> {
        use crate::location::{ListingJob, ReadJob};
        // Each column in its own order (ADR-132), the listing shown and the
        // folders opened in place in the pane's.
        let sorts: Vec<crate::grouping::Sort> = std::iter::once(self.sorting())
            .chain(self.kept.iter().map(|kept| self.sorting_of(kept)))
            .collect();
        let mut jobs = Vec::new();
        let expanded = &self.expanded;
        // What the order reads is read of what the pane's order holds: the
        // listing shown and the folders opened in place, not a column
        // beside it.
        let listings = std::iter::once((self.open.as_ref(), &mut self.listing, true)).chain(
            self.kept.iter_mut().map(|kept| {
                let in_order = expanded.iter().any(|o| o.location == kept.location);
                (kept.open.as_ref(), &mut kept.listing, in_order)
            }),
        );
        for ((open, listing, in_order), sort) in listings.zip(&sorts) {
            let Some(open) = open else { continue };
            jobs.extend(listing.fill_job(open.events(), sort).map(ListingJob::Fill));
            if in_order {
                let ids = listing.reading_wanted(sort.spec);
                if !ids.is_empty() {
                    tracing::debug!(n = ids.len(), "read for the order");
                    jobs.push(ListingJob::Read(ReadJob {
                        open: Arc::clone(open),
                        ids,
                        needs: sort.spec.needs(),
                    }));
                }
            } else {
                // A folder no longer opened in place: its order waits for
                // nothing.
                listing.let_go_of_reading();
            }
            jobs.extend(listing.sort_job(sort).map(ListingJob::Sort));
        }
        jobs
    }

    /// The location the pane shows: where it was opened, or where its
    /// folder moved since (`Listing::address`).
    pub fn location(&self) -> Option<&Location> {
        self.open.as_ref().map(|o| self.listing.address(o.as_ref()))
    }

    /// Apply pending listing events, the kept locations' too, for at most
    /// `budget` in all: the listing shown first, the kept ones with what
    /// it left. Returns how many changed the shown listing; `backlog`
    /// says whether some are still waiting.
    pub fn pump(&mut self, budget: std::time::Duration) -> usize {
        let deadline = std::time::Instant::now() + budget;
        // What the window can draw no more goes at the next wake, every
        // pane's: a tab not shown says nothing it draws (`drawn`), and goes
        // through no `keep_only`.
        self.drawn_left.take_if(|drawn| drawn.over());
        let n = match &self.open {
            Some(open) => {
                let rx = open.events().clone();
                self.listing.drain(&rx, budget)
            }
            None => 0,
        };
        let mut moves: Vec<(Location, Location)> = self.follow_moved().into_iter().collect();
        let mut opened = 0;
        let mut members = false;
        // Which kept listings are of folders opened in place, asked once a
        // kept listing: a set, however many are open.
        let in_place: HashSet<&Location> = self.expanded.iter().map(|o| &o.location).collect();
        for kept in &mut self.kept {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                break;
            }
            let before = (kept.listing.names_version(), kept.listing.shown_version());
            let applied = kept.pump(left);
            if in_place.contains(&kept.location) {
                opened += applied;
                members |= before != (kept.listing.names_version(), kept.listing.shown_version());
            }
            moves.extend(kept.follow_moved());
        }
        // The searches left take what their walks send, so that one shown
        // again is as found (ADR-166); one unseen too long goes, a sleeping
        // tab's too.
        self.forget_unseen_searches();
        for search in &mut self.searches_left {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                break;
            }
            search.kept.pump(left);
        }
        if opened > 0 {
            self.tree_version += 1;
        }
        // Which opened folder holds which entry is made again only when
        // their entries came, went or were renamed: a batch of metadata,
        // each row scrolled to in a big folder opened in place, made it
        // again from every entry.
        if members {
            self.tree_members_version += 1;
            self.opened_moved();
        }
        if !moves.is_empty() {
            self.follow_moves(&moves);
        }
        self.follow_renamed();
        if self.open.is_none() {
            return 0;
        }
        if n + opened > 0 {
            self.retain_changed();
        }
        if n > 0 {
            self.take_reveal();
        }
        self.take_restore();
        n + opened
    }

    /// Follow the folder shown where it moved (`Listing::take_moved`): it is
    /// shown there, in its place in the history. Where it was reached
    /// before and now.
    fn follow_moved(&mut self) -> Option<(Location, Location)> {
        let open = self.open.as_ref()?;
        let (before, now) = self.listing.take_moved()?;
        if !open.location().is_path() {
            return None;
        }
        let before = before.unwrap_or_else(|| open.location().clone());
        self.replace_here(now.clone());
        Some((before, now))
    }

    /// Follow folders that moved, each where it was reached before and
    /// now: what the pane keeps of them or under them goes with them, the
    /// folders kept and opened in place (whose own listings, each watching
    /// its folder alone, see nothing move) and the narrowing's folder. The
    /// folder shown moved with one above it is not followed here: its
    /// listing would still name its files where they were. Its own listing
    /// says where it went where its watch tells (`follow_moved`): a Mac's,
    /// whose watch of its root tells a folder above it renamed; Linux's and
    /// Windows' watch nothing higher than the folder holding it.
    fn follow_moves(&mut self, moves: &[(Location, Location)]) {
        for (before, now) in moves {
            let (Some(from), Some(to)) = (before.path(), now.path()) else {
                continue;
            };
            let there = |location: &Location| {
                let path = moved_path(&location.path()?, &from, &to)?;
                Some(if path == to {
                    now.clone()
                } else {
                    Location::from_path(path)
                })
            };
            for kept in self.kept.iter_mut().chain(self.left.as_mut()) {
                if let Some(at) = there(&kept.location)
                    && at != kept.location
                {
                    kept.relocate(at);
                }
            }
            for o in &mut self.expanded {
                if let Some(at) = there(&o.location) {
                    o.location = at;
                }
                if let Some(at) = o.within.as_ref().and_then(there) {
                    o.within = Some(at);
                }
            }
        }
        self.expanded_changed();
    }

    /// What the pane keeps by entry follows the entries its listings say
    /// were renamed: the selection (and one waiting to come back), the
    /// folders opened in place at them.
    fn follow_renamed(&mut self) {
        let mut renamed = self.listing.take_renamed();
        for kept in &mut self.kept {
            renamed.extend(kept.listing.take_renamed());
        }
        if renamed.is_empty() {
            return;
        }
        self.selection.rekey(&renamed);
        if let Some(restore) = &mut self.restore {
            restore.rekey(&renamed);
        }
        self.renames.note(&renamed);
        self.leading.rekey(&renamed);
        let mut moved = false;
        if !self.expanded.is_empty() {
            // Looked up by entry, never walked for each folder opened in
            // place: a rename of a whole folder is ordinary. The first
            // rename of an entry, as a walk found it.
            let mut after: HashMap<EntryId, EntryId> = HashMap::with_capacity(renamed.len());
            for (before, to) in &renamed {
                after.entry(*before).or_insert(*to);
            }
            for o in &mut self.expanded {
                if let Some(to) = after.get(&o.at) {
                    o.at = *to;
                    moved = true;
                }
            }
        }
        if moved {
            self.expanded_changed();
        }
    }

    /// Drop from the selection what the pane no longer shows: an entry
    /// gone, a hidden file while hidden files are not shown (one renamed
    /// to a dot name too), a companion hidden beside its file, what the
    /// filter or the narrowing leaves out, a file the narrowing cannot tell
    /// yet included: it waits hidden, and nothing acts on what is hidden.
    pub(crate) fn retain_shown(&mut self) {
        self.keep_shown(false);
    }

    /// `retain_shown` asked only of `ids`, those a change just selected
    /// (`Selection::change`): the rest was selected, and shown, already. A
    /// pass over the whole selection happens only when one of them goes.
    pub(crate) fn retain_shown_of(&mut self, ids: &[EntryId]) {
        let folded = self.folded_entries();
        let holds = shows(
            &self.listing,
            &self.kept,
            &self.expanded,
            &self.lent,
            filters(
                &self.leading,
                self.filter.as_deref(),
                self.read.as_deref(),
                self.admits.as_ref(),
            ),
            self.sort,
        );
        let hidden: crate::hashing::Set<EntryId> = ids
            .iter()
            .copied()
            .filter(|id| !holds(*id) || folded.contains(id))
            .collect();
        if !hidden.is_empty() {
            self.selection.retain(|id| !hidden.contains(&id));
        }
    }

    /// Add `added` to the selection and take out `removed`
    /// (`Selection::change`), asking only of what it added whether the
    /// pane shows it: a selection looked over before the change is still
    /// looked over after it.
    pub(crate) fn change_selection(&mut self, added: &[EntryId], removed: &[EntryId]) {
        let before = self.selection.revision();
        self.selection.change(added, removed);
        self.retain_shown_of(added);
        let now = self.retain_key();
        if let Some(retained) = &mut self.retained
            && retained.key
                == (RetainKey {
                    selection: before,
                    ..now
                })
        {
            retained.key.selection = now.selection;
        }
    }

    /// `retain_shown`, the cursor going back to what is before it when its
    /// entry leaves the view (`Selection::retain_near`).
    fn keep_shown(&mut self, back: bool) {
        // The order as shown now: a fold may have just left entries out.
        let folded = self.folded_entries();
        let shown = if folded.is_empty() {
            self.shown.lock().clone()
        } else {
            Some(self.order())
        };
        let listed = shows(
            &self.listing,
            &self.kept,
            &self.expanded,
            &self.lent,
            filters(
                &self.leading,
                self.filter.as_deref(),
                self.read.as_deref(),
                self.admits.as_ref(),
            ),
            self.sort,
        );
        let holds = move |id: EntryId| listed(id) && !folded.contains(&id);
        match shown {
            Some(shown) => {
                let ways = self.found.shown().map(|tree| &tree.way_ids);
                self.selection.retain_near(holds, &shown, back, ways);
            }
            None => self.selection.retain(holds),
        }
        self.retained = Some(Retained {
            key: self.retain_key(),
            at: self.listings_at(),
        });
    }

    /// What decides which entries the pane shows, metadata aside, now.
    fn retain_key(&self) -> RetainKey {
        RetainKey {
            listing: (self.listing.id(), self.listing.shown_version()),
            tree: self.tree_members_version,
            filter: self.filter_tested,
            show_hidden: self.sort.show_hidden,
            selection: self.selection.revision(),
            lent: self.lent.version,
        }
    }

    /// The listings the pane shows entries of, the shown one's first, each
    /// by its id with its version.
    fn listings(&self) -> impl Iterator<Item = &Listing> {
        std::iter::once(&self.listing)
            .chain(opened(&self.kept, &self.expanded).map(|(_, k)| &k.listing))
    }

    fn listings_at(&self) -> Vec<(u64, u64)> {
        self.listings().map(|l| (l.id(), l.version())).collect()
    }

    /// `retain_shown` after a pump, only for what may have changed: nothing
    /// when only metadata did and no filter reads it, the entries it
    /// changed when one does (a narrowing), the whole selection only once
    /// what decides what is shown moved (an entry gone, hidden, the
    /// filter). A pass over a selection of a whole folder for each batch of
    /// its metadata was the folder's size each time.
    fn retain_changed(&mut self) {
        let Some(retained) = self.retained.take() else {
            return self.retain_shown();
        };
        if retained.key != self.retain_key() {
            return self.retain_shown();
        }
        let at = self.listings_at();
        let metadata = self.read.as_ref().is_some_and(|r| r.metadata);
        if at == retained.at || !metadata {
            self.retained = Some(Retained {
                key: retained.key,
                at,
            });
            return;
        }
        // A filter reads metadata: the selected entries whose metadata
        // changed are asked again, as long as each listing is the one
        // looked over and keeps what changed since.
        let same = at.len() == retained.at.len()
            && at
                .iter()
                .zip(&retained.at)
                .all(|(now, then)| now.0 == then.0);
        let asked = || -> Option<Vec<EntryId>> {
            let mut asked = Vec::new();
            for (listing, (_, then)) in self.listings().zip(&retained.at) {
                let changed = listing.updated_since(*then)?;
                asked.extend(changed.filter(|id| self.selection.contains(*id)));
            }
            Some(asked)
        };
        let Some(asked) = same.then(asked).flatten() else {
            return self.retain_shown();
        };
        self.retain_shown_of(&asked);
        self.retained = Some(Retained {
            key: self.retain_key(),
            at,
        });
    }

    /// Whether the pane shows entry `id`: listed, here or in a folder
    /// opened in place, not hidden (a dot file, a companion) and kept by
    /// the filter and the narrowing. What a command selects must be.
    pub fn is_shown(&self, id: EntryId) -> bool {
        self.shown_test()(id)
    }

    /// [`Pane::is_shown`] made once, for a test of many entries: what it
    /// reads of the pane is gathered once, not for each.
    pub fn shown_test(&self) -> impl Fn(EntryId) -> bool + '_ {
        let listed = shows(
            &self.listing,
            &self.kept,
            &self.expanded,
            &self.lent,
            self.text_filter(),
            self.sort,
        );
        let folded = self.folded_entries();
        move |id| listed(id) && !folded.contains(&id)
    }

    /// The entries a folded group holds: not shown (ADR-131, 2).
    fn folded_entries(&self) -> Arc<crate::hashing::Set<EntryId>> {
        if self.any_folded() {
            self.shown_groups().2
        } else {
            Arc::default()
        }
    }

    fn expanded_changed(&mut self) {
        self.expanded_version += 1;
        self.tree_version += 1;
        self.tree_members_version += 1;
        self.opened_moved();
    }

    /// The folders opened, the listings kept or theirs changed: which
    /// holds which entry is made again when next asked.
    fn opened_moved(&self) {
        self.opened_index.lock().take();
    }

    /// The opened folder, and its kept listing, holding entry `id`.
    fn opened_of(&self, id: EntryId) -> Option<(&Opened, &Kept)> {
        if self.expanded.is_empty() {
            return None;
        }
        let (e, k) = *self
            .opened_index
            .lock()
            .get_or_insert_with(|| OpenedIndex::of(&self.kept, &self.expanded))
            .0
            .get(&id)?;
        Some((self.expanded.get(e)?, self.kept.get(k)?))
    }

    /// Lend the pane `entries`, from the view `view` (`ViewSpec::id`):
    /// what it draws beside what the pane lists (Usage's blocks inside the
    /// folder's own entries, ADR-116), in place of what it lent before.
    /// Shown while lent, so selected and acted on as the listing's, but in
    /// no order. An entry lent again at its path as it was seen keeps its
    /// reading; one seen otherwise keeps what was read of it, read again
    /// once selected ([`Pane::lent_to_read`]). What the pane keeps by
    /// entry follows one renamed, or a name another file took, as a
    /// listing's (`lent_renamed`); what is no longer lent leaves the
    /// selection. Lending what is lent already changes nothing. Says the
    /// version lent, which [`Pane::lent_version`] gives until what is lent
    /// changes or the pane lets go of it (another location, dormancy).
    pub fn lend(&mut self, view: &str, entries: impl IntoIterator<Item = Loaned>) -> u64 {
        let next = self.lent.version + 1;
        let mut before = std::mem::take(&mut self.lent.entries);
        let mut same = true;
        let mut came = Vec::new();
        self.lent.entries = entries
            .into_iter()
            .map(|Loaned { entry, path, seen }| {
                let id = entry.id;
                let loan = match before.remove(&id) {
                    // As it was seen: its reading stands.
                    Some(known) if known.path == path && known.seen == seen => known,
                    // Seen otherwise: what was read of it shows until it
                    // is read again.
                    Some(known) if known.path == path => {
                        same = false;
                        Loan {
                            entry: known.entry,
                            path,
                            seen,
                            read: false,
                            since: next,
                        }
                    }
                    known => {
                        same = false;
                        if known.is_none() {
                            came.push(id);
                        }
                        Loan {
                            entry,
                            path,
                            seen,
                            read: false,
                            since: next,
                        }
                    }
                };
                (id, loan)
            })
            .collect();
        let lender = (!self.lent.entries.is_empty()).then(|| Arc::<str>::from(view));
        if same && before.is_empty() && (lender.is_none() || self.lent.by == lender) {
            return self.lent.version;
        }
        self.lent.by = lender;
        self.lent.version = next;
        self.lent.index();
        let renamed = lent_renamed(before.into_keys(), &came);
        self.selection.rekey(&renamed);
        self.retain_shown();
        self.lent.version
    }

    /// Let go of what `view` lent, if it lent what the pane holds: it
    /// draws it no more (another view shown, its plugin turned off).
    /// Whether anything was let go of.
    pub fn let_go_of_lent(&mut self, view: &str) -> bool {
        if self.lent.by.as_deref() != Some(view) {
            return false;
        }
        self.lend(view, std::iter::empty());
        true
    }

    /// The view that lent what the pane holds (`Pane::lend`).
    pub fn lent_by(&self) -> Option<&str> {
        self.lent.by.as_deref()
    }

    /// Changes as what a view lends changes and as the pane lets go of
    /// it, never as what is lent is read or found gone: a view lends again
    /// when it is not the version its lending said, and lending again
    /// asks for a reading (`lent_to_read`), so a reading that moved it
    /// read the selection again and again, forever.
    pub fn lent_version(&self) -> u64 {
        self.lent.version
    }

    /// Whether a view lent the pane anything.
    pub fn has_lent(&self) -> bool {
        !self.lent.entries.is_empty()
    }

    /// The entry a view lent of the file `file` at `path`
    /// ([`Pane::entry_at`]).
    fn lent_at(&self, file: crate::FileId, path: &Path) -> Option<&Entry> {
        self.lent
            .of_file
            .get(&file)?
            .iter()
            .filter_map(|id| self.lent.entries.get(id))
            .find(|loan| loan.path == path)
            .map(|loan| &loan.entry)
    }

    /// Whether `id` is an entry a view lent, which no listing holds.
    pub fn is_lent(&self, id: EntryId) -> bool {
        self.lent.entries.contains_key(&id)
            && self.listing.get(id).is_none()
            && self.opened_of(id).is_none()
    }

    /// Whether `id` is lent and not read since it was last lent: what a
    /// view asks to be read once it is selected.
    pub fn lent_to_read(&self, id: EntryId) -> bool {
        self.is_lent(id) && self.lent.entries.get(&id).is_some_and(|loan| !loan.read)
    }

    /// Those of `ids` lent and not read since, with where each is: what
    /// a hydration reads by path (`fs::read_paths`); and the version they
    /// are asked at, which their reading gives back (`lent_read`).
    pub(crate) fn lent_paths(&self, ids: &[EntryId]) -> (Vec<(EntryId, PathBuf)>, u64) {
        let paths = ids
            .iter()
            .filter(|id| self.lent_to_read(**id))
            .filter_map(|id| Some((*id, self.lent.entries.get(id)?.path.clone())))
            .collect();
        (paths, self.lent.version)
    }

    /// What was read of lent entries (`lent_paths`, at version `asked`):
    /// `found` read, `gone` no longer there, `unread` there and unreadable
    /// (marked `keys::UNREAD`, so nothing waits for them). An entry no
    /// longer lent is left alone, and so is one lent again since, seen
    /// otherwise: the reading is of what it was. Whether anything changed.
    pub(crate) fn lent_read(
        &mut self,
        found: Vec<Entry>,
        gone: &[EntryId],
        unread: &[EntryId],
        asked: u64,
    ) -> bool {
        use crate::entry::{Provenance, Value, keys};
        let mut changed = false;
        for entry in found {
            if let Some(loan) = self.lent.entries.get_mut(&entry.id)
                && loan.since <= asked
            {
                loan.entry = entry;
                loan.read = true;
                changed = true;
            }
        }
        for id in unread {
            if let Some(loan) = self.lent.entries.get_mut(id)
                && loan.since <= asked
            {
                // What was known of it stands.
                if !loan.entry.metadata.is_hydrated() {
                    loan.entry.metadata.set(
                        keys::UNREAD,
                        Value::Bool(true),
                        Provenance::Filesystem,
                    );
                }
                loan.read = true;
                changed = true;
            }
        }
        let went: Vec<EntryId> = gone
            .iter()
            .copied()
            .filter(|id| {
                self.lent
                    .entries
                    .get(id)
                    .is_some_and(|loan| loan.since <= asked)
            })
            .collect();
        for id in &went {
            self.lent.remove(*id);
        }
        let went = went.len();
        // The version stays: what the view lent is what it drew, and it
        // draws again once what drew it (a scan) sees the change.
        if went > 0 {
            self.retain_shown();
        }
        changed || went > 0
    }

    /// The folders opened in place under the one shown.
    pub fn expanded(&self) -> &[Opened] {
        &self.expanded
    }

    pub fn is_expanded(&self, location: &Location) -> bool {
        self.expanded.iter().any(|o| &o.location == location)
    }

    /// Whether the folder (or place) that is entry `at` is open in place.
    pub fn is_open_at(&self, at: EntryId) -> bool {
        if let Some(tree) = self.found.shown() {
            return tree.parents.contains(&at) && !self.found.folded.contains(&at);
        }
        self.expanded.iter().any(|o| o.at == at)
    }

    /// Changes whenever a folder is opened in place or closed, not as
    /// their listings fill: what a view that asks for folders to be opened
    /// keys its asking on, so it asks again once they were closed.
    pub fn expanded_version(&self) -> u64 {
        self.expanded_version
    }

    /// Changes whenever the entries or the order the opened folders add may
    /// have: a view keys what it drew on it beside the listing's version.
    pub fn tree_version(&self) -> u64 {
        self.tree_version
    }

    /// Changes whenever the entries the opened folders show may have (the
    /// set, their names, which are shown), not their metadata: what a view
    /// keys on beside the listing's `names_version`.
    pub fn tree_members_version(&self) -> u64 {
        self.tree_members_version
    }

    /// Open `location` in place, the folder (or place) that is entry `at`
    /// of the one shown or of one already opened. Returns whether it was
    /// not open there. Its listing is opened by the caller
    /// (`App::open_expanded`). Open at another entry of the pane (a folder
    /// under two roots of the Folders pane, Home under `/`), it moves
    /// there with what is open inside it, and the entry it left folds: a
    /// location is open once in a pane, its listing kept once, each of its
    /// entries one row (ADR-154, 6).
    pub(crate) fn expand(&mut self, location: Location, at: EntryId) -> bool {
        if self.location().is_none() || self.is_open_at(at) {
            return false;
        }
        let (within, root) = if self.listing.get(at).is_some() {
            (None, at)
        } else {
            match self.opened_of(at) {
                Some((o, _)) => (Some(o.location.clone()), o.root),
                None => return false,
            }
        };
        if let Some(i) = self.expanded.iter().position(|o| o.location == location) {
            return self.reopen_at(i, at, within, root);
        }
        // Opened for an agent's call (a walk it asked, its `expand`), it
        // is opened as that call, and so is what it releases.
        let asker = self
            .walking_as
            .clone()
            .or_else(crate::permissions::agent_call);
        if let Some(asker) = &asker {
            self.opened_as.insert(location.clone(), asker.clone());
        }
        // What the Folders pane had open below it on its volume, waiting
        // for it.
        if self.folders
            && let Some(folder) = location.path()
        {
            let (below, rest) = released_by(std::mem::take(&mut self.waiting), &folder, root);
            self.waiting = rest;
            if asker.is_some() {
                self.released_to_agent.extend(below.iter().cloned());
            }
            // Each under the root it was under, through the folders open as
            // it was left (ADR-155, 8).
            self.walks.extend(below.into_iter().map(|(to, under)| Walk {
                to,
                select: false,
                under: under.map_or(Under::Open, Under::Root),
                asked_by: asker.clone(),
            }));
        }
        self.expanded.push(Opened {
            location,
            at,
            within,
            root,
        });
        self.expanded_changed();
        true
    }

    /// Move the folder `expanded[i]` opens in place to entry `at`, held by
    /// the listing of `within` (`None`: the shown one's), with every folder
    /// opened inside it: nothing is listed again, nothing inside folds.
    /// They go last, in the order they were opened, so each stays after
    /// the one holding it. Refused where `at` is inside it, which would
    /// hold itself.
    fn reopen_at(
        &mut self,
        i: usize,
        at: EntryId,
        within: Option<Location>,
        root: EntryId,
    ) -> bool {
        // It and what is opened inside it, found by the folder holding
        // each: one pass, however deep.
        let inside = {
            let mut held: HashMap<&Location, Vec<usize>> = HashMap::new();
            for (j, o) in self.expanded.iter().enumerate() {
                if let Some(w) = &o.within {
                    held.entry(w).or_default().push(j);
                }
            }
            let mut inside = vec![false; self.expanded.len()];
            let mut next = vec![i];
            while let Some(j) = next.pop() {
                if !std::mem::replace(&mut inside[j], true) {
                    next.extend(held.get(&self.expanded[j].location).into_iter().flatten());
                }
            }
            inside
        };
        if let Some(w) = &within
            && self
                .expanded
                .iter()
                .zip(&inside)
                .any(|(o, inside)| *inside && &o.location == w)
        {
            return false;
        }
        self.expanded[i].at = at;
        self.expanded[i].within = within;
        let mut stay = Vec::with_capacity(inside.len());
        let mut moved = Vec::new();
        for (mut o, inside) in std::mem::take(&mut self.expanded).into_iter().zip(inside) {
            if inside {
                // Under the root it moved to, with what is inside it.
                o.root = root;
                moved.push(o);
            } else {
                stay.push(o);
            }
        }
        stay.append(&mut moved);
        self.expanded = stay;
        self.expanded_changed();
        true
    }

    /// Walk the Folders pane down to `to` (ADR-154): select it once
    /// reached (the folder the files show; a walk to select replaces the
    /// one before), or open it in place (as it was left).
    pub(crate) fn walk_to(&mut self, to: PathBuf, select: bool, under: Under) {
        if select {
            self.walks.retain(|w| !w.select);
        }
        if !self
            .walks
            .iter()
            .any(|w| w.to == to && w.select == select && w.under == under)
        {
            self.walks.push(Walk {
                to,
                select,
                under,
                asked_by: crate::permissions::agent_call(),
            });
        }
    }

    /// Keep `folders` waiting until the user opens one above them in place
    /// under the root each was under, if known (ADR-154, 10; ADR-155, 8).
    pub(crate) fn wait_for(&mut self, folders: impl IntoIterator<Item = Waiting>) {
        let mut waits: HashSet<PathBuf> = self.waiting.iter().map(|(w, _)| w.clone()).collect();
        for (folder, root) in folders {
            if waits.insert(folder.clone()) {
                self.waiting.push((folder, root));
            }
        }
    }

    /// The folders the Folders pane has open in place, and those waiting
    /// or on their way to it, each with the root it is under (`None`: not
    /// known): what its window remembers (ADR-154, 10; ADR-155, 8). Read
    /// from what it holds, not from its listing, so a pane asleep (the
    /// folders or the sidebar put away) answers as awake.
    pub fn folders_open(&self) -> Vec<(PathBuf, Option<EntryId>)> {
        let mut seen = HashSet::new();
        let open = self
            .expanded
            .iter()
            .filter_map(|o| Some((o.location.path()?, Some(o.root))));
        let on_the_way = self.walks.iter().filter(|w| !w.select).map(|w| {
            let root = match w.under {
                Under::Root(root) => Some(root),
                Under::Any | Under::Open => None,
            };
            (w.to.clone(), root)
        });
        open.chain(on_the_way)
            .chain(self.waiting.iter().cloned())
            .filter(|(folder, _)| seen.insert(folder.clone()))
            .collect()
    }

    /// The roots of the Folders pane open in place: the rows whose folder
    /// is open (ADR-155, 8), by what it holds, asleep or awake.
    pub fn roots_open(&self) -> Vec<EntryId> {
        self.expanded
            .iter()
            .filter(|o| o.within.is_none())
            .map(|o| o.at)
            .collect()
    }

    /// Take its walks a step further, as far as its listings have their
    /// folders: whether it opened a folder in place, whose listing the
    /// caller opens (`App::open_expanded`).
    pub(crate) fn advance_walks(&mut self) -> bool {
        if self.walks.is_empty() || self.open.is_none() {
            return false;
        }
        // What this pass opens in place, listed once it returns.
        let mut opened = std::collections::HashSet::new();
        let mut left = Vec::new();
        for walk in std::mem::take(&mut self.walks) {
            self.walking_as.clone_from(&walk.asked_by);
            let walked = self.walk(&walk, &mut opened);
            self.walking_as = None;
            match walked {
                Walked::Wait => left.push(walk),
                Walked::Rootless if !walk.select => {
                    let root = match walk.under {
                        Under::Root(root) => Some(root),
                        Under::Any | Under::Open => None,
                    };
                    self.waiting.push((walk.to, root));
                }
                // The folder the files show, not reached: the tree marks
                // nothing rather than the folder it showed before
                // (ADR-154, 8).
                Walked::Unreached | Walked::Rootless if walk.select => self.selection.clear(),
                Walked::Done | Walked::Unreached | Walked::Rootless => {}
            }
        }
        // What the walk opened made wait no more (`expand`).
        left.append(&mut self.walks);
        self.walks = left;
        !opened.is_empty()
    }

    /// One walk, as far as it goes now.
    fn walk(&mut self, walk: &Walk, opened: &mut std::collections::HashSet<Location>) -> Walked {
        // The root holding it: the deepest of the rows whose folder does,
        // among those it may go under.
        let root = self
            .listing
            .ids()
            .filter_map(|id| {
                let folder = self.location_of(id)?.path()?;
                walk.to.starts_with(&folder).then_some((id, folder))
            })
            .filter(|(id, folder)| match walk.under {
                Under::Any => true,
                Under::Open => self.is_open_at(*id) || (walk.select && *folder == walk.to),
                Under::Root(root) => *id == root,
            })
            .max_by_key(|(_, folder)| folder.components().count());
        let Some((mut at, mut folder)) = root else {
            return if self.listing.is_complete() {
                Walked::Rootless
            } else {
                Walked::Wait
            };
        };
        let names: Vec<OsString> = walk
            .to
            .strip_prefix(&folder)
            .map(|rest| {
                rest.components()
                    .map(|c| c.as_os_str().to_owned())
                    .collect()
            })
            .unwrap_or_default();
        // To a root's own folder: a place unfolded, or a start's root.
        let to_root = names.is_empty();
        for name in names {
            let location = Location::from_path(&folder);
            // Open under another root (`/` holding Home), a reveal moves it
            // to this one, the deepest, and lands on the copy it opens; a
            // walk that reopens what was left open (a start's, one an
            // opening released) goes through it where it is, never folding
            // the row the user just opened (ADR-154, 6).
            if (walk.select || !self.is_expanded(&location)) && self.expand(location.clone(), at) {
                opened.insert(location.clone());
            }
            // Opened by this pass, it is listed once the caller opens it
            // (`App::open_expanded`); open before and still unlisted, its
            // opening failed, as it said, or it could not be opened here.
            let Some(kept) = self.kept.iter().find(|k| k.location == location) else {
                return if opened.contains(&location) {
                    Walked::Wait
                } else {
                    Walked::Unreached
                };
            };
            match kept.listing.named(&name).find(|e| e.is_dir()).map(|e| e.id) {
                Some(id) => {
                    at = id;
                    folder.push(&name);
                }
                None if kept.listing.is_complete() || kept.listing.error().is_some() => {
                    return Walked::Unreached;
                }
                None => return Walked::Wait,
            }
        }
        if walk.select {
            self.selection.set([at]);
        } else {
            // Open already, it stays where it is; but a place unfolded (a
            // walk to its root's own folder, the user's or a start's) is
            // the user's opening, as the `expand` command's: open under
            // another place (Documents under Home), it moves under this one
            // with what is open inside it, and the row it left folds
            // (ADR-154, 6; ADR-155, 2).
            let location = Location::from_path(&folder);
            let moves = to_root && matches!(walk.under, Under::Root(_));
            if (moves || !self.is_expanded(&location)) && self.expand(location.clone(), at) {
                opened.insert(location);
            }
        }
        Walked::Done
    }

    /// Close the opened folders `closes` holds, and every one opened inside
    /// them; what the selection held there goes. Returns whether some were
    /// open.
    fn close_where(&mut self, closes: impl Fn(&Opened) -> bool) -> bool {
        let mut gone: HashSet<Location> = self
            .expanded
            .iter()
            .filter(|o| closes(o))
            .map(|o| o.location.clone())
            .collect();
        if gone.is_empty() {
            return false;
        }
        // What is opened inside each, found by the folder holding it: one
        // pass, however deep and however many are open (Fold All).
        let mut held: HashMap<&Location, Vec<&Location>> = HashMap::new();
        for o in &self.expanded {
            if let Some(w) = &o.within {
                held.entry(w).or_default().push(&o.location);
            }
        }
        let mut next: Vec<Location> = gone.iter().cloned().collect();
        while let Some(location) = next.pop() {
            for inside in held.get(&location).into_iter().flatten() {
                if gone.insert((*inside).clone()) {
                    next.push((*inside).clone());
                }
            }
        }
        self.expanded.retain(|o| !gone.contains(&o.location));
        self.expanded_changed();
        // A cursor inside goes back to the folder that held it.
        self.keep_shown(true);
        true
    }

    /// Close `location` and every folder opened inside it; what the
    /// selection held there goes. Returns whether it was open.
    pub(crate) fn collapse(&mut self, location: &Location) -> bool {
        self.close_where(|o| &o.location == location)
    }

    /// Close the folder of the Folders pane's root `root` and every folder
    /// opened inside it: a place folded in the sidebar (ADR-155, 2).
    pub(crate) fn close_root(&mut self, root: EntryId) -> bool {
        self.close_where(|o| o.at == root && o.within.is_none())
    }

    /// Every location it holds open: the one it shows, those it keeps
    /// beside it (its view's, the folders opened in place) and the one just
    /// left, which going back takes as it stands. What a volume mounted or
    /// let go of reaches (`App::volumes_changed`, ADR-149).
    pub(crate) fn held_open(&self) -> Vec<Arc<dyn OpenLocation>> {
        self.open
            .iter()
            .cloned()
            .chain(
                self.kept
                    .iter()
                    .chain(&self.left)
                    .filter_map(|k| k.open.clone()),
            )
            .collect()
    }

    /// What it holds open of `folders`: the folder it shows, those it
    /// keeps beside it and the one just left.
    pub(crate) fn open_in(&self, folders: &[PathBuf]) -> Vec<Arc<dyn OpenLocation>> {
        let of = |path: Option<&Path>| path.is_some_and(|p| folders.iter().any(|f| f == p));
        let shown = self
            .open
            .iter()
            .filter(|_| of(self.location().and_then(Location::path).as_deref()))
            .cloned();
        let kept = self
            .kept
            .iter()
            .chain(&self.left)
            .filter(|k| of(k.path.as_deref()))
            .filter_map(|k| k.open.clone());
        shown.chain(kept).collect()
    }

    /// Before the volume at `path` is unmounted (`App::release`): close the
    /// folders kept beside the one shown or opened in place that `gone`
    /// names (they could not hold nothing), forget what was just left
    /// there, which is only drawn, and let go of the searches left there,
    /// whose walks would hold it. A pane asleep on it measures it no more
    /// (Usage goes on through a tab's sleep, `shown_lifetime`).
    pub(crate) fn release_left_under(&mut self, path: &Path, gone: impl Fn(&Location) -> bool) {
        self.close_where(|o| gone(&o.location));
        self.kept.retain(|k| !gone(&k.location));
        if self.left.as_ref().is_some_and(|left| left.is_on(path)) {
            self.left = None;
            self.drawn_left = None;
        }
        self.searches_left.retain(|s| !s.kept.is_on(path));
        let asleep_there = self.is_dormant()
            && self
                .shown()
                .and_then(Location::path)
                .is_some_and(|at| at.starts_with(path));
        if asleep_there {
            self.end_shown_work();
        }
        self.opened_moved();
    }

    /// Let go of the locations `gone` names (a scheme no plugin opens any
    /// more) that it keeps beside the one shown, has opened in place (with
    /// what is open inside them) or has just left. Each closes as it drops.
    pub(crate) fn release_where(&mut self, gone: impl Fn(&Location) -> bool) {
        self.close_where(|o| gone(&o.location));
        if self.left.as_ref().is_some_and(|k| gone(&k.location)) {
            self.left = None;
        }
        self.drawn_left = None;
        self.kept.retain(|k| !gone(&k.location));
        self.searches_left.retain(|s| !gone(&s.kept.location));
        self.opened_moved();
    }

    /// Close every folder opened in place.
    pub fn collapse_all(&mut self) -> bool {
        if self.fold_all() {
            return true;
        }
        if self.expanded.is_empty() {
            return false;
        }
        self.expanded.clear();
        self.expanded_changed();
        // A cursor inside goes back to the folder of the shown listing
        // that held it.
        self.keep_shown(true);
        true
    }

    /// An entry the pane shows: the shown listing's, or an opened folder's.
    pub fn entry(&self, id: EntryId) -> Option<&Entry> {
        self.listing
            .get(id)
            .or_else(|| self.opened_of(id).and_then(|(_, k)| k.listing.get(id)))
            .or_else(|| self.lent.entries.get(&id).map(|loan| &loan.entry))
    }

    /// An entry as a view draws it: one the pane holds (`entry`), or, while
    /// the window gets the folder gone to ready (ADR-120, ADR-163), one of
    /// the listing it still draws (`drawn`): the folder left, wherever the
    /// pane keeps it (`can_draw`), with the folders opened in place in it.
    /// Never what a command acts on: the pane's order and selection are
    /// the folder gone to's.
    pub fn drawn_entry(&self, id: EntryId) -> Option<&Entry> {
        self.entry(id)
            .or_else(|| self.drawn_kept()?.get(id))
            .or_else(|| {
                self.drawn_left()?
                    .iter()
                    .find_map(|listing| listing.get(id))
            })
    }

    /// The entry the pane shows of the file `file` at `path`: of a file
    /// with several names, the one listed there (ADR-049). Found by its
    /// name and file in each listing (`Listing::named_file`), so a command
    /// may ask it of each entry of a selection of a whole folder; one a
    /// view lent (ADR-116) by its file and its path.
    pub fn entry_at(&self, file: crate::FileId, path: &Path) -> Option<&Entry> {
        let name = path.file_name()?;
        std::iter::once(&self.listing)
            .chain(self.kept.iter().map(|k| &k.listing))
            .flat_map(|l| l.named_file(name, file))
            .find(|e| self.path_of(e.id).as_deref() == Some(path))
            .or_else(|| self.lent_at(file, path))
    }

    /// The renames the pane followed after the first `seen` it ever
    /// followed (each id before and after, in order), and how many it has
    /// followed now, to ask from next time. Those older than the latest
    /// [`RENAMES_KEPT`] are gone.
    pub fn renames_since(&self, seen: u64) -> (u64, impl Iterator<Item = (EntryId, EntryId)> + '_) {
        let Renames { kept, followed } = &self.renames;
        let first_kept = followed - kept.len() as u64;
        let skip = usize::try_from(seen.saturating_sub(first_kept)).unwrap_or(usize::MAX);
        (*followed, kept.iter().copied().skip(skip))
    }

    /// The listing (`Listing::id`) that holds entry `id`: the shown one's,
    /// or an opened folder's. An entry that moves from one to another (a
    /// file dragged between two tags opened in place) arrives bare in the
    /// other, to be hydrated again.
    /// The location whose listing holds entry `id`: the one shown, or a
    /// folder or a place opened in place (the tree's, the board's columns).
    pub fn holder(&self, id: EntryId) -> Option<&Location> {
        if self.listing.get(id).is_some() {
            return self.location();
        }
        self.opened_of(id).map(|(o, _)| &o.location)
    }

    pub fn listing_of(&self, id: EntryId) -> Option<u64> {
        if self.listing.get(id).is_some() {
            return Some(self.listing.id());
        }
        self.opened_of(id).map(|(_, k)| k.listing.id())
    }

    /// Where an entry of an opened folder lives. `None` for the shown
    /// listing's own entries, which only its location knows. An opened
    /// place's (a tag's) are asked of it: plugin code, like `path_of`.
    pub fn opened_path(&self, id: EntryId) -> Option<PathBuf> {
        if self.expanded.is_empty() || self.listing.get(id).is_some() {
            return None;
        }
        let (o, k) = self.opened_of(id)?;
        match o.location.path() {
            Some(dir) => k.listing.get(id).map(|e| dir.join(&e.name)),
            None => k.open.as_ref()?.path_of(id),
        }
    }

    /// Where an entry the pane shows lives on disk. Asks the location for
    /// its own entries: plugin code, called under the caller's lock.
    pub fn path_of(&self, id: EntryId) -> Option<PathBuf> {
        self.opened_path(id).or_else(|| {
            // A lent entry is no listing's: the location never knew it.
            if self.listing.get(id).is_none()
                && let Some(loan) = self.lent.entries.get(&id)
            {
                return Some(loan.path.clone());
            }
            self.open.as_ref()?.path_of(id)
        })
    }

    /// Where a place the pane shows leads, or a folder that does not open
    /// at its path (a trashed folder: `OpenLocation::location_of`; a
    /// trashed package too, ADR-158): plugin code, called under the
    /// caller's lock, like `path_of`. Opening it, in a tab, in place, and
    /// dropping on it, all go there.
    pub fn location_of(&self, id: EntryId) -> Option<Location> {
        if !id.is_place() && !self.entry(id).is_some_and(crate::Entry::is_folder_on_disk) {
            return None;
        }
        if self.listing.get(id).is_some() {
            return self.open.as_ref()?.location_of(id);
        }
        self.opened_of(id)
            .and_then(|(_, k)| k.open.as_ref()?.location_of(id))
    }

    /// The location opening entry `id` shows: where a place leads, or a
    /// folder that does not open at its path (`location_of`), else a
    /// folder's own path; `None` for a file. Plugin code, called under the
    /// caller's lock, like `path_of`.
    pub fn leads_to(&self, id: EntryId) -> Option<Location> {
        self.location_of(id).or_else(|| {
            self.entry(id).filter(|e| e.is_dir())?;
            self.path_of(id).map(Location::from_path)
        })
    }

    /// The folder what is asked of it happens in (a paste, a new folder, a
    /// terminal, a command of the folder's background): the one it shows,
    /// and in the Folders pane, which shows its roots, the folder under its
    /// cursor, else its one row selected (ADR-154, 7).
    pub fn works_in(&self) -> Option<Location> {
        if !self.folders {
            return self.location().cloned();
        }
        let at = self.selection.cursor.or_else(|| {
            let mut chosen = self.selection.iter();
            let one = chosen.next()?;
            chosen.next().is_none().then_some(one)
        })?;
        self.leads_to(at)
    }

    /// How many opened folders deep entry `id` is: 0 for the shown
    /// listing's own entries.
    pub fn depth(&self, id: EntryId) -> usize {
        if let Some(tree) = self.found.shown() {
            return tree.depth.get(&id).map_or(0, |depth| *depth as usize);
        }
        if self.expanded.is_empty() || self.listing.get(id).is_some() {
            return 0;
        }
        let Some((o, _)) = self.opened_of(id) else {
            return 0;
        };
        let mut depth = 1;
        let mut within = o.within.as_ref();
        while let Some(w) = within {
            depth += 1;
            within = self
                .expanded
                .iter()
                .find(|o| &o.location == w)
                .and_then(|o| o.within.as_ref());
            if depth > self.expanded.len() {
                break;
            }
        }
        depth
    }

    /// The open locations of the folders opened in place.
    pub(crate) fn opened_locations(&self) -> Vec<Arc<dyn OpenLocation>> {
        opened(&self.kept, &self.expanded)
            .filter_map(|(_, k)| k.open.clone())
            .collect()
    }

    /// `ids` by the location that lists them: the shown one, an opened
    /// folder's, or one kept beside it that its view also shows (a column
    /// of the columns view, `PaneView::kept_locations`). For hydration,
    /// called outside the lock.
    pub(crate) fn by_location(
        &self,
        ids: &[EntryId],
    ) -> Vec<(Arc<dyn OpenLocation>, Vec<EntryId>)> {
        let mut out: Vec<(Arc<dyn OpenLocation>, Vec<EntryId>)> = Vec::new();
        for &id in ids {
            // No location knows a lent entry: it is read by its path
            // (`lent_paths`).
            if self.is_lent(id) {
                continue;
            }
            let open = if self.listing.get(id).is_some() {
                self.open.as_ref()
            } else {
                self.opened_of(id)
                    .and_then(|(_, k)| k.open.as_ref())
                    .or_else(|| {
                        self.kept
                            .iter()
                            .find(|k| k.listing.get(id).is_some())
                            .and_then(|k| k.open.as_ref())
                    })
                    .or(self.open.as_ref())
            };
            let Some(open) = open else { continue };
            match out.iter_mut().find(|(o, _)| Arc::ptr_eq(o, open)) {
                Some((_, ids)) => ids.push(id),
                None => out.push((Arc::clone(open), vec![id])),
            }
        }
        out
    }

    /// The entries the pane shows, in the order shown: the listing sorted,
    /// each opened folder's entries after it, sorted the same way, those
    /// the filter and the narrowing keep. What range selection, select
    /// all and the views follow.
    pub fn order(&self) -> Arc<[EntryId]> {
        let order = self.shown_groups().0;
        *self.shown.lock() = Some(Arc::clone(&order));
        order
    }

    /// The order shown and its groups' spans, made together: a folded
    /// group's entries left out of the order (ADR-131, 2), its span kept
    /// with none of them (`len` 0) and its count; and the entries left out.
    fn shown_groups(
        &self,
    ) -> (
        Arc<[EntryId]>,
        Arc<[crate::grouping::Span]>,
        Arc<crate::hashing::Set<EntryId>>,
    ) {
        let unfolded = self.found_order(self.flat_order());
        let spans = self.groups_of(&unfolded);
        if spans.is_empty() || !self.any_folded() {
            return (unfolded, spans, Arc::default());
        }
        let mut cache = self.fold_cache.lock();
        if let Some(c) = cache.as_ref()
            && Arc::ptr_eq(&c.from, &unfolded)
            && Arc::ptr_eq(&c.spans_from, &spans)
            && c.version == self.folds.version
        {
            return (
                Arc::clone(&c.order),
                Arc::clone(&c.spans),
                Arc::clone(&c.folded),
            );
        }
        let mut order = Vec::with_capacity(unfolded.len());
        let mut folded = crate::hashing::Set::default();
        let shown: Arc<[crate::grouping::Span]> = spans
            .iter()
            .map(|span| {
                let start = order.len();
                let entries = &unfolded[span.start..span.start + span.len];
                let fold = self.folds.groups.contains(&fold_key(span.group.as_deref()));
                if fold {
                    folded.extend(entries.iter().copied());
                } else {
                    order.extend_from_slice(entries);
                }
                crate::grouping::Span {
                    start,
                    len: if fold { 0 } else { span.len },
                    count: span.count,
                    group: span.group.clone(),
                }
            })
            .collect();
        let order: Arc<[EntryId]> = order.into();
        let folded = Arc::new(folded);
        *cache = Some(FoldCache {
            from: unfolded,
            spans_from: spans,
            version: self.folds.version,
            order: Arc::clone(&order),
            spans: Arc::clone(&shown),
            folded: Arc::clone(&folded),
        });
        (order, shown, folded)
    }

    /// Whether any group of the criterion the pane groups by is folded,
    /// under a view that draws the folded group's heading.
    fn any_folded(&self) -> bool {
        self.folds_drawn && !self.folds.groups.is_empty() && self.folds.by == self.sort.group_key()
    }

    /// Whether the view shown draws its groups' headings, so that a fold
    /// takes a group's entries out (`folds_drawn`): what the shell's view
    /// says (`PaneView::draws_headings`). Whether what is shown changed:
    /// the folded groups' entries come back, or leave (what was selected of
    /// them let go).
    pub(crate) fn set_folds_drawn(&mut self, drawn: bool) -> bool {
        if self.folds_drawn == drawn {
            return false;
        }
        let folded = !self.folds.groups.is_empty();
        self.folds_drawn = drawn;
        if !folded {
            return false;
        }
        self.folds.version += 1;
        if drawn {
            self.retain_shown();
        }
        true
    }

    /// Whether a fold takes a group's entries out here (`set_folds_drawn`).
    pub fn folds_drawn(&self) -> bool {
        self.folds_drawn
    }

    /// The order shown with the entries of its folded groups in it: what
    /// the pane lists, as its footer counts and weighs it; the order itself
    /// (`order`, the same) when nothing is folded.
    pub fn order_unfolded(&self) -> Arc<[EntryId]> {
        self.found_order(self.flat_order())
    }

    /// Fold or open the pane's groups as `mode` says, group `group` of
    /// those it shows (`groups`) for those that name one: whether anything
    /// changed. What was selected in a group folded is no longer.
    pub fn fold_groups(&mut self, group: Option<usize>, mode: FoldMode) -> bool {
        let by = self.sort.group_key();
        if by.is_none() {
            return false;
        }
        if self.folds.by != by {
            self.folds.by = by;
            self.folds.groups.clear();
        }
        let spans = self.groups();
        // Without one, the cursor's: the group whose span holds it.
        let group = group.or_else(|| {
            let cursor = self.selection.cursor?;
            let at = self.order().iter().position(|id| *id == cursor)?;
            spans
                .partition_point(|span| span.start <= at)
                .checked_sub(1)
        });
        let key = group
            .and_then(|n| spans.get(n))
            .map(|span| fold_key(span.group.as_deref()));
        let before = self.folds.groups.clone();
        let groups = &mut self.folds.groups;
        match (mode, key) {
            (FoldMode::UnfoldAll, _) => groups.clear(),
            (FoldMode::FoldOthers, Some(key)) => {
                groups.clear();
                groups.extend(
                    spans
                        .iter()
                        .map(|span| fold_key(span.group.as_deref()))
                        .filter(|other| *other != key),
                );
            }
            (FoldMode::Fold, Some(key)) => {
                groups.insert(key);
            }
            (FoldMode::Unfold, Some(key)) => {
                groups.remove(&key);
            }
            (FoldMode::Toggle, Some(key)) => {
                if !groups.remove(&key) {
                    groups.insert(key);
                }
            }
            (_, None) => {}
        }
        if self.folds.groups == before {
            return false;
        }
        self.folds.version += 1;
        self.retain_shown();
        true
    }

    /// What its sort, and its view (`show_fields`), read on demand and the
    /// entries of its order lack (ADR-131, 4), by listing: its own and
    /// those of the folders it opened in place, each once whole. Every
    /// entry is asked the first time, and again when the fields, the
    /// providers (`revision`) or a file (`Listing::fields_version`)
    /// changed, the reading before given up; else only what came or
    /// changed since (`Listing::updated_since`), the reading before going
    /// on: a folder whose names change does not walk all its entries
    /// again. A folder is never asked, nor a place. What was read is kept
    /// (`App::fields`) and the listing's; an answer not given (no
    /// provider, a read that failed) leaves the field unknown, asked again
    /// once the providers change.
    pub(crate) fn fields_to_read(&mut self, revision: u64) -> Vec<FieldsAsked> {
        let mut fields = self.sort.fields();
        for field in &self.fields_shown {
            if !fields.contains(field) {
                fields.push(field);
            }
        }
        let before = std::mem::take(&mut self.fields_asked);
        if fields.is_empty() || self.open.is_none() {
            for at in before {
                at.cancel.cancel();
            }
            return Vec::new();
        }
        let own = std::iter::once((&self.listing, self.open.as_ref()));
        let in_place =
            opened(&self.kept, &self.expanded).map(|(_, k)| (&k.listing, k.open.as_ref()));
        let (mut now, mut asked, mut carried) = (Vec::new(), Vec::new(), Vec::new());
        for (listing, open) in own.chain(in_place) {
            let id = listing.id();
            let was = before.iter().find(|at| at.listing == id);
            let Some(open) = open.filter(|_| listing.is_complete()) else {
                // Asked once whole; what was asked of it goes on.
                if let Some(was) = was {
                    now.push(was.clone());
                    carried.push(id);
                }
                continue;
            };
            let same = was.filter(|at| {
                at.fields == fields
                    && at.revision == revision
                    && at.fields_version == listing.fields_version()
            });
            let lacking = |e: &Entry| {
                if e.is_folder_on_disk() || e.is_place() {
                    return None;
                }
                let lacks: Vec<&'static str> = fields
                    .iter()
                    .copied()
                    .filter(|field| e.metadata.value(field).is_none())
                    .collect();
                if lacks.is_empty() {
                    return None;
                }
                Some((
                    e.id,
                    open.path_of(e.id)?,
                    crate::fields::identity_of_entry(e),
                    lacks,
                ))
            };
            let entries: Vec<_> = match same.map(|at| listing.updated_since(at.version)) {
                Some(Some(since)) => {
                    let mut seen = crate::hashing::Set::<EntryId>::default();
                    since
                        .filter(|id| seen.insert(*id))
                        .filter_map(|id| listing.get(id))
                        .filter_map(lacking)
                        .collect()
                }
                // Asked anew, or what changed since is no longer told:
                // every entry.
                _ => listing.iter().filter_map(lacking).collect(),
            };
            let cancel = match same {
                Some(at) => {
                    carried.push(id);
                    at.cancel.clone()
                }
                None => self.location_lifetime.child(),
            };
            if !entries.is_empty() {
                asked.push(FieldsAsked {
                    pane: self.id,
                    listing: id,
                    cancel: cancel.clone(),
                    entries,
                });
            }
            now.push(FieldsAt {
                listing: id,
                fields: fields.clone(),
                revision,
                fields_version: listing.fields_version(),
                version: listing.version(),
                cancel,
            });
        }
        // Asked anew, or of a listing no longer in the order: given up.
        for at in before {
            if !carried.contains(&at.listing) {
                at.cancel.cancel();
            }
        }
        self.fields_asked = now;
        asked
    }

    /// Take what was read on demand (`App::read_wanted_fields`) into the
    /// listing it was read for, its own or a folder's it opened in place,
    /// while it holds it: each value of an entry whose file is still the
    /// one read (its identity, `fields::identity_of_entry`). An answer
    /// read before the file changed is not taken: the change asks it
    /// again (`fields_to_read`). Whether what the pane shows changed.
    pub(crate) fn take_fields(&mut self, listing: u64, values: Vec<FieldRead>) -> bool {
        let (target, opened) = if self.listing.id() == listing {
            (&mut self.listing, false)
        } else if let Some(kept) = self.kept.iter_mut().find(|k| k.listing.id() == listing) {
            (&mut kept.listing, true)
        } else {
            return false;
        };
        let values: Vec<_> = values
            .into_iter()
            .filter(|(id, _, read, _)| {
                target
                    .get(*id)
                    .is_some_and(|e| crate::fields::identity_of_entry(e) == *read)
            })
            .map(|(id, key, _, value)| (id, key, value))
            .collect();
        let changed = target.set_fields(values);
        if changed && opened {
            self.tree_version += 1;
        }
        changed
    }

    /// What its folder's version control is to say of its entries (ADR-134):
    /// asked once its listing is whole, again when its names change, it
    /// opens a folder in place, the providers change, or the provider says
    /// the answer it gave may have (`StatesProvider::generation`: its
    /// repository moved, a window came to the front); when a file is
    /// written in it, in a folder it opened or in a column above it, at
    /// once after a quiet while, else every `STATES_WRITTEN_PACE`. The
    /// columns above it its view shows are asked of with it (`above`). A
    /// place, a search or a remote mount (where each file's stat is a
    /// request) is not asked, and what was said of its entries goes; so
    /// does it once no provider is left.
    pub(crate) fn states_to_read(
        &mut self,
        providers: &crate::vcs::StatesProviders,
    ) -> Option<StatesAsked> {
        let folder = self.location().and_then(Location::path);
        let askable = folder
            .as_ref()
            .is_some_and(|folder| crate::fs::reach::of(folder).is_none())
            && !providers.is_empty();
        if !askable {
            if let Some(reading) = self.states_reading.take() {
                reading.cancel();
            }
            self.states_asked = None;
            self.states_due = None;
            if self.states_said.is_some() {
                self.forget_states();
            }
            return None;
        }
        if !self.listing.is_complete() || self.open.is_none() {
            // Asked once it is whole, its own reason then.
            self.states_due = None;
            return None;
        }
        let folder = folder?;
        let above: Vec<&Kept> = self
            .kept
            .iter()
            .filter(|kept| {
                kept.path
                    .as_deref()
                    .is_some_and(|path| path != folder && folder.starts_with(path))
            })
            .collect();
        let (mut names, mut written) = (0u64, 0u64);
        for listing in self
            .listings()
            .chain(above.iter().map(|kept| &kept.listing))
        {
            names = names
                .wrapping_add(listing.id())
                .wrapping_add(listing.names_version());
            written = written.wrapping_add(listing.rewritten_version());
        }
        let above: Vec<PathBuf> = above.iter().filter_map(|kept| kept.path.clone()).collect();
        let opened: Vec<PathBuf> = opened(&self.kept, &self.expanded)
            .filter_map(|(_, kept)| kept.path.clone())
            .collect();
        let generation = self
            .states_said
            .as_ref()
            .map_or(0, |(id, key, _)| providers.generation(id, *key));
        let at = (
            self.listing.id(),
            names,
            self.tree_members_version,
            providers.revision(),
            generation,
        );
        let now = std::time::Instant::now();
        if let Some((asked, was_written, when)) = &self.states_asked
            && *asked == at
        {
            if *was_written == written {
                self.states_due = None;
                return None;
            }
            let since = now.duration_since(*when);
            if since < STATES_WRITTEN_PACE {
                // Held back by the pace: due by itself once it ends, the
                // pane woken then (`App::pace_states`), whatever else comes.
                self.states_due.get_or_insert_with(|| {
                    std::time::SystemTime::now() + STATES_WRITTEN_PACE.saturating_sub(since)
                });
                return None;
            }
        }
        self.states_due = None;
        self.states_asked = Some((at, written, now));
        if let Some(reading) = self.states_reading.take() {
            reading.cancel();
        }
        self.states_asking += 1;
        let cancel = self.location_lifetime.child();
        self.states_reading = Some(cancel.clone());
        Some(StatesAsked {
            pane: self.id,
            listing: self.listing.id(),
            asking: self.states_asking,
            folder,
            above,
            opened,
            cancel,
        })
    }

    /// Take the answer kept while a sort held a listing it writes
    /// (`take_states`), once none is held: asked at each pump, a sort's end
    /// waking it. Whether any entry changed.
    pub(crate) fn take_held_states(&mut self) -> bool {
        match self.states_held.take() {
            Some((listing, asking, said)) => self.take_states(listing, asking, said),
            None => false,
        }
    }

    /// When an asking of its version control held back by the pace
    /// (`STATES_WRITTEN_PACE`: files written since the last) is due: the
    /// pane is woken then (`App::pace_states`). `None` when none waits.
    pub fn states_due(&self) -> Option<std::time::SystemTime> {
        self.states_due
    }

    /// Take what the version control said (`said`: who, and what, made
    /// ready on the worker; `None` where none knows the folder) into the
    /// entries of the listing it was asked for, if it is still the one
    /// shown and this the latest asking, of the folders opened in place
    /// below it and of the columns above it under the answer's root, each
    /// by its path from that root (`take_vcs`). Whether any changed.
    ///
    /// While a sort on a worker holds a listing it writes, or what was
    /// changed in one meanwhile still waits to be applied, the answer is
    /// kept (the latest one: the next replaces it) and taken once the
    /// order is back (`take_held_states`): what it writes is weighed
    /// against what the entries hold then, never against values still
    /// queued, which a second answer would take for what they replace.
    pub(crate) fn take_states(
        &mut self,
        listing: u64,
        asking: u64,
        said: Option<(&'static str, crate::vcs::States)>,
    ) -> bool {
        if self.listing.id() != listing || self.states_asking != asking {
            return false;
        }
        let settled = |listing: &Listing| !listing.is_sorting() && !listing.has_result();
        if !settled(&self.listing) || !self.kept.iter().all(|kept| settled(&kept.listing)) {
            self.states_held = Some((listing, asking, said));
            return false;
        }
        self.states_held = None;
        let Some(folder) = self.location().and_then(Location::path) else {
            return false;
        };
        let Some((id, states)) = said else {
            return self.forget_states();
        };
        self.states_said = Some((id, states.key(), states.hold()));
        let level_of = |path: &Path| -> Option<String> {
            let parts: Option<Vec<&str>> = path
                .strip_prefix(states.root())
                .ok()?
                .components()
                .map(|part| part.as_os_str().to_str())
                .collect();
            Some(parts?.join("/"))
        };
        let changed =
            level_of(&folder).is_some_and(|level| take_vcs(&mut self.listing, &states, &level));
        let mut kept_changed = false;
        for kept in &mut self.kept {
            if let Some(level) = kept.path.as_deref().and_then(level_of) {
                kept_changed |= take_vcs(&mut kept.listing, &states, &level);
            }
        }
        if kept_changed {
            self.tree_version += 1;
        }
        changed || kept_changed
    }

    /// Let go of what the version control said of the entries: each that
    /// was known becomes not known (`vcs::UNKNOWN`, a value, since a
    /// listing keeps one across an update); one never said anything of is
    /// not written. Whether any changed.
    fn forget_states(&mut self) -> bool {
        self.states_said = None;
        let forget = |listing: &mut Listing| {
            let said: Vec<_> = listing
                .iter()
                .filter(|e| crate::vcs::State::known(e) != crate::vcs::Known::Not)
                .map(|e| {
                    (
                        e.id,
                        crate::entry::keys::VCS,
                        crate::entry::Value::Text(crate::vcs::UNKNOWN.into()),
                    )
                })
                .collect();
            !said.is_empty() && listing.set_fields(said)
        };
        let changed = forget(&mut self.listing);
        let mut kept_changed = false;
        for kept in &mut self.kept {
            kept_changed |= forget(&mut kept.listing);
        }
        if kept_changed {
            self.tree_version += 1;
        }
        changed || kept_changed
    }

    /// Moves whenever the groups folded change: what is shown with them.
    pub fn folds_version(&self) -> u64 {
        self.folds.version
    }

    /// Whether group `group` of those the pane shows is folded.
    pub fn is_folded(&self, group: Option<&crate::grouping::Group>) -> bool {
        self.any_folded() && self.folds.groups.contains(&fold_key(group))
    }

    /// The entries the filter keeps, in the order sorted.
    fn flat_order(&self) -> Arc<[EntryId]> {
        let all = self.unfiltered_order();
        if !self.is_filtered() && self.admits.is_none() {
            return all;
        }
        let filter = self.text_filter();
        let filter = filter.as_ref();
        let lens = self.lens_shown();
        let keeps = |e: &Entry| shown(filter, e);
        let dims = |e: &Entry| lens.is_some_and(|lens| dimmed(lens, e));
        let listings: Vec<&Listing> = self.listings().collect();
        let mut cache = self.filter_cache.lock();
        if let Some(c) = cache.as_mut()
            && let Some(moved) = retest(c, self.filter_tested, &listings, keeps, dims)
        {
            if !moved && !c.stale && Arc::ptr_eq(&c.from, &all) {
                return Arc::clone(&c.order);
            }
            let order: Arc<[EntryId]> = all
                .iter()
                .copied()
                .filter(|id| c.kept.contains(id))
                .collect();
            c.from = all;
            c.order = Arc::clone(&order);
            c.stale = false;
            return order;
        }
        // Made again: every entry listed tested.
        let entries = || listings.iter().flat_map(|listing| listing.iter());
        let kept: crate::hashing::Set<EntryId> =
            entries().filter(|e| keeps(e)).map(|e| e.id).collect();
        let dimmed: crate::hashing::Set<EntryId> =
            entries().filter(|e| dims(e)).map(|e| e.id).collect();
        let order: Arc<[EntryId]> = all.iter().copied().filter(|id| kept.contains(id)).collect();
        *cache = Some(FilterCache {
            filter: self.filter_tested,
            at: listings.iter().map(|l| (l.id(), l.version())).collect(),
            kept,
            dimmed,
            from: all,
            order: Arc::clone(&order),
            stale: false,
        });
        order
    }

    /// The lens shown: the one kept while the view is.
    fn lens_shown(&self) -> Option<&Lens> {
        self.leading
            .kept
            .as_ref()
            .map_or(self.read.as_ref(), |kept| kept.read.as_ref())
            .and_then(|r| r.lens.as_ref())
    }

    /// Where the first file whose metadata has not come yet is in the
    /// pane's order before the filter ([`Pane::unfiltered_order`]: a
    /// narrowing hides a file it cannot tell yet), looking from
    /// `from` on and then from the start. Whoever asks again after each
    /// batch of metadata starts where the last one was: hydration goes
    /// through the order, so the look is about a batch long, not the
    /// files known before it.
    pub fn file_unknown_from(&self, from: usize) -> Option<usize> {
        let order = self.unfiltered_order();
        let from = from.min(order.len());
        let unknown = |id: &EntryId| {
            self.entry(*id)
                .is_some_and(|e| !e.is_folder_on_disk() && !e.is_place() && !e.metadata.is_filled())
        };
        order[from..]
            .iter()
            .position(unknown)
            .map(|i| from + i)
            .or_else(|| order[..from].iter().position(unknown))
    }

    /// Where the first selected file whose size is not known yet is in
    /// the selection, looking from `from` on and then from the start: a
    /// summary of the selection asks after each batch of metadata,
    /// starting where the last one was, and the selection is hydrated in
    /// its order, so the look is about a batch long.
    pub fn selected_unknown_from(&self, from: usize) -> Option<usize> {
        let items = &self.selection.items;
        let from = from.min(items.len());
        let unknown = |id: &EntryId| {
            self.entry(*id).is_some_and(|e| {
                !e.is_folder_on_disk()
                    && e.metadata
                        .value(crate::entry::keys::SIZE)
                        .and_then(crate::entry::Value::as_u64)
                        .is_none()
            })
        };
        let (before, after) = (items.get_range(..from), items.get_range(from..));
        after
            .and_then(|after| after.iter().position(unknown).map(|i| from + i))
            .or_else(|| before.and_then(|before| before.iter().position(unknown)))
    }

    /// The sort every listing the pane shows is sorted with: its spec, and
    /// the keys made for it where it needs them (`SortSpec::needs_keys`).
    pub fn sorting(&self) -> crate::grouping::Sort {
        let mut sort = crate::grouping::Sort {
            spec: self.sort,
            keys: self.keys.clone().filter(|_| self.sort.needs_keys()),
            folders: None,
        };
        // Sorted or grouped by Folder: each entry's, as the location has it.
        if sort.wants_folders()
            && let Some(open) = &self.open
        {
            let open = Arc::clone(open);
            sort.folders = Some(crate::grouping::Folders(Arc::new(move |id| {
                open.path_of(id)?.parent().map(Path::to_path_buf)
            })));
        }
        sort
    }

    /// The keys made for the pane's sort, if any.
    pub fn keys(&self) -> Option<&crate::grouping::Keys> {
        self.keys.as_ref()
    }

    /// Sort with `keys`, made for `made_for`, from now on
    /// (`App::make_keys_again`).
    pub(crate) fn set_keys(
        &mut self,
        keys: Option<crate::grouping::Keys>,
        made_for: Option<KeysFor>,
    ) {
        // Grouped by another criterion, or no longer grouped: the groups
        // folded are forgotten (ADR-131, 2).
        let by = made_for.and_then(|(_, group, _)| group);
        if self.folds.by.is_some() && self.folds.by != by {
            self.folds = Folds {
                version: self.folds.version + 1,
                ..Folds::default()
            };
        }
        self.keys = keys;
        self.keys_for = made_for;
    }

    /// What the pane's keys are to be made for at `revision`: the
    /// criteria, while its sort needs keys.
    pub(crate) fn keys_wanted_for(&self, revision: KeysMadeAt) -> Option<KeysFor> {
        self.sort
            .needs_keys()
            .then(|| (self.sort.key, self.sort.group_key(), revision))
    }

    /// Whether its keys are not those its sort wants (a tab opened with
    /// another's sort, a sorter turned on or off, the language or the
    /// units changed): made again at the next pump, whatever path changed
    /// the sort.
    pub(crate) fn keys_wanted(&self, revision: KeysMadeAt) -> bool {
        self.keys_wanted_for(revision) != self.keys_for
    }

    /// Where each group starts in what the pane shows (`order`), its label
    /// and its count (ADR-130); empty while it is not grouped. An entry of
    /// a folder opened in place is in the group of the folder; a pane
    /// laid out otherwise than its listing's order (a search as a tree)
    /// is not grouped.
    pub fn groups(&self) -> Arc<[crate::grouping::Span]> {
        self.shown_groups().1
    }

    /// The folders the pane opened in place (ADR-025) with their listings,
    /// shallowest first: what it shows of each beside its own.
    pub fn opened_listings(&self) -> impl Iterator<Item = (&Opened, &Listing)> + '_ {
        opened(&self.kept, &self.expanded).map(|(o, k)| (o, &k.listing))
    }

    /// `listing`'s order as the pane sorts it: the order `stands_in` places
    /// among, the pane's own listing's being `listed_order`.
    pub fn sorted_of(&self, listing: &Listing) -> Arc<[EntryId]> {
        listing.order_shown(self.sorting())
    }

    /// The listing's order as the pane sorts it (`Listing::order_shown`):
    /// what `stands` places in, before the folders opened in place, the
    /// filter and the folds make what the pane shows of it (`order`).
    pub fn listed_order(&self) -> Arc<[EntryId]> {
        self.listing.order_shown(self.sorting())
    }

    /// Where each of `likes`, what plans bring into the pane's folder as it
    /// will be (ADR-135), stands, if the pane would show it: not a hidden
    /// name while hidden files are not shown, nor one its filter would not
    /// keep (a term it cannot tell yet, as for an entry not read); placed
    /// in the listing's order (`listed_order`, `Listing::standing`), among
    /// the others as the order would have them, with the group it would be
    /// in where the pane groups.
    pub fn stands(&self, likes: &[&Entry]) -> Vec<Option<Stand>> {
        self.stands_in(&self.listing, likes)
    }

    /// `stands`, among the entries of `listing`, the pane's own or that of
    /// a folder it opened in place (`opened_listings`): placed in its order
    /// as the pane sorts it (`Listing::order_shown`), each keyed once
    /// (`keyed`).
    pub fn stands_in(&self, listing: &Listing, likes: &[&Entry]) -> Vec<Option<Stand>> {
        let (sort, _) = self.keying(listing);
        let keyed = self.keyed(&sort, likes);
        let shown: Vec<(usize, &crate::location::Keyed)> = keyed
            .iter()
            .enumerate()
            .filter_map(|(i, keyed)| Some((i, keyed.as_ref()?)))
            .collect();
        // In their order among themselves: each searched from where the
        // one before stands.
        let mut order: Vec<usize> = (0..shown.len()).collect();
        order.sort_by(|a, b| shown[*a].1.against(shown[*b].1));
        let them: Vec<&crate::location::Keyed> = order.iter().map(|&j| shown[j].1).collect();
        let at = listing
            .stand(&sort, &them)
            .expect("keyed for the sort it is placed by");
        let mut stands = vec![None; likes.len()];
        for (among, (j, at)) in order.into_iter().zip(at).enumerate() {
            let (i, keyed) = shown[j];
            stands[i] = Some(Stand {
                at,
                among,
                group: keyed.group().cloned(),
            });
        }
        stands
    }

    /// The sort what arrives in `listing` (the pane's own, or that of a
    /// folder it opened in place) is keyed for (ADR-135): that of its
    /// order shown (`Listing::sort_shown`); and what keys made for it hold
    /// for (`Keying`): that sort, whether hidden names are shown, and the
    /// filter as it stands.
    pub fn keying(&self, listing: &Listing) -> (crate::grouping::Sort, Keying) {
        let sort = listing.sort_shown(self.sorting());
        let keying = Keying {
            sort: sort.stamp(),
            show_hidden: self.sort.show_hidden,
            filter: self.filter_version,
        };
        (sort, keying)
    }

    /// Each of `likes` (what plans bring, as it will be) keyed for `sort`
    /// (`keying`) where the pane would show it: not a hidden name while
    /// hidden files are not shown, nor one its filter would not keep (a
    /// term it cannot tell yet, as for an entry not read). Placed by
    /// `Listing::stand` as the order changes, never keyed again while the
    /// keying holds.
    pub fn keyed(
        &self,
        sort: &crate::grouping::Sort,
        likes: &[&Entry],
    ) -> Vec<Option<crate::location::Keyed>> {
        let filter = self.text_filter();
        likes
            .iter()
            .map(|like| {
                let hidden = !self.sort.show_hidden && like.is_hidden();
                (!hidden && shown(filter.as_ref(), like))
                    .then(|| crate::location::Keyed::new(sort, like))
            })
            .collect()
    }

    /// Where `group`, which none of `spans` (the pane's groups, `groups`)
    /// is, would stand among them (ADR-135): before the first that comes
    /// after it, `spans.len()` after them all. What a heading of what
    /// arrives in a group no file is in yet is placed by.
    pub fn fresh_before(
        &self,
        group: &crate::grouping::Group,
        spans: &[crate::grouping::Span],
    ) -> usize {
        crate::location::fresh_before(self.sorting().spec, group, spans)
    }

    /// The groups of `order` (what the pane shows, folded groups' entries
    /// in it), its spans of the listing's order mapped onto it.
    fn groups_of(&self, order: &Arc<[EntryId]>) -> Arc<[crate::grouping::Span]> {
        let sort = self.sorting();
        if sort.grouping().is_none() {
            return crate::location::no_spans();
        }
        let spans = self.listing.spans_shown(&sort);
        let order = Arc::clone(order);
        let top = self.listing.order_shown(&sort);
        let mut cache = self.groups_cache.lock();
        if let Some(c) = cache.as_ref()
            && Arc::ptr_eq(&c.order, &order)
            && Arc::ptr_eq(&c.spans, &spans)
        {
            return Arc::clone(&c.groups);
        }
        let groups: Arc<[crate::grouping::Span]> = if Arc::ptr_eq(&order, &top) {
            Arc::clone(&spans)
        } else {
            groups_within(&order, &top, &spans, |id| self.listing.get(id).is_some())
                .map_or_else(|| Arc::from([]), Arc::from)
        };
        *cache = Some(GroupsCache {
            order,
            spans,
            groups: Arc::clone(&groups),
        });
        groups
    }

    /// `order` before the name filter and the narrowing: what the pane
    /// holds. A narrowing cannot tell a file whose metadata has not come
    /// yet, and does not show it until it can; no view draws it, so
    /// whoever narrows asks for it (`hydrate`) from here.
    pub fn unfiltered_order(&self) -> Arc<[EntryId]> {
        let sort = self.sorting();
        let top = self.listing.order_shown(&sort);
        if self.expanded.is_empty() {
            return top;
        }
        let opened: Vec<(&Opened, Arc<[EntryId]>)> = opened(&self.kept, &self.expanded)
            .map(|(o, k)| (o, k.listing.order_shown(&sort)))
            .collect();
        let from: Vec<Arc<[EntryId]>> = std::iter::once(Arc::clone(&top))
            .chain(opened.iter().map(|(_, ids)| Arc::clone(ids)))
            .collect();
        let mut cache = self.order_cache.lock();
        if let Some(c) = cache.as_ref()
            && c.expanded == self.expanded_version
            && c.from.len() == from.len()
            && c.from.iter().zip(&from).all(|(a, b)| Arc::ptr_eq(a, b))
        {
            return Arc::clone(&c.order);
        }
        // Each opened one by the entry it opens at: a walk looks up only
        // those, and allocates nothing for the rest.
        let at: HashMap<EntryId, usize> = opened
            .iter()
            .enumerate()
            .map(|(i, (o, _))| (o.at, i))
            .collect();
        let mut order = Vec::with_capacity(from.iter().map(|ids| ids.len()).sum());
        let mut stack: Vec<&[EntryId]> = vec![&top[..]];
        while let Some(ids) = stack.pop() {
            for (k, &id) in ids.iter().enumerate() {
                order.push(id);
                if let Some(&i) = at.get(&id) {
                    // The rest of this one after the opened one.
                    stack.push(&ids[k + 1..]);
                    stack.push(&opened[i].1[..]);
                    break;
                }
            }
        }
        let order: Arc<[EntryId]> = order.into();
        *cache = Some(OrderCache {
            expanded: self.expanded_version,
            from,
            order: Arc::clone(&order),
        });
        order
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        self.location_lifetime.cancel();
        self.shown_lifetime.cancel();
        self.leading.cancel.cancel();
        self.found.cancel.cancel();
        if let Some(open) = &self.open {
            open.close();
        }
    }
}

/// All panes, the tabs that group them, the windows that show the tabs,
/// and which ones are active (ADR-122).
pub struct Workspace {
    panes: Vec<Pane>,
    /// Where each pane is in `panes`, by its id: `pane` and `pane_mut` in
    /// constant time. Kept by `push_pane` and `remove_pane_at`, the only
    /// ways in and out; nothing outside reorders `panes` (`panes_mut`
    /// hands out each pane, not the list), and what the index finds is
    /// checked to be the pane asked for (`index_of`, the one reading of
    /// it), so it never answers another.
    at: HashMap<PaneId, usize>,
    /// Never empty; every tab is in exactly one window, every pane in
    /// exactly one tab or is the Folders pane of exactly one window
    /// (`WindowTabs::folders`, ADR-154).
    windows: Vec<WindowTabs>,
    /// The window commands act in when they name no pane: the one the user
    /// last used.
    active_window: usize,
    /// The windows, the one used last at the end: who comes next when the
    /// active window closes (`remove_window_at`).
    used: Vec<WindowId>,
    /// How many times one of the user's own windows was made the active
    /// one (`own_uses`): a dialog's window tells by it whether one was
    /// used since it last had the focus (ADR-157).
    own_uses: u64,
    next_id: u32,
    next_tab: u32,
    next_window: u32,
    /// Whether a UI keeps drawing the tab left until the tab shown is ready
    /// (`App::hold_tabs`): the panes left then stay open in their window's
    /// `leaving` until `App::settle_tabs`.
    pub(crate) holding: bool,
    /// Bumped whenever panes, tabs or windows come, go, move or change
    /// which is active, so the UI compares one number to follow them.
    revision: u64,
    /// Counts the times a tab was left for another (`Tab::left`).
    tabs_left: u64,
    /// How entries are arranged (`location::FOLDERS_FIRST`,
    /// `location::HIDDEN_PLACE`) in every pane of the user's own windows
    /// where the place shown says nothing of it: given each pane as it is
    /// made (`push_pane`) and to all of them when it changes
    /// (`set_arranged`). A dialog's pane has the dialogs' own
    /// (`dialog_order`, ADR-145).
    arranged: crate::location::Arranged,
    /// The orders places remember (ADR-132), as the data file holds them:
    /// a pane of the user's own windows showing one of them shows it so
    /// (`Pane::show_order`).
    orders: Orders,
    /// What the windows answering other programs' dialogs keep of how they
    /// list files, apart from the user's (ADR-145): the orders places
    /// remember there, and the order a dialog's pane starts with (the
    /// one the last was left in; none until one was changed, a dialog then
    /// starting in the order of the user's window used last).
    dialog_orders: Orders,
    dialog_order: Option<SortSpec>,
    /// The order a new window of the user's own starts with (ADR-130, 11,
    /// amended 2026-12-10): the own order of the pane last changed in one
    /// of them, its sort, groups and hidden files; none until one was
    /// changed (`window_order`).
    window_order: Option<SortSpec>,
}

/// A window's tabs, one shown at a time (ADR-122).
#[derive(Debug)]
pub struct WindowTabs {
    pub id: WindowId,
    /// Never empty.
    tabs: Vec<Tab>,
    /// Index in `tabs` of the tab shown.
    shown: usize,
    /// The tab the last tab opened beside the shown one went to, and the
    /// shown tab then: tabs opened one after another from the same tab
    /// line up after it in the order they were opened.
    opened_beside: Option<(TabId, TabId)>,
    /// Panes of this window's tabs no longer shown that are not suspended
    /// yet.
    pub(crate) leaving: Vec<PaneId>,
    /// What the UI keeps of the window's shape (its view, panels, sizes):
    /// opaque to the core, remembered with its tabs (`App::saved_windows`).
    shape: Option<toml::Value>,
    /// The window this one was made from: a UI starts it as that one is.
    from: Option<WindowId>,
    /// What it is for: the user's own, another program's dialog, or a
    /// viewer's (ADR-151).
    kind: WindowKind,
    /// Its Folders pane (ADR-154), once first shown: a pane of the window,
    /// in none of its tabs, kept while the window lives.
    folders: Option<PaneId>,
    /// Whether its Folders pane shows: while it does not, it sleeps.
    folders_shown: bool,
    /// Which roots its Folders pane shows (`roots::Choice`).
    folders_choice: crate::roots::Choice,
}

/// What a window is for (ADR-151). Only the user's own is kept for the next
/// start and reopened, listed to agents and scripts, and where a launch or
/// a command naming no window goes; the others go once they are done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowKind {
    /// The user's own.
    #[default]
    Own,
    /// Opened for another program's Open or Save dialog (ADR-141): it goes
    /// with its answer.
    Chooser,
    /// Opened to view files (`skwir view`, ADR-151): it goes once closed.
    Viewer,
}

impl WindowTabs {
    fn new(id: WindowId, tab: Tab, from: Option<WindowId>) -> Self {
        WindowTabs {
            id,
            tabs: vec![tab],
            shown: 0,
            opened_beside: None,
            leaving: Vec::new(),
            shape: None,
            from,
            kind: WindowKind::Own,
            folders: None,
            folders_shown: false,
            folders_choice: crate::roots::Choice::default(),
        }
    }

    /// Its tabs, in order.
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    /// The tab it shows.
    pub fn shown(&self) -> &Tab {
        &self.tabs[self.shown]
    }

    /// The pane commands act on in this window.
    pub fn active_pane(&self) -> PaneId {
        self.shown().active
    }

    /// What the UI kept of its shape (`Workspace::set_shape`).
    pub fn shape(&self) -> Option<&toml::Value> {
        self.shape.as_ref()
    }

    /// The window it was made from, if it was.
    pub fn made_from(&self) -> Option<WindowId> {
        self.from
    }

    /// Its Folders pane (ADR-154), if it was ever shown.
    pub fn folders(&self) -> Option<PaneId> {
        self.folders
    }

    /// Its Folders pane, while it shows.
    pub fn folders_shown(&self) -> Option<PaneId> {
        self.folders.filter(|_| self.folders_shown)
    }

    /// Which roots its Folders pane shows.
    pub fn folders_choice(&self) -> &crate::roots::Choice {
        &self.folders_choice
    }

    /// What it is for (ADR-151).
    pub fn kind(&self) -> WindowKind {
        self.kind
    }

    /// Whether it is the user's own: neither another program's dialog nor
    /// a viewer's (ADR-151).
    pub fn is_own(&self) -> bool {
        self.kind == WindowKind::Own
    }

    /// Whether it was opened for another program's dialog (ADR-141).
    pub fn chooses(&self) -> bool {
        self.kind == WindowKind::Chooser
    }

    /// Whether it was opened to view files (ADR-151).
    pub fn views(&self) -> bool {
        self.kind == WindowKind::Viewer
    }

    fn tab_index(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    /// Remove the tab at `t`, the window keeping a tab shown: the shown tab
    /// stays shown when one before it goes; the shown tab gone, the one that
    /// took its place is. Its last tab is never removed here.
    fn remove_tab_at(&mut self, t: usize) -> Tab {
        let tab = self.tabs.remove(t);
        if t < self.shown {
            self.shown -= 1;
        }
        self.shown = self.shown.min(self.tabs.len().saturating_sub(1));
        tab
    }

    fn insert_tab(&mut self, at: usize, tab: Tab) {
        let at = at.min(self.tabs.len());
        self.tabs.insert(at, tab);
        if at <= self.shown && self.tabs.len() > 1 {
            self.shown += 1;
        }
    }
}

impl Default for Workspace {
    fn default() -> Self {
        let mut w = Workspace {
            panes: Vec::new(),
            at: HashMap::new(),
            windows: Vec::new(),
            active_window: 0,
            used: Vec::new(),
            own_uses: 0,
            next_id: 0,
            next_tab: 0,
            next_window: 0,
            holding: false,
            revision: 0,
            tabs_left: 0,
            arranged: crate::location::Arranged::default(),
            orders: Orders::default(),
            dialog_orders: Orders::default(),
            dialog_order: None,
            window_order: None,
        };
        w.add_window(None, Vec::new());
        w
    }
}

impl Workspace {
    fn new_pane_id(&mut self) -> PaneId {
        let id = PaneId(self.next_id);
        self.next_id += 1;
        id
    }

    fn new_tab(&mut self, panes: Vec<PaneId>) -> Tab {
        let id = TabId(self.next_tab);
        self.next_tab += 1;
        let active = panes[0];
        Tab {
            id,
            panes,
            active,
            left: 0,
        }
    }

    /// Panes for a new tab: dormant ones, one per `(location, sort)`, or a
    /// new empty pane when there are none.
    fn new_panes(&mut self, panes: Vec<(Location, SortSpec)>) -> Vec<PaneId> {
        if panes.is_empty() {
            let id = self.new_pane_id();
            self.push_pane(Pane::new(id));
            return vec![id];
        }
        panes
            .into_iter()
            .map(|(location, sort)| {
                let id = self.new_pane_id();
                self.push_pane(Pane::dormant(id, location, sort));
                id
            })
            .collect()
    }

    /// Take `pane` among the workspace's, sorting as every pane does: the
    /// way in of every pane made, so none keeps a sort of folders that
    /// is no longer the user's (a closed tab's, reopened).
    fn push_pane(&mut self, mut pane: Pane) {
        pane.set_arranged(self.arranged);
        self.at.insert(pane.id, self.panes.len());
        self.panes.push(pane);
    }

    /// Take the pane at `i` out of `panes`, where the others are kept.
    fn remove_pane_at(&mut self, i: usize) -> Pane {
        let pane = self.panes.remove(i);
        self.at.remove(&pane.id);
        for (at, later) in self.panes.iter().enumerate().skip(i) {
            self.at.insert(later.id, at);
        }
        pane
    }

    /// Whether folders come before files where no folder says otherwise.
    pub fn folders_first(&self) -> bool {
        self.arranged.folders_first
    }

    /// How entries are arranged where no folder says otherwise: the
    /// user's settings.
    pub fn arranged(&self) -> crate::location::Arranged {
        self.arranged
    }

    /// Arrange entries as `arranged` (`location::FOLDERS_FIRST` or
    /// `location::HIDDEN_PLACE` changed) in every pane of the user's own
    /// windows, where the place shown says nothing of it: each one's order
    /// is made again on a worker (ADR-121), the one before shown until it
    /// is back. A dialog's keeps its own (ADR-145).
    pub(crate) fn set_arranged(&mut self, arranged: crate::location::Arranged) {
        self.arranged = arranged;
        let dialogs = self.dialog_panes();
        for pane in &mut self.panes {
            if !dialogs.contains(&pane.id) {
                pane.set_arranged(arranged);
            }
        }
    }

    /// The panes of the windows answering other programs' dialogs.
    fn dialog_panes(&self) -> crate::hashing::Set<PaneId> {
        self.windows
            .iter()
            .filter(|w| w.chooses())
            .flat_map(|w| w.tabs.iter().flat_map(|t| t.panes.iter().copied()))
            .collect()
    }

    /// Whether `pane` is a dialog's (its window answers another program's
    /// dialog, ADR-141): it lists files as dialogs do (ADR-145).
    pub fn is_dialogs(&self, pane: PaneId) -> bool {
        self.window_of(pane)
            .and_then(|w| self.window(w))
            .is_some_and(WindowTabs::chooses)
    }

    /// The order a new dialog's pane starts with (ADR-145): the one the
    /// last dialog was left in, else the own order of the pane in use in
    /// the user's window used last, its folders first theirs.
    pub fn dialog_order(&self) -> SortSpec {
        self.dialog_order.unwrap_or_else(|| {
            let own = self
                .used
                .iter()
                .rev()
                .filter_map(|id| self.window(*id))
                .find(|w| w.is_own())
                .and_then(|w| self.pane(w.active_pane()))
                .map(Pane::own_sort)
                .unwrap_or_default();
            self.arranged.on(own)
        })
    }

    /// Take `sort` as the order the next dialog starts with: whether it
    /// was another.
    pub(crate) fn set_dialog_order(&mut self, sort: SortSpec) -> bool {
        if self.dialog_order == Some(sort) {
            return false;
        }
        self.dialog_order = Some(sort);
        true
    }

    /// The dialogs' order as the state file keeps it, read at the start.
    pub(crate) fn take_dialog_order(&mut self, sort: Option<SortSpec>) {
        self.dialog_order = sort;
    }

    /// The order the dialogs were left in, if one was.
    pub fn dialog_order_kept(&self) -> Option<SortSpec> {
        self.dialog_order
    }

    /// The order a window Skwir opens itself starts with (ADR-130, 11,
    /// amended; a window opened from a pane takes that pane's): where `keep`
    /// (the user's `orders::NEW_WINDOWS_KEEP`), the one the pane last
    /// changed in one of the user's windows was left in, else a new pane's;
    /// folders first the user's either way.
    pub fn window_order(&self, keep: bool) -> SortSpec {
        let left = self.window_order.filter(|_| keep).unwrap_or_default();
        self.arranged.on(left)
    }

    /// Take `sort` as the order the next window Skwir opens itself starts
    /// with: whether it was another.
    pub(crate) fn set_window_order(&mut self, sort: SortSpec) -> bool {
        if self.window_order == Some(sort) {
            return false;
        }
        self.window_order = Some(sort);
        true
    }

    /// The user's windows' order as the state file keeps it, read at the
    /// start.
    pub(crate) fn take_window_order(&mut self, sort: Option<SortSpec>) {
        self.window_order = sort;
    }

    /// The order the user's windows were left in, if one was.
    pub fn window_order_kept(&self) -> Option<SortSpec> {
        self.window_order
    }

    /// Show the window the workspace starts with in `sort`, a new
    /// window's (`window_order`), before anything is listed: its panes
    /// that were never shown anything take it.
    pub(crate) fn start_in(&mut self, sort: SortSpec) {
        for pane in &mut self.panes {
            if pane.history.is_empty() && pane.open.is_none() {
                pane.sort = sort;
            }
        }
    }

    /// Whether `pane` is in a window of the user's own: not a dialog's, nor
    /// a viewer's.
    pub fn in_own_window(&self, pane: PaneId) -> bool {
        self.window_of(pane)
            .and_then(|w| self.window(w))
            .is_some_and(WindowTabs::is_own)
    }

    /// The orders places remember (ADR-132) for the user's own windows,
    /// or for the dialogs' (`dialogs`, ADR-145).
    pub fn orders(&self, dialogs: bool) -> &Orders {
        if dialogs {
            &self.dialog_orders
        } else {
            &self.orders
        }
    }

    /// The orders places remember where `pane` is: the dialogs' for a
    /// dialog's pane, the user's for any other (ADR-145).
    pub fn orders_for(&self, pane: PaneId) -> &Orders {
        self.orders(self.is_dialogs(pane))
    }

    /// The order `at` remembers where `pane` is, if it remembers one.
    pub fn order_of(&self, pane: PaneId, at: &Location) -> Option<Order> {
        self.orders_for(pane).of(at)
    }

    /// Remember `order` for `at`, or forget its own, where `pane` is (the
    /// user's windows or the dialogs'), and show it so in every pane there
    /// that shows it: whether that changed anything.
    pub(crate) fn remember_order(
        &mut self,
        pane: PaneId,
        at: &Location,
        order: Option<Order>,
    ) -> bool {
        let dialogs = self.is_dialogs(pane);
        let folded = self
            .pane(pane)
            .filter(|p| p.location() == Some(at))
            .and_then(Pane::folded_groups);
        let orders = if dialogs {
            &mut self.dialog_orders
        } else {
            &mut self.orders
        };
        let anew = orders.of(at).is_none();
        if !orders.set(at, order) {
            return false;
        }
        // Remembered as the pane shows it, its groups folded included.
        if anew && folded.is_some() {
            orders.set_folded(at, folded);
        }
        self.tell_panes(Some(at));
        true
    }

    /// Remember the groups `pane` folds now with the order of the place it
    /// shows, where that place remembers one (ADR-132), and fold them so in
    /// every other pane there that shows it: whether that changed anything.
    pub(crate) fn remember_folded(&mut self, pane: PaneId) -> bool {
        let dialogs = self.is_dialogs(pane);
        let Some((at, folded)) = self
            .pane(pane)
            .filter(|p| p.keeps_order())
            .and_then(|p| Some((p.location()?.clone(), p.folded_groups())))
        else {
            return false;
        };
        let orders = if dialogs {
            &mut self.dialog_orders
        } else {
            &mut self.orders
        };
        if !orders.set_folded(&at, folded.clone()) {
            return false;
        }
        let of_dialogs = self.dialog_panes();
        for shown in &mut self.panes {
            if of_dialogs.contains(&shown.id) == dialogs
                && shown.keeps_order()
                && shown.location() == Some(&at)
            {
                shown.show_folds(folded.clone());
            }
        }
        true
    }

    /// The groups `at` remembers folded where `pane` is, if it remembers
    /// any.
    pub(crate) fn folded_of(&self, pane: PaneId, at: &Location) -> Option<FoldedGroups> {
        self.orders_for(pane).folded_of(at)
    }

    /// Remember `view` as the one `at` is shown in (ADR-132) where `pane`
    /// is, where it remembers its order, and show it so in every pane there
    /// that shows it: whether that changed anything.
    pub(crate) fn remember_view(
        &mut self,
        pane: PaneId,
        at: &Location,
        view: Option<Arc<str>>,
    ) -> bool {
        let orders = if self.is_dialogs(pane) {
            &mut self.dialog_orders
        } else {
            &mut self.orders
        };
        if !orders.set_view(at, view) {
            return false;
        }
        self.tell_panes(Some(at));
        true
    }

    /// The view `at` remembers where `pane` is, if it remembers one.
    pub fn view_of(&self, pane: PaneId, at: &Location) -> Option<Arc<str>> {
        self.orders_for(pane).view_of(at)
    }

    /// Take the orders as the data file says now (changed by another
    /// skwir, or read at the start), the user's windows' or the dialogs':
    /// each pane shows its place's.
    pub(crate) fn set_orders(&mut self, dialogs: bool, orders: Orders) {
        if dialogs {
            self.dialog_orders = orders;
        } else {
            self.orders = orders;
        }
        self.tell_panes(None);
    }

    /// Show what `at` remembers (every place's, for none) in every pane
    /// showing it, and in the columns beside them, each as its windows
    /// remember (the user's or the dialogs', ADR-145).
    fn tell_panes(&mut self, at: Option<&Location>) {
        let dialogs = self.dialog_panes();
        for pane in &mut self.panes {
            let orders = if dialogs.contains(&pane.id) {
                &self.dialog_orders
            } else {
                &self.orders
            };
            if let Some(shown) = pane.location().cloned()
                && at.is_none_or(|at| at == &shown)
            {
                match orders.of(&shown) {
                    // The order its location asks, which no record holds,
                    // stays (`Pane::show_located`).
                    None if pane.located => {}
                    kept => {
                        // What it folds, where the pane did not show it so
                        // yet, or the data file says it anew: not at each
                        // change of its order or view, which would fold
                        // again a group opened to show a file in it.
                        let folds = kept.is_some() && (at.is_none() || !pane.keeps_order());
                        pane.show_order(kept, orders.view_of(&shown));
                        if folds {
                            pane.show_folds(orders.folded_of(&shown));
                        }
                    }
                }
            } else if at.is_none() {
                pane.show_order(None, None);
            }
            pane.columns_remember(orders);
        }
    }

    /// Follow what a plan changed (`Orders::follow`), in what the user's
    /// windows and the dialogs remember: whether either changed.
    pub(crate) fn follow_orders(&mut self, changes: &[crate::op::Change]) -> bool {
        let own = self.orders.follow(changes);
        self.dialog_orders.follow(changes) | own
    }

    /// The folders remembered trashed, in what the user's windows or the
    /// dialogs remember (`Orders::trashed`).
    pub fn trashed_orders(&self) -> Vec<std::path::PathBuf> {
        let mut trashed = self.orders.trashed();
        trashed.extend(self.dialog_orders.trashed());
        trashed.sort();
        trashed.dedup();
        trashed
    }

    /// Take in what a look at the trash found (`Orders::forget_emptied`):
    /// whether what the places remember changed, for the user's windows or
    /// the dialogs. A folder forgotten is shown by no pane: it is nowhere.
    pub(crate) fn forget_emptied(&mut self, found: &crate::orders::Emptied) -> bool {
        let own = self.orders.forget_emptied(found);
        self.dialog_orders.forget_emptied(found) | own
    }

    /// A new pane in the tab shown: the other side of a split.
    pub fn add_pane(&mut self) -> PaneId {
        let tab = self.active_tab().id;
        self.add_pane_to(tab)
    }

    /// A new pane in tab `tab` (the tab shown when there is no such tab).
    fn add_pane_to(&mut self, tab: TabId) -> PaneId {
        let id = self.new_pane_id();
        self.push_pane(Pane::new(id));
        let (w, t) = self.tab_place(tab).unwrap_or_else(|| {
            let w = self.active_index();
            (w, self.windows[w].shown)
        });
        self.windows[w].tabs[t].panes.push(id);
        self.revision += 1;
        id
    }

    /// A new pane in `from`'s tab with `from`'s lens (ADR-107): the other
    /// side of a split made from it, which then shows what it shows.
    pub fn add_pane_from(&mut self, from: PaneId) -> PaneId {
        let lens = self.pane(from).and_then(|p| p.lens().cloned());
        let tab = self.tab_of(from).unwrap_or_else(|| self.active_tab().id);
        let id = self.add_pane_to(tab);
        if let Some(p) = self.pane_mut(id) {
            p.carry(lens);
        }
        id
    }

    /// A new tab of one new pane, at position `at` (clamped) of the active
    /// window, not shown.
    pub fn add_tab(&mut self, at: usize) -> (TabId, PaneId) {
        let window = self.active_window_id();
        let (tab, panes) = self.add_dormant_tab_in(window, at, Vec::new());
        (tab, panes[0])
    }

    /// A tab of dormant panes at `at` of `window` (the active one when there
    /// is no such window), not shown.
    pub(crate) fn add_dormant_tab_in(
        &mut self,
        window: WindowId,
        at: usize,
        panes: Vec<(Location, SortSpec)>,
    ) -> (TabId, Vec<PaneId>) {
        let ids = self.new_panes(panes);
        let tab = self.new_tab(ids.clone());
        let id = tab.id;
        let w = self
            .window_index(window)
            .unwrap_or_else(|| self.active_index());
        self.windows[w].insert_tab(at, tab);
        self.revision += 1;
        (id, ids)
    }

    /// A new window, last, of one tab of dormant panes (one new pane when
    /// `panes` is empty), made from `from`: not made active.
    pub(crate) fn add_window(
        &mut self,
        from: Option<WindowId>,
        panes: Vec<(Location, SortSpec)>,
    ) -> (WindowId, TabId, Vec<PaneId>) {
        let ids = self.new_panes(panes);
        let tab = self.new_tab(ids.clone());
        let tab_id = tab.id;
        let id = WindowId(self.next_window);
        self.next_window += 1;
        self.windows.push(WindowTabs::new(id, tab, from));
        // Not used yet: the first to wait, whoever is active stays.
        self.used.insert(0, id);
        self.revision += 1;
        (id, tab_id, ids)
    }

    /// Where a tab opened beside `window`'s shown one goes: right after it,
    /// or after the tabs already opened beside it.
    pub(crate) fn beside_position(&self, window: WindowId) -> usize {
        let Some(w) = self.window(window) else {
            return 0;
        };
        let shown = w.shown().id;
        match w.opened_beside {
            Some((from, last)) if from == shown => w.tab_index(last).map_or(w.shown + 1, |i| i + 1),
            _ => w.shown + 1,
        }
    }

    /// `tab` was opened beside the shown tab of its window.
    pub(crate) fn opened_beside(&mut self, tab: TabId) {
        if let Some(w) = self.window_of_tab(tab).and_then(|w| self.window_index(w)) {
            let window = &mut self.windows[w];
            window.opened_beside = Some((window.shown().id, tab));
        }
    }

    pub(crate) fn tab_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.revision += 1;
        self.windows
            .iter_mut()
            .flat_map(|w| w.tabs.iter_mut())
            .find(|t| t.id == id)
    }

    /// Close pane `id`. Refused for the last pane of its window: a window
    /// keeps a tab, and a tab a pane.
    pub fn close_pane(&mut self, id: PaneId) -> bool {
        let Some(i) = self.index_of(id) else {
            return false;
        };
        let Some((w, t)) = self.place_of(id) else {
            return false;
        };
        let window = &self.windows[w];
        if window.tabs.len() == 1 && window.tabs[t].panes.len() == 1 {
            return false;
        }
        self.remove_pane_at(i);
        self.revision += 1;
        let window = &mut self.windows[w];
        let tab = &mut window.tabs[t];
        let at = tab.panes.iter().position(|p| *p == id).expect("in its tab");
        tab.panes.remove(at);
        if tab.panes.is_empty() {
            window.remove_tab_at(t);
        } else if tab.active == id {
            // Closing the active pane activates the one that took its place.
            tab.active = tab.panes[at.min(tab.panes.len() - 1)];
        }
        true
    }

    /// The window and tab indices `pane` is in.
    fn place_of(&self, pane: PaneId) -> Option<(usize, usize)> {
        self.windows.iter().enumerate().find_map(|(w, window)| {
            window
                .tabs
                .iter()
                .position(|t| t.panes.contains(&pane))
                .map(|t| (w, t))
        })
    }

    /// The window and tab indices of `tab`.
    fn tab_place(&self, tab: TabId) -> Option<(usize, usize)> {
        self.windows
            .iter()
            .enumerate()
            .find_map(|(w, window)| window.tab_index(tab).map(|t| (w, t)))
    }

    /// Take `panes` out of the workspace, in their order.
    fn take_panes(&mut self, panes: &[PaneId]) -> Vec<Pane> {
        let mut taken = Vec::with_capacity(panes.len());
        for &pane in panes {
            if let Some(i) = self.index_of(pane) {
                taken.push(self.remove_pane_at(i));
            }
        }
        taken
    }

    /// Take tab `id` and its panes out, in the tab's order, with the index
    /// it had in its window. Refused for the last tab of a window. Dropping
    /// the panes closes what they show.
    pub(crate) fn close_tab(&mut self, id: TabId) -> Option<(usize, Tab, Vec<Pane>)> {
        let (w, t) = self.tab_place(id)?;
        if self.windows[w].tabs.len() <= 1 {
            return None;
        }
        let tab = self.windows[w].remove_tab_at(t);
        self.revision += 1;
        let panes = self.take_panes(&tab.panes);
        Some((t, tab, panes))
    }

    /// Put tab `id` at position `to` (clamped) of its window. The shown tab
    /// stays shown.
    pub fn move_tab(&mut self, id: TabId, to: usize) -> bool {
        let Some((w, from)) = self.tab_place(id) else {
            return false;
        };
        let window = &mut self.windows[w];
        let shown = window.shown().id;
        let tab = window.tabs.remove(from);
        let to = to.min(window.tabs.len());
        window.tabs.insert(to, tab);
        window.shown = window.tab_index(shown).expect("still there");
        self.revision += 1;
        true
    }

    /// Move tab `id` to `window`, at `to` (clamped; last when `None`),
    /// shown there, and make that window active. A tab alone in its window
    /// takes the window with it: its id is returned. The tab shown there
    /// before is left (`App::move_tab_to_window` lets it sleep). Refused
    /// for a window or a tab that is not there, or a tab already in
    /// `window`.
    pub(crate) fn move_tab_to_window(
        &mut self,
        id: TabId,
        window: WindowId,
        to: Option<usize>,
    ) -> Result<Option<WindowId>, crate::words::Words> {
        let (w, t) = self.tab_place(id).ok_or_else(no_tab)?;
        let dest = self.window_index(window).ok_or_else(|| {
            crate::words!(
                workspace_no_window = "no such window",
                note = "A window asked for by id (by an agent, a script) is not open."
            )
        })?;
        if dest == w {
            return Err(crate::words!(
                workspace_tab_there = "the tab is in that window already",
                note = "Why a tab was not moved to the window asked for."
            ));
        }
        let source = &mut self.windows[w];
        let emptied = (source.tabs.len() == 1).then_some(source.id);
        let tab = if emptied.is_some() {
            source.tabs.remove(0)
        } else {
            source.remove_tab_at(t)
        };
        // Shown where it goes: none of its panes is left any more.
        source.leaving.retain(|p| !tab.panes.contains(p));
        {
            self.tabs_left += 1;
            let left = self.tabs_left;
            let dest = &mut self.windows[dest];
            // The tab shown there is left for this one.
            dest.tabs[dest.shown].left = left;
            let at = to.unwrap_or(dest.tabs.len()).min(dest.tabs.len());
            dest.tabs.insert(at, tab);
            dest.shown = at;
            dest.opened_beside = None;
        }
        if let Some(gone) = emptied
            && let Some(i) = self.window_index(gone)
        {
            self.remove_window_at(i);
        }
        let dest = self.window_index(window).expect("still there");
        self.make_active(dest);
        self.revision += 1;
        Ok(emptied)
    }

    /// Take tab `id` out of its window into a new one, made from it, shown
    /// there and active. Refused for a tab alone in its window.
    pub(crate) fn tab_to_new_window(&mut self, id: TabId) -> Result<WindowId, crate::words::Words> {
        let (w, t) = self.tab_place(id).ok_or_else(no_tab)?;
        let source = &mut self.windows[w];
        if source.tabs.len() == 1 {
            return Err(crate::words!(
                workspace_tab_alone = "the tab is alone in its window",
                note = "Why a tab was not moved to a new window of its own."
            ));
        }
        let tab = source.remove_tab_at(t);
        source.leaving.retain(|p| !tab.panes.contains(p));
        let from = source.id;
        let window = WindowId(self.next_window);
        self.next_window += 1;
        self.windows.push(WindowTabs::new(window, tab, Some(from)));
        self.make_active(self.windows.len() - 1);
        self.revision += 1;
        Ok(window)
    }

    /// Window `i` is the one in use now.
    fn make_active(&mut self, i: usize) {
        self.active_window = i;
        if self.windows[i].is_own() {
            self.own_uses += 1;
        }
        let id = self.windows[i].id;
        self.used.retain(|used| *used != id);
        self.used.push(id);
    }

    /// Take window `i` out. The active window gone, the one used last before
    /// it is active (ADR-122: "the one the user last used"), not whichever
    /// took its place.
    fn remove_window_at(&mut self, i: usize) -> WindowTabs {
        let was_active = i == self.active_window;
        let window = self.windows.remove(i);
        self.used.retain(|used| *used != window.id);
        if i < self.active_window {
            self.active_window -= 1;
        }
        if was_active {
            let next = self.used.last().and_then(|id| self.window_index(*id));
            self.active_window = next.unwrap_or(0);
        }
        self.revision += 1;
        window
    }

    /// Take window `id` out, its tabs and their panes, with the index it
    /// had. Refused for the last window. Dropping the panes closes what
    /// they show.
    pub(crate) fn close_window(&mut self, id: WindowId) -> Option<(usize, WindowTabs, Vec<Pane>)> {
        if self.windows.len() <= 1 {
            return None;
        }
        let i = self.window_index(id)?;
        let window = self.remove_window_at(i);
        let panes: Vec<PaneId> = window
            .tabs
            .iter()
            .flat_map(|t| t.panes.iter().copied())
            .chain(window.folders)
            .collect();
        let panes = self.take_panes(&panes);
        Some((i, window, panes))
    }

    /// Changes whenever panes, tabs or windows come, go, move, or another
    /// one is made active.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Changes whenever what the tabs show may have: a tab come, gone,
    /// moved or shown (`revision`), or a pane's location shown changed
    /// (`Pane::shown`, counted for every workspace of the process): what
    /// reads it once per change (a dialog's Skwir Tabs, ADR-144, 8) keys on
    /// it.
    pub fn tabs_shown(&self) -> (u64, u64) {
        (
            self.revision,
            SHOWN_MOVES.load(std::sync::atomic::Ordering::Acquire),
        )
    }

    /// The active window's tabs, in order.
    pub fn tabs(&self) -> &[Tab] {
        &self.windows[self.active_index()].tabs
    }

    /// Every window's tabs, window after window.
    pub fn all_tabs(&self) -> impl Iterator<Item = &Tab> {
        self.windows.iter().flat_map(|w| w.tabs.iter())
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.all_tabs().find(|t| t.id == id)
    }

    /// Where tab `id` is among its window's tabs.
    pub fn tab_index(&self, id: TabId) -> Option<usize> {
        self.tab_place(id).map(|(_, t)| t)
    }

    /// The tab the active window shows.
    pub fn active_tab(&self) -> &Tab {
        self.windows[self.active_index()].shown()
    }

    /// The tab `pane` belongs to.
    pub fn tab_of(&self, pane: PaneId) -> Option<TabId> {
        self.place_of(pane).map(|(w, t)| self.windows[w].tabs[t].id)
    }

    /// The window tab `tab` is in.
    pub fn window_of_tab(&self, tab: TabId) -> Option<WindowId> {
        self.tab_place(tab).map(|(w, _)| self.windows[w].id)
    }

    /// The window `pane` is in: its tab's, or the one whose Folders pane
    /// it is (ADR-154).
    pub fn window_of(&self, pane: PaneId) -> Option<WindowId> {
        self.place_of(pane)
            .map(|(w, _)| self.windows[w].id)
            .or_else(|| {
                self.windows
                    .iter()
                    .find(|w| w.folders == Some(pane))
                    .map(|w| w.id)
            })
    }

    /// The Folders pane of `window`, shown or not, made dormant on its
    /// roots when it has none yet (ADR-154). Opening and putting it to
    /// sleep is `App::show_folders`'.
    pub(crate) fn folders_pane(&mut self, window: WindowId, shown: bool) -> Option<PaneId> {
        let w = self.window_index(window)?;
        let pane = if let Some(pane) = self.windows[w].folders {
            pane
        } else {
            let id = self.new_pane_id();
            self.push_pane(Pane::folders(id, crate::roots::location(window)));
            self.windows[w].folders = Some(id);
            id
        };
        if self.windows[w].folders_shown != shown {
            self.windows[w].folders_shown = shown;
            self.revision += 1;
        }
        Some(pane)
    }

    /// Which roots the Folders pane of `window` shows, to change.
    pub(crate) fn folders_choice_mut(
        &mut self,
        window: WindowId,
    ) -> Option<&mut crate::roots::Choice> {
        let w = self.window_index(window)?;
        Some(&mut self.windows[w].folders_choice)
    }

    /// Show tab `id` in its window. Only the order changes:
    /// `App::select_tab` suspends the panes of the tab left and opens those
    /// of the tab shown.
    pub(crate) fn set_active_tab(&mut self, id: TabId) -> bool {
        match self.tab_place(id) {
            Some((w, t)) => {
                if self.windows[w].shown != t {
                    self.tabs_left += 1;
                }
                let left = self.tabs_left;
                let window = &mut self.windows[w];
                if window.shown != t {
                    window.tabs[window.shown].left = left;
                }
                window.shown = t;
                // Tabs opened beside another line up after it only until
                // another tab is shown.
                window.opened_beside = None;
                self.revision += 1;
                true
            }
            None => false,
        }
    }

    /// The tabs of the windows `which` takes, as they were used: each
    /// window's shown tab, the window used last first, then the others,
    /// the one left last first, those never shown last in their windows'
    /// order (a tab opened behind another).
    pub fn tabs_by_use(&self, which: impl Fn(&WindowTabs) -> bool) -> Vec<&Tab> {
        let mut windows: Vec<&WindowTabs> = self.windows.iter().filter(|w| which(w)).collect();
        let used_at = |w: &WindowTabs| self.used.iter().position(|id| *id == w.id);
        // The one used last ends `used`.
        windows.sort_by_key(|w| std::cmp::Reverse(used_at(w)));
        let mut tabs: Vec<&Tab> = windows.iter().map(|w| w.shown()).collect();
        let mut others: Vec<&Tab> = windows
            .iter()
            .flat_map(|w| w.tabs.iter().filter(|t| t.id != w.shown().id))
            .collect();
        // Stable: those never left keep their windows' order.
        others.sort_by_key(|t| std::cmp::Reverse(t.left));
        tabs.extend(others);
        tabs
    }

    /// The windows, in the order they were made.
    pub fn windows(&self) -> &[WindowTabs] {
        &self.windows
    }

    pub fn window(&self, id: WindowId) -> Option<&WindowTabs> {
        self.windows.iter().find(|w| w.id == id)
    }

    pub(crate) fn window_mut(&mut self, id: WindowId) -> Option<&mut WindowTabs> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    fn window_index(&self, id: WindowId) -> Option<usize> {
        self.windows.iter().position(|w| w.id == id)
    }

    /// The window commands act in when they name no pane.
    pub fn active_window(&self) -> &WindowTabs {
        &self.windows[self.active_index()]
    }

    pub fn active_window_id(&self) -> WindowId {
        self.windows[self.active_index()].id
    }

    /// The windows in the order they were used, the one used last first
    /// (ADR-122), one not used yet after those used: the UI's front window
    /// among those up is the first of them it has.
    pub fn windows_by_use(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.used.iter().rev().copied()
    }

    /// How many times one of the user's own windows was made the active
    /// one: what a dialog's window compares to tell whether the user went
    /// to one of their windows since it last had the focus (ADR-157).
    pub fn own_uses(&self) -> u64 {
        self.own_uses
    }

    /// Where the active window is: the one used last; for a call from
    /// elsewhere (an agent's, a script's, `permissions::from_elsewhere`),
    /// the one used last of the user's own, never the window answering
    /// another program's dialog, which only the user reaches (ADR-141, 8),
    /// nor a viewer's (ADR-151, 2).
    fn active_index(&self) -> usize {
        if self.windows[self.active_window].is_own() || !crate::permissions::from_elsewhere() {
            return self.active_window;
        }
        self.used
            .iter()
            .rev()
            .filter_map(|id| self.window_index(*id))
            .chain(0..self.windows.len())
            .find(|i| self.windows[*i].is_own())
            .unwrap_or(self.active_window)
    }

    /// Make `id` the active window: the user went to it.
    pub fn set_active_window(&mut self, id: WindowId) -> bool {
        match self.window_index(id) {
            Some(i) => {
                if i != self.active_window {
                    self.make_active(i);
                    self.revision += 1;
                }
                true
            }
            None => false,
        }
    }

    /// Keep what the UI says of window `id`'s shape, remembered with its
    /// tabs. Not a change of the workspace: the revision stays.
    pub fn set_shape(&mut self, id: WindowId, shape: Option<toml::Value>) {
        if let Some(i) = self.window_index(id) {
            self.windows[i].shape = shape;
        }
    }

    /// Window `id` is for `kind` (ADR-151): another program's dialog
    /// (ADR-141), a viewer's, or no longer, one left as the last window
    /// staying as an ordinary one.
    pub fn set_kind(&mut self, id: WindowId, kind: WindowKind) {
        if let Some(i) = self.window_index(id) {
            self.windows[i].kind = kind;
        }
    }

    pub fn panes(&self) -> &[Pane] {
        &self.panes
    }

    /// Hold the searches every pane keeps left to [`SEARCHES_KEPT_HITS`]
    /// results in all (ADR-166, 7): newest left first, each kept while the
    /// total stays within, the newest whatever its size; the others let
    /// go of. A few searches a pane: sorted whole.
    pub(crate) fn bound_searches_left(&mut self) {
        self.bound_searches_left_to(SEARCHES_KEPT_HITS);
    }

    fn bound_searches_left_to(&mut self, bound: usize) {
        let mut left: Vec<(std::time::Instant, usize, usize, Location)> = self
            .panes
            .iter()
            .enumerate()
            .flat_map(|(i, p)| {
                p.searches_left
                    .iter()
                    .map(move |s| (s.since, i, s.kept.listing.len(), s.kept.location.clone()))
            })
            .collect();
        if left.len() < 2 {
            return;
        }
        left.sort_by_key(|l| std::cmp::Reverse(l.0));
        let mut total = 0usize;
        for (n, (_, pane, hits, location)) in left.into_iter().enumerate() {
            total = total.saturating_add(hits);
            if n > 0 && total > bound {
                total -= hits;
                self.panes[pane].let_go_of_search(&location);
            }
        }
    }

    /// Each pane, to change: one by one, never the list, whose order the
    /// index of panes keeps (`at`).
    pub fn panes_mut(&mut self) -> impl Iterator<Item = &mut Pane> {
        self.panes.iter_mut()
    }

    pub fn active(&self) -> &Pane {
        let id = self.active_id();
        self.pane(id).expect("the active pane exists")
    }

    pub fn active_mut(&mut self) -> &mut Pane {
        let id = self.active_id();
        self.pane_mut(id).expect("the active pane exists")
    }

    /// The active window's active pane.
    pub fn active_id(&self) -> PaneId {
        self.active_tab().active
    }

    /// Make `id` the active pane, and its window the active window.
    /// Refused for a pane of a tab not shown: showing it is
    /// `App::select_tab`, which opens its panes.
    pub fn set_active(&mut self, id: PaneId) -> bool {
        let Some((w, t)) = self.place_of(id) else {
            return false;
        };
        if self.windows[w].shown != t {
            return false;
        }
        let tab = &mut self.windows[w].tabs[t];
        if tab.active != id || self.active_window != w {
            tab.active = id;
            self.make_active(w);
            self.revision += 1;
        }
        true
    }

    pub fn pane(&self, id: PaneId) -> Option<&Pane> {
        self.index_of(id).map(|i| &self.panes[i])
    }

    pub fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.index_of(id).map(|i| &mut self.panes[i])
    }

    /// Where pane `id` is in `panes`, by the index (`at`), the pane found
    /// there checked to be it: every lookup by a pane's id goes through
    /// here (`pane`, `pane_mut`, `close_pane`, `take_panes`), so the index
    /// never answers another pane, even one whose place or id changed
    /// behind it (two swapped through `panes_mut`, an id written), which
    /// is then looked for along the panes, and a test that did so fails.
    fn index_of(&self, id: PaneId) -> Option<usize> {
        let at = *self.at.get(&id)?;
        let found = self.panes.get(at).map(|p| p.id);
        if found == Some(id) {
            return Some(at);
        }
        debug_assert!(
            false,
            "{id:?} is no longer where the index of panes has it (at {at}, {found:?} there): \
             the panes were reordered or an id written since the index was kept"
        );
        self.panes.iter().position(|p| p.id == id)
    }

    /// Pump every pane, each for at most `PUMP_BUDGET`, and say which ones
    /// changed and whether events are still waiting.
    pub fn pump_report(&mut self) -> PumpReport {
        let mut r = PumpReport::default();
        // A folder shown that moved, whatever moved it, takes along what it
        // and the folders it holds remember (ADR-132): looked for only
        // while any place remembers an order, in the user's windows or the
        // dialogs' (ADR-145, 2).
        let remembers = !self.orders.is_empty() || !self.dialog_orders.is_empty();
        let mut moved = Vec::new();
        for p in &mut self.panes {
            let before = if remembers {
                p.location().and_then(Location::path)
            } else {
                None
            };
            let pumped = p.pump(PUMP_BUDGET);
            if let Some(before) = before
                && let Some(now) = p.location().and_then(Location::path)
                && now != before
            {
                moved.push((before, now));
            }
            r.leads.extend(p.folders_to_ask());
            let n = pumped + usize::from(p.take_leads()) + usize::from(p.take_found_tree());
            if n > 0 {
                r.applied += n;
                r.panes_changed.push(p.id);
            }
            if let Some(to) = p.listing.take_redirect()
                && let Some(from) = p.location()
            {
                r.redirects.push(Redirect {
                    pane: p.id,
                    from: from.clone(),
                    to,
                });
            }
            if let Some(location) = p.take_listed_for_other_hidden() {
                r.hidden_moved.push((p.id, location));
            }
            r.backlog |= p.backlog();
            r.jobs
                .extend(p.jobs_wanted().into_iter().map(|job| (p.id, job)));
            r.found.extend(p.found_tree_asked());
        }
        for (from, to) in moved {
            r.orders_moved |= self.orders.moved(&from, &to);
            r.orders_moved |= self.dialog_orders.moved(&from, &to);
        }
        // The searches left grow as their walks go on, in sleeping tabs
        // too: held to their bound as they grow, whatever pane is synced.
        self.bound_searches_left();
        r
    }
}

/// How long one pump may apply a pane's events: a quarter of a frame at
/// 60 Hz, so the UI thread that pumps still draws while a large folder
/// streams in. The rest waits for the next pump (`PumpReport::backlog`).
pub const PUMP_BUDGET: std::time::Duration = std::time::Duration::from_millis(4);

/// What a pump did.
#[derive(Debug, Default)]
pub struct PumpReport {
    pub applied: usize,
    pub panes_changed: Vec<PaneId>,
    /// Events are still waiting: pump again soon, without waiting for the
    /// location to wake the caller (it already has).
    pub backlog: bool,
    /// Panes whose location said it is reached at another
    /// (`ListingEvent::Redirect`): `App::pump_report` shows it there.
    pub redirects: Vec<Redirect>,
    /// Panes showing a location that follows their hidden-files switch,
    /// which moved since it was opened, however it did: `App::pump_report`
    /// opens it again.
    pub hidden_moved: Vec<(PaneId, Location)>,
    /// The jobs for workers that what the panes show wants
    /// ([`Pane::jobs_wanted`]): `App::pump_report` runs them. A pump that
    /// leaves them shows no folder it opened, nor an order asked anew.
    /// Each with the pane it is for: its wake is that pane's.
    pub jobs: Vec<(PaneId, crate::location::ListingJob)>,
    /// The folders whose way to what a lens keeps is still to be found
    /// out: `App::pump_report` hands them to a worker.
    pub leads: Vec<LeadsAsked>,
    /// What places remember of their order moved with a folder shown
    /// (ADR-132): `App::pump_report` writes it down.
    pub orders_moved: bool,
    /// The searches to lay out as trees: `App::pump_report` hands them to
    /// a worker.
    pub found: Vec<FoundAsked>,
}

/// A pane's location said it is reached at another.
#[derive(Clone, Debug)]
pub struct Redirect {
    pub pane: PaneId,
    /// What the pane showed: replaced only while it still shows it.
    pub from: Location,
    pub to: Location,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rename of a whole folder is counted, and only the latest
    /// `RENAMES_KEPT` kept, without room for all of it held after.
    #[test]
    fn a_pane_keeps_the_latest_renames_and_no_room_for_more() {
        let entry =
            |n: u64| EntryId::at_path(crate::FileId { dev: 1, ino: n }, Path::new("/made up"));
        let renamed: Vec<(EntryId, EntryId)> =
            (0..100_000).map(|n| (entry(n), entry(n + 1))).collect();
        let mut pane = Renames::default();
        pane.note(&renamed[..10]);
        pane.note(&renamed[10..]);
        assert_eq!(pane.followed, 100_000);
        assert_eq!(pane.kept.len(), RENAMES_KEPT);
        assert!(
            pane.kept.capacity() < 4 * RENAMES_KEPT,
            "no room kept for all"
        );
        assert_eq!(pane.kept.front(), renamed.get(100_000 - RENAMES_KEPT));
        assert_eq!(pane.kept.back(), renamed.last());
        pane.note(&renamed[..1]);
        assert_eq!(pane.kept.len(), RENAMES_KEPT);
        assert_eq!(pane.kept.back(), renamed.first());
    }

    /// The index of panes never answers another pane: two panes swapped
    /// behind it (the one way left to move them, with `panes_mut` handing
    /// out each, not the list) are each found as themselves, and a test
    /// that does so fails.
    #[test]
    #[cfg_attr(
        debug_assertions,
        should_panic(expected = "no longer where the index of panes has it")
    )]
    fn the_index_of_panes_never_answers_another() {
        let mut ws = Workspace::default();
        let first = ws.active_id();
        let second = ws.add_pane();
        {
            let mut each: Vec<&mut Pane> = ws.panes_mut().collect();
            let (one, other) = each.split_at_mut(1);
            std::mem::swap(&mut *one[0], &mut *other[0]);
        }
        for id in [first, second] {
            assert_eq!(ws.pane(id).map(|p| p.id), Some(id));
            assert_eq!(ws.pane_mut(id).map(|p| p.id), Some(id));
        }
    }

    /// Closing a pane asks the index as `pane` does (GA-4): two panes
    /// swapped behind it, the one closed is the one asked for, the other
    /// left, and a test that does so fails.
    #[test]
    #[cfg_attr(
        debug_assertions,
        should_panic(expected = "no longer where the index of panes has it")
    )]
    fn closing_a_pane_never_closes_another() {
        let mut ws = Workspace::default();
        let first = ws.active_id();
        let second = ws.add_pane();
        {
            let mut each: Vec<&mut Pane> = ws.panes_mut().collect();
            let (one, other) = each.split_at_mut(1);
            std::mem::swap(&mut *one[0], &mut *other[0]);
        }
        assert!(ws.close_pane(first));
        assert!(ws.pane(first).is_none());
        assert_eq!(ws.pane(second).map(|p| p.id), Some(second));
    }

    /// Closing a tab takes its own panes out by the index, as `pane` finds
    /// them (GA-4), whatever moved behind it, and a test that does so
    /// fails.
    #[test]
    #[cfg_attr(
        debug_assertions,
        should_panic(expected = "no longer where the index of panes has it")
    )]
    fn closing_a_tab_takes_its_own_panes() {
        let mut ws = Workspace::default();
        let first = ws.active_id();
        let (tab, one) = ws.add_tab(9);
        let two = ws.add_pane_to(tab);
        {
            let mut each: Vec<&mut Pane> = ws.panes_mut().collect();
            let (before, after) = each.split_at_mut(2);
            std::mem::swap(&mut *before[1], &mut *after[0]);
        }
        let (_, _, taken) = ws.close_tab(tab).expect("not the window's last");
        let taken: Vec<PaneId> = taken.iter().map(|p| p.id).collect();
        assert_eq!(taken, [one, two]);
        assert_eq!(ws.pane(first).map(|p| p.id), Some(first));
        assert!(ws.pane(one).is_none() && ws.pane(two).is_none());
    }

    /// Each pane is found by its id as panes come and go (the index of
    /// `pane`), and what the tabs show counts a pane's location shown
    /// changing, which the workspace's revision does not (RS-5).
    #[test]
    fn panes_are_found_by_id_and_what_they_show_is_counted() {
        let mut ws = Workspace::default();
        let first = ws.active_id();
        let panes: Vec<PaneId> = (0..4).map(|_| ws.add_pane()).collect();
        assert!(ws.close_pane(panes[1]));
        let (_, tab_pane) = ws.add_tab(9);
        for id in [first, panes[0], panes[2], panes[3], tab_pane] {
            assert_eq!(ws.pane(id).map(|p| p.id), Some(id));
            assert_eq!(ws.pane_mut(id).map(|p| p.id), Some(id));
        }
        assert!(ws.pane(panes[1]).is_none(), "closed");
        let before = ws.tabs_shown();
        ws.pane_mut(panes[2])
            .unwrap()
            .go_on(Location::from_path("/example/a"), None);
        let after = ws.tabs_shown();
        assert_eq!(after.0, before.0, "no tab came, went or was shown");
        assert_ne!(after.1, before.1);
    }

    #[test]
    fn closing_a_pane_before_the_active_one_keeps_it_active() {
        let mut ws = Workspace::default();
        let first = ws.active_id();
        let second = ws.add_pane();
        let third = ws.add_pane();
        assert!(ws.set_active(second));
        assert!(ws.close_pane(first));
        assert_eq!(ws.active_id(), second);
        assert!(ws.close_pane(second));
        assert_eq!(ws.active_id(), third);
    }

    #[test]
    fn removing_the_anchor_or_cursor_moves_them_to_what_remains() {
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let mut sel = Selection::default();
        sel.set([id(1), id(2), id(3)]);
        sel.remove(id(1));
        sel.remove(id(3));
        assert_eq!((sel.anchor, sel.cursor), (Some(id(2)), Some(id(2))));
    }

    /// Back or Forward whose step went from the history meanwhile (a
    /// navigation from elsewhere between reading it and showing it) makes
    /// what it shows a step of its own: the position stays in the history.
    #[test]
    fn a_step_gone_meanwhile_is_shown_as_a_new_one() {
        let at = |name: &str| Location::from_path(format!("/example/{name}"));
        let mut p = Pane::new(PaneId(1));
        for name in ["a", "b", "c"] {
            p.go_on(at(name), None);
        }
        // Back read step 1 (b); meanwhile the pane went from a to d.
        p.history_pos = 0;
        p.go_on(at("d"), None);
        p.go_to(1, &at("b"), None);
        assert_eq!(p.history, [at("a"), at("d"), at("b")]);
        assert_eq!(p.history_pos, 2);
        p.go_to(7, &at("c"), None);
        assert_eq!(p.history[p.history_pos], at("c"));
        // Still there, it is gone to.
        p.go_to(0, &at("a"), None);
        assert_eq!(p.history_pos, 0);
    }

    /// Renames that arrive together are followed in their order: a chain
    /// to its end, a swap back to where it was.
    #[test]
    fn a_selection_follows_renames_in_their_order() {
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let mut sel = Selection::default();
        sel.set([id(1), id(5)]);
        sel.rekey(&[
            (id(1), id(2)),
            (id(2), id(3)),
            (id(5), id(6)),
            (id(6), id(5)),
        ]);
        assert_eq!(sel.iter().collect::<Vec<_>>(), [id(3), id(5)]);
        assert_eq!((sel.anchor, sel.cursor), (Some(id(3)), Some(id(5))));
    }

    /// A folder drawn only as the way (`Ways`) is no next file, and what
    /// a sweep passes over is what it finds, however the steps are drawn.
    #[test]
    fn a_way_is_neither_the_next_file_nor_swept() {
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let order: Arc<[EntryId]> = (1..=6).map(id).collect();
        let ways: crate::hashing::Set<EntryId> = [id(3), id(4)].into_iter().collect();
        let ways = Some(&ways);
        let without = |gone: &'static [u64]| move |e: EntryId| !gone.contains(&e.file.ino);

        // The file after it is past the folders; with none after, the one
        // before.
        let mut sel = Selection::default();
        sel.set([id(2)]);
        sel.retain_near(without(&[2]), &order, false, ways);
        assert_eq!((sel.cursor, items(&sel)), (Some(id(5)), vec![5]));
        // A folder closed takes the cursor, and is not selected.
        sel.set([id(5)]);
        sel.retain_near(without(&[5]), &order, true, ways);
        assert_eq!((sel.cursor, items(&sel)), (Some(id(4)), vec![]));
        // Nothing but ways left: the cursor is on one, nothing selected.
        sel.set([id(1)]);
        sel.retain_near(without(&[1, 2, 5, 6]), &order, false, ways);
        assert_eq!((sel.cursor, items(&sel)), (Some(id(3)), vec![]));

        // A sweep over them, step by step and drawn whole.
        for whole in [false, true] {
            let mut sel = Selection::default();
            sel.set([id(2)]);
            sel.sweep_start_at(false, 1, &order, ways);
            for at in 2..=4 {
                if whole {
                    sel.follow(order[at], &order, ways);
                } else {
                    sel.follow_at(order[at], at, &order, ways);
                }
            }
            assert_eq!(items(&sel), vec![2, 5], "drawn whole: {whole}");
            assert_eq!(sel.cursor, Some(id(5)));
        }
    }

    /// A cursor whose entry leaves the view goes to the entry after it, or
    /// before it at the end (or before it first, `back`, as a folder closed
    /// in place takes it); an emptied selection follows it there, a picked
    /// one stays.
    #[test]
    fn a_cursor_whose_entry_goes_takes_its_neighbour() {
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let order: Vec<EntryId> = (1..=5).map(id).collect();
        let without = |gone: &'static [u64]| move |e: EntryId| !gone.contains(&e.file.ino);
        let mut sel = Selection::default();

        sel.set([id(3)]);
        sel.retain_near(without(&[3]), &order, false, None);
        assert_eq!((sel.cursor, items(&sel)), (Some(id(4)), vec![4]));
        // The last one: the one before it.
        sel.set([id(5)]);
        sel.retain_near(without(&[5]), &order, false, None);
        assert_eq!((sel.cursor, items(&sel)), (Some(id(4)), vec![4]));
        // Several in a row, the cursor on the last: what follows them.
        sel.set([id(2), id(3), id(4)]);
        sel.retain_near(without(&[2, 3, 4]), &order, false, None);
        assert_eq!((sel.cursor, items(&sel)), (Some(id(5)), vec![5]));
        // A pick that keeps some: the cursor moves, the pick stays.
        sel.set([id(2), id(4)]);
        sel.retain_near(without(&[4]), &order, false, None);
        assert_eq!((sel.cursor, items(&sel)), (Some(id(5)), vec![2]));
        // Back: before it first.
        sel.set([id(3)]);
        sel.retain_near(without(&[3]), &order, true, None);
        assert_eq!((sel.cursor, items(&sel)), (Some(id(2)), vec![2]));
        // A cursor with nothing selected moves and selects nothing.
        sel.set([id(3)]);
        sel.clear();
        sel.retain_near(without(&[3]), &order, false, None);
        assert_eq!((sel.cursor, items(&sel)), (Some(id(4)), vec![]));
        // Nothing left: no cursor.
        sel.set([id(3)]);
        sel.retain_near(|_| false, &order, false, None);
        assert_eq!((sel.cursor, items(&sel)), (None, vec![]));
    }

    /// The pane moves the cursor along the order it last showed: a file
    /// trashed under the cursor gives it to the next one.
    #[test]
    fn a_file_gone_under_the_cursor_gives_it_to_the_next() {
        use crate::entry::EntryKind;
        use crate::location::ListingEvent;
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let mut p = Pane::new(PaneId(1));
        p.listing.apply(ListingEvent::Added(
            [(1, "a.txt"), (2, "b.txt"), (3, "c.txt")]
                .into_iter()
                .map(|(ino, name)| Entry::new(id(ino), name, EntryKind::File))
                .collect(),
        ));
        // What a view shows, read as it draws.
        assert_eq!(p.order().len(), 3);
        p.selection.set([id(2)]);
        p.listing.apply(ListingEvent::Removed(vec![id(2)]));
        p.retain_shown();
        assert_eq!(
            (p.selection.cursor, items(&p.selection)),
            (Some(id(3)), vec![3])
        );
        p.order();
        p.listing.apply(ListingEvent::Removed(vec![id(3)]));
        p.retain_shown();
        assert_eq!(
            (p.selection.cursor, items(&p.selection)),
            (Some(id(1)), vec![1])
        );
    }

    /// What the pane stops showing leaves the selection: a dot file once
    /// hidden files are hidden, one renamed to a dot name, one the filter
    /// leaves out. Delete must never act on a file the user cannot see.
    #[test]
    fn what_is_no_longer_shown_leaves_the_selection() {
        use crate::entry::EntryKind;
        use crate::location::ListingEvent;
        let file = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let mut p = Pane::new(PaneId(1));
        p.listing.apply(ListingEvent::Added(vec![
            file(1, ".profile"),
            file(2, "it's here.txt"),
            file(3, "Été.md"),
        ]));
        p.set_show_hidden(true);
        p.selection.set([1, 2, 3].map(|ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        }));
        p.set_show_hidden(false);
        assert_eq!(items(&p.selection), [2, 3]);
        p.listing
            .apply(ListingEvent::Updated(vec![file(3, ".Été.md")]));
        p.retain_shown();
        assert_eq!(items(&p.selection), [2]);
        p.selection.set([2].map(|ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        }));
        p.set_filter(Some("ÉTÉ"), None);
        assert!(p.selection.is_empty());
    }

    /// A selection that only followed its entries (renamed, no longer
    /// shown) was not chosen: what waits on the selection as it was (a
    /// plan's end) still acts; one chosen since wins.
    #[test]
    fn a_selection_followed_is_not_chosen() {
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let mut sel = Selection::default();
        sel.set([id(1), id(2)]);
        let (revision, chosen) = (sel.revision(), sel.chosen());
        sel.rekey(&[(id(1), id(3))]);
        sel.retain(|id| id.file.ino != 2);
        assert_ne!(sel.revision(), revision, "what is selected changed");
        assert_eq!(sel.chosen(), chosen, "no one chose");
        sel.add(id(4));
        assert_ne!(sel.chosen(), chosen);
    }

    /// Two plans the user asked in a row, ended one after the other (two
    /// quick Ctrl+Z, two pastes), each select their own: the selection a
    /// plan's end made is no choice, so the next, which waits on the
    /// selection as the user left it, selects its own in turn, the first's
    /// let go. A choice since wins over both.
    #[test]
    fn plans_in_a_row_each_select_their_own() {
        use crate::entry::EntryKind;
        use crate::location::ListingEvent;
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let file = |ino, name: &str| Entry::new(id(ino), name, EntryKind::File);
        let mut p = Pane::new(PaneId(1));
        p.listing.apply(ListingEvent::Added(vec![
            file(1, "aa-two.txt"),
            file(2, "zz-one.txt"),
            file(3, "l'été.txt"),
        ]));
        p.selection.set([id(1)]);
        p.order();
        // Both undos asked before either ends: the selection as it was.
        let (first, second) = (p.selection.chosen(), p.selection.chosen());
        p.listing
            .apply(ListingEvent::Updated(vec![file(1, "f-290.txt")]));
        p.show_renamed(&[id(1)], Some(first));
        assert_eq!(items(&p.selection), [1]);
        assert_eq!(p.selection.chosen(), second, "no choice: the next acts");
        p.listing
            .apply(ListingEvent::Updated(vec![file(2, "f-150.txt")]));
        p.show_renamed(&[id(2)], Some(second));
        assert_eq!(items(&p.selection), [2], "its own, the first's let go");
        assert_eq!(p.selection.cursor, Some(id(2)));

        // What two pastes put, the same.
        let asked = p.selection.chosen();
        p.listing.apply(ListingEvent::Added(vec![
            file(4, "pasted.txt"),
            file(5, ".pasted"),
        ]));
        p.select_made(&[id(4)]);
        assert_eq!(p.selection.chosen(), asked);
        assert!(p.select_made(&[id(5)]), "a hidden one shows hidden files");
        assert_eq!(items(&p.selection), [5]);
        assert_eq!(p.selection.chosen(), asked);

        // A choice since wins over a plan's end.
        p.selection.set([id(3)]);
        p.show_renamed(&[id(2)], Some(asked));
        assert_eq!(items(&p.selection), [3]);
    }

    /// A rename to a dot name, which took the file out of sight and out of
    /// the selection, shows hidden files and selects it again, the
    /// neighbour selected in its place let go, where no one chose since
    /// (`Selection::chosen`); one the filter leaves out stays out, said. The
    /// pane orders its entries first, as a live pane's view does, so the
    /// selection follows as it does there (`retain_near`).
    #[test]
    fn a_rename_out_of_sight_is_shown_again_unless_filtered() {
        use crate::entry::EntryKind;
        use crate::location::ListingEvent;
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let file = |ino, name: &str| Entry::new(id(ino), name, EntryKind::File);
        let mut p = Pane::new(PaneId(1));
        p.listing.apply(ListingEvent::Added(vec![
            file(1, "l'été.txt"),
            file(2, "notes .md"),
            file(3, "Œuvre.png"),
            file(4, "zèbre.txt"),
        ]));
        p.selection.set([id(1)]);
        let asked = p.selection.chosen();
        p.order();
        p.listing
            .apply(ListingEvent::Updated(vec![file(1, ".l'été.txt")]));
        p.retain_shown();
        assert_eq!(
            items(&p.selection),
            [2],
            "out of sight, its neighbour selected in its place"
        );
        let shown = p.show_renamed(&[id(1)], Some(asked));
        assert_eq!(shown.unhid, Some(id(1)));
        assert!(p.sort.show_hidden);
        assert_eq!(items(&p.selection), [1], "put back, the neighbour let go");
        assert_eq!(p.selection.cursor, Some(id(1)));
        assert_eq!(p.selection.chosen(), asked, "still no one chose");
        assert_eq!((shown.shown, shown.left_out), (vec![id(1)], vec![]));

        // Hidden files hidden again; the selection holds another file too:
        // what was renamed is the selection, as what a plan put is.
        p.set_show_hidden(false);
        p.selection.set([id(2), id(3)]);
        let asked = p.selection.chosen();
        p.order();
        p.listing
            .apply(ListingEvent::Updated(vec![file(3, ".Œuvre.png")]));
        p.retain_shown();
        assert_eq!(items(&p.selection), [2]);
        let shown = p.show_renamed(&[id(3)], Some(asked));
        assert_eq!(shown.unhid, Some(id(3)));
        assert_eq!(items(&p.selection), [3]);

        // Another selection chosen since: hidden files are shown, the
        // selection is the one chosen.
        p.set_show_hidden(false);
        p.selection.set([id(4)]);
        let asked = p.selection.chosen();
        p.order();
        p.listing
            .apply(ListingEvent::Updated(vec![file(4, ".zèbre.txt")]));
        p.retain_shown();
        p.selection.set([id(2)]);
        let shown = p.show_renamed(&[id(4)], Some(asked));
        assert_eq!(shown.unhid, Some(id(4)));
        assert_eq!(items(&p.selection), [2], "a choice since wins");

        // Renamed past the filter: left out, still unselected.
        p.selection.set([id(2)]);
        let asked = p.selection.chosen();
        p.set_filter(Some("notes"), None);
        p.order();
        p.listing
            .apply(ListingEvent::Updated(vec![file(2, "draft .md")]));
        p.retain_shown();
        let shown = p.show_renamed(&[id(2)], Some(asked));
        assert_eq!(shown.unhid, None);
        assert_eq!((shown.shown, shown.left_out), (vec![], vec![id(2)]));
        assert!(p.selection.is_empty());
    }

    /// The weight asks after each batch of metadata whether a file is
    /// still unknown, from where the last one was: it finds one wherever
    /// it is, before or after, and none once every file is known.
    #[test]
    fn a_file_unknown_is_found_from_where_the_last_one_was() {
        use crate::entry::{EntryKind, Provenance, Value, keys};
        use crate::location::ListingEvent;
        let entry = |ino, name: &str, kind, size: Option<u64>| {
            let mut e = Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                kind,
            );
            if let Some(size) = size {
                // Read whole, as a hydration answers: stat-ed and filled.
                e.metadata
                    .set(keys::SIZE, Value::UInt(size), Provenance::Filesystem);
                e.metadata.mark_filled();
            }
            e
        };
        let mut p = Pane::new(PaneId(1));
        p.listing.apply(ListingEvent::Added(vec![
            entry(1, "a folder", EntryKind::Directory, None),
            entry(2, "b known.txt", EntryKind::File, Some(3)),
            entry(3, "c it's unknown.txt", EntryKind::File, None),
            entry(4, "d known.txt", EntryKind::File, Some(5)),
            entry(5, "é unknown.md", EntryKind::File, None),
        ]));
        // Folders are not waited for; the order is by name.
        assert_eq!(p.file_unknown_from(0), Some(2));
        assert_eq!(p.file_unknown_from(3), Some(4));
        // Past the last one, from the start again; past the end too.
        p.listing.apply(ListingEvent::Updated(vec![entry(
            5,
            "é unknown.md",
            EntryKind::File,
            Some(8),
        )]));
        assert_eq!(p.file_unknown_from(3), Some(2));
        assert_eq!(p.file_unknown_from(99), Some(2));
        // The selection's, in its own order: a folder has no size to wait
        // for, nor a file known.
        p.selection.set([5, 1, 3, 2].map(|ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        }));
        assert_eq!(p.selected_unknown_from(0), Some(2));
        assert_eq!(p.selected_unknown_from(3), Some(2));
        p.selection.set([1, 2, 5].map(|ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        }));
        assert_eq!(p.selected_unknown_from(1), None);
        p.listing.apply(ListingEvent::Updated(vec![entry(
            3,
            "c it's unknown.txt",
            EntryKind::File,
            Some(1),
        )]));
        assert_eq!(p.file_unknown_from(2), None);
    }

    #[test]
    fn a_name_filter_ignores_case_unless_it_has_a_capital() {
        let holds = |name: &str, filter: &str| name_holds(OsStr::new(name), filter);
        assert!(holds("README.md", "read"));
        assert!(holds("it's a Report.txt", "s a rep"));
        assert!(!holds("README.md", "Read"), "a capital: case counts");
        assert!(holds("Été 2024.jpg", "été"), "beyond ASCII, folded too");
        assert!(holds("KELVIN", "kel"));
        assert!(holds("anything", ""));
        assert!(!holds("short", "much longer"));
    }

    /// A folder filtered by name, and `/`, find a name in either form,
    /// composed or decomposed, typed either way.
    #[test]
    fn a_name_filter_finds_a_name_in_either_form() {
        let holds = |name: &str, filter: &str| name_holds(OsStr::new(name), filter);
        for name in ["caf\u{e9}.txt", "cafe\u{301}.txt", "CAFE\u{301}.TXT"] {
            assert!(holds(name, "caf\u{e9}"), "{name:?}");
            assert!(holds(name, "cafe\u{301}"), "{name:?}");
        }
        assert!(holds("CAFE\u{301}.txt", "CAF\u{c9}"), "its case counts");
        assert!(!holds("caf\u{e9}.txt", "CAF\u{c9}"), "its case counts");
        assert!(!holds("cafe.txt", "caf\u{e9}"));
    }

    fn items(sel: &Selection) -> Vec<u64> {
        sel.iter().map(|id| id.file.ino).collect()
    }

    /// A location of entries from many folders, whose paths it knows.
    struct Searched {
        location: Location,
        events: crossbeam_channel::Receiver<crate::location::ListingEvent>,
        paths: crate::hashing::Map<EntryId, PathBuf>,
    }

    impl OpenLocation for Searched {
        fn location(&self) -> &Location {
            &self.location
        }
        fn events(&self) -> &crossbeam_channel::Receiver<crate::location::ListingEvent> {
            &self.events
        }
        fn hydrate(&self, _: &[EntryId], _: crate::scheduler::Priority) {}
        fn path_of(&self, id: EntryId) -> Option<PathBuf> {
            self.paths.get(&id).cloned()
        }
        fn refresh(&self) {}
        fn close(&self) {}
    }

    /// The searches every pane keeps left hold so many results in all
    /// (ADR-166, 7): the one left longest ago goes first, the one left
    /// last stays whatever its size, a smaller older one that fits stays.
    #[test]
    fn the_searches_left_are_bound_across_panes_newest_kept() {
        let search = |name: &str, hits: u64, ago: u64| {
            let (_tx, events) = crossbeam_channel::unbounded();
            let location = Location::new("query", name);
            let mut listing = Listing::default();
            listing.apply(crate::location::ListingEvent::Added(
                (0..hits)
                    .map(|i| {
                        let id = EntryId {
                            file: crate::FileId::new(1, i),
                            at: i,
                        };
                        Entry::new(id, format!("e{i}"), crate::entry::EntryKind::File)
                    })
                    .collect(),
            ));
            listing.apply(crate::location::ListingEvent::Complete);
            SearchLeft {
                kept: Kept::new(
                    Arc::new(Searched {
                        location,
                        events,
                        paths: crate::hashing::Map::default(),
                    }),
                    listing,
                    None,
                ),
                since: std::time::Instant::now()
                    .checked_sub(std::time::Duration::from_secs(ago))
                    .expect("a monotonic clock older than a minute"),
            }
        };
        let mut ws = Workspace::default();
        let (a, b) = (ws.add_pane(), ws.add_pane());
        // Newest first: huge (alone past the bound), big, small, oldest.
        ws.pane_mut(a).unwrap().searches_left =
            vec![search("huge", 30, 1), search("small 'é'", 3, 30)];
        ws.pane_mut(b).unwrap().searches_left = vec![search("big", 8, 20), search("oldest", 2, 40)];
        ws.bound_searches_left_to(10);
        let kept = |p: PaneId| -> Vec<String> {
            ws.pane(p)
                .unwrap()
                .searches_left()
                .map(|l| l.rest.clone())
                .collect()
        };
        assert_eq!(
            kept(a),
            ["huge"],
            "the newest whatever its size; small past the bound"
        );
        assert_eq!(kept(b), Vec::<String>::new(), "past the bound");

        let mut ws = Workspace::default();
        let p = ws.add_pane();
        ws.pane_mut(p).unwrap().searches_left = vec![
            search("old big", 8, 30),
            search("new", 3, 1),
            search("older small", 5, 40),
        ];
        ws.bound_searches_left_to(10);
        let kept: Vec<String> = ws
            .pane(p)
            .unwrap()
            .searches_left()
            .map(|l| l.rest.clone())
            .collect();
        assert_eq!(
            kept,
            ["new", "older small"],
            "the older big one goes, the smaller fits"
        );
    }

    /// The window gone while actions finish without it (ADR-115), a pane
    /// keeps no search going, left or shown, and the work tied to what it
    /// shows (Usage's measure) ends: nothing reads the disk meanwhile.
    #[test]
    fn a_pane_suspended_whole_keeps_no_search_and_ends_its_shown_work() {
        let (_tx, events) = crossbeam_channel::unbounded();
        let left = SearchLeft {
            kept: Kept::new(
                Arc::new(Searched {
                    location: Location::new("query", "left 'é'"),
                    events,
                    paths: crate::hashing::Map::default(),
                }),
                Listing::default(),
                None,
            ),
            since: std::time::Instant::now(),
        };
        let mut ws = Workspace::default();
        let p = ws.add_pane();
        let pane = ws.pane_mut(p).unwrap();
        pane.searches_left = vec![left];
        let measuring = pane.shown_lifetime();
        pane.suspend_whole();
        assert_eq!(pane.searches_left().count(), 0);
        assert!(measuring.is_cancelled());
        assert!(
            !pane.shown_lifetime().is_cancelled(),
            "a new one, shown again"
        );
    }

    /// Each entry of a selection of a whole listing is found at its path by
    /// its name and file, half of them under one name as a search lists
    /// `README.md` from every folder: never by a walk of the listing for
    /// each, which was the square of its size.
    #[test]
    fn every_entry_of_a_large_listing_is_found_at_its_path() {
        use crate::entry::EntryKind;
        use crate::location::ListingEvent;
        let n = 50_000u64;
        let (mut entries, mut paths) = (Vec::new(), crate::hashing::Map::default());
        for i in 0..n {
            let id = EntryId {
                file: crate::FileId::new(1, i),
                at: i,
            };
            let (name, path) = if i % 2 == 0 {
                ("README.md".to_owned(), format!("/s/{i}/README.md"))
            } else {
                (format!("f{i}"), format!("/s/f{i}"))
            };
            entries.push(Entry::new(id, name, EntryKind::File));
            paths.insert(id, PathBuf::from(path));
        }
        let mut p = Pane::new(PaneId(1));
        p.listing.apply(ListingEvent::Added(entries));
        let (_sink, events) = crossbeam_channel::unbounded();
        let asked: Vec<(EntryId, PathBuf)> = paths.iter().map(|(id, p)| (*id, p.clone())).collect();
        p.open = Some(Arc::new(Searched {
            location: Location::new("search", "/"),
            events,
            paths,
        }));
        let started = std::time::Instant::now();
        for (id, path) in &asked {
            assert_eq!(p.entry_at(id.file, path).map(|e| e.id), Some(*id));
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        // Another file at a listed path is not that entry.
        assert!(
            p.entry_at(crate::FileId::new(1, n + 1), Path::new("/s/0/README.md"))
                .is_none()
        );
    }

    /// A change adds and takes out, few or many, in one revision: the rest
    /// keeps its order, the cursor goes to the last added, the anchor to
    /// the first item once its own goes.
    #[test]
    fn a_change_adds_and_takes_out_leaving_the_rest_in_order() {
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let mut sel = Selection::default();
        sel.set((1..=100).map(id));
        let revision = sel.revision();
        // Many taken out (one pass), two added.
        let removed: Vec<EntryId> = (1..=60).map(id).collect();
        sel.change(&[id(200), id(201)], &removed);
        assert_ne!(sel.revision(), revision);
        let mut expected: Vec<u64> = (61..=100).collect();
        expected.extend([200, 201]);
        assert_eq!(items(&sel), expected);
        assert_eq!((sel.anchor, sel.cursor), (Some(id(61)), Some(id(201))));
        assert!(sel.picked());
        // Few taken out, none added: the cursor stays.
        sel.change(&[], &[id(200), id(201), id(61)]);
        assert_eq!(items(&sel), (62..=100).collect::<Vec<_>>());
        assert_eq!((sel.anchor, sel.cursor), (Some(id(62)), Some(id(201))));
        // Down to one, it follows the cursor again, as `set` has it.
        let rest: Vec<EntryId> = (63..=100).map(id).collect();
        sel.change(&[], &rest);
        assert_eq!(items(&sel), [62]);
        assert!(!sel.picked());
    }

    #[test]
    fn a_move_carries_a_selection_that_follows_and_leaves_a_picked_one() {
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let order: Vec<EntryId> = (1..=5).map(id).collect();
        let mut sel = Selection::default();
        sel.set([id(1)]);
        assert!(!sel.picked());
        sel.follow(id(2), &order, None);
        assert_eq!(items(&sel), [2]);
        // The first pick starts from nothing: the item followed is not one.
        sel.pick(id(2));
        assert!(sel.picked());
        sel.follow(id(3), &order, None);
        sel.pick(id(3));
        sel.follow(id(4), &order, None);
        assert_eq!(items(&sel), [2, 3]);
        assert_eq!(sel.cursor, Some(id(4)));
        // Unpicking the last one gives the selection back to the cursor.
        sel.pick(id(3));
        sel.pick(id(2));
        assert!(!sel.picked());
        assert_eq!(items(&sel), [2]);
        sel.follow(id(5), &order, None);
        assert_eq!(items(&sel), [5]);
    }

    #[test]
    fn the_standard_keys_are_unchanged() {
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let mut sel = Selection::default();
        sel.set([id(1)]);
        // Ctrl+click on the one selected item deselects it, as it did.
        sel.toggle(id(1));
        assert!(sel.is_empty());
        sel.set([id(1)]);
        sel.toggle(id(2));
        assert_eq!(items(&sel), [1, 2]);
        assert!(sel.picked());
        sel.set([id(3)]);
        assert!(!sel.picked());
    }

    #[test]
    fn a_sweep_covers_the_range_over_what_was_picked_and_ends_on_any_other_change() {
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let order: Vec<EntryId> = (1..=6).map(id).collect();
        let mut sel = Selection::default();
        sel.set([id(1)]);
        sel.pick(id(1));
        sel.follow(id(3), &order, None);
        sel.sweep_start(false, &order, None);
        assert_eq!(sel.sweeping(), Some(false));
        assert_eq!(items(&sel), [1, 3]);
        sel.follow(id(5), &order, None);
        assert_eq!(items(&sel), [1, 3, 4, 5]);
        // Back past its start: the range turns around.
        sel.follow(id(2), &order, None);
        assert_eq!(items(&sel), [1, 2, 3]);
        sel.sweep_end();
        assert_eq!(sel.sweeping(), None);
        sel.follow(id(6), &order, None);
        assert_eq!(items(&sel), [1, 2, 3], "what it covered stays picked");

        sel.follow(id(3), &order, None);
        sel.sweep_start(true, &order, None);
        sel.follow(id(1), &order, None);
        assert_eq!(items(&sel), Vec::<u64>::new());
        sel.sweep_end();
        assert!(!sel.picked(), "nothing left: the selection follows again");
        sel.follow(id(4), &order, None);
        assert_eq!(items(&sel), [4]);

        sel.sweep_start(false, &order, None);
        sel.toggle(id(6));
        assert_eq!(sel.sweeping(), None);
    }

    #[test]
    fn a_sweep_whose_start_is_gone_ends() {
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let order: Vec<EntryId> = (1..=3).map(id).collect();
        let mut sel = Selection::default();
        sel.set([id(2)]);
        sel.sweep_start(false, &order, None);
        sel.follow(id(3), &order, None);
        sel.retain_in(&Listing::default());
        assert_eq!(sel.sweeping(), None);
        assert!(!sel.picked());
    }

    /// A pane showing `entries` through a location whose events `tx`
    /// sends, at `location`.
    /// A pane on a path whose rows are every folder of `n`.
    fn folders_pane(
        n: u64,
    ) -> (
        Pane,
        crossbeam_channel::Sender<crate::location::ListingEvent>,
    ) {
        use crate::entry::EntryKind;
        // One more known of the location than listed yet: one arriving.
        let (mut entries, paths): (Vec<Entry>, crate::hashing::Map<EntryId, PathBuf>) = (0..=n)
            .map(|i| {
                let id = EntryId {
                    file: crate::FileId::new(1, i),
                    at: i,
                };
                let name = format!("d{i}");
                (
                    Entry::new(id, name.clone(), EntryKind::Directory),
                    (id, PathBuf::from("/r").join(name)),
                )
            })
            .unzip();
        entries.pop();
        let (tx, events) = crossbeam_channel::unbounded();
        let mut p = Pane::new(PaneId(1));
        p.listing
            .apply(crate::location::ListingEvent::Added(entries));
        p.open = Some(Arc::new(Searched {
            location: Location::from_path(Path::new("/r")),
            events,
            paths,
        }));
        p.carry(Some(Lens {
            words: "lens".into(),
            set: Vec::new(),
            keeps: Arc::new(|e: &Entry| !e.is_dir()),
            metadata: false,
            next_change: None,
        }));
        (p, tx)
    }

    /// Sorted by what is read on demand, a pane asks its files once its
    /// listing is whole, never its folders, and those of a folder it
    /// opened in place alike; what comes since is asked alone, the reading
    /// going on; asked anew (other fields), the reading before is given
    /// up, and so it is once the sort reads nothing. What its view shows
    /// is asked alike (`show_fields`). An answer for a file that changed
    /// since it was read is not taken.
    #[test]
    fn fields_are_asked_of_what_came_since_and_anew_when_they_change() {
        use crate::entry::{EntryKind, Value, keys};
        use crate::location::{ListingEvent, SortKey};
        let entry = |i: u64, kind| {
            let id = EntryId {
                file: crate::FileId::new(1, i),
                at: i,
            };
            Entry::new(id, format!("e{i}"), kind)
        };
        let (entries, mut paths): (Vec<Entry>, crate::hashing::Map<EntryId, PathBuf>) = (0..4)
            .map(|i| {
                let kind = if i == 0 {
                    EntryKind::Directory
                } else {
                    EntryKind::File
                };
                let e = entry(i, kind);
                let at = (e.id, PathBuf::from(format!("/r/e{i}")));
                (e, at)
            })
            .unzip();
        let late = entry(9, EntryKind::File);
        paths.insert(late.id, PathBuf::from("/r/e9"));
        let (_tx, events) = crossbeam_channel::unbounded();
        let mut p = Pane::new(PaneId(1));
        let folder = entries[0].id;
        p.listing.apply(ListingEvent::Added(entries));
        p.listing.apply(ListingEvent::Complete);
        p.open = Some(Arc::new(Searched {
            location: Location::from_path(Path::new("/r")),
            events,
            paths,
        }));
        assert!(
            p.fields_to_read(0).is_empty(),
            "sorted by name: nothing to read"
        );
        p.sort.key = SortKey::Duration;
        let first = p.fields_to_read(0);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].entries.len(), 3, "the files, not the folder");
        assert!(p.fields_to_read(0).is_empty(), "asked once a change");
        p.listing.apply(ListingEvent::Added(vec![late]));
        let second = p.fields_to_read(0);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].entries.len(), 1, "what came, alone");
        assert!(!first[0].cancel.is_cancelled(), "the reading goes on");

        // A folder opened in place: its files are asked too, and what is
        // read of them is its listing's.
        let inner = entry(20, EntryKind::File);
        let inner_id = inner.id;
        let (_itx, inner_events) = crossbeam_channel::unbounded();
        let mut inner_paths = crate::hashing::Map::default();
        inner_paths.insert(inner_id, PathBuf::from("/r/e0/e20"));
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![inner]));
        listing.apply(ListingEvent::Complete);
        let at = Location::from_path(Path::new("/r/e0"));
        p.kept.push(Kept::new(
            Arc::new(Searched {
                location: at.clone(),
                events: inner_events,
                paths: inner_paths,
            }),
            listing,
            None,
        ));
        assert!(p.expand(at, folder));
        let opened = p.fields_to_read(0);
        assert_eq!(opened.len(), 1, "the pane's own asked already");
        assert_ne!(opened[0].listing, p.listing.id());
        assert_eq!(opened[0].entries.len(), 1);
        let tree = p.tree_version;
        assert!(p.take_fields(
            opened[0].listing,
            vec![(inner_id, keys::DURATION, None, Value::UInt(1_000))]
        ));
        assert_ne!(p.tree_version, tree, "what the pane shows changed");

        // What was read: one file as it was asked, another changed since
        // (another identity): that one is not taken.
        let (e1, e2) = (first[0].entries[0].0, first[0].entries[1].0);
        assert!(p.take_fields(
            p.listing.id(),
            vec![
                (e1, keys::DURATION, None, Value::UInt(5)),
                (e2, keys::DURATION, Some((e2.file, 9, 9)), Value::UInt(6)),
            ]
        ));
        let duration = |p: &Pane, id| {
            p.listing
                .get(id)
                .unwrap()
                .metadata
                .value(keys::DURATION)
                .cloned()
        };
        assert_eq!(duration(&p, e1), Some(Value::UInt(5)));
        assert_eq!(duration(&p, e2), None, "read of another file");

        p.sort.key = SortKey::Name;
        assert!(p.fields_to_read(0).is_empty());
        assert!(
            first[0].cancel.is_cancelled(),
            "a sort reading nothing gives it up"
        );
        // A view showing what is read on demand (a column of when each
        // picture was taken) has it read as a sort by it would.
        assert!(p.show_fields(&[keys::TAKEN]));
        assert!(!p.show_fields(&[keys::TAKEN]), "said again: no change");
        let shown = p.fields_to_read(0);
        assert_eq!(shown.len(), 2, "its own listing and the folder opened");
        assert_eq!(shown[0].entries.len(), 4);
        assert!(
            shown[0]
                .entries
                .iter()
                .all(|(.., lacks)| lacks == &[keys::TAKEN])
        );
        // Sorted by it as well, it is the same reading: not asked again.
        p.sort.key = SortKey::Taken;
        assert!(
            p.fields_to_read(0).is_empty(),
            "the same field, already asked"
        );
        p.sort.key = SortKey::Name;
        assert!(p.show_fields(&[]));
        assert!(
            p.fields_to_read(0).is_empty(),
            "shown no longer, nothing read"
        );
        assert!(shown[0].cancel.is_cancelled(), "its reading given up");
        assert!(shown[1].cancel.is_cancelled());
    }

    /// A folder of folders is looked over a slice at a time, the window
    /// waiting at most a pump's budget for any one, and what arrives after
    /// is looked at alone.
    #[test]
    fn folders_to_ask_are_found_a_slice_at_a_time() {
        let (mut p, _tx) = folders_pane(100_000);
        assert!(p.folders_to_ask().is_none(), "more than one pump's worth");
        assert!(p.backlog(), "so the pump goes on");
        assert!(p.looks_below());
        let asked = std::iter::repeat_with(|| p.folders_to_ask())
            .take(100_000)
            .find_map(|asked| asked)
            .unwrap();
        assert_eq!(asked.folders.len(), 100_000, "every one, once");
        assert!(!p.backlog());
        assert!(p.folders_to_ask().is_none(), "nothing moved since");

        let id = EntryId {
            file: crate::FileId::new(1, 100_000),
            at: 100_000,
        };
        let new = Entry::new(id, "d100000".to_owned(), crate::entry::EntryKind::Directory);
        p.listing
            .apply(crate::location::ListingEvent::Added(vec![new]));
        let asked = p.folders_to_ask().expect("what arrived is asked about");
        assert_eq!(asked.folders.len(), 1, "it alone");
        assert_eq!(asked.folders[0].0, id);
    }

    /// An answer about a folder is applied where it is: not a test of every
    /// entry listed at each batch of answers.
    #[test]
    fn an_answer_about_a_folder_tests_no_entry_again() {
        let n = 1_000;
        let (mut p, _tx) = pane_with("/", (0..n).map(file).collect());
        let folder = Entry::new(
            EntryId {
                file: crate::FileId::new(1, n + 1),
                at: 0,
            },
            "d".to_owned(),
            crate::entry::EntryKind::Directory,
        );
        let id = folder.id;
        p.listing
            .apply(crate::location::ListingEvent::Added(vec![folder]));
        p.carry(Some(Lens {
            words: "size:even".into(),
            set: Vec::new(),
            keeps: Arc::new(|e: &Entry| {
                TESTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                size_of(e).is_some_and(|size| size % 2 == 0)
            }),
            metadata: true,
            next_change: None,
        }));
        p.leading.asked.insert(id, 1);
        p.leading.waiting.insert(id);
        p.leading.unproved.insert(id);
        p.filter_tested += 1;
        tested();
        assert!(p.order().is_empty(), "nothing proved yet");
        assert!(tested() <= n as usize + 2, "made: each tested once");

        p.leading.answers.lock().push((id, 1, true));
        assert!(p.take_leads(), "the folder shows");
        let order = p.order();
        assert_eq!(&*order, [id]);
        assert!(tested() <= 1, "only the folder");
        assert!(!p.looks_below());
    }

    /// A folder left that the window drew is kept for it [`LEFT_DRAWN`]
    /// at most, in a tab no window shows too (a script stepping on in
    /// it, so the window says nothing): it goes at the next pump, or the
    /// next step, once its time is over.
    #[test]
    fn a_folder_left_is_kept_for_the_window_only_while_it_may_draw_it() {
        let opened = |at: &str| -> Arc<dyn OpenLocation> {
            Arc::new(Searched {
                location: Location::new("search", at),
                events: crossbeam_channel::never(),
                paths: crate::hashing::Map::default(),
            })
        };
        let step = |p: &mut Pane, at: &str| {
            p.replace_open(opened(at), Listing::default(), Lensed::Filters(None));
        };
        // Its time, set rather than waited for: a test never sleeps, and
        // a slow machine never ends it early.
        let ends_in = |p: &mut Pane, secs: u64| {
            let left = p.drawn_left.as_mut().expect("kept for the window");
            left.until = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        };
        let mut p = Pane::new(PaneId(1));
        p.open = Some(opened("/a"));
        let a = p.listing.id();
        p.drawn(a);
        // A to B to C, the window drawing A all along.
        step(&mut p, "/b");
        step(&mut p, "/c");
        ends_in(&mut p, 600);
        assert!(p.can_draw(a), "A is drawn while C gets ready");
        p.pump(PUMP_BUDGET);
        assert!(p.can_draw(a), "within its time, a pump keeps it");
        ends_in(&mut p, 0);
        assert!(!p.can_draw(a));
        p.pump(PUMP_BUDGET);
        assert!(p.drawn_left.is_none(), "a pump lets it go once over");
        // C drawn, then D, E: C kept for the window; over, then F, with no
        // pump between: let go of too.
        let c = p.listing.id();
        p.drawn(c);
        step(&mut p, "/d");
        step(&mut p, "/e");
        ends_in(&mut p, 600);
        assert!(p.can_draw(c));
        ends_in(&mut p, 0);
        step(&mut p, "/f");
        assert!(p.drawn_left.is_none(), "a step lets it go once over");
    }

    fn pane_with(
        location: &str,
        entries: Vec<Entry>,
    ) -> (
        Pane,
        crossbeam_channel::Sender<crate::location::ListingEvent>,
    ) {
        let (tx, events) = crossbeam_channel::unbounded();
        let mut p = Pane::new(PaneId(1));
        p.listing
            .apply(crate::location::ListingEvent::Added(entries));
        p.open = Some(Arc::new(Searched {
            location: Location::new("search", location),
            events,
            paths: crate::hashing::Map::default(),
        }));
        (p, tx)
    }

    fn file(ino: u64) -> Entry {
        Entry::new(
            EntryId {
                file: crate::FileId::new(1, ino),
                at: 0,
            },
            format!("f{ino}"),
            crate::entry::EntryKind::File,
        )
    }

    /// What a dialog admits holds beside the filter typed (ADR-141, 6): a
    /// folder always shows, what is selected and left out is deselected,
    /// and taken off, all shows again.
    #[test]
    fn a_dialog_admits_its_files_beside_the_filter() {
        let folder = Entry::new(
            EntryId {
                file: crate::FileId::new(1, 9),
                at: 0,
            },
            "d9",
            crate::entry::EntryKind::Directory,
        );
        let folder_id = folder.id;
        let (mut p, _events) = pane_with("q", vec![file(1), file(2), file(12), folder]);
        let ids = |p: &mut Pane| {
            let mut shown: Vec<EntryId> = p.order().to_vec();
            shown.sort_by_key(|id| id.file);
            shown
        };
        p.selection.set([file(1).id, file(2).id]);
        p.set_admits(Some(Admits::taking(|e: &Entry| {
            e.name.as_encoded_bytes().ends_with(b"2")
        })));
        assert_eq!(ids(&mut p), [file(2).id, folder_id, file(12).id]);
        assert_eq!(items(&p.selection), [2], "what it leaves out is deselected");
        p.set_filter(Some("1"), None);
        assert_eq!(ids(&mut p), [file(12).id], "both hold");
        p.set_filter(None, None);
        p.set_admits(None);
        assert_eq!(ids(&mut p).len(), 4);
        // Choosing folders, the files show dimmed (ADR-144, 9).
        p.set_admits(Some(Admits::folders()));
        assert_eq!(ids(&mut p).len(), 4);
        assert!(p.untaken(file(1).id), "dimmed");
        assert!(
            !p.only_leads(file(1).id),
            "and no way to what a filter keeps"
        );
        assert!(!p.untaken(folder_id));
    }

    fn sized(ino: u64, size: u64) -> Entry {
        use crate::entry::{Provenance, Value, keys};
        let mut e = file(ino);
        e.metadata
            .set(keys::SIZE, Value::UInt(size), Provenance::Filesystem);
        e
    }

    fn size_of(e: &Entry) -> Option<u64> {
        e.metadata
            .value(crate::entry::keys::SIZE)
            .and_then(crate::entry::Value::as_u64)
    }

    /// Calls of a filter's test, counted.
    static TESTED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    fn tested() -> usize {
        TESTED.swap(0, std::sync::atomic::Ordering::Relaxed)
    }

    /// A filter that reads what the listing knows, counted: a file of size
    /// 7 it leaves out.
    fn counted(metadata: bool) -> ReadFilter {
        ReadFilter {
            keeps: Arc::new(|e: &Entry| {
                TESTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                size_of(e) != Some(7)
            }),
            waits: Vec::new(),
            metadata,
            lens: None,
            next_change: None,
        }
    }

    /// After a pump, a selection of the whole folder is looked over only
    /// once what decides what is shown moved (an entry gone), never for a
    /// batch of metadata no filter reads; while one reads it, only the
    /// entries it changed are asked again.
    #[test]
    fn a_pump_looks_the_selection_over_only_for_what_may_have_changed() {
        use crate::location::ListingEvent;
        let n = 20_000;
        let (mut p, tx) = pane_with("/", (0..n).map(file).collect());
        p.selection.set((0..n).map(|ino| file(ino).id));
        let pump = |p: &mut Pane, event| {
            tx.send(event).unwrap();
            p.pump(std::time::Duration::from_secs(10));
        };
        p.set_filter(Some("f"), Some(counted(false)));
        assert!(tested() >= n as usize, "set, the filter asks every one");

        pump(
            &mut p,
            ListingEvent::Updated((0..10).map(|ino| sized(ino, 1)).collect()),
        );
        assert_eq!(tested(), 0, "metadata no filter reads");
        assert_eq!(p.selection.len(), n as usize);

        pump(&mut p, ListingEvent::Removed(vec![file(5).id]));
        assert!(tested() > 0, "an entry gone: the selection looked over");
        assert_eq!(p.selection.len(), n as usize - 1);

        // A filter that reads metadata: the entries changed, asked again.
        p.read_filter_again(Some(counted(true)));
        tested();
        pump(
            &mut p,
            ListingEvent::Updated((10..20).map(|ino| sized(ino, 1)).collect()),
        );
        assert_eq!(tested(), 10);
        pump(&mut p, ListingEvent::Updated(vec![sized(30, 7)]));
        assert_eq!(tested(), 1);
        assert!(
            !p.selection.contains(file(30).id),
            "left out by the filter now"
        );
        assert_eq!(p.selection.len(), n as usize - 2);
    }

    /// A lens tests again only the entries that arrived or changed since
    /// it last made the order, and makes the order a fresh test of every
    /// entry makes.
    #[test]
    fn a_lens_tests_again_only_what_changed() {
        use crate::location::ListingEvent;
        let n = 10_000;
        let (mut p, _tx) = pane_with("/", (0..n).map(file).collect());
        p.carry(Some(Lens {
            words: "size:even".into(),
            set: Vec::new(),
            keeps: Arc::new(|e: &Entry| {
                TESTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                size_of(e).is_some_and(|size| size % 2 == 0)
            }),
            metadata: true,
            next_change: None,
        }));
        tested();
        assert!(p.order().is_empty(), "none known yet");
        assert_eq!(tested(), n as usize, "made: each tested once");

        p.listing.apply(ListingEvent::Updated(
            (0..100).map(|ino| sized(ino, ino)).collect(),
        ));
        let order = p.order();
        assert_eq!(tested(), 100, "only what changed");
        assert_eq!(order.len(), 50);
        assert!(Arc::ptr_eq(&order, &p.order()), "nothing changed since");
        assert_eq!(tested(), 0);

        p.listing.apply(ListingEvent::Added(vec![sized(n + 1, 2)]));
        let order = p.order();
        assert_eq!(tested(), 1, "an arrival");
        *p.filter_cache.lock() = None;
        assert_eq!(order, p.order(), "as a fresh test makes it");
    }

    /// Which opened folder holds which entry is made again when their
    /// entries change, not for a batch of their metadata, nor for each
    /// sync of what the view keeps.
    #[test]
    fn a_folder_opened_in_place_is_indexed_again_only_when_its_entries_change() {
        use crate::location::ListingEvent;
        use std::sync::atomic::Ordering;
        let mut folder = file(0);
        folder.kind = crate::entry::EntryKind::Directory;
        let at = folder.id;
        let (mut p, _tx) = pane_with("/", vec![folder]);
        let inside = Location::new("search", "/f0");
        assert!(p.expand(inside.clone(), at));
        let (tx, events) = crossbeam_channel::unbounded();
        p.add_kept(
            Arc::new(Searched {
                location: inside,
                events,
                paths: crate::hashing::Map::default(),
            }),
            Listing::default(),
            None,
        );
        let pump = |p: &mut Pane, event| {
            tx.send(event).unwrap();
            p.pump(std::time::Duration::from_secs(10));
        };
        pump(
            &mut p,
            ListingEvent::Added((1..=10_000).map(file).collect()),
        );
        let built = || OPENED_INDEXES.load(Ordering::Relaxed);
        let before = built();
        assert!(p.entry(file(5).id).is_some());
        assert_eq!(built(), before + 1);

        let (tree, members) = (p.tree_version(), p.tree_members_version());
        pump(
            &mut p,
            ListingEvent::Updated((1..=100).map(|ino| sized(ino, 3)).collect()),
        );
        assert_ne!(p.tree_version(), tree, "what it shows changed");
        assert_eq!(p.tree_members_version(), members, "not which entries");
        assert!(p.entry(file(5).id).is_some());
        assert!(p.keep_only(&[], &[]).is_empty());
        assert!(p.entry(file(6).id).is_some());
        assert_eq!(built(), before + 1, "neither made it again");

        pump(&mut p, ListingEvent::Added(vec![file(20_000)]));
        assert_ne!(p.tree_members_version(), members);
        assert!(p.entry(file(20_000).id).is_some());
        assert_eq!(built(), before + 2);
    }

    /// What is open in place moves `expanded_version` when a folder opens
    /// or closes, not as its listing fills: the board asks for its columns
    /// once for each, and again once another view closed them.
    /// A reading asked before an entry was lent again seen otherwise is of
    /// what it was: it is not taken for it, nor its finding it gone, and
    /// the entry is still to be read; asked after, it is.
    #[test]
    fn a_reading_asked_before_an_entry_was_seen_otherwise_is_not_its() {
        let mut lent = file(7);
        lent.id.at = 9;
        let id = lent.id;
        let loaned = |seen| Loaned {
            entry: lent.clone(),
            path: PathBuf::from("/s/a folder/f7"),
            seen,
        };
        let read = || {
            let mut e = sized(7, 3);
            e.id = id;
            e
        };
        let (mut p, _tx) = pane_with("/s", vec![file(1)]);
        p.lend("usage", [loaned(1)]);
        let (asked, before) = p.lent_paths(&[id]);
        assert_eq!(asked.len(), 1);
        p.lend("usage", [loaned(2)]);
        assert!(!p.lent_read(vec![read()], &[], &[], before));
        assert!(!p.lent_read(Vec::new(), &[id], &[], before));
        assert!(!p.lent_read(Vec::new(), &[], &[id], before));
        assert!(p.lent_to_read(id) && p.is_lent(id), "still to be read");
        let (_, now) = p.lent_paths(&[id]);
        assert!(p.lent_read(vec![read()], &[], &[], now));
        assert!(!p.lent_to_read(id));
        assert_eq!(p.entry(id).and_then(size_of), Some(3));
    }

    #[test]
    fn what_is_open_in_place_changes_when_folders_open_or_close() {
        use crate::location::ListingEvent;
        let mut folder = file(0);
        folder.kind = crate::entry::EntryKind::Directory;
        let at = folder.id;
        let (mut p, _tx) = pane_with("/", vec![folder]);
        let inside = Location::new("search", "/f0");
        let opened = p.expanded_version();
        assert!(p.expand(inside.clone(), at));
        assert_ne!(p.expanded_version(), opened, "opened");
        let (tx, events) = crossbeam_channel::unbounded();
        p.add_kept(
            Arc::new(Searched {
                location: inside.clone(),
                events,
                paths: crate::hashing::Map::default(),
            }),
            Listing::default(),
            None,
        );
        let open = p.expanded_version();
        tx.send(ListingEvent::Added((1..=10).map(file).collect()))
            .unwrap();
        let tree = p.tree_version();
        p.pump(std::time::Duration::from_secs(10));
        assert_ne!(p.tree_version(), tree, "its entries came");
        assert_eq!(p.expanded_version(), open, "nothing opened or closed");
        assert!(!p.expand(inside.clone(), at), "open already");
        assert_eq!(p.expanded_version(), open);

        assert!(p.collapse_all());
        assert_ne!(p.expanded_version(), open, "closed");
        let closed = p.expanded_version();
        assert!(!p.collapse_all(), "nothing open");
        assert_eq!(p.expanded_version(), closed);
        assert!(p.expand(inside, at), "opened again");
        assert_ne!(p.expanded_version(), closed);
    }

    /// Opening a folder in the Folders pane releases what waited below it
    /// on its volume alone (ADR-154, 10): a server mounted below it keeps
    /// its folders waiting for its own root, so a `/` reopened at the start
    /// reads none of them.
    #[cfg(target_os = "linux")]
    #[test]
    fn opening_a_folder_releases_what_waits_on_its_volume_alone() {
        let base = PathBuf::from("/fixture-volume");
        let server = base.join("mnt/server");
        crate::fs::reach::pretend_remote(&server);
        let folder = |ino| {
            let mut e = file(ino);
            e.kind = crate::entry::EntryKind::Directory;
            e
        };
        let (root, mount) = (folder(0), folder(1));
        let (mut p, _tx) = pane_with("/", vec![root.clone(), mount.clone()]);
        p.folders = true;
        let on_disk = base.join("a/b");
        let on_server = server.join("c/d");
        // Kept under another root (ADR-155, 8): it waits for that one.
        let elsewhere = base.join("e/f");
        p.wait_for([
            (on_disk.clone(), None),
            (on_server.clone(), None),
            (elsewhere.clone(), Some(mount.id)),
        ]);
        assert!(p.expand(Location::from_path(&base), root.id));
        let walks: Vec<&Path> = p.walks.iter().map(|w| w.to.as_path()).collect();
        assert_eq!(walks, [on_disk.as_path()], "its own volume's alone");
        assert_eq!(
            p.waiting,
            [
                (on_server.clone(), None),
                (elsewhere.clone(), Some(mount.id))
            ],
            "the server's waits, and what was under another root"
        );
        assert!(p.expand(Location::from_path(&server), mount.id));
        assert_eq!(
            p.waiting,
            [(elsewhere, Some(mount.id))],
            "released by its own root"
        );
        assert!(p.walks.iter().any(|w| w.to == on_server && !w.select));
    }

    /// A sweep over the order it was drawn over changes only what each step
    /// crosses: drawn whole once, it holds what a whole drawing holds at
    /// every step, back over where it began too, selecting or deselecting.
    #[test]
    fn a_sweep_steps_without_being_drawn_whole_again() {
        use std::sync::atomic::Ordering;
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let n = 50_000;
        let order: Arc<[EntryId]> = (0..n).map(id).collect();
        let base: Vec<EntryId> = (0..n).step_by(10).map(id).collect();
        let from = 25_000;
        let swept = |to: usize, unset: bool| -> std::collections::HashSet<EntryId> {
            let range: std::collections::HashSet<EntryId> =
                order[from.min(to)..=from.max(to)].iter().copied().collect();
            if unset {
                base.iter()
                    .copied()
                    .filter(|id| !range.contains(id))
                    .collect()
            } else {
                base.iter().copied().chain(range).collect()
            }
        };
        for unset in [false, true] {
            let mut sel = Selection::default();
            sel.set(base.iter().copied());
            sel.cursor = Some(order[from]);
            let drawn = SWEEPS_DRAWN.load(Ordering::Relaxed);
            sel.sweep_start_at(unset, from, &order, None);
            // Down a row at a time, back up past where it began, down by
            // pages.
            let mut at = from;
            let steps = std::iter::repeat_n(1isize, 300)
                .chain(std::iter::repeat_n(-1, 600))
                .chain(std::iter::repeat_n(7, 100));
            for (i, step) in steps.enumerate() {
                at = at.checked_add_signed(step).unwrap();
                sel.follow_at(order[at], at, &order, None);
                if i % 97 == 0 || at == from {
                    assert_eq!(
                        sel.iter().collect::<std::collections::HashSet<_>>(),
                        swept(at, unset),
                        "step {i}, unset {unset}"
                    );
                    assert_eq!(
                        (sel.anchor, sel.cursor),
                        (Some(order[from]), Some(order[at]))
                    );
                }
            }
            assert_eq!(
                SWEEPS_DRAWN.load(Ordering::Relaxed),
                drawn + 1,
                "drawn once"
            );
            assert_eq!(
                sel.iter().collect::<std::collections::HashSet<_>>(),
                swept(at, unset)
            );
            // Another order: drawn whole once, then stepped over again.
            let other: Arc<[EntryId]> = order.iter().copied().collect();
            sel.follow_at(other[at + 1], at + 1, &other, None);
            sel.follow_at(other[at + 2], at + 2, &other, None);
            assert_eq!(SWEEPS_DRAWN.load(Ordering::Relaxed), drawn + 2);
            assert_eq!(
                sel.iter().collect::<std::collections::HashSet<_>>(),
                swept(at + 2, unset)
            );
            // Told a row that is not the id's: drawn whole, rightly.
            sel.follow_at(other[at + 3], 0, &other, None);
            assert_eq!(SWEEPS_DRAWN.load(Ordering::Relaxed), drawn + 3);
            assert_eq!(
                sel.iter().collect::<std::collections::HashSet<_>>(),
                swept(at + 3, unset)
            );
        }
    }

    /// The folder just left is among what a pane holds open
    /// (`Pane::held_open`): a volume let go of or mounted reaches it, as
    /// going back to it takes it as it stands (ADR-149).
    #[test]
    fn the_folder_just_left_is_held_open() {
        let tmp = tempfile::tempdir().unwrap();
        let (first, second) = (tmp.path().join("it's first"), tmp.path().join("second"));
        std::fs::create_dir(&first).unwrap();
        std::fs::create_dir(&second).unwrap();
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let pane = app.workspace.read().active_id();
        for folder in [&first, &second] {
            app.dispatch(&crate::command::Invocation::navigate(&Location::from_path(
                folder,
            )))
            .unwrap();
        }
        // No window lets it go: kept as the folder left.
        let ws = app.workspace.read();
        let held: Vec<Option<PathBuf>> = ws
            .pane(pane)
            .unwrap()
            .held_open()
            .iter()
            .map(|open| open.location().path())
            .collect();
        assert!(held.contains(&Some(first.clone())), "{held:?}");
        assert!(held.contains(&Some(second.clone())), "{held:?}");
    }
}
