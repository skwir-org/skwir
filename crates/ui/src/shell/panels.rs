//! Place each panel once. Floating panels are siblings of the file area,
//! below menus and dialogs, so their own popovers can still defer normally.

use gpui::{AnyElement, Context, Window, div, prelude::*, px};

use super::Shell;
use crate::panel_layout::{Panels, Placement, Space};
use crate::sides::Sides;
use crate::sizes::Scale;
use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Edge {
    Start,
    End,
    Bottom,
}

impl Shell {
    pub(crate) fn panels(&self, window: &Window) -> Panels {
        let scale = Scale::of(window);
        Space {
            width: f32::from(crate::title_bar::body(window).size.width),
            across: self.panes_across(),
            pins: self.pins,
        }
        .resolve(
            self.preview.panel_open() && !self.layout.bottom(),
            self.sidebar_hidden,
            self.sidebar_requested,
            scale.f(self.sidebar_width),
            scale.f(2. * crate::address::PANE_ROW_HEIGHT),
        )
    }

    pub(crate) fn floating_sidebar_open(&self, window: &Window) -> bool {
        self.panels(window).sidebar == Placement::Floating
    }

    pub(crate) fn floating_preview_open(&self, window: &Window) -> bool {
        self.preview.panel_open() && !self.preview.peek && self.panels(window).preview_floats
    }

    pub(crate) fn dismiss_sidebar_overlay(&mut self, cx: &mut Context<Self>) -> bool {
        if self.sidebar_requested {
            self.sidebar_requested = false;
            self.ringed = None;
            cx.notify();
            true
        } else {
            false
        }
    }

    pub(crate) fn dismiss_floating_sidebar(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.dismiss_sidebar_overlay(cx) {
            return true;
        }
        // A pinned sidebar forced to float by a narrow window still closes on Escape,
        // without overwriting the saved docked preference for wider windows.
        if self.pins.sidebar && !self.sidebar_hidden && self.floating_sidebar_open(window) {
            self.sidebar_hidden = true;
            self.ringed = None;
            cx.notify();
            return true;
        }
        false
    }

    pub(crate) fn dismiss_preview_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.floating_preview_open(window)
            && !self.modal_open()
            && self.toolbar_menu.is_none()
            && self.preview.menu.is_none()
        {
            self.preview.preview_on = false;
            self.preview.properties_on = false;
            self.panel_switched(window, cx);
            true
        } else {
            false
        }
    }

    pub(crate) fn dismiss_floating_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal_open()
            || self.toolbar_menu.is_some()
            || self.preview.menu.is_some()
            || self.preview.peek
        {
            return;
        }
        let closed =
            self.dismiss_floating_sidebar(window, cx) || self.dismiss_preview_overlay(window, cx);
        if closed {
            window.focus(&self.ui().focus, cx);
            cx.notify();
        }
    }

    /// Move an existing panel out of the flex row. Its solid ground and
    /// hitbox cover only the panel, leaving the file view live beside it.
    pub(super) fn floating_panel(
        &self,
        content: AnyElement,
        edge: Edge,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let inset = self.frame_inset(theme, window);
        div()
            .absolute()
            .when(edge != Edge::Bottom, |d| d.top(px(inset.top)))
            .bottom(px(inset.bottom))
            .when(edge == Edge::Start, |d| {
                d.inset_start(px(0.)).on_mouse_down_out(cx.listener(
                    |this, _: &gpui::MouseDownEvent, window, cx| {
                        // Menus and dialogs anchored here own their outside presses.
                        if !this.modal_open() && this.toolbar_menu.is_none() && !this.preview.peek {
                            this.dismiss_sidebar_overlay(cx);
                            if this.sidebar_keys.focus.contains_focused(window, cx) {
                                window.focus(&this.ui().focus, cx);
                            }
                        }
                    },
                ))
            })
            .when(edge == Edge::End, |d| {
                d.inset_end(px(0.))
                    .track_focus(&self.preview_panel_focus)
                    .tab_stop(true)
            })
            .when(edge == Edge::Bottom, |d| {
                let left = if self.panels(window).sidebar == Placement::Docked {
                    self.sidebar_drawn
                } else {
                    0.
                };
                d.inset_start(px(left))
                    .inset_end(px(0.))
                    .flex_col()
                    .track_focus(&self.preview_panel_focus)
                    .tab_stop(true)
            })
            .flex()
            .max_w_full()
            .overflow_hidden()
            .occlude()
            .bg(theme.bar)
            .child(content)
            .into_any_element()
    }
}
