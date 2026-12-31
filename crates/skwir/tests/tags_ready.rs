//! The row of tags ready in the files' menu (ADR-182), where another plugin
//! says what the place shown is: none in the Trash, whose files are put
//! back or deleted.
// The freedesktop trash, and tags kept in extended attributes.
#![cfg(target_os = "linux")]

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::location::Location;
use skwir_core::workspace::PaneId;

/// The files' menu's tags at `at`, `name` selected there: those of the row,
/// then those of the submenu.
fn tags_at(app: &App, pane: PaneId, at: &Location, name: &str) -> (Vec<String>, Vec<String>) {
    app.navigate(pane, at).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
    let args = serde_json::json!({ "names": [name], "pane": pane });
    app.dispatch(&Invocation::with_args("select", &args))
        .unwrap();
    let entry = {
        let ws = app.workspace.read();
        let listing = &ws.pane(pane).unwrap().listing;
        listing.find_by_name(name.as_ref()).expect("listed").id
    };
    let args = serde_json::json!({ "ids": [entry], "pane": pane });
    app.dispatch(&Invocation::with_args("hydrate", &args))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.pump();
        let ws = app.workspace.read();
        let read = ws.pane(pane).unwrap().entry(entry);
        if read.is_some_and(|e| e.metadata.is_filled()) {
            break;
        }
        drop(ws);
        assert!(Instant::now() < deadline, "its tags never read");
        std::thread::sleep(Duration::from_millis(10));
    }
    let args = serde_json::json!({ "pane": pane });
    let Outcome::Value(answer) = app
        .dispatch(&Invocation::with_args("tags.files_menu", &args))
        .unwrap()
    else {
        panic!("an answer")
    };
    let (mut row, mut submenu) = (Vec::new(), Vec::new());
    for item in answer["items"].as_array().expect("items") {
        let tag = item["command"]["args"]["tag"].as_str().unwrap().to_owned();
        if item["submenu"].is_null() {
            row.push(tag);
        } else {
            submenu.push(tag);
        }
    }
    (row, submenu)
}

#[test]
fn no_row_of_tags_in_the_trash() {
    let tmp = common::home_tempdir();
    let root = tmp.path().join("it's a folder");
    std::fs::create_dir(&root).unwrap();
    // A name of its own: the tests share one trash.
    let mark = tmp.path().file_name().unwrap().to_string_lossy();
    let name = format!("{mark} ünïcode.txt");
    std::fs::write(root.join(&name), b"x").unwrap();
    skwir_plugin_tags::write_tags(&root.join(&name), &["Red".into()]).unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    app.plugins.add(
        Arc::new(skwir_plugin_ops_basic::OpsBasicPlugin::default()),
        &app,
    );
    app.plugins
        .add(Arc::new(skwir_plugin_trash::TrashPlugin::default()), &app);
    app.plugins
        .add(Arc::new(skwir_plugin_tags::TagsPlugin::default()), &app);
    let pane = app.workspace.read().active_id();

    let (row, submenu) = tags_at(&app, pane, &Location::from_path(&root), &name);
    assert_eq!(row.len(), 7, "{row:?}");
    assert_eq!(submenu, ["Red"]);

    let args = serde_json::json!({ "pane": pane });
    let Outcome::Plan(plan) = app
        .dispatch(&Invocation::with_args("trash", &args))
        .unwrap()
    else {
        panic!("a plan that trashes it");
    };
    let trashed = app.executor.execute_blocking(&plan, app.lifetime());
    assert!(trashed.error.is_none(), "{:?}", trashed.error);
    let (row, submenu) = tags_at(&app, pane, &Location::parse("trash:"), &name);
    assert!(row.is_empty(), "{row:?}");
    assert_eq!(submenu, ["Red"], "still given or taken there");
}
