//! yazi's keys in the file list (ADR-024): a key scheme, off by default.
//!
//! The bindings are yazi's default keymap (`yazi-config/preset/
//! keymap-default.toml`, its `[mgr]` table), in its order, each running the
//! command skwir has for it; they go to `Registry::schemes`, over the
//! shell's own keys and every plugin's. Moves follow the cursor
//! (`ui.cursor` with `step: follow`), so what Space picks stays picked while
//! the cursor moves, and `v` holds a range (`select_sweep`). What yazi binds
//! and skwir has not (line modes, links, tasks) is left out; so are Left
//! and Right, which keep each view's meaning (a grid moves sideways), and
//! Tab, which moves the keyboard to the toolbar or the other pane.

use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::Invocation;
use skwir_core::keymap::LIKE;
use skwir_core::os_path::PathArg;
use skwir_core::plugin::Plugin;
use skwir_core::registry::KeyBinding;
use skwir_core::scheduler::Priority;

const ID: &str = "vim";

/// `(keys, command, arguments, where)`. A later binding of the same keys
/// wins where both apply, so the narrower one comes second (Escape in a
/// sweep after Escape).
const KEYS: &[(&str, &str, &str, &str)] = &[
    // Escape: out of a sweep, else back to the item under the cursor, as
    // yazi's "exit visual mode, clear selection".
    (
        "escape",
        "ui.cursor",
        r#"{"to":"here","step":"select"}"#,
        "pane",
    ),
    (
        "ctrl-[",
        "ui.cursor",
        r#"{"to":"here","step":"select"}"#,
        "pane",
    ),
    ("escape", "select_sweep_end", "{}", "pane sweep"),
    ("ctrl-[", "select_sweep_end", "{}", "pane sweep"),
    ("q", "ui.quit", "{}", "pane"),
    ("ctrl-c", "tab.close", "{}", "pane"),
    // Hop around.
    ("k", "ui.cursor", r#"{"to":"up","step":"follow"}"#, "pane"),
    ("j", "ui.cursor", r#"{"to":"down","step":"follow"}"#, "pane"),
    ("up", "ui.cursor", r#"{"to":"up","step":"follow"}"#, "pane"),
    (
        "down",
        "ui.cursor",
        r#"{"to":"down","step":"follow"}"#,
        "pane",
    ),
    (
        "g g",
        "ui.cursor",
        r#"{"to":"home","step":"follow"}"#,
        "pane",
    ),
    ("G", "ui.cursor", r#"{"to":"end","step":"follow"}"#, "pane"),
    (
        "home",
        "ui.cursor",
        r#"{"to":"home","step":"follow"}"#,
        "pane",
    ),
    (
        "end",
        "ui.cursor",
        r#"{"to":"end","step":"follow"}"#,
        "pane",
    ),
    (
        "ctrl-u",
        "ui.cursor",
        r#"{"to":"half_page_up","step":"follow"}"#,
        "pane",
    ),
    (
        "ctrl-d",
        "ui.cursor",
        r#"{"to":"half_page_down","step":"follow"}"#,
        "pane",
    ),
    (
        "ctrl-b",
        "ui.cursor",
        r#"{"to":"page_up","step":"follow"}"#,
        "pane",
    ),
    (
        "ctrl-f",
        "ui.cursor",
        r#"{"to":"page_down","step":"follow"}"#,
        "pane",
    ),
    (
        "shift-pageup",
        "ui.cursor",
        r#"{"to":"half_page_up","step":"follow"}"#,
        "pane",
    ),
    (
        "shift-pagedown",
        "ui.cursor",
        r#"{"to":"half_page_down","step":"follow"}"#,
        "pane",
    ),
    (
        "pageup",
        "ui.cursor",
        r#"{"to":"page_up","step":"follow"}"#,
        "pane",
    ),
    (
        "pagedown",
        "ui.cursor",
        r#"{"to":"page_down","step":"follow"}"#,
        "pane",
    ),
    // Navigation: yazi's `enter` goes into a folder only.
    ("h", "up", "{}", "pane"),
    ("l", "open", "{}", "pane single dir"),
    ("H", "back", "{}", "pane"),
    ("L", "forward", "{}", "pane"),
    // Picking.
    ("space", "ui.cursor_pick", "{}", "pane"),
    ("ctrl-a", "select_all", "{}", "pane"),
    ("ctrl-r", "select_invert", "{}", "pane"),
    // Visual mode: a range held while the cursor moves; the same key again
    // ends it, as in vim.
    ("v", "select_sweep", "{}", "pane"),
    ("V", "select_sweep", r#"{"unset":true}"#, "pane"),
    ("v", "select_sweep_end", "{}", "pane sweep"),
    ("V", "select_sweep_end", "{}", "pane sweep"),
    // Seeking in the preview.
    ("K", "ui.preview_page", r#"{"delta":-1}"#, "pane"),
    ("J", "ui.preview_page", r#"{"delta":1}"#, "pane"),
    // Operations: the standard keys' gestures (`keys.like`), so each does
    // what its key does where the place changes it (in a tag `d` takes the
    // tag off, in the trash it deletes for good).
    ("o", "open", "{}", "pane selection"),
    ("y", LIKE, r#"{"keys":"secondary-c"}"#, "pane"),
    ("x", LIKE, r#"{"keys":"secondary-x"}"#, "pane"),
    ("p", LIKE, r#"{"keys":"secondary-v"}"#, "pane"),
    ("Y", "clipboard_clear", "{}", "pane"),
    ("X", "clipboard_clear", "{}", "pane"),
    ("d", LIKE, r#"{"keys":"delete"}"#, "pane"),
    ("D", LIKE, r#"{"keys":"shift-delete"}"#, "pane"),
    // A name ending in `/` is a folder.
    ("a", "ui.new_file_prompt", "{}", "pane folder"),
    // Several renamed at once, one on its own: F2.
    ("r", LIKE, r#"{"keys":"f2"}"#, "pane"),
    (".", "toggle_hidden", "{}", "pane"),
    ("s", "ui.search", "{}", "pane"),
    ("S", "ui.search", r#"{"text":"content:"}"#, "pane"),
    ("z", "ui.jump", "{}", "pane"),
    ("Z", "ui.jump", "{}", "pane"),
    // Copying paths, as text (yazi's `cc`); the folder's with nothing
    // selected, as Ctrl+Shift+C.
    ("c c", "copy_paths", "{}", "pane selection|folder"),
    // Filtering is what skwir's search in a folder does.
    ("f", "ui.search", "{}", "pane"),
    // Finding a name.
    ("/", "ui.find", "{}", "pane"),
    ("?", "ui.find", r#"{"backward":true}"#, "pane"),
    ("n", "ui.find_next", r#"{"delta":1}"#, "pane"),
    ("N", "ui.find_next", r#"{"delta":-1}"#, "pane"),
    // Sorting.
    (
        ", m",
        "sort",
        r#"{"key":"modified","ascending":true}"#,
        "pane",
    ),
    (
        ", M",
        "sort",
        r#"{"key":"modified","ascending":false}"#,
        "pane",
    ),
    (", a", "sort", r#"{"key":"name","ascending":true}"#, "pane"),
    (", A", "sort", r#"{"key":"name","ascending":false}"#, "pane"),
    (", n", "sort", r#"{"key":"name","ascending":true}"#, "pane"),
    (", N", "sort", r#"{"key":"name","ascending":false}"#, "pane"),
    (", s", "sort", r#"{"key":"size","ascending":true}"#, "pane"),
    (", S", "sort", r#"{"key":"size","ascending":false}"#, "pane"),
    // Goto; `g c` and `g d` are the desktop's folders (`bindings`).
    ("g h", "navigate", r#"{"location":"~"}"#, "pane"),
    ("g space", "ui.focus_address", "{}", "pane"),
    // Tabs.
    ("t t", "tab.new", "{}", "pane"),
    ("1", "tab.select", r#"{"index":0}"#, "pane"),
    ("2", "tab.select", r#"{"index":1}"#, "pane"),
    ("3", "tab.select", r#"{"index":2}"#, "pane"),
    ("4", "tab.select", r#"{"index":3}"#, "pane"),
    ("5", "tab.select", r#"{"index":4}"#, "pane"),
    ("6", "tab.select", r#"{"index":5}"#, "pane"),
    ("7", "tab.select", r#"{"index":6}"#, "pane"),
    ("8", "tab.select", r#"{"index":7}"#, "pane"),
    ("9", "tab.select", r#"{"index":8}"#, "pane"),
    ("[", "tab.select", r#"{"delta":-1}"#, "pane"),
    ("]", "tab.select", r#"{"delta":1}"#, "pane"),
    ("{", "tab.move", r#"{"delta":-1}"#, "pane"),
    ("}", "tab.move", r#"{"delta":1}"#, "pane"),
    // Help.
    ("~", "ui.shortcuts", "{}", "pane"),
    // Not yazi's: vim's undo, since skwir can take an operation back.
    ("u", "undo", "{}", "pane"),
];

fn binding(keys: &str, command: &str, args: &serde_json::Value, when: &str) -> KeyBinding {
    KeyBinding {
        keys: keys.into(),
        command: Invocation::with_args(command, args),
        when: Some(when.into()),
    }
}

/// Where `g c` goes: the folder the user's settings are kept in, as the
/// tools these keys come with keep theirs (yazi's `g c`). `~/.config`
/// (`$XDG_CONFIG_HOME`) on Linux and on a Mac, where git, Neovim, fish and
/// yazi keep theirs, rather than a Mac's Application Support; on Windows,
/// where no tool keeps a `.config`, the roaming application data
/// (`%APPDATA%`), the system's.
fn settings_folder() -> Option<PathBuf> {
    #[cfg(windows)]
    let folder = skwir_core::folders::configuration();
    #[cfg(not(windows))]
    let folder = skwir_core::xdg::tools::config_home();
    folder
}

fn go_to(keys: &str, folder: &Path) -> KeyBinding {
    binding(
        keys,
        "navigate",
        &serde_json::json!({ "location": PathArg::from(folder.to_path_buf()) }),
        "pane",
    )
}

/// The scheme's bindings: [`KEYS`], then the desktop's folders. Until a
/// worker has read where the downloads are, `g d` goes where the XDG
/// specification puts them when nothing says otherwise.
fn bindings(downloads: Option<&Path>) -> Vec<KeyBinding> {
    let mut out: Vec<KeyBinding> = KEYS
        .iter()
        .map(|(keys, command, args, when)| {
            let args = serde_json::from_str(args).expect("valid arguments");
            binding(keys, command, &args, when)
        })
        .collect();
    if let Some(config) = settings_folder() {
        out.push(go_to("g c", &config));
    }
    out.push(match downloads {
        Some(downloads) => go_to("g d", downloads),
        None => binding(
            "g d",
            "navigate",
            &serde_json::json!({ "location": "~/Downloads" }),
            "pane",
        ),
    });
    out
}

#[derive(Default)]
pub struct VimPlugin {
    /// The read of the desktop's folders, cancelled on disable.
    lookup: Mutex<Option<CancelToken>>,
}

impl Plugin for VimPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(vim_plugin_title = "Vim keys")
    }

    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            vim_plugin_description = "The keys of yazi in the file list: hjkl to move, Space to pick, v to select a range, y x p to copy, cut and paste, / to find, g and , sequences. Letters stop jumping to names while it is on."
        )
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Tools)
    }

    fn enabled_by_default(&self) -> bool {
        false
    }

    fn register(&self, app: &App) {
        app.registry.schemes.replace_owner(ID, bindings(None));
        // Where the downloads are is in a file of the user's: read it on a
        // worker, then publish the bindings again with `g d`.
        let cancel = app.lifetime().child();
        if let Some(previous) = self.lookup.lock().replace(cancel.clone()) {
            previous.cancel();
        }
        let weak = app.weak();
        app.scheduler.spawn(
            Priority::Background,
            "vim-user-dirs",
            cancel.clone(),
            move || {
                let downloads = skwir_platform::places::user_dirs()
                    .into_iter()
                    .find(|dir| dir.kind == "download")
                    .map(|dir| dir.path);
                let (Some(downloads), Some(app)) = (downloads, weak.upgrade()) else {
                    return;
                };
                if !cancel.is_cancelled()
                    && app
                        .registry
                        .schemes
                        .replace_owner(ID, bindings(Some(&downloads)))
                {
                    app.wake();
                }
            },
        );
    }

    fn on_disable(&self, _app: &App) {
        if let Some(lookup) = self.lookup.lock().take() {
            lookup.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{KEYS, bindings};

    /// Every key parses as the core reads keys, every argument is JSON, and
    /// no binding of the same keys in the same place is listed twice (the
    /// second would hide the first).
    #[test]
    fn the_scheme_is_well_formed() {
        let mut seen = std::collections::HashSet::new();
        for (keys, command, args, when) in KEYS {
            skwir_core::keymap::valid_keys(keys).unwrap();
            let args: serde_json::Value = serde_json::from_str(args).unwrap();
            assert!(args.is_object(), "{keys}");
            assert!(when.starts_with("pane"), "{keys}: only the file list");
            assert!(seen.insert((*keys, *when)), "{keys} twice in {when}");
            assert!(!command.is_empty());
        }
        let downloads = std::path::Path::new("/nowhere/Téléchargements");
        let all = bindings(Some(downloads));
        let gd = all.iter().find(|b| b.keys == "g d").expect("g d");
        assert_eq!(
            gd.command.args["location"],
            serde_json::json!("/nowhere/Téléchargements")
        );
    }

    /// `g c` goes to `~/.config` (`$XDG_CONFIG_HOME` where it is set, as
    /// the tests set it) on Linux and on a Mac, never a Mac's Application
    /// Support; to the roaming application data (`%APPDATA%`) on Windows.
    #[test]
    fn g_c_goes_where_the_tools_keep_their_settings() {
        let all = bindings(None);
        let gc = all.iter().find(|b| b.keys == "g c").expect("g c");
        let to = std::path::PathBuf::from(gc.command.args["location"].as_str().expect("a path"));
        #[cfg(windows)]
        assert_eq!(Some(to.into_os_string()), std::env::var_os("APPDATA"));
        #[cfg(not(windows))]
        {
            let set = std::env::var_os("XDG_CONFIG_HOME")
                .map(std::path::PathBuf::from)
                .filter(|dir| dir.is_absolute());
            let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
            let expected = set.or_else(|| home.map(|home| home.join(".config")));
            assert_eq!(Some(to), expected);
        }
    }
}
