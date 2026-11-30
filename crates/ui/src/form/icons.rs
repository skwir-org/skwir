//! A form's icon field (`form::Kind::Icon`): a button, inside the field
//! whose name it decorates where it says so (`Field::inside`), opening a
//! grid of icons under that field: Skwir's own, each named in the reader's
//! language, then the desktop theme's (`skwir_platform::icons::names`,
//! read on a worker once), filtered by what is typed, under a row of its
//! own for none (`form::Field::unset`), shown whatever is typed. Its value
//! names the icon as `registry::Icon` reads it: empty for none.

use std::ops::Range;
use std::sync::Arc;

use gpui::{Entity, FocusHandle, Subscription, UniformListScrollHandle};
use skwir_core::form::Unset;
use skwir_core::registry::Icon;
use skwir_core::words;
use skwir_core::words::Words;

use crate::input::TextInput;
use crate::latest::Latest;

/// Icons in a row of the grid.
pub(super) const COLUMNS: usize = 8;
/// A cell's side: an icon of [`ICON`] and room around it. Pictures keep
/// their size whatever the text's (ADR-117).
pub(super) const CELL: f32 = 36.;
/// An icon's side in the grid.
pub(super) const ICON: f32 = 20.;
/// Lines in sight at most: more scroll.
pub(super) const LINES: usize = 7;

/// Skwir's own icons a user's choice may name (a custom action's), in the
/// order offered: what an action works on or does. Each is drawn by the
/// toolbar's set (`toolbar::asset`) and named by [`own_name`].
pub(super) const OWN: [&str; 55] = [
    "open",
    "external",
    "document",
    "image",
    "music",
    "video",
    "cube",
    "map",
    "archive",
    "code",
    "terminal",
    "globe",
    "mail",
    "printer",
    "reading",
    "play",
    "volume",
    "crop",
    "rename",
    "copy",
    "cut",
    "paste",
    "move",
    "trash",
    "file-plus",
    "folder",
    "folder-plus",
    "search",
    "filter",
    "sort",
    "shuffle",
    "refresh",
    "tag",
    "star",
    "bookmark",
    "pin",
    "comment",
    "calendar",
    "history",
    "home",
    "shelf",
    "link",
    "network",
    "lock",
    "eye",
    "info",
    "warning",
    "settings",
    "sliders",
    "keyboard",
    "power",
    "plugin",
    "layers",
    "grid",
    "usage",
];

/// What one of [`OWN`] is called, in the reader's language: what the
/// filter matches, a screen reader hears and a tooltip says.
pub(super) fn own_name(id: &str) -> Words {
    match id {
        "open" => words!(
            form_icon_open = "Open",
            note = "The name of an icon offered for a custom action: an arrow leaving a box."
        ),
        "external" => words!(
            form_icon_external = "Open elsewhere",
            note = "The name of an icon offered for a custom action: an arrow out of a square."
        ),
        "document" => words!(
            form_icon_document = "Document",
            note = "The name of an icon offered for a custom action."
        ),
        "image" => words!(
            form_icon_image = "Picture",
            note = "The name of an icon offered for a custom action."
        ),
        "music" => words!(
            form_icon_music = "Music",
            note = "The name of an icon offered for a custom action."
        ),
        "video" => words!(
            form_icon_video = "Video",
            note = "The name of an icon offered for a custom action: a camera."
        ),
        "cube" => words!(
            form_icon_cube = "3D model",
            note = "The name of an icon offered for a custom action: a cube."
        ),
        "map" => words!(
            form_icon_map = "Map",
            note = "The name of an icon offered for a custom action."
        ),
        "archive" => words!(
            form_icon_archive = "Archive",
            note = "The name of an icon offered for a custom action: a zipped box."
        ),
        "code" => words!(
            form_icon_code = "Code",
            note = "The name of an icon offered for a custom action."
        ),
        "terminal" => words!(
            form_icon_terminal = "Terminal",
            note = "The name of an icon offered for a custom action."
        ),
        "globe" => words!(
            form_icon_globe = "Web",
            note = "The name of an icon offered for a custom action: a globe."
        ),
        "mail" => words!(
            form_icon_mail = "Mail",
            note = "The name of an icon offered for a custom action: an envelope."
        ),
        "printer" => words!(
            form_icon_printer = "Printer",
            note = "The name of an icon offered for a custom action."
        ),
        "reading" => words!(
            form_icon_reading = "Reading",
            note = "The name of an icon offered for a custom action: an open book."
        ),
        "play" => words!(
            form_icon_play = "Play",
            note = "The name of an icon offered for a custom action."
        ),
        "volume" => words!(
            form_icon_volume = "Sound",
            note = "The name of an icon offered for a custom action: a speaker."
        ),
        "crop" => words!(
            form_icon_crop = "Crop",
            note = "The name of an icon offered for a custom action."
        ),
        "rename" => words!(
            form_icon_rename = "Rename",
            note = "The name of an icon offered for a custom action: a pencil."
        ),
        "copy" => words!(
            form_icon_copy = "Copy",
            note = "The name of an icon offered for a custom action."
        ),
        "cut" => words!(
            form_icon_cut = "Cut",
            note = "The name of an icon offered for a custom action: scissors."
        ),
        "paste" => words!(
            form_icon_paste = "Paste",
            note = "The name of an icon offered for a custom action."
        ),
        "move" => words!(
            form_icon_move = "Move",
            note = "The name of an icon offered for a custom action."
        ),
        "trash" => words!(
            form_icon_trash = "Trash",
            note = "The name of an icon offered for a custom action."
        ),
        "file-plus" => words!(
            form_icon_file_plus = "New file",
            note = "The name of an icon offered for a custom action."
        ),
        "folder" => words!(
            form_icon_folder = "Folder",
            note = "The name of an icon offered for a custom action."
        ),
        "folder-plus" => words!(
            form_icon_folder_plus = "New folder",
            note = "The name of an icon offered for a custom action."
        ),
        "search" => words!(
            form_icon_search = "Search",
            note = "The name of an icon offered for a custom action: a magnifier."
        ),
        "filter" => words!(
            form_icon_filter = "Filter",
            note = "The name of an icon offered for a custom action: a funnel."
        ),
        "sort" => words!(
            form_icon_sort = "Sort",
            note = "The name of an icon offered for a custom action."
        ),
        "shuffle" => words!(
            form_icon_shuffle = "Shuffle",
            note = "The name of an icon offered for a custom action."
        ),
        "refresh" => words!(
            form_icon_refresh = "Refresh",
            note = "The name of an icon offered for a custom action: a circling arrow."
        ),
        "tag" => words!(
            form_icon_tag = "Tag",
            note = "The name of an icon offered for a custom action."
        ),
        "star" => words!(
            form_icon_star = "Star",
            note = "The name of an icon offered for a custom action."
        ),
        "bookmark" => words!(
            form_icon_bookmark = "Bookmark",
            note = "The name of an icon offered for a custom action."
        ),
        "pin" => words!(
            form_icon_pin = "Pin",
            note = "The name of an icon offered for a custom action."
        ),
        "comment" => words!(
            form_icon_comment = "Comment",
            note = "The name of an icon offered for a custom action: a speech bubble."
        ),
        "calendar" => words!(
            form_icon_calendar = "Calendar",
            note = "The name of an icon offered for a custom action."
        ),
        "history" => words!(
            form_icon_history = "History",
            note = "The name of an icon offered for a custom action: a clock with an arrow."
        ),
        "home" => words!(
            form_icon_home = "Home",
            note = "The name of an icon offered for a custom action: a house."
        ),
        "shelf" => words!(
            form_icon_shelf = "Shelf",
            note = "The name of an icon offered for a custom action: Skwir's shelf, where files are kept for later."
        ),
        "link" => words!(
            form_icon_link = "Link",
            note = "The name of an icon offered for a custom action: chain links."
        ),
        "network" => words!(
            form_icon_network = "Network",
            note = "The name of an icon offered for a custom action."
        ),
        "lock" => words!(
            form_icon_lock = "Lock",
            note = "The name of an icon offered for a custom action: a padlock."
        ),
        "eye" => words!(
            form_icon_eye = "View",
            note = "The name of an icon offered for a custom action: an eye."
        ),
        "info" => words!(
            form_icon_info = "Information",
            note = "The name of an icon offered for a custom action."
        ),
        "warning" => words!(
            form_icon_warning = "Warning",
            note = "The name of an icon offered for a custom action."
        ),
        "settings" => words!(
            form_icon_settings = "Settings",
            note = "The name of an icon offered for a custom action: a gear."
        ),
        "sliders" => words!(
            form_icon_sliders = "Adjust",
            note = "The name of an icon offered for a custom action: sliders."
        ),
        "keyboard" => words!(
            form_icon_keyboard = "Keyboard",
            note = "The name of an icon offered for a custom action."
        ),
        "power" => words!(
            form_icon_power = "Power",
            note = "The name of an icon offered for a custom action."
        ),
        "plugin" => words!(
            form_icon_plugin = "Plug-in",
            note = "The name of an icon offered for a custom action."
        ),
        "layers" => words!(
            form_icon_layers = "Layers",
            note = "The name of an icon offered for a custom action."
        ),
        "grid" => words!(
            form_icon_grid = "Grid",
            note = "The name of an icon offered for a custom action."
        ),
        "usage" => words!(
            form_icon_usage = "Disk usage",
            note = "The name of an icon offered for a custom action: a pie chart."
        ),
        _ => Words::default(),
    }
}

/// What `named` names, as a screen reader hears it and a tooltip says it:
/// none as `unset` says.
pub(super) fn said_of(named: &str, unset: Option<&Unset>) -> String {
    match Icon::read(named) {
        None => Cell::None.said(unset),
        Some(Icon::Own(name)) => match OWN.iter().find(|own| **own == name) {
            Some(own) => Cell::Own(own).said(unset),
            None => name,
        },
        Some(Icon::Theme(name)) => name,
    }
}

/// A cell of the grid: none (the row above it), one of Skwir's own, one of
/// the theme's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Cell {
    None,
    Own(&'static str),
    Theme(Box<str>),
}

impl Cell {
    /// What the field holds once it is chosen (`registry::Icon::named`).
    pub(super) fn named(&self) -> String {
        match self {
            Cell::None => String::new(),
            Cell::Own(name) => (*name).to_owned(),
            Cell::Theme(name) => Icon::Theme(name.to_string()).named(),
        }
    }

    /// What it is called: an own icon by its name, a theme's as the theme
    /// names it, none as `unset` says, else as such.
    pub(super) fn said(&self, unset: Option<&Unset>) -> String {
        match self {
            Cell::None => match unset {
                Some(unset) => unset.said.say(),
                None => words!(
                    form_icon_none = "No icon",
                    note = "The row above the picker of icons: the action, or its submenu, shows none."
                )
                .say(),
            },
            Cell::Own(name) => own_name(name).say(),
            Cell::Theme(name) => name.to_string(),
        }
    }
}

/// A line of the grid: the row of none (the first of `shown`, whatever is
/// typed), a section's heading, or cells of `shown` side by side,
/// [`COLUMNS`] at most.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    Unset,
    Heading(Section),
    Cells(Range<usize>),
}

impl Line {
    /// The cells of `shown` it holds: none for a heading.
    pub(super) fn cells(&self) -> Range<usize> {
        match self {
            Line::Unset => 0..1,
            Line::Heading(_) => 0..0,
            Line::Cells(cells) => cells.clone(),
        }
    }
}

/// Where the cells after a heading come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Section {
    Own,
    Theme,
}

impl Section {
    pub(super) fn said(self) -> Words {
        match self {
            Section::Own => words!(
                form_icons_own = "Skwir's",
                note = "A heading in the picker of icons: the icons Skwir draws itself, as its menus do."
            ),
            Section::Theme => words!(
                form_icons_theme = "The desktop's",
                note = "A heading in the picker of icons: the icons of the desktop's icon theme."
            ),
        }
    }
}

/// The grid unfolded under an icon field.
pub(super) struct Grid {
    /// The icon field.
    pub at: usize,
    pub filter: Entity<TextInput>,
    /// The grid's own, which holds the keyboard while it is open: what is
    /// typed there goes to the filter.
    pub focus: FocusHandle,
    pub scroll: UniformListScrollHandle,
    /// What none comes to, as its field says (`Field::unset`).
    pub unset: Option<Unset>,
    /// The theme's names, once read.
    pub theme: Option<Arc<[Box<str>]>>,
    pub reading: Latest<Arc<[Box<str>]>>,
    pub cells: Cells,
    pub _sub: Subscription,
}

impl Grid {
    /// The cells what is typed leaves (see [`Cells::refilter`]).
    pub(super) fn refilter(&mut self, typed: &str) {
        self.cells.refilter(typed, self.theme.as_deref());
    }
}

/// The cells the filter leaves, laid in lines, and the one highlighted.
#[derive(Debug, Default)]
pub(super) struct Cells {
    /// None first, whatever is typed, then Skwir's (to `own`), then the
    /// theme's.
    pub shown: Vec<Cell>,
    pub own: usize,
    pub lines: Vec<Line>,
    /// The cell highlighted, in `shown`.
    pub highlighted: usize,
}

impl Cells {
    /// The cells what is typed leaves of Skwir's and of `theme`'s, laid
    /// in lines; the highlight kept on the cell it was on where it is
    /// still shown, else the first.
    pub(super) fn refilter(&mut self, typed: &str, theme: Option<&[Box<str>]>) {
        let was = self.shown.get(self.highlighted).cloned();
        let words = skwir_core::collate::Words::new(typed.trim());
        let mut shown = vec![Cell::None];
        for id in OWN {
            if words.is_empty() || words.found_in(&[own_name(id).say().as_str()]) {
                shown.push(Cell::Own(id));
            }
        }
        self.own = shown.len();
        if let Some(theme) = theme {
            for name in theme {
                if words.is_empty() || words.found_in(&[name]) {
                    shown.push(Cell::Theme(name.clone()));
                }
            }
        }
        self.lines = lay(self.own, shown.len());
        self.highlighted = was
            .and_then(|was| shown.iter().position(|cell| *cell == was))
            .unwrap_or(0);
        self.shown = shown;
    }

    /// Highlight `named`'s cell, where it is shown.
    pub(super) fn highlight_named(&mut self, named: &str) {
        if let Some(at) = self.shown.iter().position(|cell| cell.named() == named) {
            self.highlighted = at;
        }
    }

    /// The line the cell `at` is drawn in.
    pub(super) fn line_of(&self, at: usize) -> usize {
        self.lines
            .iter()
            .position(|line| line.cells().contains(&at))
            .unwrap_or(0)
    }

    /// Whether the filter left nothing but none.
    pub(super) fn nothing_matches(&self) -> bool {
        self.shown.len() <= 1
    }

    /// One cell before or after, along the lines (Left, Right), stopping
    /// at the ends.
    pub(super) fn across(&mut self, delta: isize) {
        let last = self.shown.len().saturating_sub(1);
        self.highlighted = self.highlighted.saturating_add_signed(delta).min(last);
    }

    /// `delta` lines up or down (Up, Down, the page keys), to the cell in
    /// the same column, or the last of a shorter line; headings passed
    /// over. False where there is no line further: Up from the first is
    /// the filter's.
    pub(super) fn lines_by(&mut self, delta: isize) -> bool {
        let cells: Vec<Range<usize>> = self
            .lines
            .iter()
            .map(Line::cells)
            .filter(|cells| !cells.is_empty())
            .collect();
        let Some(here) = cells
            .iter()
            .position(|cells| cells.contains(&self.highlighted))
        else {
            return false;
        };
        let column = self.highlighted - cells[here].start;
        let Some(there) = here
            .checked_add_signed(delta)
            .map(|there| there.min(cells.len() - 1))
        else {
            return false;
        };
        if there == here {
            return false;
        }
        let line = &cells[there];
        self.highlighted = (line.start + column).min(line.end - 1);
        true
    }

    /// The first or the last cell.
    pub(super) fn go_to_end(&mut self, last: bool) {
        self.highlighted = if last {
            self.shown.len().saturating_sub(1)
        } else {
            0
        };
    }
}

/// `count` cells: none first, on its own line, then Skwir's to `own`, then
/// the theme's, in lines of [`COLUMNS`] under their sections' headings.
fn lay(own: usize, count: usize) -> Vec<Line> {
    let mut lines = vec![Line::Unset];
    for (section, cells) in [(Section::Own, 1..own), (Section::Theme, own..count)] {
        if cells.is_empty() {
            continue;
        }
        lines.push(Line::Heading(section));
        let mut start = cells.start;
        while start < cells.end {
            let end = (start + COLUMNS).min(cells.end);
            lines.push(Line::Cells(start..end));
            start = end;
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// None comes first on a line of its own, Skwir's own icons after
    /// under their heading, the theme's after under theirs, each in lines
    /// of COLUMNS.
    #[test]
    fn the_grid_lays_none_then_skwir_s_then_the_theme_s_in_lines() {
        assert_eq!(
            lay(10, 13),
            [
                Line::Unset,
                Line::Heading(Section::Own),
                Line::Cells(1..9),
                Line::Cells(9..10),
                Line::Heading(Section::Theme),
                Line::Cells(10..13),
            ]
        );
        assert_eq!(
            lay(1, 3),
            [
                Line::Unset,
                Line::Heading(Section::Theme),
                Line::Cells(1..3)
            ]
        );
        assert_eq!(lay(1, 1), [Line::Unset]);
    }

    fn names(theme: &[&str]) -> Vec<Box<str>> {
        theme.iter().map(|name| Box::from(*name)).collect()
    }

    /// Whatever is typed, none stays the first cell, on its own line: a
    /// filter that hides every icon still leaves the way back to none.
    #[test]
    fn none_is_offered_whatever_is_typed() {
        let theme = names(&["folder", "folder-music", "text-x-generic"]);
        let mut grid = Cells::default();
        for typed in ["", "folder", "nothing-has-this-name"] {
            grid.refilter(typed, Some(&theme));
            assert_eq!(grid.shown.first(), Some(&Cell::None), "{typed:?}");
            assert_eq!(grid.lines.first(), Some(&Line::Unset), "{typed:?}");
        }
        assert!(grid.nothing_matches());
        grid.refilter("folder", Some(&theme));
        assert!(!grid.nothing_matches());
        assert!(grid.shown[grid.own..].contains(&Cell::Theme("folder-music".into())));
    }

    /// Up from the first icons goes to none, Down from none to the first
    /// icons, and Up from none is the filter's.
    #[test]
    fn the_arrows_reach_none_and_leave_it() {
        let theme = names(&["folder", "folder-music"]);
        let mut grid = Cells::default();
        grid.refilter("folder", Some(&theme));
        grid.highlighted = grid.own;
        while grid.lines_by(-1) {}
        assert_eq!(grid.highlighted, 0);
        assert!(!grid.lines_by(-1), "Up from none goes to the filter");
        assert!(grid.lines_by(1));
        assert_ne!(grid.highlighted, 0);
        grid.go_to_end(false);
        assert_eq!(grid.highlighted, 0);
        grid.across(1);
        assert_eq!(grid.highlighted, 1);
    }

    /// Every icon offered is one Skwir draws, named, once.
    #[test]
    fn every_icon_offered_is_drawn_and_named() {
        let mut seen = std::collections::HashSet::new();
        for id in OWN {
            assert!(seen.insert(id), "{id} offered twice");
            assert!(
                crate::toolbar::asset(&format!("toolbar/{id}.svg")).is_some(),
                "{id} is not bundled"
            );
            assert!(!own_name(id).is_empty(), "{id} has no name");
            assert_eq!(Icon::read(id), Some(Icon::Own(id.to_owned())));
        }
    }
}
