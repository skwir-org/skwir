// Helpers of the tests that run on Linux alone (ADR-035).
#![cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::entry::keys;
use skwir_core::location::Location;
use skwir_core::op::{EntryRef, Operation, Plan, Trash};
use skwir_core::words::Words;

use super::{TrashPlugin, place};

/// On the home filesystem, as the user's files are: what is trashed
/// there goes to the home trash, which the tests' own XDG data home holds
/// (`tools/test/isolate-xdg.sh`).
fn base() -> tempfile::TempDir {
    let base = std::env::home_dir().unwrap().join(".cache/skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    tempfile::tempdir_in(base).unwrap()
}

/// What `trash.list` says, as `(name, where it came from)`.
fn listed(app: &App) -> Vec<(String, PathBuf)> {
    let Outcome::Value(value) = app.dispatch(&Invocation::new("trash.list")).unwrap() else {
        panic!("a list")
    };
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["name"].as_str().unwrap().to_owned(),
                PathBuf::from(item["original"].as_str().unwrap()),
            )
        })
        .collect()
}

/// Waits for what a worker does, up to five seconds.
fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "never: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn plan(app: &App, name: &str, args: &serde_json::Value) -> Plan {
    match app.dispatch(&Invocation::with_args(name, args)) {
        Ok(Outcome::Plan(plan)) => plan,
        other => panic!("{name}: expected a plan, got {other:?}"),
    }
}

/// A file put in the trash is listed there under the name it had, from
/// the folder it had, and restored there; undone, it goes back.
// The freedesktop trash.
#[cfg(target_os = "linux")]
#[test]
fn a_file_in_the_trash_is_listed_as_it_was_and_restored_where_it_was() {
    let tmp = base();
    let folder = tmp.path().join("it's a café");
    std::fs::create_dir(&folder).unwrap();
    let file = folder.join("notes [draft].txt");
    std::fs::write(&file, "x").unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    let home = skwir_platform::trash::home_trash().unwrap();
    app.plugins.add(
        Arc::new(TrashPlugin::with_trashes(vec![home.clone()])),
        &app,
    );
    let trash: Vec<Box<dyn Operation>> = vec![Box::new(Trash {
        entry: EntryRef::from_path(&file).unwrap(),
    })];
    let r = app.executor.execute_blocking(
        &Plan::with_steps(Words::as_written("move to trash"), trash),
        app.lifetime(),
    );
    assert!(r.error.is_none(), "{:?}", r.error);
    // Other tests share the home trash: ours is what came from here.
    let ours = |app: &App| {
        listed(app)
            .into_iter()
            .filter(|(_, from)| from.starts_with(tmp.path()))
            .collect::<Vec<_>>()
    };
    eventually("the trash is read again", || ours(&app).len() == 1);
    assert_eq!(ours(&app), [("notes [draft].txt".to_owned(), file.clone())]);
    eventually("the place says the trash holds something", || {
        app.registry
            .places
            .find(|p| p.title.english() == "Trash")
            .and_then(|p| p.icon)
            .as_deref()
            == Some("user-trash-full")
    });

    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::parse("trash:")).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let (id, physical) = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        let entry = p
            .listing
            .iter()
            .find(|e| {
                e.metadata
                    .value(keys::TRASHED_FROM)
                    .and_then(skwir_core::Value::as_str)
                    == Some(folder.to_str().unwrap())
            })
            .expect("listed in the trash");
        assert_eq!(entry.name, "notes [draft].txt");
        assert!(entry.metadata.value(keys::TRASHED).is_some());
        (entry.id, p.path_of(entry.id).unwrap())
    };
    assert!(physical.starts_with(home.join("files")), "{physical:?}");
    assert!(app.verbs(&Location::parse("trash:")).restore.is_some());
    // One place in the address, which holds the trashed folders: the
    // chevron after it lists them.
    let trail = app.trail(&Location::parse("trash:")).unwrap();
    assert_eq!(trail.crumbs[0].label.english(), "Trash");
    assert!(trail.holds_places);

    let restore = plan(
        &app,
        "trash.restore",
        &serde_json::json!({ "pane": pane, "ids": [id] }),
    );
    assert!(restore.undoable());
    let r = app.executor.execute_blocking(&restore, app.lifetime());
    assert!(r.error.is_none(), "{:?}", r.error);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "x");
    assert!(!physical.exists());
    eventually("restored, it leaves the trash", || ours(&app).is_empty());
    // Undone, it is in the trash again.
    let r = app.executor.undo_blocking(app.lifetime()).unwrap();
    assert!(r.error.is_none(), "{:?}", r.error);
    assert!(!file.exists());
    eventually("undone, it is back", || ours(&app).len() == 1);
    // Already in the trash: it does not go there twice.
    let again = app.dispatch(&Invocation::with_args(
        "trash.put",
        &serde_json::json!({ "entries": [EntryRef::from_path(&physical).unwrap()] }),
    ));
    assert!(again.is_err());
}

/// A trash on a volume (`.Trash-<uid>` at its top), as a test lays one
/// out by hand.
fn volume_trash(top: &Path) -> PathBuf {
    let trash = top.join(".Trash-1000");
    std::fs::create_dir_all(trash.join("files/folder")).unwrap();
    std::fs::create_dir_all(trash.join("info")).unwrap();
    std::fs::write(trash.join("files/a.txt"), "a").unwrap();
    std::fs::write(trash.join("files/folder/b.txt"), "b").unwrap();
    for (name, from) in [("a.txt", "docs/a.txt"), ("folder", "docs/folder")] {
        std::fs::write(
            trash.join(format!("info/{name}.trashinfo")),
            format!("[Trash Info]\nPath={from}\nDeletionDate=2026-10-04T09:30:00\n"),
        )
        .unwrap();
    }
    trash
}

/// Emptying the trash deletes every file in it for good, and what the
/// trash said of each: a plan Undo cannot take back, which the shell asks
/// about first.
#[test]
fn emptying_the_trash_deletes_its_files_and_what_it_said_of_them() {
    let tmp = base();
    let trash = volume_trash(&tmp.path().join("volume"));
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    app.plugins.add(
        Arc::new(TrashPlugin::with_trashes(vec![trash.clone()])),
        &app,
    );
    eventually("the trash is read", || listed(&app).len() == 2);
    let mut names: Vec<(String, PathBuf)> = listed(&app);
    names.sort();
    assert_eq!(
        names,
        [
            ("a.txt".to_owned(), tmp.path().join("volume/docs/a.txt")),
            ("folder".to_owned(), tmp.path().join("volume/docs/folder")),
        ]
    );
    // Its button in its pane's row empties it, run with that pane.
    let tools = app.verbs(&Location::parse("trash:")).tools;
    assert_eq!(
        tools
            .iter()
            .map(|t| (t.command.name.as_ref(), t.pane))
            .collect::<Vec<_>>(),
        [("trash.empty", skwir_core::ToolPane::Shown)]
    );
    let pane = app.workspace.read().active_id();
    let empty = plan(&app, "trash.empty", &serde_json::json!({ "pane": pane }));
    assert_eq!(empty.len(), 2);
    assert!(!empty.undoable(), "the shell asks before applying it");
    assert!(
        empty.asked_for_good,
        "unless asked not to (`core.delete_asks`)"
    );
    let r = app.executor.execute_blocking(&empty, app.lifetime());
    assert!(r.error.is_none(), "{:?}", r.error);
    for kept in ["files", "info"] {
        assert_eq!(
            std::fs::read_dir(trash.join(kept)).unwrap().count(),
            0,
            "{kept} is empty"
        );
    }
    assert!(listed(&app).is_empty());
    eventually("the trash is read again", || {
        app.registry
            .places
            .find(|p| p.title.english() == "Trash")
            .and_then(|p| p.icon)
            .as_deref()
            == Some("user-trash")
    });
    let shown = app
        .registry
        .places
        .find(|p| p.title.english() == "Trash")
        .unwrap();
    assert!(shown.menu.is_empty(), "nothing to empty");
    assert!(app.dispatch(&Invocation::new("trash.empty")).is_err());
    // Dropped on its place, files go in the trash: what its location
    // takes, which the sidebar's row takes too.
    assert_eq!(
        app.verbs(&place(true).location)
            .drop
            .map(|d| d.name.to_string())
            .as_deref(),
        Some("trash.put")
    );
}

/// Asked before the plugin has read the trash (`skwir cmd` with a skwir
/// just started), emptying reads it for whoever asks instead of refusing.
#[test]
fn emptying_a_trash_not_read_yet_reads_it_for_whoever_asks() {
    let tmp = base();
    let trash = volume_trash(&tmp.path().join("volume"));
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    app.plugins.add(
        Arc::new(TrashPlugin::with_trashes(vec![trash.clone()])),
        &app,
    );
    let empty = plan(&app, "trash.empty", &serde_json::json!({}));
    assert_eq!(empty.len(), 2);
}

/// Two records whose files are one (names of one file, hard links,
/// trashed apart) are two items, and emptying the trash deletes both;
/// one whose file has a name outside the trash stays on the disk, which
/// emptying says, its items read while the trash is listed (ADR-049).
#[cfg(unix)]
#[test]
fn emptying_the_trash_deletes_every_name_of_a_file_trashed_twice() {
    let tmp = base();
    let trash = tmp.path().join("volume/.Trash-1000");
    std::fs::create_dir_all(trash.join("files")).unwrap();
    std::fs::create_dir_all(trash.join("info")).unwrap();
    std::fs::write(trash.join("files/a.txt"), "one file").unwrap();
    std::fs::hard_link(trash.join("files/a.txt"), trash.join("files/b.txt")).unwrap();
    let outside = tmp.path().join("volume/kept.txt");
    std::fs::write(&outside, "kept").unwrap();
    std::fs::hard_link(&outside, trash.join("files/kept.txt")).unwrap();
    for name in ["a.txt", "b.txt", "kept.txt"] {
        std::fs::write(
            trash.join(format!("info/{name}.trashinfo")),
            format!("[Trash Info]\nPath=docs/{name}\nDeletionDate=2026-10-04T09:30:00\n"),
        )
        .unwrap();
    }
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    app.plugins.add(
        Arc::new(TrashPlugin::with_trashes(vec![trash.clone()])),
        &app,
    );
    eventually("all are listed", || listed(&app).len() == 3);
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::parse("trash:")).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let empty = plan(&app, "trash.empty", &serde_json::json!({}));
    assert_eq!(empty.len(), 3);
    assert_eq!(
        empty.note.as_ref().map(Words::english).as_deref(),
        Some("1 file has names elsewhere: the disk keeps its 4\u{a0}B")
    );
    let r = app.executor.execute_blocking(&empty, app.lifetime());
    assert!(r.error.is_none(), "{:?}", r.error);
    for kept in ["files", "info"] {
        assert_eq!(
            std::fs::read_dir(trash.join(kept)).unwrap().count(),
            0,
            "{kept} is empty"
        );
    }
    assert_eq!(
        std::fs::read(&outside).unwrap(),
        b"kept",
        "its other name stays"
    );
}

/// What the trash holds is known by its files alone (the place's icon,
/// Empty Trash) until a listing shows it: its items are read whole then,
/// and let go of once nothing shows them.
#[test]
fn the_items_are_read_whole_only_while_a_listing_shows_them() {
    let tmp = base();
    let trash = volume_trash(&tmp.path().join("volume"));
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    let plugin = Arc::new(TrashPlugin::with_trashes(vec![trash.clone()]));
    app.plugins.add(plugin.clone(), &app);
    let state = Arc::clone(&plugin.trashes.state);
    // The place is published after what it holds is noted (`publish`).
    eventually("what it holds is read, and the place says so", || {
        state
            .lock()
            .held
            .as_ref()
            .is_some_and(|held| held.len() == 2)
            && app
                .registry
                .places
                .find(|p| p.title.english() == "Trash")
                .and_then(|p| p.icon)
                == Some("user-trash-full".into())
    });
    assert!(state.lock().items.is_empty(), "no listing: no record read");
    assert_eq!(plan(&app, "trash.empty", &serde_json::json!({})).len(), 2);

    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::parse("trash:")).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(app.workspace.read().pane(pane).unwrap().listing.len(), 2);
    assert_eq!(state.lock().items.len(), 2);
    // A file trashed meanwhile is read, the others kept as read.
    std::fs::write(trash.join("files/c.txt"), "c").unwrap();
    std::fs::write(
        trash.join("info/c.txt.trashinfo"),
        "[Trash Info]\nPath=docs/c.txt\nDeletionDate=2026-10-04T09:31:00\n",
    )
    .unwrap();
    let kept = Arc::clone(&state.lock().items[0]);
    eventually("the new file is listed", || {
        app.pump();
        app.workspace.read().pane(pane).unwrap().listing.len() == 3
    });
    assert!(
        state
            .lock()
            .items
            .iter()
            .any(|item| Arc::ptr_eq(item, &kept)),
        "not read again"
    );

    app.navigate(pane, &Location::from_path(tmp.path()))
        .unwrap();
    // The view keeps nothing of the location left.
    app.keep_locations(pane, &[]);
    eventually("let go of once nothing shows them", || {
        app.pump();
        state.lock().items.is_empty()
    });
    assert_eq!(state.lock().held.as_ref().map(Vec::len), Some(3));
}

/// An item kept as read while a listing shows the trash is read again
/// once another file takes its name: what its record says now, never
/// what was said of the file gone.
#[test]
fn another_file_in_the_place_of_an_item_is_read_again() {
    let tmp = base();
    let trash = volume_trash(&tmp.path().join("volume"));
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    let plugin = Arc::new(TrashPlugin::with_trashes(vec![trash.clone()]));
    app.plugins.add(plugin.clone(), &app);
    let state = Arc::clone(&plugin.trashes.state);
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::parse("trash:")).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let from = |ends: &str| {
        state.lock().items.iter().any(|item| {
            item.entry.name == "a.txt"
                && item
                    .trashed
                    .original
                    .as_deref()
                    .is_some_and(|p| p.ends_with(ends))
        })
    };
    assert!(from("docs/a.txt"));
    // The item restored elsewhere, and another of its name trashed since.
    let other = tmp.path().join("volume/other");
    std::fs::write(&other, "another").unwrap();
    std::fs::rename(&other, trash.join("files/a.txt")).unwrap();
    std::fs::write(
        trash.join("info/a.txt.trashinfo"),
        "[Trash Info]\nPath=elsewhere/a.txt\nDeletionDate=2026-10-05T10:00:00\n",
    )
    .unwrap();
    eventually("the other file is read as its record says", || {
        app.pump();
        from("elsewhere/a.txt")
    });
}

/// A trashed package (ADR-158) is looked into in the trash, as a trashed
/// folder, never started: it opens where a folder of the trash does, and
/// the trail's chevrons list it among the folders.
// The freedesktop trash.
#[cfg(target_os = "linux")]
#[test]
fn a_trashed_package_is_looked_into_as_a_trashed_folder() {
    skwir_core::package::stand_in();
    let tmp = base();
    let volume = tmp.path().join("volume");
    let trash = volume_trash(&volume);
    std::fs::create_dir_all(trash.join("files/Ünïcode Mail.app/Contents")).unwrap();
    std::fs::write(
        trash.join("info/Ünïcode Mail.app.trashinfo"),
        "[Trash Info]\nPath=Applications/%C3%9Cn%C3%AFcode%20Mail.app\nDeletionDate=2026-10-04T09:30:00\n",
    )
    .unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    app.plugins.add(
        Arc::new(TrashPlugin::with_trashes(vec![trash.clone()])),
        &app,
    );
    eventually("the trash is read", || listed(&app).len() == 3);
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::parse("trash:")).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let inside = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        let package = p
            .listing
            .iter()
            .find(|e| e.name == "Ünïcode Mail.app")
            .unwrap();
        assert!(package.is_package(), "shown as one file");
        p.location_of(package.id)
            .expect("a trashed package is looked into in the trash")
    };
    let trail = app.trail(&inside).unwrap();
    let labels: Vec<String> = trail.crumbs.iter().map(|c| c.label.english()).collect();
    assert_eq!(labels, ["Trash", "Ünïcode Mail.app"]);
    app.navigate(pane, &inside).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let names: Vec<String> = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        p.listing.iter().map(|e| e.name_str().into()).collect()
    };
    assert_eq!(names, ["Contents"]);
}

/// A trashed folder opens in the trash, `Trash › folder`, where a file is
/// restored alone, its folders made again, and undone goes back; the rest
/// of the folder, restored after, merges into them.
// The freedesktop trash.
#[cfg(target_os = "linux")]
#[test]
fn a_trashed_folder_is_browsed_in_the_trash_and_restored_a_file_at_a_time() {
    let tmp = base();
    let volume = tmp.path().join("volume");
    let trash = volume_trash(&volume);
    std::fs::write(trash.join("files/folder/c.txt"), "c").unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    app.plugins.add(
        Arc::new(TrashPlugin::with_trashes(vec![trash.clone()])),
        &app,
    );
    eventually("the trash is read", || listed(&app).len() == 2);
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::parse("trash:")).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let inside = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        let folder = p.listing.iter().find(|e| e.name == "folder").unwrap().id;
        p.location_of(folder)
            .expect("a trashed folder stays in the trash")
    };
    let trail = app.trail(&inside).unwrap();
    let labels: Vec<String> = trail.crumbs.iter().map(|c| c.label.english()).collect();
    assert_eq!(labels, ["Trash", "folder"]);
    assert!(trail.one_folder);
    assert!(app.verbs(&inside).restore.is_some());

    app.navigate(pane, &inside).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let b = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        let mut names: Vec<String> = p.listing.iter().map(|e| e.name_str().into()).collect();
        names.sort();
        assert_eq!(names, ["b.txt", "c.txt"]);
        p.listing.iter().find(|e| e.name == "b.txt").unwrap().id
    };
    // In the trash already: not put there again.
    let again = app.dispatch(&Invocation::with_args(
        "trash.put",
        &serde_json::json!({ "pane": pane }),
    ));
    assert!(again.is_err(), "nothing selected, or in the trash");

    let restore = plan(
        &app,
        "trash.restore",
        &serde_json::json!({ "pane": pane, "ids": [b] }),
    );
    let r = app.executor.execute_blocking(&restore, app.lifetime());
    assert!(r.error.is_none(), "{:?}", r.error);
    let back = volume.join("docs/folder");
    assert_eq!(std::fs::read_to_string(back.join("b.txt")).unwrap(), "b");
    assert!(trash.join("files/folder/c.txt").exists(), "the rest stays");
    assert!(trash.join("info/folder.trashinfo").exists());
    // Undone, it is in the trashed folder again, and the folders made go.
    let r = app.executor.undo_blocking(app.lifetime()).unwrap();
    assert!(r.error.is_none(), "{:?}", r.error);
    assert!(trash.join("files/folder/b.txt").exists());
    assert!(!volume.join("docs").exists());
    let r = app.executor.redo_blocking(app.lifetime()).unwrap();
    assert!(r.error.is_none(), "{:?}", r.error);

    // The folder itself, restored after, merges into what came back.
    eventually("the trash is read again", || listed(&app).len() == 2);
    app.navigate(pane, &Location::parse("trash:")).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let folder = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        p.listing.iter().find(|e| e.name == "folder").unwrap().id
    };
    let whole = plan(
        &app,
        "trash.restore",
        &serde_json::json!({ "pane": pane, "ids": [folder] }),
    );
    let r = app.executor.execute_blocking(&whole, app.lifetime());
    assert!(r.error.is_none(), "{:?}", r.error);
    assert!(back.join("b.txt").exists() && back.join("c.txt").exists());
    assert!(!trash.join("files/folder").exists());
    assert!(!trash.join("info/folder.trashinfo").exists());
}

/// A Mac's volume trash as a test makes one (ADR-165): `.Trashes/<uid>`
/// at the top of a folder of its own, which skwir takes for a volume's.
#[cfg(target_os = "macos")]
fn mac_trash(top: &Path) -> PathBuf {
    use std::os::unix::fs::MetadataExt as _;
    std::fs::create_dir_all(top).unwrap();
    let uid = std::fs::metadata(top).unwrap().uid();
    let trash = top.join(".Trashes").join(uid.to_string());
    std::fs::create_dir_all(&trash).unwrap();
    trash
}

/// `path` locked as Finder's Get Info locks it (`uchg`), or unlocked.
#[cfg(target_os = "macos")]
fn lock(path: &Path, locked: bool) {
    let status = skwir_platform::process::command("chflags")
        .arg(if locked { "uchg" } else { "nouchg" })
        .arg(path)
        .status()
        .unwrap();
    assert!(status.success());
}

/// Emptying a Mac's trash says its locked items as the trash was read,
/// on the worker that read it: the command asks nothing of the disk (on
/// the window's thread, it would hold the window). They are deleted
/// unlocked, and Finder's records are left as they are.
#[cfg(target_os = "macos")]
#[test]
fn emptying_a_macs_trash_says_its_locked_items_as_read() {
    let tmp = base();
    let trash = mac_trash(&tmp.path().join("volume"));
    std::fs::write(trash.join("a.txt"), "a").unwrap();
    std::fs::write(trash.join("locked.txt"), "b").unwrap();
    lock(&trash.join("locked.txt"), true);
    std::fs::write(
        trash.join(skwir_core::op::mac_trash::FINDER_RECORDS),
        "Finder's",
    )
    .unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    let plugin = Arc::new(TrashPlugin::with_trashes(vec![trash.clone()]));
    app.plugins.add(plugin.clone(), &app);
    let state = Arc::clone(&plugin.trashes.state);
    eventually("the trash is read, its locked item with it", || {
        let s = state.lock();
        s.held.as_ref().is_some_and(|held| held.len() == 2)
            && s.holdings.get(&trash.join("locked.txt"))
                == Some(&skwir_core::op::mac_trash::Holding::Locked)
    });
    let empty = plan(&app, "trash.empty", &serde_json::json!({}));
    assert_eq!(empty.len(), 2);
    assert_eq!(
        empty.note.as_ref().map(Words::english).as_deref(),
        Some("One item is locked: it is deleted too.")
    );
    let r = app.executor.execute_blocking(&empty, app.lifetime());
    assert!(r.error.is_none(), "{:?}", r.error);
    assert!(!trash.join("a.txt").exists());
    assert!(!trash.join("locked.txt").exists(), "unlocked and deleted");
    eventually("read again, empty", || {
        state.lock().held.as_ref().is_some_and(Vec::is_empty)
    });
    assert_eq!(
        std::fs::read(trash.join(skwir_core::op::mac_trash::FINDER_RECORDS)).unwrap(),
        b"Finder's",
        "Finder's records are Finder's, left as they were"
    );
}

/// An item of a Mac's trash that nothing said the origin of when it was
/// read is read again at the trash's next change: Finder writes its
/// record after the item came, and Skwir's mark may come after too.
#[cfg(target_os = "macos")]
#[test]
fn a_macs_item_said_nothing_of_is_read_again() {
    let tmp = base();
    let trash = mac_trash(&tmp.path().join("volume"));
    std::fs::write(trash.join("a.txt"), "a").unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    let plugin = Arc::new(TrashPlugin::with_trashes(vec![trash.clone()]));
    app.plugins.add(plugin.clone(), &app);
    let state = Arc::clone(&plugin.trashes.state);
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::parse("trash:")).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let original = || {
        state
            .lock()
            .items
            .iter()
            .find(|item| item.trashed.file == trash.join("a.txt"))
            .map(|item| item.trashed.original.clone())
    };
    assert_eq!(original(), Some(None), "nothing says yet");
    let from = tmp.path().join("volume/docs/a.txt");
    skwir_core::op::mac_trash::mark_item(&trash.join("a.txt"), &from);
    std::fs::write(trash.join("b.txt"), "b").unwrap();
    eventually("read again, as its mark says", || {
        app.pump();
        original() == Some(Some(from.clone()))
    });
}

/// A Mac's trash the system refuses to list (no Full Disk Access) is
/// not said to be empty: its place stays as it was.
#[cfg(target_os = "macos")]
#[test]
fn a_refused_trash_is_not_said_empty() {
    use std::os::unix::fs::PermissionsExt as _;
    let tmp = base();
    let trash = mac_trash(&tmp.path().join("volume"));
    std::fs::write(trash.join("a.txt"), "a").unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    let plugin = Arc::new(TrashPlugin::with_trashes(vec![trash.clone()]));
    app.plugins.add(plugin.clone(), &app);
    let state = Arc::clone(&plugin.trashes.state);
    let icon = || {
        app.registry
            .places
            .find(|p| p.title.english() == "Trash")
            .and_then(|p| p.icon)
    };
    eventually("read, and said full", || {
        icon() == Some("user-trash-full".into())
    });
    // As the system refuses it (its owner may not list it).
    std::fs::set_permissions(&trash, std::fs::Permissions::from_mode(0o000)).unwrap();
    plugin.trashes.refresh(&app);
    eventually("refused", || state.lock().refused);
    std::fs::set_permissions(&trash, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(icon(), Some("user-trash-full".into()));
}

/// An item of a trash read before is kept as read while it is the same
/// file and something said where it came from; where that was Finder's
/// records of a Mac's trash, only while their file is as it was read:
/// Finder may have put the item there again, and its record says so.
#[test]
fn an_item_finders_records_spoke_of_is_read_again_once_they_change() {
    use skwir_core::op::mac_trash::{AsRead, FINDER_RECORDS};
    let tmp = base();
    let trash = tmp.path().join(".Trash");
    std::fs::create_dir(&trash).unwrap();
    let file = trash.join("a b's.txt");
    std::fs::write(&file, "a").unwrap();
    let records = trash.join(FINDER_RECORDS);
    std::fs::write(&records, "as read").unwrap();
    let as_read = AsRead::now(&trash);
    let entry = skwir_core::fs::stat::stat_path(&file).unwrap();
    let now = EntryRef::new(entry.file(), file.clone());
    let item = |original: Option<&str>, by_records| super::Item {
        entry: entry.clone(),
        trashed: skwir_platform::trash::Trashed {
            file: file.clone(),
            info: None,
            original: original.map(PathBuf::from),
            deleted: None,
            by_records,
        },
    };
    let kept = |item: &super::Item| {
        let records = std::collections::HashMap::from([(trash.clone(), AsRead::now(&trash))]);
        super::kept_as_read(item, &now, &records)
    };
    let (finders, marked) = (
        item(Some("/docs/a b's.txt"), Some(as_read)),
        item(Some("/docs/a b's.txt"), None),
    );
    assert!(kept(&finders) && kept(&marked));
    assert!(!kept(&item(None, None)), "nothing said yet");
    std::fs::write(&records, "written again").unwrap();
    assert!(!kept(&finders), "Finder's records changed");
    assert!(kept(&marked), "Skwir's mark said it");
    std::fs::remove_file(&records).unwrap();
    assert!(!kept(&finders), "Finder's records gone");
    let other = trash.join("other.txt");
    std::fs::write(&other, "o").unwrap();
    let another = skwir_core::fs::stat::stat_path(&other).unwrap().file();
    assert!(
        !super::kept_as_read(
            &marked,
            &EntryRef::new(another, file.clone()),
            &std::collections::HashMap::new()
        ),
        "another file under its name"
    );
}

/// The review of emptying a Mac's trash says the locked items deleted
/// too, and what stays by who alone may remove it: an administrator
/// (another user's folders, locks the user may not clear), never another
/// user's files as such, which go.
#[test]
fn emptying_a_macs_trash_says_what_stays_by_who_may_remove_it() {
    let said = |locked, left| super::mac_note(locked, left).map(|words| words.english());
    assert_eq!(said(0, 0), None);
    assert_eq!(
        said(2, 0).as_deref(),
        Some("2 items are locked: they are deleted too.")
    );
    assert_eq!(
        said(0, 1).as_deref(),
        Some(
            "One item stays, as only an administrator may remove it: empty the trash in Finder to remove it."
        )
    );
    assert_eq!(
        said(1, 3).as_deref(),
        Some(
            "Locked items are deleted too. 3 items stay, as only an administrator may remove them: empty the trash in Finder to remove them."
        )
    );
}
