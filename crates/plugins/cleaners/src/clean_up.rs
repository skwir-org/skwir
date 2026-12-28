//! Clean Up (#58): the cleaners that look below any folder, offered in a
//! folder's menu and by Usage's Clean Up, each item naming its folder as
//! the command's `root`. Asked as a menu opens, it answers from memory:
//! the pane's selection, and whether what each cleaner tells by is read
//! (the Index plugin's hashes and looks), so an item shows only where it
//! can run, whichever plugins are on when the menu opens.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::App;
use skwir_core::command::{Invocation, Outcome, Topic};
use skwir_core::entry::{EntryKind, keys};
use skwir_core::os_path::PathArg;
use skwir_core::registry::{MenuItem, MenuSource, menu_answer, submenus};
use skwir_core::words;
use skwir_core::workspace::PaneId;

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Args {
    /// The pane whose menu opens; the active pane when omitted.
    #[serde(default)]
    pane: Option<PaneId>,
    /// The folder the part asking is about, for a selection that names no
    /// folder (Usage's measured folder): without it, only a folder
    /// selected alone, or the pane's folder with nothing selected.
    #[serde(default)]
    folder: Option<PathArg>,
}

/// The command's name.
const NAME: &str = "cleaners.clean_up_menu";

pub(crate) fn register(app: &App) {
    app.commands
        .register::<Args, _>(
            crate::ID,
            Topic::Files,
            NAME,
            words!(
                cleaners_clean_up_menu = "Name the cleaners in a folder's menu",
                note = "A command's title (F1's list, agents): what a folder's Clean Up submenu offers."
            ),
            words!(
                cleaners_clean_up_menu_description = "The items of a folder's Clean Up submenu: finding duplicates, similar pictures and empty folders below the folder selected alone, else the folder shown when nothing is selected, else `folder`; each only while what it tells files by is read. Answers from memory"
            ),
            |args, app| Ok(Outcome::Value(menu_answer(&items(app, args)))),
        )
        .data();
    app.registry.menu_sources.add(
        crate::ID,
        MenuSource::new("context", Some("!place"), Invocation::new(NAME), Vec::new())
            .fills(&submenus::clean_up()),
    );
}

/// The folder Clean Up looks below: the one folder selected (never a
/// link, which no cleaner walks through, nor a package, shown as a file),
/// else with nothing selected the folder the pane shows, else the folder
/// the part asking names.
fn folder(app: &App, args: Args) -> Option<PathBuf> {
    let pane = app.pane_or_active(args.pane);
    let named = args.folder.map(PathBuf::from);
    let none_selected = {
        let ws = app.workspace.read();
        let p = ws.pane(pane)?;
        let mut selected = p.selection.iter();
        match (selected.next(), selected.next()) {
            (Some(id), None) => {
                if let Some(e) = p.entry(id)
                    && e.kind == EntryKind::Directory
                    && e.is_folder_on_disk()
                    && let Some(path) = p.path_of(id)
                {
                    return Some(path);
                }
                false
            }
            (None, _) => true,
            _ => false,
        }
    };
    // Asked with the lock let go: the pane's folder may be its location's.
    none_selected
        .then(|| app.pane_dir(pane).ok())
        .flatten()
        .or(named)
}

fn items(app: &App, args: Args) -> Vec<MenuItem> {
    let Some(root) = folder(app, args) else {
        return Vec::new();
    };
    let root = serde_json::json!({ "root": PathArg::from(root) });
    let item = |order, title, icon, name| {
        MenuItem::new(
            "context",
            title,
            icon,
            order,
            Invocation::with_args(name, &root),
        )
        .submenu(submenus::clean_up())
    };
    let mut items = Vec::new();
    // Copies are told by their hashes, pictures by their looks, which the
    // Index plugin reads: offered only while it is on.
    if app.fields.knows(keys::HASH) {
        items.push(item(
            350,
            words!(
                cleaners_find_duplicates = "Find Duplicates",
                note = "An item of a folder's Clean Up submenu: look below the folder for files with the same contents, and offer to put all but one copy of each in the trash, reviewed first."
            ),
            "copy",
            "cleaners.duplicates",
        ));
    }
    if app.fields.knows(keys::PHASH) {
        items.push(item(
            351,
            words!(
                cleaners_find_similar_pictures = "Find Similar Pictures",
                note = "An item of a folder's Clean Up submenu: look below the folder for pictures that look alike, and offer to put all but one of each in the trash, reviewed first."
            ),
            "image",
            "cleaners.similar_pictures",
        ));
    }
    items.push(item(
        352,
        words!(
            cleaners_find_empty_folders = "Find Empty Folders",
            note = "An item of a folder's Clean Up submenu: look below the folder for folders holding nothing, and offer to put them in the trash, reviewed first."
        ),
        "folder",
        "cleaners.empty_folders",
    ));
    items
}
