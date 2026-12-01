//! skwir plugin: custom actions (ADR-152). The user's own programs, run on
//! what is chosen from its menu, the preview's, the palette or a key.
//!
//! The actions are a list setting (`custom-actions.actions`, on Settings'
//! Custom actions page), each a name, a command line in the desktop's
//! `Exec` grammar (`skwir_platform::exec::Line`: no shell reads it, `%F`
//! every path, `%f` one run each), what it applies to, how many, which
//! types, how it runs (in the background, as an operation, in a terminal,
//! its output copied), where in the menu and in which submenu. One command runs them all
//! (`custom-actions.run { action }`), a form of it for each action on: the
//! palette and the keys reach each by its name, and an agent is asked
//! first, as for any command that acts. The menus' items and the forms are
//! made from the list whole and put in place of what was there whenever it
//! changes.

mod action;
mod menus;
mod others;
mod references;
mod run;

use action::Action;
use others::{Found, Manager};
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::{NoArgs, Outcome, Topic};
use skwir_core::op::EntryArg;
use skwir_core::plugin::Plugin;
use skwir_core::settings::{RecordField, RecordSource, SettingSpec};
use skwir_core::words;
use skwir_core::words::Words;
use skwir_core::workspace::PaneId;
use std::sync::Arc;

pub const ID: &str = "custom-actions";
/// The command that runs an action.
pub(crate) const RUN: &str = "custom-actions.run";
const LIST: &str = "custom-actions.list";
/// What says what a command line runs, under its field.
const DESCRIBE: &str = "custom-actions.describe_line";
const ACTIONS_KEY: &str = "custom-actions.actions";
/// The actions other file managers keep, listed (kept by them).
const FOUND_KEY: &str = "custom-actions.found";
/// Those of them turned off, by id (data).
const HIDDEN_KEY: &str = "custom-actions.hidden";
/// The file managers whose actions are not read, by id (data).
const OFF_KEY: &str = "custom-actions.managers_off";
const FOUND_LIST: &str = "custom-actions.found_list";
const FOUND_TICK: &str = "custom-actions.found_tick";
const FOUND_FOLLOW: &str = "custom-actions.found_follow";
/// Starts a new action for what is selected.
const ADD: &str = "custom-actions.add";

/// Whether other file managers' actions are read here: their folders are
/// the freedesktop's, which macOS and Windows have none of.
const READS_OTHERS: bool = !cfg!(any(target_os = "macos", windows));

/// The actions the settings hold, those that read.
pub(crate) fn actions(app: &App) -> Vec<Action> {
    action::read_all(app.settings.get::<toml::Value>(ACTIONS_KEY).as_ref())
}

/// A list of ids a data setting holds.
fn ids(app: &App, key: &str) -> std::collections::HashSet<String> {
    app.settings
        .get::<Vec<String>>(key)
        .unwrap_or_default()
        .into_iter()
        .collect()
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct RunArgs {
    /// The action's id, as `custom-actions.list` gives it.
    action: String,
    /// What it runs on, by absolute path: the pane's selection when
    /// omitted, or for an action of a folder's background the folder the
    /// pane shows.
    #[serde(default)]
    entries: Vec<EntryArg>,
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct DescribeArgs {
    /// The command line, as typed.
    text: String,
    /// What the action's other fields hold, by key (`applies`, `runs`).
    #[serde(default)]
    values: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct AddArgs {
    /// What the new action is for, by absolute path: the pane's selection
    /// when omitted.
    #[serde(default)]
    entries: Vec<EntryArg>,
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct TickArgs {
    /// An action another file manager keeps, by its id.
    id: String,
    /// Whether it is on.
    on: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct FollowArgs {
    /// A file manager: dolphin, nemo, thunar, nautilus or file-manager-actions (PCManFM-Qt's and Caja's format).
    manager: String,
    /// Whether its actions are read.
    on: bool,
}

/// The custom actions plugin.
#[derive(Debug, Default)]
pub struct CustomActionsPlugin {
    state: Arc<State>,
}

// Where other file managers' actions are read, in their test.
#[cfg(all(test, unix, not(target_os = "macos")))]
impl CustomActionsPlugin {
    /// One that reads other file managers' actions in `dirs`.
    fn reading(dirs: others::Dirs) -> Self {
        CustomActionsPlugin {
            state: Arc::new(State {
                dirs: Some(dirs),
                ..State::default()
            }),
        }
    }
}

#[derive(Debug)]
struct State {
    /// What its runs are cancelled with, once it is turned off.
    lifetime: parking_lot::Mutex<Option<CancelToken>>,
    /// What other file managers keep, as last read.
    found: parking_lot::RwLock<Vec<Found>>,
    /// The list of them in Settings, asked again when it moves.
    source: RecordSource,
    /// Where they are read: the user's folders, but in a test.
    dirs: Option<others::Dirs>,
    /// The types the desktop knows, read on a worker once: what the types
    /// field offers as it is typed.
    known: std::sync::OnceLock<Vec<String>>,
    /// Each action's submenu and its icon as the list last held them, by
    /// id: which changed tells whose icon the submenu takes
    /// (`keep_submenu_icons`). `None` before the list was first read.
    submenu_icons: parking_lot::Mutex<Option<std::collections::HashMap<String, (String, String)>>>,
}

impl Default for State {
    fn default() -> Self {
        State {
            lifetime: parking_lot::Mutex::default(),
            found: parking_lot::RwLock::default(),
            source: RecordSource::new(FOUND_LIST, "", "", ""),
            dirs: None,
            known: std::sync::OnceLock::new(),
            submenu_icons: parking_lot::Mutex::new(None),
        }
    }
}

impl State {
    /// Every action that may run: the user's, then the other file
    /// managers' that read, are on and whose file manager is followed.
    fn all(&self, app: &App) -> Vec<Action> {
        let mut all = actions(app);
        let (hidden, off) = (ids(app, HIDDEN_KEY), ids(app, OFF_KEY));
        // One action an id: what names it would run the first.
        let mut taken: std::collections::HashSet<String> =
            all.iter().map(|a| a.id.clone()).collect();
        all.extend(
            self.found
                .read()
                .iter()
                .filter(|f| !off.contains(f.manager.id()))
                .filter_map(|f| f.action.as_ref().ok())
                .filter(|a| !hidden.contains(&a.id) && taken.insert(a.id.clone()))
                .cloned(),
        );
        all
    }

    /// The menus' items and the command's forms, made from what may run
    /// as it stands, in place of those before.
    /// A submenu's icon is the submenu's: every action naming one of the
    /// user's submenus holds the same. One changed in an action's form
    /// (its submenu the same) is the submenu's now; else the first held
    /// stays it, which an action put in the submenu takes. Where actions
    /// differ, the list is written again so (on a worker, the next change
    /// finding it alike).
    fn keep_submenu_icons(&self, app: &App) {
        let Some(toml::Value::Array(mut records)) = app.settings.get::<toml::Value>(ACTIONS_KEY)
        else {
            return;
        };
        let text = |record: &toml::Value, key: &str| {
            record
                .get(key)
                .and_then(toml::Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        let held: Vec<(String, String, String)> = records
            .iter()
            .map(|record| {
                (
                    text(record, "id"),
                    text(record, "submenu"),
                    text(record, "submenu_icon"),
                )
            })
            .collect();
        let mut seen = self.submenu_icons.lock();
        let own = |submenu: &str| {
            !submenu.is_empty() && skwir_core::settings::submenu_of(submenu).is_none()
        };
        // Only an icon a menu draws is given to others: one a file holds
        // that names none (a path) stays with its own record alone.
        let drawn = |icon: &str| skwir_core::registry::Icon::read(icon).is_some();
        let mut chosen: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();
        // Moved with the icon it held: the one of the submenu it left, its
        // form showing it where the new one's name was typed, not chosen.
        let mut carried: std::collections::HashSet<&str> = std::collections::HashSet::new();
        if let Some(before) = seen.as_ref() {
            for (id, submenu, icon) in &held {
                if let Some((was_in, was)) = before.get(id)
                    && was_in != submenu
                    && was == icon
                {
                    carried.insert(id.as_str());
                }
                // Changed in a form: given or taken off where it was;
                // moved, given another than it held (its form still holds
                // the icon of the submenu it left where the new one's name
                // was typed, not chosen: as it was, it takes the
                // submenu's); added, given one (one put there with none
                // takes the submenu's).
                let changed = match before.get(id) {
                    Some((was_in, was)) if was_in == submenu => was != icon,
                    Some((_, was)) => was != icon && !icon.is_empty(),
                    None => !icon.is_empty(),
                };
                if own(submenu) && changed && (icon.is_empty() || drawn(icon)) {
                    chosen.entry(submenu.as_str()).or_insert(icon.as_str());
                }
            }
        }
        // The submenus another record names than one moved there with
        // what it carried: those it joined, whose icon it takes, or none,
        // as one chosen among the suggestions would; one named for the
        // first time keeps the icon its form showed.
        let named: std::collections::HashSet<&str> = held
            .iter()
            .filter(|(id, ..)| !carried.contains(id.as_str()))
            .map(|(_, submenu, _)| submenu.as_str())
            .collect();
        for (id, submenu, icon) in &held {
            let joined = carried.contains(id.as_str()) && named.contains(submenu.as_str());
            if own(submenu) && drawn(icon) && !joined {
                chosen.entry(submenu.as_str()).or_insert(icon.as_str());
            }
        }
        let mut rewritten = false;
        for (record, (_, submenu, icon)) in records.iter_mut().zip(&held) {
            // One that names no icon stays where nothing replaces it.
            let left = if drawn(icon) { "" } else { icon.as_str() };
            let wanted = if own(submenu) {
                chosen.get(submenu.as_str()).copied().unwrap_or(left)
            } else {
                left
            };
            if wanted != icon
                && let Some(table) = record.as_table_mut()
            {
                if wanted.is_empty() {
                    table.remove("submenu_icon");
                } else {
                    table.insert("submenu_icon".into(), wanted.into());
                }
                rewritten = true;
            }
        }
        *seen = Some(
            records
                .iter()
                .map(|record| {
                    (
                        text(record, "id"),
                        (text(record, "submenu"), text(record, "submenu_icon")),
                    )
                })
                .collect(),
        );
        drop(seen);
        if rewritten {
            app.settings.set(ACTIONS_KEY, toml::Value::Array(records));
        }
    }

    fn publish(&self, app: &App) {
        let actions = self.all(app);
        // The plugin's items are put in place whole: its own among them.
        let mut items = vec![add_item()];
        items.extend(menus::items(&actions));
        app.registry.menus.replace_owner(ID, items);
        app.commands.set_forms(ID, RUN, menus::forms(&actions));
    }

    /// Read what other file managers keep, on a worker, and publish it
    /// where it changed.
    fn read_others(self: &Arc<Self>, app: &App) {
        if !READS_OTHERS {
            return;
        }
        let Some(lifetime) = self.lifetime.lock().clone() else {
            return;
        };
        let (state, weak) = (Arc::clone(self), app.weak());
        app.scheduler.spawn(
            skwir_core::scheduler::Priority::Background,
            "custom-actions.read_others",
            lifetime,
            move || {
                let Some(dirs) = state.dirs.clone().or_else(others::Dirs::user) else {
                    return;
                };
                let found = others::read(&dirs);
                let Some(app) = weak.upgrade() else {
                    return;
                };
                {
                    let mut kept = state.found.write();
                    if *kept == found {
                        return;
                    }
                    *kept = found;
                }
                state.publish(&app);
                state.source.changed();
            },
        );
    }

    /// Turn `id` in the data setting `key` on (out of it) or off (in it),
    /// kept on a worker, then publish.
    fn keep(self: &Arc<Self>, app: &App, key: &'static str, id: String, on: bool) {
        let (state, weak) = (Arc::clone(self), app.weak());
        app.scheduler.spawn(
            skwir_core::scheduler::Priority::Visible,
            "custom-actions.keep",
            app.lifetime().child(),
            move || {
                let Some(app) = weak.upgrade() else {
                    return;
                };
                let mut list: Vec<String> =
                    app.settings.get::<Vec<String>>(key).unwrap_or_default();
                list.retain(|kept| *kept != id);
                if !on {
                    list.push(id);
                }
                app.settings.set(
                    key,
                    toml::Value::Array(list.into_iter().map(toml::Value::String).collect()),
                );
                if let Err(error) = app.settings.save() {
                    app.notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error));
                }
                state.publish(&app);
                state.source.changed();
            },
        );
    }

    /// What the Settings list of other file managers' actions shows:
    /// each by file manager, with its tick, or why it is left out.
    fn found_list(&self, app: &App) -> serde_json::Value {
        let (hidden, off) = (ids(app, HIDDEN_KEY), ids(app, OFF_KEY));
        let found = self.found.read();
        let records: Vec<serde_json::Value> = found
            .iter()
            .map(|f| {
                let mut record = serde_json::json!({
                    "id": f.id,
                    // One on the folder's background, beside the same
                    // action for what is chosen, reads apart (ADR-152).
                    "label": match &f.action {
                        Ok(action) if action.applies == action::Applies::Here => words!(
                            custom_actions_found_here = "{ $action } (in the folder shown)",
                            action = Words::name_alone(f.label.clone()),
                            note = "In Settings, the list of the actions other file managers keep: one run on the folder shown, from a folder's background (where the same action may be listed for what is chosen too). action: its name, as written there."
                        ),
                        _ => Words::name_alone(f.label.clone()),
                    }
                    .to_data(),
                    "line": match &f.action {
                        Ok(_) => Words::as_written(f.written.clone()),
                        Err(why) => words!(
                            custom_actions_found_left_out = "Left out: { $why }",
                            why = why.clone(),
                            note = "Under an action another file manager keeps, in Settings: why Skwir does not offer it."
                        ),
                    }
                    .to_data(),
                    "group": f.manager.id(),
                    "fixed": true,
                });
                if f.action.is_ok() {
                    record["tick"] = serde_json::json!({
                        "on": !hidden.contains(&f.id),
                        "command": FOUND_TICK,
                        "args": { "id": f.id },
                    });
                }
                record
            })
            .collect();
        let groups: Vec<serde_json::Value> = Manager::ALL
            .into_iter()
            .filter(|m| found.iter().any(|f| f.manager == *m))
            .map(|m| {
                serde_json::json!({
                    "id": m.id(),
                    "title": m.name().to_data(),
                    "switch": {
                        "on": !off.contains(m.id()),
                        "command": FOUND_FOLLOW,
                        "args": { "manager": m.id() },
                    },
                })
            })
            .collect();
        serde_json::json!({ "records": records, "groups": groups })
    }
}

impl Plugin for CustomActionsPlugin {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> Words {
        words!(custom_actions_plugin_title = "Custom actions")
    }
    fn description(&self) -> Words {
        words!(
            custom_actions_plugin_description =
                "Your own programs, run on what is chosen from its menu, the palette or a key"
        )
    }
    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Tools)
    }
    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Programs])
    }
    fn register(&self, app: &App) {
        app.settings.declare(setting(&self.state));
        // The types the desktop knows, read where reading waits for no one.
        let state = Arc::clone(&self.state);
        app.scheduler.spawn(
            skwir_core::scheduler::Priority::Background,
            "custom-actions.known_types",
            app.lifetime().child(),
            move || {
                state.known.get_or_init(|| {
                    skwir_platform::mime::known()
                        .into_iter()
                        .map(|m| m.0)
                        .collect()
                });
            },
        );
        if READS_OTHERS {
            declare_others(app, &self.state.source);
        }
        let lifetime = self
            .state
            .lifetime
            .lock()
            .get_or_insert_with(|| app.lifetime().child())
            .clone();
        let state = Arc::clone(&self.state);
        let _ = app
            .commands
            .register::<RunArgs, _>(
                ID,
                Topic::Files,
                RUN,
                words!(custom_actions_run = "Run a custom action"),
                words!(
                    custom_actions_run_description = "Run the custom action `action` (its id, as `custom-actions.list` gives it) on `entries`, else the pane's selection, or on the folder shown for an action of a folder's background"
                ),
                move |a, app| {
                    run::run(app, state.all(app), &a.action, a.pane, a.entries, lifetime.child())
                },
            )
            .not_in_dialogs()
            .not_in_viewer()
            .opens_elsewhere();
        let state = Arc::clone(&self.state);
        app.commands
            .register::<NoArgs, _>(
                ID,
                Topic::Files,
                LIST,
                words!(custom_actions_list = "List the custom actions"),
                words!(
                    custom_actions_list_description = "The custom actions that may run, in their order, yours first, then those other file managers keep: each one's `id`, `label`, command `line`, what it `applies` to (files, folders, both, here), `count` (any, one, several), `types`, how it `runs` (background, operation, terminal, output), what its terminal does once it `ends` (close, keep), menu `group`, `submenu` (a name of yours, or `@` and the id of one the menu has: `@open_with`), its `icon` and its submenu's (`submenu_icon`), each one of Skwir's own by name (`archive`) or `theme:` and a name of the desktop's icon theme, and whether it is `enabled`"
                ),
                move |_, app| Ok(Outcome::Value(listed(&state.all(app)))),
            )
            .data();
        app.commands
            .register::<DescribeArgs, _>(
                ID,
                Topic::Files,
                DESCRIBE,
                words!(custom_actions_describe = "Say what a custom action's command runs"),
                words!(
                    custom_actions_describe_description = "What the command line `text` of an action whose other fields hold `values` (`applies`, `runs`) runs, as `says`, or why it cannot run: what its form says under the field as it is typed"
                ),
                |a, _| described(&a.text, &a.values),
            )
            .data();
        app.commands
            .register::<AddArgs, _>(
                ID,
                Topic::Files,
                ADD,
                words!(custom_actions_add_command = "Add a custom action for the selection"),
                words!(
                    custom_actions_add_command_description = "Open a new custom action's form in Settings, what it shows for and its types filled from `entries`, else the pane's selection"
                ),
                |a, app| {
                    let prefill = prefill(app, a.pane, a.entries);
                    app.request_front(skwir_core::command::Invocation::with_args(
                        "ui.settings",
                        &serde_json::json!({ "key": ACTIONS_KEY, "add": prefill }),
                    ));
                    Ok(Outcome::Done)
                },
            )
            .shows();
        if READS_OTHERS {
            let state = Arc::clone(&self.state);
            app.commands
                .register::<NoArgs, _>(
                    ID,
                    Topic::Files,
                    FOUND_LIST,
                    words!(custom_actions_found_list = "List other file managers' actions"),
                    words!(
                        custom_actions_found_list_description = "The actions Dolphin, Nemo, Thunar, Nautilus, PCManFM-Qt and Caja keep for you, as Settings lists them: by file manager, each with its tick, or why it is left out"
                    ),
                    move |_, app| Ok(Outcome::Value(state.found_list(app))),
                )
                .data();
            let state = Arc::clone(&self.state);
            app.commands
                .register::<TickArgs, _>(
                    ID,
                    Topic::Files,
                    FOUND_TICK,
                    words!(custom_actions_found_tick = "Turn another file manager's action on or off"),
                    words!(
                        custom_actions_found_tick_description = "Offer the action `id` another file manager keeps in Skwir's menus, or not, as `on` says"
                    ),
                    move |a, app| {
                        state.keep(app, HIDDEN_KEY, a.id, a.on);
                        Ok(Outcome::Done)
                    },
                )
                .keeps();
            let state = Arc::clone(&self.state);
            app.commands
                .register::<FollowArgs, _>(
                    ID,
                    Topic::Files,
                    FOUND_FOLLOW,
                    words!(custom_actions_found_follow = "Read another file manager's actions, or not"),
                    words!(
                        custom_actions_found_follow_description = "Offer the actions the file manager `manager` (dolphin, nemo, thunar, nautilus, or file-manager-actions for PCManFM-Qt and Caja) keeps, or not, as `on` says"
                    ),
                    move |a, app| {
                        let Some(manager) = Manager::of_id(&a.manager) else {
                            anyhow::bail!(words!(
                                custom_actions_no_manager = "{ $manager } is no file manager whose actions Skwir reads: dolphin, nemo, thunar, nautilus or file-manager-actions",
                                manager = skwir_core::words::Name(a.manager.clone()),
                                note = "An error of the command following another file manager's actions: manager is what was asked, as written; dolphin, nemo, thunar and nautilus are the values it takes, as written."
                            ));
                        };
                        state.keep(app, OFF_KEY, manager.id().to_owned(), a.on);
                        Ok(Outcome::Done)
                    },
                )
                .keeps();
        }
        self.state.keep_submenu_icons(app);
        self.state.publish(app);
        self.state.read_others(app);
    }
    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys
            .iter()
            .any(|key| [ACTIONS_KEY, HIDDEN_KEY, OFF_KEY].contains(&key.as_str()))
        {
            if keys.iter().any(|key| key == ACTIONS_KEY) {
                self.state.keep_submenu_icons(app);
            }
            self.state.publish(app);
            self.state.source.changed();
        }
    }
    fn on_looked_at(&self, app: &App) {
        self.state.read_others(app);
    }
    fn on_disable(&self, _app: &App) {
        if let Some(lifetime) = self.state.lifetime.lock().take() {
            lifetime.cancel();
        }
    }
}

/// Open With › Add Custom Action…, beside Run Command…: another way to
/// hand the selection to a program (ADR-099's open group).
fn add_item() -> skwir_core::registry::MenuItem {
    skwir_core::registry::MenuItem::new(
        "context",
        words!(
            custom_actions_add_menu = "Add Custom Action…",
            note = "An item of Open With, a file's submenu: starts a custom action for what is selected, in Settings."
        ),
        "plus",
        9,
        skwir_core::command::Invocation::new(ADD),
    )
    .when("selection !place")
    .submenu(skwir_core::registry::submenus::open_with())
}

/// What a new action for what `pane` has selected starts with: what it
/// shows for, and the one type its files share, else the one kind they
/// share (as the menus' `kind:` reads them). Nothing for what no pane lists.
fn prefill(
    app: &App,
    pane: Option<PaneId>,
    entries: Vec<EntryArg>,
) -> serde_json::Map<String, serde_json::Value> {
    let mut fill = serde_json::Map::new();
    let pane = app.pane_or_active(pane);
    let Ok(refs) = app.targets(Some(pane), entries) else {
        return fill;
    };
    let typed: Vec<skwir_core::Typed> = {
        let ws = app.workspace.read();
        let Some(listed) = ws.pane(pane) else {
            return fill;
        };
        refs.iter()
            .filter_map(|r| listed.entry_at(r.id, &r.path))
            .map(skwir_core::Entry::typed)
            .collect()
    };
    if typed.is_empty() {
        return fill;
    }
    let folders = typed.iter().filter(|t| t.is_folder()).count();
    let applies = match folders {
        0 => "files",
        n if n == typed.len() => "folders",
        _ => "both",
    };
    fill.insert("applies".into(), applies.into());
    if folders > 0
        || typed
            .iter()
            .any(|t| matches!(t, skwir_core::Typed::Inode(_)))
    {
        return fill;
    }
    let mimes: Option<Vec<skwir_platform::mime::Mime>> =
        skwir_platform::mime::of_all(&typed).into_iter().collect();
    let Some(mimes) = mimes.filter(|m| !m.is_empty()) else {
        return fill;
    };
    // A type the system names by its identifier (a Mac's application) is
    // written as its kind, never its id.
    let said = |m: &skwir_platform::mime::Mime| !m.as_str().starts_with(skwir_platform::mime::UTI);
    let shared = if mimes.iter().all(|m| *m == mimes[0]) && said(&mimes[0]) {
        Some(mimes[0].as_str().to_owned())
    } else {
        skwir_platform::mime::kinds(&mimes[0])
            .into_iter()
            .find(|kind| {
                mimes
                    .iter()
                    .all(|m| skwir_platform::mime::is_kind(m, *kind))
            })
            .map(|kind| kind.name().to_owned())
    };
    if let Some(shared) = shared {
        fill.insert("types".into(), shared.into());
    }
    fill
}

/// What lists other file managers' actions in Settings, and what keeps
/// which are off.
fn declare_others(app: &App, source: &RecordSource) {
    app.settings.declare(SettingSpec::data(
        HIDDEN_KEY,
        words!(
            custom_actions_hidden_data = "The actions other file managers keep that are turned off, by id",
            note = "Read by agents: the data holding which of the actions other file managers keep are not offered."
        ),
        toml::Value::Array(Vec::new()),
    ));
    app.settings.declare(SettingSpec::data(
        OFF_KEY,
        words!(
            custom_actions_off_data = "The file managers whose actions are not read: dolphin, nemo, thunar, nautilus, file-manager-actions (PCManFM-Qt's and Caja's)",
            note = "Read by agents: the data holding which file managers' actions are not offered; the names are values, as written."
        ),
        toml::Value::Array(Vec::new()),
    ));
    app.settings.declare(
        SettingSpec::records(
            FOUND_KEY,
            words!(
                custom_actions_found_setting = "From other file managers",
                note = "The list, in Settings, of the actions other file managers keep (Dolphin, Nemo, Thunar, Nautilus, PCManFM-Qt, Caja), which Skwir offers too."
            ),
            (
                words!(
                    custom_actions_found_description = "The actions Dolphin, Nemo, Thunar, Nautilus, PCManFM-Qt and Caja keep for you, run as yours are."
                ),
                words!(
                    custom_actions_found_description_more = "Only yours are read, where each file manager keeps them; one that asks what Skwir cannot do is listed with why.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            Words::default(),
            vec![
                RecordField::text(
                    "label",
                    words!(custom_actions_field_label = "Name", note = "A custom action's name, as its menu shows it."),
                    Words::default(),
                    Words::default(),
                ),
                RecordField::text(
                    "line",
                    words!(custom_actions_field_line = "Command", note = "The command line a custom action runs."),
                    Words::default(),
                    Words::default(),
                ),
            ],
        )
        .page(skwir_core::settings::page::CUSTOM_ACTIONS)
        .records_kept_by(source.clone()),
    );
}

/// The actions as data, for agents and scripts.
fn listed(actions: &[Action]) -> serde_json::Value {
    use action::{Applies, Count, Group, Runs, stored, values};
    serde_json::Value::Array(
        actions
            .iter()
            .map(|a| {
                serde_json::json!({
                    "id": a.id,
                    "label": a.label,
                    "line": a.written,
                    "applies": stored(&a.applies, &Applies::ALL, &values::APPLIES),
                    "count": stored(&a.count, &Count::ALL, &values::COUNT),
                    "types": a.types,
                    "runs": stored(&a.runs, &Runs::ALL, &values::RUNS),
                    "ends": if a.keeps_terminal { "keep" } else { "close" },
                    "group": stored(&a.group, &Group::ALL, &values::GROUP),
                    "submenu": a.submenu,
                    "icon": a.icon.as_ref().map(skwir_core::registry::Icon::named),
                    "submenu_icon": a.submenu_icon.as_ref().map(skwir_core::registry::Icon::named),
                    "enabled": a.enabled,
                })
            })
            .collect(),
    )
}

/// What the command line `text` runs, for an action whose other fields
/// hold `values`: said under its field as it is typed. Its error is the
/// list's own (`action::command_line`), or that the program is not
/// installed. Read on a worker: it looks for the program, unless its path
/// is on a remote (`fs::reach`).
fn described(
    text: &str,
    values: &std::collections::BTreeMap<String, String>,
) -> anyhow::Result<Outcome> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Outcome::Value(serde_json::json!({})));
    }
    let chosen = |key: &str, names: &[&str]| {
        values
            .get(key)
            .and_then(|value| names.iter().position(|name| name == value))
    };
    let applies = chosen("applies", &action::values::APPLIES)
        .map_or(action::Applies::Both, |at| action::Applies::ALL[at]);
    let runs = chosen("runs", &action::values::RUNS)
        .map_or(action::Runs::Background, |at| action::Runs::ALL[at]);
    let line = action::command_line(text, applies, runs)?;
    let program = line
        .program()
        .map(|program| program.to_string_lossy().into_owned())
        .unwrap_or_default();
    // Asked at each key, on a worker of the shared lane: a program written
    // by its path on a remote is not looked for there, where a server that
    // stopped answering would hold a worker for each key typed.
    if skwir_core::fs::reach::of(std::path::Path::new(&program)).is_none() {
        skwir_platform::process::required(&program)?;
    }
    // By its name: a path written whole is long under the field.
    let program = skwir_core::words::Name(std::path::Path::new(&program).file_name().map_or_else(
        || program.clone(),
        |name| name.to_string_lossy().into_owned(),
    ));
    // A line naming no files is an action of the folder's background.
    let says = if !line.names_files() {
        words!(
            custom_actions_says_alone = "Runs { $program } in the folder shown.",
            program = program,
            note = "Said under the command of a custom action of a folder's background, which names no file, as it is typed. program: the program's file name, as written."
        )
    } else if applies == action::Applies::Here {
        words!(
            custom_actions_says_folder = "Runs { $program }, given the folder shown.",
            program = program,
            note = "Said under the command of a custom action of a folder's background as it is typed. program: the program's file name, as written."
        )
    } else if line.takes_many() {
        words!(
            custom_actions_says_all = "Runs { $program } once, given every chosen item.",
            program = program,
            note = "Said under a custom action's command as it is typed: %F gives the program every chosen item at once. program: the program's file name, as written."
        )
    } else {
        words!(
            custom_actions_says_each = "Runs { $program } once for each chosen item.",
            program = program,
            note = "Said under a custom action's command as it is typed: %f runs the program once for each chosen item. program: the program's file name, as written."
        )
    };
    Ok(Outcome::Value(
        serde_json::json!({ "says": says.to_data() }),
    ))
}

/// The list setting, on Settings' Custom actions page.
fn setting(state: &Arc<State>) -> SettingSpec {
    let known = Arc::clone(state);
    let runs = vec![
        (
            "background",
            words!(
                custom_actions_runs_background = "In the background",
                note = "A custom action's way to run: started and left to itself (a program with a window of its own, an editor)."
            ),
        ),
        (
            "operation",
            words!(
                custom_actions_runs_operation = "As an operation",
                note = "A custom action's way to run: shown in the window's Activity panel, which can cancel it, until it ends (a conversion)."
            ),
        ),
        (
            "terminal",
            words!(
                custom_actions_runs_terminal = "In a terminal",
                note = "A custom action's way to run: in a terminal."
            ),
        ),
        (
            "output",
            words!(
                custom_actions_runs_output = "Copy its output",
                note = "A custom action's way to run: to its end, what it writes put on the clipboard."
            ),
        ),
    ];
    let fields = vec![
        // Drawn inside Name: the icon beside the name it shows.
        RecordField::icon(
            "icon",
            words!(
                custom_actions_field_icon = "Icon",
                note = "The button at the start of a custom action's Name: the icon its menu shows beside it, none by default."
            ),
            Words::default(),
        )
        .inside("label"),
        RecordField::text(
            "label",
            words!(custom_actions_field_label = "Name", note = "A custom action's name, as its menu shows it."),
            Words::default(),
            words!(
                custom_actions_field_label_placeholder = "Open in my editor",
                note = "An example of a custom action's name."
            ),
        )
        .required(),
        RecordField::text(
            "line",
            words!(custom_actions_field_line = "Command", note = "The command line a custom action runs."),
            words!(
                custom_actions_field_line_description = "The program and its arguments: %F gives it every chosen path, %f runs it once for each.",
                note = "%F and %f are field codes: keep them as written."
            ),
            words!(
                custom_actions_field_line_placeholder = "editor %F",
                note = "An example of a command line: a program and the field code %F, kept as written (the program's name may be translated)."
            ),
        )
        .required()
        .reference_with(|| Some(references::line()))
        .described_by(DESCRIBE),
        RecordField::choice(
            "runs",
            words!(custom_actions_field_runs = "Runs", note = "How a custom action runs."),
            Words::default(),
            "background",
            runs,
        ),
        RecordField::choice(
            "ends",
            words!(
                custom_actions_field_ends = "When it ends",
                note = "What the terminal a custom action runs in does once the program ends."
            ),
            Words::default(),
            "close",
            vec![
                (
                    "close",
                    words!(
                        custom_actions_ends_close = "Close the terminal",
                        note = "A custom action's terminal closes once its program ends."
                    ),
                ),
                (
                    "keep",
                    words!(
                        custom_actions_ends_keep = "Keep it open",
                        note = "A custom action's terminal stays open on the user's shell once its program ends."
                    ),
                ),
            ],
        )
        .shown_when("runs", &["terminal"]),
        RecordField::choice(
            "applies",
            words!(custom_actions_field_applies = "Shows for", note = "What a custom action is shown for in the menus."),
            Words::default(),
            "both",
            vec![
                ("files", words!(custom_actions_applies_files = "Files")),
                ("folders", words!(custom_actions_applies_folders = "Folders")),
                ("both", words!(custom_actions_applies_both = "Files and folders")),
                (
                    "here",
                    words!(
                        custom_actions_applies_here = "The folder shown",
                        note = "A custom action shown on a folder's background, for the folder itself."
                    ),
                ),
            ],
        ),
        RecordField::choice(
            "count",
            words!(custom_actions_field_count = "How many", note = "How many chosen items a custom action is shown for."),
            words!(
                custom_actions_field_count_description = "Shown whatever the number of chosen items, for one alone, or for several at once.",
                note = "What the choice of how many chosen items a custom action is shown for means."
            ),
            "any",
            vec![
                ("any", words!(custom_actions_count_any = "Any number")),
                ("one", words!(custom_actions_count_one = "One")),
                ("several", words!(custom_actions_count_several = "Several")),
            ],
        ),
        RecordField::text(
            "types",
            words!(custom_actions_field_types = "Types", note = "The types of files a custom action is shown for."),
            words!(
                custom_actions_field_types_description = "Kinds, types or extensions, after commas; empty for any."
            ),
            words!(
                custom_actions_field_types_placeholder = "image, .gpx, application/pdf",
                note = "An example of types: a kind (image), an extension and a MIME type, kept as written."
            ),
        )
        // The types the desktop knows once read; the kinds meanwhile.
        .reference_with(move || {
            Some(references::types(
                known.known.get().map_or(&[][..], Vec::as_slice),
            ))
        }),
        RecordField::choice(
            "group",
            words!(
                custom_actions_field_group = "Menu group",
                note = "Which group of the menu a custom action stands in."
            ),
            words!(
                custom_actions_field_group_description = "The part of the menu it stands in, among the items named.",
                note = "What the choice of a custom action's group of the menu means: each choice names the menu's first items in it."
            ),
            "open",
            vec![
                ("open", words!(custom_actions_group_open = "Opening", note = "A group of a file's menu: what opens it.")),
                ("keep", words!(custom_actions_group_keep = "Copying and keeping", note = "A group of a file's menu: copy, its path, the shelf, bookmarks.")),
                ("change", words!(custom_actions_group_change = "Changing", note = "A group of a file's menu: rename, move.")),
                ("make", words!(custom_actions_group_make = "Making and finding", note = "A group of a file's menu: new, extract, compress, find similar.")),
                ("tools", words!(custom_actions_group_tools = "Views and tools", note = "A group of a file's menu: the views and tools it opens.")),
                ("describe", words!(custom_actions_group_describe = "Describing", note = "A group of a file's menu: tags, ratings, comments.")),
            ],
        )
        .of_menu_groups(|value| action::Group::of(value).map(action::Group::order)),
        // Drawn inside Submenu while it names one of the user's: its icon.
        RecordField::icon(
            "submenu_icon",
            words!(
                custom_actions_field_submenu_icon = "Submenu icon",
                note = "The button at the start of a custom action's Submenu, while it names one of the user's: the icon the submenu shows, the same for every action in it."
            ),
            Words::default(),
        )
        .inside("submenu")
        .shown_when_written("submenu"),
        RecordField::text(
            "submenu",
            words!(custom_actions_field_submenu = "Submenu", note = "The submenu a custom action is in, named by the user."),
            words!(
                custom_actions_field_submenu_description = "One of yours, where actions naming it meet, or one the menu has.",
                note = "What a custom action's submenu is: one the user names, shared by the actions naming it, or one the menu already has (Open With)."
            ),
            words!(
                custom_actions_field_submenu_placeholder = "None",
                note = "What the field of a custom action's submenu shows while empty: it is in none."
            ),
        )
        .suggesting_submenus(),
        RecordField::toggle(
            "enabled",
            words!(custom_actions_field_enabled = "Shown in the menus", note = "Whether a custom action is on: in the menus, the palette and the keys' lists; the tick before it in its list."),
            Words::default(),
            true,
        )
        .ticks_row(),
    ];
    SettingSpec::records(
        ACTIONS_KEY,
        words!(custom_actions_setting = "Your actions", note = "The list of custom actions in the settings."),
        (
            words!(
                custom_actions_setting_description = "Programs to run on what is chosen, from its menu, the palette or a key."
            ),
            words!(
                custom_actions_setting_description_more = "A command is a program and its arguments, which no shell reads: %F gives it every chosen path, %f runs it once for each, %u and %U give them as addresses, %% is a percent sign. To run a shell, write sh -c \"…\" sh %F.",
                note = "%F, %f, %u, %U and %% are field codes, and sh -c \"…\" sh %F a command line: keep them as written."
            ),
        ),
        words!(custom_actions_add = "Add action", note = "The button that adds a custom action to the list."),
        fields,
    )
    .page(skwir_core::settings::page::CUSTOM_ACTIONS)
    .validate_with(|value, _| action::check(value))
}

#[cfg(test)]
mod tests;
