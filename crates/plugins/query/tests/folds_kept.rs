//! The groups folded are kept with the order they fold (ADR-131, 2,
//! amended 2027-01-02): a folder's with the order it remembers, the
//! pane's own with its tab, a saved search's with it, none carried from
//! one to another.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::command::Invocation;
use skwir_core::location::Location;
use skwir_core::workspace::{Pane, PaneId};

fn pump_until(app: &App, pane: PaneId, what: impl Fn(&Pane) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.pump();
        if app.workspace.read().pane(pane).is_some_and(&what) {
            return;
        }
        assert!(Instant::now() < deadline, "the pane never showed it");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn run(app: &App, command: &str, args: &serde_json::Value) {
    app.dispatch(&Invocation::with_args(command, args))
        .unwrap_or_else(|e| panic!("{command} {args}: {e:#}"));
}

/// Its groups are made, of all it lists.
fn grouped(p: &Pane) -> bool {
    p.listing.is_complete() && !p.listing.is_sorting() && !p.groups().is_empty()
}

fn group_by(app: &App, pane: PaneId, by: &str) {
    run(app, "group", &serde_json::json!({ "by": by }));
    pump_until(app, pane, grouped);
}

/// The headings of the groups folded, those that show none of their files.
fn folded(app: &App, pane: PaneId) -> Vec<String> {
    let ws = app.workspace.read();
    let pane = ws.pane(pane).unwrap();
    let groups = pane.groups();
    groups
        .iter()
        .filter(|span| span.len == 0 && span.count > 0)
        .map(|span| span.group.as_ref().unwrap().label.to_string())
        .collect()
}

fn fold(app: &App, pane: PaneId, label: &str) {
    let at = {
        let ws = app.workspace.read();
        let groups = ws.pane(pane).unwrap().groups();
        let named = |span: &skwir_core::grouping::Span| {
            span.group.as_ref().is_some_and(|g| &*g.label == label)
        };
        groups.iter().position(named).unwrap()
    };
    run(
        app,
        "group_fold",
        &serde_json::json!({ "group": at, "mode": "fold", "pane": pane }),
    );
}

/// Show `to`, a folder without the filter a search left carries into it.
fn go(app: &App, pane: PaneId, to: &Path) {
    app.navigate(pane, &Location::from_path(to)).unwrap();
    run(app, "filter", &serde_json::json!({ "pane": pane }));
    pump_until(app, pane, grouped_or_not);
}

fn grouped_or_not(p: &Pane) -> bool {
    p.listing.is_complete()
        && !p.listing.is_sorting()
        && (p.sort.group_key().is_none() || !p.groups().is_empty())
}

fn new_app(state: &Path) -> Arc<App> {
    let app = App::new(AppConfig::ephemeral(state.to_path_buf())).unwrap();
    app.plugins
        .add(Arc::new(skwir_plugin_query::QueryPlugin::default()), &app);
    app
}

/// An app, the pane it shows, and two folders of two pictures and a text.
fn setting(tmp: &Path) -> (Arc<App>, PaneId, PathBuf, PathBuf) {
    let app = new_app(&tmp.join("state"));
    let (a, b) = (tmp.join("field guide"), tmp.join("it's plain"));
    for dir in [&a, &b] {
        std::fs::create_dir(dir).unwrap();
        for name in ["dunes.jpg", "aurora.png", "packing list.txt"] {
            std::fs::write(dir.join(name), name).unwrap();
        }
    }
    let pane = app.workspace.read().active_id();
    (app, pane, a, b)
}

const NONE: [&str; 0] = [];

#[test]
fn a_folder_that_remembers_its_order_keeps_its_folds_to_itself() {
    let tmp = tempfile::tempdir().unwrap();
    let (app, pane, a, b) = setting(tmp.path());
    go(&app, pane, &a);
    group_by(&app, pane, "kind");
    run(&app, "remember_order", &serde_json::json!({ "on": true }));
    fold(&app, pane, "Images");
    assert_eq!(folded(&app, pane), ["Images"]);
    go(&app, pane, &b);
    assert_eq!(folded(&app, pane), NONE, "the other folder folds nothing");
    go(&app, pane, &a);
    assert_eq!(folded(&app, pane), ["Images"]);
    // Grouped by another criterion there, nothing is folded any more.
    group_by(&app, pane, "extension");
    group_by(&app, pane, "kind");
    assert_eq!(folded(&app, pane), NONE);
}

#[test]
fn what_was_folded_before_a_folder_remembers_is_remembered_with_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (app, pane, a, b) = setting(tmp.path());
    go(&app, pane, &a);
    group_by(&app, pane, "kind");
    fold(&app, pane, "Images");
    run(&app, "remember_order", &serde_json::json!({ "on": true }));
    assert_eq!(folded(&app, pane), ["Images"]);
    go(&app, pane, &b);
    run(
        &app,
        "group_fold",
        &serde_json::json!({ "mode": "unfold_all" }),
    );
    assert_eq!(folded(&app, pane), NONE);
    go(&app, pane, &a);
    assert_eq!(folded(&app, pane), ["Images"]);
    // Forgotten, the pane's own are back: none.
    run(&app, "remember_order", &serde_json::json!({ "on": false }));
    pump_until(&app, pane, grouped);
    assert_eq!(folded(&app, pane), NONE);
}

#[test]
fn the_pane_s_own_folds_come_back_after_a_folder_grouped_otherwise() {
    let tmp = tempfile::tempdir().unwrap();
    let (app, pane, a, b) = setting(tmp.path());
    go(&app, pane, &a);
    group_by(&app, pane, "type");
    run(&app, "remember_order", &serde_json::json!({ "on": true }));
    go(&app, pane, &b);
    group_by(&app, pane, "kind");
    fold(&app, pane, "Images");
    go(&app, pane, &a);
    assert_eq!(folded(&app, pane), NONE);
    go(&app, pane, &b);
    assert_eq!(folded(&app, pane), ["Images"], "the pane's own are back");
}

#[test]
fn a_tab_restored_has_its_folds_with_no_filter_to_restore() {
    let tmp = tempfile::tempdir().unwrap();
    let (app, pane, a, _) = setting(tmp.path());
    go(&app, pane, &a);
    group_by(&app, pane, "kind");
    fold(&app, pane, "Images");
    // As the state file keeps them.
    let written = toml::to_string(&app.saved_windows()).unwrap();
    let next = new_app(&tmp.path().join("next state"));
    assert!(next.restore_windows(&toml::from_str(&written).unwrap()));
    next.resume_shown().unwrap();
    let pane = next.workspace.read().active_id();
    pump_until(&next, pane, grouped);
    assert_eq!(folded(&next, pane), ["Images"]);
}

#[test]
fn a_saved_search_opens_with_its_folds_and_leaves_the_pane_its_own() {
    let tmp = tempfile::tempdir().unwrap();
    let (app, pane, a, b) = setting(tmp.path());
    go(&app, pane, &b);
    group_by(&app, pane, "kind");
    let root = skwir_core::os_path::PathArg::from(a);
    run(
        &app,
        "query.search",
        &serde_json::json!({ "expr": "size>=0", "root": root, "pane": pane }),
    );
    pump_until(&app, pane, grouped);
    fold(&app, pane, "Images");
    let search = app.pane_location(pane).unwrap();
    // Another search saved from here takes none of what this one folds.
    run(
        &app,
        "query.save",
        &serde_json::json!({ "expr": "ext:txt" }),
    );
    run(&app, "query.save", &serde_json::json!({}));
    let of = |app: &App, expr: &str| {
        let saved = skwir_plugin_query::saved(app);
        saved.into_iter().find(|s| s.expr == expr).map(|s| s.folded)
    };
    assert_eq!(of(&app, "ext:txt"), Some(None));
    let kept = of(&app, &search.rest).unwrap().expect("its folds are kept");
    assert!(kept.groups.contains("kind:image"), "{kept:?}");

    run(
        &app,
        "group_fold",
        &serde_json::json!({ "mode": "unfold_all" }),
    );
    go(&app, pane, &b);
    assert_eq!(folded(&app, pane), NONE);
    app.navigate(pane, &search).unwrap();
    pump_until(&app, pane, grouped);
    assert_eq!(folded(&app, pane), ["Images"]);
    go(&app, pane, &b);
    assert_eq!(folded(&app, pane), NONE, "the pane's own after it");

    // Renamed it keeps them, and so it does removed then put back.
    run(
        &app,
        "query.rename",
        &serde_json::json!({ "expr": search.rest, "name": "pictures" }),
    );
    assert_eq!(of(&app, &search.rest), Some(Some(kept.clone())));
    run(
        &app,
        "query.forget",
        &serde_json::json!({ "expr": search.rest }),
    );
    assert_eq!(of(&app, &search.rest), None);
    let undo = app
        .take_notifications()
        .into_iter()
        .flat_map(|n| n.actions)
        .find(|a| &*a.command.name == "query.save")
        .expect("Undo is offered");
    app.dispatch(&undo.command).unwrap();
    assert_eq!(of(&app, &search.rest), Some(Some(kept)));
}
