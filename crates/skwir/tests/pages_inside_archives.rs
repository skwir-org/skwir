//! The tags of pages inside archives (ADR-186), through the commands the UI
//! runs: comics and archives made here, `TagSpaces` keeping the tags of the
//! archives beside them and of their pages inside, read by the real helper.
// Types from the free desktops' database (step E, ADR-035).
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::command::Invocation;
use skwir_core::fields::{Matched, Part};
use skwir_core::location::Location;

/// The libarchive helper, as `extended_previews.rs` finds it: false, said,
/// where it is not built, unless `SKWIR_REQUIRE_WORKERS` is set.
fn with_archive_worker() -> bool {
    let built = std::env::current_exe().ok().and_then(|exe| {
        let worker = format!("skwir-archive-worker{}", std::env::consts::EXE_SUFFIX);
        Some(exe.parent()?.parent()?.join(worker))
    });
    let worker = std::env::var_os("SKWIR_ARCHIVE_WORKER")
        .map(Into::into)
        .or_else(|| built.filter(|path| path.is_file()));
    let Some(worker) = worker else {
        assert!(
            std::env::var_os("SKWIR_REQUIRE_WORKERS").is_none(),
            "skwir-archive-worker is not built"
        );
        eprintln!("skipped: skwir-archive-worker is not built");
        return false;
    };
    // SAFETY: nextest runs each test in a process of its own, and nothing
    // else reads the environment before this.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("SKWIR_ARCHIVE_WORKER", &worker);
    }
    true
}

/// A sidecar as `TagSpaces` writes it.
fn sidecar(tags: &[&str]) -> Vec<u8> {
    let tags: Vec<_> = tags
        .iter()
        .map(|tag| serde_json::json!({ "title": tag, "type": "sidecar" }))
        .collect();
    serde_json::to_vec(&serde_json::json!({ "tags": tags })).unwrap()
}

/// A ZIP at `path`, each of its files by its name and its tags, kept inside
/// it as `TagSpaces` keeps them beside a file.
fn archive(path: &Path, files: &[(&str, &[&str])]) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let mut add = |name: &str, bytes: &[u8]| {
        // As they are: a test damages one.
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file(name, stored).unwrap();
        zip.write_all(bytes).unwrap();
    };
    for (name, _) in files {
        add(name, b"a page");
    }
    for (name, tags) in files {
        if !tags.is_empty() {
            let (folder, name) = name.rsplit_once('/').map_or(("", *name), |(f, n)| (f, n));
            let slash = if folder.is_empty() { "" } else { "/" };
            add(&format!("{folder}{slash}.ts/{name}.json"), &sidecar(tags));
        }
    }
    zip.finish().unwrap();
}

/// The files `expr` finds below `root`, each with where it says it matched,
/// once everything under way is done.
fn found(app: &Arc<App>, root: &Path, expr: &str) -> BTreeMap<String, Option<Matched>> {
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::from_path(root)).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
    app.dispatch(&Invocation::with_args(
        "query.search",
        // Alone: the last one's tags would stay as the pane's filter.
        &serde_json::json!({ "expr": expr, "as_is": true }),
    ))
    .unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(20)));
    assert!(app.scheduler.wait_idle(Duration::from_secs(20)));
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.pump() > 0 && Instant::now() < deadline {}
    let ws = app.workspace.read();
    ws.pane(pane)
        .unwrap()
        .listing
        .iter()
        .map(|e| (e.name_str().into_owned(), Matched::of(&e.metadata)))
        .collect()
}

#[test]
fn an_archive_is_found_by_the_tags_of_its_pages_and_says_which() {
    if !with_archive_worker() {
        return;
    }
    let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    let tmp = tempfile::Builder::new()
        .prefix("pages-")
        .tempdir_in(base)
        .unwrap();
    let root = tmp.path().join("l'été à lire");
    std::fs::create_dir_all(root.join(".ts")).unwrap();
    let own = |name: &str, tags: &[&str]| {
        std::fs::write(root.join(format!(".ts/{name}.json")), sidecar(tags)).unwrap();
    };
    // Its pages are counted as they are read: page 10 is the third.
    archive(
        &root.join("it's a comic.cbz"),
        &[
            ("Book/page10.png", &["beach", "sunset"]),
            ("Book/page2.png", &["beach"]),
            ("Book/page1.png", &[]),
            ("Book/notes.txt", &["beach", "draft"]),
        ],
    );
    own("it's a comic.cbz", &["beach"]);
    // Nothing of its own: its pages alone are tagged.
    archive(
        &root.join("other.cbz"),
        &[
            ("a.png", &[]),
            ("b.png", &["draft"]),
            ("c.png", &["sunset"]),
        ],
    );
    archive(
        &root.join("Synthetic bundle.zip"),
        &[
            ("sea/é.txt", &["beach"]),
            ("sea/a.txt", &[]),
            ("top.txt", &["beach", "sunset"]),
        ],
    );
    archive(&root.join("untagged.cbz"), &[("a.png", &[])]);
    own("untagged.cbz", &["beach"]);
    std::fs::write(root.join("plain.txt"), "beach").unwrap();
    own("plain.txt", &["beach"]);

    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    let add = |plugin: Arc<dyn skwir_core::plugin::Plugin>| app.plugins.add(plugin, &app);
    add(Arc::new(skwir_plugin_query::QueryPlugin::default()));
    // The tags of files are read by the tags plugin, through the stores.
    add(Arc::new(skwir_plugin_tags::TagsPlugin::default()));
    add(Arc::new(skwir_plugin_tagspaces::TagSpacesPlugin));
    add(Arc::new(skwir_plugin_archives::PreviewPlugin));
    add(Arc::new(skwir_plugin_comics::PreviewPlugin));
    let found = |expr: &str| found(&app, &root, expr);
    let page = |part, parts| {
        Some(Matched {
            part,
            parts,
            kind: Part::Page,
            name: None,
        })
    };
    let file = |part, parts, name: &str| {
        Some(Matched {
            part,
            parts,
            kind: Part::File,
            name: Some(name.into()),
        })
    };
    let of = |hits: &[(&str, Option<Matched>)]| -> BTreeMap<String, Option<Matched>> {
        hits.iter()
            .map(|(name, matched)| ((*name).to_owned(), matched.clone()))
            .collect()
    };

    // By their own tags: the files found before, and the comic's page.
    assert_eq!(
        found("#beach"),
        of(&[
            ("it's a comic.cbz", page(2, 2)),
            ("untagged.cbz", None),
            ("plain.txt", None),
        ])
    );
    // By their pages': whatever their own. A text in a comic is no page.
    assert_eq!(
        found("page:#beach"),
        of(&[
            ("it's a comic.cbz", page(2, 2)),
            ("Synthetic bundle.zip", file(2, 2, "sea/é.txt")),
        ])
    );
    assert_eq!(
        found("page:(#beach #sunset)"),
        of(&[
            ("it's a comic.cbz", page(3, 1)),
            ("Synthetic bundle.zip", file(3, 1, "top.txt")),
        ])
    );
    assert_eq!(
        found("page:#draft page:#sunset"),
        of(&[("other.cbz", page(2, 1))])
    );
    // Left out, every other file is found, and no place is said.
    assert_eq!(
        found("-page:#sunset"),
        of(&[("untagged.cbz", None), ("plain.txt", None)])
    );

    // What keeps one page's tags damaged, the others' are read; a name
    // given to two pages, its tags are the last one's.
    let harmed = root.join("harmed.cbz");
    archive(
        &harmed,
        &[
            ("p1.png", &["harmed"]),
            ("p2.png", &[]),
            ("p3.png", &["whole"]),
        ],
    );
    let bytes = std::fs::read(&harmed).unwrap();
    let bytes = replaced(&bytes, b"p2.png", b"p3.png");
    std::fs::write(&harmed, replaced(&bytes, b"harmed", b"HARMED")).unwrap();
    assert_eq!(found("page:#whole"), of(&[("harmed.cbz", page(3, 1))]));
    assert_eq!(found("page:#harmed"), BTreeMap::new());

    // TagSpaces off, nothing reads the tags inside: the pane says what to
    // turn on.
    let search = app.pane_location(app.workspace.read().active_id()).unwrap();
    assert!(!said(&app, &search).contains("TagSpaces"));
    app.plugins.set_enabled("tagspaces", false, &app);
    assert_eq!(found("page:#beach"), BTreeMap::new());
    let search = app.pane_location(app.workspace.read().active_id()).unwrap();
    assert!(said(&app, &search).contains("TagSpaces"));
}

/// `bytes` with `was` written over by `now`, of the same length, wherever
/// it is.
fn replaced(bytes: &[u8], was: &[u8], now: &[u8]) -> Vec<u8> {
    assert_eq!(was.len(), now.len());
    let mut bytes = bytes.to_vec();
    let at: Vec<usize> = (0..bytes.len())
        .filter(|&i| bytes[i..].starts_with(was))
        .collect();
    assert!(!at.is_empty());
    for i in at {
        bytes[i..i + was.len()].copy_from_slice(now);
    }
    bytes
}

fn said(app: &App, search: &Location) -> String {
    app.empty_state(search).unwrap().detail.english()
}
