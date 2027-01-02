//! How the window arranges its panes and the preview panel.
//!
//! Three choices, each with an automatic default: whether split panes sit
//! side by side or one above the other, whether the preview is at the right
//! edge or at the bottom, and whether a file of an archive is previewed at
//! the right of its archive's view or under it (`members.rs`). Automatic follows the window's shape: a window
//! taller than it is wide (a portrait screen, half of a screen divided top
//! and bottom) stacks its panes and puts the preview under them. The
//! window's size is known before layout, so this is decided in
//! `Shell::render`, like whether the sidebar fits.
//!
//! A split made "the other way" (Shift+F3) overrides the panes' choice for
//! that split only; closing it forgets the override, so Automatic stays the
//! preference. Everything here is part of the window's shape (`session.rs`).
//!
//! Closing a split closes the pane the user chose (`CloseSplit`): the
//! other one, the active one, or the right one. The Split toggle's
//! tooltip then names it by where it is (`Shell::split_close_tip`).

use gpui::{Context, Window};
use skwir_core::words;
use skwir_core::words::Words;
use skwir_core::workspace::PaneId;

use crate::shell::Shell;

/// What a tab's split keeps while another tab is shown: its own
/// arrangement, if it was made the other way, and how its edge was dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabSplit {
    pub panes: Option<Panes>,
    pub share: f32,
}

impl Default for TabSplit {
    fn default() -> Self {
        TabSplit {
            panes: None,
            share: crate::shell::SPLIT_SHARE,
        }
    }
}

/// How split panes are arranged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Panes {
    #[default]
    Auto,
    /// Side by side.
    Row,
    /// One above the other.
    Column,
}

/// Which pane closing the split takes away (`core.close_split`, General).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CloseSplit {
    /// The other one: the active pane stays.
    Other,
    /// The active one: the other pane stays. The default: a split made
    /// is active (Dolphin's way), so F3 twice puts back what was there.
    #[default]
    Active,
    /// The right one, the lower one stacked, whichever is active.
    Right,
}

impl CloseSplit {
    /// The setting's value; anything else is the default.
    pub fn read(value: Option<&str>) -> Self {
        match value {
            Some("other") => Self::Other,
            Some("right") => Self::Right,
            _ => Self::Active,
        }
    }

    /// The pane of a split to close: `panes` in the window's order (the
    /// left or upper one first), `active` the one with the keyboard.
    pub fn pane(self, panes: &[PaneId], active: PaneId) -> Option<PaneId> {
        if panes.len() < 2 {
            return None;
        }
        match self {
            Self::Other => panes.iter().copied().find(|p| *p != active),
            Self::Active => Some(active),
            Self::Right => panes.last().copied(),
        }
    }
}

/// Where a member's preview goes beside the container's rows it was opened
/// from: at their right, or under them. Automatic uses the panel's longer
/// side: under them in a panel at the right edge, at their right in one at
/// the bottom and in peek.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Member {
    #[default]
    Auto,
    Right,
    Bottom,
}

impl Member {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(Self::Auto),
            "right" => Some(Self::Right),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }

    /// Whether the member is previewed at the right of its container's view, where
    /// Automatic would put it there when `wide`.
    pub fn beside(self, wide: bool) -> bool {
        match self {
            Self::Auto => wide,
            Self::Right => true,
            Self::Bottom => false,
        }
    }
}

/// Where the preview panel goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preview {
    #[default]
    Auto,
    Right,
    Bottom,
}

impl Panes {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(Self::Auto),
            "row" => Some(Self::Row),
            "column" => Some(Self::Column),
            _ => None,
        }
    }
}

impl Preview {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(Self::Auto),
            "right" => Some(Self::Right),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }
}

/// The user's choices, and what they resolved to for the current window.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub panes: Panes,
    pub preview: Preview,
    pub member: Member,
    /// The current split's own arrangement, when it was made the other way.
    pub split: Option<Panes>,
    /// Whether the window counts as tall; kept between the two thresholds
    /// so a window resized through square does not flip back and forth.
    tall: bool,
}

/// How much taller (or wider) than square a window must be to change what
/// Automatic chooses.
const HYSTERESIS: f32 = 1.1;

impl Layout {
    /// Follow the window's shape; call once per frame, before layout.
    pub fn observe(&mut self, width: f32, height: f32) {
        if height >= width * HYSTERESIS {
            self.tall = true;
        } else if width >= height * HYSTERESIS {
            self.tall = false;
        }
    }

    /// What the panes' preference alone gives in this window.
    fn preferred_stacked(&self) -> bool {
        match self.panes {
            Panes::Auto => self.tall,
            Panes::Row => false,
            Panes::Column => true,
        }
    }

    /// Whether split panes are one above the other.
    pub fn stacked(&self) -> bool {
        self.stacked_as(self.split)
    }

    /// Whether a split made `split` (a tab's own arrangement, or none) has
    /// its panes one above the other in this window.
    pub fn stacked_as(&self, split: Option<Panes>) -> bool {
        match split {
            Some(Panes::Row) => false,
            Some(Panes::Column) => true,
            _ => self.preferred_stacked(),
        }
    }

    /// Pinning Automatic holds the currently visible edge across resizes.
    fn keep_preview_edge(&mut self) {
        if self.preview == Preview::Auto {
            self.preview = if self.bottom() {
                Preview::Bottom
            } else {
                Preview::Right
            };
        }
    }

    /// Whether the preview panel is at the bottom.
    pub fn bottom(&self) -> bool {
        match self.preview {
            Preview::Auto => self.tall,
            Preview::Right => false,
            Preview::Bottom => true,
        }
    }

    /// The arrangement `axis` asks a split for: `row`, `column`, or `other`,
    /// the opposite of what the preference gives.
    fn split_for(&self, axis: &str) -> Option<Panes> {
        match axis {
            "other" if self.preferred_stacked() => Some(Panes::Row),
            "other" => Some(Panes::Column),
            axis => Panes::parse(axis).filter(|p| *p != Panes::Auto),
        }
    }

    /// What Automatic currently means, for the menu.
    pub fn tall(&self) -> bool {
        self.tall
    }

    /// The Split toggle's icon and tooltip: the split it makes, or shows
    /// (while split, the tooltip is `Shell::split_close_tip`).
    /// The tooltip is said where it is drawn.
    pub fn split_button(&self) -> (&'static str, Words) {
        if self.stacked() {
            (
                "split-rows",
                words!(
                    layout_split_rows = "Split panes one above the other",
                    note = "The Split toggle's tooltip: what it makes."
                ),
            )
        } else {
            (
                "split",
                words!(
                    layout_split_side = "Split panes side by side",
                    note = "The Split toggle's tooltip: what it makes."
                ),
            )
        }
    }

    /// The Preview toggle's icon: where the panel opens, or is.
    pub fn preview_icon(&self) -> &'static str {
        if self.bottom() {
            "preview-bottom"
        } else {
            "preview"
        }
    }
}

impl Shell {
    /// The pane closing the split takes away, as the preferences say.
    pub fn split_closes(&self) -> Option<PaneId> {
        let panes: Vec<PaneId> = self.panes.iter().map(|p| p.id).collect();
        self.prefs.close_split.pane(&panes, self.pane)
    }

    /// The Split toggle's tooltip while split: the pane it closes, by
    /// where it is. Said where it is drawn.
    pub fn split_close_tip(&self) -> Option<Words> {
        let closes = self.split_closes()?;
        let first = self.panes.first().is_some_and(|p| p.id == closes);
        let tip = match (self.layout.stacked(), first) {
            (false, true) => words!(
                layout_close_left = "Close the left pane",
                note = "The Split toggle's tooltip while split: the pane it closes."
            ),
            (false, false) => words!(
                layout_close_right = "Close the right pane",
                note = "The Split toggle's tooltip while split: the pane it closes."
            ),
            (true, true) => words!(
                layout_close_upper = "Close the upper pane",
                note = "The Split toggle's tooltip while split: the pane it closes."
            ),
            (true, false) => words!(
                layout_close_lower = "Close the lower pane",
                note = "The Split toggle's tooltip while split: the pane it closes."
            ),
        };
        Some(tip)
    }

    /// `ui.split { axis? }`. Without an axis, split or close the split as
    /// the preferences say. With one (`row`, `column`, `other`), split that
    /// way; already split that way, close it; split the other way, turn it.
    pub fn split_command(
        &mut self,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let axis = args.get("axis").and_then(serde_json::Value::as_str);
        let Some(wanted) = axis.and_then(|a| self.layout.split_for(a)) else {
            self.toggle_split(window, cx);
            return;
        };
        let stacked = wanted == Panes::Column;
        if !self.is_split() {
            self.layout.split = (stacked != self.layout.preferred_stacked()).then_some(wanted);
            self.toggle_split(window, cx);
        } else if self.layout.stacked() == stacked {
            self.toggle_split(window, cx);
        } else {
            self.layout.split = (stacked != self.layout.preferred_stacked()).then_some(wanted);
            self.remember_session();
            cx.notify();
        }
    }

    /// `ui.layout { panes?, preview?, member? }`: choose the arrangement.
    /// Choosing the panes' arrangement also turns a split made the other way.
    pub fn layout_command(&mut self, args: &serde_json::Value, cx: &mut Context<Self>) {
        let arg = |key| args.get(key).and_then(serde_json::Value::as_str);
        let panes = arg("panes").map(|v| (v, Panes::parse(v)));
        let preview = arg("preview").map(|v| (v, Preview::parse(v)));
        let member = arg("member").map(|v| (v, Member::parse(v)));
        if let Some((v, None)) = panes {
            self.set_status(
                words!(
                    layout_not_panes = "{ $value } is not a way to arrange panes",
                    value = skwir_core::words::Name(v.to_string()),
                    note = "value: what ui.layout was given for the panes, as given (row, \
                            column, auto)."
                ),
                true,
                cx,
            );
            return;
        }
        if let Some((v, None)) = preview {
            self.set_status(
                words!(
                    layout_not_preview = "{ $value } is not a place for the preview",
                    value = skwir_core::words::Name(v.to_string()),
                    note = "value: what ui.layout was given for the preview, as given (right, \
                            bottom, auto)."
                ),
                true,
                cx,
            );
            return;
        }
        if let Some((v, None)) = member {
            self.set_status(
                words!(
                    layout_not_member = "{ $value } is not a place for a file's preview in \
                                         an archive",
                    value = skwir_core::words::Name(v.to_string()),
                    note = "value: what ui.layout was given for an archive's file's preview, \
                            as given (right, bottom, auto)."
                ),
                true,
                cx,
            );
            return;
        }
        if let Some(pin) = args
            .get("sidebar_pinned")
            .and_then(serde_json::Value::as_bool)
        {
            self.pins
                .pin_sidebar(pin, &mut self.sidebar_hidden, &mut self.sidebar_requested);
        }
        if let Some(pin) = args
            .get("preview_pinned")
            .and_then(serde_json::Value::as_bool)
        {
            self.pins.preview = pin;
            if pin {
                self.layout.keep_preview_edge();
            }
        }
        if let Some((_, Some(panes))) = panes {
            self.layout.panes = panes;
            self.layout.split = None;
        }
        if let Some((_, Some(preview))) = preview {
            self.layout.preview = preview;
        }
        if let Some((_, Some(member))) = member {
            self.layout.member = member;
        }
        self.remember_session();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_follows_the_window_shape_without_flickering_near_square() {
        let mut layout = Layout::default();
        layout.observe(1600., 900.);
        assert!(!layout.stacked() && !layout.bottom());
        layout.observe(900., 1600.);
        assert!(layout.stacked() && layout.bottom());
        // Nearly square: whatever it was stays.
        layout.observe(1000., 1040.);
        assert!(layout.stacked());
        layout.observe(1040., 1000.);
        assert!(layout.stacked());
        layout.observe(1200., 1000.);
        assert!(!layout.stacked());
    }

    #[test]
    fn a_split_the_other_way_overrides_only_that_split() {
        let mut layout = Layout::default();
        layout.observe(1600., 900.);
        assert_eq!(layout.split_for("other"), Some(Panes::Column));
        layout.split = Some(Panes::Column);
        assert!(layout.stacked());
        assert_eq!(layout.panes, Panes::Auto, "the preference is untouched");
        layout.split = None;
        assert!(!layout.stacked());
        assert_eq!(layout.split_for("auto"), None);
        assert_eq!(layout.split_for("row"), Some(Panes::Row));
    }

    #[test]
    fn closing_a_split_closes_the_pane_chosen() {
        let (left, right) = (PaneId(1), PaneId(2));
        let panes = [left, right];
        assert_eq!(CloseSplit::Other.pane(&panes, left), Some(right));
        assert_eq!(CloseSplit::Other.pane(&panes, right), Some(left));
        assert_eq!(CloseSplit::Active.pane(&panes, left), Some(left));
        assert_eq!(CloseSplit::Active.pane(&panes, right), Some(right));
        assert_eq!(CloseSplit::Right.pane(&panes, left), Some(right));
        assert_eq!(CloseSplit::Right.pane(&panes, right), Some(right));
        assert_eq!(CloseSplit::Active.pane(&[left], left), None, "not split");
        assert_eq!(CloseSplit::read(Some("other")), CloseSplit::Other);
        assert_eq!(CloseSplit::read(Some("right")), CloseSplit::Right);
        assert_eq!(CloseSplit::read(None), CloseSplit::Active);
    }

    #[test]
    fn explicit_choices_ignore_the_shape() {
        let mut layout = Layout {
            panes: Panes::Row,
            preview: Preview::Bottom,
            ..Layout::default()
        };
        layout.observe(900., 1600.);
        assert!(!layout.stacked());
        assert!(layout.bottom());
    }

    #[test]
    fn a_member_follows_the_panel_unless_placed() {
        // At the right edge the panel is tall: the member goes under the rows.
        assert!(!Member::Auto.beside(false));
        assert!(Member::Auto.beside(true));
        assert!(Member::Right.beside(false));
        assert!(!Member::Bottom.beside(true));
        assert_eq!(
            serde_json::from_value::<Member>(serde_json::json!("right")).unwrap(),
            Member::Right
        );
    }

    #[test]
    fn choices_serialize_as_words() {
        assert_eq!(
            serde_json::to_value(Panes::Column).unwrap(),
            serde_json::json!("column")
        );
        assert_eq!(
            serde_json::from_value::<Preview>(serde_json::json!("bottom")).unwrap(),
            Preview::Bottom
        );
    }
}
