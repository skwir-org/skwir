//! Folders the system shows by a name of their own (ADR-139, 16), as
//! Explorer or Finder names them: shown and ordered by it, titled by it,
//! found by a search of either name; their names on disk are what paths
//! and agents are given. The system's names are stood in for, installed as
//! the window's program installs what it reads of them, before any listing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use skwir_core::app::{App, AppConfig};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::folder_names::{self, Named};
use skwir_core::location::Location;

/// What the pane's search of `expr` below `root` found, relative to it.
fn search(app: &App, expr: &str, root: &Path) -> BTreeSet<PathBuf> {
    let pane = app.workspace.read().active_id();
    app.dispatch(&Invocation::with_args(
        "query.search",
        &serde_json::json!({ "expr": expr, "root": root }),
    ))
    .unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(20)));
    let Outcome::Value(answer) = app
        .dispatch(&Invocation::with_args("entries", &serde_json::json!({})))
        .unwrap()
    else {
        panic!("entries answers a value");
    };
    answer["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            Path::new(e["path"].as_str().unwrap())
                .strip_prefix(root)
                .unwrap()
                .to_path_buf()
        })
        .collect()
}

#[test]
fn a_folder_the_system_names_is_shown_ordered_and_found_by_that_name() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    for name in ["alpha", "mid", "zeta's"] {
        std::fs::create_dir_all(home.join(name)).unwrap();
    }
    // Where a search walks: the folder as the system names it, links
    // followed (a Mac's temporary folder is under a link).
    let home = skwir_core::os_path::canonical(&home).unwrap();
    let named = home.join("zeta's");
    folder_names::install(vec![Named {
        path: named.clone(),
        file: skwir_core::fs::stat::id_of(&named).unwrap(),
        shown: "Aardvark".to_owned(),
    }]);
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    app.plugins
        .add(Arc::new(skwir_plugin_query::QueryPlugin::default()), &app);
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::from_path(&home)).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        let rows: Vec<(String, String)> = p
            .listed_order()
            .iter()
            .map(|id| {
                let e = p.entry(*id).unwrap();
                (
                    e.shown_name().to_string_lossy().into_owned(),
                    e.name.to_string_lossy().into_owned(),
                )
            })
            .collect();
        // Shown and ordered by the system's name, its own kept.
        let expected = [("Aardvark", "zeta's"), ("alpha", "alpha"), ("mid", "mid")]
            .map(|(shown, name)| (shown.to_owned(), name.to_owned()));
        assert_eq!(rows, expected);
    }
    assert_eq!(
        app.location_title(&Location::from_path(&named)).english(),
        "Aardvark"
    );
    // Found by either name, answered at its path on disk.
    let zeta = BTreeSet::from([PathBuf::from("zeta's")]);
    assert_eq!(search(&app, "aard", &home), zeta);
    assert_eq!(search(&app, "zeta", &home), zeta);
    assert!(search(&app, "bureau", &home).is_empty());
}
