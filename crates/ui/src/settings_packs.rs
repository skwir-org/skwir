//! Settings › AI (ADR-093 as amended 2026-12-09): the models no plugin
//! turned on uses. Every pack found on this computer is listed on the
//! page: a plugin that uses one lists it on a line of its own there (its
//! Fetch, how it stands), which says its pack's id; the window lists the
//! others here, by what those lines say, never by which plugin it is
//! (`docs/invariants/shell.md`). So a pack whose plugin is off is still
//! listed, by the window.
//!
//! The packs are read on a worker: when the dialog opens, when the page
//! is shown, each time this list is asked, and when another list of the
//! page moves (a fetch ended, a plugin turned on or off); answered from
//! what was last read on the window's thread, read where they are asked
//! anywhere else (an agent's call). The list is declared while it has a
//! line.

use std::collections::HashSet;
use std::hash::{Hash as _, Hasher as _};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use skwir_core::App;
use skwir_core::command::{Invocation, NoArgs, Outcome, Topic};
use skwir_core::scheduler::Priority;
use skwir_core::settings::{RecordField, RecordSource, SettingSpec, page, section};
use skwir_core::words;
use skwir_core::words::Words;
use skwir_platform::packs::{Pack, Place};

/// The setting: the list of the models no plugin turned on uses.
pub(crate) const KEY: &str = "ui.models";
/// The command listing them: the core answers it, not the window (`ui.*`
/// the window carries out itself).
const LIST: &str = "models.list";
const OWNER: &str = "ui";

/// Where packs are looked for, each with whose folder it is: the
/// platform's (`packs::placed`), or a test's.
type Where = Arc<dyn Fn() -> Vec<(PathBuf, Place)> + Send + Sync>;

/// What the list is made of.
struct Models {
    source: RecordSource,
    places: Where,
    /// What was last read: every pack found.
    read: Mutex<Option<Vec<Pack>>>,
    /// A worker reads them now.
    asking: AtomicBool,
}

/// The list and its command, for the program's life.
pub(crate) fn register(app: &App) {
    register_in(app, Arc::new(skwir_platform::packs::placed));
}

/// The same, the packs looked for where `places` says.
fn register_in(app: &App, places: Where) {
    let models = Arc::new(Models {
        source: RecordSource::new(LIST, "", "", ""),
        places,
        read: Mutex::default(),
        asking: AtomicBool::new(false),
    });
    let listed = Arc::clone(&models);
    app.commands
        .register::<NoArgs, _>(
            OWNER,
            Topic::Skwir,
            LIST,
            words!(
                commands_models_list = "Models Not in Use",
                note = "An action's title, for agents: the models on this computer that no plugin turned on uses, as Settings › AI lists them."
            ),
            words!(
                commands_models_list_description = "The models on this computer that no plugin turned on uses, as Settings › AI lists them: each one's id, name, what it does, its size in bytes and whose folder it is in (`place`: own, system or package). A model a plugin turned on uses is on that plugin's own line there",
                note = "Read by agents. place, own, system and package are written as is."
            ),
            move |_, app| {
                if skwir_core::scheduler::on_window_thread() {
                    ask(app, &listed);
                } else {
                    read_now(app, &listed);
                }
                let read = listed.read.lock().clone().unwrap_or_default();
                Ok(Outcome::Value(answer(app, &read)))
            },
        )
        .data();
}

/// Read the packs again, from the window: what lists them answers from
/// what was last read meanwhile, and lists again once it moved.
pub(crate) fn look(app: &App) {
    if let Err(error) = app.dispatch(&Invocation::new(LIST)) {
        tracing::debug!("the models were not read: {error:#}");
    }
}

/// What the lists of the AI page other than this one stand at: what they
/// list may move what this one leaves out. `None` where none is.
pub(crate) fn others_at<'a>(specs: impl Iterator<Item = &'a SettingSpec>) -> Option<u64> {
    let mut stand: Vec<(&str, u64)> = specs
        .filter(|spec| spec.page == page::AI && spec.key != KEY)
        .filter_map(|spec| {
            spec.constraints
                .record_source
                .as_ref()
                .map(|source| (spec.key.as_str(), source.revision()))
        })
        .collect();
    if stand.is_empty() {
        return None;
    }
    stand.sort_unstable();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    stand.hash(&mut hasher);
    Some(hasher.finish())
}

/// Read again on a worker, once at a time.
fn ask(app: &App, models: &Arc<Models>) {
    if models.asking.swap(true, Ordering::AcqRel) {
        return;
    }
    let models = Arc::clone(models);
    let weak = app.weak();
    app.scheduler.spawn(
        Priority::Background,
        "models.list",
        app.lifetime().child(),
        move || {
            if let Some(app) = weak.upgrade() {
                read_now(&app, &models);
            }
            models.asking.store(false, Ordering::Release);
        },
    );
}

/// Read the packs found, and declare the list while it has a line: told
/// to the window where either moved.
fn read_now(app: &App, models: &Models) {
    let found = skwir_platform::packs::all_placed(&(models.places)());
    let listed = !unclaimed(app, &found).is_empty();
    let moved = models.read.lock().replace(found.clone()) != Some(found);
    let declared = app.settings.spec(KEY).is_some();
    if listed && !declared {
        app.settings.declare(spec(&models.source));
    } else if !listed && declared {
        app.settings.undeclare(KEY);
    }
    if moved {
        models.source.changed();
    }
    if moved || listed != declared {
        app.wake();
    }
}

/// The ids of the packs the other lists of the AI page say: theirs, each
/// on its plugin's own line.
fn claimed(app: &App) -> HashSet<String> {
    app.settings
        .schema()
        .into_iter()
        .filter(|spec| spec.page == page::AI && spec.key != KEY)
        .filter_map(|spec| spec.constraints.record_source.map(|source| source.list))
        .filter_map(|list| match app.dispatch(&Invocation::new(list.as_str())) {
            Ok(Outcome::Value(answer)) => Some(answer),
            _ => None,
        })
        .flat_map(|answer| {
            answer
                .get("records")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|record| record.get("id")?.as_str().map(str::to_owned))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The packs of `found` no other list of the page says.
fn unclaimed<'a>(app: &App, found: &'a [Pack]) -> Vec<&'a Pack> {
    if found.is_empty() {
        return Vec::new();
    }
    let claimed = claimed(app);
    found
        .iter()
        .filter(|pack| !claimed.contains(&pack.manifest.id))
        .collect()
}

/// The list's answer: a line for each pack no other list says.
fn answer(app: &App, found: &[Pack]) -> serde_json::Value {
    let records: Vec<serde_json::Value> = unclaimed(app, found)
        .into_iter()
        .map(|pack| {
            serde_json::json!({
                "id": pack.manifest.id,
                "name": Words::name_alone(pack.manifest.title.clone()).to_data(),
                "detail": pack.line().to_data(),
                "task": pack.manifest.task,
                "size": pack.size(),
                "place": pack.place.as_str(),
                "fixed": true,
            })
        })
        .collect();
    serde_json::json!({ "records": records })
}

/// The setting: a list its owner keeps, as `source` lists it.
fn spec(source: &RecordSource) -> SettingSpec {
    SettingSpec::records(
        KEY,
        words!(
            settings_models = "Models not in use",
            note = "A setting's title on the AI page of the settings: the models found on this computer that no plugin turned on uses."
        ),
        words!(
            settings_models_description = "Found on this computer, used by no plugin turned on.",
            note = "What the AI page of the settings says of the models no plugin uses."
        ),
        Words::default(),
        vec![
            RecordField::text(
                "name",
                words!(
                    settings_models_name = "Model",
                    note = "A field of a model's line on the AI page: its name."
                ),
                Words::default(),
                Words::default(),
            ),
            RecordField::text(
                "detail",
                words!(
                    settings_models_detail = "Where it is",
                    note = "A field of a model's line on the AI page: what it does, what it takes and whose folder it is in."
                ),
                Words::default(),
                Words::default(),
            ),
        ],
    )
    .records_kept_by(source.clone())
    .page(page::AI)
    .section(section::AI_MODELS)
}

#[cfg(test)]
mod tests;
