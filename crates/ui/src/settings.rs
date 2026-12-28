//! The Settings dialog: a self-contained view over the core's settings schema,
//! plugin host and key hints. It holds no reference to the shell, so it can be
//! hosted in an overlay or in a window of its own.
//!
//! Changes apply immediately. Switches and choices submit on click; text and
//! number fields submit on Enter or when they lose focus. Every change goes
//! through `settings.apply`, which saves atomically on a worker; while one save
//! is in flight later changes wait in `queue` and leave as one batch. A failed
//! save restores the live value next to the control and says why.
//!
//! Rendering lives in `settings_view.rs`.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use gpui::{
    AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window,
};
use skwir_core::App;
use skwir_core::command::{Invocation, Outcome};
use skwir_core::plugin::{PluginInfo, RequirementStatus};
use skwir_core::settings::{SaveState, Section, SettingKind, SettingSpec, page, section};
use std::sync::Mutex;

use skwir_core::words;
use skwir_core::words::{List, Words};

use crate::elements::popover::PopoverAnchor;
use crate::input::{InputEvent, TextInput};
use crate::keymap::Bound;

/// A choice's Automatic: what the desktop, the system or skwir chooses.
pub(crate) fn automatic() -> Words {
    words!(
        settings_automatic = "Automatic",
        note = "A setting's choice: what the desktop, the system or skwir chooses here."
    )
}

/// A look's choice, light.
fn light() -> Words {
    words!(
        settings_light = "Light",
        note = "A setting's choice: the light look."
    )
}

/// A look's choice, dark.
fn dark() -> Words {
    words!(
        settings_dark = "Dark",
        note = "A setting's choice: the dark look."
    )
}

/// A choice kept as it was chosen though it is not installed here.
fn not_installed(chosen: &str) -> Words {
    words!(
        settings_not_installed = "{ $name } (not installed)",
        name = chosen,
        note = "A choice of a setting, kept though it is not installed: name is a font's family or an icon theme's folder, as written."
    )
}

/// Settings namespaces that are not plugins, each a page of the dialog:
/// what skwir does with files, how it looks, and how the preview reads.
/// A preference goes where its subject is: the plugin whose content it
/// concerns has it on its page (an engine, the player of audio and video);
/// one the shell applies to several plugins' content is a namespace of the
/// shell's own, as `reading` is for the reader and reading mode, and the
/// colors code is drawn in, shared by documents, books, comics, Markdown
/// and the code view. `ui` is only how skwir looks.
pub const CORE_OWNER: &str = "core";
pub const UI_OWNER: &str = "ui";
pub const READING_OWNER: &str = "reading";
/// The stores notes are kept in (ADR-027), shared by several plugins.
pub const NOTES_OWNER: &str = skwir_core::notes::SETTINGS;
/// What leaves skwir (ADR-044): the private folders.
pub const PRIVACY_OWNER: &str = skwir_core::permissions::SETTINGS;

pub const THEME_KEY: &str = "ui.theme";
/// Where skwir's colors and accent are read (ADR-071, amended 2026-11-05;
/// `desktop_style::Source`): Automatic, skwir's own, GTK's or Qt's. Linux
/// only, until macOS's and Windows' colors are read.
pub const COLORS_FROM_KEY: &str = "ui.colors_from";
/// 0.3.0's switch Colors from replaced, read only to move what it said
/// (`desktop_style::keep_own_colors`, `keep_own_fonts`).
pub const DESKTOP_COLORS_KEY: &str = "ui.desktop_colors";
/// The fonts skwir writes in, by role (ADR-073, `fonts.rs`): the
/// interface's, what is read, code. Each is Automatic or a family.
pub const FONT_KEY: &str = "ui.font";
pub const READING_FONT_KEY: &str = "reading.font";
pub const CODE_FONT_KEY: &str = "ui.code_font";
/// The three, in that order.
pub const FONT_KEYS: [&str; 3] = [FONT_KEY, READING_FONT_KEY, CODE_FONT_KEY];
/// The fonts' Automatic.
pub const FONT_AUTO: &str = "auto";
/// Where the fonts a font setting's Automatic writes in, and their sizes,
/// are read (ADR-117, `desktop_style::Source`): Automatic, skwir's own,
/// and GTK's or Qt's where they are read apart.
pub const FONTS_FROM_KEY: &str = "ui.fonts_from";
/// The text sizes, by part of the window (ADR-117, `sizes.rs`): a step of
/// `sizes::STEPS`, a percentage of the part's 100 %.
pub const TEXT_SIZE_KEY: &str = "ui.text_size";
pub const FILES_TEXT_SIZE_KEY: &str = "ui.files_text_size";
pub const READING_TEXT_SIZE_KEY: &str = "reading.text_size";
pub const CODE_TEXT_SIZE_KEY: &str = "ui.code_text_size";
/// How opaque the window's own grounds are, in percent (ADR-119,
/// `theme::Opacity`): the chrome's, the files', and what a preview shows.
pub const OPACITY_KEY: &str = "ui.background_opacity";
pub const FILES_OPACITY_KEY: &str = "ui.files_background_opacity";
pub const PREVIEW_OPACITY_KEY: &str = "ui.preview_background_opacity";
/// The window's areas drawn as cards on its frame (ADR-123).
pub const CARDS_KEY: &str = "ui.cards";
/// Cards by default since 2026-11-07; off, the window is apart by lines,
/// as before.
pub const CARDS_DEFAULT: bool = true;
/// Where the window's title and its buttons are (ADR-138,
/// `title_bar::TitleBar`), on every system.
pub const TITLE_BAR_KEY: &str = "ui.title_bar";
/// The least opacity a ground takes: below it, text over a light
/// background behind a dark look would no longer read.
pub const OPACITY_LEAST: i64 = 50;
/// The icon theme skwir draws with, by its folder's name; Automatic is the
/// desktop's (`icons::IconCache::set_theme`). The free desktops' only:
/// macOS and Windows draw the system's own icons.
pub const ICON_THEME_KEY: &str = "ui.icon_theme";
/// `ui.icon_theme`'s Automatic.
pub const ICON_THEME_AUTO: &str = "auto";
pub const DATES_KEY: &str = "ui.date_format";
/// Whether adjacent folder groups may share a grid row.
pub const GRID_PACK_FOLDERS_KEY: &str = "ui.grid_pack_folders";
/// Whether the grid crops thumbnails to fill their box.
pub const GRID_FILL_KEY: &str = "ui.grid_fill";
/// How hidden files are drawn while shown (`views::entry::HiddenLook`,
/// issue #46): dimmed by default.
pub const HIDDEN_LOOK_KEY: &str = "ui.hidden_look";
/// How a drag of several files is drawn (`dragicon::Layout`).
pub const DRAG_IMAGE_KEY: &str = "ui.drag_image";
/// The dialog's pages unfolded to show all their settings (ADR-072), by
/// their words: the window's state, kept until folded again.
pub const UNFOLDED_KEY: &str = "ui.settings_unfolded";
/// The views given a button beside the address, or whose button was
/// taken away (`address::ViewButtons`): made from the buttons' own menu.
pub const VIEW_BUTTONS_KEY: &str = "ui.view_buttons";
/// Whether the views have buttons beside the address at all: off, one
/// button, the view shown, opens the View menu, as in a narrow pane.
pub const VIEW_BUTTONS_SHOWN_KEY: &str = "ui.view_buttons_shown";
/// Whether Up stands after Back and Forward on each pane's row.
pub const UP_BUTTON_KEY: &str = "ui.up_button";
/// Whether Quick filters showed above the files, a setting until each pane
/// had its own (2026-11-07): read once into the window's shape
/// (`session::former_quick_filters`), then forgotten.
pub const QUICK_FILTERS_FORMER_KEY: &str = "ui.quick_filters";
/// What `QUICK_FILTERS_FORMER_KEY` was named until Narrow by became Quick
/// filters.
const NARROW_FOLDERS_FORMER_KEY: &str = "ui.narrow_folders";
/// Whether the tabs are listed for a window that has only one tab.
pub const SINGLE_TAB_KEY: &str = "ui.single_tab";
/// Whether a dialog's window follows the user to the folder of the window
/// they went to meanwhile (ADR-157).
pub const DIALOG_FOLLOWS_KEY: &str = "ui.dialog_follows";
/// Where a folder another program opens in Skwir goes while Skwir runs
/// (ADR-122): `window` (the default) or `tab`.
pub const LAUNCH_OPENS_KEY: &str = "ui.launch_opens";
/// `LAUNCH_OPENS_KEY`'s value for a tab of the window in use.
pub const LAUNCH_IN_TAB: &str = "tab";
/// Where the tabs are listed: the strip above the files, or the sidebar
/// (`Shell::strip_shown`).
pub const TABS_AT_KEY: &str = "ui.tabs_at";
/// Whether a start reopens what the Folders pane had open on every drive
/// and server already mounted, not only on those a start reads anyway
/// (ADR-154, 10).
pub const FOLDERS_EVERYWHERE_KEY: &str = "ui.folders_reopen_everywhere";
/// Where the folders unfold in the sidebar: under the places, in a section
/// of their own, or nowhere (ADR-155, 1; `sidebar::FoldersWay`).
pub const FOLDERS_KEY: &str = "ui.folders";
/// Whether, under the places, the files are followed under a folded place
/// too: Expand to the Folder Shown (ADR-155, 7).
pub const FOLDERS_FOLLOW_KEY: &str = "ui.folders_follow";
/// `ui.tabs_at`'s value for the sidebar.
pub const TABS_IN_SIDEBAR: &str = "sidebar";
/// Whether a folder's trail starts at the root rather than at the
/// sidebar's folder that holds it (`Shell::sync_roots`).
pub const FULL_PATH_KEY: &str = "ui.full_path";
/// Whether Activity opens by itself for an action a window asked that
/// lasts (ADR-114, amended 2026-11-13).
pub const ACTIVITY_OPENS_KEY: &str = "ui.activity_opens";
/// After how long an action a window asked opens Activity above its
/// footer, in milliseconds (ADR-114, amended 2026-11-07).
pub const ACTIVITY_UNFOLD_KEY: &str = "ui.activity_unfold_ms";
/// `ACTIVITY_UNFOLD_KEY`'s default.
pub const ACTIVITY_UNFOLD_DEFAULT: i64 = 1500;
/// Whether the desktop is told of a long action that ended while the
/// window was in the background (ADR-114).
pub const NOTIFY_DESKTOP_KEY: &str = "ui.notify_desktop";
/// Whether the computer is kept from sleeping while an action runs
/// (ADR-114).
pub const KEEP_AWAKE_KEY: &str = "ui.keep_awake";
/// How documents are read: one scrolling column, or a page at a time.
pub const READER_CONTINUOUS_KEY: &str = "reading.continuous";
/// Whether a drag across a page's text moves the page rather than selecting
/// (`ui.reader_drag`, ADR-143).
pub const READER_DRAG_KEY: &str = "reading.drag_moves";
/// How what is read is: one scrolling column, or a screen at a time
/// (`ui.text_continuous`, `inspector_pages`).
pub const TEXT_CONTINUOUS_KEY: &str = "reading.text_continuous";
/// How wide a reading column may grow (`markdown::measure`).
pub const READING_WIDTH_KEY: &str = "reading.width";
/// Whether a book's position counts its printed pages (`ui.printed_pages`).
pub const PRINTED_PAGES_KEY: &str = "reading.printed_pages";
/// Whether the contents stay open beside what is read (`ui.contents_pin`).
pub const CONTENTS_PINNED_KEY: &str = "reading.contents_pinned";
/// Whether a text's long lines wrap to the panel (`ui.wrap_lines`).
pub const WRAP_LINES_KEY: &str = "reading.wrap_lines";
/// What a document's diagrams are colored with: Mermaid's own themes
/// (`mermaid`) or Skwir's colors (`skwir`), `Theme::diagram_look`.
pub const DIAGRAM_COLORS_KEY: &str = "reading.diagram_colors";
/// Whether a 3D model is drawn in perspective (`ui.model_perspective`).
pub const MODEL_PERSPECTIVE_KEY: &str = "reading.model_perspective";
/// Whether a 3D model is shaded smoothly (`ui.model_smooth`).
pub const MODEL_SMOOTH_KEY: &str = "reading.model_smooth";
/// How long a slideshow shows each picture, in seconds
/// (`fullscreen.rs`), chosen here or from its bar.
pub const SLIDESHOW_KEY: &str = "reading.slideshow";
/// Whether the picture the next step shows is decoded ahead
/// (`Shell::read_ahead_next`).
pub const READ_AHEAD_KEY: &str = "reading.read_ahead";
/// Whether the preview panel draws its header above what it shows: the
/// file's icon, name, facts, rating and tags (`preview::header`, issue
/// #33). Off, Properties says what it said (`properties::render`).
pub const PREVIEW_HEADER_KEY: &str = "ui.preview_header";
/// The same for peek's card and a viewer's window (ADR-151, 3), with the
/// buttons the header holds there: Properties, peek's ×, and a viewer's
/// window buttons where the header is its top row.
pub const PEEK_HEADER_KEY: &str = "ui.peek_header";
/// Whether a folder's preview shows the file that stands for it, its
/// README or its cover (`preview::StandIns`).
pub const FOLDER_PREVIEW_FILE_KEY: &str = "ui.folder_preview_file";
/// The names of the files that stand for a folder, in the order they are
/// looked for: a list of records, each a `name` (`preview::StandIns`).
pub const FOLDER_PREVIEW_NAMES_KEY: &str = "ui.folder_preview_names";
/// `FOLDER_PREVIEW_NAMES_KEY`'s records to start with: READMEs as forges
/// show them, then the covers music players and the desktops' file
/// managers read.
pub const FOLDER_PREVIEW_NAMES_DEFAULT: [&str; 8] = [
    "README.md",
    "README.org",
    "README.rst",
    "README.txt",
    "README",
    "cover.*",
    "folder.*",
    ".folder.*",
];
/// The paces a slideshow goes at, in seconds: the setting's choices and
/// its bar's, each with its label, a message: how long each picture shows.
pub fn slideshow_paces() -> Vec<(&'static str, Words)> {
    ["3", "5", "10", "20"]
        .into_iter()
        .map(|value| {
            let seconds: u32 = value.parse().unwrap_or_default();
            (
                value,
                words!(
                    settings_slideshow_pace = "{ $count ->
        [one] { $count } second
       *[other] { $count } seconds
    }",
                    count = seconds,
                    note = "A slideshow's pace: how long it shows each picture."
                ),
            )
        })
        .collect()
}

/// Whether code is drawn light or dark: Automatic is as skwir is
/// (`code_preview::CodeTheme::chosen`).
pub const CODE_APPEARANCE_KEY: &str = skwir_platform::highlight::APPEARANCE_KEY;
/// The colors code is drawn in when it is light, and when it is dark
/// (`code_preview::CodeTheme`).
pub const CODE_LIGHT_KEY: &str = skwir_platform::highlight::LIGHT_KEY;
pub const CODE_DARK_KEY: &str = skwir_platform::highlight::DARK_KEY;
/// Which grammars color a language both bat's and a tree-sitter grammar
/// know (`highlight::First`, ADR-110).
pub const CODE_ENGINE_KEY: &str = skwir_platform::highlight::ENGINE_KEY;
/// The player's preferences. The audio and video plugin (`media`)
/// declares them, with the rest of what concerns playback; the shell's
/// player reads them. With the plugin off there is no player, and they are
/// gone with it. `crates/skwir/tests/settings.rs` holds the two to the
/// same names and choices.
/// Whether a track that starts to play keeps playing while you browse.
pub const KEEP_PLAYING_KEY: &str = "media.keep_playing";
/// Whether audio and video start to play as soon as they are selected.
pub const AUTOPLAY_KEY: &str = "media.autoplay";
/// What follows a track that ends (`player::Continue`).
pub const CONTINUE_KEY: &str = "media.continue";
/// What the player does with nothing stored, as the plugin must declare it.
pub const KEEP_PLAYING_DEFAULT: bool = true;
pub const AUTOPLAY_DEFAULT: bool = false;
/// The values of `CONTINUE_KEY`, the first the default.
pub const CONTINUE_CHOICES: [&str; 3] = [
    crate::player::Continue::Stop.key(),
    crate::player::Continue::Next.key(),
    crate::player::Continue::Shuffle.key(),
];

/// The icon theme setting: Automatic, then the themes installed, by name,
/// once listed (`list_icon_themes`: it reads the icon folders, a worker's
/// work), whose value is the theme's folder (`breeze`). The one chosen is
/// always a choice, said missing once the list shows it is not installed.
pub fn icon_theme_spec(
    chosen: &str,
    themes: Option<&[skwir_platform::icons::Theme]>,
) -> SettingSpec {
    let mut choices = vec![(ICON_THEME_AUTO.to_owned(), automatic())];
    if let Some(themes) = themes {
        choices.extend(
            themes
                .iter()
                .map(|t| (t.folder.clone(), Words::as_written(t.name.clone()))),
        );
    }
    if !chosen.is_empty() && !choices.iter().any(|(value, _)| value == chosen) {
        let label = if themes.is_some() {
            not_installed(chosen)
        } else {
            Words::as_written(chosen.to_owned())
        };
        choices.push((chosen.to_owned(), label));
    }
    let pairs: Vec<(&str, Words)> = choices
        .iter()
        .map(|(value, label)| (value.as_str(), label.clone()))
        .collect();
    SettingSpec::choice_words(
        ICON_THEME_KEY,
        words!(settings_icon_theme = "Icon theme"),
        (
            words!(
                settings_icon_theme_description = "The icons Skwir draws files, folders and places with."
            ),
            words!(
                settings_icon_theme_description_more = "Automatic follows your desktop's choice.",
                note = "What a setting's description says after its first sentence, in its tooltip."
            ),
        ),
        ICON_THEME_AUTO,
        pairs,
    )
    .more_choices(words!(
        settings_icon_theme_more = "the icon themes installed",
        note = "Said by settings.check of a value it does not know: it may be among the icon themes installed."
    ))
    .essential()
}

/// A font setting (`FONT_KEY`, `READING_FONT_KEY`, `CODE_FONT_KEY`):
/// Automatic, then the families offered for it once listed
/// (`list_fonts`: the text system's index and a program, a worker's
/// work). The one chosen is always a choice, said missing once the list
/// shows it is not installed.
pub fn font_spec(
    key: &str,
    chosen: &str,
    installed: Option<&crate::fonts::Installed>,
) -> SettingSpec {
    // Automatic says what it comes to, once the window resolved it.
    let now = shown()
        .map(|shown| match key {
            READING_FONT_KEY => shown.automatic.reading,
            CODE_FONT_KEY => shown.automatic.code,
            _ => shown.automatic.ui,
        })
        // Transitional: `now` takes text, said where it is declared
        // (ADR-139).
        .map(|family| crate::fonts::named(&family).say())
        .unwrap_or_default();
    let mut choices = vec![(FONT_AUTO.to_owned(), automatic())];
    if let Some(installed) = installed {
        choices.extend(
            installed
                .offered(key)
                .into_iter()
                .map(|family| (family.to_owned(), Words::as_written(family.to_owned()))),
        );
    }
    if !chosen.is_empty() && !choices.iter().any(|(value, _)| value == chosen) {
        let label = match installed {
            Some(installed) if !installed.has(chosen) => not_installed(chosen),
            _ => Words::as_written(chosen.to_owned()),
        };
        choices.push((chosen.to_owned(), label));
    }
    let pairs: Vec<(&str, Words)> = choices
        .iter()
        .map(|(value, label)| (value.as_str(), label.clone()))
        .collect();
    let spec = |title: Words, description: (Words, Words)| {
        SettingSpec::choice_words(key, title, description, FONT_AUTO, pairs.clone())
            .more_choices(words!(
                settings_font_more = "the fonts installed",
                note = "Said by settings.check of a value it does not know: it may be among the fonts installed."
            ))
            .now(&now)
    };
    match key {
        READING_FONT_KEY => spec(
            words!(settings_reading_font = "Reading font"),
            (
                words!(
                    settings_reading_font_description = "The font books, Markdown and HTML files, documents and mail are read in."
                ),
                words!(
                    settings_reading_font_description_more = "Automatic is your desktop's document font, as Fonts from reads it, else the interface's.",
                    note = "Fonts from is the name of another setting."
                ),
            ),
        )
        .section(section::TEXT)
        .essential(),
        CODE_FONT_KEY => spec(
            words!(settings_code_font = "Code font"),
            (
                words!(
                    settings_code_font_description = "The font of source and text files, code in documents, the byte view and the terminal, where each letter takes the same width."
                ),
                words!(
                    settings_code_font_description_more = "Automatic is your desktop's monospace font, as Fonts from reads it, else Skwir's own.",
                    note = "Fonts from is the name of another setting."
                ),
            ),
        )
        .page(page::READING)
        .section(section::CODE),
        _ => spec(
            words!(settings_font = "Font"),
            (
                words!(
                    settings_font_description = "The font of Skwir's menus, lists, bars and dialogs."
                ),
                words!(
                    settings_font_description_more = "Automatic is your desktop's, as Fonts from reads it, else Skwir's own, Inter.",
                    note = "Fonts from is the name of another setting; Inter is a font's name."
                ),
            ),
        ),
    }
}

/// What the reading and code text sizes' descriptions say after their first
/// sentence, in their tooltip.
fn preview_buttons() -> Words {
    words!(
        settings_text_size_preview_buttons =
            "The preview's own size buttons still change only the file shown.",
        note = "What the Reading and Code text size settings' descriptions say after their first sentence, in their tooltip."
    )
}

/// A part's text size (ADR-117, `sizes.rs`): a step of `sizes::STEPS`,
/// 100 % its own size.
pub fn text_size_spec(part: crate::sizes::Part) -> SettingSpec {
    use crate::sizes::{DEFAULT_STEP, Part, STEPS, step_words};
    // Each step says the size it comes to, in points as the desktops'
    // font settings say them, once the window resolved its 100 %.
    let hundred = shown().map(|shown| shown.hundreds[part as usize]);
    let values: Vec<(String, Words)> = STEPS
        .iter()
        .map(|step| {
            let label = match hundred {
                Some(hundred) => words!(
                    settings_size_step_points = "{ $step } ({ $points }\u{a0}pt)",
                    step = step_words(*step),
                    points = points(hundred * *step as f32 / 100.),
                    note = "A text size's choice: its percentage (100%), then the size it comes to in points."
                ),
                None => step_words(*step),
            };
            (step.to_string(), label)
        })
        .collect();
    let pairs: Vec<(&str, Words)> = values
        .iter()
        .map(|(value, label)| (value.as_str(), label.clone()))
        .collect();
    let spec = |title: Words, description: (Words, Words)| {
        SettingSpec::choice_words(
            part.key(),
            title,
            description,
            &DEFAULT_STEP.to_string(),
            pairs.clone(),
        )
    };
    // What 100 % is, said in the sentence the row shows, with the size it
    // comes to once the window resolved it; what grows with it after.
    let now = hundred.map(points);
    let desktop = if cfg!(any(target_os = "macos", windows)) {
        "system"
    } else if hundred.is_none() || shown().is_some_and(|shown| shown.from.is_some()) {
        "desktop"
    } else {
        "usual"
    };
    match part {
        Part::Files => spec(
            words!(settings_files_text_size = "Files text size"),
            (
                match now {
                    Some(points) => words!(
                        settings_files_text_size_now = "How large names and details are written in the list, the grid, the columns and the board; 100% is the interface's size, now { $points }\u{a0}pt.",
                        points = points,
                        note = "points: the size 100% comes to here, in points (10.5)."
                    ),
                    None => words!(
                        settings_files_text_size_description = "How large names and details are written in the list, the grid, the columns and the board; 100% is the interface's size."
                    ),
                },
                words!(
                    settings_files_text_size_more = "Rows and labels grow with the text, while icons and pictures keep the zoom's size.",
                    note = "What the Files text size setting's description says after its first sentence, in its tooltip."
                ),
            ),
        ),
        Part::Interface => spec(
            words!(settings_text_size = "Text size"),
            (
                match now {
                    Some(points) => words!(
                        settings_text_size_now = "How large Skwir writes its menus, bars, the sidebar, dialogs and file views; 100% is { $desktop ->
        [system] your system's text size
        [desktop] your desktop's font size
       *[usual] the usual size, as no desktop names one
    }, now { $points }\u{a0}pt.",
                        desktop = desktop,
                        points = points,
                        note = "desktop: where 100% is read (system: macOS's or Windows'; desktop: the desktop's font settings; usual: none names one). points: the size it comes to here, in points (10.5)."
                    ),
                    None => words!(
                        settings_text_size_description = "How large Skwir writes its menus, bars, the sidebar, dialogs and file views; 100% is { $desktop ->
        [system] your system's text size
        [desktop] your desktop's font size
       *[usual] the usual size, as no desktop names one
    }.",
                        desktop = desktop,
                        note = "desktop: where 100% is read (system: macOS's or Windows'; desktop: the desktop's font settings; usual: none names one)."
                    ),
                },
                words!(
                    settings_text_size_more = "Bars, rows and menus grow with the text; icons keep their size.",
                    note = "What the Text size setting's description says after its first sentence, in its tooltip."
                ),
            ),
        ),
        Part::Reading => spec(
            words!(settings_reading_text_size = "Reading text size"),
            (
                match now {
                    Some(points) => words!(
                        settings_reading_text_size_now = "The size books, Markdown and HTML files, documents and mail open at; 100% is the size browsers write a page's text at, now { $points }\u{a0}pt.",
                        points = points,
                        note = "points: the size 100% comes to here, in points (12)."
                    ),
                    None => words!(
                        settings_reading_text_size_description = "The size books, Markdown and HTML files, documents and mail open at; 100% is the size browsers write a page's text at."
                    ),
                },
                preview_buttons(),
            ),
        )
        .page(page::READING)
        .section(section::TEXT),
        Part::Code => spec(
            words!(settings_code_text_size = "Code text size"),
            (
                match now {
                    Some(points) => words!(
                        settings_code_text_size_now = "The size of source and text files, the byte view and the terminal; 100% is your desktop's monospace font size where it names one, now { $points }\u{a0}pt.",
                        points = points,
                        note = "points: the size 100% comes to here, in points (10.5)."
                    ),
                    None => words!(
                        settings_code_text_size_description = "The size of source and text files, the byte view and the terminal; 100% is your desktop's monospace font size where it names one."
                    ),
                },
                preview_buttons(),
            ),
        )
        .page(page::READING)
        .section(section::CODE),
    }
}

/// Which of the window's grounds an opacity is (ADR-119).
#[derive(Clone, Copy)]
enum Ground {
    Interface,
    Files,
    Preview,
}

/// How opaque one of the window's grounds is (ADR-119): a slider, in
/// fives, from `OPACITY_LEAST` to whole.
fn opacity_spec(ground: Ground) -> SettingSpec {
    // What follows each ground's first sentence, in its tooltip.
    let below = || {
        words!(
            settings_opacity_below = "Below it, what is behind the window shows through, blurred where your desktop blurs it; text, icons, pictures, menus and dialogs stay whole. Over a busy or contrasting background, text may read less clearly. While your desktop asks for more contrast, the window stays whole.",
            note = "What the background opacity settings' descriptions say after their first sentence, in their tooltip: below 100%."
        )
    };
    let (key, title, description) = match ground {
        Ground::Interface => (
            OPACITY_KEY,
            words!(settings_opacity = "Background opacity"),
            (
                words!(
                    settings_opacity_description = "How much the bars, the tabs, the sidebar and the preview's bars hide what is behind the window; at 100% they hide it."
                ),
                below(),
            ),
        ),
        Ground::Files => (
            FILES_OPACITY_KEY,
            words!(settings_files_opacity = "Files background opacity"),
            (
                words!(
                    settings_files_opacity_description = "How much the files and the terminal hide what is behind the window; at 100% they hide it."
                ),
                below(),
            ),
        ),
        Ground::Preview => (
            PREVIEW_OPACITY_KEY,
            words!(settings_preview_opacity = "Preview background opacity"),
            (
                words!(
                    settings_preview_opacity_description =
                        "How much a preview hides what is behind the window, whatever it shows."
                ),
                words!(
                    settings_preview_opacity_description_more = "That is text, a table, music, the room around a picture, a page or a film, and Properties beside it; at 100% it hides it. Below it, what is behind the window shows through, blurred where your desktop blurs it; text, icons, pictures, menus and dialogs stay whole. Over a busy or contrasting background, text may read less clearly. While your desktop asks for more contrast, the window stays whole.",
                    note = "Properties is the name of a panel."
                ),
            ),
        ),
    };
    SettingSpec::integer(key, title, description, 100, (OPACITY_LEAST, 100))
        .step(5)
        .unit(skwir_core::settings::unit::percent)
        .slider()
}

/// `ui.fonts_from`, saying what its Automatic comes to once the window
/// resolved it.
fn fonts_from_spec() -> SettingSpec {
    let pairs: Vec<(&str, Words)> = crate::desktop_style::Source::choices()
        .iter()
        .map(|(value, label)| (*value, label.clone()))
        .collect();
    let default = pairs[0].0;
    // What Automatic comes to here, a sentence of its own after the rest.
    let now = shown().map(|shown| {
        let font = crate::fonts::named(&shown.automatic.ui);
        let points = points(shown.hundreds[crate::sizes::Part::Interface as usize]);
        match shown.from.as_ref() {
            Some(from) => words!(
                settings_fonts_from_now_read = "Now { $font } at { $points }\u{a0}pt, sizes read from { $from }.",
                font = font,
                points = points,
                from = from.words(),
                note = "What Automatic comes to here, after the setting's description. font: a font's family; points: its size in points (10.5); from: where it was read, a desktop's or a toolkit's name (Plasma, GTK)."
            ),
            None => words!(
                settings_fonts_from_now_usual = "Now { $font } at { $points }\u{a0}pt, the system's usual size, as no desktop names one.",
                font = font,
                points = points,
                note = "What Automatic comes to here, after the setting's description. font: a font's family; points: its size in points (10.5)."
            ),
        }
    });
    // What follows the first sentence, in the tooltip: how each choice
    // reads them here, then what Automatic comes to.
    let more = if skwir_platform::desktop_style::TOOLKITS {
        match now {
            Some(now) => words!(
                settings_fonts_from_toolkits_now = "Automatic reads your desktop's own settings, else GTK's, else Qt's. Skwir's own uses the fonts Skwir comes with, Inter and JetBrains Mono, at the sizes Automatic reads. GTK or Qt reads that toolkit's settings alone, for when the two name different fonts. { $now }",
                now = now,
                note = "now: what Automatic comes to here, a sentence (settings_fonts_from_now_read). Inter and JetBrains Mono are fonts' names; Skwir's own, GTK and Qt are the setting's choices."
            ),
            None => words!(
                settings_fonts_from_toolkits = "Automatic reads your desktop's own settings, else GTK's, else Qt's. Skwir's own uses the fonts Skwir comes with, Inter and JetBrains Mono, at the sizes Automatic reads. GTK or Qt reads that toolkit's settings alone, for when the two name different fonts.",
                note = "Inter and JetBrains Mono are fonts' names; Skwir's own, GTK and Qt are the setting's choices."
            ),
        }
    } else if cfg!(windows) {
        match now {
            Some(now) => words!(
                settings_fonts_from_windows_now = "Automatic is Windows' interface font, at the size its new applications write in, times the Text size of its Accessibility settings; Skwir's own uses the fonts Skwir comes with, Inter and JetBrains Mono, at the same size. { $now }",
                now = now,
                note = "now: what Automatic comes to here, a sentence (settings_fonts_from_now_read). Text size and Accessibility are as Windows names them; Inter and JetBrains Mono are fonts' names."
            ),
            None => words!(
                settings_fonts_from_windows = "Automatic is Windows' interface font, at the size its new applications write in, times the Text size of its Accessibility settings; Skwir's own uses the fonts Skwir comes with, Inter and JetBrains Mono, at the same size.",
                note = "Text size and Accessibility are as Windows names them; Inter and JetBrains Mono are fonts' names."
            ),
        }
    } else {
        match now {
            Some(now) => words!(
                settings_fonts_from_system_now = "Automatic is the system font, at the size its applications write in; Skwir's own uses the fonts Skwir comes with, Inter and JetBrains Mono, at the same size. { $now }",
                now = now,
                note = "now: what Automatic comes to here, a sentence (settings_fonts_from_now_read). Inter and JetBrains Mono are fonts' names."
            ),
            None => words!(
                settings_fonts_from_system = "Automatic is the system font, at the size its applications write in; Skwir's own uses the fonts Skwir comes with, Inter and JetBrains Mono, at the same size.",
                note = "Inter and JetBrains Mono are fonts' names."
            ),
        }
    };
    SettingSpec::choice_words(
        FONTS_FROM_KEY,
        words!(settings_fonts_from = "Fonts from"),
        (
            words!(
                settings_fonts_from_description = "Where Skwir reads the fonts a font setting's Automatic writes in, and their sizes."
            ),
            more,
        ),
        default,
        pairs,
    )
    .now(&crate::desktop_style::Source::now(
        shown().and_then(|shown| shown.fonts_automatic).as_ref(),
    ))
}

/// `ui.cards`: the window's areas as cards on its frame, or apart by
/// lines (ADR-123).
fn cards_spec() -> SettingSpec {
    SettingSpec::toggle(
        CARDS_KEY,
        words!(settings_cards = "Cards"),
        (
            words!(
                settings_cards_description = "Draw the panes, the preview's parts and the terminal as cards on the window's frame, set apart by a gutter rather than by lines."
            ),
            words!(
                settings_cards_description_more = "The sidebar, the tabs and the window's buttons lie on the frame. While the window is split, the active pane's top row is underlined and the other pane is a shade darker. The gutter between two cards is the edge to drag. Off, the window's areas are set apart by lines, as in earlier versions.",
                note =
                    "What a setting's description says after its first sentence, in its tooltip."
            ),
        ),
        CARDS_DEFAULT,
    )
    // A detail of the look now that it is the default, under More
    // settings (ADR-072); shown there unfolded once it is changed.
}

/// `ui.title_bar` (ADR-138), saying what Automatic comes to once a window
/// knows whether the system draws its title bar, and what a refusal of the
/// system's means here once one was seen (`show_title_bar`).
fn title_bar_spec(said: TitleBarSaid) -> SettingSpec {
    // What follows the first sentence, in the tooltip: each choice, and
    // what a refusal of the system's means here once one was seen.
    let more = if said.here {
        words!(
            settings_title_bar_description_here = "System: the system's title bar, or one of Skwir's like it where the system draws none (GNOME). Compact: a slim bar of Skwir's on its frame, its title in the middle. In the top row: the buttons at the ends of Skwir's top row, whose empty parts move the window, as GNOME's applications have it. Automatic is the system's title bar where it draws one, the top row where it does not. { $here }",
            here = crate::title_bar::refusal(),
            note = "System, Compact, In the top row and Automatic are the setting's choices. here: what a refusal of the system's means here, a sentence."
        )
    } else {
        words!(
            settings_title_bar_description_more = "System: the system's title bar, or one of Skwir's like it where the system draws none (GNOME). Compact: a slim bar of Skwir's on its frame, its title in the middle. In the top row: the buttons at the ends of Skwir's top row, whose empty parts move the window, as GNOME's applications have it. Automatic is the system's title bar where it draws one, the top row where it does not.",
            note = "System, Compact, In the top row and Automatic are the setting's choices."
        )
    };
    let spec = SettingSpec::choice_words(
        TITLE_BAR_KEY,
        words!(settings_title_bar = "Title bar"),
        (
            words!(
                settings_title_bar_description = "Where the window's title and its buttons are."
            ),
            more,
        ),
        "auto",
        crate::title_bar::TitleBar::choices(),
    )
    .now(said.now);
    if said.supported {
        spec
    } else {
        let unsupported = crate::title_bar::unsupported();
        spec.unavailable([("compact", unsupported.clone()), ("top_row", unsupported)])
    }
}

/// What `ui.title_bar` says beside itself, last said: what Automatic comes
/// to, and what a refusal of the system's means here, kept for the run
/// once seen (a compositor answers the same way while it runs).
#[derive(Clone, Copy, PartialEq, Eq)]
struct TitleBarSaid {
    now: &'static str,
    /// Whether the system refused here what was asked
    /// (`title_bar::refused`).
    here: bool,
    /// Whether skwir's own can be had here
    /// (`Window::client_decorations_supported`).
    supported: bool,
}

static TITLE_BAR_SAID: std::sync::Mutex<TitleBarSaid> = std::sync::Mutex::new(TitleBarSaid {
    now: "",
    here: false,
    supported: true,
});

/// Say beside `ui.title_bar` what its Automatic comes to and what a
/// refusal means here, when either changed (a window answered:
/// `title_bar::automatic_now`, `title_bar::refused`).
pub(crate) fn show_title_bar(app: &App, now: Option<&'static str>, here: bool, supported: bool) {
    let said = {
        let mut said = TITLE_BAR_SAID
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let next = TitleBarSaid {
            now: now.unwrap_or(said.now),
            here: here || said.here,
            supported,
        };
        if *said == next {
            return;
        }
        *said = next;
        next
    };
    app.settings.declare(title_bar_spec(said));
}

/// The theme's look: Automatic (the desktop's preference, saying the look
/// it comes to once the window resolved it), Light or Dark.
fn theme_spec() -> SettingSpec {
    SettingSpec::choice_words(
        THEME_KEY,
        words!(settings_theme = "Theme"),
        words!(
            settings_theme_description =
                "Follow the desktop's light or dark preference, or always use one."
        ),
        "auto",
        vec![("auto", automatic()), ("light", light()), ("dark", dark())],
    )
    .essential()
    .now(look_now(|shown| shown.automatic_dark))
}

/// Code's look: Automatic follows the theme's, and says it.
fn code_appearance_spec() -> SettingSpec {
    SettingSpec::choice_words(
        CODE_APPEARANCE_KEY,
        words!(settings_code_appearance = "Light or dark"),
        (
            words!(
                settings_code_appearance_description = "Draw source files and code in documents light or dark."
            ),
            words!(
                settings_code_appearance_description_more = "Automatic follows Skwir's theme; Light or Dark keeps code in the theme chosen below for that look, with its gutter, selection and background, whatever Skwir looks like.",
                note = "Automatic, Light and Dark are the setting's choices."
            ),
        ),
        "auto",
        vec![("auto", automatic()), ("light", light()), ("dark", dark())],
    )
    .section(section::CODE)
    .essential()
    .now(look_now(|shown| shown.dark))
}

/// A look the window resolved last (`dark` of `Shown`), as the looks'
/// choices name it; empty before it is.
fn look_now(dark: impl Fn(&Shown) -> bool) -> &'static str {
    match shown().as_ref().map(dark) {
        Some(true) => "dark",
        Some(false) => "light",
        None => "",
    }
}

/// `ui.colors_from` (ADR-071): where the colors are read, or the palette
/// worn, saying what its Automatic comes to once read, and drawing each
/// choice as the window would wear it once the window has a look
/// (`Shown`).
fn colors_from_spec(app: &App) -> SettingSpec {
    use crate::desktop_style::ColorSource;
    let choices = ColorSource::choices();
    let pairs: Vec<(&str, Words)> = choices
        .iter()
        .map(|(source, label)| (source.value(), label.clone()))
        .collect();
    let shown = shown();
    let swatches = match shown.as_ref() {
        Some(shown) => colors_swatches(app, &choices, shown),
        None => vec![None; choices.len()],
    };
    let now = crate::desktop_style::Source::now(
        shown.as_ref().and_then(|shown| shown.colors_from.as_ref()),
    );
    let description = if cfg!(target_os = "macos") {
        (
            words!(
                settings_colors_from_macos =
                    "Where Skwir takes its colors: macOS's, or one of Skwir's palettes."
            ),
            words!(
                settings_colors_from_macos_more = "Automatic wears the colors macOS draws its own windows in, with the accent you chose and its Increase contrast. A palette keeps its own accent and brings its code and terminal colors, each in a light look and a dark one. Increase contrast is followed whatever is chosen.",
                note = "Increase contrast is as macOS names its setting."
            ),
        )
    } else if cfg!(windows) {
        (
            words!(
                settings_colors_from_windows =
                    "Where Skwir takes its colors: Windows' accent, or one of Skwir's palettes."
            ),
            words!(
                settings_colors_from_windows_more = "Automatic wears Skwir's colors with the accent you chose in Windows' settings, or a contrast theme's colors while one is on. A palette keeps its own accent and brings its code and terminal colors, each in a light look and a dark one. A contrast theme's need for more contrast is followed whatever is chosen.",
                note =
                    "What a setting's description says after its first sentence, in its tooltip."
            ),
        )
    } else {
        (
            words!(
                settings_colors_from_description =
                    "Where Skwir takes its colors: your desktop's, or one of Skwir's palettes."
            ),
            words!(
                settings_colors_from_description_more = "Automatic reads the colors your desktop writes for its applications (Mandara's), else your desktop's own (Plasma's color scheme, LXQt's palette, Omarchy's theme, the GTK theme GNOME, MATE, Cinnamon or Xfce names), else GTK's colors (its theme, with your own GTK style sheet over it, where a desktop shell such as Noctalia, Caelestia or Dux Shell writes its colors), else the color scheme of qt6ct, qt5ct, qtengine or hyprqt6engine; GTK or Qt reads that toolkit's alone. A palette keeps its own accent and brings its code and terminal colors, each in a light look and a dark one. More contrast, when your desktop asks for it, is followed whatever is chosen.",
                note = "Mandara, Plasma, LXQt, Omarchy, GNOME, MATE, Cinnamon, Xfce, Noctalia, Caelestia and Dux Shell are desktops' names (Mandara and the last three desktop shells); qt6ct, qt5ct, qtengine and hyprqt6engine programs'."
            ),
        )
    };
    SettingSpec::choice_words(
        COLORS_FROM_KEY,
        words!(settings_colors_from = "Colors from"),
        description,
        "auto",
        pairs,
    )
    .essential()
    .now(&now)
    .swatches(swatches)
}

/// Each of `choices`' swatch, as `colors_swatch` draws it, made again only
/// when what they show changed: what the desktop said, the system's look,
/// `ui.theme` (not each time the settings say what the window resolved:
/// each is a theme derived).
fn colors_swatches<L>(
    app: &App,
    choices: &[(crate::desktop_style::ColorSource, L)],
    shown: &Shown,
) -> Vec<Option<skwir_core::settings::Swatch>> {
    type Made = (
        (bool, u64, Option<String>),
        Vec<Option<skwir_core::settings::Swatch>>,
    );
    static MADE: std::sync::Mutex<Option<Made>> = std::sync::Mutex::new(None);
    let of = (
        shown.system_dark,
        shown.colors,
        app.settings.get::<String>(THEME_KEY),
    );
    let mut made = MADE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((was, swatches)) = made.as_ref()
        && *was == of
        && swatches.len() == choices.len()
    {
        return swatches.clone();
    }
    let swatches: Vec<_> = choices
        .iter()
        .map(|(source, _)| Some(colors_swatch(app, *source, shown.system_dark)))
        .collect();
    *made = Some((of, swatches.clone()));
    swatches
}

/// The colors `source` would draw the window in: its look as `ui.theme`
/// and the system's appearance (`system_dark`) make it, its tokens as
/// derived and guarded.
fn colors_swatch(
    app: &App,
    source: crate::desktop_style::ColorSource,
    system_dark: bool,
) -> skwir_core::settings::Swatch {
    use crate::theme::Theme;
    let desktop = crate::desktop_style::colors_for(source);
    let appearance = if system_dark {
        gpui::WindowAppearance::Dark
    } else {
        gpui::WindowAppearance::Light
    };
    let dark = Theme::look(
        app.settings.get::<String>(THEME_KEY).as_deref(),
        &desktop,
        appearance,
    );
    let theme = Theme::made(dark, desktop);
    let hex = crate::color::hex;
    skwir_core::settings::Swatch {
        ground: hex(theme.bg),
        chrome: hex(theme.surface),
        text: hex(theme.text),
        muted: hex(theme.text_muted),
        line: hex(theme.border),
        accent: hex(theme.accent),
        selection: hex(theme.selection_bg),
        selection_text: hex(theme.selection_text),
        success: hex(theme.success),
        warning: hex(theme.warning),
        error: hex(theme.error),
        dark,
    }
}

/// A size in pixels as a desktop's font settings say it: in points, to
/// the half, its digit after the point written only where it has one
/// (10, 10.5), as the reader's language writes numbers.
pub(crate) fn points(px: f32) -> words::Decimal {
    let points = (f64::from(px) * 0.75 * 2.).round() / 2.;
    words::Decimal::of(points, u8::from(points.fract() != 0.))
}

/// What a font setting's Automatic comes to and each part's 100 %, as the
/// window resolved them last (ADR-117), and the look the theme's
/// Automatic comes to: said beside their choices.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    pub automatic: crate::fonts::Families,
    /// By `sizes::Part`, in pixels.
    pub hundreds: [f32; 4],
    /// Where the fonts were read, none for skwir's own.
    pub from: Option<skwir_platform::desktop_style::Read>,
    /// Where Fonts from's Automatic reads them, whatever it chooses: what
    /// its Automatic comes to.
    pub fonts_automatic: Option<skwir_platform::desktop_style::Read>,
    /// The look drawn: what code's Automatic comes to.
    pub dark: bool,
    /// The look the theme's Automatic gives, whatever the theme says.
    pub automatic_dark: bool,
    /// Where the colors were read while Colors from is Automatic.
    pub colors_from: Option<skwir_platform::desktop_style::Read>,
    /// Whether the system's appearance is dark, which a palette's card
    /// is drawn in unless the theme or the palette says otherwise.
    pub system_dark: bool,
    /// What the desktop said, by its revision (`desktop_style::revision`):
    /// the cards of Automatic, GTK and Qt are drawn in it.
    pub colors: u64,
}

static SHOWN: std::sync::RwLock<Option<Shown>> = std::sync::RwLock::new(None);

/// What a choice whose values look like something
/// (`SettingConstraints::swatches`) shows before it is chosen, which its
/// owner wears as if chosen (Colors from's palettes, `previewed`): the row
/// highlighted in its open list, and the value taken from it until the
/// save that sends it ends, so the look never goes back while the setting
/// waits for its worker. Never saved.
struct Previews {
    /// The row highlighted in an open list: its key and value.
    highlighted: Option<(String, String)>,
    /// The value taken and not saved yet.
    pending: Option<Pending>,
}

/// A value taken from a list, waiting for its save.
struct Pending {
    key: String,
    value: String,
    /// The save that sends it (`Settings::save_status`'s id) once sent;
    /// `None` while it waits in the dialog's queue.
    save: Option<u64>,
}

static PREVIEWS: std::sync::Mutex<Previews> = std::sync::Mutex::new(Previews {
    highlighted: None,
    pending: None,
});
/// Moves each time what is previewed changes: the theme is resolved again
/// (`Shell::sync`).
static PREVIEW_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn previews() -> std::sync::MutexGuard<'static, Previews> {
    PREVIEWS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn previews_moved() {
    PREVIEW_REVISION.fetch_add(1, std::sync::atomic::Ordering::Release);
}

/// What `key` shows in place of what `settings` hold: the value its open
/// list highlights, else the one taken while its save waits or runs. A
/// save ended (saved, failed, or another surface's since), what holds is
/// shown, whatever changed it.
pub(crate) fn previewed(settings: &skwir_core::settings::Settings, key: &str) -> Option<String> {
    let previews = previews();
    if let Some((_, value)) = previews.highlighted.as_ref().filter(|(k, _)| k == key) {
        return Some(value.clone());
    }
    let pending = previews
        .pending
        .as_ref()
        .filter(|pending| pending.key == key)?;
    let waiting = match pending.save {
        None => true,
        Some(id) => settings.save_status() == (id, SaveState::Saving),
    };
    waiting.then(|| pending.value.clone())
}

pub(crate) fn preview_revision() -> u64 {
    PREVIEW_REVISION.load(std::sync::atomic::Ordering::Acquire)
}

/// Show `value` of `key` as its list highlights it, or nothing of `key`;
/// whether what is shown changed.
fn preview_highlight(key: &str, value: Option<&str>) -> bool {
    let mut previews = previews();
    let next = value.map(|value| (key.to_owned(), value.to_owned()));
    let was = previews.highlighted.as_ref();
    let same = match (was, &next) {
        (Some(was), Some(next)) => was == next,
        (Some((was, _)), None) => was != key,
        (None, next) => next.is_none(),
    };
    if same {
        return false;
    }
    previews.highlighted = next;
    previews_moved();
    true
}

/// `value` of `key` was taken and waits for its save (`save`, once
/// sent): shown until it ends.
fn preview_pending(key: &str, value: &str, save: Option<u64>) {
    previews().pending = Some(Pending {
        key: key.to_owned(),
        value: value.to_owned(),
        save,
    });
    previews_moved();
}

/// The changes `sent` were sent as the save `id`, or not sent at all
/// (`None`: refused, so never saved): a value taken among them is shown
/// while that save runs, or no longer. Whether what is shown changed.
fn preview_sent(sent: impl Fn(&str) -> bool, id: Option<u64>) -> bool {
    let mut previews = previews();
    let Some(pending) = previews
        .pending
        .as_mut()
        .filter(|pending| sent(&pending.key))
    else {
        return false;
    };
    if let Some(id) = id {
        pending.save = Some(id);
        return false;
    }
    previews.pending = None;
    previews_moved();
    true
}

/// A save of `sent` ended, as it went: a value taken and sent is shown
/// as the setting now holds it. Whether what is shown changed.
fn preview_saved(sent: impl Fn(&str) -> bool) -> bool {
    let mut previews = previews();
    if previews
        .pending
        .as_ref()
        .is_some_and(|pending| pending.save.is_some() && sent(&pending.key))
    {
        previews.pending = None;
        previews_moved();
        return true;
    }
    false
}

/// How a save carries a value taken from a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Carried {
    /// In the dialog's queue, not sent yet.
    Queued,
    /// Sent as this save (`Settings::save_status`'s id).
    Sent(u64),
}

/// How a save carries `value` of `key`: queued, or sent as the save in
/// flight; `None` when none does (the value held already, so nothing was
/// sent).
fn carried(
    inflight: Option<&(u64, BTreeMap<String, String>)>,
    queue: &BTreeMap<String, String>,
    key: &str,
    value: &str,
) -> Option<Carried> {
    if queue.get(key).is_some_and(|queued| queued == value) {
        return Some(Carried::Queued);
    }
    inflight
        .filter(|(_, sent)| sent.get(key).is_some_and(|sent| sent == value))
        .map(|(id, _)| Carried::Sent(*id))
}

/// The dialog closed: a value taken and still in its queue is never sent,
/// so what holds is shown again. Whether what is shown changed.
fn preview_unqueued() -> bool {
    let mut previews = previews();
    if previews
        .pending
        .as_ref()
        .is_some_and(|pending| pending.save.is_none())
    {
        previews.pending = None;
        previews_moved();
        return true;
    }
    false
}

/// The families listed last (`list_fonts`), which a font setting declared
/// again keeps offering.
static LISTED: std::sync::RwLock<Option<Arc<crate::fonts::Installed>>> =
    std::sync::RwLock::new(None);

fn shown() -> Option<Shown> {
    SHOWN
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn listed() -> Option<Arc<crate::fonts::Installed>> {
    LISTED
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// Say beside the font and size settings what they come to, when that
/// changed: a font's Automatic, each step's size, where Fonts from read.
/// How many settings it declared again (each moves the settings'
/// revision once).
pub(crate) fn show_resolved(app: &App, now: Shown) -> u64 {
    {
        let mut shown = SHOWN
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if shown.as_ref() == Some(&now) {
            return 0;
        }
        *shown = Some(now);
    }
    let mut specs: Vec<SettingSpec> = Vec::new();
    let listed = listed();
    for key in FONT_KEYS {
        specs.push(font_spec(key, &font_chosen(app, key), listed.as_deref()));
    }
    for part in crate::sizes::Part::ALL {
        specs.push(text_size_spec(part));
    }
    if skwir_platform::desktop_style::FONTS {
        specs.push(fonts_from_spec());
    }
    specs.push(colors_from_spec(app));
    specs.push(theme_spec());
    specs.push(code_appearance_spec());
    let declared = specs.len() as u64;
    for spec in specs {
        app.settings.declare(spec);
    }
    declared
}

/// What a font setting says, Automatic when nothing.
fn font_chosen(app: &App, key: &str) -> String {
    app.settings
        .get::<String>(key)
        .unwrap_or_else(|| FONT_AUTO.to_owned())
}

/// List the families the text system draws on a worker and declare the
/// font settings again with them: at start, so a script or an agent can
/// choose one, and when the settings open, where a font installed since
/// is found.
pub(crate) fn list_fonts(app: &Arc<App>, text: Arc<gpui::TextSystem>) {
    let weak = app.weak();
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Normal,
        "fonts",
        app.lifetime().child(),
        move || {
            let installed = Arc::new(crate::fonts::Installed::read(&text));
            *LISTED
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(&installed));
            let Some(app) = weak.upgrade() else { return };
            for key in FONT_KEYS {
                app.settings
                    .declare(font_spec(key, &font_chosen(&app, key), Some(&*installed)));
            }
            app.wake();
        },
    );
}

/// A look's code theme setting: skwir's own colors, bat's themes of that
/// look, then those the user added to bat once read (`list_code_themes`),
/// the one chosen always among them (`highlight::choices_words`).
pub fn code_theme_spec(
    dark: bool,
    chosen: &str,
    user: Option<&[Arc<crate::code_preview::UserTheme>]>,
) -> SettingSpec {
    let choices = skwir_platform::highlight::choices_words(dark, chosen, user);
    let pairs: Vec<(&str, Words)> = choices
        .iter()
        .map(|(value, label)| (value.as_str(), label.clone()))
        .collect();
    let (key, title, description) = if dark {
        (
            CODE_DARK_KEY,
            words!(settings_code_dark_theme = "Dark theme"),
            (
                words!(
                    settings_code_dark_theme_description = "The colors of source files and of code in documents when code is drawn dark: while Skwir looks dark, or always when Light or dark above is set to Dark.",
                    note = "Light or dark is the name of another setting, Dark one of its choices."
                ),
                words!(
                    settings_code_dark_theme_description_more = "Default is the code theme of the palette Colors from chooses, where it has one for that look, else Skwir's own, on its dark background; a theme brings its own background, bold and italic. Themes you added to bat, in its themes folder, follow bat's own.",
                    note = "Default is a choice of the setting; Colors from is the name of another setting; bat is a program's name."
                ),
            ),
        )
    } else {
        (
            CODE_LIGHT_KEY,
            words!(settings_code_light_theme = "Light theme"),
            (
                words!(
                    settings_code_light_theme_description = "The colors of source files and of code in documents when code is drawn light: while Skwir looks light, or always when Light or dark above is set to Light.",
                    note =
                        "Light or dark is the name of another setting, Light one of its choices."
                ),
                words!(
                    settings_code_light_theme_description_more = "Default is the code theme of the palette Colors from chooses, where it has one for that look, else Skwir's own, on its light background; a theme brings its own background, bold and italic. Themes you added to bat, in its themes folder, follow bat's own.",
                    note = "Default is a choice of the setting; Colors from is the name of another setting; bat is a program's name."
                ),
            ),
        )
    };
    SettingSpec::choice_words(
        key,
        title,
        description,
        crate::code_preview::DEFAULT,
        pairs,
    )
    .more_choices(words!(
        settings_code_theme_more = "the themes you added to bat",
        note = "Said by settings.check of a value it does not know: it may be among the themes you added to bat (a program)."
    ))
    .section(section::CODE)
}

/// The languages a grammar was found or added for, listed on the Reading
/// page under Grammars (`ui.languages`), each with what colors it chosen
/// there (`ui.grammar_choose`, kept in `reading.grammar_for`): the list
/// itself is only shown.
pub const LANGUAGES_KEY: &str = "reading.languages";

/// What lists the languages, said changed once the grammars were found or
/// read again, or one was chosen.
pub(crate) static LANGUAGES: std::sync::LazyLock<skwir_core::settings::RecordSource> =
    std::sync::LazyLock::new(|| {
        skwir_core::settings::RecordSource::new("ui.languages", "", "", "")
    });

/// Where tree-sitter grammars were looked for, listed under Languages
/// (`ui.grammar_folders`, ADR-110 amended): what was nearly found first,
/// then each folder read. Only shown.
pub const GRAMMAR_FOLDERS_KEY: &str = "reading.grammar_folders";

/// What lists them, said changed once the grammars were found again.
pub(crate) static GRAMMAR_FOLDERS: std::sync::LazyLock<skwir_core::settings::RecordSource> =
    std::sync::LazyLock::new(|| {
        skwir_core::settings::RecordSource::new("ui.grammar_folders", "", "", "")
    });

/// The list of where grammars were looked for, its title counting what
/// was nearly found (declared again each time they are found): folded
/// as long lists are, what was nearly found is first, so it shows.
pub(crate) fn grammar_folders_spec(nearly: usize) -> SettingSpec {
    let title = match nearly {
        0 => words!(settings_grammar_folders = "Where grammars were looked for"),
        n => words!(
            settings_grammar_folders_nearly = "Where grammars were looked for: { $count ->
                [one] { $count } nearly found
               *[other] { $count } nearly found
            }",
            count = n,
            note = "A list's title on the Reading page: count is how many grammars were nearly found, listed first."
        ),
    };
    SettingSpec::records(
        GRAMMAR_FOLDERS_KEY,
        title,
        (
            words!(
                settings_grammar_folders_description = "Each folder Skwir read for tree-sitter grammars, and the languages it held.",
                note = "tree-sitter is a program's name."
            ),
            words!(
                settings_grammar_folders_description_more = "What was nearly found comes first, each saying what to do: a repository a folder too deep, a library with no queries to color with, a folder the tree-sitter CLI's configuration names that is not there.",
                note = "tree-sitter is a program's name; CLI is its command-line program."
            ),
        ),
        words!(
            settings_grammar_folder_add = "Add Folder",
            note = "The button adding a folder to the list of where grammars were looked for."
        ),
        vec![
            skwir_core::settings::RecordField::text(
                "name",
                words!(
                    settings_grammar_folder_name = "Folder",
                    note = "A column of the list of where grammars were looked for: the folder read."
                ),
                Words::default(),
                Words::default(),
            ),
            skwir_core::settings::RecordField::text(
                "detail",
                words!(
                    settings_grammar_folder_held = "What it held",
                    note = "A column of the list of where grammars were looked for: the languages found in the folder."
                ),
                Words::default(),
                Words::default(),
            ),
        ],
    )
    .records_kept_by(GRAMMAR_FOLDERS.clone())
    .section(section::GRAMMARS)
}

/// Where grammars were looked for, as the Reading page lists it
/// (`ui.grammar_folders`): what was nearly found, each with what to do;
/// then each folder there with the languages it held; then each source
/// none of whose folders is there. Its words are data (`Words::to_data`):
/// the dialog says them, an agent reads their English.
pub(crate) fn grammar_folder_records() -> serde_json::Value {
    use skwir_platform::grammars::Source;
    let Some(report) = skwir_platform::grammars::report() else {
        return serde_json::json!({ "records": [] });
    };
    let mut records: Vec<serde_json::Value> = Vec::new();
    for (n, nearly) in report.nearly.iter().enumerate() {
        // Whose it is, unless what is said names it already ("Emacs
        // keeps no colors…").
        let detail = if nearly.names_source {
            nearly.said.clone()
        } else {
            words!(
                settings_grammar_nearly = "{ $source }: { $said }",
                source = nearly.source.short_words(),
                said = nearly.said.clone(),
                note = "What was nearly found where grammars were looked for: source is whose folder it is (Zed, tree-sitter CLI), said what is wrong with it and what to do."
            )
        };
        records.push(serde_json::json!({
            "id": format!("nearly-{n}"),
            "name": home_shown(&nearly.what).controls_shown(),
            "detail": detail.to_data(),
            "wraps": true,
            "fixed": true,
        }));
    }
    for looked in report.looked.iter().filter(|looked| looked.there) {
        const NAMED: usize = 8;
        let source = looked.source.short_words();
        let held = match looked.languages.len() {
            0 => words!(
                settings_grammar_held_nothing = "{ $source }: nothing",
                source = source,
                note = "A folder where grammars were looked for, which held none: source is whose folder it is (Zed, tree-sitter CLI)."
            ),
            n if n <= NAMED => words!(
                settings_grammar_held_languages = "{ $source }: { $languages }",
                source = source,
                languages = List::and(looked.languages.iter().map(String::as_str)),
                note = "A folder where grammars were looked for: source is whose folder it is (Zed, tree-sitter CLI), languages the languages it held, a list, as their grammars name them."
            ),
            n => {
                // The first few by their names, then how many more: one
                // list, joined as the reader's language joins one.
                let mut languages: Vec<words::Arg> = looked.languages[..NAMED]
                    .iter()
                    .map(|language| language.as_str().into())
                    .collect();
                languages.push(
                    words!(
                        settings_grammar_held_others = "{ $count ->
                            [one] { $count } more
                           *[other] { $count } more
                        }",
                        count = n - NAMED,
                        note = "The last item of the languages a folder of grammars held, after the first few by name: how many others (rust, python and 12 more)."
                    )
                    .into(),
                );
                words!(
                    settings_grammar_held_more = "{ $source }: { $count ->
                        [one] { $count } language
                       *[other] { $count } languages
                    }: { $languages }",
                    source = source,
                    count = n,
                    languages = List::and(languages),
                    note = "A folder where grammars were looked for: source is whose folder it is (Zed, tree-sitter CLI), count how many languages it held, languages a list of the first of them, as their grammars name them, then how many more."
                )
            }
        };
        records.push(serde_json::json!({
            "id": format!("exclusion-{}-{}", looked.source.key(), looked.folder.display()),
            "name": home_shown(&looked.folder).controls_shown(),
            "detail": held.to_data(),
            "fixed": true,
        }));
    }
    for source in Source::ALL {
        let mut folders = report
            .looked
            .iter()
            .filter(|looked| looked.source == source)
            .peekable();
        if folders.peek().is_none() || report.looked.iter().any(|l| l.source == source && l.there) {
            continue;
        }
        let names: Vec<_> = folders.map(|looked| home_shown(&looked.folder)).collect();
        records.push(serde_json::json!({
            "id": format!("source-{}", source.key()),
            "name": source.short_words().to_data(),
            "detail": words!(
                settings_grammar_none_there = "none of its folders is there: { $folders }",
                folders = List::and(names),
                note = "Said of a source of grammars on the Reading page (Zed, the tree-sitter CLI): folders are the folders it is read in, a list of paths, none of which exists."
            )
            .to_data(),
            "wraps": true,
            "fixed": true,
        }));
    }
    serde_json::json!({ "records": records })
}

/// `path` as the settings show it: from `~` where it is under the home
/// folder (`os_path::from_home`, the one way it is said), its controls
/// shown wherever it goes.
pub(crate) fn home_shown(path: &std::path::Path) -> skwir_core::os_path::SaidPath {
    skwir_core::os_path::from_home(path)
}

/// The languages a tree-sitter grammar was found or a grammar added for,
/// as listed and as their choices are kept (`highlight::tree::languages`):
/// the key the engine finds a text's choice by is theirs.
fn languages() -> std::sync::Arc<[skwir_platform::highlight::tree::Language]> {
    skwir_platform::highlight::tree::listed_languages()
}

/// A tree-sitter grammar as a choice says it: by its source, "Zed
/// (tree-sitter)"; combined from two, by its queries' source first, as
/// the user put its repository there, "tree-sitter CLI, with Emacs's
/// library" (ADR-110, amended).
fn tree_label(found: &skwir_platform::grammars::Found) -> Words {
    use skwir_platform::grammars::Source;
    match (found.source, found.queries_from) {
        (source, Some(from)) => words!(
            settings_grammar_combined = "{ $queries }, with { $library ->
        [skwir] a library in Skwir's folder
        [tree-sitter] the tree-sitter CLI's library
        [zed] Zed's library
        [helix] Helix's library
        [neovim] Neovim's library
        [emacs] Emacs's library
       *[system] the system's library
    }",
            queries = from.short_words(),
            library = source.key(),
            note = "A grammar combined from two sources, as a choice on the Reading page says it: queries is where its queries are from (tree-sitter CLI, Zed), library chooses whose library it loads. Zed, Helix, Neovim and Emacs are editors' names."
        ),
        (Source::TreeSitter, None) => Source::TreeSitter.short_words(),
        (source, None) => words!(
            settings_grammar_tree = "{ $source } (tree-sitter)",
            source = source.short_words(),
            note = "A tree-sitter grammar as a choice on the Reading page says it: source is where it was found (Zed, Helix); tree-sitter is a program's name."
        ),
    }
}

/// Where a combined grammar's colors come from, under its choice: the
/// repository its queries are in, by its folder's name, or the system's
/// queries.
fn colors_from(found: &skwir_platform::grammars::Found) -> Option<Words> {
    use skwir_platform::grammars::Source;
    let from = found.queries_from?;
    let folder = found
        .queries_at
        .as_deref()
        .and_then(std::path::Path::file_name)
        .map(|name| name.to_string_lossy().into_owned());
    Some(match (from, folder) {
        (Source::System, _) | (_, None) => words!(
            settings_grammar_colors_queries = "its colors from { $source ->
        [skwir] Skwir's queries
        [tree-sitter] the tree-sitter CLI's queries
        [zed] Zed's queries
        [helix] Helix's queries
        [neovim] Neovim's queries
        [emacs] Emacs's queries
       *[system] the system's queries
    }",
            source = from.key(),
            note = "Under a combined grammar's choice on the Reading page: whose queries color it. Zed, Helix, Neovim and Emacs are editors' names."
        ),
        (_, Some(folder)) => words!(
            settings_grammar_colors_folder = "its colors from { $folder }",
            folder = words::Folder(folder),
            note = "Under a combined grammar's choice on the Reading page: folder is the name of the repository its queries are in."
        ),
    })
}

/// The languages as the Reading page lists them (`ui.languages`): each a
/// record of its name and the files it colors, with a choice of what
/// colors it: Automatic (saying what it picks now), bat's grammar (an
/// added one where one is), each source's tree-sitter grammar (one that
/// cannot be used greyed, saying why), Plain text. Its words are data
/// (`Words::to_data`): the dialog says them, an agent reads their English.
pub(crate) fn language_records(app: &App) -> serde_json::Value {
    let choices = skwir_platform::highlight::GrammarChoices::chosen(app);
    // What bat knows, from memory: answered on the window's thread, it
    // never reads bat's grammars.
    let bat_table = skwir_platform::highlight::added::table().unwrap_or_default();
    let records: Vec<serde_json::Value> = languages()
        .iter()
        .map(|language| language_record(language, &choices, &bat_table))
        .collect();
    serde_json::json!({ "records": records })
}

/// One language's record (`language_records`), as `choices` choose and
/// `bat_table` says what bat colors.
fn language_record(
    language: &skwir_platform::highlight::tree::Language,
    choices: &skwir_platform::highlight::GrammarChoices,
    bat_table: &skwir_platform::highlight::added::Table,
) -> serde_json::Value {
    use skwir_platform::highlight::{Choice, First};
    let usable_added = language.added.iter().find(|added| added.problem.is_none());
    let bat_knows = usable_added.is_some()
        || language
            .file_types
            .iter()
            .any(|t| bat_table.colors_files(t.trim_start_matches('.')));
    let bat = bat_knows.then(|| match usable_added {
        Some(added) => words!(
            settings_grammar_added = "{ $program }: { $grammar }",
            program = added.source.label(),
            grammar = added.name.as_str(),
            note = "A grammar the user added, as a choice on the Reading page: program is where it was added (bat, Sublime Text), grammar its name."
        ),
        None => Words::as_written("bat"),
    });
    // What Automatic colors with, as the engine picks it
    // (`grammars::pick`): a combined grammar colors while it is
    // checked, and says so (ADR-110, amended).
    let usable_tree = language.tree.iter().find(|found| found.problem.is_none());
    let automatic = match (choices.first, &bat, usable_tree) {
        (First::Bat, Some(bat), _) | (First::TreeSitter, Some(bat), None) => bat.clone(),
        (_, _, Some(found)) if found.checking => words!(
            settings_grammar_being_checked = "{ $grammar }, being checked",
            grammar = tree_label(found),
            note = "A grammar Automatic colors with while it is checked to fit: grammar is its choice's words (Zed (tree-sitter))."
        ),
        (_, _, Some(found)) => tree_label(found),
        (_, None, None) => plain_text(),
    };
    let mut offered = vec![serde_json::json!({
        "value": "auto",
        "label": words!(
            settings_grammar_automatic = "Automatic ({ $now })",
            now = automatic,
            note = "A language's choice of grammar on the Reading page: Automatic, and what it colors with now (bat, Zed (tree-sitter), Plain text)."
        )
        .to_data(),
    })];
    if let Some(bat) = &bat {
        offered.push(serde_json::json!({ "value": "bat", "label": bat.to_data() }));
    }
    // A combined grammar is offered once checked; one whose check
    // the helper could not make says why, and is checked again
    // when the settings open.
    for found in &language.tree {
        let detail = match (&found.problem, &found.unchecked) {
            (Some(problem), _) => problem.said.to_data(),
            (None, Some(why)) if found.checking => words!(
                settings_grammar_not_checked =
                    "Not checked ({ $why }): checked again when the settings open",
                why = why.clone(),
                note =
                    "Under a combined grammar's choice: why is why the helper could not check it."
            )
            .to_data(),
            (None, None) if found.checking => words!(
                settings_grammar_checking = "Checking…",
                note = "Under a combined grammar's choice, while it is checked to fit."
            )
            .to_data(),
            (None, _) => colors_from(found).unwrap_or_default().to_data(),
        };
        offered.push(serde_json::json!({
            "value": found.source.key(),
            "label": tree_label(found).to_data(),
            "detail": detail,
            "disabled": found.problem.is_some() || found.checking,
        }));
    }
    offered.push(serde_json::json!({ "value": "plain", "label": plain_text().to_data() }));
    // The choice kept, where it is still offered and usable, or
    // colors while it is checked (as the engine uses it).
    let kept = choices.chosen.get(&language.key).copied();
    let usable = |value: &str| {
        offered
            .iter()
            .any(|choice| choice["value"] == value && choice["disabled"].as_bool() != Some(true))
            || language.tree.iter().any(|found| {
                found.checking && found.problem.is_none() && found.source.key() == value
            })
    };
    let value = kept
        .map(Choice::key)
        .filter(|value| usable(value))
        .unwrap_or("auto");
    let label = offered
        .iter()
        .find(|choice| choice["value"] == value)
        .map_or_else(|| serde_json::json!(""), |choice| choice["label"].clone());
    // Transitional: a list argument (ADR-139); the file types are names.
    let mut detail = Words::as_written(language.file_types.join(", "));
    if let Some(kept) = kept.filter(|kept| !usable(kept.key())) {
        detail = match kept {
            Choice::TreeSitter(source) => words!(
                settings_grammar_gone_tree =
                    "{ $detail } · { $source }'s grammar chosen is not here: Automatic",
                detail = detail,
                source = source.short_words(),
                note = "A language's line on the Reading page: detail is what it says before (the files it colors), source where the grammar chosen was found (Zed, Helix), which is gone, so Automatic colors it."
            ),
            Choice::Bat => words!(
                settings_grammar_gone_bat =
                    "{ $detail } · bat's grammar chosen is not here: Automatic",
                detail = detail,
                note = "A language's line on the Reading page: detail is what it says before (the files it colors); the grammar chosen, bat's (a program), is gone, so Automatic colors it."
            ),
            Choice::Plain => words!(
                settings_grammar_gone_plain =
                    "{ $detail } · Plain text chosen is not here: Automatic",
                detail = detail,
                note = "A language's line on the Reading page: detail is what it says before (the files it colors); Plain text, the choice made, is gone, so Automatic colors it."
            ),
        };
    }
    for added in language
        .added
        .iter()
        .filter(|added| added.problem.is_some())
    {
        detail = words!(
            settings_grammar_added_problem =
                "{ $detail } · { $program }'s { $grammar }: { $problem }",
            detail = detail,
            program = added.source.label(),
            grammar = added.name.as_str(),
            problem = added.problem.as_deref().unwrap_or_default(),
            note = "A language's line on the Reading page: detail is what it says before, program where a grammar was added (bat, Sublime Text), grammar its name, problem why it was left out."
        );
    }
    serde_json::json!({
        "id": language.key,
        "name": language.title,
        "detail": detail.to_data(),
        "fixed": true,
        "choice": {
            "value": value,
            "label": label,
            "choices": offered,
            "command": "ui.grammar_choose",
            "args": { "language": language.key },
            "field": "grammar",
        },
    })
}

/// The choice that colors nothing.
fn plain_text() -> Words {
    words!(
        settings_grammar_plain = "Plain text",
        note = "A language's choice of grammar on the Reading page: no colors."
    )
}

/// The grammars chosen and not kept yet, in the order chosen
/// (`choose_grammar`).
static GRAMMARS_CHOSEN: parking_lot::Mutex<Vec<(String, String)>> =
    parking_lot::Mutex::new(Vec::new());

/// `ui.grammar_choose`: color `language` with `grammar` (`auto`, `bat`,
/// a tree-sitter source, `plain`), kept in `reading.grammar_for`. The
/// table is data its command keeps (`settings.apply` takes none): asked
/// from the window, it is changed and saved on a worker, the changes kept
/// in the order they were made however the workers take them; asked
/// elsewhere (a script, an agent), where it is asked. A preview colored
/// again finds it as it then stands (`highlight::engine`).
pub(crate) fn choose_grammar(app: &App, language: &str, grammar: &str) -> anyhow::Result<()> {
    use skwir_platform::highlight::Choice;
    let language = skwir_platform::grammars::key_of(language.trim());
    anyhow::ensure!(
        !language.is_empty(),
        words!(
            settings_grammar_no_language = "No language is named",
            note = "An error of ui.grammar_choose, asked with no language."
        )
    );
    anyhow::ensure!(
        grammar == "auto" || Choice::of_key(grammar).is_some(),
        words!(
            settings_grammar_unknown = "{ $grammar } is no grammar to choose",
            grammar = skwir_core::words::Name(grammar.to_string()),
            note = "An error of ui.grammar_choose: grammar is what was asked, as written."
        )
    );
    GRAMMARS_CHOSEN.lock().push((language, grammar.to_owned()));
    if !skwir_core::scheduler::on_window_thread() {
        return keep_grammars_chosen(app);
    }
    let weak = app.weak();
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Normal,
        "grammar-chosen",
        app.lifetime().child(),
        move || {
            let Some(app) = weak.upgrade() else { return };
            if let Err(error) = keep_grammars_chosen(&app) {
                app.notify(
                    skwir_core::app::NotifyLevel::Error,
                    words!(
                        settings_grammar_not_saved = "The grammar chosen was not saved: { $error }",
                        error = error,
                        note = "error: why the settings could not be saved."
                    ),
                );
            }
            app.wake();
        },
    );
    Ok(())
}

/// Keep the grammars chosen since last kept in `reading.grammar_for`, in
/// the order chosen, and save them; the grammar each language uses is
/// chosen again with them.
fn keep_grammars_chosen(app: &App) -> anyhow::Result<()> {
    use skwir_platform::highlight::{CHOSEN_KEY, GrammarChoices};
    /// One keeps them at a time: a table read and changed by two at once
    /// would lose one's change.
    static KEEPING: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
    let _keeping = KEEPING.lock();
    let chosen = std::mem::take(&mut *GRAMMARS_CHOSEN.lock());
    if chosen.is_empty() {
        return Ok(());
    }
    let mut table: std::collections::BTreeMap<String, String> =
        app.settings.get(CHOSEN_KEY).unwrap_or_default();
    for (language, grammar) in chosen {
        table.retain(|key, _| skwir_platform::grammars::key_of(key) != language);
        if grammar != "auto" {
            table.insert(language, grammar);
        }
    }
    let chosen = skwir_platform::highlight::tree::chosen_in(&table);
    skwir_platform::grammars::sync(
        &GrammarChoices {
            chosen: Arc::new(chosen),
            ..GrammarChoices::chosen(app)
        }
        .sources(),
    );
    if table.is_empty() {
        app.settings.unset(CHOSEN_KEY);
    } else {
        app.settings.set(CHOSEN_KEY, toml::Value::try_from(table)?);
    }
    LANGUAGES.changed();
    app.wake();
    app.settings.save()
}

/// Check the combined grammars waiting on a worker, once Languages is
/// shown (ADR-110, amended): a row's Automatic label depends on the
/// answer, so it is asked then, not when a picker opens, and only when
/// one waits and no check is asked (`grammars::take_waiting`, its `Asked`
/// held by the job, let go of however it ends). What answers is listed
/// again.
pub(crate) fn check_grammars(app: &Arc<App>) {
    let Some(asked) = skwir_platform::grammars::take_waiting() else {
        return;
    };
    let weak = app.weak();
    let token = app.lifetime().child();
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Normal,
        "grammar-checks",
        token.clone(),
        move || {
            let _asked = asked;
            if skwir_platform::grammars::check_combined(&token) {
                LANGUAGES.changed();
                if let Some(app) = weak.upgrade() {
                    app.wake();
                }
            }
        },
    );
}

/// `ui.languages` asked off the window's thread (a script, an agent):
/// the combined grammars waiting are checked there first, waited for, so
/// it lists what the Languages page shows once checked. On the window's
/// thread the dialog lists every page's records when it opens, so the
/// page asks, once shown (`check_grammars`).
pub(crate) fn check_grammars_where_asked(app: &App) {
    if skwir_core::scheduler::on_window_thread() || !skwir_platform::grammars::waiting() {
        return;
    }
    if skwir_platform::grammars::check_combined(&app.lifetime().child()) {
        LANGUAGES.changed();
        app.wake();
    }
}

/// Read the themes the user added to bat on a worker and declare the code
/// theme settings again with them: at start, and when the settings open,
/// where a theme added or edited since is read. The grammars added are
/// read again there too.
pub(crate) fn list_code_themes(app: &Arc<App>) {
    let weak = app.weak();
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Normal,
        "code-themes",
        app.lifetime().child(),
        move || {
            let user = crate::code_preview::user_themes(true);
            skwir_platform::highlight::added::read();
            let Some(app) = weak.upgrade() else { return };
            // The choices as they stand, then the grammars found: one made
            // while they are found is the one picked (`grammars::find`).
            skwir_platform::grammars::sync(
                &skwir_platform::highlight::GrammarChoices::chosen(&app).sources(),
            );
            skwir_platform::grammars::find();
            LANGUAGES.changed();
            app.settings.declare(grammar_folders_spec(
                skwir_platform::grammars::report().map_or(0, |report| report.nearly.len()),
            ));
            GRAMMAR_FOLDERS.changed();
            for (dark, key) in [(false, CODE_LIGHT_KEY), (true, CODE_DARK_KEY)] {
                let chosen = app
                    .settings
                    .get::<String>(key)
                    .unwrap_or_else(|| crate::code_preview::DEFAULT.to_owned());
                app.settings
                    .declare(code_theme_spec(dark, &chosen, Some(&user)));
            }
            app.wake();
        },
    );
}

/// List the installed icon themes on a worker and declare the icon theme
/// setting again with them: when the settings open, where the list is
/// read. Nothing where the system draws its own icons.
pub(crate) fn list_icon_themes(app: &Arc<App>) {
    if skwir_platform::system_icons::AVAILABLE {
        return;
    }
    let weak = app.weak();
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Normal,
        "icon-themes",
        app.lifetime().child(),
        move || {
            let themes = skwir_platform::icons::installed_themes();
            // What Automatic comes to: the desktop's, read once.
            let desktop = skwir_platform::icons::desktop_theme();
            let Some(app) = weak.upgrade() else { return };
            let chosen = app
                .settings
                .get::<String>(ICON_THEME_KEY)
                .unwrap_or_default();
            app.settings
                .declare(icon_theme_spec(&chosen, Some(&themes)).now(&desktop));
            app.wake();
        },
    );
}

/// Declare the shell's own preferences. They live in the shell's namespaces
/// (`ui`, `reading`) and exist only while a shell does, so headless tools
/// never see them.
pub fn declare(app: &App) {
    app.settings.declare(theme_spec());
    app.settings.declare(cards_spec());
    {
        let said = *TITLE_BAR_SAID
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        app.settings.declare(title_bar_spec(said));
    }
    // 0.3.0's Desktop colors switch, read for the fonts, then the colors.
    if skwir_platform::desktop_style::FONTS {
        crate::desktop_style::keep_own_fonts(&app.settings);
    }
    if skwir_platform::desktop_style::COLORS {
        crate::desktop_style::keep_own_colors(&app.settings);
    }
    app.settings.declare(colors_from_spec(app));
    if skwir_platform::desktop_style::FONTS {
        app.settings.declare(fonts_from_spec());
    }
    app.settings
        .declare(font_spec(FONT_KEY, &font_chosen(app, FONT_KEY), None));
    app.settings
        .declare(text_size_spec(crate::sizes::Part::Interface));
    app.settings
        .declare(text_size_spec(crate::sizes::Part::Files));
    app.settings.declare(opacity_spec(Ground::Interface));
    app.settings.declare(opacity_spec(Ground::Files));
    app.settings.declare(opacity_spec(Ground::Preview));
    if !skwir_platform::system_icons::AVAILABLE {
        let chosen = app
            .settings
            .get::<String>(ICON_THEME_KEY)
            .unwrap_or_default();
        app.settings.declare(icon_theme_spec(&chosen, None));
        // Before anything is drawn, as the shell will say it again.
        skwir_platform::icons::choose_theme(
            Some(chosen.as_str()).filter(|c| *c != ICON_THEME_AUTO),
        );
    }
    app.settings.declare(SettingSpec::choice_words(
        DATES_KEY,
        words!(settings_dates = "Dates"),
        (
            words!(
                settings_dates_description = "Friendly dates read as Today 14:02, Tuesday 09:30 or 12 Mar, with the exact time in a tooltip.",
                note = "Friendly is one of the setting's choices."
            ),
            words!(
                settings_dates_description_more = "ISO shows 2026-03-12 14:02 everywhere.",
                note = "ISO is one of the setting's choices."
            ),
        ),
        "friendly",
        vec![
            (
                "friendly",
                words!(
                    settings_dates_friendly = "Friendly",
                    note = "A choice of how dates are written: Today 14:02, Tuesday 09:30, 12 Mar."
                ),
            ),
            (
                "iso",
                words!(
                    settings_dates_iso = "ISO 8601",
                    note = "A choice of how dates are written: as the standard ISO 8601 writes them, 2026-03-12 14:02."
                ),
            ),
        ],
    )
    .essential());
    app.settings.declare(
        SettingSpec::choice_words(
            LAUNCH_OPENS_KEY,
            words!(settings_launch_opens = "Open folders from other programs in"),
            (
                words!(
                    settings_launch_opens_description = "Where a folder opens when another program opens it in a running Skwir: a browser's Show in Folder, a launcher, or `skwir` and a folder typed in a terminal.",
                    note = "Show in Folder is what browsers call the command; `skwir`, in backquotes, is the command typed in a terminal, written as it is."
                ),
                words!(
                    settings_launch_opens_description_more = "With A new window, the folder opens in a window of its own; with A tab, it opens in a tab of the window used last, and Skwir started again with no folder brings that window forward.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            "window",
            vec![
                (
                    "window",
                    words!(
                        settings_launch_opens_window = "A new window",
                        note = "Where a folder another program opens in Skwir goes."
                    ),
                ),
                (
                    LAUNCH_IN_TAB,
                    words!(
                        settings_launch_opens_tab = "A tab",
                        note = "Where a folder another program opens in Skwir goes: a tab of the window used last."
                    ),
                ),
            ],
        )
        .page(page::GENERAL)
        .section(section::STARTUP),
    );
    app.settings.declare(
        SettingSpec::toggle(
            SINGLE_TAB_KEY,
            words!(settings_single_tab = "Show a lone tab"),
            (
                words!(
                    settings_single_tab_description = "Show the tabs even when the window has one, named like the place it shows."
                ),
                words!(
                    settings_single_tab_description_more = "Off gives the lists the strip's row; New tab stays in the More menu and on Ctrl+T.",
                    note = "New tab and More are a command's and a menu's names."
                ),
            ),
            false,
        )
        .page(page::GENERAL)
        .section(section::TABS),
    );
    app.settings.declare(
        SettingSpec::choice_words(
            TABS_AT_KEY,
            words!(settings_tabs_at = "Show tabs"),
            (
                words!(
                    settings_tabs_at_description = "Where the tabs are listed."
                ),
                words!(
                    settings_tabs_at_description_more = "Above the files, a strip over the panes holds them, side by side. In the sidebar, they are its first group, a row each, and the panes start at the top of the window; while the sidebar is hidden, or the window too narrow for it, they go back above the files.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            "strip",
            vec![
                (
                    "strip",
                    words!(
                        settings_tabs_at_strip = "Above the files",
                        note = "Where the tabs are listed: a strip over the panes."
                    ),
                ),
                (
                    TABS_IN_SIDEBAR,
                    words!(
                        settings_tabs_at_sidebar = "In the sidebar",
                        note = "Where the tabs are listed: the sidebar's first group."
                    ),
                ),
            ],
        )
        .page(page::GENERAL)
        .section(section::TABS),
    );
    app.settings.declare(
        SettingSpec::toggle(
            FULL_PATH_KEY,
            words!(settings_full_path = "Show the full path"),
            (
                words!(
                    settings_full_path_description = "Show a folder's whole path above its files, from the root, each folder under its own name: / › home › someone › Documents › 2026."
                ),
                words!(
                    settings_full_path_description_more = "Off starts it at the deepest folder of the sidebar that holds it, under the sidebar's name: Documents › 2026, a drive's name for a folder on a drive.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .page(page::GENERAL)
        .section(section::ADDRESS),
    );
    app.settings.declare(
        SettingSpec::toggle(
            UP_BUTTON_KEY,
            words!(settings_up_button = "Show an Up button"),
            (
                words!(
                    settings_up_button_description = "Show Up after Back and Forward: it goes to the folder that holds the one shown, or to the place before it in its trail, as Alt+Up does."
                ),
                words!(
                    settings_up_button_description_more = "Off, the trail's segment before the last goes there.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .page(page::GENERAL)
        .section(section::ADDRESS),
    );
    app.settings.declare(
        SettingSpec::toggle(
            VIEW_BUTTONS_SHOWN_KEY,
            words!(settings_buttons_for_views = "Show view buttons"),
            (
                words!(
                    settings_buttons_for_views_description = "Show a button for each view beside the address: list, grid, columns, and any other view given a button in the buttons' menu."
                ),
                words!(
                    settings_buttons_for_views_description_more = "Off, one button stands for them all: it shows the view shown and opens the View menu, as in a pane too narrow for them; a right-click on it still chooses the buttons.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            true,
        )
        .page(page::GENERAL)
        .section(section::ADDRESS),
    );
    app.settings.declare(
        SettingSpec::toggle(
            ACTIVITY_OPENS_KEY,
            words!(settings_activity_opens = "Open Activity by itself"),
            (
                words!(
                    settings_activity_opens_description = "Activity opens above the footer, over the files, with an operation's progress, its speed and its buttons, once an operation you asked in the window lasts."
                ),
                words!(
                    settings_activity_opens_description_more = "Its chevron folds it into the footer until what runs has ended; the next long operation opens it again. Off, it opens only from the footer's strip, or Ctrl+Shift+J.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            true,
        )
        .page(page::GENERAL)
        .section(section::ACTIVITY),
    );
    app.settings.declare(
        SettingSpec::integer(
            ACTIVITY_UNFOLD_KEY,
            words!(settings_activity_unfold = "Open Activity after"),
            (
                words!(
                    settings_activity_unfold_description = "How long an operation you asked runs before Activity opens."
                ),
                words!(
                    settings_activity_unfold_description_more = "Until then, and for anything quicker, the footer's strip says how it goes.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            ACTIVITY_UNFOLD_DEFAULT,
            (500, 5000),
        )
        .step(500)
        .unit_of(skwir_core::settings::unit::seconds, 1000)
        .slider()
        .under(ACTIVITY_OPENS_KEY)
        .page(page::GENERAL)
        .section(section::ACTIVITY),
    );
    app.settings.declare(
        SettingSpec::toggle(
            NOTIFY_DESKTOP_KEY,
            words!(settings_notify_desktop = "Tell the desktop when a long operation ends"),
            (
                words!(
                    settings_notify_desktop_description = "The desktop shows a notification when an operation that ran 5 seconds or more ends, or waits for its server, while Skwir's window is in the background."
                ),
                words!(
                    settings_notify_desktop_description_more = "With the window closed, every operation that ends is told. A click on it brings the window back with Activity open. Notifications are taken back once you are back in the window.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            true,
        )
        .page(page::GENERAL)
        .section(section::ACTIVITY),
    );
    app.settings.declare(
        SettingSpec::toggle(
            KEEP_AWAKE_KEY,
            words!(settings_keep_awake = "Keep the computer awake while an operation runs"),
            (
                words!(
                    settings_keep_awake_description = "While a copy, a move or another operation runs, and is not paused, the computer does not go to sleep by itself."
                ),
                words!(
                    settings_keep_awake_description_more = "Closing a laptop's lid still puts it to sleep.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            true,
        )
        .page(page::GENERAL)
        .section(section::ACTIVITY),
    );
    // Narrow folders, as 0.2 named it, is Quick filters (ADR-107), which
    // the window keeps for each pane since (`session::former_quick_filters`).
    app.settings
        .rename(NARROW_FOLDERS_FORMER_KEY, QUICK_FILTERS_FORMER_KEY);
    app.settings.declare(
        SettingSpec::choice_words(
            FOLDERS_KEY,
            words!(settings_folders = "Folder tree"),
            (
                words!(
                    settings_folders_description = "Where the sidebar unfolds a tree of folders."
                ),
                words!(
                    settings_folders_description_more = "Under each place, every place that is a folder unfolds where it stands: Home, Documents, a drive, a server. In its own section, a Folders section holds Home, the drives and the servers, each unfolding.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            crate::sidebar::FoldersWay::Off.as_str(),
            vec![
                (
                    crate::sidebar::FoldersWay::Places.as_str(),
                    words!(
                        settings_folders_places = "Under each place",
                        note = "Where the sidebar unfolds folders: under each place that is a folder (ADR-155)."
                    ),
                ),
                (
                    crate::sidebar::FoldersWay::Section.as_str(),
                    words!(
                        settings_folders_section = "In its own section",
                        note = "Where the sidebar unfolds folders: a Folders section of its own (ADR-155)."
                    ),
                ),
                (
                    crate::sidebar::FoldersWay::Off.as_str(),
                    words!(
                        settings_folders_off = "Off",
                        note = "Where the sidebar unfolds folders: nowhere, no place unfolding (ADR-155)."
                    ),
                ),
            ],
        )
        .page(page::VIEWS)
        .section(section::FOLDERS),
    );
    app.settings.declare(
        SettingSpec::toggle(
            FOLDERS_FOLLOW_KEY,
            words!(settings_folders_follow = "Expand to the folder shown"),
            (
                words!(
                    settings_folders_follow_description = "With the tree under each place, unfold the place holding the folder the files show, down to that folder, even while the place is folded."
                ),
                words!(
                    settings_folders_follow_description_more = "Off, the folders follow the files only under a place you unfolded.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .page(page::VIEWS)
        .section(section::FOLDERS),
    );
    app.settings.declare(
        SettingSpec::toggle(
            FOLDERS_EVERYWHERE_KEY,
            words!(settings_folders_everywhere = "Reopen folders on other drives and servers"),
            (
                words!(
                    settings_folders_everywhere_description = "At startup, also reopen the folders left unfolded in the sidebar on other drives and on servers already connected."
                ),
                words!(
                    settings_folders_everywhere_description_more = "Reading them may wake sleeping drives. Off, they come back folded and reopen as they were left once their drive or server is opened.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .page(page::VIEWS)
        .section(section::FOLDERS),
    );
    app.settings.declare(
        SettingSpec::choice_words(
            HIDDEN_LOOK_KEY,
            words!(
                settings_hidden_look = "How hidden files look",
                note = "A setting's title: how hidden files and folders are drawn when they are shown."
            ),
            (
                words!(
                    settings_hidden_look_description = "How hidden files and folders are drawn when they are shown.",
                    note = "Hidden files are those whose name starts with a dot, or that the system marks hidden."
                ),
                words!(
                    settings_hidden_look_description_more = "Dimmed draws their icon or thumbnail paler but not their name, so they look different from a cut file, which fades whole; one the system hides, its name not starting with a dot, also has a crossed eye. Marked puts a crossed eye on every one instead. Like other files puts it only on those whose name does not start with a dot.",
                    note = "What a setting's description says after its first sentence, in its tooltip. Dimmed, Marked and Like other files are its choices."
                ),
            ),
            crate::views::entry::HiddenLook::Dimmed.as_str(),
            vec![
                (
                    crate::views::entry::HiddenLook::Dimmed.as_str(),
                    words!(
                        settings_hidden_look_dimmed = "Dimmed",
                        note = "A choice of How hidden files look: their icon or thumbnail paler."
                    ),
                ),
                (
                    crate::views::entry::HiddenLook::Marked.as_str(),
                    words!(
                        settings_hidden_look_marked = "Marked",
                        note = "A choice of How hidden files look: a crossed eye on every one's icon."
                    ),
                ),
                (
                    crate::views::entry::HiddenLook::Plain.as_str(),
                    words!(
                        settings_hidden_look_plain = "Like other files",
                        note = "A choice of How hidden files look: drawn as any other file."
                    ),
                ),
            ],
        )
        .page(page::VIEWS)
        .section(section::HIDDEN),
    );
    app.settings.declare(
        SettingSpec::toggle(
            GRID_FILL_KEY,
            words!(settings_grid_fill = "Fill thumbnails"),
            (
                words!(
                    settings_grid_fill_description = "Crop each thumbnail in the grid to a square, so a folder of pictures reads as a gallery."
                ),
                words!(
                    settings_grid_fill_description_more = "Off shows every picture whole.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .page(page::VIEWS)
        .section(section::GRID),
    );
    app.settings.declare(
        SettingSpec::toggle(
            GRID_PACK_FOLDERS_KEY,
            words!(
                settings_grid_pack_folders = "Show small folder groups side by side",
                note = "A setting's title, in the grid's section: groups of a few files side by side on one row when grouped by folder."
            ),
            (
                words!(
                    settings_grid_pack_folders_description = "When grouping the grid by folder, put adjacent groups on one row if they fit.",
                    note = "A setting's description, its first sentence: what Show small folder groups side by side does."
                ),
                words!(
                    settings_grid_pack_folders_more = "Off starts each folder on a new row.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .page(page::VIEWS)
        .section(section::GRID),
    );
    // What the grid's tiles say under their names (`CAPTIONS`), in the
    // order they stand there.
    for caption in &crate::views::grid::CAPTIONS {
        app.settings.declare(
            SettingSpec::toggle(
                caption.setting,
                caption.title_words(),
                (caption.description_words(), caption.more_words()),
                false,
            )
            .page(page::VIEWS)
            .section(section::GRID),
        );
    }
    app.settings.declare(
        SettingSpec::toggle(
            READER_CONTINUOUS_KEY,
            words!(settings_reader_continuous = "Continuous scrolling"),
            (
                words!(
                    settings_reader_continuous_description = "Read a document, a book laid out in pages or a comic as one scrolling column."
                ),
                words!(
                    settings_reader_continuous_description_more = "Off shows one page at a time. The reader's own button changes it too.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            true,
        )
        .section(section::PAGES),
    );
    app.settings.declare(
        SettingSpec::toggle(
            READER_DRAG_KEY,
            words!(settings_reader_drag = "Drag to move the page"),
            (
                words!(
                    settings_reader_drag_description = "A drag across a page's text moves the page, as a hand would, instead of selecting the text."
                ),
                words!(
                    settings_reader_drag_description_more = "Where a drag has no text to select (a page's margins and pictures, a page with no text, around and between pages, a picture zoomed in), it moves what is shown either way, and so does a drag with the middle button. The reader's own button changes it too.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .section(section::PAGES),
    );
    app.settings.declare(
        SettingSpec::toggle(
            TEXT_CONTINUOUS_KEY,
            words!(settings_text_continuous = "Continuous scrolling of text"),
            (
                words!(
                    settings_text_continuous_description = "Read a book, a document, a page in reading mode or a message as one scrolling column."
                ),
                words!(
                    settings_text_continuous_description_more = "Off shows a screen at a time, ending at a whole line: the wheel, the arrows and Page Down turn it, and past a chapter's last page comes the next chapter. The button beside the text's size changes it too.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            true,
        )
        .section(section::PAGES),
    );
    app.settings.declare(font_spec(
        READING_FONT_KEY,
        &font_chosen(app, READING_FONT_KEY),
        None,
    ));
    app.settings
        .declare(text_size_spec(crate::sizes::Part::Reading));
    app.settings.declare(
        SettingSpec::choice_words(
            READING_WIDTH_KEY,
            words!(settings_reading_width = "Reading width"),
            (
                words!(
                    settings_reading_width_description = "How long the lines of a book, a Markdown or HTML file may grow before the text stops widening and sits in the middle of the preview."
                ),
                words!(
                    settings_reading_width_description_more = "Narrow is about 65 characters, Comfortable 85, Wide 110; Full width uses the whole panel, with small margins.",
                    note = "Narrow, Comfortable, Wide and Full width are the setting's choices."
                ),
            ),
            "comfortable",
            vec![
                (
                    "narrow",
                    words!(
                        settings_reading_width_narrow = "Narrow",
                        note = "How wide a reading column may grow: about 65 characters."
                    ),
                ),
                (
                    "comfortable",
                    words!(
                        settings_reading_width_comfortable = "Comfortable",
                        note = "How wide a reading column may grow: about 85 characters."
                    ),
                ),
                (
                    "wide",
                    words!(
                        settings_reading_width_wide = "Wide",
                        note = "How wide a reading column may grow: about 110 characters."
                    ),
                ),
                (
                    "full",
                    words!(
                        settings_reading_width_full = "Full width",
                        note = "How wide a reading column may grow: the whole panel."
                    ),
                ),
            ],
        )
        .section(section::TEXT)
        .essential(),
    );
    app.settings.declare(
        SettingSpec::toggle(
            PRINTED_PAGES_KEY,
            words!(settings_printed_pages = "Printed page numbers"),
            (
                words!(
                    settings_printed_pages_description = "Count where you are by the page numbers a book's printed edition lists, or a PDF's pages are printed with."
                ),
                words!(
                    settings_printed_pages_description_more = "That is page 47 of 312 rather than chapter 3 of 12; a book without them counts chapters.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .section(section::PAGES),
    );
    app.settings.declare(
        SettingSpec::toggle(
            CONTENTS_PINNED_KEY,
            words!(settings_contents_pinned = "Keep contents open"),
            (
                words!(
                    settings_contents_pinned_description = "Keep a document's or a book's contents open beside it while you read, the text or the pages narrowed to make room."
                ),
                words!(
                    settings_contents_pinned_description_more = "Off, they open over what you read and close once you choose a part. The pin at the top of the contents changes it too.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .section(section::PAGES),
    );
    app.settings.declare(
        SettingSpec::toggle(
            WRAP_LINES_KEY,
            words!(settings_wrap_lines = "Wrap lines"),
            (
                words!(
                    settings_wrap_lines_description = "Wrap a text file's long lines to the panel, a line's number on its first row."
                ),
                words!(
                    settings_wrap_lines_description_more = "Off, they go on sideways and the panel scrolls with them.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            true,
        )
        .section(section::TEXT),
    );
    app.settings.declare(
        SettingSpec::choice_words(
            DIAGRAM_COLORS_KEY,
            words!(settings_diagram_colors = "Diagram colors"),
            (
                words!(
                    settings_diagram_colors_description = "Draw a document's Mermaid diagrams in Mermaid's colors, or in Skwir's."
                ),
                words!(
                    settings_diagram_colors_description_more = "Mermaid's are its light theme as GitHub shows it, or its dark one when Skwir is dark. Colors a diagram gives itself are kept either way.",
                    note = "What a setting's description says after its first sentence, in its tooltip. Mermaid is a name, kept as written."
                ),
            ),
            "mermaid",
            vec![
                (
                    "mermaid",
                    words!(
                        settings_diagram_colors_mermaid = "Mermaid's",
                        note = "A choice of the Diagram colors setting: the colors Mermaid itself draws diagrams in. Mermaid is a name, kept as written."
                    ),
                ),
                (
                    "skwir",
                    words!(
                        settings_diagram_colors_skwir = "Skwir's",
                        note = "A choice of the Diagram colors setting: the colors Skwir itself is drawn in. Skwir is a name, kept as written."
                    ),
                ),
            ],
        )
        .section(section::TEXT),
    );
    app.settings.declare(code_appearance_spec());
    for (dark, key) in [(false, CODE_LIGHT_KEY), (true, CODE_DARK_KEY)] {
        // Nothing stored and nothing declared yet: the default is chosen.
        let chosen = app
            .settings
            .get::<String>(key)
            .unwrap_or_else(|| crate::code_preview::DEFAULT.to_owned());
        app.settings.declare(code_theme_spec(dark, &chosen, None));
    }
    app.settings.declare(font_spec(
        CODE_FONT_KEY,
        &font_chosen(app, CODE_FONT_KEY),
        None,
    ));
    app.settings
        .declare(text_size_spec(crate::sizes::Part::Code));
    app.settings.declare(
        SettingSpec::choice_words(
            CODE_ENGINE_KEY,
            words!(settings_code_engine = "Automatic uses"),
            (
                words!(
                    settings_code_engine_description = "Which grammar colors a language left Automatic below when both bat and a tree-sitter grammar know it.",
                    note = "Automatic is a choice of the languages listed below; bat and tree-sitter are programs' names."
                ),
                words!(
                    settings_code_engine_description_more = "With bat first, bat's grammar colors it, or one you added to bat or Sublime Text; with Tree-sitter first, the tree-sitter grammar. A language only one of them knows is colored by that one. Tree-sitter colors what the preview holds whole; a longer file is colored by bat, else shown plain.",
                    note = "bat first and Tree-sitter first are the setting's choices; bat, tree-sitter and Sublime Text are programs' names."
                ),
            ),
            skwir_platform::highlight::First::CHOICES[0],
            skwir_platform::highlight::First::choices_words(),
        )
        .section(section::GRAMMARS),
    );
    // Skwir's grammars folder, named where it is: the greyed grammars'
    // reasons send there.
    let languages_more = match skwir_platform::grammars::folder() {
        Some(folder) => words!(
            settings_languages_description_at = "Automatic follows the choice above. bat colors with its own grammar, or with one you added to bat or Sublime Text. Each tree-sitter grammar is named by where it was found, and one that cannot be used is greyed, with the reason. Plain text shows the files without colors. Tree-sitter grammars are looked for in Skwir's grammars folder ({ $folder }) and where the tree-sitter CLI, Zed, Helix, Neovim, Emacs and the system keep them. A grammar's repository put in Skwir's grammars folder colors with its own queries, built or not: unbuilt, its queries color the grammar of the same language found elsewhere (Emacs keeps no queries with its grammars). There, languages.toml says which files a language colors.",
            folder = home_shown(&folder),
            note = "What the Languages list's description says after its first sentence, in its tooltip. folder: where Skwir's grammars folder is (~/.local/share/skwir/grammars). Automatic and Plain text are choices; bat, tree-sitter, Sublime Text, Zed, Helix, Neovim and Emacs programs' names; languages.toml a file's name."
        ),
        None => words!(
            settings_languages_description_more = "Automatic follows the choice above. bat colors with its own grammar, or with one you added to bat or Sublime Text. Each tree-sitter grammar is named by where it was found, and one that cannot be used is greyed, with the reason. Plain text shows the files without colors. Tree-sitter grammars are looked for in Skwir's grammars folder and where the tree-sitter CLI, Zed, Helix, Neovim, Emacs and the system keep them. A grammar's repository put in Skwir's grammars folder colors with its own queries, built or not: unbuilt, its queries color the grammar of the same language found elsewhere (Emacs keeps no queries with its grammars). There, languages.toml says which files a language colors.",
            note = "What the Languages list's description says after its first sentence, in its tooltip. Automatic and Plain text are choices; bat, tree-sitter, Sublime Text, Zed, Helix, Neovim and Emacs programs' names; languages.toml a file's name."
        ),
    };
    let languages_description = (
        words!(
            settings_languages_description = "Each language a grammar was found or added for, with the files it is written in and the grammar that colors them."
        ),
        languages_more,
    );
    app.settings.declare(
        SettingSpec::records(
            LANGUAGES_KEY,
            words!(
                settings_languages = "Languages",
                note = "A list's title on the Reading page: the languages grammars color."
            ),
            languages_description,
            words!(
                settings_language_add = "Add Language",
                note = "The button adding a language to the list of languages grammars color, on the Reading page."
            ),
            vec![
                skwir_core::settings::RecordField::text(
                    "name",
                    words!(
                        settings_language_name = "Language",
                        note = "A column of the list of languages on the Reading page: the language's name."
                    ),
                    Words::default(),
                    Words::default(),
                ),
                skwir_core::settings::RecordField::text(
                    "detail",
                    words!(
                        settings_language_files = "Files",
                        note = "A column of the list of languages on the Reading page: the files a language colors."
                    ),
                    Words::default(),
                    Words::default(),
                ),
            ],
        )
        .records_kept_by(LANGUAGES.clone())
        .section(section::GRAMMARS),
    );
    app.settings.declare(grammar_folders_spec(
        skwir_platform::grammars::report().map_or(0, |report| report.nearly.len()),
    ));
    app.settings.declare(crate::remembered::spec());
    // Each language's own choice, by its name in lower case: chosen in the
    // list above (`ui.grammar_choose`), kept with the preferences.
    let mut chosen = SettingSpec::data(
        skwir_platform::highlight::CHOSEN_KEY,
        words!(
            settings_grammar_for_data = "What colors each language chosen on the Reading page: a language's name, in lower case, to bat, plain, or where its tree-sitter grammar was found (skwir, tree-sitter, zed, helix, neovim, system, emacs)",
            note = "What a setting kept as data holds, for agents and scripts: bat, plain, skwir, tree-sitter, zed, helix, neovim, system and emacs are its values, as written."
        ),
        toml::Value::Table(toml::Table::new()),
    );
    chosen.store = skwir_core::settings::Store::Settings;
    app.settings.declare(chosen);
    app.settings.declare(
        SettingSpec::choice_words(
            SLIDESHOW_KEY,
            words!(settings_slideshow = "Slideshow"),
            (
                words!(
                    settings_slideshow_description = "How long a slideshow shows each picture."
                ),
                words!(
                    settings_slideshow_description_more = "A slideshow plays the pictures of the folder or search on the whole screen, in the order they are listed, from the one shown to the last.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            "5",
            slideshow_paces(),
        )
        .page(page::MEDIA)
        .section(section::PICTURES),
    );
    app.settings.declare(
        SettingSpec::toggle(
            PREVIEW_HEADER_KEY,
            words!(settings_preview_header = "Header above the preview"),
            (
                words!(
                    settings_preview_header_description = "In the preview panel, show the file's icon, name, type, size, date, rating and tags above what it shows."
                ),
                words!(
                    settings_preview_header_description_more = "Off, the preview starts with the file itself, and Properties, while it shows, says the name and the type too. A right-click on the header hides it as well.",
                    note = "What a setting's description says after its first sentence, in its tooltip. Properties is the name of a panel."
                ),
            ),
            true,
        )
        .page(page::VIEWS)
        .section(section::PREVIEWS),
    );
    app.settings.declare(
        SettingSpec::toggle(
            PEEK_HEADER_KEY,
            words!(settings_peek_header = "Header in peek and the file viewer"),
            (
                words!(
                    settings_peek_header_description = "In peek and in the file viewer (skw), show the same header above the file, with the buttons it holds."
                ),
                words!(
                    settings_peek_header_description_more = "Off, they show the file alone, and the header's buttons go with it: Properties, peek's close button, and the file viewer's window buttons where the header is its title bar. Escape closes either.",
                    note = "What a setting's description says after its first sentence, in its tooltip. Peek is the preview over the window; the file viewer is skwir view, which skw starts; Properties is the name of a panel."
                ),
            ),
            true,
        )
        .page(page::VIEWS)
        .section(section::PREVIEWS),
    );
    app.settings.declare(
        SettingSpec::toggle(
            FOLDER_PREVIEW_FILE_KEY,
            words!(settings_folder_preview_file = "Show a README or a cover"),
            (
                words!(
                    settings_folder_preview_file_description = "In the preview, show a folder by a file in it that says what it holds: its README, or the cover of an album or of a folder of photos."
                ),
                words!(
                    settings_folder_preview_file_description_more = "The file shown is the first of the names below that the folder holds. The card, the count and Properties stay the folder's; the × leaves the file and shows the folder's count. Off, a folder's preview says how many items it holds.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            true,
        )
        .page(page::VIEWS)
        .section(section::PREVIEWS),
    );
    app.settings.declare(
        SettingSpec::records(
            FOLDER_PREVIEW_NAMES_KEY,
            words!(settings_folder_preview_names = "Names"),
            (
                words!(
                    settings_folder_preview_names_description = "The files looked for, the first first: a name, or a pattern where * stands for any characters (cover.* finds cover.jpg and cover.png)."
                ),
                words!(
                    settings_folder_preview_names_description_more = "Letter case is ignored. A folder is shown by the file of the first name it holds that Skwir can preview; a file it cannot preview is passed over for the next one found.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            words!(
                settings_folder_preview_add_name = "Add name",
                note = "The button adding a name to the list of files a folder's preview looks for."
            ),
            vec![
                skwir_core::settings::RecordField::text(
                    "name",
                    words!(
                        settings_folder_preview_name = "Name",
                        note = "A field of a file's name a folder's preview looks for."
                    ),
                    words!(
                        settings_folder_preview_name_description = "A file's name, or a pattern where * stands for any characters"
                    ),
                    Words::as_written("index.html"),
                )
                .required(),
            ],
        )
        .starting_with(FOLDER_PREVIEW_NAMES_DEFAULT.map(|name| {
            toml::Table::from_iter([("name".to_owned(), toml::Value::String(name.to_owned()))])
        }))
        .validate_with(|value, _| crate::preview::StandIns::check(value))
        .page(page::VIEWS)
        .section(section::PREVIEWS)
        .under(FOLDER_PREVIEW_FILE_KEY),
    );
    app.settings.declare(
        SettingSpec::toggle(
            READ_AHEAD_KEY,
            words!(settings_read_ahead = "Read ahead"),
            (
                words!(
                    settings_read_ahead_description = "While you step through pictures, in the preview panel, in peek or on the whole screen, decode the next one before you reach it, so it shows at once."
                ),
                words!(
                    settings_read_ahead_description_more = "The preview reads ahead in the panel once two steps went the same way, and holds one more picture in memory meanwhile. Off, each picture is decoded when you reach it.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            true,
        )
        .page(page::MEDIA)
        .section(section::PICTURES),
    );
    app.settings.declare(
        SettingSpec::toggle(
            MODEL_PERSPECTIVE_KEY,
            words!(settings_model_perspective = "Perspective"),
            (
                words!(
                    settings_model_perspective_description = "Draw 3D models in perspective, nearer parts larger, as a camera sees them."
                ),
                words!(
                    settings_model_perspective_description_more = "Off, every part keeps its size at any depth, as in the model's picture and in a drawing.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .page(page::MEDIA)
        .section(section::MODELS),
    );
    app.settings.declare(
        SettingSpec::toggle(
            MODEL_SMOOTH_KEY,
            words!(settings_model_smooth = "Smooth shading"),
            (
                words!(
                    settings_model_smooth_description = "Shade 3D models smoothly across their faces, as a scanned or sculpted surface reads best."
                ),
                words!(
                    settings_model_smooth_description_more = "Off, each face is shaded flat, so a printed part's facets and edges show.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .page(page::MEDIA)
        .section(section::MODELS),
    );
    app.settings.declare(SettingSpec::state(
        UNFOLDED_KEY,
        words!(
            settings_unfolded_state = "The settings pages unfolded to show all their settings",
            note = "What the window keeps, for agents and scripts."
        ),
        toml::Value::Array(Vec::new()),
    ));
    app.settings.declare(SettingSpec::data(
        VIEW_BUTTONS_KEY,
        words!(
            settings_buttons_for_views_data = "The views given a button beside the address (true) or whose button was taken away (false), by id; any other has a button if it shows the files as they are listed (list, grid, columns)",
            note = "What a setting kept as data holds, for agents and scripts: true, false, list, grid and columns are as written."
        ),
        toml::Value::Table(toml::Table::new()),
    ));
    app.settings.declare(SettingSpec::state(
        crate::chooser::FOLDERS_KEY,
        words!(
            settings_chooser_folders_kept_state = "The folders each program last chose in, through the window answering its Open or Save dialog, by the program's id (\"\" for one with none): its ten last, newest first (folders), and when it last chose (used, seconds since 1970)",
            note = "What the window keeps, for agents and scripts."
        ),
        toml::Value::Table(toml::Table::new()),
    ));
    app.settings.declare(SettingSpec::state(
        crate::drafted::TOLD_KEY,
        words!(
            settings_drafts_told_state = "The languages whose translation was said to be a draft",
            note = "What the window keeps, for agents and scripts."
        ),
        toml::Value::Array(Vec::new()),
    ));
    app.settings.declare(SettingSpec::state(
        crate::shortcuts::HINTS_KEY,
        words!(
            settings_hints_state = "Commands whose shortcut hint was already shown",
            note = "What the window keeps, for agents and scripts."
        ),
        toml::Value::Array(Vec::new()),
    ));
    // The list's detail columns, in the order they stand (`COLUMNS`).
    for column in &crate::views::list::COLUMNS {
        app.settings.declare(
            SettingSpec::toggle(
                column.setting,
                column.label_words(),
                (column.description_words(), column.more_words()),
                column.shown,
            )
            .page(page::VIEWS)
            .section(section::LIST_COLUMNS),
        );
    }
    app.settings.declare(
        SettingSpec::choice_words(
            DRAG_IMAGE_KEY,
            words!(settings_drag_image = "Dragged files"),
            (
                words!(
                    settings_drag_image_description = "How several files look while you drag them."
                ),
                words!(
                    settings_drag_image_description_more = "Fan holds the one you took in front of two more leaning out behind it; Pile lays two more under it, each a little lower; Mosaic sets up to four side by side, the last square saying how many more; Single shows the one you took alone. A badge counts them, but in the mosaic. One file is always its own picture.",
                    note = "Fan, Pile, Mosaic and Single are the setting's choices."
                ),
            ),
            "fan",
            vec![
                (
                    "fan",
                    words!(
                        settings_drag_image_fan = "Fan",
                        note = "How several files look while dragged: the one taken in front of two more leaning out behind it."
                    ),
                ),
                (
                    "pile",
                    words!(
                        settings_drag_image_pile = "Pile",
                        note = "How several files look while dragged: two more under the one taken, each a little lower."
                    ),
                ),
                (
                    "mosaic",
                    words!(
                        settings_drag_image_mosaic = "Mosaic",
                        note = "How several files look while dragged: up to four side by side."
                    ),
                ),
                (
                    "single",
                    words!(
                        settings_drag_image_single = "Single",
                        note = "How several files look while dragged: the one taken alone."
                    ),
                ),
            ],
        )
        .page(page::GENERAL)
        .section(section::DRAG_AND_DROP),
    );
}

/// Save a preference changed where it is used (the reader's button, the
/// player's menu) rather than in the dialog. It goes the dialog's way,
/// through `settings.apply`, which saves on a worker and tells everyone
/// else. The core takes one save at a time: while another runs, the change
/// waits (`flush_remembered`, on every wake) instead of failing, and
/// `preference` reads it meanwhile.
pub fn remember(
    shell: &mut crate::shell::Shell,
    key: impl Into<String>,
    value: String,
    cx: &mut gpui::Context<crate::shell::Shell>,
) {
    remember_all(shell, [(key.into(), value)], cx);
}

/// `remember` several preferences, saved together, once `keeps_here` lets
/// the window keep them (the view buttons, kept with the user's data, ask
/// it too).
pub fn remember_all(
    shell: &mut crate::shell::Shell,
    changes: impl IntoIterator<Item = (String, String)>,
    cx: &mut gpui::Context<crate::shell::Shell>,
) {
    if !keeps_here(shell) {
        return;
    }
    shell.unsaved.extend(changes);
    flush_remembered(shell, cx);
}

/// Whether what the window carries out now may keep the user's preference
/// (ADR-044): what the user does, always; a command asked from elsewhere
/// (an agent, a script), only where an agent's call of it asks the user
/// first (`Effect::Keeps`, `commands.rs`'s `KEEPS`). So one an agent runs
/// unasked never keeps a preference, whatever its declaration forgot: it
/// changes what the window shows, and the log says what was not kept.
pub(crate) fn keeps_here(shell: &crate::shell::Shell) -> bool {
    let Some(name) = shell.unasked_elsewhere.as_deref() else {
        return true;
    };
    tracing::error!(
        name,
        "kept no preference: asked from elsewhere, the command is declared as keeping none"
    );
    false
}

/// Send the waiting changes as one batch, unless a save is running.
pub fn flush_remembered(
    shell: &mut crate::shell::Shell,
    cx: &mut gpui::Context<crate::shell::Shell>,
) {
    if shell.unsaved.is_empty() || shell.app.settings.save_status().1 == SaveState::Saving {
        return;
    }
    let changes: std::collections::BTreeMap<String, String> = std::mem::take(&mut shell.unsaved)
        .into_iter()
        .filter(|(key, value)| shell.app.settings.text(key).as_ref() != Some(value))
        .collect();
    if changes.is_empty() {
        return;
    }
    if let Err(error) = shell.app.dispatch(&Invocation::with_args(
        "settings.apply",
        &serde_json::json!({ "changes": changes }),
    )) {
        // A save begun since it looked (a record kept once Settings
        // closed): sent again once that one ends, never refused by it.
        if error
            .downcast_ref::<skwir_core::settings::SaveBusy>()
            .is_some()
        {
            for (key, value) in changes {
                shell.unsaved.entry(key).or_insert(value);
            }
            return;
        }
        shell.set_status(Words::of_error(error), true, cx);
    }
}

/// A preference as it stands: the change waiting to be saved, else the
/// stored value, as text.
pub fn preference(shell: &crate::shell::Shell, key: &str) -> Option<String> {
    shell
        .unsaved
        .get(key)
        .cloned()
        .or_else(|| shell.app.settings.text(key))
}

/// Record how the user chose to read documents: the reader's button is the
/// same choice as the one in the dialog.
pub fn remember_reader_mode(
    shell: &mut crate::shell::Shell,
    continuous: bool,
    cx: &mut gpui::Context<crate::shell::Shell>,
) {
    remember(shell, READER_CONTINUOUS_KEY, continuous.to_string(), cx);
}

/// How the next document opens: the choice waiting to be saved, else the
/// stored one.
pub fn reader_mode(shell: &crate::shell::Shell) -> bool {
    preference(shell, READER_CONTINUOUS_KEY).is_none_or(|mode| mode != "false")
}

/// Record whether a drag across a page's text moves it: the reader's
/// button is the same choice as the one in the dialog.
pub fn remember_reader_drags(
    shell: &mut crate::shell::Shell,
    moves: bool,
    cx: &mut gpui::Context<crate::shell::Shell>,
) {
    remember(shell, READER_DRAG_KEY, moves.to_string(), cx);
}

/// Whether a drag across the next document's text moves its pages: the
/// choice waiting to be saved, else the stored one (off by default).
pub fn reader_drags(shell: &crate::shell::Shell) -> bool {
    preference(shell, READER_DRAG_KEY).is_some_and(|moves| moves == "true")
}

/// How long the slideshow shows each picture: the choice waiting to be
/// saved, else the stored one.
pub fn slideshow_seconds(shell: &crate::shell::Shell) -> u64 {
    preference(shell, SLIDESHOW_KEY)
        .and_then(|seconds| seconds.parse().ok())
        .filter(|seconds| (1..=3600).contains(seconds))
        .unwrap_or(5)
}

/// Settings by page (ADR-072), the pages in the sidebar's order; on each,
/// what has no section first, then the sections the page lists, in its
/// order, then the others where their first setting was declared; in a
/// section, the settings in the order they were declared
/// (`SettingSpec::order`).
pub fn page_order(specs: &mut [SettingSpec]) {
    let mut sections: HashMap<(Page, String), u64> = HashMap::new();
    for spec in specs.iter() {
        sections
            .entry((Page::of_spec(spec), spec.section.clone()))
            .and_modify(|first| *first = (*first).min(spec.order))
            .or_insert(spec.order);
    }
    specs.sort_by_cached_key(|spec| {
        let page = Page::of_spec(spec);
        let (place, listed) = BUILTIN
            .iter()
            .position(|b| b.page == page)
            .map_or((BUILTIN.len(), &[][..]), |at| (at, BUILTIN[at].sections));
        // A plugin's own page, by its id.
        let plugin = match &page {
            Page::Plugin(id) => id.clone(),
            _ => String::new(),
        };
        let section = listed
            .iter()
            .position(|section| section.id == spec.section)
            .map_or_else(
                || (1, sections[&(page.clone(), spec.section.clone())]),
                |at| (0, at as u64),
            );
        (place, plugin, !spec.section.is_empty(), section, spec.order)
    });
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    General,
    Appearance,
    Views,
    Notes,
    Reading,
    Media,
    Terminal,
    Network,
    Privacy,
    /// The exclusions (ADR-125): its own editor (`settings_exclusions_view`).
    Exclusions,
    /// What makes searches fast (ADR-150, 8): the indexes' settings, under
    /// the way to Exclusions.
    Index,
    /// The models on this computer and the plugins that use them (ADR-093
    /// as amended 2026-12-09).
    Ai,
    Plugins,
    /// The user's own programs in the menus (ADR-152), listed while its
    /// plugin is on.
    CustomActions,
    Keyboard,
    Changed,
    Plugin(String),
}

/// How a page draws its settings (ADR-072): each section under its
/// caption, or consecutive sections made of the same settings (titles and
/// kinds, in order) as one table, a line a section, a column a setting.
/// Indices into the settings given, which stand in their page's order.
#[derive(Debug, PartialEq, Eq)]
pub enum Block {
    Section {
        title: String,
        rows: Vec<usize>,
    },
    Table {
        columns: Vec<(String, SettingKind)>,
        lines: Vec<(String, Vec<usize>)>,
    },
}

/// The blocks of a page's settings, as `Block` says.
pub fn blocks(specs: &[&SettingSpec]) -> Vec<Block> {
    let mut runs: Vec<(String, Vec<usize>)> = Vec::new();
    for (at, spec) in specs.iter().enumerate() {
        match runs.last_mut() {
            Some((section, rows)) if *section == spec.section => rows.push(at),
            _ => runs.push((spec.section.clone(), vec![at])),
        }
    }
    // What a line is made of, by its settings' titles as words (two
    // sections alike are made of the same messages, never compared as
    // said); nothing for what a table cannot hold: a section without a
    // title, a list of records (its records are rows of their own), a
    // setting under a switch.
    let shape = |rows: &[usize]| -> Option<Vec<(&Words, SettingKind)>> {
        if specs[rows[0]].section_title.is_empty() {
            return None;
        }
        rows.iter()
            .map(|&at| {
                let spec = specs[at];
                (!matches!(spec.kind, SettingKind::Records | SettingKind::KeptChoice)
                    && spec.under.is_empty())
                .then_some((&spec.title, spec.kind))
            })
            .collect()
    };
    // Each run captioned by its section's words, said.
    let caption = |rows: &[usize]| (specs[rows[0]].section_title.say(), rows.to_vec());
    let mut blocks = Vec::new();
    let mut at = 0;
    while at < runs.len() {
        let first = shape(&runs[at].1);
        let mut end = at + 1;
        while first.is_some() && end < runs.len() && shape(&runs[end].1) == first {
            end += 1;
        }
        match first {
            Some(columns) if end - at >= 2 => blocks.push(Block::Table {
                columns: columns
                    .into_iter()
                    .map(|(title, kind)| (title.say(), kind))
                    .collect(),
                lines: runs[at..end]
                    .iter()
                    .map(|(_, rows)| caption(rows))
                    .collect(),
            }),
            _ => {
                let (title, rows) = caption(&runs[at].1);
                blocks.push(Block::Section { title, rows });
            }
        }
        at = end;
    }
    blocks
}

/// One of the dialog's own pages: the word `ui.settings` and a setting
/// name it by (`skwir_core::settings::page`), the namespace whose
/// settings it shows when they name no page, its title, glyph and
/// introduction, and the order of its sections. Every reading of a page
/// (by setting, by owner, by name, its title, glyph and words, the
/// sidebar's order) is `BUILTIN`'s.
pub(crate) struct Builtin {
    page: Page,
    name: &'static str,
    owner: Option<&'static str>,
    title: fn() -> Words,
    pub(crate) icon: &'static str,
    intro: fn() -> Words,
    /// Listed only while a setting is on it.
    when_used: bool,
    /// Its sections in the order they stand, before any it does not list.
    sections: &'static [Section],
}

impl Builtin {
    /// What its list and its header call it.
    pub(crate) fn title(&self) -> Words {
        (self.title)()
    }

    /// What it says under its title, the dialog listing `pages`: a page it
    /// names is one listed. The Exclusions page names the Index page,
    /// where the Secrets are said kept out of an index too, only while it
    /// is (a setting on it: an index's plugin on, ADR-150, 8).
    pub(crate) fn intro(&self, pages: &[Page]) -> Words {
        if self.page == Page::Exclusions && !pages.contains(&Page::Index) {
            return words!(
                settings_intro_exclusions_no_index = "The files and folders Skwir leaves out: of searches, tag counts and the timeline below the folder they look in, and of what agents, plugins from outside Skwir and models see. Skwir's own come in categories, each with its switch; tick or untick each, or add yours.",
                note = "What the Exclusions page of the settings window says under its title, where no index's page is listed."
            );
        }
        (self.intro)()
    }
}

/// The dialog's own pages, by subject, in the sidebar's order; plugins'
/// follow.
static BUILTIN: [Builtin; 16] = [
    Builtin {
        page: Page::General,
        name: page::GENERAL,
        owner: Some(CORE_OWNER),
        title: || {
            words!(
                settings_title_general = "General",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "sliders",
        intro: || {
            words!(
                settings_intro_general = "The language Skwir speaks, what it does at startup and with folders other programs open, with tabs, the split and the address, with what you drag and drop or delete, and while an operation runs. Changes apply as you make them.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: false,
        sections: &[
            section::LANGUAGE,
            section::STARTUP,
            section::TABS,
            section::SPLIT,
            section::ADDRESS,
            section::DRAG_AND_DROP,
            section::DELETING,
            section::ACTIVITY,
        ],
    },
    Builtin {
        page: Page::Appearance,
        name: page::APPEARANCE,
        owner: Some(UI_OWNER),
        title: || {
            words!(
                settings_title_appearance = "Appearance",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "appearance",
        intro: || {
            words!(
                settings_intro_appearance = "How Skwir looks.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: false,
        sections: &[],
    },
    Builtin {
        page: Page::Views,
        name: page::VIEWS,
        owner: None,
        title: || {
            words!(
                settings_title_views = "Folders and views",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "grid",
        intro: || {
            words!(
                settings_intro_views = "How a folder shows its files: their order, where hidden files go and how they look, how their sizes are counted, the grid, the list's columns, the thumbnails drawn for them, what its preview shows, and what Git says of them.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: true,
        sections: &[
            section::SORTING,
            section::HIDDEN,
            section::SIZES,
            section::GRID,
            section::LIST_COLUMNS,
            section::FOLDERS,
            section::THUMBNAILS,
            section::PREVIEWS,
            section::GIT,
        ],
    },
    Builtin {
        page: Page::Notes,
        name: page::NOTES,
        owner: Some(NOTES_OWNER),
        title: || {
            words!(
                settings_title_notes = "Tags and notes",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "tag",
        intro: || {
            words!(
                settings_intro_notes = "Tags, ratings and comments: how tags are offered, and the places they are kept in, so that the desktop, a Mac and other applications see them too. Every place is read, and what they hold is merged. Each is written as you choose: never; where the file already has notes there; there, and also where the file's volume keeps no attributes (one place is then started, the one its folder already uses first); or for every file edited.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: true,
        sections: &[section::TAGS],
    },
    Builtin {
        page: Page::Reading,
        name: page::READING,
        owner: Some(READING_OWNER),
        title: || {
            words!(
                settings_title_reading = "Reading",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "reading",
        intro: || {
            words!(
                settings_intro_reading = "How documents, books, comics, Markdown, text and code read in the preview, and which engine reads each of them.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: true,
        sections: &[
            section::PAGES,
            section::DOCUMENTS,
            section::BOOKS,
            section::TEXT,
            section::CODE,
            section::SPREADSHEETS,
        ],
    },
    Builtin {
        page: Page::Media,
        name: page::MEDIA,
        owner: None,
        title: || {
            words!(
                settings_title_media = "Pictures and media",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "play",
        intro: || {
            words!(
                settings_intro_media = "How pictures follow one another, how audio and video play, how 3D models are drawn and what maps are drawn on.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: true,
        sections: &[
            section::PICTURES,
            section::PLAYBACK,
            section::AUDIO,
            section::VIDEO,
            section::MODELS,
            section::MAPS,
        ],
    },
    Builtin {
        page: Page::Terminal,
        name: page::TERMINAL,
        owner: None,
        title: || {
            words!(
                settings_title_terminal = "Terminal",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "terminal",
        intro: || {
            words!(
                settings_intro_terminal =
                    "The terminal panel, and the shell that runs a command on the selection.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: true,
        sections: &[section::TERMINAL, section::COMMANDS],
    },
    Builtin {
        page: Page::Network,
        name: page::NETWORK,
        owner: None,
        title: || {
            words!(
                settings_title_network = "Network",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "network",
        intro: || {
            words!(
                settings_intro_network = "The servers of the sidebar's Network section, added, edited and removed here as from their menus, and where those added by their address are kept; then the tools that open an address.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: true,
        sections: &[section::SERVERS, section::OPENING_ADDRESSES],
    },
    Builtin {
        page: Page::Privacy,
        name: page::PRIVACY,
        owner: Some(PRIVACY_OWNER),
        title: || {
            words!(
                settings_title_privacy = "Privacy",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "lock",
        intro: || {
            words!(
                settings_intro_privacy = "What leaves this machine. An agent driving Skwir, and a plugin from outside Skwir, never see a private folder: not its names, not what its files hold. What each plugin may do is said on its line of the Plugins page.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: false,
        sections: &[],
    },
    Builtin {
        page: Page::Exclusions,
        name: page::EXCLUSIONS,
        owner: Some(skwir_core::exclusions::OWNER),
        title: || {
            words!(
                settings_title_exclusions = "Exclusions",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "folder",
        intro: || {
            words!(
                settings_intro_exclusions = "The files and folders Skwir leaves out: of searches, tag counts and the timeline below the folder they look in, and of what agents, plugins from outside Skwir and models see. Skwir's own come in categories, each with its switch; tick or untick each, or add yours. The indexes Skwir can tell keep your Secrets out too (Index).",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: false,
        sections: &[],
    },
    Builtin {
        page: Page::Index,
        name: page::INDEX,
        owner: None,
        title: || {
            words!(
                settings_title_index = "Index",
                note = "A page of the settings window, as its list and its header name it: the indexes searches ask."
            )
        },
        icon: "search",
        intro: || {
            words!(
                settings_intro_index_contents = "What makes searches fast: an index of names, which answers which files have a name, and an index of contents, which answers which files hold a word, each where it proves it is current. Where no index answers, a search looks through every folder.",
                note = "What a page of the settings window says under its title: the Index page, with skwird's index of names and Skwir's index of what files hold."
            )
        },
        // Listed while an index has settings here (skwird's plugin on, or
        // the index plugin).
        when_used: true,
        sections: &[section::NAMES_INDEX, section::CONTENTS_INDEX],
    },
    Builtin {
        page: Page::Ai,
        name: page::AI,
        owner: None,
        title: || {
            words!(
                settings_title_ai = "AI",
                note = "A page of the settings window, as its list and its header name it: the models plugins use on this computer (artificial intelligence)."
            )
        },
        icon: "sparkles",
        intro: || {
            words!(
                settings_intro_ai = "The models some plugins use: what each does, what it takes and where it is. A model is fetched only when you ask, and runs on this computer: what it reads stays here.",
                note = "What a page of the settings window says under its title: the AI page, listing the models plugins use (one finds files by meaning)."
            )
        },
        // Listed while a model is found or a plugin that uses one is on.
        when_used: true,
        sections: &[section::AI_MODELS],
    },
    Builtin {
        page: Page::Plugins,
        name: page::PLUGINS,
        owner: None,
        title: || {
            words!(
                settings_title_plugins = "Plugins",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "plugin",
        intro: || {
            words!(
                settings_intro_plugins = "Everything beyond the core is a plugin. Turning one off removes its commands, views and settings until it is turned on again.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: false,
        sections: &[],
    },
    Builtin {
        page: Page::CustomActions,
        name: page::CUSTOM_ACTIONS,
        owner: None,
        title: || {
            words!(
                settings_title_custom_actions = "Custom actions",
                note = "A page of the settings window, as its list and its header name it: the user's own programs, run from the menus."
            )
        },
        icon: "command",
        intro: || {
            words!(
                settings_intro_custom_actions = "Your own programs, run on what is chosen from its menu, the palette or a key, and the actions other file managers keep for you. Open With › Add Custom Action… starts one for what is selected.",
                note = "What a page of the settings window says under its title. Open With › Add Custom Action… is a menu's submenu and item, as the menu names them."
            )
        },
        // Listed while the custom actions' plugin is on.
        when_used: true,
        sections: &[],
    },
    Builtin {
        page: Page::Keyboard,
        name: page::KEYBOARD,
        owner: Some(skwir_core::keymap::OWNER),
        title: || {
            words!(
                settings_title_keyboard = "Keyboard",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "keyboard",
        intro: || {
            words!(
                settings_intro_keyboard = "Every action and its keys, grouped by where they work. Click a key to change it, or + to add one: yours replace Skwir's on the same keys there.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: false,
        sections: &[],
    },
    Builtin {
        page: Page::Changed,
        name: "changed",
        owner: None,
        title: || {
            words!(
                settings_title_changed = "Changed by you",
                note = "A page of the settings window, as its list and its header name it."
            )
        },
        icon: "revert",
        intro: || {
            words!(
                settings_intro_changed = "Every setting that differs from its default and every plugin turned on or off from how Skwir comes, each with its way back.",
                note = "What a page of the settings window says under its title."
            )
        },
        when_used: false,
        sections: &[],
    },
];

impl Page {
    /// The page a setting is shown on: the one it names, else its owner's.
    pub fn of_spec(spec: &SettingSpec) -> Page {
        BUILTIN
            .iter()
            .find(|b| !spec.page.is_empty() && b.name == spec.page)
            .map_or_else(|| Page::of_owner(spec.owner()), |b| b.page.clone())
    }

    /// The page of a namespace's settings that name none: one of the
    /// dialog's own (`core` is General), else the plugin's.
    pub fn of_owner(owner: &str) -> Page {
        BUILTIN
            .iter()
            .find(|b| b.owner == Some(owner))
            .map_or_else(|| Page::Plugin(owner.to_owned()), |b| b.page.clone())
    }

    /// A page by its word, or by the namespace it shows (`core` is
    /// General), else the plugin of that id.
    fn parse(name: &str) -> Page {
        BUILTIN
            .iter()
            .find(|b| b.name == name || b.owner == Some(name))
            .map_or_else(|| Page::Plugin(name.to_owned()), |b| b.page.clone())
    }

    /// The dialog's own page this is; `None` for a plugin's.
    pub(crate) fn builtin(&self) -> Option<&'static Builtin> {
        BUILTIN.iter().find(|b| &b.page == self)
    }

    /// The word it is named by: one of the dialog's, else its plugin's id.
    pub(crate) fn word(&self) -> String {
        match self {
            Page::Plugin(id) => id.clone(),
            page => page
                .builtin()
                .map_or_else(String::new, |b| b.name.to_owned()),
        }
    }
}

/// What the page a setting is shown on is called: one of the dialog's
/// own, else its plugin's title, else its namespace.
pub(crate) fn page_title_of(spec: &SettingSpec, plugins: &[PluginInfo]) -> String {
    match Page::of_spec(spec) {
        Page::Plugin(id) => plugins
            .iter()
            .find(|plugin| plugin.id == id)
            .map_or(id, |plugin| plugin.title.say()),
        page => page
            .builtin()
            .map_or_else(|| spec.owner().to_owned(), |b| b.title().say()),
    }
}

pub enum SettingsEvent {
    Close,
    /// A web page a page's button opens (the Index page's Get skwird), as
    /// About's Website does: by the desktop, the dialog staying open.
    OpenAddress(String),
    /// A menu the dialog asks the window to open over it (a Exclusions page
    /// row's): the shared context menu, which the shell draws
    /// (`Shell::open_settings_menu`).
    Menu(SettingsMenu),
}

/// A menu the dialog asks for: its items (each runs a `ui.settings_*`
/// command), where the pointer pressed (`None` from the keyboard: it hangs
/// from `row`, the row it is about, else from `area`, the list, both
/// drawn by the dialog), and what the dialog keeps a weak hold of to know
/// it is still open.
#[derive(Clone)]
pub struct SettingsMenu {
    pub items: Vec<skwir_core::registry::MenuItem>,
    pub at: Option<gpui::Point<gpui::Pixels>>,
    pub row: PopoverAnchor,
    pub area: PopoverAnchor,
    pub held: std::rc::Rc<()>,
}

pub(crate) struct Row {
    pub spec: SettingSpec,
    /// What the control shows: the live value, or an optimistic one whose
    /// save is queued or in flight.
    pub value: String,
    /// Present for kinds edited as text.
    pub input: Option<Entity<TextInput>>,
    pub anchor: PopoverAnchor,
    /// Whether a list Skwir starts filled is changed, for the text it was
    /// asked of: a list is parsed once for each text it has, never each
    /// frame.
    records_changed: std::cell::RefCell<Option<(String, bool)>>,
    _subscriptions: Vec<Subscription>,
}

impl Row {
    pub fn default_text(&self) -> String {
        SettingSpec::format_value(&self.spec.default)
    }

    /// A preference changed from its default. A list of records built
    /// from nothing is data the user built: no Revert, and Reset all leaves
    /// it alone; one Skwir starts filled is changed by its records, never
    /// by their ids (`SettingSpec::records_changed`).
    pub fn modified(&self) -> bool {
        // Its owner's, not a preference of Skwir's: never changed by you.
        if self.spec.kind == SettingKind::KeptChoice {
            return false;
        }
        if self.spec.kind != SettingKind::Records {
            return self.value != self.default_text();
        }
        if self.spec.default.as_array().is_none_or(Vec::is_empty) {
            return false;
        }
        let mut asked = self.records_changed.borrow_mut();
        if let Some((text, changed)) = asked.as_ref()
            && *text == self.value
        {
            return *changed;
        }
        let changed = self.spec.records_changed(
            &serde_json::from_str::<toml::Value>(&self.value)
                .unwrap_or_else(|_| toml::Value::Array(Vec::new())),
        );
        *asked = Some((self.value.clone(), changed));
        changed
    }

    pub fn page(&self) -> Page {
        Page::of_spec(&self.spec)
    }
}

/// One keyboard stop of the current frame, in traversal order.
pub(crate) struct Stop {
    pub focus: FocusHandle,
    /// Child index inside the scrolling page, to bring it into view.
    pub item: Option<usize>,
    /// The setting a left/right adjustment applies to.
    pub key: Option<String>,
}

/// A long dropdown open (`settings_view::narrows`: more than
/// `settings_view::FILTERED` choices, the icon themes, bat's themes, and
/// every font's): a field above its list keeps the choices holding what is
/// typed, and only the rows on screen are drawn.
pub(crate) struct Narrowed {
    pub(crate) key: String,
    pub(crate) field: Entity<TextInput>,
    /// The choices as the spec had them when opened or last listed:
    /// stored value and label.
    pub(crate) choices: std::rc::Rc<[(String, String)]>,
    /// Which of `choices` the field keeps, in their order.
    pub(crate) kept: Vec<usize>,
    /// The one of `kept` Enter takes, and the one a font's specimen shows:
    /// moved by the keys and by the pointer.
    pub(crate) highlighted: usize,
    pub(crate) scroll: gpui::UniformListScrollHandle,
    /// Where its values look like something (`SettingConstraints::swatches`),
    /// the app told when the one highlighted is shown (`preview_highlight`).
    previews: Option<std::sync::Weak<App>>,
    _typed: Subscription,
}

impl Drop for Narrowed {
    /// Closed, taken or not: its highlight goes (one taken is shown, while
    /// its save waits, as `Pending`).
    fn drop(&mut self) {
        if let Some(app) = &self.previews
            && preview_highlight(&self.key, None)
            && let Some(app) = app.upgrade()
        {
            app.wake();
        }
    }
}

/// A slider's knob held by the pointer (`controls::slider`): the value it
/// stands at, worn as if chosen while it moves (`preview_highlight`, as an
/// open list's row is), saved once let go (`SettingsView::slide`).
pub(crate) struct Sliding {
    pub(crate) key: String,
    pub(crate) value: i64,
    app: std::sync::Weak<App>,
}

impl Sliding {
    /// Stand at `value`, worn at once by an owner that wears what is
    /// previewed (the window's opacity); others wait for the release.
    fn stand(&mut self, value: i64) {
        self.value = value;
        if preview_highlight(&self.key, Some(&value.to_string()))
            && let Some(app) = self.app.upgrade()
        {
            app.wake();
        }
    }
}

impl Drop for Sliding {
    /// Let go, or the dialog closed while held: what holds is shown again
    /// (a value let go is, as `Pending`, until its save ends).
    fn drop(&mut self) {
        if preview_highlight(&self.key, None)
            && let Some(app) = self.app.upgrade()
        {
            app.wake();
        }
    }
}

/// The value of a slider of `spec` at `at` along it (0 to 1): its step
/// nearest, in its range.
pub(crate) fn slider_value(spec: &SettingSpec, at: f32) -> i64 {
    let (min, max) = spec.constraints.integer_range.unwrap_or((0, 0));
    let step = spec.constraints.step.max(1);
    let stops = (max - min) / step;
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // a short range
    let nearest = (f64::from(at.clamp(0., 1.)) * stops as f64).round() as i64;
    (min + nearest * step).clamp(min, max)
}

/// Where `value` stands along a slider of `spec`, from 0 to 1.
pub(crate) fn slider_at(spec: &SettingSpec, value: i64) -> f32 {
    let (min, max) = spec.constraints.integer_range.unwrap_or((0, 0));
    if max <= min {
        return 0.;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // a short range
    let at = ((value.clamp(min, max) - min) as f64 / (max - min) as f64) as f32;
    at
}

/// The steps a slider of `spec` moves by on Page Up and Page Down: a
/// tenth of its range, at least two.
fn slider_page(spec: &SettingSpec) -> i64 {
    let (min, max) = spec.constraints.integer_range.unwrap_or((0, 0));
    let stops = (max - min) / spec.constraints.step.max(1);
    ((stops + 5) / 10).max(2)
}

impl Narrowed {
    /// Show the choice highlighted as if it were chosen, where its values
    /// look like something; the window wears it while the list is open.
    pub(crate) fn show_highlighted(&self) {
        let Some(app) = &self.previews else { return };
        if preview_highlight(&self.key, self.highlighted_value())
            && let Some(app) = app.upgrade()
        {
            app.wake();
        }
    }

    /// Whether its values look like something, and are worn as highlighted.
    pub(crate) fn previews(&self) -> bool {
        self.previews.is_some()
    }

    /// The choices of `spec`, as stored values and labels said.
    pub(crate) fn choices_of(spec: &SettingSpec) -> std::rc::Rc<[(String, String)]> {
        spec.constraints
            .choices
            .iter()
            .map(|value| (value.clone(), spec.choice_shown(value).say()))
            .collect()
    }

    /// Keep the choices whose label holds every word of `query`, case
    /// ignored, the one highlighted staying highlighted while kept.
    pub(crate) fn narrow(&mut self, query: &str) {
        let was = self.highlighted_value().map(str::to_owned);
        self.narrow_keeping(query, was.as_deref());
    }

    /// The choices declared again (the fonts, once listed), narrowed by
    /// `query`: the one highlighted stays, found by its value, never by
    /// its place in the list before.
    pub(crate) fn relist(&mut self, choices: std::rc::Rc<[(String, String)]>, query: &str) {
        let was = self.highlighted_value().map(str::to_owned);
        self.choices = choices;
        self.narrow_keeping(query, was.as_deref());
    }

    /// `narrow`, highlighting the choice of value `was` while kept.
    fn narrow_keeping(&mut self, query: &str, was: Option<&str>) {
        // Found as the dialog finds everything (`collate::Words`).
        let words = skwir_core::collate::Words::new(query);
        self.kept = self
            .choices
            .iter()
            .enumerate()
            .filter(|(_, (_, label))| words.found_in(&[label]))
            .map(|(at, _)| at)
            .collect();
        self.highlighted = was
            .and_then(|was| self.kept.iter().position(|at| self.choices[*at].0 == was))
            .unwrap_or(0);
        self.scroll
            .scroll_to_item(self.highlighted, gpui::ScrollStrategy::Nearest);
    }

    /// The stored value highlighted.
    pub(crate) fn highlighted_value(&self) -> Option<&str> {
        let at = *self.kept.get(self.highlighted)?;
        Some(self.choices[at].0.as_str())
    }
}

// Flags of independent parts of the dialog (a screen reader listening…),
// not the states of one machine.
#[allow(clippy::struct_excessive_bools)]
pub struct SettingsView {
    pub(crate) app: Arc<App>,
    /// The Keyboard page: the keymap as it lists it, and what it edits.
    pub(crate) keys: crate::settings_keys_view::KeysPage,
    /// The Exclusions page: the exclusions as it lists them, and what it
    /// edits (`settings_exclusions_view`).
    pub(crate) exclusions: crate::settings_exclusions_view::ExclusionsPage,
    pub(crate) page: Page,
    pub(crate) search: Entity<TextInput>,
    /// The Plugins page's filter (`settings_view::plugin_found`).
    pub(crate) plugins_filter: Entity<TextInput>,
    pub(crate) rows: Vec<Row>,
    pub(crate) plugins: Vec<PluginInfo>,
    /// `None` until the first probe finishes.
    pub(crate) requirements: Option<Vec<RequirementStatus>>,
    /// The requirements found, by plugin and name: what a setting's
    /// Automatic tries is looked up in it (`SettingSpec::with_found`).
    pub(crate) found: std::collections::HashSet<(String, String)>,
    probe: Arc<Mutex<Option<Vec<RequirementStatus>>>>,
    pub(crate) root: FocusHandle,
    /// Whether assistive technology listens this frame: a setting's
    /// title names its control only then.
    pub(crate) a11y: bool,
    pub(crate) nav: FocusHandle,
    handles: HashMap<String, FocusHandle>,
    pub(crate) stops: Vec<Stop>,
    /// Child index of each setting row in the current frame.
    pub(crate) row_items: BTreeMap<String, usize>,
    pub(crate) scroll: gpui::ScrollHandle,
    /// Why a change of each key was refused, said where it is drawn.
    pub(crate) errors: BTreeMap<String, Words>,
    queue: BTreeMap<String, String>,
    inflight: Option<(u64, BTreeMap<String, String>)>,
    pub(crate) saved_flash: bool,
    flash_generation: u64,
    settings_revision: u64,
    plugins_revision: u64,
    /// Moved whenever `rows` are built again or `plugins` listed again:
    /// what is kept of them (`search_found`) is kept for it.
    pub(crate) listed: u64,
    /// What the search found, kept for what it was found for
    /// (`settings_view::SearchFound`), never found again each frame.
    pub(crate) search_found: crate::settings_view::SearchFound,
    /// The records each setting's owner keeps elsewhere (`RecordSource`),
    /// as last listed, by key: the owner's revision and the words'
    /// (`words::revision`) listed at, and the records' JSON, their words
    /// said (`settings_records::said_answer`).
    pub(crate) sourced: HashMap<String, ((u64, u64), String)>,
    /// What the AI page's lists but the window's own stood at when the
    /// models were last read (`settings_packs::others_at`): read again as
    /// it moves, a plugin's list moving what the window's leaves out.
    models_seen: Option<u64>,
    /// What each owner said of its list beside its records, by key: its
    /// groups and a note under it (`settings_records::Shape`).
    pub(crate) sourced_shapes: HashMap<String, crate::settings_records::Shape>,
    /// The settings file cannot be written (Home Manager's link): read
    /// when the dialog opens and at each wake, never while drawing.
    pub(crate) read_only: bool,
    /// Plugins whose toggle was requested and has not been observed yet.
    pub(crate) toggling: BTreeMap<String, bool>,
    /// Groups whose switch was requested and has not been observed yet.
    pub(crate) group_toggling: BTreeMap<skwir_core::plugin::Group, bool>,
    /// The Plugins page's headings unfolded (`None`: the plugins from
    /// outside skwir): every one folded as the dialog opens (ADR-153, 7).
    pub(crate) plugins_unfolded: std::collections::BTreeSet<Option<skwir_core::plugin::Group>>,
    pub(crate) reset_armed: bool,
    /// The record whose Remove was clicked once where it asks first (a
    /// model's: `settings_records`), by its list's key and its id: a second
    /// click removes it.
    pub(crate) remove_armed: Option<(String, String)>,
    /// The dropdown open: a setting's, by its key, or the page menu
    /// (`settings_view::PAGES_MENU`).
    pub(crate) dropdown: Option<String>,
    /// Where the page menu hangs: under the page's title, in a dialog too
    /// narrow to list its pages (`settings_view::lists_pages`).
    pub(crate) pages_anchor: PopoverAnchor,
    /// The page menu's list, which scrolls in the height it is given, and
    /// whether the page shown is to be brought into it as it is next
    /// drawn: the menu opened, or the keys moved to another page.
    pub(crate) pages_scroll: gpui::ScrollHandle,
    pub(crate) reveal_page: std::cell::Cell<bool>,
    /// The dropdown open, when it is a long one.
    pub(crate) narrowed: Option<Narrowed>,
    /// A slider's knob held by the pointer: the value under it, worn
    /// until it is let go (`Sliding`).
    pub(crate) sliding: Option<Sliding>,
    /// Setting to point out after `ui.settings {key}`.
    pub(crate) highlight: Option<String>,
    /// The pages unfolded to show all their settings, by their words
    /// (`UNFOLDED_KEY`); a page without essentials is never folded.
    pub(crate) unfolded: std::collections::BTreeSet<String>,
    /// What the page reached shows whether folded or not, until another is
    /// reached: the settings that differed from their defaults when it was
    /// (and the one a link pointed at), the plugins switched from their
    /// own. Restoring one moves nothing.
    pub(crate) revealed: std::collections::BTreeSet<String>,
    pub(crate) revealed_plugins: std::collections::BTreeSet<String>,
    /// The settings that warned of something since the page shown was
    /// reached (`settings_view::Warned`).
    pub(crate) warned: crate::settings_view::Warned,
    scroll_to: Option<String>,
    /// The record edited, per records setting (`settings_records`).
    pub(crate) drafts: BTreeMap<String, crate::settings_records::Draft>,
    /// The focus handles of each record's buttons this frame, with the
    /// setting and the record's id: what Alt+Up and Alt+Down move.
    pub(crate) record_stops: Vec<(FocusHandle, String, String)>,
    /// Each record's own choice this frame (a language's grammar): its
    /// focus, and what choosing runs with the values in order, enabled
    /// ones, the one held marked: what Left and Right step through.
    pub(crate) record_picks: Vec<crate::settings_records::Pick>,
    /// The choices asked of the owners keeping them and not answered yet:
    /// by setting and record, the owner's revision listed when asked
    /// (`settings_records::Pick`). Nothing more is asked of one until its
    /// owner answers.
    pub(crate) picks_asked: HashMap<(String, String), u64>,
    /// The record whose choice is open, by setting and id.
    pub(crate) record_open: Option<(String, String)>,
    /// A long list's filter, by setting (`settings_records::FOLD`).
    pub(crate) record_filters: BTreeMap<String, Entity<TextInput>>,
    /// The long lists shown whole.
    pub(crate) records_unfolded: std::collections::BTreeSet<String>,
    /// Each records setting's list as last parsed, with the text it was
    /// parsed from (`SettingsView::parsed_records`).
    pub(crate) parsed_records: std::cell::RefCell<
        HashMap<String, (String, std::rc::Rc<Vec<crate::settings_records::Record>>)>,
    >,
    /// What the dialog subscribed to once open (a list's filter).
    kept: Vec<Subscription>,
    /// What keyring jobs came back with, for `sync`; kept without it once
    /// the dialog is closed.
    pub(crate) keyring: crate::settings_records::KeyringDones,
    /// What records' forms came back with, from the threads waiting for
    /// them (`settings_records::FormDone`).
    pub(crate) record_forms: Arc<Mutex<Vec<crate::settings_records::FormDone>>>,
    /// The context menu's submenus a list's rows name, read once for each
    /// revision of the menus (`settings_records::SubmenusNamed`).
    pub(crate) submenus_named: Option<crate::settings_records::SubmenusNamed>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SettingsEvent> for SettingsView {}

impl Drop for SettingsView {
    /// Closed: a value taken from a list and still in the queue is never
    /// sent, so what holds is worn again. One sent is worn until its save
    /// ends (`previewed` asks the settings), the dialog gone or not.
    fn drop(&mut self) {
        if preview_unqueued() {
            self.app.wake();
        }
    }
}

impl SettingsView {
    /// Keep `subscription` while the dialog lives (a list's filter).
    pub(crate) fn keep_subscription(&mut self, subscription: Subscription) {
        self.kept.push(subscription);
    }
}

impl SettingsView {
    pub fn new(
        app: Arc<App>,
        bound: Arc<Vec<Bound>>,
        target: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            TextInput::new(
                words!(
                    settings_search = "Search settings",
                    note = "What the settings window's search field shows while empty."
                ),
                cx,
            )
        });
        let keys = crate::settings_keys_view::KeysPage::new(bound, cx);
        let filter = keys.filter.clone();
        let exclusions = crate::settings_exclusions_view::ExclusionsPage::new(cx);
        let exclusions_filter = exclusions.filter.clone();
        let plugins_filter = cx.new(|cx| {
            let mut input = TextInput::new(
                words!(
                    settings_plugins_filter = "Filter by name or what it does",
                    note = "What the Plugins page's filter shows while empty."
                ),
                cx,
            );
            input.set_label(words!(
                settings_plugins_filter_label = "Filter plugins",
                note = "The Plugins page's filter, as a screen reader names it."
            ));
            input
        });
        let subscriptions = vec![
            cx.subscribe_in(
                &search,
                window,
                |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Changed => {
                        this.scroll.set_offset(gpui::Point::default());
                        cx.notify();
                    }
                    InputEvent::Cancel => Self::cancel_filter(input, cx),
                    InputEvent::Submit => this.step_focus(1, window, cx),
                },
            ),
            // The Keyboard page's filter: Escape empties it, then closes;
            // Enter goes to the list it narrowed.
            cx.subscribe_in(
                &filter,
                window,
                |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Changed => {
                        this.keys.list.scroll_to_item(0, gpui::ScrollStrategy::Top);
                        cx.notify();
                    }
                    InputEvent::Cancel => Self::cancel_filter(input, cx),
                    InputEvent::Submit => {
                        window.focus(&this.keys.focus, cx);
                        this.keys_key("first", window, cx);
                    }
                },
            ),
            // The Exclusions page's filter, as the Keyboard page's.
            cx.subscribe_in(
                &exclusions_filter,
                window,
                |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Changed => {
                        this.exclusions
                            .list
                            .scroll_to_item(0, gpui::ScrollStrategy::Top);
                        cx.notify();
                    }
                    InputEvent::Cancel => Self::cancel_filter(input, cx),
                    InputEvent::Submit => {
                        window.focus(&this.exclusions.focus, cx);
                        this.exclusions_key("first", window, cx);
                    }
                },
            ),
            // The Plugins page's filter, as the others; Enter goes to the
            // first plugin it kept.
            cx.subscribe_in(
                &plugins_filter,
                window,
                |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Changed => {
                        this.scroll.set_offset(gpui::Point::default());
                        cx.notify();
                    }
                    InputEvent::Cancel => Self::cancel_filter(input, cx),
                    InputEvent::Submit => this.step_focus(1, window, cx),
                },
            ),
        ];
        let app_unfolded = app
            .settings
            .get::<Vec<String>>(UNFOLDED_KEY)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let keyring = crate::settings_records::KeyringDones::new(&app);
        let mut view = SettingsView {
            plugins: app.plugins.list(),
            settings_revision: app.settings.revision(),
            plugins_revision: app.plugins.revision(),
            listed: 0,
            search_found: crate::settings_view::SearchFound::default(),
            sourced: HashMap::new(),
            models_seen: None,
            sourced_shapes: HashMap::new(),
            read_only: app.settings.read_only(),
            keys,
            exclusions,
            app,
            page: Page::General,
            search,
            plugins_filter,
            rows: Vec::new(),
            requirements: None,
            found: std::collections::HashSet::new(),
            probe: Arc::new(Mutex::new(None)),
            drafts: BTreeMap::new(),
            record_stops: Vec::new(),
            record_picks: Vec::new(),
            picks_asked: HashMap::new(),
            record_open: None,
            record_filters: BTreeMap::new(),
            records_unfolded: std::collections::BTreeSet::new(),
            parsed_records: std::cell::RefCell::default(),
            kept: Vec::new(),
            keyring,
            record_forms: Arc::default(),
            submenus_named: None,
            root: cx.focus_handle(),
            a11y: false,
            nav: cx.focus_handle(),
            handles: HashMap::new(),
            stops: Vec::new(),
            row_items: BTreeMap::new(),
            scroll: gpui::ScrollHandle::new(),
            errors: BTreeMap::new(),
            queue: BTreeMap::new(),
            inflight: None,
            saved_flash: false,
            flash_generation: 0,
            toggling: BTreeMap::new(),
            group_toggling: BTreeMap::new(),
            plugins_unfolded: std::collections::BTreeSet::new(),
            reset_armed: false,
            remove_armed: None,
            dropdown: None,
            pages_anchor: PopoverAnchor::default(),
            pages_scroll: gpui::ScrollHandle::new(),
            reveal_page: std::cell::Cell::new(false),
            narrowed: None,
            sliding: None,
            highlight: None,
            unfolded: app_unfolded,
            revealed: std::collections::BTreeSet::new(),
            revealed_plugins: std::collections::BTreeSet::new(),
            warned: crate::settings_view::Warned::default(),
            scroll_to: None,
            _subscriptions: subscriptions,
        };
        view.rebuild(window, cx);
        view.reveal();
        view.read_keys();
        view.read_exclusions();
        view.probe_requirements();
        list_icon_themes(&view.app);
        list_code_themes(&view.app);
        list_fonts(&view.app, cx.text_system().clone());
        crate::settings_packs::look(&view.app);
        window.focus(&view.nav, cx);
        view.open_target(target, window, cx);
        view
    }

    /// A stable focus handle for a control that has no state of its own.
    pub(crate) fn handle(&mut self, id: &str, cx: &mut Context<Self>) -> FocusHandle {
        if let Some(handle) = self.handles.get(id) {
            return handle.clone();
        }
        let handle = cx.focus_handle();
        self.handles.insert(id.to_owned(), handle.clone());
        handle
    }

    pub(crate) fn query(&self, cx: &gpui::App) -> String {
        self.search.read(cx).text().trim().to_lowercase()
    }

    pub(crate) fn plugin_title(&self, id: &str) -> String {
        self.plugins
            .iter()
            .find(|plugin| plugin.id == id)
            .map_or_else(|| id.to_owned(), |plugin| plugin.title.say())
    }

    pub(crate) fn page_title(&self, page: &Page) -> String {
        match (page.builtin(), page) {
            (Some(builtin), _) => builtin.title().say(),
            (None, Page::Plugin(id)) => self.plugin_title(id),
            (None, _) => String::new(),
        }
    }

    /// Sidebar entries: the fixed pages, then every plugin that has settings.
    pub(crate) fn pages(&self) -> Vec<Page> {
        let mut pages: Vec<Page> = BUILTIN
            .iter()
            .filter(|b| !b.when_used || self.rows.iter().any(|row| row.page() == b.page))
            .map(|b| b.page.clone())
            .collect();
        let mut owners: Vec<Page> = self
            .rows
            .iter()
            .map(Row::page)
            .filter(|page| matches!(page, Page::Plugin(_)))
            .collect();
        owners.dedup();
        // By their titles as names are ordered (`collate`): « Édition »
        // among the E's.
        owners.sort_by_cached_key(|page| {
            skwir_core::collate::sort_key(std::ffi::OsStr::new(&self.page_title(page)))
        });
        pages.extend(owners);
        pages
    }

    // ------------------------------------------------------------ live state

    fn live(&self, spec: &SettingSpec) -> String {
        if spec.kept_source().is_some() {
            // Not listed yet: no records, no choice.
            let none = if spec.kind == SettingKind::KeptChoice {
                "{}"
            } else {
                "[]"
            };
            return self
                .sourced
                .get(&spec.key)
                .map_or_else(|| none.to_owned(), |(_, answer)| answer.clone());
        }
        self.app
            .settings
            .text(&spec.key)
            .unwrap_or_else(|| SettingSpec::format_value(&spec.default))
    }

    /// List again what owners keep elsewhere and say changed since
    /// (`RecordSource`, `ChoiceSource`), their commands answering from
    /// memory, and all of it once the window speaks another language
    /// (their words are data, said here): whether any did.
    fn list_sourced(&mut self) -> bool {
        let mut changed = false;
        let said_at = words::revision();
        let sources: Vec<(String, String, u64, bool)> = self
            .rows
            .iter()
            .filter_map(|row| {
                let (list, revision) = row.spec.kept_source()?;
                let choice = row.spec.kind == SettingKind::KeptChoice;
                Some((row.spec.key.clone(), list.to_owned(), revision, choice))
            })
            .collect();
        for (key, list, revision, choice) in sources {
            if self
                .sourced
                .get(&key)
                .is_some_and(|(at, _)| *at == (revision, said_at))
            {
                continue;
            }
            let none = if choice { "{}" } else { "[]" };
            let records = match self.app.dispatch(&Invocation::new(list.as_str())) {
                // A choice is the whole answer, records its list.
                Ok(Outcome::Value(value)) if choice => {
                    if value.is_object() {
                        crate::settings_records::said_answer(value).to_string()
                    } else {
                        none.to_owned()
                    }
                }
                Ok(Outcome::Value(value)) => {
                    let mut said = crate::settings_records::said_answer(value);
                    self.sourced_shapes
                        .insert(key.clone(), crate::settings_records::Shape::of(&said));
                    said.get_mut("records")
                        .filter(|records| records.is_array())
                        .map_or_else(|| none.to_owned(), |records| records.take().to_string())
                }
                Ok(_) => none.to_owned(),
                Err(error) => {
                    tracing::debug!(key, "what its owner keeps is not listed: {error:#}");
                    none.to_owned()
                }
            };
            if let Some(row) = self.rows.iter_mut().find(|row| row.spec.key == key) {
                row.value.clone_from(&records);
            }
            // A Remove clicked once is let go of where its record, listed
            // anew, no longer asks first (removed, being removed): fetched
            // again later, its line asks from the start.
            if self.remove_armed.as_ref().is_some_and(|(at, id)| {
                *at == key && !crate::settings_records::still_asks(&records, id)
            }) {
                self.remove_armed = None;
            }
            self.sourced.insert(key, ((revision, said_at), records));
            changed = true;
        }
        changed
    }

    /// The models read again where a list of the AI page other than the
    /// window's own moved, came or went: a fetch ended, a pack removed, a
    /// plugin turned on or off.
    fn follow_models(&mut self) {
        let now = crate::settings_packs::others_at(self.rows.iter().map(|row| &row.spec));
        if now != self.models_seen {
            self.models_seen = now;
            crate::settings_packs::look(&self.app);
        }
    }

    pub(crate) fn pending(&self, key: &str) -> bool {
        self.queue.contains_key(key)
            || self
                .inflight
                .as_ref()
                .is_some_and(|(_, changes)| changes.contains_key(key))
    }

    /// Reconcile rows with the schema: plugins declare and withdraw settings
    /// as they are toggled, and another surface may have changed a value.
    fn rebuild(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.listed += 1;
        let mut previous: HashMap<String, Row> = std::mem::take(&mut self.rows)
            .into_iter()
            .map(|row| (row.spec.key.clone(), row))
            .collect();
        let mut specs: Vec<SettingSpec> = self
            .app
            .settings
            .schema()
            .into_iter()
            .filter(SettingSpec::editable)
            .collect();
        page_order(&mut specs);
        for spec in specs {
            let live = self.live(&spec);
            let row = match previous.remove(&spec.key) {
                Some(mut row) if row.spec.kind == spec.kind => {
                    // Its field named as its title, which an owner's
                    // declaring again may have changed.
                    if let Some(input) = &row.input {
                        input.update(cx, |input, _| input.set_label(spec.title.clone()));
                    }
                    if !self.pending(&spec.key) {
                        row.value.clone_from(&live);
                        if let Some(input) = &row.input
                            && !input.read(cx).is_focused(window)
                        {
                            input.update(cx, |input, cx| input.set_text(live.clone(), cx));
                        }
                    }
                    row.spec = spec;
                    row
                }
                _ => self.new_row(spec, live, window, cx),
            };
            self.rows.push(row);
        }
        // The settings that warn now, kept among those that warned since
        // the page shown was reached.
        self.warned.note(self.rows.iter().map(|row| &row.spec));
        // A Remove clicked once is let go of with its list's row (its
        // owner turned off).
        if self
            .remove_armed
            .as_ref()
            .is_some_and(|(at, _)| !self.rows.iter().any(|row| row.spec.key == *at))
        {
            self.remove_armed = None;
        }
        // A setting its page draws is no row: its error stays with it.
        let settings = &self.app.settings;
        self.errors.retain(|key, _| {
            self.rows.iter().any(|row| &row.spec.key == key)
                || settings.spec(key).is_some_and(|spec| spec.page_drawn)
        });
    }

    fn new_row(
        &self,
        spec: SettingSpec,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Row {
        let textual = matches!(
            spec.kind,
            SettingKind::Integer
                | SettingKind::Number
                | SettingKind::Text
                | SettingKind::Path
                | SettingKind::Command
        );
        let mut subscriptions = Vec::new();
        let input = textual.then(|| {
            let placeholder = if spec.kind == SettingKind::Path {
                words!(
                    settings_path_not_set = "Not set",
                    note = "What a setting's path field shows while empty."
                )
            } else {
                Words::default()
            };
            let input = cx.new(|cx| TextInput::new(placeholder, cx));
            input.update(cx, |input, cx| {
                input.set_text(value.clone(), cx);
                input.set_label(spec.title.clone());
            });
            let key = spec.key.clone();
            subscriptions.push(cx.subscribe_in(
                &input,
                window,
                move |this, input, event: &InputEvent, _, cx| match event {
                    InputEvent::Changed => {
                        this.errors.remove(&key);
                        this.highlight = None;
                        cx.notify();
                    }
                    InputEvent::Submit => this.commit(&key, cx),
                    InputEvent::Cancel => {
                        let shown = this.row(&key).map(|row| row.value.clone());
                        if shown.as_deref() == Some(input.read(cx).text()) {
                            cx.emit(SettingsEvent::Close);
                        } else if let Some(shown) = shown {
                            input.update(cx, |input, cx| input.set_text(shown, cx));
                            this.errors.remove(&key);
                            cx.notify();
                        }
                    }
                },
            ));
            let key = spec.key.clone();
            subscriptions.push(TextInput::on_left(
                &input,
                window,
                cx,
                move |this, _, cx| {
                    this.commit(&key, cx);
                },
            ));
            input
        });
        Row {
            spec,
            value,
            input,
            anchor: PopoverAnchor::default(),
            records_changed: std::cell::RefCell::default(),
            _subscriptions: subscriptions,
        }
    }

    pub(crate) fn row(&self, key: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row.spec.key == key)
    }

    /// Called by the host whenever the core woke the UI.
    pub fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut changed = false;
        if let Some(id) = self.inflight.as_ref().map(|(id, _)| *id) {
            let (current, state) = self.app.settings.save_status();
            // The core keeps the latest save only, and ids only grow: another
            // id means ours ended and another surface saved since. How ours
            // went is unknown; the live values below say what holds.
            let ended = current != id || state != SaveState::Saving;
            if ended {
                let (_, sent) = self.inflight.take().expect("checked above");
                // A palette taken from its list is shown as saved now.
                if preview_saved(|key| sent.contains_key(key)) {
                    self.app.wake();
                }
                match state {
                    _ if current != id => {}
                    SaveState::Failed(error) => {
                        for key in sent.keys() {
                            self.errors.insert(key.clone(), error.clone());
                        }
                        self.saved_flash = false;
                    }
                    _ => self.flash(cx),
                }
                // Values of a failed save fall back to the live ones.
                self.settings_revision = u64::MAX;
                changed = true;
            }
        }
        let read_only = self.app.settings.read_only();
        if read_only != self.read_only {
            self.read_only = read_only;
            changed = true;
        }
        let (settings, plugins) = (self.app.settings.revision(), self.app.plugins.revision());
        if plugins != self.plugins_revision {
            self.plugins_revision = plugins;
            crate::remembered::follow(&self.app);
            self.plugins = self.app.plugins.list();
            self.listed += 1;
            let plugins = &self.plugins;
            self.toggling.retain(|id, wanted| {
                plugins
                    .iter()
                    .any(|plugin| plugin.id == id && plugin.ticked != *wanted)
            });
            self.group_toggling.retain(|group, wanted| {
                plugins
                    .iter()
                    .any(|plugin| plugin.group == Some(*group) && plugin.group_enabled != *wanted)
            });
            changed = true;
        }
        if settings != self.settings_revision {
            self.settings_revision = settings;
            // A password remembered or forgotten elsewhere, a plugin
            // turned off: the list of those kept asks again.
            crate::remembered::follow(&self.app);
            self.rebuild(window, cx);
            self.relist_choices(cx);
            self.read_exclusions();
            changed = true;
        }
        changed |= self.exclusions_sync();
        self.follow_models();
        changed |= self.list_sourced();
        if let Some(found) = self.probe.lock().ok().and_then(|mut slot| slot.take()) {
            self.found = found
                .iter()
                .filter(|status| status.found)
                .map(|status| (status.plugin.to_owned(), status.name.clone()))
                .collect();
            self.requirements = Some(found);
            changed = true;
        }
        changed |= self.drain_keyring(cx);
        changed |= self.drain_record_forms(cx);
        self.flush(cx);
        if changed {
            cx.notify();
        }
    }

    fn flash(&mut self, cx: &mut Context<Self>) {
        self.saved_flash = true;
        self.flash_generation += 1;
        let generation = self.flash_generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1800))
                .await;
            this.update(cx, |this, cx| {
                if this.flash_generation == generation {
                    this.saved_flash = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Whether `spec` can be changed: it is under no setting it does not
    /// apply with (a switch off, a choice of another value).
    pub(crate) fn available(&self, spec: &SettingSpec) -> bool {
        spec.under.is_empty()
            || self
                .rows
                .iter()
                .find(|row| row.spec.key == spec.under)
                .is_none_or(|row| spec.applies_with(&row.value))
    }

    pub(crate) fn saving(&self) -> bool {
        self.inflight.is_some() || !self.queue.is_empty()
    }

    // ------------------------------------------------------------ changes

    /// Validate and submit one change. Invalid text stays in its field with
    /// the reason below it; nothing is sent.
    pub(crate) fn change(&mut self, key: &str, text: String, cx: &mut Context<Self>) {
        self.highlight = None;
        self.reset_armed = false;
        self.remove_armed = None;
        // A setting under a switch off, or a choice of another value,
        // waits for it.
        if !self
            .rows
            .iter()
            .find(|row| row.spec.key == key)
            .is_some_and(|row| self.available(&row.spec))
        {
            return;
        }
        let stored = self.app.settings.get::<toml::Value>(key);
        let Some(row) = self.rows.iter_mut().find(|row| row.spec.key == key) else {
            return;
        };
        if let Err(error) = row.spec.parse_over(&text, stored.as_ref()) {
            self.errors.insert(key.to_owned(), Words::of_error(error));
            cx.notify();
            return;
        }
        self.errors.remove(key);
        if let Some(input) = &row.input
            && input.read(cx).text() != text
        {
            input.update(cx, |input, cx| input.set_text(text.clone(), cx));
        }
        if row.value == text {
            cx.notify();
            return;
        }
        row.value.clone_from(&text);
        self.queue.insert(key.to_owned(), text);
        self.flush(cx);
        cx.notify();
    }

    fn commit(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(text) = self
            .row(key)
            .and_then(|row| row.input.as_ref())
            .map(|input| input.read(cx).text().to_owned())
        else {
            return;
        };
        if self.row(key).is_some_and(|row| row.value != text) {
            self.change(key, text, cx);
        }
    }

    /// Validate and submit settings a page draws with its own editor (the
    /// exclusions' tables, `SettingSpec::drawn_by_page`), which have no
    /// row: together, in one save. What their owner's check refuses is
    /// returned, and nothing is sent.
    pub(crate) fn change_drawn(
        &mut self,
        changes: BTreeMap<String, String>,
        cx: &mut Context<Self>,
    ) -> Result<(), Words> {
        self.highlight = None;
        self.reset_armed = false;
        self.remove_armed = None;
        self.app
            .settings
            .validate(&changes)
            .map_err(Words::of_error)?;
        for key in changes.keys() {
            self.errors.remove(key);
        }
        self.queue.extend(changes);
        self.flush(cx);
        cx.notify();
        Ok(())
    }

    /// Submit the queue unless a save is running; `sync` calls again when it
    /// ends. Another surface (CLI, agent) may hold the save: we wait for it
    /// the same way instead of reporting an error.
    fn flush(&mut self, cx: &mut Context<Self>) {
        if self.inflight.is_some()
            || self.queue.is_empty()
            || self.app.settings.save_status().1 == SaveState::Saving
        {
            return;
        }
        let changes = std::mem::take(&mut self.queue);
        match self.app.commands.dispatch(
            &Invocation::with_args("settings.apply", &serde_json::json!({ "changes": changes })),
            &self.app,
        ) {
            Ok(Outcome::Value(id)) => {
                let id = id.as_u64().unwrap_or(0);
                preview_sent(|key| changes.contains_key(key), Some(id));
                self.inflight = Some((id, changes));
            }
            Ok(_) => {
                if preview_sent(|key| changes.contains_key(key), None) {
                    self.app.wake();
                }
            }
            // A save begun since it looked (a record kept once Settings
            // closed): sent again once that one ends, never refused by it.
            Err(error)
                if error
                    .downcast_ref::<skwir_core::settings::SaveBusy>()
                    .is_some() =>
            {
                for (key, value) in changes {
                    self.queue.entry(key).or_insert(value);
                }
            }
            Err(error) => {
                if preview_sent(|key| changes.contains_key(key), None) {
                    self.app.wake();
                }
                let said = Words::of_error(error);
                for key in changes.keys() {
                    self.errors.insert(key.clone(), said.clone());
                }
                self.settings_revision = u64::MAX;
            }
        }
        cx.notify();
    }

    /// Left/right on a focused choice or number.
    /// What a setting's slider says (`controls::slider`): a press holds its
    /// knob at the step nearest, worn at once where its owner wears what is
    /// previewed; the knob follows the pointer; let go, the value is saved
    /// and shown until that save ends.
    pub(crate) fn slide(
        &mut self,
        key: &str,
        slid: crate::controls::Slid,
        focus: &gpui::FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::controls::Slide;
        let Some(row) = self.row(key) else { return };
        if !self.available(&row.spec) {
            return;
        }
        let value = slider_value(&row.spec, slid.at);
        match slid.slide {
            Slide::Press => {
                window.focus(focus, cx);
                self.close_lists();
                let mut sliding = Sliding {
                    key: key.to_owned(),
                    value,
                    app: Arc::downgrade(&self.app),
                };
                sliding.stand(value);
                self.sliding = Some(sliding);
            }
            Slide::Drag => {
                let Some(sliding) = self.sliding.as_mut().filter(|held| held.key == key) else {
                    return;
                };
                if sliding.value == value {
                    return;
                }
                sliding.stand(value);
            }
            Slide::Release => {
                // A release without its press (one begun elsewhere).
                let Some(sliding) = self.sliding.take_if(|held| held.key == key) else {
                    return;
                };
                // Taken before the knob's preview goes: shown until the save
                // that sends it ends, so the look never goes back meanwhile.
                let text = value.to_string();
                self.change(key, text.clone(), cx);
                self.pend_preview(key, &text);
                drop(sliding);
            }
        }
        cx.notify();
    }

    /// Step the focused control's value: by `mv`'s steps, a slider's page
    /// (`slider_page`) or to an end.
    fn adjust(&mut self, mv: crate::modal::ListMove, window: &mut Window, cx: &mut Context<Self>) {
        use crate::modal::ListMove;
        // Past either end: clamped there.
        const END: i64 = i64::MAX / 4;
        let by = |page: i64| match mv {
            ListMove::By(delta) => i64::try_from(delta).unwrap_or(0),
            // Page Up goes up a list (`-1`), and raises a value.
            ListMove::Page(pages) => -i64::try_from(pages).unwrap_or(0) * page,
            ListMove::First => -END,
            ListMove::Last => END,
        };
        // A record's own choice steps through its enabled choices.
        if let Some(pick) = self
            .record_picks
            .iter()
            .find(|pick| pick.focus.contains_focused(window, cx))
            .cloned()
        {
            pick.step(by(1).clamp(-1, 1), self);
            return;
        }
        let Some(key) = self
            .stops
            .iter()
            .find(|stop| stop.focus.contains_focused(window, cx))
            .and_then(|stop| stop.key.clone())
        else {
            return;
        };
        let delta = by(self.row(&key).map_or(1, |row| slider_page(&row.spec)));
        // A long list opens rather than step: each step would apply its
        // choice, a font loaded for each one passed.
        let long = self.row(&key).is_some_and(|row| {
            row.spec.kind == SettingKind::Choice && crate::settings_view::narrows(&row.spec)
        });
        if long {
            self.open_choices(&key, window, cx);
        } else {
            self.adjust_key(&key, delta, cx);
        }
    }

    /// The choices a dropdown lists, as declared again (the fonts, once
    /// listed on a worker): the long one open keeps what is typed; a short
    /// one that grew long closes, to open as a long one.
    fn relist_choices(&mut self, cx: &mut Context<Self>) {
        if let Some(narrowed) = &mut self.narrowed
            && let Some(spec) = self.app.settings.spec(&narrowed.key)
        {
            let choices = Narrowed::choices_of(&spec);
            if choices != narrowed.choices {
                let query = narrowed.field.read(cx).text().to_owned();
                narrowed.relist(choices, &query);
            }
        } else if self.narrowed.is_some()
            || self.dropdown.as_ref().is_some_and(|key| {
                self.row(key)
                    .is_some_and(|row| crate::settings_view::narrows(&row.spec))
            })
        {
            // Its setting gone: the list goes, and what it previewed.
            self.close_lists();
        }
    }

    /// Close whatever list is open, the long one's preview with it: no
    /// list is hidden while what it highlights stays worn.
    fn close_lists(&mut self) {
        self.dropdown = None;
        self.narrowed = None;
    }

    /// A setting as the dialog shows it: what its Automatic tries, as the
    /// probes found its owner's requirements (`SettingSpec::with_found`),
    /// and the choices whose requirement they found missing, unavailable
    /// (`SettingSpec::with_missing`).
    pub(crate) fn spec_shown(&self, spec: &SettingSpec) -> SettingSpec {
        if spec.constraints.tries.is_empty() && spec.constraints.needs.is_empty() {
            return spec.clone();
        }
        let owner = spec.owner().to_owned();
        let spec = spec
            .clone()
            .with_found(|name| self.found.contains(&(owner.clone(), name.to_owned())));
        match &self.requirements {
            Some(statuses) => spec.with_missing(|name| {
                statuses
                    .iter()
                    .find(|s| s.plugin == owner && s.name == name && !s.found)
                    .map(|s| {
                        words!(
                            settings_requirement_missing = "{ $name } not found: { $purpose }",
                            name = s.name.as_str(),
                            purpose = s.purpose.clone(),
                            note = "Why a choice of a setting does nothing here: name is a program's or a library's name, purpose what it is for."
                        )
                    })
            }),
            None => spec,
        }
    }

    pub(crate) fn adjust_key(&mut self, key: &str, delta: i64, cx: &mut Context<Self>) {
        let Some(row) = self.row(key) else { return };
        let text = match row.spec.kind {
            SettingKind::Toggle => (delta > 0).to_string(),
            // Among the choices that do something here.
            SettingKind::Choice => {
                if row.spec.constraints.choices.is_empty() {
                    return;
                }
                self.spec_shown(&row.spec).step_choice(&row.value, delta)
            }
            SettingKind::Integer => {
                let shown = row
                    .input
                    .as_ref()
                    .and_then(|input| input.read(cx).text().trim().parse::<i64>().ok())
                    .or_else(|| row.value.parse().ok())
                    .or_else(|| row.spec.default.as_integer())
                    .unwrap_or(0);
                let (min, max) = row
                    .spec
                    .constraints
                    .integer_range
                    .unwrap_or((i64::MIN, i64::MAX));
                shown
                    .saturating_add(delta.saturating_mul(row.spec.constraints.step.max(1)))
                    .clamp(min, max)
                    .to_string()
            }
            SettingKind::Number => {
                let shown = row
                    .input
                    .as_ref()
                    .and_then(|input| input.read(cx).text().trim().parse::<f64>().ok())
                    .or_else(|| row.value.parse().ok())
                    .or_else(|| row.spec.default.as_float())
                    .unwrap_or(0.);
                let step = row.spec.constraints.step.max(1) as f64;
                SettingSpec::format_value(&toml::Value::Float(shown + delta as f64 * step))
            }
            _ => return,
        };
        self.change(key, text, cx);
    }

    pub(crate) fn reset(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(text) = self.row(key).map(Row::default_text) {
            self.change(key, text, cx);
        }
    }

    pub(crate) fn reset_all(&mut self, cx: &mut Context<Self>) {
        if !self.reset_armed {
            self.reset_armed = true;
            cx.notify();
            return;
        }
        let keys: Vec<String> = self
            .rows
            .iter()
            .filter(|row| row.modified())
            .map(|row| row.spec.key.clone())
            .collect();
        for key in keys {
            self.reset(&key, cx);
        }
        self.reset_armed = false;
    }

    /// Add to a list its owner keeps elsewhere a folder the user chooses
    /// in the system's chooser: the owner's `add` runs with its `path`
    /// (`RecordSource::adding_folders`).
    pub(crate) fn add_folder_record(&mut self, add: String, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(
                words!(
                    settings_add_folder_choose = "Add",
                    note = "The button of the system's folder or file chooser opened by a list's Add Folder or Add File in the settings."
                )
                .say()
                .into(),
            ),
        });
        cx.spawn(async move |this, cx| {
            let picked = paths.await;
            this.update(cx, |this, _| {
                let Ok(Ok(Some(paths))) = picked else {
                    return;
                };
                let Some(path) = paths.first() else {
                    return;
                };
                // Written whole: serde's own refuses a name that is not
                // UTF-8, which `json!` would panic on.
                let path = skwir_core::os_path::PathArg::from(path.as_path());
                let invocation =
                    Invocation::with_args(add.as_str(), &serde_json::json!({ "path": path }));
                if let Err(error) = this.app.dispatch(&invocation) {
                    this.app
                        .notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error));
                }
            })
            .ok();
        })
        .detach();
    }

    /// Add to the list `key` the files the user chooses in the system's
    /// chooser, a record each, after those it has, its path in `field`
    /// (`SettingSpec::adding_files`). One it has already is not added again.
    pub(crate) fn add_file_records(&mut self, key: &str, field: &str, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(
                words!(
                    settings_add_folder_choose = "Add",
                    note = "The button of the system's folder or file chooser opened by a list's Add Folder or Add File in the settings."
                )
                .say()
                .into(),
            ),
        });
        let (key, field) = (key.to_owned(), field.to_owned());
        cx.spawn(async move |this, cx| {
            let picked = paths.await;
            this.update(cx, |this, cx| match picked {
                Ok(Ok(Some(paths))) => this.append_files(&key, &field, &paths, cx),
                Ok(Err(error)) => {
                    this.errors.insert(key.clone(), Words::of_error(error));
                    cx.notify();
                }
                _ => {}
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn browse(&mut self, key: &str, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                words!(
                    settings_browse_choose = "Choose",
                    note = "The button of the system's file chooser a setting's Browse opens."
                )
                .say()
                .into(),
            ),
        });
        let key = key.to_owned();
        cx.spawn(async move |this, cx| {
            let picked = paths.await;
            this.update(cx, |this, cx| match picked {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.first() {
                        this.change(&key, path.to_string_lossy().into_owned(), cx);
                    }
                }
                Ok(Err(error)) => {
                    this.errors.insert(key.clone(), Words::of_error(error));
                    cx.notify();
                }
                _ => {}
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn set_plugin(&mut self, id: &str, enabled: bool, cx: &mut Context<Self>) {
        match self.app.commands.dispatch(
            &Invocation::with_args(
                "plugins.set_enabled",
                &serde_json::json!({ "id": id, "enabled": enabled }),
            ),
            &self.app,
        ) {
            Ok(_) => {
                self.toggling.insert(id.to_owned(), enabled);
            }
            Err(error) => self
                .app
                .notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error)),
        }
        cx.notify();
    }

    /// A group's switch on the Plugins page (ADR-153, 7).
    pub(crate) fn set_group(
        &mut self,
        group: skwir_core::plugin::Group,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        match self.app.commands.dispatch(
            &Invocation::with_args(
                "plugins.set_group",
                &serde_json::json!({ "group": group.id(), "enabled": enabled }),
            ),
            &self.app,
        ) {
            Ok(_) => {
                self.group_toggling.insert(group, enabled);
            }
            Err(error) => self
                .app
                .notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error)),
        }
        cx.notify();
    }

    pub(crate) fn probe_requirements(&mut self) {
        let slot = Arc::clone(&self.probe);
        let weak = self.app.weak();
        self.app.scheduler.spawn(
            skwir_core::scheduler::Priority::Normal,
            "settings-requirements",
            self.app.lifetime().child(),
            move || {
                let Some(app) = weak.upgrade() else { return };
                let found = app.plugins.probe_requirements();
                if let Ok(mut slot) = slot.lock() {
                    *slot = Some(found);
                }
                app.wake();
            },
        );
    }

    /// Open the settings file in the user's editor. The file exists only
    /// once something differs from the defaults.
    pub(crate) fn open_file(&self) {
        let Some(path) = self.app.settings.path().map(std::path::Path::to_path_buf) else {
            return;
        };
        let weak = self.app.weak();
        self.app.scheduler.spawn(
            skwir_core::scheduler::Priority::Normal,
            "settings-open-file",
            self.app.lifetime().child(),
            move || {
                use skwir_core::app::NotifyLevel;
                let Some(app) = weak.upgrade() else { return };
                if !path.is_file() {
                    app.notify(
                        NotifyLevel::Info,
                        words!(
                            settings_no_file = "There is no settings file yet: every setting has its default value"
                        ),
                    );
                } else if let Err(error) = skwir_platform::open::open_path(&path) {
                    app.notify(NotifyLevel::Error, Words::of_error(error));
                }
            },
        );
    }

    // ------------------------------------------------------------ navigation

    pub(crate) fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        self.search.update(cx, |input, cx| input.set_text("", cx));
        // The models read again as their page is shown.
        if page == Page::Ai {
            crate::settings_packs::look(&self.app);
        }
        self.page = page;
        self.close_lists();
        self.reset_armed = false;
        self.remove_armed = None;
        self.keys.editor = None;
        self.keys.new = None;
        self.leave_exclusions();
        self.scroll.set_offset(gpui::Point::default());
        self.reveal();
        cx.notify();
    }

    /// What a page reached shows whether folded or not (`revealed`).
    fn reveal(&mut self) {
        self.revealed = self
            .rows
            .iter()
            .filter(|row| row.modified())
            .map(|row| row.spec.key.clone())
            .collect();
        self.revealed_plugins = self
            .plugins
            .iter()
            .filter(|plugin| plugin.ticked != plugin.enabled_by_default)
            .map(|plugin| plugin.id.to_owned())
            .collect();
        self.warned.reached(self.rows.iter().map(|row| &row.spec));
    }

    /// Whether a page shows only its essentials: it has some, and was not
    /// unfolded.
    pub(crate) fn folded(&self, page: &Page) -> bool {
        !self.unfolded.contains(&page.word())
            && self
                .rows
                .iter()
                .any(|row| row.spec.essential && row.page() == *page)
    }

    /// Fold or unfold a page, as the window's state remembers.
    pub(crate) fn fold(&mut self, page: &Page, folded: bool, cx: &mut Context<Self>) {
        let word = page.word();
        if folded {
            self.unfolded.remove(&word);
        } else {
            self.unfolded.insert(word);
        }
        self.app.settings.set(
            UNFOLDED_KEY,
            toml::Value::Array(
                self.unfolded
                    .iter()
                    .cloned()
                    .map(toml::Value::String)
                    .collect(),
            ),
        );
        let weak = self.app.weak();
        self.app.scheduler.spawn(
            skwir_core::scheduler::Priority::Background,
            "settings-fold-save",
            self.app.lifetime().child(),
            move || {
                if let Some(app) = weak.upgrade()
                    && let Err(error) = app.settings.save()
                {
                    tracing::warn!("cannot save the window's state: {error:#}");
                }
            },
        );
        cx.notify();
    }

    /// How many settings differ from their defaults and plugins from how
    /// skwir comes, as Changed by you lists them.
    pub(crate) fn changed_count(&self) -> usize {
        self.rows.iter().filter(|row| row.modified()).count()
            + self
                .plugins
                .iter()
                .filter(|plugin| plugin.ticked != plugin.enabled_by_default)
                .count()
    }

    /// Escape in the search or a page's filter: it empties what is typed,
    /// then, empty, closes the dialog.
    fn cancel_filter(input: &Entity<TextInput>, cx: &mut Context<Self>) {
        if input.read(cx).text().is_empty() {
            cx.emit(SettingsEvent::Close);
        } else {
            input.update(cx, |input, cx| input.set_text("", cx));
            cx.notify();
        }
    }

    /// `{ "key": "plugin.option" }` or `{ "page": "plugins" }`; a plugin's
    /// id as the page goes where its settings are.
    pub fn open_target(
        &mut self,
        target: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = |name: &str| target.get(name).and_then(serde_json::Value::as_str);
        if let Some(key) = text("key") {
            let page = self.row(key).map_or_else(
                || Page::of_owner(skwir_core::settings::owner_of(key)),
                Row::page,
            );
            self.go(page, cx);
            if self.row(key).is_some() {
                self.highlight = Some(key.to_owned());
                self.scroll_to = Some(key.to_owned());
                // Shown whether its page is folded or not.
                self.revealed.insert(key.to_owned());
                // A new record of a list, its fields as given.
                if let Some(prefill) = target.get("add").and_then(serde_json::Value::as_object) {
                    self.add_record_with(key, prefill, window, cx);
                }
            }
        } else if let Some(name) = text("page") {
            match Page::parse(name) {
                Page::Plugin(id)
                    if !self
                        .rows
                        .iter()
                        .any(|row| row.page() == Page::Plugin(id.clone())) =>
                {
                    self.go_to_plugin(&id, cx);
                }
                page => self.go(page, cx),
            }
        }
        // The Exclusions page on a role: `{ "page": "exclusions", "role": "agents" }`.
        if let Some(role) = text("role").filter(|_| self.page == Page::Exclusions) {
            let role = match role {
                "agents" => skwir_core::exclusions::Role::Agents,
                _ => skwir_core::exclusions::Role::Searches,
            };
            self.show_exclusions(role, cx);
        }
        if let Some(filter) = text("filter").filter(|_| self.page == Page::Plugins) {
            self.plugins_filter
                .update(cx, |input, cx| input.set_text(filter, cx));
            window.focus(&self.plugins_filter.focus_handle(cx), cx);
            return;
        }
        if let Some(filter) = text("filter").filter(|_| self.page == Page::Keyboard) {
            self.keys.find = None;
            self.keys
                .filter
                .update(cx, |input, cx| input.set_text(filter, cx));
            self.keys.list.scroll_to_item(0, gpui::ScrollStrategy::Top);
            window.focus(&self.keys.filter.focus_handle(cx), cx);
            return;
        }
        window.focus(&self.nav, cx);
    }

    /// The page a plugin's settings are on, at the first of them: its own
    /// page, or the one of their subject (ADR-072).
    pub(crate) fn go_to_plugin(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some((page, key)) = self
            .rows
            .iter()
            .find(|row| row.spec.owner() == id)
            .map(|row| (row.page(), row.spec.key.clone()))
        else {
            self.go(Page::Plugin(id.to_owned()), cx);
            return;
        };
        self.go(page, cx);
        // All of them, whether their page is folded or not.
        let owned: Vec<String> = self
            .rows
            .iter()
            .filter(|row| row.spec.owner() == id)
            .map(|row| row.spec.key.clone())
            .collect();
        self.revealed.extend(owned);
        self.scroll_to = Some(key);
    }

    /// The row to scroll to once it has been laid out, consumed by render.
    pub(crate) fn take_scroll_target(&mut self) -> Option<String> {
        self.scroll_to.take()
    }

    fn step_page(&mut self, delta: isize, cx: &mut Context<Self>) {
        let pages = self.pages();
        let current = pages
            .iter()
            .position(|page| *page == self.page)
            .unwrap_or(0);
        let next = current
            .saturating_add_signed(delta)
            .min(pages.len().saturating_sub(1));
        // The page menu open stays open, the page it is on moving, and
        // brought into its list.
        let menu = self.dropdown.as_deref() == Some(crate::settings_view::PAGES_MENU);
        self.go(pages[next].clone(), cx);
        if menu {
            self.dropdown = Some(crate::settings_view::PAGES_MENU.to_owned());
            self.reveal_page.set(true);
        }
    }

    /// From the pages (their list, or the page menu where the dialog is too
    /// narrow for it) into the page shown: its first stop, past the search
    /// field wherever it stands (above the list, or under the header after
    /// the menu). A page with nothing to take the keyboard leaves it there.
    fn enter_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_lists();
        let search = self.search.focus_handle(cx);
        let first = self
            .stops
            .iter()
            .rposition(|stop| stop.focus == self.nav || stop.focus == search)
            .map_or(0, |at| at + 1);
        let Some(stop) = self.stops.get(first) else {
            cx.notify();
            return;
        };
        if let Some(item) = stop.item {
            self.scroll.scroll_to_item(item);
        }
        window.focus(&stop.focus, cx);
        cx.notify();
    }

    /// Open the long dropdown of `key`, its field taking the keyboard and
    /// the value chosen highlighted.
    pub(crate) fn open_choices(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(spec) = self.app.settings.spec(key) else {
            return;
        };
        let value = self
            .row(key)
            .map(|row| row.value.clone())
            .unwrap_or_default();
        let field = cx.new(|cx| {
            TextInput::new(
                words!(
                    settings_narrow_choices = "Type to narrow",
                    note = "What the field above a long list of choices shows while empty."
                ),
                cx,
            )
        });
        let typed = cx.subscribe_in(
            &field,
            window,
            |this, field, event: &InputEvent, window, cx| match event {
                InputEvent::Changed => {
                    let query = field.read(cx).text().to_owned();
                    if let Some(narrowed) = &mut this.narrowed {
                        narrowed.narrow(&query);
                        narrowed.show_highlighted();
                    }
                    cx.notify();
                }
                InputEvent::Submit => this.take_choice(window, cx),
                InputEvent::Cancel => this.close_choices(window, cx),
            },
        );
        let mut narrowed = Narrowed {
            key: key.to_owned(),
            field: field.clone(),
            choices: Narrowed::choices_of(&spec),
            kept: Vec::new(),
            highlighted: 0,
            scroll: gpui::UniformListScrollHandle::new(),
            previews: (!spec.constraints.swatches.is_empty())
                .then(|| std::sync::Arc::downgrade(&self.app)),
            _typed: typed,
        };
        narrowed.narrow("");
        if let Some(at) = narrowed.choices.iter().position(|(v, _)| *v == value) {
            narrowed.highlighted = at;
            narrowed
                .scroll
                .scroll_to_item(at, gpui::ScrollStrategy::Center);
        }
        self.narrowed = Some(narrowed);
        self.dropdown = Some(key.to_owned());
        field.update(cx, |field, cx| field.focus(window, cx));
        cx.notify();
    }

    /// Close the long dropdown, the keyboard back on its control.
    pub(crate) fn close_choices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dropdown = None;
        if let Some(narrowed) = self.narrowed.take() {
            let control = self.handle(&format!("control:{}", narrowed.key), cx);
            window.focus(&control, cx);
        }
        cx.notify();
    }

    /// Take the choice highlighted.
    pub(crate) fn take_choice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(narrowed) = &mut self.narrowed else {
            return;
        };
        let key = narrowed.key.clone();
        let value = narrowed.highlighted_value().map(str::to_owned);
        let previews = narrowed.previews();
        if let Some(value) = value {
            self.change(&key, value.clone(), cx);
            // What was previewed is taken: shown until the save that sends
            // it ends, before its highlight goes with the list. None is sent
            // (the value it holds already): nothing waits.
            if previews {
                self.pend_preview(&key, &value);
            }
        }
        self.close_choices(window, cx);
    }

    /// `value` of `key`, just changed, shown while the save that sends it
    /// waits or runs: queued, or sent as the save in flight.
    fn pend_preview(&self, key: &str, value: &str) {
        match carried(self.inflight.as_ref(), &self.queue, key, value) {
            Some(Carried::Queued) => preview_pending(key, value, None),
            Some(Carried::Sent(id)) => preview_pending(key, value, Some(id)),
            None => {}
        }
    }

    fn move_choices(&mut self, mv: crate::modal::ListMove, cx: &mut Context<Self>) {
        let Some(narrowed) = &mut self.narrowed else {
            return;
        };
        if narrowed.kept.is_empty() {
            return;
        }
        let len = narrowed.kept.len();
        narrowed.highlighted = match mv {
            // A page is the rows in sight, as the list was last laid out
            // (its prepaint's sizes, read again for paging alone): fewer
            // where the popover gave way, or where rows hold pictures.
            crate::modal::ListMove::Page(pages) => {
                let laid = narrowed.scroll.0.borrow().last_item_size;
                let page = laid
                    .and_then(|laid| {
                        // Its rows are one height: what they all take over
                        // how many there are.
                        let row = f32::from(laid.contents.height) / len as f32;
                        (row > 0.).then(|| (f32::from(laid.item.height) / row).floor())
                    })
                    .map_or(crate::modal::PICKER_ROWS, |rows| (rows as usize).max(1));
                let to = narrowed.highlighted.cast_signed() + pages * page.cast_signed();
                to.clamp(0, len.cast_signed() - 1).cast_unsigned()
            }
            mv => mv.from(narrowed.highlighted, len),
        };
        narrowed
            .scroll
            .scroll_to_item(narrowed.highlighted, gpui::ScrollStrategy::Nearest);
        narrowed.show_highlighted();
        cx.notify();
    }

    fn step_focus(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        self.close_lists();
        if self.stops.is_empty() {
            return;
        }
        let len = self.stops.len();
        let next = match self
            .stops
            .iter()
            .position(|stop| stop.focus.contains_focused(window, cx))
        {
            Some(current) => (current + len).saturating_add_signed(delta) % len,
            None if delta > 0 => 0,
            None => len - 1,
        };
        let stop = &self.stops[next];
        if let Some(item) = stop.item {
            self.scroll.scroll_to_item(item);
        }
        window.focus(&stop.focus, cx);
        cx.notify();
    }

    /// `ui.settings_*` commands, from key bindings and other surfaces.
    pub fn command(
        &mut self,
        name: &str,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delta = args
            .get("delta")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(1);
        match name {
            "settings_close" => {
                if self.page == Page::Exclusions && self.close_exclusions_popup(window, cx) {
                } else if self.narrowed.is_some() {
                    self.close_choices(window, cx);
                } else if self.dropdown.take().is_some() {
                    cx.notify();
                } else if self.keys.editor.is_some() {
                    self.close_key_editor(window, cx);
                } else if self.keys.new.take().is_some() {
                    window.focus(&self.keys.focus, cx);
                    cx.notify();
                } else {
                    cx.emit(SettingsEvent::Close);
                }
            }
            "settings_list_move" => self.move_choices(crate::modal::ListMove::of(args), cx),
            "settings_next" => self.step_focus(1, window, cx),
            "settings_prev" => self.step_focus(-1, window, cx),
            "settings_search" => {
                self.search.update(cx, |input, cx| {
                    input.select_all_now(cx);
                    input.focus(window, cx);
                });
            }
            "settings_page" => self.step_page(isize::try_from(delta).unwrap_or(1), cx),
            "settings_enter" => self.enter_page(window, cx),
            "settings_adjust" => self.adjust(crate::modal::ListMove::of(args), window, cx),
            "settings_move" => self.move_focused_record(delta, window, cx),
            "settings_exclusion_item" => self.exclusion_item(args, window, cx),
            "settings_key" | "settings_exclusion" => {
                let key = args
                    .get("key")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default();
                if name == "settings_exclusion" {
                    self.exclusions_key(key, window, cx);
                } else {
                    self.keys_key(key, window, cx);
                }
            }
            _ => {}
        }
    }
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.root.clone()
    }
}

// ------------------------------------------------------------ hosting

impl crate::shell::Shell {
    /// Open the dialog, or point the open one at `{ key }` / `{ page }`
    /// (and the Keyboard page's `{ filter }`).
    pub fn open_settings(
        &mut self,
        target: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(settings) = &self.settings {
            settings.update(cx, |settings, cx| settings.open_target(target, window, cx));
            return;
        }
        // One Settings dialog in the program (ADR-122): open in another
        // window, that window comes forward with it.
        if let Some(other) = crate::finishing::settings_elsewhere(cx, self.window_id) {
            let target = target.clone();
            cx.defer(move |cx| {
                let _ = other.update(cx, |shell, window, cx| {
                    window.activate_window();
                    shell.open_settings(&target, window, cx);
                });
            });
            return;
        }
        self.palette = None;
        self.menu = None;
        self.close_popups_for_dialog(window, cx);
        let (app, bound) = (Arc::clone(&self.app), self.keys.bound());
        // What had the keyboard gets it back when the dialog closes, as a
        // popup's does: the reader, the address, the pane.
        let mut back = Some(crate::modal::FocusReturn::capture(window, cx));
        let settings = cx.new(|cx| SettingsView::new(app, bound, target, window, cx));
        self.settings_subscription = Some(cx.subscribe_in(
            &settings,
            window,
            move |this, _, event: &SettingsEvent, window, cx| match event {
                SettingsEvent::Menu(asked) => this.open_settings_menu(asked, window, cx),
                SettingsEvent::OpenAddress(url) => this.open_address(url, cx),
                SettingsEvent::Close => {
                    this.close_settings_menu();
                    this.settings = None;
                    this.settings_subscription = None;
                    let fallback = this.ui().focus.clone();
                    back.take()
                        .unwrap_or_default()
                        .restore(window, &fallback, cx);
                    cx.notify();
                }
            },
        ));
        self.settings = Some(settings);
    }

    /// Whether the Settings dialog is open in this window.
    pub(crate) fn settings_open(&self) -> bool {
        self.settings.is_some()
    }

    pub fn settings_command(
        &mut self,
        name: &str,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(settings) = self.settings.clone() {
            settings.update(cx, |settings, cx| settings.command(name, args, window, cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        App, BUILTIN, CODE_APPEARANCE_KEY, CODE_DARK_KEY, CODE_ENGINE_KEY, CODE_FONT_KEY,
        CODE_LIGHT_KEY, CODE_TEXT_SIZE_KEY, FONT_KEY, ICON_THEME_AUTO, LANGUAGES_KEY, Page,
        READING_FONT_KEY, SINGLE_TAB_KEY, SettingSpec, TABS_AT_KEY, THEME_KEY, code_theme_spec,
        declare, font_spec, icon_theme_spec, page_order,
    };
    use skwir_core::words::Words;
    use skwir_platform::icons::Theme;

    /// A grammar is named by its source; one combined from two by its
    /// queries' source first, its detail naming their repository.
    #[test]
    fn a_combined_grammar_is_named_by_both_its_parts() {
        use skwir_platform::grammars::{Found, Source};
        let found = |source, queries_from, queries_at: Option<&str>| Found {
            grammar: skwir_core::syntax::Grammar::default(),
            source,
            queries_from,
            queries_at: queries_at.map(std::path::PathBuf::from),
            lent_from: Vec::new(),
            file_types: Vec::new(),
            first_line: None,
            problem: None,
            checking: false,
            unchecked: None,
        };
        let whole = found(Source::Zed, None, None);
        assert_eq!(super::tree_label(&whole).english(), "Zed (tree-sitter)");
        assert_eq!(super::colors_from(&whole), None);
        let cli = found(Source::TreeSitter, None, None);
        assert_eq!(super::tree_label(&cli).english(), "tree-sitter CLI");
        let combined = found(
            Source::Emacs,
            Some(Source::TreeSitter),
            Some("/src/tree-sitter-heex"),
        );
        assert_eq!(
            super::tree_label(&combined).english(),
            "tree-sitter CLI, with Emacs's library"
        );
        assert_eq!(
            super::colors_from(&combined)
                .map(|from| from.english())
                .as_deref(),
            Some("its colors from tree-sitter-heex")
        );
        let system = found(
            Source::Neovim,
            Some(Source::System),
            Some("/usr/share/tree-sitter/queries/lua"),
        );
        assert_eq!(
            super::tree_label(&system).english(),
            "System, with Neovim's library"
        );
        assert_eq!(
            super::colors_from(&system)
                .map(|from| from.english())
                .as_deref(),
            Some("its colors from the system's queries")
        );
    }

    /// A combined grammar coloring while it is checked is what Automatic
    /// says it colors with, and a choice of it kept is still the choice;
    /// it is offered once checked, and one whose check the helper could
    /// not make says why.
    #[test]
    fn a_grammar_being_checked_is_said_as_it_colors() {
        use skwir_platform::grammars::{Found, Source};
        use skwir_platform::highlight::{Choice, First, GrammarChoices};
        let waiting = Found {
            grammar: skwir_core::syntax::Grammar {
                name: "heex".into(),
                library: "/x/libtree-sitter-heex.so".into(),
                ..skwir_core::syntax::Grammar::default()
            },
            source: Source::Emacs,
            queries_from: Some(Source::Skwir),
            queries_at: Some("/grammars/tree-sitter-heex".into()),
            lent_from: Vec::new(),
            file_types: vec!["heex".into()],
            first_line: None,
            problem: None,
            checking: true,
            unchecked: None,
        };
        let language = |found: &Found| skwir_platform::highlight::tree::Language {
            key: "heex".into(),
            title: "heex".into(),
            file_types: vec!["heex".into()],
            tree: vec![found.clone()],
            added: Vec::new(),
        };
        let table = skwir_platform::highlight::added::Table::default();
        let automatic = GrammarChoices::automatic(First::TreeSitter);
        // Its words as data, as an agent reads them: their English.
        let english = |words: &serde_json::Value| {
            serde_json::from_value::<Words>(words.clone())
                .unwrap()
                .english()
        };
        let record = super::language_record(&language(&waiting), &automatic, &table);
        let choice = &record["choice"];
        assert_eq!(choice["value"], "auto");
        assert_eq!(
            english(&choice["label"]),
            "Automatic (Skwir's folder, with Emacs's library, being checked)"
        );
        let emacs = &choice["choices"][1];
        assert_eq!(
            (english(&emacs["detail"]).as_str(), &emacs["disabled"]),
            ("Checking…", &true.into())
        );
        // Chosen before: still the choice, not "not here".
        let chosen = GrammarChoices {
            chosen: std::sync::Arc::new(std::collections::BTreeMap::from([(
                "heex".to_owned(),
                Choice::TreeSitter(Source::Emacs),
            )])),
            ..automatic.clone()
        };
        let record = super::language_record(&language(&waiting), &chosen, &table);
        assert_eq!(record["choice"]["value"], "emacs");
        assert_eq!(record["detail"], "heex", "{record}");
        // Not checked: why, and when it is asked again.
        let unchecked = Found {
            unchecked: Some(Words::as_written("the tree-sitter helper did not answer")),
            ..waiting.clone()
        };
        let record = super::language_record(&language(&unchecked), &automatic, &table);
        let detail = english(&record["choice"]["choices"][1]["detail"]);
        assert!(
            detail.starts_with("Not checked (the tree-sitter helper did not answer)"),
            "{detail}"
        );
        // Checked and fitting: offered, Automatic's without the check.
        let fits = Found {
            checking: false,
            ..waiting
        };
        let record = super::language_record(&language(&fits), &automatic, &table);
        assert_eq!(
            english(&record["choice"]["label"]),
            "Automatic (Skwir's folder, with Emacs's library)"
        );
        assert_eq!(record["choice"]["choices"][1]["disabled"], false);
    }

    /// A choice setting's labels, in English.
    fn labels(spec: &SettingSpec) -> Vec<String> {
        spec.constraints
            .choice_labels
            .iter()
            .map(skwir_core::words::Words::english)
            .collect()
    }

    #[test]
    fn a_font_is_automatic_or_a_family_the_text_system_draws() {
        let installed = crate::fonts::Installed {
            families: vec!["DejaVu Sans".into(), "Hack".into(), "Noto Serif".into()],
            monospaced: Some(["Hack".to_owned()].into()),
        };
        let listed = font_spec(FONT_KEY, "auto", Some(&installed));
        assert_eq!(
            listed.constraints.choices,
            ["auto", "DejaVu Sans", "Hack", "Noto Serif"]
        );
        assert_eq!(labels(&listed)[0], "Automatic");
        assert_eq!(listed.default.as_str(), Some("auto"));
        assert!(!listed.constraints.more_choices.is_empty());
        // Code is offered the monospaced ones, reading every one.
        let code = font_spec(CODE_FONT_KEY, "auto", Some(&installed));
        assert_eq!(code.constraints.choices, ["auto", "Hack"]);
        // However few, a font's list is the one that narrows and writes
        // the family highlighted in itself; a short choice of another
        // kind stays a plain dropdown.
        assert!(crate::settings_view::narrows(&code));
        assert!(!crate::settings_view::narrows(&SettingSpec::choice(
            "a.look",
            Words::as_written("Look"),
            "Looks.",
            "one",
            &[("one", "One"), ("two", "Two")],
        )));
        let reading = font_spec(READING_FONT_KEY, "Noto Serif", Some(&installed));
        assert_eq!(reading.constraints.choices.len(), 4);
        assert!(reading.essential, "people are divided on it");
        // Chosen, not listed yet: a choice of its own name.
        let early = font_spec(CODE_FONT_KEY, "Iosevka", None);
        assert_eq!(early.constraints.choices, ["auto", "Iosevka"]);
        assert_eq!(labels(&early), ["Automatic", "Iosevka"]);
        // A proportional family chosen for code is kept, not refused.
        let kept = font_spec(CODE_FONT_KEY, "Noto Serif", Some(&installed));
        assert_eq!(labels(&kept).last().map(String::as_str), Some("Noto Serif"));
        // Chosen and no longer installed: said so.
        let gone = font_spec(CODE_FONT_KEY, "Iosevka", Some(&installed));
        assert_eq!(
            labels(&gone).last().map(String::as_str),
            Some("Iosevka (not installed)")
        );
    }

    #[test]
    fn the_icon_theme_is_automatic_or_one_installed_by_its_folder() {
        let themes = [
            Theme {
                folder: "Adwaita".into(),
                name: "Adwaita".into(),
            },
            Theme {
                folder: "breeze".into(),
                name: "Breeze".into(),
            },
        ];
        let listed = icon_theme_spec(ICON_THEME_AUTO, Some(&themes));
        assert_eq!(listed.constraints.choices, ["auto", "Adwaita", "breeze"]);
        assert_eq!(labels(&listed), ["Automatic", "Adwaita", "Breeze"]);
        assert_eq!(listed.default.as_str(), Some("auto"));
        // Chosen and listed: no more than its name.
        let chosen = icon_theme_spec("breeze", Some(&themes));
        assert_eq!(chosen.constraints.choices.len(), 3);
        // Chosen, not listed yet: a choice under its folder's name.
        let early = icon_theme_spec("Papirus", None);
        assert_eq!(early.constraints.choices, ["auto", "Papirus"]);
        assert_eq!(labels(&early), ["Automatic", "Papirus"]);
        // Chosen and no longer installed: said so.
        let gone = icon_theme_spec("Papirus", Some(&themes));
        assert_eq!(
            gone.constraints.choices.last().map(String::as_str),
            Some("Papirus")
        );
        assert_eq!(
            labels(&gone).last().map(String::as_str),
            Some("Papirus (not installed)")
        );
    }

    /// Narrow folders turned on in 0.2 is Quick filters turned on (ADR-107),
    /// as the setting that followed it is: read once into the window's
    /// shape, then forgotten.
    #[test]
    fn narrow_folders_turned_on_is_quick_filters_turned_on() {
        for (file, said) in [
            ("[ui]\nnarrow_folders = true\n", Some(true)),
            ("[ui]\nquick_filters = true\n", Some(true)),
            ("[ui]\nquick_filters = false\n", Some(false)),
            ("", None),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let path = tmp.path().join("settings.toml");
            std::fs::write(&path, file).unwrap();
            let app = App::new(skwir_core::app::AppConfig {
                settings_path: Some(path),
                ..skwir_core::app::AppConfig::ephemeral(tmp.path())
            })
            .unwrap();
            declare(&app);
            assert_eq!(crate::session::former_quick_filters(&app), said, "{file}");
            assert_eq!(crate::session::former_quick_filters(&app), None, "{file}");
        }
    }

    /// A page shows its settings by subject (ADR-072), its sections in the
    /// order it lists them, each section's settings as they were declared:
    /// Theme first, the list's columns in the order they stand. Declared
    /// again, a setting keeps its place.
    #[test]
    fn a_page_shows_its_settings_by_subject_as_declared() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        declare(&app);
        let pages = || {
            let mut specs: Vec<SettingSpec> = app
                .settings
                .schema()
                .into_iter()
                .filter(SettingSpec::editable)
                .collect();
            page_order(&mut specs);
            specs
        };
        let page = |specs: &[SettingSpec], page: &Page| -> Vec<(String, String)> {
            specs
                .iter()
                .filter(|spec| Page::of_spec(spec) == *page)
                .map(|spec| (spec.section.clone(), spec.key.clone()))
                .collect()
        };
        // Each section once, in the page's order, by the words its
        // caption says.
        let sections = |specs: &[SettingSpec], at: &Page| -> Vec<String> {
            let mut seen: Vec<String> = Vec::new();
            for spec in specs.iter().filter(|spec| Page::of_spec(spec) == *at) {
                let title = spec.section_title.english();
                if seen.last() != Some(&title) {
                    seen.push(title);
                }
            }
            seen
        };
        let specs = pages();
        // A page's settings stand together, in the sidebar's order.
        let order: Vec<Page> = specs.iter().map(Page::of_spec).collect();
        let mut seen: Vec<Page> = order.clone();
        seen.dedup();
        let mut once = seen.clone();
        once.sort_by_key(|page| BUILTIN.iter().position(|b| b.page == *page));
        once.dedup();
        assert_eq!(seen, once);
        assert_eq!(page(&specs, &Page::Appearance)[0].1, THEME_KEY);
        assert_eq!(sections(&specs, &Page::Appearance), [""]);
        assert_eq!(
            sections(&specs, &Page::General),
            [
                "Language",
                "Startup",
                "Tabs",
                "Split",
                "Address",
                "Drag and drop",
                "Deleting",
                "Activity"
            ]
        );
        // The core's and the shell's settings of a subject meet.
        assert!(
            page(&specs, &Page::General)
                .iter()
                .any(
                    |(section, key)| section == skwir_core::settings::section::TABS.id
                        && key == SINGLE_TAB_KEY
                )
        );
        assert!(
            page(&specs, &Page::General)
                .iter()
                .any(
                    |(section, key)| section == skwir_core::settings::section::TABS.id
                        && key == TABS_AT_KEY
                )
        );
        // The folders are not shown until asked for (ADR-155, 1).
        assert_eq!(
            app.settings.get::<String>(super::FOLDERS_KEY).as_deref(),
            Some(crate::sidebar::FoldersWay::Off.as_str())
        );
        // Thumbnails' are the plugin's, not declared here.
        assert_eq!(
            sections(&specs, &Page::Views),
            [
                "Sorting",
                "Hidden files",
                "Sizes",
                "Grid",
                "List columns",
                "Folders",
                "Previews"
            ]
        );
        // Where hidden files go, the core's, then how they look, the
        // shell's: one subject.
        assert_eq!(
            page(&specs, &Page::Views)
                .into_iter()
                .filter(|(section, _)| section == skwir_core::settings::section::HIDDEN.id)
                .map(|(_, key)| key)
                .collect::<Vec<_>>(),
            [skwir_core::location::HIDDEN_PLACE, super::HIDDEN_LOOK_KEY]
        );
        // The core's order of folders heads the page of how folders show.
        assert_eq!(
            page(&specs, &Page::Views)[0],
            (
                skwir_core::settings::section::SORTING.id.to_owned(),
                skwir_core::location::FOLDERS_FIRST.to_owned()
            )
        );
        let columns: Vec<String> = page(&specs, &Page::Views)
            .into_iter()
            .filter(|(section, _)| section == skwir_core::settings::section::LIST_COLUMNS.id)
            .map(|(_, key)| key)
            .collect();
        let standing: Vec<&str> = crate::views::list::COLUMNS
            .iter()
            .map(|column| column.setting)
            .collect();
        assert_eq!(columns, standing);
        assert_eq!(
            sections(&specs, &Page::Reading),
            ["Pages", "Text", "Code", "Grammars"]
        );
        assert_eq!(
            page(&specs, &Page::Reading)
                .into_iter()
                .filter(|(section, _)| section == skwir_core::settings::section::CODE.id)
                .map(|(_, key)| key)
                .collect::<Vec<_>>(),
            [
                CODE_APPEARANCE_KEY,
                CODE_LIGHT_KEY,
                CODE_DARK_KEY,
                CODE_FONT_KEY,
                CODE_TEXT_SIZE_KEY
            ]
        );
        // Grammars: the rule Automatic follows, then each language's choice,
        // then where grammars were looked for.
        assert_eq!(
            page(&specs, &Page::Reading)
                .into_iter()
                .filter(|(section, _)| section == skwir_core::settings::section::GRAMMARS.id)
                .map(|(_, key)| key)
                .collect::<Vec<_>>(),
            [CODE_ENGINE_KEY, LANGUAGES_KEY, super::GRAMMAR_FOLDERS_KEY]
        );
        // The fonts stand by their subjects (ADR-073): the interface's on
        // Appearance, the reading font first of what text reads in.
        assert!(
            page(&specs, &Page::Appearance)
                .iter()
                .any(|(_, key)| key == FONT_KEY)
        );
        assert_eq!(
            page(&specs, &Page::Reading)
                .into_iter()
                .find(|(section, _)| section == skwir_core::settings::section::TEXT.id)
                .map(|(_, key)| key)
                .as_deref(),
            Some(READING_FONT_KEY)
        );
        // Each size stands after its font (ADR-117).
        let after = |page_of: Page, font: &str| {
            let keys: Vec<String> = page(&specs, &page_of)
                .into_iter()
                .map(|(_, key)| key)
                .collect();
            let at = keys.iter().position(|key| key == font).expect("its font");
            keys.get(at + 1).cloned()
        };
        assert_eq!(
            after(Page::Appearance, FONT_KEY).as_deref(),
            Some(super::TEXT_SIZE_KEY)
        );
        assert_eq!(
            after(Page::Appearance, super::TEXT_SIZE_KEY).as_deref(),
            Some(super::FILES_TEXT_SIZE_KEY)
        );
        assert_eq!(
            after(Page::Reading, READING_FONT_KEY).as_deref(),
            Some(super::READING_TEXT_SIZE_KEY)
        );
        assert_eq!(sections(&specs, &Page::Media), ["Pictures", "3D models"]);
        assert_eq!(sections(&specs, &Page::Notes), ["Tags"]);
        // The code themes are declared again once bat's are read.
        app.settings.declare(code_theme_spec(
            false,
            crate::code_preview::DEFAULT,
            Some(&[][..]),
        ));
        assert_eq!(page(&pages(), &Page::Reading), page(&specs, &Page::Reading));
    }

    /// Sections made of the same settings are one table, a line each;
    /// another section between them, a section of records or one setting
    /// under a switch keeps them apart.
    /// A language's grammar chosen is kept by its name in lower case and
    /// read back as the code theme's; Automatic forgets it, leaving the
    /// file as it was; what is no grammar is refused.
    #[test]
    fn a_language_s_grammar_is_chosen_and_forgotten() {
        use skwir_platform::grammars::Source;
        use skwir_platform::highlight::{CHOSEN_KEY, Choice, GrammarChoices};
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        declare(&app);
        super::choose_grammar(&app, "Nix", "zed").unwrap();
        super::choose_grammar(&app, "html", "plain").unwrap();
        let kept: std::collections::BTreeMap<String, String> =
            app.settings.get(CHOSEN_KEY).unwrap();
        assert_eq!(
            kept,
            [("html", "plain"), ("nix", "zed")]
                .map(|(l, g)| (l.to_owned(), g.to_owned()))
                .into()
        );
        let chosen = GrammarChoices::chosen(&app);
        assert_eq!(
            chosen.chosen.get("nix"),
            Some(&Choice::TreeSitter(Source::Zed))
        );
        assert_eq!(chosen.sources().get("nix"), Some(&Source::Zed));
        assert!(super::choose_grammar(&app, "nix", "notepad").is_err());
        super::choose_grammar(&app, "nix", "auto").unwrap();
        super::choose_grammar(&app, "html", "auto").unwrap();
        // Nothing chosen: the table is gone, its default again.
        assert!(
            app.settings
                .get::<std::collections::BTreeMap<String, String>>(CHOSEN_KEY)
                .unwrap_or_default()
                .is_empty()
        );
        assert!(GrammarChoices::chosen(&app).chosen.is_empty());
        // Choices made from the window wait for a worker, which keeps them
        // in the order made, however many it finds.
        super::GRAMMARS_CHOSEN.lock().extend(
            [("nix", "zed"), ("nix", "plain"), ("lua", "helix")]
                .map(|(l, g)| (l.to_owned(), g.to_owned())),
        );
        super::keep_grammars_chosen(&app).unwrap();
        let kept: std::collections::BTreeMap<String, String> =
            app.settings.get(CHOSEN_KEY).unwrap();
        assert_eq!(
            kept,
            [("lua", "helix"), ("nix", "plain")]
                .map(|(l, g)| (l.to_owned(), g.to_owned()))
                .into()
        );
        assert!(super::GRAMMARS_CHOSEN.lock().is_empty());
    }

    #[test]
    fn sections_alike_are_a_table() {
        use super::{Block, blocks};
        use skwir_core::settings::SettingKind;
        let spec = |key: &str, title: &str, section: &str| {
            SettingSpec::toggle(
                key,
                Words::as_written(title.to_owned()),
                Words::as_written("Does."),
                true,
            )
            .section_of(section, Words::as_written(section.to_owned()))
        };
        let specs = [
            spec("a.x", "Alone", ""),
            spec("a.one_read", "Read", "One"),
            spec("a.one_write", "Write", "One"),
            spec("a.two_read", "Read", "Two"),
            spec("a.two_write", "Write", "Two"),
            spec("a.three", "Other", "Three"),
            spec("a.four_read", "Read", "Four"),
            spec("a.four_write", "Write", "Four"),
        ];
        let refs: Vec<&SettingSpec> = specs.iter().collect();
        assert_eq!(
            blocks(&refs),
            [
                Block::Section {
                    title: String::new(),
                    rows: vec![0]
                },
                Block::Table {
                    columns: vec![
                        ("Read".into(), SettingKind::Toggle),
                        ("Write".into(), SettingKind::Toggle)
                    ],
                    lines: vec![("One".into(), vec![1, 2]), ("Two".into(), vec![3, 4])],
                },
                Block::Section {
                    title: "Three".into(),
                    rows: vec![5]
                },
                Block::Section {
                    title: "Four".into(),
                    rows: vec![6, 7]
                },
            ]
        );
        // A setting under a switch is no column.
        let under = [
            spec("a.one", "On", "One"),
            spec("a.one_more", "More", "One").under("a.one"),
            spec("a.two", "On", "Two"),
            spec("a.two_more", "More", "Two").under("a.two"),
        ];
        let refs: Vec<&SettingSpec> = under.iter().collect();
        assert!(
            blocks(&refs)
                .iter()
                .all(|block| matches!(block, Block::Section { .. }))
        );
    }

    /// Every page a setting may name is one of the dialog's.
    #[test]
    fn every_page_a_setting_names_is_drawn() {
        use skwir_core::settings::page;
        for name in [
            page::GENERAL,
            page::APPEARANCE,
            page::VIEWS,
            page::NOTES,
            page::READING,
            page::MEDIA,
            page::TERMINAL,
            page::NETWORK,
            page::PRIVACY,
            page::EXCLUSIONS,
            page::INDEX,
            page::AI,
            page::CUSTOM_ACTIONS,
            page::KEYBOARD,
        ] {
            let spec =
                SettingSpec::toggle("plugin.option", Words::as_written("Option"), "Does.", true)
                    .page(name);
            assert!(
                Page::of_spec(&spec)
                    .builtin()
                    .is_some_and(|b| b.name == name),
                "{name}"
            );
        }
        // One that names none is on its owner's page.
        let spec = SettingSpec::toggle("plugin.option", Words::as_written("Option"), "Does.", true);
        assert_eq!(Page::of_spec(&spec), Page::Plugin("plugin".into()));
        let spec = SettingSpec::toggle("core.option", Words::as_written("Option"), "Does.", true);
        assert_eq!(Page::of_spec(&spec), Page::General);
    }

    #[test]
    fn a_page_is_named_by_its_word_or_its_namespace() {
        assert_eq!(Page::parse("general"), Page::General);
        assert_eq!(Page::parse("core"), Page::General);
        assert_eq!(Page::parse("ui"), Page::Appearance);
        assert_eq!(Page::parse("plugins"), Page::Plugins);
        assert_eq!(Page::parse("tags"), Page::Plugin("tags".into()));
        assert_eq!(Page::parse("views"), Page::Views);
        assert_eq!(Page::parse("terminal"), Page::Terminal);
        assert_eq!(Page::parse("network"), Page::Network);
        assert_eq!(Page::of_owner(skwir_core::keymap::OWNER), Page::Keyboard);
        assert!(Page::Plugin("tags".into()).builtin().is_none());
    }

    #[test]
    fn a_text_size_says_what_100_percent_is_in_the_sentence_its_row_shows() {
        for part in crate::sizes::Part::ALL {
            let spec = super::text_size_spec(part);
            let shown = spec.description.english();
            assert!(shown.contains("; 100% is "), "{shown}");
            assert!(spec.more.is_some(), "the rest in its tooltip: {shown}");
        }
    }

    #[test]
    fn each_palette_is_drawn_as_it_would_be_worn() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        declare(&app);
        let spec = || app.settings.spec(super::COLORS_FROM_KEY).unwrap();
        assert!(
            spec().swatch_of("paper").is_none(),
            "before the window's look"
        );
        super::show_resolved(
            &app,
            super::Shown {
                automatic: crate::fonts::Families::default(),
                hundreds: [16.; 4],
                from: None,
                fonts_automatic: None,
                dark: false,
                automatic_dark: false,
                colors_from: None,
                system_dark: false,
                colors: 0,
            },
        );
        let paper = spec().swatch_of("paper").expect("its card");
        assert!(!paper.dark);
        assert_eq!(paper.ground, 0xfb_f8f2);
        for palette in &crate::palettes::PALETTES {
            let card = spec().swatch_of(palette.id).expect("every palette's");
            assert!(!card.dark, "{}: the system's look", palette.id);
        }
        // The look forced dark: every card that has one is dark.
        app.settings.set(THEME_KEY, "dark".into());
        super::show_resolved(
            &app,
            super::Shown {
                automatic: crate::fonts::Families::default(),
                hundreds: [16.; 4],
                from: None,
                fonts_automatic: None,
                dark: true,
                automatic_dark: false,
                colors_from: None,
                system_dark: false,
                colors: 0,
            },
        );
        let paper = spec().swatch_of("paper").unwrap();
        assert!(paper.dark);
        assert_eq!(paper.ground, 0x1f_1d1a);
    }

    /// What Automatic gives is said as Automatic's, whatever is chosen:
    /// the theme's look and Fonts from's source, not those of the choice.
    #[test]
    fn automatic_says_what_it_gives_whatever_is_chosen() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        declare(&app);
        app.settings.set(THEME_KEY, "light".into());
        app.settings.set(super::FONTS_FROM_KEY, "gtk".into());
        let declared = super::show_resolved(
            &app,
            super::Shown {
                automatic: crate::fonts::Families::default(),
                hundreds: [16.; 4],
                from: Some(skwir_platform::desktop_style::Read::gtk("GTK")),
                fonts_automatic: Some(skwir_platform::desktop_style::Read::desktop("Plasma")),
                dark: false,
                automatic_dark: true,
                colors_from: None,
                system_dark: true,
                colors: 0,
            },
        );
        assert!(declared > 0);
        let now = |key: &str| app.settings.spec(key).unwrap().constraints.now;
        assert_eq!(now(THEME_KEY), "dark", "the desktop's look");
        assert_eq!(now(super::CODE_APPEARANCE_KEY), "light", "the theme drawn");
        if skwir_platform::desktop_style::FONTS {
            assert_eq!(now(super::FONTS_FROM_KEY), "Plasma");
        }
        let theme = app.settings.spec(THEME_KEY).unwrap();
        assert_eq!(theme.choice_shown("auto").english(), "Automatic (Dark)");
    }

    /// An app whose settings name Colors from, holding `value`.
    fn holding(value: &str) -> (tempfile::TempDir, std::sync::Arc<App>) {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        declare(&app);
        app.settings.set(super::COLORS_FROM_KEY, value.into());
        (tmp, app)
    }

    #[test]
    fn a_value_highlighted_shows_until_its_list_closes() {
        use super::{COLORS_FROM_KEY as KEY, preview_highlight, previewed};
        let (_tmp, app) = holding("nord");
        assert_eq!(previewed(&app.settings, KEY), None);
        assert!(preview_highlight(KEY, Some("gruvbox")));
        assert!(
            !preview_highlight(KEY, Some("gruvbox")),
            "the same again moves nothing"
        );
        assert_eq!(previewed(&app.settings, KEY).as_deref(), Some("gruvbox"));
        assert_eq!(previewed(&app.settings, "ui.theme"), None, "another's");
        assert!(!preview_highlight("ui.theme", None), "another list closed");
        // Closed: what holds.
        let before = super::preview_revision();
        assert!(preview_highlight(KEY, None));
        assert!(super::preview_revision() > before);
        assert_eq!(previewed(&app.settings, KEY), None);
    }

    #[test]
    fn a_value_taken_shows_while_its_save_waits_and_never_after() {
        use super::{COLORS_FROM_KEY as KEY, preview_highlight, preview_pending, previewed};
        let (_tmp, app) = holding("nord");
        // Taken, in the queue: shown, and again once a list opened since
        // closes (its highlight goes, not what was taken).
        preview_pending(KEY, "gruvbox", None);
        assert_eq!(previewed(&app.settings, KEY).as_deref(), Some("gruvbox"));
        assert!(preview_highlight(KEY, Some("dracula")));
        assert_eq!(previewed(&app.settings, KEY).as_deref(), Some("dracula"));
        assert!(preview_highlight(KEY, None));
        assert_eq!(previewed(&app.settings, KEY).as_deref(), Some("gruvbox"));
        // The dialog closed with it unsent: what holds.
        assert!(super::preview_unqueued());
        assert_eq!(previewed(&app.settings, KEY), None);

        // Sent: shown while that save runs. Ended (here, a save no longer
        // the settings' own: failed or another's since), what holds is
        // shown, whatever changes it after, the dialog there or not.
        preview_pending(KEY, "gruvbox", None);
        assert!(!super::preview_sent(|key| key == KEY, Some(u64::MAX)));
        assert_eq!(previewed(&app.settings, KEY), None);
        app.settings.set(KEY, "dracula".into());
        assert_eq!(previewed(&app.settings, KEY), None);
        // Refused when sent: never saved, never shown.
        preview_pending(KEY, "gruvbox", None);
        assert!(super::preview_sent(|key| key == KEY, None));
        assert_eq!(previewed(&app.settings, KEY), None);
    }

    #[test]
    fn a_value_taken_waits_only_for_a_save_that_carries_it() {
        use std::collections::BTreeMap;
        let key = super::COLORS_FROM_KEY;
        let one = |value: &str| BTreeMap::from([(key.to_owned(), value.to_owned())]);
        // The value held taken again: nothing sent, nothing waits.
        assert_eq!(super::carried(None, &BTreeMap::new(), key, "nord"), None);
        // Queued, or in flight.
        assert_eq!(
            super::carried(None, &one("gruvbox"), key, "gruvbox"),
            Some(super::Carried::Queued)
        );
        let flight = (7, one("gruvbox"));
        assert_eq!(
            super::carried(Some(&flight), &BTreeMap::new(), key, "gruvbox"),
            Some(super::Carried::Sent(7))
        );
        assert_eq!(
            super::carried(Some(&flight), &BTreeMap::new(), key, "nord"),
            None
        );
    }

    #[test]
    fn colors_from_wears_the_palette_its_list_shows() {
        use crate::desktop_style::ColorSource;
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        declare(&app);
        app.settings.set(super::COLORS_FROM_KEY, "nord".into());
        let nord = crate::palettes::by_id("nord").unwrap();
        assert_eq!(
            ColorSource::chosen(&app.settings),
            ColorSource::Palette(nord)
        );
        assert!(super::preview_highlight(
            super::COLORS_FROM_KEY,
            Some("gruvbox")
        ));
        let gruvbox = crate::palettes::by_id("gruvbox").unwrap();
        assert_eq!(
            ColorSource::chosen(&app.settings),
            ColorSource::Palette(gruvbox)
        );
        assert_eq!(
            crate::desktop_style::palette_code(&app.settings, true),
            Some("gruvbox-dark"),
            "its code colors too"
        );
        assert_eq!(
            app.settings.text(super::COLORS_FROM_KEY).as_deref(),
            Some("nord"),
            "never saved"
        );
        assert!(super::preview_highlight(super::COLORS_FROM_KEY, None));
        assert_eq!(
            ColorSource::chosen(&app.settings),
            ColorSource::Palette(nord)
        );
    }

    /// A slider stops at its steps, in its range, whatever the pointer's
    /// place; its page is a tenth of the range, at least two steps.
    #[test]
    fn a_slider_stands_at_its_steps() {
        use super::{slider_at, slider_page, slider_value};
        let fives = SettingSpec::integer(
            "ui.test_fives",
            Words::as_written("Fives"),
            "",
            100,
            (50, 100),
        )
        .step(5)
        .slider();
        assert_eq!(slider_value(&fives, 0.), 50);
        assert_eq!(slider_value(&fives, 1.), 100);
        assert_eq!(slider_value(&fives, 0.5), 75);
        // The step nearest.
        assert_eq!(slider_value(&fives, 0.44), 70);
        assert_eq!(slider_value(&fives, 0.46), 75);
        assert_eq!(slider_value(&fives, -3.), 50);
        assert_eq!(slider_value(&fives, 9.), 100);
        for value in (50..=100).step_by(5) {
            assert_eq!(slider_value(&fives, slider_at(&fives, value)), value);
        }
        // A value off its steps (a hand's edit) is drawn where it is.
        assert!((slider_at(&fives, 87) - 0.74).abs() < 1e-6);
        assert_eq!(slider_at(&fives, 20), 0.);
        assert_eq!(slider_page(&fives), 2, "ten steps: at least two");
        let ones = SettingSpec::integer("ui.test_ones", Words::as_written("Ones"), "", 10, (0, 50))
            .slider();
        assert_eq!(slider_value(&ones, 0.5), 25);
        assert_eq!(slider_page(&ones), 5);
    }

    /// The window's grounds are as opaque as their settings say, the
    /// value under a held slider's knob first, never less than the least,
    /// and whole where the desktop asks for more contrast (ADR-119).
    #[test]
    fn the_grounds_are_as_opaque_as_chosen_unless_more_contrast_is_asked() {
        use super::{FILES_OPACITY_KEY, OPACITY_KEY, PREVIEW_OPACITY_KEY, preview_highlight};
        use crate::theme::{Contrast, Opacity};
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        declare(&app);
        let chosen = || Opacity::chosen(&app, Contrast::Normal);
        assert_eq!(chosen(), Opacity::default(), "whole by default");
        assert!(!chosen().see_through());
        app.settings.set(OPACITY_KEY, 70.into());
        app.settings.set(FILES_OPACITY_KEY, 85.into());
        assert_eq!(
            chosen(),
            Opacity {
                files: 0.85,
                preview: 1.,
                interface: 0.7
            }
        );
        app.settings.set(OPACITY_KEY, 100.into());
        app.settings.set(FILES_OPACITY_KEY, 100.into());
        app.settings.set(PREVIEW_OPACITY_KEY, 60.into());
        assert!((chosen().preview - 0.6).abs() < 1e-6);
        assert!(chosen().see_through(), "a preview alone lets it through");
        app.settings.set(OPACITY_KEY, 70.into());
        app.settings.set(FILES_OPACITY_KEY, 85.into());
        assert!(chosen().see_through());
        assert_eq!(
            Opacity::chosen(&app, Contrast::More),
            Opacity::default(),
            "more contrast keeps the window whole"
        );
        // A slider held: its knob's value, until it is let go.
        assert!(preview_highlight(OPACITY_KEY, Some("55")));
        assert!((chosen().interface - 0.55).abs() < 1e-6);
        assert!(preview_highlight(OPACITY_KEY, None));
        assert!((chosen().interface - 0.7).abs() < 1e-6);
        // A hand's value below the least is the least.
        app.settings.set(FILES_OPACITY_KEY, 10.into());
        assert!((chosen().files - 0.5).abs() < 1e-6);
    }
}
