//! A row of columns that scrolls sideways, each as wide as the strip's
//! own width makes it: the columns view's (ADR-160). Laid out in
//! `prepaint`, from the strip's real width, as `uniform_grid` is, so a
//! resize never shows a column cut at the edge, nor one frame of the old
//! widths.
//!
//! The columns stand at one width, the folder shown's `math::PANE` times
//! it. Followed to its end, the strip shows as many whole columns as fit,
//! and its last, the folder under the cursor, takes what is left to the
//! edge; with no folder under the cursor, or no room for a column of it,
//! the folder shown's does (`math::Widths`). The strip draws the lines
//! between its columns, never one at its edges. While a divider is
//! dragged (`Strip::anchor`), the
//! column before it keeps its start where it was: it grows under the
//! pointer, the columns before it going out of view. That column is
//! counted back from the folder shown's, which folders listed above
//! meanwhile do not move.
//!
//! As `uniform_grid`, it reaches gpui's scrolling through `Interactivity`:
//! `track_scroll` makes the handle's offset the strip's, and the wheel and
//! the offset's clamping come with `overflow.x = Scroll`.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Element, ElementId, GlobalElementId,
    Hitbox, Hsla, InspectorElementId, InteractiveElement, Interactivity, IntoElement, LayoutId,
    Overflow, Pixels, ScrollHandle, StatefulInteractiveElement, StyleRefinement, Styled, Window,
    point, px, size,
};

pub mod math {
    /// How much wider than the others the folder shown's column is: the
    /// one worked in.
    pub const PANE: f32 = 1.25;

    /// The widest the columns stand in a strip `view` wide: one column
    /// before the folder shown's and one after it still fit, so a divider
    /// always stands inside the strip, where it can be dragged back.
    pub fn widest(view: f32) -> f32 {
        view.max(0.) / (PANE + 2.)
    }

    /// How many whole columns `width` wide stand before the folder shown's
    /// in a strip `view` wide, the last's `width` kept beside it; a hair
    /// of rounding is no column less.
    pub fn beside(view: f32, width: f32) -> usize {
        let width = width.max(1.);
        let room = view - (width * PANE).min(view.max(0.));
        (((room - width) / width) + 1e-3).floor().max(0.) as usize
    }

    /// The columns' widths in a strip, from the first (the farthest folder
    /// above) to the last (the folder under the cursor, where there is one).
    #[derive(Clone, Debug, PartialEq)]
    pub struct Widths(pub Vec<f32>);

    impl Widths {
        /// `above` columns `width` wide, the folder shown's `PANE` times
        /// that, and, with a folder under the cursor (`next`), its column,
        /// which takes what is left in a strip `view` wide once as many
        /// whole columns as fit stand before it: never less than `width`
        /// while a column above stands in view. Without one, the folder
        /// shown's takes what it would have, the columns before it where
        /// they were, so none moves as the cursor goes from a folder to a
        /// file. Where the last would be narrower than `width` (a narrow
        /// strip), the folder shown's takes it too, the last left nothing.
        pub fn fit(view: f32, width: f32, above: usize, next: bool) -> Self {
            let width = width.max(1.);
            let view = view.max(0.);
            let mut pane = (width * PANE).min(view);
            let room = view - pane;
            let shown = beside(view, width).min(above);
            let mut last = room - shown as f32 * width;
            if !next || last < width {
                pane += last;
                last = 0.;
            }
            let mut each = vec![width; above];
            each.push(pane);
            if next {
                each.push(last);
            }
            Widths(each)
        }

        /// How wide the columns are together.
        pub fn total(&self) -> f32 {
            self.0.iter().sum()
        }

        /// Where each column starts, from the strip's start.
        pub fn starts(&self) -> Vec<f32> {
            self.0
                .iter()
                .scan(0., |at, width| {
                    let start = *at;
                    *at += width;
                    Some(start)
                })
                .collect()
        }
    }
}

/// What a strip remembers of the frame it last drew: where its columns
/// started, which was the folder shown's, and how far it was scrolled,
/// from its start; the column a drag holds where it was (`Strip::anchor`,
/// counted back from the folder shown's), with where that was in view;
/// how many columns fit before the folder shown's (`fits`); and how wide
/// it was (`widest`).
#[derive(Clone, Default)]
pub struct StripState(Rc<RefCell<Drawn>>);

#[derive(Default)]
struct Drawn {
    starts: Vec<f32>,
    shown: usize,
    scrolled: f32,
    anchor: Option<(usize, f32)>,
    fits: usize,
    view: f32,
}

impl StripState {
    /// How many whole columns stood before the folder shown's when the
    /// strip was last drawn (`math::beside`): the folders above its owner
    /// lists. A change draws another frame, for its owner to list them.
    pub fn fits(&self) -> usize {
        self.0.borrow().fits
    }

    /// The widest its columns stood when it was last drawn
    /// (`math::widest`, in px), for a divider dragged to stop there.
    pub fn widest(&self) -> f32 {
        math::widest(self.0.borrow().view)
    }
}

/// A strip of `columns`, the folder shown's after those above, then the
/// folder's under the cursor where `next` says there is one, at `width`
/// (px), remembering its frames in `state`.
pub fn strip(
    id: impl Into<ElementId>,
    columns: Vec<AnyElement>,
    width: f32,
    next: bool,
    state: &StripState,
) -> Strip {
    let mut base_style = StyleRefinement::default();
    base_style.overflow.x = Some(Overflow::Scroll);
    // `Interactivity`'s other fields are `pub(crate)`; the two public ones
    // (id and base style) are all a scrollable element needs.
    let mut interactivity = Interactivity::new();
    interactivity.element_id = Some(id.into());
    interactivity.base_style = Box::new(base_style);
    Strip {
        columns,
        width,
        least: 0.,
        next,
        state: state.clone(),
        anchor: None,
        scroll: None,
        line: None,
        interactivity,
    }
}

pub struct Strip {
    columns: Vec<AnyElement>,
    width: f32,
    least: f32,
    next: bool,
    state: StripState,
    anchor: Option<usize>,
    scroll: Option<ScrollHandle>,
    line: Option<Hsla>,
    interactivity: Interactivity,
}

impl Strip {
    /// While its divider is dragged, the column `back` columns before
    /// the folder shown's (0: that one) keeps its start where it was in
    /// view, the strip scrolled as its width changes.
    pub fn anchor(mut self, back: Option<usize>) -> Self {
        self.anchor = back;
        self
    }

    /// However narrow the strip, the columns are never made narrower than
    /// `least` (px) to keep one column on each side of the folder shown's
    /// (`math::widest`): the width the view ships with.
    pub fn least(mut self, least: f32) -> Self {
        self.least = least;
        self
    }

    /// The line drawn between two columns, in `color`: never at the
    /// strip's edges, nor before a column with no width.
    pub fn lines(mut self, color: Hsla) -> Self {
        self.line = Some(color);
        self
    }

    /// Scroll with `handle` (the wheel, the bar, `columns::follow_end`).
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = Some(handle.clone());
        <Self as StatefulInteractiveElement>::track_scroll(self, handle)
    }
}

impl Styled for Strip {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.interactivity.base_style
    }
}

impl InteractiveElement for Strip {
    fn interactivity(&mut self) -> &mut Interactivity {
        &mut self.interactivity
    }
}

impl StatefulInteractiveElement for Strip {}

impl IntoElement for Strip {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Strip {
    type RequestLayoutState = Vec<AnyElement>;
    /// Its hitbox, and the lines between its columns where they are drawn.
    type PrepaintState = (Option<Hitbox>, Vec<Bounds<Pixels>>);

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
    ) -> Self::PrepaintState {
        // Everything that depends on the width is decided here, from the
        // real bounds.
        let view = f32::from(bounds.size.width);
        let height = bounds.size.height;
        let next = self.next;
        let above = self.columns.len().saturating_sub(1 + usize::from(next));
        // No wider than leaves a column on each side of the folder shown's,
        // unless that is narrower than `least`: the width kept stays as it
        // was, for a wider strip.
        let width = self.width.min(math::widest(view).max(self.least));
        let widths = math::Widths::fit(view, width, above, next);
        let starts = widths.starts();
        let total = widths.total();
        let content = size(px(total.max(view)), height);
        let rtl = window.layout_direction().is_rtl();
        let mut columns = std::mem::take(&mut self.columns);
        // The folder shown's column, after those above.
        let shown = above;
        let anchor = self.anchor.filter(|back| *back <= shown);
        let state = self.state.clone();
        let base = self.scroll.clone();
        self.interactivity.prepaint(
            global_id,
            inspector_id,
            bounds,
            content,
            window,
            cx,
            |_style, scroll_offset, hitbox, window, cx| {
                // How far the strip is scrolled from its start: gpui counts
                // down from 0 left to right, up from 0 mirrored (`sides`).
                let max = (total - view).max(0.);
                let x = f32::from(scroll_offset.x);
                let mut scrolled = if rtl { x } else { -x };
                {
                    let mut last = state.0.borrow_mut();
                    let fits = math::beside(view, width);
                    if last.fits != fits {
                        last.fits = fits;
                        window.on_next_frame(|window, _| window.refresh());
                    }
                    match anchor {
                        Some(back) => {
                            let column = shown - back;
                            // Where its start was in view as the drag began.
                            let at = match last.anchor {
                                Some((held, at)) if held == back => at,
                                _ => {
                                    let at = last
                                        .shown
                                        .checked_sub(back)
                                        .and_then(|before| last.starts.get(before))
                                        .map_or(starts[column] - scrolled, |start| {
                                            start - last.scrolled
                                        });
                                    last.anchor = Some((back, at));
                                    at
                                }
                            };
                            scrolled = (starts[column] - at).clamp(0., max);
                            if let Some(base) = &base {
                                let x = if rtl { scrolled } else { -scrolled };
                                base.set_offset(point(px(x), scroll_offset.y));
                            }
                        }
                        None => last.anchor = None,
                    }
                    last.starts.clone_from(&starts);
                    last.shown = shown;
                    last.scrolled = scrolled;
                    last.view = view;
                }
                // Each line in the last pixel of the column before it, as a
                // border at its end was; where both columns show and it is
                // inside the strip.
                let lines = starts
                    .iter()
                    .zip(&widths.0)
                    .skip(1)
                    .filter(|(_, width)| **width > 0.)
                    .filter_map(|(start, _)| {
                        let at = start - scrolled;
                        (at > 1. && at < view - 0.5).then(|| {
                            let x = if rtl { view - at } else { at - 1. };
                            Bounds::new(bounds.origin + point(px(x), px(0.)), size(px(1.), height))
                        })
                    })
                    .collect();
                window.with_content_mask(Some(ContentMask::new(bounds)), |window| {
                    for ((mut column, start), width) in
                        columns.drain(..).zip(&starts).zip(&widths.0)
                    {
                        // From the start: the right, mirrored.
                        let x = if rtl {
                            view - start - width + scrolled
                        } else {
                            start - scrolled
                        };
                        let available = size(
                            AvailableSpace::Definite(px(*width)),
                            AvailableSpace::Definite(height),
                        );
                        column.layout_as_root(available, window, cx);
                        column.prepaint_at(bounds.origin + point(px(x), px(0.)), window, cx);
                        drawn.push(column);
                    }
                });
                (hitbox, lines)
            },
        )
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        drawn: &mut Self::RequestLayoutState,
        (hitbox, lines): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let line = self.line;
        self.interactivity.paint(
            global_id,
            inspector_id,
            bounds,
            hitbox.as_ref(),
            window,
            cx,
            |_, window, cx| {
                window.with_content_mask(Some(ContentMask::new(bounds)), |window| {
                    for column in drawn.iter_mut() {
                        column.paint(window, cx);
                    }
                    if let Some(color) = line {
                        for at in lines.iter() {
                            window.paint_quad(gpui::fill(*at, color));
                        }
                    }
                });
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::math::{PANE, Widths, beside};

    /// A strip 1010 px wide, columns 240: one above in view beside the
    /// folder shown's 300, the last taking the 470 left, a second above
    /// leaving it less than a column.
    #[test]
    fn whole_columns_fill_the_strip_and_the_last_takes_the_rest() {
        let widths = Widths::fit(1010., 240., 5, true);
        assert_eq!(widths.0.len(), 7);
        assert_eq!(widths.0[5..], [240. * PANE, 1010. - 300. - 240.]);
        // Followed to its end, the view starts where a column does.
        let scrolled = widths.total() - 1010.;
        assert!(widths.starts().contains(&scrolled));
    }

    #[test]
    fn the_last_is_never_narrower_than_a_column_while_one_above_shows() {
        for view in [780., 800., 1019., 1020., 1021., 1500., 2000.] {
            let widths = Widths::fit(view, 240., 9, true);
            let last = *widths.0.last().unwrap();
            assert!((240. ..480.).contains(&last), "{view}: {last}");
            assert!((widths.total() - view).rem_euclid(240.) < 0.01, "{view}");
        }
    }

    /// Near the top, every column fits: the last takes all the rest and
    /// nothing scrolls.
    #[test]
    fn a_short_path_leaves_the_last_all_the_room() {
        let widths = Widths::fit(1600., 240., 1, true);
        assert_eq!(widths.0, vec![240., 300., 1600. - 540.]);
        assert_eq!(widths.total(), 1600.);
    }

    /// At the widest, a column before the folder shown's and one after it
    /// still stand in the strip.
    #[test]
    fn at_the_widest_a_column_stands_on_each_side_of_the_folder_shown() {
        for view in [700., 1010., 1600.] {
            let width = super::math::widest(view);
            assert_eq!(beside(view, width), 1, "{view}");
            let widths = Widths::fit(view, width, 4, true);
            assert!(*widths.0.last().unwrap() >= width - 0.01, "{view}");
        }
    }

    #[test]
    fn as_many_fit_before_the_folder_shown_as_leave_the_last_a_column() {
        assert_eq!(beside(1010., 240.), 1);
        assert_eq!(beside(1020., 240.), 2);
        assert_eq!(beside(1019.9999, 240.), 2, "rounding");
        assert_eq!(beside(400., 240.), 0);
        assert_eq!(beside(0., 240.), 0);
    }

    /// No room for a column of the folder under the cursor: the folder
    /// shown's takes it, and stays whole.
    #[test]
    fn a_narrow_strip_gives_the_folder_shown_the_room() {
        assert_eq!(Widths::fit(400., 240., 3, true).0[3..], [400., 0.]);
        assert_eq!(Widths::fit(200., 240., 3, true).0[3..], [200., 0.]);
        let widths = Widths::fit(400., 240., 3, true);
        assert_eq!(widths.total() - 400., 3. * 240.);
    }

    /// The cursor on a file: the folder shown's column takes what the
    /// last would have, and no column before it moves.
    #[test]
    fn without_a_folder_under_the_cursor_the_folder_shown_reaches_the_edge() {
        let with = Widths::fit(1010., 240., 5, true);
        let without = Widths::fit(1010., 240., 5, false);
        assert_eq!(without.0.len(), 6);
        assert_eq!(without.0[..5], with.0[..5]);
        assert_eq!(without.0[5], with.0[5] + with.0[6]);
        assert_eq!(without.total(), with.total());
    }
}
