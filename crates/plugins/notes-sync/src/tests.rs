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
        text.contains("\"path\":\"l'été.jpg\",\"tags\":{\"x\":1}"),
        "{text}"
    );
    assert!(text.contains("\"path\":\"sub/b c.jpg\",\"tags\":{\"y\":1},\"rating\":[6,1]"));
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
    // And what this machine knew: the next sync is the one undone.
    let again = sync(&b).unwrap().expect("a plan");
    assert_eq!(set(&again), ["l'été.jpg"]);
    apply(&b, &again);
    assert_eq!(tags(&b_root.join("l'été.jpg")), ["w"]);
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
        "{\"skwir-notes\":1}\n{\"path\":\"a.jpg\",\"rating\":[8,2]}\n",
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
            .contains("\"rating\":[6,3]")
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

/// One machine syncing `root` with `notes.jsonl`, both in a folder of
/// their own.
struct One {
    tmp: tempfile::TempDir,
    root: PathBuf,
    file: PathBuf,
    app: Arc<App>,
}

fn one_machine() -> One {
    let tmp = tempfile::tempdir().unwrap();
    let (root, file) = (tmp.path().join("root"), tmp.path().join("notes.jsonl"));
    std::fs::create_dir_all(&root).unwrap();
    let app = machine(&tmp.path().join("app"), &root, &file);
    One {
        tmp,
        root,
        file,
        app,
    }
}

impl One {
    fn sync(&self) {
        if let Some(plan) = sync(&self.app).unwrap() {
            apply(&self.app, &plan);
        }
    }
    fn text(&self) -> String {
        std::fs::read_to_string(&self.file).unwrap()
    }
}

/// Another machine's write over ours, an older copy put back, a file
/// emptied: what this machine knew is written again, nothing lost here.
#[test]
fn a_notes_file_saying_less_than_it_did_takes_nothing_away() {
    let one = one_machine();
    let photo = one.root.join("a.jpg");
    noted(&photo, &["a"], None);
    one.sync();
    let older = one.text();
    noted(&photo, &["a", "b"], Some(8));
    noted(&one.root.join("gone.jpg"), &["g"], None);
    one.sync();
    let whole = one.text();
    std::fs::remove_file(one.root.join("gone.jpg")).unwrap();
    for less in [older.as_str(), "{\"skwir-notes\":1}\n", ""] {
        std::fs::write(&one.file, less).unwrap();
        let plan = sync(&one.app).unwrap().expect("a plan");
        assert!(set(&plan).is_empty(), "{less}: {:?}", set(&plan));
        apply(&one.app, &plan);
        assert_eq!(one.text(), whole, "{less}");
        assert_eq!(tags(&photo), ["a", "b"]);
    }
}

/// The only tag taken off a file is taken off everywhere.
#[test]
fn the_last_note_of_a_file_is_removed_for_the_others() {
    let one = one_machine();
    let photo = one.root.join("a.jpg");
    noted(&photo, &["a"], None);
    one.sync();
    std::fs::remove_file(beside(&photo)).unwrap();
    one.sync();
    assert!(one.text().contains("\"tags\":{\"a\":-2}"), "{}", one.text());
    assert!(tags(&photo).is_empty());
}

/// A file put in another's place without its notes (downloaded again,
/// restored) lost them: they come back here, and stay elsewhere.
#[test]
fn notes_lost_with_the_file_they_were_on_come_back() {
    let one = one_machine();
    let photo = one.root.join("a.jpg");
    noted(&photo, &["a"], Some(6));
    one.sync();
    let before = one.text();
    let fresh = one.root.join("fresh");
    std::fs::write(&fresh, b"y").unwrap();
    std::fs::rename(&fresh, &photo).unwrap();
    std::fs::remove_file(beside(&photo)).unwrap();
    let plan = sync(&one.app).unwrap().expect("a plan");
    assert_eq!(set(&plan), ["a.jpg"]);
    apply(&one.app, &plan);
    assert_eq!(tags(&photo), ["a"]);
    assert_eq!(one.text(), before);
    // Noted again before the sync, what it had is still lost, not removed.
    std::fs::write(&fresh, b"z").unwrap();
    std::fs::rename(&fresh, &photo).unwrap();
    noted(&photo, &["new"], None);
    one.sync();
    let mut now = tags(&photo);
    now.sort();
    assert_eq!(now, ["a", "new"]);
    assert!(one.text().contains("\"rating\":[6,1]"), "{}", one.text());
}

/// Notes that cannot be read are no notes removed.
#[test]
fn notes_that_cannot_be_read_are_left_as_they_are() {
    let one = one_machine();
    let photo = one.root.join("a.jpg");
    noted(&photo, &["a"], None);
    one.sync();
    let before = one.text();
    // No file to read where the notes are kept.
    std::fs::remove_file(beside(&photo)).unwrap();
    std::fs::create_dir(beside(&photo)).unwrap();
    match one
        .app
        .dispatch(&Invocation::with_args(
            SYNC,
            &serde_json::json!({ "id": "one" }),
        ))
        .unwrap()
    {
        Outcome::Value(said) => {
            assert!(said.as_str().unwrap().contains("could not be read"));
        }
        other => panic!("no plan but {other:?}"),
    }
    assert_eq!(one.text(), before);
}

/// A plan stopped, or whose last step was left out in its review, once it
/// gave a file here the other machine's note: the other's next change
/// still comes, and a tag it takes off again goes.
#[test]
fn what_a_plan_gave_before_it_stopped_is_no_change_made_here() {
    let one = one_machine();
    let photo = one.root.join("a.jpg");
    noted(&photo, &[], Some(4));
    one.sync();
    let line = |notes: &str| format!("{{\"skwir-notes\":1}}\n{{\"path\":\"a.jpg\",{notes}}}\n");
    std::fs::write(&one.file, line("\"tags\":{\"x\":1},\"rating\":[8,2]")).unwrap();
    let mut plan = sync(&one.app).unwrap().unwrap();
    plan.steps.pop();
    apply(&one.app, &plan);
    assert_eq!(tags(&photo), ["x"]);
    std::fs::write(&one.file, line("\"tags\":{\"x\":-2},\"rating\":[9,3]")).unwrap();
    let plan = sync(&one.app).unwrap().unwrap();
    assert!(plan.note.is_none(), "{:?}", plan.note);
    apply(&one.app, &plan);
    assert!(tags(&photo).is_empty());
    assert!(one.text().contains("\"rating\":[9,3]"), "{}", one.text());
}

/// Two plans made before either is applied: the first one's note, given
/// after the second was made, is the other machine's still, and the note
/// it changed to since comes.
#[test]
fn a_plan_applied_after_another_was_made_changes_nothing_by_hand() {
    let one = one_machine();
    let photo = one.root.join("a.jpg");
    noted(&photo, &[], Some(4));
    one.sync();
    let line = |notes: &str| format!("{{\"skwir-notes\":1}}\n{{\"path\":\"a.jpg\",{notes}}}\n");
    std::fs::write(&one.file, line("\"rating\":[8,2]")).unwrap();
    let mut first = sync(&one.app).unwrap().unwrap();
    std::fs::write(&one.file, line("\"rating\":[9,3]")).unwrap();
    sync(&one.app).unwrap().unwrap();
    first.steps.pop();
    apply(&one.app, &first);
    let plan = sync(&one.app).unwrap().unwrap();
    assert!(plan.note.is_none(), "{:?}", plan.note);
    apply(&one.app, &plan);
    assert!(one.text().contains("\"rating\":[9,3]"), "{}", one.text());
    assert!(sync(&one.app).unwrap().is_none(), "settled");
}

/// A file a step could not give every note (one refused, left out of the
/// review) is known all the same: replaced by another, what it had is
/// lost, not removed.
#[test]
fn a_file_given_a_part_of_its_notes_loses_none_when_replaced() {
    let one = one_machine();
    let photo = one.root.join("a.jpg");
    noted(&photo, &["x"], None);
    std::fs::write(
        &one.file,
        "{\"skwir-notes\":1}\n{\"path\":\"a.jpg\",\"tags\":{\"x\":1,\"y\":1}}\n",
    )
    .unwrap();
    let mut plan = sync(&one.app).unwrap().unwrap();
    // What gives it y is left out; the notes file is written.
    plan.steps.remove(0);
    apply(&one.app, &plan);
    assert_eq!(tags(&photo), ["x"]);
    let fresh = one.root.join("fresh");
    std::fs::write(&fresh, b"y").unwrap();
    std::fs::rename(&fresh, &photo).unwrap();
    std::fs::remove_file(beside(&photo)).unwrap();
    one.sync();
    let mut now = tags(&photo);
    now.sort();
    assert_eq!(now, ["x", "y"], "{}", one.text());
}

/// A tag taken off is said as one.
#[test]
fn a_step_says_the_tags_it_takes_off() {
    let one = one_machine();
    noted(&one.root.join("a.jpg"), &["a", "b"], None);
    one.sync();
    let text = one.text().replace("\"b\":1", "\"b\":-2");
    std::fs::write(&one.file, text).unwrap();
    let plan = sync(&one.app).unwrap().unwrap();
    let Change::Metadata { words, .. } = plan.steps[0].describe() else {
        panic!("a notes step")
    };
    let said = words.unwrap().will.english();
    assert!(said.starts_with("take") && said.contains('b') && !said.contains("“a”"));
}

/// The notes file written by another machine while the plan was reviewed:
/// what was given here is known as given, so that a later change of the
/// other machine still comes.
#[test]
fn what_a_sync_gave_is_no_change_made_here_where_its_file_was_not_written() {
    let one = one_machine();
    let photo = one.root.join("a.jpg");
    noted(&photo, &[], Some(4));
    one.sync();
    let line = |rating: &str| {
        format!("{{\"skwir-notes\":1}}\n{{\"path\":\"a.jpg\",\"rating\":{rating}}}\n")
    };
    std::fs::write(&one.file, line("[8,2]")).unwrap();
    noted(&one.root.join("b.jpg"), &["b"], None);
    let plan = sync(&one.app).unwrap().unwrap();
    std::fs::write(&one.file, line("[9,3]")).unwrap();
    let done = one
        .app
        .executor
        .execute_blocking(&plan, &CancelToken::new());
    assert!(done.error.is_some());
    let plan = sync(&one.app).unwrap().unwrap();
    assert!(plan.note.is_none(), "{:?}", plan.note);
    apply(&one.app, &plan);
    let text = one.text();
    assert!(text.contains("\"rating\":[9,3]") && text.contains("b.jpg"));
}

#[test]
fn a_first_sync_undone_is_a_first_sync_again() {
    let one = one_machine();
    noted(&one.root.join("a.jpg"), &["a"], None);
    let first = sync(&one.app).unwrap().unwrap();
    apply(&one.app, &first);
    let undone = one.app.executor.undo_blocking(&CancelToken::new()).unwrap();
    assert!(undone.error.is_none(), "{:?}", undone.error);
    assert!(!one.file.exists());
    // No file, and none known: not one that is missing.
    one.sync();
    assert!(one.text().contains("a.jpg"));
}

/// A file changed since the plan was made is left out, the others synced.
#[test]
fn a_file_noted_since_the_review_is_left_out_and_the_rest_goes_on() {
    let one = one_machine();
    for name in ["a.jpg", "b.jpg"] {
        std::fs::write(one.root.join(name), b"x").unwrap();
    }
    std::fs::write(
        &one.file,
        concat!(
            "{\"skwir-notes\":1}\n",
            "{\"path\":\"a.jpg\",\"rating\":[4,1]}\n",
            "{\"path\":\"b.jpg\",\"tags\":{\"b\":1}}\n",
        ),
    )
    .unwrap();
    let plan = sync(&one.app).unwrap().unwrap();
    assert_eq!(set(&plan), ["a.jpg", "b.jpg"]);
    // Said as the rating it gives, not as a tag.
    let Change::Metadata { words, .. } = plan.steps[0].describe() else {
        panic!("a notes step")
    };
    assert!(words.unwrap().will.english().contains("2 stars"));
    noted(&one.root.join("a.jpg"), &[], Some(10));
    apply(&one.app, &plan);
    assert_eq!(tags(&one.root.join("b.jpg")), ["b"]);
    // The rating given since stands at the next sync, said.
    let plan = sync(&one.app).unwrap().unwrap();
    assert!(set(&plan).is_empty() && plan.note.is_some());
    apply(&one.app, &plan);
    assert!(one.text().contains("\"rating\":[10,2]"), "{}", one.text());
}

#[cfg(unix)]
#[test]
fn a_notes_file_that_is_a_link_is_written_where_it_leads() {
    let one = one_machine();
    let real = one.tmp.path().join("repository.jsonl");
    std::fs::write(&real, "").unwrap();
    std::os::unix::fs::symlink(&real, &one.file).unwrap();
    noted(&one.root.join("a.jpg"), &["a"], None);
    one.sync();
    assert!(std::fs::symlink_metadata(&one.file).unwrap().is_symlink());
    assert!(std::fs::read_to_string(&real).unwrap().contains("a.jpg"));
}

#[test]
fn two_folders_of_one_notes_file_are_refused() {
    let one = one_machine();
    let mut records = one.app.settings.get::<toml::Value>(FOLDERS).unwrap();
    let list = records.as_array_mut().unwrap();
    let mut other = list[0].clone();
    let table = other.as_table_mut().unwrap();
    table.insert("id".into(), "two".into());
    table.insert(
        "folder".into(),
        one.tmp.path().to_string_lossy().as_ref().into(),
    );
    list.push(other);
    one.app.settings.set(FOLDERS, records);
    let error = sync(&one.app).unwrap_err().to_string();
    assert!(error.contains("several folders"), "{error}");
}

/// Asked of every folder by a script, one that cannot be synced is said
/// with the plan of the others.
#[test]
fn a_folder_that_fails_stops_no_other() {
    let one = one_machine();
    noted(&one.root.join("a.jpg"), &["a"], None);
    let broken = one.root.with_file_name("broken.jsonl");
    std::fs::write(&broken, "not a notes file").unwrap();
    let elsewhere = one.root.with_file_name("it's elsewhere");
    noted(&elsewhere.join("b.jpg"), &["b"], None);
    let record = |id: &str, folder: &Path, file: &Path| {
        let mut record = toml::Table::new();
        record.insert("id".into(), id.into());
        record.insert("folder".into(), folder.to_string_lossy().as_ref().into());
        record.insert("file".into(), file.to_string_lossy().as_ref().into());
        toml::Value::Table(record)
    };
    one.app.settings.set(
        FOLDERS,
        toml::Value::Array(vec![
            record("two", &elsewhere, &broken),
            record("one", &one.root, &one.file),
        ]),
    );
    let Outcome::Plan(plan) = one.app.dispatch(&Invocation::new(SYNC)).unwrap() else {
        panic!("a plan")
    };
    let note = plan.note.as_ref().expect("the failure said").english();
    assert!(note.contains("broken.jsonl"), "{note}");
    apply(&one.app, &plan);
    assert!(one.text().contains("a.jpg"));
    assert_eq!(
        std::fs::read_to_string(&broken).unwrap(),
        "not a notes file"
    );
}

/// A step kept in the History is read back as it was.
#[test]
fn a_sync_s_steps_go_through_data() {
    let step = step::PutBack {
        was: None,
        base_was: Some("{}".into()),
        again: step::WriteNotes {
            id: "one".into(),
            file: "/a".into(),
            folder: "/b".into(),
            text: "x".into(),
            read: None,
            present: BTreeMap::new(),
            changed: Vec::new(),
            policy: skwir_core::notes::Policy::default(),
            held: None,
        },
    };
    let data = serde_json::to_value(&step).unwrap();
    let back: step::PutBack = serde_json::from_value(data.clone()).unwrap();
    assert_eq!(serde_json::to_value(&back).unwrap(), data);
}
