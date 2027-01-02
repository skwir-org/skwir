//! Where the window's two side panels are: the sidebar, and the panel of
//! the preview and Properties. Each is docked beside the files, or floats
//! over them, as the user keeps it ([`Pins`], a window's own). Worked out
//! from the window's width, known before anything is laid out.

/// The narrowest the sidebar and the preview's panel get.
pub(crate) const SIDEBAR_MIN: f32 = 140.;
pub(crate) const PREVIEW_MIN: f32 = 200.;
/// What each pane keeps when a docked panel is dragged wide, or its
/// neighbour in a split is.
pub(crate) const PANE_KEEP: f32 = 240.;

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
    /// The sidebar docked from now on (`pin`), and shown; or floating, still
    /// open where it was.
    pub(crate) fn pin_sidebar(&mut self, sidebar: &mut Sidebar, pin: bool) {
        if self.sidebar != pin {
            sidebar.over |= !pin && !sidebar.hidden;
            sidebar.hidden = false;
            self.sidebar = pin;
        }
    }
}

/// The sidebar as the user keeps it, and as they opened it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sidebar {
    /// Put away with F9 while it is docked: kept with the window.
    pub hidden: bool,
    /// Opened over the files, where it floats: until it is closed, never
    /// kept.
    pub over: bool,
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
    pub sidebar_width: f32,
    pub sidebar_limit: f32,
    pub preview_limit: f32,
}

/// The window the panels are in: its width, how many panes share it, and
/// which panels are docked.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Space {
    pub width: f32,
    pub across: usize,
    pub pins: Pins,
}

impl Space {
    /// Whether the window has room for the sidebar beside the panes.
    fn sidebar_fits(self) -> bool {
        self.width >= 520. + 300. * self.across.saturating_sub(1) as f32
    }

    /// Whether the sidebar is docked where it shows: pinned, in a window
    /// with room for it. A narrower one hides it, as it always did, until
    /// it is opened over the files.
    pub fn docks_sidebar(self) -> bool {
        self.pins.sidebar && self.sidebar_fits()
    }

    /// Where each is, and how wide each may be. `right`: the preview's panel
    /// is open at the right. `corner`: what a panel that floats leaves of the
    /// files in sight, to press.
    pub fn resolve(self, right: bool, sidebar: Sidebar, sidebar_width: f32, corner: f32) -> Panels {
        let placement = if self.docks_sidebar() {
            if sidebar.hidden {
                Placement::Hidden
            } else {
                Placement::Docked
            }
        } else if sidebar.over {
            Placement::Floating
        } else {
            Placement::Hidden
        };
        let floating_limit = |min: f32| (self.width - corner).max(min).min(self.width);
        let sidebar_limit = if placement == Placement::Floating {
            floating_limit(SIDEBAR_MIN)
        } else {
            sidebar_max(self.width, self.across, right && self.pins.preview)
        };
        let sidebar_width = if placement == Placement::Hidden {
            0.
        } else {
            sidebar_width.min(sidebar_limit)
        };
        let preview_limit = if self.pins.preview {
            let docked = placement == Placement::Docked;
            preview_max(
                self.width,
                self.across,
                if docked { sidebar_width } else { 0. },
            )
        } else {
            floating_limit(PREVIEW_MIN)
        };
        Panels {
            sidebar: placement,
            sidebar_width,
            sidebar_limit,
            preview_limit,
        }
    }

    /// The sidebar shown, or put away again (F9, F6): docked, as the window
    /// keeps it; over the files, until it is closed. Whether that is kept.
    pub fn show_sidebar(self, sidebar: &mut Sidebar, show: bool) -> bool {
        if self.docks_sidebar() {
            *sidebar = Sidebar {
                hidden: !show,
                over: false,
            };
            return true;
        }
        sidebar.over = show;
        false
    }
}

/// The widest a docked sidebar may be: the window less what the panes keep
/// and, with the preview open at the right (`preview`), the panel's minimum.
/// The panel gives way to it down to that minimum (`preview_max` counts the
/// sidebar as drawn), never the panes.
pub fn sidebar_max(window: f32, panes: usize, preview: bool) -> f32 {
    let kept = PANE_KEEP * panes.max(1) as f32 + if preview { PREVIEW_MIN } else { 0. };
    (window - kept).max(SIDEBAR_MIN)
}

/// The widest a docked preview may be: the window less what the panes keep
/// and the sidebar is docked at (`sidebar`, 0 when it is not). Never a fixed
/// number: a wide window has room for a wide page.
pub fn preview_max(window: f32, panes: usize, sidebar: f32) -> f32 {
    let kept = PANE_KEEP * panes.max(1) as f32 + sidebar;
    (window - kept).max(PREVIEW_MIN)
}

#[cfg(test)]
mod tests {
    use super::{Pins, Placement::*, Sidebar, Space};

    const CORNER: f32 = 84.;

    fn at(width: f32, sidebar: bool, preview: bool) -> Space {
        Space {
            width,
            across: 1,
            pins: Pins { sidebar, preview },
        }
    }

    const SHOWN: Sidebar = Sidebar {
        hidden: false,
        over: false,
    };

    /// Nothing changes for whoever floats nothing: docked where there is
    /// room, hidden where there is not, the preview never floating.
    #[test]
    fn pinned_panels_are_where_they_always_were() {
        assert!(Pins::default().sidebar && Pins::default().preview);
        let wide = at(1200., true, true).resolve(true, SHOWN, 200., CORNER);
        assert_eq!(wide.sidebar, Docked);
        assert!((wide.sidebar_width - 200.).abs() < 0.1);
        assert!((wide.preview_limit - 760.).abs() < 0.1);
        for width in [519., 360., 200.] {
            let narrow = at(width, true, true).resolve(true, SHOWN, 200., CORNER);
            assert_eq!(narrow.sidebar, Hidden, "{width}");
            assert!(narrow.sidebar_width.abs() < 0.1);
        }
        let mut split = at(819., true, true);
        split.across = 2;
        assert_eq!(split.resolve(true, SHOWN, 200., CORNER).sidebar, Hidden);
    }

    /// F9 in a window too narrow opens it over the files, and closes it,
    /// whatever the window keeps of it; wide again, it is docked as kept.
    #[test]
    fn a_narrow_window_opens_the_sidebar_over_the_files() {
        let (narrow, wide) = (at(400., true, true), at(1200., true, true));
        for hidden in [false, true] {
            let mut sidebar = Sidebar {
                hidden,
                over: false,
            };
            assert!(!narrow.show_sidebar(&mut sidebar, true), "nothing is kept");
            let open = narrow.resolve(false, sidebar, 200., CORNER);
            assert_eq!(open.sidebar, Floating);
            assert_eq!(sidebar.hidden, hidden);
            let kept = if hidden { Hidden } else { Docked };
            assert_eq!(wide.resolve(false, sidebar, 200., CORNER).sidebar, kept);
            assert!(!narrow.show_sidebar(&mut sidebar, false));
            assert_eq!(narrow.resolve(false, sidebar, 200., CORNER).sidebar, Hidden);
            assert_eq!(sidebar.hidden, hidden);
        }
        let mut sidebar = SHOWN;
        assert!(wide.show_sidebar(&mut sidebar, false), "kept");
        assert_eq!(wide.resolve(false, sidebar, 200., CORNER).sidebar, Hidden);
    }

    #[test]
    fn a_sidebar_pinned_or_floated_stays_open() {
        let mut space = at(1200., true, true);
        let mut sidebar = SHOWN;
        for (pin, expected) in [(false, Floating), (true, Docked), (true, Docked)] {
            space.pins.pin_sidebar(&mut sidebar, pin);
            let now = space.resolve(false, sidebar, 200., CORNER).sidebar;
            assert_eq!(now, expected);
        }
        // Put away, it floats once it is opened, and not before.
        space.show_sidebar(&mut sidebar, false);
        space.pins.pin_sidebar(&mut sidebar, false);
        assert_eq!(space.resolve(false, sidebar, 200., CORNER).sidebar, Hidden);
        // Docked again, it shows.
        space.pins.pin_sidebar(&mut sidebar, true);
        assert_eq!(space.resolve(false, sidebar, 200., CORNER).sidebar, Docked);
    }

    /// A panel that floats takes no room of the other's, nor of the files',
    /// and leaves some of them in sight.
    #[test]
    fn a_floating_panel_takes_no_room() {
        let over = Sidebar {
            hidden: false,
            over: true,
        };
        for width in [422., 900.] {
            let closed = at(width, false, true).resolve(true, SHOWN, 900., CORNER);
            let open = at(width, false, true).resolve(true, over, 900., CORNER);
            assert_eq!((closed.sidebar, open.sidebar), (Hidden, Floating));
            assert!((open.preview_limit - closed.preview_limit).abs() < 0.1);
            assert!((open.sidebar_width - (width - CORNER)).abs() < 0.1);
            let floats = at(width, false, false).resolve(true, SHOWN, 200., CORNER);
            assert!((floats.preview_limit - (width - CORNER)).abs() < 0.1);
        }
        // Never wider than the window, however small.
        let tiny = at(120., false, false).resolve(true, over, 900., CORNER);
        assert!(tiny.sidebar_limit <= 120. && tiny.preview_limit <= 120.);
    }
}
