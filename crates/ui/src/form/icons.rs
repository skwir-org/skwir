//! A form's icon field (`form::Kind::Icon`): a button, inside the field
//! whose name it decorates where it says so (`Field::inside`), opening a
//! grid of icons under that field: Skwir's own, each named in the reader's
//! language, then the desktop theme's (`skwir_platform::icons::names`,
//! read on a worker once), filtered by what is typed, under a row of its
//! own for none (`form::Field::unset`), shown whatever is typed. Its value
//! names the icon as `registry::Icon` reads it: empty for none.

use std::ops::Range;
use std::sync::Arc;

use gpui::{Entity, Subscription, UniformListScrollHandle};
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

/// A line of the grid: the row of none (the first cell, whatever is
/// typed), a section's heading, or cells side by side, [`COLUMNS`] at
/// most.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    Unset,
    Heading(Section),
    Cells(Range<usize>),
}

impl Line {
    /// The cells it holds: none for a heading.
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

/// The theme's names as the grid offers them: as the theme names them,
/// sorted (`icons::names`), and each folded once (`collate::folded`),
/// what the filter's words are found in, at every key. Made on a worker.
#[derive(Debug)]
pub(super) struct ThemeNames {
    names: Arc<[Box<str>]>,
    /// What `icons::names` gave, held as long as these are, which it
    /// keeps from memory while held (a `Weak`), names left out or not.
    _given: Arc<[Box<str>]>,
    /// Every name folded, one after the other, and where each ends.
    folded: String,
    ends: Box<[usize]>,
}

impl ThemeNames {
    /// `names` and their folded forms: a few milliseconds for a large
    /// theme's tens of thousands, a worker's.
    pub(super) fn of(names: Arc<[Box<str>]>) -> Self {
        let given = Arc::clone(&names);
        // A name `registry::Icon` would not keep is no choice: chosen, it
        // would be refused (a space in it, a letter beyond ASCII).
        let kept =
            |name: &str| Icon::read(&format!("theme:{name}")) == Some(Icon::Theme(name.into()));
        // Sorted, as `icons::names` gives them: a name is found by halves.
        let names = if names.is_sorted() && names.iter().all(|name| kept(name)) {
            names
        } else {
            let mut sorted: Vec<Box<str>> =
                names.iter().filter(|name| kept(name)).cloned().collect();
            sorted.sort();
            sorted.into()
        };
        let mut folded = String::new();
        let ends = names
            .iter()
            .map(|name| {
                folded.push_str(&skwir_core::collate::folded(name));
                folded.len()
            })
            .collect();
        ThemeNames {
            names,
            _given: given,
            folded,
            ends,
        }
    }

    fn len(&self) -> usize {
        self.names.len()
    }

    fn folded(&self, at: usize) -> &str {
        let start = at.checked_sub(1).map_or(0, |before| self.ends[before]);
        &self.folded[start..self.ends[at]]
    }

    fn at(&self, name: &str) -> Option<usize> {
        self.names.binary_search_by(|held| (**held).cmp(name)).ok()
    }
}

/// The grid unfolded under an icon field.
pub(super) struct Grid {
    /// The icon field.
    pub at: usize,
    /// What narrows it, which keeps the keyboard while it is open (what is
    /// typed, an input method's text, a screen reader's echo): the arrows,
    /// the page keys, Home and End move the grid's highlight from there,
    /// which a reader hears as the field's active descendant.
    pub filter: Entity<TextInput>,
    pub scroll: UniformListScrollHandle,
    /// What none comes to, as its field says (`Field::unset`).
    pub unset: Option<Unset>,
    /// The theme's names, read on a worker.
    pub reading: Latest<Arc<ThemeNames>>,
    pub cells: Cells,
    /// What the field held as it unfolded: highlighted once the theme's
    /// names arrive too (a theme's icon is among them), unless the keys
    /// moved or typed since (`moved`).
    pub held: String,
    pub moved: bool,
    pub _sub: Subscription,
}

impl Grid {
    /// The cells what is typed leaves (see [`Cells::refilter`]).
    pub(super) fn refilter(&mut self, typed: &str) {
        self.cells.refilter(typed);
    }
}

/// The first code of the theme's cells (`Cells::shown`): none is 0, Skwir's
/// own are 1 to `OWN.len()`.
const THEME_CODES: usize = 1 + OWN.len();

/// The cells the filter leaves, the one highlighted, and the lines they
/// are laid in: none first, on a line of its own, then Skwir's under their
/// heading, then the theme's under theirs, in lines of [`COLUMNS`],
/// worked out from the counts, never listed.
#[derive(Debug, Default)]
pub(super) struct Cells {
    /// The theme's names, once read.
    theme: Option<Arc<ThemeNames>>,
    /// Skwir's own icons' names folded, in the reader's language: read
    /// once.
    own_folded: Vec<String>,
    /// What the filter leaves, each by its code (see [`THEME_CODES`]), in
    /// order: none first whatever is typed, then Skwir's (to `own`), then
    /// the theme's.
    shown: Vec<usize>,
    /// Where the theme's cells begin.
    pub own: usize,
    /// The cell highlighted.
    pub highlighted: usize,
}

impl Cells {
    /// The theme's names arrived: the next `refilter` offers them.
    pub(super) fn set_theme(&mut self, theme: Arc<ThemeNames>) {
        self.theme = Some(theme);
    }

    /// The theme's names arrived as `typed` stands: offered, and `held`
    /// (what the field holds, unless the keys moved or typed since the grid
    /// unfolded) highlighted where it is among them, a theme's icon now
    /// found. Whether it is.
    pub(super) fn arrived(
        &mut self,
        theme: Arc<ThemeNames>,
        typed: &str,
        held: Option<&str>,
    ) -> bool {
        self.set_theme(theme);
        self.refilter(typed);
        held.is_some_and(|held| self.highlight_named(held))
    }

    /// How many cells are shown, none's included.
    pub(super) fn len(&self) -> usize {
        self.shown.len()
    }

    /// Cell `at`, if shown.
    pub(super) fn cell(&self, at: usize) -> Option<Cell> {
        let code = *self.shown.get(at)?;
        Some(match code {
            0 => Cell::None,
            own if own < THEME_CODES => Cell::Own(OWN[own - 1]),
            theme => Cell::Theme(self.theme.as_ref()?.names.get(theme - THEME_CODES)?.clone()),
        })
    }

    /// The cells what is typed leaves of Skwir's and of the theme's; the
    /// highlight kept on the cell it was on where it is still shown, else
    /// the first. Each name was folded once: typing compares, no more.
    pub(super) fn refilter(&mut self, typed: &str) {
        let was = self.shown.get(self.highlighted).copied();
        if self.own_folded.is_empty() {
            self.own_folded = OWN
                .iter()
                .map(|id| skwir_core::collate::folded(&own_name(id).say()))
                .collect();
        }
        let words = skwir_core::collate::Words::new(typed.trim());
        self.shown.clear();
        self.shown.push(0);
        for (at, folded) in self.own_folded.iter().enumerate() {
            if words.found_in_folded(&[folded]) {
                self.shown.push(1 + at);
            }
        }
        self.own = self.shown.len();
        if let Some(theme) = &self.theme {
            if words.is_empty() {
                self.shown.extend(THEME_CODES..THEME_CODES + theme.len());
            } else {
                self.shown.extend(
                    (0..theme.len())
                        .filter(|at| words.found_in_folded(&[theme.folded(*at)]))
                        .map(|at| THEME_CODES + at),
                );
            }
        }
        // Codes are in order: the cell it was on, found by halves.
        self.highlighted = was
            .and_then(|was| self.shown.binary_search(&was).ok())
            .unwrap_or(0);
    }

    /// Highlight `named`'s cell, where it is shown. Whether it is.
    pub(super) fn highlight_named(&mut self, named: &str) -> bool {
        let code = if named.trim().is_empty() {
            Some(0)
        } else {
            match Icon::read(named) {
                Some(Icon::Own(name)) => OWN.iter().position(|own| *own == name).map(|at| 1 + at),
                Some(Icon::Theme(name)) => self
                    .theme
                    .as_ref()
                    .and_then(|theme| theme.at(&name))
                    .map(|at| THEME_CODES + at),
                None => None,
            }
        };
        match code.and_then(|code| self.shown.binary_search(&code).ok()) {
            Some(at) => {
                self.highlighted = at;
                true
            }
            None => false,
        }
    }

    /// Whether the filter left nothing but none.
    pub(super) fn nothing_matches(&self) -> bool {
        self.shown.len() <= 1
    }

    /// Lines of Skwir's cells and of the theme's.
    fn counts(&self) -> (usize, usize) {
        let own = self.own.saturating_sub(1).div_ceil(COLUMNS);
        let theme = self.shown.len().saturating_sub(self.own).div_ceil(COLUMNS);
        (own, theme)
    }

    /// The line the theme's heading is drawn in, where it is.
    fn theme_heading(&self) -> usize {
        match self.counts().0 {
            0 => 1,
            own => 2 + own,
        }
    }

    /// How many lines are drawn: none's, the headings and the cells'.
    pub(super) fn line_count(&self) -> usize {
        match self.counts() {
            (_, 0) => self.theme_heading(),
            (_, theme) => self.theme_heading() + 1 + theme,
        }
    }

    /// Line `at`, as it is drawn.
    pub(super) fn line(&self, at: usize) -> Option<Line> {
        let (own, theme) = self.counts();
        let heading = self.theme_heading();
        if at == 0 {
            return Some(Line::Unset);
        }
        if own > 0 && at == 1 {
            return Some(Line::Heading(Section::Own));
        }
        if own > 0 && at < 2 + own {
            return Some(Line::Cells(self.cells_of(at - 1)));
        }
        if theme > 0 && at == heading {
            return Some(Line::Heading(Section::Theme));
        }
        (theme > 0 && at < heading + 1 + theme)
            .then(|| Line::Cells(self.cells_of(at - 1 - usize::from(own > 0))))
    }

    /// The cells of line `row`, counting only lines of cells (none's the
    /// first, headings left out).
    fn cells_of(&self, row: usize) -> Range<usize> {
        let (own, _) = self.counts();
        let len = self.shown.len();
        match row {
            0 => 0..1,
            row if row <= own => {
                let start = 1 + (row - 1) * COLUMNS;
                start..(start + COLUMNS).min(self.own)
            }
            row => {
                let start = self.own + (row - own - 1) * COLUMNS;
                start..(start + COLUMNS).min(len)
            }
        }
    }

    /// The line of cells cell `at` is in (see [`Cells::cells_of`]).
    fn row_of(&self, at: usize) -> usize {
        let (own, _) = self.counts();
        match at {
            0 => 0,
            at if at < self.own => 1 + (at - 1) / COLUMNS,
            at => 1 + own + (at - self.own) / COLUMNS,
        }
    }

    /// The line the cell `at` is drawn in.
    pub(super) fn line_of(&self, at: usize) -> usize {
        let (own, _) = self.counts();
        match self.row_of(at) {
            0 => 0,
            row if row <= own => 1 + row,
            row => self.theme_heading() + row - own,
        }
    }

    /// One cell before or after, along the lines (Left, Right), stopping
    /// at the ends.
    pub(super) fn across(&mut self, delta: isize) {
        let last = self.shown.len().saturating_sub(1);
        self.highlighted = self.highlighted.saturating_add_signed(delta).min(last);
    }

    /// `delta` lines up or down (Up, Down, the page keys), to the cell in
    /// the same column, or the last of a shorter line; headings passed
    /// over, the first and the last line reached by a page from nearer
    /// than one. False where there is no line further: Up from the first
    /// is the filter's.
    pub(super) fn lines_by(&mut self, delta: isize) -> bool {
        let (own_lines, theme_lines) = self.counts();
        let here = self.row_of(self.highlighted);
        let there = here
            .saturating_add_signed(delta)
            .min(own_lines + theme_lines);
        if there == here {
            return false;
        }
        let column = self.highlighted - self.cells_of(here).start;
        let line = self.cells_of(there);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(names: &[&str]) -> Arc<ThemeNames> {
        let names: Vec<Box<str>> = names.iter().map(|name| Box::from(*name)).collect();
        Arc::new(ThemeNames::of(names.into()))
    }

    /// Cells shown as the filter would leave them: `own` (none's
    /// included) before the theme's, `count` in all.
    fn laid(own: usize, count: usize) -> Cells {
        Cells {
            shown: (0..count).collect(),
            own,
            ..Cells::default()
        }
    }

    fn lines(cells: &Cells) -> Vec<Line> {
        (0..cells.line_count())
            .map(|at| cells.line(at).unwrap())
            .collect()
    }

    /// None comes first on a line of its own, Skwir's own icons after
    /// under their heading, the theme's after under theirs, each in lines
    /// of COLUMNS; every cell is in the line said to hold it.
    #[test]
    fn the_grid_lays_none_then_skwir_s_then_the_theme_s_in_lines() {
        assert_eq!(
            lines(&laid(10, 13)),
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
            lines(&laid(1, 3)),
            [
                Line::Unset,
                Line::Heading(Section::Theme),
                Line::Cells(1..3)
            ]
        );
        assert_eq!(lines(&laid(1, 1)), [Line::Unset]);
        assert_eq!(
            lines(&laid(4, 4)),
            [Line::Unset, Line::Heading(Section::Own), Line::Cells(1..4)]
        );
        assert_eq!(laid(1, 3).line(3), None);
        for (own, count) in [(1, 1), (4, 4), (10, 13), (56, 56), (56, 200), (1, 17)] {
            let cells = laid(own, count);
            for at in 0..count {
                let line = cells.line(cells.line_of(at)).unwrap();
                assert!(line.cells().contains(&at), "{at} of ({own}, {count})");
            }
        }
    }

    /// Whatever is typed, none stays the first cell, on its own line: a
    /// filter that hides every icon still leaves the way back to none.
    #[test]
    fn none_is_offered_whatever_is_typed() {
        let mut grid = Cells::default();
        grid.set_theme(theme(&["folder", "folder-music", "text-x-generic"]));
        for typed in ["", "folder", "nothing-has-this-name"] {
            grid.refilter(typed);
            assert_eq!(grid.cell(0), Some(Cell::None), "{typed:?}");
            assert_eq!(grid.line(0), Some(Line::Unset), "{typed:?}");
        }
        assert!(grid.nothing_matches());
        grid.refilter("folder");
        assert!(!grid.nothing_matches());
        assert!(
            (grid.own..grid.len())
                .any(|at| grid.cell(at) == Some(Cell::Theme("folder-music".into())))
        );
    }

    /// The theme's names, folded once, are found as typed words are
    /// anywhere: case folded, each word anywhere in the name.
    #[test]
    fn the_theme_s_names_are_found_folded_once() {
        let mut grid = Cells::default();
        grid.set_theme(theme(&["Folder-Music", "folder", "text-x-generic"]));
        grid.refilter("MUSIC folder");
        let found: Vec<Cell> = (grid.own..grid.len())
            .filter_map(|at| grid.cell(at))
            .collect();
        assert_eq!(found, [Cell::Theme("Folder-Music".into())]);
        grid.refilter("");
        assert_eq!(grid.len() - grid.own, 3, "nothing typed: every name");

        // A name no icon field would keep is not offered.
        grid.set_theme(theme(&["kept", "with space", "\u{e9}t\u{e9}", ".hidden"]));
        grid.refilter("");
        let offered: Vec<Cell> = (grid.own..grid.len())
            .filter_map(|at| grid.cell(at))
            .collect();
        assert_eq!(offered, [Cell::Theme("kept".into())]);
    }

    /// Up from the first icons goes to none, Down from none to the first
    /// icons, and Up from none is the filter's.
    #[test]
    fn the_arrows_reach_none_and_leave_it() {
        let mut grid = Cells::default();
        grid.set_theme(theme(&["folder", "folder-music"]));
        grid.refilter("folder");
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

    /// A page up from nearer the top than a page reaches the first line, a
    /// page down from nearer the end the last; in the same column.
    #[test]
    fn a_page_from_near_an_end_reaches_it() {
        let mut grid = laid(56, 200);
        // The third line of Skwir's, its fourth column.
        grid.highlighted = 1 + 2 * COLUMNS + 3;
        assert!(grid.lines_by(-(LINES as isize)));
        assert_eq!(grid.highlighted, 0, "the row of none");
        grid.highlighted = 1 + 2 * COLUMNS + 3;
        assert!(grid.lines_by(1000));
        assert_eq!(grid.line_of(grid.highlighted), grid.line_count() - 1);
        // The last line holds 192 to 199: its fourth column.
        assert_eq!(grid.highlighted, 195);
        assert!(!grid.lines_by(LINES as isize), "no line further");
    }

    /// The value a field holds is highlighted where it is shown: one of
    /// Skwir's, a theme's (found by halves), none.
    #[test]
    fn the_icon_held_is_highlighted() {
        let mut grid = Cells::default();
        grid.set_theme(theme(&["gimp", "folder", "zoom"]));
        grid.refilter("");
        assert!(grid.highlight_named("theme:gimp"));
        assert_eq!(
            grid.cell(grid.highlighted),
            Some(Cell::Theme("gimp".into()))
        );
        assert!(grid.highlight_named("archive"));
        assert_eq!(grid.cell(grid.highlighted), Some(Cell::Own("archive")));
        assert!(grid.highlight_named(""));
        assert_eq!(grid.highlighted, 0);
        assert!(!grid.highlight_named("theme:absent"));
        assert!(!grid.highlight_named("a b"));
    }

    /// The theme's names arriving highlight the icon the field holds,
    /// unless the keys moved since (`held` none): the highlight stays.
    #[test]
    fn the_icon_held_is_highlighted_as_the_names_arrive() {
        let mut grid = Cells::default();
        grid.refilter("");
        assert!(grid.arrived(theme(&["folder", "gimp"]), "", Some("theme:gimp")));
        assert_eq!(
            grid.cell(grid.highlighted),
            Some(Cell::Theme("gimp".into()))
        );

        let mut grid = Cells::default();
        grid.refilter("");
        grid.across(2);
        let was = grid.cell(grid.highlighted);
        assert!(!grid.arrived(theme(&["folder", "gimp"]), "", None), "moved");
        assert_eq!(grid.cell(grid.highlighted), was);

        let mut grid = Cells::default();
        grid.refilter("fold");
        assert!(
            !grid.arrived(theme(&["folder", "gimp"]), "fold", Some("theme:gimp")),
            "not shown"
        );
    }

    /// Names left out of what `icons::names` gave keep it held: its memory
    /// of them lives as long as the grid's.
    #[test]
    fn the_names_given_are_held_with_those_kept() {
        let given: Arc<[Box<str>]> = ["kept", "with space"].map(Box::from).into();
        let weak = Arc::downgrade(&given);
        let names = ThemeNames::of(given);
        assert!(weak.upgrade().is_some());
        assert_eq!(names.len(), 1);
        drop(names);
        assert!(weak.upgrade().is_none());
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
