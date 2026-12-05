//! A search by content through the index of contents (ADR-089, ADR-090),
//! as people, scripts and agents run it: the indexed folder read by the
//! harvest (`index.build`), a `content:` search then answered from the
//! trigram index where it proves the folder, its holes walked, the answer
//! the walk's; a document's text found through its reader (ADR-091).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::coverage::Proof;

/// What the pane's search of `expr` found, relative to `root`: paths,
/// compared as such, which Windows writes with its own separator.
fn search(app: &App, expr: &str, root: &Path) -> BTreeSet<PathBuf> {
    let pane = app.workspace.read().active_id();
    app.dispatch(&Invocation::with_args(
        "query.search",
        &serde_json::json!({"expr": expr, "root": root}),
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

/// The files the index answering the pane's search could not read.
fn unread(app: &App) -> u64 {
    let pane = app.workspace.read().active_id();
    app.workspace
        .read()
        .pane(pane)
        .unwrap()
        .listing
        .rests_on()
        .map_or(0, |r| r.unread)
}

/// What the pane's listing says it rests on.
fn rests_on(app: &App) -> Option<Proof> {
    let pane = app.workspace.read().active_id();
    app.workspace
        .read()
        .pane(pane)
        .unwrap()
        .listing
        .rests_on()
        .map(|r| r.proof)
}

/// An index of contents written by another layout of Skwir's (an older
/// release's) opens empty: no search rests on it, and the next run reads
/// every file of the folder again, which a search then finds through it.
#[test]
fn an_index_of_another_layout_is_read_again_whole() {
    let tmp = tempfile::tempdir().unwrap();
    let root = skwir_core::os_path::canonical(tmp.path())
        .unwrap()
        .join("indexed");
    for (rel, text) in [
        ("notes.txt", "the quarterly figures of the cooperative"),
        ("sub/plan.md", "Cooperative plans, figures later"),
        ("sub/other.txt", "nothing to see here"),
    ] {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    for plugin in [
        Arc::new(skwir_plugin_query::QueryPlugin::default()) as Arc<dyn skwir_core::plugin::Plugin>,
        Arc::new(skwir_plugin_index::IndexPlugin::default()),
        Arc::new(skwir_plugin_fulltext::FulltextPlugin::default()),
    ] {
        app.plugins.add(plugin, &app);
    }
    app.settings.set(
        "index.roots",
        toml::Value::Array(vec![toml::Value::String(root.display().to_string())]),
    );
    let expect = BTreeSet::from(["notes.txt".into(), "sub/plan.md".into()]);
    build(&app, &root);
    assert_eq!(search(&app, "content:cooperative", &root), expect);
    assert!(matches!(rests_on(&app), Some(Proof::Checked { .. })));

    // Its list made another layout's, as an older release wrote it: the
    // version it says changed, its hash made again.
    let roots = app
        .cache
        .namespace(skwir_plugin_fulltext::ID)
        .folder("roots");
    let folders: Vec<PathBuf> = std::fs::read_dir(&roots)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    assert_eq!(folders.len(), 1);
    skwir_plugin_fulltext::Index::relabel(&folders[0], 1).unwrap();

    // Walked: nothing rests on an index it cannot read.
    assert_eq!(search(&app, "hidden:no content:cooperative", &root), expect);
    assert_eq!(rests_on(&app), None);
    // The next run reads every file again: the index answers again, and
    // whole (it would find nothing had the run taken the files as read).
    // Each search written apart: a pane shows again the listing of a
    // search it showed.
    build(&app, &root);
    assert_eq!(search(&app, "depth:9 content:cooperative", &root), expect);
    assert!(matches!(rests_on(&app), Some(Proof::Checked { .. })));
    assert_eq!(
        search(&app, "content:quarterly", &root),
        BTreeSet::from(["notes.txt".into()])
    );
}

/// Read the indexed folders now, and wait for `root` to be checked by
/// this run (later than any check before it).
fn build(app: &App, root: &Path) {
    let before = match app.harvest.status(root).proof {
        Proof::Checked { at } => Some(at),
        _ => None,
    };
    app.dispatch(&Invocation::with_args(
        "index.build",
        &serde_json::json!({}),
    ))
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let status = app.harvest.status(root);
        if let Proof::Checked { at } = status.proof
            && !status.running
            && before.is_none_or(|before| at > before)
        {
            return;
        }
        assert!(Instant::now() < deadline, "not indexed: {status:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_content_search_in_an_indexed_folder_is_answered_from_the_index() {
    let tmp = tempfile::tempdir().unwrap();
    // The real path: the harvest records it as the index knows it, as
    // skwir resolves one (no `\\?\` on Windows). Windows refuses `"` in a
    // name: there typographic quotes.
    let root = skwir_core::os_path::canonical(tmp.path())
        .unwrap()
        .join(if cfg!(windows) {
            "l'été “documents”"
        } else {
            "l'été \"documents\""
        });
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("notes.txt", "the quarterly figures of the cooperative");
    write("sub/plan.md", "Cooperative plans, figures later");
    write("sub/other.txt", "nothing to see here");
    // A folder the harvest leaves out: a hole the search walks.
    write("left out/.noindex", "");
    write("left out/inside.txt", "a cooperative left out of the index");
    // Larger than the largest file read (a megabyte, below): not read.
    write("sub/large.txt", &"filler words ".repeat(100_000));
    write("other/plain.txt", "nothing much");

    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    for plugin in [
        Arc::new(skwir_plugin_query::QueryPlugin::default()) as Arc<dyn skwir_core::plugin::Plugin>,
        Arc::new(skwir_plugin_index::IndexPlugin::default()),
        Arc::new(skwir_plugin_fulltext::FulltextPlugin::default()),
    ] {
        app.plugins.add(plugin, &app);
    }
    app.settings.set(
        "index.roots",
        toml::Value::Array(vec![toml::Value::String(root.display().to_string())]),
    );
    app.settings.set("index.max_mb", toml::Value::Integer(1));

    // Before any run: walked, resting on nothing. Written otherwise than
    // below (`hidden:no` is what a pane asks anyway): a pane keeps the
    // listing of a search it showed, which the same text shows again.
    let walked = search(&app, "hidden:no content:cooperative", &root);
    assert_eq!(rests_on(&app), None);
    assert_eq!(unread(&app), 0);

    build(&app, &root);
    let found = search(&app, "content:cooperative", &root);
    assert!(
        matches!(rests_on(&app), Some(Proof::Checked { .. })),
        "{:?}",
        rests_on(&app)
    );
    assert_eq!(found, walked, "the index answers what the walk found");
    // The file it could not read, said with its answer; none where the
    // search looks below a folder that holds none.
    assert_eq!(unread(&app), 1);
    assert_eq!(
        search(&app, "content:much", &root.join("other")),
        BTreeSet::from(["plain.txt".into()])
    );
    assert!(matches!(rests_on(&app), Some(Proof::Checked { .. })));
    assert_eq!(unread(&app), 0);
    assert_eq!(
        found,
        BTreeSet::from([
            "notes.txt".into(),
            "sub/plan.md".into(),
            // Its hole walked.
            "left out/inside.txt".into(),
        ])
    );

    // A regular expression, and a word nothing holds.
    assert_eq!(
        search(&app, "content:/quarterly\\s+fig/", &root),
        BTreeSet::from(["notes.txt".into()])
    );
    assert!(matches!(rests_on(&app), Some(Proof::Checked { .. })));
    assert!(search(&app, "content:zeppelins", &root).is_empty());

    // A file changed outside Skwir is found once read again.
    write("sub/other.txt", "now a cooperative too");
    build(&app, &root);
    assert!(
        search(&app, "content:cooperative depth:9", &root).contains(Path::new("sub/other.txt"))
    );
    assert!(matches!(rests_on(&app), Some(Proof::Checked { .. })));
}

/// A folder taken out of the indexed folders loses its index of contents
/// at the next run, the one still indexed keeps its own, and each says
/// what folder it is of (R2B-4).
#[test]
fn a_folder_no_longer_indexed_loses_its_index_at_the_next_run() {
    use skwir_core::harvest::{KeptFor, root_key};
    let tmp = tempfile::tempdir().unwrap();
    let real = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let kept = real.join("l'été documents");
    let gone = real.join("photos d'antan");
    for (root, text) in [(&kept, "a cooperative"), (&gone, "a caption")] {
        std::fs::create_dir_all(root).unwrap();
        std::fs::write(root.join("notes.txt"), text).unwrap();
    }
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    for plugin in [
        Arc::new(skwir_plugin_index::IndexPlugin::default()) as Arc<dyn skwir_core::plugin::Plugin>,
        Arc::new(skwir_plugin_fulltext::FulltextPlugin::default()),
    ] {
        app.plugins.add(plugin, &app);
    }
    let roots = |roots: &[&Path]| {
        app.settings.set(
            "index.roots",
            toml::Value::Array(
                roots
                    .iter()
                    .map(|root| toml::Value::String(root.display().to_string()))
                    .collect(),
            ),
        );
    };
    roots(&[&kept, &gone]);
    build(&app, &kept);
    build(&app, &gone);
    let folders = app.cache.namespace("fulltext").folder("roots");
    let folder_of = |root: &Path| folders.join(root_key(root).unwrap());
    for root in [&kept, &gone] {
        assert_eq!(
            KeptFor::read(&folder_of(root)),
            Some(KeptFor {
                path: root.clone(),
                asked_by: None
            })
        );
    }
    roots(&[&kept]);
    build(&app, &kept);
    assert!(!folder_of(&gone).exists());
    assert!(folder_of(&kept).is_dir());
}
