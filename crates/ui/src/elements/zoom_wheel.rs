//! Ctrl and the wheel, and a pinch (issue 59), zoom what is under the
//! pointer as the zoom keys do
//! where it has the keyboard: the pane's view, a picture or a page (around
//! the pointer, `Shell::preview_zoom_toward`), the text of an inspection. One overlay over what scrolls, taking the wheel in the
//! capture phase: GPUI's scrolling reads no modifier, so what is under it
//! would scroll too. A map has none: its wheel zooms around the pointer,
//! with Ctrl or without.
use gpui::{Context, PinchEvent, ScrollEvent, prelude::*};
use skwir_core::workspace::PaneId;

use crate::shell::Shell;

/// What a step of Ctrl and the wheel sizes (`Shell::zoom_wheel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zoomed {
    /// A pane's view (`ui.zoom`), which stays where it is: the pane drawn
    /// under the pointer, which need not be the active one.
    View(PaneId),
    /// What the preview shows to be looked at: a picture or a page
    /// (`ui.preview_zoom`; a book laid out into pages, its text).
    Preview,
    /// An inspection's text (`ui.inspect` larger or smaller): the panel's,
    /// or the container's view kept above a member (`parked`).
    Text { parked: bool },
}

/// An overlay over the area that scrolls, its last child, so what is drawn
/// over it (a drawer, a popup) keeps the wheel.
pub fn overlay(zoomed: Zoomed, cx: &mut Context<Shell>) -> impl IntoElement {
    let shell = cx.weak_entity();
    gpui::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let (pinched, pinching) = (hitbox.clone(), shell.clone());
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if !phase.capture()
                    || !crate::keymap::secondary(&event.modifiers)
                    || !hitbox.should_handle_scroll(window)
                {
                    return;
                }
                let wheeled = crate::reader_scroll::Wheeled::vertical(event);
                shell
                    .update(cx, |shell, cx| {
                        shell.zoom_wheel(wheeled, zoomed, event.position, window, cx);
                    })
                    .ok();
                cx.stop_propagation();
            });
            // A pinch needs no key held: nothing under it takes one. It is
            // where its fingers are, whatever was used last: after a key,
            // nothing is hovered until the pointer moves.
            window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
                if !phase.capture() || !pinched.is_hovered_at(event.position, window) {
                    return;
                }
                pinching
                    .update(cx, |shell, cx| shell.zoom_pinch(event, zoomed, window, cx))
                    .ok();
                cx.stop_propagation();
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
