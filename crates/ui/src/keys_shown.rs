//! Where the keyboard is, shown (issue #36): the part of the window that
//! holds it, found once a frame (`Shell::keys_part`). While another part
//! holds it (the sidebar, the preview, the player, the timeline, the other
//! pane), the files' selection is drawn on `highlight`, their own colors on
//! it, as Dolphin and Finder draw a list that has not the keyboard
//! (`Look::quiet`); a menu, a dialog or a field of the pane takes nothing
//! from them. The part a key moved the keyboard to (F6, Escape, a part's
//! Alt key) is outlined in the accent until a press of the pointer
//! (`Shell::keys_by_key`), as a browser outlines what Tab reached and not
//! what was clicked.

use gpui::prelude::FluentBuilder as _;
use gpui::{App, Div, Styled as _, Window, div, rems};
use skwir_core::workspace::PaneId;

use crate::shell::Shell;
use crate::theme::Theme;

/// A part of the window that may hold the keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Part {
    Files(PaneId),
    Sidebar,
    Preview,
    Player,
    Timeline,
    /// Nothing of these: a menu, a dialog, the terminal, no focus.
    #[default]
    Elsewhere,
}

/// The commands that move the keyboard from one part to another, whose
/// keys outline where it went.
pub(crate) const MOVES: [&str; 8] = [
    "ui.focus_next_part",
    "ui.focus_pane",
    "ui.focus_sidebar",
    "ui.focus_preview",
    "ui.focus_player",
    "ui.focus_timeline",
    "ui.focus_other_pane",
    "ui.media_escape",
];

impl Shell {
    /// The part that holds the keyboard now.
    pub(crate) fn keys_part(&self, window: &Window, cx: &App) -> Part {
        let holds = |focus: &Option<gpui::FocusHandle>| {
            focus
                .as_ref()
                .is_some_and(|focus| focus.contains_focused(window, cx))
        };
        if let Some(pane) = self
            .panes
            .iter()
            .find(|ui| ui.focus.contains_focused(window, cx))
        {
            return Part::Files(pane.id);
        }
        if self.sidebar_keys.focus.contains_focused(window, cx) {
            Part::Sidebar
        } else if self.dock_shown() && holds(&self.player.focus) {
            Part::Player
        } else if holds(&self.shown_focus()) {
            Part::Preview
        } else if holds(&self.timeline_focus()) {
            Part::Timeline
        } else {
            Part::Elsewhere
        }
    }

    /// Whether the files of `pane`, the one drawn, are chosen quietly:
    /// another part of the window holds the keyboard. Asked of the pane
    /// drawn, never `self.pane`, which is the active one wherever a view
    /// draws without `with_pane` (a column of the Columns view).
    pub(crate) fn chosen_quietly(&self, pane: PaneId) -> bool {
        match self.keys_at {
            Part::Files(holds) => holds != pane,
            Part::Elsewhere => false,
            _ => true,
        }
    }

    /// The outline drawn over `part` while it holds the keyboard a key
    /// moved there: a ring in the accent, inside its edge, rounded as a
    /// card's where the window draws cards. Laid over its part (which is
    /// `relative`), it takes no pointer.
    pub(crate) fn keys_outline(&self, part: Part, theme: &Theme) -> Option<Div> {
        (self.keys_by_key && self.keys_at == part).then(|| {
            div()
                .absolute()
                .inset_0()
                .border_2()
                .border_color(theme.accent)
                .when(theme.cards, |d| {
                    d.rounded(rems(crate::elements::frame::RADIUS_REMS))
                })
        })
    }
}
