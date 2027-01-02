//! Miller columns: ancestor directories to the left, the pane's listing as
//! the deepest column; for a location that reads as a trail (a tag's,
//! ADR-032), the places of its trail. The ancestors are locations the pane keeps open
//! beside the one it shows (`PaneView::kept_locations`, `App::keep_locations`):
//! the core keeps their listings current and pumps them with the pane's,
//! and going up or down one level adopts a listing already there instead of
//! listing that folder again. A column draws only its visible rows, from
//! the kept listing, so a parent of 366 000 entries costs no copy of them.
//!
//! After the pane's column, the folder under the cursor (`Next`): yazi's
//! preview of it, Finder's next column. It is kept open beside the others,
//! so going into it adopts its listing. Right goes into it, never opens a
//! file, and lands on its first entry (`land`); Left goes up, the folder
//! left selected (the `up` command).
//!
//! Wider than the pane, the columns scroll sideways, as Finder's do, and
//! follow their right end, where the folder shown is (`follow_end`).

use crate::sides::Sides;
use crate::theme::Chosen;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, Context, MouseButton, ScrollHandle, ScrollStrategy, UniformListScrollHandle,
    Window, div, point, prelude::*, px, uniform_list,
};
use skwir_core::grouping::Span;
use skwir_core::location::Trail;
use skwir_core::{EntryId, Location};

use crate::dnd;
use crate::elements::zoom_wheel::{self, Zoomed};
use crate::icons;
use crate::list::Step;
use crate::shell::Shell;
use crate::theme::Theme;
use crate::view::{Nav, PaneView};
use crate::views::arriving::PillOn;
use crate::views::groups::Row;
use crate::views::list::{files_scale, row_height};

/// At least as many folders above the one shown are listed as columns,
/// however few fit: they scroll into view. Where more fit, as many as fit
/// (`strip::StripState::fits`).
const ABOVE: usize = 3;
/// The columns' width at 100 %, drawn at the files' scale (ADR-117), until
/// a divider is dragged (ADR-160).
pub(crate) const COLUMN_W: f32 = 240.0;

/// The columns' width at 100 %, dragged: a name and its icon still fit,
/// and a few columns a wide window.
pub(crate) fn clamp_width(width: f32) -> f32 {
    width.clamp(140., 600.)
}

/// Payload of a drag of a column's divider, its right edge (its left,
/// mirrored), as Finder's: the column `back` columns before the folder
/// shown's (0: that one), `unit` times the one width, follows the pointer,
/// and every column with it, up to `widest` (at 100 %) (ADR-160). Counted
/// back, it stays the same column as folders above are listed meanwhile.
#[derive(Clone)]
pub struct ColumnsResize {
    pane: skwir_core::workspace::PaneId,
    back: usize,
    unit: f32,
    widest: f32,
}

/// How far a column's rows keep from its end: its scroll bar's gutter,
/// and before it the divider (`strip::DIVIDER` and the line), which never
/// covers the bar.
const END: f32 = crate::elements::scrollbar::GUTTER + crate::elements::strip::DIVIDER + 1.;

impl Shell {
    /// A divider of the columns view dragged: its column's right edge
    /// follows the pointer, right widening every column, left narrowing
    /// them, the column keeping its start meanwhile
    /// (`strip::Strip::anchor`); let go, the strip goes back to its end.
    /// Kept at 100 %, whatever the size it is dragged at, and remembered
    /// with the window's shape once let go (`Shell::resize_hook`).
    pub fn on_columns_drag(
        &mut self,
        ev: &gpui::DragMoveEvent<ColumnsResize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let x = f32::from(ev.event.position.x);
        let drag = ev.drag(cx).clone();
        let scale = files_scale(cx.global::<Theme>());
        // From the width shown, which a narrower pane may have made less
        // than the one kept: the divider moves as soon as the pointer does.
        let (start_x, start_width) = *self
            .edge_start
            .get_or_insert((self.edge_pressed, self.columns_width.min(drag.widest)));
        let moved = f32::from(crate::sides::along(px(x - start_x)));
        self.columns_width =
            clamp_width(start_width + scale.at_100(moved) / drag.unit).min(drag.widest);
        self.columns_resizing = Some((drag.pane, drag.back));
        cx.notify();
    }
}

/// The divider of a column, `back` columns before the folder shown's (0:
/// that one), `unit` times the one width, which the strip places on the
/// line after it (`strip::Strip::dividers`): dragged, it moves the
/// column's right edge, every column with it, up to `widest`; a double
/// click gives them back their own width.
fn divider(
    pane: skwir_core::workspace::PaneId,
    (back, unit): (usize, f32),
    widest: f32,
    cx: &mut Context<Shell>,
) -> AnyElement {
    crate::elements::edge::edge(
        ("columns-divider", back),
        crate::elements::edge::Side::End,
        ColumnsResize {
            pane,
            back,
            unit,
            widest,
        },
        |shell| shell.columns_width = COLUMN_W,
        cx,
    )
    // Laid out by the strip, as wide as it says.
    .relative()
    .size_full()
    .into_any_element()
}

/// How every column stands, read once a frame: the room at the start of
/// its rows (`END` at their end), its rows' height for a band over them,
/// and the band being drawn.
#[derive(Clone)]
struct Look {
    room: f32,
    height: f32,
    drag: Option<crate::elements::marquee::Drag>,
    /// The files' ground, which a heading pinned over a column paints.
    ground: gpui::Hsla,
    /// Whether a screen reader listens.
    a11y: bool,
}
/// How long the cursor rests on a folder before its column is listed: a
/// key held down the column (a repeat every 30 to 40 ms) lists none of the
/// folders it passes.
const SETTLE: Duration = Duration::from_millis(100);

struct Ancestor {
    location: Location,
    /// Name of the child on the way to the pane's directory.
    child: std::ffi::OsString,
    scroll: UniformListScrollHandle,
    /// The row on the way down was scrolled into view once it listed; until
    /// then, the listing version it was last looked for in.
    shown_child: bool,
    looked_at: Option<u64>,
}

/// The column of the folder under the cursor, once the cursor rested on it
/// (`SETTLE`).
#[derive(Default)]
struct Next {
    /// The folder under the cursor at the last frame.
    under: Option<Location>,
    /// The folder the column shows: `under`, once it rested there. Kept open
    /// beside the pane's (`kept_locations`).
    shown: Rc<RefCell<Option<Location>>>,
    scroll: UniformListScrollHandle,
    /// Waits out `SETTLE`, then shows `under`; dropped by the next move.
    settle: Option<gpui::Task<()>>,
}

#[derive(Default)]
pub struct ColumnsView {
    base: Option<Location>,
    ancestors: Vec<Ancestor>,
    /// The folder shown's column: the pane's rows, its groups' headings
    /// among them, as the list draws and scrolls them (`PaneRows`).
    last: crate::views::list::PaneRows,
    next: Next,
    /// A folder gone into from the column of the folder under the cursor:
    /// once listed, its first entry is selected, unless something else was
    /// (a row clicked in that column, an arrow pressed meanwhile). Found
    /// and selected in the window's sync (`PaneView::lands`).
    land: Option<Location>,
    /// The folder the pane was in at the last sync (`lands`).
    arrived: Option<Location>,
    /// The columns scrolled sideways.
    row: ScrollHandle,
    /// Another folder is shown: the strip goes to its end, where it is.
    to_end: Rc<Cell<bool>>,
    /// What arrives in each column beside it, placed among its entries,
    /// with what it was placed for (its order, what arrives): of the
    /// columns drawn alone.
    side_arriving: HashMap<Location, SideArriving>,
    /// What arrives in each column beside it, keyed once for its order
    /// (ADR-135): placed again by a search as the order changes.
    side_keys: HashMap<Location, crate::list::ArrivingKeys<SideKeying>>,
    /// What the strip of columns remembers of its last frame: how many
    /// columns fit there among it (ADR-160).
    strip: crate::elements::strip::StripState,
    /// How many folders above the columns were made for (`above`).
    made_above: usize,
    /// A divider of this pane's was being dragged at the last frame.
    anchored: bool,
}

/// What the keys of what arrives in a column beside the pane's hold for:
/// the sort of its order shown, and whether hidden names are shown.
type SideKeying = (skwir_core::grouping::SortStamp, bool);

/// A column beside the pane's as its folder orders it (ADR-132): its
/// entries in order and its groups, both the kept listing's, held.
#[derive(Clone, Default)]
struct Order {
    ids: Arc<[EntryId]>,
    spans: Arc<[Span]>,
}

impl Order {
    /// Whether it is `other` still, by identity: core hands out one `Arc`
    /// of an order and of its groups for as long as each stands, the
    /// groups of every order not grouped one `Arc` too (`no_spans`).
    fn is(&self, other: &Order) -> bool {
        Arc::ptr_eq(&self.ids, &other.ids) && Arc::ptr_eq(&self.spans, &other.spans)
    }
}

/// The listing of the column at `location`: kept beside the pane's, or
/// the pane's own, the folder under the cursor gone into while the files
/// of the folder left are drawn beside it, until the window changes as one
/// (ADR-163).
fn column_listing<'a>(
    p: &'a skwir_core::workspace::Pane,
    location: &Location,
) -> Option<&'a skwir_core::Listing> {
    p.kept(location)
        .or_else(|| (p.location() == Some(location)).then_some(&p.listing))
}

/// The order and groups of the column at `location`, kept beside `pane`:
/// in its own folder's order (ADR-132), so none moves as the pane goes
/// from one to the next. Empty while it is not listed there.
fn column_order(pane: Option<&skwir_core::workspace::Pane>, location: &Location) -> Order {
    let Some((p, listing)) = pane.and_then(|p| Some((p, column_listing(p, location)?))) else {
        return Order::default();
    };
    let sorting = p.kept_sorting(location);
    Order {
        ids: listing.order_shown(&sorting),
        spans: listing.spans_shown(&sorting),
    }
}

/// What arrives in a column beside the pane's (ADR-135): the order and its
/// groups (held) and what arrives (by identity) it was placed for, its
/// rows, and what arrives, shared with the closure that draws them.
#[derive(Clone)]
struct SideArriving {
    made_for: (Option<Order>, Vec<usize>),
    rows: crate::views::groups::RowMap,
    arriving: Arc<[skwir_core::op::arriving::Arriving]>,
}

/// The rows of the column at `location`: its entries in `order`, under
/// its groups' headings, and what plans bring into its folder (ADR-135),
/// shown once lasted as in the pane's (`work::SHOWN_AFTER`), placed among
/// them as an entry would be, in the group it will be in or under a
/// heading of its own (a group no file is in yet); `kept` what was placed
/// last, `keys` each item keyed once for the column's order. Placed again
/// only when its order, its groups or what arrives changed, by a search;
/// otherwise how far each has come is all that is taken. Read from
/// memory: drawn each frame.
fn side_arriving(
    shell: &Shell,
    location: &Location,
    order: &Order,
    kept: Option<&SideArriving>,
    keys: &mut crate::list::ArrivingKeys<SideKeying>,
) -> SideArriving {
    use crate::list::arrival_key;
    use crate::views::groups::{Fresh, Placed, RowMap, place_in_group};
    use skwir_core::op::arriving::Arriving;
    let Order { ids, spans } = order;
    let none = || SideArriving {
        made_for: (None, Vec::new()),
        rows: RowMap::new(Arc::clone(spans), ids.len()),
        arriving: Arc::from([]),
    };
    let Some(path) = location.path() else {
        return none();
    };
    let now = std::time::Instant::now();
    let ws = shell.app.workspace.read();
    let Some(pane) = ws.pane(shell.pane) else {
        return none();
    };
    let Some(listing) = pane.kept(location) else {
        return none();
    };
    let shows_hidden = pane.sort.show_hidden;
    let ghosts: Vec<Arriving> = shell
        .app
        .executor
        .arriving_in(&path)
        .into_iter()
        .filter(|a| a.arrival.asked + crate::work::SHOWN_AFTER <= now)
        .filter(|a| listing.find_by_name(&a.arrival.name).is_none())
        .collect();
    let made_for: Vec<usize> = ghosts.iter().map(arrival_key).collect();
    if let Some(kept) = kept
        && kept.made_for.0.as_ref().is_some_and(|o| o.is(order))
        && kept.made_for.1 == made_for
    {
        // Where they were: how far each has come.
        let now: HashMap<usize, &Arriving> = ghosts.iter().map(|a| (arrival_key(a), a)).collect();
        let moved = kept.arriving.iter().any(|mine| {
            now.get(&arrival_key(mine))
                .is_some_and(|new| new.state != mine.state || new.paused != mine.paused)
        });
        if !moved {
            return kept.clone();
        }
        let arriving: Arc<[Arriving]> = kept
            .arriving
            .iter()
            .map(|mine| {
                now.get(&arrival_key(mine))
                    .map_or_else(|| mine.clone(), |new| (*new).clone())
            })
            .collect();
        return SideArriving {
            arriving,
            ..kept.clone()
        };
    }
    let sort = listing.sort_shown(pane.kept_sorting(location));
    let mine: Vec<&Arriving> = ghosts.iter().collect();
    keys.update((sort.stamp(), shows_hidden), &mine, |likes| {
        likes
            .iter()
            .map(|like| {
                (shows_hidden || !like.is_hidden())
                    .then(|| skwir_core::location::Keyed::new(&sort, like))
            })
            .collect()
    });
    let them: Vec<&skwir_core::location::Keyed> = keys.shown().collect();
    let ats = listing.stand(&sort, &them).unwrap_or_default();
    let by_key: HashMap<usize, &Arriving> = ghosts.iter().map(|a| (arrival_key(a), a)).collect();
    // Each in the group it will be in, as the pane places its own: the one
    // where it stands, or one no file is in yet, under its own heading.
    let groups = RowMap::new(Arc::clone(spans), ids.len());
    let mut fresh: Vec<Fresh> = Vec::new();
    let mut placed = Vec::with_capacity(ats.len());
    let mut arriving = Vec::with_capacity(ats.len());
    for ((key, keyed), at) in keys.keyed().zip(ats) {
        if let Some(it) = by_key.get(&key) {
            let (group, in_fresh) =
                place_in_group(&groups, (at, keyed.group()), &mut fresh, |new| {
                    skwir_core::location::fresh_before(sort.spec, new, spans)
                });
            placed.push(Placed {
                at,
                group,
                fresh: in_fresh,
            });
            arriving.push((*it).clone());
        }
    }
    SideArriving {
        made_for: (Some(order.clone()), made_for),
        rows: RowMap::arriving(Arc::clone(spans), ids.len(), &placed, &fresh),
        arriving: arriving.into(),
    }
}

/// The folder or place the cursor of the pane drawn is on: where going into
/// it leads, as Open goes. `None` on a file, or with several selected.
fn folder_under_cursor(shell: &Shell) -> Option<Location> {
    let ws = shell.app.workspace.read();
    let p = ws.pane(shell.pane)?;
    // Several entries selected (a band, Shift, Ctrl), the cursor on a
    // folder among them is no folder to look into: no column of it, as on
    // a file (ADR-160).
    if p.selection.len() > 1 {
        return None;
    }
    let id = p.selection.cursor?;
    if !p.entry(id)?.is_dir() {
        return None;
    }
    p.location_of(id)
        .or_else(|| p.path_of(id).map(Location::from_path))
}

/// The strip of columns follows its end (its right, its left where it is
/// laid out right to left), where the folder shown is, while it is there:
/// a folder opened lands at the end, and the end stays in view as the pane
/// narrows (a preview opened). Scrolled away from it, it stays where it
/// was put. Decided before the strip's prepaint, which clamps the offset to
/// the end, whatever the strip's width now.
fn follow_end(row: ScrollHandle, to_end: Rc<Cell<bool>>) -> impl IntoElement {
    gpui::canvas(
        move |_, window, _| {
            // Where the last frame left it, moved since by the wheel or
            // the bar. Laid out right to left, gpui counts the offset from
            // 0 at the right end up (`sides`).
            let rtl = window.layout_direction().is_rtl();
            let (x, max) = (row.offset().x, row.max_offset().x);
            let at_end = if rtl {
                x >= max - px(0.5)
            } else {
                x <= px(0.5) - max
            };
            if to_end.replace(false) || at_end {
                let end = if rtl { f32::MAX } else { -f32::MAX };
                row.set_offset(point(px(end), px(0.)));
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_0()
}

/// The places above `shown` drawn as columns, farthest first, each with
/// the name of the one on the way down: a folder's parents, or the places
/// of a location's trail (a tag's categories).
fn chain(
    shown: &Location,
    trail: Option<&Trail>,
    above: usize,
) -> Vec<(Location, std::ffi::OsString)> {
    if let Some(base) = shown.path() {
        return folders(&base, above)
            .into_iter()
            .map(|(path, child)| (Location::from_path(path), child))
            .collect();
    }
    let Some(trail) = trail else {
        return Vec::new();
    };
    let crumbs = &trail.crumbs;
    let from = crumbs.len().saturating_sub(above + 1);
    crumbs
        .windows(2)
        .skip(from)
        // The one on the way down by its entry's name, where it is one.
        .map(|pair| {
            let name = pair[1].name.clone().unwrap_or_default();
            (pair[0].location.clone(), name.into())
        })
        .collect()
}

/// The folders above `base` that are shown as columns, `above` at most,
/// farthest first, each with the name of the child on the way down.
fn folders(base: &Path, above: usize) -> Vec<(PathBuf, std::ffi::OsString)> {
    let mut chain = Vec::new();
    let mut cur = base.to_path_buf();
    while let Some(parent) = cur.parent().map(Path::to_path_buf) {
        let child = cur.file_name().map(ToOwned::to_owned).unwrap_or_default();
        chain.push((parent.clone(), child));
        cur = parent;
        if chain.len() >= above {
            break;
        }
    }
    chain.reverse();
    chain
}

impl ColumnsView {
    /// The column of the folder under the cursor follows it: emptied as
    /// the cursor leaves a folder, filled once it has rested on another
    /// (`SETTLE`), when a wake lists it beside the pane's (`kept_locations`).
    /// The folder just `left` going up is there at once: its listing was
    /// kept.
    fn follow_cursor(&mut self, shell: &Shell, left: Option<&Location>, cx: &mut Context<Shell>) {
        let under = folder_under_cursor(shell);
        if under == self.next.under {
            return;
        }
        self.next.under.clone_from(&under);
        self.next.scroll = UniformListScrollHandle::new();
        if under.is_some() && under.as_ref() == left {
            *self.next.shown.borrow_mut() = under;
            self.next.settle = None;
            return;
        }
        *self.next.shown.borrow_mut() = None;
        self.next.settle = under.map(|under| {
            let shown = Rc::clone(&self.next.shown);
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SETTLE).await;
                *shown.borrow_mut() = Some(under);
                let _ = this.update(cx, |_, cx| cx.notify());
            })
        });
    }

    /// The ancestors of `base`, nearest last. Those already shown (going one
    /// level down or up keeps most of them) keep their scroll.
    /// How many folders above the one shown are columns: as many as fit
    /// in the strip as last drawn, `ABOVE` at least.
    fn above(&self) -> usize {
        self.strip.fits().max(ABOVE)
    }

    fn rebuild(&mut self, base: &Location, trail: Option<&Trail>) {
        let mut old: Vec<Ancestor> = std::mem::take(&mut self.ancestors);
        self.made_above = self.above();
        for (location, child) in chain(base, trail, self.made_above) {
            if let Some(i) = old.iter().position(|a| a.location == location) {
                let mut kept = old.swap_remove(i);
                if kept.child != child {
                    kept.child = child;
                    kept.shown_child = false;
                    kept.looked_at = None;
                }
                self.ancestors.push(kept);
                continue;
            }
            self.ancestors.push(Ancestor {
                location,
                child,
                scroll: UniformListScrollHandle::new(),
                shown_child: false,
                looked_at: None,
            });
        }
        self.base = Some(base.clone());
    }
}

/// Which column beside the pane's own.
enum Side {
    /// The `k`th folder above, farthest first: the row on the way down is
    /// marked, and a press goes where a row leads.
    Above(usize),
    /// The folder under the cursor: a press goes into it, the row pressed
    /// selected there, as a click in Finder's next column.
    Next(Location),
}

/// One row of a column beside the pane's, read from its listing as it is
/// drawn.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each says one thing of the entry, as `entry::Look`'s do"
)]
struct SideRow {
    id: EntryId,
    name: std::ffi::OsString,
    label: gpui::SharedString,
    is_dir: bool,
    icon: icons::Found,
    link: icons::Link,
    /// Marked hidden, and drawn paler as hidden, as in the pane
    /// (`entry::HiddenLook`).
    hidden: bool,
    dimmed: bool,
    /// Where it leads, for a place (a tag's), and its tag's color.
    place: Option<(Location, Option<usize>)>,
    /// Its tags, with their colors, as every view draws them
    /// (`tags::entry_tags`).
    tags: Vec<(String, usize)>,
    /// Its rating in half stars: what a screen reader hears with its tags.
    rating: Option<u64>,
    /// What its repository says of it, where it was said (ADR-134).
    vcs: Option<skwir_core::vcs::State>,
    /// Another program writes it still (ADR-135): its pill after its name,
    /// as in the pane's column.
    writing: bool,
    read_progress: Option<skwir_core::reading_progress::ReadProgress>,
}

/// What a screen reader hears of a row beside its name: what marks it, as
/// a row of the pane's column says it, headed as a description is.
fn said(row: &SideRow) -> Option<String> {
    let mut marks: Vec<skwir_core::words::Words> = row
        .writing
        .then(crate::views::entry::writing_said)
        .into_iter()
        .chain((row.hidden || row.dimmed).then(crate::views::entry::hidden_said))
        .chain(crate::tags::said_words(&row.tags, row.rating))
        .collect();
    // Its first mark headed: the words joining them begin with them, an
    // argument, which a heading of those words leaves as it is.
    if let Some(first) = marks.first_mut() {
        *first = first.heading();
    }
    crate::views::entry::marks_said(marks).map(|said| said.say())
}

/// A column beside the pane's, a list box named `title` for assistive
/// technology (`None` while it does not listen), standing as `look` says,
/// as the pane's column does. A band drawn over it shows what it covers;
/// let go, the pane goes there with them selected.
fn side_column(
    view: &ColumnsView,
    side: Side,
    (ids, arriving): (Arc<[EntryId]>, SideArriving),
    pane: skwir_core::workspace::PaneId,
    title: Option<gpui::SharedString>,
    look: Look,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let (location, child, scroll, k) = match side {
        Side::Above(k) => {
            let a = &view.ancestors[k];
            (
                a.location.clone(),
                Some(a.child.clone()),
                a.scroll.clone(),
                k,
            )
        }
        Side::Next(location) => (
            location,
            None,
            view.next.scroll.clone(),
            view.ancestors.len(),
        ),
    };
    let next = child.is_none();
    let path = location.path();
    let ids_of = |name: &'static str| (name, k);
    // What the rows read their listing by, in the closure that draws them.
    let at = location.clone();
    let count = ids.len();
    let SideArriving {
        rows: side_rows,
        arriving: side_arriving,
        ..
    } = arriving;
    // Its headings head its folder's groups: a press goes there, the group
    // selected (`groups::going`).
    let beside = crate::views::groups::Beside {
        pane,
        at: location.clone(),
        ids: Arc::clone(&ids),
    };
    let pinned = side_rows.grouped().then(|| {
        let theme = cx.global::<Theme>().clone();
        crate::views::groups::Pinned {
            rows: side_rows.clone(),
            scale: files_scale(&theme),
            theme,
            ground: look.ground,
            stopped: None,
            anchor: None,
            a11y: look.a11y,
            acts: crate::views::groups::Acts::Beside(beside.clone()),
            shell: cx.weak_entity(),
        }
    });
    // A band over it, which knows its rows and entries as drawn.
    let band = crate::elements::marquee::Marquee {
        pane,
        shell: cx.weak_entity(),
        source: crate::elements::marquee::Source::Rows {
            height: look.height,
            rows: side_rows.clone(),
            beside: (look.room, END),
        },
        count,
        scroll: scroll.0.borrow().base_handle.clone(),
        drag: look.drag.clone(),
        elsewhere: Some((location.clone(), Arc::clone(&ids))),
    };
    let list = uniform_list(
        ids_of(if next { "column-next" } else { "column" }),
        side_rows.len(),
        cx.processor(move |this: &mut Shell, range: Range<usize>, _window, cx| {
            // Its entries among the rows, what arrives among them.
            let held = side_rows.entries_in(range.clone());
            let theme = cx.global::<Theme>().clone();
            let icon_px = u16::try_from(this.row_zoom).unwrap_or(u16::MAX);
            let scale = files_scale(&theme);
            let height = row_height(this.row_zoom, scale);
            // Only the rows drawn are read from the kept listing. An entry
            // gone meanwhile is a blank, as `list::row_elements` keeps one:
            // the rows after it keep their places and their numbers.
            // What its place says of every entry it lists, which they
            // leave out.
            let shown = this.app.tags_shown(&at);
            let rows: Vec<Option<SideRow>> = {
                let ws = this.app.workspace.read();
                let listing = ws.pane(pane).and_then(|p| column_listing(p, &at));
                let p = ws.pane(pane);
                ids[held.clone()]
                    .iter()
                    .map(|id| listing?.get(*id))
                    .map(|e| {
                        e.map(|e| SideRow {
                            id: e.id,
                            label: crate::views::entry::DrawnName::of(e.drawn_name()).into(),
                            name: e.name.clone(),
                            is_dir: e.is_dir(),
                            icon: this.icons.entry_icon(
                                e,
                                || path.as_ref().map(|dir| dir.join(&e.name)),
                                icon_px,
                            ),
                            link: icons::Link::of(e),
                            hidden: this.prefs.hidden_look.marks(e),
                            dimmed: this.prefs.hidden_look.dims(e),
                            place: p.and_then(|p| p.kept_location_of(&at, e.id)).map(|leads| {
                                let tag = e
                                    .metadata
                                    .value(skwir_core::entry::keys::PLACE_TAG)
                                    .and_then(skwir_core::Value::as_str);
                                (leads, tag.map(|tag| this.tag_colors.of(tag)))
                            }),
                            tags: crate::tags::entry_tags(
                                e,
                                &this.tag_colors,
                                &this.tag_pins,
                                &shown,
                            ),
                            rating: e
                                .metadata
                                .value(skwir_core::entry::keys::RATING)
                                .and_then(skwir_core::Value::as_u64),
                            vcs: skwir_core::vcs::State::of(e),
                            writing: crate::views::entry::writing(e),
                            read_progress: path
                                .as_ref()
                                .map(|dir| dir.join(&e.name))
                                .and_then(|p| this.app.reading_progress(&p, e.id.file)),
                        })
                    })
                    .collect()
            };
            // Their tags come with their metadata, asked for what is drawn.
            this.request_hydrate_kept(&at, rows.iter().flatten().map(|row| row.id));
            // While a band is drawn over it, what it covers is what is
            // chosen here, not the folder on the way down: shared with the
            // band, never copied a frame.
            let banded: Option<Arc<std::collections::HashSet<EntryId>>> = this
                .marquee
                .as_ref()
                .filter(|drag| drag.pane == pane)
                .and_then(|drag| drag.elsewhere.as_ref())
                .filter(|band| band.at == at)
                .map(|band| Arc::clone(&band.chosen));
            let a11y = this.a11y;
            let mut out = Vec::with_capacity(rows.len());
            let mut entries = held.zip(rows);
            for drawn in range {
                let (ix, row) = match side_rows.at(drawn) {
                    // Its folder's groups: no chevron, nothing folds here,
                    // and the keys stop on none (another folder's).
                    Some(Row::Heading(n)) => {
                        let span = &side_rows.spans()[n];
                        let heading = crate::views::groups::heading(
                            span,
                            drawn == 0,
                            height,
                            None,
                            scale,
                            &theme,
                            None,
                        )
                        .id(("heading", n));
                        let heading = crate::views::groups::going(
                            heading,
                            span,
                            &beside,
                            cx.weak_entity(),
                            &theme,
                            None,
                        );
                        out.push(crate::views::groups::expose(heading, span, false, a11y));
                        continue;
                    }
                    Some(Row::Fresh(f)) => {
                        out.push(crate::views::groups::fresh_row(
                            side_rows.fresh().get(f),
                            (f, drawn == 0),
                            height,
                            scale,
                            &theme,
                            a11y,
                        ));
                        continue;
                    }
                    None => {
                        out.push(div().id(("row-none", drawn)).h(px(height)));
                        continue;
                    }
                    Some(Row::Arriving(j)) => {
                        out.push(match side_arriving.get(j) {
                            Some(it) => {
                                crate::views::arriving::compact_row(this, it, j, &theme, cx)
                            }
                            None => div().id(("arriving-gone", j)).h(px(height)),
                        });
                        continue;
                    }
                    Some(Row::Entry(ix)) => match entries.next() {
                        Some((i, row)) if i == ix => (ix, row),
                        _ => {
                            out.push(div().id(("row-gone", ix)).h(px(height)));
                            continue;
                        }
                    },
                };
                let Some(row) = row else {
                    out.push(div().id(("row-gone", ix)).h(px(height)));
                    continue;
                };
                let target = path.as_ref().map(|dir| dir.join(&row.name));
                let is_on_path = child.as_ref().is_some_and(|child| row.name == *child);
                let chosen = banded
                    .as_ref()
                    .map_or(is_on_path, |banded| banded.contains(&row.id));
                // Another part holding the keyboard: chosen quietly, in the
                // row's own colors (`keys_shown`, issue #36).
                let quiet = chosen && this.chosen_quietly(pane);
                let on_selection = chosen && !quiet;
                let cut = this.pending.cut && this.pending.holds(row.id.file, &row.name);
                let mark = icons::Marks {
                    mark: icons::Mark::of(
                        row.link,
                        row.place.as_ref().and_then(|(_, color)| *color),
                    ),
                    hidden: row.hidden,
                    // What cut and chosen say comes first, as in the pane.
                    dimmed: row.dimmed && !cut && !chosen,
                    plays: this.plays(&row.name, || target.clone()),
                    vcs: row.vcs,
                };
                let icon = icons::entry_picture(
                    &row.icon,
                    row.is_dir,
                    f32::from(icon_px),
                    mark,
                    on_selection,
                    &theme,
                );
                // Where a press goes: from a column above, where a folder
                // or a place leads. Anything else is selected in its
                // column's folder, gone to as in Finder: into the folder
                // under the cursor, or up to a folder above, so a file
                // pressed there is the pane's and is previewed.
                let leads = match (&row.place, &target) {
                    _ if next => None,
                    (Some((place, _)), _) => Some(serde_json::json!(place.arg())),
                    (None, Some(target)) if row.is_dir => Some(serde_json::json!(
                        skwir_core::os_path::PathArg::from(target.as_path())
                    )),
                    _ => None,
                };
                let press = match leads {
                    Some(leads) => serde_json::json!({ "location": leads, "pane": pane }),
                    None => serde_json::json!({
                        "location": at.arg(),
                        "select": skwir_core::os_path::PathArg::from(Path::new(&row.name)),
                        "pane": pane,
                    }),
                };
                // The folder the pane went into from here is this column's
                // selected option.
                // Known by its entry: what is inside it, by its place in it.
                let mut el = div()
                    .id(crate::elements::known_by("row", row.id))
                    .relative()
                    .role(gpui::Role::ListBoxOption)
                    .when(a11y, |d| {
                        d.aria_label(row.label.clone())
                            .when_some(
                                said(&row),
                                gpui::StatefulInteractiveElement::aria_description,
                            )
                            .aria_selected(is_on_path)
                            .aria_position_in_set(ix)
                    })
                    .h(px(height))
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .when(on_selection, |d| d.chosen(&theme))
                    .when(quiet, |d| d.bg(theme.highlight))
                    .when(!chosen, |d| d.hover(|s| s.bg(theme.hover)))
                    // Cut, it is dimmed here as in the pane's own column.
                    .when(cut, |d| d.opacity(crate::views::list::CUT_OPACITY))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.activate_pane(pane, cx);
                            this.run("navigate", press.clone(), window, cx);
                        }),
                    )
                    .child(icon)
                    // The name takes what it needs, its pill after it, its
                    // tags what they leave, giving way in steps, as in the
                    // pane's column.
                    .child(
                        div()
                            .when(row.tags.is_empty(), gpui::Styled::flex_1)
                            .when(!row.tags.is_empty(), gpui::Styled::flex_initial)
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(crate::elements::clip::clipped(
                                div()
                                    .id(("name", ix))
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis_middle(),
                                row.label.clone(),
                            ))
                            .children(row.writing.then(|| {
                                crate::views::arriving::writing_pill(PillOn::Row, &theme)
                            })),
                    )
                    .when(!row.tags.is_empty(), |d| {
                        d.child(crate::tags::strip(
                            &row.tags,
                            crate::tags::StripOn::Row { selected: chosen },
                            &theme,
                        ))
                    })
                    .when(row.is_dir, |d| {
                        d.child(
                            div()
                                .text_color(theme.text_muted)
                                .child(crate::sides::onward()),
                        )
                    })
                    .when_some(
                        row.read_progress
                            .and_then(skwir_core::reading_progress::ReadProgress::fraction),
                        |d, frac| d.child(crate::views::entry::progress_bar(frac, &theme)),
                    );
                // A tag dropped on it is its own: these are not the
                // pane's entries, so never its selection.
                if let Some(target) = &target
                    && row.place.is_none()
                {
                    el = dnd::takes_gift_for(
                        el,
                        skwir_core::op::EntryRef::new(row.id.file, target.clone()),
                        cx,
                    );
                }
                match (row.place, target) {
                    (Some((place, _)), _) => el = dnd::droppable_place(el, place, cx),
                    (None, Some(target)) if row.is_dir => {
                        el = dnd::droppable_dir(el, target, cx);
                    }
                    _ => {}
                }
                out.push(el);
            }
            let app = Arc::clone(&this.app);
            this.icons.request(&app);
            out
        }),
    )
    .track_scroll(&scroll)
    .when_some(pinned, gpui::UniformList::with_decoration)
    .pad_start(px(look.room))
    // Its scroll bar's gutter at the end, as much room as at the start.
    .pad_end(px(END))
    .size_full();
    let mut col = div()
        .id(ids_of(if next { "colwrap-next" } else { "colwrap" }))
        .role(gpui::Role::ListBox)
        .when_some(title, |d, title| {
            d.aria_label(title).aria_size_of_set(count)
        })
        .relative()
        .size_full()
        // Another folder than the pane's, so neither its selection's menu
        // nor the folder shown's: a right press on a row, the room beside
        // them or below them opens nothing. A drop there lands in this
        // column's folder.
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|_, _, _, cx| cx.stop_propagation()),
        )
        .child(list)
        .child(band)
        .child(
            crate::elements::scrollbar::vertical(
                ids_of(if next {
                    "column-scrollbar-next"
                } else {
                    "column-scrollbar"
                }),
                crate::elements::scrollbar::Scrolls::Offset(scroll.0.borrow().base_handle.clone()),
            )
            .across(view.row.clone())
            .off_end(crate::elements::strip::DIVIDER + 1.),
        );
    col = match location.path() {
        Some(dir) => dnd::droppable_dir(col, dir, cx),
        None => dnd::droppable_place(col, location, cx),
    };
    col.into_any_element()
}

impl PaneView for ColumnsView {
    fn zooms(&self) -> crate::view::Zooms {
        crate::view::Zooms::Rows
    }

    fn icon_sizes(&self, shell: &Shell) -> Option<(u16, f32)> {
        let side = u16::try_from(shell.row_zoom).unwrap_or(u16::MAX);
        Some((side, f32::from(side)))
    }

    fn id(&self) -> &'static str {
        crate::view::COLUMNS
    }

    /// The folder shown's column draws its groups' headings, a folded
    /// group's the way back to its files (ADR-131, 2).
    fn draws_headings(&self) -> bool {
        true
    }

    fn render(
        &mut self,
        shell: &mut Shell,
        _window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> AnyElement {
        let theme = cx.global::<Theme>().clone();
        let pane = shell.pane;
        // How every column stands: the list's room at the start of its rows
        // (issue #26), its scroll bar's gutter at their end (ADR-160).
        let scale = files_scale(&theme);
        let look = Look {
            room: crate::views::list::margins(shell).0,
            height: row_height(shell.row_zoom, scale),
            drag: shell.marquee.clone(),
            ground: theme.files_ground(shell.lowered()),
            a11y: shell.a11y,
        };
        let room = look.room;
        // While the files of the folder left are drawn (ADR-163), the
        // columns are those they were drawn in, the folder under the cursor
        // beside them, until the window changes as one.
        let holding = shell.ui().list.holding();
        let base = if holding {
            shell.ui().list.drawn_at().cloned()
        } else {
            let ws = shell.app.workspace.read();
            ws.pane(pane).and_then(|p| p.location().cloned())
        };
        let mut left = None;
        // More columns fit, or fewer: the folders above, again.
        if base == self.base
            && self.made_above != self.above()
            && let Some(b) = base.clone()
        {
            let trail = shell.ui().place.trail.clone();
            self.rebuild(&b, trail.as_ref());
        }
        if base != self.base {
            left = self.base.take();
            if let Some(b) = &base {
                let trail = shell.ui().place.trail.clone();
                self.rebuild(b, trail.as_ref());
            } else {
                self.ancestors.clear();
                self.base = None;
            }
            self.to_end.set(true);
        }
        if !holding {
            self.follow_cursor(shell, left.as_ref(), cx);
        }
        // Each column's order and groups, from the kept listing; the child
        // on the way down, once listed, is scrolled into view once, as a row
        // among its column's (below).
        let orders: Vec<(Order, Option<usize>)> = {
            let ws = shell.app.workspace.read();
            let pane = ws.pane(shell.pane);
            self.ancestors
                .iter_mut()
                .map(|a| {
                    let Some(listing) = pane.and_then(|p| p.kept(&a.location)) else {
                        return (Order::default(), None);
                    };
                    let order = column_order(pane, &a.location);
                    // Looked for again only when its names change: every
                    // batch of metadata moved the listing's version. Not
                    // while it is held back, which shows nothing yet.
                    let mut child = None;
                    if !a.shown_child
                        && !listing.is_held()
                        && a.looked_at != Some(listing.names_version())
                    {
                        a.looked_at = Some(listing.names_version());
                        // Found by its name, then its place in the order.
                        child = listing
                            .find_by_name(&a.child)
                            .and_then(|e| order.ids.iter().position(|id| *id == e.id));
                        a.shown_child = child.is_some();
                    }
                    (order, child)
                })
                .collect()
        };

        // The column of the folder under the cursor, once listed beside.
        let next = self.next.shown.borrow().clone().map(|next| {
            let order = column_order(shell.app.workspace.read().pane(pane), &next);
            (next, order)
        });

        // The columns from the pane's left, as many whole ones as fit, the
        // last taking the rest (`strip`, ADR-160); more than fit, they
        // scroll sideways and follow their end (`follow_end`).
        let mut columns: Vec<AnyElement> = Vec::new();
        // While a divider of this pane's is dragged, its column holds its
        // start; let go, the strip goes back to its end.
        let anchor = shell
            .columns_resizing
            .filter(|(at, _)| *at == pane && cx.has_active_drag())
            .map(|(_, back)| back);
        if self.anchored && anchor.is_none() {
            self.to_end.set(true);
        }
        self.anchored = anchor.is_some();
        // Each column a list box named by its folder, for assistive
        // technology alone.
        let title = |location: &Location| {
            shell
                .a11y
                .then(|| gpui::SharedString::from(shell.app.location_title(location).say()))
        };
        // The columns beside it drawn this frame: what arrives in those
        // gone is let go of.
        let mut drawn_sides: Vec<Location> = Vec::new();
        for (k, (order, child)) in orders.into_iter().enumerate() {
            let location = self.ancestors[k].location.clone();
            let named = title(&location);
            let arriving = side_arriving(
                shell,
                &location,
                &order,
                self.side_arriving.get(&location),
                self.side_keys.entry(location.clone()).or_default(),
            );
            // The child on the way down, among the rows its column draws.
            if let Some(ix) = child {
                self.ancestors[k]
                    .scroll
                    .scroll_to_item(arriving.rows.row_of(ix), ScrollStrategy::Center);
            }
            drawn_sides.push(location.clone());
            self.side_arriving.insert(location, arriving.clone());
            columns.push(side_column(
                self,
                Side::Above(k),
                (order.ids, arriving),
                pane,
                named,
                look.clone(),
                cx,
            ));
        }
        let count = shell.ui().list.sorted.len();
        // The folder shown's rows as the pane has them: its entries, its
        // groups' headings among them, and what arrives where it will land
        // (ADR-135), drawn and scrolled as the list's are.
        let rows = shell.ui().list.rows.clone();
        let (kept, reveal) = self.last.before(shell, &rows, look.height, cx);
        let band_rows = rows.clone();
        let last = self
            .last
            .list("column-last", shell, &rows, (true, false), cx)
            // The folder's own room before its rows, however full it is: a
            // band begins there, a right press opens its menu, a drop lands
            // in it. At their end, its scroll bar's gutter.
            .pad_start(px(room))
            .pad_end(px(END))
            .size_full();
        // A band over the folder shown's column, begun before its rows or
        // under them, as in the list.
        let band = crate::elements::marquee::Marquee {
            pane,
            shell: cx.weak_entity(),
            source: crate::elements::marquee::Source::Rows {
                height: look.height,
                rows: band_rows,
                beside: (room, END),
            },
            count,
            scroll: self.last.scroll.0.borrow().base_handle.clone(),
            drag: shell.marquee.clone(),
            elsewhere: None,
        };
        let mut last_col = div()
            .id("column-last-wrap")
            .role(gpui::Role::ListBox)
            .aria_multiselectable()
            .when(shell.a11y, |d| {
                d.aria_label(shell.ui().place.title.say())
                    .aria_size_of_set(count)
            })
            .relative()
            .size_full()
            // Before the list: it scrolls as these ask, in this frame.
            .child(kept)
            .children(reveal)
            .child(last)
            .child(band)
            .child(
                crate::elements::scrollbar::vertical(
                    ("column-scrollbar-last", pane.0 as usize),
                    crate::elements::scrollbar::Scrolls::Offset(
                        self.last.scroll.0.borrow().base_handle.clone(),
                    ),
                )
                .across(self.row.clone())
                .off_end(crate::elements::strip::DIVIDER + 1.),
            );
        match base.as_ref().map(|b| (b.path(), b)) {
            Some((Some(dir), _)) => last_col = dnd::droppable_dir(last_col, dir, cx),
            Some((None, place)) => last_col = dnd::droppable_place(last_col, place.clone(), cx),
            None => {}
        }
        columns.push(last_col.into_any_element());
        // There while a folder is under the cursor, alone selected, empty
        // while the cursor rests on it, so no column shifts as it moves on;
        // on a file, on nothing, or with several selected, the folder
        // shown's column takes its room (ADR-160).
        let has_next = self.next.under.is_some();
        columns.extend(has_next.then(|| match next {
            Some((next, order)) => {
                let named = title(&next);
                let arriving = side_arriving(
                    shell,
                    &next,
                    &order,
                    self.side_arriving.get(&next),
                    self.side_keys.entry(next.clone()).or_default(),
                );
                drawn_sides.push(next.clone());
                self.side_arriving.insert(next.clone(), arriving.clone());
                side_column(
                    self,
                    Side::Next(next),
                    (order.ids, arriving),
                    pane,
                    named,
                    look.clone(),
                    cx,
                )
            }
            None => div().size_full().into_any_element(),
        }));
        // A divider for every column but the last, its right edge, the strip
        // placing those inside it. They stop where a column still stands on
        // each side of the folder shown's (`math::widest`, as the strip was
        // last drawn, never under the width the view ships with).
        let widest =
            crate::elements::strip::math::widest(scale.at_100(self.strip.view())).max(COLUMN_W);
        let above = self.ancestors.len();
        let dividers = (0..columns.len())
            .map(|i| {
                // Counted back from the folder shown's: the folders above
                // one width, it `PANE`, before the column of the next.
                let sized = match above.checked_sub(i) {
                    Some(0) => has_next.then_some((0, crate::elements::strip::math::PANE)),
                    Some(back) => Some((back, 1.)),
                    None => None,
                };
                sized.map(|sized| divider(pane, sized, widest, cx))
            })
            .collect();
        let columns = crate::elements::strip::strip(
            ("columns", pane.0 as usize),
            columns,
            scale.f(shell.columns_width),
            has_next,
            &self.strip,
        )
        .least(scale.f(COLUMN_W))
        .lines(theme.border)
        .anchor(anchor)
        .dividers(dividers)
        .track_scroll(&self.row)
        .size_full();
        let drawn_sides: std::collections::HashSet<Location> = drawn_sides.into_iter().collect();
        self.side_arriving.retain(|at, _| drawn_sides.contains(at));
        self.side_keys.retain(|at, _| drawn_sides.contains(at));
        div()
            .relative()
            .size_full()
            // Before the strip, which it moves.
            .child(follow_end(self.row.clone(), Rc::clone(&self.to_end)))
            .child(columns)
            .child(crate::elements::scrollbar::horizontal(
                ("columns-bar", pane.0 as usize),
                self.row.clone(),
            ))
            // Ctrl and the wheel size the rows, over any column.
            .child(zoom_wheel::overlay(Zoomed::View(pane), cx))
            .into_any_element()
    }

    fn scroll_to(&mut self, ix: usize) {
        self.last.scroll_to(ix);
    }

    fn scroll_to_middle(&mut self, ix: usize) {
        self.last.scroll_to_middle(ix);
    }

    fn reveal_among(&mut self, among: crate::view::Among, _: &crate::list::ListState) {
        self.last.reveal_among(among);
    }

    /// The folder shown's column, as the list keeps it: a tab shown again
    /// is scrolled there as it was left.
    fn scroll_anchor(&self) -> Option<(usize, f32)> {
        self.last.scroll_anchor()
    }

    fn restore_anchor(&mut self, anchor: (usize, f32)) {
        self.last.restore_anchor(anchor);
    }

    /// Gone into the folder under the cursor (Right, a double click,
    /// Open): its first entry, once listed, unless something chose first
    /// (a row pressed in that column, an arrow, a name revealed).
    fn lands(&mut self, pane: &skwir_core::workspace::Pane) -> Option<skwir_core::EntryId> {
        let shown = pane.location();
        if shown != self.arrived.as_ref() {
            self.land = shown
                .filter(|shown| self.next.under.as_ref() == Some(*shown))
                .cloned();
            self.arrived = shown.cloned();
        }
        self.land.as_ref()?;
        if pane.selection.cursor.is_some() {
            self.land = None;
            return None;
        }
        if !pane.listing.is_complete() {
            return None;
        }
        self.land = None;
        pane.order().first().copied()
    }

    fn kept_locations(&self, shown: Option<&Location>, trail: Option<&Trail>) -> Vec<Location> {
        let Some(shown) = shown else {
            return Vec::new();
        };
        let mut kept: Vec<Location> = chain(shown, trail, self.above())
            .into_iter()
            .map(|(location, _)| location)
            .collect();
        // The folder under the cursor, never the one shown: the pane has
        // just gone into it, and adopted its listing.
        if let Some(next) = self.next.shown.borrow().as_ref()
            && next != shown
            && !kept.contains(next)
        {
            kept.push(next.clone());
        }
        // Just gone up a folder (the view has not drawn since): the one
        // left, which `up` puts the cursor on, keeps its listing for the
        // column of the folder under the cursor.
        if let Some(left) = self.base.as_ref().filter(|left| {
            left.path()
                .and_then(|path| path.parent().map(Location::from_path))
                .as_ref()
                == Some(shown)
        }) && !kept.contains(left)
        {
            kept.push(left.clone());
        }
        kept
    }

    fn nav_delta(&self, nav: Nav, shell: &Shell) -> Option<isize> {
        crate::views::list::PaneRows::nav_delta(nav, shell)
    }

    /// Grouped, the plain arrows stop on the folder shown's headings
    /// (ADR-131, 1), Left folding the one they are on and Right opening
    /// it, as in the list and the grid; otherwise Left goes up and Right
    /// into the folder under the cursor.
    fn nav(
        &mut self,
        nav: Nav,
        step: crate::list::Step,
        shell: &mut Shell,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> bool {
        if step == Step::Select
            && let Some(handled) = self.last.heading_nav(nav, shell, window, cx)
        {
            return handled;
        }
        match nav {
            Nav::Left => {
                shell.run("up", serde_json::json!({}), window, cx);
                true
            }
            // Into the folder under the cursor, as yazi's `l` and Finder's
            // Right: a file is not opened (Enter opens).
            Nav::Right => {
                if let Some(folder) = folder_under_cursor(shell) {
                    let pane = shell.pane;
                    shell.run(
                        "navigate",
                        serde_json::json!({ "location": folder.arg(), "pane": pane }),
                        window,
                        cx,
                    );
                }
                true
            }
            _ => false,
        }
    }

    fn reset(&mut self) {
        self.last.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::location::Crumb;

    #[test]
    fn a_trail_is_walked_in_columns_and_a_folder_by_its_parents() {
        let crumb = |name: &str, rest: &str| Crumb::entry(name, Location::new("tags", rest));
        let trail = Trail {
            base: Some("/home/someone".into()),
            crumbs: vec![
                crumb("Tags", "/"),
                crumb("Places", "/Places"),
                crumb("France", "/Places/France"),
                crumb("Paris", "/Places/France/Paris"),
                crumb("Old town", "/Places/France/Paris/Old town"),
            ],
            filters: Vec::new(),
            toggles: Vec::new(),
            holds_places: true,
            one_folder: false,
            matches: false,
        };
        let shown = trail.crumbs[4].location.clone();
        let columns: Vec<(String, String)> = chain(&shown, Some(&trail), ABOVE)
            .into_iter()
            .map(|(l, child)| (l.rest, child.to_string_lossy().into_owned()))
            .collect();
        assert_eq!(
            columns,
            [
                ("/Places".to_owned(), "France".to_owned()),
                ("/Places/France".to_owned(), "Paris".to_owned()),
                ("/Places/France/Paris".to_owned(), "Old town".to_owned()),
            ],
            "the nearest places, each with the one on the way down"
        );
        assert!(
            chain(&shown, None, ABOVE).is_empty(),
            "no trail, no columns"
        );
        let folder = Location::from_path("/a/b/c");
        let parents: Vec<Location> = chain(&folder, None, ABOVE)
            .into_iter()
            .map(|(l, _)| l)
            .collect();
        assert_eq!(
            parents,
            [
                Location::from_path("/"),
                Location::from_path("/a"),
                Location::from_path("/a/b")
            ]
        );
    }

    /// A column's order, not grouped, is the same from frame to frame
    /// while its listing does not move, its (empty) groups included: what
    /// arrives there is placed once, not at each frame (`side_arriving`).
    /// Once the listing moves, another.
    #[test]
    fn a_column_s_order_stands_while_its_listing_does() {
        use skwir_core::entry::{Entry, EntryKind};
        use skwir_core::location::{Listing, ListingEvent, SortSpec};
        let entry = |ino: u64, name: &str| {
            let id = EntryId {
                file: skwir_core::FileId::new(1, ino),
                at: 0,
            };
            Entry::new(id, name, EntryKind::File)
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            entry(1, "b.txt"),
            entry(2, "a.txt"),
        ]));
        listing.apply(ListingEvent::Complete);
        let order = |listing: &Listing| Order {
            ids: listing.order_shown(SortSpec::default()),
            spans: listing.spans_shown(SortSpec::default()),
        };
        let first = order(&listing);
        assert!(first.spans.is_empty(), "not grouped");
        assert!(
            order(&listing).is(&first),
            "the same order, the same groups"
        );
        listing.apply(ListingEvent::Added(vec![entry(3, "c.txt")]));
        assert!(!order(&listing).is(&first), "another once it moved");
    }

    /// A row of a column beside the pane's says what marks it as a row of
    /// the pane's column does: written still, then its tags.
    #[test]
    fn a_row_beside_says_it_is_being_written() {
        let row = |writing: bool, tags: Vec<(String, usize)>| SideRow {
            id: EntryId {
                file: skwir_core::FileId::new(1, 1),
                at: 0,
            },
            name: "download.part".into(),
            label: "download.part".into(),
            is_dir: false,
            icon: icons::Found::Lacks,
            link: icons::Link::None,
            hidden: false,
            dimmed: false,
            place: None,
            tags,
            rating: None,
            vcs: None,
            writing,
            read_progress: None,
        };
        assert_eq!(said(&row(false, Vec::new())), None);
        assert_eq!(
            said(&row(false, vec![("work".into(), 0)])).as_deref(),
            Some("Tagged \u{2068}work\u{2069}"),
            "as its tags alone were said"
        );
        assert_eq!(
            said(&row(true, vec![("work".into(), 0)])).as_deref(),
            Some("Being written and tagged \u{2068}work\u{2069}")
        );
    }

    /// Gone into the folder under the cursor, the view lands on its first
    /// entry once listed, found in the window's sync (`PaneView::lands`,
    /// ADR-163): once, and not where the pane went elsewhere, nor where
    /// something was selected first (a name revealed).
    #[test]
    fn it_lands_on_the_first_entry_of_the_folder_gone_into() {
        use skwir_core::{App, app::AppConfig};
        let tmp = tempfile::tempdir().unwrap();
        let parent = tmp.path().join("l'été");
        let child = parent.join("a folder");
        std::fs::create_dir_all(&child).unwrap();
        for name in ["b two.txt", "a one.txt"] {
            std::fs::write(child.join(name), b"x").unwrap();
        }
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        let pane = app.workspace.read().active_id();
        let go = |to: &std::path::Path| {
            app.navigate(pane, &Location::from_path(to)).unwrap();
            assert!(app.pump_until_complete(pane, std::time::Duration::from_secs(10)));
        };
        let lands = |view: &mut ColumnsView| {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            view.lands(p).map(|id| p.entry(id).unwrap().name.clone())
        };
        let mut view = ColumnsView::default();
        go(&parent);
        assert_eq!(lands(&mut view), None);
        view.next.under = Some(Location::from_path(&child));
        go(&child);
        assert_eq!(lands(&mut view).as_deref(), Some("a one.txt".as_ref()));
        assert_eq!(lands(&mut view), None, "once");
        go(&parent);
        assert_eq!(lands(&mut view), None, "gone elsewhere");
        app.navigate(pane, &Location::from_path(&child)).unwrap();
        app.reveal(pane, "b two.txt".into());
        assert!(app.pump_until_complete(pane, std::time::Duration::from_secs(10)));
        assert_eq!(lands(&mut view), None, "a name revealed chose first");
    }
}
