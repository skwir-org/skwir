//! The terminal panel (ADR-019): a shell under the panes, as in Dolphin.
//!
//! The terminal plugin runs the shell and keeps its screen; this module
//! opens a session through `App::terminals`, draws the screen it publishes
//! (`elements::terminal`) and sends it what the user does. The panel spans
//! the panes of the tab shown and follows the active one: when that pane
//! goes elsewhere the session is told (`Input::Follow`), and when the user
//! changes directory in the shell (`Screen::moved`) the pane goes there.
//!
//! Hiding the panel (F4) keeps the shell and its history; it ends when the
//! shell exits, when the plugin is disabled, or with the window. The keys
//! the window binds are the shell's while it has the keyboard, but F4 and
//! the palette (`keymap::TERMINAL_PASSTHROUGH`); the terminal's own keys
//! (Ctrl+Shift+C and V, Shift+Insert for the primary selection) are bound
//! in its place.
//!
//! Its links (ADR-029) follow Ctrl+click, or the keyboard: Ctrl+Shift+O
//! labels them, and typing a label follows its link (in a tab of its own
//! in capitals), as foot's and kitty's hints do.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, ClipboardItem, Context, CursorStyle, DragMoveEvent, ExternalPaths, FocusHandle,
    Hsla, KeyDownEvent, Window, div, prelude::*, px,
};
use skwir_core::terminal::{
    Input, Key, KeyCode, Mods, Palette, Screen, Size, Spawn, TerminalSession,
};
use skwir_core::words;
use skwir_core::words::Words;

use crate::dnd::DragPayload;
use crate::elements::terminal::{Colors, GridState, TerminalGrid};
use crate::keymap;
use crate::menu::MenuHost;
use crate::shell::Shell;
use crate::sizes::Part;
use crate::theme::Theme;

/// The panel's height until its edge is dragged, and the least it keeps.
const DEFAULT_HEIGHT: f32 = 240.;
const MIN_HEIGHT: f32 = 90.;

pub struct TerminalState {
    pub open: bool,
    /// As the edge was dragged; `None` until then.
    pub height: Option<f32>,
    pub focus: FocusHandle,
    session: Option<Arc<dyn TerminalSession>>,
    /// A shell is being started on a worker.
    opening: bool,
    screen: Arc<Screen>,
    revision: u64,
    /// `Screen::moved` last acted on.
    moved: u64,
    /// `App::terminals` revision last looked at.
    provider_revision: u64,
    /// The folder the session was last told the pane shows.
    followed: Option<PathBuf>,
    /// What the volumes about to be let go of last moved with
    /// (`App::letting_go_now`): a shell there is told to leave once each.
    letting_seen: u64,
    palette: Option<Palette>,
    /// Whether the session was told the panel shows it (`Input::Shown`).
    shown: Option<bool>,
    grid: Rc<GridState>,
    /// The links are labelled (Ctrl+Shift+O): what was typed of a label.
    labelled: Option<String>,
}

impl TerminalState {
    pub fn new(focus: FocusHandle) -> Self {
        Self {
            open: false,
            height: None,
            focus,
            session: None,
            opening: false,
            screen: Arc::default(),
            revision: 0,
            moved: 0,
            provider_revision: 0,
            followed: None,
            letting_seen: 0,
            palette: None,
            shown: None,
            grid: Rc::default(),
            labelled: None,
        }
    }

    /// Label the links, or stop.
    fn label(&mut self, labelled: Option<String>) {
        self.grid.set_labelling(labelled.is_some());
        self.labelled = labelled;
    }

    fn forget_session(&mut self) {
        self.session = None;
        self.screen = Arc::default();
        self.revision = 0;
        self.moved = 0;
        self.followed = None;
        self.palette = None;
        self.shown = None;
        self.grid = Rc::default();
        self.labelled = None;
    }
}

fn rgb(color: Hsla) -> [u8; 3] {
    let rgba = color.to_rgb();
    [rgba.r, rgba.g, rgba.b].map(|channel| (channel.clamp(0., 1.) * 255.).round() as u8)
}

/// The theme's colours, for programs that ask which they are.
fn palette(theme: &Theme) -> Palette {
    Palette {
        ansi: theme.terminal.map(rgb),
        fg: rgb(theme.text),
        bg: rgb(theme.bg),
    }
}

/// What the middle button pastes: the text selected last anywhere on the
/// desktop, its primary selection (Linux's alone).
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn primary(cx: &gpui::App) -> Option<ClipboardItem> {
    cx.read_from_primary()
}

/// No primary selection here: the clipboard.
#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
fn primary(cx: &gpui::App) -> Option<ClipboardItem> {
    cx.read_from_clipboard()
}

/// A key with no text of its own, or a Ctrl or Alt chord, as the terminal
/// encodes it. Plain text is left to the platform's input handler, which
/// also composes dead keys and takes what an input method commits.
fn key_of(keystroke: &gpui::Keystroke) -> Option<Key> {
    let m = keystroke.modifiers;
    if m.platform || m.function {
        return None;
    }
    let mods = Mods {
        ctrl: m.control,
        alt: m.alt,
        shift: m.shift,
    };
    let code = match keystroke.key.as_str() {
        "enter" => KeyCode::Enter,
        "tab" => KeyCode::Tab,
        "backspace" => KeyCode::Backspace,
        "escape" => KeyCode::Escape,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "insert" => KeyCode::Insert,
        "delete" => KeyCode::Delete,
        key if key.len() > 1 && key.starts_with('f') => {
            KeyCode::F(key[1..].parse().ok().filter(|n| (1..=12).contains(n))?)
        }
        _ if !(m.control || m.alt) => return None,
        "space" => KeyCode::Char(' '),
        key => {
            let text = keystroke
                .key_char
                .as_deref()
                .filter(|text| !text.chars().any(char::is_control))
                .unwrap_or(key);
            let mut chars = text.chars();
            let c = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            KeyCode::Char(if m.shift { c.to_ascii_uppercase() } else { c })
        }
    };
    Some(Key { code, mods })
}

/// Escape, as the program in the terminal gets it from a press of the key
/// alone (`key_of`).
const ESCAPE: Key = Key {
    code: KeyCode::Escape,
    mods: Mods {
        ctrl: false,
        alt: false,
        shift: false,
    },
};

#[derive(Clone, Copy)]
pub(crate) struct HeightHandle;

impl Shell {
    /// Whether the pointer rests on a link of the terminal: Ctrl pressed or
    /// released there draws it as one, or not.
    pub(crate) fn terminal_pointer_over_link(&self) -> bool {
        self.terminal.open && self.terminal.grid.pointer_on_link()
    }

    fn terminal_session(&self) -> Option<Arc<dyn TerminalSession>> {
        self.terminal.session.clone()
    }

    /// F4: show the terminal, starting a shell in the active pane's folder
    /// the first time, and give it the keyboard; or put it away.
    pub(crate) fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal.open {
            self.terminal.open = false;
            self.terminal.label(None);
            // The panel leaves with the focus: the pane takes it back
            // (`Shell::drawn_focus`).
        } else if self.app.terminals.provider().is_none() {
            self.toast(
                crate::toast::Toast::new(
                    words!(
                        terminal_plugin_off = "The terminal is a plugin, and it is off",
                        note = "Said where F4 asks for the terminal while its plugin is turned \
                                off."
                    ),
                    crate::toast::Tone::Error,
                    vec![crate::toast::Action {
                        label: words!(
                            terminal_open_plugins = "Open plugins",
                            note = "A button: open Settings at its Plugins page, to turn the \
                                    terminal on."
                        ),
                        command: "ui.settings".into(),
                        args: serde_json::json!({ "page": "plugins" }),
                        answers: true,
                    }],
                ),
                cx,
            );
            return;
        } else {
            self.terminal.open = true;
            window.focus(&self.terminal.focus, cx);
            self.start_terminal(window, cx);
        }
        self.remember_session();
        cx.notify();
    }

    /// A shell for the open panel, if it has none and none is starting.
    fn start_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal.session.is_some() || self.terminal.opening {
            return;
        }
        let Some(provider) = self.app.terminals.provider() else {
            return;
        };
        let dir = self
            .app
            .pane_dir(self.pane)
            .ok()
            .or_else(skwir_core::os_path::home)
            .unwrap_or_else(|| PathBuf::from("/"));
        let theme = cx.global::<Theme>();
        let spawn = Spawn {
            dir: dir.clone(),
            // Until the grid has measured itself, a terminal's usual size.
            size: Size {
                cols: 80,
                rows: 24,
                cell_width: 8,
                cell_height: 16,
            },
            palette: palette(theme),
        };
        let waker = self.waker();
        self.terminal.opening = true;
        tracing::debug!("terminal: starting a shell");
        // The shell starts in the folder: a remote's, in its lane.
        self.off_thread(
            skwir_core::fs::reach::Reads::path(&dir),
            "terminal-open",
            move || provider.open(spawn, waker),
            move |this, result, window, cx| {
                this.terminal.opening = false;
                match result {
                    // Closed while it started: the shell is not wanted.
                    Ok(_) if !this.terminal.open => {
                        tracing::debug!("terminal: closed while its shell started");
                    }
                    Ok(session) => {
                        this.terminal.forget_session();
                        this.terminal.followed = Some(dir);
                        this.terminal.session = Some(session);
                        this.sync_terminal(window, cx);
                    }
                    Err(error) => {
                        this.terminal.open = false;
                        this.remember_session();
                        this.set_status(
                            words!(
                                terminal_did_not_start = "The terminal did not start: { $error }",
                                error = error,
                                note = "error: why its shell did not start, as the system said \
                                        it."
                            ),
                            true,
                            cx,
                        );
                    }
                }
                cx.notify();
            },
            window,
            cx,
        );
    }

    /// Apply what the session published and tell it what changed here.
    /// Cheap when nothing did: two atomic loads and a comparison.
    pub(crate) fn sync_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let providers = self.app.terminals.revision();
        if providers != self.terminal.provider_revision {
            self.terminal.provider_revision = providers;
            if self.app.terminals.provider().is_none() {
                tracing::debug!("terminal: the plugin is gone");
                // The plugin was disabled: its shells were hung up on.
                self.terminal.forget_session();
                if self.terminal.open {
                    self.terminal.open = false;
                    self.remember_session();
                }
            }
        }
        let Some(session) = self.terminal_session() else {
            // Restored open from the last window: start its shell.
            if self.terminal.open {
                self.start_terminal(window, cx);
            }
            return;
        };
        let revision = session.revision();
        if revision != self.terminal.revision {
            self.terminal.revision = revision;
            let screen = session.screen();
            if screen.exited {
                tracing::debug!("terminal: the shell ended");
                self.terminal.forget_session();
                self.terminal.open = false;
                self.remember_session();
                cx.notify();
                return;
            }
            // Selecting is copying to the desktop's primary selection, as
            // in every terminal on Linux; the middle button pastes it.
            #[cfg(any(target_os = "linux", target_os = "freebsd"))]
            if screen.selected_text != self.terminal.screen.selected_text
                && let Some(text) = &screen.selected_text
            {
                cx.write_to_primary(ClipboardItem::new_string(text.clone()));
            }
            if screen.moved != self.terminal.moved {
                self.terminal.moved = screen.moved;
                if let Some(cwd) = screen.cwd.clone()
                    && self.app.pane_dir(self.pane).ok().as_ref() != Some(&cwd)
                {
                    self.terminal.followed = Some(cwd.clone());
                    if let Err(error) = self
                        .app
                        .navigate(self.pane, &skwir_core::Location::from_path(&cwd))
                    {
                        self.set_status(Words::of_error(error), true, cx);
                    }
                }
            }
            // Labels name the links shown: none left, none to type.
            if screen.links.is_empty() {
                self.terminal.label(None);
            }
            self.terminal.screen = screen;
            cx.notify();
        }
        if let Ok(dir) = self.app.pane_dir(self.pane) {
            // Not to a folder about to be let go of, which the shell would
            // hold, nor to one the pane cannot show (its volume gone), where
            // a `cd` fails: followed again once the pane shows it, the
            // shell gone home meanwhile (ADR-149).
            let shows = !self.app.letting_go(&dir)
                && self
                    .app
                    .workspace
                    .read()
                    .pane(self.pane)
                    .is_none_or(|pane| pane.listing.error().is_none() || !pane.listing.is_empty());
            if !shows {
                self.terminal.followed = None;
            } else if self.terminal.followed.as_ref() != Some(&dir) {
                self.terminal.followed = Some(dir.clone());
                session.send(Input::Follow(dir));
            }
        }
        // A shell in a folder of a volume about to be let go of leaves it,
        // following or not: it would keep the volume busy (ADR-149).
        let (letting, version) = self.app.letting_go_now();
        if self.terminal.letting_seen != version {
            self.terminal.letting_seen = version;
            if let Some(home) = skwir_core::os_path::home() {
                for below in letting {
                    session.send(Input::Leave {
                        below,
                        to: home.clone(),
                    });
                }
            }
        }
        // Hidden (F4), a session running a build publishes no screen, so
        // its output no longer has the window draw at every one.
        if self.terminal.shown != Some(self.terminal.open) {
            self.terminal.shown = Some(self.terminal.open);
            session.send(Input::Shown(self.terminal.open));
        }
        let colors = palette(cx.global::<Theme>());
        if self.terminal.palette != Some(colors) {
            self.terminal.palette = Some(colors);
            session.send(Input::Palette(colors));
        }
    }

    pub(crate) fn terminal_copy(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = &self.terminal.screen.selected_text {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        }
    }

    /// `ui.terminal_paste`: the clipboard, or with `from: primary` what
    /// the middle button pastes (Shift+Insert). Files on the clipboard
    /// (ADR-062) are typed quoted, as when dropped: their paths as text,
    /// a line each, would run line by line in a shell that takes no
    /// bracketed paste. A Mac's references to files (Finder's copies) are
    /// followed to their paths first, on a worker in their volume's lane,
    /// as a paste of them in a pane is (`clipboard::followed`).
    pub(crate) fn terminal_paste(
        &mut self,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.terminal_session().is_none() {
            return;
        }
        if args.get("from").and_then(serde_json::Value::as_str) == Some("primary") {
            self.terminal_paste_text(primary(cx));
            return;
        }
        let files = cx.read_files_from_clipboard();
        cx.spawn_in(window, async move |this, cx| {
            let files = files.await;
            this.update_in(cx, |shell, window, cx| match files {
                Some(files) if !files.references.is_empty() => {
                    let reads = crate::clipboard::reads_of(&files);
                    let cancel = shell.app.lifetime().child();
                    let stop = cancel.clone();
                    shell.off_thread_until(
                        reads,
                        "clipboard-references",
                        cancel,
                        move || crate::clipboard::followed(files.paths, &files.references, &stop).0,
                        |shell, paths: Vec<PathBuf>, _, cx| shell.terminal_paste_files(&paths, cx),
                        window,
                        cx,
                    );
                }
                Some(files) => shell.terminal_paste_files(&files.paths, cx),
                None => shell.terminal_paste_text(cx.read_from_clipboard()),
            })
            .ok();
        })
        .detach();
    }

    /// The clipboard's files typed quoted at the terminal; where it names
    /// none there (references that lead nowhere), its text.
    fn terminal_paste_files(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if paths.is_empty() {
            self.terminal_paste_text(cx.read_from_clipboard());
            return;
        }
        let Some(session) = self.terminal_session() else {
            return;
        };
        match session.quote(paths) {
            Ok(words) => session.send(Input::Paste(format!("{words} "))),
            Err(error) => self.set_status(Words::of_error(error), true, cx),
        }
    }

    fn terminal_paste_text(&mut self, item: Option<ClipboardItem>) {
        let Some(session) = self.terminal_session() else {
            return;
        };
        if let Some(text) = item
            .and_then(|item| item.text())
            .filter(|text| !text.is_empty())
        {
            session.send(Input::Paste(text));
        }
    }

    /// Type `paths` at the terminal's prompt, quoted for its shell, then a
    /// space: files dropped on it, or the pane's selection. They go as a
    /// paste, so nothing runs, and the keyboard goes to the terminal for
    /// the rest of the command. A hidden terminal is shown; one with no
    /// shell is not started for it.
    pub(crate) fn terminal_type_paths(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.terminal_session() else {
            let said = match self.keys_for("ui.terminal", &serde_json::json!({})) {
                Some(keys) => words!(
                    terminal_open_first_keys = "Open the terminal first ({ $keys })",
                    keys = skwir_core::words::Keys(keys),
                    note = "Said where paths are to be typed at the terminal while it has no \
                            shell; keys: the keys that open it (F4)."
                ),
                None => words!(
                    terminal_open_first = "Open the terminal first",
                    note = "Said where paths are to be typed at the terminal while it has no \
                            shell."
                ),
            };
            self.set_status(said, false, cx);
            return;
        };
        if paths.is_empty() {
            return;
        }
        match session.quote(paths) {
            Ok(words) => {
                session.send(Input::Paste(format!("{words} ")));
                if !self.terminal.open {
                    self.terminal.open = true;
                    self.remember_session();
                }
                window.focus(&self.terminal.focus, cx);
            }
            Err(error) => self.set_status(Words::of_error(error), true, cx),
        }
        cx.notify();
    }

    /// `ui.terminal_paths` (Ctrl+Shift+Enter): the active pane's selection
    /// typed at the terminal's prompt; from a search or the shelf too.
    pub(crate) fn terminal_type_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<PathBuf> = self
            .app
            .selected_refs(self.pane)
            .into_iter()
            .map(|entry| entry.path)
            .collect();
        if paths.is_empty() {
            self.set_status(
                words!(
                    terminal_nothing_selected = "Nothing is selected",
                    note = "Said where the selection is to be typed at the terminal's prompt \
                            and none is."
                ),
                false,
                cx,
            );
            return;
        }
        self.terminal_type_paths(&paths, window, cx);
    }

    /// Something is selected in the terminal, to copy.
    pub(crate) fn terminal_selected(&self) -> bool {
        self.terminal.screen.selected_text.is_some()
    }

    /// Lines of history above the terminal's screen.
    pub(crate) fn terminal_history(&self) -> usize {
        self.terminal.screen.history
    }

    /// `ui.terminal_select_all`, `ui.terminal_clear`: what the session
    /// does to its own lines.
    pub(crate) fn terminal_input(&self, input: Input) {
        if let Some(session) = self.terminal_session() {
            session.send(input);
        }
    }

    pub(crate) fn terminal_page(&mut self, args: &serde_json::Value) {
        let pages = args
            .get("pages")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0);
        if let Some(session) = self.terminal_session() {
            session.send(Input::Page(i32::try_from(pages).unwrap_or(0)));
        }
    }

    /// `ui.terminal_links`: label the links on screen, so typing a label
    /// follows its link; again, or Escape, stops.
    pub(crate) fn label_terminal_links(&mut self, cx: &mut Context<Self>) {
        if self.terminal.labelled.is_some() {
            self.terminal.label(None);
        } else if self.terminal.screen.links.is_empty() {
            self.set_status(
                words!(terminal_no_link = "No link on the terminal's screen"),
                false,
                cx,
            );
        } else {
            self.terminal.label(Some(String::new()));
        }
        cx.notify();
    }

    /// `ui.terminal_escape`, Escape in the terminal, bound in its place so
    /// that nothing the window binds Escape to (a plan's, at its root)
    /// takes it first: the links labelled stop being, else the program
    /// gets it, as it got the key typed.
    pub(crate) fn terminal_escape(&mut self, cx: &mut Context<Self>) {
        if self.terminal.labelled.is_some() {
            self.terminal.label(None);
            cx.notify();
        } else {
            self.terminal_input(Input::Key(ESCAPE));
        }
    }

    /// A key while the links are labelled: a letter of a label (a capital
    /// for a tab of its own), or Backspace; Escape, bound, stops
    /// (`terminal_escape`). Nothing reaches the shell.
    fn terminal_label_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mut typed) = self.terminal.labelled.clone() else {
            return;
        };
        let keystroke = &event.keystroke;
        if keystroke.key == "backspace" {
            typed.pop();
            return self.terminal.label(Some(typed));
        }
        // A letter, typed or named: never the first of a key's name
        // (Escape with Shift, Enter, Tab), which types no letter.
        let text = keystroke.key_char.as_deref().unwrap_or(&keystroke.key);
        let mut chars = text.chars();
        let letter = chars
            .next()
            .filter(|c| c.is_ascii_alphabetic() && chars.next().is_none());
        let Some(letter) = letter else {
            return;
        };
        let tab = keystroke.modifiers.shift || letter.is_ascii_uppercase();
        typed.push(letter.to_ascii_lowercase());
        let labels = crate::links::labels(self.terminal.screen.links.len());
        if let Some(index) = labels.iter().position(|label| *label == typed) {
            let target = self.terminal.screen.links[index].target.clone();
            self.terminal.label(None);
            self.follow_terminal_link(&target, tab, window, cx);
        } else if labels.iter().any(|label| label.starts_with(&typed)) {
            self.terminal.label(Some(typed));
        } else {
            self.terminal.label(None);
            self.set_status(
                words!(
                    terminal_no_such_label = "No link has that label",
                    note = "Said where the letters typed over the terminal's labelled links \
                            name none."
                ),
                false,
                cx,
            );
        }
    }

    fn on_terminal_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.terminal.labelled.is_some() {
            self.terminal_label_key(event, window, cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let Some(session) = self.terminal_session() else {
            return;
        };
        if let Some(key) = key_of(&event.keystroke) {
            session.send(Input::Key(key));
            cx.stop_propagation();
        }
    }

    /// The panel's top edge follows the pointer; its foot is the bottom of
    /// the column it closes, whose bounds GPUI hands the drag.
    pub(crate) fn on_terminal_height_drag(
        &mut self,
        event: &DragMoveEvent<HeightHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let foot = f32::from(event.bounds.bottom());
        // As a card, the pointer is in the middle of the gutter above it.
        let pointer = f32::from(event.event.position.y) + half_gutter(cx);
        self.terminal.height =
            Some((foot - pointer).clamp(MIN_HEIGHT, self.terminal_height_limit(window)));
        cx.notify();
    }

    /// How tall the panel is drawn.
    pub(crate) fn terminal_height(&self, window: &Window) -> f32 {
        self.terminal
            .height
            .unwrap_or(DEFAULT_HEIGHT)
            .min(self.terminal_height_limit(window))
    }

    /// The tallest the panel may be: the window, less what the stacked
    /// panes keep, the bars above and below, and the preview at the
    /// bottom.
    pub(crate) fn terminal_height_limit(&self, window: &Window) -> f32 {
        let preview = if self.preview.panel_open() && self.layout.bottom() {
            self.preview_panel_height()
        } else {
            0.
        };
        (crate::preview::max_height(
            f32::from(crate::title_bar::body(window).size.height),
            self.panes_down(),
            crate::sizes::Scale::of(window),
        ) - preview)
            .max(MIN_HEIGHT)
    }

    /// The panel, or `None` when it is put away.
    pub(crate) fn render_terminal(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.terminal.open {
            return None;
        }
        let theme = cx.global::<Theme>().clone();
        let height = self.terminal_height(window);
        let weak = cx.entity().downgrade();
        let follow: crate::elements::terminal::FollowLink =
            Rc::new(move |target, tab, window, cx| {
                let _ = weak.update(cx, |shell, cx| {
                    shell.note_pointer_use("ui.terminal_links", &serde_json::json!({}), cx);
                    shell.follow_terminal_link(target, tab, window, cx);
                });
            });
        let weak = cx.entity().downgrade();
        let menu: crate::elements::terminal::OpenMenu = Rc::new(move |at, link, window, cx| {
            let _ = weak.update(cx, |shell, cx| {
                shell.open_terminal_menu(Some(at), link, window, cx);
            });
        });
        let labels = self.terminal.labelled.clone().map(|typed| {
            (
                crate::links::labels(self.terminal.screen.links.len()),
                typed,
            )
        });
        let grid = self.terminal_session().map(|session| {
            let mut font = gpui::font(theme.code_font.clone());
            // Glyphs sit one per cell: a ligature would shift the rest.
            font.features =
                gpui::FontFeatures(Arc::new(vec![("calt".into(), 0), ("liga".into(), 0)]));
            TerminalGrid {
                session,
                screen: Arc::clone(&self.terminal.screen),
                focus: self.terminal.focus.clone(),
                font,
                // Code's size, as the code view writes it: the desktop's
                // monospace size at 100 %, as its own terminal is (ADR-117).
                font_size: theme.sizes.body(Part::Code),
                colors: Colors {
                    fg: theme.text,
                    bg: theme.bg,
                    ansi: theme.terminal,
                    selection: theme.selection_bg,
                    on_selection: theme.selection_text,
                    link: theme.accent,
                    on_link: theme.on_accent,
                },
                state: Rc::clone(&self.terminal.grid),
                follow,
                menu,
                labels,
                menu_anchor: self.host_row_anchor(MenuHost::Terminal),
            }
        });
        // Where a link a program wrote leads, said before it is followed:
        // its text may say something else.
        let tip = {
            let grid = Rc::clone(&self.terminal.grid);
            move |_: &mut Window, cx: &mut gpui::App| {
                grid.tip().map(|tip| crate::toolbar::tooltip(tip, cx))
            }
        };
        // As a card (`Theme::cards`), its edge is the gutter above it
        // (`terminal_gutter`), which its rounded corners would cut here.
        let edge = theme.lines().then(|| {
            crate::elements::edge::edge(
                "terminal-resize",
                crate::elements::edge::Side::Top,
                HeightHandle,
                |this| this.terminal.height = None,
                cx,
            )
        });
        let (tint, ring) = (theme.drop_target, theme.accent);
        // To assistive technology, a terminal: its screen as text, the
        // cursor as the caret, read out only while a screen reader listens.
        let shown = self.a11y.then(|| Arc::clone(&self.terminal.screen));
        let panel = div()
            .id("terminal-panel")
            .role(gpui::Role::Terminal)
            .aria_label(
                words!(
                    terminal_name = "Terminal",
                    note = "What a screen reader calls the terminal panel."
                )
                .say(),
            )
            .when_some(shown, |d, screen| {
                let titled = (!screen.title.is_empty()).then(|| screen.title.clone());
                d.when_some(titled, StatefulInteractiveElement::aria_description)
                    .a11y_synthetic_children(move |builder| read_out(&screen, builder))
            })
            // Files dropped here are typed at the prompt, quoted: a
            // drop asks nothing here, as nothing is copied or moved.
            .drag_over::<DragPayload>(move |s, _, _, _| s.bg(tint).border_color(ring))
            .on_drop(cx.listener(|this, payload: &DragPayload, window, cx| {
                cx.stop_propagation();
                let paths: Vec<PathBuf> = this
                    .app
                    .selected_refs(payload.pane)
                    .into_iter()
                    .map(|entry| entry.path)
                    .collect();
                this.terminal_type_paths(&paths, window, cx);
            }))
            .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(tint).border_color(ring))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                cx.stop_propagation();
                this.terminal_type_paths(paths.paths(), window, cx);
            }))
            .track_focus(&self.terminal.focus)
            .key_context(keymap::TERMINAL)
            .optional_tooltip(tip)
            .on_key_down(cx.listener(Self::on_terminal_key))
            .relative()
            .flex_none()
            .w_full()
            .h(px(height))
            .when(theme.lines(), |d| d.border_t_1().border_color(theme.border))
            // The terminal's area: the window's own ground, its cells
            // painting only the backgrounds programs ask for.
            .bg(theme.window_bg())
            .cursor(CursorStyle::IBeam)
            .children(grid)
            .children(edge)
            // Where the keyboard's menu stands when the cursor is not
            // drawn: above the panel.
            .children(self.host_area_marker(MenuHost::Terminal));
        Some(if theme.cards {
            crate::elements::frame::card(
                &self.frame_cards,
                gpui::Corners::all(theme.opacity.files),
                panel,
            )
            .into_any_element()
        } else {
            panel.into_any_element()
        })
    }

    /// The terminal's edge as a card (`Theme::cards`): the gutter above it.
    pub(crate) fn terminal_gutter(&self, cx: &mut Context<Self>) -> AnyElement {
        crate::elements::edge::gutter(
            "terminal-resize",
            crate::elements::edge::Side::Top,
            HeightHandle,
            |this| this.terminal.height = None,
            cx,
        )
        .into_any_element()
    }
}

/// Half the gutter between two cards, the pointer's way from its middle
/// to the card it sizes; none apart by lines.
pub(crate) fn half_gutter(cx: &gpui::App) -> f32 {
    if cx.global::<Theme>().cards {
        crate::elements::frame::GUTTER / 2.
    } else {
        0.
    }
}

/// A row of the screen as text: its runs at their columns, the blank
/// cells between them as spaces, and the column each character starts at.
fn row_text(runs: &[skwir_core::terminal::Run]) -> (String, Vec<u16>) {
    let (mut text, mut starts, mut col) = (String::new(), Vec::new(), 0u16);
    for run in runs {
        while col < run.col {
            text.push(' ');
            starts.push(col);
            col += 1;
        }
        // A wide character takes two cells: the run's cells over its chars.
        let chars = run.text.chars().count().max(1);
        for (i, c) in run.text.chars().enumerate() {
            let offset = i * usize::from(run.cells) / chars;
            starts.push(run.col + u16::try_from(offset).unwrap_or(u16::MAX));
            text.push(c);
        }
        col = run.col + run.cells;
    }
    (text, starts)
}

/// The screen as assistive technology reads a terminal: a text run a row,
/// each ending with its line break but the last, and the cursor as the
/// caret, the blank cells before it said as spaces.
fn read_out(screen: &Screen, builder: &mut gpui::A11ySubtreeBuilder) {
    let mut caret = None;
    let last = screen.lines.len().saturating_sub(1);
    for (row, runs) in screen.lines.iter().enumerate() {
        let (mut text, mut starts) = row_text(runs);
        let cursor = screen
            .cursor
            .filter(|cursor| usize::from(cursor.row) == row)
            .map(|cursor| cursor.col);
        if let Some(col) = cursor {
            let mut end = starts.last().map_or(0, |start| start + 1);
            while end < col {
                text.push(' ');
                starts.push(end);
                end += 1;
            }
        }
        let at = cursor.map(|col| starts.iter().take_while(|start| **start < col).count());
        if row < last {
            text.push('\n');
        }
        let lengths: Vec<u8> = text
            .chars()
            .map(|c| u8::try_from(c.len_utf8()).unwrap_or(4))
            .collect();
        let id = builder.synthetic_node_id(row);
        let mut node = gpui::accesskit::Node::new(gpui::Role::TextRun);
        node.set_value(text);
        node.set_character_lengths(lengths);
        builder.push_child(id, node);
        if let Some(character_index) = at {
            caret = Some(gpui::accesskit::TextPosition {
                node: id,
                character_index,
            });
        }
    }
    if let Some(at) = caret {
        builder
            .parent_node()
            .set_text_selection(gpui::accesskit::TextSelection {
                anchor: at,
                focus: at,
            });
    }
}

#[cfg(test)]
mod tests {
    use skwir_core::terminal::{Attrs, Color, Run, Style};

    fn run(col: u16, cells: u16, text: &str) -> Run {
        Run {
            col,
            cells,
            text: text.to_owned(),
            style: Style {
                fg: Color::Foreground,
                bg: Color::Background,
                attrs: Attrs::default(),
            },
        }
    }

    /// A row read out: blank cells between runs as spaces, each character
    /// at the column it starts at, a wide one taking two.
    #[test]
    fn a_row_reads_with_its_blanks_and_wide_characters() {
        let (text, starts) = super::row_text(&[run(0, 2, "$>"), run(4, 4, "日本")]);
        assert_eq!(text, "$>  日本");
        assert_eq!(starts, [0, 1, 2, 3, 4, 6]);
        assert_eq!(super::row_text(&[]), (String::new(), vec![]));
    }

    use super::*;

    fn stroke(text: &str) -> gpui::Keystroke {
        crate::keymap::parse_keystroke(text).unwrap()
    }

    #[test]
    fn keys_without_text_and_chords_are_the_terminals() {
        let key = |text: &str| key_of(&stroke(text)).map(|key| (key.code, key.mods));
        assert_eq!(key("enter").unwrap().0, KeyCode::Enter);
        assert_eq!(key("f12").unwrap().0, KeyCode::F(12));
        assert_eq!(key("f13"), None);
        let (code, mods) = key("ctrl-c").unwrap();
        assert_eq!((code, mods.ctrl), (KeyCode::Char('c'), true));
        assert_eq!(key("alt-b").unwrap().0, KeyCode::Char('b'));
        assert_eq!(key("ctrl-space").unwrap().0, KeyCode::Char(' '));
        assert_eq!(
            key("shift-tab").unwrap(),
            (
                KeyCode::Tab,
                Mods {
                    shift: true,
                    ..Mods::default()
                }
            )
        );
        // What `ui.terminal_escape` sends is what the key alone was.
        assert_eq!(key_of(&stroke("escape")), Some(ESCAPE));
        // Text goes through the input handler, composed.
        assert_eq!(key("a"), None);
        assert_eq!(key("shift-a"), None);
        assert_eq!(key("space"), None);
        assert_eq!(key("cmd-c"), None);
    }
}
