//! Machines syncing a folder's notes through a folder they share: each an
//! app of its own (its own cache, so its own base), its own copy of the
//! folder, notes kept by a stand-in store beside each file.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use skwir_core::app::{App, AppConfig};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, Outcome};
use skwir_core::metadata;
use skwir_core::notes::raw::RawKey;
use skwir_core::notes::{Holds, Kept, Notes, NotesStore, Probe, Tag, Write, Wrote};
use skwir_core::op::{Change, Plan};
use skwir_core::words::Words;

use super::*;

/// Notes as JSON in `<name>.n` beside each file.
#[derive(Default)]
struct Beside {
    /// It keeps whole stars alone, as an XMP sidecar does.
    whole: bool,
}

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
    fn fit(&self, notes: &Notes) -> Notes {
        let mut notes = notes.clone();
        if self.whole {
            notes.rating = notes.rating.map(|rating| rating.div_ceil(2) * 2);
        }
        notes
    }
    fn write(&self, f: &Probe<'_>, notes: &Notes, _: bool) -> std::io::Result<Wrote> {
        std::fs::write(
            beside(f.path),
            serde_json::to_vec(&self.fit(notes)).unwrap(),
        )?;
        Ok(Wrote::Written)
    }
}

impl skwir_core::companions::Companion for Beside {
    fn id(&self) -> &'static str {
        "beside"
    }
    fn of(&self, name: &std::ffi::OsStr) -> Vec<PathBuf> {
        let mut name = name.to_os_string();
        name.push(".n");
        vec![name.into()]
    }
    fn owner(&self, name: &std::ffi::OsStr) -> Option<std::ffi::OsString> {
        Some(name.to_str()?.strip_suffix(".n")?.into())
    }
}

/// A machine: an app with the stand-in store and the plugin, its copy of
/// the folder, and the folder it shares with the others.
struct Machine {
    app: Arc<App>,
    root: PathBuf,
    place: PathBuf,
}

/// The machine `id`, its copy named otherwise than the others', a quote
/// and a space in it.
fn machine(tmp: &Path, id: &str) -> Machine {
    let root = tmp.join(id).join("it's photos");
    let place = tmp.join("shared");
    std::fs::create_dir_all(&root).unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.join(id).join("app"))).unwrap();
    app.register_notes_store("test", Arc::new(Beside::default()));
    app.companions.register("test", Arc::new(Beside::default()));
    // As the tags plugin declares them.
    let list = || toml::Value::Array(Vec::new());
    let table = toml::Value::Table(toml::Table::new());
    for (key, none) in [
        (metadata::TAG_COLOR_SETTING, table),
        (metadata::TAG_PINNED_SETTING, list()),
        (metadata::TAG_EXCLUSIVE_SETTING, list()),
        (metadata::TAG_LABELS_SETTING, list()),
    ] {
        let spec = SettingSpec::data(key, Words::as_written(key), none);
        app.settings.declare(spec);
    }
    app.plugins.add(Arc::new(NotesSyncPlugin::default()), &app);
    app.settings.set(MACHINE, id.into());
    app.settings
        .set(PLACE, place.to_string_lossy().as_ref().into());
    let machine = Machine { app, root, place };
    machine.syncs(&[("one", &machine.root.clone(), "Photos")]);
    machine
}

/// Some machines sharing a folder.
fn machines<const N: usize>(ids: [&str; N]) -> (tempfile::TempDir, [Machine; N]) {
    let tmp = tempfile::tempdir().unwrap();
    let all = ids.map(|id| machine(tmp.path(), id));
    (tmp, all)
}

impl Machine {
    /// List these folders in the settings.
    fn syncs(&self, folders: &[(&str, &Path, &str)]) {
        let record = |(id, folder, name): &(&str, &Path, &str)| {
            let mut record = toml::Table::new();
            record.insert("id".into(), (*id).into());
            record.insert("folder".into(), folder.to_string_lossy().as_ref().into());
            record.insert("name".into(), (*name).into());
            toml::Value::Table(record)
        };
        let folders = folders.iter().map(record).collect();
        self.app.settings.set(FOLDERS, toml::Value::Array(folders));
    }

    /// The plan of a sync, `None` where all agree.
    fn plan(&self) -> anyhow::Result<Option<Plan>> {
        let args = serde_json::json!({ "id": "one" });
        match self.app.dispatch(&Invocation::with_args(SYNC, &args))? {
            Outcome::Plan(plan) => Ok(Some(plan)),
            Outcome::Value(_) => Ok(None),
            other => panic!("no plan but {other:?}"),
        }
    }

    fn apply(&self, plan: &Plan) {
        let done = self
            .app
            .executor
            .execute_blocking(plan, &CancelToken::new());
        assert!(done.error.is_none(), "{:?}", done.error);
    }

    fn sync(&self) {
        if let Some(plan) = self.plan().unwrap() {
            self.apply(&plan);
        }
    }

    fn undo(&self) {
        let undone = self.app.executor.undo_blocking(&CancelToken::new());
        let undone = undone.expect("an undo");
        assert!(undone.error.is_none(), "{:?}", undone.error);
    }

    /// Give the file `name` (made if missing) these notes, as another
    /// application would, a moment after what came before.
    fn noted(&self, name: &str, tags: &[&str], rating: Option<u64>) {
        std::thread::sleep(std::time::Duration::from_millis(6));
        let path = self.root.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        if !path.exists() {
            std::fs::write(&path, b"x").unwrap();
        }
        let notes = Notes {
            tags: tags.iter().map(|t| Tag::named((*t).to_owned())).collect(),
            rating,
            ..Notes::default()
        };
        std::fs::write(beside(&path), serde_json::to_vec(&notes).unwrap()).unwrap();
    }

    /// Give the file `name` these tags in Skwir.
    fn tagged(&self, name: &str, tags: &[&str]) {
        std::thread::sleep(std::time::Duration::from_millis(6));
        let entry = skwir_core::op::EntryRef::from_path(self.root.join(name)).unwrap();
        let tags = tags.iter().map(|t| (*t).to_owned()).collect();
        let step = self.app.notes.edit(entry).tags(tags);
        self.apply(&Plan::with_steps(
            Words::as_written("tag"),
            vec![Box::new(step)],
        ));
    }

    /// Rate the file `name` in Skwir.
    fn rated(&self, name: &str, rating: u64) {
        std::thread::sleep(std::time::Duration::from_millis(6));
        let entry = skwir_core::op::EntryRef::from_path(self.root.join(name)).unwrap();
        let step = self.app.notes.edit(entry).rating(Some(rating));
        self.apply(&Plan::with_steps(
            Words::as_written("rate"),
            vec![Box::new(step)],
        ));
    }

    /// What the file `name` holds here: its tags in order, its rating.
    fn holds(&self, name: &str) -> (Vec<String>, Option<u64>) {
        let notes = std::fs::read(beside(&self.root.join(name)))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Notes>(&bytes).ok())
            .unwrap_or_default();
        let mut tags: Vec<String> = notes.tags.into_iter().map(|t| t.name).collect();
        tags.sort();
        (tags, notes.rating)
    }

    /// Another file put in the place of `name`, without its notes.
    fn replaced(&self, name: &str) {
        let fresh = self.root.join("fresh");
        std::fs::write(&fresh, b"y").unwrap();
        std::fs::rename(&fresh, self.root.join(name)).unwrap();
        let _ = std::fs::remove_file(beside(&self.root.join(name)));
    }

    /// Its notes file.
    fn own(&self) -> PathBuf {
        let id: String = self.app.settings.get(MACHINE).unwrap();
        self.place.join(format!("Photos.{id}.jsonl"))
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.own()).unwrap()
    }
}

fn has(tags: &[&str], rating: Option<u64>) -> (Vec<String>, Option<u64>) {
    (tags.iter().map(|t| (*t).to_owned()).collect(), rating)
}

/// What a plan's steps say they will do.
fn said(plan: &Plan) -> Vec<String> {
    let said = |step: &dyn skwir_core::op::Operation| match step.describe() {
        Change::Metadata {
            words: Some(words), ..
        } => words.will.english(),
        other => panic!("not a notes step: {other:?}"),
    };
    plan.steps.iter().map(|step| said(step.as_ref())).collect()
}

/// The files a plan sets notes of, by name.
fn set(plan: &Plan) -> Vec<String> {
    let kinds = [step::SETTLE, step::TELL];
    plan.steps
        .iter()
        .filter(|step| !kinds.contains(&step.kind()))
        .map(|step| match step.describe() {
            Change::Metadata { path, .. } => {
                path.file_name().unwrap().to_string_lossy().into_owned()
            }
            other => panic!("not a notes step: {other:?}"),
        })
        .collect()
}

#[test]
fn machines_meet_in_the_shared_folder() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("l'été.jpg", &["x"], None);
    a.noted("sub/b c.jpg", &["y"], Some(6));
    b.noted("l'été.jpg", &[], None);
    b.noted("z.jpg", &["z"], None);

    // A first: nothing changes here, its file is made.
    let plan = a.plan().unwrap().expect("a plan");
    assert!(set(&plan).is_empty(), "{:?}", set(&plan));
    assert!(plan.asks_review);
    a.apply(&plan);
    let text = a.text();
    let first = "{\"skwir-notes\":1,\"folder\":\"Photos\",\"machine\":\"a\"}\n";
    assert!(text.starts_with(first), "{text}");
    assert!(
        text.contains("\"path\":\"l'été.jpg\",\"tags\":{\"x\":1"),
        "{text}"
    );
    assert!(a.plan().unwrap().is_none(), "synced again, all agree");

    // B gets A's tag, and says its own; what of A's it has not is left.
    let plan = b.plan().unwrap().expect("a plan");
    assert_eq!(set(&plan), ["l'été.jpg"]);
    b.apply(&plan);
    assert_eq!(b.holds("l'été.jpg"), has(&["x"], None));
    assert_eq!(a.text(), text, "a machine writes its own file alone");
    assert!(b.text().contains("sub/b c.jpg"), "it says all it knows");

    // A changes a tag for another in Skwir: B follows, both ways.
    a.tagged("l'été.jpg", &["w"]);
    a.sync();
    b.sync();
    assert_eq!(b.holds("l'été.jpg"), has(&["w"], None));
    b.tagged("l'été.jpg", &["w", "v"]);
    b.sync();
    a.sync();
    assert_eq!(a.holds("l'été.jpg"), has(&["v", "w"], None));
    // Settled: nobody has more to say, in whatever order.
    b.sync();
    for machine in [&a, &b, &a] {
        assert!(machine.plan().unwrap().is_none());
    }
}

/// The later of two changes stands on both machines, whichever syncs
/// first, and however often the other's note was changed before.
#[test]
fn the_latest_change_stands_whichever_machine_syncs_first() {
    for a_first in [true, false] {
        let (_tmp, [a, b]) = machines(["a", "b"]);
        a.noted("p.jpg", &[], Some(1));
        b.noted("p.jpg", &[], None);
        a.sync();
        b.sync();
        for rating in [2, 3, 4] {
            a.noted("p.jpg", &[], Some(rating));
            a.sync();
        }
        // Apart: A's last change, then B's.
        a.noted("p.jpg", &[], Some(6));
        b.noted("p.jpg", &[], Some(9));
        let (one, other) = if a_first { (&a, &b) } else { (&b, &a) };
        one.sync();
        let plan = other.plan().unwrap().expect("a plan");
        let note = plan.note.as_ref().expect("a note").english();
        assert!(note.contains("latest change is kept"), "{note}");
        other.apply(&plan);
        one.sync();
        assert_eq!(a.holds("p.jpg"), has(&[], Some(9)), "{a_first}");
        assert_eq!(b.holds("p.jpg"), has(&[], Some(9)), "{a_first}");
    }
}

/// Many machines changing the same files in any order come to hold the
/// same notes, and then say nothing more.
#[test]
fn machines_settle_whatever_the_order_they_sync_in() {
    let mut random = 7_u64;
    let mut next = |n: u64| {
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (random >> 33) % n
    };
    let (_tmp, all) = machines(["a", "b", "c"]);
    let names = ["p.jpg", "q.jpg", "sub/é.jpg"];
    for machine in &all {
        for name in names {
            machine.noted(name, &[], None);
        }
        machine.sync();
    }
    for _ in 0..60 {
        let machine = &all[usize::try_from(next(3)).unwrap()];
        let name = names[usize::try_from(next(3)).unwrap()];
        match next(4) {
            0 => machine.noted(name, &["t"], Some(next(10) + 1)),
            1 => {
                let tags: Vec<&str> = ["u", "v", "w"]
                    .into_iter()
                    .filter(|_| next(2) == 0)
                    .collect();
                machine.tagged(name, &tags);
            }
            _ => machine.sync(),
        }
    }
    for _ in 0..3 {
        for machine in &all {
            machine.sync();
        }
    }
    for name in names {
        assert_eq!(all[0].holds(name), all[1].holds(name), "{name}");
        assert_eq!(all[0].holds(name), all[2].holds(name), "{name}");
    }
    for machine in &all {
        assert!(machine.plan().unwrap().is_none(), "settled");
    }
}

/// A clock behind the others' never hides a change made knowing theirs.
#[test]
fn a_change_made_knowing_another_is_later_whatever_the_clocks() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &[], Some(4));
    a.sync();
    b.noted("p.jpg", &[], None);
    // B's clock is an hour ahead of A's.
    let ahead = walk::now() + 3_600_000;
    let text = format!(
        "{{\"skwir-notes\":1,\"folder\":\"Photos\",\"machine\":\"b\"}}\n{{\"path\":\"p.jpg\",\"rating\":[8,{ahead}]}}\n"
    );
    std::fs::write(b.own(), text).unwrap();
    a.sync();
    assert_eq!(a.holds("p.jpg"), has(&[], Some(8)));
    a.noted("p.jpg", &[], Some(2));
    a.sync();
    assert!(a.text().contains(&format!("\"rating\":[2,{}]", ahead + 1)));
    b.sync();
    assert_eq!(b.holds("p.jpg"), has(&[], Some(2)));
}

/// A first sync drops nothing: tags are the union, one removed elsewhere
/// before is given again, and a rating that differs is the machines' that
/// met.
#[test]
fn a_first_sync_drops_no_tag_and_keeps_the_others_ratings() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &["old", "x"], Some(8));
    a.sync();
    a.tagged("p.jpg", &["x"]);
    a.sync();
    // Copied today with last year's notes.
    b.noted("p.jpg", &["mine", "old"], Some(2));
    b.sync();
    assert_eq!(b.holds("p.jpg"), has(&["mine", "old", "x"], Some(8)));
    a.sync();
    assert_eq!(a.holds("p.jpg"), has(&["mine", "old", "x"], Some(8)));
}

/// Undone, a sync's notes go back here and stay so: the other machines
/// keep theirs, and are told nothing.
#[test]
fn a_sync_undone_changes_nothing_elsewhere() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &["x"], Some(8));
    a.sync();
    b.noted("p.jpg", &["b"], None);
    let first = b.plan().unwrap().unwrap();
    b.apply(&first);
    assert_eq!(b.holds("p.jpg"), has(&["b", "x"], Some(8)));
    b.undo();
    assert_eq!(b.holds("p.jpg"), has(&["b"], None));
    // Asked again, it is offered again; A lost nothing.
    let plan = b.plan().unwrap().expect("a plan");
    assert_eq!(set(&plan), ["p.jpg"]);
    a.sync();
    assert_eq!(a.holds("p.jpg"), has(&["b", "x"], Some(8)));
    b.apply(&plan);
    assert_eq!(b.holds("p.jpg"), has(&["b", "x"], Some(8)));
    assert!(b.plan().unwrap().is_none());
    // And again, undone then redone.
    b.undo();
    let redone = b.app.executor.redo_blocking(&CancelToken::new()).unwrap();
    assert!(redone.error.is_none(), "{:?}", redone.error);
    assert_eq!(b.holds("p.jpg"), has(&["b", "x"], Some(8)));
    assert!(b.plan().unwrap().is_none());
}

/// An older copy of every file put back, or all emptied: what this
/// machine knew is written again, and nothing is lost here.
#[test]
fn notes_files_saying_less_than_they_did_take_nothing_away() {
    let (_tmp, [a]) = machines(["a"]);
    a.noted("p.jpg", &["a"], None);
    a.sync();
    let older = a.text();
    a.noted("p.jpg", &["a", "b"], Some(8));
    a.sync();
    let whole = a.text();
    let empty = "{\"skwir-notes\":1,\"folder\":\"Photos\",\"machine\":\"a\"}\n";
    for less in [older.as_str(), empty, "", "{\"skwir-no"] {
        std::fs::write(a.own(), less).unwrap();
        let plan = a.plan().unwrap().expect("a plan");
        assert!(set(&plan).is_empty(), "{less}: {:?}", set(&plan));
        a.apply(&plan);
        assert_eq!(a.text(), whole, "{less}");
        assert_eq!(a.holds("p.jpg"), has(&["a", "b"], Some(8)));
    }
}

/// Another machine's file gone: what it said is known by the others.
#[test]
fn a_machine_gone_for_good_takes_nothing_with_it() {
    let (_tmp, [a, b, c]) = machines(["a", "b", "c"]);
    a.noted("p.jpg", &["x"], None);
    a.sync();
    // B has no such file, and says A's notes of it all the same.
    b.sync();
    std::fs::remove_file(a.own()).unwrap();
    c.noted("p.jpg", &[], None);
    c.sync();
    assert_eq!(c.holds("p.jpg"), has(&["x"], None));
}

/// Tags removed in Skwir are removed everywhere, the last one too; those
/// gone otherwise only by a step of their own, which Undo takes back.
#[test]
fn a_tag_gone_outside_skwir_is_removed_elsewhere_by_a_step_of_its_own() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &["x", "y"], None);
    a.sync();
    b.noted("p.jpg", &[], None);
    b.sync();
    a.tagged("p.jpg", &["x"]);
    let plan = a.plan().unwrap().unwrap();
    assert_eq!(plan.steps.len(), 1, "{:?}", said(&plan));
    a.apply(&plan);
    b.sync();
    assert_eq!(b.holds("p.jpg"), has(&["x"], None));

    // Another program takes the last one off.
    a.noted("p.jpg", &[], None);
    let plan = a.plan().unwrap().unwrap();
    let steps = said(&plan);
    assert_eq!(steps.len(), 2, "{steps:?}");
    assert!(steps[0].contains("on your other machines too"), "{steps:?}");
    // Left out, the others keep it, and it is asked again.
    let mut without = a.plan().unwrap().unwrap();
    without.steps.remove(0);
    a.apply(&without);
    b.sync();
    assert_eq!(b.holds("p.jpg"), has(&["x"], None));
    a.apply(&plan);
    assert!(a.plan().unwrap().is_none());
    b.sync();
    assert_eq!(b.holds("p.jpg"), has(&[], None));
    // Undone, the others have it back.
    a.undo();
    b.sync();
    assert_eq!(b.holds("p.jpg"), has(&["x"], None));
}

/// A file put in another's place without its notes (downloaded again,
/// restored) lost them: they come back here, and stay elsewhere.
#[test]
fn notes_lost_with_the_file_they_were_on_come_back() {
    let (_tmp, [a]) = machines(["a"]);
    a.noted("p.jpg", &["a"], Some(6));
    a.sync();
    let before = a.text();
    a.replaced("p.jpg");
    let plan = a.plan().unwrap().expect("a plan");
    assert_eq!(set(&plan), ["p.jpg"]);
    a.apply(&plan);
    assert_eq!(a.holds("p.jpg"), has(&["a"], Some(6)));
    assert_eq!(a.text(), before);
    // Noted again before the sync, what it had is still lost, not removed.
    a.replaced("p.jpg");
    a.noted("p.jpg", &["new"], None);
    a.sync();
    assert_eq!(a.holds("p.jpg"), has(&["a", "new"], Some(6)));
}

/// The cache deleted: this machine's own file says what it knew.
#[test]
fn a_machine_whose_cache_is_deleted_knows_what_its_file_says() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &["x"], Some(6));
    a.sync();
    b.noted("p.jpg", &[], None);
    b.sync();
    b.tagged("p.jpg", &[]);
    b.sync();
    a.app.cache.clear().unwrap();
    a.sync();
    assert_eq!(a.holds("p.jpg"), has(&[], Some(6)), "removed by B since");
}

/// Notes that cannot be read are no notes removed.
#[test]
fn notes_that_cannot_be_read_are_left_as_they_are() {
    let (_tmp, [a]) = machines(["a"]);
    a.noted("p.jpg", &["a"], None);
    a.sync();
    let before = a.text();
    // No file to read where the notes are kept.
    let kept = beside(&a.root.join("p.jpg"));
    std::fs::remove_file(&kept).unwrap();
    std::fs::create_dir(&kept).unwrap();
    let asked = Invocation::with_args(SYNC, &serde_json::json!({ "id": "one" }));
    match a.app.dispatch(&asked).unwrap() {
        Outcome::Value(said) => {
            assert!(said.as_str().unwrap().contains("could not be read"));
        }
        other => panic!("no value but {other:?}"),
    }
    assert_eq!(a.text(), before);
}

/// A plan stopped, or whose last step was left out in its review, once it
/// gave a file here the other machine's note: the other's next change
/// still comes, and a tag it takes off again goes.
#[test]
fn what_a_plan_gave_before_it_stopped_is_no_change_made_here() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &[], Some(4));
    a.sync();
    b.noted("p.jpg", &[], None);
    b.sync();
    a.noted("p.jpg", &["x"], Some(8));
    a.sync();
    let mut plan = b.plan().unwrap().unwrap();
    plan.steps.pop();
    b.apply(&plan);
    assert_eq!(b.holds("p.jpg"), has(&["x"], Some(8)));
    a.tagged("p.jpg", &[]);
    a.noted("p.jpg", &[], Some(9));
    a.sync();
    let plan = b.plan().unwrap().unwrap();
    assert!(plan.note.is_none(), "{:?}", plan.note);
    b.apply(&plan);
    assert_eq!(b.holds("p.jpg"), has(&[], Some(9)));
    assert!(b.plan().unwrap().is_none());
}

/// A plan applied after another was made takes nothing back.
#[test]
fn a_plan_applied_late_takes_nothing_back() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &[], Some(4));
    a.sync();
    b.noted("p.jpg", &[], None);
    let late = b.plan().unwrap().unwrap();
    a.noted("p.jpg", &[], Some(9));
    a.sync();
    b.sync();
    assert_eq!(b.holds("p.jpg"), has(&[], Some(9)));
    // Its step finds another rating there, and is left out.
    b.app.executor.execute_blocking(&late, &CancelToken::new());
    assert_eq!(b.holds("p.jpg"), has(&[], Some(9)));
    b.sync();
    a.sync();
    assert_eq!(a.holds("p.jpg"), has(&[], Some(9)));
}

/// A file changed since the plan was made is left out, the others synced.
#[test]
fn a_file_noted_since_the_review_is_left_out_and_the_rest_goes_on() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &[], Some(4));
    a.noted("q.jpg", &["b"], None);
    a.sync();
    b.noted("p.jpg", &[], None);
    b.noted("q.jpg", &[], None);
    let plan = b.plan().unwrap().unwrap();
    assert_eq!(set(&plan), ["p.jpg", "q.jpg"]);
    // Said as the rating it gives, not as a tag.
    assert!(said(&plan)[0].contains("2 stars"), "{:?}", said(&plan));
    b.noted("p.jpg", &[], Some(10));
    b.apply(&plan);
    assert_eq!(b.holds("q.jpg"), has(&["b"], None));
    // The rating given since is the later, and stands.
    b.sync();
    a.sync();
    assert_eq!(a.holds("p.jpg"), has(&[], Some(10)));
}

/// The shared folder gone (a server not mounted) is no folder emptied, and
/// is never made on this disk.
#[test]
fn a_shared_folder_gone_is_not_made_again() {
    let (_tmp, [a]) = machines(["a"]);
    a.noted("p.jpg", &["a"], None);
    a.sync();
    std::fs::remove_file(a.own()).unwrap();
    let error = a.plan().unwrap_err().to_string();
    assert!(error.contains("is not there"), "{error}");
    std::fs::remove_dir(&a.place).unwrap();
    assert!(a.plan().is_err());
    assert!(!a.place.exists());
    // Chosen anew elsewhere, all it knows is said there.
    let elsewhere = a.place.with_file_name("elsewhere");
    a.app
        .settings
        .set(PLACE, elsewhere.to_string_lossy().as_ref().into());
    a.sync();
    let own = elsewhere.join("Photos.a.jsonl");
    assert!(std::fs::read_to_string(own).unwrap().contains("p.jpg"));
}

/// Another machine's file that cannot be read is said, and stops nothing.
#[test]
fn a_machine_s_file_not_read_is_said_and_stops_no_other() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &["x"], None);
    a.sync();
    std::fs::write(b.place.join("Photos.c.jsonl"), "{\"skw").unwrap();
    b.noted("p.jpg", &[], None);
    let plan = b.plan().unwrap().unwrap();
    let note = plan.note.as_ref().expect("said").english();
    assert!(note.contains("Photos.c.jsonl"), "{note}");
    b.apply(&plan);
    assert_eq!(b.holds("p.jpg"), has(&["x"], None));
}

#[test]
fn a_name_two_folders_have_or_no_file_can_is_refused() {
    let (tmp, [a]) = machines(["a"]);
    let other = tmp.path().join("other");
    a.syncs(&[("one", &a.root, "Photos"), ("two", &other, "photos")]);
    let error = a.plan().unwrap_err().to_string();
    assert!(error.contains("Several folders"), "{error}");
    for name in ["a/b", "a:b", ".."] {
        a.syncs(&[("one", &a.root, name)]);
        let error = a.plan().unwrap_err().to_string();
        assert!(error.contains("on every system"), "{error}");
    }
    // Not written, it is the folder's own.
    a.syncs(&[("one", &a.root, "")]);
    a.noted("p.jpg", &["x"], None);
    a.sync();
    assert!(a.place.join("it's photos.a.jsonl").exists());
    a.app.settings.set(PLACE, "".into());
    let error = a.plan().unwrap_err().to_string();
    assert!(error.contains("No sync folder"), "{error}");
}

/// Asked of every folder by a script, one that cannot be synced is said
/// with the plan of the others.
#[test]
fn a_folder_that_fails_stops_no_other() {
    let (tmp, [a]) = machines(["a"]);
    a.noted("p.jpg", &["a"], None);
    let missing = tmp.path().join("not there");
    a.syncs(&[("two", &missing, "Two"), ("one", &a.root, "Photos")]);
    let Outcome::Plan(plan) = a.app.dispatch(&Invocation::new(SYNC)).unwrap() else {
        panic!("a plan")
    };
    let note = plan.note.as_ref().expect("the failure said").english();
    assert!(note.contains("not there"), "{note}");
    a.apply(&plan);
    assert!(a.text().contains("p.jpg"));
}

/// The name a machine gives its files is made once, a file's on every
/// system.
#[test]
fn a_machine_s_name_is_made_once() {
    let (_tmp, [a]) = machines(["a"]);
    a.app.settings.set(MACHINE, "".into());
    let named = super::machine(&a.app);
    assert_eq!(super::machine(&a.app), named);
    assert!(named.len() >= 10 && named.is_ascii());
    assert!(!named.contains(['/', '\\', ':', '.', ' ']), "{named}");
}

/// A plan given as data, and its undo, are read back as they were.
#[test]
fn a_sync_s_steps_go_through_data() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &["x"], None);
    a.noted("q.jpg", &["q"], None);
    a.sync();
    b.noted("p.jpg", &[], None);
    b.noted("q.jpg", &["q"], None);
    b.sync();
    b.noted("q.jpg", &[], None);
    a.noted("p.jpg", &["x", "y"], Some(3));
    a.sync();
    let plan = b.plan().unwrap().unwrap();
    assert_eq!(plan.steps.len(), 3, "{:?}", said(&plan));
    let through = |plan: &Plan| {
        let data = serde_json::to_value(plan.to_data()).unwrap();
        Plan::from_data(&serde_json::from_value(data).unwrap(), &b.app.ops).unwrap()
    };
    b.apply(&through(&plan));
    assert_eq!(b.holds("p.jpg"), has(&["x", "y"], Some(3)));
    a.sync();
    assert_eq!(a.holds("q.jpg"), has(&[], None));
}

impl Machine {
    /// Sync by itself, nobody looking over it.
    fn pass(&self, reading: &Asked) -> auto::Passed {
        let held = Held {
            app: self.app.weak(),
            notes: Arc::clone(&self.app.notes),
            bases: base::Bases::new(self.app.cache.namespace(ID)),
        };
        let of = every(&self.app, &self.place).0.remove(0);
        // Two tests at once are two Skwirs of one machine.
        loop {
            let reading = match reading {
                Asked::Whole => Asked::Whole,
                Asked::Changed(these) => Asked::Changed(these.clone()),
                Asked::These(these) => Asked::These(these.clone()),
            };
            let passed = auto::pass(&self.app, &held, &CancelToken::new(), &of, reading, &|_| {});
            if !passed.later {
                assert!(passed.failed.is_none(), "{passed:?}");
                return passed;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn told(&self) -> auto::Passed {
        self.pass(&Asked::These(walk::These::default()))
    }

    fn moved(&self) -> auto::Passed {
        self.pass(&Asked::Changed(walk::These::default()))
    }

    /// What Skwir changed of these files alone.
    fn these(&self, keys: &[&str]) -> auto::Passed {
        let keys = keys.iter().map(|key| (*key).to_owned()).collect();
        self.pass(&Asked::These(walk::These {
            keys,
            ..walk::These::default()
        }))
    }

    /// The file `from` renamed `to`, its notes with it, as Skwir does.
    fn renamed(&self, from: &str, to: &str) {
        let at = |name: &str| self.root.join(name);
        std::fs::rename(at(from), at(to)).unwrap();
        std::fs::rename(beside(&at(from)), beside(&at(to))).unwrap();
    }
}

/// What a sync does by itself touches no file's place: what the user did
/// before it is undone all the same, and nothing waits for it.
#[test]
fn a_sync_by_itself_keeps_no_undo_from_what_came_before() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x"], None);
        machine.noted("other.txt", &[], None);
        machine.sync();
    }
    let file = b.root.join("other.txt");
    let entry = skwir_core::op::EntryRef::from_path(&file).unwrap();
    let rename = skwir_core::op::Rename {
        entry,
        new_name: "another.txt".into(),
    };
    let plan = Plan::with_steps(Words::as_written("rename"), vec![Box::new(rename)]);
    b.apply(&plan);
    assert!(!file.exists());
    a.tagged("p.jpg", &["x", "y"]);
    a.these(&["p.jpg"]);
    b.told();
    assert_eq!(b.holds("p.jpg"), has(&["x", "y"], None));
    b.undo();
    assert!(file.exists(), "the rename is undone");
    assert_eq!(b.holds("p.jpg"), has(&["x", "y"], None), "the sync stands");
}

/// Files renamed one onto the next, or two swapped, keep their own notes:
/// a name's last file gives nothing to the one that took it.
#[test]
fn files_that_change_names_keep_their_own_notes() {
    let (_tmp, [a]) = machines(["a"]);
    for (name, tag) in [("1.jpg", "one"), ("2.jpg", "two"), ("3.jpg", "three")] {
        a.noted(name, &[tag], Some(2));
    }
    a.sync();
    a.renamed("3.jpg", "4.jpg");
    a.renamed("2.jpg", "3.jpg");
    a.renamed("1.jpg", "2.jpg");
    let own = |a: &Machine| {
        assert_eq!(a.holds("2.jpg"), has(&["one"], Some(2)));
        assert_eq!(a.holds("3.jpg"), has(&["two"], Some(2)));
        assert_eq!(a.holds("4.jpg"), has(&["three"], Some(2)));
    };
    assert_eq!(a.moved().waits, 0);
    own(&a);
    a.sync();
    own(&a);
    // Another file under the name left is not the one that had notes.
    std::fs::write(a.root.join("1.jpg"), b"new").unwrap();
    a.moved();
    a.sync();
    assert_eq!(a.holds("1.jpg"), has(&[], None));
    // Two swapped.
    a.renamed("2.jpg", "t.jpg");
    a.renamed("3.jpg", "2.jpg");
    a.renamed("t.jpg", "3.jpg");
    a.moved();
    a.sync();
    assert_eq!(a.holds("2.jpg"), has(&["two"], Some(2)));
    assert_eq!(a.holds("3.jpg"), has(&["one"], Some(2)));
}

/// An old copy put in a file's place, its old notes on it, takes back
/// nothing said since; a tag no machine knows is new.
#[test]
fn an_old_copy_takes_nothing_back() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["old"], Some(2));
        machine.sync();
    }
    a.tagged("p.jpg", &["new"]);
    a.noted("p.jpg", &["new"], Some(8));
    a.sync();
    b.sync();
    a.sync();
    assert_eq!(b.holds("p.jpg"), has(&["new"], Some(8)));
    b.replaced("p.jpg");
    b.noted("p.jpg", &["old", "never seen"], Some(2));
    b.sync();
    a.sync();
    for machine in [&a, &b] {
        assert_eq!(machine.holds("p.jpg"), has(&["never seen", "new"], Some(8)));
    }
}

/// What a file could not be given (changed as the plan ran, its disk full)
/// is no refusal: it is given at the next pass.
#[test]
fn what_could_not_be_given_is_given_later() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x"], None);
        machine.sync();
    }
    a.tagged("p.jpg", &["x", "y"]);
    a.these(&["p.jpg"]);
    // Noted by another program between the pass's look and its step.
    let held = Held {
        app: b.app.weak(),
        notes: Arc::clone(&b.app.notes),
        bases: base::Bases::new(b.app.cache.namespace(ID)),
    };
    let of = every(&b.app, &b.place).0.remove(0);
    let passed = auto::pass(
        &b.app,
        &held,
        &CancelToken::new(),
        &of,
        Asked::These(walk::These::default()),
        &|_| b.noted("p.jpg", &["x", "z"], None),
    );
    assert!(passed.left.is_some(), "{passed:?}");
    let unread = held.bases.get(&of.id, &of.folder).unread;
    assert!(unread.contains("p.jpg"), "read at the next pass");
    assert_eq!(b.holds("p.jpg"), has(&["x", "z"], None));
    b.moved();
    a.told();
    assert_eq!(b.holds("p.jpg"), has(&["x", "y", "z"], None));
    assert_eq!(a.holds("p.jpg"), has(&["x", "y", "z"], None));
}

/// Half a star given to a file whose store keeps whole ones reads back a
/// whole one: no change of anyone's, and the next one elsewhere follows.
#[test]
fn half_a_star_rounded_is_no_change() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    b.app.notes.unregister_owner("test");
    let whole = Arc::new(Beside { whole: true });
    b.app.register_notes_store("test", whole);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x"], None);
        machine.sync();
    }
    for rating in [7, 9, 3] {
        a.rated("p.jpg", rating);
        a.these(&["p.jpg"]);
        let (b, held) = (&b, has(&["x"], Some(rating + 1)));
        b.told();
        assert_eq!(b.holds("p.jpg"), held);
        for _ in 0..2 {
            b.moved();
            assert!(b.plan().unwrap().is_none(), "all agree at {rating}");
            a.told();
            assert_eq!(a.holds("p.jpg"), has(&["x"], Some(rating)));
        }
    }
    // Given here, it is told as given.
    b.rated("p.jpg", 5);
    b.these(&["p.jpg"]);
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&["x"], Some(5)));
    assert_eq!(b.holds("p.jpg"), has(&["x"], Some(6)));
}

/// A file moved aside as another is written in its place (an editor's
/// backup, a sync tool's old versions) takes its notes nowhere: they come
/// back to the new one, and stay elsewhere.
#[test]
fn a_backup_made_by_renaming_removes_no_notes() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x"], Some(6));
        machine.sync();
    }
    b.renamed("p.jpg", "p.jpg~");
    std::fs::write(b.root.join("p.jpg"), b"new").unwrap();
    b.moved();
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&["x"], Some(6)));
    assert_eq!(b.holds("p.jpg"), has(&["x"], Some(6)));
    assert_eq!(b.holds("p.jpg~"), has(&["x"], Some(6)));
}

/// What Skwir's own edit removed is told, whatever became of the file
/// since the last sync; what its edit found missing already is not.
#[test]
fn an_edit_of_skwir_s_tells_what_it_changed_and_no_more() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x", "y"], Some(6));
        machine.noted("q.jpg", &["x"], Some(6));
        machine.sync();
    }
    // Saved anew, its notes kept beside it; then a tag taken off.
    let kept = std::fs::read(beside(&b.root.join("p.jpg"))).unwrap();
    b.replaced("p.jpg");
    std::fs::write(beside(&b.root.join("p.jpg")), kept).unwrap();
    b.tagged("p.jpg", &["x"]);
    // Its notes deleted by another program; then rated.
    std::fs::remove_file(beside(&b.root.join("q.jpg"))).unwrap();
    b.rated("q.jpg", 8);
    let passed = b.these(&["p.jpg", "q.jpg"]);
    assert_eq!(passed.waits, 1, "q.jpg's tag");
    a.told();
    for machine in [&a, &b] {
        assert_eq!(machine.holds("p.jpg"), has(&["x"], Some(6)));
    }
    assert_eq!(a.holds("q.jpg"), has(&["x"], Some(8)));
    assert_eq!(b.holds("q.jpg"), has(&[], Some(8)));
}

/// A tag given in Skwir, synced, and undone there is taken off elsewhere.
#[test]
fn a_tag_undone_is_removed_elsewhere() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x"], None);
        machine.sync();
    }
    b.tagged("p.jpg", &["x", "y"]);
    b.these(&["p.jpg"]);
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&["x", "y"], None));
    b.undo();
    assert_eq!(b.these(&["p.jpg"]).waits, 0);
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&["x"], None));
}

/// What waits to be looked over still does once another machine's note
/// came, and nothing removes it unseen.
#[test]
fn what_waits_is_not_hidden_by_what_comes() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x", "y"], None);
        machine.sync();
    }
    b.noted("p.jpg", &["y"], None);
    assert_eq!(b.moved().waits, 1);
    a.tagged("p.jpg", &["x", "y", "z"]);
    a.these(&["p.jpg"]);
    b.told();
    assert_eq!(b.holds("p.jpg"), has(&["y", "z"], None));
    assert_eq!(b.told().waits, 1);
    let plan = b.plan().unwrap().unwrap();
    let tells = plan.steps.iter().filter(|step| step.kind() == step::TELL);
    assert_eq!(tells.count(), 1, "{:?}", said(&plan));
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&["x", "y", "z"], None));
}

/// An old copy moved in a file's place: its notes and the machines' say
/// otherwise, and nobody can tell which is later. By itself nothing is
/// lost on either side, until it is looked over.
#[test]
fn an_old_copy_waits_to_be_looked_over() {
    let (tmp, [a, b]) = machines(["a", "b"]);
    let copy = tmp.path().join("copy.jpg");
    std::fs::write(&copy, b"old").unwrap();
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["old"], Some(2));
        machine.sync();
    }
    a.tagged("p.jpg", &["new"]);
    a.rated("p.jpg", 8);
    a.these(&["p.jpg"]);
    b.told();
    assert_eq!(b.holds("p.jpg"), has(&["new"], Some(8)));
    std::fs::rename(&copy, b.root.join("p.jpg")).unwrap();
    b.noted("p.jpg", &["old"], Some(2));
    assert_eq!(b.moved().waits, 1);
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&["new"], Some(8)));
    let (tags, rating) = b.holds("p.jpg");
    assert!(tags.contains(&"old".to_owned()) && rating == Some(2));
    // Rated in Skwir since, that is the user's.
    b.rated("p.jpg", 5);
    b.these(&["p.jpg"]);
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&["new"], Some(5)));
    b.sync();
    a.told();
    for machine in [&a, &b] {
        assert_eq!(machine.holds("p.jpg"), has(&["new"], Some(5)));
    }
}

/// Files renamed on one machine in a row, and by a sync tool on the other
/// after the notes came: both end as the first left them.
#[test]
fn renames_carried_after_the_notes_change_nothing() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("1.jpg", &["one"], Some(2));
        machine.noted("2.jpg", &["two"], Some(4));
        machine.sync();
    }
    let rename = |machine: &Machine| {
        machine.renamed("2.jpg", "3.jpg");
        machine.renamed("1.jpg", "2.jpg");
    };
    rename(&a);
    a.moved();
    b.told();
    rename(&b);
    for _ in 0..2 {
        b.moved();
        a.moved();
    }
    for machine in [&a, &b] {
        assert_eq!(machine.holds("2.jpg"), has(&["one"], Some(2)));
        assert_eq!(machine.holds("3.jpg"), has(&["two"], Some(4)));
    }
}

/// A file renamed elsewhere, then here by a sync tool, keeps what the user
/// gave it here meanwhile under its old name.
#[test]
fn notes_given_before_a_rename_came_go_with_the_file() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x", "y"], Some(4));
        machine.sync();
    }
    b.tagged("p.jpg", &["x", "mine"]);
    a.renamed("p.jpg", "q.jpg");
    a.moved();
    b.renamed("p.jpg", "q.jpg");
    assert_eq!(b.moved().waits, 0);
    a.told();
    for machine in [&a, &b] {
        assert_eq!(machine.holds("q.jpg"), has(&["mine", "x"], Some(4)));
    }
}

/// A file renamed to a name another machine noted keeps its own notes.
#[test]
fn a_file_renamed_to_a_name_noted_elsewhere_keeps_its_notes() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("5.jpg", &["trip"], Some(8));
        machine.sync();
    }
    b.noted("1.jpg", &["cat"], None);
    b.moved();
    a.renamed("5.jpg", "1.jpg");
    a.moved();
    assert_eq!(a.holds("1.jpg"), has(&["cat", "trip"], Some(8)));
}

/// A rename changes no note: what was rated since stands, whichever
/// machine says the new name first.
#[test]
fn a_rename_makes_no_old_rating_new() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &[], Some(4));
        machine.sync();
    }
    a.rated("p.jpg", 8);
    a.renamed("p.jpg", "q.jpg");
    a.moved();
    // The tool brought the rename, and not the notes file yet.
    let said = std::fs::read(a.own()).unwrap();
    std::fs::remove_file(a.own()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(6));
    b.renamed("p.jpg", "q.jpg");
    b.moved();
    std::fs::write(a.own(), said).unwrap();
    for _ in 0..2 {
        b.told();
        a.told();
    }
    for machine in [&a, &b] {
        assert_eq!(machine.holds("q.jpg"), has(&[], Some(8)));
    }
}

/// What the user removed in Skwir is told as removed, though the file was
/// saved anew since by a program that writes another in its place.
#[test]
fn a_tag_removed_stays_so_once_the_file_is_saved_anew() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.odt", &["x", "y"], Some(6));
        machine.sync();
    }
    b.tagged("p.odt", &["x"]);
    let kept = std::fs::read(beside(&b.root.join("p.odt"))).unwrap();
    b.replaced("p.odt");
    std::fs::write(beside(&b.root.join("p.odt")), kept).unwrap();
    assert_eq!(b.moved().waits, 0);
    a.told();
    for machine in [&a, &b] {
        assert_eq!(machine.holds("p.odt"), has(&["x"], Some(6)));
    }
}

/// Where halves are kept, a whole star after a half is a change: no
/// rounding.
#[test]
fn half_a_star_more_is_a_change_where_halves_are_kept() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &[], Some(7));
        machine.sync();
    }
    b.noted("p.jpg", &[], Some(8));
    b.moved();
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&[], Some(8)));
    a.noted("p.jpg", &[], Some(7));
    a.moved();
    b.told();
    assert_eq!(b.holds("p.jpg"), has(&[], Some(7)));
}

/// What was undone here is offered again when asked, never told the others
/// as chosen here.
#[test]
fn a_sync_undone_then_asked_again_is_offered_again() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &[], Some(8));
    a.sync();
    b.noted("p.jpg", &[], Some(2));
    b.sync();
    assert_eq!(b.holds("p.jpg"), has(&[], Some(8)));
    b.undo();
    assert_eq!(b.holds("p.jpg"), has(&[], Some(2)));
    b.moved();
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&[], Some(8)));
    b.sync();
    a.told();
    for machine in [&a, &b] {
        assert_eq!(machine.holds("p.jpg"), has(&[], Some(8)));
    }
}

/// Another machine's clock ahead of this one's: what the user removes here
/// is removed all the same.
#[test]
fn a_tag_removed_here_is_told_whatever_the_other_s_clock() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x"], None);
        machine.sync();
    }
    a.tagged("p.jpg", &["x", "y"]);
    a.these(&["p.jpg"]);
    let ahead = walk::now() + 600_000;
    let text = a.text();
    let (before, after) = text.split_once("\"y\":").unwrap();
    let digits = after.find(|c: char| !c.is_ascii_digit()).unwrap();
    std::fs::write(
        a.own(),
        format!("{before}\"y\":{ahead}{}", &after[digits..]),
    )
    .unwrap();
    b.told();
    assert_eq!(b.holds("p.jpg"), has(&["x", "y"], None));
    b.tagged("p.jpg", &["x"]);
    assert_eq!(b.these(&["p.jpg"]).waits, 0);
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&["x"], None));
}

/// A file here all along without notes, noted by two programs apart: the
/// later stands.
#[test]
fn a_file_first_noted_on_two_machines_keeps_the_later() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("other.jpg", &["x"], None);
        std::fs::write(machine.root.join("p.jpg"), b"x").unwrap();
        machine.sync();
    }
    std::thread::sleep(std::time::Duration::from_millis(6));
    a.noted("p.jpg", &[], Some(6));
    a.moved();
    // Not come yet as the other machine looks.
    let said = std::fs::read(a.own()).unwrap();
    std::fs::remove_file(a.own()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(6));
    b.moved();
    b.noted("p.jpg", &[], Some(8));
    std::fs::write(a.own(), said).unwrap();
    assert_eq!(b.moved().waits, 0);
    a.told();
    for machine in [&a, &b] {
        assert_eq!(machine.holds("p.jpg"), has(&[], Some(8)));
    }
}

/// A name left, then taken by a new file: it has none of the notes, and
/// the others' file of that name keeps its own.
#[test]
fn a_new_file_under_a_name_left_asks_nothing() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("scan.pdf", &["bill"], None);
        machine.sync();
    }
    b.renamed("scan.pdf", "bill.pdf");
    b.moved();
    std::fs::write(b.root.join("scan.pdf"), b"new").unwrap();
    assert_eq!(b.moved().waits, 0);
    b.tagged("scan.pdf", &["letter"]);
    b.these(&["scan.pdf"]);
    b.sync();
    assert_eq!(b.holds("scan.pdf"), has(&["letter"], None));
    a.told();
    assert_eq!(a.holds("scan.pdf"), has(&["bill", "letter"], None));
}

/// What a file here refused for a while is given once it can be, by the
/// waiting thread, whatever this machine's own file tells it meanwhile.
#[cfg(unix)]
#[test]
fn what_a_file_refused_is_given_again_by_itself() {
    use std::os::unix::fs::PermissionsExt;
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x"], None);
        machine.sync();
    }
    let notes = beside(&b.root.join("p.jpg"));
    let mode = |mode| std::fs::set_permissions(&notes, PermissionsExt::from_mode(mode)).unwrap();
    mode(0o444);
    if std::fs::OpenOptions::new().write(true).open(&notes).is_ok() {
        return eprintln!("skipped: run as root, whom no mode stops");
    }
    b.app.settings.set(auto::AUTOMATIC, true.into());
    let window = b.app.workspace.read().active_window_id();
    b.app.set_window_focused(window, true);
    a.tagged("p.jpg", &["x", "y"]);
    a.these(&["p.jpg"]);
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!(b.holds("p.jpg"), has(&["x"], None));
    mode(0o644);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(40);
    while b.holds("p.jpg") != has(&["x", "y"], None) {
        assert!(std::time::Instant::now() < deadline, "never given again");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    b.app.settings.set(auto::AUTOMATIC, false.into());
}

/// A path no file can have, as deep as a file of another machine may say.
#[test]
fn a_path_ever_so_deep_is_no_file_s() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    b.noted("p.jpg", &["x"], None);
    b.sync();
    let line = |depth: usize| {
        let path = "d/".repeat(depth) + "p.jpg";
        format!("{{\"path\":\"{path}\",\"tags\":{{\"bad\":9999999999999}}}}\n")
    };
    let first = "{\"skwir-notes\":1,\"folder\":\"Photos\",\"machine\":\"a\"}\n";
    let text = first.to_owned() + &line(16_000) + &line(500_000);
    std::fs::write(a.own(), text).unwrap();
    b.told();
    b.moved();
    assert!(b.text().len() < 40_000, "the longer is not said again");
}

/// A folder no file can be named after stops no other from syncing by
/// itself.
#[test]
fn a_folder_misnamed_stops_no_other() {
    let (tmp, [a]) = machines(["a"]);
    let two = tmp.path().join("two");
    a.syncs(&[("one", &a.root, "Photos"), ("two", &two, "a/b")]);
    let (folders, wrong) = every(&a.app, &a.place);
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].id, "one");
    assert!(wrong.unwrap().to_string().contains("on every system"));
}

/// Undone, a sync's choices for tags go back but for what was chosen
/// since.
#[test]
fn choices_made_since_a_sync_outlive_its_undo() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &["x"], None);
    b.noted("p.jpg", &["x"], None);
    a.colored(&[("x", "red")]);
    a.pinned(&["x"]);
    a.sync();
    b.sync();
    assert_eq!(b.choices().pins, ["x"]);
    b.pinned(&["x", "mine"]);
    b.undo();
    assert_eq!(b.choices().pins, ["mine"]);
    assert!(b.choices().colors.is_empty());
}

/// By itself, a change made in Skwir on one machine is made on another
/// without a review; it is no action of the user's there: Undo passes over
/// it.
#[test]
fn a_change_is_followed_by_itself_and_undo_passes_over_it() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("sub/it's é.jpg", &["x"], None);
    b.noted("sub/it's é.jpg", &[], None);
    assert!(a.moved().first, "a first sync waits to be looked over");
    assert!(!a.own().exists());
    a.sync();
    b.sync();

    a.tagged("sub/it's é.jpg", &["x", "y"]);
    a.these(&["sub/it's é.jpg"]);
    b.told();
    assert_eq!(b.holds("sub/it's é.jpg"), has(&["x", "y"], None));
    // Undo is of the sync looked over, which this one followed: it says
    // why not rather than take back what was not asked.
    let undone = b.app.executor.undo_blocking(&CancelToken::new());
    assert!(undone.expect("one to undo").error.is_some());
    assert_eq!(b.holds("sub/it's é.jpg"), has(&["x", "y"], None));

    let texts = (a.text(), b.text());
    a.told();
    b.told();
    assert_eq!((a.text(), b.text()), texts, "nothing more to say");
}

/// Undone from the history, what a sync did by itself stays undone here
/// and stands elsewhere, until either side says something new.
#[test]
fn what_came_by_itself_and_was_undone_is_not_given_again() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x"], None);
        machine.sync();
    }
    a.tagged("p.jpg", &["x", "y"]);
    a.these(&["p.jpg"]);
    b.told();
    assert_eq!(b.holds("p.jpg"), has(&["x", "y"], None));
    let history = b.app.executor.history();
    let row = history.rows.iter().max_by_key(|row| row.entry).unwrap();
    let undone = (b.app.executor).undo_entry_blocking(row.entry, &CancelToken::new());
    assert!(undone.unwrap().error.is_none());
    for _ in 0..2 {
        b.told();
        b.these(&["p.jpg"]);
        b.moved();
        a.told();
    }
    assert_eq!(b.holds("p.jpg"), has(&["x"], None));
    assert_eq!(a.holds("p.jpg"), has(&["x", "y"], None));
    a.tagged("p.jpg", &["x", "z"]);
    a.these(&["p.jpg"]);
    b.told();
    assert_eq!(b.holds("p.jpg"), has(&["x", "z"], None));
}

/// Notes gone from a file that no plan of Skwir's removed are removed
/// nowhere by themselves: they wait, over the passes after, for a sync
/// looked over.
#[test]
fn what_went_missing_waits_to_be_looked_over() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x", "y"], Some(4));
        machine.sync();
    }
    b.noted("p.jpg", &["x"], Some(4));
    assert_eq!(b.moved().waits, 1);
    assert_eq!(b.told().waits, 1, "still");
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&["x", "y"], Some(4)));
    assert_eq!(b.holds("p.jpg"), has(&["x"], Some(4)), "not given back");
    b.sync();
    assert_eq!(b.told().waits, 0);
    a.told();
    assert_eq!(a.holds("p.jpg"), has(&["x"], Some(4)));
}

/// A look for what other programs changed reads the files that moved: one
/// noted, one whose notes were in a file beside it now gone, those of a
/// folder renamed.
#[test]
fn a_look_finds_what_changed_outside_skwir() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x"], None);
        machine.noted("q.jpg", &["x"], None);
        machine.noted("old/r.jpg", &["x"], None);
        machine.sync();
    }
    std::thread::sleep(std::time::Duration::from_millis(2100));
    a.moved();
    a.noted("p.jpg", &["x", "new"], None);
    std::fs::remove_file(beside(&a.root.join("q.jpg"))).unwrap();
    std::fs::rename(a.root.join("old"), a.root.join("été")).unwrap();
    assert_eq!(a.moved().waits, 1, "q.jpg's");
    assert!(a.text().contains("\"été/r.jpg\""), "{}", a.text());
    b.told();
    assert_eq!(b.holds("p.jpg"), has(&["new", "x"], None));
    assert_eq!(b.holds("q.jpg"), has(&["x"], None));
}

/// What a notes file names is no path to follow: never above the folder,
/// nor through a link.
#[cfg(unix)]
#[test]
fn a_notes_file_reaches_nothing_outside_the_folder() {
    let (tmp, [a, b]) = machines(["a", "b"]);
    b.noted("p.jpg", &["x"], None);
    b.sync();
    let out = tmp.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("s.jpg"), b"x").unwrap();
    std::os::unix::fs::symlink(&out, b.root.join("link")).unwrap();
    let mut text = "{\"skwir-notes\":1,\"folder\":\"Photos\",\"machine\":\"a\"}\n".to_owned();
    for path in ["../../out/s.jpg", "link/s.jpg", "p.jpg/../../../out/s.jpg"] {
        text = text + "{\"path\":\"" + path + "\",\"tags\":{\"bad\":9999999999999}}\n";
    }
    std::fs::write(a.own(), text).unwrap();
    b.told();
    b.moved();
    assert!(!beside(&out.join("s.jpg")).exists());
    assert_eq!(b.holds("p.jpg"), has(&["x"], None));
}

/// Machines syncing by themselves in any order come to hold the same.
#[test]
fn machines_settle_by_themselves() {
    let mut random = 11_u64;
    let mut next = |n: u64| {
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (random >> 33) % n
    };
    let (_tmp, all) = machines(["a", "b", "c"]);
    let names = ["p.jpg", "sub/é.jpg"];
    for machine in &all {
        for name in names {
            machine.noted(name, &[], None);
        }
        machine.sync();
    }
    for _ in 0..60 {
        let machine = &all[usize::try_from(next(3)).unwrap()];
        let name = names[usize::try_from(next(2)).unwrap()];
        match next(4) {
            0 | 1 => {
                let tags = ["u", "v", "w"].into_iter();
                let tags: Vec<&str> = tags.filter(|_| next(2) == 0).collect();
                machine.tagged(name, &tags);
                if next(2) == 0 {
                    machine.these(&[name]);
                }
            }
            2 => {
                machine.moved();
            }
            _ => {
                machine.told();
            }
        }
    }
    for _ in 0..3 {
        for machine in &all {
            assert_eq!(machine.moved().waits, 0);
        }
    }
    for name in names {
        assert_eq!(all[0].holds(name), all[1].holds(name), "{name}");
        assert_eq!(all[0].holds(name), all[2].holds(name), "{name}");
    }
    for machine in &all {
        assert!(machine.plan().unwrap().is_none(), "settled");
    }
}

/// Switched on in two windows, a tag given in one comes to the other with
/// nobody asking, and the switch says how it stands.
#[test]
fn switched_on_two_windows_follow_each_other() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.noted("p.jpg", &["x"], None);
        machine.sync();
        machine.app.settings.set(auto::AUTOMATIC, true.into());
        let window = machine.app.workspace.read().active_window_id();
        machine.app.set_window_focused(window, true);
    }
    let until = |what: &str, met: &dyn Fn() -> bool| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(40);
        while !met() {
            assert!(std::time::Instant::now() < deadline, "{what}");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    };
    let how = |machine: &Machine| {
        let spec = machine.app.settings.spec(auto::AUTOMATIC).unwrap();
        spec.description.english()
    };
    until("both say when they synced", &|| {
        [&a, &b]
            .iter()
            .all(|m| how(m).contains("with one other machine"))
    });
    a.tagged("p.jpg", &["x", "y"]);
    until("B follows", &|| b.holds("p.jpg") == has(&["x", "y"], None));
    b.tagged("p.jpg", &["y"]);
    until("A follows", &|| a.holds("p.jpg") == has(&["y"], None));
    b.app.settings.set(auto::AUTOMATIC, false.into());
}

/// The folders synced show on the page once a sync folder is chosen, and
/// wait under More settings for who syncs nothing.
#[test]
fn folders_synced_show_once_a_sync_folder_is_chosen() {
    let (_tmp, [a]) = machines(["a"]);
    let shown = || a.app.settings.spec(FOLDERS).unwrap().essential;
    let told = |place: &str| {
        a.app.settings.set(PLACE, place.into());
        NotesSyncPlugin::default().on_settings_changed(&a.app, &[PLACE.to_owned()]);
    };
    told("");
    assert!(!shown());
    told("/somewhere/Sync");
    assert!(shown());
}

/// A first sync is asked for in the window, and the question goes once the
/// folder is synced, by whichever way: it offers nothing done already.
#[test]
fn a_first_sync_asked_for_is_no_more_once_made() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &["x"], Some(8));
    a.sync();
    b.noted("p.jpg", &["y"], None);
    b.app.settings.set(auto::AUTOMATIC, true.into());
    let window = b.app.workspace.read().active_window_id();
    b.app.set_window_focused(window, true);
    let until = |what: &str, met: &mut dyn FnMut() -> bool| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(40);
        while !met() {
            assert!(std::time::Instant::now() < deadline, "{what}");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    };
    let mut asked = None;
    until("it is asked", &mut || {
        asked = (b.app.take_notifications().iter()).find_map(|said| said.question);
        asked.is_some()
    });
    let asked = asked.unwrap();
    assert!(b.app.question_stands(ID, asked));
    // The review says what each file gets.
    let plan = b.plan().unwrap().unwrap();
    let says = said(&plan);
    assert!(
        says.iter().any(|step| step.ends_with(": x, y · ★★★★")),
        "{says:?}"
    );
    b.apply(&plan);
    until("the question goes", &mut || {
        !b.app.question_stands(ID, asked)
    });
    b.app.settings.set(auto::AUTOMATIC, false.into());
}

impl Machine {
    fn chose(&self, key: &str, value: impl Into<toml::Value>) {
        std::thread::sleep(std::time::Duration::from_millis(3));
        self.app.settings.set(key, value.into());
    }

    fn colored(&self, colors: &[(&str, &str)]) {
        let colors = colors.iter();
        let colors = colors.map(|(tag, color)| ((*tag).to_owned(), (*color).into()));
        self.chose(metadata::TAG_COLOR_SETTING, colors.collect::<toml::Table>());
    }

    fn pinned(&self, tags: &[&str]) {
        self.chose(metadata::TAG_PINNED_SETTING, tags.to_vec());
    }

    fn choices(&self) -> tags::Local {
        tags::local(&self.app, &self.place).unwrap()
    }
}

/// A tag's color, the pins and their order, and the categories of one tag
/// are the same on every machine, the latest change of each standing; what
/// was chosen apart on two machines first is all kept.
#[test]
fn what_was_chosen_for_tags_follows() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.colored(&[("été", "red"), ("x", "blue")]);
    a.pinned(&["Été", "x"]);
    a.chose(metadata::TAG_EXCLUSIVE_SETTING, vec!["Status"]);
    b.colored(&[("x", "green"), ("y", "gray")]);
    b.pinned(&["y"]);
    a.sync();
    b.sync();
    a.sync();
    let (at_a, at_b) = (a.choices(), b.choices());
    assert_eq!(at_a, at_b);
    let colors: Vec<(&str, &str)> = (at_a.colors.iter())
        .map(|(tag, color)| (tag.as_str(), color.as_str()))
        .collect();
    assert_eq!(colors, [("x", "blue"), ("y", "gray"), ("été", "red")]);
    assert_eq!(at_a.single, ["Status"]);
    let mut pins = at_a.pins.clone();
    pins.sort();
    assert_eq!(pins, ["x", "y", "Été"]);

    // By itself, a color taken away and the pins moved.
    b.colored(&[("y", "gray"), ("été", "red")]);
    b.pinned(&["y", "Été"]);
    b.told();
    a.told();
    assert_eq!(a.choices(), b.choices());
    assert_eq!(a.choices().pins, ["y", "Été"]);
    assert!(!a.choices().colors.contains_key("x"));
    for machine in [&a, &b] {
        assert!(machine.plan().unwrap().is_none(), "settled");
    }

    // Kept apart, where the user says so.
    a.app.settings.set(tags::TAGS, false.into());
    b.pinned(&["z"]);
    b.told();
    a.told();
    assert_eq!(a.choices().pins, ["y", "Été"]);
}

/// Undone, what another machine chose for tags is as it was here, and is
/// not given again by itself; the other keeps its own.
#[test]
fn what_was_chosen_for_tags_is_undone_here_alone() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.pinned(&["x"]);
    a.sync();
    b.sync();
    a.pinned(&["x", "y"]);
    a.told();
    b.sync();
    assert_eq!(b.choices().pins, ["x", "y"]);
    b.undo();
    assert_eq!(b.choices().pins, ["x"]);
    b.told();
    a.told();
    assert_eq!((a.choices().pins, b.choices().pins).0, ["x", "y"]);
    assert_eq!(b.choices().pins, ["x"]);
    b.sync();
    assert_eq!(b.choices().pins, ["x", "y"], "asked, it is offered again");
}

/// A machine whose settings are lost gets its choices back, and takes
/// nobody else's away; one tag no longer pinned, the last, is a choice.
#[test]
fn choices_lost_at_once_come_back() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    a.colored(&[("x", "blue")]);
    a.pinned(&["x"]);
    a.sync();
    b.sync();
    let chosen = a.choices();
    assert_eq!(b.choices(), chosen);
    b.colored(&[]);
    b.pinned(&[]);
    b.told();
    a.told();
    assert_eq!((a.choices(), b.choices()), (chosen.clone(), chosen));
    b.colored(&[]);
    b.told();
    b.pinned(&[]);
    b.told();
    a.told();
    assert_eq!(a.choices(), tags::Local::default());
    assert_eq!(b.choices(), tags::Local::default());
}

/// A label file in the sync folder, added on one machine, is on the list
/// of each, where its sync folder is; one kept elsewhere stays its own.
#[test]
fn a_label_file_in_the_sync_folder_is_every_machine_s() {
    let (tmp, [a, b]) = machines(["a", "b"]);
    let list = |paths: &[PathBuf]| {
        let record = |path: &PathBuf| {
            let mut record = toml::Table::new();
            record.insert("id".into(), "own".into());
            record.insert("path".into(), path.to_string_lossy().as_ref().into());
            toml::Value::Table(record)
        };
        toml::Value::Array(paths.iter().map(record).collect())
    };
    let paths = |machine: &Machine| -> Vec<PathBuf> {
        let key = metadata::TAG_LABELS_SETTING;
        let list: toml::Value = machine.app.settings.get(key).unwrap();
        let list = list.as_array().unwrap().iter();
        list.map(|record| record["path"].as_str().unwrap().into())
            .collect()
    };
    let (own, shared) = (
        tmp.path().join("mine.csv"),
        a.place.join("names").join("zh.csv"),
    );
    a.chose(
        metadata::TAG_LABELS_SETTING,
        list(&[own.clone(), shared.clone()]),
    );
    let mine = tmp.path().join("b's.csv");
    b.chose(
        metadata::TAG_LABELS_SETTING,
        list(std::slice::from_ref(&mine)),
    );
    a.sync();
    b.sync();
    assert_eq!(paths(&b), [mine.clone(), shared.clone()]);
    a.sync();
    assert_eq!(paths(&a), [own.clone(), shared]);
    // Taken off on one, off the other; never the one kept elsewhere.
    b.chose(
        metadata::TAG_LABELS_SETTING,
        list(std::slice::from_ref(&mine)),
    );
    b.told();
    a.told();
    assert_eq!((paths(&a), paths(&b)), (vec![own], vec![mine]));
}

/// Two tags of a category holding one, given apart on two machines: the
/// latest stands on both. A file that held two already keeps them.
#[test]
fn a_category_of_one_tag_keeps_the_latest() {
    let (_tmp, [a, b]) = machines(["a", "b"]);
    for machine in [&a, &b] {
        machine.chose(metadata::TAG_EXCLUSIVE_SETTING, vec!["Status"]);
        machine.noted("p.jpg", &["k"], None);
        machine.noted("two.jpg", &["Status/a", "Status/b"], None);
        machine.sync();
    }
    a.tagged("p.jpg", &["k", "Status/draft"]);
    b.tagged("p.jpg", &["k", "Status/final"]);
    a.told();
    a.these(&["p.jpg"]);
    b.these(&["p.jpg"]);
    a.told();
    b.told();
    for machine in [&a, &b] {
        assert_eq!(machine.holds("p.jpg"), has(&["Status/final", "k"], None));
        let two = machine.holds("two.jpg");
        assert_eq!(two, has(&["Status/a", "Status/b"], None));
        assert!(machine.plan().unwrap().is_none(), "settled");
    }
}

/// Each machine with a sync folder of its own, a command carries them: run
/// before the others' files are read, and once this machine's is written.
#[cfg(unix)]
#[test]
fn a_command_carries_the_sync_folder() {
    let (tmp, [mut a, mut b]) = machines(["a", "b"]);
    let hub = tmp.path().join("the hub");
    std::fs::create_dir_all(&hub).unwrap();
    for (machine, own, other) in [(&mut a, "a", "b"), (&mut b, "b", "a")] {
        let at = format!("place {own}");
        machine.place = tmp.path().join(at);
        std::fs::create_dir_all(&machine.place).unwrap();
        let place = machine.place.to_string_lossy().into_owned();
        machine.app.settings.set(PLACE, place.into());
        // Each machine writes its own files alone (a Mac's cp has no -u).
        let line = format!(
            "cp -p ./*.{own}.jsonl '../the hub/' 2>/dev/null; cp -p '../the hub/'*.{other}.jsonl . 2>/dev/null; true"
        );
        machine.app.settings.set(carry::COMMAND, line.into());
    }
    a.noted("p.jpg", &["x"], None);
    b.noted("p.jpg", &[], None);
    let plan = a.plan().unwrap().unwrap();
    assert_eq!(
        said(&plan).last().unwrap(),
        "run your command in the sync folder"
    );
    a.apply(&plan);
    assert!(hub.join("Photos.a.jsonl").exists(), "carried once written");
    b.sync();
    assert_eq!(b.holds("p.jpg"), has(&["x"], None));
    b.tagged("p.jpg", &["y"]);
    b.sync();
    a.sync();
    assert_eq!(a.holds("p.jpg"), has(&["y"], None));

    // Failing, it is said, and what is here is synced all the same.
    a.app
        .settings
        .set(carry::COMMAND, "echo 'no such remote' >&2; exit 3".into());
    a.tagged("p.jpg", &["z"]);
    let plan = a.plan().unwrap().expect("a plan all the same");
    let note = plan.note.as_ref().expect("a note").english();
    assert!(note.contains("no such remote"), "{note}");
}

/// An Undo runs no command, whatever it would do, nor does making a plan
/// for a script, which says so; the plan accepted does.
#[cfg(unix)]
#[test]
fn an_undo_runs_no_command_nor_does_a_script_s_plan() {
    let (tmp, [a, b]) = machines(["a", "b"]);
    a.noted("p.jpg", &["x"], None);
    a.sync();
    b.noted("p.jpg", &[], None);
    let ran = tmp.path().join("ran");
    let line = format!("echo ran >> '{}'", ran.display());
    b.app.settings.set(carry::COMMAND, line.into());
    let times = || std::fs::read_to_string(&ran).map_or(0, |text| text.lines().count());
    let plan = skwir_core::permissions::as_script(|| b.plan())
        .unwrap()
        .unwrap();
    assert_eq!(times(), 0);
    let note = plan.note.as_ref().expect("a note").english();
    assert!(note.contains("was not run first"), "{note}");
    b.apply(&plan);
    assert_eq!(times(), 1);
    b.app.settings.set(carry::COMMAND, "exit 3".into());
    b.undo();
    assert_eq!(b.holds("p.jpg"), has(&[], None));
    assert_eq!(times(), 1);
}

/// The guide's lines, which `through_git` and `through_webdav` run.
#[cfg(unix)]
const COMMAND_OF_GIT: &str =
    "git add -A && git commit -qm Notes; git pull -q --rebase && git push -q";
#[cfg(unix)]
const COMMAND_OF_WEBDAV: &str = r#"rclone copy -I --include "*.$SKWIR_MACHINE.jsonl" . dav:Skwir && rclone copy --update --exclude "*.$SKWIR_MACHINE.jsonl" dav:Skwir ."#;

/// The guide gives the lines tried here.
#[cfg(unix)]
#[test]
fn the_guide_gives_the_lines_tried() {
    let guide = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/guide.md");
    let guide = std::fs::read_to_string(guide).unwrap();
    for line in [COMMAND_OF_GIT, COMMAND_OF_WEBDAV] {
        assert!(guide.contains(line), "{line}");
    }
}

#[cfg(unix)]
mod tools;

/// Only the user, in Settings, says what is run and where.
#[test]
fn the_command_and_the_sync_folder_are_the_user_s_alone() {
    let (_tmp, [a]) = machines(["a"]);
    for key in [carry::COMMAND, PLACE] {
        assert!(a.app.settings.spec(key).unwrap().users_alone, "{key}");
    }
}
