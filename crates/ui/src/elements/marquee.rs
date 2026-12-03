//! Rubber-band selection: press on the empty part of a view and drag a
//! rectangle over the entries to select.
//!
//! The element sits over a view's scroll area and owns no layout. It knows
//! its bounds where they are real (prepaint), reads the view's scroll offset
//! and tile slots when it paints (after the view's own prepaint, so they are
//! this frame's), turns pointer positions into content coordinates, and asks
//! pure geometry which entries a rectangle covers. The drag itself lives in the shell,
//! anchored in content coordinates, so it survives re-renders and scrolling.
//!
//! A band may also be drawn over another folder than the pane's: a column
//! of the columns view beside the folder shown (`Marquee::elsewhere`). It
//! selects nothing while drawn, only shows what it covers there
//! (`Elsewhere::chosen`); let go, the pane goes to that folder with them
//! selected.

use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId,
    IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, ScrollHandle, Style, WeakEntity, Window, point, px, relative,
};

use std::collections::HashSet;
use std::sync::Arc;

use skwir_core::workspace::PaneId;
use skwir_core::{EntryId, Location};

use crate::elements::uniform_grid::UniformGridScrollHandle;
use crate::elements::uniform_grid::math::Slots;
use crate::shell::Shell;
use crate::theme::Theme;
use crate::views::groups::{Row, RowMap, Tile};

/// Where a view puts its entries, in content coordinates (origin at the top
/// left of the scrolled content).
#[derive(Clone, Debug)]
pub enum Geometry {
    /// Rows of one height, its groups' headings among them (`RowMap`),
    /// held `across` from one x to the other: the room beside them is
    /// the folder's background (`views::list::margins`), where a band
    /// begins however full the folder.
    Rows {
        height: f32,
        rows: RowMap,
        across: (f32, f32),
    },
    /// A grid's tiles, placed from `origin` (the grid's border and
    /// padding), each an entry or what arrives (`rows`). The gutters
    /// between them are empty: a band can begin there, but not under the
    /// heading pinned at the top, between `pinned`'s two heights.
    Cells {
        slots: Slots,
        origin: (f32, f32),
        rows: RowMap,
        pinned: Option<(f32, f32)>,
    },
}

impl Geometry {
    /// The entry under a point, if any. Rows are held across their width
    /// alone; the room beside them, the space after the last entry, and
    /// beside the last column, is empty, and so is a heading, which is no
    /// entry.
    pub fn item_at(&self, x: f32, y: f32, count: usize) -> Option<usize> {
        if x < 0. || y < 0. {
            return None;
        }
        let index = match self {
            Geometry::Rows {
                height,
                rows,
                across,
            } => match rows.at((y / *height) as usize)? {
                _ if x < across.0 || x >= across.1 => return None,
                Row::Entry(index) => index,
                Row::Heading(_) | Row::Fresh(_) | Row::Arriving(_) => return None,
            },
            Geometry::Cells {
                slots,
                origin,
                rows,
                ..
            } => match rows.at_tile(slots.tile_at(x - origin.0, y - origin.1)?)? {
                Tile::Entry(index) => index,
                Tile::Arriving(_) => return None,
            },
        };
        (index < count).then_some(index)
    }

    /// Whether a point is on something drawn, where a band does not begin:
    /// an entry, or a group's heading.
    pub fn hits(&self, x: f32, y: f32, count: usize) -> bool {
        match self {
            Geometry::Rows {
                height,
                rows,
                across,
            } if y >= 0. => {
                (across.0..across.1).contains(&x) && rows.at((y / *height) as usize).is_some()
            }
            Geometry::Cells {
                slots,
                origin,
                pinned,
                ..
            } if slots.heading_at(y - origin.1).is_some()
                || pinned.is_some_and(|(top, bottom)| (top..bottom).contains(&(y - origin.1))) =>
            {
                true
            }
            // What arrives answers its own press: no band begins on it.
            Geometry::Cells {
                slots,
                origin,
                rows,
                ..
            } if slots
                .tile_at(x - origin.0, y - origin.1)
                .and_then(|tile| rows.at_tile(tile))
                .is_some_and(|tile| matches!(tile, Tile::Arriving(_))) =>
            {
                true
            }
            _ => self.item_at(x, y, count).is_some(),
        }
    }

    /// Entries a rectangle touches, given by two opposite corners.
    pub fn covered(&self, a: (f32, f32), b: (f32, f32), count: usize) -> Vec<usize> {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1).max(0.), a.1.max(b.1));
        if count == 0 || y1 < 0. {
            return Vec::new();
        }
        match self {
            // The entries among the rows touched, once the band reaches
            // them from the room beside them: never a heading.
            Geometry::Rows { across, .. } if x1 < across.0 || x0 >= across.1 => Vec::new(),
            Geometry::Rows { height, rows, .. } => rows
                .entries_in((y0 / height) as usize..(y1 / height) as usize + 1)
                .filter(|index| *index < count)
                .collect(),
            // The entries among the tiles touched: never what arrives.
            Geometry::Cells {
                slots,
                origin,
                rows,
                ..
            } => slots
                .covered(
                    (x0 - origin.0, x1 - origin.0),
                    (y0 - origin.1, y1 - origin.1),
                )
                .into_iter()
                .filter_map(|tile| match rows.at_tile(tile)? {
                    Tile::Entry(index) => Some(index),
                    Tile::Arriving(_) => None,
                })
                .filter(|index| *index < count)
                .collect(),
        }
    }
}

/// A drag in progress, kept by the shell.
#[derive(Clone, Debug)]
pub struct Drag {
    pub pane: PaneId,
    /// Where it began, in content coordinates: scrolling extends the band.
    pub start: (f32, f32),
    /// The pointer now, in window coordinates.
    pub current: Point<Pixels>,
    /// What the last move selected, to skip moves that change nothing.
    pub covered: Vec<usize>,
    /// Entries selected before the drag, kept when it began with Ctrl/Shift,
    /// in the selection's order: the release settles them first.
    pub kept: Vec<EntryId>,
    /// `kept`, to tell one at once.
    pub keeps: HashSet<EntryId>,
    /// What the band has selected beside `kept`, as last sent; `None`
    /// before its first move.
    pub sent: Option<HashSet<EntryId>>,
    /// Drawn over another folder than the pane's (a column beside the
    /// folder shown): what it covers there, none of it selected yet.
    pub elsewhere: Option<Elsewhere>,
}

/// A band over another folder than the pane's: the folder, its entries in
/// the order its column shows them, and those the band covers now. Let go,
/// the pane goes there with them selected (`Shell::marquee_end`).
#[derive(Clone, Debug)]
pub struct Elsewhere {
    pub at: Location,
    pub ids: Arc<[EntryId]>,
    pub chosen: HashSet<EntryId>,
}

/// What a band covering `covered` (in the order shown) changes in the
/// selection since it `sent` what it covered before, `keeps` selected
/// beside it: what it newly covers, in the order shown, and what it no
/// longer covers, never one kept. `sent` becomes what it covers now. The
/// cursor goes to the last entry covered, as a band replacing the whole
/// selection put it there: that entry ends what is added even when it was
/// selected already, which adds nothing.
pub(crate) fn band_change(
    keeps: &HashSet<EntryId>,
    sent: &mut HashSet<EntryId>,
    covered: &[EntryId],
) -> (Vec<EntryId>, Vec<EntryId>) {
    let now: HashSet<EntryId> = covered
        .iter()
        .copied()
        .filter(|id| !keeps.contains(id))
        .collect();
    let mut added: Vec<EntryId> = covered
        .iter()
        .copied()
        .filter(|id| now.contains(id) && !sent.contains(id))
        .collect();
    if let Some(&last) = covered.last()
        && added.last() != Some(&last)
    {
        added.push(last);
    }
    let removed: Vec<EntryId> = sent.difference(&now).copied().collect();
    *sent = now;
    (added, removed)
}

/// Where a view's entries are, read when the marquee paints: after the
/// view's own prepaint, so the scroll offset and the grid's slots are this
/// frame's, never the last one's.
pub enum Source {
    /// Rows of one `height`, with `beside` them the room at their start
    /// and at their end (`views::list::margins`).
    Rows {
        height: f32,
        rows: RowMap,
        beside: (f32, f32),
    },
    Grid(UniformGridScrollHandle, RowMap),
}

impl Source {
    /// Where the entries are in the view `width` wide.
    fn geometry(&self, width: f32) -> Geometry {
        match self {
            Source::Rows {
                height,
                rows,
                beside: (start, end),
            } => Geometry::Rows {
                height: *height,
                rows: rows.clone(),
                // Mirrored, the start is at the right (`sides`).
                across: if crate::sides::rtl() {
                    (*end, width - start)
                } else {
                    (*start, width - end)
                },
            },
            Source::Grid(grid, rows) => {
                let slots = grid.slots();
                // The heading pinned at the top, in this frame's place.
                let offset = f32::from(grid.0.borrow().base_handle.offset().y);
                let pinned = slots
                    .pinned_at(offset)
                    .map(|(_, top)| (top, top + slots.heading_height()));
                Geometry::Cells {
                    origin: grid.origin(),
                    rows: rows.clone(),
                    pinned,
                    slots,
                }
            }
        }
    }
}

pub struct Marquee {
    pub pane: PaneId,
    pub shell: WeakEntity<Shell>,
    pub source: Source,
    pub count: usize,
    /// The handle the view scrolls with.
    pub scroll: ScrollHandle,
    pub drag: Option<Drag>,
    /// Over another folder than the pane's: that folder, and its entries
    /// in the order shown, which `count` counts. `None`: the pane's own.
    pub elsewhere: Option<(Location, Arc<[EntryId]>)>,
}

impl Marquee {
    /// Whether `drag` is this band's: in its pane, over its folder.
    fn holds(&self, drag: &Drag) -> bool {
        drag.pane == self.pane
            && drag.elsewhere.as_ref().map(|e| &e.at) == self.elsewhere.as_ref().map(|(at, _)| at)
    }
}

impl IntoElement for Marquee {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for Marquee {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style {
            position: gpui::Position::Absolute,
            ..Style::default()
        };
        style.inset.top = px(0.).into();
        style.inset.left = px(0.).into();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        _: &mut App,
    ) -> Hitbox {
        // A plain hitbox: it blocks nothing below, and tells us whether a
        // menu or dialog above covers the pointer.
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Painted after the view laid itself out and scrolled: current.
        let (geometry, count, offset, pane) = (
            self.source.geometry(f32::from(bounds.size.width)),
            self.count,
            self.scroll.offset(),
            self.pane,
        );
        let to_content = move |position: Point<Pixels>| {
            (
                f32::from(position.x - bounds.origin.x - offset.x),
                f32::from(position.y - bounds.origin.y - offset.y),
            )
        };
        if let Some(drag) = self.drag.as_ref().filter(|drag| self.holds(drag)) {
            let start = point(
                bounds.origin.x + offset.x + px(drag.start.0),
                bounds.origin.y + offset.y + px(drag.start.1),
            );
            let band = Bounds::from_corners(
                point(start.x.min(drag.current.x), start.y.min(drag.current.y)),
                point(start.x.max(drag.current.x), start.y.max(drag.current.y)),
            )
            .intersect(&bounds);
            if band.size.width > px(3.) || band.size.height > px(3.) {
                let theme = cx.global::<Theme>();
                window.paint_quad(gpui::quad(
                    band,
                    px(2.),
                    theme.band,
                    px(1.),
                    theme.band_edge,
                    gpui::BorderStyle::default(),
                ));
            }
        }

        let shell = self.shell.clone();
        let hitbox = hitbox.clone();
        let pressed = geometry.clone();
        let elsewhere = self.elsewhere.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if !phase.bubble() || event.button != MouseButton::Left || !hitbox.is_hovered(window) {
                return;
            }
            let (x, y) = to_content(event.position);
            if pressed.hits(x, y, count) {
                return;
            }
            let keep = crate::keymap::secondary(&event.modifiers) || event.modifiers.shift;
            shell
                .update(cx, |shell, cx| match &elsewhere {
                    // Another folder's: what is selected in the pane's is
                    // not kept, whatever the keys held.
                    Some((at, ids)) => shell.marquee_begin_elsewhere(
                        pane,
                        (at.clone(), Arc::clone(ids)),
                        (x, y),
                        event.position,
                        window,
                        cx,
                    ),
                    None => shell.marquee_begin(pane, (x, y), event.position, keep, window, cx),
                })
                .ok();
        });
        // Registered every frame, not only while a drag is known: a quick
        // click presses and releases before the repaint that would register
        // them, and a band must never outlive its button.
        let shell = self.shell.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase.bubble() && event.button == MouseButton::Left {
                shell
                    .update(cx, |shell, cx| shell.marquee_end(window, cx))
                    .ok();
            }
        });
        let Some(start) = self
            .drag
            .as_ref()
            .filter(|drag| self.holds(drag))
            .map(|drag| drag.start)
        else {
            return;
        };
        let shell = self.shell.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if !phase.bubble() {
                return;
            }
            // The release can be missed (it may land outside the window).
            if event.pressed_button != Some(MouseButton::Left) {
                shell
                    .update(cx, |shell, cx| shell.marquee_end(window, cx))
                    .ok();
                return;
            }
            let covered = geometry.covered(start, to_content(event.position), count);
            shell
                .update(cx, |shell, cx| {
                    shell.marquee_move(event.position, covered, window, cx);
                })
                .ok();
        });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use skwir_core::{EntryId, FileId};

    use super::{Geometry, Slots, band_change};
    use crate::elements::uniform_grid::math::Columns;
    use crate::views::groups::RowMap;

    /// Rows held from 12 to 976 px in a view 1000 px wide: the room beside
    /// them is the folder's (issue #26).
    const ACROSS: (f32, f32) = (12., 976.);

    #[test]
    fn rows_are_hit_across_their_width_and_the_space_below_is_empty() {
        let rows = Geometry::Rows {
            height: 26.,
            rows: RowMap::flat(10),
            across: ACROSS,
        };
        assert_eq!(rows.item_at(900., 30., 3), Some(1));
        assert_eq!(rows.item_at(10., 26. * 3. + 1., 3), None);
        assert_eq!(rows.covered((5., 100.), (400., 20.), 10), [0, 1, 2, 3]);
        assert_eq!(
            rows.covered((20., 60.), (24., 9000.), 4),
            [2, 3],
            "clamped to the entries"
        );
        assert!(rows.covered((0., 0.), (10., 10.), 0).is_empty());
    }

    /// Grouped, a heading is a row the band passes over and a press on it
    /// begins none: rows 0 heading, 1 and 2 entries 0 and 1, 3 heading,
    /// 4 and 5 entries 2 and 3.
    #[test]
    fn a_band_over_rows_selects_the_entries_not_the_headings() {
        let span = |start, len| skwir_core::grouping::Span {
            start,
            len,
            count: len,
            group: None,
        };
        let rows = Geometry::Rows {
            height: 20.,
            rows: RowMap::new(std::sync::Arc::from([span(0, 2), span(2, 2)]), 4),
            across: ACROSS,
        };
        assert_eq!(rows.covered((5., 45.), (300., 85.), 4), [1, 2]);
        assert_eq!(rows.covered((5., 0.), (300., 10.), 4), Vec::<usize>::new());
        assert_eq!(rows.item_at(20., 65., 4), None, "a heading is no entry");
        assert_eq!(rows.item_at(20., 85., 4), Some(2));
        assert!(rows.hits(20., 65., 4), "but no band begins on it");
        assert!(!rows.hits(20., 125., 4), "below the last row");
    }

    /// However full the folder, the room beside its rows is its own: a band
    /// begins there, at their start or at their end, and selects the rows
    /// once it reaches them; a press there is on no entry.
    #[test]
    fn a_band_begins_beside_the_rows_of_a_full_folder() {
        let rows = Geometry::Rows {
            height: 26.,
            rows: RowMap::flat(1000),
            across: ACROSS,
        };
        for x in [0., 11., 976., 999.] {
            assert!(!rows.hits(x, 260., 1000), "beside the rows at {x}");
            assert_eq!(rows.item_at(x, 260., 1000), None);
        }
        assert!(rows.hits(12., 260., 1000) && rows.hits(975., 260., 1000));
        // Down the room beside them, nothing; into them, the rows touched.
        assert!(rows.covered((4., 30.), (8., 100.), 1000).is_empty());
        assert!(rows.covered((990., 30.), (980., 100.), 1000).is_empty());
        assert_eq!(rows.covered((4., 30.), (40., 100.), 1000), [1, 2, 3]);
        assert_eq!(rows.covered((990., 100.), (900., 30.), 1000), [1, 2, 3]);
    }

    /// A press on the heading pinned at the top of a grid, over a gutter of
    /// the row scrolled under it, begins no band: the heading is pressed.
    #[test]
    fn no_band_begins_under_a_grids_pinned_heading() {
        let slots = Slots::new(Columns::fit(464., 100., 16., 40.), 16., 10, |_| 120.);
        let cells = |pinned| Geometry::Cells {
            slots: slots.clone(),
            origin: (4., 0.),
            rows: RowMap::flat(10),
            pinned,
        };
        // The gutter between the first two tiles, 150 px down.
        assert!(!cells(None).hits(124., 150., 10), "a band begins there");
        assert!(
            cells(Some((140., 170.))).hits(124., 150., 10),
            "pinned there"
        );
        assert!(!cells(Some((140., 170.))).hits(124., 175., 10), "under it");
    }

    #[test]
    fn tiles_are_hit_inside_their_gutters_and_the_band_selects_a_block() {
        // Four 100 by 120 tiles a row, each 8 px from the edge of its slot.
        let cells = Geometry::Cells {
            slots: Slots::new(Columns::fit(464., 100., 16., 40.), 16., 10, |_| 120.),
            origin: (4., 0.),
            rows: RowMap::flat(10),
            pinned: None,
        };
        assert_eq!(cells.item_at(130., 150., 10), Some(5));
        assert_eq!(cells.item_at(124., 150., 10), None, "in the gutter");
        assert_eq!(cells.item_at(370., 290., 10), None, "past the last entry");
        assert_eq!(cells.item_at(480., 10., 10), None, "beside the last column");
        assert_eq!(cells.covered((130., 10.), (300., 150.), 10), [1, 2, 5, 6]);
        assert_eq!(
            cells.covered((360., 150.), (900., 400.), 10),
            [7],
            "the rest are past the end"
        );
    }

    fn id(ino: u64) -> EntryId {
        EntryId {
            file: FileId::new(1, ino),
            at: ino,
        }
    }

    fn ids(inos: &[u64]) -> Vec<EntryId> {
        inos.iter().map(|ino| id(*ino)).collect()
    }

    /// A band sends what changed since its last move, never the whole
    /// selection: what it newly covers in the order shown, the last entry
    /// covered at the end (the cursor's), what it no longer covers, and
    /// never takes out what was selected before it began.
    #[test]
    fn a_band_sends_what_it_changed() {
        let keeps: HashSet<EntryId> = ids(&[1, 20]).into_iter().collect();
        let mut sent: HashSet<EntryId> = HashSet::new();
        // Growing down over 3..=5, then to 7.
        assert_eq!(
            band_change(&keeps, &mut sent, &ids(&[3, 4, 5])),
            (ids(&[3, 4, 5]), vec![])
        );
        assert_eq!(
            band_change(&keeps, &mut sent, &ids(&[3, 4, 5, 6, 7])),
            (ids(&[6, 7]), vec![])
        );
        // Shrinking: what it left, and the cursor to the last still covered.
        let (added, mut removed) = band_change(&keeps, &mut sent, &ids(&[3, 4]));
        removed.sort_by_key(|id| id.at);
        assert_eq!((added, removed), (ids(&[4]), ids(&[5, 6, 7])));
        // Over an entry kept: added for the cursor alone, never taken out.
        assert_eq!(
            band_change(&keeps, &mut sent, &ids(&[3, 4, 20])),
            (ids(&[20]), vec![])
        );
        assert_eq!(
            band_change(&keeps, &mut sent, &ids(&[3, 4])),
            (ids(&[4]), vec![])
        );
        assert_eq!(sent, ids(&[3, 4]).into_iter().collect::<HashSet<_>>());
        // Covering nothing: all it had taken goes, the kept stay.
        let (added, mut removed) = band_change(&keeps, &mut sent, &[]);
        removed.sort_by_key(|id| id.at);
        assert_eq!((added, removed), (vec![], ids(&[3, 4])));
        assert!(sent.is_empty());
    }
}
