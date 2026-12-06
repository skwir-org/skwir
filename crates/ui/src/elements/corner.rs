//! A label laid in a bottom corner of the area it is drawn over, where a
//! browser says where the link under the pointer leads (`links::Pointed`):
//! at the start of the line (the left, written left to right); at its end
//! while the pointer is where it lies, so it never hides what is pointed
//! at; and at the top where it lies at the end too (a label as wide as
//! the area). Where it lies is known only once it has its size: the label
//! is laid out at the start, and moved in prepaint. A move of the pointer
//! that would move it draws the window again, once. It takes no pointer:
//! what is under it is pointed at through it.

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, MouseMoveEvent, Pixels, Style, Window, point, px,
};

pub struct Corner {
    child: AnyElement,
}

/// `child` laid in a corner of the area this is drawn over (its parent,
/// laid out relative), as [`Place::of`] says. `child` says its own width,
/// at most the area's.
pub fn corner(child: impl IntoElement) -> Corner {
    Corner {
        child: child.into_any_element(),
    }
}

impl IntoElement for Corner {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

/// The room left between the label and the area's edges, in rems.
const GAP: f32 = 0.25;

/// Where the label lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// At the bottom, at the start of the line.
    Start,
    /// At the bottom, at its end.
    End,
    /// At the top, at the start.
    Top,
}

impl Place {
    /// Where a label lies with the pointer at `pointer`: at the start where
    /// it is not there (`start`, where it lies then), else at the end where
    /// it is not there either (`end`), else at the top.
    fn of(start: Bounds<Pixels>, end: Bounds<Pixels>, pointer: gpui::Point<Pixels>) -> Place {
        if !start.contains(&pointer) {
            Place::Start
        } else if !end.contains(&pointer) {
            Place::End
        } else {
            Place::Top
        }
    }
}

impl Element for Corner {
    /// The child's layout.
    type RequestLayoutState = LayoutId;
    /// Where the label lies at the start and at the end, and where it
    /// was laid.
    type PrepaintState = (Bounds<Pixels>, Bounds<Pixels>, Place);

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
    ) -> (LayoutId, LayoutId) {
        let child = self.child.request_layout(window, cx);
        // Over the whole area, the label at the bottom of its start.
        let gap = gpui::rems(GAP);
        let style = Style {
            position: gpui::Position::Absolute,
            inset: gpui::Edges {
                top: px(0.).into(),
                right: px(0.).into(),
                bottom: px(0.).into(),
                left: px(0.).into(),
            },
            display: gpui::Display::Flex,
            flex_direction: gpui::FlexDirection::Column,
            justify_content: Some(gpui::JustifyContent::FlexEnd),
            align_items: Some(gpui::AlignItems::FlexStart),
            padding: gpui::Edges {
                top: gap.into(),
                right: gap.into(),
                bottom: gap.into(),
                left: gap.into(),
            },
            ..Style::default()
        };
        (window.request_layout(style, [child], cx), child)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) -> (Bounds<Pixels>, Bounds<Pixels>, Place) {
        let at_start = window.layout_bounds(*child);
        // At the end, or the top: as far from it as it lies from the start,
        // or from the bottom.
        let gap = at_start.left() - bounds.left();
        let to_end = point(bounds.right() - gap - at_start.right(), px(0.));
        let below = bounds.bottom() - at_start.bottom();
        let to_top = point(px(0.), bounds.top() + below - at_start.top());
        let at_end = Bounds::new(at_start.origin + to_end, at_start.size);
        let place = Place::of(at_start, at_end, window.mouse_position());
        let offset = match place {
            Place::Start => point(px(0.), px(0.)),
            Place::End => to_end,
            Place::Top => to_top,
        };
        let child = &mut self.child;
        window.with_element_offset(offset, |window| child.prepaint(window, cx));
        (at_start, at_end, place)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut LayoutId,
        &mut (at_start, at_end, place): &mut (Bounds<Pixels>, Bounds<Pixels>, Place),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
        // Drawn again only as the pointer moves where the label would lie
        // elsewhere.
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
            if phase == DispatchPhase::Bubble
                && Place::of(at_start, at_end, event.position) != place
            {
                window.refresh();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::Place;
    use gpui::{Bounds, point, px, size};

    /// The label lies at the start unless the pointer is there, then at
    /// the end unless it is there too (a label as wide as the area), then
    /// at the top.
    #[test]
    fn the_label_moves_from_where_the_pointer_is() {
        let start = Bounds::new(point(px(4.), px(96.)), size(px(40.), px(20.)));
        let end = Bounds::new(point(px(156.), px(96.)), size(px(40.), px(20.)));
        assert_eq!(
            Place::of(start, end, point(px(100.), px(100.))),
            Place::Start
        );
        assert_eq!(Place::of(start, end, point(px(10.), px(100.))), Place::End);
        let wide = Bounds::new(point(px(4.), px(96.)), size(px(192.), px(20.)));
        assert_eq!(Place::of(wide, wide, point(px(10.), px(100.))), Place::Top);
        assert_eq!(Place::of(wide, wide, point(px(10.), px(50.))), Place::Start);
    }
}
