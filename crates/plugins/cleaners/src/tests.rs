// Synthetic trees under the tests' own folder (`~/.cache/skwir-tests`, on
// the home filesystem: a plan applied there trashes into the tests' own
// XDG data home, `tools/test/isolate-xdg.sh`).

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::{File, FileTimes};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use skwir_core::app::{App, AppConfig};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, Outcome};
use skwir_core::entry::{Value, keys};
use skwir_core::fields::FieldProvider;
use skwir_core::op::{Change, Plan};
use skwir_core::os_path::PathArg;
use skwir_core::words::Words;

use crate::stale_downloads;
use crate::walk::Scope;
use crate::{CleanersPlugin, empty_folders};

const DAY: u64 = 24 * 60 * 60;

fn base() -> tempfile::TempDir {
    let base = std::env::home_dir().unwrap().join(".cache/skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    tempfile::tempdir_in(base).unwrap()
}

/// A folder no hidden folder holds, for what a walk makes of what is
/// hidden below its root: the tests' own (`base`) is in `~/.cache`, where a
/// cleaner looks through what is hidden. Nothing is put in the trash from
/// there. Linux's: elsewhere a temporary folder is inside a hidden one
/// (Windows' `AppData`, a Mac's `/private`).
#[cfg(target_os = "linux")]
fn unhidden() -> tempfile::TempDir {
    // Named without the dot `tempfile` names its folders with.
    tempfile::Builder::new()
        .prefix("skwir-cleaners-")
        .tempdir()
        .unwrap()
}

/// A file's BLAKE3, as the index answers it: what the tests' app hashes
/// with, the index being no dependency of a plugin's.
struct Blake3;

impl FieldProvider for Blake3 {
    fn id(&self) -> &'static str {
        "test-blake3"
    }

    fn keys(&self) -> &'static [&'static str] {
        &[keys::HASH]
    }

    fn accepts(&self, _key: &str, _name: &OsStr) -> bool {
        true
    }

    fn read(
        &self,
        _key: &str,
        path: &Path,
        _cancel: &CancelToken,
    ) -> anyhow::Result<Option<Value>> {
        let bytes = std::fs::read(path)?;
        Ok(Some(Value::Text(
            blake3::hash(&bytes).to_hex().as_str().into(),
        )))
    }
}

/// An app of the test's own with the plugin on, and a provider of hashes
/// where `hashes`.
fn app(dir: &Path, hashes: bool) -> Arc<App> {
    let app = App::new(AppConfig::ephemeral(dir.join("app"))).unwrap();
    if hashes {
        app.fields.register("test", Arc::new(Blake3));
    }
    app.plugins.add(Arc::new(CleanersPlugin::default()), &app);
    app
}

fn scope(app: &App) -> Scope {
    Scope {
        left_out: app.left_out(),
        privacy: app.privacy(),
        remote: false,
    }
}

/// `path` given `days` ago as both its times (a time set alone reads as a
/// write to inotify, AGENTS.md).
fn dated(path: &Path, days_ago: i64) {
    let now = SystemTime::now();
    let shift = Duration::from_secs(days_ago.unsigned_abs() * DAY);
    let at = if days_ago >= 0 {
        now - shift
    } else {
        now + shift
    };
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_times(FileTimes::new().set_accessed(at).set_modified(at))
        .unwrap();
}

/// A file of `bytes` at `path`, its folders made, modified `days_ago`.
fn file(path: &Path, bytes: &[u8], days_ago: i64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
    dated(path, days_ago);
}

fn folder(path: &Path) {
    std::fs::create_dir_all(path).unwrap();
}

fn plan(app: &App, name: &str, root: &Path) -> anyhow::Result<Plan> {
    let args = serde_json::json!({ "root": PathArg::from(root) });
    match app.dispatch(&Invocation::with_args(name, &args))? {
        Outcome::Plan(plan) => Ok(plan),
        other => panic!("{name}: no plan but {other:?}"),
    }
}

/// The paths a plan's steps put in the trash; a step that is not a trash
/// fails the test.
fn trashed(plan: &Plan) -> Vec<PathBuf> {
    plan.steps
        .iter()
        .map(|step| match step.describe() {
            Change::Trash { path } => path,
            other => panic!("not a trash: {other:?}"),
        })
        .collect()
}

/// What each step's mark says, in English, and how sure it is.
fn marks(plan: &Plan) -> Vec<(String, f32)> {
    plan.steps
        .iter()
        .map(|step| {
            let mark = step.mark().expect("each step marked");
            (mark.reason.english(), mark.confidence)
        })
        .collect()
}

fn under(root: &Path, names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| root.join(name)).collect()
}

fn english(words: Option<&Words>) -> String {
    words.map(Words::english).unwrap_or_default()
}

/// Two groups of copies, the oldest of each kept, a tie by the shortest
/// path; a file's hard link is no copy of it, and where the file is a copy
/// every name of it goes; empty files, links, a private folder and one the
/// exclusions keep from searches are left out.
#[cfg(unix)]
#[test]
fn duplicates_keep_the_oldest_copy_and_trash_the_others_hard_links_one_file() {
    let tmp = base();
    let root = tmp.path().join("dupes ‘root’");
    let photo = b"the bytes of a photo, the same in every copy";
    file(&root.join("it's a photo.jpg"), photo, 300);
    file(&root.join("copies/it's a photo (copy).jpg"), photo, 10);
    file(&root.join("copies/“quoted” café/ün photo.jpg"), photo, 5);
    folder(&root.join("links"));
    std::fs::hard_link(
        root.join("it's a photo.jpg"),
        root.join("links/same file.jpg"),
    )
    .unwrap();
    std::os::unix::fs::symlink(
        root.join("it's a photo.jpg"),
        root.join("link to photo.jpg"),
    )
    .unwrap();
    // Modified at the same moment: the shorter path is kept.
    file(&root.join("notes/a b.txt"), b"notes, twice", 20);
    file(&root.join("notes/deep/a b.txt"), b"notes, twice", 20);
    // The same size, other bytes.
    file(&root.join("notes/other.txt"), b"notes, other", 50);
    file(&root.join("empty one"), b"", 3);
    file(&root.join("empty two"), b"", 4);
    // One file of two names, no copy elsewhere.
    file(&root.join("solo.bin"), b"alone", 7);
    std::fs::hard_link(root.join("solo.bin"), root.join("solo link.bin")).unwrap();
    // A copy of two names: both go.
    file(&root.join("old.dat"), b"data", 100);
    file(&root.join("new.dat"), b"data", 1);
    std::fs::hard_link(root.join("new.dat"), root.join("new link.dat")).unwrap();
    // Never looked in.
    file(&root.join("private stuff/.private"), b"", 3);
    file(&root.join("private stuff/photo.jpg"), photo, 1);
    file(&root.join(".cache/photo.jpg"), photo, 1);
    let app = app(tmp.path(), true);

    let plan = plan(&app, "cleaners.duplicates", &root).unwrap();
    let mut got = trashed(&plan);
    got.sort();
    let mut expected = under(
        &root,
        &[
            "copies/it's a photo (copy).jpg",
            "copies/“quoted” café/ün photo.jpg",
            "notes/deep/a b.txt",
            "new.dat",
            "new link.dat",
        ],
    );
    expected.sort();
    assert_eq!(got, expected);
    assert_eq!(plan.title.english(), "move 5 duplicate copies to the trash");
    // Some left out in the review: titled for what is kept.
    let kept = plan.clone().keeping(&[true, false, true, false, false]);
    assert_eq!(kept.title.english(), "move 2 duplicate copies to the trash");
    // Each says, sure, which copy it is the same as.
    let said = marks(&plan);
    assert!(
        said.iter()
            .all(|(_, sure)| (*sure - 1.0).abs() < f32::EPSILON)
    );
    let reasons: Vec<&str> = said.iter().map(|(reason, _)| reason.as_str()).collect();
    assert_eq!(
        reasons
            .iter()
            .filter(|r| r.contains("it's a photo.jpg, which is kept"))
            .count(),
        2,
        "{reasons:?}"
    );
    assert_eq!(
        reasons
            .iter()
            .filter(|r| r.contains("old.dat, which is kept"))
            .count(),
        2,
        "{reasons:?}"
    );
    assert!(
        reasons.iter().any(|r| r.contains("a b.txt, which is kept")),
        "{reasons:?}"
    );
    let note = english(plan.note.as_ref());
    assert!(note.contains("it's a photo.jpg"), "{note}");
    assert!(note.contains("old.dat"), "{note}");
    assert!(note.contains("2 empty files are left out"), "{note}");
    assert!(!note.contains("could not be read"), "{note}");
    // Each step names the file by its identity, as stat-ed.
    let data = plan.to_data();
    assert!(
        data.steps.iter().all(|step| step.kind == "trash"),
        "{:?}",
        data.steps
    );
}

/// Where nothing reads a file's hash, nothing is walked: the error says
/// what is missing. Where a hash cannot be read, the file is no copy, and
/// the error says how many files could not be compared.
#[test]
fn without_hashes_no_file_is_a_duplicate_and_the_error_says_why() {
    let tmp = base();
    let root = tmp.path().join("no hashes");
    file(&root.join("a.txt"), b"same", 9);
    file(&root.join("b.txt"), b"same", 8);
    let app = app(tmp.path(), false);
    let said = Words::of_error(plan(&app, "cleaners.duplicates", &root).unwrap_err()).english();
    assert!(
        said.contains("the Index plugin reads, and it is off"),
        "{said}"
    );

    app.fields.register("test", Arc::new(Unreadable));
    let said = Words::of_error(plan(&app, "cleaners.duplicates", &root).unwrap_err()).english();
    assert!(
        said.contains("2 files whose size others have could not be read"),
        "{said}"
    );
}

/// A provider of hashes that reads none.
struct Unreadable;

impl FieldProvider for Unreadable {
    fn id(&self) -> &'static str {
        "test-unreadable"
    }

    fn keys(&self) -> &'static [&'static str] {
        &[keys::HASH]
    }

    fn accepts(&self, _key: &str, _name: &OsStr) -> bool {
        true
    }

    fn read(
        &self,
        _key: &str,
        _path: &Path,
        _cancel: &CancelToken,
    ) -> anyhow::Result<Option<Value>> {
        anyhow::bail!("not read")
    }
}

/// Two names of one file are no duplicates.
#[cfg(unix)]
#[test]
fn hard_links_alone_are_no_duplicates() {
    let tmp = base();
    let root = tmp.path().join("one file");
    file(&root.join("it's here.txt"), b"one file", 2);
    std::fs::hard_link(root.join("it's here.txt"), root.join("and here.txt")).unwrap();
    let app = app(tmp.path(), true);
    let error = plan(&app, "cleaners.duplicates", &root).unwrap_err();
    let said = Words::of_error(error).english();
    assert!(said.contains("no duplicates below"), "{said}");
}

/// A root given relative, a private one or one in a trash is refused
/// before anything is read below it.
#[test]
fn a_root_relative_private_or_in_a_trash_is_refused() {
    let tmp = base();
    let app = app(tmp.path(), true);
    assert!(plan(&app, "cleaners.duplicates", Path::new("relative/folder")).is_err());
    let private = tmp.path().join("keys ‘kept’");
    file(&private.join(".private"), b"", 1);
    file(&private.join("a"), b"x", 1);
    file(&private.join("b"), b"x", 1);
    let said = Words::of_error(plan(&app, "cleaners.duplicates", &private).unwrap_err()).english();
    assert!(said.contains("is private"), "{said}");
    let said =
        Words::of_error(plan(&app, "cleaners.empty_folders", &private).unwrap_err()).english();
    assert!(said.contains("is private"), "{said}");
    // A volume's trash, by its path alone: nothing is put in it.
    let trashed = tmp.path().join(".Trash-1000/files/old ‘thing’");
    folder(&trashed.join("empty"));
    let said =
        Words::of_error(plan(&app, "cleaners.empty_folders", &trashed).unwrap_err()).english();
    assert!(said.contains("is in the trash"), "{said}");
}

/// The plan applied puts the copies in the trash and keeps the oldest;
/// undone, the tree is as it was.
#[cfg(target_os = "linux")]
#[test]
fn duplicates_trashed_come_back_with_undo() {
    let tmp = base();
    let root = tmp.path().join("undo ‘them’");
    file(&root.join("kept café.txt"), b"twice over", 30);
    file(&root.join("sub/copy “one”.txt"), b"twice over", 2);
    let app = app(tmp.path(), true);
    let plan = plan(&app, "cleaners.duplicates", &root).unwrap();
    assert_eq!(trashed(&plan), under(&root, &["sub/copy “one”.txt"]));
    let cancel = CancelToken::new();
    let done = app.executor.execute_blocking(&plan, &cancel);
    assert_eq!(done.applied, 1, "{:?}", done.error);
    assert!(!root.join("sub/copy “one”.txt").exists());
    assert_eq!(
        std::fs::read(root.join("kept café.txt")).unwrap(),
        b"twice over"
    );
    let undone = app.executor.undo_blocking(&cancel).expect("an undo");
    assert!(undone.error.is_none(), "{:?}", undone.error);
    assert_eq!(
        std::fs::read(root.join("sub/copy “one”.txt")).unwrap(),
        b"twice over"
    );
}

/// The outermost folder of each empty branch is taken; a folder holding a
/// hidden file or folder, a link, a file or a folder a walk does not enter
/// is kept, with every folder above it, and what is hidden is never
/// taken.
#[cfg(target_os = "linux")]
#[test]
fn empty_folders_take_the_outermost_and_keep_what_holds_anything() {
    let tmp = unhidden();
    let root = tmp.path().join("empties ‘root’");
    folder(&root.join("a/b/c"));
    file(&root.join("keep/.hidden"), b"", 1);
    folder(&root.join("keep2/sub"));
    file(&root.join("keep2/file.txt"), b"x", 1);
    folder(&root.join("it's “empty” café"));
    folder(&root.join("nested/.x"));
    folder(&root.join("nested/y"));
    folder(&root.join("with link"));
    std::os::unix::fs::symlink(root.join("nowhere"), root.join("with link/link")).unwrap();
    // What the exclusions keep from searches is not looked in.
    folder(&root.join("excluded/.cache"));
    let app = app(tmp.path(), false);

    let plan = plan(&app, "cleaners.empty_folders", &root).unwrap();
    assert_eq!(
        trashed(&plan),
        under(&root, &["a", "it's “empty” café", "keep2/sub", "nested/y"])
    );
    assert_eq!(plan.title.english(), "move 4 empty folders to the trash");
    let kept = plan.clone().keeping(&[true, false, false, false]);
    assert_eq!(kept.title.english(), "move 1 empty folder to the trash");
    assert_eq!(
        marks(&plan)
            .into_iter()
            .map(|(reason, _)| reason)
            .collect::<Vec<_>>(),
        [
            "It holds only 2 empty folders",
            "It holds nothing",
            "It holds nothing",
            "It holds nothing"
        ]
    );
    let note = english(plan.note.as_ref());
    assert!(
        note.contains("2 empty folders within them go with them"),
        "{note}"
    );
}

/// The root is never taken, however empty: what it holds is.
#[test]
fn the_root_is_never_taken() {
    let tmp = base();
    let app = app(tmp.path(), false);
    let root = tmp.path().join("only ‘one’");
    folder(&root.join("only/inner"));
    let plan = plan(&app, "cleaners.empty_folders", &root).unwrap();
    assert_eq!(trashed(&plan), under(&root, &["only"]));
    let bare = tmp.path().join("bare");
    folder(&bare);
    let said = Words::of_error(plan_err(&app, &bare)).english();
    assert!(said.contains("no empty folders below"), "{said}");
}

fn plan_err(app: &App, root: &Path) -> anyhow::Error {
    plan(app, "cleaners.empty_folders", root).unwrap_err()
}

/// A place (the desktop's Templates, a bookmark) stays however empty, and
/// so does the folder holding it.
#[test]
fn places_stay_however_empty() {
    let tmp = base();
    let app = app(tmp.path(), false);
    let root = tmp.path().join("home ‘like’");
    folder(&root.join("Templates"));
    folder(&root.join("parent/Public"));
    folder(&root.join("Old stuff"));
    let kept: HashSet<PathBuf> = [root.join("Templates"), root.join("parent/Public")].into();
    let plan = empty_folders::plan(&scope(&app), &root, &kept, &CancelToken::new()).unwrap();
    assert_eq!(trashed(&plan), under(&root, &["Old stuff"]));
    let note = english(plan.note.as_ref());
    assert!(note.contains("2 folders that are places"), "{note}");
}

/// A folder that is one of Skwir's places (a place a plugin gives, a
/// saved place's folder) stays however empty, read from the registry as
/// the command is asked.
#[test]
fn skwir_s_places_stay_however_empty() {
    use skwir_core::Location;
    use skwir_core::registry::Place;
    let tmp = base();
    let app = app(tmp.path(), false);
    let root = tmp.path().join("places ‘of skwir’");
    folder(&root.join("a mount point"));
    folder(&root.join("deep/saved"));
    folder(&root.join("old"));
    for (key, path) in [("mounted", "a mount point"), ("saved", "deep/saved")] {
        let place = Place::new(
            "devices",
            Words::as_written(key),
            "folder",
            Location::from_path(root.join(path)),
        );
        assert!(app.registry.places.add("test", place));
    }
    let plan = plan(&app, "cleaners.empty_folders", &root).unwrap();
    assert_eq!(trashed(&plan), under(&root, &["old"]));
    let note = english(plan.note.as_ref());
    assert!(note.contains("2 folders that are places"), "{note}");
}

/// Files untouched for longer than the age asked are taken, below the
/// folder too, whatever their modification time says: a younger one
/// stays, one dated in the future is left out and said, a link stays.
/// Files made now are seen from 120 days ahead.
#[test]
fn stale_downloads_take_what_lay_there_untouched_longer_than_asked() {
    let tmp = base();
    let downloads = tmp.path().join("Downloads ‘x’");
    file(&downloads.join("old ‘report’.pdf"), b"report", 100);
    file(&downloads.join("fresh café.txt"), b"fresh", -60);
    file(&downloads.join("sub/older “x”.zip"), b"zip", 200);
    file(&downloads.join("future.txt"), b"later", -200);
    // Opened 20 days before the plan is made (seen from ahead), long after
    // it lay there untouched: no younger for it (a read moves the access
    // time, a duplicates' scan's too).
    let opened = downloads.join("opened ‘lately’.txt");
    file(&opened, b"read", 100);
    let now = SystemTime::now();
    File::options()
        .write(true)
        .open(&opened)
        .unwrap()
        .set_times(
            FileTimes::new()
                .set_accessed(now + Duration::from_secs(100 * DAY))
                .set_modified(now - Duration::from_secs(100 * DAY)),
        )
        .unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        downloads.join("old ‘report’.pdf"),
        downloads.join("a link to it"),
    )
    .unwrap();
    let app = app(tmp.path(), false);
    let cancel = CancelToken::new();
    let later = SystemTime::now() + Duration::from_secs(120 * DAY);

    let plan = stale_downloads::plan(&scope(&app), &downloads, 90, later, &cancel).unwrap();
    assert_eq!(
        trashed(&plan),
        under(
            &downloads,
            &[
                "old ‘report’.pdf",
                "opened ‘lately’.txt",
                "sub/older “x”.zip"
            ]
        )
    );
    assert_eq!(plan.title.english(), "move 3 old downloads to the trash");
    let kept = plan.clone().keeping(&[false, true, true]);
    assert_eq!(kept.title.english(), "move 2 old downloads to the trash");
    // Untouched 120 days of the 180 that make it sure, opened or not.
    for (reason, sure) in marks(&plan) {
        assert_eq!(reason, "Untouched for 120 days");
        assert!((sure - 120.0 / 180.0).abs() < 0.01, "{sure}");
    }
    let note = english(plan.note.as_ref());
    assert!(note.contains("untouched for more than 90 days"), "{note}");
    assert!(note.contains("1 file dated in the future"), "{note}");

    let plan = stale_downloads::plan(&scope(&app), &downloads, 5, later, &cancel).unwrap();
    assert_eq!(
        trashed(&plan),
        under(
            &downloads,
            &[
                "fresh café.txt",
                "old ‘report’.pdf",
                "opened ‘lately’.txt",
                "sub/older “x”.zip"
            ]
        )
    );

    let said = Words::of_error(
        stale_downloads::plan(&scope(&app), &downloads, 365, later, &cancel).unwrap_err(),
    )
    .english();
    assert!(said.contains("older than 365 days"), "{said}");
}

/// What arrived now (an archive's file extracted, a download under way)
/// is never taken, however old the date it carries; a file is taken once
/// it lay untouched longer than the age asked, a duration of 24-hour days
/// from the later of its modification and its last change.
#[test]
fn what_arrived_lately_is_never_taken_whatever_date_it_carries() {
    let tmp = base();
    let downloads = tmp.path().join("Downloads ‘now’");
    let extracted = downloads.join("extracted “2019”.txt");
    file(&extracted, b"from an old archive", 400);
    let app = app(tmp.path(), false);
    let cancel = CancelToken::new();
    let plan = |days, now| stale_downloads::plan(&scope(&app), &downloads, days, now, &cancel);

    let said = Words::of_error(plan(1, SystemTime::now()).unwrap_err()).english();
    assert!(said.contains("is older than a day"), "{said}");

    let stated = skwir_core::fs::stat_path(&extracted).unwrap();
    let time = |key| stated.metadata.value(key).and_then(Value::as_time).unwrap();
    let touched = time(keys::MODIFIED).max(time(keys::CHANGED));
    assert!(touched > SystemTime::now() - Duration::from_secs(DAY));
    let ninety = Duration::from_secs(90 * DAY);
    assert!(plan(90, touched + ninety).is_err(), "not past the age");
    assert_eq!(
        trashed(&plan(90, touched + ninety + Duration::from_secs(1)).unwrap()),
        std::slice::from_ref(&extracted)
    );
}

/// An age of no days is refused before anything is read.
#[test]
fn an_age_of_no_days_is_refused() {
    let tmp = base();
    let app = app(tmp.path(), false);
    let args = serde_json::json!({ "older_than_days": 0 });
    let error = app
        .dispatch(&Invocation::with_args("cleaners.stale_downloads", &args))
        .unwrap_err();
    assert!(Words::of_error(error).english().contains("at least 1"));
}

/// What a cleaner saw as it walked is what its plan is held to as it
/// applies (`op::seen`): a copy edited since, or the copy it was kept
/// against gone, and its step is left out and said so; the others go.
/// Proposed, it is not seen again: its walk saw it.
#[cfg(target_os = "linux")]
#[test]
fn a_duplicate_edited_or_whose_kept_copy_went_is_left_out() {
    use skwir_core::op::Verdict;
    let tmp = base();
    let root = tmp.path().join("held ‘to’ it");
    file(&root.join("a café.txt"), b"alike", 30);
    file(&root.join("copies/a café.txt"), b"alike", 10);
    file(&root.join("b.txt"), b"other alike", 30);
    file(&root.join("copies/b.txt"), b"other alike", 10);
    file(&root.join("c.txt"), b"the third", 30);
    file(&root.join("copies/c.txt"), b"the third", 10);
    let app = app(tmp.path(), true);
    let plan = plan(&app, "cleaners.duplicates", &root).unwrap();
    assert_eq!(
        trashed(&plan),
        under(
            &root,
            &["copies/a café.txt", "copies/b.txt", "copies/c.txt"]
        )
    );
    let verdict = app.propose_awaiting(plan);
    let plan = app.take_proposals().pop().expect("proposed at once");
    // The copy kept goes; a copy is edited.
    std::fs::remove_file(root.join("a café.txt")).unwrap();
    std::fs::write(root.join("copies/b.txt"), b"other alike, edited").unwrap();
    app.apply_whole(plan);
    let verdict = verdict.recv_timeout(Duration::from_secs(10)).unwrap();
    let Verdict::Applied {
        applied,
        error,
        said,
        ..
    } = verdict
    else {
        panic!("dismissed");
    };
    assert_eq!((applied, error), (1, None));
    assert_eq!(
        said.iter().map(Words::english).collect::<Vec<_>>(),
        ["2 steps left out: what they act on changed since the plan was made"]
    );
    assert_eq!(
        std::fs::read(root.join("copies/a café.txt")).unwrap(),
        b"alike"
    );
    assert_eq!(
        std::fs::read(root.join("copies/b.txt")).unwrap(),
        b"other alike, edited"
    );
    assert!(!root.join("copies/c.txt").exists());
    assert!(root.join("c.txt").exists());
}

/// An empty folder that holds something since its plan was made, deep in
/// it, is left out: its trash relied on every folder in it staying empty.
#[cfg(target_os = "linux")]
#[test]
fn an_empty_folder_filled_since_is_left_out() {
    let tmp = base();
    let root = tmp.path().join("filled ‘since’");
    folder(&root.join("deep/er/est"));
    folder(&root.join("other"));
    folder(&root.join("kept"));
    file(&root.join("kept/a file"), b"x", 1);
    let app = app(tmp.path(), false);
    let plan = plan(&app, "cleaners.empty_folders", &root).unwrap();
    assert_eq!(trashed(&plan), under(&root, &["deep", "other"]));
    file(&root.join("deep/er/est/new “file”.txt"), b"arrived", 0);
    let cancel = CancelToken::new();
    let done = app.executor.execute_blocking(&plan, &cancel);
    assert_eq!((done.applied, done.left_out), (1, 1), "{:?}", done.error);
    assert!(root.join("deep/er/est/new “file”.txt").exists());
    assert!(!root.join("other").exists());
}

/// A provider of hashes that counts what it reads and, held, waits at
/// each file until let go: a look through caught under way.
#[derive(Default)]
struct Watched {
    read: parking_lot::Mutex<Vec<PathBuf>>,
    held: parking_lot::Mutex<bool>,
    let_go: parking_lot::Condvar,
}

impl Watched {
    fn held() -> Self {
        Watched {
            held: parking_lot::Mutex::new(true),
            ..Watched::default()
        }
    }

    fn let_go(&self) {
        *self.held.lock() = false;
        self.let_go.notify_all();
    }

    fn names_read(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .read
            .lock()
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl FieldProvider for Watched {
    fn id(&self) -> &'static str {
        "test-watched"
    }

    fn keys(&self) -> &'static [&'static str] {
        &[keys::HASH]
    }

    fn accepts(&self, _key: &str, _name: &OsStr) -> bool {
        true
    }

    fn read(&self, key: &str, path: &Path, cancel: &CancelToken) -> anyhow::Result<Option<Value>> {
        self.read.lock().push(path.to_owned());
        let mut held = self.held.lock();
        while *held {
            self.let_go.wait_for(&mut held, Duration::from_secs(10));
        }
        drop(held);
        Blake3.read(key, path, cancel)
    }
}

/// What `found` answers, asked again until it does, for ten seconds at
/// most.
fn until<T>(mut found: impl FnMut() -> Option<T>) -> T {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(found) = found() {
            return found;
        }
        assert!(std::time::Instant::now() < deadline, "never came");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Asked in a window, a cleaner answers at once and looks through as a
/// task of Activity's: Cancel there stops it and nothing is proposed; let
/// run, what it found is proposed for review once it ends.
#[test]
fn asked_in_a_window_a_cleaner_is_a_task_and_proposes_its_plan() {
    let tmp = base();
    let root = tmp.path().join("window ‘asked’");
    file(&root.join("a café.txt"), b"alike", 30);
    file(&root.join("copy/a café.txt"), b"alike", 10);
    let watched = Arc::new(Watched::held());
    let (app, cleaners) = watched_app(tmp.path(), &watched);
    let pane = app.workspace.read().active_id();
    let ask = || in_window(&app, pane, "cleaners.duplicates", &root);

    assert!(matches!(ask(), Outcome::Done), "answered at once");
    let task = until(|| app.tasks.running().pop());
    assert_eq!(task.title.english(), "Find duplicates in “window ‘asked’”");
    until(|| (!watched.read.lock().is_empty()).then_some(()));
    // Asked again meanwhile, by a script: under way, said.
    let said = Words::of_error(plan(&app, "cleaners.duplicates", &root).unwrap_err()).english();
    assert_eq!(
        said,
        "Find duplicates in “window ‘asked’” is under way already: what it finds is proposed for review once it ends"
    );
    assert!(app.tasks.cancel(task.id));
    watched.let_go();
    until(|| (cleaners.scanning() == 0).then_some(()));
    assert!(app.tasks.running().is_empty(), "gone from Activity");
    assert_eq!(app.pending_proposals(), 0, "stopped: nothing proposed");

    assert!(matches!(ask(), Outcome::Done));
    until(|| (app.pending_proposals() > 0).then_some(()));
    let proposed = app.take_proposals();
    assert_eq!(proposed.len(), 1);
    assert!(proposed[0].asks_review);
    assert_eq!(trashed(&proposed[0]), under(&root, &["copy/a café.txt"]));
    assert!(app.tasks.running().is_empty());
}

/// An app of the test's own with the plugin on, `watched` reading hashes;
/// the plugin, for its scans.
fn watched_app(dir: &Path, watched: &Arc<Watched>) -> (Arc<App>, Arc<CleanersPlugin>) {
    let app = App::new(AppConfig::ephemeral(dir.join("app"))).unwrap();
    app.fields
        .register("test", Arc::clone(watched) as Arc<dyn FieldProvider>);
    let cleaners = Arc::new(CleanersPlugin::default());
    app.plugins.add(Arc::clone(&cleaners) as _, &app);
    (app, cleaners)
}

/// `command` asked of `root` as the window asks: from a plan it makes, for
/// `pane`.
fn in_window(
    app: &App,
    pane: skwir_core::workspace::PaneId,
    command: &str,
    root: &Path,
) -> Outcome {
    let _window = skwir_core::app::asking_in(Some(pane));
    let args = serde_json::json!({ "root": PathArg::from(root) });
    app.dispatch(&Invocation::with_args(command, &args))
        .unwrap()
}

/// Turned off while a scan reads, the plugin stops it: nothing is
/// proposed, its task leaves Activity, its commands go; turned on again,
/// a scan runs to its proposal.
#[test]
fn turned_off_mid_scan_nothing_is_proposed_and_on_again_it_runs() {
    let tmp = base();
    let root = tmp.path().join("off ‘mid scan’");
    file(&root.join("a.txt"), b"alike", 30);
    file(&root.join("b.txt"), b"alike", 10);
    let watched = Arc::new(Watched::held());
    let (app, cleaners) = watched_app(tmp.path(), &watched);
    let pane = app.workspace.read().active_id();

    assert!(matches!(
        in_window(&app, pane, "cleaners.duplicates", &root),
        Outcome::Done
    ));
    until(|| (!watched.read.lock().is_empty()).then_some(()));
    assert!(app.plugins.set_enabled(crate::ID, false, &app));
    watched.let_go();
    until(|| (cleaners.scanning() == 0).then_some(()));
    assert!(app.scheduler.wait_idle(Duration::from_secs(10)));
    assert_eq!(app.pending_proposals(), 0, "stopped: nothing proposed");
    assert!(app.tasks.running().is_empty(), "gone from Activity");
    assert!(app.commands.get("cleaners.duplicates").is_none());

    assert!(app.plugins.set_enabled(crate::ID, true, &app));
    assert!(matches!(
        in_window(&app, pane, "cleaners.duplicates", &root),
        Outcome::Done
    ));
    until(|| (app.pending_proposals() > 0).then_some(()));
    assert_eq!(trashed(&app.take_proposals()[0]), under(&root, &["b.txt"]));
}

/// A volume's root is no hidden folder, though NTFS marks every drive's
/// hidden (`C:\`): stand-ins of the folders from a root up, as their
/// stats say. Only a hidden folder below a volume's root, on its volume,
/// counts; a volume mounted at a hidden folder, or one not stat-ed, says
/// nothing.
#[test]
fn a_volume_s_root_marked_hidden_hides_nothing() {
    use crate::walk::{Up, hidden_below_volumes};
    let up = |hidden, volume| Some(Up { hidden, volume });
    // C:\Users\me, C:\Users, C:\ (Hidden|System).
    assert!(!hidden_below_volumes(&[
        up(false, 1),
        up(false, 1),
        up(true, 1)
    ]));
    // C:\Users\me\AppData\Local, …\AppData (hidden), …
    assert!(hidden_below_volumes(&[
        up(false, 1),
        up(true, 1),
        up(false, 1),
        up(false, 1),
        up(true, 1)
    ]));
    // A drive mounted at a hidden folder: its root, marked, on another
    // volume than what holds it.
    assert!(!hidden_below_volumes(&[
        up(false, 2),
        up(true, 2),
        up(false, 1),
        up(false, 1)
    ]));
    // A hidden folder whose holder could not be stat-ed.
    assert!(!hidden_below_volumes(&[up(false, 1), up(true, 1), None]));
    assert!(!hidden_below_volumes(&[]));
}

/// Asked by a script or an agent, the plan is the answer, asking review.
#[test]
fn asked_elsewhere_the_plan_is_the_answer_and_asks_review() {
    let tmp = base();
    let root = tmp.path().join("script ‘asked’");
    file(&root.join("one.txt"), b"twice", 30);
    file(&root.join("two.txt"), b"twice", 10);
    let app = app(tmp.path(), true);
    let plan = plan(&app, "cleaners.duplicates", &root).unwrap();
    assert!(plan.asks_review);
    assert!(app.tasks.running().is_empty(), "gone once made");
}

/// Files of one size are hashed only where both their ends are alike: one
/// that differs in its first or its last bytes is never read whole; a
/// file no larger than both ends is hashed at once.
#[test]
fn only_files_alike_at_both_ends_are_hashed() {
    let tmp = base();
    let root = tmp.path().join("ends ‘alike’");
    let size = usize::try_from(3 * crate::duplicates::GLANCE).unwrap();
    let same = vec![7_u8; size];
    let with = |at: usize| {
        let mut bytes = same.clone();
        bytes[at] = 1;
        bytes
    };
    file(&root.join("same one.bin"), &same, 30);
    file(&root.join("same two.bin"), &same, 10);
    file(&root.join("other start.bin"), &with(0), 10);
    file(&root.join("other end.bin"), &with(size - 1), 10);
    file(&root.join("other middle.bin"), &with(size / 2), 10);
    file(&root.join("small a"), b"tiny", 30);
    file(&root.join("small b"), b"tiny", 10);
    let watched = Arc::new(Watched::default());
    let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
    app.fields
        .register("test", Arc::clone(&watched) as Arc<dyn FieldProvider>);
    app.plugins.add(Arc::new(CleanersPlugin::default()), &app);

    let plan = plan(&app, "cleaners.duplicates", &root).unwrap();
    assert_eq!(trashed(&plan), under(&root, &["same two.bin", "small b"]));
    assert_eq!(
        watched.names_read(),
        [
            "other middle.bin",
            "same one.bin",
            "same two.bin",
            "small a",
            "small b"
        ]
    );
}

/// What is hidden below the root is never looked in nor taken: a copy in
/// an application's hidden folder stays, though modified after the one
/// kept, and so does a hidden file; asked of a hidden folder, what is
/// hidden in it is looked through.
#[cfg(target_os = "linux")]
#[test]
fn what_is_hidden_below_the_root_is_never_taken() {
    let tmp = unhidden();
    let home = tmp.path().join("home ‘like’");
    let font = b"the bytes of a font, downloaded then installed";
    file(&home.join("Downloads/a font.ttf"), font, 30);
    file(&home.join(".local/share/fonts/a font.ttf"), font, 1);
    file(&home.join("profile copy"), b"settings", 30);
    file(&home.join(".profile"), b"settings", 1);
    folder(&home.join(".config/empty"));
    folder(&home.join("Old empty"));
    let app = app(tmp.path(), true);

    let said = Words::of_error(plan(&app, "cleaners.duplicates", &home).unwrap_err()).english();
    assert!(said.contains("no duplicates below"), "{said}");
    let empty = plan(&app, "cleaners.empty_folders", &home).unwrap();
    assert_eq!(trashed(&empty), under(&home, &["Old empty"]));

    let fonts = home.join(".local/share");
    file(&fonts.join(".kept/a font.ttf"), font, 2);
    let copies = plan(&app, "cleaners.duplicates", &fonts).unwrap();
    assert_eq!(trashed(&copies), under(&fonts, &["fonts/a font.ttf"]));
    let empty = plan(&app, "cleaners.empty_folders", &home.join(".config")).unwrap();
    assert_eq!(trashed(&empty), under(&home, &[".config/empty"]));
}

/// The head of a PNG `width` × `height`, then `rest`: what a picture's
/// header says of its size, the looks being a test's own.
fn png(width: u32, height: u32, rest: &[u8]) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
    bytes.extend_from_slice(rest);
    bytes
}

/// A picture's looks as a test says them, by its name (`None`: one of a
/// single color; a name not said: not read), counting what it is asked.
/// It takes every name, so the cleaner alone keeps to pictures.
#[derive(Default)]
struct Looks {
    said: std::collections::HashMap<&'static str, Option<u64>>,
    asked: parking_lot::Mutex<Vec<PathBuf>>,
}

impl Looks {
    fn of(said: &[(&'static str, Option<u64>)]) -> Self {
        Looks {
            said: said.iter().copied().collect(),
            ..Looks::default()
        }
    }

    #[cfg(unix)] // Asked by the Unix test alone.
    fn names_asked(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .asked
            .lock()
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl FieldProvider for Looks {
    fn id(&self) -> &'static str {
        "test-looks"
    }

    fn keys(&self) -> &'static [&'static str] {
        &[keys::PHASH]
    }

    fn accepts(&self, _key: &str, _name: &OsStr) -> bool {
        true
    }

    fn read(
        &self,
        _key: &str,
        path: &Path,
        _cancel: &CancelToken,
    ) -> anyhow::Result<Option<Value>> {
        self.asked.lock().push(path.to_owned());
        let name = path.file_name().unwrap().to_string_lossy();
        match self.said.get(name.as_ref()) {
            Some(looks) => Ok(looks.map(Value::UInt)),
            None => anyhow::bail!("no thumbnail made of it"),
        }
    }
}

/// An app of the test's own with the plugin on and `looks` reading
/// pictures' looks.
fn looks_app(dir: &Path, looks: &Arc<Looks>) -> Arc<App> {
    let app = App::new(AppConfig::ephemeral(dir.join("app"))).unwrap();
    app.fields
        .register("test", Arc::clone(looks) as Arc<dyn FieldProvider>);
    app.plugins.add(Arc::new(CleanersPlugin::default()), &app);
    app
}

/// Some looks, and copies of them a few bits apart.
const LOOKS_A: u64 = 0x9d3a_51c7_e2f0_486b;
const LOOKS_B: u64 = 0x13f8_a06c_5b29_d7e4;
#[cfg(unix)] // Used by the Unix test alone.
const LOOKS_C: u64 = 0x6e45_c91b_07ad_f238;

/// Of each group of pictures that look alike, the one with the most pixels
/// is kept, then the one modified first; the others are offered for the
/// trash, each marked unsure and saying why. A hard link is one picture:
/// never alike to itself, and where its file goes every name of it goes. A
/// picture alike only to one taken is no part of the group (no chain).
/// What is no picture is never asked, nor what a private folder holds; a
/// picture of one color, or one not read, is left out and said.
#[cfg(unix)]
#[test]
fn similar_pictures_keep_the_best_and_offer_the_others_unsure() {
    let tmp = base();
    let root = tmp.path().join("pictures ‘alike’");
    // Group A: the largest is kept, however new.
    file(&root.join("it's big.png"), &png(4000, 3000, b"1"), 1);
    file(&root.join("a.png"), &png(2000, 1500, b"2"), 30);
    file(&root.join("copies/a “small”.jpg"), &png(500, 375, b"3"), 10);
    folder(&root.join("links"));
    std::fs::hard_link(root.join("a.png"), root.join("links/same as a.png")).unwrap();
    // Group B: as many pixels, the one modified first is kept.
    file(&root.join("b old.png"), &png(800, 600, b"4"), 100);
    file(&root.join("b new café.png"), &png(800, 600, b"5"), 2);
    // A chain: x looks like y, y like z, z not like x: z stays.
    file(&root.join("x.png"), &png(900, 900, b"6"), 9);
    file(&root.join("y.png"), &png(800, 800, b"7"), 9);
    file(&root.join("z.png"), &png(700, 700, b"8"), 9);
    // Two names of one picture, like nothing else.
    file(&root.join("solo.png"), &png(100, 100, b"9"), 9);
    std::fs::hard_link(root.join("solo.png"), root.join("solo link.png")).unwrap();
    file(&root.join("blank.png"), &png(100, 100, b"10"), 9);
    file(&root.join("broken.png"), b"not a picture's bytes", 9);
    file(&root.join("notes.txt"), b"no picture", 9);
    file(&root.join("private stuff/.private"), b"", 3);
    file(
        &root.join("private stuff/a copy.png"),
        &png(2000, 1500, b"11"),
        1,
    );
    let looks = Arc::new(Looks::of(&[
        ("it's big.png", Some(LOOKS_A)),
        ("a.png", Some(LOOKS_A ^ 0b101)),
        ("same as a.png", Some(LOOKS_A ^ 0b101)),
        ("a “small”.jpg", Some(LOOKS_A ^ 0b1110_0000)),
        ("b old.png", Some(LOOKS_B)),
        ("b new café.png", Some(LOOKS_B ^ 1 << 40)),
        ("x.png", Some(LOOKS_C)),
        ("y.png", Some(LOOKS_C ^ 0x3f)),
        ("z.png", Some(LOOKS_C ^ 0xfff)),
        ("solo.png", Some(!LOOKS_A)),
        ("solo link.png", Some(!LOOKS_A)),
        ("blank.png", None),
        ("a copy.png", Some(LOOKS_A)),
    ]));
    let app = looks_app(tmp.path(), &looks);

    let plan = plan(&app, "cleaners.similar_pictures", &root).unwrap();
    let mut got = trashed(&plan);
    got.sort();
    let mut expected = under(
        &root,
        &[
            "a.png",
            "b new café.png",
            "copies/a “small”.jpg",
            "links/same as a.png",
            "y.png",
        ],
    );
    expected.sort();
    assert_eq!(got, expected);
    assert_eq!(plan.title.english(), "move 5 similar pictures to the trash");
    let kept = plan.clone().keeping(&[true, false, false, false, false]);
    assert_eq!(kept.title.english(), "move 1 similar picture to the trash");
    // Each unsure, starting left out, the closer the surer, and saying why.
    assert!(plan.unsure_below() >= 1.0 && plan.unsure_left_out);
    let said: std::collections::HashMap<PathBuf, (String, f32)> =
        trashed(&plan).into_iter().zip(marks(&plan)).collect();
    let (reason, sure) = &said[&root.join("b new café.png")];
    assert_eq!(
        reason,
        "Looks like b old.png, which is kept: it was modified first"
    );
    assert!((*sure - (1.0 - 2.0 / 33.0)).abs() < 1e-6, "{sure}");
    let (reason, _) = &said[&root.join("links/same as a.png")];
    assert_eq!(
        reason,
        "Looks like it's big.png, which is kept: it has more pixels"
    );
    let (_, farther) = &said[&root.join("copies/a “small”.jpg")];
    assert!(farther < sure && *farther < 1.0, "{farther}");
    assert_eq!(
        said[&root.join("y.png")].0,
        "Looks like x.png, which is kept: it has more pixels"
    );
    let note = english(plan.note.as_ref());
    assert!(
        note.contains("the one with the most pixels is kept"),
        "{note}"
    );
    assert!(note.contains("it's big.png"), "{note}");
    assert!(note.contains("1 picture could not be read"), "{note}");
    assert!(
        note.contains("1 picture of one color is left out"),
        "{note}"
    );
    // Asked once a picture (one name of each file), never of what is no
    // picture, nor in a private folder.
    assert_eq!(
        looks.names_asked(),
        [
            "a “small”.jpg",
            "a.png",
            "b new café.png",
            "b old.png",
            "blank.png",
            "broken.png",
            "it's big.png",
            "solo.png",
            "x.png",
            "y.png",
            "z.png"
        ]
    );
}

/// Where nothing reads a picture's looks, nothing is walked and the error
/// says what is missing; a distance past the most is refused.
#[test]
fn without_looks_no_picture_is_alike_and_the_error_says_why() {
    let tmp = base();
    let root = tmp.path().join("no looks");
    file(&root.join("a.png"), &png(10, 10, b""), 9);
    let app = app(tmp.path(), true);
    let said =
        Words::of_error(plan(&app, "cleaners.similar_pictures", &root).unwrap_err()).english();
    assert!(
        said.contains("which the Index plugin reads, and it is off"),
        "{said}"
    );
    let looks = Arc::new(Looks::of(&[("a.png", Some(LOOKS_A))]));
    let app = looks_app(&tmp.path().join("second"), &looks);
    let args = serde_json::json!({ "root": PathArg::from(root.as_path()), "distance": 17 });
    let error = app
        .dispatch(&Invocation::with_args("cleaners.similar_pictures", &args))
        .unwrap_err();
    assert_eq!(Words::of_error(error).english(), "distance is at most 16");
    assert!(looks.asked.lock().is_empty());
    let said =
        Words::of_error(plan(&app, "cleaners.similar_pictures", &root).unwrap_err()).english();
    assert!(said.starts_with("no similar pictures below"), "{said}");
}

/// A distance asked is kept to: pictures 3 bits apart are alike at 3, not
/// at 2.
#[test]
fn the_distance_asked_is_kept_to() {
    let tmp = base();
    let root = tmp.path().join("near ‘enough’");
    file(&root.join("one.png"), &png(20, 20, b"1"), 30);
    file(&root.join("two.png"), &png(20, 20, b"2"), 10);
    let looks = Arc::new(Looks::of(&[
        ("one.png", Some(LOOKS_B)),
        ("two.png", Some(LOOKS_B ^ 0b111)),
    ]));
    let app = looks_app(tmp.path(), &looks);
    let at = |distance: u32| {
        let args =
            serde_json::json!({ "root": PathArg::from(root.as_path()), "distance": distance });
        match app.dispatch(&Invocation::with_args("cleaners.similar_pictures", &args)) {
            Ok(Outcome::Plan(plan)) => trashed(&plan),
            Ok(other) => panic!("no plan but {other:?}"),
            Err(_) => Vec::new(),
        }
    };
    assert_eq!(at(3), under(&root, &["two.png"]));
    assert!(at(2).is_empty());
}

/// A step left out in the review is not applied and not in the undo; undo
/// brings back what went, and the tree is as it was.
#[cfg(target_os = "linux")]
#[test]
fn a_similar_picture_left_out_stays_and_undo_restores_the_rest() {
    let tmp = base();
    let root = tmp.path().join("undo ‘alike’");
    file(&root.join("kept.png"), &png(1000, 800, b"kept"), 30);
    file(&root.join("sub/copy “one”.png"), &png(500, 400, b"one"), 2);
    file(&root.join("sub/copy two.png"), &png(250, 200, b"two"), 2);
    let looks = Arc::new(Looks::of(&[
        ("kept.png", Some(LOOKS_A)),
        ("copy “one”.png", Some(LOOKS_A ^ 1)),
        ("copy two.png", Some(LOOKS_A ^ 3)),
    ]));
    let app = looks_app(tmp.path(), &looks);
    let plan = plan(&app, "cleaners.similar_pictures", &root).unwrap();
    assert_eq!(
        trashed(&plan),
        under(&root, &["sub/copy two.png", "sub/copy “one”.png"])
    );
    let kept = plan.keeping(&[true, false]);
    let cancel = CancelToken::new();
    let done = app.executor.execute_blocking(&kept, &cancel);
    assert_eq!(done.applied, 1, "{:?}", done.error);
    assert!(!root.join("sub/copy two.png").exists());
    assert!(root.join("sub/copy “one”.png").exists());
    // Gone from the copy left out: undo would not touch it.
    std::fs::remove_file(root.join("sub/copy “one”.png")).unwrap();
    let undone = app.executor.undo_blocking(&cancel).expect("an undo");
    assert!(undone.error.is_none(), "{:?}", undone.error);
    assert_eq!(undone.applied, 1);
    assert_eq!(
        std::fs::read(root.join("sub/copy two.png")).unwrap(),
        png(250, 200, b"two")
    );
    assert!(!root.join("sub/copy “one”.png").exists());
    assert_eq!(
        std::fs::read(root.join("kept.png")).unwrap(),
        png(1000, 800, b"kept")
    );
}

/// A small generator of numbers, the same at every run (xorshift64*).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// `hash` with `bits` of its bits flipped, each one once.
    fn flipped(&mut self, hash: u64, bits: u32) -> u64 {
        let mut flipped = hash;
        while (flipped ^ hash).count_ones() < bits {
            flipped ^= 1 << (self.next() % 64);
        }
        flipped
    }
}

/// The groups as a comparison of each with each makes them: the files that
/// look like another, by their order, each keeping every file not taken
/// within the distance.
fn grouped_slowly(hashes: &[u64], distance: u32) -> Vec<crate::alike::Alike> {
    let near = |a: usize, b: usize| (hashes[a] ^ hashes[b]).count_ones() <= distance;
    let alike: Vec<usize> = (0..hashes.len())
        .filter(|&a| (0..hashes.len()).any(|b| b != a && near(a, b)))
        .collect();
    let mut taken = vec![false; hashes.len()];
    let mut groups = Vec::new();
    for &kept in &alike {
        if taken[kept] {
            continue;
        }
        taken[kept] = true;
        let others: Vec<(usize, u32)> = alike
            .iter()
            .filter(|&&other| !taken[other] && near(kept, other))
            .map(|&other| (other, (hashes[kept] ^ hashes[other]).count_ones()))
            .collect();
        for (other, _) in &others {
            taken[*other] = true;
        }
        if !others.is_empty() {
            groups.push(crate::alike::Alike { kept, others });
        }
    }
    groups
}

/// The groups the multi-index makes are those a comparison of each with
/// each makes, at every distance, among clusters, bursts, equal hashes and
/// lone ones.
#[test]
fn the_multi_index_groups_as_comparing_each_with_each() {
    let mut dice = Dice(0x5eed_1234_abcd_0001);
    for distance in [0, 1, 3, 4, 7, 10, 12, 16] {
        let mut hashes: Vec<u64> = Vec::new();
        for _ in 0..60 {
            let centre = dice.next();
            hashes.push(centre);
            for _ in 0..dice.next() % 6 {
                let bits = u32::try_from(dice.next() % 20).unwrap();
                hashes.push(dice.flipped(centre, bits));
            }
            if dice.next().is_multiple_of(5) {
                hashes.push(centre);
            }
        }
        for _ in 0..300 {
            hashes.push(dice.next());
        }
        let by_index = |files: Vec<usize>| {
            let mut files = files;
            files.sort_unstable();
            Ok(files)
        };
        let fast = crate::alike::group(&hashes, distance, by_index, &CancelToken::new()).unwrap();
        assert_eq!(fast, grouped_slowly(&hashes, distance), "at {distance}");
    }
}

/// Every way of cutting the 64 bits finds, from each hash, every other
/// within the distance and only those, each once: the radii's steps sum to
/// the distance and one, the widths to 64, none wider than 16.
#[test]
fn every_layout_finds_what_comparing_finds() {
    use crate::alike::{Index, Layout};
    let mut dice = Dice(0x1a70_u64 << 32 | 7);
    let mut hashes: Vec<u64> = Vec::new();
    for _ in 0..40 {
        let centre = dice.next();
        hashes.push(centre);
        for _ in 0..4 {
            let bits = u32::try_from(dice.next() % 18).unwrap();
            hashes.push(dice.flipped(centre, bits));
        }
    }
    hashes.sort_unstable();
    hashes.dedup();
    for distance in 0..=16 {
        for count in 4..=16 {
            for n in [hashes.len(), 100_000, 10_000_000] {
                let layout = Layout::spread(count, n, distance);
                let steps: u32 = layout
                    .blocks
                    .iter()
                    .filter_map(|block| block.radius.map(|radius| radius + 1))
                    .sum();
                assert_eq!(steps, distance + 1, "{layout:?}");
                assert_eq!(layout.blocks.iter().map(|b| b.width).sum::<u32>(), 64);
                assert!(layout.blocks.iter().all(|block| block.width <= 16));
                let mut index = Index::laid_out(&hashes, distance, &layout);
                for at in (0..hashes.len()).step_by(7) {
                    let mut found = Vec::new();
                    index.near(at, |other, apart| found.push((other, apart)));
                    found.sort_unstable();
                    let expected: Vec<(usize, u32)> = (0..hashes.len())
                        .filter(|&other| other != at)
                        .map(|other| (other, (hashes[at] ^ hashes[other]).count_ones()))
                        .filter(|&(_, apart)| apart <= distance)
                        .collect();
                    assert_eq!(found, expected, "{layout:?} from {at}");
                }
            }
        }
    }
    let chosen = Layout::for_hashes(101_000, 10);
    eprintln!("for 101,000 hashes within 10 bits: {chosen:?}");
    assert!(chosen.blocks.iter().all(|block| block.width <= 16));
}

/// This thread's time on a CPU, where the system says it (Linux): what a
/// measurement reads on a machine busy with other work.
fn cpu_time() -> Option<Duration> {
    let stat = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let nanos = stat.split_whitespace().next()?.parse::<u64>().ok()?;
    Some(Duration::from_nanos(nanos))
}

/// A measurement, not a test: the time on a CPU of marking which of
/// 101,000 random hashes are within 10 bits of another, by the layout
/// chosen and by others, each thrice.
#[test]
#[ignore = "a measurement: run alone, in a release build"]
fn measure_layouts() {
    use crate::alike::{Block, Index, Layout};
    let mut dice = Dice(0x0dd5_eed5_0000_0001);
    let mut hashes: Vec<u64> = (0..101_000).map(|_| dice.next()).collect();
    hashes.sort_unstable();
    hashes.dedup();
    let n = hashes.len();
    let even = |count: u32, radius: u32| Layout {
        blocks: (0..count)
            .map(|block| Block {
                width: 64 / count + u32::from(block < 64 % count),
                radius: Some(radius),
            })
            .collect(),
    };
    let layouts = [
        ("chosen", Layout::for_hashes(n, 10)),
        ("4 blocks, 2 2 2 1", Layout::spread(4, n, 10)),
        ("4 blocks, 2 each", even(4, 2)),
        ("5 blocks, spread", Layout::spread(5, n, 10)),
        ("6 blocks, spread", Layout::spread(6, n, 10)),
        ("8 blocks, spread", Layout::spread(8, n, 10)),
    ];
    for round in 0..3 {
        for (name, layout) in &layouts {
            let before = cpu_time();
            let index = Index::laid_out(&hashes, 10, layout);
            let mut near = vec![false; n];
            index.mark_near(&mut near, &CancelToken::new()).unwrap();
            let took = before.zip(cpu_time()).map(|(b, a)| a.saturating_sub(b));
            let met = near.iter().filter(|near| **near).count();
            eprintln!("round {round}, {name}: {took:?} on a CPU, {met} near");
        }
    }
}

/// 100,000 random looks and 1,000 copies a few bits from some of them are
/// grouped without comparing each with each, in under a second in a
/// release build: nearly every copy with its picture (random looks meet
/// within 10 bits too, some 50 pairs among 100,000: a picture taken first
/// by one of those leaves its copy apart, or alone where it looks like no
/// other), each within the distance of the one kept, none in two groups.
/// That the groups are those a comparison of each with each makes is
/// `the_multi_index_groups_as_comparing_each_with_each`.
#[test]
fn a_hundred_thousand_pictures_are_grouped_quickly() {
    let mut dice = Dice(0x0dd5_eed5_0000_0001);
    let mut hashes: Vec<u64> = (0..100_000).map(|_| dice.next()).collect();
    for original in 0..1000 {
        let bits = u32::try_from(1 + dice.next() % 8).unwrap();
        let copy = dice.flipped(hashes[original * 97], bits);
        hashes.push(copy);
    }
    let distance = crate::similar::DISTANCE;
    let (started, before) = (std::time::Instant::now(), cpu_time());
    let groups = crate::alike::group(
        &hashes,
        distance,
        |mut files| {
            files.sort_unstable();
            Ok(files)
        },
        &CancelToken::new(),
    )
    .unwrap();
    let took = started.elapsed();
    let cpu = before.zip(cpu_time()).map(|(b, a)| a.saturating_sub(b));
    eprintln!(
        "100,000 + 1,000 looks grouped in {took:?} ({cpu:?} on a CPU): {} groups",
        groups.len()
    );
    let mut group_of = std::collections::HashMap::new();
    for (at, group) in groups.iter().enumerate() {
        assert!(group_of.insert(group.kept, at).is_none());
        for &(other, apart) in &group.others {
            assert!(group_of.insert(other, at).is_none());
            assert_eq!(apart, (hashes[group.kept] ^ hashes[other]).count_ones());
            assert!(apart <= distance);
        }
    }
    let mut apart = 0;
    for original in 0..1000 {
        let (picture, copy) = (original * 97, 100_000 + original);
        if !group_of.contains_key(&copy) || group_of.get(&picture) != group_of.get(&copy) {
            apart += 1;
        }
    }
    eprintln!("copies apart from their picture: {apart} of 1,000");
    assert!(apart <= 10, "{apart}");
    // Judged by the time on a CPU where there is one (a machine busy with
    // other work stretches the rest): some 0.3 s in a release build where
    // it was measured (2026-12-08), a second allowed for slower machines; a
    // debug build runs the same loops some ten times slower.
    let most = if cfg!(debug_assertions) {
        Duration::from_secs(30)
    } else {
        Duration::from_secs(1)
    };
    let spent = cpu.unwrap_or(took);
    assert!(spent < most, "{spent:?}");
}

/// Clean Up (#58) offers each cleaner for the folder selected alone, else
/// the folder shown with nothing selected, else the folder the asker names;
/// never for a file, a link or several; Find Duplicates only where hashes
/// are read. Each item looks below its folder, its `root`.
#[test]
fn clean_up_offers_the_cleaners_for_one_folder() {
    use skwir_core::Location;
    use skwir_core::registry::{MenuItem, submenus};

    #[derive(serde::Deserialize)]
    struct Answer {
        items: Vec<MenuItem>,
    }

    let tmp = base();
    let root = tmp.path().join("shown 'ü'");
    std::fs::create_dir_all(root.join("sub folder").join("empty")).unwrap();
    std::fs::create_dir_all(root.join("other")).unwrap();
    std::fs::write(root.join("a file"), b"x").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("sub folder"), root.join("link")).unwrap();
    let answered = |app: &App, pane, folder: Option<&Path>| -> Vec<MenuItem> {
        let mut args = serde_json::json!({ "pane": pane });
        if let Some(folder) = folder {
            args["folder"] = serde_json::json!(PathArg::from(folder.to_owned()));
        }
        let Ok(Outcome::Value(value)) =
            app.dispatch(&Invocation::with_args("cleaners.clean_up_menu", &args))
        else {
            panic!("an answer");
        };
        serde_json::from_value::<Answer>(value).unwrap().items
    };
    let roots = |items: &[MenuItem]| -> Vec<(String, PathBuf)> {
        items
            .iter()
            .map(|item| {
                assert_eq!(item.submenu_id(), Some(submenus::CLEAN_UP));
                let root: PathArg =
                    serde_json::from_value(item.command.args["root"].clone()).unwrap();
                (item.command.name.to_string(), PathBuf::from(root))
            })
            .collect()
    };

    let app = app(tmp.path(), true);
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::from_path(&root)).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let select = |names: &[&str]| {
        let mut ws = app.workspace.write();
        let p = ws.pane_mut(pane).unwrap();
        let ids: Vec<_> = names
            .iter()
            .map(|name| p.listing.find_by_name(name.as_ref()).unwrap().id)
            .collect();
        p.selection.set(ids);
    };
    assert_eq!(
        roots(&answered(&app, pane, None)),
        [
            ("cleaners.duplicates".to_owned(), root.clone()),
            ("cleaners.empty_folders".to_owned(), root.clone()),
        ],
        "nothing selected: the folder shown; no looks read, no similar pictures"
    );
    select(&["sub folder"]);
    let items = answered(&app, pane, None);
    assert_eq!(roots(&items)[0].1, root.join("sub folder"));
    // The item's own command, as the menu runs it: what it plans is below
    // its folder alone.
    let empty = items
        .iter()
        .find(|item| &*item.command.name == "cleaners.empty_folders")
        .unwrap();
    let Ok(Outcome::Plan(plan)) = app.dispatch(&empty.command) else {
        panic!("a plan");
    };
    let trashed = trashed(&plan);
    assert!(
        !trashed.is_empty()
            && trashed
                .iter()
                .all(|p| p.starts_with(root.join("sub folder"))),
        "only below the folder selected, never `other` beside it: {trashed:?}"
    );
    select(&["a file"]);
    assert!(answered(&app, pane, None).is_empty(), "a file is no folder");
    assert_eq!(
        roots(&answered(&app, pane, Some(&root)))[0].1,
        root,
        "the folder the asker names, for a file selected"
    );
    select(&["sub folder", "other"]);
    assert!(answered(&app, pane, None).is_empty(), "several folders");
    #[cfg(unix)]
    {
        select(&["link"]);
        assert!(
            answered(&app, pane, None).is_empty(),
            "no cleaner walks a link"
        );
    }

    let no_hashes = self::app(&tmp.path().join("second"), false);
    let pane = no_hashes.workspace.read().active_id();
    no_hashes
        .navigate(pane, &Location::from_path(&root))
        .unwrap();
    assert!(no_hashes.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(
        roots(&answered(&no_hashes, pane, None)),
        [("cleaners.empty_folders".to_owned(), root.clone())],
        "without the Index plugin's hashes, no duplicates"
    );
}
