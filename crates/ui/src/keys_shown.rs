//! Where the keyboard is, shown (issue #36): the part of the window that
//! holds it, found once a frame (`Shell::keys_part`). While another part
//! holds it (the sidebar, the preview, the player, the timeline, Activity,
//! the other pane), the files' selection is drawn on `highlight`, their
//! own colors on it, as Dolphin and Finder draw a list that has not the
//! keyboard (`Look::quiet`); a menu, a dialog or a field of the pane takes
//! nothing from them. The part a key moved the keyboard to (F6, Escape, a
//! part's Alt key) is outlined in the accent until a press of the pointer
//! (`Shell::keys_by_key`), as a browser outlines what Tab reached and not
//! what was clicked: set where keys arrive (`Shell::key_ran`), once the
//! keyboard is in another part, never by what an agent, the palette or a
//! click asks. A part a key asks for that is not drawn yet (the preview
//! off, the timeline closed, the pin in the footer) is shown first and
//! takes the keyboard once what it shows is in place (`Wanted`), however
//! long that takes.

use gpui::prelude::FluentBuilder as _;
use gpui::{App, Context, Div, FocusHandle, Styled as _, Window, div, rems};
use skwir_core::words;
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
    /// What runs, open over the files (ADR-114).
    Activity,
    /// Nothing of these: a menu, a dialog, the terminal, no focus.
    #[default]
    Elsewhere,
}

/// A part a key asked the keyboard to, not drawn then (`Shell::want_keys`),
/// and the part that held it: given the keyboard once what it shows is in
/// place, at the end of a sync (`Shell::give_wanted_keys`); dropped when the
/// keyboard moves meanwhile, another key is pressed or the pointer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Wanted {
    part: Part,
    from: Part,
}

/// Whether a part asked for takes the keyboard now.
enum Takes {
    /// Its keys, in place: given them.
    Now(FocusHandle),
    /// Shown, what it shows on its way: kept.
    NotYet,
    /// What it shows takes no keys, or there is none: said.
    Nothing,
    /// Hidden again since: dropped, nothing said.
    Gone,
}

/// The commands that move the keyboard from one part to another, whose
/// keys outline where it went.
pub(crate) const MOVES: [&str; 9] = [
    "ui.focus_next_part",
    "ui.focus_pane",
    "ui.focus_sidebar",
    "ui.focus_preview",
    "ui.focus_player",
    "ui.focus_timeline",
    "ui.focus_other_pane",
    "ui.media_escape",
    "ui.activity",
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
        } else if holds(&self.shown_focus())
            || self.preview_floats() && self.preview_panel_focus.contains_focused(window, cx)
        {
            Part::Preview
        } else if holds(&self.timeline_focus()) {
            Part::Timeline
        } else if holds(&self.activity_keys()) {
            Part::Activity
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

    /// The part holding the keyboard, found once a frame for what it draws
    /// (`keys_at`): where a key's move reached another part, outlined from
    /// now on, until a press of the pointer.
    pub(crate) fn keys_found(&mut self, window: &Window, cx: &App) {
        self.keys_at = self.keys_part(window, cx);
        if self.keys_leaving.is_some_and(|from| from != self.keys_at) {
            self.keys_leaving = None;
            self.keys_by_key = true;
        }
    }

    /// A key ran `name`, the keyboard in `from`: a move of it (`MOVES`)
    /// outlines the part it reaches, at once or once that part is drawn
    /// (`keys_found`), and a move that leaves it where it was outlines
    /// nothing; any other key ends what a move asked. A move it ran on its
    /// way (Enter in the palette on Focus preview) outlines nothing, and
    /// the part it asks for is kept (`Shell::keys_wanted`, dropped before
    /// the key ran).
    pub(crate) fn key_ran(&mut self, name: &str, from: Part) {
        self.keys_leaving = MOVES.contains(&name).then_some(from);
    }

    /// A press of the pointer, which moves the keyboard as it likes: the
    /// outline goes at once, and what a key asked is dropped.
    pub(crate) fn keys_pressed(&mut self, cx: &mut Context<Self>) {
        self.keys_leaving = None;
        self.keys_wanted = None;
        if std::mem::take(&mut self.keys_by_key) {
            cx.notify();
        }
    }

    /// The keyboard asked to `part`, which its command has shown where it
    /// was hidden: given at the end of the next sync, once what the part
    /// shows is in place (`give_wanted_keys`), never on a guess of how
    /// many frames that takes.
    pub(crate) fn want_keys(&mut self, part: Part, window: &Window, cx: &mut Context<Self>) {
        let from = self.keys_part(window, cx);
        self.keys_wanted = Some(Wanted { part, from });
        cx.notify();
    }

    /// At the end of a sync, once the window settled (ADR-163): the part a
    /// key asked for takes the keyboard where what it shows is in place,
    /// says it takes none where it shows something without keys, and keeps
    /// waiting meanwhile. Dropped where the keyboard went elsewhere.
    pub(crate) fn give_wanted_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(wanted) = self.keys_wanted else {
            return;
        };
        if self.keys_part(window, cx) != wanted.from {
            self.keys_wanted = None;
            return;
        }
        let takes = match wanted.part {
            Part::Preview => self.preview_takes_keys(),
            Part::Player => self.player_takes_keys(),
            Part::Timeline => self.timeline_takes_keys(),
            _ => Takes::Gone,
        };
        match takes {
            Takes::NotYet => {}
            Takes::Gone => self.keys_wanted = None,
            Takes::Now(focus) => {
                self.keys_wanted = None;
                window.focus(&focus, cx);
                cx.notify();
            }
            Takes::Nothing => {
                self.keys_wanted = None;
                let said = if wanted.part == Part::Player {
                    words!(
                        shell_no_player = "Nothing is playing or ready to play",
                        note = "Said where the keyboard is asked to go to the player (Alt+M) and neither the pinned player nor the preview has one."
                    )
                } else {
                    words!(
                        shell_preview_takes_no_keys = "What the preview shows takes no keys",
                        note = "Said where the keyboard is asked to go to the preview (Alt+P) and what it shows has no keys of its own: a folder, Properties."
                    )
                };
                self.set_status(said, false, cx);
            }
        }
    }

    /// The preview's keys: what it shows, once read (`shown_focus`); a
    /// player's or a reader's coming after it.
    fn preview_takes_keys(&self) -> Takes {
        if !self.preview.previews() {
            return Takes::Gone;
        }
        if self.preview.waits() {
            return Takes::NotYet;
        }
        if let Some(focus) = self.shown_focus() {
            return Takes::Now(focus);
        }
        if self.preview.phase != crate::preview::PreviewPhase::Idle
            || self.fullscreen_shows().is_some()
        {
            return Takes::NotYet;
        }
        Takes::Nothing
    }

    /// The player's keys: the pin's where it is drawn (the dock, else the
    /// preview showing its track), else the preview's player.
    fn player_takes_keys(&self) -> Takes {
        let have = |focus: &Option<FocusHandle>| focus.clone().map_or(Takes::NotYet, Takes::Now);
        match self.pin_place() {
            Some(crate::player::PinPlace::Dock) => have(&self.player.focus),
            Some(crate::player::PinPlace::Preview) => have(&self.preview.media.focus),
            // The panel opened for its dock was closed again.
            Some(crate::player::PinPlace::Strip) => Takes::Gone,
            None => self
                .preview
                .media
                .focus
                .clone()
                .filter(|_| self.preview.previews())
                .map_or(Takes::Nothing, Takes::Now),
        }
    }

    /// The timeline's keys, once its chart is made for the strip opened.
    fn timeline_takes_keys(&self) -> Takes {
        if !self.timeline().open {
            return Takes::Gone;
        }
        self.timeline_focus().map_or(Takes::NotYet, Takes::Now)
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
