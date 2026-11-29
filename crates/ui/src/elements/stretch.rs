//! A run of rows of one height inside a column that scrolls (ADR-155, 4):
//! the folders unfolded in the sidebar, among its places. It is as tall as
//! its rows, so the column, its scrollbar and its keys count it as they
//! count a place; in its prepaint it builds only the rows the column shows,
//! and a few more, however many there are.
//!
//! What the column shows is the content mask the scrolled `div` prepaints
//! its children under (its own bounds): the rows in it are counted from
//! the stretch's bounds, nothing measured. A row asked into view (`Reveal`)
//! scrolls the column there, in this prepaint, where the bounds are real;
//! the column moves at the next frame, asked for once.

use std::ops::Range;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, ScrollHandle, Style, Window, point, px,
    relative, size,
};
use smallvec::SmallVec;

/// Rows built beyond each edge of what shows: a wheel's first steps find
/// them ready.
const OVERDRAW: usize = 2;

/// What builds the rows of a range, in order.
type Rows = Box<dyn Fn(Range<usize>, &mut Window, &mut App) -> Vec<AnyElement>>;

/// A row to bring into view, and the column that scrolls to it.
pub struct Reveal {
    pub row: usize,
    /// Into the middle, unless it is wholly in view; else moved the least.
    pub middle: bool,
    pub scroll: ScrollHandle,
}

/// `count` rows `height` tall, built by `rows` where the column shows them.
pub struct Stretch {
    count: usize,
    height: f32,
    rows: Rows,
    reveal: Option<Reveal>,
}

/// A stretch of `count` rows of `height` pixels.
pub fn stretch(
    count: usize,
    height: f32,
    rows: impl Fn(Range<usize>, &mut Window, &mut App) -> Vec<AnyElement> + 'static,
) -> Stretch {
    Stretch {
        count,
        height,
        rows: Box::new(rows),
        reveal: None,
    }
}

impl Stretch {
    /// Bring row `reveal.row` into view as this frame lays it out.
    pub fn reveal(mut self, reveal: Option<Reveal>) -> Self {
        self.reveal = reveal;
        self
    }
}

/// How far the column scrolls (down when negative, as a `div`'s offset)
/// to bring the row from `top` to `bottom` into the view from `view_top`
/// to `view_bottom`: none when it is wholly in view; else the least, or
/// into the middle.
fn scroll_by((top, bottom): (f32, f32), (view_top, view_bottom): (f32, f32), middle: bool) -> f32 {
    if top >= view_top && bottom <= view_bottom {
        return 0.;
    }
    if middle {
        return f32::midpoint(view_top, view_bottom) - f32::midpoint(top, bottom);
    }
    if top < view_top {
        view_top - top
    } else {
        view_bottom - bottom
    }
}

/// The rows of `count`, `height` tall from `top`, that the view from
/// `view_top` to `view_bottom` shows, `OVERDRAW` more on each side.
fn shown(count: usize, height: f32, top: f32, (view_top, view_bottom): (f32, f32)) -> Range<usize> {
    #[allow(
        clippy::cast_precision_loss,
        reason = "a count of rows a window shows the height of"
    )]
    let bottom = top + count as f32 * height;
    // None in view: none built.
    if count == 0
        || height <= 0.
        || view_bottom <= view_top
        || bottom <= view_top
        || top >= view_bottom
    {
        return 0..0;
    }
    let first = ((view_top - top) / height).floor().max(0.);
    let last = ((view_bottom - top) / height).ceil().max(0.);
    // Within the count: both are whole and not negative.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "floored or ceiled, not negative, and capped by the count next"
    )]
    let (first, last) = (first as usize, last as usize);
    let first = first.saturating_sub(OVERDRAW).min(count);
    let last = (last + OVERDRAW).min(count);
    first..last.max(first)
}

impl IntoElement for Stretch {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Stretch {
    type RequestLayoutState = ();
    type PrepaintState = SmallVec<[AnyElement; 32]>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        #[allow(
            clippy::cast_precision_loss,
            reason = "a count of rows a window shows the height of"
        )]
        let tall = self.count as f32 * self.height;
        style.size.height = px(tall).into();
        style.flex_shrink = 0.;
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let view = window.content_mask().bounds;
        let view = (f32::from(view.top()), f32::from(view.bottom()));
        let top = f32::from(bounds.top());
        if let Some(reveal) = self.reveal.take()
            && reveal.row < self.count
        {
            #[allow(clippy::cast_precision_loss, reason = "a row of a window's column")]
            let row_top = top + reveal.row as f32 * self.height;
            let by = scroll_by((row_top, row_top + self.height), view, reveal.middle);
            if by.abs() > 0.5 {
                let offset = reveal.scroll.offset();
                reveal.scroll.set_offset(point(offset.x, offset.y + px(by)));
                // The column moves at the next frame: ask for it once.
                window.on_next_frame(|window, _| window.refresh());
            }
        }
        let range = shown(self.count, self.height, top, view);
        if range.is_empty() {
            return SmallVec::new();
        }
        let mut items: SmallVec<[AnyElement; 32]> = (self.rows)(range.clone(), window, cx).into();
        let available = size(
            AvailableSpace::Definite(bounds.size.width),
            AvailableSpace::Definite(px(self.height)),
        );
        for (item, ix) in items.iter_mut().zip(range) {
            #[allow(clippy::cast_precision_loss, reason = "a row of a window's column")]
            let origin = bounds.origin + point(px(0.), px(ix as f32 * self.height));
            item.layout_as_root(available, window, cx);
            item.prepaint_at(origin, window, cx);
        }
        items
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        items: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        for item in items {
            item.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_rows_in_view_are_built_and_a_few_more() {
        // 100 000 rows of 26 px from 0, the view from 2600 to 3120: rows
        // 100 to 120, two more each side.
        assert_eq!(shown(100_000, 26., 0., (2600., 3120.)), 98..122);
        // The stretch below the view: none.
        assert_eq!(shown(10, 26., 500., (0., 400.)), 0..0);
        // Above it: none.
        assert_eq!(shown(10, 26., -1000., (0., 400.)), 0..0);
        // Its top in view: from the first.
        assert_eq!(shown(10, 26., 100., (0., 400.)), 0..10);
        assert_eq!(shown(0, 26., 0., (0., 400.)), 0..0);
    }

    #[test]
    fn a_row_is_brought_into_view_moving_the_least() {
        let view = (100., 500.);
        assert!(scroll_by((200., 226.), view, false).abs() < f32::EPSILON);
        assert!(scroll_by((200., 226.), view, true).abs() < f32::EPSILON);
        // Above: down to the top; below: up to the bottom.
        assert!((scroll_by((40., 66.), view, false) - 60.).abs() < f32::EPSILON);
        assert!((scroll_by((600., 626.), view, false) + 126.).abs() < f32::EPSILON);
        // Into the middle.
        assert!((scroll_by((600., 626.), view, true) + 313.).abs() < f32::EPSILON);
    }
}
