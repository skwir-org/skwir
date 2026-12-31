//! A search left is kept for Back (ADR-166): shown again as it stands at
//! once, then found again in place; the nearest search each side of the
//! step shown alone, let go of with the plugin.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::command::Invocation;
use skwir_core::location::Location;
use skwir_core::workspace::{Pane, PaneId};

fn app(state: &Path) -> Arc<App> {
    let app = App::new(AppConfig::ephemeral(state)).unwrap();
    app.plugins
        .add(Arc::new(skwir_plugin_query::QueryPlugin::default()), &app);
    app
}

fn pump_until(app: &App, pane: PaneId, what: impl Fn(&Pane) -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.pump();
        if app.workspace.read().pane(pane).is_some_and(&what) {
            return true;
        }
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Go to `location`, and keep what the window's view would (nothing
/// beside it): what a sync of the window asks.
fn go(app: &App, pane: PaneId, location: &Location) {
    app.navigate(pane, location).unwrap();
    app.keep_locations(pane, &[]);
}

fn back(app: &App, pane: PaneId) {
    app.dispatch(&Invocation::with_args(
        "back",
        &serde_json::json!({ "pane": pane }),
    ))
    .unwrap();
    app.keep_locations(pane, &[]);
}

fn names(app: &App, pane: PaneId) -> Vec<String> {
    let ws = app.workspace.read();
    let mut names: Vec<String> = ws
        .pane(pane)
        .unwrap()
        .listing
        .iter()
        .map(|e| e.name.to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn kept(app: &App, pane: PaneId) -> Vec<Location> {
    app.workspace
        .read()
        .pane(pane)
        .unwrap()
        .searches_left()
        .cloned()
        .collect()
}

#[test]
fn a_search_left_is_shown_again_at_once_then_found_again() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(&tmp.path().join("state"));
    let root = tmp.path().join("field guide d'été");
    std::fs::create_dir_all(root.join("sketches ü")).unwrap();
    for name in ["dunes 'a'.txt", "sketches ü/aurora.txt", "list.md"] {
        std::fs::write(root.join(name), name).unwrap();
    }
    let pane = app.workspace.read().active_id();
    let folder = Location::from_path(&root);
    let search = skwir_plugin_query::location_for("ext:txt", Some(&root));
    go(&app, pane, &folder);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    go(&app, pane, &search);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(names(&app, pane), ["aurora.txt", "dunes 'a'.txt"]);

    // Into a folder it found: the search is kept.
    go(&app, pane, &Location::from_path(root.join("sketches ü")));
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(kept(&app, pane), std::slice::from_ref(&search));

    // Another program changes what it would find, unwatched.
    std::fs::remove_file(root.join("dunes 'a'.txt")).unwrap();
    std::fs::write(root.join("new  ü.txt"), "x").unwrap();

    // Back: shown whole at once, as it stood, before any pump.
    back(&app, pane);
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert_eq!(p.location(), Some(&search));
        assert!(p.listing.is_complete(), "shown as it stood, whole");
    }
    assert_eq!(names(&app, pane), ["aurora.txt", "dunes 'a'.txt"]);
    assert!(kept(&app, pane).is_empty(), "shown, no more left");
    // Then found again in place.
    assert!(
        pump_until(&app, pane, |_| names(&app, pane)
            == ["aurora.txt", "new  ü.txt"]),
        "found again: {:?}",
        names(&app, pane)
    );
}

#[test]
fn the_nearest_search_each_side_is_kept_and_let_go_of_with_the_plugin() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(&tmp.path().join("state"));
    let root = tmp.path().join("root");
    std::fs::create_dir_all(root.join("a")).unwrap();
    std::fs::write(root.join("a/one.txt"), "x").unwrap();
    let pane = app.workspace.read().active_id();
    let shown = |app: &App| {
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .location()
            .cloned()
            .unwrap()
    };
    // Each as the pane shows it (a search from a search narrows it).
    let mut searches = Vec::new();
    for expr in ["ext:txt", "one"] {
        go(
            &app,
            pane,
            &skwir_plugin_query::location_for(expr, Some(&root)),
        );
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        searches.push(shown(&app));
    }
    let [first, second] = <[Location; 2]>::try_from(searches).unwrap();
    go(&app, pane, &Location::from_path(root.join("a")));
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    // The nearest behind alone: the first is let go of.
    assert_eq!(kept(&app, pane), std::slice::from_ref(&second));

    // Back to the second: the folder is no search, nothing kept; back
    // again to the first: the second is kept ahead.
    back(&app, pane);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    back(&app, pane);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(shown(&app), first);
    assert_eq!(kept(&app, pane), std::slice::from_ref(&second));

    // Turned off, the plugin's searches are let go of.
    assert!(app.plugins.set_enabled("query", false, &app));
    assert!(kept(&app, pane).is_empty());
}

/// A search typed again (or picked from the recent searches) while kept is
/// the one kept, shown at once, as Back shows it (ADR-166, 6).
#[test]
fn a_search_typed_again_is_the_one_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(&tmp.path().join("state"));
    let root = tmp.path().join("l'été");
    std::fs::create_dir_all(root.join("a")).unwrap();
    std::fs::write(root.join("a/one ü.txt"), "x").unwrap();
    let pane = app.workspace.read().active_id();
    let search = skwir_plugin_query::location_for("ext:txt", Some(&root));
    go(&app, pane, &search);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let listing = app.workspace.read().pane(pane).unwrap().listing.id();
    go(&app, pane, &Location::from_path(root.join("a")));
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));

    go(&app, pane, &search);
    let ws = app.workspace.read();
    let p = ws.pane(pane).unwrap();
    assert_eq!(p.listing.id(), listing, "the listing kept");
    assert!(p.listing.is_complete());
    assert_eq!(p.history.len(), 3, "a step of its own");
}

/// A search shown in a tab that sleeps is kept as a search left is
/// (ADR-166, 4, amended): its tab shown again draws it as it stood, at
/// once, then finds it again in place (#62).
#[test]
fn a_sleeping_tab_keeps_its_search() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(&tmp.path().join("state"));
    let root = tmp.path().join("carnet d'août");
    std::fs::create_dir_all(root.join("ébauches")).unwrap();
    for name in ["dune 'b'.txt", "ébauches/aube.txt", "notes.md"] {
        std::fs::write(root.join(name), name).unwrap();
    }
    let pane = app.workspace.read().active_id();
    let search = skwir_plugin_query::location_for("ext:txt", Some(&root));
    go(&app, pane, &search);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(names(&app, pane), ["aube.txt", "dune 'b'.txt"]);

    // Another tab: this one sleeps, its search kept open.
    app.dispatch(&Invocation::with_args(
        "tab.new",
        &serde_json::json!({ "location": root }),
    ))
    .unwrap();
    let other = app.workspace.read().active_id();
    assert_ne!(other, pane);
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert!(p.is_dormant(), "its tab sleeps");
        assert!(p.listing.is_empty(), "it shows nothing while asleep");
    }
    assert_eq!(kept(&app, pane), std::slice::from_ref(&search));

    std::fs::remove_file(root.join("dune 'b'.txt")).unwrap();
    std::fs::write(root.join("neuf  ü.txt"), "x").unwrap();

    // Shown again: drawn whole at once, as it stood, then found again.
    app.dispatch(&Invocation::with_args(
        "tab.select",
        &serde_json::json!({ "index": 0 }),
    ))
    .unwrap();
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert_eq!(p.location(), Some(&search));
        assert!(p.listing.is_complete(), "shown as it stood, whole");
    }
    assert_eq!(names(&app, pane), ["aube.txt", "dune 'b'.txt"]);
    assert!(kept(&app, pane).is_empty(), "shown, no more left");
    assert!(
        pump_until(&app, pane, |_| names(&app, pane)
            == ["aube.txt", "neuf  ü.txt"]),
        "found again: {:?}",
        names(&app, pane)
    );
}

fn select_tab(app: &App, index: usize) {
    app.dispatch(&Invocation::with_args(
        "tab.select",
        &serde_json::json!({ "index": index }),
    ))
    .unwrap();
}

/// A search kept is of the hidden files switch as it was opened (ADR-166,
/// 12): a hidden file it found stays as it is found again, on its tab's
/// return, on Back and on F5.
#[test]
fn a_search_kept_finds_hidden_files_again_as_it_did() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(&tmp.path().join("state"));
    let root = tmp.path().join("carnet d'août");
    std::fs::create_dir_all(root.join("é")).unwrap();
    for name in [".caché 'c'.txt", "vu.txt"] {
        std::fs::write(root.join(name), name).unwrap();
    }
    let pane = app.workspace.read().active_id();
    app.dispatch(&Invocation::new("toggle_hidden")).unwrap();
    let search = skwir_plugin_query::location_for("ext:txt", Some(&root));
    go(&app, pane, &search);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(names(&app, pane), [".caché 'c'.txt", "vu.txt"]);

    // A file made meanwhile says when it was found again, whole: what was
    // not found again is taken out then.
    let found_again = |new: &str, how: &str| {
        let mut expected = names(&app, pane);
        expected.push(new.to_owned());
        expected.sort();
        assert!(
            pump_until(&app, pane, |p| p.listing.len() >= expected.len()),
            "{how}: {:?}",
            names(&app, pane)
        );
        // What it lost would go with the run's end, a moment later.
        let until = Instant::now() + Duration::from_millis(300);
        while Instant::now() < until {
            app.pump();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(names(&app, pane), expected, "{how}");
    };

    app.dispatch(&Invocation::with_args(
        "tab.new",
        &serde_json::json!({ "location": root }),
    ))
    .unwrap();
    std::fs::write(root.join("un.txt"), "x").unwrap();
    select_tab(&app, 0);
    found_again("un.txt", "its tab shown again");

    go(&app, pane, &Location::from_path(root.join("é")));
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    std::fs::write(root.join("deux.txt"), "x").unwrap();
    back(&app, pane);
    found_again("deux.txt", "Back");

    std::fs::write(root.join("trois.txt"), "x").unwrap();
    app.dispatch(&Invocation::with_args(
        "refresh",
        &serde_json::json!({ "pane": pane }),
    ))
    .unwrap();
    assert!(
        pump_until(&app, pane, |_| names(&app, pane)
            == [
                ".caché 'c'.txt",
                "deux.txt",
                "trois.txt",
                "un.txt",
                "vu.txt"
            ]),
        "F5: {:?}",
        names(&app, pane)
    );
}

/// The hidden files switch moved while a search is kept: shown again, it
/// is searched anew as the switch says now, never as it stood.
#[test]
fn a_search_kept_follows_the_hidden_switch_moved_meanwhile() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(&tmp.path().join("state"));
    let root = tmp.path().join("l'été");
    std::fs::create_dir_all(root.join("a")).unwrap();
    for name in [".caché.txt", "vu ü.txt"] {
        std::fs::write(root.join(name), name).unwrap();
    }
    let pane = app.workspace.read().active_id();
    let search = skwir_plugin_query::location_for("ext:txt", Some(&root));
    go(&app, pane, &search);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(names(&app, pane), ["vu ü.txt"]);
    go(&app, pane, &Location::from_path(root.join("a")));
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(kept(&app, pane), std::slice::from_ref(&search));
    app.dispatch(&Invocation::new("toggle_hidden")).unwrap();
    back(&app, pane);
    assert!(
        pump_until(&app, pane, |_| names(&app, pane)
            == [".caché.txt", "vu ü.txt"]),
        "searched anew: {:?}",
        names(&app, pane)
    );
}

/// A volume let go of takes the searches left below it (ADR-166, 11), a
/// sleeping tab's too; one of another folder stays.
#[test]
fn a_volume_let_go_of_takes_the_searches_left_there() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(&tmp.path().join("state"));
    let volume = tmp.path().join("disque d'été");
    let other = tmp.path().join("ailleurs");
    for root in [&volume, &other] {
        std::fs::create_dir_all(root).unwrap();
        std::fs::write(root.join("un ü.txt"), "x").unwrap();
    }
    let first = app.workspace.read().active_id();
    let on_volume = skwir_plugin_query::location_for("ext:txt", Some(&volume));
    go(&app, first, &on_volume);
    assert!(app.pump_until_complete(first, Duration::from_secs(5)));
    app.dispatch(&Invocation::with_args(
        "tab.new",
        &serde_json::json!({ "location": other }),
    ))
    .unwrap();
    let second = app.workspace.read().active_id();
    let elsewhere = skwir_plugin_query::location_for("ext:txt", Some(&other));
    go(&app, second, &elsewhere);
    assert!(app.pump_until_complete(second, Duration::from_secs(5)));
    go(&app, second, &Location::from_path(tmp.path()));
    assert!(app.pump_until_complete(second, Duration::from_secs(5)));
    assert_eq!(kept(&app, first), std::slice::from_ref(&on_volume));
    assert_eq!(kept(&app, second), std::slice::from_ref(&elsewhere));

    app.release(&volume, &Location::from_path(tmp.path()))
        .unwrap();
    assert!(kept(&app, first).is_empty(), "let go of with its volume");
    assert_eq!(kept(&app, second), std::slice::from_ref(&elsewhere));
}
