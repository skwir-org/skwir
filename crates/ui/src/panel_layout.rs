//! Window-local panel preferences. Temporary openings are not part of the session.

pub(crate) const SIDEBAR_MIN: f32 = 140.;
pub(crate) const PREVIEW_MIN: f32 = 200.;
pub(crate) const PANE_KEEP: f32 = 240.;
/// One compact grid slot with its file-area padding, rounded up.
const PANE_MIN: f32 = 80.;

/// Whether each side panel stays docked beside the files (`true`, the
/// default) or floats over them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Pins {
    pub sidebar: bool,
    pub preview: bool,
}

impl Default for Pins {
    fn default() -> Self {
        Self {
            sidebar: true,
            preview: true,
        }
    }
}

impl Pins {
    /// Keep an open sidebar visible across a pin change. Do not restore the
    /// transient overlay with the next window.
    pub fn pin_sidebar(&mut self, pin: bool, hidden: &mut bool, requested: &mut bool) {
        if self.sidebar != pin {
            let open = if self.sidebar { !*hidden } else { *requested };
            self.sidebar = pin;
            *requested = !pin && open;
            *hidden = !open;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Placement {
    Hidden,
    Docked,
    Floating,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Panels {
    pub sidebar: Placement,
    pub preview_floats: bool,
    pub sidebar_width: f32,
    pub sidebar_limit: f32,
    pub preview_limit: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Space {
    pub width: f32,
    pub across: usize,
    pub pins: Pins,
}

impl Space {
    /// Shrink the file area only as far as a compact tile per pane, then float
    /// the inspector before covering the navigation. A narrow-window fallback
    /// never clears either pin.
    pub fn resolve(
        self,
        right: bool,
        hidden: bool,
        requested: bool,
        sidebar_width: f32,
        corner: f32,
    ) -> Panels {
        let width = self.width.max(0.);
        let panes = self.across.max(1) as f32;
        let minimum = PANE_MIN * panes;
        let sidebar = if self.pins.sidebar && !hidden {
            if width >= minimum + SIDEBAR_MIN {
                Placement::Docked
            } else {
                Placement::Floating
            }
        } else if requested {
            Placement::Floating
        } else {
            Placement::Hidden
        };
        let left_min = if sidebar == Placement::Docked {
            SIDEBAR_MIN
        } else {
            0.
        };
        let preview_floats =
            !self.pins.preview || (right && width < minimum + left_min + PREVIEW_MIN);
        let floating_limit = |min: f32| (width - corner).max(min).min(width);
        let sidebar_limit = if sidebar == Placement::Floating {
            floating_limit(SIDEBAR_MIN)
        } else {
            sidebar_max(width, self.across, right && !preview_floats).min(width)
        };
        let sidebar_width = if sidebar == Placement::Hidden {
            0.
        } else {
            sidebar_width.max(SIDEBAR_MIN).min(sidebar_limit)
        };
        let reserved = if sidebar == Placement::Docked {
            sidebar_width
        } else {
            0.
        };
        let preview_limit = if preview_floats {
            floating_limit(PREVIEW_MIN)
        } else {
            preview_max(width, self.across, reserved).min(width)
        };
        Panels {
            sidebar,
            preview_floats,
            sidebar_width,
            sidebar_limit,
            preview_limit,
        }
    }
}

pub fn sidebar_max(window: f32, panes: usize, preview: bool) -> f32 {
    let kept = PANE_KEEP * panes.max(1) as f32 + if preview { PREVIEW_MIN } else { 0. };
    (window - kept).max(SIDEBAR_MIN)
}

pub fn preview_max(window: f32, panes: usize, sidebar: f32) -> f32 {
    let kept = PANE_KEEP * panes.max(1) as f32 + sidebar;
    (window - kept).max(PREVIEW_MIN)
}

#[cfg(test)]
mod tests {
    use super::{PANE_KEEP, PREVIEW_MIN, Pins, Placement::*, SIDEBAR_MIN, Space};

    fn at(width: f32, sidebar: bool, preview: bool) -> Space {
        Space {
            width,
            across: 1,
            pins: Pins { sidebar, preview },
        }
    }

    #[test]
    fn panels_are_pinned_by_default() {
        let pins = Pins::default();
        assert!(pins.sidebar);
        assert!(pins.preview);
        let space = Space {
            width: 1200.,
            across: 1,
            pins,
        };
        let resolved = space.resolve(true, false, false, 200., 84.);
        assert_eq!(resolved.sidebar, Docked);
        assert!(!resolved.preview_floats);
    }

    #[test]
    fn narrow_window_floats_preview_before_sidebar() {
        // Right preview + docked sidebar + PANE_MIN = 200 + 140 + 80 = 420.
        let space = at(360., true, true);
        let p = space.resolve(true, false, false, 200., 84.);
        assert_eq!(p.sidebar, Docked);
        assert!(p.preview_floats);
        // Below SIDEBAR_MIN + PANE_MIN = 220, the sidebar floats too.
        let tiny = at(200., true, true);
        let p = tiny.resolve(true, false, false, 200., 84.);
        assert_eq!(p.sidebar, Floating);
        assert!(p.preview_floats);
        assert!(tiny.pins.sidebar && tiny.pins.preview);
    }

    #[test]
    fn pin_round_trip_leaves_navigation_open_until_dismissed() {
        let mut space = at(422., false, true);
        let (mut hidden, mut requested) = (true, true);
        for (pin, expected) in [(true, Docked), (true, Docked), (false, Floating)] {
            space.pins.pin_sidebar(pin, &mut hidden, &mut requested);
            assert_eq!(
                space.resolve(true, hidden, requested, 200., 84.).sidebar,
                expected
            );
            assert!(space.pins.preview);
        }
        assert_eq!(
            space.resolve(true, hidden, false, 200., 84.).sidebar,
            Hidden
        );
    }

    #[test]
    fn transient_navigation_is_independent_of_width_and_of_the_other_pin() {
        for width in [422., 900.] {
            for pinned in [false, true] {
                let space = at(width, false, pinned);
                let closed = space.resolve(true, false, false, 200., 84.);
                let open = space.resolve(true, true, true, 200., 84.);
                assert_eq!(closed.sidebar, Hidden);
                assert_eq!(open.sidebar, Floating);
                assert_eq!(open.preview_limit, closed.preview_limit);
                assert_eq!(open.preview_floats, !pinned);
            }
        }
    }

    #[test]
    fn every_resize_bounds_both_edges_and_preserves_file_space() {
        for across in 1..=2 {
            for width in 0..=1600 {
                let w = width as f32;
                let mut space = at(w, true, true);
                space.across = across;
                let p = space.resolve(true, false, false, 900., 84.);
                assert!(p.sidebar_limit <= w && p.preview_limit <= w);
                let left = if p.sidebar == Docked {
                    p.sidebar_width
                } else {
                    0.
                };
                let right = if p.preview_floats {
                    0.
                } else {
                    p.preview_limit
                };
                let keep = if w >= PANE_KEEP * across as f32 + SIDEBAR_MIN + PREVIEW_MIN {
                    PANE_KEEP
                } else {
                    super::PANE_MIN
                };
                assert!(w - left - right >= (keep * across as f32).min(w));
            }
        }
    }
}
