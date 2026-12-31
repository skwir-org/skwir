//! skwir plugin: notes sync (ADR-181). A folder's notes (tags, rating,
//! comment) kept the same on several machines through a folder they share:
//! one a sync tool carries, a server's the `remote` plugin mounts, a git
//! work tree. Each machine writes one notes file there, its own, and reads
//! the others'; each note stands beside when it was changed, and the later
//! stands everywhere. A sync is a plan: the files here whose notes change,
//! then what this machine says of its own. Skwir speaks no protocol of a
//! server's and holds no credential: how the folder reaches the other
//! machines is the user's tool's.

use std::collections::HashMap;
use std::hash::BuildHasher as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Outcome, Topic};
use skwir_core::op::{Operation, Plan};
use skwir_core::plugin::{Group, Plugin};
use skwir_core::scheduler;
use skwir_core::settings::{RecordField, SettingSpec};
use skwir_core::words;
use skwir_core::words::{Name, Words};

use crate::auto::Automatic;
use crate::step::{Held, Of};
use crate::sync::{Ask, Asked, Left};

mod auto;
mod base;
mod carry;
mod edits;
mod file;
mod merge;
mod place;
mod step;
mod sync;
mod tags;
mod turn;
mod walk;

#[cfg(test)]
mod tests;

const ID: &str = "notes-sync";
/// The folder the machines share.
pub const PLACE: &str = "notes-sync.place";
/// The folders whose notes are synced, and the name each has there.
pub const FOLDERS: &str = "notes-sync.folders";
/// This machine's name in the shared folder.
const MACHINE: &str = "notes-sync.machine";
const SYNC: &str = "notes-sync.sync";

#[derive(Default)]
pub struct NotesSyncPlugin {
    lifetime: Mutex<Option<CancelToken>>,
    held: Mutex<Option<Held>>,
    automatic: Automatic,
}

/// A folder synced, as the settings list it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Synced {
    id: String,
    folder: PathBuf,
    /// The name every machine gives it: the folder's own unless written.
    name: String,
}

/// A path as typed in the settings, a leading `~` written as the home
/// folder; `None` where it is not absolute.
fn from_typed(typed: &str) -> Option<PathBuf> {
    let typed = Path::new(typed.trim());
    let path = match (typed.strip_prefix("~"), skwir_core::os_path::home()) {
        (Ok(rest), Some(home)) if rest.as_os_str().is_empty() => home,
        (Ok(rest), Some(home)) => home.join(rest),
        _ => typed.to_owned(),
    };
    path.is_absolute().then_some(path)
}

/// What names a folder in the shared one: a part of a file's name on every
/// system.
///
/// # Errors
/// Where a name of `folders` can be no file's, or another of `listed` has
/// it: a path would be either's.
fn named_apart(folders: &[Synced], listed: &[Synced]) -> anyhow::Result<()> {
    let mut named: HashMap<String, usize> = HashMap::new();
    for synced in listed {
        *named.entry(place::named(&synced.name)).or_default() += 1;
    }
    for synced in folders {
        let name = || Name(synced.name.clone());
        anyhow::ensure!(
            !synced.name.is_empty()
                && !place::same_name(&synced.name, tags::NAME)
                && !synced.name.starts_with('.')
                && !synced
                    .name
                    .contains(|c: char| c.is_control() || "/\\:*?\"<>|".contains(c)),
            words!(
                notes_sync_name_wrong = "{ $name } cannot name a file on every system: give { $folder } another name, in Settings › Tags and notes",
                name = name(),
                folder = synced.folder.as_path(),
                note = "An error: the name a synced folder has on every machine is empty or holds a character some system refuses. name: that name; folder: the folder's path."
            )
        );
        anyhow::ensure!(
            named
                .get(&place::named(&synced.name))
                .is_none_or(|n| *n < 2),
            words!(
                notes_sync_name_shared = "Several folders are named { $name }: give each its own name, in Settings › Tags and notes",
                name = name(),
                note = "An error: a sync of a folder whose name on every machine another folder of the list has too. name: that name."
            )
        );
    }
    Ok(())
}

/// The folder the machines share, as the settings name it.
///
/// # Errors
/// Where none is.
fn shared(app: &App) -> anyhow::Result<PathBuf> {
    let typed: Option<String> = app.settings.get(PLACE);
    typed
        .filter(|typed| !typed.trim().is_empty())
        .and_then(|typed| from_typed(&typed))
        .ok_or_else(|| {
            words!(
                notes_sync_no_place = "No sync folder is chosen: name one your other machines reach, in Settings › Tags and notes",
                note = "An error: a sync of notes was asked while the Sync folder setting is empty."
            )
            .into()
        })
}

/// This machine's name in the shared folder, made once: its host name, for
/// the user to know its file by, and a number of its own, so that two
/// machines of one name are two.
fn machine(app: &App) -> String {
    if let Some(named) = app.settings.get::<String>(MACHINE)
        && !named.is_empty()
        // It names files, and the user's command is given it.
        && named.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
    {
        return named;
    }
    let host: String = skwir_platform::uri::hostname()
        .unwrap_or_default()
        .split('.')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(32)
        .collect();
    let host = if host.is_empty() { "machine" } else { &host };
    // Its keys are random, and no secret is made of it.
    let number = std::collections::hash_map::RandomState::new().hash_one(walk::now());
    let named = format!("{}-{:08x}", host.to_lowercase(), number >> 32);
    app.settings
        .set(MACHINE, toml::Value::String(named.clone()));
    if let Err(error) = app.settings.save() {
        tracing::warn!(%error, "notes-sync: this machine's name was not kept");
    }
    named
}

/// The folders the settings list, those whose path is written.
fn listed(app: &App) -> Vec<Synced> {
    let text = |record: &toml::Table, key: &str| {
        record
            .get(key)
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
    };
    app.settings
        .get::<toml::Value>(FOLDERS)
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(toml::Value::as_table)
        .filter_map(|record| {
            let folder = from_typed(&text(record, "folder")?)?;
            let typed = text(record, "name").unwrap_or_default();
            let own = || folder.file_name().and_then(|name| name.to_str());
            let name = match typed.trim() {
                "" => own().unwrap_or_default(),
                typed => typed,
            };
            Some(Synced {
                id: text(record, "id").unwrap_or_default(),
                name: name.to_owned(),
                folder,
            })
        })
        .collect()
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SyncArgs {
    /// The id of one folder of `notes-sync.folders`; omitted, every folder
    /// listed there.
    #[serde(default)]
    id: Option<String>,
}

impl Plugin for NotesSyncPlugin {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> Words {
        words!(
            notes_sync_plugin_title = "Notes on several machines",
            note = "A plugin's name in Settings: a folder's tags, ratings and comments kept the same on several machines."
        )
    }
    fn description(&self) -> Words {
        words!(
            notes_sync_plugin_description = "The tags, ratings and comments of your folders kept the same on your machines, through a folder they share: one a sync tool carries, a server's, a git copy",
            note = "A plugin's description in Settings."
        )
    }
    fn group(&self) -> Option<Group> {
        Some(Group::TagsNotes)
    }
    fn register(&self, app: &App) {
        let lifetime = app.lifetime().child();
        if let Some(old) = self.lifetime.lock().replace(lifetime.clone()) {
            old.cancel();
        }
        app.settings.declare(
            SettingSpec::path(
                PLACE,
                words!(
                    notes_sync_place = "Sync folder",
                    note = "A setting's title: the folder all the user's machines reach, where each keeps a notes file."
                ),
                (
                    words!(
                        notes_sync_place_description = "A folder all your machines reach, where each keeps the notes of its files."
                    ),
                    words!(
                        notes_sync_place_more = "One a sync tool carries (Syncthing, Nextcloud, Dropbox), a server's opened in Skwir, or a git copy. Each machine writes a file of its own in it, so no two ever write the same one.",
                        note = "What a setting's description says after its first sentence, in its tooltip."
                    ),
                ),
                "",
            )
            .page(skwir_core::settings::page::NOTES)
            .section_of(ID, section())
            // Where the command runs, and what is shared goes.
            .for_the_user_alone(),
        );
        app.settings.declare(SettingSpec::state(
            MACHINE,
            words!(
                notes_sync_machine_description =
                    "The name this machine's files have in the sync folder, made once."
            ),
            toml::Value::String(String::new()),
        ));
        app.settings.declare(folders_setting(app));
        app.settings.declare(auto::declared(
            app.settings.get(auto::AUTOMATIC).unwrap_or(false),
        ));
        let held = Held {
            app: app.weak(),
            notes: Arc::clone(&app.notes),
            bases: base::Bases::new(app.cache.namespace(ID)),
        };
        app.settings.declare(tags_setting());
        app.settings.declare(carry::declared());
        *self.held.lock() = Some(held.clone());
        register_steps(app, &held);
        let made = edits::Made::default();
        let noted = made.clone();
        app.notes
            .observe_edits(ID, Arc::new(move |edit| noted.note(edit)));
        let (automatic, bases, weak) = (self.automatic.clone(), held.bases.clone(), app.weak());
        app.executor.observe_plans(
            ID,
            Arc::new(move |plan, changes| {
                if let Some(app) = weak.upgrade() {
                    made.keep(&app, &bases);
                }
                automatic.changed(plan, changes);
            }),
        );
        app.commands
            .register::<SyncArgs, _>(
                ID,
                Topic::Notes,
                SYNC,
                words!(notes_sync_command = "Sync notes"),
                words!(
                    notes_sync_command_description = "Merge the notes of a folder listed in notes-sync.folders (by its `id`, or every one) with what the other machines say of its files in the sync folder, the latest change of each note kept: a plan setting the notes of the files here that change, then writing this machine's notes file",
                    note = "Read by agents and in F1's list of actions. notes-sync.folders and id are written as is."
                ),
                move |args, app| {
                    let every = listed(app);
                    let mut folders = every.clone();
                    if let Some(id) = &args.id {
                        folders.retain(|f| &f.id == id);
                        anyhow::ensure!(
                            !folders.is_empty(),
                            words!(
                                notes_sync_no_folder = "No folder { $id } is synced",
                                id = id.clone(),
                                note = "An error: a sync was asked of a folder the list does not hold. id: the id it was given."
                            )
                        );
                    }
                    anyhow::ensure!(
                        !folders.is_empty(),
                        words!(
                            notes_sync_none = "No folder is synced: add one in Settings › Tags and notes",
                            note = "An error: a sync was asked while the list of folders is empty."
                        )
                    );
                    named_apart(&folders, &every)?;
                    let folders = among(app, &shared(app)?, folders);
                    planned(app, &held, &lifetime, folders)
                },
            )
            .plans();
        // Turned on again, a window already looked at.
        self.with_held(|held, lifetime| self.automatic.settings(app, held, lifetime));
    }
    fn on_looked_at(&self, app: &App) {
        self.with_held(|held, lifetime| self.automatic.looked(app, held, lifetime));
    }
    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys.iter().any(|key| key == PLACE) {
            app.settings.declare(folders_setting(app));
        }
        self.with_held(|held, lifetime| self.automatic.settings(app, held, lifetime));
    }
    fn on_disable(&self, app: &App) {
        self.automatic.stop();
        app.take_back_question(ID);
        self.held.lock().take();
        if let Some(lifetime) = self.lifetime.lock().take() {
            lifetime.cancel();
        }
    }
}

impl NotesSyncPlugin {
    fn with_held(&self, then: impl FnOnce(&Held, &CancelToken)) {
        let held = self.held.lock().clone();
        let lifetime = self.lifetime.lock().clone();
        if let (Some(held), Some(lifetime)) = (held, lifetime) {
            then(&held, &lifetime);
        }
    }
}

/// Every folder the settings list, as synced through `place`, but for
/// those named as another or as no file can be, with why.
fn every(app: &App, place: &Path) -> (Vec<Of>, Option<anyhow::Error>) {
    let every = listed(app);
    let mut wrong = None;
    let named = every.iter().filter(|one| {
        let named = named_apart(std::slice::from_ref(*one), &every);
        named.map_err(|error| wrong.get_or_insert(error)).is_ok()
    });
    let named = named.cloned().collect();
    (among(app, place, named), wrong)
}

fn among(app: &App, place: &Path, folders: Vec<Synced>) -> Vec<Of> {
    let machine = machine(app);
    let of = |synced: Synced| Of {
        id: synced.id,
        folder: synced.folder,
        place: place.to_owned(),
        name: synced.name,
        machine: machine.clone(),
    };
    folders.into_iter().map(of).collect()
}

/// The heading of what the notes shared between machines are set by.
fn section() -> Words {
    words!(
        notes_sync_section = "On several machines",
        note = "A heading on the Tags and notes page of Settings: keeping notes the same on several machines."
    )
}

fn tags_setting() -> SettingSpec {
    SettingSpec::toggle(
        tags::TAGS,
        words!(
            notes_sync_tags = "Colors, pins and categories too",
            note = "A setting's title: what the user chose for tags is synced with the notes. Categories: those holding one tag at a time."
        ),
        (
            words!(
                notes_sync_tags_description = "Your tags have the same colors, pins and one-at-a-time categories on every machine."
            ),
            words!(
                notes_sync_tags_more = "They go in the sync folder with the notes, the latest change of each kept. A tag dictionary you put in the sync folder and add on one machine is used on all of them.",
                note = "What a setting's description says after its first sentence, in its tooltip. A tag dictionary: a file saying what tags are called in another language."
            ),
        ),
        true,
    )
    .page(skwir_core::settings::page::NOTES)
    .section_of(ID, section())
}

/// The folders synced, as the settings list them: with a sync folder
/// chosen, never left under More settings (what is shared is said there).
fn folders_setting(app: &App) -> SettingSpec {
    let place: Option<String> = app.settings.get(PLACE);
    let spec = SettingSpec::records(
        FOLDERS,
        words!(
            notes_sync_folders = "Folders synced",
            note = "A list's title on the Tags and notes page: folders whose notes are kept the same on several machines."
        ),
        (
            words!(
                notes_sync_folders_description = "The folders whose files' tags, ratings and comments are the same on your machines."
            ),
            words!(
                notes_sync_folders_more = "Each machine holds a copy of its own of the folder, wherever it likes: what pairs two is their name, and a file's path inside.",
                note = "What a setting's description says after its first sentence, in its tooltip."
            ),
        ),
        words!(
            notes_sync_add = "Add Folder",
            note = "The button adding a folder to the list of those whose notes are kept the same on several machines."
        ),
        vec![
            RecordField::text(
                "folder",
                words!(
                    notes_sync_folder = "Folder",
                    note = "A field of a synced folder: the folder."
                ),
                words!(
                    notes_sync_folder_description = "The folder whose files' notes are synced, everything below it included",
                    note = "Under the Folder field."
                ),
                Words::as_written("~/Pictures"),
            )
            .required(),
            RecordField::text(
                "name",
                words!(
                    notes_sync_name = "Name on every machine",
                    note = "A field of a synced folder: the name all machines give it, wherever each keeps it."
                ),
                words!(
                    notes_sync_name_description = "Given alike on each machine; empty, the folder's own name",
                    note = "Under the Name on every machine field."
                ),
                Words::default(),
            ),
        ],
    )
    .record_action(
        words!(
            notes_sync_sync_now = "Sync Now",
            note = "A button on each synced folder: merges its notes with the other machines' now."
        ),
        SYNC,
    )
    .page(skwir_core::settings::page::NOTES)
    .section_of(ID, section());
    if place.is_some_and(|place| !place.trim().is_empty()) {
        spec.essential()
    } else {
        spec
    }
}

/// The steps a sync's plan ends with, given what the plugin holds when
/// read back from data.
fn register_steps(app: &App, held: &Held) {
    let plugin = held.clone();
    app.ops.register_with(ID, step::SETTLE, move |value| {
        let mut step: step::Settle = serde_json::from_value(value)?;
        step.held = Some(plugin.clone());
        Ok(Box::new(step))
    });
    let plugin = held.clone();
    app.ops.register_with(ID, step::UNSETTLE, move |value| {
        let mut step: step::Unsettle = serde_json::from_value(value)?;
        step.again.held = Some(plugin.clone());
        Ok(Box::new(step))
    });
    let plugin = held.clone();
    app.ops.register_with(ID, step::TELL, move |value| {
        let mut step: step::Tell = serde_json::from_value(value)?;
        step.held = Some(plugin.clone());
        Ok(Box::new(step))
    });
    let plugin = held.clone();
    app.ops.register_with(ID, carry::STEP, move |value| {
        let mut step: carry::Carry = serde_json::from_value(value)?;
        step.held = Some(plugin.clone());
        Ok(Box::new(step))
    });
    let plugin = held.clone();
    app.ops.register_with(ID, carry::CARRIED, move |value| {
        let mut step: carry::Carried = serde_json::from_value(value)?;
        step.again.held = Some(plugin.clone());
        Ok(Box::new(step))
    });
    let plugin = held.clone();
    app.ops.register_with(ID, tags::STEP, move |value| {
        let mut step: tags::Share = serde_json::from_value(value)?;
        step.held = Some(plugin.clone());
        Ok(Box::new(step))
    });
    let plugin = held.clone();
    app.ops.register_with(ID, tags::UNSHARE, move |value| {
        let mut step: tags::Unshare = serde_json::from_value(value)?;
        step.again.held = Some(plugin.clone());
        Ok(Box::new(step))
    });
    let plugin = held.clone();
    app.ops.register_with(ID, step::UNTELL, move |value| {
        let mut step: step::Untell = serde_json::from_value(value)?;
        step.again.held = Some(plugin.clone());
        Ok(Box::new(step))
    });
}

/// A sync's plan. Asked in a window, the folders are read on a thread of
/// their own while the window goes on, and the plan is proposed for
/// review once they are, or what stopped it said (a sync may change many
/// files, from another machine). Asked elsewhere, it is made where it is
/// asked and answered as a plan that asks for review.
fn planned(
    app: &App,
    held: &Held,
    lifetime: &CancelToken,
    folders: Vec<Of>,
) -> anyhow::Result<Outcome> {
    if scheduler::on_window_thread() || skwir_core::app::asking_pane().is_some() {
        let cancel = lifetime.child();
        let weak = app.weak();
        let held = held.clone();
        std::thread::Builder::new()
            .name("notes-sync".into())
            .spawn(move || {
                let Some(app) = weak.upgrade() else { return };
                let task = app.tasks.start(task_title(&folders), cancel.clone());
                let answer = made(&app, &held, &cancel, &folders);
                drop(task);
                if cancel.is_cancelled() {
                    return;
                }
                let made = match answer {
                    Ok(made) => made,
                    Err(error) => return app.notify(NotifyLevel::Error, Words::of_error(error)),
                };
                // A folder that could not be synced stops no other.
                let failed = !made.failed.is_empty();
                for error in made.failed {
                    app.notify(NotifyLevel::Error, Words::of_error(error));
                }
                match (made.plan, made.note) {
                    (Some(plan), _) => app.propose(plan.asking_review()),
                    (None, Some(note)) => app.notify(NotifyLevel::Info, note),
                    (None, None) if !failed => app.notify(NotifyLevel::Info, agree(&folders)),
                    (None, None) => {}
                }
            })?;
        return Ok(Outcome::Done);
    }
    let cancel =
        scheduler::job_token().map_or_else(|| lifetime.child(), |job| job.linked(lifetime));
    let made = made(app, held, &cancel, &folders)?;
    let mut failed = made.failed.into_iter();
    if let Some(plan) = made.plan {
        // What could be synced is, the rest said with it.
        let said = made.note.into_iter().chain(failed.map(Words::of_error));
        return Ok(Outcome::Plan(match said.reduce(one_after_the_other) {
            Some(note) => plan.with_note(note).asking_review(),
            None => plan.asking_review(),
        }));
    }
    if let Some(error) = failed.next() {
        return Err(error);
    }
    let said = made.note.unwrap_or_else(|| agree(&folders));
    Ok(Outcome::Value(serde_json::Value::String(said.english())))
}

/// What Activity calls a sync.
fn task_title(folders: &[Of]) -> Words {
    match folders {
        [one] => words!(
            notes_sync_task = "Sync the notes of { $folder }",
            folder = Name(one.name.clone()),
            note = "A task in Activity: a folder's notes merged with the other machines'. folder: its name."
        ),
        _ => words!(
            notes_sync_task_many = "Sync the notes of { $count } folders",
            count = folders.len(),
            note = "A task in Activity: several folders' notes merged with the other machines'."
        ),
    }
}

/// Said where nothing changes on either side.
fn agree(folders: &[Of]) -> Words {
    match folders {
        [one] => words!(
            notes_sync_agree =
                "The notes of { $folder } are the same here and on your other machines",
            folder = Name(one.name.clone()),
            note = "Said after a sync that found nothing to change, here or elsewhere. folder: its name."
        ),
        _ => words!(
            notes_sync_agree_many =
                "The notes of { $count } folders are the same here and on your other machines",
            count = folders.len(),
            note = "Said after a sync of several folders that found nothing to change."
        ),
    }
}

/// How long a sync asked for waits for one made by itself of the folder.
const TURN: std::time::Duration = std::time::Duration::from_secs(30);

/// What a sync of some folders found.
struct Made {
    /// `None` where nothing changes on either side (a base kept anew all
    /// the same).
    plan: Option<Plan>,
    /// What its review says, or what is said where nothing changes.
    note: Option<Words>,
    /// Why some folders are not in it.
    failed: Vec<anyhow::Error>,
}

/// The plan of a sync of `folders`.
///
/// # Errors
/// A sync stopped.
fn made(app: &App, held: &Held, cancel: &CancelToken, folders: &[Of]) -> anyhow::Result<Made> {
    let mut steps: Vec<Box<dyn Operation>> = Vec::new();
    let mut left = Left::default();
    let mut failed = Vec::new();
    // What the other machines wrote, brought here first; not brought, what
    // is here already is synced all the same. Never for an agent nor a
    // script, to whom making a plan runs nothing: its step, once accepted,
    // does.
    let brings = !skwir_core::permissions::from_elsewhere();
    if let Some(of) = folders.first().filter(|_| brings)
        && let Err(error) = carry::run(app, &of.place, cancel)
    {
        failed.push(error);
    }
    let not_brought = (!brings && carry::line(app).is_some()).then(|| {
        words!(
            notes_sync_not_brought = "Your command was not run first: what the other machines changed since it last ran comes with a later sync.",
            note = "Under a sync's title in its review, when an agent or a script asked for it: the command the user set to carry the sync folder (git, rclone) runs only once the plan is accepted."
        )
    });
    let mut synced = 0;
    for of in folders {
        let _turn = turn::Turn::wait(&turn::folder(of), TURN, Some(cancel));
        let ask = Ask {
            by_itself: false,
            reading: Asked::Whole,
            walked: &std::cell::Cell::new(false),
        };
        let found = sync::one(app, held, cancel, of, &ask);
        anyhow::ensure!(!cancel.is_cancelled(), walk::cancelled());
        match found {
            Ok(found) => {
                synced += 1;
                steps.extend(found.steps);
                left.decided += found.left.decided;
                left.unnamed += found.left.unnamed;
                left.unread += found.left.unread;
                left.wrong.extend(found.left.wrong);
            }
            Err(error) => failed.push(error),
        }
    }
    // What was chosen for tags goes with the notes, where some were synced.
    if synced > 0
        && let Some(of) = folders.first()
    {
        match tags::one(app, held, &of.place, &of.machine, false) {
            Ok(share) => steps.extend(share.map(|share| Box::new(share) as Box<dyn Operation>)),
            Err(error) => failed.push(error),
        }
    }
    let note = said(&left).into_iter().chain(not_brought);
    let note = note.reduce(one_after_the_other);
    if steps.is_empty() {
        return Ok(Made {
            plan: None,
            note,
            failed,
        });
    }
    if carry::line(app).is_some()
        && let Some(of) = folders.first()
    {
        steps.push(Box::new(carry::Carry {
            place: of.place.clone(),
            held: Some(held.clone()),
        }));
    }
    let title = match folders {
        [one] => title(&one.name),
        _ => words!(
            notes_sync_title_many = "sync the notes of { $count } folders",
            count = synced,
            note = "A plan's title: several folders' notes merged with the other machines'. Begins in lower case."
        ),
    };
    let mut plan = Plan::with_steps(title, steps);
    if let Some(note) = note.clone() {
        plan = plan.with_note(note);
    }
    Ok(Made {
        plan: Some(plan),
        note,
        failed,
    })
}

/// The title of the plan syncing the folder named `name`.
fn title(name: &str) -> Words {
    words!(
        notes_sync_title = "sync the notes of { $folder }",
        folder = Name(name.to_owned()),
        note = "A plan's title: a folder's notes merged with the other machines'. Begins in lower case. folder: its name."
    )
}

/// What the review says under a sync's title: the files whose rating or
/// comment was changed on two machines, the later kept; the names a notes
/// file cannot hold; the files whose notes were not read; the machines
/// whose files were not.
fn said(left: &Left) -> Option<Words> {
    let decided = (left.decided > 0).then(|| {
        words!(
            notes_sync_decided = "{ $count ->
                [one] One file's rating or comment was changed here and on another machine: the latest change is kept.
               *[other] { $count } files' ratings or comments were changed here and on another machine: the latest changes are kept.
            }",
            count = left.decided,
            note = "Under a sync's title in its review."
        )
    });
    let unnamed = (left.unnamed > 0).then(|| {
        words!(
            notes_sync_unnamed = "{ $count ->
                [one] One name is not UTF-8 text: a notes file cannot hold its notes.
               *[other] { $count } names are not UTF-8 text: a notes file cannot hold their notes.
            }",
            count = left.unnamed,
            note = "Under a sync's title in its review."
        )
    });
    let unread = (left.unread > 0).then(|| {
        words!(
            notes_sync_unread = "{ $count ->
                [one] One file's notes could not be read: they are left as they are.
               *[other] { $count } files' notes could not be read: they are left as they are.
            }",
            count = left.unread,
            note = "Under a sync's title in its review: files left out of it, here and in the notes file."
        )
    });
    [decided, unnamed, unread]
        .into_iter()
        .flatten()
        .chain(left.wrong.iter().cloned())
        .reduce(one_after_the_other)
}

fn one_after_the_other(first: Words, second: Words) -> Words {
    words!(
        notes_sync_note_two = "{ $first } { $second }",
        first = first,
        second = second,
        note = "Two sentences of what the review says of a sync, one after the other: each is a whole sentence of its own."
    )
}
