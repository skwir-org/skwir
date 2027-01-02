//! Translate the core keymap registry (plus UI defaults) into GPUI key bindings.
//! Every binding runs one action, [`RunCommand`], which the shell routes.

use std::collections::HashMap;

use gpui::{Action, KeyBinding, Keystroke};
use skwir_core::App;
use skwir_core::keymap::UserBinding;
use skwir_core::words;
use skwir_core::words::{Folder, Words};

/// The single action every key binding maps to.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = skwir, no_json)]
pub struct RunCommand {
    pub name: String,
    pub args: serde_json::Value,
}

/// What an item of a Mac's menu bar runs (`menu_bar`): its command, with
/// its arguments, where the window is when clicked, and where the keys it
/// shows would run it when they chose it ([`run_from_the_menu`]).
/// Its keys are bound where no part of the window is ([`MENU_BAR`]), for
/// the system to show beside the item.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = skwir, no_json)]
pub struct MenuCommand {
    pub name: String,
    pub args: serde_json::Value,
    /// The keys the item shows: the latest layer's among its command's.
    pub keys: String,
}

/// The key context no part of the window says: where a menu item's keys
/// are bound, to be shown and never run as keys.
pub const MENU_BAR: &str = "MenuBar";

/// The command a menu item runs, where its keys, pressed where the
/// keyboard is now (`stack`), would run it as GPUI reads the keymap (the
/// deepest place, then the latest binding, its conditions read); `None`
/// where they would run nothing or another command: a key the terminal
/// keeps, `!restores` in the trash, nothing selected. The system offers
/// the menu every key the window lets go: chosen by its key, an item runs
/// what the keymap runs, or nothing.
pub fn menu_runs(
    keymap: &gpui::Keymap,
    item: &MenuCommand,
    stack: &[gpui::KeyContext],
) -> Option<RunCommand> {
    let strokes = item
        .keys
        .split_whitespace()
        .map(parse_keystroke)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let run = RunCommand {
        name: item.name.clone(),
        args: item.args.clone(),
    };
    let (found, _) = keymap.bindings_for_input(&strokes, stack);
    found
        .first()
        .is_some_and(|binding| binding.action().partial_eq(&run))
        .then_some(run)
}

/// Run what a menu item asks: clicked, as any command of the window (in
/// its pane, wherever the keyboard is); chosen by its key (gpui's 0106
/// tells it), where the keyboard is, as [`menu_runs`] says.
pub fn run_from_the_menu(item: &MenuCommand, window: &mut gpui::Window, cx: &mut gpui::App) {
    let run = if cx.menu_action_by_key() {
        let stack = window.context_stack();
        menu_runs(&cx.key_bindings().borrow(), item, &stack)
    } else {
        Some(RunCommand {
            name: item.name.clone(),
            args: item.args.clone(),
        })
    };
    if let Some(run) = run {
        window.dispatch_action(Box::new(run), cx);
    }
}

/// Key context of the window root: bindings with no `when` live here, so
/// deeper contexts (the text input) win on collisions.
/// The system whose key conventions the window follows, as gpui names
/// it: `secondary-` is Cmd on macOS and Ctrl elsewhere. Skwir is built
/// for the system it runs on, so the target answers.
pub const HOST_OS: gpui::OperatingSystem = if cfg!(target_os = "macos") {
    gpui::OperatingSystem::Mac
} else if cfg!(target_os = "windows") {
    gpui::OperatingSystem::Windows
} else if cfg!(target_os = "freebsd") {
    gpui::OperatingSystem::FreeBsd
} else {
    gpui::OperatingSystem::Linux
};

/// A keystroke as Skwir's keymap writes it, `secondary-` this system's.
pub fn parse_keystroke(source: &str) -> Result<Keystroke, gpui::InvalidKeystrokeError> {
    Keystroke::parse_with_os(source, HOST_OS)
}

/// A keystroke written as the keymap reads it back.
pub fn unparse(stroke: &Keystroke) -> String {
    stroke.unparse(HOST_OS)
}

/// Whether `held` holds this system's secondary modifier: Cmd on macOS,
/// Ctrl elsewhere.
pub fn secondary(held: &gpui::Modifiers) -> bool {
    if HOST_OS == gpui::OperatingSystem::Mac {
        held.platform
    } else {
        held.control
    }
}

/// A binding of `keys`, as the keymap writes them, to `action` in
/// `context`; `None` when the keys do not parse.
pub fn binding<A: Action>(keys: &str, action: A, context: Option<&str>) -> Option<KeyBinding> {
    KeyBinding::new_for_os(keys, action, context, HOST_OS)
        .inspect_err(|error| tracing::warn!(keys, %error, "a binding that does not parse"))
        .ok()
}

pub const ROOT: &str = "Shell";
pub const PANE: &str = "Pane";
pub const ADDRESS: &str = "AddressBar";
pub const PALETTE: &str = "Palette";
pub const CONFIRM: &str = "Confirm";
/// A modal dialog's frame, about every dialog that asks (`modal::modal`):
/// Escape that nothing in it took answers no (`ui.dismiss`), deeper than
/// what Escape does in the window behind it.
pub const MODAL: &str = "Modal";
pub const PEEK: &str = "Peek";
/// A viewer's window (`skwir view`, ADR-151, 4): its card, the file's
/// bar and its preview.
pub const VIEWER: &str = "Viewer";
pub const READER: &str = "DocumentReader";
/// A preview with something to find in and copy from (a document, a
/// structured preview): the same keys, one command each, whichever.
pub const PREVIEW: &str = "Preview";
/// A preview's find field and its buttons.
pub const PREVIEW_FIND: &str = "PreviewFind";
pub const IMAGE: &str = "ImagePreview";
/// A map preview, once clicked: arrows move it, the zoom keys zoom it.
pub const MAP: &str = "MapPreview";
/// A 3D model's preview, once clicked: arrows turn it, Shift and the
/// arrows move it, the zoom keys zoom it.
pub const MODEL: &str = "ModelPreview";
/// The pinned player's dock.
pub const PLAYER: &str = "Player";
/// The bar answering another program's dialog (`chooser.rs`, ADR-141).
pub const CHOOSER: &str = "Chooser";
/// Activity open above the footer, once `ui.activity` gave it the
/// keyboard (`activity::panel`): Escape gives the keyboard back, and
/// Activity stays open.
pub const ACTIVITY: &str = "Activity";
pub const REVIEW: &str = "Review";
/// `ui.choose`'s picker.
pub const CHOOSE: &str = "Choose";
/// A form a plugin asks the user to fill (`crate::form`).
pub const FORM: &str = "Form";
/// The tag editor (`tags.rs`).
pub const TAG_EDITOR: &str = "TagEditor";
/// The terminal panel: it takes every key the window binds, but these.
pub const TERMINAL: &str = "Terminal";

/// What still reaches the window from the terminal: the key that closes
/// the panel, and the palette, from which everything else can be run. Every
/// other key bound anywhere in the window belongs to the shell and its
/// programs while the terminal has the keyboard (Tab completes, Ctrl+L
/// clears, F-keys drive a file manager). `install` shadows them: every
/// binding that names no place (`names_no_place`), one the root's flags
/// make run included (`planning`), but a chord with Cmd (a Mac's ⌘W, ⌘Q,
/// ⌘T; the Super key elsewhere), which no terminal program reads
/// (`terminal::key_of`): it stays the window's, as in Terminal.app, by key
/// and from a Mac's menu bar ([`reaches_the_terminal`]).
const TERMINAL_PASSTHROUGH: [&str; 2] = ["ui.terminal", "ui.palette"];

/// Whether `keys`, bound to the window, are the terminal's while it has the
/// keyboard ([`TERMINAL_PASSTHROUGH`]): all but those that close it or
/// open the palette, and a chord with Cmd, which the terminal never reads.
fn reaches_the_terminal(keys: &str, command: &str) -> bool {
    let with_cmd = keys
        .split_whitespace()
        .next()
        .and_then(|first| parse_keystroke(first).ok())
        .is_some_and(|stroke| stroke.modifiers.platform);
    !with_cmd && !TERMINAL_PASSTHROUGH.contains(&command)
}
pub const BULK: &str = "BulkRename";
/// The case of the bulk rename, its values side by side or a dropdown:
/// the arrows step it (`renamebulk::case_control`).
pub const BULK_CASE: &str = "BulkCase";
/// The files of an archive or a message, as its preview lists them: the
/// arrows walk them and the member reached is previewed (`members.rs`).
pub const MEMBERS: &str = "PreviewMembers";
/// A member shown under its container's view, and that view: Escape
/// closes the member (`members.rs`).
pub const MEMBER: &str = "PreviewMember";
pub const MENU: &str = "ContextMenu";
/// A structured preview's content (`inspector.rs`).
pub const INSPECTOR: &str = "Inspector";
/// A text read where it is shown (`text_view.rs`): the keys scroll it.
pub const TEXT: &str = "PreviewText";
/// What the preview plays.
pub const MEDIA: &str = "MediaPlayer";
/// A player's volume, its slider in the speaker's popup
/// (`media::volume_control`): Up and Down, Right and Left step it, Home
/// and End take it to its ends.
pub const VOLUME: &str = "VolumeSlider";
/// The preview on the whole screen (`fullscreen.rs`).
pub const FULLSCREEN: &str = "Fullscreen";
/// A picture on the whole screen, which plays as a slideshow.
pub const SLIDESHOW: &str = "Slideshow";
/// The sidebar while it has the keyboard (F6): the arrows walk its groups
/// and places (`sidebar.rs`).
pub const SIDEBAR: &str = "Sidebar";
/// A pane's view buttons, one of which has the keyboard, or the one
/// button that stands for them: the Menu key says which views have one
/// and whether Up stands after Back and Forward (`address::view_control`).
pub const VIEW_BUTTONS: &str = "ViewButtons";
/// The timeline's bars, once clicked or reached by F6: the arrows go
/// from bar to bar, Enter lists the bars chosen (`timeline.rs`).
pub const TIMELINE: &str = "Timeline";

/// A binding as the palette shows it: keys and command name. Only the
/// bindings that can run are hints: one a later layer hides is not.
#[derive(Clone, Debug)]
pub struct KeyHint {
    pub keys: String,
    pub command: String,
    pub args: serde_json::Value,
    /// The GPUI context predicate the binding is active in.
    pub context: String,
    pub layer: Layer,
}

/// Every binding's hint, and which are each command's: every button drawn
/// asks for its shortcut at each frame (a menu of folders, five hundred
/// times), which scanned every binding. Read only for a window, as it is
/// (`named_in`): a key of a dialog's window is named there alone.
#[derive(Clone, Default)]
pub struct Hints {
    all: Vec<KeyHint>,
    /// Whether each works in a window of the user's own, and in one
    /// answering another program's dialog (`works_in_window`).
    windows: Vec<[bool; 2]>,
    by_command: HashMap<String, Vec<usize>>,
}

impl Hints {
    pub fn new(all: Vec<KeyHint>) -> Self {
        let mut by_command: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, hint) in all.iter().enumerate() {
            by_command.entry(hint.command.clone()).or_default().push(i);
        }
        let windows = all
            .iter()
            .map(|hint| [false, true].map(|choosing| works_in_window(&hint.context, choosing)))
            .collect();
        Hints {
            all,
            windows,
            by_command,
        }
    }

    /// The hints a window names, in their order: one answering another
    /// program's dialog (`choosing`) its own keys too, a window of the
    /// user's own never those. What names a key (the palette, the menus,
    /// the buttons' tooltips, F1, the strip of a sequence) reads them so.
    pub fn named_in(&self, choosing: bool) -> impl Iterator<Item = &KeyHint> + Clone {
        let at = usize::from(choosing);
        self.all
            .iter()
            .zip(&self.windows)
            .filter(move |(_, windows)| windows[at])
            .map(|(hint, _)| hint)
    }

    /// The hints of `command` a window names (`named_in`), in the order
    /// of all of them.
    pub fn of<'a>(&'a self, command: &str, choosing: bool) -> impl Iterator<Item = &'a KeyHint> {
        let at = usize::from(choosing);
        self.by_command
            .get(command)
            .into_iter()
            .flatten()
            .filter(move |&&i| self.windows[i][at])
            .map(|&i| &self.all[i])
    }
}

/// Whether a binding of `context` works in a window answering another
/// program's dialog (`choosing`), or in one of the user's own: what its
/// root and its places say for as long as it is one (`Dialog`), the one
/// condition a window holds whatever has the keyboard. A binding that says
/// `choosing` (a dialog's Cancel, its copy of the filter's Escape) works
/// in a dialog's window alone; one that says neither, in both.
pub fn works_in_window(context: &str, choosing: bool) -> bool {
    predicate_holds(context, &|token| (token == "choosing").then_some(choosing))
}

/// Bindings the shell always needs, independent of plugins: every `ui.*`
/// command the shell owns has its key here, so disabling a plugin never
/// takes the palette or Quit with it, and so do the core's commands no
/// plugin is about (hidden files, the filter). Keys for the other core and
/// plugin commands are the plugins' (ops-basic binds the file operations).
const BUILTIN: &[(&str, &str, Option<&str>)] = &[
    (
        "f2",
        "ui.rename_prompt",
        Some("pane single !restores !opens"),
    ),
    // Into the folder shown, like Ctrl+V: a search or the shelf has none.
    ("secondary-shift-n", "ui.mkdir_prompt", Some("pane folder")),
    // In the Folders pane, in the folder under the cursor (ADR-154, 7).
    ("secondary-shift-n", "ui.mkdir_prompt", Some("pane folders")),
    // A new place where the location makes them (a tag's: a tag in it).
    ("secondary-shift-n", "ui.create_here", Some("pane creates")),
    ("secondary-l", "ui.focus_address", None),
    ("secondary-shift-p", "ui.palette", None),
    // Chrome's key for its downloads (Ctrl+J is Jump's).
    ("secondary-shift-j", "ui.activity", None),
    // Beside Undo's Ctrl+Z: what a right click on the footer's Undo does.
    ("secondary-alt-z", "ui.undo_history", None),
    ("secondary-q", "ui.quit", None),
    // Beside Ctrl+W's tab, as in browsers (ADR-122).
    ("secondary-shift-w", "ui.close_window", None),
    ("ctrl-h", "toggle_hidden", None),
    // Dolphin's key for it, beside GNOME's.
    ("alt-.", "toggle_hidden", None),
    ("f9", "ui.toggle_sidebar", None),
    // The tree of folders under the places (ADR-154): Dolphin's F7.
    ("f7", "ui.toggle_folders", None),
    // The keyboard into the sidebar, and back to the files.
    ("f6", "ui.focus_next_part", None),
    ("escape", "ui.focus_pane", Some("sidebar")),
    // A panel over the files goes, from wherever Escape does nothing else.
    ("escape", "ui.dismiss_floating_panel", Some("floats")),
    ("escape", "ui.focus_pane", Some("timeline")),
    ("escape", "ui.focus_pane", Some("activity")),
    // Back to the files from every part of the window (issue #36): the
    // preview's, the pinned player's. Not in peek, a viewer, the whole
    // screen or another program's dialog, whose Escape closes them (a
    // place left out is named by its context: `!Peek`).
    ("escape", "ui.focus_pane", Some("player")),
    (
        "escape",
        "ui.focus_pane",
        Some("preview !Peek !Viewer !Fullscreen !choosing"),
    ),
    (
        "escape",
        "ui.focus_pane",
        Some("image !Peek !Viewer !Fullscreen !choosing"),
    ),
    (
        "escape",
        "ui.focus_pane",
        Some("map !Peek !Viewer !Fullscreen !choosing"),
    ),
    (
        "escape",
        "ui.focus_pane",
        Some("model !Peek !Viewer !Fullscreen !choosing"),
    ),
    ("enter", "ui.timeline_list", Some("timeline")),
    ("tab", "ui.toolbar_next", None),
    ("shift-tab", "ui.toolbar_prev", None),
    // Tab completes a path or a place typed in the address, while there
    // is something to complete; else it walks on, as everywhere.
    ("tab", "ui.omnibox_complete", Some("address completes")),
    // So does a dialog's Save as, the folder typed; Alt+Up goes to the
    // folder above there, as it does in the files.
    ("tab", "ui.form_complete", Some("form completes")),
    ("alt-up", "ui.form_up", Some("form")),
    // Where else the address field's words could search; a recent search
    // forgotten (ADR-098).
    ("alt-down", "ui.omnibox_scopes", Some("address")),
    ("shift-delete", "ui.omnibox_forget", Some("address")),
    ("enter", "ui.toolbar_activate", Some("toolbar_button")),
    ("space", "ui.toolbar_activate", Some("toolbar_button")),
    ("escape", "ui.toolbar_close", Some("toolbar_popup")),
    // A popup's rows are buttons: the arrows walk them as Tab does, and
    // Home and End reach its ends.
    ("down", "ui.toolbar_next", Some("toolbar_popup")),
    ("up", "ui.toolbar_prev", Some("toolbar_popup")),
    ("home", "ui.toolbar_first", Some("toolbar_popup")),
    ("end", "ui.toolbar_last", Some("toolbar_popup")),
    // A setting's values on one row of a popup, or its tiles: Left and
    // Right walk them too (`toolbar::CHOICE`).
    ("left", "ui.toolbar_prev", Some("toolbar_button choice")),
    ("right", "ui.toolbar_next", Some("toolbar_button choice")),
    ("escape", "ui.preview_find_close", Some("preview_find")),
    ("secondary-,", "ui.settings", None),
    ("f1", "ui.shortcuts", None),
    // In a field that says what it takes: that, its keys one F1 further
    // (ADR-137).
    ("f1", "ui.field_reference", Some("reference")),
    // What a field offers as it is typed, or the row the arrows lit in
    // its list: Tab takes it; else Tab goes on to the next control.
    ("tab", "ui.field_complete", Some("offers")),
    // GNOME's key for the shortcuts window. GPUI leaves out the Shift a
    // symbol took, so Ctrl+Shift+/ (or wherever `?` is) arrives as `ctrl-?`.
    ("secondary-?", "ui.shortcuts", None),
    ("escape", "ui.shortcuts", Some("shortcuts")),
    ("escape", "ui.menu_close", Some("menu")),
    ("up", "ui.menu_up", Some("menu")),
    ("down", "ui.menu_down", Some("menu")),
    // Tab walks a menu's rows as the arrows do, as GTK's menus take it:
    // never the dialog or the window behind it, the menu left open there
    // without the keyboard (a text field's menu in a prompt).
    ("tab", "ui.menu_down", Some("menu")),
    ("shift-tab", "ui.menu_up", Some("menu")),
    ("home", "ui.menu_first", Some("menu")),
    ("end", "ui.menu_last", Some("menu")),
    ("right", "ui.menu_expand", Some("menu")),
    ("left", "ui.menu_collapse", Some("menu")),
    ("enter", "ui.menu_activate", Some("menu")),
    ("space", "ui.menu_activate", Some("menu")),
    ("escape", "ui.settings_close", Some("settings")),
    ("tab", "ui.settings_next", Some("settings")),
    ("shift-tab", "ui.settings_prev", Some("settings")),
    ("secondary-f", "ui.settings_search", Some("settings")),
    ("enter", "ui.settings_enter", Some("settings_nav")),
    ("right", "ui.settings_enter", Some("settings_nav")),
    ("secondary-c", "ui.preview_copy", Some("preview")),
    ("secondary-a", "ui.preview_select_all", Some("preview")),
    ("secondary-f", "ui.preview_find", Some("preview")),
    ("ctrl-space", "ui.cursor_toggle", Some("pane")),
    // The keyboard's way to what a right-click opens.
    ("shift-f10", "ui.context_menu", Some("pane")),
    ("menu", "ui.context_menu", Some("pane")),
    // What the middle button does to a folder: a tab behind this one.
    ("secondary-enter", "tab.open", Some("pane selection")),
    ("enter", "ui.accept", Some("confirm")),
    ("escape", "ui.dismiss", Some("confirm")),
    // A modal dialog (a question, a prompt, a form, a picker): Escape
    // that nothing in it takes (its field's, its context's) answers no, as
    // a press outside it does (`modal::modal`), wherever its keyboard is, a
    // button or a switch of it included. Bound there, deeper than what
    // Escape does in the window behind it (a plan's, another program's
    // dialog's Cancel), so the dialog goes first.
    ("escape", "ui.dismiss", Some("modal")),
    // What is open inside a dialog or the window takes Escape before it,
    // where it hangs: its own key context says `lists` while its list
    // shows, and answers `ui.toolbar_close` (the bulk rename's case here,
    // the bar of another program's dialog below). Never a key listener,
    // which gpui runs after every binding, the dialog's included.
    ("escape", "ui.toolbar_close", Some("bulk_case lists")),
    // A plan being worked out for what was asked (`shell/planning.rs`):
    // Escape lets it go, where nothing nearer takes Escape.
    ("escape", "ui.plan_cancel", Some("planning")),
    ("space", "ui.peek", Some("pane")),
    // The space bar with Shift is Space whatever the layout types there (a
    // narrow no-break space on French Ergo-L): gpui patch 0039, on Linux.
    ("ctrl-shift-space", "ui.toggle_preview", None),
    // F3 splits and F11 shows the side panel, as in Dolphin; inside a
    // document F3 stays "next match", the deeper context wins.
    ("f11", "ui.toggle_preview", None),
    // Windows' and KDE's Properties first, the one menus name; then
    // GNOME's and a Mac's Get Info.
    ("alt-enter", "ui.properties", None),
    ("secondary-i", "ui.properties", None),
    // The address field on the folder shown alone (Ctrl+F, the query
    // plugin's, looks below it too): its words filter it as typed.
    ("ctrl-shift-f", "ui.filter", None),
    ("f3", "ui.split", None),
    ("space", "ui.peek_close", Some("peek")),
    ("escape", "ui.peek_close", Some("peek")),
    // A viewer's window closes as a dialog does (ADR-151, 4).
    ("escape", "ui.close_window", Some("viewer")),
    ("secondary-w", "ui.close_window", Some("viewer")),
    // It goes back to the file a document's link was followed from, and
    // forward again, by the file manager's keys: its own program has no
    // plugin binding them there (ADR-151, 4, issue #31).
    ("alt-left", "back", Some("viewer")),
    ("alt-right", "forward", Some("viewer")),
    ("back", "back", Some("viewer")),
    ("forward", "forward", Some("viewer")),
    ("secondary-shift-d", "ui.split", None),
    ("tab", "ui.focus_other_pane", Some("pane split")),
    ("shift-tab", "ui.focus_other_pane", Some("pane split")),
    // F5 refreshes whatever the window shows; with Shift it sends the
    // selection across a split, as F6 moves it.
    ("shift-f5", "ui.copy_other", Some("pane split selection")),
    ("shift-f6", "ui.move_other", Some("pane split selection")),
    // Asked, as a drop asks: what a plugin offers too (Extract Here).
    ("shift-f7", "ui.give_other", Some("pane split selection")),
    ("ctrl-shift-o", "ui.terminal_links", Some("terminal")),
    // Every terminal's copy and paste: Ctrl+C and Ctrl+V are the
    // program's. Unbound, Ctrl+Shift+C reached it as Ctrl+C.
    ("ctrl-shift-c", "ui.terminal_copy", Some("terminal")),
    ("ctrl-shift-v", "ui.terminal_paste", Some("terminal")),
    ("ctrl-shift-a", "ui.terminal_select_all", Some("terminal")),
    // The selection's paths at the terminal's prompt, from the files or
    // the terminal, as Midnight Commander puts a path on its command line.
    // In the terminal it was Enter to the program.
    (
        "ctrl-shift-enter",
        "ui.terminal_paths",
        Some("pane|terminal"),
    ),
    // The terminal's menu from the keyboard. Shift+F10 stays the
    // program's, as the other F-keys are.
    ("menu", "ui.terminal_menu", Some("terminal")),
    // Escape in the terminal: the links labelled stop being, else the
    // program gets it. Bound there, deeper than what Escape does in the
    // window (a plan's, at its root), never taken by its key listener,
    // which gpui runs after every binding.
    ("escape", "ui.terminal_escape", Some("terminal")),
    ("enter", "ui.review_apply", Some("review")),
    ("escape", "ui.review_cancel", Some("review")),
    // A plan whose steps carry marks (ADR-095, 3): Space keeps or leaves
    // out the step the arrows are on; a footer's button keeps Space. Alt+U
    // leaves out the unsure, or keeps them once none of them is kept.
    ("space", "ui.review_toggle", Some("review")),
    // The names a plan found taken: the name the row keeps beside.
    ("f2", "ui.review_name", Some("review")),
    ("alt-u", "ui.review_unsure", Some("review")),
    ("alt-a", "ui.choose_option", Some("choose")),
    ("secondary-enter", "ui.tag_editor_apply", Some("tag_editor")),
    ("tab", "ui.rename_bulk_next", Some("bulk")),
    ("shift-tab", "ui.rename_bulk_prev", Some("bulk")),
    ("secondary-k", "ui.rename_bulk_case", Some("bulk")),
];

/// Builtin bindings that carry arguments (`keys, command, args json, when`).
const BUILTIN_ARGS: &[(&str, &str, &str, Option<&str>)] = &[
    // The list under a field (ADR-137): the arrows move its highlight,
    // the keyboard staying in the field.
    ("down", "ui.field_complete", r#"{"step":1}"#, Some("lists")),
    ("up", "ui.field_complete", r#"{"step":-1}"#, Some("lists")),
    // A popup's submenu, open beside its row: the arrows walk its rows,
    // Home and End reach its ends, Left and Escape go back to its row
    // (`ui.toolbar_submenu`), as a context menu's do.
    (
        "down",
        "ui.toolbar_submenu",
        r#"{"step":1}"#,
        Some("toolbar_submenu"),
    ),
    (
        "up",
        "ui.toolbar_submenu",
        r#"{"step":-1}"#,
        Some("toolbar_submenu"),
    ),
    (
        "home",
        "ui.toolbar_submenu",
        r#"{"end":false}"#,
        Some("toolbar_submenu"),
    ),
    (
        "end",
        "ui.toolbar_submenu",
        r#"{"end":true}"#,
        Some("toolbar_submenu"),
    ),
    (
        "left",
        "ui.toolbar_submenu",
        r#"{"back":true}"#,
        Some("toolbar_submenu"),
    ),
    // On the row that opens it, Right opens it, as Enter and Space do
    // (`toolbar::SUBMENU`).
    (
        "right",
        "ui.toolbar_submenu",
        r#"{"here":true}"#,
        Some("toolbar_button submenu"),
    ),
    (
        "escape",
        "ui.toolbar_submenu",
        r#"{"back":true}"#,
        Some("toolbar_submenu"),
    ),
    // A setting of a submenu (Sort by's direction), one stop: Left and
    // Right choose the value before or after, Left from the first goes
    // back, as on a context menu's setting; Enter and Space the next one,
    // round (`toolbar::FlyRow::Choice`).
    (
        "left",
        "ui.toolbar_submenu",
        r#"{"value":-1}"#,
        Some("toolbar_choice"),
    ),
    (
        "right",
        "ui.toolbar_submenu",
        r#"{"value":1}"#,
        Some("toolbar_choice"),
    ),
    (
        "enter",
        "ui.toolbar_submenu",
        r#"{"value":0}"#,
        Some("toolbar_choice"),
    ),
    (
        "space",
        "ui.toolbar_submenu",
        r#"{"value":0}"#,
        Some("toolbar_choice"),
    ),
    // The timeline's bars: one at a time, Shift extending what is chosen,
    // the page keys a window of them.
    (
        "left",
        "ui.timeline_cursor",
        r#"{"by":-1}"#,
        Some("timeline"),
    ),
    (
        "right",
        "ui.timeline_cursor",
        r#"{"by":1}"#,
        Some("timeline"),
    ),
    (
        "shift-left",
        "ui.timeline_cursor",
        r#"{"by":-1,"extend":true}"#,
        Some("timeline"),
    ),
    (
        "shift-right",
        "ui.timeline_cursor",
        r#"{"by":1,"extend":true}"#,
        Some("timeline"),
    ),
    (
        "home",
        "ui.timeline_cursor",
        r#"{"to":"first"}"#,
        Some("timeline"),
    ),
    (
        "end",
        "ui.timeline_cursor",
        r#"{"to":"last"}"#,
        Some("timeline"),
    ),
    (
        "shift-home",
        "ui.timeline_cursor",
        r#"{"to":"first","extend":true}"#,
        Some("timeline"),
    ),
    (
        "shift-end",
        "ui.timeline_cursor",
        r#"{"to":"last","extend":true}"#,
        Some("timeline"),
    ),
    (
        "pageup",
        "ui.timeline_pan",
        r#"{"toward":"earlier"}"#,
        Some("timeline"),
    ),
    (
        "pagedown",
        "ui.timeline_pan",
        r#"{"toward":"later"}"#,
        Some("timeline"),
    ),
    // The lists one picks from while typing (the palette, a choice, a
    // form's, the tag editor, the address's suggestions, a long list of
    // choices in Settings): one command, the same
    // keys, the arrows round their ends, the page keys a page at a time.
    // What a question lists before deleting scrolls by the same keys.
    (
        "up",
        "ui.list_move",
        r#"{"delta":-1}"#,
        Some("palette|choose|form|tag_editor|address|review|confirm|setting_choices"),
    ),
    (
        "down",
        "ui.list_move",
        r#"{"delta":1}"#,
        Some("palette|choose|form|tag_editor|address|review|confirm|setting_choices"),
    ),
    (
        "pageup",
        "ui.list_move",
        r#"{"to":"page_up"}"#,
        Some("palette|choose|form|tag_editor|address|review|confirm|setting_choices"),
    ),
    // A grid one picks from (a form's icons): Left and Right along its
    // rows, Up and Down from row to row. A field typed in keeps them.
    (
        "left",
        "ui.list_move",
        r#"{"across":-1}"#,
        Some("form lists"),
    ),
    (
        "right",
        "ui.list_move",
        r#"{"across":1}"#,
        Some("form lists"),
    ),
    (
        "pagedown",
        "ui.list_move",
        r#"{"to":"page_down"}"#,
        Some("palette|choose|form|tag_editor|address|review|confirm|setting_choices"),
    ),
    // The cursor in the file list (`ui.cursor`): the arrows select what
    // they reach, Shift extends, Ctrl moves the cursor alone (and
    // Ctrl+Space, `ui.cursor_toggle`, selects or deselects what it is on).
    ("up", "ui.cursor", r#"{"to":"up"}"#, Some("pane")),
    ("down", "ui.cursor", r#"{"to":"down"}"#, Some("pane")),
    // The names a copy, a move or a link found taken: the row's choice.
    (
        "left",
        "ui.review_choose",
        r#"{"delta":-1}"#,
        Some("review"),
    ),
    (
        "right",
        "ui.review_choose",
        r#"{"delta":1}"#,
        Some("review"),
    ),
    // The case of the bulk rename: a row of its values, which the arrows
    // step as a form's row and a setting's do.
    (
        "left",
        "ui.rename_bulk_case",
        r#"{"delta":-1}"#,
        Some("bulk_case"),
    ),
    (
        "up",
        "ui.rename_bulk_case",
        r#"{"delta":-1}"#,
        Some("bulk_case"),
    ),
    (
        "right",
        "ui.rename_bulk_case",
        r#"{"delta":1}"#,
        Some("bulk_case"),
    ),
    (
        "down",
        "ui.rename_bulk_case",
        r#"{"delta":1}"#,
        Some("bulk_case"),
    ),
    ("left", "ui.cursor", r#"{"to":"left"}"#, Some("pane")),
    ("right", "ui.cursor", r#"{"to":"right"}"#, Some("pane")),
    ("home", "ui.cursor", r#"{"to":"home"}"#, Some("pane")),
    ("end", "ui.cursor", r#"{"to":"end"}"#, Some("pane")),
    ("pageup", "ui.cursor", r#"{"to":"page_up"}"#, Some("pane")),
    (
        "pagedown",
        "ui.cursor",
        r#"{"to":"page_down"}"#,
        Some("pane"),
    ),
    (
        "shift-up",
        "ui.cursor",
        r#"{"to":"up","step":"extend"}"#,
        Some("pane"),
    ),
    (
        "shift-down",
        "ui.cursor",
        r#"{"to":"down","step":"extend"}"#,
        Some("pane"),
    ),
    (
        "shift-left",
        "ui.cursor",
        r#"{"to":"left","step":"extend"}"#,
        Some("pane"),
    ),
    (
        "shift-right",
        "ui.cursor",
        r#"{"to":"right","step":"extend"}"#,
        Some("pane"),
    ),
    (
        "shift-home",
        "ui.cursor",
        r#"{"to":"home","step":"extend"}"#,
        Some("pane"),
    ),
    (
        "shift-end",
        "ui.cursor",
        r#"{"to":"end","step":"extend"}"#,
        Some("pane"),
    ),
    (
        "ctrl-up",
        "ui.cursor",
        r#"{"to":"up","step":"move"}"#,
        Some("pane"),
    ),
    (
        "ctrl-down",
        "ui.cursor",
        r#"{"to":"down","step":"move"}"#,
        Some("pane"),
    ),
    (
        "ctrl-left",
        "ui.cursor",
        r#"{"to":"left","step":"move"}"#,
        Some("pane"),
    ),
    (
        "ctrl-right",
        "ui.cursor",
        r#"{"to":"right","step":"move"}"#,
        Some("pane"),
    ),
    (
        "ctrl-home",
        "ui.cursor",
        r#"{"to":"home","step":"move"}"#,
        Some("pane"),
    ),
    (
        "ctrl-end",
        "ui.cursor",
        r#"{"to":"end","step":"move"}"#,
        Some("pane"),
    ),
    // Peek walks the files in their order.
    ("left", "ui.cursor", r#"{"to":"previous"}"#, Some("peek")),
    ("up", "ui.cursor", r#"{"to":"previous"}"#, Some("peek")),
    ("right", "ui.cursor", r#"{"to":"next"}"#, Some("peek")),
    ("down", "ui.cursor", r#"{"to":"next"}"#, Some("peek")),
    // A viewer's window steps through its folder, or the files it was
    // given (ADR-151, 4).
    ("left", "ui.viewer_step", r#"{"delta":-1}"#, Some("viewer")),
    ("up", "ui.viewer_step", r#"{"delta":-1}"#, Some("viewer")),
    ("right", "ui.viewer_step", r#"{"delta":1}"#, Some("viewer")),
    ("down", "ui.viewer_step", r#"{"delta":1}"#, Some("viewer")),
    // Answering another program's dialog, Escape cancels it, as a
    // dialog's does, wherever the keyboard is in its window, whose root
    // says `choosing`. What is open or typed there takes it first: a
    // modal dialog (`modal`, above), a menu, a popup, a list of the bar,
    // the address edited (the field's own), a filter and a name typed
    // (below), and a plan being made, which lets go; a selection does not.
    // In the files, before the pane's own Escape; in the sidebar and the
    // timeline, before theirs, which only give the keyboard back to the
    // files. Each of these says `choosing` and `planning` itself
    // (`placed`, `Dialog`): gpui runs the deepest binding, so the plan's
    // there is its own, not the root's. They come after a scheme's keys
    // that would hide them (vim's Escape in the files: `specs`,
    // `dialog_after_schemes`). The Save dialog's name field,
    // whose own Escape is deeper still, lets the key go on to these
    // (`TextInput::let_escape_go_on`).
    (
        "escape",
        "ui.chooser_cancel",
        "{}",
        Some("choosing !planning"),
    ),
    (
        "escape",
        "ui.chooser_cancel",
        "{}",
        Some("pane choosing !planning"),
    ),
    (
        "escape",
        "ui.chooser_cancel",
        "{}",
        Some("sidebar choosing !planning"),
    ),
    (
        "escape",
        "ui.chooser_cancel",
        "{}",
        Some("timeline choosing !planning"),
    ),
    (
        "escape",
        "ui.plan_cancel",
        "{}",
        Some("pane choosing planning"),
    ),
    (
        "escape",
        "ui.plan_cancel",
        "{}",
        Some("sidebar choosing planning"),
    ),
    (
        "escape",
        "ui.plan_cancel",
        "{}",
        Some("timeline choosing planning"),
    ),
    // A list of the bar open (a filter's, a choice's), Escape closes it.
    ("escape", "ui.toolbar_close", "{}", Some("chooser lists")),
    // Ctrl+Q there is the dialog's Cancel, which Quit is not offered
    // beside (ADR-144, 1): wherever the keyboard is in that window, whose
    // root says `choosing` too. After Ctrl+Q's Quit, which it wins over
    // there, and after Escape, which the Cancel button names.
    ("secondary-q", "ui.chooser_cancel", "{}", Some("choosing")),
    // Ctrl+G there goes to the folder of the window used last (ADR-157),
    // as other desktops' dialogs go to a file manager's.
    (
        "secondary-g",
        "ui.chooser_last_window",
        "{}",
        Some("choosing"),
    ),
    // A pane filtered by name shows everything again before Escape
    // deselects (`select_none`, the plugins' binding).
    ("escape", "filter", "{}", Some("pane filtered")),
    // The sidebar over the files goes before either: it is on top, and the
    // files have the keyboard still once F9 opened it.
    (
        "escape",
        "ui.dismiss_floating_panel",
        "{}",
        Some("pane floats"),
    ),
    // And in a dialog's window, before its Cancel whatever scheme is on:
    // there the dialog's keys come after a scheme's (`dialog_after_schemes`),
    // which the one above does not.
    ("escape", "filter", "{}", Some("pane choosing filtered")),
    // In a dialog's window, a name typed to reach a file goes before the
    // dialog does (the user's choice, 2026-11-19): after those above.
    ("escape", "ui.type_end", "{}", Some("pane choosing typing")),
    // Escape only closes About: bound with arguments of its own, it is not
    // named beside About in the palette (`keys_for` matches them).
    ("escape", "ui.about", r#"{"close":true}"#, Some("about")),
    // The address field's dropdown: the keyboard stays in the field.
    (
        "alt-enter",
        "ui.omnibox_submit",
        r#"{"everywhere":true}"#,
        Some("address"),
    ),
    (
        "shift-enter",
        "ui.omnibox_submit",
        r#"{"open":true}"#,
        Some("address"),
    ),
    // The sidebar's keys, its places walked as the file list's rows.
    ("up", "ui.sidebar_key", r#"{"key":"up"}"#, Some("sidebar")),
    (
        "down",
        "ui.sidebar_key",
        r#"{"key":"down"}"#,
        Some("sidebar"),
    ),
    (
        "home",
        "ui.sidebar_key",
        r#"{"key":"first"}"#,
        Some("sidebar"),
    ),
    (
        "end",
        "ui.sidebar_key",
        r#"{"key":"last"}"#,
        Some("sidebar"),
    ),
    (
        "left",
        "ui.sidebar_key",
        r#"{"key":"left"}"#,
        Some("sidebar"),
    ),
    (
        "right",
        "ui.sidebar_key",
        r#"{"key":"right"}"#,
        Some("sidebar"),
    ),
    (
        "enter",
        "ui.sidebar_key",
        r#"{"key":"open"}"#,
        Some("sidebar"),
    ),
    (
        "space",
        "ui.sidebar_key",
        r#"{"key":"open"}"#,
        Some("sidebar"),
    ),
    (
        "ctrl-enter",
        "ui.sidebar_key",
        r#"{"key":"tab"}"#,
        Some("sidebar"),
    ),
    (
        "menu",
        "ui.sidebar_key",
        r#"{"key":"menu"}"#,
        Some("sidebar"),
    ),
    (
        "shift-f10",
        "ui.sidebar_key",
        r#"{"key":"menu"}"#,
        Some("sidebar"),
    ),
    (
        "alt-up",
        "ui.sidebar_key",
        r#"{"key":"move_up"}"#,
        Some("sidebar"),
    ),
    (
        "alt-down",
        "ui.sidebar_key",
        r#"{"key":"move_down"}"#,
        Some("sidebar"),
    ),
    (
        "f2",
        "ui.sidebar_key",
        r#"{"key":"rename"}"#,
        Some("sidebar"),
    ),
    (
        "delete",
        "ui.sidebar_key",
        r#"{"key":"remove"}"#,
        Some("sidebar"),
    ),
    // What the view buttons' right-click opens: which views have one.
    (
        "menu",
        "ui.toolbar_menu",
        r#"{"kind":"view_buttons"}"#,
        Some("view_buttons"),
    ),
    (
        "shift-f10",
        "ui.toolbar_menu",
        r#"{"kind":"view_buttons"}"#,
        Some("view_buttons"),
    ),
    // Shift+F3 splits the other way from F3, for this split only.
    ("shift-f3", "ui.split", r#"{"axis":"other"}"#, None),
    (
        "space",
        "ui.media_control",
        r#"{"action":"play"}"#,
        Some("media"),
    ),
    // In peek and a viewer's window the arrows walk the files over a film
    // or a track as over any file (issue #53): Up and Down always (`walks`),
    // Left and Right until it is played or pressed (`unplayed`). They are
    // unbound here then, and the card's own run (`media::player_keys`).
    (
        "left",
        "ui.preview_seek",
        r#"{"delta":-5}"#,
        Some("media !unplayed"),
    ),
    (
        "right",
        "ui.preview_seek",
        r#"{"delta":5}"#,
        Some("media !unplayed"),
    ),
    (
        "m",
        "ui.media_control",
        r#"{"action":"mute"}"#,
        Some("media"),
    ),
    (
        "shift-left",
        "ui.media_step",
        r#"{"delta":-1}"#,
        Some("media"),
    ),
    (
        "shift-right",
        "ui.media_step",
        r#"{"delta":1}"#,
        Some("media"),
    ),
    // The whole screen, from whatever shows the preview, and back.
    ("f", "ui.preview_fullscreen", "{}", Some("media")),
    ("f", "ui.preview_fullscreen", "{}", Some("image")),
    ("f", "ui.preview_fullscreen", "{}", Some("preview")),
    ("f", "ui.preview_fullscreen", "{}", Some("peek")),
    ("f", "ui.preview_fullscreen", "{}", Some("viewer")),
    ("f", "ui.preview_fullscreen", "{}", Some("fullscreen")),
    ("escape", "ui.preview_fullscreen", "{}", Some("fullscreen")),
    ("c", "ui.fullscreen_controls", "{}", Some("fullscreen")),
    (
        "left",
        "ui.fullscreen_step",
        r#"{"delta":-1}"#,
        Some("fullscreen"),
    ),
    (
        "right",
        "ui.fullscreen_step",
        r#"{"delta":1}"#,
        Some("fullscreen"),
    ),
    ("space", "ui.slideshow", "{}", Some("slideshow")),
    (
        "up",
        "ui.media_control",
        r#"{"action":"volume_by","value":0.05}"#,
        Some("media !walks"),
    ),
    (
        "down",
        "ui.media_control",
        r#"{"action":"volume_by","value":-0.05}"#,
        Some("media !walks"),
    ),
    // Where the arrows walk the files, the player's with Ctrl (Cmd on a
    // Mac), whether it is played or not: Up and Down as in VLC.
    (
        "secondary-left",
        "ui.preview_seek",
        r#"{"delta":-5}"#,
        Some("media walks"),
    ),
    (
        "secondary-right",
        "ui.preview_seek",
        r#"{"delta":5}"#,
        Some("media walks"),
    ),
    (
        "secondary-up",
        "ui.media_control",
        r#"{"action":"volume_by","value":0.05}"#,
        Some("media walks"),
    ),
    (
        "secondary-down",
        "ui.media_control",
        r#"{"action":"volume_by","value":-0.05}"#,
        Some("media walks"),
    ),
    // A volume's slider, in a speaker's popup: the panel's or the dock's.
    // Up and Right louder, as every slider's keys go; Home and End its
    // ends.
    ("up", "ui.volume_step", r#"{"delta":0.05}"#, Some("volume")),
    (
        "down",
        "ui.volume_step",
        r#"{"delta":-0.05}"#,
        Some("volume"),
    ),
    (
        "right",
        "ui.volume_step",
        r#"{"delta":0.05}"#,
        Some("volume"),
    ),
    (
        "left",
        "ui.volume_step",
        r#"{"delta":-0.05}"#,
        Some("volume"),
    ),
    ("end", "ui.volume_step", r#"{"delta":1.0}"#, Some("volume")),
    (
        "home",
        "ui.volume_step",
        r#"{"delta":-1.0}"#,
        Some("volume"),
    ),
    // The dock steers the pinned player through the same requests the
    // desktop's media keys send.
    (
        "space",
        "ui.player",
        r#"{"request":"play_pause"}"#,
        Some("player"),
    ),
    (
        "left",
        "ui.player",
        r#"{"request":{"seek_by":-5.0}}"#,
        Some("player"),
    ),
    (
        "right",
        "ui.player",
        r#"{"request":{"seek_by":5.0}}"#,
        Some("player"),
    ),
    (
        "shift-left",
        "ui.player",
        r#"{"request":"previous"}"#,
        Some("player"),
    ),
    (
        "shift-right",
        "ui.player",
        r#"{"request":"next"}"#,
        Some("player"),
    ),
    ("m", "ui.player", r#"{"request":"mute"}"#, Some("player")),
    (
        "f",
        "ui.player",
        r#"{"request":"fullscreen"}"#,
        Some("player"),
    ),
    (
        "up",
        "ui.player_volume",
        r#"{"delta":0.05}"#,
        Some("player"),
    ),
    (
        "down",
        "ui.player_volume",
        r#"{"delta":-0.05}"#,
        Some("player"),
    ),
    ("escape", "ui.media_escape", "{}", Some("media")),
    (
        "pageup",
        "ui.preview_page",
        r#"{"delta":-1}"#,
        Some("reader"),
    ),
    (
        "pagedown",
        "ui.preview_page",
        r#"{"delta":1}"#,
        Some("reader"),
    ),
    // The matches of what a preview's find looks for, from the field or
    // the preview.
    ("f3", "ui.preview_match", r#"{"delta":1}"#, Some("preview")),
    (
        "shift-f3",
        "ui.preview_match",
        r#"{"delta":-1}"#,
        Some("preview"),
    ),
    (
        "f3",
        "ui.preview_match",
        r#"{"delta":1}"#,
        Some("preview_find"),
    ),
    (
        "shift-f3",
        "ui.preview_match",
        r#"{"delta":-1}"#,
        Some("preview_find"),
    ),
    // The same keys in every preview: zoom what is looked at, size what is
    // read, step through sections or pages.
    // The files of an archive or a message: the arrows walk them, the
    // member reached is previewed under them, Left and Right fold a folder
    // (or go up to it), Escape closes the member.
    (
        "up",
        "ui.inspect",
        r#"{"action":"step","delta":-1}"#,
        Some("members"),
    ),
    (
        "down",
        "ui.inspect",
        r#"{"action":"step","delta":1}"#,
        Some("members"),
    ),
    (
        "left",
        "ui.inspect",
        r#"{"action":"fold","delta":-1}"#,
        Some("members"),
    ),
    (
        "right",
        "ui.inspect",
        r#"{"action":"fold","delta":1}"#,
        Some("members"),
    ),
    // A film or a track among them, shown beside the list, which keeps the
    // arrows: Space and M are its player's (`Shell::members_play`).
    (
        "space",
        "ui.media_control",
        r#"{"action":"play"}"#,
        Some("members plays"),
    ),
    (
        "m",
        "ui.media_control",
        r#"{"action":"mute"}"#,
        Some("members plays"),
    ),
    (
        "escape",
        "ui.inspect",
        r#"{"action":"back"}"#,
        Some("member"),
    ),
    // The arrows over what a preview shows, as a document reader's: Up and
    // Down move it (a page read a page at a time turns at its edge), Left
    // and Right move it sideways when it is wider than the panel, else go
    // to the page, section or picture before or after, as on the whole
    // screen. What has arrows of its own takes them where it has the
    // keyboard, deeper: an archive's files, a map, rows of text.
    ("up", "ui.preview_scroll", r#"{"to":"up"}"#, Some("preview")),
    (
        "down",
        "ui.preview_scroll",
        r#"{"to":"down"}"#,
        Some("preview"),
    ),
    (
        "left",
        "ui.preview_scroll",
        r#"{"to":"left"}"#,
        Some("preview"),
    ),
    (
        "right",
        "ui.preview_scroll",
        r#"{"to":"right"}"#,
        Some("preview"),
    ),
    ("up", "ui.preview_scroll", r#"{"to":"up"}"#, Some("image")),
    (
        "down",
        "ui.preview_scroll",
        r#"{"to":"down"}"#,
        Some("image"),
    ),
    (
        "left",
        "ui.preview_scroll",
        r#"{"to":"left"}"#,
        Some("image"),
    ),
    (
        "right",
        "ui.preview_scroll",
        r#"{"to":"right"}"#,
        Some("image"),
    ),
    // A map moves under the arrows, as it does under a drag.
    ("left", "ui.map_pan", r#"{"dx":-1,"dy":0}"#, Some("map")),
    ("right", "ui.map_pan", r#"{"dx":1,"dy":0}"#, Some("map")),
    ("up", "ui.map_pan", r#"{"dx":0,"dy":-1}"#, Some("map")),
    ("down", "ui.map_pan", r#"{"dx":0,"dy":1}"#, Some("map")),
    // Its places one by one, as the Map view's go (`PaneView::nav`).
    ("pagedown", "ui.map_point", r#"{"delta":1}"#, Some("map")),
    ("pageup", "ui.map_point", r#"{"delta":-1}"#, Some("map")),
    // A model turns under the arrows, as under a drag; Shift moves it, as
    // with the pointer.
    (
        "left",
        "ui.model_turn",
        r#"{"dx":-1,"dy":0}"#,
        Some("model"),
    ),
    (
        "right",
        "ui.model_turn",
        r#"{"dx":1,"dy":0}"#,
        Some("model"),
    ),
    ("up", "ui.model_turn", r#"{"dx":0,"dy":-1}"#, Some("model")),
    ("down", "ui.model_turn", r#"{"dx":0,"dy":1}"#, Some("model")),
    (
        "shift-left",
        "ui.model_pan",
        r#"{"dx":-1,"dy":0}"#,
        Some("model"),
    ),
    (
        "shift-right",
        "ui.model_pan",
        r#"{"dx":1,"dy":0}"#,
        Some("model"),
    ),
    (
        "shift-up",
        "ui.model_pan",
        r#"{"dx":0,"dy":-1}"#,
        Some("model"),
    ),
    (
        "shift-down",
        "ui.model_pan",
        r#"{"dx":0,"dy":1}"#,
        Some("model"),
    ),
    // A text read where it is shown goes row by row; Alt+Z wraps its lines
    // or not. Every structured preview goes a screen at a time, or to
    // either end.
    (
        "up",
        "ui.inspect",
        r#"{"action":"scroll","to":"up"}"#,
        Some("text"),
    ),
    (
        "down",
        "ui.inspect",
        r#"{"action":"scroll","to":"down"}"#,
        Some("text"),
    ),
    (
        "pageup",
        "ui.inspect",
        r#"{"action":"scroll","to":"page_up"}"#,
        Some("inspector"),
    ),
    (
        "pagedown",
        "ui.inspect",
        r#"{"action":"scroll","to":"page_down"}"#,
        Some("inspector"),
    ),
    (
        "ctrl-home",
        "ui.inspect",
        r#"{"action":"scroll","to":"start"}"#,
        Some("inspector"),
    ),
    (
        "ctrl-end",
        "ui.inspect",
        r#"{"action":"scroll","to":"end"}"#,
        Some("inspector"),
    ),
    ("alt-z", "ui.wrap_lines", "{}", Some("text")),
    ("[", "ui.preview_page", r#"{"delta":-1}"#, Some("inspector")),
    ("]", "ui.preview_page", r#"{"delta":1}"#, Some("inspector")),
    ("[", "ui.preview_page", r#"{"delta":-1}"#, Some("reader")),
    ("]", "ui.preview_page", r#"{"delta":1}"#, Some("reader")),
    // H for the hand, as in other readers (ADR-143).
    ("h", "ui.reader_drag", "{}", Some("reader")),
    ("alt-pageup", "ui.preview_page", r#"{"delta":-1}"#, None),
    ("alt-pagedown", "ui.preview_page", r#"{"delta":1}"#, None),
    (
        "ctrl-left",
        "ui.preview_seek",
        r#"{"delta":-5}"#,
        Some("peek"),
    ),
    (
        "ctrl-right",
        "ui.preview_seek",
        r#"{"delta":5}"#,
        Some("peek"),
    ),
    (
        "up",
        "ui.settings_page",
        r#"{"delta":-1}"#,
        Some("settings_nav"),
    ),
    (
        "down",
        "ui.settings_page",
        r#"{"delta":1}"#,
        Some("settings_nav"),
    ),
    // The Keyboard page's actions, walked as the sidebar's places; Enter
    // changes the key the cursor is on, or adds one.
    (
        "up",
        "ui.settings_key",
        r#"{"key":"up"}"#,
        Some("setting_keys"),
    ),
    (
        "down",
        "ui.settings_key",
        r#"{"key":"down"}"#,
        Some("setting_keys"),
    ),
    (
        "home",
        "ui.settings_key",
        r#"{"key":"first"}"#,
        Some("setting_keys"),
    ),
    (
        "end",
        "ui.settings_key",
        r#"{"key":"last"}"#,
        Some("setting_keys"),
    ),
    (
        "pageup",
        "ui.settings_key",
        r#"{"key":"page_up"}"#,
        Some("setting_keys"),
    ),
    (
        "pagedown",
        "ui.settings_key",
        r#"{"key":"page_down"}"#,
        Some("setting_keys"),
    ),
    (
        "left",
        "ui.settings_key",
        r#"{"key":"left"}"#,
        Some("setting_keys"),
    ),
    (
        "right",
        "ui.settings_key",
        r#"{"key":"right"}"#,
        Some("setting_keys"),
    ),
    (
        "enter",
        "ui.settings_key",
        r#"{"key":"open"}"#,
        Some("setting_keys"),
    ),
    (
        "space",
        "ui.settings_key",
        r#"{"key":"open"}"#,
        Some("setting_keys"),
    ),
    (
        "delete",
        "ui.settings_key",
        r#"{"key":"remove"}"#,
        Some("setting_keys"),
    ),
    (
        "backspace",
        "ui.settings_key",
        r#"{"key":"remove"}"#,
        Some("setting_keys"),
    ),
    // The Exclusions page's list: its categories and folders walked as the
    // Keyboard page's actions; Space or Enter turns a switch or a tick.
    (
        "up",
        "ui.settings_exclusion",
        r#"{"key":"up"}"#,
        Some("setting_exclusions"),
    ),
    (
        "down",
        "ui.settings_exclusion",
        r#"{"key":"down"}"#,
        Some("setting_exclusions"),
    ),
    (
        "home",
        "ui.settings_exclusion",
        r#"{"key":"first"}"#,
        Some("setting_exclusions"),
    ),
    (
        "end",
        "ui.settings_exclusion",
        r#"{"key":"last"}"#,
        Some("setting_exclusions"),
    ),
    (
        "pageup",
        "ui.settings_exclusion",
        r#"{"key":"page_up"}"#,
        Some("setting_exclusions"),
    ),
    (
        "pagedown",
        "ui.settings_exclusion",
        r#"{"key":"page_down"}"#,
        Some("setting_exclusions"),
    ),
    (
        "left",
        "ui.settings_exclusion",
        r#"{"key":"left"}"#,
        Some("setting_exclusions"),
    ),
    (
        "right",
        "ui.settings_exclusion",
        r#"{"key":"right"}"#,
        Some("setting_exclusions"),
    ),
    (
        "enter",
        "ui.settings_exclusion",
        r#"{"key":"open"}"#,
        Some("setting_exclusions"),
    ),
    (
        "space",
        "ui.settings_exclusion",
        r#"{"key":"open"}"#,
        Some("setting_exclusions"),
    ),
    (
        "delete",
        "ui.settings_exclusion",
        r#"{"key":"remove"}"#,
        Some("setting_exclusions"),
    ),
    (
        "backspace",
        "ui.settings_exclusion",
        r#"{"key":"remove"}"#,
        Some("setting_exclusions"),
    ),
    (
        "menu",
        "ui.settings_exclusion",
        r#"{"key":"menu"}"#,
        Some("setting_exclusions"),
    ),
    (
        "shift-f10",
        "ui.settings_exclusion",
        r#"{"key":"menu"}"#,
        Some("setting_exclusions"),
    ),
    // A record of a list moves with its buttons' focus, as lines move in
    // an editor.
    (
        "alt-up",
        "ui.settings_move",
        r#"{"delta":-1}"#,
        Some("setting_record"),
    ),
    (
        "alt-down",
        "ui.settings_move",
        r#"{"delta":1}"#,
        Some("setting_record"),
    ),
    (
        "left",
        "ui.settings_adjust",
        r#"{"delta":-1}"#,
        Some("setting_control"),
    ),
    (
        "right",
        "ui.settings_adjust",
        r#"{"delta":1}"#,
        Some("setting_control"),
    ),
    // A slider's page, a tenth of its range, and its ends.
    (
        "pageup",
        "ui.settings_adjust",
        r#"{"to":"page_up"}"#,
        Some("setting_slider"),
    ),
    (
        "pagedown",
        "ui.settings_adjust",
        r#"{"to":"page_down"}"#,
        Some("setting_slider"),
    ),
    (
        "home",
        "ui.settings_adjust",
        r#"{"to":"first"}"#,
        Some("setting_slider"),
    ),
    (
        "end",
        "ui.settings_adjust",
        r#"{"to":"last"}"#,
        Some("setting_slider"),
    ),
    (
        "down",
        "ui.settings_adjust",
        r#"{"delta":-1}"#,
        Some("setting_number"),
    ),
    (
        "up",
        "ui.settings_adjust",
        r#"{"delta":1}"#,
        Some("setting_number"),
    ),
    // The links in view labelled, for the keyboard to follow, as foot's
    // and kitty's hints label a terminal's.
    (
        "ctrl-shift-o",
        "ui.inspect",
        r#"{"action":"links"}"#,
        Some("inspector"),
    ),
    (
        "escape",
        "ui.inspect",
        r#"{"action":"links_close"}"#,
        Some("inspector labelling"),
    ),
    // The right button's menu from the keyboard: a history's chosen
    // commit's, else what has one in view labelled (a diagram's).
    (
        "menu",
        "ui.inspect",
        r#"{"action":"menus"}"#,
        Some("inspector"),
    ),
    (
        "shift-f10",
        "ui.inspect",
        r#"{"action":"menus"}"#,
        Some("inspector"),
    ),
    (
        "shift-pageup",
        "ui.terminal_page",
        r#"{"pages":1}"#,
        Some("terminal"),
    ),
    (
        "shift-pagedown",
        "ui.terminal_page",
        r#"{"pages":-1}"#,
        Some("terminal"),
    ),
    ("secondary-1", "ui.view", r#"{"id":"list"}"#, None),
    ("secondary-2", "ui.view", r#"{"id":"grid"}"#, None),
    ("secondary-3", "ui.view", r#"{"id":"columns"}"#, None),
];

/// The terminal's keys that differ by system, as `BUILTIN_ARGS`: what
/// that system's terminals do. On Linux, Shift+Insert pastes what the
/// middle button pastes, the primary selection (xterm, Konsole, foot,
/// kitty, Alacritty).
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
const TERMINAL_KEYS: &[(&str, &str, &str, Option<&str>)] = &[(
    "shift-insert",
    "ui.terminal_paste",
    r#"{"from":"primary"}"#,
    Some("terminal"),
)];
/// The keyboard to a part of the window, anywhere in it (issue #36):
/// Alt and a letter, as a browser's Alt+D goes to its address; pressed in
/// that part, back to the files. In the terminal they are its programs'
/// (only `TERMINAL_PASSTHROUGH` reaches the window from it), and a
/// dialog's own Alt+A wins inside it.
#[cfg(not(target_os = "macos"))]
const GO_TO_KEYS: &[(&str, &str, Option<&str>)] = &[
    ("alt-f", "ui.focus_pane", None),
    ("alt-s", "ui.focus_sidebar", None),
    ("alt-p", "ui.focus_preview", None),
    ("alt-m", "ui.focus_player", None),
    ("alt-t", "ui.focus_timeline", None),
    ("alt-a", "ui.activity", None),
    ("alt-d", "ui.focus_address", None),
];
/// None on a Mac: Option and a letter types a character there (ß, π,
/// µ) and Control with Option is `VoiceOver`'s. The commands are offered,
/// for keys of one's own.
#[cfg(target_os = "macos")]
const GO_TO_KEYS: &[(&str, &str, Option<&str>)] = &[];

/// A Mac's terminals copy and paste with Cmd, which a program never gets.
#[cfg(target_os = "macos")]
const TERMINAL_KEYS: &[(&str, &str, &str, Option<&str>)] = &[
    ("cmd-c", "ui.terminal_copy", "{}", Some("terminal")),
    ("cmd-v", "ui.terminal_paste", "{}", Some("terminal")),
];
/// Windows Terminal's and the console's other keys for the clipboard.
#[cfg(not(any(target_os = "linux", target_os = "freebsd", target_os = "macos")))]
const TERMINAL_KEYS: &[(&str, &str, &str, Option<&str>)] = &[
    ("ctrl-insert", "ui.terminal_copy", "{}", Some("terminal")),
    ("shift-insert", "ui.terminal_paste", "{}", Some("terminal")),
];

/// The keys of zooming, the same wherever something zooms: `=` and `+`
/// (GPUI leaves out the Shift a symbol took, so Ctrl+Shift+= arrives as
/// `ctrl-+` on layouts where `+` is shifted), and the keypad's.
const ZOOM_KEYS: [(&str, &str); 6] = [
    ("secondary-=", "in"),
    ("secondary-+", "in"),
    ("secondary-add", "in"),
    ("secondary--", "out"),
    ("secondary-subtract", "out"),
    ("secondary-0", "reset"),
];

/// What zooms, where: the pane's view anywhere, what a preview shows where
/// it has the keyboard. The inspector's text is sized in steps of its own.
const ZOOMS: [(&str, &str, Option<&str>); 6] = [
    ("ui.zoom", "dir", None),
    ("ui.preview_zoom", "dir", Some("reader")),
    ("ui.preview_zoom", "dir", Some("image")),
    ("ui.preview_zoom", "dir", Some("map")),
    ("ui.preview_zoom", "dir", Some("model")),
    ("ui.inspect", "action", Some("inspector")),
];

/// Every command the shell's own keys run, with its arguments.
#[cfg(test)]
pub(crate) fn shell_invocations() -> Vec<(String, serde_json::Value)> {
    BUILTIN
        .iter()
        .chain(GO_TO_KEYS)
        .map(|(_, command, _)| ((*command).to_owned(), serde_json::json!({})))
        .chain(BUILTIN_ARGS.iter().map(|(_, command, args, _)| {
            (
                (*command).to_owned(),
                serde_json::from_str(args).expect("valid builtin args"),
            )
        }))
        .chain(zoom_specs().map(|(_, command, args, _)| (command, args)))
        .collect()
}

fn zoom_specs() -> impl Iterator<Item = (String, String, serde_json::Value, String)> {
    ZOOMS.into_iter().flat_map(|(command, arg, when)| {
        ZOOM_KEYS.into_iter().map(move |(keys, dir)| {
            let value = match (command, dir) {
                ("ui.inspect", "in") => "larger",
                ("ui.inspect", "out") => "smaller",
                _ => dir,
            };
            (
                keys.to_owned(),
                command.to_owned(),
                serde_json::json!({ arg: value }),
                context_of(when),
            )
        })
    })
}

/// A place a binding can name: its `when` token, the key context it is,
/// what F1 and the Keyboard page call it (its `group`, whose words
/// `Place::words` says), and whether it is inside a dialog or a menu (the
/// Keyboard page lists those keys last, folded).
pub(crate) struct Place {
    pub token: &'static str,
    pub context: &'static str,
    /// What F1 and the Keyboard page group it under, as data: the places
    /// that share their keys (the settings' contexts, the toolbars') share
    /// it; any other is its token.
    pub group: &'static str,
    pub inside: bool,
}

impl Place {
    /// What F1 and the Keyboard page call it, said where it is shown:
    /// its group's words (`group_words`, which names every group; a test
    /// holds it so).
    pub fn words(&self) -> Words {
        group_words(self.group).unwrap_or_else(|| Words::as_written(self.token))
    }

    /// The same place, grouped with the others of `group`.
    const fn of(mut self, group: &'static str) -> Place {
        self.group = group;
        self
    }
}

const fn place(token: &'static str, context: &'static str) -> Place {
    Place {
        token,
        context,
        group: token,
        inside: false,
    }
}

const fn inside(token: &'static str, context: &'static str) -> Place {
    Place {
        token,
        context,
        group: token,
        inside: true,
    }
}

/// The words of a group of places (`Place::group`): what F1 and the
/// Keyboard page call where keys work.
fn group_words(group: &str) -> Option<Words> {
    Some(match group {
        "pane" => words!(
            keymap_place_pane = "File list",
            note = "A place in the window, as the list of shortcuts names where keys work: the list of files."
        ),
        "sidebar" => words!(keymap_place_sidebar = "Sidebar"),
        "address" => words!(keymap_place_address = "Address bar"),
        "view_buttons" => words!(
            keymap_place_view_buttons = "View buttons",
            note = "A place in the window: the buttons that choose the list, the grid or another view."
        ),
        "peek" => words!(
            keymap_place_peek = "Peek",
            note =
                "A place in the window: the quick look at a file over the list, opened with Space."
        ),
        "preview" => words!(keymap_place_preview = "Documents and structured previews"),
        "reader" => words!(keymap_place_reader = "Document reader"),
        "inspector" => words!(keymap_place_inspector = "Structured previews"),
        "text" => words!(keymap_place_text = "Text in the preview"),
        "preview_find" => words!(keymap_place_preview_find = "Preview search"),
        "members" => words!(keymap_place_members = "Files of an archive or a message"),
        "member" => words!(keymap_place_member = "A file shown from an archive or a message"),
        "image" => words!(keymap_place_image = "Picture preview"),
        "map" => words!(keymap_place_map = "Map preview"),
        "model" => words!(keymap_place_model = "3D model preview"),
        "media" => words!(keymap_place_media = "Media player"),
        "volume" => words!(
            keymap_place_volume = "Volume",
            note = "A place in the window: the media player's volume slider."
        ),
        "fullscreen" => words!(keymap_place_fullscreen = "Preview on the whole screen"),
        "slideshow" => words!(keymap_place_slideshow = "Picture on the whole screen"),
        "viewer" => words!(
            keymap_place_viewer = "File viewer",
            note = "A place: a window showing one file's preview alone, opened from a terminal (skwir view)."
        ),
        "player" => words!(
            keymap_place_player = "Pinned player",
            note = "A place in the window: the player kept playing while one browses."
        ),
        "chooser" => words!(
            keymap_place_chooser = "Another program's dialog",
            note = "A place in the window: the bar at its foot while it answers another program's Open or Save dialog."
        ),
        "activity" => words!(
            keymap_place_activity = "Activity",
            note = "A place in the window: the panel of the copies, moves and other work going on."
        ),
        "terminal" => words!(keymap_place_terminal = "Terminal"),
        "timeline" => words!(
            keymap_place_timeline = "Timeline",
            note = "A place in the window: the strip of the files' dates."
        ),
        "palette" => words!(keymap_place_palette = "Command palette"),
        "choose" => words!(keymap_place_choose = "Choosing from a list"),
        "form" => words!(keymap_place_form = "Forms"),
        "tag_editor" => words!(keymap_place_tag_editor = "Tag editor"),
        "bulk" => words!(keymap_place_bulk = "Bulk rename"),
        "bulk_case" => words!(
            keymap_place_bulk_case = "Bulk rename's case",
            note =
                "A place in the window: the row of the bulk rename that changes the names' case."
        ),
        "review" => words!(
            keymap_place_review = "Plan review",
            note =
                "A place in the window: the dialog listing what a plan will do before it does it."
        ),
        "confirm" => words!(keymap_place_confirm = "Confirmation dialogs"),
        "modal" => words!(
            keymap_place_modal = "Dialogs",
            note = "A place in the window: any dialog that asks something (a question, a name, a form), wherever in it the keyboard is."
        ),
        "menu" => words!(keymap_place_menu = "Context menu"),
        "toolbars" => words!(keymap_place_toolbars = "Toolbars"),
        "shortcuts" => words!(
            keymap_place_shortcuts = "Shortcut overview",
            note = "A place in the window: the overview of shortcuts F1 opens."
        ),
        "about" => words!(keymap_place_about = "About Skwir"),
        "settings" => words!(keymap_place_settings = "Settings"),
        _ => return None,
    })
}

/// Every place a binding can name, once, in the order the Keyboard page
/// lists them. `context_of`, `context_label` and `place_of` read it, so a
/// new place is one row. Any other token is taken as it is: a condition
/// (`single`), or a context by its own name (`ContextMenu`).
pub(crate) const PLACES: &[Place] = &[
    place("pane", PANE),
    place("sidebar", SIDEBAR),
    place("address", ADDRESS),
    place("view_buttons", VIEW_BUTTONS),
    place("peek", PEEK),
    place("viewer", VIEWER),
    place("preview", PREVIEW),
    place("reader", READER),
    place("inspector", INSPECTOR),
    place("text", TEXT),
    place("preview_find", PREVIEW_FIND),
    place("members", MEMBERS),
    place("member", MEMBER),
    place("image", IMAGE),
    place("map", MAP),
    place("model", MODEL),
    place("media", MEDIA),
    place("volume", VOLUME),
    place("fullscreen", FULLSCREEN),
    place("slideshow", SLIDESHOW),
    place("player", PLAYER),
    place("chooser", CHOOSER),
    place("activity", ACTIVITY),
    place("terminal", TERMINAL),
    place("timeline", TIMELINE),
    inside("palette", PALETTE),
    inside("choose", CHOOSE),
    inside("form", FORM),
    inside("tag_editor", TAG_EDITOR),
    inside("bulk", BULK),
    // Apart from the fields' keys: the arrows step the case on its row
    // alone, and move the caret in a field.
    inside("bulk_case", BULK_CASE),
    inside("review", REVIEW),
    inside("confirm", CONFIRM),
    inside("modal", MODAL),
    inside("menu", MENU),
    inside("toolbar_button", "ToolbarButton").of("toolbars"),
    inside("toolbar_popup", "ToolbarPopup").of("toolbars"),
    inside("toolbar_submenu", "ToolbarSubmenu").of("toolbars"),
    inside("toolbar_choice", crate::toolbar::CHOICE_ROW).of("toolbars"),
    inside("shortcuts", "Shortcuts"),
    inside("about", "About"),
    inside("settings", "Settings"),
    inside("settings_nav", "SettingsNav").of("settings"),
    inside("setting_control", "SettingControl").of("settings"),
    inside("setting_choices", "SettingChoices").of("settings"),
    inside("setting_number", "SettingNumber").of("settings"),
    inside("setting_slider", "SettingSlider").of("settings"),
    inside("setting_record", "SettingRecord").of("settings"),
    inside("setting_keys", "SettingKeys").of("settings"),
    inside("setting_exclusions", "SettingExclusions").of("settings"),
];

/// What a window answering another program's dialog says at each place
/// that binds the dialog's Escape (the files, the sidebar, the timeline),
/// as its root says it: `choosing`, and `planning` while a plan is made
/// for it (`Shell::dialog_keys`). gpui runs the deepest binding, and a
/// condition holds only in the context that says it: a place's own
/// `choosing` binding would win over the root's `planning`, so the place
/// says `planning` too, and a plan being made lets go there before the
/// dialog does (ADR-144). A window of the user's own says neither at its
/// places, whose own Escape comes before the plan's, at its root.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dialog {
    /// The window answers another program's dialog.
    pub choosing: bool,
    /// A plan is being made for the window (`shell/planning.rs`).
    pub planning: bool,
}

impl Dialog {
    /// Say it in a place's `context`.
    pub fn say(self, context: &mut gpui::KeyContext) {
        if self.choosing {
            context.add("choosing");
            if self.planning {
                context.add("planning");
            }
        }
    }
}

/// The key context of place `name` (`SIDEBAR`, `TIMELINE`), saying what
/// the window answering another program's dialog says there (`Dialog`):
/// Escape there cancels the dialog before what the place does with it, a
/// plan being made going first (ADR-144).
pub fn placed(name: &str, dialog: Dialog) -> gpui::KeyContext {
    let mut context = gpui::KeyContext::default();
    context.add(name);
    dialog.say(&mut context);
    context
}

/// Map a registry `when` string to a GPUI context predicate. A token of
/// `PLACES` names a place; anything else is a flag the pane sets on its
/// key context (the tokens of `menu::SELECTION_TOKENS`, `folder` among
/// them, `split`, `usage`). All tokens must hold.
pub fn context_of(when: Option<&str>) -> String {
    let Some(when) = when else {
        return ROOT.to_owned();
    };
    let one = |t: &str| {
        PLACES
            .iter()
            .find(|place| place.token == t)
            .map_or_else(|| t.to_owned(), |place| place.context.to_owned())
    };
    let parts: Vec<String> = when
        .split_whitespace()
        .map(|t| {
            if t.contains('|') {
                let alts: Vec<String> = t.split('|').map(one).collect();
                format!("({})", alts.join(" || "))
            } else {
                one(t)
            }
        })
        .collect();
    if parts.is_empty() {
        ROOT.to_owned()
    } else {
        parts.join(" && ")
    }
}

/// Whether a context predicate (`Pane && (split || single) && !restores`)
/// holds: `holds` says whether a place or a flag does, `None` when it
/// cannot tell, which then holds. The one reading of a binding's
/// condition: F1, the key-sequence strip and the keys a menu names.
pub fn predicate_holds(context: &str, holds: &dyn Fn(&str) -> Option<bool>) -> bool {
    let one = |atom: &str| match atom.strip_prefix('!') {
        Some(not) => holds(not.trim()).map(|h| !h),
        None => holds(atom),
    };
    conditions(context).into_iter().all(|atom| {
        match atom.strip_prefix('(').and_then(|a| a.strip_suffix(')')) {
            Some(alts) => alts.split("||").any(|alt| one(alt.trim()).unwrap_or(true)),
            None => one(atom).unwrap_or(true),
        }
    })
}

/// A flag of the pane's key context in plain words.
pub(crate) fn condition(flag: &str) -> String {
    condition_words(flag).say()
}

/// A flag of the pane's key context in plain words, said where it is
/// shown: a flag Skwir does not know (a plugin's) as it is written.
pub(crate) fn condition_words(flag: &str) -> Words {
    if let Some(not) = flag.strip_prefix('!') {
        return words!(
            keymap_not = "not { $condition }",
            condition = condition_words(not),
            note = "Where keys work: a condition that must not hold (not in the trash); condition: the condition."
        );
    }
    match flag {
        "single" => words!(
            keymap_flag_single = "one item selected",
            note = "Where keys work: a condition, after the place (File list, one item selected)."
        ),
        "selection" => words!(keymap_flag_selection = "with a selection"),
        "empty" => words!(keymap_flag_empty = "nothing selected"),
        "split" => words!(keymap_flag_split = "split view"),
        "folders" => words!(
            keymap_flag_folders = "in the folder tree",
            note = "Where keys work: while the keyboard is on a folder of the folder tree in the sidebar (ADR-155)."
        ),
        "dir" => words!(keymap_flag_dir = "on a folder"),
        "file" => words!(keymap_flag_file = "on a file"),
        "package" => words!(
            keymap_flag_package = "on a package",
            note = "Where a key works: a package selected, a folder macOS shows as one file (an application)."
        ),
        "folder" => words!(
            keymap_flag_folder = "in a folder",
            note = "Where keys work: while a folder is shown, not a search or a tag."
        ),
        "search" => words!(keymap_flag_search = "in a search"),
        "sweep" => words!(keymap_flag_sweep = "selecting as the cursor moves"),
        "place" => words!(keymap_flag_place = "on a tag or another place"),
        "refs" => words!(
            keymap_flag_refs = "where removing leaves files where they are",
            note = "Where keys work: a list (a tag's, the shelf) whose Delete takes a file out of it, leaving the file."
        ),
        "drops" => words!(keymap_flag_drops = "where files can be dropped"),
        "creates" => words!(keymap_flag_creates = "where new places can be made"),
        "restores" => words!(keymap_flag_restores = "in the trash"),
        "opens" => words!(
            keymap_flag_opens = "where Enter does something of the place's own",
            note = "Where keys work: a list whose entries are not opened as files are (the applications, which Enter starts)."
        ),
        "filtered" => words!(keymap_flag_filtered = "filtered by name"),
        "completes" => words!(keymap_flag_completes = "while what is typed can be completed"),
        "labelling" => words!(
            keymap_flag_labelling = "while links are labelled",
            note = "Where keys work: while a preview's links show letters to follow them by."
        ),
        "reference" => words!(keymap_flag_reference = "in a field that says what it takes"),
        "lists" => words!(
            keymap_flag_lists = "while its list shows",
            note = "Where keys work: while a list shows under what it belongs to (a field, a dropdown)."
        ),
        "offers" => words!(keymap_flag_offers = "while a field offers a row to take"),
        "planning" => words!(keymap_flag_planning = "while a plan is worked out"),
        "floats" => words!(
            keymap_flag_floats = "while a panel floats over the files",
            note = "Where keys work: while the sidebar or the preview's panel is open over the files, not beside them."
        ),
        "choosing" => words!(
            keymap_flag_choosing = "while the window answers another program's dialog",
            note = "Where keys work: while the window is another program's Open or Save dialog."
        ),
        "typing" => words!(
            keymap_flag_typing = "while a name is typed to find a file",
            note = "Where keys work: while what was typed in the file list to reach a file by its name shows at its foot."
        ),
        "walks" => words!(
            keymap_flag_walks = "in peek or the file viewer",
            note = "Where keys work: a condition of the media player's keys, where the arrows go from file to file."
        ),
        "unplayed" => words!(
            keymap_flag_unplayed = "in peek or the file viewer until played",
            note = "Where keys work: a condition of the media player's keys, until the film or the track shown is played or clicked."
        ),
        "plays" => words!(
            keymap_flag_plays = "while a video or audio file among them is shown",
            note = "Where keys work: a condition of the keys of an archive's or a message's list of files, while one of these files is shown in the media player; said after \u{201c}Files of an archive or a message\u{201d}."
        ),
        other => Words::as_written(other.to_owned()),
    }
}

/// Where a binding's keys work, as the Keyboard page groups them: the
/// place its context names (by its label: the settings' several contexts
/// are one place), where that stands among the places, whether it is
/// inside a dialog or a menu, and what conditions it adds, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Where {
    /// What it is called.
    pub place: Words,
    /// Which place it is, as data: the groups of its places
    /// (`Place::group`), a plugin's own context as it is named, empty for
    /// anywhere. Two places called alike are alike in this: what groups by
    /// place reads it, never `place`.
    pub id: String,
    /// Anywhere is 0, then `PLACES`' order; a context no place names
    /// (a plugin's own) after them.
    pub rank: usize,
    pub inside: bool,
    /// The conditions it adds, joined as the reader's language joins a
    /// list (each of alternatives one item, joined by "or"); no words
    /// (`Words::is_empty`) for none.
    pub conditions: Words,
    /// What `conditions` says, as data: its flags as the context writes
    /// them. What compares conditions reads it, never their words.
    pub flags: String,
}

/// Where the keys of a binding of `context` work.
pub fn place_of(context: &str) -> Where {
    let known = |atom: &str| PLACES.iter().position(|place| place.context == atom);
    let mut found = Where {
        place: words!(
            keymap_anywhere = "Anywhere",
            note = "Where keys work: anywhere in the window."
        ),
        id: String::new(),
        rank: 0,
        inside: false,
        conditions: Words::default(),
        flags: String::new(),
    };
    let mut placed = false;
    let mut said: Vec<words::Arg> = Vec::new();
    let mut flags: Vec<&str> = Vec::new();
    for atom in conditions(context) {
        let alts: Vec<&str> = match atom.strip_prefix('(').and_then(|a| a.strip_suffix(')')) {
            Some(alts) => alts.split("||").map(str::trim).collect(),
            None => vec![atom],
        };
        let at: Vec<usize> = alts.iter().filter_map(|alt| known(alt)).collect();
        if atom == ROOT {
            continue;
        }
        if !placed && at.len() == alts.len() {
            // A place, or places that share their keys (the lists one
            // picks from), each named once.
            let mut groups: Vec<&str> = Vec::new();
            for &i in &at {
                if !groups.contains(&PLACES[i].group) {
                    groups.push(PLACES[i].group);
                }
            }
            // Joined as the reader's language joins a list (「、」 in
            // Chinese), each place its words.
            let named = groups
                .iter()
                .filter_map(|&group| PLACES.iter().find(|place| place.group == group))
                .map(Place::words);
            found.place = words!(
                keymap_places = "{ $places }",
                places = words::List::and(named),
                note = "Where a shortcut works, in the list of shortcuts: the places it works in, joined (File list, Sidebar and Address bar)."
            );
            found.id = groups.join("|");
            found.rank = at.iter().min().map_or(0, |i| i + 1);
            found.inside = at.iter().all(|&i| PLACES[i].inside);
            placed = true;
            continue;
        }
        if !placed && known(atom).is_none() && atom.chars().next().is_some_and(char::is_uppercase) {
            // A plugin's own context: a place of its own, after skwir's.
            found.place = Words::as_written(atom.to_owned());
            atom.clone_into(&mut found.id);
            found.rank = PLACES.len() + 1;
            placed = true;
            continue;
        }
        // One of alternatives (`(a || b)`), else the condition alone.
        said.push(match alts.as_slice() {
            [one] => condition_words(one).into(),
            alts => words::List::or(alts.iter().map(|alt| condition_words(alt))).into(),
        });
        flags.push(atom);
    }
    if !said.is_empty() {
        found.conditions = words!(
            keymap_conditions = "{ $conditions }",
            conditions = words::List::and(said),
            note = "Where keys work: the conditions that must all hold there, joined (one item selected and not in the trash); alternatives are joined by or (with a selection or in a folder)."
        );
    }
    found.flags = flags.join(" ");
    found
}

/// A GPUI context predicate (`Pane && single`) in plain words.
pub fn context_label(context: &str) -> String {
    let at = place_of(context);
    if at.conditions.is_empty() {
        at.place.say()
    } else {
        words!(
            keymap_place_with_conditions = "{ $place } ({ $conditions })",
            place = at.place,
            conditions = at.conditions,
            note = "Where keys work: a place, then the conditions that must hold there (File list (one item selected))."
        )
        .say()
    }
}

/// A binding's context as the `when` a record of the user's says it:
/// `Pane && single && !restores` is `pane single !restores`, anywhere is
/// `None`. The inverse of `context_of`.
pub fn when_of(context: &str) -> Option<String> {
    let token = |atom: &str| -> String {
        let (not, name) = match atom.strip_prefix('!') {
            Some(name) => ("!", name.trim()),
            None => ("", atom),
        };
        let name = PLACES
            .iter()
            .find(|place| place.context == name)
            .map_or(name, |place| place.token);
        format!("{not}{name}")
    };
    let tokens: Vec<String> = conditions(context)
        .into_iter()
        .filter(|atom| *atom != ROOT)
        .map(
            |atom| match atom.strip_prefix('(').and_then(|a| a.strip_suffix(')')) {
                Some(alts) => alts
                    .split("||")
                    .map(|alt| token(alt.trim()))
                    .collect::<Vec<_>>()
                    .join("|"),
                None => token(atom),
            },
        )
        .collect();
    (!tokens.is_empty()).then(|| tokens.join(" "))
}

/// What a binding's action is about (`CommandSpec::topic`), the family it
/// shares a row of keys with (`Form::family`), and where it stands in it:
/// its form's place among its command's. The views, which no form names
/// (`named_title`), are one, in the view selector's order.
pub fn topic_and_family(
    app: &App,
    command: &str,
    args: &serde_json::Value,
) -> (
    skwir_core::command::Topic,
    Option<(skwir_core::command::Family, usize)>,
) {
    let Some(spec) = app.commands.get(command) else {
        return (skwir_core::command::Topic::Skwir, None);
    };
    let family = match args.get("id").and_then(serde_json::Value::as_str) {
        Some(id) if command == "ui.view" => {
            let order = app
                .registry
                .views
                .all()
                .into_iter()
                .find(|view| &*view.id == id)
                .map_or(i32::MAX, |view| view.order);
            Some((
                skwir_core::command::Family {
                    id: "ui.view".to_owned(),
                    title: words!(
                        keymap_views = "Views",
                        note = "A row of the list of shortcuts holding the keys of every view (list, grid, columns)."
                    ),
                },
                usize::try_from(order).unwrap_or(0),
            ))
        }
        _ => {
            let at = spec.forms.iter().position(|form| form.args == *args);
            at.and_then(|at| Some((spec.forms[at].family.clone()?, at)))
        }
    };
    (spec.topic, family)
}

/// What a binding does, as words said where they are shown (see
/// `title_words`).
pub fn title_of(app: &App, hint: &KeyHint) -> Words {
    title_words(app, &hint.command, &hint.args)
}

/// What a command run with `args` does, as words said where they are
/// shown: the title of the form its declaration gives these arguments,
/// else its own with the arguments said after it
/// (`CommandSpec::title_for`, ADR-024); its name as written, with its
/// arguments, for a command nothing registers now. Only a title naming
/// what an argument names elsewhere is worked out here: a folder to go
/// to, a view.
pub fn title_words(app: &App, command: &str, args: &serde_json::Value) -> Words {
    if let Some(title) = named_title(app, command, args) {
        return title;
    }
    app.commands
        .title_words(command, args)
        // Not declared (a plugin turned off, a name mistyped in the
        // keymap): by its name as written, which has no words of its own
        // (ADR-139, 8).
        .unwrap_or_else(|| {
            skwir_core::command::with_args(Words::as_written(command.to_owned()), args)
        })
}

/// A view's name as the commands that show it say it: `List view`.
pub(crate) fn view_title(view: Words) -> Words {
    words!(
        keymap_view = "{ $view } view",
        view = view,
        note =
            "A command showing the folder in a view; view: the view's name (List, Grid, Columns)."
    )
}

/// A title naming what an argument names elsewhere: the folder a binding
/// goes to, the view it shows, the choice it asks for (Open with…), the
/// command a plugin's key in the preview runs (`ui.preview_invoke`: Print…).
fn named_title(app: &App, command: &str, args: &serde_json::Value) -> Option<Words> {
    let text = |key| args.get(key).and_then(serde_json::Value::as_str);
    match command {
        // Its title as words, as `ui.choose` takes it: as written, or the
        // data of words (`Words::to_data`).
        "ui.choose" => args.get("title").and_then(|title| {
            let title = serde_json::from_value::<Words>(title.clone()).ok()?;
            Some(words!(
                keymap_choose = "{ $title }…",
                title = title,
                note = "A key that offers a list to choose from; title: what the list is for, as the binding names it. The ellipsis says it asks more."
            ))
        }),
        "ui.preview_invoke" => {
            let invoked = text("command").filter(|invoked| *invoked != command)?;
            let given = args.get("args").cloned().unwrap_or(serde_json::Value::Null);
            Some(title_words(app, invoked, &given))
        }
        "navigate" => {
            let location = text("location")?;
            Some(match location.trim_end_matches('/') {
                "~" => words!(
                    keymap_go_home = "Go to your home folder",
                    note = "A key that goes to the home folder."
                ),
                path => words!(
                    keymap_go_to = "Go to { $folder }",
                    folder = Folder(
                        path.rsplit('/')
                            .next()
                            .filter(|name| !name.is_empty())?
                            .to_owned()
                    ),
                    note = "A key that goes to a folder; folder: its name."
                ),
            })
        }
        "ui.view" => {
            let id = text("id")?;
            let title = app
                .registry
                .views
                .all()
                .into_iter()
                .find(|view| &*view.id == id)
                .map_or_else(|| Words::as_written(id.to_owned()), |view| view.title.clone());
            Some(view_title(title))
        }
        _ => None,
    }
}

/// `ctrl-shift-p` as key caps, said as the desktop names its keys (Strg
/// in German); a binding may be a sequence of strokes. The arrows, the
/// Mac's modifiers and a key of one character are drawn as they are.
pub fn key_caps(keys: &str) -> Vec<Vec<String>> {
    key_strokes(keys)
        .iter()
        .map(|stroke| stroke.iter().map(|part| key_cap(part)).collect())
        .collect()
}

/// `ctrl-shift-p` as its strokes, each the keys it holds as the keymap's
/// notation names them (`ctrl`, `shift`, `p`): what tells two bindings'
/// keys apart, as data, where `key_caps` says them. An upper-case letter
/// (`G`, as a scheme binds Shift+G) is held with `shift`.
pub fn key_strokes(keys: &str) -> Vec<Vec<String>> {
    keys.split_whitespace()
        .map(|stroke| {
            let mut held: Vec<String> = Vec::new();
            let mut parts = stroke.split('-');
            while let Some(part) = parts.next() {
                // `ctrl--` binds the minus key: an empty part is a literal `-`.
                let part = if part.is_empty() {
                    parts.next();
                    "-"
                } else {
                    part
                };
                // `G` is how a scheme binds Shift+G: say so, since `g`
                // is drawn as the same cap.
                if part.len() == 1
                    && part.as_bytes()[0].is_ascii_uppercase()
                    && !held.iter().any(|key| key == "shift")
                {
                    held.push("shift".to_owned());
                }
                held.push(part.to_owned());
            }
            held
        })
        .collect()
}

/// A key of the keymap's notation (`ctrl`, `pageup`, `g`) as its cap says
/// it, in the reader's language where it is a word.
pub fn key_cap(part: &str) -> String {
    match part {
        // `secondary` is the standard shortcuts' modifier: Cmd on a Mac,
        // Ctrl elsewhere, as GPUI reads it.
        "secondary" | "super" | "cmd" | "win" if cfg!(target_os = "macos") => "⌘".into(),
        "alt" if cfg!(target_os = "macos") => "⌥".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        other if other.chars().count() == 1 => other.to_uppercase(),
        other => key_name(other).map_or_else(
            // A key GPUI names that has no words of its own here: its name
            // as GPUI writes it, its first letter up.
            || {
                let mut chars = other.chars();
                chars.next().map_or_else(String::new, |first| {
                    first.to_uppercase().chain(chars).collect()
                })
            },
            |name| name.say(),
        ),
    }
}

/// A key's name as its cap says it, in the reader's language (`Strg` for
/// `ctrl` in German), for the keys GPUI names by words: `None` for any
/// other.
fn key_name(key: &str) -> Option<Words> {
    Some(match key {
        "ctrl" | "secondary" => words!(
            keymap_key_ctrl = "Ctrl",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts (Ctrl+Shift+N): Strg in German."
        ),
        "shift" => words!(
            keymap_key_shift = "Shift",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts (Ctrl+Shift+N): Umschalt in German."
        ),
        "alt" => words!(
            keymap_key_alt = "Alt",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts (Alt+Enter)."
        ),
        "super" | "cmd" | "win" => words!(
            keymap_key_super = "Super",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts: the key with the system's logo (Super+E)."
        ),
        "fn" => words!(
            keymap_key_fn = "Fn",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts: the Fn key of a laptop."
        ),
        "escape" => words!(
            keymap_key_escape = "Esc",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts: Escape, short (Échap in French)."
        ),
        "enter" => words!(
            keymap_key_enter = "Enter",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts (Ctrl+Enter): Entrée in French."
        ),
        "tab" => words!(
            keymap_key_tab = "Tab",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts (Ctrl+Tab)."
        ),
        "space" => words!(
            keymap_key_space = "Space",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts: the space bar (Ctrl+Space): Leertaste in German."
        ),
        "backspace" => words!(
            keymap_key_backspace = "Backspace",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts: the key erasing before the caret."
        ),
        "delete" => words!(
            keymap_key_delete = "Delete",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts (Shift+Delete): Entf in German, Suppr in French."
        ),
        "insert" => words!(
            keymap_key_insert = "Insert",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts: Einfg in German, Inser in French."
        ),
        "home" => words!(
            keymap_key_home = "Home",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts: Pos1 in German, Début in French."
        ),
        "end" => words!(
            keymap_key_end = "End",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts: Ende in German, Fin in French."
        ),
        "pageup" => words!(
            keymap_key_page_up = "Page Up",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts: Bild auf in German."
        ),
        "pagedown" => words!(
            keymap_key_page_down = "Page Down",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts: Bild ab in German."
        ),
        "menu" => words!(
            keymap_key_menu = "Menu",
            note = "A key's name on a keyboard, as the desktop shows it in shortcuts: the key that opens the context menu."
        ),
        _ => {
            let number = key
                .strip_prefix('f')
                .filter(|n| !n.is_empty() && n.parse::<u8>().is_ok())?;
            words!(
                keymap_key_function = "F{ $number }",
                number = number,
                note = "A key's name on a keyboard, as the desktop shows it in shortcuts: a function key (F1, F2…). number: its number, as written on it."
            )
        }
    })
}

/// `keys` as GPUI reads them, written one way: `secondary-c` is
/// `ctrl-c` off a Mac, `cmd-c` on one. Two bindings are of the same keys
/// when these agree, whatever spelling each used.
pub(crate) fn normal_keys(keys: &str) -> String {
    keys.split_whitespace()
        .map(|stroke| parse_keystroke(stroke).map_or_else(|_| stroke.to_owned(), |k| unparse(&k)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A binding as people read it: `ctrl-shift-n` becomes `Ctrl+Shift+N`.
pub fn display_keys(keys: &str) -> String {
    key_caps(keys)
        .iter()
        .map(|stroke| stroke.join("+"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether what was typed to find a shortcut finds this one (the Keyboard
/// page's filter, the Settings search, F1's): every word of `query` in its
/// `words` (its title, its place, its command); or, where `query` names
/// keys (a `+`, a modifier, a named key: `ctrl+t`, `Ctrl T`, `f2`,
/// `shift-delete`), one of its `bindings` (GPUI notation) holding every
/// key named, the other words in its `words`: `ctrl t` finds Ctrl+T and
/// Ctrl+Shift+T, `rename f2` Rename… on F2. A letter is a key there, never
/// a word. A key is named as the window names it too (`maj+suppr` where
/// it says Maj+Suppr: `said_key_names`). `query` is matched ignoring case,
/// its words as the settings find everything (`collate::Words`: Latin
/// accents folded too).
pub fn finds(query: &str, words: &[&str], bindings: &[&str]) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    if skwir_core::collate::Words::new(&query).found_in(words) {
        return true;
    }
    let said = skwir_core::collate::folded(&words.join(" "));
    let typed: Vec<String> = key_search_words(&query);
    let names = said_key_names();
    // Each word typed, or each run of them naming a key as the window
    // does (`Page Down`, « Pg préc »), as the key it names, with what was
    // typed.
    let mut tokens: Vec<(String, String)> = Vec::new();
    let mut at = 0;
    while at < typed.len() {
        let longest = names
            .iter()
            .filter(|(name, _)| typed[at..].starts_with(name))
            .max_by_key(|(name, _)| name.len());
        if let Some((name, key)) = longest {
            tokens.push(((*key).to_owned(), typed[at..at + name.len()].concat()));
            at += name.len();
            continue;
        }
        let part = &typed[at];
        // `Page Down` in two words.
        if let ("up" | "down", Some("page")) = (part.as_str(), tokens.last().map(|t| t.0.as_str()))
        {
            tokens.pop();
            tokens.push((format!("page{part}"), format!("page{part}")));
        } else {
            tokens.push((key_word(part).to_owned(), part.clone()));
        }
        at += 1;
    }
    let names_keys = query.contains('+')
        || tokens
            .iter()
            .any(|(key, _)| KEY_MODIFIERS.contains(&key.as_str()) || named_key(key));
    names_keys
        && bindings.iter().any(|binding| {
            let parts = key_parts(binding);
            tokens.iter().all(|(key, typed)| {
                parts.iter().any(|part| part == key)
                    // `ctrl t` is no search for Ctrl+Tab, "Next tab".
                    || (typed.chars().count() > 1 && said.contains(typed.as_str()))
            })
        })
}

/// What a search for keys reads of `text`: its words apart where a space,
/// a `+` or a `-` parts them, each folded as the settings fold what they
/// find (`collate::folded`), without the punctuation around a word (« Pg
/// préc. »; a key that is a sign, `.`, is kept).
fn key_search_words(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || c == '+' || c == '-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let word = part.trim_matches(|c: char| c.is_ascii_punctuation());
            skwir_core::collate::folded(if word.is_empty() { part } else { word })
        })
        .collect()
}

/// Every key the window names by words or a sign (`key_cap`: Maj, Suppr,
/// ⌘, ←), as a search reads its name (`key_search_words`), and in English
/// too, each with the key as the keymap's notation names it: what a search
/// for keys finds a key by beside that notation. Made once each time what
/// is said moves (`words::revision`), on each thread that searches.
fn said_key_names() -> std::rc::Rc<[(Vec<String>, &'static str)]> {
    /// The keys GPUI names that have a name or a sign of their own.
    const NAMED: [&str; 21] = [
        "ctrl",
        "shift",
        "alt",
        "super",
        "fn",
        "escape",
        "enter",
        "tab",
        "space",
        "backspace",
        "delete",
        "insert",
        "home",
        "end",
        "pageup",
        "pagedown",
        "menu",
        "left",
        "right",
        "up",
        "down",
    ];
    thread_local! {
        static NAMES: std::cell::RefCell<Option<(u64, std::rc::Rc<[(Vec<String>, &'static str)]>)>> =
            const { std::cell::RefCell::new(None) };
    }
    let revision = words::revision();
    NAMES.with_borrow_mut(|names| {
        if let Some((at, names)) = names.as_ref()
            && *at == revision
        {
            return std::rc::Rc::clone(names);
        }
        let mut made: Vec<(Vec<String>, &'static str)> = Vec::new();
        for key in NAMED {
            let english = key_name(key).map(|name| name.english());
            for name in std::iter::once(key_cap(key)).chain(english) {
                let name = key_search_words(&name.to_lowercase());
                if !name.is_empty() && !made.iter().any(|(known, _)| *known == name) {
                    made.push((name, key));
                }
            }
        }
        let made: std::rc::Rc<[(Vec<String>, &'static str)]> = made.into();
        *names = Some((revision, std::rc::Rc::clone(&made)));
        made
    })
}

/// The modifiers as a search names them, after `key_word`.
const KEY_MODIFIERS: [&str; 5] = ["ctrl", "alt", "shift", "super", "fn"];

/// A word of a search for keys, as GPUI names the key: `Control` is
/// `ctrl`, `Esc` is `escape`.
fn key_word(word: &str) -> &str {
    match word {
        "control" | "ctl" => "ctrl",
        "option" | "opt" => "alt",
        "cmd" | "command" | "win" | "meta" | "logo" | "platform" => "super",
        "esc" => "escape",
        "del" => "delete",
        "return" => "enter",
        "pgup" => "pageup",
        "pgdn" => "pagedown",
        "ins" => "insert",
        other => other,
    }
}

/// Whether `word` names a key alone, a search for it being one for keys.
fn named_key(word: &str) -> bool {
    word.strip_prefix('f')
        .is_some_and(|n| !n.is_empty() && n.parse::<u8>().is_ok())
        || [
            "escape",
            "enter",
            "delete",
            "backspace",
            "space",
            "tab",
            "home",
            "end",
            "pageup",
            "pagedown",
            "insert",
            "up",
            "down",
            "left",
            "right",
            "menu",
        ]
        .contains(&word)
}

/// A binding's modifiers and keys, every stroke's, as `key_word` names
/// them.
fn key_parts(binding: &str) -> Vec<String> {
    binding
        .split_whitespace()
        .flat_map(|stroke| match parse_keystroke(stroke) {
            Ok(stroke) => {
                let held = stroke.modifiers;
                [
                    (held.control, "ctrl"),
                    (held.alt, "alt"),
                    (held.shift, "shift"),
                    (held.platform, "super"),
                    (held.function, "fn"),
                ]
                .into_iter()
                .filter(|(on, _)| *on)
                .map(|(_, name)| name.to_owned())
                .chain([stroke.key.to_lowercase()])
                .collect::<Vec<_>>()
            }
            Err(_) => vec![stroke.to_lowercase()],
        })
        .collect()
}

#[cfg(test)]
mod finds_tests {
    use super::finds;

    #[test]
    fn a_search_finds_by_words_or_by_the_keys_it_names() {
        let next_tab = (
            ["Next tab", "Anywhere", "tab.next"],
            ["ctrl-tab", "ctrl-pagedown"],
        );
        let reopen = (
            ["Reopen closed tab", "Anywhere", "tab.reopen"],
            ["ctrl-shift-t"],
        );
        let rename = (["Rename…", "File list", "ui.rename_prompt"], ["f2"]);
        let found = |query: &str, (words, keys): &([&str; 3], [&str; 2])| finds(query, words, keys);
        let one = |query: &str, (words, keys): &([&str; 3], [&str; 1])| finds(query, words, keys);
        // Words, every one, in any of its words, whatever their case.
        assert!(found("next TAB", &next_tab));
        assert!(found("tab.next", &next_tab));
        assert!(!found("next window", &next_tab));
        assert!(one("closed", &reopen));
        // Keys, as people write them.
        assert!(found("ctrl+tab", &next_tab));
        assert!(found("Ctrl Page Down", &next_tab));
        assert!(found("control pgdn", &next_tab));
        assert!(one("ctrl+shift+t", &reopen));
        assert!(one("ctrl t", &reopen), "the keys held among more");
        assert!(!found("ctrl t", &next_tab), "a letter is a key, not a word");
        assert!(one("F2", &rename));
        assert!(!one("f3", &rename));
        // Words and keys together.
        assert!(one("rename f2", &rename));
        assert!(!one("rename f3", &rename));
        assert!(found("next ctrl", &next_tab));
        let trash = (["Move to trash", "File list", "ui.trash"], ["delete"]);
        let erase = (
            ["Delete permanently", "File list", "ui.delete"],
            ["shift-delete"],
        );
        assert!(one("shift delete", &erase));
        assert!(!one("shift delete", &trash));
        assert!(one("Shift+Del", &erase));
        // A letter alone is a word, not a key: "q" is no search for Ctrl+Q.
        assert!(!finds(
            "q",
            &["Close window", "Anywhere", "window.close"],
            &["ctrl-q"]
        ));
        assert!(finds(
            "ctrl q",
            &["Close window", "Anywhere", "window.close"],
            &["ctrl-q"]
        ));
        assert!(finds("", &["anything"], &[]));
    }

    /// Keys are found by the names the window says them by, folded as
    /// every search folds (a catalog of the test's own names Shift, Delete,
    /// Escape and Page Up as French does), and by English's still (UA-3).
    #[test]
    fn a_search_finds_keys_by_the_names_the_window_says() {
        const OWNER: &str = "test-key-names";
        skwir_core::words::register(
            OWNER,
            "skwir-ui",
            skwir_core::words::Catalog::new(
                "fr",
                "keymap_key_shift = Maj\nkeymap_key_delete = Suppr\nkeymap_key_escape = Échap\nkeymap_key_page_up = Pg préc.\n",
            ),
        );
        skwir_core::locale::set_chosen(Some("fr".into()));
        let erase = (
            ["Supprimer définitivement", "Liste", "ui.delete"],
            ["shift-delete"],
        );
        let back = (["Revenir", "Liste", "ui.back"], ["escape"]);
        let up = (["Page précédente", "Liste", "ui.page"], ["ctrl-pageup"]);
        let found = |query: &str, (words, keys): &([&str; 3], [&str; 1])| finds(query, words, keys);
        let said = [
            found("maj+suppr", &erase),
            found("MAJ SUPPR", &erase),
            found("echap", &back),
            found("ctrl pg préc", &up),
            found("ctrl+pg prec.", &up),
            found("shift delete", &erase),
            found("ctrl page up", &up),
            !found("maj+échap", &erase),
        ];
        skwir_core::locale::set_chosen(None);
        skwir_core::words::withdraw(OWNER);
        assert_eq!(said, [true; 8]);
    }
}

fn valid_keys(keys: &str) -> bool {
    !keys.is_empty() && keys.split_whitespace().all(|k| parse_keystroke(k).is_ok())
}

/// Where a binding comes from, lowest precedence first (ADR-024): a later
/// layer wins where both apply, whatever order plugins were enabled in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// A plugin's default keys (`Registry::keymap`).
    Plugin,
    /// The shell's own ([`BUILTIN`]).
    Shell,
    /// A key scheme's (`Registry::schemes`: the vim plugin).
    Scheme,
    /// The user's (`keyboard.bindings`).
    User,
}

/// A binding before GPUI has it: `command` is `None` for a user's record
/// that frees its keys.
#[derive(Clone, Debug, PartialEq)]
struct Spec {
    keys: String,
    command: Option<(String, serde_json::Value)>,
    context: String,
    layer: Layer,
    /// The id of the user's record it comes from.
    record: Option<String>,
}

/// A binding of the keymap, one a later binding hides too: what the
/// Keyboard page lists and edits (ADR-024).
#[derive(Clone, Debug, PartialEq)]
pub struct Bound {
    pub keys: String,
    /// What the keys run, and with what; `None` for a record of the user's
    /// that frees them.
    pub command: Option<(String, serde_json::Value)>,
    /// The GPUI context predicate it is active in.
    pub context: String,
    pub layer: Layer,
    /// The id of the user's record it comes from.
    pub record: Option<String>,
    /// The later binding that hides it, by its index: GPUI never runs it.
    pub hidden_by: Option<usize>,
}

/// The keymap as the shell knows it: what GPUI binds, what the palette,
/// menus and F1 show, and what it was built from. Kept for a window
/// opened again (ADR-115).
#[derive(Clone)]
pub struct Keymap {
    pub hints: Vec<KeyHint>,
    /// Every binding, those hidden too, in the order of their layers.
    pub bound: Vec<Bound>,
    pub stamp: Stamp,
    /// Whether letters typed in the file list jump to a name: not while the
    /// keymap takes an unmodified character there.
    pub typeahead: bool,
}

/// What a keymap was built from: the registries' revisions, the plugins'
/// (a binding of the user's waits for its plugin's command), and the
/// user's bindings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stamp {
    pub revisions: (u64, u64, u64, bool),
    pub user: Vec<UserBinding>,
}

impl Stamp {
    /// The registries' revisions now, and whether the window is mirrored
    /// (`ALONG_LINE`), for a cheap comparison per sync.
    pub fn revisions(app: &App) -> (u64, u64, u64, bool) {
        (
            app.registry.keymap.revision(),
            app.registry.schemes.revision(),
            app.plugins.revision(),
            crate::sides::rtl(),
        )
    }
}

/// The places whose rows are drawn in the reading's direction, where Left
/// and Right go along that line: a menu's (Right opens a submenu, which
/// hangs at the row's end), a toolbar's choice and submenu, the sidebar's
/// groups, the settings' pages and what their rows choose (a slider runs
/// from the right there, `controls::slider`), the view buttons, a
/// review's choices, Bulk Rename's cases, the quick look's files. While
/// the window is mirrored (`sides`), the
/// shell's, schemes' and plugins' Left and Right are swapped there, so an
/// arrow goes the way it points; the user's own keys are kept as they
/// wrote them. Not the pane: its views turn the keys themselves
/// (`Nav::along_line`), a map or a treemap drawn as the screen is keeping
/// them; nor media's time or the player's, which run left to right in
/// every language.
const ALONG_LINE: &[&str] = &[
    "menu",
    "toolbar_button",
    "toolbar_submenu",
    "toolbar_choice",
    "settings_nav",
    "setting_choices",
    "setting_slider",
    "setting_keys",
    "setting_exclusions",
    "view_buttons",
    "review",
    "bulk_case",
    "peek",
    "sidebar",
];

/// `keys` with Left and Right swapped, where it is one stroke of either
/// (Shift or Ctrl with it kept): `None` for any other keys.
fn swapped_arrow(keys: &str) -> Option<String> {
    let mut strokes = keys.split_whitespace();
    let stroke = strokes.next()?;
    if strokes.next().is_some() {
        return None;
    }
    let (modifiers, key) = match stroke.rsplit_once('-') {
        Some((modifiers, key)) => (Some(modifiers), key),
        None => (None, stroke),
    };
    let other = match key {
        "left" => "right",
        "right" => "left",
        _ => return None,
    };
    Some(modifiers.map_or_else(|| other.to_owned(), |m| format!("{m}-{other}")))
}

/// A binding's keys as they are installed: an arrow along a line swapped
/// where the window is mirrored (`ALONG_LINE`).
fn as_drawn(spec: Spec, mirrored: bool) -> Spec {
    let along = mirrored
        && spec.layer != Layer::User
        && conditions(&spec.context).first().is_some_and(|place| {
            ALONG_LINE
                .iter()
                .any(|token| context_of(Some(token)) == *place)
        });
    match along.then(|| swapped_arrow(&spec.keys)).flatten() {
        Some(keys) => Spec { keys, ..spec },
        None => spec,
    }
}

/// The keys bound to `command` with exactly `args`, as people read them.
/// The one lookup behind every shortcut the interface shows (menus, the
/// palette, toolbar tooltips, the footers): matching the name alone would
/// show Zoom in's keys beside Zoom out. The highest layer's keys, the first
/// of a layer that binds several (Ctrl+H before Alt+.).
pub fn keys_for<'a>(
    hints: impl IntoIterator<Item = &'a KeyHint>,
    command: &str,
    args: &serde_json::Value,
) -> Option<String> {
    let empty = serde_json::Value::Object(serde_json::Map::new());
    let args = if args.is_null() { &empty } else { args };
    hints
        .into_iter()
        .filter(|hint| hint.command == command && hint.args == *args)
        .fold(None, |best: Option<&KeyHint>, hint| match best {
            Some(best) if best.layer >= hint.layer => Some(best),
            _ => Some(hint),
        })
        .map(|hint| display_keys(&hint.keys))
}

/// `keys_for`, among the bindings whose condition holds where the item is
/// shown: `holds` says whether a flag of the pane's key context holds
/// (`!refs` too), `None` for one it cannot tell, taken to hold. A menu
/// item names the key that does it there (on a tag, Delete is Remove from
/// the tag, not Move to Trash).
pub fn keys_for_where<'a>(
    hints: impl IntoIterator<Item = &'a KeyHint>,
    command: &str,
    args: &serde_json::Value,
    holds: impl Fn(&str) -> Option<bool>,
) -> Option<String> {
    let applies = |context: &str| predicate_holds(context, &holds);
    let empty = serde_json::Value::Object(serde_json::Map::new());
    let args = if args.is_null() { &empty } else { args };
    hints
        .into_iter()
        .filter(|hint| hint.command == command && hint.args == *args && applies(&hint.context))
        .fold(None, |best: Option<&KeyHint>, hint| match best {
            Some(best) if best.layer >= hint.layer => Some(best),
            _ => Some(hint),
        })
        .map(|hint| display_keys(&hint.keys))
}

/// Whether an item of a Mac's menu bar running `command` with `args` can
/// act now (gpui's 0108 asks as a menu opens and before an item's key
/// runs): one of the command's bindings holds on the pane whose key
/// context is `pane`, its condition read as a context menu reads a `when`
/// (`keys_for_where`). A click runs the item in the window whatever part
/// has the keyboard (`run_from_the_menu`), so a context, a place's
/// written with a capital (`Pane`, `AddressBar`, the root's `Shell`),
/// holds; a flag holds where the pane says it (`selection`, `split`, the
/// view's id).
pub fn acts_on_the_pane<'a>(
    hints: impl IntoIterator<Item = &'a KeyHint>,
    command: &str,
    args: &serde_json::Value,
    pane: &gpui::KeyContext,
) -> bool {
    keys_for_where(hints, command, args, |token| {
        (!token.starts_with(char::is_uppercase)).then(|| pane.contains(token))
    })
    .is_some()
}

/// Every binding, in the order of their layers: the plugins', the shell's
/// own, the schemes', the user's; the shell's keys of a dialog's window
/// after a scheme's that would hide them (`dialog_after_schemes`). A
/// binding declared twice is listed once, in the higher of its layers.
fn specs(app: &App, user: &[UserBinding]) -> Vec<Spec> {
    let registered = |bindings: Vec<skwir_core::registry::KeyBinding>, layer| {
        bindings.into_iter().map(move |b| Spec {
            keys: b.keys,
            command: Some((b.command.name.to_string(), b.command.args)),
            context: context_of(b.when.as_deref()),
            layer,
            record: None,
        })
    };
    let shell = BUILTIN
        .iter()
        .chain(GO_TO_KEYS)
        .map(|(keys, command, when)| (*keys, *command, serde_json::json!({}), *when))
        .chain(
            BUILTIN_ARGS
                .iter()
                .chain(TERMINAL_KEYS)
                .map(|(keys, command, args, when)| {
                    (
                        *keys,
                        *command,
                        serde_json::from_str(args).expect("valid builtin args"),
                        *when,
                    )
                }),
        )
        .map(|(keys, command, args, when)| Spec {
            keys: keys.into(),
            command: Some((command.into(), args)),
            context: context_of(when),
            layer: Layer::Shell,
            record: None,
        })
        .chain(zoom_specs().map(|(keys, command, args, context)| Spec {
            keys,
            command: Some((command, args)),
            context,
            layer: Layer::Shell,
            record: None,
        }));
    // A binding to a command nothing registers waits for its plugin: it
    // binds nothing meanwhile, and the keys under it work (ADR-024).
    let mine = user.iter().filter(|b| !dormant(app, b)).map(|b| Spec {
        keys: b.keys.clone(),
        command: b
            .command
            .as_ref()
            .map(|c| (c.name.to_string(), c.args.clone())),
        context: context_of(b.when.as_deref()),
        layer: Layer::User,
        record: Some(b.id.clone()),
    });
    let standard: Vec<Spec> = registered(app.registry.keymap.all(), Layer::Plugin)
        .chain(shell)
        .collect();
    let above: Vec<Spec> = registered(app.registry.schemes.all(), Layer::Scheme)
        .chain(mine)
        .flat_map(|spec| like(spec, &standard))
        .collect();
    let specs = dialog_after_schemes(standard.into_iter().chain(above).collect());
    let mut seen = std::collections::HashSet::new();
    let mut kept: Vec<Spec> = specs
        .into_iter()
        .rev()
        .filter(|spec| {
            seen.insert((
                spec.keys.clone(),
                spec.command
                    .as_ref()
                    .map(|(name, args)| (name.clone(), args.to_string())),
                spec.context.clone(),
            ))
        })
        .collect();
    kept.reverse();
    kept
}

/// `specs`, the shell's keys of a window answering another program's
/// dialog (theirs says `choosing`, which no window of the user's own says)
/// moved after the last of a scheme's that asks for no more than one of
/// them, so that it no longer hides them there: in a dialog's window,
/// vim's Escape in the files (a selection, as the plugins' is) comes after
/// the dialog's Cancel, a plan being made and what is typed or filtered
/// (ADR-141, 4), while a scheme's that asks for more (Escape while
/// sweeping: what is open) still comes after them and goes first. Their
/// order among themselves is kept. Nothing changes in a window of the
/// user's own, where none of them applies, nor without such a scheme.
fn dialog_after_schemes(mut specs: Vec<Spec>) -> Vec<Spec> {
    let is_dialog =
        |spec: &Spec| spec.layer == Layer::Shell && conditions(&spec.context).contains(&"choosing");
    let dialog: Vec<(String, Vec<&str>)> = specs
        .iter()
        .filter(|spec| is_dialog(spec))
        .map(|spec| (normal_keys(&spec.keys), conditions(&spec.context)))
        .collect();
    let hides = |spec: &Spec| {
        if spec.layer != Layer::Scheme {
            return false;
        }
        let keys = normal_keys(&spec.keys);
        let mine = conditions(&spec.context);
        dialog
            .iter()
            .any(|(theirs, of)| *theirs == keys && mine.iter().all(|atom| of.contains(atom)))
    };
    let Some(last) = specs.iter().rposition(hides) else {
        return specs;
    };
    // The shell's keys come before every scheme's: all those moved stood
    // before `last`.
    let moved: Vec<Spec> = specs.extract_if(.., |spec| is_dialog(spec)).collect();
    let at = last + 1 - moved.len();
    specs.splice(at..at, moved);
    specs
}

/// Whether a binding of the user's runs a command nothing registers now:
/// its plugin's, turned off. It is kept, and waits for it.
pub fn dormant(app: &App, binding: &UserBinding) -> bool {
    binding.command.as_ref().is_some_and(|command| {
        &*command.name != skwir_core::keymap::LIKE && !app.commands.contains(&command.name)
    })
}

/// A binding to `keys.like` as the bindings of the keys it names, under
/// its own keys and in its layer, where they apply within its own place
/// (`pane`): a scheme's `d` does what Delete does in the file list, and
/// not Delete's meaning in the sidebar. Any other binding as it is.
fn like(spec: Spec, standard: &[Spec]) -> Vec<Spec> {
    let target = match &spec.command {
        Some((name, args)) if name == skwir_core::keymap::LIKE => {
            args["keys"].as_str().unwrap_or_default().to_owned()
        }
        _ => return vec![spec],
    };
    let within = conditions(&spec.context);
    let target = normal_keys(&target);
    standard
        .iter()
        .filter(|s| normal_keys(&s.keys) == target && s.command.is_some())
        .filter(|s| {
            let theirs = conditions(&s.context);
            within.iter().all(|atom| theirs.contains(atom))
        })
        .map(|s| Spec {
            keys: spec.keys.clone(),
            command: s.command.clone(),
            context: s.context.clone(),
            layer: spec.layer,
            record: spec.record.clone(),
        })
        .collect()
}

/// The conditions of a context predicate (`Pane && single`), each an
/// atom: a place, a flag, or a group of alternatives.
pub(crate) fn conditions(context: &str) -> Vec<&str> {
    context
        .split("&&")
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect()
}

/// Which spec hides each, if one does: GPUI takes the deepest place
/// first, then the latest binding, so a later binding of the same keys
/// that asks for no more than an earlier one (`Pane` over `Pane && empty`)
/// always wins where the earlier would apply. The last such binding is
/// named, the one that runs.
/// Each spec's keys are read once, and compared only with the specs of
/// the same keys: every spec against every later one, parsing both each
/// time, cost the first frame milliseconds.
fn shadowed(specs: &[Spec]) -> Vec<Option<usize>> {
    let mut by_keys: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, spec) in specs.iter().enumerate() {
        by_keys.entry(normal_keys(&spec.keys)).or_default().push(i);
    }
    let mut hidden = vec![None; specs.len()];
    for same in by_keys.values() {
        for (n, &i) in same.iter().enumerate() {
            let mine = conditions(&specs[i].context);
            hidden[i] = same[n + 1..].iter().rev().copied().find(|&later| {
                conditions(&specs[later].context)
                    .iter()
                    .all(|atom| mine.contains(atom))
            });
        }
    }
    hidden
}

/// Every binding of the keymap the registries and the user's records make,
/// in the order of their layers, each saying which hides it: what
/// `install` binds, and what the Keyboard page lists. Keys GPUI cannot
/// read are left out, with a warning.
pub fn bindings(app: &App, user: &[UserBinding]) -> Vec<Bound> {
    bound_of(specs(app, user))
}

/// `specs` as they are bound, each saying which hides it.
fn bound_of(specs: Vec<Spec>) -> Vec<Bound> {
    let mirrored = crate::sides::rtl();
    let specs: Vec<Spec> = specs
        .into_iter()
        .map(|spec| as_drawn(spec, mirrored))
        .filter(|spec| {
            let valid = valid_keys(&spec.keys);
            if !valid {
                tracing::warn!(
                    keys = spec.keys,
                    layer = ?spec.layer,
                    "skipping key binding with unparsable keys"
                );
            }
            valid
        })
        .collect();
    let hidden = shadowed(&specs);
    specs
        .into_iter()
        .zip(hidden)
        .map(|(spec, hidden_by)| Bound {
            keys: spec.keys,
            command: spec.command,
            context: spec.context,
            layer: spec.layer,
            record: spec.record,
            hidden_by,
        })
        .collect()
}

/// Whether `keys` type a character where a text field has the keyboard:
/// their first stroke is one character or Space, with Shift at most (`j`,
/// `G`, `.`, `space`, `g g`).
pub(crate) fn types_a_character(keys: &str) -> bool {
    let Some(first) = keys.split_whitespace().next() else {
        return false;
    };
    let Ok(stroke) = parse_keystroke(first) else {
        return false;
    };
    let m = stroke.modifiers;
    (stroke.key.chars().count() == 1 || stroke.key == "space")
        && !(m.control || m.alt || m.platform || m.function)
}

/// The keys of bindings that a text field keeps for typing, wherever they
/// are bound: `install` binds each to nothing in the field's own context
/// (`input::KEY_CONTEXT`, the deepest place), so `.` or `j` bound anywhere
/// still types in the address bar, a search or a rename, as the terminal
/// keeps its keys (`TERMINAL_PASSTHROUGH`).
pub(crate) fn typed_in_fields(bound: &[Bound]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for binding in bound {
        if binding.command.is_some()
            && types_a_character(&binding.keys)
            && !keys.contains(&binding.keys)
        {
            keys.push(binding.keys.clone());
        }
    }
    keys
}

/// Whether a binding takes a character typed in the file list: its first
/// stroke is one character, with Shift at most (`j`, `G`, `/`, `g g`), and
/// it `binds` a command (freeing a key takes nothing).
pub(crate) fn takes_a_character(keys: &str, context: &str, binds: bool) -> bool {
    let place = conditions(context).first().copied();
    let Some(first) = keys.split_whitespace().next() else {
        return false;
    };
    let Ok(stroke) = parse_keystroke(first) else {
        return false;
    };
    let m = stroke.modifiers;
    place == Some(PANE)
        && binds
        && stroke.key.chars().count() == 1
        && !(m.control || m.alt || m.platform || m.function)
}

/// Replace every binding in GPUI with the registries' current keymaps, the
/// shell's and the text input's own, and the user's. Called at startup and
/// again whenever one of them changes (a plugin enabled or disabled, a
/// shortcut saved), so a plugin's keys come and go with it.
pub fn install(app: &App, user: Vec<UserBinding>, cx: &mut gpui::App) -> Keymap {
    // Read before the bindings: a change in between is picked up next time.
    let revisions = Stamp::revisions(app);
    let bound = bindings(app, &user);
    let typeahead = !bound.iter().any(|binding| {
        binding.hidden_by.is_none()
            && takes_a_character(&binding.keys, &binding.context, binding.command.is_some())
    });
    let hints = hints_of(&bound);
    cx.clear_key_bindings();
    cx.bind_keys(crate::input::key_bindings());
    cx.bind_keys(gpui_bindings(&bound));
    // A Mac's menu bar, its keys bound before it is set: the system reads
    // them as it is.
    #[cfg(target_os = "macos")]
    {
        let bar = crate::menu_bar::layout(app, &bound);
        cx.bind_keys(crate::menu_bar::keys_shown(&bar));
        cx.set_menus(crate::menu_bar::menus(bar));
        // Each item enabled where it can act now, as its keys' conditions
        // say (gpui 0108).
        cx.on_validate_menu_action(crate::menu_bar::enabled);
    }
    Keymap {
        hints,
        bound,
        stamp: Stamp { revisions, user },
        typeahead,
    }
}

/// Whether a binding of `context` runs in the window as a whole or its
/// file list: what a Mac's menu bar lists (`menu_bar`).
#[cfg(any(target_os = "macos", test))]
pub(crate) fn in_the_window(context: &str) -> bool {
    names_no_place(context) || conditions(context).first() == Some(&PANE)
}

/// The flags of the window's modes: a plan worked out, another program's
/// dialog answered, a name typed to reach a file, a sweep, a preview's
/// links labelled. A key bound only while one holds is the mode's, no menu
/// item's (`menu_bar`).
#[cfg(any(target_os = "macos", test))]
const MODES: [&str; 6] = [
    "planning",
    "choosing",
    "typing",
    "sweep",
    "labelling",
    "floats",
];

/// Whether a binding of `context` holds only while the window is in one
/// of its [`MODES`].
#[cfg(any(target_os = "macos", test))]
pub(crate) fn in_a_mode(context: &str) -> bool {
    conditions(context)
        .into_iter()
        .any(|atom| MODES.contains(&atom.trim()))
}

/// Whether `keys` only move or type where the keyboard is: a first stroke
/// with no modifier but Shift (an arrow, Space, Return, Delete, a letter,
/// a sequence of them), or an arrow, Home, End, a page or Space with Ctrl
/// too (the cursor moved without selecting, Ctrl+Space); but a function
/// key, which does one thing anywhere, and what Alt or Cmd changes (⌘↑,
/// the folder above). A Mac's menu bar shows none of them (`menu_bar`).
#[cfg(any(target_os = "macos", test))]
pub(crate) fn moves_or_types(keys: &str) -> bool {
    let Some(Ok(stroke)) = keys.split_whitespace().next().map(parse_keystroke) else {
        return false;
    };
    let m = stroke.modifiers;
    let key = stroke.key.as_str();
    let function = key
        .strip_prefix('f')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if function || m.platform || m.alt || m.function {
        return false;
    }
    let moves = matches!(
        key,
        "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown" | "space"
    );
    !m.control || moves
}

/// Whether a binding of `context` names no place, only the root or flags:
/// one runs wherever the keyboard is while they hold, from the terminal
/// too (`planning`, which the root says while a plan is made), unless the
/// terminal binds its keys to nothing (`gpui_bindings`).
fn names_no_place(context: &str) -> bool {
    let said_by_the_root = |alt: &str| {
        let alt = alt.trim().trim_start_matches('!');
        alt == ROOT || alt.starts_with(|c: char| c.is_ascii_lowercase())
    };
    conditions(context).into_iter().all(|atom| {
        atom.strip_prefix('(')
            .and_then(|alts| alts.strip_suffix(')'))
            .unwrap_or(atom)
            .split("||")
            .all(said_by_the_root)
    })
}

/// The hints of `bound`: every binding of a command that runs, which no
/// later one hides.
fn hints_of(bound: &[Bound]) -> Vec<KeyHint> {
    bound
        .iter()
        .filter(|binding| binding.hidden_by.is_none())
        .filter_map(|binding| {
            let (name, args) = binding.command.as_ref()?;
            Some(KeyHint {
                keys: binding.keys.clone(),
                command: name.clone(),
                args: args.clone(),
                context: binding.context.clone(),
                layer: binding.layer,
            })
        })
        .collect()
}

/// What GPUI binds for `bound`, beside the text input's own keys.
pub(crate) fn gpui_bindings(bound: &[Bound]) -> Vec<KeyBinding> {
    // The window's keys, bound to nothing in the terminal: the deeper
    // place wins, and the key goes on to the terminal's own listener.
    // First, so a key bound in the terminal itself (Ctrl+Shift+C) is the
    // later of its place and wins, whichever layer binds the same keys to
    // the window.
    let mut out: Vec<KeyBinding> = bound
        .iter()
        .filter(|binding| {
            names_no_place(&binding.context)
                && binding
                    .command
                    .as_ref()
                    .is_some_and(|(name, _)| reaches_the_terminal(&binding.keys, name))
        })
        .filter_map(|binding| self::binding(&binding.keys, gpui::NoAction, Some(TERMINAL)))
        .collect();
    for binding in bound {
        out.extend(match binding.command.clone() {
            Some((name, args)) => self::binding(
                &binding.keys,
                RunCommand { name, args },
                Some(&binding.context),
            ),
            // Freed keys: nothing below this binding runs where it applies.
            None => self::binding(&binding.keys, gpui::NoAction, Some(&binding.context)),
        });
    }
    // After the bindings they shadow, so a sequence they start is no
    // longer awaited in a field either.
    for keys in typed_in_fields(bound) {
        out.extend(self::binding(
            &keys,
            gpui::NoAction,
            Some(crate::input::KEY_CONTEXT),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{
        BUILTIN, BUILTIN_ARGS, KeyHint, Layer, PANE, Spec, acts_on_the_pane, context_label,
        context_of, display_keys, key_caps, keys_for_where, shadowed, specs, takes_a_character,
        typed_in_fields, types_a_character, valid_keys, zoom_specs,
    };
    use skwir_core::command::Invocation;
    use skwir_core::keymap::UserBinding;
    use skwir_core::registry::KeyBinding;
    use skwir_core::words::Words;

    fn spec(keys: &str, command: &str, when: Option<&str>, layer: Layer) -> Spec {
        Spec {
            keys: keys.into(),
            command: Some((command.into(), serde_json::json!({}))),
            context: context_of(when),
            layer,
            record: None,
        }
    }

    /// Mirrored, an arrow along a line is swapped where the row is drawn
    /// in the reading's direction, so it goes the way it points; never the
    /// user's own keys, nor the pane's (its views turn them).
    #[test]
    fn an_arrow_along_a_line_goes_the_way_it_points() {
        use super::{as_drawn, swapped_arrow};
        assert_eq!(swapped_arrow("left").as_deref(), Some("right"));
        assert_eq!(swapped_arrow("shift-right").as_deref(), Some("shift-left"));
        assert_eq!(swapped_arrow("up"), None);
        assert_eq!(swapped_arrow("g left"), None);
        assert_eq!(swapped_arrow("ctrl--"), None);
        let drawn = |keys: &str, when: &str, layer, mirrored| {
            as_drawn(spec(keys, "ui.menu_expand", Some(when), layer), mirrored).keys
        };
        assert_eq!(drawn("right", "menu", Layer::Shell, true), "left");
        assert_eq!(drawn("right", "menu", Layer::Shell, false), "right");
        assert_eq!(drawn("right", "menu", Layer::User, true), "right");
        assert_eq!(drawn("right", "pane", Layer::Shell, true), "right");
        assert_eq!(
            drawn("shift-left", "toolbar_button choice", Layer::Plugin, true),
            "shift-right"
        );
    }

    /// A scheme's key that does what Delete does takes each of Delete's
    /// bindings in the file list, conditions and all, and none of its
    /// meanings elsewhere (the sidebar's).
    #[test]
    fn a_key_like_another_takes_its_bindings_where_they_apply() {
        let standard = vec![
            spec(
                "delete",
                "trash",
                Some("pane selection !refs !restores"),
                Layer::Plugin,
            ),
            spec(
                "delete",
                "take_out",
                Some("pane selection refs"),
                Layer::Plugin,
            ),
            spec("delete", "ui.sidebar_key", Some("sidebar"), Layer::Shell),
            spec("f2", "ui.rename_prompt", Some("pane single"), Layer::Shell),
        ];
        let d = Spec {
            keys: "d".into(),
            command: Some((
                skwir_core::keymap::LIKE.into(),
                serde_json::json!({"keys": "delete"}),
            )),
            context: context_of(Some("pane")),
            layer: Layer::Scheme,
            record: None,
        };
        let got: Vec<(String, String, String, Layer)> = super::like(d, &standard)
            .into_iter()
            .map(|s| (s.keys, s.command.unwrap().0, s.context, s.layer))
            .collect();
        assert_eq!(
            got,
            [
                (
                    "d".to_owned(),
                    "trash".to_owned(),
                    standard[0].context.clone(),
                    Layer::Scheme
                ),
                (
                    "d".to_owned(),
                    "take_out".to_owned(),
                    standard[1].context.clone(),
                    Layer::Scheme
                ),
            ]
        );
        let plain = spec("q", "ui.quit", Some("pane"), Layer::Scheme);
        assert_eq!(super::like(plain, &standard).len(), 1);
    }

    /// A later binding hides an earlier one of the same keys when it asks
    /// for no more: GPUI would never run the earlier where both apply.
    #[test]
    fn a_later_binding_that_asks_for_no_more_hides_an_earlier_one() {
        let specs = [
            spec("escape", "up", Some("pane empty search"), Layer::Plugin),
            spec(
                "f2",
                "ui.rename_bulk_prompt",
                Some("pane selection"),
                Layer::Plugin,
            ),
            spec("space", "ui.peek", Some("pane"), Layer::Shell),
            spec("f2", "ui.rename_prompt", Some("pane single"), Layer::Shell),
            spec("ctrl-f", "ui.search", None, Layer::Plugin),
            spec("escape", "ui.cursor", Some("pane"), Layer::Scheme),
            spec("space", "ui.cursor_pick", Some("pane"), Layer::Scheme),
            spec("ctrl-f", "ui.cursor", Some("pane"), Layer::Scheme),
            spec(
                "escape",
                "select_sweep_end",
                Some("pane sweep"),
                Layer::Scheme,
            ),
        ];
        let hidden: Vec<&str> = specs
            .iter()
            .zip(shadowed(&specs))
            .filter(|(_, hidden)| hidden.is_some())
            .map(|(spec, _)| spec.command.as_ref().unwrap().0.as_str())
            .collect();
        // F2 for one item and for several both apply somewhere; Ctrl+F in
        // the list leaves Ctrl+F elsewhere; Escape while sweeping adds a
        // case, it hides nothing.
        assert_eq!(hidden, ["up", "ui.peek"]);
    }

    #[test]
    fn letters_bound_in_the_file_list_stop_type_ahead() {
        let takes = |keys: &str, when: Option<&str>| {
            let spec = spec(keys, "x", when, Layer::Scheme);
            takes_a_character(&spec.keys, &spec.context, spec.command.is_some())
        };
        assert!(takes("j", Some("pane")));
        assert!(takes("G", Some("pane")));
        assert!(takes("shift-g", Some("pane selection")));
        assert!(takes("g g", Some("pane")));
        assert!(takes("/", Some("pane")));
        assert!(!takes("space", Some("pane")));
        assert!(!takes("ctrl-j", Some("pane")));
        assert!(!takes("j", None), "anywhere is not the file list alone");
        assert!(!takes("m", Some("reader")));
        let freed = Spec {
            command: None,
            ..spec("j", "x", Some("pane"), Layer::User)
        };
        assert!(
            !takes_a_character(&freed.keys, &freed.context, freed.command.is_some()),
            "freeing a key binds nothing"
        );
    }

    /// A key that types a character, bound anywhere or in a place, is
    /// kept by a text field for typing: `install` binds it to nothing in
    /// the field's context. One with Ctrl or Alt is the binding's.
    #[test]
    fn text_fields_keep_the_characters_bound_elsewhere() {
        for typed in ["j", "G", "shift-g", ".", "space", "g g", "?"] {
            assert!(types_a_character(typed), "{typed}");
        }
        for not in [
            "ctrl-j",
            "alt-.",
            "f2",
            "escape",
            "enter",
            "ctrl-k j",
            "super-space",
        ] {
            assert!(!types_a_character(not), "{not}");
        }
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        let user = [
            UserBinding {
                id: "1".into(),
                keys: ".".into(),
                command: Some(Invocation::new("toggle_hidden")),
                when: None,
            },
            UserBinding {
                id: "2".into(),
                keys: "ctrl-.".into(),
                command: Some(Invocation::new("toggle_hidden")),
                when: None,
            },
            UserBinding {
                id: "3".into(),
                keys: "q".into(),
                command: None,
                when: Some("pane".into()),
            },
        ];
        let kept = typed_in_fields(&super::bindings(&app, &user));
        assert!(kept.contains(&".".to_owned()), "{kept:?}");
        assert!(!kept.contains(&"ctrl-.".to_owned()), "{kept:?}");
        assert!(!kept.contains(&"q".to_owned()), "freed, it runs nothing");
    }

    /// A key held down runs again only what steps (ADR-066): every key of
    /// the shell's that moves (an arrow, a page, Home, End) runs a command
    /// that repeats, but for the few that act, and no switch repeats, so a
    /// key left down neither flips one over and over nor stops a walk.
    #[test]
    fn held_keys_repeat_only_steps() {
        use serde_json::json;
        const MOVING: [&str; 8] = [
            "up", "down", "left", "right", "pageup", "pagedown", "home", "end",
        ];
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        // Moving keys that act once a press: a settings page entered,
        // another track, the address field's scopes listed or closed.
        let acts = |name: &str, args: &serde_json::Value| match name {
            "ui.settings_enter" | "ui.omnibox_scopes" => true,
            "ui.player" => matches!(args["request"].as_str(), Some("previous" | "next")),
            _ => false,
        };
        let mut moving = 0;
        for bound in super::bindings(&app, &[]) {
            let Some((name, args)) = &bound.command else {
                continue;
            };
            let last = bound.keys.rsplit(' ').next().unwrap_or_default();
            let key = last.rsplit('-').next().unwrap_or_default();
            if MOVING.contains(&key) && !acts(name, args) {
                moving += 1;
                assert!(
                    app.commands.repeats(name, args),
                    "{} runs {name} {args} once a press",
                    bound.keys
                );
            }
        }
        assert!(moving > 50, "{moving}");
        for (name, args) in [
            ("ui.peek", json!({})),
            ("ui.peek_close", json!({})),
            ("ui.preview_fullscreen", json!({})),
            ("ui.toggle_preview", json!({})),
            ("ui.toggle_sidebar", json!({})),
            ("ui.split", json!({})),
            ("ui.cursor_toggle", json!({})),
            ("ui.slideshow", json!({})),
            ("ui.media_control", json!({"action": "play"})),
            ("ui.media_control", json!({"action": "mute"})),
            ("ui.player", json!({"request": "play_pause"})),
            ("ui.sidebar_key", json!({"key": "rename"})),
            ("ui.sidebar_key", json!({"key": "open"})),
            ("ui.cursor_pick", json!({"advance": false})),
        ] {
            assert!(!app.commands.repeats(name, &args), "{name} {args} repeats");
        }
        // Picked, then the next: held, a run of files is picked.
        assert!(app.commands.repeats("ui.cursor_pick", &json!({})));
    }

    /// In the terminal its own keys run, even where a later layer binds the
    /// same keys to the window, and the window's other keys go on to the
    /// program but F4 and the palette: unbound, Ctrl+Shift+C reached the
    /// shell as Ctrl+C. Escape is its own while a plan is made too, which
    /// the root's `planning` took from it; so is a key bound to what the
    /// root says alone. Read as GPUI reads the bindings `install` makes.
    #[test]
    fn the_terminals_keys_are_its_own_there() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        app.registry.keymap.add(
            "terminal",
            KeyBinding {
                keys: "f4".into(),
                command: Invocation::new("ui.terminal"),
                when: None,
            },
        );
        let user = [
            UserBinding {
                id: "1".into(),
                keys: "ctrl-shift-c".into(),
                command: Some(Invocation::new("toggle_hidden")),
                when: None,
            },
            UserBinding {
                id: "2".into(),
                keys: "ctrl-k".into(),
                command: Some(Invocation::new("toggle_hidden")),
                when: Some("planning".into()),
            },
        ];
        let keymap = gpui::Keymap::new(super::gpui_bindings(&super::bindings(&app, &user)));
        let run = |keys: &str, places: &[&str]| -> Option<String> {
            let stack: Vec<gpui::KeyContext> = places
                .iter()
                .map(|place| gpui::KeyContext::parse(place).unwrap())
                .collect();
            let stroke = super::parse_keystroke(keys).unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], &stack);
            found.first().map(|binding| {
                let run = binding
                    .action()
                    .as_any()
                    .downcast_ref::<super::RunCommand>();
                run.expect("a command").name.clone()
            })
        };
        let terminal = [super::ROOT, super::TERMINAL];
        assert_eq!(
            run("ctrl-shift-c", &terminal).as_deref(),
            Some("ui.terminal_copy")
        );
        assert_eq!(
            run("ctrl-shift-v", &terminal).as_deref(),
            Some("ui.terminal_paste")
        );
        assert_eq!(
            run("ctrl-shift-c", &[super::ROOT]).as_deref(),
            Some("toggle_hidden")
        );
        assert_eq!(
            run("ctrl-h", &[super::ROOT]).as_deref(),
            Some("toggle_hidden")
        );
        assert_eq!(run("ctrl-h", &terminal), None, "the program's");
        assert_eq!(run("f4", &terminal).as_deref(), Some("ui.terminal"));
        assert_eq!(
            run("secondary-shift-p", &terminal).as_deref(),
            Some("ui.palette")
        );
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        assert_eq!(
            run("shift-insert", &terminal).as_deref(),
            Some("ui.terminal_paste")
        );
        let planning = format!("{} planning", super::ROOT);
        for root in [super::ROOT, &planning] {
            assert_eq!(
                run("escape", &[root, super::TERMINAL]).as_deref(),
                Some("ui.terminal_escape"),
                "{root}"
            );
        }
        assert_eq!(run("ctrl-k", &[&planning, super::TERMINAL]), None);
        // Elsewhere in the window, as before.
        assert_eq!(
            run("escape", &[&planning, super::PANE]).as_deref(),
            Some("ui.plan_cancel")
        );
        assert_eq!(
            run("ctrl-k", &[&planning]).as_deref(),
            Some("toggle_hidden")
        );
    }

    /// In a window answering another program's dialog, Escape lets go of
    /// a name being typed first, then shows everything a filter hid, and
    /// only then cancels the dialog (the user's choice, 2026-11-19); in
    /// another window, a name typed changes nothing of what it does.
    #[test]
    fn escape_ends_what_is_typed_before_a_dialog() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        let keymap = gpui::Keymap::new(super::gpui_bindings(&super::bindings(&app, &[])));
        let run = |context: &str| -> Option<String> {
            let stack = [
                gpui::KeyContext::parse(super::ROOT).unwrap(),
                gpui::KeyContext::parse(context).unwrap(),
            ];
            let stroke = super::parse_keystroke("escape").unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], &stack);
            found.first().map(|binding| {
                let run = binding
                    .action()
                    .as_any()
                    .downcast_ref::<super::RunCommand>();
                run.expect("a command").name.clone()
            })
        };
        let pane = super::PANE;
        assert_eq!(
            run(&format!("{pane} choosing typing")).as_deref(),
            Some("ui.type_end")
        );
        assert_eq!(
            run(&format!("{pane} choosing filtered typing")).as_deref(),
            Some("ui.type_end")
        );
        assert_eq!(
            run(&format!("{pane} choosing filtered")).as_deref(),
            Some("filter")
        );
        assert_eq!(
            run(&format!("{pane} choosing")).as_deref(),
            Some("ui.chooser_cancel")
        );
        assert_ne!(
            run(&format!("{pane} typing")).as_deref(),
            Some("ui.type_end")
        );
    }

    /// In a dialog's window Escape cancels it wherever the keyboard is
    /// (the files, the sidebar, the timeline, the bar, a button of the
    /// header), unless what is open there takes it first (a list of the
    /// bar, a plan being made); in a window of the user's own the sidebar
    /// gives the keyboard back to the files, and nothing cancels.
    #[test]
    fn escape_cancels_a_dialog_wherever_the_keyboard_is() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        let keymap = gpui::Keymap::new(super::gpui_bindings(&super::bindings(&app, &[])));
        let run = |root: &str, place: &str| -> Option<String> {
            let stack = [
                gpui::KeyContext::parse(root).unwrap(),
                gpui::KeyContext::parse(place).unwrap(),
            ];
            let stroke = super::parse_keystroke("escape").unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], &stack);
            found.first().map(|binding| {
                let run = binding
                    .action()
                    .as_any()
                    .downcast_ref::<super::RunCommand>();
                run.expect("a command").name.clone()
            })
        };
        let root = super::ROOT;
        let dialog = format!("{root} choosing");
        for place in [
            format!("{} choosing", super::PANE),
            format!("{} choosing", super::SIDEBAR),
            format!("{} choosing", super::TIMELINE),
            super::CHOOSER.to_owned(),
            super::VIEW_BUTTONS.to_owned(),
        ] {
            assert_eq!(
                run(&dialog, &place).as_deref(),
                Some("ui.chooser_cancel"),
                "{place}"
            );
        }
        assert_eq!(
            run(&dialog, &format!("{} lists", super::CHOOSER)).as_deref(),
            Some("ui.toolbar_close"),
            "a list of the bar open"
        );
        assert_eq!(
            run(&format!("{dialog} planning"), super::VIEW_BUTTONS).as_deref(),
            Some("ui.plan_cancel")
        );
        assert_eq!(run(root, super::SIDEBAR).as_deref(), Some("ui.focus_pane"));
        assert_ne!(
            run(root, super::VIEW_BUTTONS).as_deref(),
            Some("ui.chooser_cancel")
        );
    }

    /// On a folder unfolded in the sidebar, whose stretch holds the Folders
    /// pane's context inside the sidebar's (ADR-155, 6), gpui offers Alt+Up
    /// to the sidebar's move of a place first, then to the window's Up
    /// (ops-basic's): the shell lets the sidebar's go on from the folders
    /// (`Shell::on_run_command`), so the window's runs there, as from the
    /// files, and no copy of it is kept for the tree.
    #[test]
    fn alt_up_on_a_folder_in_the_sidebar_goes_on_to_the_windows() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        // As ops-basic binds it.
        app.registry.keymap.add(
            "ops-basic",
            KeyBinding {
                keys: "alt-up".into(),
                command: Invocation::new("up"),
                when: None,
            },
        );
        let keymap = gpui::Keymap::new(super::gpui_bindings(&super::bindings(&app, &[])));
        let run = |stack: &[&str]| -> Vec<(String, serde_json::Value)> {
            let stack: Vec<gpui::KeyContext> = stack
                .iter()
                .map(|context| gpui::KeyContext::parse(context).unwrap())
                .collect();
            let stroke = super::parse_keystroke("alt-up").unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], &stack);
            found
                .iter()
                .filter_map(|binding| {
                    let run = binding
                        .action()
                        .as_any()
                        .downcast_ref::<super::RunCommand>()?;
                    Some((run.name.clone(), run.args.clone()))
                })
                .collect()
        };
        let move_up = (
            "ui.sidebar_key".to_owned(),
            serde_json::json!({ "key": "move_up" }),
        );
        let up = ("up".to_owned(), serde_json::json!({}));
        let folder = format!("{} folders selection single dir", super::PANE);
        assert_eq!(
            run(&[super::ROOT, super::SIDEBAR, &folder]),
            [move_up.clone(), up.clone()],
            "the window's next, for the sidebar's to let go on"
        );
        assert_eq!(run(&[super::ROOT, super::SIDEBAR]), [move_up, up]);
        assert_eq!(
            run(&[super::ROOT, super::PANE]),
            [("up".to_owned(), serde_json::json!({}))]
        );
    }

    /// What its place opens in its own way (`Verbs::open`) is not renamed:
    /// F2 is a file's.
    #[test]
    fn what_its_place_opens_has_no_rename_key() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        let keymap = gpui::Keymap::new(super::gpui_bindings(&super::bindings(&app, &[])));
        let renames = |flags: &str| {
            let stack: Vec<_> = [super::ROOT, &format!("{} {flags}", super::PANE)]
                .iter()
                .map(|context| gpui::KeyContext::parse(context).unwrap())
                .collect();
            let stroke = super::parse_keystroke("f2").unwrap();
            !keymap.bindings_for_input(&[stroke], &stack).0.is_empty()
        };
        assert!(renames("selection single"));
        assert!(!renames("selection single opens"));
    }

    /// A button drawn in the pane (the games' Play) takes Enter and Space
    /// while it has the keyboard, before the files' open and Quick Look,
    /// which take what is selected; the files keep both beside it. Copying
    /// and renaming are no keys of a game's.
    #[test]
    fn a_button_in_the_pane_takes_enter_and_space() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        let keymap = gpui::Keymap::new(super::gpui_bindings(&super::bindings(&app, &[])));
        let run = |key: &str, stack: &[&str]| {
            let stack: Vec<_> = stack
                .iter()
                .map(|context| gpui::KeyContext::parse(context).unwrap())
                .collect();
            let stroke = super::parse_keystroke(key).unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], &stack);
            let action = found.first()?.action();
            let run = action.as_any().downcast_ref::<super::RunCommand>()?;
            Some(run.name.clone())
        };
        let games = format!("{} selection single opens", super::PANE);
        let files = format!("{} selection single", super::PANE);
        for key in ["enter", "space"] {
            let button = run(key, &[super::ROOT, &games, crate::modal::BUTTON]);
            assert_eq!(button.as_deref(), Some("ui.toolbar_activate"), "{key}");
            assert_ne!(run(key, &[super::ROOT, &games]), button, "{key}");
        }
        assert!(run("f2", &[super::ROOT, &files]).is_some());
        assert_eq!(run("f2", &[super::ROOT, &games]), None);
    }

    /// In a dialog's window, what is open or being made takes Escape
    /// before the dialog's Cancel, as gpui reads the bindings `install`
    /// makes, its contexts said as the window says them: a modal dialog,
    /// wherever its keyboard is (a button, a switch of a form, a field's
    /// own Escape first), and a plan being made, from the files, the
    /// sidebar and the timeline alike (RS-2, RC-2). What is open inside a
    /// modal (the bulk rename's case list) takes it before the modal, in
    /// either window (FP-1). In a window of the user's own, a modal's
    /// Escape is still its own while a plan is made, and the sidebar's
    /// gives the keyboard back.
    #[test]
    fn a_modal_and_a_plan_take_escape_before_a_dialog() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        // As `install` binds them: a field's own keys, then the window's.
        let mut bindings = crate::input::key_bindings();
        bindings.extend(super::gpui_bindings(&super::bindings(&app, &[])));
        let keymap = gpui::Keymap::new(bindings);
        // What Escape runs there, in the order gpui tries them: the next
        // runs where one lets the key go on.
        let all = |stack: &[gpui::KeyContext]| -> Vec<String> {
            let stroke = super::parse_keystroke("escape").unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], stack);
            found
                .iter()
                .map(|binding| {
                    binding
                        .action()
                        .as_any()
                        .downcast_ref::<super::RunCommand>()
                        .map_or_else(
                            || binding.action().name().to_owned(),
                            |run| run.name.clone(),
                        )
                })
                .collect()
        };
        let run = |stack: &[gpui::KeyContext]| all(stack).into_iter().next();
        let root = |dialog: super::Dialog| {
            let mut context = gpui::KeyContext::parse(super::ROOT).unwrap();
            if dialog.planning {
                context.add("planning");
            }
            if dialog.choosing {
                context.add("choosing");
            }
            context
        };
        let parse = |context: &str| gpui::KeyContext::parse(context).unwrap();
        let (choosing, planning) = (
            super::Dialog {
                choosing: true,
                planning: false,
            },
            super::Dialog {
                choosing: true,
                planning: true,
            },
        );
        let own = super::Dialog {
            choosing: false,
            planning: true,
        };
        // A modal, its button, a form's switch, a prompt's field.
        for dialog in [choosing, planning, own] {
            for inside in [
                vec![parse(crate::modal::BUTTON)],
                vec![parse(super::FORM), parse(crate::modal::BUTTON)],
                vec![parse(super::CONFIRM)],
            ] {
                let mut stack = vec![root(dialog), parse(super::MODAL)];
                stack.extend(inside);
                assert_eq!(
                    run(&stack).as_deref(),
                    Some("ui.dismiss"),
                    "{dialog:?} {stack:?}"
                );
            }
            let field = [
                root(dialog),
                parse(super::MODAL),
                parse(crate::input::KEY_CONTEXT),
            ];
            assert_ne!(run(&field).as_deref(), Some("ui.dismiss"), "the field's");
            assert_ne!(run(&field).as_deref(), Some("ui.chooser_cancel"));
            assert_eq!(
                run(&[root(dialog), parse(super::MODAL), parse(super::REVIEW)]).as_deref(),
                Some("ui.review_cancel")
            );
            // The bulk rename's case as a dropdown, its list open: Escape
            // closes the list, the dialog stays; closed, the dialog's.
            let mut case = parse(super::BULK_CASE);
            let bulk = [root(dialog), parse(super::MODAL), parse(super::BULK)];
            let closed = [bulk.as_slice(), &[case.clone()]].concat();
            assert_eq!(run(&closed).as_deref(), Some("ui.dismiss"), "{dialog:?}");
            case.add("lists");
            let open = [bulk.as_slice(), &[case]].concat();
            assert_eq!(
                run(&open).as_deref(),
                Some("ui.toolbar_close"),
                "{dialog:?}"
            );
        }
        // A plan being made lets go before the dialog does, wherever the
        // keyboard is; once made, the dialog's Cancel again.
        for place in [super::PANE, super::SIDEBAR, super::TIMELINE] {
            let at = |dialog| vec![root(dialog), super::placed(place, dialog)];
            assert_eq!(
                run(&at(planning)).as_deref(),
                Some("ui.plan_cancel"),
                "{place}"
            );
            assert_eq!(
                run(&at(choosing)).as_deref(),
                Some("ui.chooser_cancel"),
                "{place}"
            );
        }
        // What is typed or filtered in the files still goes first.
        let mut typing = super::placed(super::PANE, planning);
        typing.add("typing");
        assert_eq!(
            run(&[root(planning), typing]).as_deref(),
            Some("ui.type_end")
        );
        // A window of the user's own: the sidebar's Escape, not the plan's.
        assert_eq!(
            run(&[root(own), super::placed(super::SIDEBAR, own)]).as_deref(),
            Some("ui.focus_pane")
        );
        // The Save dialog's name lets Escape go on past its field's own
        // (`TextInput::let_escape_go_on`): to a list of the bar open, then
        // to a plan being made, then to the dialog's Cancel (FP-2).
        let own_cancel = run(&[parse(crate::input::KEY_CONTEXT)]);
        let name = |dialog, lists: bool| {
            let mut bar = parse(super::CHOOSER);
            if lists {
                bar.add("lists");
            }
            let found = all(&[root(dialog), bar, parse(crate::input::KEY_CONTEXT)]);
            assert_eq!(found.first(), own_cancel.as_ref(), "the field's");
            found.get(1).cloned()
        };
        assert_eq!(name(planning, false).as_deref(), Some("ui.plan_cancel"));
        assert_eq!(name(choosing, false).as_deref(), Some("ui.chooser_cancel"));
        for dialog in [planning, choosing] {
            assert_eq!(name(dialog, true).as_deref(), Some("ui.toolbar_close"));
        }
    }

    /// With a key scheme that binds Escape in the files (vim's: back to
    /// the item under the cursor, and the end of a sweep), a dialog's
    /// window keeps the order Escape has there: what is swept, filtered or
    /// typed first, then a plan being made, then the dialog's Cancel, the
    /// scheme's selection never (as the plugins' `select_none`). A window
    /// of the user's own keeps the scheme's Escape as it was, over a
    /// filter too, and what hides what there is unchanged; it names none
    /// of a dialog's keys, with the scheme or without
    /// (`the_users_windows_name_no_dialog_key`).
    #[test]
    fn a_scheme_keeps_a_dialogs_escape_in_its_order() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        for (command, args, when) in [
            (
                "ui.cursor",
                serde_json::json!({"to": "here", "step": "select"}),
                "pane",
            ),
            ("select_sweep_end", serde_json::json!({}), "pane sweep"),
        ] {
            app.registry.schemes.add(
                "vim",
                KeyBinding {
                    keys: "escape".into(),
                    command: Invocation::with_args(command, &args),
                    when: Some(when.into()),
                },
            );
        }
        let bound = super::bindings(&app, &[]);
        let keymap = gpui::Keymap::new(super::gpui_bindings(&bound));
        let run = |dialog: super::Dialog, flags: &[&str]| -> Option<String> {
            let mut root = gpui::KeyContext::parse(super::ROOT).unwrap();
            if dialog.planning {
                root.add("planning");
            }
            if dialog.choosing {
                root.add("choosing");
            }
            let mut pane = super::placed(super::PANE, dialog);
            for flag in flags {
                pane.add(*flag);
            }
            let stroke = super::parse_keystroke("escape").unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], &[root, pane]);
            found.first().map(|binding| {
                let run = binding
                    .action()
                    .as_any()
                    .downcast_ref::<super::RunCommand>();
                run.expect("a command").name.clone()
            })
        };
        let dialog = |choosing, planning| super::Dialog { choosing, planning };
        let (own, own_planning) = (dialog(false, false), dialog(false, true));
        let (choosing, planning) = (dialog(true, false), dialog(true, true));
        for (at, flags, runs) in [
            (own, &[][..], "ui.cursor"),
            (own_planning, &[], "ui.cursor"),
            (own, &["filtered"], "ui.cursor"),
            (own, &["sweep"], "select_sweep_end"),
            (choosing, &[], "ui.chooser_cancel"),
            (planning, &[], "ui.plan_cancel"),
            (choosing, &["filtered"], "filter"),
            (planning, &["filtered"], "filter"),
            (choosing, &["typing"], "ui.type_end"),
            (choosing, &["sweep"], "select_sweep_end"),
            (planning, &["sweep"], "select_sweep_end"),
        ] {
            assert_eq!(run(at, flags).as_deref(), Some(runs), "{at:?} {flags:?}");
        }
        // What the Keyboard page, F1 and the menus read: the scheme's
        // Escape still hides the filter's in a window of the user's own,
        // and hides none of the dialog's.
        let hidden = |command: &str, when: &str| {
            bound
                .iter()
                .find(|b| {
                    b.keys == "escape"
                        && b.command.as_ref().is_some_and(|(name, _)| name == command)
                        && b.context == context_of(Some(when))
                })
                .map(|b| b.hidden_by.is_some())
        };
        assert_eq!(hidden("filter", "pane filtered"), Some(true));
        assert_eq!(hidden("filter", "pane choosing filtered"), Some(false));
        assert_eq!(
            hidden("ui.chooser_cancel", "pane choosing !planning"),
            Some(false)
        );
        assert_eq!(
            hidden("ui.plan_cancel", "pane choosing planning"),
            Some(false)
        );
        the_users_windows_name_no_dialog_key(&app, true);
        let tmp = tempfile::tempdir().unwrap();
        let plain =
            skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&plain);
        the_users_windows_name_no_dialog_key(&plain, false);
    }

    /// A window of the user's own names what it would name if no binding
    /// said `choosing`: the hints the palette, the menus, F1 and the strip
    /// of a sequence read there (`Hints::named_in`), and the Keyboard
    /// page's rows of its keys. A dialog's window names its own keys, each
    /// listed once on the page, in a row of its own saying so. `scheme`:
    /// whether the app has the scheme's Escape (which hides the filter's
    /// in the user's windows).
    fn the_users_windows_name_no_dialog_key(app: &skwir_core::App, scheme: bool) {
        let all = super::bindings(app, &[]);
        let without = super::bound_of(
            specs(app, &[])
                .into_iter()
                .filter(|spec| super::works_in_window(&spec.context, false))
                .collect(),
        );
        assert!(without.len() < all.len(), "the shell binds a dialog's keys");
        let said = |hint: &KeyHint| {
            (
                hint.keys.clone(),
                hint.command.clone(),
                hint.args.clone(),
                hint.context.clone(),
                hint.layer,
            )
        };
        let hints = super::Hints::new(super::hints_of(&all));
        let named: Vec<_> = hints.named_in(false).map(said).collect();
        let before: Vec<_> = super::hints_of(&without).iter().map(said).collect();
        assert_eq!(named, before, "scheme: {scheme}");
        for command in ["ui.chooser_cancel", "ui.type_end"] {
            assert_eq!(hints.of(command, false).count(), 0, "{command}");
            assert!(hints.of(command, true).count() > 0, "{command}");
        }
        // The filter's Escape, which the scheme's hides in the user's
        // windows and not in a dialog's.
        let escape = Some(display_keys("escape"));
        let filter = |choosing| {
            super::keys_for(
                hints.of("filter", choosing),
                "filter",
                &serde_json::json!({}),
            )
        };
        assert_eq!(filter(false), escape.clone().filter(|_| !scheme));
        assert_eq!(filter(true), escape);
        // The Keyboard page: the rows of the user's windows as they would
        // be without a dialog's keys, and those listed apart.
        let page = |bound: &[super::Bound]| crate::settings_keys::Keyboard::read(app, bound, &[]);
        let rows = |keyboard: &crate::settings_keys::Keyboard| {
            keyboard
                .actions
                .iter()
                .filter(|action| !action.dialog)
                .map(|action| {
                    (
                        action.place_id.clone(),
                        action.command.clone(),
                        action.args.clone(),
                        action.chips.clone(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let (shown, plain) = (page(&all), page(&without));
        assert_eq!(rows(&shown), rows(&plain), "scheme: {scheme}");
        let dialogs: Vec<_> = shown.actions.iter().filter(|a| a.dialog).collect();
        assert!(
            dialogs.iter().any(|a| a.command == "filter"),
            "the filter's copy, apart"
        );
        // Each of its keys says it is a dialog's window's.
        for action in dialogs {
            for chip in &action.chips {
                assert!(
                    chip.flags.split_whitespace().any(|flag| flag == "choosing"),
                    "{} {}: {}",
                    action.place_id,
                    action.command,
                    chip.flags
                );
            }
        }
    }

    /// A viewer's Escape and Ctrl+W close it as a tab closes (ADR-151, 4):
    /// they are its card's keys, and a dialog over it (a question, a plan
    /// to look over, F1's overview in its filter's field), drawn outside
    /// the card, takes the keyboard as it opens, so they never reach the
    /// viewer from there, as Ctrl+W never closes a tab; Close Window's own
    /// key closes it from anywhere, as Quit does (`Shell::dialog_takes`).
    #[test]
    fn a_dialog_over_a_viewer_holds_its_ctrl_w() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        let keymap = gpui::Keymap::new(super::gpui_bindings(&super::bindings(&app, &[])));
        let run = |keys: &str, places: &[&str]| -> Option<String> {
            let stack: Vec<gpui::KeyContext> = places
                .iter()
                .map(|place| gpui::KeyContext::parse(place).unwrap())
                .collect();
            let stroke = super::parse_keystroke(keys).unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], &stack);
            found.first().and_then(|binding| {
                let run = binding
                    .action()
                    .as_any()
                    .downcast_ref::<super::RunCommand>();
                run.map(|run| run.name.clone())
            })
        };
        let card = [super::ROOT, super::VIEWER];
        for keys in ["secondary-w", "escape", "secondary-shift-w"] {
            assert_eq!(
                run(keys, &card).as_deref(),
                Some("ui.close_window"),
                "{keys}"
            );
        }
        for dialog in [
            [super::ROOT, super::MODAL, super::CONFIRM],
            [super::ROOT, super::MODAL, super::REVIEW],
            [super::ROOT, "Shortcuts", crate::input::KEY_CONTEXT],
        ] {
            for keys in ["secondary-w", "escape"] {
                assert_ne!(
                    run(keys, &dialog).as_deref(),
                    Some("ui.close_window"),
                    "{keys} in {dialog:?}"
                );
            }
            assert_eq!(
                run("secondary-shift-w", &dialog).as_deref(),
                Some("ui.close_window"),
                "{dialog:?}"
            );
            assert_eq!(
                run("secondary-q", &dialog).as_deref(),
                Some("ui.quit"),
                "{dialog:?}"
            );
        }
    }

    /// In a dialog's window Ctrl+Q is the dialog's Cancel wherever the
    /// keyboard is, the files, the address or the sidebar, as GPUI reads
    /// the bindings `install` makes; in a window of the user's own it is
    /// Quit (ADR-144, 1).
    #[test]
    fn ctrl_q_cancels_a_dialog_and_quits_elsewhere() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        let keymap = gpui::Keymap::new(super::gpui_bindings(&super::bindings(&app, &[])));
        let run = |root: &str, place: &str| -> Option<String> {
            let stack = [
                gpui::KeyContext::parse(root).unwrap(),
                gpui::KeyContext::parse(place).unwrap(),
            ];
            let stroke = super::parse_keystroke("secondary-q").unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], &stack);
            found.first().map(|binding| {
                let run = binding
                    .action()
                    .as_any()
                    .downcast_ref::<super::RunCommand>();
                run.expect("a command").name.clone()
            })
        };
        let (root, pane) = (super::ROOT, super::PANE);
        let dialog = format!("{root} choosing");
        for place in [
            format!("{pane} choosing"),
            super::ADDRESS.to_owned(),
            super::SIDEBAR.to_owned(),
        ] {
            assert_eq!(
                run(&dialog, &place).as_deref(),
                Some("ui.chooser_cancel"),
                "{place}"
            );
        }
        for place in [pane, super::ADDRESS, super::SIDEBAR] {
            assert_eq!(run(root, place).as_deref(), Some("ui.quit"), "{place}");
        }
    }

    /// Tab and Shift+Tab in a menu walk its rows, as the arrows do (GTK's
    /// menus), never the dialog or the window behind it, whose controls
    /// they walk where no menu has the keyboard (review UI-2).
    #[test]
    fn tab_walks_a_menu_s_rows() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        let keymap = gpui::Keymap::new(super::gpui_bindings(&super::bindings(&app, &[])));
        let run = |keys: &str, places: &[&str]| -> Option<String> {
            let stack: Vec<gpui::KeyContext> = places
                .iter()
                .map(|place| gpui::KeyContext::parse(place).unwrap())
                .collect();
            let stroke = super::parse_keystroke(keys).unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], &stack);
            found.first().map(|binding| {
                let run = binding
                    .action()
                    .as_any()
                    .downcast_ref::<super::RunCommand>();
                run.expect("a command").name.clone()
            })
        };
        let (root, menu) = (super::ROOT, super::MENU);
        let dialog = format!("{root} choosing");
        // A menu drawn over the window, its dialog's, or inside a form.
        for stack in [
            vec![root, menu],
            vec![dialog.as_str(), menu],
            vec![root, super::FORM, menu],
        ] {
            assert_eq!(
                run("tab", &stack).as_deref(),
                Some("ui.menu_down"),
                "{stack:?}"
            );
            assert_eq!(
                run("shift-tab", &stack).as_deref(),
                Some("ui.menu_up"),
                "{stack:?}"
            );
        }
        // Where no menu has the keyboard, Tab walks on.
        assert_eq!(
            run("tab", &[root, super::ADDRESS]).as_deref(),
            Some("ui.toolbar_next")
        );
        assert_eq!(
            run("shift-tab", &[root, super::FORM]).as_deref(),
            Some("ui.toolbar_prev")
        );
    }

    /// Ctrl+G in a dialog's window, wherever the keyboard is there, goes to
    /// the folder of the window used last (ADR-157); elsewhere it does
    /// nothing of the dialogs'.
    #[test]
    fn ctrl_g_in_a_dialog_goes_to_the_last_window_s_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        let keymap = gpui::Keymap::new(super::gpui_bindings(&super::bindings(&app, &[])));
        let run = |root: &str, place: &str| -> Option<String> {
            let stack = [
                gpui::KeyContext::parse(root).unwrap(),
                gpui::KeyContext::parse(place).unwrap(),
            ];
            let stroke = super::parse_keystroke("secondary-g").unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], &stack);
            found.first().map(|binding| {
                let run = binding
                    .action()
                    .as_any()
                    .downcast_ref::<super::RunCommand>();
                run.expect("a command").name.clone()
            })
        };
        let (root, pane) = (super::ROOT, super::PANE);
        let dialog = format!("{root} choosing");
        for place in [
            format!("{pane} choosing"),
            super::ADDRESS.to_owned(),
            super::SIDEBAR.to_owned(),
        ] {
            assert_eq!(
                run(&dialog, &place).as_deref(),
                Some("ui.chooser_last_window"),
                "{place}"
            );
        }
        assert_ne!(
            run(root, pane).as_deref(),
            Some("ui.chooser_last_window"),
            "not in the user's own windows"
        );
    }

    /// The arrows go to what has the keyboard in a preview, deepest first,
    /// read as GPUI reads the bindings `install` makes: the pages, a
    /// picture, a page of reading scroll (`ui.preview_scroll`); an
    /// archive's files, a map, rows of text, a player and peek keep their
    /// own; on the whole screen, what is shown takes them before the
    /// screen's step, which only what holds no keyboard of its own leaves.
    #[test]
    fn the_arrows_go_to_what_has_the_keyboard_in_a_preview() {
        use super::{
            FULLSCREEN, IMAGE, INSPECTOR, MAP, MEDIA, PEEK, PREVIEW, READER, ROOT, SLIDESHOW,
            VIEWER,
        };
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        let keymap = gpui::Keymap::new(super::gpui_bindings(&super::bindings(&app, &[])));
        let run = |keys: &str, places: &[&str]| -> Option<(String, serde_json::Value)> {
            let stack: Vec<gpui::KeyContext> = places
                .iter()
                .map(|place| gpui::KeyContext::parse(place).unwrap())
                .collect();
            let stroke = super::parse_keystroke(keys).unwrap();
            let (found, _) = keymap.bindings_for_input(&[stroke], &stack);
            found.first().map(|binding| {
                let run = binding
                    .action()
                    .as_any()
                    .downcast_ref::<super::RunCommand>()
                    .expect("a command");
                (run.name.clone(), run.args.clone())
            })
        };
        let scroll = |to: &str| {
            Some((
                "ui.preview_scroll".to_owned(),
                serde_json::json!({ "to": to }),
            ))
        };
        let name = |keys: &str, places: &[&str]| run(keys, places).map(|(name, _)| name);
        // The frame of what is shown, then what holds the keyboard in it.
        let reader = [ROOT, "Preview DocumentReader", READER];
        for (keys, to) in [
            ("up", "up"),
            ("down", "down"),
            ("left", "left"),
            ("right", "right"),
        ] {
            assert_eq!(run(keys, &reader), scroll(to), "{keys}");
            assert_eq!(run(keys, &[ROOT, IMAGE]), scroll(to), "{keys}");
            let reading = [ROOT, PREVIEW, INSPECTOR];
            assert_eq!(run(keys, &reading), scroll(to), "{keys}");
        }
        assert_eq!(
            name("pagedown", &reader).as_deref(),
            Some("ui.preview_page")
        );
        let reading = [ROOT, PREVIEW, INSPECTOR];
        assert_eq!(
            run("pagedown", &reading),
            Some((
                "ui.inspect".to_owned(),
                serde_json::json!({"action":"scroll","to":"page_down"})
            ))
        );
        // Rows of text go a row up or down; sideways is the preview's.
        let text = [ROOT, PREVIEW, "Inspector PreviewText"];
        assert_eq!(name("up", &text).as_deref(), Some("ui.inspect"));
        assert_eq!(run("left", &text), scroll("left"));
        let members = [ROOT, PREVIEW, "Inspector PreviewMembers"];
        for keys in ["up", "down", "left", "right"] {
            assert_eq!(name(keys, &members).as_deref(), Some("ui.inspect"));
            let map = [ROOT, PREVIEW, INSPECTOR, MAP];
            assert_eq!(name(keys, &map).as_deref(), Some("ui.map_pan"));
            let model = [ROOT, PREVIEW, INSPECTOR, super::MODEL];
            assert_eq!(name(keys, &model).as_deref(), Some("ui.model_turn"));
            let shifted = format!("shift-{keys}");
            assert_eq!(name(&shifted, &model).as_deref(), Some("ui.model_pan"));
            assert_eq!(name(keys, &[ROOT, PEEK]).as_deref(), Some("ui.cursor"));
        }
        assert_eq!(
            name("left", &[ROOT, MEDIA]).as_deref(),
            Some("ui.preview_seek")
        );
        // A film or a track in peek and in a viewer's window (issue #53):
        // Up and Down walk the files; Left and Right too until it is
        // played, then they seek. In the panel and on the whole screen
        // they are the player's.
        let arrived = "MediaPlayer walks unplayed";
        let played = "MediaPlayer walks";
        for (card, walk) in [(PEEK, "ui.cursor"), (VIEWER, "ui.viewer_step")] {
            for keys in ["up", "down", "left", "right"] {
                let on = [ROOT, card, arrived];
                assert_eq!(name(keys, &on).as_deref(), Some(walk), "{card} {keys}");
                let beside = [ROOT, card];
                assert_eq!(run(keys, &on), run(keys, &beside), "{card} {keys}");
            }
            for keys in ["up", "down"] {
                assert_eq!(name(keys, &[ROOT, card, played]).as_deref(), Some(walk));
            }
            for keys in ["left", "right"] {
                let seeks = name(keys, &[ROOT, card, played]);
                assert_eq!(seeks.as_deref(), Some("ui.preview_seek"));
            }
            for keys in ["secondary-left", "secondary-right"] {
                let seeks = name(keys, &[ROOT, card, arrived]);
                assert_eq!(seeks.as_deref(), Some("ui.preview_seek"), "{keys}");
            }
            for keys in ["secondary-up", "secondary-down", "space", "m"] {
                for player in [arrived, played] {
                    let on = name(keys, &[ROOT, card, player]);
                    assert_eq!(on.as_deref(), Some("ui.media_control"), "{keys}");
                }
            }
        }
        // A film among an archive's files: its list keeps the arrows, and
        // Space and M are the player's rather than peek's.
        let listed = [ROOT, PEEK, "Inspector PreviewMembers plays"];
        for keys in ["up", "down", "left", "right"] {
            assert_eq!(name(keys, &listed).as_deref(), Some("ui.inspect"));
        }
        for keys in ["space", "m"] {
            assert_eq!(name(keys, &listed).as_deref(), Some("ui.media_control"));
        }
        let still = [ROOT, PEEK, "Inspector PreviewMembers"];
        assert_eq!(name("space", &still).as_deref(), Some("ui.peek_close"));
        for keys in ["up", "down"] {
            for path in [&[ROOT, MEDIA][..], &[ROOT, FULLSCREEN, MEDIA][..]] {
                let louder = name(keys, path);
                assert_eq!(louder.as_deref(), Some("ui.media_control"), "{keys}");
            }
        }
        // On the whole screen.
        let screen = format!("{FULLSCREEN} {SLIDESHOW}");
        let pages = [ROOT, FULLSCREEN, "Preview DocumentReader", READER];
        assert_eq!(run("right", &pages), scroll("right"));
        assert_eq!(run("right", &[ROOT, &screen, IMAGE]), scroll("right"));
        assert_eq!(
            name("right", &[ROOT, &screen]).as_deref(),
            Some("ui.fullscreen_step")
        );
    }

    /// The layers stand in their order whatever order the plugins came in:
    /// a scheme over the shell over a plugin, the user over everything.
    #[test]
    fn layers_stand_in_their_order() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let bind = |keys: &str, command: &str| KeyBinding {
            keys: keys.into(),
            command: Invocation::new(command),
            when: Some("pane".into()),
        };
        app.registry
            .schemes
            .add("scheme", bind("space", "ui.cursor_pick"));
        app.registry
            .keymap
            .add("late-plugin", bind("space", "late"));
        let user = [UserBinding {
            id: "1".into(),
            keys: "space".into(),
            command: None,
            when: Some("pane".into()),
        }];
        let space: Vec<(Option<String>, Layer)> = specs(&app, &user)
            .into_iter()
            .filter(|s| s.keys == "space" && s.context == "Pane")
            .map(|s| (s.command.map(|(name, _)| name), s.layer))
            .collect();
        assert_eq!(
            space,
            [
                (Some("late".into()), Layer::Plugin),
                (Some("ui.peek".into()), Layer::Shell),
                (Some("ui.cursor_pick".into()), Layer::Scheme),
                (None, Layer::User),
            ]
        );
    }

    /// A binding of the user's to a command nothing registers (its plugin
    /// is off) binds nothing: the key under it works until the plugin is
    /// back, and then the binding is the user's again.
    #[test]
    fn a_binding_waits_for_the_plugin_of_its_command() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        app.registry.keymap.add(
            "plugin",
            KeyBinding {
                keys: "ctrl-m".into(),
                command: Invocation::new("plugin.default"),
                when: None,
            },
        );
        let user = [UserBinding {
            id: "1".into(),
            keys: "ctrl-m".into(),
            command: Some(Invocation::new("later.open")),
            when: None,
        }];
        let on_ctrl_m = |app: &skwir_core::App| -> Vec<String> {
            specs(app, &user)
                .into_iter()
                .filter(|s| s.keys == "ctrl-m")
                .filter_map(|s| s.command.map(|(name, _)| name))
                .collect()
        };
        assert!(super::dormant(&app, &user[0]));
        assert_eq!(on_ctrl_m(&app), ["plugin.default"]);
        app.commands.register::<skwir_core::command::NoArgs, _>(
            "later",
            skwir_core::command::Topic::Files,
            "later.open",
            Words::as_written("Open"),
            Words::as_written(""),
            |_, _| Ok(skwir_core::command::Outcome::Done),
        );
        assert!(!super::dormant(&app, &user[0]));
        assert_eq!(on_ctrl_m(&app), ["plugin.default", "later.open"]);
    }

    /// A key GPUI cannot parse is skipped with a warning at startup: the
    /// shell's own must all parse, including the unusual names (the Menu
    /// key, the keypad's plus).
    #[test]
    fn every_builtin_key_parses() {
        let keys = BUILTIN
            .iter()
            .map(|(keys, ..)| (*keys).to_owned())
            .chain(
                BUILTIN_ARGS
                    .iter()
                    .chain(super::TERMINAL_KEYS)
                    .map(|(keys, ..)| (*keys).to_owned()),
            )
            .chain(zoom_specs().map(|(keys, ..)| keys));
        for keys in keys {
            assert!(valid_keys(&keys), "{keys}");
        }
    }

    #[test]
    fn every_zoom_key_zooms_everything_that_zooms() {
        let zooms: Vec<_> = zoom_specs().collect();
        for context in [context_of(None), context_of(Some("reader"))] {
            // Ctrl's, Cmd's on a Mac (`secondary`).
            for keys in [
                "secondary-=",
                "secondary-+",
                "secondary-add",
                "secondary--",
                "secondary-0",
            ] {
                assert!(
                    zooms.iter().any(|(k, _, _, c)| super::normal_keys(k)
                        == super::normal_keys(keys)
                        && *c == context),
                    "{keys} in {context}"
                );
            }
        }
    }

    #[test]
    fn a_place_to_go_is_named() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let title = |args| super::named_title(&app, "navigate", &args).map(|t| t.english());
        assert_eq!(
            title(serde_json::json!({ "location": "~" })).as_deref(),
            Some("Go to your home folder")
        );
        assert_eq!(
            title(serde_json::json!({ "location": "/nowhere/Téléchargements" })).as_deref(),
            Some("Go to Téléchargements")
        );
        assert_eq!(title(serde_json::json!({})), None);
    }

    /// Activity open is a place the keyboard reaches and leaves: Escape
    /// there gives it back to the files.
    #[test]
    fn activity_is_a_place_left_by_escape() {
        assert_eq!(context_of(Some("activity")), super::ACTIVITY);
        assert_eq!(context_label(super::ACTIVITY), "Activity");
        assert!(
            super::BUILTIN
                .iter()
                .any(|&(keys, command, when)| keys == "escape"
                    && command == "ui.focus_pane"
                    && when == Some("activity"))
        );
    }

    /// Every place F1 and the Keyboard page name has words of its own.
    #[test]
    fn every_place_is_named_by_its_words() {
        for place in super::PLACES {
            assert!(super::group_words(place.group).is_some(), "{}", place.token);
        }
        let english = |token: &str| {
            let place = super::PLACES.iter().find(|p| p.token == token).unwrap();
            place.words().english()
        };
        assert_eq!(english("pane"), "File list");
        assert_eq!(english("setting_keys"), "Settings");
        assert_eq!(english("toolbar_choice"), "Toolbars");
    }

    #[test]
    fn contexts_read_as_places_and_conditions() {
        assert_eq!(context_label("Shell"), "Anywhere");
        assert_eq!(
            context_label("Pane && single"),
            "File list (one item selected)"
        );
    }

    #[test]
    fn keys_become_caps_including_the_minus_key() {
        assert_eq!(key_caps("ctrl-shift-p"), vec![vec!["Ctrl", "Shift", "P"]]);
        assert_eq!(key_caps("ctrl--"), vec![vec!["Ctrl", "-"]]);
        assert_eq!(key_caps("g g"), vec![vec!["G"], vec!["G"]]);
        assert_eq!(key_caps("G"), vec![vec!["Shift", "G"]]);
        assert_eq!(key_caps("shift-g"), vec![vec!["Shift", "G"]]);
        assert_eq!(display_keys(", M"), ", Shift+M");
        // A Mac's Option key is drawn as its keyboard prints it.
        let alt = if cfg!(target_os = "macos") {
            "⌥"
        } else {
            "Alt"
        };
        assert_eq!(key_caps("alt-pageup"), vec![vec![alt, "Page Up"]]);
        assert_eq!(display_keys("ctrl-shift-n"), "Ctrl+Shift+N");
        if !cfg!(target_os = "macos") {
            assert_eq!(display_keys("secondary-shift-n"), "Ctrl+Shift+N");
            assert_eq!(
                super::normal_keys("secondary-c g"),
                super::normal_keys("ctrl-c g")
            );
        }
    }

    #[test]
    fn a_menu_names_the_key_that_does_its_item_where_it_is() {
        let hint = |keys: &str, command: &str, when: &str| KeyHint {
            keys: keys.into(),
            command: command.into(),
            args: serde_json::json!({}),
            context: context_of(Some(when)),
            layer: Layer::Plugin,
        };
        let hints = [
            hint("delete", "trash", "pane selection !refs"),
            hint("delete", "take_out", "pane selection refs"),
        ];
        let in_a_tag = |flag: &str| match flag {
            "selection" | "refs" => Some(true),
            _ => None,
        };
        let args = serde_json::json!({});
        assert_eq!(keys_for_where(&hints, "trash", &args, in_a_tag), None);
        assert_eq!(
            keys_for_where(&hints, "take_out", &args, in_a_tag).as_deref(),
            Some("Delete")
        );
        let in_a_folder = |flag: &str| (flag == "refs").then_some(false);
        assert_eq!(
            keys_for_where(&hints, "trash", &args, in_a_folder).as_deref(),
            Some("Delete")
        );
    }

    /// A Mac's menu bar item can act where one of its command's bindings
    /// holds on the pane: Move to Trash with a selection outside a tag,
    /// the other pane's focus while split, Usage's keys in Usage; a place
    /// (the address field) and the window's own keys hold wherever the
    /// keyboard is, and a command bound nowhere never acts.
    #[test]
    fn a_menu_bar_item_acts_where_its_keys_hold_on_the_pane() {
        let hint = |command: &str, when: Option<&str>| KeyHint {
            keys: "f9".into(),
            command: command.into(),
            args: serde_json::json!({}),
            context: context_of(when),
            layer: Layer::Plugin,
        };
        let hints = [
            hint("trash", Some("pane selection !refs")),
            hint("ui.focus_other_pane", Some("pane split")),
            hint("usage.up", Some("pane usage")),
            hint("ui.focus_address", Some("address")),
            hint("ui.focus_address", Some("pane selection")),
            hint("ui.new_window", None),
        ];
        let pane = |flags: &[&str]| {
            let mut context = gpui::KeyContext::default();
            context.add(PANE);
            for flag in flags {
                context.add(*flag);
            }
            context
        };
        let args = serde_json::json!({});
        let acts =
            |command: &str, flags: &[&str]| acts_on_the_pane(&hints, command, &args, &pane(flags));
        assert!(!acts("trash", &["list"]), "nothing selected");
        assert!(acts("trash", &["list", "selection"]));
        assert!(!acts("trash", &["list", "selection", "refs"]), "in a tag");
        assert!(!acts("ui.focus_other_pane", &["selection"]));
        assert!(acts("ui.focus_other_pane", &["split"]));
        assert!(!acts("usage.up", &["list"]));
        assert!(acts("usage.up", &["usage"]));
        assert!(acts("ui.focus_address", &[]), "a place holds");
        assert!(acts("ui.new_window", &[]));
        assert!(!acts("ui.nothing", &["selection"]), "bound nowhere");
        let other = serde_json::json!({ "view": "grid" });
        assert!(
            !acts_on_the_pane(&hints, "ui.new_window", &other, &pane(&[])),
            "its arguments' bindings alone"
        );
    }

    /// A record's `when` reads back from the context it made, so a key
    /// added beside another works where that one does.
    #[test]
    fn a_context_reads_back_as_its_when() {
        for when in [
            "pane single !restores",
            "pane selection|folder",
            "palette|choose|form",
            "sidebar",
            "split",
        ] {
            assert_eq!(
                super::when_of(&context_of(Some(when))).as_deref(),
                Some(when)
            );
        }
        assert_eq!(super::when_of(&context_of(None)), None);
    }

    /// A binding's place, as the Keyboard page groups it: the settings'
    /// contexts are one place, the lists one picks from are their places
    /// named once, a plugin's own context a place after skwir's.
    #[test]
    fn a_context_is_a_place_with_conditions() {
        let anywhere = super::place_of(&context_of(None));
        assert_eq!(
            (anywhere.place.english(), anywhere.rank),
            ("Anywhere".into(), 0)
        );
        assert!(anywhere.conditions.is_empty());
        let rename = super::place_of(&context_of(Some("pane single !restores")));
        assert_eq!(rename.place.english(), "File list");
        // Joined as a list is, in the reader's language.
        assert_eq!(
            rename.conditions.english(),
            "one item selected and not in the trash"
        );
        assert_eq!(rename.flags, "single !restores");
        assert!(!rename.inside);
        let settings = super::place_of(&context_of(Some("setting_control")));
        assert_eq!(settings.place.english(), "Settings");
        assert!(settings.inside);
        let lists = super::place_of(&context_of(Some("palette|form")));
        assert_eq!(lists.place.english(), "Command palette and Forms");
        assert!(lists.inside);
        let own = super::place_of("UsageMap && selection");
        assert_eq!(own.place.english(), "UsageMap");
        assert!(own.rank > rename.rank);
        assert_eq!(own.conditions.english(), "with a selection");
    }

    #[test]
    fn when_tokens_map_to_contexts_and_flags() {
        assert_eq!(context_of(None), "Shell");
        assert_eq!(context_of(Some("pane")), "Pane");
        assert_eq!(context_of(Some("pane single")), "Pane && single");
        assert_eq!(context_of(Some("address")), "AddressBar");
        assert_eq!(context_of(Some("  ")), "Shell");
        assert_eq!(
            context_of(Some("pane selection|folder")),
            "Pane && (selection || folder)"
        );
        assert_eq!(
            context_label(&context_of(Some("pane selection|folder"))),
            "File list (with a selection or in a folder)"
        );
    }
}
