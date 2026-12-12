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

/// An item of the bar: a command, with what it is run with, and what it is
/// called.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub name: String,
    pub args: serde_json::Value,
    pub title: Words,
}

/// The bar's menus, each its topics' items apart, in their order: every
/// command a key runs in the window that no later binding hides, once.
pub(crate) fn layout(app: &App, bound: &[Bound]) -> Vec<(Bar, Vec<Vec<Item>>)> {
    let mut seen = std::collections::HashSet::new();
    let mut by_topic: Vec<(Bar, Topic, Item)> = Vec::new();
    for binding in bound {
        let Some((name, args)) = &binding.command else {
            continue;
        };
        if binding.hidden_by.is_some() || !crate::keymap::in_the_window(&binding.context) {
            continue;
        }
        if !seen.insert((name.clone(), args.to_string())) {
            continue;
        }
        let Some(spec) = app.commands.get(name) else {
            continue;
        };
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
                title: spec.title,
            },
        ));
    }
    Bar::ALL
        .iter()
        .map(|&bar| {
            let mut groups: Vec<Vec<Item>> = Vec::new();
            for topic in Topic::ALL {
                let group: Vec<Item> = by_topic
                    .iter()
                    .filter(|(b, t, _)| *b == bar && *t == topic)
                    .map(|(_, _, item)| item.clone())
                    .collect();
                if !group.is_empty() {
                    groups.push(group);
                }
            }
            (bar, groups)
        })
        .collect()
}

/// The bar gpui sets: each menu its groups apart, Skwir's with the
/// system's services, Window's the one the system lists the windows in.
#[cfg(target_os = "macos")]
pub(crate) fn menus(app: &App, bound: &[Bound]) -> Vec<gpui::Menu> {
    layout(app, bound)
        .into_iter()
        .map(|(bar, groups)| {
            let mut items: Vec<gpui::MenuItem> = Vec::new();
            for group in groups {
                if !items.is_empty() {
                    items.push(gpui::MenuItem::separator());
                }
                items.extend(group.into_iter().map(|item| {
                    gpui::MenuItem::action(
                        item.title.say(),
                        crate::keymap::RunCommand {
                            name: item.name,
                            args: item.args,
                        },
                    )
                }));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The bar holds the window's keys' commands once each, every one in
    /// its topic's menu, F1's in Help, in Finder's order of menus.
    #[test]
    fn the_menu_bar_holds_the_windows_commands_by_their_topic() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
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
}
