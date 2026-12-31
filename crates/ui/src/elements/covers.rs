//! What the Games view shows, top to bottom, scrolled as one: the game
//! played last on a strip as wide as the view, a row of those played
//! recently, and all of them on a grid of covers, virtualized by row
//! (ADR-184). As in [`uniform_grid`](super::uniform_grid), everything that
//! depends on the width is decided in `prepaint`, from the real bounds:
//! how many columns there are, how wide a cover grows to fill them, and
//! how many games the recent row has room for.
//!
//! Every part is as tall as `math::Spec` says, so where one is takes no
//! walk: `math::Plan` is that arithmetic, asked by the keys too.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Element, ElementId, GlobalElementId,
    Hitbox, InspectorElementId, InteractiveElement, Interactivity, IntoElement, LayoutId, Overflow,
    Pixels, ScrollHandle, StatefulInteractiveElement, StyleRefinement, Styled, Window, point, px,
    size,
};

/// Pure layout math, testable without a window.
pub mod math {
    use std::ops::Range;

    /// What there is to lay out, at sizes that do not depend on the width.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Spec {
        /// The least width of a cover; what is left of a row widens them.
        pub cover: f32,
        /// What is under a cover: its name and a line of details.
        pub label: f32,
        /// Around everything, between two covers, and between two rows.
        pub margin: f32,
        /// What a cover's highlight takes around it: the headings and the
        /// strip stand as far in, flush with the covers.
        pub frame: f32,
        pub gap: f32,
        pub row_gap: f32,
        /// The strip of the game played last, where it is wide and where
        /// it is narrow (under `narrow_below`); none is drawn of no height.
        pub hero: (f32, f32),
        pub narrow_below: f32,
        /// A section's heading; none is drawn of no height.
        pub heading: f32,
        /// How many games were played recently, and how many there are.
        pub recent: usize,
        pub count: usize,
        /// The columns run from the right (`sides`).
        pub mirrored: bool,
    }

    /// A cover is two wide by three tall, as every launcher's are.
    pub const TALL: f32 = 1.5;

    /// A part of the view.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Part {
        Hero,
        RecentHeading,
        /// The `n`th game played recently.
        Recent(usize),
        AllHeading,
        /// The `n`th game of the order.
        Game(usize),
    }

    /// Where a part is, in the content's coordinates.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Rect {
        pub x: f32,
        pub y: f32,
        pub width: f32,
        pub height: f32,
    }

    /// How a part asked for is brought into view.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Bring {
        /// Moved the least, unless it is wholly in view.
        Nearest,
        /// In the middle, unless it is wholly in view.
        Middle,
    }

    /// The view laid out in a width.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Plan {
        spec: Spec,
        width: f32,
        pub cols: usize,
        /// A cover's width as drawn.
        pub cover: f32,
        /// How many games the recent row shows: one row, never two.
        pub recent: usize,
        hero: f32,
        recent_top: f32,
        all_top: f32,
        grid_top: f32,
    }

    impl Plan {
        pub fn new(width: f32, spec: Spec) -> Self {
            let inner = (width - 2. * spec.margin).max(1.);
            let least = (spec.cover + spec.gap).max(1.);
            let cols = (((inner + spec.gap) / least).floor() as usize).max(1);
            // Whole pixels, so no cover is drawn between two; never wider
            // than the view.
            let cover = ((inner - spec.gap * (cols - 1) as f32) / cols as f32)
                .floor()
                .max(1.);
            let recent = spec.recent.min(cols);
            let hero = if width < spec.narrow_below {
                spec.hero.1
            } else {
                spec.hero.0
            };
            let mut top = spec.margin;
            if hero > 0. {
                top += hero + spec.row_gap;
            }
            let recent_top = top;
            if recent > 0 {
                top += spec.heading + cover * TALL + spec.label + spec.row_gap;
            }
            let mut plan = Plan {
                spec,
                width,
                cols,
                cover,
                recent,
                hero,
                recent_top,
                all_top: top,
                grid_top: top,
            };
            if plan.headed() {
                plan.grid_top += spec.heading;
            }
            plan
        }

        /// Whether the grid is under a heading: beside nothing else, it
        /// needs none.
        fn headed(&self) -> bool {
            self.spec.count > 0 && (self.recent > 0 || self.hero > 0.)
        }

        /// From one row of the grid to the next.
        fn pitch(&self) -> f32 {
            self.tile_height() + self.spec.row_gap
        }

        pub fn tile_height(&self) -> f32 {
            self.cover * TALL + self.spec.label
        }

        pub fn rows(&self) -> usize {
            self.spec.count.div_ceil(self.cols.max(1))
        }

        pub fn height(&self) -> f32 {
            let rows = self.rows();
            if rows == 0 {
                return self.all_top;
            }
            self.grid_top + rows as f32 * self.pitch() - self.spec.row_gap + self.spec.margin
        }

        fn column(&self, col: usize) -> f32 {
            let x = self.spec.margin + col as f32 * (self.cover + self.spec.gap);
            if self.spec.mirrored {
                self.width - x - self.cover
            } else {
                x
            }
        }

        fn band(&self, y: f32, height: f32) -> Rect {
            Rect {
                x: self.spec.margin + self.spec.frame,
                y,
                width: (self.width - 2. * (self.spec.margin + self.spec.frame)).max(1.),
                height,
            }
        }

        fn tile(&self, col: usize, y: f32) -> Rect {
            Rect {
                x: self.column(col),
                y,
                width: self.cover,
                height: self.tile_height(),
            }
        }

        pub fn rect(&self, part: Part) -> Rect {
            match part {
                Part::Hero => self.band(self.spec.margin, self.hero),
                Part::RecentHeading => self.band(self.recent_top, self.spec.heading),
                Part::Recent(n) => self.tile(n, self.recent_top + self.spec.heading),
                Part::AllHeading => self.band(self.all_top, self.spec.heading),
                Part::Game(ix) => {
                    let cols = self.cols.max(1);
                    self.tile(ix % cols, self.grid_top + (ix / cols) as f32 * self.pitch())
                }
            }
        }

        /// Whether the strip is the narrow one.
        pub fn narrow(&self) -> bool {
            self.width < self.spec.narrow_below
        }

        /// The games a view `height` tall scrolled `down` shows, wholly or
        /// in part.
        pub fn games(&self, down: f32, height: f32) -> Range<usize> {
            let pitch = self.pitch();
            let first = ((down - self.grid_top) / pitch).floor().max(0.) as usize;
            let last = ((down + height - self.grid_top) / pitch).ceil().max(0.) as usize;
            let of = |row: usize| (row * self.cols).min(self.spec.count);
            of(first)..of(last).max(of(first))
        }

        /// Everything a view `height` tall scrolled `down` shows.
        pub fn shown(&self, down: f32, height: f32) -> Vec<Part> {
            let seen = |part: &Part| {
                let at = self.rect(*part);
                at.y < down + height && at.y + at.height > down
            };
            let mut above = Vec::new();
            if self.hero > 0. {
                above.push(Part::Hero);
            }
            if self.recent > 0 {
                above.push(Part::RecentHeading);
                above.extend((0..self.recent).map(Part::Recent));
            }
            if self.headed() {
                above.push(Part::AllHeading);
            }
            above
                .into_iter()
                .filter(seen)
                .chain(self.games(down, height).map(Part::Game))
                .collect()
        }

        /// How far down a view `height` tall, now `down`, goes to show
        /// `part`. The first rows come with what is over them where it
        /// all fits: their heading, and the strip.
        pub fn bring(&self, part: Part, bring: Bring, down: f32, height: f32) -> f32 {
            let at = self.rect(part);
            let end = at.y + at.height + self.spec.margin;
            let start = [
                (matches!(part, Part::Recent(_) | Part::Hero), 0.),
                (matches!(part, Part::Game(ix) if ix < self.cols), 0.),
                (
                    matches!(part, Part::Game(ix) if ix < self.cols),
                    self.all_top - self.spec.margin,
                ),
            ]
            .into_iter()
            .filter(|(applies, _)| *applies)
            .map(|(_, start)| start)
            .find(|start| end - start <= height)
            .unwrap_or(at.y - self.spec.margin);
            let whole = at.y >= down && at.y + at.height <= down + height;
            let to = match bring {
                Bring::Middle if whole => down,
                Bring::Middle => at.y - (height - at.height) / 2.,
                Bring::Nearest if start < down => start,
                Bring::Nearest if end > down + height => (end - height).min(start),
                Bring::Nearest => down,
            };
            self.clamp(to, height)
        }

        pub fn clamp(&self, down: f32, height: f32) -> f32 {
            down.clamp(0., (self.height() - height).max(0.))
        }

        /// The game at the top of a view scrolled `down`, and how much of
        /// its row is above it, as a share of the row; none while anything
        /// over the grid is still in view.
        pub fn anchor(&self, down: f32) -> Option<(usize, f32)> {
            let into = (down - self.grid_top) / self.pitch();
            (into >= 0. && self.spec.count > 0).then(|| {
                let row = (into.floor() as usize).min(self.rows() - 1);
                (row * self.cols, into - row as f32)
            })
        }

        /// How far down puts `anchor` back at the top.
        pub fn to_anchor(&self, (ix, into): (usize, f32)) -> f32 {
            self.rect(Part::Game(ix)).y + into * self.pitch()
        }

        /// Rows wholly in a view `height` tall: a page of the keys.
        pub fn page(&self, height: f32) -> usize {
            ((height / self.pitch()).floor() as usize).max(1)
        }
    }
}

use math::{Bring, Part, Plan, Rect, Spec};

#[derive(Default)]
struct State {
    base: ScrollHandle,
    plan: Plan,
    viewport: f32,
    asked: Option<Asked>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Asked {
    Part(Part, Bring),
    /// How far down, in pixels.
    Down(f32),
    /// This far below the top of a game's row.
    Below(usize, f32),
}

/// Where the covers are scrolled, and how they were laid out last.
#[derive(Clone, Default)]
pub struct CoversHandle(Rc<RefCell<State>>);

impl CoversHandle {
    /// Bring `part` into view as the covers are next laid out.
    pub fn bring(&self, part: Part, bring: Bring) {
        self.0.borrow_mut().asked = Some(Asked::Part(part, bring));
    }

    /// Scroll to `down` pixels from the top.
    pub fn go_to(&self, down: f32) {
        self.0.borrow_mut().asked = Some(Asked::Down(down));
    }

    /// Put the top `within` pixels below game `ix`'s, above it below zero:
    /// a place kept, found again as the covers are laid out then.
    pub fn restore(&self, ix: usize, within: f32) {
        self.0.borrow_mut().asked = Some(Asked::Below(ix, within));
    }

    pub fn down(&self) -> f32 {
        -f32::from(self.0.borrow().base.offset().y)
    }

    pub fn base(&self) -> ScrollHandle {
        self.0.borrow().base.clone()
    }

    /// The covers as last laid out.
    pub fn plan(&self) -> Plan {
        self.0.borrow().plan
    }

    /// Rows a page of the keys goes.
    pub fn page(&self) -> usize {
        let state = self.0.borrow();
        state.plan.page(state.viewport)
    }
}

type RenderParts = Box<dyn Fn(Vec<(Part, Rect)>, Plan, &mut Window, &mut App) -> Vec<AnyElement>>;

pub struct Covers {
    interactivity: Interactivity,
    spec: Spec,
    handle: CoversHandle,
    render: RenderParts,
}

/// The covers `spec` tells of, each part shown drawn by `render` in the
/// rectangle it is given, one element for each and in their order.
pub fn covers(
    id: impl Into<ElementId>,
    spec: Spec,
    handle: &CoversHandle,
    render: impl Fn(Vec<(Part, Rect)>, Plan, &mut Window, &mut App) -> Vec<AnyElement> + 'static,
) -> Covers {
    let mut style = StyleRefinement::default();
    style.overflow.y = Some(Overflow::Scroll);
    let mut interactivity = Interactivity::new();
    interactivity.element_id = Some(id.into());
    interactivity.base_style = Box::new(style);
    let covers = Covers {
        interactivity,
        spec,
        handle: handle.clone(),
        render: Box::new(render),
    };
    covers.track_scroll(&handle.base())
}

impl Styled for Covers {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.interactivity.base_style
    }
}

impl InteractiveElement for Covers {
    fn interactivity(&mut self) -> &mut Interactivity {
        &mut self.interactivity
    }
}

impl StatefulInteractiveElement for Covers {}

impl IntoElement for Covers {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Covers {
    type RequestLayoutState = Vec<AnyElement>;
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
        (layout_id, Vec::new())
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        drawn: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let plan = Plan::new(width, self.spec);
        let handle = self.handle.clone();
        let (asked, before) = {
            let mut state = handle.0.borrow_mut();
            let before = std::mem::replace(&mut state.plan, plan);
            state.viewport = height;
            (state.asked.take(), before)
        };
        // Before it is clamped to the content as it is now.
        let down = handle.down();
        // What was at the top stays there as the columns change.
        let kept = (before != plan)
            .then(|| before.anchor(down))
            .flatten()
            .map(|anchor| plan.to_anchor(anchor));
        let render = &self.render;
        self.interactivity.prepaint(
            global_id,
            inspector_id,
            bounds,
            size(bounds.size.width, px(plan.height())),
            window,
            cx,
            |_style, mut offset, hitbox, window, cx| {
                let now = -f32::from(offset.y);
                let down = plan.clamp(kept.unwrap_or(now), height);
                let down = match asked {
                    Some(Asked::Part(part, bring)) => plan.bring(part, bring, down, height),
                    Some(Asked::Down(to)) => plan.clamp(to, height),
                    Some(Asked::Below(ix, within)) => {
                        plan.clamp(plan.rect(Part::Game(ix)).y + within, height)
                    }
                    None => down,
                };
                if (down - now).abs() > 0.01 {
                    offset.y = px(-down);
                    handle.base().set_offset(offset);
                }
                let parts: Vec<(Part, Rect)> = plan
                    .shown(down, height)
                    .into_iter()
                    .map(|part| (part, plan.rect(part)))
                    .collect();
                let elements = render(parts.clone(), plan, window, cx);
                window.with_content_mask(Some(ContentMask::new(bounds)), |window| {
                    for (mut element, (_, at)) in elements.into_iter().zip(parts) {
                        let available = size(
                            AvailableSpace::Definite(px(at.width)),
                            AvailableSpace::Definite(px(at.height)),
                        );
                        element.layout_as_root(available, window, cx);
                        element.prepaint_at(
                            bounds.origin + point(px(at.x), px(at.y)) + offset,
                            window,
                            cx,
                        );
                        drawn.push(element);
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
        drawn: &mut Self::RequestLayoutState,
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
                for element in drawn {
                    element.paint(window, cx);
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::math::*;

    fn spec(count: usize) -> Spec {
        Spec {
            cover: 100.,
            label: 40.,
            margin: 10.,
            frame: 5.,
            gap: 10.,
            row_gap: 20.,
            hero: (200., 260.),
            narrow_below: 300.,
            heading: 30.,
            recent: 8,
            count,
            mirrored: false,
        }
    }

    /// The covers of a row fill the width between the margins, and never
    /// pass them.
    #[test]
    fn covers_grow_to_fill_the_row() {
        for width in 40..1400 {
            let width = width as f32;
            let plan = Plan::new(width, spec(50));
            let last = plan.rect(Part::Game(plan.cols - 1));
            let end = last.x + last.width;
            assert!(end <= (width - 10.).max(11.), "{width}: {end}");
            assert!(width - 10. - end < plan.cols as f32, "{width}: {end}");
            if width >= 120. {
                assert!(plan.cover >= 100., "{width}: {}", plan.cover);
            }
        }
    }

    /// The recent games are one row, as many as it has room for.
    #[test]
    fn recent_games_take_one_row() {
        let plan = Plan::new(450., spec(50));
        assert_eq!((plan.cols, plan.recent), (4, 4));
        let (first, last) = (plan.rect(Part::Recent(0)), plan.rect(Part::Recent(3)));
        assert_eq!(first.y, last.y);
        assert_eq!(first.x, plan.rect(Part::Game(0)).x);
        assert_eq!(last.x, plan.rect(Part::Game(3)).x);
        assert_eq!(Plan::new(2000., spec(50)).recent, 8);
    }

    /// Filtered, only what is found is drawn, at the top.
    #[test]
    fn a_grid_alone_has_no_heading() {
        let alone = Spec {
            hero: (0., 0.),
            recent: 0,
            ..spec(3)
        };
        let plan = Plan::new(450., alone);
        assert_eq!(plan.rect(Part::Game(0)).y, 10.);
        assert_eq!(
            plan.shown(0., 500.),
            [Part::Game(0), Part::Game(1), Part::Game(2)]
        );
        let none = Plan::new(450., Spec { count: 0, ..alone });
        assert!(none.shown(0., 500.).is_empty());
    }

    /// Only the rows in view are drawn, however many there are.
    #[test]
    fn rows_out_of_view_are_not_drawn() {
        let plan = Plan::new(450., spec(100_000));
        assert_eq!(plan.shown(0., 200.), [Part::Hero]);
        let down = plan.height() / 2.;
        let shown = plan.shown(down, 600.);
        assert!(shown.len() <= 5 * plan.cols, "{}", shown.len());
        for part in shown {
            let at = plan.rect(part);
            assert!(at.y < down + 600. && at.y + at.height + 20. > down);
        }
        let end = plan.shown(plan.height() - 600., 600.);
        assert_eq!(end.last(), Some(&Part::Game(99_999)));
    }

    /// Right to left, the first game is at the right, as far from the edge
    /// as it is at the left otherwise.
    #[test]
    fn mirrored_columns_run_from_the_right() {
        let plain = Plan::new(450., spec(9));
        let mirrored = Plan::new(
            450.,
            Spec {
                mirrored: true,
                ..spec(9)
            },
        );
        for ix in 0..9 {
            let (a, b) = (plain.rect(Part::Game(ix)), mirrored.rect(Part::Game(ix)));
            assert_eq!(b.x, 450. - a.x - a.width);
            assert_eq!(b.y, a.y);
        }
    }

    /// A key brings its game into view by the least; the first rows bring
    /// what is over them.
    #[test]
    fn a_game_is_brought_into_view() {
        let plan = Plan::new(450., spec(400));
        let height = 700.;
        let far = Part::Game(200);
        let down = plan.bring(far, Bring::Nearest, 0., height);
        let at = plan.rect(far);
        assert!((at.y + at.height + 10. - (down + height)).abs() < 0.01);
        assert_eq!(plan.bring(far, Bring::Nearest, down, height), down);
        let middle = plan.bring(far, Bring::Middle, 0., height);
        assert!((at.y + at.height / 2. - (middle + height / 2.)).abs() < 0.01);
        assert_eq!(plan.bring(far, Bring::Middle, middle, height), middle);
        assert_eq!(
            plan.bring(Part::Recent(1), Bring::Nearest, down, height),
            0.
        );
        assert_eq!(plan.bring(Part::Game(0), Bring::Nearest, down, height), 0.);
        let first = plan.bring(Part::Game(0), Bring::Nearest, down, 600.);
        assert!((first - (plan.rect(Part::AllHeading).y - 10.)).abs() < 0.01);
        let last = plan.bring(Part::Game(399), Bring::Nearest, 0., height);
        assert!((last - (plan.height() - height)).abs() < 0.01);
    }

    /// The game at the top stays there as the window grows or narrows.
    #[test]
    fn the_game_at_the_top_stays_as_the_columns_change() {
        let wide = Plan::new(900., spec(400));
        assert_eq!(wide.anchor(0.), None, "the strip is still in view");
        let down = wide.rect(Part::Game(wide.cols * 9)).y + 12.;
        let anchor = wide.anchor(down).unwrap();
        assert_eq!(anchor.0, wide.cols * 9);
        assert!((wide.to_anchor(anchor) - down).abs() < 0.01);
        let narrow = Plan::new(450., spec(400));
        let kept = narrow.to_anchor(anchor);
        assert!(narrow.games(kept, 600.).contains(&anchor.0));
    }
}
