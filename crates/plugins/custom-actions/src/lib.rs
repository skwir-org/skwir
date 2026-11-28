//! skwir plugin: custom actions (ADR-152). The user's own programs, run on
//! what is chosen from its menu, the preview's, the palette or a key.
//!
//! The actions are a list setting (`custom-actions.actions`, General ›
//! Custom actions), each a name, a command line in the desktop's `Exec`
//! grammar (`skwir_platform::exec::Line`: no shell reads it, `%F` every
//! path, `%f` one run each), what it applies to, how many, which types, how
//! it runs (in the background, in a terminal, its output copied), where in
//! the menu and in which submenu. One command runs them all
//! (`custom-actions.run { action }`), a form of it for each action on: the
//! palette and the keys reach each by its name, and an agent is asked
//! first, as for any command that acts. The menus' items and the forms are
//! made from the list whole and put in place of what was there whenever it
//! changes.

mod action;
mod menus;
mod run;

use action::{Action, TERMINAL_RUNS};
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::{NoArgs, Outcome, Topic};
use skwir_core::op::EntryArg;
use skwir_core::plugin::Plugin;
use skwir_core::settings::{RecordField, SettingSpec};
use skwir_core::words;
use skwir_core::words::Words;
use skwir_core::workspace::PaneId;
use std::sync::Arc;

pub const ID: &str = "custom-actions";
/// The command that runs an action.
pub(crate) const RUN: &str = "custom-actions.run";
const LIST: &str = "custom-actions.list";
const ACTIONS_KEY: &str = "custom-actions.actions";

/// The actions the settings hold, those that read.
pub(crate) fn actions(app: &App) -> Vec<Action> {
    action::read_all(app.settings.get::<toml::Value>(ACTIONS_KEY).as_ref())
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

/// The custom actions plugin.
#[derive(Debug, Default)]
pub struct CustomActionsPlugin {
    /// What its runs are cancelled with, once it is turned off.
    lifetime: Arc<parking_lot::Mutex<Option<CancelToken>>>,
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
    fn category(&self) -> skwir_core::plugin::Category {
        skwir_core::plugin::Category::Desktop
    }
    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Programs])
    }
    fn register(&self, app: &App) {
        app.settings.declare(setting());
        let lifetime = self
            .lifetime
            .lock()
            .get_or_insert_with(|| app.lifetime().child())
            .clone();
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
                move |a, app| run::run(app, &a.action, a.pane, a.entries, lifetime.child()),
            )
            .not_in_dialogs()
            .not_in_viewer()
            .opens_elsewhere();
        app.commands
            .register::<NoArgs, _>(
                ID,
                Topic::Files,
                LIST,
                words!(custom_actions_list = "List the custom actions"),
                words!(
                    custom_actions_list_description = "The custom actions, in their order: each one's `id`, `label`, command `line`, what it `applies` to (files, folders, both, here), `count` (any, one, several), `types`, how it `runs` (background, terminal, output), menu `group`, `submenu` and whether it is `enabled`"
                ),
                |_, app| Ok(Outcome::Value(listed(&actions(app)))),
            )
            .data();
        publish(app);
    }
    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys.iter().any(|key| key == ACTIONS_KEY) {
            publish(app);
        }
    }
    fn on_disable(&self, _app: &App) {
        if let Some(lifetime) = self.lifetime.lock().take() {
            lifetime.cancel();
        }
    }
}

/// The menus' items and the command's forms, made from the list as it
/// stands, in place of those before.
fn publish(app: &App) {
    let actions = actions(app);
    app.registry.menus.replace_owner(ID, menus::items(&actions));
    app.commands.set_forms(ID, RUN, menus::forms(&actions));
}

/// The actions as data, for agents and scripts.
fn listed(actions: &[Action]) -> serde_json::Value {
    use action::{Applies, Count, Group, Runs, values};
    serde_json::Value::Array(
        actions
            .iter()
            .map(|a| {
                let applies = [
                    Applies::Files,
                    Applies::Folders,
                    Applies::Both,
                    Applies::Here,
                ]
                .iter()
                .position(|v| *v == a.applies)
                .map_or("", |at| values::APPLIES[at]);
                let count = [Count::Any, Count::One, Count::Several]
                    .iter()
                    .position(|v| *v == a.count)
                    .map_or("", |at| values::COUNT[at]);
                let runs = [Runs::Background, Runs::Terminal, Runs::Output]
                    .iter()
                    .position(|v| *v == a.runs)
                    .map_or("", |at| values::RUNS[at]);
                let group = [
                    Group::Open,
                    Group::Keep,
                    Group::Change,
                    Group::Make,
                    Group::Tools,
                    Group::Describe,
                ]
                .iter()
                .position(|v| *v == a.group)
                .map_or("", |at| values::GROUP[at]);
                serde_json::json!({
                    "id": a.id,
                    "label": a.label,
                    "line": a.written,
                    "applies": applies,
                    "count": count,
                    "types": a.types,
                    "runs": runs,
                    "group": group,
                    "submenu": a.submenu,
                    "enabled": a.enabled,
                })
            })
            .collect(),
    )
}

/// The list setting, in General › Custom actions.
fn setting() -> SettingSpec {
    let mut runs = vec![(
        "background",
        words!(
            custom_actions_runs_background = "In the background",
            note = "A custom action's way to run: started and left to itself."
        ),
    )];
    if TERMINAL_RUNS {
        runs.push((
            "terminal",
            words!(
                custom_actions_runs_terminal = "In a terminal",
                note = "A custom action's way to run: in a terminal, left open once it ends."
            ),
        ));
    }
    runs.push((
        "output",
        words!(
            custom_actions_runs_output = "Copy its output",
            note = "A custom action's way to run: to its end, what it writes put on the clipboard."
        ),
    ));
    let fields = vec![
        RecordField::text(
            "label",
            words!(custom_actions_field_label = "Name", note = "A custom action's name, as its menu shows it."),
            words!(custom_actions_field_label_description = "What its menu says."),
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
        .required(),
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
            Words::default(),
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
        ),
        RecordField::choice(
            "runs",
            words!(custom_actions_field_runs = "Runs", note = "How a custom action runs."),
            Words::default(),
            "background",
            runs,
        ),
        RecordField::choice(
            "group",
            words!(
                custom_actions_field_group = "In the menu among",
                note = "Which group of the menu a custom action stands in."
            ),
            Words::default(),
            "open",
            vec![
                ("open", words!(custom_actions_group_open = "Opening", note = "A group of a file's menu: what opens it.")),
                ("keep", words!(custom_actions_group_keep = "Copying and keeping", note = "A group of a file's menu: copy, its path, the shelf, bookmarks.")),
                ("change", words!(custom_actions_group_change = "Changing", note = "A group of a file's menu: rename, move.")),
                ("make", words!(custom_actions_group_make = "Making and finding", note = "A group of a file's menu: new, extract, compress, find similar.")),
                ("tools", words!(custom_actions_group_tools = "Views and tools", note = "A group of a file's menu: the views and tools it opens.")),
                ("describe", words!(custom_actions_group_describe = "Describing", note = "A group of a file's menu: tags, ratings, comments.")),
            ],
        ),
        RecordField::text(
            "submenu",
            words!(custom_actions_field_submenu = "Submenu", note = "The submenu a custom action is in, named by the user."),
            words!(custom_actions_field_submenu_description = "Actions naming the same one are in it."),
            words!(
                custom_actions_field_submenu_placeholder = "None",
                note = "What the field of a custom action's submenu shows while empty: it is in none."
            ),
        ),
        RecordField::toggle(
            "enabled",
            words!(custom_actions_field_enabled = "On", note = "Whether a custom action is on: in the menus, the palette and the keys' lists."),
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
    .page(skwir_core::settings::page::GENERAL)
    .section(skwir_core::settings::section::CUSTOM_ACTIONS)
    .validate_with(|value, _| action::check(value))
}

#[cfg(test)]
mod tests;
