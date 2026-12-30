//! skwir plugin: notes sync (ADR-181). A folder's notes (tags, rating,
//! comment) kept in a notes file where the user chooses: a synced folder,
//! a server's folder the `remote` plugin mounts, a git work tree. A sync
//! merges three ways, a file at a time, what the files hold here, what the
//! notes file holds and what both held at this machine's last sync (the
//! base, in Skwir's cache), and is a plan: the files here whose notes
//! change, then the notes file, reviewed before it applies, undone as one.
//! Skwir speaks no protocol of a server's and holds no credential: how the
//! file reaches other machines is the user's tool's. Nothing is read until
//! a sync is asked.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Outcome, Topic};
use skwir_core::op::{EntryRef, Operation, Plan};
use skwir_core::plugin::{Group, Plugin};
use skwir_core::scheduler;
use skwir_core::settings::{RecordField, SettingSpec};
use skwir_core::words;
use skwir_core::words::{Name, Words};

mod file;
mod merge;
mod step;
mod walk;

#[cfg(test)]
mod tests;

const ID: &str = "notes-sync";
/// The folders whose notes are kept in a notes file, and where.
pub const FOLDERS: &str = "notes-sync.folders";
const SYNC: &str = "notes-sync.sync";

#[derive(Default)]
pub struct NotesSyncPlugin {
    lifetime: Mutex<Option<CancelToken>>,
}

/// A folder and its notes file, as the settings list them.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Synced {
    id: String,
    folder: PathBuf,
    file: PathBuf,
}

/// A path as typed in the settings, a leading `~` written as the home
/// folder; `None` where it is not absolute.
fn from_typed(typed: &str) -> Option<PathBuf> {
    let typed = typed.trim();
    let path = match (typed.strip_prefix('~'), skwir_core::os_path::home()) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(typed),
    };
    path.is_absolute().then_some(path)
}

/// The folders the settings list, those with both paths written.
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
            Some(Synced {
                id: text(record, "id").unwrap_or_default(),
                folder: from_typed(&text(record, "folder")?)?,
                file: from_typed(&text(record, "file")?)?,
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
            note = "A plugin's name in Settings: a folder's tags, ratings and comments kept in a file that another machine reads too."
        )
    }
    fn description(&self) -> Words {
        words!(
            notes_sync_plugin_description = "A folder's tags, ratings and comments kept in a notes file where you choose (a synced folder, a server's folder, a git copy), merged with the files' own when you sync",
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
            SettingSpec::records(
                FOLDERS,
                words!(
                    notes_sync_folders = "Notes kept in a file",
                    note = "A list's title on the Tags and notes page: folders whose notes are kept in a notes file too."
                ),
                (
                    words!(
                        notes_sync_folders_description = "Each folder's tags, ratings and comments, kept in a notes file where your other machines reach it too.",
                        note = "The description of the list of folders whose notes are kept in a notes file."
                    ),
                    words!(
                        notes_sync_folders_more = "Keep it in a folder a sync tool shares, a server's folder or a git copy. Sync merges it with the files' own notes, here and on each machine.",
                        note = "Under the description of the list of folders whose notes are kept in a notes file, shown when asked."
                    ),
                ),
                words!(
                    notes_sync_add = "Add Folder",
                    note = "The button adding a folder to the list of those whose notes are kept in a notes file."
                ),
                vec![
                    RecordField::text(
                        "folder",
                        words!(
                            notes_sync_folder = "Folder",
                            note = "A field of a folder whose notes are kept in a notes file: the folder."
                        ),
                        words!(
                            notes_sync_folder_description = "The folder whose files' notes are kept, everything below it included",
                            note = "Under the Folder field."
                        ),
                        Words::as_written("~/Pictures"),
                    )
                    .required(),
                    RecordField::text(
                        "file",
                        words!(
                            notes_sync_file = "Notes file",
                            note = "A field of a folder whose notes are kept in a notes file: the file."
                        ),
                        words!(
                            notes_sync_file_description = "Where its notes are kept, made at the first sync: in a folder your other machines reach",
                            note = "Under the Notes file field."
                        ),
                        Words::as_written("~/Sync/pictures.skwir-notes.jsonl"),
                    )
                    .required(),
                ],
            )
            .record_action(
                words!(
                    notes_sync_sync_now = "Sync Now",
                    note = "A button on each folder whose notes are kept in a notes file: merges them now."
                ),
                SYNC,
            )
            .page(skwir_core::settings::page::NOTES),
        );
        register_steps(app);
        let held = lifetime.clone();
        app.commands
            .register::<SyncArgs, _>(
                ID,
                Topic::Notes,
                SYNC,
                words!(notes_sync_command = "Sync notes"),
                words!(
                    notes_sync_command_description = "Merge the notes of a folder listed in notes-sync.folders (by its `id`, or every one) with its notes file, three ways against this machine's last sync: a plan setting the notes of the files here that change, then writing the notes file",
                    note = "Read by agents and in F1's list of actions. notes-sync.folders and id are written as is."
                ),
                move |args, app| {
                    let mut folders = listed(app);
                    if let Some(id) = &args.id {
                        folders.retain(|f| &f.id == id);
                        anyhow::ensure!(
                            !folders.is_empty(),
                            words!(
                                notes_sync_no_folder = "No folder { $id } has its notes in a notes file",
                                id = id.clone(),
                                note = "An error: a sync was asked of a folder the list does not hold. id: the id it was given."
                            )
                        );
                    }
                    anyhow::ensure!(
                        !folders.is_empty(),
                        words!(
                            notes_sync_none = "No folder has its notes kept in a notes file: add one in Settings › Tags and notes",
                            note = "An error: a sync was asked while the list of folders is empty."
                        )
                    );
                    planned(app, &held, folders)
                },
            )
            .plans();
    }
    fn on_disable(&self, _app: &App) {
        if let Some(lifetime) = self.lifetime.lock().take() {
            lifetime.cancel();
        }
    }
}

/// The steps a sync's plan ends with, given what the plugin holds when
/// read back from data.
fn register_steps(app: &App) {
    let held = step::Held {
        notes: Arc::clone(&app.notes),
        slot: app.cache.namespace(ID),
    };
    let write = held.clone();
    app.ops.register_with(ID, step::WRITE, move |value| {
        let mut step: step::WriteNotes = serde_json::from_value(value)?;
        step.held = Some(write.clone());
        Ok(Box::new(step))
    });
    app.ops.register_with(ID, step::PUT_BACK, move |value| {
        let mut step: step::PutBack = serde_json::from_value(value)?;
        step.again.held = Some(held.clone());
        Ok(Box::new(step))
    });
}

/// A sync's plan. Asked in a window, the folders are read on a thread of
/// their own while the window goes on, and the plan is proposed for
/// review once they are, or what stopped it said (a sync may change many
/// files, from another machine). Asked elsewhere, it is made where it is
/// asked and answered as a plan that asks for review.
fn planned(app: &App, lifetime: &CancelToken, folders: Vec<Synced>) -> anyhow::Result<Outcome> {
    if scheduler::on_window_thread() || skwir_core::app::asking_pane().is_some() {
        let cancel = lifetime.child();
        let weak = app.weak();
        std::thread::Builder::new()
            .name("notes-sync".into())
            .spawn(move || {
                let Some(app) = weak.upgrade() else { return };
                let task = app.tasks.start(task_title(&folders), cancel.clone());
                let answer = made(&app, &cancel, &folders);
                drop(task);
                if cancel.is_cancelled() {
                    return;
                }
                match answer {
                    Ok(Some(plan)) => app.propose(plan.asking_review()),
                    Ok(None) => app.notify(NotifyLevel::Info, agree(&folders)),
                    Err(error) => app.notify(NotifyLevel::Error, Words::of_error(error)),
                }
            })?;
        return Ok(Outcome::Done);
    }
    let cancel =
        scheduler::job_token().map_or_else(|| lifetime.child(), |job| job.linked(lifetime));
    match made(app, &cancel, &folders)? {
        Some(plan) => Ok(Outcome::Plan(plan.asking_review())),
        None => Ok(Outcome::Value(serde_json::Value::String(
            agree(&folders).english(),
        ))),
    }
}

/// What Activity calls a sync.
fn task_title(folders: &[Synced]) -> Words {
    match folders {
        [one] => words!(
            notes_sync_task = "Sync the notes of { $folder }",
            folder = Name::of(&one.folder),
            note = "A task in Activity: a folder's notes merged with its notes file. folder: its name."
        ),
        _ => words!(
            notes_sync_task_many = "Sync the notes of { $count } folders",
            count = folders.len(),
            note = "A task in Activity: several folders' notes merged with their notes files."
        ),
    }
}

/// Said where nothing changes on either side.
fn agree(folders: &[Synced]) -> Words {
    match folders {
        [one] => words!(
            notes_sync_agree = "The notes of { $folder } and its notes file agree",
            folder = Name::of(&one.folder),
            note = "Said after a sync that found nothing to change, here or in the notes file. folder: its name."
        ),
        _ => words!(
            notes_sync_agree_many = "The notes of { $count } folders and their notes files agree",
            count = folders.len(),
            note = "Said after a sync of several folders that found nothing to change."
        ),
    }
}

/// What a sync of one folder found.
struct Found {
    steps: Vec<Box<dyn Operation>>,
    decided_here: usize,
    unnamed: usize,
}

/// The plan of a sync of `folders`, `None` where nothing changes on
/// either side (a base kept anew all the same).
///
/// # Errors
/// A notes file that cannot be read, a folder that cannot, or a sync
/// stopped.
fn made(app: &App, cancel: &CancelToken, folders: &[Synced]) -> anyhow::Result<Option<Plan>> {
    let mut steps: Vec<Box<dyn Operation>> = Vec::new();
    let (mut decided_here, mut unnamed) = (0, 0);
    for synced in folders {
        let found = one(app, cancel, synced)?;
        steps.extend(found.steps);
        decided_here += found.decided_here;
        unnamed += found.unnamed;
    }
    if steps.is_empty() {
        return Ok(None);
    }
    let title = match folders {
        [one] => words!(
            notes_sync_title = "sync the notes of { $folder }",
            folder = Name::of(&one.folder),
            note = "A plan's title: a folder's notes merged with its notes file. Begins in lower case. folder: its name."
        ),
        _ => words!(
            notes_sync_title_many = "sync the notes of { $count } folders",
            count = folders.len(),
            note = "A plan's title: several folders' notes merged with their notes files. Begins in lower case."
        ),
    };
    let mut plan = Plan::with_steps(title, steps);
    if let Some(note) = said(decided_here, unnamed) {
        plan = plan.with_note(note);
    }
    Ok(Some(plan))
}

/// What the review says under a sync's title: the files whose rating or
/// comment both sides changed, this machine's kept; the names a notes
/// file cannot hold.
fn said(decided_here: usize, unnamed: usize) -> Option<Words> {
    match (decided_here, unnamed) {
        (0, 0) => None,
        (decided, 0) => Some(words!(
            notes_sync_decided_here = "{ $count ->
                [one] One file's rating or comment was changed here and on another machine: this machine's is kept.
               *[other] { $count } files' ratings or comments were changed here and on another machine: this machine's are kept.
            }",
            count = decided,
            note = "Under a sync's title in its review."
        )),
        (0, names) => Some(words!(
            notes_sync_unnamed = "{ $count ->
                [one] One name is not UTF-8 text: a notes file cannot hold its notes.
               *[other] { $count } names are not UTF-8 text: a notes file cannot hold their notes.
            }",
            count = names,
            note = "Under a sync's title in its review."
        )),
        (decided, names) => Some(words!(
            notes_sync_decided_and_unnamed = "Files whose rating or comment was changed here and on another machine: { $decided }, this machine's kept. Names that are not UTF-8 text, whose notes a notes file cannot hold: { $names }.",
            decided = decided,
            names = names,
            note = "Under a sync's title in its review. decided, names: counts."
        )),
    }
}

/// Merge one folder with its notes file.
///
/// # Errors
/// A notes file that cannot be read (or is a later version's), one gone
/// after a sync, a folder that cannot be read, or a sync stopped.
fn one(app: &App, cancel: &CancelToken, synced: &Synced) -> anyhow::Result<Found> {
    let slot = app.cache.namespace(ID);
    let base = step::base(&slot, &synced.file, &synced.folder);
    let read = step::bytes_of(&synced.file).map_err(|error| {
        anyhow::Error::from(words!(
            notes_sync_file_unread = "{ $file } could not be read: { $error }",
            file = synced.file.as_path(),
            error = error.to_string(),
            note = "An error: a folder's notes file could not be read. file: its path; error: what the system said."
        ))
    })?;
    // Synced before and not there now: a server not mounted, a drive not
    // plugged in, rather than a file to start anew.
    anyhow::ensure!(
        read.is_some() || base.is_none(),
        words!(
            notes_sync_file_gone = "{ $file } is not there, though this folder was synced with it: connect its server or plug in its drive. To start it anew, take the folder off the list and add it again.",
            file = synced.file.as_path(),
            note =
                "An error: a sync found no notes file where one was synced before. file: its path."
        )
    );
    let there = match &read {
        None => file::NotesFile::default(),
        Some(bytes) => file::parse(bytes).map_err(|reason| {
            anyhow::Error::from(words!(
                notes_sync_file_wrong = "{ $file }: { $reason }",
                file = synced.file.as_path(),
                reason = reason,
                note = "An error: a folder's notes file could not be read. file: its path; reason: what is wrong with it."
            ))
        })?,
    };
    anyhow::ensure!(
        there.version <= file::VERSION,
        words!(
            notes_sync_later =
                "{ $file } was written by a later version of Skwir: update Skwir to sync it",
            file = synced.file.as_path(),
            note = "An error: a notes file of a later format. file: its path."
        )
    );
    let policy = app.notes.policy();
    let here = walk::here(app, &synced.folder, &policy, cancel)?;
    let paths = here.paths;
    // What any side knows of a file here.
    let mut keys: BTreeSet<&String> = here.notes.keys().collect();
    keys.extend(there.lines.keys());
    if let Some(base) = &base {
        keys.extend(base.lines.keys());
    }
    let mut merged = there.clone();
    let mut present: Vec<String> = Vec::new();
    let mut changed: Vec<step::Changed> = Vec::new();
    let mut steps: Vec<Box<dyn Operation>> = Vec::new();
    let mut decided_here = 0;
    for key in keys {
        // A file not here is left as the notes file has it (ADR-181, 7).
        let Some(path) = paths.get(key) else {
            continue;
        };
        let base_line = match &base {
            None => merge::Base::Unknown,
            Some(base) => merge::Base::Known(base.lines.get(key)),
        };
        let mine = here.notes.get(key);
        let result = merge::merge(base_line, mine, there.lines.get(key));
        decided_here += usize::from(result.decided_here);
        if !merge::same(mine, Some(&result.line)) {
            let Some(entry) = EntryRef::from_path(path) else {
                continue;
            };
            let line = &result.line;
            steps.push(Box::new(
                app.notes
                    .edit(entry)
                    .tags(line.tags.clone())
                    .rating(line.rating)
                    .comment(line.comment.clone()),
            ));
            changed.push(step::Changed {
                key: key.clone(),
                path: path.clone(),
            });
        }
        if result.line.is_empty() && result.line.rest.is_empty() {
            merged.lines.remove(key);
        } else {
            merged.lines.insert(key.clone(), result.line);
        }
        present.push(key.clone());
    }
    merged.version = file::VERSION;
    let text = file::write(&merged);
    let unchanged = read.as_deref() == Some(text.as_bytes());
    if steps.is_empty() && unchanged {
        // Both sides agree: what they hold is the base now.
        let moved = step::moved_base(base, &merged, &present, &HashMap::new());
        step::keep_base(&slot, &synced.file, &synced.folder, &moved);
        return Ok(Found {
            steps,
            decided_here,
            unnamed: here.unnamed,
        });
    }
    steps.push(Box::new(step::WriteNotes {
        file: synced.file.clone(),
        folder: synced.folder.clone(),
        text,
        read: read.as_deref().map(step::hash),
        present,
        changed,
        policy,
        held: Some(step::Held {
            notes: Arc::clone(&app.notes),
            slot,
        }),
    }));
    Ok(Found {
        steps,
        decided_here,
        unnamed: here.unnamed,
    })
}
