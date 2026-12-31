//! skwir plugin: notes sync (ADR-181). A folder's notes (tags, rating,
//! comment) kept in a notes file where the user chooses: a synced folder,
//! a server's folder the `remote` plugin mounts, a git work tree. A sync
//! merges, a file at a time, what the files hold here with what the notes
//! file holds, each note counted by its changes, against what this machine
//! last knew of both (the base, in Skwir's cache), and is a plan: the files here whose notes
//! change, then the notes file, reviewed before it applies, undone as one.
//! Skwir speaks no protocol of a server's and holds no credential: how the
//! file reaches other machines is the user's tool's. Nothing is read until
//! a sync is asked.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Outcome, Topic};
use skwir_core::notes::{Over, SetNotes};
use skwir_core::op::{EntryRef, Operation, Plan, Tenses};
use skwir_core::os_path::as_compared;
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
    let typed = Path::new(typed.trim());
    let path = match (typed.strip_prefix("~"), skwir_core::os_path::home()) {
        (Ok(rest), Some(home)) if rest.as_os_str().is_empty() => home,
        (Ok(rest), Some(home)) => home.join(rest),
        _ => typed.to_owned(),
    };
    path.is_absolute().then_some(path)
}

/// Two folders' notes in one file would be taken for one folder's: a file
/// of either found in the other by its path.
///
/// # Errors
/// Where one of `folders` names a notes file that another of `listed` does.
fn one_file_each(folders: &[Synced], listed: &[Synced]) -> anyhow::Result<()> {
    let mut named: HashMap<_, usize> = HashMap::new();
    for synced in listed {
        *named.entry(as_compared(&synced.file)).or_default() += 1;
    }
    for synced in folders {
        anyhow::ensure!(
            named.get(&as_compared(&synced.file)).is_none_or(|n| *n < 2),
            words!(
                notes_sync_file_shared = "{ $file } is the notes file of several folders: give each its own, in Settings › Tags and notes",
                file = synced.file.as_path(),
                note = "An error: a sync of a folder whose notes file another folder of the list names too. file: its path."
            )
        );
    }
    Ok(())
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
                    notes_sync_command_description = "Merge the notes of a folder listed in notes-sync.folders (by its `id`, or every one) with its notes file, each note's changes counted, against this machine's last sync: a plan setting the notes of the files here that change, then writing the notes file",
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
                    one_file_each(&folders, &every)?;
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
    let made = made(app, &cancel, &folders)?;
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

/// What a sync of one folder found.
#[derive(Default)]
struct Found {
    steps: Vec<Box<dyn Operation>>,
    left: Left,
}

/// What a sync decided or left, for its review to say.
#[derive(Default)]
struct Left {
    decided_here: usize,
    unnamed: usize,
    unread: usize,
}

/// The plan of a sync of `folders`.
///
/// # Errors
/// A sync stopped.
fn made(app: &App, cancel: &CancelToken, folders: &[Synced]) -> anyhow::Result<Made> {
    let mut steps: Vec<Box<dyn Operation>> = Vec::new();
    let mut left = Left::default();
    let mut failed = Vec::new();
    for synced in folders {
        let found = one(app, cancel, synced);
        anyhow::ensure!(!cancel.is_cancelled(), walk::cancelled());
        match found {
            Ok(found) => {
                steps.extend(found.steps);
                left.decided_here += found.left.decided_here;
                left.unnamed += found.left.unnamed;
                left.unread += found.left.unread;
            }
            Err(error) => failed.push(error),
        }
    }
    let note = said(&left);
    if steps.is_empty() {
        return Ok(Made {
            plan: None,
            note,
            failed,
        });
    }
    let title = match folders {
        [one] => words!(
            notes_sync_title = "sync the notes of { $folder }",
            folder = Name::of(&one.folder),
            note = "A plan's title: a folder's notes merged with its notes file. Begins in lower case. folder: its name."
        ),
        _ => words!(
            notes_sync_title_many = "sync the notes of { $count } folders",
            count = folders.len() - failed.len(),
            note = "A plan's title: several folders' notes merged with their notes files. Begins in lower case."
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

/// What the review says under a sync's title: the files whose rating or
/// comment both sides changed, this machine's kept; the names a notes
/// file cannot hold; the files whose notes were not read.
fn said(left: &Left) -> Option<Words> {
    let decided = (left.decided_here > 0).then(|| {
        words!(
            notes_sync_decided_here = "{ $count ->
                [one] One file's rating or comment was changed here and on another machine: this machine's is kept.
               *[other] { $count } files' ratings or comments were changed here and on another machine: this machine's are kept.
            }",
            count = left.decided_here,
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

/// The notes file `file`, read and parsed, and its bytes' hash; `None` for
/// no file.
///
/// # Errors
/// One that cannot be read, or is a later version's.
fn read(file: &Path) -> anyhow::Result<Option<(file::NotesFile, String)>> {
    let bytes = step::bytes_of(file).map_err(|error| {
        anyhow::Error::from(words!(
            notes_sync_file_unread = "{ $file } could not be read: { $error }",
            file = file,
            error = error.to_string(),
            note = "An error: a folder's notes file could not be read. file: its path; error: what the system said."
        ))
    })?;
    let Some(bytes) = bytes else {
        return Ok(None);
    };
    let there = file::parse(&bytes).map_err(|reason| {
        anyhow::Error::from(words!(
            notes_sync_file_wrong = "{ $file }: { $reason }",
            file = file,
            reason = reason,
            note = "An error: a folder's notes file could not be read. file: its path; reason: what is wrong with it."
        ))
    })?;
    anyhow::ensure!(
        there.version <= file::VERSION,
        words!(
            notes_sync_later =
                "{ $file } was written by a later version of Skwir: update Skwir to sync it",
            file = file,
            note = "An error: a notes file of a later format. file: its path."
        )
    );
    Ok(Some((there, step::hash(&bytes))))
}

/// Merge one folder with its notes file.
///
/// # Errors
/// A notes file that cannot be read (or is a later version's), one gone
/// after a sync, a folder that cannot be read, or a sync stopped.
fn one(app: &App, cancel: &CancelToken, synced: &Synced) -> anyhow::Result<Found> {
    let slot = app.cache.namespace(ID);
    let base_at = step::BaseAt {
        slot: &slot,
        id: &synced.id,
        file: &synced.file,
        folder: &synced.folder,
    };
    let base = base_at.get();
    let read = read(&synced.file)?;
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
    let (there, read) = read.unzip();
    let there = there.unwrap_or_default();
    let policy = app.notes.policy();
    let here = walk::here(app, &synced.folder, &policy, cancel)?;
    let known_before = base.unwrap_or_default();
    let mut base = known_before.clone();
    let mut merged = there.clone();
    // A file not here is left as the notes file has it (ADR-181, 7), or as
    // this machine last knew it, where the notes file says less.
    for (key, line) in &base.notes.lines {
        if !here.files.contains_key(key) {
            merged
                .lines
                .entry(key.clone())
                .or_default()
                .take(line.clone());
        }
    }
    let never = file::Line::default();
    let mut present = BTreeMap::new();
    let mut changed: Vec<step::Changed> = Vec::new();
    let mut steps: Vec<Box<dyn Operation>> = Vec::new();
    let mut decided_here = 0;
    let mut unread = here.unread;
    for (key, found) in &here.files {
        let told = there.lines.get(key);
        let before = base.notes.lines.get(key).unwrap_or(&never);
        let offered = base.offered.get(key).into_iter().flatten();
        let known = offered.fold(before.clone(), |known, offered| {
            merge::given(&known, offered, &found.notes)
        });
        if known.is_empty() && told.is_none() && found.notes.is_empty() {
            continue;
        }
        // Before a note missing here is taken for one removed, and told so
        // to every machine: could all be read, and is it the same file,
        // read from the same places?
        let mut whole = found.notes.clone();
        if merge::lacks(&found.notes, before) || merge::lacks(&found.notes, &known) {
            // Read again once all can be read: what was half written as the
            // folder was read says more now.
            let said = app.notes.all_said(&found.path, &policy)
                && merge::same(
                    &walk::values_of(&app.notes.read_path(&found.path, &policy)),
                    &found.notes,
                );
            if !said {
                unread += 1;
                merged
                    .lines
                    .entry(key.clone())
                    .or_default()
                    .take(before.clone());
                continue;
            }
            if base.seen.get(key) != Some(&found.seen) {
                whole = merge::with_lost(&found.notes, &known);
            }
        }
        let result = merge::merge(&known, &whole, told.unwrap_or(&never));
        if known != *before {
            base.know(key, known, &found.notes, &found.seen);
        }
        decided_here += usize::from(result.decided_here);
        let values = result.line.values();
        if merge::same(&found.notes, &values) {
            present.insert(key.clone(), found.seen.clone());
        } else if let Some(entry) = EntryRef::from_path(&found.path) {
            steps.push(Box::new(edit(app, entry, &policy, &found.notes, &values)));
            changed.push(step::Changed {
                key: key.clone(),
                path: found.path.clone(),
            });
            if let Some(told) = told {
                base.offer(key, told);
            }
        } else {
            // Gone since the walk.
            continue;
        }
        merged.lines.insert(key.clone(), result.line);
    }
    merged.lines.retain(|_, line| !line.is_empty());
    let left = Left {
        decided_here,
        unnamed: here.unnamed,
        unread,
    };
    if steps.is_empty() && read.is_some() && merged == there {
        // Both sides agree: what they hold is the base now.
        for (key, seen) in &present {
            if let Some(found) = here.files.get(key) {
                base.learn(&merged, key, &found.notes, seen);
            }
        }
        // An empty one is kept too: it says the two agreed before.
        if base != known_before || base == step::Base::default() {
            base_at.keep(&base);
        }
        return Ok(Found { steps, left });
    }
    if base != known_before {
        base_at.keep(&base);
    }
    steps.push(Box::new(step::WriteNotes {
        id: synced.id.clone(),
        file: synced.file.clone(),
        folder: synced.folder.clone(),
        text: file::write(&merged),
        read,
        present,
        changed,
        policy,
        held: Some(step::Held {
            notes: Arc::clone(&app.notes),
            slot,
        }),
    }));
    Ok(Found { steps, left })
}

/// The step giving `entry` the notes `to`, of which it holds `from`: those
/// that change alone.
fn edit(
    app: &App,
    entry: EntryRef,
    policy: &skwir_core::notes::Policy,
    from: &file::Values,
    to: &file::Values,
) -> SetNotes {
    let path = entry.path.clone();
    let name = || Name::of(&path);
    let tags = file::Values {
        rating: from.rating,
        comment: from.comment.clone(),
        ..to.clone()
    };
    let tags = !merge::same(from, &tags);
    let (rating, comment) = (from.rating != to.rating, from.comment != to.comment);
    let mut step = SetNotes::new(Arc::clone(&app.notes), entry, policy.clone()).over(Over {
        tags: from.tags.clone(),
        rating: from.rating,
        comment: from.comment.clone(),
    });
    if tags {
        step = step.tags(to.tags.clone());
    }
    if rating {
        step = step.rating(to.rating);
    }
    if comment {
        step = step.comment(to.comment.clone());
    }
    // One note alone, the step says what it becomes; a tag taken off, that
    // it is.
    let off: Vec<Name> = (from.tags.iter())
        .filter(|tag| !to.has(&file::folded(tag)))
        .map(|tag| Name(tag.clone()))
        .collect();
    if usize::from(tags) + usize::from(rating) + usize::from(comment) > 1 {
        step = step.saying_tenses(Tenses {
            will: words!(
                notes_sync_set_will = "set the notes of { $name } as synced",
                name = name(),
                note = "A step of a sync: a file is given the notes the merge made: two or three of its tags, rating and comment change. Begins in lower case."
            ),
            did: words!(
                notes_sync_set_did = "set the notes of { $name } as synced",
                name = name(),
                note = "What a step of a sync did, said once its plan ran (the past of notes_sync_set_will). Begins in lower case."
            ),
            already: Some(words!(
                notes_sync_set_already = "{ $name } already had the notes synced",
                name = name(),
                note = "A step of a sync found done already."
            )),
        });
    } else if !off.is_empty() {
        let on: Vec<Name> = (to.tags.iter())
            .filter(|tag| !from.has(&file::folded(tag)))
            .map(|tag| Name(tag.clone()))
            .collect();
        step = step.saying_tenses(retagged(&name, &on, &off));
    }
    step
}

/// What a step taking the tags `off` a file, and giving it those `on`,
/// says.
fn retagged(name: &dyn Fn() -> Name, on: &[Name], off: &[Name]) -> Tenses {
    let list = |tags: &[Name]| words::List::and(tags.iter().map(|tag| Name(tag.0.clone())));
    if on.is_empty() {
        return Tenses {
            will: words!(
                notes_sync_untag_will = "take { $tags } off { $name }",
                tags = list(off),
                name = name(),
                note = "A step of a sync: a file loses tags, removed on another machine. tags: their names, as a list. Begins in lower case."
            ),
            did: words!(
                notes_sync_untag_did = "took { $tags } off { $name }",
                tags = list(off),
                name = name(),
                note = "What a step of a sync did, said once its plan ran. Begins in lower case."
            ),
            already: None,
        };
    }
    Tenses {
        will: words!(
            notes_sync_retag_will = "tag { $name } { $tags }, and take { $gone } off it",
            name = name(),
            tags = list(on),
            gone = list(off),
            note = "A step of a sync: a file is given tags and loses others, as on another machine. tags, gone: their names, as lists. Begins in lower case."
        ),
        did: words!(
            notes_sync_retag_did = "tagged { $name } { $tags }, and took { $gone } off it",
            name = name(),
            tags = list(on),
            gone = list(off),
            note = "What a step of a sync did, said once its plan ran. Begins in lower case."
        ),
        already: None,
    }
}
