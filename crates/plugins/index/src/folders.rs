//! The Index page's list of the folders indexed (ADR-092, the user's view
//! in `docs/indexing-and-ai.md`): each folder with what its index says
//! now (checked when, as of when, being read, waiting and why, the files
//! read and not), the user's own folders until the user adds or takes one
//! out, the drives answered yes beside them. Kept as the setting
//! `index.roots` (empty: the user's own folders), changed only by the
//! list's commands.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::App;
use skwir_core::command::{Outcome, Topic};
use skwir_core::coverage::{Proof, Why};
use skwir_core::harvest::{Paused, Status};
use skwir_core::os_path::PathArg;
use skwir_core::settings::{RecordField, RecordSource, SettingSpec, page, section};
use skwir_core::words;
use skwir_core::words::{Moment, Shape, Words};

use crate::ID;
use crate::run::{ROOTS, roots};

/// The list's key: never saved, the records the plugin's own.
const LIST: &str = "index.folders";

/// The list's source, told when what it answers changes.
pub(crate) struct Folders {
    pub(crate) source: RecordSource,
}

impl Default for Folders {
    fn default() -> Self {
        Folders {
            source: RecordSource::new(
                "index.folders_list",
                "index.folders_add",
                "",
                "index.folders_remove",
            )
            .adding_folders(),
        }
    }
}

/// A row's id: its path, hashed (an id is no path a command could be fed).
fn id_of(path: &Path) -> String {
    blake3::hash(path.as_os_str().as_encoded_bytes()).to_hex()[..16].to_owned()
}

/// What a row says under its name: where it is, and what its index says.
fn state(path: &Path, status: &Status) -> Words {
    let folder = &skwir_core::os_path::from_home(path);
    let when = |at: std::time::SystemTime| Moment {
        at: at
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX)),
        shape: Shape::DateTime,
    };
    if status.running {
        if let Some(paused) = status.paused {
            return words!(
                index_folder_waits = "{ $folder } · waits: { $why }",
                folder = folder,
                why = why(paused),
                note = "Under a folder's name in the list of folders indexed, while its files are not read for a while. why: what it waits for (you use the window)."
            );
        }
        return words!(
            index_folder_reading = "{ $folder } · being read, { $read ->
                [one] { $read } file so far
               *[other] { $read } files so far
            }",
            folder = folder,
            read = status.read,
            note = "Under a folder's name in the list of folders indexed, while its files are read. read: how many were read."
        );
    }
    if status.full {
        return words!(
            index_folder_full = "{ $folder } · stopped learning, the index is full: { $read ->
                [one] { $read } file read
               *[other] { $read } files read
            }, { $unread } not",
            folder = folder,
            read = status.read,
            unread = status.unread,
            note = "Under a folder's name in the list of folders indexed, when the index of contents reached its room (a setting on the same page) and reads no more files; read: files read; unread: files not read."
        );
    }
    match status.proof {
        Proof::Checked { at } | Proof::Live { since: at } => words!(
            index_folder_checked = "{ $folder } · checked { $when }: { $read ->
                [one] { $read } file read
               *[other] { $read } files read
            }, { $unread } not",
            folder = folder,
            when = when(at),
            read = status.read,
            unread = status.unread,
            note = "Under a folder's name in the list of folders indexed: when its files were last all compared with the index; read: files read; unread: files not read (too large, or a read that failed)."
        ),
        Proof::AsOf { at: Some(at) } => words!(
            index_folder_as_of = "{ $folder } · as of { $when }: { $read ->
                [one] { $read } file read
               *[other] { $read } files read
            }, { $unread } not",
            folder = folder,
            when = when(at),
            read = status.read,
            unread = status.unread,
            note = "Under a folder's name in the list of folders indexed, before it is compared again this session: when the index was made; read: files read; unread: files not read."
        ),
        Proof::NotCovered(Why::Private) => words!(
            index_folder_private = "{ $folder } · not indexed: it is private",
            folder = folder,
            note = "Under a folder's name in the list of folders indexed, when the folder itself is private (Settings, Privacy): none of its files is read."
        ),
        Proof::NotCovered(Why::Excluded) => words!(
            index_folder_excluded =
                "{ $folder } · not indexed: kept from the index by an exclusion, or a marker in it",
            folder = folder,
            note = "Under a folder's name in the list of folders indexed, when the folder itself is kept from the index (the Exclusions page, or a file such as .noindex in it): none of its files is read."
        ),
        Proof::NotCovered(Why::NetworkMount) => words!(
            index_folder_remote =
                "{ $folder } · not indexed: on a server, whose files are read only when asked",
            folder = folder,
            note = "Under a folder's name in the list of folders indexed, when the folder is on a network mount: its files are never read unasked."
        ),
        Proof::NotCovered(Why::Gone) => words!(
            index_folder_gone = "{ $folder } · not found",
            folder = folder,
            note = "Under a folder's name in the list of folders indexed, when the folder cannot be listed (gone, or a drive not plugged in)."
        ),
        _ => words!(
            index_folder_unread = "{ $folder } · not read yet",
            folder = folder,
            note = "Under a folder's name in the list of folders indexed, before its files were ever read."
        ),
    }
}

/// Why the harvest waits, in a row.
fn why(paused: Paused) -> Words {
    match paused {
        Paused::Input => words!(
            index_waits_input = "you are using the window",
            note = "Why a folder's files are not read now, after \"waits:\"."
        ),
        Paused::Busy => words!(
            index_waits_busy = "the computer is busy",
            note = "Why a folder's files are not read now, after \"waits:\"."
        ),
        Paused::Battery => words!(
            index_waits_battery = "on battery",
            note = "Why a folder's files are not read now, after \"waits:\"."
        ),
        Paused::Memory => words!(
            index_waits_memory = "memory is short",
            note = "Why a folder's files are not read now, after \"waits:\"."
        ),
        Paused::NoIdleSignal => words!(
            index_waits_no_idle = "the desktop does not say when you are away",
            note = "Why a folder's files are not read without a window, after \"waits:\": the desktop gives no idle hint."
        ),
        Paused::Off => words!(
            index_waits_off = "indexing was turned off",
            note = "Why a folder's files are not read now, after \"waits:\"."
        ),
        Paused::User => words!(
            index_waits_user = "you paused indexing",
            note = "Why a folder's files are not read now, after \"waits:\": the user chose Pause Indexing, until Resume Indexing."
        ),
    }
}

impl Folders {
    /// The list as the Index page draws it: from memory.
    fn list(app: &App) -> serde_json::Value {
        let asked = app.harvest.asked_roots();
        let records: Vec<serde_json::Value> = roots(app)
            .iter()
            .map(|root| {
                let status = app.harvest.status(root);
                let name = root
                    .file_name()
                    .map_or_else(|| root.to_string_lossy(), |n| n.to_string_lossy())
                    .into_owned();
                serde_json::json!({
                    "id": id_of(root),
                    "name": Words::name_alone(name).to_data(),
                    "state": state(root, &status).to_data(),
                    // A drive is taken out by its own Forget.
                    "fixed": asked.contains(root),
                })
            })
            .collect();
        serde_json::json!({
            "records": records,
            "note": note(app).to_data(),
        })
    }

    /// The folders the setting names: the user's own where it names none,
    /// so that adding or taking one out starts from what is shown.
    fn chosen(app: &App) -> Vec<PathBuf> {
        let asked = app.harvest.asked_roots();
        roots(app)
            .into_iter()
            .filter(|root| !asked.contains(root))
            .collect()
    }

    fn save(&self, app: &App, folders: &[PathBuf]) {
        let value = toml::Value::Array(
            folders
                .iter()
                .map(|f| toml::Value::String(f.to_string_lossy().into_owned()))
                .collect(),
        );
        app.settings.set(ROOTS, value);
        self.source.changed();
    }
}

/// What the list says under it: what indexing in the background does now.
fn note(app: &App) -> Words {
    match app
        .settings
        .get::<String>(crate::run::BACKGROUND)
        .as_deref()
    {
        Some("idle" | "always") => words!(
            index_folders_note_on = "Read in the background while you leave Skwir alone. A search by content in these folders answers from the index.",
            note = "Under the list of folders indexed, while indexing in the background is on."
        ),
        _ => words!(
            index_folders_note_off = "Indexing in the background is off: files are read when a search asks, or with Index Now in the palette.",
            note = "Under the list of folders indexed, while indexing in the background is off. Index Now is a command's name."
        ),
    }
}

#[derive(Deserialize, JsonSchema)]
struct AddArgs {
    /// The folder to index.
    path: PathArg,
}

#[derive(Deserialize, JsonSchema)]
struct RemoveArgs {
    /// The row's id, as `index.folders_list` gives it.
    id: String,
}

/// The list, its commands, and the page's other settings.
pub(crate) fn register(folders: &Arc<Folders>, app: &App) {
    app.settings.declare(
        SettingSpec::records(
            LIST,
            words!(
                index_folders = "Folders indexed",
                note = "A setting's title on the Index page: the folders whose files are read for searches by content."
            ),
            (
                words!(
                    index_folders_description_first = "Their files are read once, for searches by what they hold."
                ),
                words!(
                    index_folders_description_more = "What the exclusions keep from the index is left out.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            words!(index_folders_add = "Add Folder…"),
            vec![
                RecordField::text(
                    "name",
                    words!(index_folders_name = "Folder"),
                    Words::default(),
                    Words::default(),
                ),
                RecordField::text(
                    "state",
                    words!(index_folders_state = "State"),
                    Words::default(),
                    Words::default(),
                ),
            ],
        )
        .records_kept_by(folders.source.clone())
        .page(page::INDEX)
        .section(section::CONTENTS_INDEX),
    );
    app.commands
        .register::<skwir_core::command::NoArgs, _>(
            ID,
            Topic::Find,
            "index.folders_list",
            words!(index_folders_list = "Folders Indexed"),
            words!(
                index_folders_list_description = "The folders indexed, as the Index page lists them: each one's state, and what indexing in the background does"
            ),
            |_, app| Ok(Outcome::Value(Folders::list(app))),
        )
        .data();
    let f = Arc::clone(folders);
    app.commands
        .register::<AddArgs, _>(
            ID,
            Topic::Find,
            "index.folders_add",
            words!(index_folders_add_command = "Index a Folder"),
            words!(
                index_folders_add_command_description =
                    "Add a folder to those read for searches by content"
            ),
            move |args, app| {
                let path = args.path.into_inner();
                skwir_core::os_path::absolute(&path)?;
                // Kept in the settings as text: a name that is none would
                // come back as another folder.
                anyhow::ensure!(
                    path.to_str().is_some(),
                    words!(
                        index_folders_add_not_text = "{ $folder } cannot be indexed: the settings cannot keep its name, which is not text",
                        folder = path.display().to_string(),
                        note = "Said when a folder whose name holds bytes that are no text is added to the folders indexed. folder: its path, the bytes that are no text replaced."
                    )
                );
                // Never the home folder itself (ADR-092, 1).
                anyhow::ensure!(
                    skwir_core::os_path::home().is_none_or(|home| home != path),
                    words!(
                        index_folders_add_home = "Your home folder itself is not indexed: add the folders in it whose files you search by what they hold",
                        note = "Said when the home folder itself is added to the folders indexed for searches by content."
                    )
                );
                let mut chosen = Folders::chosen(app);
                if let Some(root) = chosen.iter().find(|root| path.starts_with(root)) {
                    anyhow::ensure!(
                        *root == path,
                        words!(
                            index_folders_add_within = "{ $folder } is indexed already, with { $root }",
                            folder = path.display().to_string(),
                            root = root.display().to_string(),
                            note = "Said when a folder inside one of the folders indexed is added to them. folder: the folder added; root: the folder indexed that holds it."
                        )
                    );
                    return Ok(Outcome::Done);
                }
                // A folder holding some indexed takes their place: read
                // once, as its own.
                let held: Vec<PathBuf> = chosen
                    .iter()
                    .filter(|root| root.starts_with(&path))
                    .cloned()
                    .collect();
                chosen.retain(|root| !root.starts_with(&path));
                chosen.push(path);
                if !held.is_empty() {
                    crate::run::forget(app, held, &f);
                }
                f.save(app, &chosen);
                Ok(Outcome::Done)
            },
        )
        .keeps();
    let f = Arc::clone(folders);
    app.commands
        .register::<RemoveArgs, _>(
            ID,
            Topic::Find,
            "index.folders_remove",
            words!(index_folders_remove = "Stop Indexing a Folder"),
            words!(
                index_folders_remove_description = "Take a folder out of those read for searches by content, and let go of what was read of it"
            ),
            move |args, app| {
                let mut chosen = Folders::chosen(app);
                let gone: Vec<PathBuf> = chosen
                    .iter()
                    .filter(|root| id_of(root) == args.id)
                    .cloned()
                    .collect();
                chosen.retain(|root| id_of(root) != args.id);
                crate::run::forget(app, gone, &f);
                f.save(app, &chosen);
                Ok(Outcome::Done)
            },
        )
        .keeps();
}
