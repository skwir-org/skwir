//! Same-frame button anchors, shared across responsive toolbar variants.
use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, AvailableSpace, Bounds, IntoElement, Pixels, Point, Window, canvas, prelude::*, px,
    size,
};

#[derive(Clone, Default)]
pub struct PopoverAnchor(Rc<Cell<Option<Bounds<Pixels>>>>);

impl PopoverAnchor {
    pub fn marker(&self) -> AnyElement {
        let bounds = self.0.clone();
        canvas(move |value, _, _| bounds.set(Some(value)), |_, (), _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .into_any_element()
    }

    pub fn popup(&self, panel: impl IntoElement) -> AnyElement {
        self.popup_for(
            &crate::elements::adaptive::Chosen::default(),
            vec![panel.into_any_element()],
        )
    }

    /// `panel` under the anchor's end edge (its right, its left mirrored,
    /// `sides::corner`), reaching back toward the start: it stays where it
    /// is as what is before the anchor comes and goes (the view buttons'
    /// menu).
    pub fn popup_right(&self, panel: impl IntoElement) -> AnyElement {
        let mut panel = Some(panel.into_any_element());
        hang(
            std::slice::from_ref(self),
            3,
            gpui::Anchor::TopRight,
            Room::Side,
            move || panel.take(),
        )
    }

    /// `panel` around what the anchor is over: `pad` before, above and
    /// after it, at least `least` wide but never wider than the window,
    /// moved left to stay in it but never short of the anchor's right edge,
    /// as tall as the window leaves under its top at most (a panel that
    /// scrolls shrinks to it). The address field's
    /// card (ADR-098): its top is the field, which draws itself above the
    /// card (deferred at a higher priority), so the text stays where it is
    /// typed.
    pub fn popup_around(
        &self,
        priority: usize,
        pad: Pixels,
        least: Pixels,
        panel: impl IntoElement,
    ) -> AnyElement {
        let anchor = self.0.clone();
        let panel = panel.into_any_element();
        gpui::deferred(
            canvas(
                move |_, window, cx| {
                    let bounds = anchor.get()?;
                    let viewport = window.viewport_size();
                    // Never wider than the window, a narrow one included.
                    let width = (bounds.size.width + pad * 2.)
                        .max(least)
                        .min(viewport.width - MARGIN * 2.)
                        .max(px(0.));
                    let left = if crate::sides::rtl() {
                        // Mirrored: never short of the anchor's left edge,
                        // moved right to stay in the window.
                        let start = MARGIN.min(bounds.left() - pad);
                        let end = (bounds.right() + pad)
                            .max(start + width)
                            .min(viewport.width);
                        (end - width).max(px(0.))
                    } else {
                        let right = (viewport.width - MARGIN).max(bounds.right() + pad);
                        (bounds.left() - pad).min(right - width).max(px(0.))
                    };
                    let top = bounds.top() - pad;
                    let room = (viewport.height - top - MARGIN).max(px(120.));
                    let mut popup = column()
                        .w(width)
                        .max_h(room)
                        .child(panel)
                        .into_any_element();
                    popup.layout_as_root(
                        size(AvailableSpace::Definite(width), AvailableSpace::MaxContent),
                        window,
                        cx,
                    );
                    popup.prepaint_at(gpui::point(left, top), window, cx);
                    Some(popup)
                },
                |_, popup, window, cx| {
                    if let Some(mut popup) = popup {
                        popup.paint(window, cx);
                    }
                },
            )
            .absolute()
            .size(px(0.)),
        )
        .with_priority(priority)
        .into_any_element()
    }

    /// `panel` under the anchor's start edge (its left, its right
    /// mirrored), `width` wide but never wider than the window (moved to
    /// stay in it), at most as tall as the
    /// window: above the anchor where the window's foot leaves too little
    /// under it and its top enough, else as low as it fits. The list under
    /// a field (`reference::FieldHelp`, ADR-137), which must not cover the
    /// field it is typed in. Drawn at `priority` among deferred draws.
    pub fn popup_under(&self, priority: usize, width: Pixels, panel: AnyElement) -> AnyElement {
        self.under(priority, Some(width), panel)
    }

    /// `popup_under`, as wide as the anchor: a form's list of choices
    /// under its field, over what follows, above it where the window's
    /// foot leaves too little room.
    pub fn popup_under_as_wide(&self, priority: usize, panel: AnyElement) -> AnyElement {
        self.under(priority, None, panel)
    }

    fn under(&self, priority: usize, width: Option<Pixels>, panel: AnyElement) -> AnyElement {
        let anchor = self.0.clone();
        gpui::deferred(
            canvas(
                move |_, window, cx| {
                    let bounds = anchor.get()?;
                    let viewport = window.viewport_size();
                    let width = width
                        .unwrap_or(bounds.size.width)
                        .min(viewport.width - MARGIN * 2.)
                        .max(px(0.));
                    let room = (viewport.height - MARGIN * 2.).max(px(120.));
                    let mut popup = column()
                        .w(width)
                        .max_h(room)
                        .child(panel)
                        .into_any_element();
                    let laid = popup.layout_as_root(
                        size(AvailableSpace::Definite(width), AvailableSpace::MaxContent),
                        window,
                        cx,
                    );
                    let gap = px(6.);
                    // From the anchor's start (its left, its right
                    // mirrored), moved to stay in the window.
                    let left = if crate::sides::rtl() {
                        (bounds.right() - width)
                            .max(MARGIN)
                            .min((viewport.width - MARGIN - width).max(px(0.)))
                    } else {
                        bounds
                            .left()
                            .min(viewport.width - MARGIN - width)
                            .max(px(0.))
                    };
                    let under = bounds.bottom() + gap;
                    let over = bounds.top() - gap - laid.height;
                    let top = if under + laid.height <= viewport.height - MARGIN {
                        under
                    } else if over >= MARGIN {
                        over
                    } else {
                        (viewport.height - MARGIN - laid.height).max(px(0.))
                    };
                    popup.prepaint_at(gpui::point(left, top), window, cx);
                    Some(popup)
                },
                |_, popup, window, cx| {
                    if let Some(mut popup) = popup {
                        popup.paint(window, cx);
                    }
                },
            )
            .absolute()
            .size(px(0.)),
        )
        .with_priority(priority)
        .into_any_element()
    }

    /// A popup whose content depends on the variant an adaptive row chose:
    /// `panels[variant]`, or the last one. The choice is read in the deferred
    /// prepaint, after the row made it in this same frame, so a menu can hold
    /// exactly what its toolbar dropped without any size reaching `render`.
    pub fn popup_for(
        &self,
        chosen: &crate::elements::adaptive::Chosen,
        mut panels: Vec<AnyElement>,
    ) -> AnyElement {
        let chosen = chosen.clone();
        below(std::slice::from_ref(self), 3, move || {
            let last = panels.len().checked_sub(1)?;
            Some(panels.swap_remove(chosen.get().unwrap_or(last).min(last)))
        })
    }

    /// `popup_for`, hanging above the anchor and reaching back from its end
    /// edge (as `popup_right`): for a button at the window's foot (the
    /// dock's More), where there is no room below it.
    pub fn popup_above_for(
        &self,
        chosen: &crate::elements::adaptive::Chosen,
        mut panels: Vec<AnyElement>,
    ) -> AnyElement {
        let chosen = chosen.clone();
        hang(
            std::slice::from_ref(self),
            3,
            gpui::Anchor::BottomRight,
            Room::Side,
            move || {
                let last = panels.len().checked_sub(1)?;
                Some(panels.swap_remove(chosen.get().unwrap_or(last).min(last)))
            },
        )
    }

    /// `panel` standing above the anchor, reaching back from its end edge,
    /// drawn at `priority` among deferred draws: what stays open at the
    /// window's foot while popups open over it (Activity).
    pub fn stand_above(&self, priority: usize, panel: AnyElement) -> AnyElement {
        let mut panel = Some(panel);
        hang(
            std::slice::from_ref(self),
            priority,
            gpui::Anchor::BottomRight,
            Room::Side,
            move || panel.take(),
        )
    }

    /// A menu under the first of `anchors` drawn this frame: one opened
    /// from the keyboard hangs from the row it is about, or from the pane
    /// when no row is. Drawn at `priority` among deferred draws. It takes
    /// the window's height (`Room::Window`).
    pub fn popup_first(
        anchors: &[PopoverAnchor],
        priority: usize,
        panel: AnyElement,
    ) -> AnyElement {
        let mut panel = Some(panel);
        hang(
            anchors,
            priority,
            gpui::Anchor::TopLeft,
            Room::Window,
            move || panel.take(),
        )
    }

    /// `popup_first`, standing above the anchor: for a menu at the
    /// window's foot (the terminal's, above its cursor).
    pub fn popup_first_above(
        anchors: &[PopoverAnchor],
        priority: usize,
        panel: AnyElement,
    ) -> AnyElement {
        let mut panel = Some(panel);
        hang(
            anchors,
            priority,
            gpui::Anchor::BottomLeft,
            Room::Window,
            move || panel.take(),
        )
    }

    /// A menu whose corner is at `position`, where the pointer pressed
    /// (its top left, its top right mirrored), taking the window's height
    /// (`Room::Window`).
    pub fn popup_at(position: Point<Pixels>, priority: usize, panel: AnyElement) -> AnyElement {
        let mut panel = Some(panel);
        place(
            priority,
            move |window| {
                let room = window.viewport_size().height - MARGIN * 2.;
                Some((
                    gpui::anchored()
                        .anchor(crate::sides::corner(gpui::Anchor::TopLeft))
                        .position(position)
                        .snap_to_window_with_margin(MARGIN),
                    room,
                ))
            },
            move || panel.take(),
        )
    }

    /// A submenu beside the row the anchor is over: its first row level
    /// with that row, `inset` being the room between its panel's edge and
    /// its rows, the panel meeting the menu's. At the row's end (its right,
    /// its left mirrored), or its start where the window has no room for
    /// it there; moved up to stay in
    /// the window, and as tall as the window at most. Measured, then
    /// placed, in the deferred prepaint, after the row's (`priority`
    /// above the menu's).
    pub fn popup_beside(&self, priority: usize, inset: Pixels, panel: AnyElement) -> AnyElement {
        let anchor = self.0.clone();
        gpui::deferred(
            canvas(
                move |_, window, cx| {
                    let row = anchor.get()?;
                    let view = window.viewport_size();
                    let mut popup = column()
                        .max_h((view.height - MARGIN * 2.).max(px(120.)))
                        .child(panel)
                        .into_any_element();
                    let size = popup.layout_as_root(AvailableSpace::max_size(), window, cx);
                    // Its panel's edge meets the menu's: the row's edge
                    // plus the menu's own inset, less the two borders.
                    let reach = inset - px(2.);
                    // At the row's end (its right, its left mirrored), else
                    // its start where the window has no room there.
                    let after = row.right() + reach;
                    let before = row.left() - reach - size.width;
                    let x = if crate::sides::rtl() {
                        if before >= MARGIN {
                            before
                        } else {
                            after.min(view.width - MARGIN - size.width).max(MARGIN)
                        }
                    } else if after + size.width <= view.width - MARGIN {
                        after
                    } else {
                        before.max(MARGIN)
                    };
                    let y = (row.top() - inset)
                        .min(view.height - MARGIN - size.height)
                        .max(MARGIN);
                    popup.prepaint_at(gpui::point(x, y), window, cx);
                    Some(popup)
                },
                |_, popup, window, cx| {
                    if let Some(mut popup) = popup {
                        popup.paint(window, cx);
                    }
                },
            )
            .absolute()
            .size(px(0.)),
        )
        .with_priority(priority)
        .into_any_element()
    }

    /// Where the anchor was drawn this frame, if it was.
    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.0.get()
    }

    /// What a list hung from this anchor runs on a press outside it
    /// (`on_mouse_down_out`): `close`, but for a press on the anchor, the
    /// button that opened it. That press is the button's own, and its
    /// click closes the list: closed by the press first, the list would be
    /// opened again by the click, the button reading it closed by then.
    pub fn outside(
        &self,
        close: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl Fn(&gpui::MouseDownEvent, &mut Window, &mut gpui::App) + 'static {
        let anchor = self.0.clone();
        move |event, window, cx| {
            if !anchor
                .get()
                .is_some_and(|bounds| bounds.contains(&event.position))
            {
                close(event, window, cx);
            }
        }
    }

    /// Mark where the anchor is, for an element that draws what it is
    /// over itself, from its prepaint (the terminal's cursor cell).
    pub fn mark(&self, bounds: Bounds<Pixels>) {
        self.0.set(Some(bounds));
    }
}

/// How tall a popup may be.
#[derive(Clone, Copy)]
enum Room {
    /// What is left on the anchor's side: a toolbar's popup hangs from
    /// its button and shrinks to that.
    Side,
    /// The window's: a menu is moved to stay in the window, and shrinks
    /// only when taller than it.
    Window,
}

/// Room kept between a popup and the window's edge.
const MARGIN: Pixels = px(8.);

/// Defer until the anchors have prepainted in this same frame, then lay out
/// what `panel` gives under the first that has bounds. No coordinates
/// survive this render or feed back into view state. The panel gets the
/// height left under the anchor: one that scrolls (`toolbar::popup_panel`)
/// shrinks to it instead of running past the window's foot.
fn below(
    anchors: &[PopoverAnchor],
    priority: usize,
    panel: impl FnMut() -> Option<AnyElement> + 'static,
) -> AnyElement {
    hang(anchors, priority, gpui::Anchor::TopLeft, Room::Side, panel)
}

/// `below`, the panel's `corner` at the anchor's opposite edge: a top
/// corner hangs under the anchor, a bottom one stands above it, with the
/// height `room` gives. `corner` is said left to right, and mirrored where
/// the window is (`sides::corner`).
fn hang(
    anchors: &[PopoverAnchor],
    priority: usize,
    corner: gpui::Anchor,
    room: Room,
    panel: impl FnMut() -> Option<AnyElement> + 'static,
) -> AnyElement {
    let anchors: Vec<_> = anchors.iter().map(|a| a.0.clone()).collect();
    // Its start's corner, as the window reads (`sides`): a menu under a
    // button reaches toward the line's end.
    let corner = crate::sides::corner(corner);
    place(
        priority,
        move |window| {
            let bounds = anchors.iter().find_map(|a| a.get())?;
            let gap = px(6.);
            let height = window.viewport_size().height;
            let below = height - bounds.bottom() - gap - MARGIN;
            let above = bounds.top() - gap - MARGIN;
            let center = bounds.center().x;
            // Popups hang by a corner or a side's middle; one anchored at a
            // side's middle (never asked here) hangs below it.
            let (at, side, offset) = match corner {
                gpui::Anchor::TopLeft | gpui::Anchor::LeftCenter => {
                    (bounds.bottom_left(), below, gap)
                }
                gpui::Anchor::TopRight | gpui::Anchor::RightCenter => {
                    (bounds.bottom_right(), below, gap)
                }
                gpui::Anchor::TopCenter => (gpui::point(center, bounds.bottom()), below, gap),
                gpui::Anchor::BottomLeft => (bounds.origin, above, -gap),
                gpui::Anchor::BottomRight => (bounds.top_right(), above, -gap),
                gpui::Anchor::BottomCenter => (gpui::point(center, bounds.top()), above, -gap),
            };
            let room = match room {
                Room::Side => side,
                Room::Window => height - MARGIN * 2.,
            };
            Some((
                gpui::anchored()
                    .anchor(corner)
                    .position(at)
                    .offset(gpui::point(px(0.), offset))
                    .snap_to_window_with_margin(MARGIN),
                room,
            ))
        },
        panel,
    )
}

/// What a popup is laid out in: a column whose texts wrap, but where they
/// say otherwise. A deferred draw keeps the text style of where it hangs
/// (gpui's `deferred`), and the bar a popup hangs from says one line for
/// all it holds (`whitespace_nowrap`): inherited, a popup's text would run
/// past its edge, under its buttons (Activity's card, over the footer).
fn column() -> gpui::Div {
    gpui::div().flex().flex_col().whitespace_normal()
}

/// Draw `panel` deferred, at `priority`: in prepaint, where the window
/// and the anchors are measured, `at` says where it stands and how tall
/// it may be, and it is laid out there.
fn place(
    priority: usize,
    at: impl Fn(&Window) -> Option<(gpui::Anchored, Pixels)> + 'static,
    mut panel: impl FnMut() -> Option<AnyElement> + 'static,
) -> AnyElement {
    gpui::deferred(
        canvas(
            move |_, window, cx| {
                let (popup, room) = at(window)?;
                let mut popup = popup
                    .child(column().max_h(room.max(px(120.))).child(panel()?))
                    .into_any_element();
                popup.layout_as_root(AvailableSpace::max_size(), window, cx);
                popup.prepaint_at(gpui::Point::default(), window, cx);
                Some(popup)
            },
            |_, popup, window, cx| {
                if let Some(mut popup) = popup {
                    popup.paint(window, cx);
                }
            },
        )
        .absolute()
        .size(px(0.)),
    )
    .with_priority(priority)
    .into_any_element()
}
