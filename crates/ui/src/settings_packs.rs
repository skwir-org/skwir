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
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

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
    /// What the list said when they were: the ids no other line says, and
    /// the read's ticket. A read begun later stands, whichever ends last.
    said: Mutex<Said>,
    /// The reads begun, each one's ticket taken as it begins.
    tickets: AtomicU64,
    /// A worker reads them now.
    asking: AtomicBool,
    /// Asked again since that worker began: it reads once more.
    again: AtomicBool,
}

/// What the list said when the packs were last read ([`read_now`]).
#[derive(Default)]
struct Said {
    ticket: u64,
    ids: Option<Vec<String>>,
}

/// The list and its command, for the program's life.
pub(crate) fn register(app: &App) {
    register_in(app, Arc::new(skwir_platform::packs::placed));
}

/// The same, the packs looked for where `places` says: what the list is
/// made of.
fn register_in(app: &App, places: Where) -> Arc<Models> {
    let models = Arc::new(Models {
        source: RecordSource::new(LIST, "", "", REMOVE),
        places,
        read: Mutex::default(),
        said: Mutex::default(),
        tickets: AtomicU64::new(0),
        asking: AtomicBool::new(false),
        again: AtomicBool::new(false),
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
    models
}

/// Remove the pack `id`: by the plugin whose line says it, which lets go
/// of it first, or here where none does; read again after, whatever came
/// of it. Never one two lines say (two plugins turned on use it): each
/// would let go of it alone, and the other would lose it under it.
fn remove(app: &App, models: &Models, id: &str) -> anyhow::Result<()> {
    let removed = match claimed(app).remove(id).unwrap_or_default().as_slice() {
        [] => remove_here(models, id),
        [owner] if !owner.is_empty() => app
            .dispatch_args(owner, RecordId { id: id.to_owned() })
            .map(drop),
        [_] => Err(anyhow::anyhow!(words!(
            settings_models_kept = "This model is in use, and its plugin does not remove it",
            note = "Why a model was not removed: a plugin turned on uses it, and offers no Remove on its line in Settings › AI."
        ))),
        _ => Err(anyhow::anyhow!(words!(
            settings_models_shared = "More than one plugin turned on uses this model: turn all of them but one off to remove it",
            note = "Why a model was not removed: several plugins turned on use it, each on its own line in Settings › AI; removing it would take it from the others."
        ))),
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

/// Read again on a worker, one at a time; asked while one reads, read
/// once more after it, never dropped.
fn ask(app: &App, models: &Arc<Models>) {
    models.again.store(true, Ordering::SeqCst);
    if models.asking.swap(true, Ordering::SeqCst) {
        return;
    }
    let models = Arc::clone(models);
    let weak = app.weak();
    app.scheduler.spawn(
        Priority::Background,
        LIST,
        app.lifetime().child(),
        move || {
            loop {
                models.again.store(false, Ordering::SeqCst);
                if let Some(app) = weak.upgrade() {
                    read_now(&app, &models);
                }
                models.asking.store(false, Ordering::SeqCst);
                // Asked meanwhile, and no other worker took it: once more.
                if !models.again.load(Ordering::SeqCst)
                    || models.asking.swap(true, Ordering::SeqCst)
                {
                    break;
                }
            }
        },
    );
}

/// Read the packs found, and declare the list while it has a line: told
/// to the window where what it says moved (a pack found or gone, or
/// another line of the page come to say one or gone: a plugin turned on
/// or off). Of two reads, the one begun later stands, whichever ends
/// last: an older one finding the list as it was never undoes a newer.
fn read_now(app: &App, models: &Models) {
    let ticket = models.tickets.fetch_add(1, Ordering::SeqCst) + 1;
    let found = skwir_platform::packs::all_placed(&(models.places)());
    // Asked of the other lines with no lock held: their owners answer.
    let ids: Vec<String> = unclaimed(app, &found)
        .into_iter()
        .map(|pack| pack.manifest.id.clone())
        .collect();
    let listed = !ids.is_empty();
    let mut said = models.said.lock();
    if said.ticket > ticket {
        return;
    }
    said.ticket = ticket;
    let moved = models.read.lock().replace(found.clone()) != Some(found);
    let moved = said.ids.replace(ids.clone()) != Some(ids) || moved;
    let declared = app.settings.spec(KEY).is_some();
    if listed && !declared {
        app.settings.declare(spec(&models.source));
    } else if !listed && declared {
        app.settings.undeclare(KEY);
    }
    drop(said);
    if moved {
        models.source.changed();
    }
    if moved || listed != declared {
        app.wake();
    }
}

/// The ids of the packs the other lists of the AI page say, each with
/// what removes it on each line that says it (empty where nothing does):
/// theirs, each on its plugin's own line.
fn claimed(app: &App) -> HashMap<String, Vec<String>> {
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
        .fold(HashMap::new(), |mut claimed, (id, remove)| {
            claimed.entry(id).or_insert_with(Vec::new).push(remove);
            claimed
        })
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
                // What its Remove does, said before it is done.
                "asks": if pack.is_own() {
                    words!(
                        settings_models_remove_asks = "Removing { $model } frees { $size } in your data folder: it must be fetched again to be used.",
                        model = words::Named(Words::name_alone(pack.manifest.title.clone())),
                        size = skwir_core::words::Size(pack.size()),
                        note = "Under a model's line in Settings › AI once its Remove was clicked, which asks to be clicked again: what removing it does. model: the model's name, as its makers wrote it, quoted as a name is; size: what it takes on disk (63 MB)."
                    )
                    .to_data()
                } else {
                    serde_json::Value::Null
                },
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
