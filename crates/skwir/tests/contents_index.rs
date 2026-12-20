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
    // The run's thread goes at the background pace (on a Mac its QoS,
    // which slows its reads too): a debug build on a busy runner reads a
    // 20 MB file slowly. The deadline only bounds a failure.
    let deadline = Instant::now() + Duration::from_secs(120);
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

/// What the test process holds at most in memory, in KiB (Linux).
#[cfg(target_os = "linux")]
fn peak_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|kib| kib.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap()
}

/// A text file past what the text field holds, and past what a preview
/// holds whole, is read as a stream to its end (IX-13): a word near its
/// end, past the 2 MiB the field keeps, is found through the index, as the
/// walk finds it, and it is not counted unread; one past the largest file
/// read is.
#[test]
fn a_large_text_file_is_read_to_its_end_and_found_through_the_index() {
    let tmp = tempfile::tempdir().unwrap();
    let root = skwir_core::os_path::canonical(tmp.path())
        .unwrap()
        .join("l'été journaux");
    std::fs::create_dir_all(&root).unwrap();
    // 20 MB of lines, a word nothing else holds near the end.
    let mut journal = Vec::with_capacity(20_000_100);
    let mut i = 0;
    while journal.len() < 20_000_000 {
        journal.extend(format!("ligne {i} : « été », rien à signaler\n").as_bytes());
        i += 1;
    }
    journal.extend(b"zeppelin\nfin\n");
    std::fs::write(root.join("journal.log"), &journal).unwrap();
    std::fs::write(root.join("petit.txt"), "a zeppelin too").unwrap();
    // Past the largest file read (21 MB, below): not read. Sparse.
    let huge = std::fs::File::create(root.join("huge.log")).unwrap();
    huge.set_len(22 << 20).unwrap();
    drop(huge);
    // Past what a search reads of a file, too: neither reads it (R2T-1).
    let beyond = std::fs::File::create(root.join("beyond.log")).unwrap();
    beyond
        .set_len(skwir_plugin_query::lang::CONTENT_LIMIT + 1)
        .unwrap();
    drop(beyond);
    // One no one may open: neither reads it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let denied = root.join("denied.txt");
        std::fs::write(&denied, "a zeppelin kept away").unwrap();
        std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o000)).unwrap();
        // A document its reader cannot read either (R3I-1).
        let report = root.join("rapport chiffré.pdf");
        std::fs::write(&report, "%PDF-1.7 a zeppelin locked away").unwrap();
        std::fs::set_permissions(&report, std::fs::Permissions::from_mode(0o000)).unwrap();
    }
    let not_read = if cfg!(unix) { 3 } else { 1 };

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
    app.settings.set("index.max_mb", toml::Value::Integer(21));

    let walked = search(&app, "hidden:no content:zeppelin", &root);
    assert_eq!(
        walked,
        BTreeSet::from(["journal.log".into(), "petit.txt".into()])
    );
    #[cfg(target_os = "linux")]
    let before = peak_kib();
    build(&app, &root);
    #[cfg(target_os = "linux")]
    eprintln!(
        "peak memory {before} KiB before the run, {} KiB after",
        peak_kib()
    );
    assert_eq!(app.harvest.status(&root).unread, 1 + not_read);
    let found = search(&app, "content:zeppelin", &root);
    assert!(
        matches!(rests_on(&app), Some(Proof::Checked { .. })),
        "{:?}",
        rests_on(&app)
    );
    assert_eq!(found, walked);
    // What the index could not read is grepped by the search itself: the
    // file past the largest it reads; those past what a search reads, or
    // denied, said not read (R2T-1).
    assert_eq!(unread(&app), not_read);
}

/// What the harvest of a 100 MB text file holds at most in memory, said
/// (`--run-ignored only`; Linux): it is read as a stream, its text never
/// held whole.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "a measurement"]
fn the_harvest_of_a_100_mb_text_file_holds_little() {
    use std::io::Write as _;
    let tmp = tempfile::tempdir().unwrap();
    let root = skwir_core::os_path::canonical(tmp.path())
        .unwrap()
        .join("journaux");
    std::fs::create_dir_all(&root).unwrap();
    let mut out = std::io::BufWriter::new(std::fs::File::create(root.join("big.log")).unwrap());
    let mut written = 0;
    let mut i = 0u64;
    while written < 100_000_000 {
        let line = format!(
            "ligne {i} : « été », {} rien à signaler\n",
            i * 7919 % 100_003
        );
        out.write_all(line.as_bytes()).unwrap();
        written += line.len();
        i += 1;
    }
    out.write_all(b"zeppelin\n").unwrap();
    drop(out);
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    for plugin in [
        Arc::new(skwir_plugin_index::IndexPlugin::default()) as Arc<dyn skwir_core::plugin::Plugin>,
        Arc::new(skwir_plugin_fulltext::FulltextPlugin::default()),
    ] {
        app.plugins.add(plugin, &app);
    }
    app.settings.set(
        "index.roots",
        toml::Value::Array(vec![toml::Value::String(root.display().to_string())]),
    );
    app.settings.set("index.max_mb", toml::Value::Integer(128));
    let before = peak_kib();
    let began = Instant::now();
    build(&app, &root);
    eprintln!(
        "a {written} B text file harvested in {:?}: peak {before} KiB before, {} KiB after",
        began.elapsed(),
        peak_kib()
    );
    assert_eq!(app.harvest.status(&root).unread, 0);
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
    // The file it could not read (past the largest file read) is grepped
    // by the search, as the walk greps it: found under the index's proof,
    // nothing said unread (TX-1).
    assert_eq!(unread(&app), 0);
    assert_eq!(
        search(&app, "content:filler", &root),
        BTreeSet::from(["sub/large.txt".into()])
    );
    assert!(matches!(rests_on(&app), Some(Proof::Checked { .. })));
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
    // One run reads both, the second after the first: waited for without
    // asking another run, which would read both again behind it (its scope
    // taken as it was asked) and might be the one waited for below.
    build(&app, &kept);
    let deadline = Instant::now() + Duration::from_secs(30);
    let folders = app.cache.namespace("fulltext").folder("roots");
    let folder_of = |root: &Path| folders.join(root_key(root).unwrap());
    // Each folder says what folder it is of once the run ended with it
    // (after its status says it is no longer read).
    for root in [&kept, &gone] {
        let said = Some(KeptFor {
            path: root.clone(),
            asked_by: None,
            volume: None,
        });
        while KeptFor::read(&folder_of(root)) != said {
            assert!(Instant::now() < deadline, "{root:?} says no folder");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    // The next run, the only one asked since, waits for the first to end,
    // and removes the folder taken out before it reads anything.
    roots(&[&kept]);
    build(&app, &kept);
    assert!(!folder_of(&gone).exists());
    assert!(folder_of(&kept).is_dir());
}

/// An encrypted drive its user left as any other is indexed as one;
/// protected again, its index goes at once, with no run: the next may find
/// the drive locked (ADR-172, 15). Linux, which alone tells such a drive.
#[cfg(target_os = "linux")]
#[test]
fn an_encrypted_drive_protected_again_loses_its_index_at_once() {
    let tmp = tempfile::tempdir().unwrap();
    let drive = skwir_core::os_path::canonical(tmp.path())
        .unwrap()
        .join("a drive");
    std::fs::create_dir_all(&drive).unwrap();
    std::fs::write(drive.join("notes.txt"), "the cooperative's figures").unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    app.cache
        .keeper()
        .stand_in_at([(drive.clone(), "a-drive".to_owned())]);
    for plugin in [
        Arc::new(skwir_plugin_index::IndexPlugin::default()) as Arc<dyn skwir_core::plugin::Plugin>,
        Arc::new(skwir_plugin_fulltext::FulltextPlugin::default()),
    ] {
        app.plugins.add(plugin, &app);
    }
    let keep = |how: &str| {
        app.dispatch(&Invocation::with_args(
            "encrypted.previews",
            &serde_json::json!({"volume": "a-drive", "keep": how}),
        ))
        .unwrap();
    };
    keep("open");
    app.settings.set(
        "index.roots",
        toml::Value::Array(vec![toml::Value::String(drive.display().to_string())]),
    );
    build(&app, &drive);
    let roots = app
        .cache
        .namespace(skwir_plugin_fulltext::ID)
        .folder("roots");
    let kept = || std::fs::read_dir(&roots).map_or(0, |found| found.flatten().count());
    assert_eq!(kept(), 1);

    keep("drive");
    let deadline = Instant::now() + Duration::from_secs(20);
    while kept() > 0 || matches!(app.harvest.status(&drive).proof, Proof::Checked { .. }) {
        assert!(
            Instant::now() < deadline,
            "still there: {:?}, {:?}",
            std::fs::read_dir(&roots).map(|found| found.flatten().collect::<Vec<_>>()),
            app.harvest.status(&drive).proof
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
