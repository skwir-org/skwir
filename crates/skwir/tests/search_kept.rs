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
