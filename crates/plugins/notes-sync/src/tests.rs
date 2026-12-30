//! Two machines syncing a folder's notes through one notes file: each an
//! app of its own (its own cache, so its own base), its own copy of the
//! folder, notes kept by a stand-in store beside each file.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use skwir_core::app::{App, AppConfig};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, Outcome};
use skwir_core::notes::raw::RawKey;
use skwir_core::notes::{Holds, Kept, Notes, NotesStore, Probe, Tag, Write, Wrote};
use skwir_core::op::{Change, Plan};
use skwir_core::words::Words;

use super::*;

/// Notes as JSON in `<name>.n` beside each file.
struct Beside;

fn beside(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap().to_os_string();
    name.push(".n");
    path.with_file_name(name)
}

impl NotesStore for Beside {
    fn id(&self) -> &'static str {
        "beside"
    }
    fn title(&self) -> Words {
        Words::as_written("Beside")
    }
    fn kept(&self) -> Kept {
        Kept::Beside
    }
    fn holds(&self) -> Holds {
        Holds {
            tags: true,
            rating: true,
            comment: true,
            ..Holds::default()
        }
    }
    fn default_write(&self) -> Write {
        Write::Create
    }
    fn read(
        &self,
        _: &Path,
        files: &[Probe<'_>],
        _: Option<&skwir_core::metadata::Listed<'_>>,
    ) -> Vec<Option<Notes>> {
        files
            .iter()
            .map(|f| serde_json::from_slice(&std::fs::read(beside(f.path)).ok()?).ok())
            .collect()
    }
    fn keys(&self, f: &Probe<'_>, _: bool) -> Vec<RawKey> {
        vec![RawKey::Beside {
            path: beside(f.path).file_name().unwrap().into(),
        }]
    }
    fn write(&self, f: &Probe<'_>, notes: &Notes, _: bool) -> std::io::Result<Wrote> {
        std::fs::write(beside(f.path), serde_json::to_vec(notes).unwrap())?;
        Ok(Wrote::Written)
    }
}

/// A machine: an app with the stand-in store and the plugin, syncing
/// `folder` with `file`.
fn machine(dir: &Path, folder: &Path, file: &Path) -> Arc<App> {
    let app = App::new(AppConfig::ephemeral(dir)).unwrap();
    app.register_notes_store("test", Arc::new(Beside));
    app.plugins.add(Arc::new(NotesSyncPlugin::default()), &app);
    let mut record = toml::Table::new();
    record.insert("id".into(), "one".into());
    record.insert("folder".into(), folder.to_string_lossy().as_ref().into());
    record.insert("file".into(), file.to_string_lossy().as_ref().into());
    app.settings.set(
        FOLDERS,
        toml::Value::Array(vec![toml::Value::Table(record)]),
    );
    app
}

/// Give `path` (made if missing) these notes, as another application
/// would.
fn noted(path: &Path, tags: &[&str], rating: Option<u64>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    if !path.exists() {
        std::fs::write(path, b"x").unwrap();
    }
    let notes = Notes {
        tags: tags.iter().map(|t| Tag::named((*t).to_owned())).collect(),
        rating,
        ..Notes::default()
    };
    std::fs::write(beside(path), serde_json::to_vec(&notes).unwrap()).unwrap();
}

/// The tags `path` holds here.
fn tags(path: &Path) -> Vec<String> {
    std::fs::read(beside(path))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Notes>(&bytes).ok())
        .map(|notes| notes.tags.into_iter().map(|t| t.name).collect())
        .unwrap_or_default()
}

fn sync(app: &App) -> anyhow::Result<Option<Plan>> {
    let args = serde_json::json!({ "id": "one" });
    match app.dispatch(&Invocation::with_args(SYNC, &args))? {
        Outcome::Plan(plan) => Ok(Some(plan)),
        Outcome::Value(_) => Ok(None),
        other => panic!("no plan but {other:?}"),
    }
}

/// Apply `plan`, every step.
fn apply(app: &App, plan: &Plan) {
    let done = app.executor.execute_blocking(plan, &CancelToken::new());
    assert!(done.error.is_none(), "{:?}", done.error);
}

/// The files a plan sets notes of, by name, the notes file's step left
/// out.
fn set(plan: &Plan) -> Vec<String> {
    plan.steps
        .iter()
        .filter(|step| step.kind() != step::WRITE)
        .map(|step| match step.describe() {
            Change::Metadata { path, .. } => {
                path.file_name().unwrap().to_string_lossy().into_owned()
            }
            other => panic!("not a notes step: {other:?}"),
        })
        .collect()
}

#[test]
fn two_machines_meet_in_the_notes_file_and_undo_goes_back() {
    let tmp = tempfile::tempdir().unwrap();
    let (a_dir, b_dir) = (tmp.path().join("a"), tmp.path().join("b"));
    // Each machine's copy of the folder, with names to keep: a quote, an
    // accent, a space, a folder below.
    let (a_root, b_root) = (tmp.path().join("photos a"), tmp.path().join("photos b"));
    let notes_file = tmp.path().join("shared").join("photos.skwir-notes.jsonl");
    std::fs::create_dir_all(notes_file.parent().unwrap()).unwrap();
    noted(&a_root.join("l'été.jpg"), &["x"], None);
    noted(&a_root.join("sub/b c.jpg"), &["y"], Some(6));
    std::fs::create_dir_all(&b_root).unwrap();
    std::fs::write(b_root.join("l'été.jpg"), b"x").unwrap();
    noted(&b_root.join("z.jpg"), &["z"], None);
    let a = machine(&a_dir, &a_root, &notes_file);
    let b = machine(&b_dir, &b_root, &notes_file);

    // A first: nothing changes here, the notes file is made.
    let plan = sync(&a).unwrap().expect("a plan");
    assert!(set(&plan).is_empty(), "{:?}", set(&plan));
    apply(&a, &plan);
    let text = std::fs::read_to_string(&notes_file).unwrap();
    assert!(text.starts_with("{\"skwir-notes\":1}\n"), "{text}");
    assert!(
        text.contains("\"path\":\"l'été.jpg\",\"tags\":[\"x\"]"),
        "{text}"
    );
    assert!(text.contains("\"path\":\"sub/b c.jpg\",\"tags\":[\"y\"],\"rating\":6"));
    // Synced again, both sides agree.
    assert!(sync(&a).unwrap().is_none());

    // B: its file gets A's tag; its own goes in the file; A's file B has
    // not is left as it is.
    let plan = sync(&b).unwrap().expect("a plan");
    assert_eq!(set(&plan), ["l'été.jpg"]);
    apply(&b, &plan);
    assert_eq!(tags(&b_root.join("l'été.jpg")), ["x"]);
    let text = std::fs::read_to_string(&notes_file).unwrap();
    assert!(
        text.contains("z.jpg") && text.contains("sub/b c.jpg"),
        "{text}"
    );

    // A takes x off and gives w: the file follows, nothing changes in A.
    noted(&a_root.join("l'été.jpg"), &["w"], None);
    let plan = sync(&a).unwrap().expect("a plan");
    assert!(set(&plan).is_empty());
    apply(&a, &plan);

    // B: x is gone there, w came: both followed, as the base says.
    let before = std::fs::read_to_string(&notes_file).unwrap();
    let plan = sync(&b).unwrap().expect("a plan");
    assert_eq!(set(&plan), ["l'été.jpg"]);
    apply(&b, &plan);
    assert_eq!(tags(&b_root.join("l'été.jpg")), ["w"]);

    // Undo: B's file and the notes file as they were.
    let undone = b
        .executor
        .undo_blocking(&CancelToken::new())
        .expect("an undo");
    assert!(undone.error.is_none(), "{:?}", undone.error);
    assert_eq!(tags(&b_root.join("l'été.jpg")), ["x"]);
    assert_eq!(std::fs::read_to_string(&notes_file).unwrap(), before);
}

#[test]
fn a_rating_both_changed_keeps_this_machine_s_and_says_so() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let notes_file = tmp.path().join("notes.jsonl");
    noted(&root.join("a.jpg"), &[], Some(4));
    let app = machine(&tmp.path().join("app"), &root, &notes_file);
    apply(&app, &sync(&app).unwrap().unwrap());
    // Another machine rated it 8; this one 6.
    std::fs::write(
        &notes_file,
        "{\"skwir-notes\":1}\n{\"path\":\"a.jpg\",\"rating\":8}\n",
    )
    .unwrap();
    noted(&root.join("a.jpg"), &[], Some(6));
    let plan = sync(&app).unwrap().unwrap();
    assert!(set(&plan).is_empty());
    let note = plan.note.as_ref().expect("a note").english();
    assert!(note.contains("this machine's is kept"), "{note}");
    apply(&app, &plan);
    assert!(
        std::fs::read_to_string(&notes_file)
            .unwrap()
            .contains("\"rating\":6")
    );
}

#[test]
fn a_notes_file_changed_after_the_sync_read_it_is_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let notes_file = tmp.path().join("notes.jsonl");
    noted(&root.join("a.jpg"), &["a"], None);
    let app = machine(&tmp.path().join("app"), &root, &notes_file);
    let plan = sync(&app).unwrap().unwrap();
    std::fs::write(&notes_file, "{\"skwir-notes\":1}\n").unwrap();
    let done = app.executor.execute_blocking(&plan, &CancelToken::new());
    assert!(done.error.is_some());
    assert_eq!(
        std::fs::read_to_string(&notes_file).unwrap(),
        "{\"skwir-notes\":1}\n"
    );
}

#[test]
fn a_notes_file_gone_after_a_sync_is_not_made_again() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let shared = tmp.path().join("server");
    let notes_file = shared.join("notes.jsonl");
    std::fs::create_dir_all(&shared).unwrap();
    noted(&root.join("a.jpg"), &["a"], None);
    let app = machine(&tmp.path().join("app"), &root, &notes_file);
    apply(&app, &sync(&app).unwrap().unwrap());
    // The server's folder is not mounted: its mount point empty.
    std::fs::remove_file(&notes_file).unwrap();
    let error = sync(&app).unwrap_err().to_string();
    assert!(error.contains("is not there"), "{error}");
    assert!(!notes_file.exists());
}

#[test]
fn a_file_that_is_not_a_notes_file_is_refused_unwritten() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let notes_file = tmp.path().join("photo.jpg");
    std::fs::write(&notes_file, b"\xff\xd8\xff").unwrap();
    noted(&root.join("a.jpg"), &["a"], None);
    let app = machine(&tmp.path().join("app"), &root, &notes_file);
    assert!(sync(&app).is_err());
    assert_eq!(std::fs::read(&notes_file).unwrap(), b"\xff\xd8\xff");
}
