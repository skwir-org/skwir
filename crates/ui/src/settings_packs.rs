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
//!
//! Remove (`packs.remove`) removes a pack from the user's own folder,
//! never one the system or a package put elsewhere (each such line says
//! so, and has no Remove). One a plugin's line says is that line's to
//! remove: its owner lets go of it first; the window hands it the id.

use std::collections::HashMap;
use std::hash::{Hash as _, Hasher as _};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use skwir_core::App;
use skwir_core::app::NotifyLevel;
use skwir_core::command::{Invocation, NoArgs, Outcome, Topic};
use skwir_core::scheduler::Priority;
use skwir_core::settings::{RecordField, RecordId, RecordSource, SettingSpec, page, section};
use skwir_core::words;
use skwir_core::words::Words;
use skwir_platform::packs::{Pack, Place};

/// The setting: the list of the models no plugin turned on uses.
pub(crate) const KEY: &str = "ui.models";
/// The command listing them: the core answers it, not the window (`ui.*`
/// the window carries out itself). `packs.*`, never `models.*`, the 3D
/// models plugin's id (`skwir_plugin_api::manifest::RESERVED` keeps it
/// from a plugin from outside).
const LIST: &str = "packs.list";
/// The command removing one of them.
const REMOVE: &str = "packs.remove";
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
        source: RecordSource::new(LIST, "", "", REMOVE),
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
    let removing = Arc::clone(&models);
    // An agent's call asks the user first (`Effect::Acts`, the default).
    app.commands.register::<RecordId, _>(
        OWNER,
        Topic::Skwir,
        REMOVE,
        words!(
            commands_models_remove = "Remove a Model",
            note = "An action's name, for agents and on Settings › AI as a model's Remove: delete a model from Skwir's data folder."
        ),
        words!(
            commands_models_remove_description = "Delete a model from Skwir's data folder, by its id as `packs.list` or a plugin's own list of Settings › AI lists it; the plugin using it lets go of it first. Never a model the system or a package installed, nor one being fetched",
            note = "Read by agents. packs.list is written as is."
        ),
        move |args: RecordId, app| {
            if !skwir_core::scheduler::on_window_thread() {
                remove(app, &removing, &args.id)?;
                return Ok(Outcome::Done);
            }
            // From the window: removed on a worker, what failed said there.
            let models = Arc::clone(&removing);
            let weak = app.weak();
            app.scheduler.spawn(
                Priority::Normal,
                REMOVE,
                app.lifetime().child(),
                move || {
                    if let Some(app) = weak.upgrade()
                        && let Err(error) = remove(&app, &models, &args.id)
                    {
                        app.notify(NotifyLevel::Error, Words::of_error(error));
                    }
                },
            );
            Ok(Outcome::Done)
        },
    );
}

/// Remove the pack `id`: by the plugin whose line says it, which lets go
/// of it first, or here where none does; read again after, whatever came
/// of it.
fn remove(app: &App, models: &Models, id: &str) -> anyhow::Result<()> {
    let removed = match claimed(app).remove(id) {
        Some(owner) if !owner.is_empty() => app
            .dispatch_args(&owner, RecordId { id: id.to_owned() })
            .map(drop),
        Some(_) => Err(anyhow::anyhow!(words!(
            settings_models_kept = "This model is in use, and its plugin does not remove it",
            note = "Why a model was not removed: a plugin turned on uses it, and offers no Remove on its line in Settings › AI."
        ))),
        None => remove_here(models, id),
    };
    read_now(app, models);
    removed
}

/// Remove the pack `id`, which no plugin turned on uses, from the user's
/// own folder.
fn remove_here(models: &Models, id: &str) -> anyhow::Result<()> {
    let places = (models.places)();
    let pack = skwir_platform::packs::all_placed(&places)
        .into_iter()
        .find(|pack| pack.manifest.id == id)
        .ok_or_else(|| {
            anyhow::anyhow!(words!(
                settings_models_unknown = "No model { $id } is on this computer",
                id = id.to_owned(),
                note = "Why a model was not removed: none of that id was found. id: the model's id, as written (asked by an agent or a script)."
            ))
        })?;
    // Its folder, where it is the user's (else refused, as the system's).
    let own = places
        .iter()
        .find(|(_, place)| *place == Place::Own)
        .map_or_else(|| pack.dir.clone(), |(folder, _)| folder.clone());
    skwir_platform::packs::remove(&pack, &own)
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
        LIST,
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

/// The ids of the packs the other lists of the AI page say, each with
/// what removes it there (empty where nothing does): theirs, each on its
/// plugin's own line.
fn claimed(app: &App) -> HashMap<String, String> {
    app.settings
        .schema()
        .into_iter()
        .filter(|spec| spec.page == page::AI && spec.key != KEY)
        .filter_map(|spec| spec.constraints.record_source)
        .filter_map(
            |source| match app.dispatch(&Invocation::new(source.list.as_str())) {
                Ok(Outcome::Value(answer)) => Some((answer, source.remove)),
                _ => None,
            },
        )
        .flat_map(|(answer, remove)| {
            answer
                .get("records")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|record| record.get("id")?.as_str().map(str::to_owned))
                .map(|id| (id, remove.clone()))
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
        .filter(|pack| !claimed.contains_key(&pack.manifest.id))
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
                // Removed from the user's own folder alone: its line says
                // whose another is.
                "fixed": !pack.is_own(),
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
