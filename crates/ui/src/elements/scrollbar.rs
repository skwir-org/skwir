//! A scrollbar for anything that scrolls.
//!
//! It overlays the right edge of a scroll area (the bottom edge, for one
//! that scrolls sideways) rather than taking a column of its own, so
//! adding one never reflows the view under it. Like every element
//! here it reads sizes where they are real: the thumb is placed in `prepaint`
//! from the scroll handle's own numbers, never from a size measured while
//! rendering.
//!
//! A view supplies whichever handle it already scrolls with. There are two
//! kinds in this codebase — a pixel offset (`overflow_*_scroll` divs, uniform
//! lists, our uniform grid) and `gpui::list`, which scrolls by item and knows
//! only what it has measured — so the bar asks each in its own terms and
//! speaks pixels to the rest of the code.
//!
//! Where an area scrolls both ways, each bar leaves the corner to the other
//! while the other shows: the bar along the other edge drives the same
//! handle, or the one named with `Scrollbar::across`.

use gpui::{
    Along, App, Axis, Bounds, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, IntoElement, LayoutId, ListState, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, ScrollHandle, Style, Window, px, relative,
};
use std::cell::Cell;
use std::rc::Rc;

use crate::theme::Theme;

/// Width of the gutter the bar lives in, over the end of what scrolls:
/// room beside rows that must stay clear of the bar counts it
/// (`views::list::margins`).
pub(crate) const GUTTER: f32 = 12.;
/// The bar at rest and while the pointer is over it.
const BAR: f32 = 5.;
const BAR_HOVER: f32 = 9.;
/// However long the content, the thumb stays grabbable.
const MIN_THUMB: f32 = 24.;

/// The scroll position of a view along the bar, in pixels from its start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    offset: f32,
    /// How far it can scroll; zero when everything fits.
    max: f32,
    viewport: f32,
}

/// What the bar drives.
#[derive(Clone)]
pub enum Scrolls {
    /// A pixel offset: `overflow_*_scroll`, `uniform_list`, `uniform_grid`.
    Offset(ScrollHandle),
    /// `gpui::list`: scrolls by item, measures as it goes.
    Items(ListState),
    /// `elements::rows`: scrolls by row, counted at the average row.
    Rows(crate::elements::rows::Scroll),
    /// A window of rows over a longer list, which moves a whole row at a
    /// time (a picker's, `modal::Picker`).
    Steps(Steps),
}

/// A window of `shown` rows from row `top` of `len`, and what moves it to
/// start at another: the bar measures it in rows, `STEP` each.
#[derive(Clone)]
pub struct Steps {
    pub top: usize,
    pub shown: usize,
    pub len: usize,
    pub to: Rc<dyn Fn(usize, &mut gpui::Window, &mut App)>,
}

/// What a row of `Steps` counts for: any length, as the bar sizes its
/// thumb by the share in sight; more than one, as it shows a thumb only
/// where more than one is hidden.
const STEP: f32 = 16.;

impl From<ScrollHandle> for Scrolls {
    fn from(handle: ScrollHandle) -> Self {
        Scrolls::Offset(handle)
    }
}

impl Metrics {
    /// Nothing to scroll along this axis.
    const NONE: Metrics = Metrics {
        offset: 0.,
        max: 0.,
        viewport: 0.,
    };

    /// Whether a bar along this axis shows a thumb.
    fn scrolls(self) -> bool {
        self.max > 1. && self.viewport > 0.
    }
}

impl Scrolls {
    /// How far along `axis` it is scrolled, from its start: `from_end` for
    /// a scroll laid out right to left sideways, whose offset gpui counts
    /// from 0 at its right end up (CSS's scrollLeft, sign turned).
    fn metrics(&self, axis: Axis, from_end: bool) -> Metrics {
        match self {
            Scrolls::Offset(handle) => Metrics {
                offset: if from_end {
                    f32::from(handle.offset().along(axis))
                } else {
                    -f32::from(handle.offset().along(axis))
                },
                max: f32::from(handle.max_offset().along(axis)),
                viewport: f32::from(handle.bounds().size.along(axis)),
            },
            // A list scrolls only up and down, as a window of rows does.
            Scrolls::Items(_) | Scrolls::Steps(_) if axis == Axis::Horizontal => Metrics::NONE,
            Scrolls::Items(list) => Metrics {
                offset: -f32::from(list.scroll_px_offset_for_scrollbar().y),
                max: f32::from(list.max_offset_for_scrollbar().y),
                viewport: f32::from(list.viewport_bounds().size.height),
            },
            Scrolls::Rows(scroll) => {
                let scroll = scroll.borrow();
                let (offset, max, viewport) = match axis {
                    Axis::Vertical => scroll.vertical(),
                    Axis::Horizontal => scroll.horizontal(),
                };
                Metrics {
                    offset,
                    max,
                    viewport,
                }
            }
            Scrolls::Steps(steps) => Metrics {
                offset: steps.top as f32 * STEP,
                max: steps.len.saturating_sub(steps.shown) as f32 * STEP,
                viewport: steps.shown.min(steps.len) as f32 * STEP,
            },
        }
    }

    fn scroll_to(
        &self,
        axis: Axis,
        to: f32,
        from_end: bool,
        window: &mut gpui::Window,
        cx: &mut App,
    ) {
        match self {
            Scrolls::Offset(handle) => {
                let to = if from_end { to } else { -to };
                handle.set_offset(handle.offset().apply_along(axis, |_| px(to)));
            }
            Scrolls::Items(list) => list.set_offset_from_scrollbar(gpui::point(px(0.), px(-to))),
            Scrolls::Rows(scroll) => match axis {
                Axis::Vertical => scroll.borrow_mut().scroll_vertically_to(to),
                Axis::Horizontal => scroll.borrow_mut().scroll_horizontally_to(to),
            },
            // The nearest row: a window moves a row at a time.
            Scrolls::Steps(steps) => (steps.to)((to / STEP).round().max(0.) as usize, window, cx),
        }
    }

    /// A list measures more of itself as it scrolls, which would move the
    /// thumb out from under the pointer; it freezes its height while dragged.
    fn dragging(&self, started: bool) {
        if let Scrolls::Items(list) = self {
            if started {
                list.scrollbar_drag_started();
            } else {
                list.scrollbar_drag_ended();
            }
        }
    }
}

/// Where the pointer grabbed the thumb, kept between frames.
#[derive(Clone, Default)]
struct Grab(Rc<Cell<Option<f32>>>);

pub struct Scrollbar {
    id: ElementId,
    scrolls: Scrolls,
    axis: Axis,
    /// What the bar along the other edge drives, when not `scrolls`.
    across: Option<Scrolls>,
    /// How far its gutter stands from the area's end (`off_end`).
    off_end: f32,
}

/// A vertical scrollbar over `scrolls`. The id must be stable across frames,
/// or a drag ends the moment the view repaints.
pub fn vertical(id: impl Into<ElementId>, scrolls: Scrolls) -> Scrollbar {
    Scrollbar {
        id: id.into(),
        scrolls,
        axis: Axis::Vertical,
        across: None,
        off_end: 0.,
    }
}

/// A horizontal scrollbar over the bottom edge of what `scrolls` scrolls
/// sideways (`overflow_x_scroll`, rows that do not wrap).
pub fn horizontal(id: impl Into<ElementId>, scrolls: impl Into<Scrolls>) -> Scrollbar {
    Scrollbar {
        id: id.into(),
        scrolls: scrolls.into(),
        axis: Axis::Horizontal,
        across: None,
        off_end: 0.,
    }
}

impl Scrollbar {
    /// The bar along the other edge of the area drives `scrolls` (a list
    /// inside a row that scrolls sideways): this one leaves it the corner
    /// while it shows.
    pub fn across(mut self, scrolls: impl Into<Scrolls>) -> Self {
        self.across = Some(scrolls.into());
        self
    }

    /// An upright bar's gutter `off` px from its area's end: room left
    /// there for an edge dragged (a column's divider, `strip::DIVIDER`),
    /// which never covers the bar.
    pub fn off_end(mut self, off: f32) -> Self {
        self.off_end = off;
        self
    }
}

impl IntoElement for Scrollbar {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

/// The gutter along `axis`, less the corner a bar along the other edge
/// takes while it shows: at the gutter's end, or at its start
/// (`corner_at_start`: a window mirrored puts the upright bar at its left,
/// so the corner a sideways bar leaves it is there).
fn track_along(
    gutter: Bounds<Pixels>,
    axis: Axis,
    corner: bool,
    corner_at_start: bool,
) -> Bounds<Pixels> {
    if !corner {
        return gutter;
    }
    let length = (gutter.size.along(axis) - px(GUTTER)).max(px(0.));
    let origin = if corner_at_start {
        gutter.origin.apply_along(axis, |start| start + px(GUTTER))
    } else {
        gutter.origin
    };
    Bounds::new(origin, gutter.size.apply_along(axis, |_| length))
}

/// The thumb inside `track`, along `axis`, or `None` when everything fits.
fn thumb(track: Bounds<Pixels>, metrics: Metrics, axis: Axis) -> Option<Bounds<Pixels>> {
    let length = f32::from(track.size.along(axis));
    if !metrics.scrolls() || length <= MIN_THUMB {
        return None;
    }
    let content = metrics.viewport + metrics.max;
    let thumb = (length * metrics.viewport / content).clamp(MIN_THUMB, length);
    let travel = length - thumb;
    let progress = (metrics.offset / metrics.max).clamp(0., 1.);
    Some(Bounds::new(
        track
            .origin
            .apply_along(axis, |start| start + px(travel * progress)),
        track.size.apply_along(axis, |_| px(thumb)),
    ))
}

impl Element for Scrollbar {
    type RequestLayoutState = ();
    type PrepaintState = (Hitbox, Option<Bounds<Pixels>>, Metrics, bool);

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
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
        match self.axis {
            // At the area's end side, its left where the area is laid out
            // right to left (the direction it inherits: a document's stays
            // at its right), as a right-to-left desktop draws it.
            Axis::Vertical => {
                style.inset.top = px(0.).into();
                if window.layout_direction() == gpui::LayoutDirection::RightToLeft {
                    style.inset.left = px(self.off_end).into();
                } else {
                    style.inset.right = px(self.off_end).into();
                }
                style.size.width = px(GUTTER).into();
                style.size.height = relative(1.).into();
            }
            Axis::Horizontal => {
                style.inset.left = px(0.).into();
                style.inset.bottom = px(0.).into();
                style.size.width = relative(1.).into();
                style.size.height = px(GUTTER).into();
            }
        }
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
    ) -> Self::PrepaintState {
        // A sideways scroll laid out right to left (the direction the bar
        // inherits, `sides`) starts at its right: its thumb too.
        let from_end = self.axis == Axis::Horizontal
            && window.layout_direction().is_rtl()
            && matches!(self.scrolls, Scrolls::Offset(_));
        let metrics = self.scrolls.metrics(self.axis, from_end);
        let corner = self
            .across
            .as_ref()
            .unwrap_or(&self.scrolls)
            .metrics(self.axis.invert(), false)
            .scrolls();
        // Mirrored, the upright bar stands at the left: the corner a
        // sideways bar leaves it is at the track's start.
        let corner_at_start = self.axis == Axis::Horizontal && window.layout_direction().is_rtl();
        let track = track_along(bounds, self.axis, corner, corner_at_start);
        let thumb = thumb(track, metrics, self.axis).map(|thumb| {
            if from_end {
                Bounds::new(
                    gpui::point(track.left() + track.right() - thumb.right(), thumb.top()),
                    thumb.size,
                )
            } else {
                thumb
            }
        });
        // The gutter takes the pointer only while there is a bar in it: a
        // press here must scroll, not select the row underneath. With
        // nothing to scroll it is not there at all.
        let behavior = if thumb.is_some() {
            HitboxBehavior::BlockMouse
        } else {
            HitboxBehavior::Normal
        };
        (
            window.insert_hitbox(track, behavior),
            thumb,
            metrics,
            from_end,
        )
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (hitbox, thumb, metrics, from_end): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (Some(thumb), Some(global_id)) = (*thumb, global_id) else {
            return;
        };
        // The track: the gutter, less a corner left to the other bar.
        let bounds = hitbox.bounds;
        let metrics = *metrics;
        let from_end = *from_end;
        let scrolls = self.scrolls.clone();
        let axis = self.axis;
        // Across the bar: the thickness drawn, against the far side of
        // the gutter, so the bar hugs the area's edge (a vertical bar's
        // left, mirrored).
        let across = axis.invert();
        let near = axis == Axis::Vertical
            && window.layout_direction() == gpui::LayoutDirection::RightToLeft;
        let hug = move |area: Bounds<Pixels>, thickness: Pixels| {
            Bounds::new(
                area.origin.apply_along(across, |start| {
                    if near {
                        start
                    } else {
                        start + bounds.size.along(across) - thickness
                    }
                }),
                area.size.apply_along(across, |_| thickness),
            )
        };
        window.with_element_state::<Grab, _>(global_id, |grab, window| {
            let grab: Grab = grab.unwrap_or_default();
            let held = grab.0.get().is_some();
            let hovered = hitbox.is_hovered(window);
            let theme = cx.global::<Theme>();
            let width = px(if held || hovered { BAR_HOVER } else { BAR });
            let bar = hug(thumb, width);
            if held || hovered {
                window.paint_quad(gpui::fill(hug(bounds, width), theme.hover));
            }
            window.paint_quad(gpui::quad(
                bar,
                px(f32::from(width) / 2.),
                theme
                    .text_muted
                    .opacity(if held || hovered { 0.8 } else { 0.45 }),
                px(0.),
                gpui::transparent_black(),
                gpui::BorderStyle::default(),
            ));

            let travel = f32::from(bounds.size.along(axis) - thumb.size.along(axis));
            let start = bounds.origin.along(axis);
            let end = start + bounds.size.along(axis);
            let length = f32::from(thumb.size.along(axis));
            // `grabbed`: how far into the thumb from its left (its top)
            // it was taken; counted from its right where it runs so.
            let to_offset = move |at: gpui::Point<Pixels>, grabbed: f32| {
                if travel <= 0. {
                    return 0.;
                }
                let position = if from_end {
                    f32::from(end - at.along(axis)) - (length - grabbed)
                } else {
                    f32::from(at.along(axis) - start) - grabbed
                };
                (position / travel).clamp(0., 1.) * metrics.max
            };

            let down = grab.clone();
            let hit = hitbox.clone();
            let handle = scrolls.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if !phase.bubble() || event.button != MouseButton::Left || !hit.is_hovered(window) {
                    return;
                }
                // On the thumb: drag from where it was grabbed. Beside it:
                // jump there, then keep dragging from its middle.
                let grabbed = if thumb.contains(&event.position) {
                    f32::from(event.position.along(axis) - thumb.origin.along(axis))
                } else {
                    let middle = f32::from(thumb.size.along(axis)) / 2.;
                    handle.scroll_to(
                        axis,
                        to_offset(event.position, middle),
                        from_end,
                        window,
                        cx,
                    );
                    middle
                };
                down.0.set(Some(grabbed));
                handle.dragging(true);
                window.refresh();
            });

            let moved = grab.clone();
            let handle = scrolls.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if !phase.bubble() {
                    return;
                }
                let Some(grabbed) = moved.0.get() else {
                    return;
                };
                // A release outside the window is never delivered here.
                if event.pressed_button != Some(MouseButton::Left) {
                    moved.0.set(None);
                    handle.dragging(false);
                    return;
                }
                handle.scroll_to(
                    axis,
                    to_offset(event.position, grabbed),
                    from_end,
                    window,
                    cx,
                );
                window.refresh();
            });

            let up = grab.clone();
            let handle = scrolls.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, _| {
                if phase.bubble() && event.button == MouseButton::Left && up.0.take().is_some() {
                    handle.dragging(false);
                    window.refresh();
                }
            });
            ((), grab)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{GUTTER, MIN_THUMB, Metrics, thumb, track_along};
    use gpui::{Axis, Bounds, point, px, size};

    fn track() -> Bounds<gpui::Pixels> {
        Bounds::new(point(px(0.), px(0.)), size(px(10.), px(200.)))
    }

    #[test]
    fn the_thumb_is_as_long_as_the_view_is_of_the_content() {
        // Half the content is visible: half the track, at the top.
        let half = thumb(
            track(),
            Metrics {
                offset: 0.,
                max: 200.,
                viewport: 200.,
            },
            Axis::Vertical,
        )
        .expect("a thumb");
        assert_eq!(half.size.height, px(100.));
        assert_eq!(half.origin.y, px(0.));
        // Scrolled to the end, it sits at the bottom of the track.
        let end = thumb(
            track(),
            Metrics {
                offset: 200.,
                max: 200.,
                viewport: 200.,
            },
            Axis::Vertical,
        )
        .expect("a thumb");
        assert_eq!(end.origin.y + end.size.height, px(200.));
    }

    #[test]
    fn nothing_to_scroll_means_no_thumb() {
        assert!(
            thumb(
                track(),
                Metrics {
                    offset: 0.,
                    max: 0.,
                    viewport: 500.,
                },
                Axis::Vertical,
            )
            .is_none()
        );
    }

    #[test]
    fn a_very_long_document_keeps_a_grabbable_thumb() {
        let long = thumb(
            track(),
            Metrics {
                offset: 500_000.,
                max: 1_000_000.,
                viewport: 200.,
            },
            Axis::Vertical,
        )
        .expect("a thumb");
        assert_eq!(long.size.height, px(MIN_THUMB));
        // Half way down the content, half way down the travel.
        assert_eq!(long.origin.y, px((200. - MIN_THUMB) / 2.));
    }

    #[test]
    fn a_bar_leaves_the_corner_to_the_other() {
        let gutter = Bounds::new(point(px(0.), px(300.)), size(px(400.), px(GUTTER)));
        assert_eq!(track_along(gutter, Axis::Horizontal, false, false), gutter);
        // The vertical bar shows: the corner at the right end is its own.
        let short = track_along(gutter, Axis::Horizontal, true, false);
        assert_eq!(short.origin, gutter.origin);
        assert_eq!(short.size, size(px(400. - GUTTER), px(GUTTER)));
        // Mirrored, the vertical bar is at the left: its corner is there.
        let mirrored = track_along(gutter, Axis::Horizontal, true, true);
        assert_eq!(mirrored.origin, point(px(GUTTER), px(300.)));
        assert_eq!(mirrored.size, short.size);
        let gutter = Bounds::new(point(px(388.), px(0.)), size(px(GUTTER), px(300.)));
        assert_eq!(
            track_along(gutter, Axis::Vertical, true, false).size,
            size(px(GUTTER), px(300. - GUTTER))
        );
    }

    #[test]
    fn a_bar_across_runs_along_the_bottom() {
        let track = Bounds::new(point(px(0.), px(300.)), size(px(400.), px(10.)));
        let thumb = thumb(
            track,
            Metrics {
                offset: 400.,
                max: 400.,
                viewport: 400.,
            },
            Axis::Horizontal,
        )
        .expect("a thumb");
        // Half the content seen, scrolled to its end: the right half.
        assert_eq!(thumb.origin, point(px(200.), px(300.)));
        assert_eq!(thumb.size, size(px(200.), px(10.)));
    }
}
