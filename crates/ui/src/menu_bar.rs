//! A Mac's menu bar, in Finder's layout: Skwir, File, Edit, View, Go,
//! Window, Help (`docs/PORTING.md`, N15: only a Mac has one).
//!
//! Each item is one of Skwir's commands that a key runs in the window (the
//! file list's keys, or the window's own), shown with that key and in the
//! window's language, placed by its topic (ADR-100): Skwir itself in
//! Skwir's menu; files and their notes in File; the selection and finding
//! in Edit; how files show, previews and the player in View; going and
//! places in Go; tabs, the split and the window's parts in Window; the list
//! of keys in Help. Within a menu, topics in F1's order, each apart, its
//! commands in the keymap's order. Made again with the keymap
//! (`keymap::install`): a plugin's commands come and go with it, and a key
//! the user binds shows.
//!
//! An item is called as F1 calls its action (`keymap::title_words`: its
//! form for its arguments, so the views shown never read alike), and
//! shows the key that wins among its command's (the latest layer, as a
//! tooltip names it). A key that only moves or types where the keyboard is
//! (`keymap::moves_or_types`: an arrow, Space, a letter, Ctrl+arrows) is
//! no item's, nor one bound only while the window is in a mode of its own
//! (a plan worked out, another program's dialog, a name typed, a sweep):
//! those are that mode's. An item clicked runs its command in the
//! window; chosen by its key, only where that key would
//! (`keymap::run_from_the_menu`): the system offers the menu the keys the
//! window lets go, which must not run there what the keymap keeps from
//! them (the terminal's, a condition that does not hold). An item that
//! cannot act now is dimmed (`enabled`), by its keys' conditions on the
//! active pane, as Skwir's own menus leave it out.

use skwir_core::App;
use skwir_core::command::Topic;
use skwir_core::words;
use skwir_core::words::Words;

use crate::keymap::Bound;

/// The menus of the bar, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Bar {
    Skwir,
    File,
    Edit,
    View,
    Go,
    Window,
    Help,
}

impl Bar {
    pub(crate) const ALL: [Bar; 7] = [
        Bar::Skwir,
        Bar::File,
        Bar::Edit,
        Bar::View,
        Bar::Go,
        Bar::Window,
        Bar::Help,
    ];

    /// The menu `topic`'s commands are in.
    fn of(topic: Topic) -> Bar {
        match topic {
            Topic::Skwir => Bar::Skwir,
            Topic::Files | Topic::Notes | Topic::Terminal => Bar::File,
            Topic::Select | Topic::Find => Bar::Edit,
            Topic::View | Topic::Preview | Topic::Player => Bar::View,
            Topic::Go | Topic::Places => Bar::Go,
            Topic::Tabs | Topic::Window => Bar::Window,
        }
    }

    /// What the menu is called; Skwir's own, the program's name, which the
    /// system shows in its place.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn title(self) -> Words {
        match self {
            Bar::Skwir => Words::name_alone("Skwir".to_owned()),
            Bar::File => words!(
                ui_menu_bar_file = "File",
                note = "A menu of a Mac's menu bar: what is done to files."
            ),
            Bar::Edit => words!(
                ui_menu_bar_edit = "Edit",
                note = "A menu of a Mac's menu bar: selecting and finding."
            ),
            Bar::View => words!(
                ui_menu_bar_view = "View",
                note = "A menu of a Mac's menu bar: how files are shown."
            ),
            Bar::Go => words!(
                ui_menu_bar_go = "Go",
                note = "A menu of a Mac's menu bar: going to folders and places."
            ),
            Bar::Window => words!(
                ui_menu_bar_window = "Window",
                note = "A menu of a Mac's menu bar: windows, tabs and the window's parts; the system lists the windows below."
            ),
            Bar::Help => words!(
                ui_menu_bar_help = "Help",
                note = "A menu of a Mac's menu bar: the list of keys."
            ),
        }
    }
}

/// The command F1 runs, the list of keys: Help's, whatever its topic.
const HELP: &str = "ui.shortcuts";

/// An item of the bar: a command, with what it is run with, what it is
/// called, and the keys it shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub name: String,
    pub args: serde_json::Value,
    pub title: Words,
    pub keys: String,
}

/// The bar's menus, each its topics' items apart, in their order: every
/// command a key runs in the window that no later binding hides, once,
/// but those of keys that move or type and of the window's modes.
pub(crate) fn layout(app: &App, bound: &[Bound]) -> Vec<(Bar, Vec<Vec<Item>>)> {
    // Each command once, where it came first, with the keys of the latest
    // layer among its bindings (`keymap::keys_for`'s choice).
    let mut at: std::collections::HashMap<(String, String), usize> =
        std::collections::HashMap::new();
    let mut by_topic: Vec<(Bar, Topic, Item, crate::keymap::Layer)> = Vec::new();
    for binding in bound {
        let Some((name, args)) = &binding.command else {
            continue;
        };
        if binding.hidden_by.is_some()
            || !crate::keymap::in_the_window(&binding.context)
            || crate::keymap::in_a_mode(&binding.context)
            || crate::keymap::moves_or_types(&binding.keys)
        {
            continue;
        }
        let Some(spec) = app.commands.get(name) else {
            continue;
        };
        match at.entry((name.clone(), args.to_string())) {
            std::collections::hash_map::Entry::Occupied(seen) => {
                let (.., item, layer) = &mut by_topic[*seen.get()];
                if binding.layer > *layer {
                    item.keys.clone_from(&binding.keys);
                    *layer = binding.layer;
                }
                continue;
            }
            std::collections::hash_map::Entry::Vacant(new) => {
                new.insert(by_topic.len());
            }
        }
        let bar = if name == HELP {
            Bar::Help
        } else {
            Bar::of(spec.topic)
        };
        by_topic.push((
            bar,
            spec.topic,
            Item {
                name: name.clone(),
                args: args.clone(),
                title: crate::keymap::title_words(app, name, args),
                keys: binding.keys.clone(),
            },
            binding.layer,
        ));
    }
    Bar::ALL
        .iter()
        .map(|&bar| {
            let mut groups: Vec<Vec<Item>> = Vec::new();
            for topic in Topic::ALL {
                let group: Vec<Item> = by_topic
                    .iter()
                    .filter(|(b, t, ..)| *b == bar && *t == topic)
                    .map(|(_, _, item, _)| item.clone())
                    .collect();
                if !group.is_empty() {
                    groups.push(group);
                }
            }
            (bar, groups)
        })
        .collect()
}

/// What `item` runs (`keymap::MenuCommand`).
fn command(item: &Item) -> crate::keymap::MenuCommand {
    crate::keymap::MenuCommand {
        name: item.name.clone(),
        args: item.args.clone(),
        keys: item.keys.clone(),
    }
}

/// The keys each item of `bar` shows, bound where no part of the window
/// is (`keymap::MENU_BAR`): the system shows them beside the item, and
/// none runs as a key, the window's own keys running in its place.
pub(crate) fn keys_shown(bar: &[(Bar, Vec<Vec<Item>>)]) -> Vec<gpui::KeyBinding> {
    bar.iter()
        .flat_map(|(_, groups)| groups.iter().flatten())
        .filter_map(|item| {
            crate::keymap::binding(&item.keys, command(item), Some(crate::keymap::MENU_BAR))
        })
        .collect()
}

/// The bar gpui sets: each menu its groups apart, Skwir's with the
/// system's services, Window's the one the system lists the windows in.
/// Set after [`keys_shown`] is bound: the system reads each item's keys
/// from the keymap as the bar is set.
#[cfg(target_os = "macos")]
pub(crate) fn menus(bar: Vec<(Bar, Vec<Vec<Item>>)>) -> Vec<gpui::Menu> {
    bar.into_iter()
        .map(|(bar, groups)| {
            let mut items: Vec<gpui::MenuItem> = Vec::new();
            for group in groups {
                if !items.is_empty() {
                    items.push(gpui::MenuItem::separator());
                }
                items.extend(
                    group
                        .iter()
                        .map(|item| gpui::MenuItem::action(item.title.say(), command(item))),
                );
            }
            if bar == Bar::Skwir {
                items.push(gpui::MenuItem::separator());
                items.push(gpui::MenuItem::os_submenu(
                    words!(
                        ui_menu_bar_services = "Services",
                        note = "The system's Services submenu of a Mac's application menu."
                    )
                    .say(),
                    gpui::SystemMenuType::Services,
                ));
            }
            gpui::Menu::new(bar.title().say())
                .items(items)
                .window_menu(bar == Bar::Window)
        })
        .collect()
}

impl crate::shell::Shell {
    /// Whether the bar's item running `name` with `args` can act now in
    /// this window, where a click runs it (`keymap::run_from_the_menu`), as
    /// a key would: the window runs it (another program's dialog's window
    /// keeps to its own, a dialog of Skwir's open over the files takes the
    /// keys, Settings runs its own; Quit and Close Window run whatever is
    /// open), and one of its bindings holds on the active pane, as its keys
    /// say (`keymap::acts_on_the_pane`).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn acts_from_the_menu(&self, name: &str, args: &serde_json::Value) -> bool {
        self.runs_here(name, args)
            && self.dialog_takes(name)
            && self.takes_now(name, true)
            && crate::keymap::acts_on_the_pane(
                self.key_hints.of(name, self.chooser.is_some()),
                name,
                args,
                &self.pane_key_context(),
            )
    }
}

/// Whether an item of the bar is enabled, as the system asks when a menu
/// opens and before an item's key runs (gpui 0108): dimmed where it
/// cannot act now in the active window (`Shell::acts_from_the_menu`),
/// as Finder dims Move to Trash with nothing selected. `None`, gpui's own
/// answer, for an action that is no item of the bar, or where no window
/// of Skwir's is active.
#[cfg(target_os = "macos")]
pub(crate) fn enabled(action: &dyn gpui::Action, cx: &mut gpui::App) -> Option<bool> {
    let item = action
        .as_any()
        .downcast_ref::<crate::keymap::MenuCommand>()?;
    let window = cx.active_window()?.downcast::<crate::shell::Shell>()?;
    window
        .read(cx)
        .ok()
        .map(|shell| shell.acts_from_the_menu(&item.name, &item.args))
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::command::Invocation;
    use skwir_core::keymap::UserBinding;

    fn app() -> (tempfile::TempDir, std::sync::Arc<App>) {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        (tmp, app)
    }

    /// The bar holds the window's keys' commands once each, every one in
    /// its topic's menu, F1's in Help, in Finder's order of menus.
    #[test]
    fn the_menu_bar_holds_the_windows_commands_by_their_topic() {
        let (_tmp, app) = app();
        let bound = crate::keymap::bindings(&app, &[]);
        let bars = layout(&app, &bound);
        assert_eq!(
            bars.iter().map(|(bar, _)| *bar).collect::<Vec<_>>(),
            Bar::ALL
        );
        let mut seen = std::collections::HashSet::new();
        for (bar, groups) in &bars {
            for item in groups.iter().flatten() {
                assert!(
                    seen.insert((item.name.clone(), item.args.to_string())),
                    "{} twice",
                    item.name
                );
                let topic = app.commands.get(&item.name).unwrap().topic;
                if item.name == HELP {
                    assert_eq!(*bar, Bar::Help);
                } else {
                    assert_eq!(*bar, Bar::of(topic), "{}", item.name);
                }
            }
        }
        let help = &bars.iter().find(|(bar, _)| *bar == Bar::Help).unwrap().1;
        assert!(help.iter().flatten().any(|item| item.name == HELP));
        // Finder's menus each hold something.
        for (bar, groups) in &bars {
            assert!(!groups.is_empty(), "{bar:?} is empty");
        }
    }

    /// Each item reads as F1 calls its action, for its arguments: no two
    /// of a menu alike (the cursor's moves, the views shown by ⌘1, ⌘2, ⌘3).
    #[test]
    fn no_two_items_of_a_menu_read_alike() {
        let (_tmp, app) = app();
        let bars = layout(&app, &crate::keymap::bindings(&app, &[]));
        for (bar, groups) in &bars {
            let mut said = std::collections::HashMap::new();
            for item in groups.iter().flatten() {
                let title = item.title.say();
                if let Some(other) = said.insert(title.clone(), item.name.clone()) {
                    panic!("{bar:?}: {title:?} is {other} and {}", item.name);
                }
                assert_eq!(
                    item.title,
                    crate::keymap::title_words(&app, &item.name, &item.args)
                );
            }
        }
    }

    /// No item is a key that moves or types where the keyboard is, nor one
    /// of a mode of the window (Escape while a plan is worked out, ⌘Q
    /// while another program's dialog is answered); the function keys
    /// stay (F1 for the keys, in Help).
    #[test]
    fn the_bar_leaves_out_keys_that_move_or_type_and_the_modes_own() {
        let (_tmp, app) = app();
        let bars = layout(&app, &crate::keymap::bindings(&app, &[]));
        let items: Vec<&Item> = bars.iter().flat_map(|(_, g)| g.iter().flatten()).collect();
        for item in &items {
            assert!(
                !crate::keymap::moves_or_types(&item.keys),
                "{} by {}",
                item.name,
                item.keys
            );
        }
        for left_out in ["ui.plan_cancel", "ui.chooser_cancel", "ui.cursor"] {
            assert!(items.iter().all(|item| item.name != left_out), "{left_out}");
        }
        assert!(items.iter().any(|item| item.keys == "f1"), "F1 stays");
        for keys in [
            "down",
            "shift-up",
            "space",
            "enter",
            "j",
            "g g",
            "delete",
            "ctrl-down",
            "ctrl-end",
            "ctrl-space",
        ] {
            assert!(crate::keymap::moves_or_types(keys), "{keys}");
        }
        for keys in [
            "cmd-w", "alt-.", "ctrl-h", "f2", "f10", "cmd-down", "alt-up",
        ] {
            assert!(!crate::keymap::moves_or_types(keys), "{keys}");
        }
        assert!(crate::keymap::in_a_mode("Shell && planning"));
        assert!(crate::keymap::in_a_mode("Pane && choosing && !planning"));
        assert!(!crate::keymap::in_a_mode("Pane && selection && !refs"));
        assert!(!crate::keymap::in_a_mode("Pane && !choosing"));
    }

    /// An item shows the key that wins among its command's (a key the
    /// user binds over the shell's), and runs where that key would run it,
    /// GPUI reading the keymap: in the files; in the terminal too where it
    /// is a chord with Cmd, which no terminal program reads (a Mac's ⌘W,
    /// ⌘Q), never one it keeps (Ctrl's); nowhere its condition does not
    /// hold.
    #[test]
    fn an_item_shows_the_winning_key_and_runs_where_it_would() {
        let (_tmp, app) = app();
        let user = [UserBinding {
            id: "mine".into(),
            keys: "cmd-alt-w".into(),
            command: Some(Invocation::with_args(
                "ui.close_window",
                &serde_json::json!({}),
            )),
            when: None,
        }];
        let bound = crate::keymap::bindings(&app, &user);
        let bar = layout(&app, &bound);
        let item = |name: &str| {
            bar.iter()
                .flat_map(|(_, groups)| groups.iter().flatten())
                .find(|item| item.name == name)
                .unwrap_or_else(|| panic!("{name} in the bar"))
                .clone()
        };
        let close = item("ui.close_window");
        assert_eq!(close.keys, "cmd-alt-w", "the user's, the latest layer");
        let mut keymap = gpui::Keymap::new(crate::keymap::gpui_bindings(&bound));
        keymap.add_bindings(keys_shown(&bar));
        let context = |names: &[&str]| -> gpui::KeyContext {
            let mut context = gpui::KeyContext::default();
            for name in names {
                context.add(*name);
            }
            context
        };
        let root = context(&[crate::keymap::ROOT]);
        let in_files = [root.clone(), context(&[crate::keymap::PANE])];
        let in_terminal = [root.clone(), context(&[crate::keymap::TERMINAL])];
        let runs = |item: &Item, stack: &[gpui::KeyContext]| {
            crate::keymap::menu_runs(&keymap, &command(item), stack).map(|run| run.name)
        };
        assert_eq!(runs(&close, &in_files).as_deref(), Some("ui.close_window"));
        assert_eq!(
            runs(&close, &in_terminal).as_deref(),
            Some("ui.close_window"),
            "Cmd's chord the terminal never reads"
        );
        let with_ctrl = Item {
            keys: "ctrl-shift-w".into(),
            ..close.clone()
        };
        let shells = crate::keymap::bindings(&app, &[]);
        let ctrl_keymap = gpui::Keymap::new(crate::keymap::gpui_bindings(&shells));
        let runs_ctrl = |stack: &[gpui::KeyContext]| {
            crate::keymap::menu_runs(&ctrl_keymap, &command(&with_ctrl), stack).map(|run| run.name)
        };
        if cfg!(not(target_os = "macos")) {
            assert_eq!(runs_ctrl(&in_files).as_deref(), Some("ui.close_window"));
        }
        assert_eq!(runs_ctrl(&in_terminal), None, "the terminal keeps Ctrl's");
        // A folder made where a folder is shown, not in a search.
        let mkdir = item("ui.mkdir_prompt");
        let in_a_folder = [root.clone(), context(&[crate::keymap::PANE, "folder"])];
        assert_eq!(
            runs(&mkdir, &in_a_folder).as_deref(),
            Some("ui.mkdir_prompt")
        );
        assert_eq!(runs(&mkdir, &in_files), None, "not in a folder");
        // The item's own keys never run as keys: no part says `MenuBar`.
        let stroke = crate::keymap::parse_keystroke(&close.keys).unwrap();
        let (found, _) = keymap.bindings_for_input(&[stroke], &in_files);
        assert!(found.iter().all(|binding| {
            binding
                .action()
                .as_any()
                .downcast_ref::<crate::keymap::MenuCommand>()
                .is_none()
        }));
    }
}
