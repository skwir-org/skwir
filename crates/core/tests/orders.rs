//! A folder that remembers how it is sorted and grouped (ADR-132): shown
//! so wherever it is shown, the pane's own order set aside meanwhile and
//! back once the pane leaves it, or the folder forgets.

mod common;

use std::path::Path;
use std::time::Duration;

use common::{active, app, home_tempdir, navigate};
use skwir_core::app::{App, AppConfig};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::grouping::GroupBy;
use skwir_core::location::{Location, SortKey, SortSpec};
use skwir_core::orders::{NEW_WINDOWS_KEEP, ORDERS, Order, WINDOW_ORDER};
use skwir_core::words::Words;
use skwir_core::workspace::PaneId;

// Taken whole: each call reads as the command it runs, `json!` in place.
#[allow(clippy::needless_pass_by_value)]
fn run(app: &App, name: &str, args: serde_json::Value) -> Outcome {
    app.dispatch(&Invocation::with_args(name, &args))
        .unwrap_or_else(|e| panic!("{name}: {e:#}"))
}

fn sort_of(app: &App, pane: PaneId) -> SortSpec {
    app.workspace.read().pane(pane).unwrap().sort
}

fn remembered(app: &App, folder: &Path) -> Option<Order> {
    app.workspace
        .read()
        .orders(false)
        .of(&Location::from_path(folder))
}

/// The pane's order: largest first. The folder's: newest first, grouped
/// by kind.
fn by_size() -> (SortKey, bool) {
    (SortKey::Size, false)
}

fn tree(root: &Path) {
    for dir in ["it's sorted", "plain folder", "it's sorted/inside"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join("it's sorted/a file.txt"), b"x").unwrap();
}

#[test]
fn a_folder_that_remembers_is_shown_so_and_the_pane_s_own_order_comes_back() {
    let dir = home_tempdir();
    tree(dir.path());
    let (sorted, plain) = (
        dir.path().join("it's sorted"),
        dir.path().join("plain folder"),
    );
    let app = app(dir.path());
    navigate(&app, &sorted);
    let pane = active(&app);
    run(
        &app,
        "sort",
        serde_json::json!({ "key": "size", "ascending": false }),
    );
    let own = sort_of(&app, pane);
    assert_eq!((own.key, own.ascending), by_size());

    // Remembered as it is shown: nothing moves.
    run(&app, "remember_order", serde_json::json!({}));
    assert!(app.workspace.read().pane(pane).unwrap().keeps_order());
    assert_eq!(sort_of(&app, pane), own);
    // A change made there is the folder's.
    run(&app, "sort", serde_json::json!({ "key": "modified" }));
    run(&app, "group", serde_json::json!({ "by": "kind" }));
    let folder = Order {
        key: SortKey::Modified,
        ascending: false,
        group: GroupBy::Key(SortKey::Kind),
        group_ascending: true,
        folders_first: Some(true),
        hidden_place: Some(skwir_core::location::HiddenPlace::Among),
    };
    assert_eq!(remembered(&app, &sorted), Some(folder));
    assert_eq!(Order::of(sort_of(&app, pane)), folder);
    let kept = app.settings.get::<toml::Value>(ORDERS).unwrap();
    assert_eq!(kept.as_array().map(Vec::len), Some(1), "{kept:?}");

    // Elsewhere, the pane's own; back there, the folder's.
    navigate(&app, &plain);
    assert!(!app.workspace.read().pane(pane).unwrap().keeps_order());
    assert_eq!(sort_of(&app, pane), own);
    navigate(&app, &sorted);
    assert_eq!(Order::of(sort_of(&app, pane)), folder);
    // Hidden files stay the pane's wherever it is.
    run(&app, "toggle_hidden", serde_json::json!({}));
    assert!(sort_of(&app, pane).show_hidden);
    navigate(&app, &plain);
    assert!(sort_of(&app, pane).show_hidden);
    assert_eq!(
        sort_of(&app, pane),
        SortSpec {
            show_hidden: true,
            ..own
        }
    );

    // Forgotten where it is shown: the pane's own at once.
    navigate(&app, &sorted);
    run(&app, "remember_order", serde_json::json!({ "on": false }));
    assert_eq!(remembered(&app, &sorted), None);
    assert!(!app.workspace.read().pane(pane).unwrap().keeps_order());
    assert_eq!(
        sort_of(&app, pane),
        SortSpec {
            show_hidden: true,
            ..own
        }
    );
    let kept = app.settings.get::<toml::Value>(ORDERS).unwrap();
    assert_eq!(kept.as_array().map(Vec::len), Some(0));
}

/// Folders first and where hidden entries go are the folder's where it
/// remembers its order (ADR-132, amended 2026-12-16): changed there, the
/// folder keeps them and the user's settings stay; elsewhere, the
/// settings, which a folder that remembers its own does not follow.
#[test]
fn a_folder_that_remembers_keeps_its_arrangement_and_the_settings_rule_elsewhere() {
    use skwir_core::location::{FOLDERS_FIRST, HIDDEN_PLACE, HiddenPlace};
    let dir = home_tempdir();
    tree(dir.path());
    let (sorted, plain) = (
        dir.path().join("it's sorted"),
        dir.path().join("plain folder"),
    );
    let app = app(dir.path());
    navigate(&app, &sorted);
    let pane = active(&app);
    run(&app, "remember_order", serde_json::json!({ "on": true }));
    run(
        &app,
        "sort",
        serde_json::json!({ "folders_first": false, "hidden_place": "first" }),
    );
    let shown = sort_of(&app, pane);
    assert!(!shown.folders_first);
    assert_eq!(shown.hidden_place, HiddenPlace::First);
    let kept = remembered(&app, &sorted).unwrap();
    assert_eq!(kept.folders_first, Some(false));
    assert_eq!(kept.hidden_place, Some(HiddenPlace::First));
    assert_eq!(
        app.settings.get::<bool>(FOLDERS_FIRST),
        Some(true),
        "the setting stays"
    );
    assert_eq!(
        app.settings.get::<String>(HIDDEN_PLACE).as_deref(),
        Some("among")
    );

    // Elsewhere, the settings.
    navigate(&app, &plain);
    let own = sort_of(&app, pane);
    assert!(own.folders_first);
    assert_eq!(own.hidden_place, HiddenPlace::Among);
    // Changed there, the settings change, and every folder without its own
    // follows; the one that remembers keeps its own.
    run(&app, "sort", serde_json::json!({ "hidden_place": "last" }));
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while sort_of(&app, pane).hidden_place != HiddenPlace::Last {
        assert!(std::time::Instant::now() < deadline, "the setting applied");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        app.settings.get::<String>(HIDDEN_PLACE).as_deref(),
        Some("last")
    );
    navigate(&app, &sorted);
    let shown = sort_of(&app, pane);
    assert!(!shown.folders_first);
    assert_eq!(shown.hidden_place, HiddenPlace::First);

    // Forgotten: the settings at once.
    run(&app, "remember_order", serde_json::json!({ "on": false }));
    let own = sort_of(&app, pane);
    assert!(own.folders_first);
    assert_eq!(own.hidden_place, HiddenPlace::Last);
}

/// Another pane showing the folder shows it so, and hears of a change made
/// in the first; a pane asleep in a tab not shown shows what it remembers
/// once woken; a tab keeps its pane's own order, never the folder's.
#[test]
fn every_pane_shows_the_folder_so_and_a_tab_keeps_the_pane_s_own() {
    let dir = home_tempdir();
    tree(dir.path());
    let sorted = dir.path().join("it's sorted");
    let app = app(dir.path());
    navigate(&app, &sorted);
    let first = active(&app);
    run(&app, "remember_order", serde_json::json!({ "on": true }));
    run(&app, "sort", serde_json::json!({ "key": "modified" }));

    // The other side of a split.
    let second = app.workspace.write().add_pane();
    run(
        &app,
        "navigate",
        serde_json::json!({ "location": sorted, "pane": second }),
    );
    assert!(app.pump_until_complete(second, Duration::from_secs(10)));
    assert_eq!(sort_of(&app, second).key, SortKey::Modified);
    run(
        &app,
        "sort",
        serde_json::json!({ "key": "size", "pane": second }),
    );
    assert_eq!(
        sort_of(&app, first).key,
        SortKey::Size,
        "told in every pane"
    );

    // Changed from a tab of its own while the first sleeps.
    run(
        &app,
        "tab.new",
        serde_json::json!({ "location": sorted, "show": true }),
    );
    let third = active(&app);
    assert!(app.pump_until_complete(third, Duration::from_secs(10)));
    assert_eq!(sort_of(&app, third).key, SortKey::Size);
    run(&app, "sort", serde_json::json!({ "key": "name" }));
    run(&app, "tab.select", serde_json::json!({ "index": 0 }));
    assert!(app.pump_until_complete(first, Duration::from_secs(10)));
    assert_eq!(
        sort_of(&app, first).key,
        SortKey::Name,
        "shown as remembered once woken"
    );

    let saved = app.saved_windows();
    let tabs = &saved.windows[0].tabs;
    assert!(
        tabs.iter().all(|tab| tab.sorts.is_empty()),
        "each pane's own is a new pane's: {:?}",
        tabs.iter().map(|tab| &tab.sorts).collect::<Vec<_>>()
    );
}

/// A folder renamed takes along what it and the folders it holds
/// remember; undone, it goes back.
#[test]
fn a_folder_renamed_takes_its_order_along_and_back_when_undone() {
    let dir = home_tempdir();
    tree(dir.path());
    let sorted = dir.path().join("it's sorted");
    let inside = sorted.join("inside");
    let app = app(dir.path());
    navigate(&app, &inside);
    run(&app, "remember_order", serde_json::json!({}));
    run(&app, "sort", serde_json::json!({ "key": "modified" }));
    navigate(&app, &sorted);
    run(&app, "remember_order", serde_json::json!({}));
    run(&app, "sort", serde_json::json!({ "key": "size" }));
    navigate(&app, dir.path());

    let renamed = dir.path().join("now named so");
    let plan = common::plan(
        &app,
        "rename",
        serde_json::json!({ "entries": [sorted], "new_name": "now named so" }),
    );
    common::apply(&app, &plan);
    assert_eq!(remembered(&app, &sorted), None);
    assert_eq!(remembered(&app, &inside), None);
    assert_eq!(
        remembered(&app, &renamed).map(|o| o.key),
        Some(SortKey::Size)
    );
    assert_eq!(
        remembered(&app, &renamed.join("inside")).map(|o| o.key),
        Some(SortKey::Modified)
    );
    navigate(&app, &renamed);
    assert_eq!(sort_of(&app, active(&app)).key, SortKey::Size);

    navigate(&app, dir.path());
    let undone = app
        .executor
        .undo_blocking(app.lifetime())
        .expect("something to undo");
    assert!(undone.error.is_none(), "{:?}", undone.error);
    assert_eq!(
        remembered(&app, &sorted).map(|o| o.key),
        Some(SortKey::Size)
    );
    assert_eq!(
        remembered(&app, &inside).map(|o| o.key),
        Some(SortKey::Modified)
    );
}

/// A column beside the pane is in its own folder's order (ADR-132): the
/// one it remembers, else the pane's own, so none moves as the pane goes
/// from one to the next; the folder shown in its own.
#[test]
fn each_column_is_in_its_own_folder_s_order() {
    let dir = home_tempdir();
    tree(dir.path());
    let (sorted, inside) = (
        dir.path().join("it's sorted"),
        dir.path().join("it's sorted/inside"),
    );
    let app = app(dir.path());
    navigate(&app, &sorted);
    let pane = active(&app);
    run(&app, "remember_order", serde_json::json!({}));
    run(
        &app,
        "sort",
        serde_json::json!({ "key": "size", "ascending": false }),
    );
    // Into the folder below, the one above kept as a column.
    navigate(&app, &inside);
    let (root, above) = (
        Location::from_path(dir.path()),
        Location::from_path(&sorted),
    );
    app.keep_locations(pane, &[root.clone(), above.clone()]);
    let ws = app.workspace.read();
    let p = ws.pane(pane).unwrap();
    assert_eq!(p.sort.key, SortKey::Name, "the pane's own, below");
    assert_eq!(p.kept_sorting(&above).spec.key, SortKey::Size, "its own");
    assert_eq!(
        p.kept_sorting(&root).spec.key,
        SortKey::Name,
        "the pane's own"
    );
    drop(ws);

    // Back up: the column of the folder left is in the pane's own order.
    navigate(&app, &sorted);
    let inner = Location::from_path(&inside);
    app.keep_locations(pane, &[root.clone(), inner.clone()]);
    let ws = app.workspace.read();
    let p = ws.pane(pane).unwrap();
    assert_eq!(p.sort.key, SortKey::Size, "the folder's, shown");
    assert_eq!(p.kept_sorting(&inner).spec.key, SortKey::Name);
    assert_eq!(p.kept_sorting(&root).spec.key, SortKey::Name);
}

/// Remembered with the view it is shown in, where a folder may remember
/// it (the shell gives the one shown); a view of the pane's own (the
/// columns) is not remembered.
#[test]
fn a_folder_remembers_the_view_it_is_shown_in() {
    use skwir_core::registry::ViewSpec;
    let dir = home_tempdir();
    tree(dir.path());
    let sorted = dir.path().join("it's sorted");
    let app = app(dir.path());
    let revision = std::sync::Arc::default();
    app.registry.views.add(
        "test",
        ViewSpec::named(
            "grid",
            Words::as_written("Grid"),
            "grid",
            std::sync::Arc::clone(&revision),
        )
        .remembered(),
    );
    app.registry.views.add(
        "test",
        ViewSpec::named("columns", Words::as_written("Columns"), "columns", revision),
    );
    navigate(&app, &sorted);
    let pane = active(&app);
    run(
        &app,
        "remember_order",
        serde_json::json!({ "view": "columns" }),
    );
    let at = Location::from_path(&sorted);
    assert_eq!(
        app.workspace.read().orders(false).view_of(&at),
        None,
        "the pane's"
    );
    assert!(app.remember_view(pane, "grid"));
    assert_eq!(
        app.workspace.read().orders(false).view_of(&at).as_deref(),
        Some("grid")
    );
    assert_eq!(
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .place_view()
            .map(|view| &**view),
        Some("grid")
    );
    assert!(!app.remember_view(pane, "columns"));
    run(&app, "remember_order", serde_json::json!({ "on": false }));
    assert!(!app.remember_view(pane, "grid"), "nothing remembered");
    assert_eq!(app.workspace.read().pane(pane).unwrap().place_view(), None);
}

/// The windows answering other programs' dialogs list files their own way
/// (ADR-145): the first starts as the user's window used last lists them,
/// the next as the last dialog was left; their order, hidden files and
/// folders first are theirs, the user's untouched; and what a folder
/// remembers in a dialog is the dialogs', apart from the user's windows'.
#[test]
fn a_dialog_lists_files_its_own_way() {
    let dir = home_tempdir();
    tree(dir.path());
    let (sorted, plain) = (
        dir.path().join("it's sorted"),
        dir.path().join("plain folder"),
    );
    let app = app(dir.path());
    navigate(&app, &sorted);
    let own = active(&app);
    run(
        &app,
        "sort",
        serde_json::json!({ "key": "size", "ascending": false }),
    );

    let (_, _, dialog) = app.open_dialog_window(Location::from_path(&plain)).unwrap();
    assert!(app.workspace.read().is_dialogs(dialog));
    let first = sort_of(&app, dialog);
    assert_eq!((first.key, first.ascending), by_size(), "the user's order");
    run(
        &app,
        "sort",
        serde_json::json!({ "key": "modified", "pane": dialog }),
    );
    run(&app, "toggle_hidden", serde_json::json!({ "pane": dialog }));
    run(
        &app,
        "sort",
        serde_json::json!({ "folders_first": false, "pane": dialog }),
    );
    let left = sort_of(&app, dialog);
    assert!(left.key == SortKey::Modified && left.show_hidden && !left.folders_first);
    let mine = sort_of(&app, own);
    assert!(
        mine.key == SortKey::Size && !mine.show_hidden && mine.folders_first,
        "the user's pane untouched: {mine:?}"
    );
    assert!(
        app.settings
            .get::<bool>(skwir_core::location::FOLDERS_FIRST)
            .unwrap_or(true),
        "the user's setting untouched"
    );
    assert_eq!(
        app.settings
            .get::<SortSpec>(skwir_core::orders::DIALOG_ORDER),
        Some(left),
        "kept for the next start"
    );

    let (_, _, next) = app.open_dialog_window(Location::from_path(&plain)).unwrap();
    assert_eq!(sort_of(&app, next), left, "as the last was left");
    navigate(&app, &sorted);
    run(&app, "remember_order", serde_json::json!({ "pane": next }));
    let at = Location::from_path(&sorted);
    let ws = app.workspace.read();
    assert!(ws.orders(true).of(&at).is_some(), "the dialogs'");
    assert!(
        ws.orders(false).of(&at).is_none(),
        "not the user's windows'"
    );
    assert!(!ws.pane(own).unwrap().keeps_order());
}

/// A window Skwir opens itself starts in the order the last pane changed
/// in one of the user's was left in: its sort, its groups and hidden files
/// (ADR-130, 11, amended; issue #41). Kept for the next start, where the
/// window the workspace starts with takes it before anything is listed.
/// Off (`orders::NEW_WINDOWS_KEEP`), such a window starts as a new pane
/// does, folders first the user's either way; a window opened from a pane
/// takes that pane's whatever the switch says (amended 2026-12-12).
#[test]
fn a_new_window_starts_in_the_order_the_last_was_left_in() {
    let dir = home_tempdir();
    tree(dir.path());
    let plain = dir.path().join("plain folder");
    let config = || {
        let mut config = AppConfig::ephemeral(dir.path());
        config.settings_path = Some(dir.path().join("settings.toml"));
        config
    };
    let app = App::new(config()).unwrap();
    assert_eq!(sort_of(&app, active(&app)), SortSpec::default());
    navigate(&app, &plain);
    run(
        &app,
        "sort",
        serde_json::json!({ "key": "size", "ascending": false }),
    );
    run(&app, "group", serde_json::json!({ "by": "kind" }));
    run(&app, "toggle_hidden", serde_json::json!({}));
    let left = sort_of(&app, active(&app));
    assert!(left.show_hidden && left.group == GroupBy::Key(SortKey::Kind));
    assert_eq!((left.key, left.ascending), by_size());

    let (_, _, opened) = app.open_window(Location::from_path(&plain)).unwrap();
    assert_eq!(sort_of(&app, opened), left, "as the last was left");
    assert_eq!(
        app.settings.get::<SortSpec>(WINDOW_ORDER),
        Some(left),
        "kept for the next start"
    );
    let (_, _, dialog) = app.open_dialog_window(Location::from_path(&plain)).unwrap();
    run(&app, "toggle_hidden", serde_json::json!({ "pane": dialog }));
    assert_eq!(
        app.settings.get::<SortSpec>(WINDOW_ORDER),
        Some(left),
        "a dialog's change is the dialogs' alone"
    );
    drop(app);

    let next = App::new(config()).unwrap();
    let first = active(&next);
    assert_eq!(sort_of(&next, first), left, "the first window too");
    next.settings
        .set(NEW_WINDOWS_KEEP, toml::Value::Boolean(false));
    next.settings.save().unwrap();
    let (_, _, plain_window) = next.open_window(Location::from_path(&plain)).unwrap();
    assert_eq!(sort_of(&next, plain_window), SortSpec::default(), "off");
    let (_, _, from_pane) = next
        .new_window(Some(first), Some(Location::from_path(&plain)))
        .unwrap();
    assert_eq!(
        sort_of(&next, from_pane),
        left,
        "a window opened from a pane takes its order, off too"
    );
    drop(next);

    let off = App::new(config()).unwrap();
    assert_eq!(
        sort_of(&off, active(&off)),
        SortSpec::default(),
        "off at the start"
    );
}

/// The next window takes what changed a pane's own order alone (ADR-130,
/// 11, amended): a change a folder that remembers its order takes
/// (ADR-132), the pane's own set aside meanwhile, leaves it as the last
/// change of a pane's own made it, and so does one of the Folders pane
/// (ADR-154), which lists no window's files; hidden files, the pane's
/// own wherever it is, are noted.
#[test]
fn only_a_pane_s_own_order_changed_is_the_next_window_s() {
    let dir = home_tempdir();
    tree(dir.path());
    let (sorted, plain) = (
        dir.path().join("it's sorted"),
        dir.path().join("plain folder"),
    );
    let app = app(dir.path());
    let first = active(&app);
    navigate(&app, &sorted);
    run(&app, "remember_order", serde_json::json!({}));
    let kept = || app.workspace.read().window_order_kept();
    // The last change of a pane's own: largest first, in another window.
    let (window, _, other) = app.open_window(Location::from_path(&plain)).unwrap();
    run(
        &app,
        "sort",
        serde_json::json!({ "pane": other, "key": "size", "ascending": false }),
    );
    let left = sort_of(&app, other);
    assert_eq!((left.key, left.ascending), by_size());
    assert_eq!(kept(), Some(left));

    // The folder's, its pane's own (by name) set aside: not noted.
    run(
        &app,
        "sort",
        serde_json::json!({ "pane": first, "key": "modified" }),
    );
    run(
        &app,
        "group",
        serde_json::json!({ "pane": first, "by": "kind" }),
    );
    assert_eq!(
        remembered(&app, &sorted).map(|order| order.key),
        Some(SortKey::Modified)
    );
    assert_eq!(kept(), Some(left), "the folder's order, not the pane's own");

    // The tree's order is no window's.
    let tree = app.show_folders(window, false).unwrap();
    run(
        &app,
        "sort",
        serde_json::json!({ "pane": tree, "key": "modified" }),
    );
    run(&app, "toggle_hidden", serde_json::json!({ "pane": tree }));
    assert_eq!(kept(), Some(left), "the Folders pane's");

    // Hidden files are the pane's own, in a folder that remembers too.
    run(&app, "toggle_hidden", serde_json::json!({ "pane": first }));
    let own = app.workspace.read().pane(first).unwrap().own_sort();
    assert!(own.show_hidden);
    assert_eq!(own.key, SortKey::Name, "the pane's own, set aside");
    assert_eq!(kept(), Some(own));
}

/// A folder a dialog remembers, moved by another program while a pane
/// shows it, takes along what the dialogs remember of it (ADR-145, 2),
/// though no place remembers an order in the user's windows; a new folder
/// at its old name remembers nothing.
#[cfg(target_os = "linux")]
#[test]
fn a_folder_moved_elsewhere_takes_along_what_the_dialogs_remember() {
    let dir = home_tempdir();
    tree(dir.path());
    let sorted = dir.path().join("it's sorted");
    let app = app(dir.path());
    let (_, _, dialog) = app
        .open_dialog_window(Location::from_path(&sorted))
        .unwrap();
    assert!(app.pump_until_complete(dialog, Duration::from_secs(10)));
    run(
        &app,
        "remember_order",
        serde_json::json!({ "pane": dialog }),
    );
    run(
        &app,
        "sort",
        serde_json::json!({ "key": "size", "pane": dialog }),
    );
    assert!(app.workspace.read().orders(false).is_empty());

    let moved = dir.path().join("it’s moved, été");
    std::fs::rename(&sorted, &moved).unwrap();
    std::fs::create_dir(&sorted).unwrap();
    let at = Location::from_path(&moved);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while app.workspace.read().pane(dialog).unwrap().location() != Some(&at) {
        assert!(std::time::Instant::now() < deadline, "never shown moved");
        app.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    let ws = app.workspace.read();
    let dialogs = ws.orders(true);
    assert_eq!(dialogs.of(&at).map(|o| o.key), Some(SortKey::Size));
    assert_eq!(dialogs.of(&Location::from_path(&sorted)), None);
}

/// A dialog's button showing companions shows its hidden files as the
/// next dialog's too, as Show hidden files there does (ADR-145); the
/// companions' setting is the user's one, every window's.
#[test]
fn a_dialog_showing_companions_keeps_its_hidden_files_for_the_next() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    let (_, _, dialog) = app
        .open_dialog_window(Location::from_path(dir.path()))
        .unwrap();
    assert!(!sort_of(&app, dialog).show_hidden);
    run(
        &app,
        "show_companions",
        serde_json::json!({ "pane": dialog }),
    );
    assert!(sort_of(&app, dialog).show_hidden);
    assert!(
        app.settings
            .get::<SortSpec>(skwir_core::orders::DIALOG_ORDER)
            .is_some_and(|kept| kept.show_hidden),
        "kept for the next dialog"
    );
    assert!(app.companions.shown(), "the user's setting, on");
    let (_, _, next) = app
        .open_dialog_window(Location::from_path(dir.path()))
        .unwrap();
    assert!(sort_of(&app, next).show_hidden);
}

/// `ranked:` lists nothing and asks to be shown best first, as a search
/// by meaning does (`LocationProvider::order`).
struct Ranked;

struct RankedOpen {
    location: Location,
    rx: crossbeam_channel::Receiver<skwir_core::location::ListingEvent>,
    _sink: skwir_core::location::EventSink,
}

impl skwir_core::location::OpenLocation for RankedOpen {
    fn location(&self) -> &Location {
        &self.location
    }
    fn events(&self) -> &crossbeam_channel::Receiver<skwir_core::location::ListingEvent> {
        &self.rx
    }
    fn hydrate(&self, _: &[skwir_core::entry::EntryId], _: skwir_core::scheduler::Priority) {}
    fn path_of(&self, _: skwir_core::entry::EntryId) -> Option<std::path::PathBuf> {
        None
    }
    fn refresh(&self) {}
    fn close(&self) {}
}

impl skwir_core::location::LocationProvider for Ranked {
    fn scheme(&self) -> &'static str {
        "ranked"
    }
    fn open(
        &self,
        location: &Location,
        ctx: skwir_core::location::OpenContext,
    ) -> anyhow::Result<std::sync::Arc<dyn skwir_core::location::OpenLocation>> {
        let (sink, rx) = ctx.channel();
        sink.send(skwir_core::location::ListingEvent::Complete);
        Ok(std::sync::Arc::new(RankedOpen {
            location: location.clone(),
            rx,
            _sink: sink,
        }))
    }
    fn order(&self, _: &Location) -> Option<Order> {
        Some(best_first())
    }
    fn searches(&self, location: &Location) -> bool {
        location.rest.starts_with('?')
    }
}

fn best_first() -> Order {
    Order {
        key: SortKey::Score,
        ascending: false,
        group: GroupBy::None,
        group_ascending: true,
        folders_first: None,
        hidden_place: None,
    }
}

fn show(app: &App, location: &str) {
    run(app, "navigate", serde_json::json!({ "location": location }));
    assert!(app.pump_until_complete(active(app), Duration::from_secs(10)));
}

/// A location that asks an order opens in it, its pane's own set aside;
/// a sort chosen there stays the pane's while it shows it, remembered by
/// no place and written nowhere; elsewhere the pane's own comes back, and
/// Back opens it in the order it asks again.
#[test]
fn a_location_that_asks_an_order_opens_in_it_and_remembers_none() {
    let dir = home_tempdir();
    tree(dir.path());
    let plain = dir.path().join("plain folder");
    let app = app(dir.path());
    app.register_provider("test", std::sync::Arc::new(Ranked));
    navigate(&app, &plain);
    let pane = active(&app);
    run(
        &app,
        "sort",
        serde_json::json!({ "key": "size", "ascending": false }),
    );
    let own = sort_of(&app, pane);
    let ranked = "ranked:l'été \"bills\"";

    show(&app, ranked);
    assert_eq!(Order::sorted(sort_of(&app, pane)), best_first());
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert!(p.shows_located() && !p.keeps_order());
        assert_eq!(p.own_sort(), own, "its own set aside, kept for its tab");
    }
    // Sorted otherwise there: the pane's, not the place's.
    run(&app, "sort", serde_json::json!({ "key": "name" }));
    assert_eq!(sort_of(&app, pane).key, SortKey::Name);
    assert_eq!(
        app.workspace
            .read()
            .orders(false)
            .of(&Location::parse(ranked)),
        None
    );
    let kept = app.settings.get::<toml::Value>(ORDERS);
    assert!(
        kept.as_ref()
            .and_then(toml::Value::as_array)
            .is_none_or(Vec::is_empty),
        "nothing written: {kept:?}"
    );

    navigate(&app, &plain);
    assert_eq!(sort_of(&app, pane), own);
    assert!(!app.workspace.read().pane(pane).unwrap().shows_located());

    run(&app, "back", serde_json::json!({}));
    assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
    assert_eq!(
        app.workspace.read().pane(pane).unwrap().location(),
        Some(&Location::parse(ranked))
    );
    assert_eq!(Order::sorted(sort_of(&app, pane)), best_first());
    assert_eq!(app.workspace.read().pane(pane).unwrap().own_sort(), own);
}

/// Between two parts of one place that ask the same order, the one chosen
/// meanwhile stays; elsewhere the pane's own comes back, and another search
/// is in the order it asks.
#[test]
fn an_order_chosen_in_a_place_stays_between_its_parts() {
    let dir = home_tempdir();
    tree(dir.path());
    let plain = dir.path().join("plain folder");
    let app = app(dir.path());
    app.register_provider("test", std::sync::Arc::new(Ranked));
    navigate(&app, &plain);
    let pane = active(&app);
    let own = sort_of(&app, pane);
    let by_size = serde_json::json!({ "key": "size", "ascending": false });
    let size = |app: &App| {
        let sort = sort_of(app, pane);
        (sort.key, sort.ascending) == (SortKey::Size, false)
    };

    show(&app, "ranked:");
    run(&app, "sort", by_size.clone());
    for part in ["ranked:/one", "ranked:/two", "ranked:"] {
        show(&app, part);
        assert!(size(&app), "{part}");
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert!(p.shows_located() && p.own_sort() == own, "{part}");
    }
    navigate(&app, &plain);
    assert_eq!(sort_of(&app, pane), own);
    show(&app, "ranked:/one");
    assert_eq!(Order::sorted(sort_of(&app, pane)), best_first());

    show(&app, "ranked:?bills");
    run(&app, "sort", by_size);
    show(&app, "ranked:?letters");
    assert_eq!(Order::sorted(sort_of(&app, pane)), best_first());
}
