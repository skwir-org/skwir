//! The side panels that float over the files (`panel_layout`): where each
//! is this frame, how it is opened and closed, and what it is drawn in.
//! Drawn over the files, below menus and dialogs, in the one frame that
//! draws the rest: nothing under it moves as it comes and goes.

use gpui::{AnyElement, Context, MouseButton, Window, div, prelude::*, px};

use super::Shell;
use crate::panel_layout::{Panels, Space};
use crate::sides::Sides;
use crate::sizes::Scale;
use crate::theme::Theme;

/// The window's edge a floating panel is at.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Edge {
    Start,
    End,
    Bottom,
}

impl Shell {
    pub(crate) fn panel_space(&self, window: &Window) -> Space {
        Space {
            width: f32::from(crate::title_bar::body(window).size.width),
            across: self.panes_across(),
            pins: self.pins,
        }
    }

    pub(crate) fn panels(&self, window: &Window) -> Panels {
        let scale = Scale::of(window);
        self.panel_space(window).resolve(
            self.preview.panel_open() && !self.layout.bottom(),
            self.sidebar,
            scale.f(self.sidebar_width),
            scale.f(2. * crate::address::PANE_ROW_HEIGHT),
        )
    }

    /// Show the sidebar, or put it away: docked, the window keeps that;
    /// over the files, where it floats, until it is closed.
    pub(crate) fn show_sidebar(&mut self, show: bool, window: &Window, cx: &mut Context<Self>) {
        if self
            .panel_space(window)
            .show_sidebar(&mut self.sidebar, show)
        {
            self.remember_session();
        }
        if !show {
            // Hidden under the pointer, its place is never left.
            self.ringed = None;
        }
        cx.notify();
    }

    /// The sidebar open over the files is closed: a place in it was gone to,
    /// Escape was pressed, or the files were. Whether it was open so.
    pub(crate) fn close_floating_sidebar(&mut self, cx: &mut Context<Self>) -> bool {
        let open = std::mem::take(&mut self.sidebar.over);
        if open {
            self.ringed = None;
            cx.notify();
        }
        open
    }

    /// Whether the panel of the preview and Properties is open over the
    /// files.
    pub(crate) fn preview_floats(&self) -> bool {
        self.preview.panel_open() && !self.preview.peek && !self.pins.preview
    }

    /// How much of the files the preview covers at the window's end.
    pub(super) fn preview_covers(&self, window: &Window) -> f32 {
        if self.preview_floats() && !self.layout.bottom() {
            self.preview.width.min(self.preview_width_limit(window))
        } else {
            0.
        }
    }

    /// What a preview over the files at the bottom leaves in sight under it:
    /// the files' footer, and the terminal.
    pub(crate) fn preview_foot(&self, theme: &Theme, window: &Window) -> f32 {
        if !self.preview_floats() || !self.layout.bottom() {
            return 0.;
        }
        let terminal = if self.terminal.open {
            let gutter = if theme.cards {
                crate::elements::frame::GUTTER
            } else {
                0.
            };
            self.terminal_height(window) + gutter
        } else {
            0.
        };
        Scale::of(window).f(crate::status::HEIGHT) + terminal
    }

    fn close_floating_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let open = self.preview_floats();
        if open {
            self.preview.preview_on = false;
            self.preview.properties_on = false;
            self.panel_switched(window, cx);
        }
        open
    }

    /// Whether Escape closes a floating panel: one is open, and nothing is
    /// over it that Escape closes first.
    pub(crate) fn floating_panel_closes(&self) -> bool {
        (self.sidebar.over || self.preview_floats())
            && !self.modal_open()
            && self.toolbar_menu.is_none()
            && self.preview.menu.is_none()
            && !self.preview.peek
            && self.chooser.is_none()
            && !self.plans.making()
    }

    /// `ui.dismiss_floating_panel` (Escape): the sidebar first, which is over
    /// the preview, then the preview; the keyboard to the files.
    pub(crate) fn dismiss_floating_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.floating_panel_closes()
            && (self.close_floating_sidebar(cx) || self.close_floating_preview(window, cx))
        {
            window.focus(&self.ui().focus, cx);
            cx.notify();
        }
    }

    /// The keyboard leaves the floating panel that holds it for the files:
    /// the panel closes, being over them.
    pub(crate) fn close_panel_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar_keys.focus.contains_focused(window, cx) {
            self.close_floating_sidebar(cx);
        } else if self.preview_panel_focus.contains_focused(window, cx) {
            self.close_floating_preview(window, cx);
        }
    }

    /// `content`, a panel, over the files at `edge`, on a ground of its own.
    /// It takes the pointer over itself alone: the files beside it stay
    /// live. The sidebar closes once the files are pressed, at the release:
    /// files dragged to it from beside find it there.
    pub(super) fn floating_panel(
        &self,
        content: AnyElement,
        edge: Edge,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let inset = self.frame_inset(theme, window);
        let scale = Scale::of(window);
        // Skwir's own title bar, on the cards' frame (`framed`).
        let band = if self.title_bar.drawn == crate::title_bar::Drawn::Compact {
            scale.f(crate::title_bar::ROW_HEIGHT)
        } else {
            0.
        };
        let foot = if edge == Edge::Bottom {
            self.preview_foot(theme, window)
        } else {
            0.
        };
        let start = if edge == Edge::Bottom && self.sidebar_docked {
            self.sidebar_drawn
        } else {
            0.
        };
        div()
            .absolute()
            .bottom(px(inset.bottom + foot))
            // From the top of the frame, whose gutter holds the edge of the
            // card under it.
            .when(edge != Edge::Bottom, |d| d.top(px(band)).pt(px(inset.top)))
            .when(edge != Edge::End, |d| d.inset_start(px(start)))
            .when(edge != Edge::Start, |d| d.inset_end(px(0.)))
            .when(edge == Edge::Bottom, gpui::Styled::flex_col)
            .when(edge == Edge::Start, |d| {
                d.on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        // A menu over it is pressed, or something dragged
                        // from it or to it is let go of.
                        if cx.has_active_drag() || !this.floating_panel_closes() {
                            return;
                        }
                        let held = this.sidebar_keys.focus.contains_focused(window, cx);
                        if this.close_floating_sidebar(cx) && held {
                            window.focus(&this.ui().focus, cx);
                        }
                    }),
                )
            })
            .flex()
            .max_w_full()
            .occlude()
            .bg(theme.bar)
            .shadow_lg()
            .child(content)
            .into_any_element()
    }
}
