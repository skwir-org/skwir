//! A scrollable grid of fixed-size tiles, virtualized by row. Modeled on
//! gpui's `uniform_list`: the column count is computed in `prepaint` from the
//! element's real width, so a reflow never lags a frame behind a resize,
//! split, or panel toggle.
//!
//! Tiles sit in slots. A slot is at least a tile plus the gutter; the width
//! no whole column could use widens the gutters up to a cap, and the rest
//! becomes the margins. Columns are uniform, rows are not: a row is as tall
//! as its tallest tile (a name on three lines beside names on one), so rows
//! of short names give their space back. `math::Slots` is that arithmetic,
//! shared with whatever hit-tests the grid (the rubber band).
//!
//! What `uniform_list` uses that is `pub(crate)` in gpui, and the public
//! substitute here: the shared scroll offset (`Interactivity::scroll_offset`)
//! is reached through `InteractiveElement::track_scroll`, which makes the
//! handle's offset the element's offset; the wheel listeners and offset
//! clamping come with `overflow.y = Scroll` through `Interactivity::paint`.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Element, ElementId, GlobalElementId,
    Hitbox, InspectorElementId, InteractiveElement, Interactivity, IntoElement, LayoutId, Overflow,
    Pixels, ScrollHandle, Size, StatefulInteractiveElement, StyleRefinement, Styled, Window, point,
    px, size,
};
use smallvec::SmallVec;

/// Pure layout math, testable without a window.
pub mod math {
    /// Where an item's row brought into view goes.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Place {
        /// Moved the least, unless it is wholly in view: from below at the
        /// bottom, from above at the top.
        Nearest,
        /// At the top, wherever it was.
        Top,
        /// In the middle, unless it is wholly in view.
        Middle,
    }

    use std::ops::Range;
    use std::rc::Rc;

    /// How the columns share a width.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Columns {
        pub cols: usize,
        /// Before the first slot: what the capped gutters could not absorb,
        /// halved, so the block of tiles sits in the middle.
        pub left: f32,
        /// Slot width: a tile, its gutter, and its share of the spare width.
        pub pitch: f32,
        pub tile: f32,
        /// The width shared, and whether the columns run from its right
        /// (the window mirrored, `sides`): column 0 at the right, every x
        /// told and asked reflected across it, so the math within stays
        /// left to right.
        pub width: f32,
        pub mirrored: bool,
    }

    impl Columns {
        /// As many columns as fit with at least `gap` between tiles. Spare
        /// width widens the gutters up to `max_gap`; beyond that it becomes
        /// the margins. Whole pixels throughout, so no tile is drawn between
        /// two.
        pub fn fit(width: f32, tile: f32, gap: f32, max_gap: f32) -> Self {
            let least = tile + gap;
            let cols = if least > 0. {
                ((width / least).floor() as usize).max(1)
            } else {
                1
            };
            let pitch = (width / cols as f32)
                .floor()
                .clamp(least, tile + max_gap.max(gap));
            Columns {
                cols,
                left: ((width - cols as f32 * pitch) / 2.).floor().max(0.),
                pitch,
                tile,
                width,
                mirrored: false,
            }
        }

        /// The same columns, run from the right where `mirrored`.
        #[must_use]
        pub fn mirrored(self, mirrored: bool) -> Self {
            Columns { mirrored, ..self }
        }

        /// A tile's left edge `x` from the left, as drawn: reflected where
        /// the columns run from the right.
        fn drawn_x(&self, x: f32) -> f32 {
            if self.mirrored {
                self.width - x - self.tile
            } else {
                x
            }
        }

        /// A point's `x` from the left, as the columns count it.
        fn counted_x(&self, x: f32) -> f32 {
            if self.mirrored { self.width - x } else { x }
        }

        /// A tile is centred in its slot.
        fn inset(&self) -> f32 {
            ((self.pitch - self.tile) / 2.).floor()
        }

        /// The column whose tile holds `x`. The gutters belong to no tile.
        fn at(&self, x: f32) -> Option<usize> {
            let x = self.counted_x(x) - self.left;
            if self.pitch <= 0. || x < 0. {
                return None;
            }
            let col = (x / self.pitch) as usize;
            let dx = x - col as f32 * self.pitch - self.inset();
            (col < self.cols && (0. ..self.tile).contains(&dx)).then_some(col)
        }

        /// Columns whose tiles a span touches.
        fn touched(&self, lo: f32, hi: f32) -> Option<(usize, usize)> {
            let (lo, hi) = if self.mirrored {
                (self.counted_x(hi), self.counted_x(lo))
            } else {
                (lo, hi)
            };
            let (lo, hi) = (lo - self.left, hi - self.left);
            if self.pitch <= 0. || self.cols == 0 || hi < self.inset() {
                return None;
            }
            // The first slot whose tile ends after `lo`, the last whose tile
            // starts before `hi`.
            let first = (((lo - self.inset() - self.tile) / self.pitch).floor() + 1.).max(0.);
            let last = ((hi - self.inset()) / self.pitch).floor();
            let (first, last) = (first as usize, (last as usize).min(self.cols - 1));
            (first <= last).then_some((first, last))
        }
    }

    /// What a line of the grid holds: a row of tiles, `first..end` of the
    /// order, or the heading of group `group`, whose first tile is `first`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Line {
        Tiles {
            group: usize,
            first: usize,
            end: usize,
        },
        Heading {
            group: usize,
            first: usize,
        },
    }

    /// What a key going up from a heading reaches ([`Slots::over_heading`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Over {
        Tile(usize),
        Heading(usize),
    }

    impl Line {
        fn first(&self) -> usize {
            match self {
                Line::Tiles { first, .. } | Line::Heading { first, .. } => *first,
            }
        }

        fn group(&self) -> usize {
            match self {
                Line::Tiles { group, .. } | Line::Heading { group, .. } => *group,
            }
        }
    }

    /// The line at the very top of a view (`Slots::top`).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Top {
        /// The heading of the group drawn.
        Heading(usize),
        /// The row that begins with this tile, and how far into it the
        /// view begins.
        Row(usize, f32),
    }

    /// Where the tiles are, in content coordinates (origin at the top left
    /// of the scrolled content, inside the padding). The grid places tiles
    /// with it and the rubber band hit-tests with it, so they cannot disagree.
    ///
    /// The grid is lines: rows of tiles and, where groups are drawn
    /// (ADR-130), the headings before their tiles. Adjacent small folder
    /// groups may share a heading line and a row of tiles.
    /// A row is as tall as its tallest tile, so rows
    /// differ: `tops` holds where each line begins, and one more entry for
    /// the end. A tile keeps its own height inside the row, hanging from
    /// the row's top: the pictures of a row line up, and a tile beside a
    /// long name is not stretched to it, so its highlight hugs its own
    /// picture and name. A tile's line is found by a search, never a walk.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Slots {
        pub columns: Columns,
        /// Between the tiles of two rows.
        pub gap: f32,
        tops: Rc<[f32]>,
        lines: Rc<[Line]>,
        /// The line of each group's heading.
        headings: Rc<[usize]>,
        /// Starting column of each heading sharing a line, empty unless packing.
        starts: Rc<[usize]>,
        /// Packing, each group's first tile and how many it draws: where a
        /// tile of a shared line is found, by its group, as a group folded
        /// there keeps its columns with none drawn.
        firsts: Rc<[usize]>,
        lens: Rc<[usize]>,
        heights: Rc<[f32]>,
        /// A heading's height, where groups are drawn: the one at the top
        /// is pinned there (`pinned_at`), and a row brought into view from
        /// above stops under it.
        heading: f32,
    }

    impl Slots {
        /// `count` tiles in rows of `columns`. `height_of` is the height
        /// tile `ix` needs; its row takes the most any of its tiles needs.
        pub fn new(
            columns: Columns,
            gap: f32,
            count: usize,
            height_of: impl Fn(usize) -> f32,
        ) -> Self {
            Self::build(columns, gap, &[count], None, None, height_of)
        }

        /// Tiles in groups of `groups` tiles each, one after the other in
        /// the order, each group's rows under a heading `heading` tall.
        pub fn grouped(
            columns: Columns,
            gap: f32,
            groups: &[usize],
            heading: f32,
            height_of: impl Fn(usize) -> f32,
        ) -> Self {
            Self::build(columns, gap, groups, Some(heading), None, height_of)
        }

        /// [`grouped`](Self::grouped), groups that fit beside one another
        /// sharing a line, in order, each `widths` columns wide: as many as
        /// it draws, or a folded group's as many as it holds, so that a
        /// fold or an unfold moves no heading of the line. A group wider
        /// than what is left of the line, or one that holds nothing yet,
        /// ends the run.
        pub fn packed(
            columns: Columns,
            gap: f32,
            groups: &[usize],
            widths: &[usize],
            heading: f32,
            height_of: impl Fn(usize) -> f32,
        ) -> Self {
            Self::build(columns, gap, groups, Some(heading), Some(widths), height_of)
        }

        fn build(
            columns: Columns,
            gap: f32,
            groups: &[usize],
            heading: Option<f32>,
            widths: Option<&[usize]>,
            height_of: impl Fn(usize) -> f32,
        ) -> Self {
            let cols = columns.cols.max(1);
            let count: usize = groups.iter().sum();
            let heights: Rc<[f32]> = (0..count).map(height_of).collect();
            let rows = count.div_ceil(cols) + groups.len();
            let mut tops = Vec::with_capacity(rows + 1);
            let mut lines = Vec::with_capacity(rows);
            let mut headings = Vec::with_capacity(groups.len());
            let mut top = 0.;
            let mut first = 0;
            let mut starts = Vec::new();
            let mut firsts = Vec::new();
            let mut group = 0;
            while group < groups.len() {
                let mut len = groups[group];
                let mut next = group + 1;
                if let Some(widths) = widths {
                    // What a group drawn takes, at the least.
                    let width = |g: usize| widths.get(g).copied().unwrap_or(0).max(groups[g]);
                    let mut wide = width(group);
                    starts.push(0);
                    firsts.push(first);
                    while wide > 0 && wide < cols && next < groups.len() {
                        let add = width(next);
                        if add == 0 || add > cols - wide {
                            break;
                        }
                        starts.push(wide);
                        firsts.push(first + len);
                        wide += add;
                        len += groups[next];
                        next += 1;
                    }
                }
                if let Some(height) = heading {
                    headings.resize(next, lines.len());
                    lines.push(Line::Heading { group, first });
                    tops.push(top);
                    top += height;
                }
                let end = first + len;
                let mut at = first;
                while at < end {
                    let row_end = (at + cols).min(end);
                    let tallest = heights[at..row_end].iter().copied().fold(0., f32::max);
                    lines.push(Line::Tiles {
                        group,
                        first: at,
                        end: row_end,
                    });
                    tops.push(top);
                    top += tallest + gap;
                    at = row_end;
                }
                first = end;
                group = next;
            }
            tops.push(top);
            Slots {
                columns,
                gap,
                tops: tops.into(),
                lines: lines.into(),
                headings: headings.into(),
                starts: starts.into(),
                firsts: firsts.into(),
                lens: if widths.is_some() {
                    groups.into()
                } else {
                    Rc::from([])
                },
                heights,
                heading: heading.unwrap_or(0.),
            }
        }

        /// How many lines: rows of tiles, and headings.
        pub fn rows(&self) -> usize {
            self.lines.len()
        }

        pub fn height(&self) -> f32 {
            self.tops.last().copied().unwrap_or(0.)
        }

        fn inset(&self) -> f32 {
            (self.gap / 2.).floor()
        }

        /// The line holding `y`; the last one for anything below.
        fn row_at(&self, y: f32) -> usize {
            self.tops
                .partition_point(|top| *top <= y)
                .saturating_sub(1)
                .min(self.rows().saturating_sub(1))
        }

        /// The line of tile `ix` (the last's for any past it).
        fn line_of(&self, ix: usize) -> usize {
            // A heading and its group's first row start at the same tile:
            // the last line starting at or before `ix` is the row.
            self.lines
                .partition_point(|line| line.first() <= ix)
                .saturating_sub(1)
        }

        /// Height of line `row`: what its tallest tile needs, or a heading's.
        pub fn row_height(&self, row: usize) -> f32 {
            let gap = match self.lines.get(row) {
                Some(Line::Tiles { .. }) => self.gap,
                _ => 0.,
            };
            match (self.tops.get(row), self.tops.get(row + 1)) {
                (Some(top), Some(next)) => next - top - gap,
                _ => 0.,
            }
        }

        /// Height of tile `ix`, its own, not its row's.
        pub fn tile_height(&self, ix: usize) -> f32 {
            self.heights.get(ix).copied().unwrap_or(0.)
        }

        /// Top left corner of tile `ix`, as drawn (from the right where
        /// the columns run so).
        pub fn origin(&self, ix: usize) -> (f32, f32) {
            let row = self.line_of(ix);
            (
                self.columns.drawn_x(
                    self.columns.left
                        + self.column(row, ix) as f32 * self.columns.pitch
                        + self.columns.inset(),
                ),
                self.tops.get(row).copied().unwrap_or(0.) + self.inset(),
            )
        }

        /// A heading's height where groups are drawn: the one pinned at the
        /// top covers that much of the view.
        pub fn heading_height(&self) -> f32 {
            self.heading
        }

        /// Where item `ix`'s row starts, and how tall it is with its gutter:
        /// the band `shows_whole` reads, so a tile kept wholly in view is one
        /// a key finds in view (a tile is drawn half a gutter into it).
        fn extent(&self, ix: usize) -> Option<(f32, f32)> {
            let row = self.line_of(ix).min(self.rows().checked_sub(1)?);
            Some((self.tops[row], self.tops[row + 1] - self.tops[row]))
        }

        /// The offset that keeps the first of `items` (each its tile in
        /// `before` and its tile in these lines) wholly in view in `before`
        /// (the lines of the last frame, the view `before_h` tall at offset
        /// `y`) as far down the view as it was, in these lines and a view
        /// `now_h` tall (`elements::kept`, `memory` the grid's): what a grid
        /// changing size keeps, the cursor's tile first. With the tile now
        /// and how far down it is meant to be; `None` when none of them was
        /// wholly in view. Not clamped to the content.
        pub fn offset_keeping(
            &self,
            (before, before_h): (&Slots, f32),
            items: &[(usize, usize)],
            y: f32,
            now_h: f32,
            memory: &crate::elements::kept::Memory,
        ) -> Option<(usize, f32, f32)> {
            let extent = |ix| before.extent(ix);
            let (ix, share) = memory.keep(items, extent, -y, before_h, before.heading)?;
            let (at, len) = self.extent(ix)?;
            let start = crate::elements::kept::start(at, len, share, now_h, self.heading);
            Some((ix, share, -start))
        }

        /// The offset these lines take where the last frame's were
        /// `before`, the view at `y_before`: the tile `kept` kept as the
        /// grid changed size (its index and offset), else the item that
        /// was at the top. A view at its very top stays there
        /// (`kept::at_top`), what arrived above shown (a day's new group),
        /// where the tile kept is wholly in view all the same. `None`
        /// where nothing was drawn before.
        pub fn offset_after(
            &self,
            before: Option<&Slots>,
            y_before: f32,
            kept: Option<(usize, f32)>,
            viewport_h: f32,
        ) -> Option<f32> {
            let at_top = crate::elements::kept::at_top(-y_before);
            if let Some((ix, at)) = kept {
                let shown = self
                    .extent(ix)
                    .is_some_and(|(top, len)| top + len <= viewport_h);
                return Some(if at_top && shown { 0. } else { at });
            }
            let before = before?;
            Some(if at_top {
                0.
            } else {
                self.offset_for_anchor(before.anchor(y_before))
            })
        }

        /// Where a tile's picture begins, from the content's start (its
        /// left, its right where the columns run from the right): where a
        /// heading's words begin, in line with the first column.
        pub fn left(&self) -> f32 {
            self.columns.left + self.columns.inset()
        }

        /// The tile under a point. The gutters belong to no tile, nor does a
        /// heading.
        pub fn tile_at(&self, x: f32, y: f32) -> Option<usize> {
            if y < 0. || y >= self.height() {
                return None;
            }
            let row = self.row_at(y);
            let Line::Tiles { first, end, .. } = self.lines[row] else {
                return None;
            };
            let dy = y - self.tops[row] - self.inset();
            let ix = self.tile_in(row, self.columns.at(x)?)?;
            (first <= ix && ix < end && (0. ..self.tile_height(ix)).contains(&dy)).then_some(ix)
        }

        /// First group on the heading line at this height.
        pub fn heading_at(&self, y: f32) -> Option<usize> {
            if y < 0. || y >= self.height() || self.rows() == 0 {
                return None;
            }
            match self.lines[self.row_at(y)] {
                Line::Heading { group, .. } => Some(group),
                Line::Tiles { .. } => None,
            }
        }

        /// Tiles a rectangle touches, given by its two extremes on each axis.
        pub fn covered(&self, x: (f32, f32), y: (f32, f32)) -> Vec<usize> {
            let Some((c0, c1)) = self.columns.touched(x.0, x.1) else {
                return Vec::new();
            };
            if self.rows() == 0 || y.1 < 0. || y.0 >= self.height() {
                return Vec::new();
            }
            let mut covered = Vec::new();
            for row in self.row_at(y.0.max(0.))..=self.row_at(y.1) {
                let Line::Tiles { .. } = self.lines[row] else {
                    continue;
                };
                let top = self.tops[row] + self.inset();
                covered.extend(
                    (c0..=c1)
                        .filter_map(|col| self.tile_in(row, col))
                        .filter(|ix| top <= y.1 && top + self.tile_height(*ix) > y.0),
                );
            }
            covered
        }

        /// Lines intersecting the viewport. `offset_y` is the (negative)
        /// scroll offset.
        pub fn visible_rows(&self, offset_y: f32, viewport_h: f32) -> Range<usize> {
            if self.rows() == 0 {
                return 0..0;
            }
            let top = (-offset_y).max(0.);
            let last = self.tops.partition_point(|t| *t < top + viewport_h);
            self.row_at(top)..last.min(self.rows())
        }

        /// The tiles in lines `rows`: from the first row's first to the
        /// last row's end.
        pub fn items_in(&self, rows: Range<usize>) -> Range<usize> {
            let lines = &self.lines[rows.start.min(self.rows())..rows.end.min(self.rows())];
            let tiles = |line: &Line| match line {
                Line::Tiles { first, end, .. } => Some((*first, *end)),
                Line::Heading { .. } => None,
            };
            match (
                lines.iter().find_map(tiles),
                lines.iter().rev().find_map(tiles),
            ) {
                (Some((first, _)), Some((_, end))) => first..end,
                _ => 0..0,
            }
        }

        /// The range of groups sharing a heading, including `group`.
        pub fn peers(&self, group: usize) -> Range<usize> {
            let Some(&line) = self.headings.get(group) else {
                return group..group + 1;
            };
            let first = self.lines[line].group();
            first..self.headings.partition_point(|&h| h <= line)
        }

        /// Heading at a logical column in this band, clamped to the last group.
        pub fn at_column(&self, group: usize, col: usize) -> usize {
            let peers = self.peers(group);
            if peers.len() == 1 {
                return group;
            }
            peers.start + self.starts[peers].partition_point(|&start| start <= col) - 1
        }

        /// The column tile `tile` is drawn in.
        pub fn column_of(&self, tile: usize) -> usize {
            self.column(self.line_of(tile), tile)
        }

        /// The column tile `ix` of line `row` is drawn in: its place in
        /// the line, or on a line groups share, its place in its group from
        /// where the group's heading starts.
        fn column(&self, row: usize, ix: usize) -> usize {
            let Some(line) = self.lines.get(row) else {
                return ix;
            };
            let first = line.first();
            let peers = self.shared(row);
            if peers.len() < 2 {
                return ix.saturating_sub(first);
            }
            let firsts = &self.firsts[peers.clone()];
            let g = peers.start + firsts.partition_point(|&f| f <= ix).saturating_sub(1);
            self.starts[g] + ix.saturating_sub(self.firsts[g])
        }

        /// The groups line `row` shares, where packing: one group, or none,
        /// where it is not shared.
        fn shared(&self, row: usize) -> Range<usize> {
            if self.firsts.is_empty() {
                return 0..0;
            }
            match self.lines.get(row) {
                Some(Line::Tiles { group, .. }) => self.peers(*group),
                _ => 0..0,
            }
        }

        /// The tile drawn in column `col` of the tiles of line `row`: none
        /// past the last, nor under a group folded there.
        fn tile_in(&self, row: usize, col: usize) -> Option<usize> {
            let Line::Tiles { group, first, end } = *self.lines.get(row)? else {
                return None;
            };
            let peers = self.shared(row);
            if peers.len() < 2 {
                return Some(first + col).filter(|ix| *ix < end);
            }
            let g = self.at_column(group, col);
            let at = col.checked_sub(self.starts[g])?;
            (at < self.lens[g]).then_some(self.firsts[g] + at)
        }

        /// The tile of line `row` nearest column `col`: the one in it, else
        /// the last before it, else the line's first. What a key going up
        /// or down a column lands on.
        fn nearest_in(&self, row: usize, col: usize) -> Option<usize> {
            let Line::Tiles { group, first, end } = *self.lines.get(row)? else {
                return None;
            };
            if self.shared(row).len() < 2 {
                return Some((first + col).min(end - 1));
            }
            if let Some(ix) = self.tile_in(row, col) {
                return Some(ix);
            }
            let peers = self.peers(group);
            let at = self.at_column(group, col);
            // A group from `at` back, its last tile; past the line's first
            // group, the line's first tile.
            (peers.start..=at)
                .rev()
                .find(|g| self.lens[*g] > 0 && (*g < at || col >= self.starts[*g] + self.lens[*g]))
                .map(|g| self.firsts[g] + self.lens[g] - 1)
                .or(Some(first))
        }

        /// x, width and leading inset. The first and last segments cover
        /// the margins too, so nothing shows through pinned headings.
        pub fn heading_rect(&self, group: usize) -> (f32, f32, f32) {
            let c = self.columns;
            let peers = self.peers(group);
            let edge = |g: usize| c.left + self.starts[g] as f32 * c.pitch;
            let start = if group == peers.start {
                0.
            } else {
                edge(group)
            };
            let end = if group + 1 == peers.end {
                c.width
            } else {
                edge(group + 1)
            };
            let inset = if group == peers.start {
                self.left()
            } else {
                c.inset()
            };
            (
                if c.mirrored { c.width - end } else { start },
                end - start,
                inset,
            )
        }

        /// All the headings intersecting the visible lines, in draw order.
        pub fn headings_in(&self, rows: Range<usize>) -> Vec<(usize, f32, usize)> {
            let first = self.headings.partition_point(|&row| row < rows.start);
            let end = self.headings.partition_point(|&row| row < rows.end);
            (first..end)
                .map(|group| {
                    let row = self.headings[group];
                    (row, self.tops[row], group)
                })
                .collect()
        }

        /// The heading pinned at the top of a view scrolled to `offset_y`:
        /// its group and how far down from the content's top it is drawn,
        /// the next heading, arriving, pushing it up. None where nothing is
        /// grouped, or where the heading is wholly in its place already.
        pub fn pinned_at(&self, offset_y: f32) -> Option<(usize, f32)> {
            if self.headings.is_empty() || self.rows() == 0 {
                return None;
            }
            let top = (-offset_y).max(0.);
            let row = self.row_at(top);
            let group = self.lines[row].group();
            if row == self.headings[group] && top - self.tops[row] < 0.5 {
                return None;
            }
            let next = self
                .headings
                .get(self.peers(group).end)
                .map_or(f32::INFINITY, |line| self.tops[*line]);
            Some((group, top.min(next - self.heading)))
        }

        /// The column group `group`'s heading starts at: where it shares a
        /// line, the first column of its own.
        pub fn heading_column(&self, group: usize) -> usize {
            self.starts.get(group).copied().unwrap_or(0)
        }

        /// What is drawn over group `group`'s heading in its column: a tile,
        /// or the heading of a line drawing no tile (its groups folded);
        /// none over the first line.
        pub fn over_heading(&self, group: usize) -> Option<Over> {
            let row = *self.headings.get(group)?;
            let col = self.heading_column(group);
            (0..row).rev().find_map(|line| match self.lines[line] {
                Line::Tiles { .. } => self.nearest_in(line, col).map(Over::Tile),
                Line::Heading { group, .. } => Some(Over::Heading(self.at_column(group, col))),
            })
        }

        /// The tile drawn under `ix`, in its column or the last of a shorter
        /// row, past a heading; none from the last row.
        pub fn below(&self, ix: usize) -> Option<usize> {
            let row = self.line_of(ix);
            ix.checked_sub(self.lines.get(row)?.first())?;
            let col = self.column(row, ix);
            (row + 1..self.rows()).find_map(|line| self.nearest_in(line, col))
        }

        /// The tile drawn over `ix`, in its column or the last of a shorter
        /// row, past a heading; none from the first row.
        pub fn above(&self, ix: usize) -> Option<usize> {
            let row = self.line_of(ix);
            ix.checked_sub(self.lines.get(row)?.first())?;
            let col = self.column(row, ix);
            (0..row).rev().find_map(|line| self.nearest_in(line, col))
        }

        /// The first item of the line at the top of the viewport, and how far
        /// into that line the viewport begins: what a reflow must keep. The
        /// top is under the pinned heading, where groups are drawn: a view at
        /// the very top stays there when its tiles are grouped. A heading
        /// there is told from its group's first row, below it, by a negative
        /// distance that counts every line between: a folded group's heading
        /// has no row, and is followed by the next heading.
        pub fn anchor(&self, offset_y: f32) -> (usize, f32) {
            if self.rows() == 0 {
                return (0, 0.);
            }
            let top = (-offset_y).max(0.) + self.heading;
            let first = self.lines[self.row_at(top)].first();
            (first, top - self.tops[self.line_of(first)])
        }

        /// Scroll offset that shows `anchor` again after the lines changed: a
        /// resize regroups them, a zoom or a rename changes their heights.
        pub fn offset_for_anchor(&self, (item, within): (usize, f32)) -> f32 {
            if self.rows() == 0 {
                return 0.;
            }
            let row = self.line_of(item).min(self.rows() - 1);
            let room = (self.tops[row + 1] - self.tops[row] - 1.).max(0.);
            // Above, as far as the headings over its row reach.
            let above = self.tops[row] - self.tops[self.run_of(row)];
            -(self.tops[row] + within.clamp(-above, room) - self.heading).max(0.)
        }

        /// The first of the lines that start at the tile line `row` starts
        /// at: the headings over a group's first row (its own, and those of
        /// folded groups before it), else the row itself.
        fn run_of(&self, row: usize) -> usize {
            let first = self.lines[row].first();
            self.lines.partition_point(|line| line.first() < first)
        }

        /// The line at the very top of a view scrolled to `offset_y`, wholly
        /// in view or in part, under the pinned heading or not: what a fold
        /// keeps there (ADR-131, 2), as the list keeps its row. A heading is
        /// told by its group (drawn), as a folded one has no tile.
        pub fn top(&self, offset_y: f32) -> Option<Top> {
            if self.rows() == 0 {
                return None;
            }
            let top = (-offset_y).max(0.);
            let row = self.row_at(top);
            Some(match self.lines[row] {
                Line::Heading { group, .. } => Top::Heading(group),
                Line::Tiles { first, .. } => Top::Row(first, top - self.tops[row]),
            })
        }

        /// The offset that puts tile `ix`'s row at the very top of the
        /// view, `within` into it (`Top::Row`).
        pub fn offset_for_row(&self, (ix, within): (usize, f32)) -> f32 {
            if self.rows() == 0 {
                return 0.;
            }
            let row = self.line_of(ix).min(self.rows() - 1);
            let room = (self.tops[row + 1] - self.tops[row] - 1.).max(0.);
            -(self.tops[row] + within.clamp(0., room))
        }

        /// Offset that shows the heading of group `group` (drawn), moving the
        /// least: one above the view, or under the one pinned there, at the
        /// top, where it is drawn in place; one below, at the bottom; one in
        /// view where it is. With `at_top`, at the top wherever it is.
        pub fn offset_for_heading(
            &self,
            group: usize,
            at_top: bool,
            viewport_h: f32,
            content_h: f32,
            current: f32,
        ) -> f32 {
            let Some(&line) = self.headings.get(group) else {
                return current;
            };
            let (top, bottom) = (self.tops[line], self.tops[line + 1]);
            let scroll_top = -current;
            let max_scroll = (content_h - viewport_h).max(0.0);
            let target =
                if at_top || (top < scroll_top + self.heading && (top - scroll_top).abs() > 0.5) {
                    top
                } else if bottom > scroll_top + viewport_h {
                    bottom - viewport_h
                } else {
                    return current;
                };
            -target.clamp(0.0, max_scroll)
        }

        /// Whether item `ix`'s row is wholly in view at offset `current`,
        /// below a pinned heading.
        pub fn shows_whole(&self, ix: usize, viewport_h: f32, current: f32) -> bool {
            if self.rows() == 0 {
                return false;
            }
            let row = self.line_of(ix).min(self.rows() - 1);
            let (top, bottom) = (self.tops[row], self.tops[row + 1]);
            let scroll_top = -current;
            top >= scroll_top + self.heading && bottom <= scroll_top + viewport_h
        }

        /// The first of `items` when none of them is wholly in view at
        /// offset `current`: what a rename moved, brought into view only
        /// then (`PaneView::reveal_among`).
        pub fn first_out_of_view(
            &self,
            items: &[usize],
            viewport_h: f32,
            current: f32,
        ) -> Option<usize> {
            if items
                .iter()
                .any(|ix| self.shows_whole(*ix, viewport_h, current))
            {
                return None;
            }
            items.iter().min().copied()
        }

        /// Offset that shows item `ix`'s row where `place` says, or the
        /// current offset when the row is already fully visible and
        /// `place` is not `Top`. Clamped to the content. Under a pinned
        /// heading a row is hidden: the view's top is below it.
        pub fn offset_for_item(
            &self,
            ix: usize,
            viewport_h: f32,
            content_h: f32,
            current: f32,
            place: Place,
        ) -> f32 {
            if self.rows() == 0 {
                return current;
            }
            let row = self.line_of(ix).min(self.rows() - 1);
            let (top, bottom) = (self.tops[row], self.tops[row + 1]);
            let scroll_top = -current;
            let pinned = self.heading;
            let max_scroll = (content_h - viewport_h).max(0.0);
            if place != Place::Top && self.shows_whole(ix, viewport_h, current) {
                return current;
            }
            let target = match place {
                // Scroll the minimum: put the row at the bottom.
                Place::Nearest
                    if bottom > scroll_top + viewport_h && top >= scroll_top + pinned =>
                {
                    bottom - viewport_h
                }
                Place::Nearest | Place::Top => top - pinned,
                Place::Middle => top + self.row_height(row) / 2. - viewport_h / 2.,
            };
            -target.clamp(0.0, max_scroll)
        }
    }
}

/// The height each tile needs. Row tops are summed once per `revision`, not
/// per frame, so it must change whenever an answer of `of` does.
#[derive(Clone)]
pub struct TileHeights {
    pub revision: u64,
    pub of: Rc<dyn Fn(usize) -> f32>,
}

/// The heading's part of a line, measured with its tiles.
#[derive(Clone, Copy)]
pub struct HeadingLayout {
    pub inset: f32,
    pub shared: bool,
    pub leading: bool,
    pub first_row: bool,
}

#[derive(Clone)]
pub struct GridGroups {
    pub rows: crate::views::groups::RowMap,
    pub height: f32,
    pub pack: bool,
    pub heading: Rc<dyn Fn(usize, HeadingAt, HeadingLayout, &mut Window, &mut App) -> AnyElement>,
}

/// Where a heading of the grid is drawn: in its place among the lines, or
/// pinned at the top, its line there drawn too (scrolled partly under it)
/// or not (above the view), when the pinned one is the heading heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadingAt {
    Place,
    Pinned { alone: bool },
}

/// Create a grid of `item_count` tiles `tile_width` wide. `f` renders the
/// items in a range given the column count; each is laid out at its own
/// height, at the top of its row.
#[track_caller]
pub fn uniform_grid<R>(
    id: impl Into<ElementId>,
    item_count: usize,
    tile_width: Pixels,
    heights: TileHeights,
    f: impl 'static + Fn(Range<usize>, usize, &mut Window, &mut App) -> Vec<R>,
) -> UniformGrid
where
    R: IntoElement,
{
    let mut base_style = StyleRefinement::default();
    base_style.overflow.y = Some(Overflow::Scroll);
    let render_items =
        move |range: Range<usize>, cols: usize, window: &mut Window, cx: &mut App| {
            f(range, cols, window, cx)
                .into_iter()
                .map(IntoElement::into_any_element)
                .collect()
        };
    // `Interactivity`'s other fields are `pub(crate)`; the two public ones
    // (id and base style) are all a scrollable element needs.
    let mut interactivity = Interactivity::new();
    interactivity.element_id = Some(id.into());
    interactivity.base_style = Box::new(base_style);
    UniformGrid {
        item_count,
        tile_width,
        heights,
        groups: None,
        gap: Size::default(),
        max_gap: None,
        render_items: Box::new(render_items),
        interactivity,
        scroll_handle: None,
        keeps: None,
    }
}

type RenderItems = Box<
    dyn for<'a> Fn(Range<usize>, usize, &'a mut Window, &'a mut App) -> SmallVec<[AnyElement; 64]>,
>;

pub struct UniformGrid {
    item_count: usize,
    tile_width: Pixels,
    heights: TileHeights,
    groups: Option<GridGroups>,
    gap: Size<Pixels>,
    max_gap: Option<Pixels>,
    render_items: RenderItems,
    interactivity: Interactivity,
    scroll_handle: Option<UniformGridScrollHandle>,
    /// What keeps its place as the grid changes size (`keeps`).
    keeps: Option<Keeps>,
}

/// The tiles that keep their place as a grid changes size, asked only then.
type Keeps = Box<dyn FnOnce(&mut Window, &mut App) -> Vec<(usize, usize)>>;

pub struct UniformGridFrameState {
    items: SmallVec<[AnyElement; 32]>,
}

/// What the last prepaint decided; keyboard navigation reads this.
#[derive(Clone, Debug, Default)]
pub struct GridLayout {
    pub slots: math::Slots,
    pub rows_visible: usize,
    /// Where tile coordinates start, from the element's top left (its
    /// border and padding).
    pub origin: (f32, f32),
    /// The view's width and height, within its border and padding.
    pub viewport: (f32, f32),
    /// The tiles drawn.
    pub shown: Range<usize>,
}

/// A scroll asked for before the next prepaint, which has the real rows.
#[derive(Clone, Debug)]
enum Deferred {
    /// Bring an item's row into view where `place` says.
    Item { ix: usize, place: math::Place },
    /// Bring the first of `items` into the middle unless one of them is
    /// wholly in view (`GridScrollState::then` runs if it moved).
    Among { items: Rc<[usize]> },
    /// Put an item's row at the top, `within` pixels scrolled into it
    /// (`Slots::anchor`: under the pinned heading).
    Anchor { ix: usize, within: f32 },
    /// Put an item's row at the very top, `within` pixels scrolled into
    /// it (`Slots::top`).
    Row { ix: usize, within: f32 },
    /// Bring the heading of a group drawn (`Slots::offset_for_heading`)
    /// into view, or to the top.
    Heading { group: usize, at_top: bool },
}

#[derive(Debug, Default)]
pub struct GridScrollState {
    pub base_handle: ScrollHandle,
    deferred: Option<Deferred>,
    /// What runs once `Deferred::Among` moved the view.
    then: Option<crate::view::Then>,
    layout: GridLayout,
    /// What `layout.slots` was built from: rebuilt only when this changes.
    built_from: Option<Built>,
    /// Where the tile kept as the grid changed size was put
    /// (`elements::kept`).
    kept: crate::elements::kept::Memory,
}

/// What a grid's lines were laid out from: the tiles, the columns, the gap
/// between rows, the tiles' heights and the groups with their headings'.
type Built = (
    usize,
    math::Columns,
    f32,
    u64,
    Option<((usize, usize, usize), u32, bool)>,
);

/// Scroll handle for a [`UniformGrid`]; keep it in the view and pass it each frame.
#[derive(Clone, Debug, Default)]
pub struct UniformGridScrollHandle(pub Rc<RefCell<GridScrollState>>);

impl UniformGridScrollHandle {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bring item `ix` into view with the minimum scroll.
    pub fn scroll_to_item(&self, ix: usize) {
        self.0.borrow_mut().deferred = Some(Deferred::Item {
            ix,
            place: math::Place::Nearest,
        });
    }

    /// Put item `ix`'s row at the top.
    pub fn scroll_to_item_strict(&self, ix: usize) {
        self.0.borrow_mut().deferred = Some(Deferred::Item {
            ix,
            place: math::Place::Top,
        });
    }

    /// Bring the heading of group `group`, in the order the groups are
    /// drawn (`RowMap::drawn_of`), into view with the minimum scroll: where
    /// the keys stop on one (ADR-131, 1).
    pub fn scroll_to_heading(&self, group: usize) {
        self.0.borrow_mut().deferred = Some(Deferred::Heading {
            group,
            at_top: false,
        });
    }

    /// Put the heading of group `group` (drawn) at the top: where a fold
    /// keeps the view when what was there was folded away.
    pub fn scroll_heading_to_top(&self, group: usize) {
        self.0.borrow_mut().deferred = Some(Deferred::Heading {
            group,
            at_top: true,
        });
    }

    /// Bring the first of `items` into the middle unless one of them is
    /// wholly in view, and run `then` if it moved
    /// (`PaneView::reveal_among`).
    pub fn reveal_among(&self, items: Rc<[usize]>, then: crate::view::Then) {
        let mut state = self.0.borrow_mut();
        state.deferred = Some(Deferred::Among { items });
        state.then = Some(then);
    }

    /// Put item `ix`'s row in the middle, unless it is wholly in view.
    pub fn scroll_to_item_middle(&self, ix: usize) {
        self.0.borrow_mut().deferred = Some(Deferred::Item {
            ix,
            place: math::Place::Middle,
        });
    }

    /// How far it is scrolled: zero at the top, negative below it.
    pub fn offset_y(&self) -> f32 {
        f32::from(self.0.borrow().base_handle.offset().y)
    }

    /// The first item of the row at the top of the last prepaint, and how
    /// many pixels into that row the view began: what `scroll_to_anchor`
    /// puts back, exactly.
    pub fn anchor(&self) -> (usize, f32) {
        let state = self.0.borrow();
        state
            .layout
            .slots
            .anchor(f32::from(state.base_handle.offset().y))
    }

    /// Scroll back to an `anchor`: its item's row at the top, as far into
    /// it as it was, from the rows as they are then (the window may have
    /// been resized, the zoom changed, entries added before it).
    pub fn scroll_to_anchor(&self, (ix, within): (usize, f32)) {
        self.0.borrow_mut().deferred = Some(Deferred::Anchor { ix, within });
    }

    /// The line at the very top of the last prepaint (`Slots::top`).
    pub fn top(&self) -> Option<math::Top> {
        let state = self.0.borrow();
        state
            .layout
            .slots
            .top(f32::from(state.base_handle.offset().y))
    }

    /// Put item `ix`'s row at the very top, `within` pixels into it, from
    /// the rows as they are then: what was at the top (`top`) kept there.
    pub fn scroll_row_to_top(&self, (ix, within): (usize, f32)) {
        self.0.borrow_mut().deferred = Some(Deferred::Row { ix, within });
    }

    /// Whether a scroll is asked and not yet carried out.
    pub fn asked(&self) -> bool {
        self.0.borrow().deferred.is_some()
    }

    /// Column count of the last prepaint (1 before the first).
    pub fn cols(&self) -> usize {
        self.0.borrow().layout.slots.columns.cols.max(1)
    }

    /// Where the last prepaint put the tiles.
    pub fn slots(&self) -> math::Slots {
        self.0.borrow().layout.slots.clone()
    }

    /// The tiles drawn in the last prepaint, wholly in view or not.
    pub fn shown(&self) -> Range<usize> {
        self.0.borrow().layout.shown.clone()
    }

    /// Fully or partly visible rows in the last prepaint.
    pub fn rows_visible(&self) -> usize {
        self.0.borrow().layout.rows_visible.max(1)
    }

    /// Where tile coordinates start in the last prepaint, from the
    /// element's top left.
    pub fn origin(&self) -> (f32, f32) {
        self.0.borrow().layout.origin
    }
}

impl Styled for UniformGrid {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.interactivity.base_style
    }
}

impl InteractiveElement for UniformGrid {
    fn interactivity(&mut self) -> &mut Interactivity {
        &mut self.interactivity
    }
}

impl StatefulInteractiveElement for UniformGrid {}

impl UniformGrid {
    /// The least space between two tiles; spare width widens it.
    pub fn gap(mut self, gap: Size<Pixels>) -> Self {
        self.gap = gap;
        self
    }

    /// How wide spare width may make a gutter; the rest becomes margins.
    pub fn max_gap(mut self, max_gap: Pixels) -> Self {
        self.max_gap = Some(max_gap);
        self
    }

    /// Draw the order's groups, each under its heading (none: not grouped).
    pub fn groups(mut self, groups: Option<GridGroups>) -> Self {
        self.groups = groups.filter(|g| g.rows.grouped());
        self
    }

    /// What keeps its place as the grid changes size (a split, a panel,
    /// the window resized): the first of `tiles` (each its tile as the last
    /// frame drew it and its tile now) wholly in view stays as far down it
    /// as it was (`elements::kept`), the cursor's first, then what is
    /// selected. None of them in view, the row at the top stays. Asked only
    /// once the size changed, from what the last frame drew.
    pub fn keeps(
        mut self,
        tiles: impl FnOnce(&mut Window, &mut App) -> Vec<(usize, usize)> + 'static,
    ) -> Self {
        self.keeps = Some(Box::new(tiles));
        self
    }

    /// Track scroll state with `handle` (also enables wheel scrolling on it).
    pub fn track_scroll(mut self, handle: UniformGridScrollHandle) -> Self {
        let base = handle.0.borrow().base_handle.clone();
        self.scroll_handle = Some(handle);
        <Self as StatefulInteractiveElement>::track_scroll(self, &base)
    }
}

impl IntoElement for UniformGrid {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for UniformGrid {
    type RequestLayoutState = UniformGridFrameState;
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        self.interactivity.element_id.clone()
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let layout_id = self.interactivity.request_layout(
            global_id,
            inspector_id,
            window,
            cx,
            |style, window, cx| window.request_layout(style, None, cx),
        );
        (
            layout_id,
            UniformGridFrameState {
                items: SmallVec::new(),
            },
        )
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        frame_state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        let style = self
            .interactivity
            .compute_style(global_id, None, window, cx);
        let border = style.border_widths.to_pixels(window.rem_size());
        let padding = style
            .padding
            .to_pixels(bounds.size.into(), window.rem_size());
        let padded_bounds = Bounds::from_corners(
            bounds.origin + point(border.left + padding.left, border.top + padding.top),
            bounds.bottom_right()
                - point(border.right + padding.right, border.bottom + padding.bottom),
        );
        let gap = (f32::from(self.gap.width), f32::from(self.gap.height));
        let viewport_w = f32::from(padded_bounds.size.width);
        let viewport_h = f32::from(padded_bounds.size.height);

        // Everything size-dependent is decided here, from the real bounds;
        // the first column at the start (`sides`).
        let columns = math::Columns::fit(
            viewport_w,
            f32::from(self.tile_width),
            gap.0,
            self.max_gap.map_or(f32::INFINITY, f32::from),
        )
        .mirrored(crate::sides::rtl());
        // Groups that do not hold the tiles, one after the other, group
        // nothing.
        let groups = self
            .groups
            .clone()
            .filter(|g| g.rows.tile_lens().iter().sum::<usize>() == self.item_count);
        let built_from = (
            self.item_count,
            columns,
            gap.1,
            self.heights.revision,
            groups
                .as_ref()
                .map(|g| (g.rows.key(), g.height.to_bits(), g.pack)),
        );
        // The rows before this frame, to find again what was at the top;
        // and the last frame's, with its viewport, for what keeps its place
        // as the grid changes size.
        let (deferred, then, before, last) = match &self.scroll_handle {
            Some(h) => {
                let mut s = h.0.borrow_mut();
                let drawn = s.built_from.is_some();
                let changed = drawn && s.built_from != Some(built_from);
                (
                    s.deferred.take(),
                    s.then.take(),
                    changed.then(|| s.layout.slots.clone()),
                    drawn.then(|| (s.layout.slots.clone(), s.layout.viewport)),
                )
            }
            None => (None, None, None, None),
        };
        let reuse = self
            .scroll_handle
            .as_ref()
            .filter(|h| h.0.borrow().built_from == Some(built_from))
            .map(|h| h.0.borrow().layout.slots.clone());
        let slots = reuse.unwrap_or_else(|| match &groups {
            Some(g) if g.pack => math::Slots::packed(
                columns,
                gap.1,
                g.rows.tile_lens(),
                g.rows.tile_widths(),
                g.height,
                &*self.heights.of,
            ),
            Some(g) => math::Slots::grouped(
                columns,
                gap.1,
                g.rows.tile_lens(),
                g.height,
                &*self.heights.of,
            ),
            None => math::Slots::new(columns, gap.1, self.item_count, &*self.heights.of),
        });
        let cols = columns.cols;
        let content_h = slots.height() + f32::from(padding.top + padding.bottom);
        let content_size = size(padded_bounds.size.width, px(content_h));

        let base = self
            .scroll_handle
            .as_ref()
            .map(|h| h.0.borrow().base_handle.clone());
        // Where the last frame left the view, before it is clamped to the
        // content as it is now.
        let y_before = base.as_ref().map_or(0., |b| f32::from(b.offset().y));
        let memory = self
            .scroll_handle
            .as_ref()
            .map(|h| h.0.borrow().kept.clone())
            .unwrap_or_default();
        let keeps = self.keeps.take();
        let kept = last
            .filter(|(_, (w, h))| {
                crate::elements::kept::resized(*w, viewport_w)
                    || crate::elements::kept::resized(*h, viewport_h)
            })
            .zip(keeps)
            .and_then(|((lines, (_, h)), keeps)| {
                let tiles = keeps(window, cx);
                slots.offset_keeping((&lines, h), &tiles, y_before, viewport_h, &memory)
            });
        let item_count = self.item_count;
        let render_items = &self.render_items;
        let handle = self.scroll_handle.clone();

        self.interactivity.prepaint(
            global_id,
            inspector_id,
            bounds,
            content_size,
            window,
            cx,
            |_style, mut scroll_offset, hitbox, window, cx| {
                let mut y = f32::from(scroll_offset.y);
                if let Some(at) = slots.offset_after(
                    before.as_ref(),
                    y_before,
                    kept.map(|(ix, _, at)| (ix, at)),
                    viewport_h,
                ) {
                    y = at;
                }
                // A scroll asked meanwhile moves what was kept.
                let kept = kept.filter(|_| deferred.is_none());
                match deferred {
                    Some(Deferred::Item { ix, place }) => {
                        let ix = ix.min(item_count.saturating_sub(1));
                        y = slots.offset_for_item(ix, viewport_h, content_h, y, place);
                    }
                    Some(Deferred::Anchor { ix, within }) => {
                        y = slots.offset_for_anchor((ix.min(item_count.saturating_sub(1)), within));
                    }
                    Some(Deferred::Row { ix, within }) => {
                        y = slots.offset_for_row((ix.min(item_count.saturating_sub(1)), within));
                    }
                    Some(Deferred::Heading { group, at_top }) => {
                        y = slots.offset_for_heading(group, at_top, viewport_h, content_h, y);
                    }
                    Some(Deferred::Among { items }) => {
                        if let Some(first) = slots.first_out_of_view(&items, viewport_h, y) {
                            let first = first.min(item_count.saturating_sub(1));
                            y = slots.offset_for_item(
                                first,
                                viewport_h,
                                content_h,
                                y,
                                math::Place::Middle,
                            );
                            if let Some(then) = then {
                                then.next_frame(window);
                            }
                        }
                    }
                    None => {}
                }
                let max_scroll = (content_h - viewport_h).max(0.0);
                y = y.clamp(-max_scroll, 0.0);
                if let Some((ix, share, _)) = kept {
                    memory.put(ix, share, -y);
                }
                if (y - f32::from(scroll_offset.y)).abs() > 0.01 {
                    scroll_offset.y = px(y);
                    if let Some(b) = &base {
                        b.set_offset(point(scroll_offset.x, scroll_offset.y));
                    }
                }

                let visible = slots.visible_rows(y, viewport_h);
                let items_range = if visible.is_empty() {
                    0..0
                } else {
                    slots.items_in(visible.clone())
                };
                if let Some(h) = &handle {
                    let mut state = h.0.borrow_mut();
                    state.built_from = Some(built_from);
                    state.layout = GridLayout {
                        slots: slots.clone(),
                        rows_visible: visible.len(),
                        origin: (
                            f32::from(border.left + padding.left),
                            f32::from(border.top + padding.top * 2.),
                        ),
                        viewport: (viewport_w, viewport_h),
                        shown: items_range.clone(),
                    };
                }
                // Lines without a tile are headings: a grid whose groups are
                // all folded draws them still, the way back to its files.
                if visible.is_empty() {
                    return hitbox;
                }
                let items = render_items(items_range.clone(), cols, window, cx);
                let content_mask = ContentMask::new(bounds);
                window.with_content_mask(Some(content_mask), |window| {
                    for (mut item, ix) in items.into_iter().zip(items_range) {
                        let (x, y) = slots.origin(ix);
                        let origin = padded_bounds.origin
                            + point(
                                px(x) + scroll_offset.x,
                                px(y) + scroll_offset.y + padding.top,
                            );
                        let available = size(
                            AvailableSpace::Definite(px(columns.tile)),
                            AvailableSpace::Definite(px(slots.tile_height(ix))),
                        );
                        item.layout_as_root(available, window, cx);
                        item.prepaint_at(origin, window, cx);
                        frame_state.items.push(item);
                    }
                    let Some(groups) = &groups else {
                        return;
                    };
                    // Draw the pinned band last, including every heading
                    // sharing its line. Each segment owns its own hitbox.
                    let in_place = slots.headings_in(visible);
                    let pinned = slots.pinned_at(y).into_iter().flat_map(|(group, top)| {
                        let alone = !in_place.iter().any(|(_, _, g)| *g == group);
                        slots
                            .peers(group)
                            .map(move |g| (g, HeadingAt::Pinned { alone }, top))
                    });
                    for (group, pin, top) in in_place
                        .iter()
                        .map(|&(_, top, group)| (group, HeadingAt::Place, top))
                        .chain(pinned)
                    {
                        let (x, width, inset) = slots.heading_rect(group);
                        let peers = slots.peers(group);
                        let layout = HeadingLayout {
                            inset,
                            shared: peers.len() > 1,
                            leading: group == peers.start,
                            first_row: peers.start == 0,
                        };
                        let mut item = (groups.heading)(group, pin, layout, window, cx);
                        item.layout_as_root(
                            size(
                                AvailableSpace::Definite(px(width)),
                                AvailableSpace::Definite(px(groups.height)),
                            ),
                            window,
                            cx,
                        );
                        let origin = padded_bounds.origin
                            + point(
                                scroll_offset.x + px(x),
                                px(top) + scroll_offset.y + padding.top,
                            );
                        item.prepaint_at(origin, window, cx);
                        frame_state.items.push(item);
                    }
                });
                hitbox
            },
        )
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        frame_state: &mut Self::RequestLayoutState,
        hitbox: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.interactivity.paint(
            global_id,
            inspector_id,
            bounds,
            hitbox.as_ref(),
            window,
            cx,
            |_, window, cx| {
                for item in &mut frame_state.items {
                    item.paint(window, cx);
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::math::*;

    /// Five 100 px tiles a row; every fourth name needs a taller tile.
    fn slots(count: usize) -> Slots {
        let columns = Columns::fit(600., 100., 12., 40.);
        Slots::new(
            columns,
            8.,
            count,
            |ix| if ix % 4 == 0 { 170. } else { 140. },
        )
    }

    #[test]
    fn adjacent_folder_groups_share_a_line_only_when_whole() {
        let c = Columns::fit(480., 100., 12., 40.);
        let lens = [1, 2, 3, 0, 5, 1, 1];
        let slots = Slots::packed(
            c,
            8.,
            &lens,
            &lens,
            30.,
            |i| {
                if i == 2 { 170. } else { 140. }
            },
        );
        assert_eq!(slots.peers(1), 0..2);
        assert_eq!(slots.peers(2), 2..3);
        assert_eq!(slots.peers(3), 3..4);
        assert_eq!(slots.peers(4), 4..5);
        assert_eq!(slots.peers(5), 5..7);
        assert_eq!(slots.rows(), 10);
        assert_eq!(
            slots.headings_in(0..3),
            vec![(0, 0., 0), (0, 0., 1), (2, 208., 2)]
        );
        assert_eq!(slots.items_in(1..2), 0..3);
        assert_eq!(slots.origin(1), (130., 34.));
        assert_eq!(slots.tile_at(134., 40.), Some(1));
        assert_eq!(slots.covered((132., 350.), (40., 50.)), vec![1, 2]);
        assert_eq!(slots.below(1), Some(4));
        assert_eq!(slots.above(4), Some(1));
        assert_eq!(slots.at_column(0, slots.column_of(4)), 1);
        assert_eq!(slots.pinned_at(-40.), Some((0, 40.)));
        assert_eq!(slots.pinned_at(-200.), Some((0, 178.)));
        assert_eq!(
            slots.offset_for_heading(1, true, 160., slots.height(), -200.),
            0.
        );
        let separate = Slots::grouped(c, 8., &lens, 30., |_| 140.);
        assert_eq!(separate.rows(), 14);
        assert_eq!(separate.peers(1), 1..2);
    }

    #[test]
    fn packed_headings_cover_the_view_and_follow_mirrored_tiles() {
        for mirrored in [false, true] {
            let c = Columns::fit(480., 100., 12., 16.).mirrored(mirrored);
            let slots = Slots::packed(c, 8., &[1, 2, 1], &[1, 2, 1], 30., |_| 140.);
            let mut total = 0.;
            for (group, tile) in [0, 1, 3].into_iter().enumerate() {
                let (x, w, inset) = slots.heading_rect(group);
                let left = slots.origin(tile).0;
                assert_eq!(
                    if mirrored {
                        x + w - inset - 100.
                    } else {
                        x + inset
                    },
                    left
                );
                assert_eq!(slots.tile_at(left + 10., 42.), Some(tile));
                total += w;
            }
            assert_eq!(total, 480.);
        }
    }

    #[test]
    fn packing_reflows_without_losing_tiles_or_folded_headings() {
        let groups = [1, 2, 1, 0, 0, 7, 3, 2, 1];
        for cols in 1..=10 {
            let c = Columns::fit(cols as f32 * 112., 100., 12., 16.);
            let slots = Slots::packed(c, 8., &groups, &groups, 30., |_| 140.);
            assert_eq!(slots.headings_in(0..slots.rows()).len(), groups.len());
            for i in 0..groups.iter().sum() {
                let (x, y) = slots.origin(i);
                assert_eq!(slots.tile_at(x + 1., y + 1.), Some(i));
            }
            assert_eq!(slots.peers(3), 3..4);
            assert_eq!(slots.peers(4), 4..5);
        }
    }

    /// A group folded on a line groups share keeps the columns it took
    /// open (#70): no heading of the line moves, nothing is drawn under
    /// it, and a key going down its column lands beside it.
    #[test]
    fn a_folded_group_keeps_its_columns_on_a_shared_line() {
        // Six columns of 112 px: a line of a's six tiles, then groups of
        // 1, 2, 1 and 2 tiles sharing one.
        let c = Columns::fit(6. * 112., 100., 12., 16.);
        let widths = [6, 1, 2, 1, 2];
        let open = Slots::packed(c, 8., &widths, &widths, 30., |_| 140.);
        // The second of them, c, folded: it draws none, and takes two.
        let folded = Slots::packed(c, 8., &[6, 1, 0, 1, 2], &widths, 30., |_| 140.);
        for slots in [&open, &folded] {
            assert_eq!(slots.peers(0), 0..1);
            assert_eq!(slots.peers(1), 1..5, "one line still");
            assert_eq!(slots.rows(), 4, "a's heading and row, the line's");
        }
        for group in 1..5 {
            assert_eq!(open.heading_rect(group), folded.heading_rect(group));
        }
        // Folded, d's tile (7) is in its column, the fourth, where it is
        // open (9); e's after it.
        assert_eq!(folded.column_of(7), 3);
        assert_eq!(folded.origin(7), open.origin(9));
        assert_eq!(folded.origin(9), open.origin(11));
        let y = folded.origin(6).1 + 1.;
        let x = |col: usize| c.left + col as f32 * c.pitch + 10.;
        assert_eq!(folded.tile_at(x(0), y), Some(6));
        assert_eq!(folded.tile_at(x(1), y), None, "under the folded group");
        assert_eq!(folded.tile_at(x(2), y), None);
        assert_eq!(folded.tile_at(x(3), y), Some(7));
        assert_eq!(folded.covered((x(0), x(5)), (y, y + 1.)), vec![6, 7, 8, 9]);
        // Down a's columns: in c's, folded, the tile before it, b's; in
        // d's, d's tile.
        assert_eq!(folded.below(1), Some(6));
        assert_eq!(folded.below(2), Some(6));
        assert_eq!(folded.below(3), Some(7));
        assert_eq!(folded.above(8), Some(4), "e's first tile, under a's fifth");
        // Up from c's heading, folded: a's tile in its column.
        assert_eq!(folded.over_heading(2), Some(Over::Tile(1)));
        assert_eq!(folded.over_heading(0), None);
        for i in 0..10 {
            let (x, y) = folded.origin(i);
            assert_eq!(folded.tile_at(x + 1., y + 1.), Some(i));
        }
        // Every group of the line folded: no tiles line, and what is under
        // it reaches its headings.
        let all = Slots::packed(c, 8., &[6, 0, 0, 0, 0, 3], &[6, 1, 2, 1, 2, 3], 30., |_| {
            140.
        });
        assert_eq!(all.peers(1), 1..5);
        assert_eq!(all.over_heading(5), Some(Over::Heading(1)));
        // Folded wider than what is left, a group ends the line as it
        // would open.
        let wide = Slots::packed(c, 8., &[1, 0, 1], &[1, 6, 1], 30., |_| 140.);
        assert_eq!(wide.peers(0), 0..1);
        assert_eq!(wide.peers(1), 1..2);
    }

    #[test]
    fn spare_width_goes_to_the_gutters_up_to_a_cap() {
        // Five tiles with 12 px gutters need 560; the other 40 are shared.
        let columns = Columns::fit(600., 100., 12., 40.);
        assert_eq!((columns.cols, columns.pitch, columns.left), (5, 120., 0.));
        // Capped at 16 px, the slots take 580 and the margins the rest.
        let capped = Columns::fit(600., 100., 12., 16.);
        assert_eq!((capped.cols, capped.pitch, capped.left), (5, 116., 10.));
        // A pane narrower than one slot still holds a column.
        let narrow = Columns::fit(50., 100., 12., 40.);
        assert_eq!((narrow.cols, narrow.pitch, narrow.left), (1, 112., 0.));
    }

    /// Mirrored, the first column is at the right: every tile is drawn
    /// reflected, and a point is told the tile drawn under it.
    #[test]
    fn mirrored_columns_run_from_the_right() {
        let columns = Columns::fit(600., 100., 12., 16.).mirrored(true);
        let slots = Slots::new(columns, 8., 12, |_| 140.);
        let plain = Slots::new(columns.mirrored(false), 8., 12, |_| 140.);
        for ix in 0..12 {
            let (x, y) = slots.origin(ix);
            let (left, top) = plain.origin(ix);
            assert_eq!((x, y), (600. - left - 100., top), "{ix}");
            // The middle of what is drawn is that tile.
            assert_eq!(slots.tile_at(x + 50., y + 10.), Some(ix), "{ix}");
        }
        // Capped gutters leave 10 px margins: the first tile's picture
        // starts 18 px from the right (the margin and half a gutter), where
        // a heading's words do.
        assert_eq!(slots.origin(0).0 + 100., 600. - slots.left());
        assert_eq!(slots.left(), 18.);
        // A band over the right end covers the first column, not the last.
        let y = slots.origin(0).1;
        assert_eq!(slots.covered((560., 590.), (y, y + 1.)), vec![0]);
        // The gutters belong to no tile, mirrored too.
        assert_eq!(slots.tile_at(595., y + 10.), None);
    }

    #[test]
    fn a_row_is_as_tall_as_its_tallest_tile() {
        // Items 0 and 4 are tall: both are in the first row. The second row
        // (5..10) holds item 8, the third (10..12) only short ones.
        let slots = slots(12);
        assert_eq!(
            (
                slots.row_height(0),
                slots.row_height(1),
                slots.row_height(2)
            ),
            (170., 170., 140.)
        );
        // A tile keeps its own height inside a taller row.
        assert_eq!((slots.tile_height(0), slots.tile_height(1)), (170., 140.));
        assert!(slots.tile_height(12) < 1., "past the last tile");
        assert_eq!((slots.rows(), slots.height()), (3, 178. + 178. + 148.));
        assert_eq!(slots.origin(0), (10., 4.));
        assert_eq!(slots.origin(6), (130., 182.));
        assert_eq!(slots.origin(10), (10., 360.));
        let empty = Slots::new(Columns::fit(600., 100., 12., 40.), 8., 0, |_| 140.);
        assert_eq!((empty.rows(), empty.height()), (0, 0.));
    }

    #[test]
    fn gutters_belong_to_no_tile() {
        let slots = slots(12);
        assert_eq!(slots.tile_at(10., 4.), Some(0));
        assert_eq!(slots.tile_at(109., 173.), Some(0));
        assert_eq!(slots.tile_at(9., 50.), None, "left of the tile");
        assert_eq!(slots.tile_at(115., 50.), None, "between two tiles");
        assert_eq!(slots.tile_at(50., 176.), None, "between two rows");
        assert_eq!(slots.tile_at(130., 143.), Some(1));
        assert_eq!(slots.tile_at(130., 150.), None, "below a short tile");
        assert_eq!(slots.tile_at(130., 182.), Some(6));
        assert_eq!(slots.tile_at(50., 499.), Some(10), "the short last row");
        assert_eq!(slots.tile_at(50., 501.), None);
        assert_eq!(slots.tile_at(50., 5000.), None, "below the content");
        assert_eq!(slots.tile_at(601., 50.), None, "beside the last column");
        assert_eq!(Slots::default().tile_at(5., 5.), None, "before any layout");
        // Capped gutters leave a margin, which is no tile either.
        let capped = Slots::new(Columns::fit(600., 100., 12., 16.), 8., 12, |_| 140.);
        assert_eq!(capped.tile_at(12., 50.), None);
        assert_eq!(capped.tile_at(18., 50.), Some(0));
    }

    #[test]
    fn a_band_selects_the_tiles_it_touches() {
        let slots = slots(12);
        assert!(
            slots.covered((111., 128.), (0., 300.)).is_empty(),
            "in a gutter"
        );
        assert_eq!(slots.covered((105., 135.), (100., 176.)), vec![0, 1]);
        assert_eq!(
            slots.covered((105., 135.), (150., 176.)),
            vec![0],
            "under the short tile, beside the tall one"
        );
        assert_eq!(slots.covered((105., 135.), (100., 182.)), vec![0, 1, 5, 6]);
        assert_eq!(slots.covered((-50., 5000.), (0., 10.)), vec![0, 1, 2, 3, 4]);
        assert_eq!(slots.covered((0., 50.), (175., 9000.)), vec![5, 10]);
        assert!(
            slots.covered((0., 9.), (0., 300.)).is_empty(),
            "the left margin"
        );
        assert!(slots.covered((0., 50.), (9000., 9900.)).is_empty(), "below");
        assert!(Slots::default().covered((0., 9.), (0., 9.)).is_empty());
    }

    #[test]
    fn visible_rows_follow_the_offset() {
        let slots = slots(50); // ten rows of 178
        assert_eq!(slots.visible_rows(0.0, 400.0), 0..3);
        assert_eq!(slots.visible_rows(-178.0, 356.0), 1..3);
        assert_eq!(slots.visible_rows(-400.0, 400.0), 2..5);
        assert_eq!(slots.visible_rows(-1700.0, 400.0), 9..10, "clamped to rows");
        assert_eq!(Slots::default().visible_rows(0.0, 400.0), 0..0);
    }

    #[test]
    fn reflow_keeps_the_first_visible_item() {
        let wide = slots(50);
        // Scrolled 30 px into the third row: item 10 is at the top.
        let anchor = wide.anchor(-(2. * 178. + 30.));
        assert_eq!(anchor, (10, 30.));
        // Three columns now: item 10 is in the fourth row (9..12).
        let narrow = Slots::new(Columns::fit(340., 100., 12., 40.), 8., 50, |_| 140.);
        assert_eq!(narrow.columns.cols, 3);
        let y = narrow.offset_for_anchor(anchor);
        assert!((y - -(3. * 148. + 30.)).abs() < 1e-3);
        assert_eq!(narrow.anchor(y).0, 9);
        // Nothing changed: the offset is what it was.
        assert!((wide.offset_for_anchor(anchor) - -(2. * 178. + 30.)).abs() < 1e-3);
        // The list shrank under the view: the last row, not past it.
        let short = slots(7);
        assert_eq!(short.anchor(short.offset_for_anchor((40, 0.))).0, 5);
    }

    #[test]
    fn a_grid_changing_size_keeps_the_first_kept_tile_in_view_where_it_was() {
        // Rows 100 tall, five a row, then three; the view 500 tall from
        // 200: tile 21 is wholly in view, its middle halfway down.
        let wide = Slots::new(Columns::fit(600., 100., 12., 40.), 0., 60, |_| 100.);
        let narrow = Slots::new(Columns::fit(340., 100., 12., 40.), 0., 60, |_| 100.);
        assert_eq!((wide.columns.cols, narrow.columns.cols), (5, 3));
        let memory = crate::elements::kept::Memory::default();
        let y = |now: &Slots, before, items: &[(usize, usize)], y, h| {
            now.offset_keeping(before, items, y, h, &memory)
                .map(|(ix, _, y)| (ix, y))
        };
        // In the eighth row now (21..24), halfway down still.
        assert_eq!(
            y(&narrow, (&wide, 500.), &[(21, 21)], -200., 500.),
            Some((21, -500.))
        );
        // Back as wide, back where it was.
        assert_eq!(
            y(&wide, (&narrow, 500.), &[(21, 21)], -500., 500.),
            Some((21, -200.))
        );
        // Out of view, a tile is passed over; none in view, none kept.
        assert_eq!(
            y(&narrow, (&wide, 500.), &[(50, 50), (21, 21)], -200., 500.),
            Some((21, -500.))
        );
        assert_eq!(y(&narrow, (&wide, 500.), &[(50, 50)], -200., 500.), None);
        // Half as tall, it is halfway down that.
        assert_eq!(
            y(&wide, (&wide, 500.), &[(21, 21)], -200., 250.),
            Some((21, -325.))
        );
        // Drawn as tile 21, tile 40 now (files came before it in that
        // frame): judged where it was drawn, wholly in view there, and kept
        // where it is, halfway down; tile 40 was never in that view.
        assert_eq!(y(&narrow, (&wide, 500.), &[(40, 40)], -200., 500.), None);
        assert_eq!(
            y(&narrow, (&wide, 500.), &[(21, 40)], -200., 500.),
            Some((40, -1100.))
        );
    }

    #[test]
    fn a_kept_tile_stays_wholly_in_view_with_its_gutter() {
        // Gutters 8 tall, so rows 108 apart: the fifth row (tiles 20..25)
        // is the band 432..540, its tiles drawn 4 into it, wholly in a view
        // 540 tall from 0. Halved, it stays whole as a key reads it.
        let slots = Slots::new(Columns::fit(600., 100., 12., 40.), 8., 60, |_| 100.);
        let memory = crate::elements::kept::Memory::default();
        let (ix, _, y) = slots
            .offset_keeping((&slots, 540.), &[(20, 20)], 0., 300., &memory)
            .unwrap();
        assert_eq!(ix, 20);
        assert!(slots.shows_whole(20, 300., y), "{y}");
    }

    #[test]
    fn scroll_to_item_is_minimal_unless_strict() {
        // viewport 400, 4 columns, 100 items -> 25 rows of 100
        let slots = Slots::new(Columns::fit(448., 100., 12., 40.), 0., 100, |_| 100.);
        assert_eq!(slots.columns.cols, 4);
        let at = |ix, current, place| slots.offset_for_item(ix, 400., 2500., current, place);
        // Already visible: unchanged.
        assert!((at(5, 0., Place::Nearest) - 0.).abs() < 1e-6);
        // Below the viewport: the row lands at the bottom.
        assert!((at(20, 0., Place::Nearest) - -200.).abs() < 1e-6);
        // Above the viewport: the row lands at the top.
        assert!((at(4, -500., Place::Nearest) - -100.).abs() < 1e-6);
        // Top: always the top.
        assert!((at(20, 0., Place::Top) - -500.).abs() < 1e-6);
        // Clamped to the content.
        assert!((at(99, 0., Place::Top) - -2100.).abs() < 1e-6);
    }

    /// Groups of 3 and 7 tiles, five a row, headings 30 tall: H0 0..30,
    /// tiles 0..3 30..178, H1 178..208, tiles 3..8 208..356, 8..10
    /// 356..504.
    fn grouped() -> Slots {
        Slots::grouped(Columns::fit(600., 100., 12., 40.), 8., &[3, 7], 30., |_| {
            140.
        })
    }

    /// A view at its very top stays there as a group arrives above the
    /// first (a new day's), whether the lines were only rebuilt or the
    /// grid changed size too, keeping the cursor's tile; scrolled down, it
    /// keeps its place as before.
    #[test]
    fn a_view_at_its_very_top_shows_a_group_arriving_above() {
        let columns = || Columns::fit(600., 100., 12., 40.);
        let before = grouped();
        let now = Slots::grouped(columns(), 8., &[1, 3, 7], 30., |_| 140.);
        assert_eq!(now.offset_after(Some(&before), 0., None, 500.), Some(0.));
        // Resized meanwhile, the cursor on what was first, now second.
        let memory = crate::elements::kept::Memory::default();
        let kept = now
            .offset_keeping((&before, 500.), &[(0, 1)], 0., 480., &memory)
            .map(|(ix, _, at)| (ix, at));
        assert!(
            kept.is_some_and(|(_, at)| at < 0.),
            "kept alone, it would scroll"
        );
        assert_eq!(now.offset_after(Some(&before), 0., kept, 480.), Some(0.));
        // Scrolled down, what was at the top stays there.
        let y = now.offset_after(Some(&before), -212., None, 500.);
        assert_eq!(y, Some(now.offset_for_anchor(before.anchor(-212.))));
        assert!(y.is_some_and(|y| y < 0.), "not taken to the top");
        assert_eq!(now.offset_after(None, 0., None, 500.), None);
        // A tab left at its very top comes back there, headings shown.
        assert_eq!(now.offset_for_anchor(crate::view::VERY_TOP), 0.);
    }

    #[test]
    fn each_group_starts_a_row_under_its_heading() {
        let slots = grouped();
        assert_eq!((slots.rows(), slots.height()), (5, 504.));
        assert_eq!(slots.origin(0), (10., 34.));
        assert_eq!(slots.origin(3), (10., 212.), "a row of its own");
        assert_eq!(slots.origin(4), (130., 212.));
        assert_eq!(slots.origin(8), (10., 360.));
        assert_eq!((slots.row_height(0), slots.row_height(1)), (30., 140.));
        assert_eq!(slots.tile_at(250., 40.), Some(2));
        assert_eq!(slots.tile_at(370., 40.), None, "past a group's short row");
        assert_eq!(slots.tile_at(50., 20.), None, "a heading is no tile");
        assert_eq!(slots.heading_at(10.), Some(0));
        assert_eq!(slots.heading_at(190.), Some(1));
        assert_eq!(slots.heading_at(100.), None);
        assert_eq!(
            slots.covered((0., 600.), (0., 600.)),
            (0..10).collect::<Vec<_>>()
        );
        assert!(
            slots.covered((0., 600.), (179., 207.)).is_empty(),
            "a heading"
        );
        assert_eq!(slots.items_in(0..2), 0..3);
        assert_eq!(slots.items_in(2..4), 3..8);
        assert_eq!(slots.items_in(0..1), 0..0, "a heading alone");
        assert_eq!(slots.headings_in(0..5), vec![(0, 0., 0), (2, 178., 1)]);
        assert_eq!(slots.left(), 10.);
        // Not grouped: no heading anywhere.
        let flat = Slots::new(Columns::fit(600., 100., 12., 40.), 8., 10, |_| 140.);
        assert!(flat.headings_in(0..2).is_empty());
        assert_eq!(flat.pinned_at(-50.), None);
    }

    /// A folded group is its heading alone, between the others: H0 0..30,
    /// tiles 0..3 30..178, H1 (folded) 178..208, H2 208..238, tiles 3..8
    /// 238..386, 8..10 386..534.
    #[test]
    fn a_folded_group_is_a_heading_between_rows() {
        let slots = Slots::grouped(
            Columns::fit(600., 100., 12., 40.),
            8.,
            &[3, 0, 7],
            30.,
            |_| 140.,
        );
        assert_eq!((slots.rows(), slots.height()), (6, 534.));
        assert_eq!(slots.origin(3), (10., 242.));
        assert_eq!(slots.below(1), Some(4), "past both headings");
        assert_eq!(slots.above(4), Some(1));
        assert_eq!(
            slots.headings_in(0..6),
            vec![(0, 0., 0), (2, 178., 1), (3, 208., 2)]
        );
        assert_eq!(slots.items_in(2..4), 0..0, "two headings");
        // The next heading pushes the folded one up.
        assert_eq!(slots.pinned_at(-200.), Some((1, 178.)));
    }

    /// Every group folded: no tile, and every heading a line drawn, the
    /// way back to the files.
    #[test]
    fn folded_headings_at_the_top_are_kept_whole() {
        // Groups of 0, 0 and 7 tiles, five a row: headings at 0, 30 and 60,
        // rows at 90 and 238.
        let folded = |width| {
            Slots::grouped(
                Columns::fit(width, 100., 12., 40.),
                8.,
                &[0, 0, 7],
                30.,
                |_| 140.,
            )
        };
        let (wide, narrow) = (folded(600.), folded(340.));
        assert_eq!((wide.columns.cols, narrow.columns.cols), (5, 3));
        // What a reflow keeps is told from the first row, across the three
        // headings over it: the view at the top, or at the second heading,
        // stays there.
        assert_eq!(wide.anchor(0.), (0, -60.));
        for y in [0., -30., -45., -100.] {
            let anchor = wide.anchor(y);
            assert!((wide.offset_for_anchor(anchor) - y).abs() < 1e-3, "{y}");
            assert!((narrow.offset_for_anchor(anchor) - y).abs() < 1e-3, "{y}");
        }
        // What a fold keeps is the line at the very top: a heading by its
        // group, which the first tile would not tell apart; a row as far
        // into it.
        assert_eq!(wide.top(0.), Some(Top::Heading(0)));
        assert_eq!(wide.top(-30.), Some(Top::Heading(1)));
        assert_eq!(wide.top(-45.), Some(Top::Heading(1)));
        assert_eq!(wide.top(-100.), Some(Top::Row(0, 10.)));
        assert_eq!(wide.top(-250.), Some(Top::Row(5, 12.)));
        assert!((wide.offset_for_row((0, 10.)) - -100.).abs() < 1e-3);
        assert!((wide.offset_for_row((6, 12.)) - -250.).abs() < 1e-3);
        assert!(
            (wide.offset_for_row((0, 900.)) - -237.).abs() < 1e-3,
            "within its row"
        );
        assert_eq!(Slots::default().top(0.), None);
    }

    #[test]
    fn every_group_folded_is_its_headings() {
        let slots = Slots::grouped(
            Columns::fit(600., 100., 12., 40.),
            8.,
            &[0, 0, 0],
            30.,
            |_| 140.,
        );
        assert_eq!((slots.rows(), slots.height()), (3, 90.));
        let visible = slots.visible_rows(0., 200.);
        assert_eq!(visible, 0..3);
        assert_eq!(slots.items_in(visible.clone()), 0..0);
        assert_eq!(
            slots.headings_in(visible),
            vec![(0, 0., 0), (1, 30., 1), (2, 60., 2)]
        );
    }

    /// A heading the keys stop on is brought into view moving the least:
    /// from below, to the bottom; from above or under the pinned one, to
    /// the top, where it is drawn in place; in view, nothing moves.
    #[test]
    fn a_heading_is_brought_into_view() {
        let slots = grouped();
        let at = |group, current| slots.offset_for_heading(group, false, 200., 504., current);
        assert!((at(1, 0.) - -8.).abs() < 1e-3, "from below");
        assert!((at(1, -300.) - -178.).abs() < 1e-3, "from above");
        assert!((at(1, -160.) - -178.).abs() < 1e-3, "under the pinned one");
        assert!((at(1, -178.) - -178.).abs() < 1e-3, "at the top already");
        assert!((at(1, -100.) - -100.).abs() < 1e-3, "in view");
        assert!((at(0, -50.) - 0.).abs() < 1e-3);
        assert!((at(7, -50.) - -50.).abs() < 1e-3, "no such group");
        let top = |group, current| slots.offset_for_heading(group, true, 200., 504., current);
        assert!(
            (top(1, -100.) - -178.).abs() < 1e-3,
            "in view, put at the top"
        );
    }

    /// Up and Down go to the tile drawn over or under, past a heading, or
    /// to the last of a shorter row.
    #[test]
    fn the_tile_above_or_below_is_the_one_drawn_there() {
        let slots = grouped();
        assert_eq!(slots.below(1), Some(4), "past the heading, in its column");
        assert_eq!(slots.below(2), Some(5));
        assert_eq!(slots.below(5), Some(9), "the last of a shorter row");
        assert_eq!(slots.below(9), None);
        assert_eq!(slots.above(4), Some(1));
        assert_eq!(slots.above(3), Some(0));
        assert_eq!(slots.above(0), None);
        assert_eq!(slots.above(9), Some(4));
        // Not grouped, as the columns go.
        let flat = Slots::new(Columns::fit(600., 100., 12., 40.), 8., 12, |_| 140.);
        assert_eq!(
            (flat.below(1), flat.below(7), flat.below(11)),
            (Some(6), Some(11), None)
        );
        assert_eq!((flat.above(6), flat.above(4)), (Some(1), None));
    }

    #[test]
    fn a_heading_at_the_top_is_pinned_and_comes_back() {
        let slots = grouped();
        // Wholly in its place: drawn there, nothing pinned.
        assert_eq!(slots.pinned_at(0.), None);
        assert_eq!(slots.pinned_at(-50.), Some((0, 50.)));
        // The next heading, arriving, pushes it up.
        assert_eq!(slots.pinned_at(-160.), Some((0, 148.)));
        assert_eq!(slots.pinned_at(-200.), Some((1, 200.)));
        // What a reflow keeps is under the pinned heading: at the very top,
        // the first row; a heading there told from its group's first row.
        assert_eq!(slots.anchor(0.), (0, 0.));
        assert!(slots.offset_for_anchor((0, 0.)).abs() < 1e-3);
        assert_eq!(slots.anchor(-188.), (3, 10.));
        assert!((slots.offset_for_anchor((3, 10.)) - -188.).abs() < 1e-3);
        assert_eq!(slots.anchor(-160.), (3, -18.));
        assert!((slots.offset_for_anchor((3, -18.)) - -160.).abs() < 1e-3);
        // Grouped from a view at the top of the tiles not grouped: the top.
        let flat = Slots::new(Columns::fit(600., 100., 12., 40.), 8., 10, |_| 140.);
        assert!(slots.offset_for_anchor(flat.anchor(0.)).abs() < 1e-3);
        // A row brought into view from above stops under the pinned
        // heading; from below, at the bottom.
        let at = |ix, current, place| slots.offset_for_item(ix, 200., 504., current, place);
        assert!((at(4, -300., Place::Nearest) - -178.).abs() < 1e-3);
        assert!((at(0, -300., Place::Top) - 0.).abs() < 1e-3);
        assert!((at(8, 0., Place::Nearest) - -304.).abs() < 1e-3);
        assert!(
            (at(4, -178., Place::Nearest) - -178.).abs() < 1e-3,
            "in view"
        );
    }

    /// A row brought to the middle has as much above it as below, unless
    /// it is in view already or an end of the content stops it.
    #[test]
    fn scroll_to_item_middle_centres_what_is_out_of_view() {
        // viewport 400, 4 columns, 100 items -> 25 rows of 100
        let slots = Slots::new(Columns::fit(448., 100., 12., 40.), 0., 100, |_| 100.);
        let at = |ix, current| slots.offset_for_item(ix, 400., 2500., current, Place::Middle);
        // Wholly in view: nothing moves.
        assert!((at(5, 0.) - 0.).abs() < 1e-6);
        // Below: row 10 (top 1000) with 150 above it and 150 below.
        assert!((at(40, 0.) - -850.).abs() < 1e-6);
        // Above: the same.
        assert!((at(40, -2000.) - -850.).abs() < 1e-6);
        // Partly in view: in the middle too.
        assert!((at(16, 0.) - -250.).abs() < 1e-6);
        // Near the ends: as near the middle as they let it.
        assert!((at(0, -900.) - 0.).abs() < 1e-6);
        assert!((at(99, 0.) - -2100.).abs() < 1e-6);
    }

    /// What a rename moved is brought into view only when none of it is
    /// wholly in view: then the first, whichever came first in the asking.
    #[test]
    fn a_rename_brings_the_first_tile_in_only_when_none_is_in_view() {
        // viewport 400, 4 columns, 100 items -> 25 rows of 100: rows 0 to 3
        // (items 0 to 15) wholly in view at the top.
        let slots = Slots::new(Columns::fit(448., 100., 12., 40.), 0., 100, |_| 100.);
        let first = |items: &[usize], current| slots.first_out_of_view(items, 400., current);
        assert_eq!(first(&[60, 7, 90], 0.), None, "one is in view");
        assert_eq!(first(&[90, 60], 0.), Some(60));
        // Row 4 (items 16 to 19) cut at the bottom 50 px down.
        assert_eq!(first(&[18], -50.), Some(18));
        assert_eq!(first(&[], 0.), None);
    }
}
