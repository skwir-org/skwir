//! The plugin with a stand-in model (`model::tests::Words`): fed by the
//! harvest with names alone, asked by meaning, turned off and on with a
//! run under way, its indexes let go of and opened again, its model
//! changed.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use skwir_core::app::AppConfig;
use skwir_core::command::Invocation;
use skwir_core::harvest::{Always, Pace, Paused, Run, Scope, Summary};
use skwir_core::permissions::Privacy;
use skwir_core::walks::LeftOut;

use super::*;
use crate::model::Embed;
use crate::model::tests::Words;
use crate::vectors::Shape;

/// A folder of the test's own, never in `/tmp` (tmpfs).
fn base() -> tempfile::TempDir {
    let base = std::env::home_dir().unwrap().join(".cache/skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    tempfile::tempdir_in(base).unwrap()
}

/// The stand-in model: French words read as their English ones.
fn stand_in() -> Words {
    Words {
        dims: 64,
        alike: vec![
            ("facture", "invoice"),
            ("factures", "invoices"),
            ("vacances", "holidays"),
            ("plage", "beach"),
            ("recette", "recipe"),
        ],
    }
}

/// The stand-in model `name`.
fn words(name: &str) -> Model {
    Model::with(name.to_owned(), Shape::of(name, 64), None, || {
        Ok(Arc::new(stand_in()) as Arc<dyn Embed>)
    })
}

/// A tree of names in French and English, with characters that need
/// care.
fn tree(root: &Path) {
    for rel in [
        "Factures/2024/facture eau mars.pdf",
        "Factures/2024/l'électricité.pdf",
        "Vacances/plage “été”.jpg",
        "Vacances/IMG_0412.jpg",
        "Cuisine/recette tarte.md",
        "notes/holidays plan.txt",
        "notes/invoice.txt",
    ] {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }
}

/// An app with the plugin on, its model in use.
fn app_with(dir: &Path, plugin: &Arc<SemanticPlugin>) -> Arc<App> {
    let app = App::new(AppConfig::ephemeral(dir.join("state"))).unwrap();
    app.settings
        .set("plugins.semantic.enabled", toml::Value::Boolean(true));
    app.plugins.add(Arc::clone(plugin) as Arc<dyn Plugin>, &app);
    in_use_and_fed(plugin);
    app
}

/// Wait for the model in use, and for the harvest to have its indexers: it
/// is said in use before they are handed, both under one lock.
fn in_use_and_fed(plugin: &SemanticPlugin) {
    until("the model in use", || plugin.in_use().is_some());
    drop(plugin.state.installing.lock());
}

fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < deadline, "never: {what}");
        std::thread::park_timeout(Duration::from_millis(10));
    }
}

/// A run over `roots`, at `pace`.
fn run_at(app: &App, roots: &[PathBuf], pace: &dyn Pace) -> Summary {
    run_keeping(app, roots, pace, Privacy::folders([]))
}

/// A run over `roots`, at `pace`, never entering what `privacy` keeps.
fn run_keeping(app: &App, roots: &[PathBuf], pace: &dyn Pace, privacy: Privacy) -> Summary {
    let scope = Scope {
        roots: roots.to_vec(),
        hidden: false,
        max_bytes: 1 << 20,
        left_out: Arc::new(LeftOut::none()),
        privacy,
    };
    let slot = app.cache.namespace("index");
    app.harvest.run(&Run {
        scope: &scope,
        fields: &app.fields,
        slot: &slot,
        pace,
        cancel: &CancelToken::new(),
        names: None,
        only: None,
    })
}

fn run(app: &App, roots: &[PathBuf]) -> Summary {
    run_at(app, roots, &Always)
}

/// The hints of meaning the plugin registered.
fn meaning(plugin: &SemanticPlugin, app: &App) -> Meaning {
    Meaning {
        state: Arc::clone(&plugin.state),
        harvest: Arc::clone(&app.harvest),
    }
}

/// What the index of meaning says it rests on for a search in `root`:
/// `None` where it says nothing (outside every folder indexed).
fn proof(hints: &Meaning, root: &Path) -> Option<Proof> {
    hints.coverage(MEANING, root).map(|coverage| coverage.names)
}

/// The folders indexed, as the settings name them and a start reads back
/// before any run.
fn indexed(app: &App, roots: &[PathBuf]) {
    app.harvest.read_back(roots, &app.cache.namespace("index"));
}

/// Not read for the model in use: a folder indexed it cannot answer for
/// yet.
const UNREAD: Option<Proof> = Some(Proof::NotCovered(skwir_core::coverage::Why::Unread));

/// The files `about` ranks first under `root`, as names.
fn ranked(hints: &Meaning, about: &str, root: &Path, limit: usize) -> Option<Vec<String>> {
    hints
        .scored(MEANING, about, root, limit, &CancelToken::new())
        .map(|ranked| {
            ranked
                .into_iter()
                .map(|(path, _)| {
                    assert!(path.starts_with(root), "{} outside", path.display());
                    path.file_name().unwrap().to_string_lossy().into_owned()
                })
                .collect()
        })
}

/// Fed with names alone (no file opened, nothing read but the names), the
/// index answers a search by meaning across the two languages, best
/// first, with the harvest's proof; asked from above its root it answers
/// for the root below, from a folder of the root for that folder alone,
/// however far down the root's ranking its files are.
#[test]
fn names_are_indexed_and_found_by_meaning() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    assert!(app.harvest.ids().contains(&ID));
    let hints = meaning(&plugin, &app);
    // Outside every folder indexed: nothing said, nothing ranked.
    assert_eq!(proof(&hints, &root), None);
    assert_eq!(ranked(&hints, "invoice", &root, 10), None);
    // Indexed, no index yet: not read, never outside.
    indexed(&app, std::slice::from_ref(&root));
    assert_eq!(ranked(&hints, "invoice", &root, 10), Some(Vec::new()));
    assert_eq!(proof(&hints, &root), UNREAD);

    let summary = run(&app, std::slice::from_ref(&root));
    assert!(summary.whole, "{summary:?}");
    let in_use = plugin.in_use().unwrap();
    assert!(in_use.indexes.holds(&root));
    let best = ranked(&hints, "invoice", &root, 3).unwrap();
    assert_eq!(best.len(), 3);
    assert!(
        best[..2].contains(&"facture eau mars.pdf".to_owned())
            && best[..2].contains(&"invoice.txt".to_owned()),
        "{best:?}"
    );
    let coverage = hints.coverage(MEANING, &root).unwrap();
    assert!(
        matches!(coverage.names, Proof::Checked { .. }),
        "{coverage:?}"
    );
    // From above: the root below answers, no proof for what is above it.
    let above = ranked(&hints, "invoice", tmp.path(), 3).unwrap();
    assert_eq!(above, best);
    assert!(hints.coverage(MEANING, tmp.path()).is_none());
    // From a folder: its files alone, however few of the root's best.
    let holidays = ranked(&hints, "beach holidays", &root.join("Vacances"), 2).unwrap();
    assert_eq!(holidays.len(), 2, "{holidays:?}");
    assert_eq!(holidays[0], "plage “été”.jpg");
    let one = ranked(&hints, "invoice", &root.join("Cuisine"), 5).unwrap();
    assert_eq!(one, ["recette tarte.md"]);
    // Words the model knows nothing of: nothing is near them.
    assert_eq!(ranked(&hints, "!!!", &root, 5), Some(Vec::new()));
}

/// No model found: no index is fed, nothing is read for it, a search by
/// meaning in a folder indexed is told it is not read (never outside the
/// folders indexed), and why is said.
#[test]
fn without_a_model_nothing_is_fed() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    let plugin = Arc::new(SemanticPlugin::with_model(|| None));
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    app.settings
        .set("plugins.semantic.enabled", toml::Value::Boolean(true));
    app.plugins
        .add(Arc::clone(&plugin) as Arc<dyn Plugin>, &app);
    until("why none is said", || plugin.why_none().is_some());
    assert!(!app.harvest.ids().contains(&ID));
    assert!(app.hints.ids().contains(&ID));
    indexed(&app, std::slice::from_ref(&root));
    run(&app, std::slice::from_ref(&root));
    let hints = meaning(&plugin, &app);
    assert_eq!(ranked(&hints, "invoice", &root, 5), Some(Vec::new()));
    assert_eq!(proof(&hints, &root), UNREAD);
    assert_eq!(proof(&hints, &root.join("notes")), UNREAD);
    assert_eq!(proof(&hints, tmp.path()), None);
    assert!(!app.cache.namespace(ID).folder("models").exists());
}

/// Turns the plugin off at its second ask, then lets the run go on.
struct OffAtSecond {
    asked: AtomicUsize,
    off: Box<dyn Fn() + Send + Sync>,
}

impl Pace for OffAtSecond {
    fn may_read(&self) -> Result<(), Paused> {
        if self.asked.fetch_add(1, Ordering::SeqCst) == 1 {
            (self.off)();
        }
        Ok(())
    }
}

/// Turned off while a run hands it files, it keeps none of what comes
/// after and is not said to hold the root; turned on again, the next run
/// hands it every file, and a search finds them all.
#[test]
fn turned_off_during_a_run_it_catches_up_once_on_again() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    // Batches enough: 64 files each.
    for i in 0..200 {
        let path = root.join(format!("d{}/facture {i}.pdf", i % 5));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    let first = plugin.in_use().unwrap();
    let weak = Arc::downgrade(&app);
    let pace = OffAtSecond {
        asked: AtomicUsize::new(0),
        off: Box::new(move || {
            if let Some(app) = weak.upgrade() {
                app.plugins.set_enabled(ID, false, &app);
            }
        }),
    };
    let summary = run_at(&app, std::slice::from_ref(&root), &pace);
    assert!(!summary.whole, "{summary:?}");
    assert!(plugin.in_use().is_none());
    assert!(!first.indexes.is_on());
    assert!(!first.indexes.marked(&root));
    assert!(!app.harvest.ids().contains(&ID));

    app.plugins.set_enabled(ID, true, &app);
    in_use_and_fed(&plugin);
    let summary = run(&app, std::slice::from_ref(&root));
    assert!(summary.whole, "{summary:?}");
    let in_use = plugin.in_use().unwrap();
    assert!(in_use.indexes.holds(&root));
    let index = in_use.indexes.existing(&root).unwrap();
    assert_eq!(index.read().rows(), 200);
    let all = ranked(&meaning(&plugin, &app), "invoice", &root, 500).unwrap();
    assert_eq!(all.len(), 200);
}

/// What a plan told an index let go of (a file trashed) is told to it
/// again as it opens: a search no longer finds the file; one put back
/// meanwhile at its path keeps its vector.
#[test]
fn an_index_let_go_of_opens_again_with_what_plans_told_it() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    let in_use = plugin.in_use().unwrap();
    let invoice = root.join("notes/invoice.txt");
    let bill = root.join("Factures/2024/facture eau mars.pdf");
    std::fs::remove_file(&invoice).unwrap();
    std::fs::remove_file(&bill).unwrap();
    app.harvest.observe(&[
        skwir_core::op::Change::Trash {
            path: invoice.clone(),
        },
        skwir_core::op::Change::Trash { path: bill.clone() },
    ]);
    // Let go of, unwritten; the bill put back meanwhile.
    in_use.indexes.let_go_unused(Duration::ZERO);
    std::fs::write(&bill, b"x").unwrap();
    let hints = meaning(&plugin, &app);
    let best = ranked(&hints, "invoice", &root, 20).unwrap();
    assert!(!best.contains(&"invoice.txt".to_owned()), "{best:?}");
    assert!(
        best.contains(&"facture eau mars.pdf".to_owned()),
        "{best:?}"
    );
    assert_eq!(best.len(), 6);
}

/// Another model starts on a folder of its own: nothing rests on it until
/// a run hands it every file, what a run of the one before hands is
/// refused, and the folders of the one before go as the next run begins.
#[test]
fn another_model_starts_anew_and_the_one_before_goes() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    let second = Arc::new(AtomicBool::new(false));
    let which = Arc::clone(&second);
    let plugin = Arc::new(SemanticPlugin::with_model(move || {
        Some(words(if which.load(Ordering::SeqCst) {
            "words-b"
        } else {
            "words-a"
        }))
    }));
    let app = app_with(tmp.path(), &plugin);
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    let first = plugin.in_use().unwrap();
    let corner = app.cache.namespace(ID).folder("models");
    let first_folder = corner.join(&first.model.shape.print);
    assert!(first_folder.is_dir());
    let hints = meaning(&plugin, &app);
    assert!(matches!(proof(&hints, &root), Some(Proof::Checked { .. })));

    second.store(true, Ordering::SeqCst);
    let lifetime = plugin.state.lifetime.lock().clone();
    plugin.state.look(&lifetime);
    let now = plugin.in_use().unwrap();
    assert_eq!(now.model.id, "words-b");
    assert!(!first.indexes.is_on());
    // Nothing proved for it yet: no index of it holds the root, which is
    // not read for it.
    assert_eq!(proof(&hints, &root), UNREAD);
    assert_eq!(ranked(&hints, "invoice", &root, 5), Some(Vec::new()));

    assert!(run(&app, std::slice::from_ref(&root)).whole);
    assert!(now.indexes.holds(&root));
    assert!(!first_folder.exists(), "the model before's folder stays");
    assert!(corner.join(&now.model.shape.print).is_dir());
    let best = ranked(&hints, "invoice", &root, 2).unwrap();
    assert!(best.contains(&"invoice.txt".to_owned()), "{best:?}");
    assert!(matches!(proof(&hints, &root), Some(Proof::Checked { .. })));
}

/// What the Index page's list of models says: the line's state and
/// whether Fetch is offered.
fn listed(app: &App) -> (serde_json::Value, bool) {
    let Outcome::Value(list) = app.dispatch(&Invocation::new(fetch::MODELS)).unwrap() else {
        panic!("the list answers a value");
    };
    let line = &list["records"][0];
    let offered = line["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|action| action["command"] == fetch::FETCH);
    (line["state"].clone(), offered)
}

/// With no model, the Index page says so and offers Fetch; fetched, the
/// model is in use at once, the fetch shown in Activity meanwhile (a task
/// a step, its title naming the server read), falling back said once, a
/// second fetch refused while one is under way, and the folders indexed
/// offered to be read now. Cancelled from Activity, nothing is used and
/// it says it was stopped.
#[test]
fn the_model_fetched_as_asked_is_used_at_once() {
    use skwir_platform::packs::{Fetched, Step};
    use std::sync::OnceLock;

    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    let there = Arc::new(AtomicBool::new(false));
    let found = Arc::clone(&there);
    let fetched = Arc::clone(&there);
    let cancel_it = Arc::new(AtomicBool::new(false));
    let cancels = Arc::clone(&cancel_it);
    let app_of: Arc<OnceLock<Weak<App>>> = Arc::default();
    let seen = Arc::clone(&app_of);
    let titles: Arc<Mutex<Vec<String>>> = Arc::default();
    let shown = Arc::clone(&titles);
    let again: Arc<Mutex<Option<String>>> = Arc::default();
    let refused = Arc::clone(&again);
    let plugin = Arc::new(
        SemanticPlugin::with_model(move || found.load(Ordering::SeqCst).then(|| words("words")))
            .fetching_with(move |_source, cancel, progress| {
                let app = seen.get().unwrap().upgrade().unwrap();
                let tell =
                    |step,
                     server: Option<&str>,
                     done,
                     fell_back: Option<skwir_core::words::Words>| {
                        progress(&Fetched {
                            step,
                            server: server.map(str::to_owned),
                            done,
                            total: 100,
                            fell_back,
                        });
                        shown
                            .lock()
                            .extend(app.tasks.running().iter().map(|t| t.title.say()));
                    };
                tell(Step::Offered, Some("copy.example"), 10, None);
                let asked = app.dispatch(&Invocation::new(fetch::FETCH));
                *refused.lock() = asked.err().map(|e| e.to_string());
                if cancels.load(Ordering::SeqCst) {
                    let id = app.tasks.running()[0].id;
                    assert!(app.tasks.cancel(id));
                    anyhow::ensure!(!cancel.is_cancelled(), "stopped");
                }
                let why = skwir_core::words::Words::as_written("no answer".to_owned());
                tell(
                    Step::Original,
                    Some("original.example"),
                    50,
                    Some(why.clone()),
                );
                tell(Step::Original, Some("original.example"), 90, Some(why));
                tell(Step::Making, None, 100, None);
                fetched.store(true, Ordering::SeqCst);
                Ok(())
            }),
    );
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    app_of.set(Arc::downgrade(&app)).unwrap();
    app.settings
        .set("plugins.semantic.enabled", toml::Value::Boolean(true));
    app.plugins
        .add(Arc::clone(&plugin) as Arc<dyn Plugin>, &app);
    until("why none is said", || plugin.why_none().is_some());
    let (state, offered) = listed(&app);
    assert_eq!(
        state,
        fetch::absent(skwir_platform::packs::Source::Offered).to_data()
    );
    assert!(offered);
    // The original chosen: what is said is what it reads, larger.
    app.settings.set(
        fetch::SOURCE,
        toml::Value::String(fetch::FROM_ORIGINAL.to_owned()),
    );
    let (original, _) = listed(&app);
    assert_eq!(
        original,
        fetch::absent(skwir_platform::packs::Source::Original).to_data()
    );
    assert_ne!(original, state);
    assert!(
        fetch::read_from(skwir_platform::packs::Source::Original).0
            > 10 * fetch::read_from(skwir_platform::packs::Source::Offered).0
    );
    app.settings.set(
        fetch::SOURCE,
        toml::Value::String(fetch::FROM_SKWIR.to_owned()),
    );

    // Cancelled from Activity: nothing used, said stopped.
    cancel_it.store(true, Ordering::SeqCst);
    let stopped = app.dispatch(&Invocation::new(fetch::FETCH)).unwrap_err();
    assert!(stopped.to_string().contains("stopped"), "{stopped}");
    assert!(plugin.in_use().is_none());
    assert!(app.tasks.running().is_empty());
    assert!(listed(&app).1, "Fetch offered again");
    titles.lock().clear();
    app.take_notifications();

    cancel_it.store(false, Ordering::SeqCst);
    app.dispatch(&Invocation::new(fetch::FETCH)).unwrap();
    assert!(
        again
            .lock()
            .as_deref()
            .is_some_and(|said| said.contains("being fetched already")),
        "{again:?}"
    );
    let titles = titles.lock().clone();
    assert_eq!(
        titles,
        [
            "Fetch the model of searches by meaning from copy.example",
            "Fetch the original of the model of searches by meaning from original.example",
            "Fetch the original of the model of searches by meaning from original.example",
            "Make the model of searches by meaning smaller",
        ],
        "one task at a time, named for its server"
    );
    assert!(app.tasks.running().is_empty());
    let in_use = plugin.in_use().expect("the model in use once fetched");
    assert_eq!(in_use.model.id, "words");
    assert!(app.harvest.ids().contains(&ID));
    let (state, offered) = listed(&app);
    assert!(!offered);
    assert_ne!(
        state,
        fetch::absent(skwir_platform::packs::Source::Offered).to_data()
    );
    let said: Vec<String> = app
        .take_notifications()
        .iter()
        .map(|n| n.text.say())
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said[0].contains("original is read from original.example"),
        "{said:?}"
    );
    assert!(said[1].starts_with("The model is in place"), "{said:?}");
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    let best = ranked(&meaning(&plugin, &app), "invoice", &root, 2).unwrap();
    assert!(best.contains(&"invoice.txt".to_owned()), "{best:?}");
}

/// A look for the model begun before a quick off and on, ending after
/// the plugin was turned off, never counts as this start's question:
/// on again, it is asked.
#[test]
fn a_look_ending_after_off_leaves_the_question_to_the_next_start() {
    let state = State::new(
        Finding::Given(Box::new(|| None)),
        Arc::new(|_, _, _| anyhow::bail!("nothing to fetch here")),
    );
    let lifetime = state.lifetime.lock().clone();
    // Off, while the look is under way.
    state.stop();
    assert!(!state.asks(&lifetime, true));
    // On again: this start asks, once.
    let lifetime = CancelToken::new();
    *state.lifetime.lock() = lifetime.clone();
    assert!(state.asks(&lifetime, true));
    assert!(!state.asks(&lifetime, true));
}

/// The segments of every index under `dir`, the newest last.
fn segments(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|ext| ext == "vec") {
                found.push(path);
            }
        }
    }
    found.sort_by_key(|path| {
        path.file_stem()
            .and_then(|stem| stem.to_str())
            .and_then(|stem| stem.parse::<u64>().ok())
    });
    found
}

/// A segment lost from under an index, its list still naming it (removed,
/// or cut short): a search tries the index again from disk once, then
/// ranks nothing and says the root is not read, which the next run builds
/// again; never an answer without the rows it lost under the harvest's
/// proof.
#[test]
fn a_segment_lost_from_disk_is_never_answered_for() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    let hints = meaning(&plugin, &app);
    let models = app.cache.namespace(ID).folder("models");
    let lose: [&dyn Fn(&Path); 2] = [
        &|segment| std::fs::remove_file(segment).unwrap(),
        &|segment| {
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(segment)
                .unwrap();
            let len = file.metadata().unwrap().len();
            file.set_len(len / 2).unwrap();
        },
    ];
    for lose in lose {
        assert!(run(&app, std::slice::from_ref(&root)).whole);
        let best = ranked(&hints, "invoice", &root, 2).unwrap();
        assert!(best.contains(&"invoice.txt".to_owned()), "{best:?}");
        assert!(matches!(proof(&hints, &root), Some(Proof::Checked { .. })));
        lose(&segments(&models).pop().unwrap());
        assert_eq!(ranked(&hints, "invoice", &root, 2), Some(Vec::new()));
        assert_eq!(proof(&hints, &root), UNREAD);
    }
    // Built again by the next run.
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    let again = ranked(&hints, "invoice", &root, 2).unwrap();
    assert!(again.contains(&"invoice.txt".to_owned()), "{again:?}");
}

/// Answers `keys::TEXT` of every file from its bytes, counting its reads.
struct Bytes(Arc<AtomicUsize>);

impl skwir_core::fields::FieldProvider for Bytes {
    fn id(&self) -> &'static str {
        "bytes"
    }
    fn keys(&self) -> &'static [&'static str] {
        &[skwir_core::entry::keys::TEXT]
    }
    fn accepts(&self, _: &str, _: &OsStr) -> bool {
        true
    }
    fn read(
        &self,
        _: &str,
        path: &Path,
        _: &CancelToken,
    ) -> anyhow::Result<Option<skwir_core::Value>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(skwir_core::fields::text_of([std::fs::read_to_string(
            path,
        )?]))
    }
}

/// A stand-in for the index of contents beside it (fulltext's): the
/// files it holds, by path, following renames as fulltext does.
#[derive(Default)]
struct Content {
    held: Mutex<std::collections::BTreeSet<PathBuf>>,
}

impl Indexer for Content {
    fn id(&self) -> &'static str {
        "content"
    }
    fn keys(&self) -> &'static [&'static str] {
        &[skwir_core::entry::keys::TEXT]
    }
    fn wants(&self, _: &OsStr, _: u64) -> bool {
        true
    }
    fn index(&self, _: &Path, batch: &[Harvested], _: &CancelToken) -> anyhow::Result<()> {
        self.held
            .lock()
            .extend(batch.iter().map(|file| file.path.clone()));
        Ok(())
    }
    fn forget(&self, _: &Path, paths: &[PathBuf]) {
        let mut held = self.held.lock();
        for path in paths {
            held.retain(|kept| !kept.starts_with(path));
        }
    }
    fn rename(&self, _: &Path, from: &Path, to: &Path) {
        let mut held = self.held.lock();
        let moved: Vec<PathBuf> = held
            .iter()
            .filter(|kept| kept.starts_with(from))
            .cloned()
            .collect();
        for old in moved {
            held.remove(&old);
            held.insert(to.join(old.strip_prefix(from).unwrap()));
        }
    }
    fn follows_renames(&self) -> bool {
        true
    }
}

/// The stand-in index of contents beside the plugin's, and how many
/// files were read for it.
fn with_content(app: &App) -> (Arc<Content>, Arc<AtomicUsize>) {
    let reads = Arc::new(AtomicUsize::new(0));
    app.fields
        .register("content", Arc::new(Bytes(Arc::clone(&reads))));
    let content = Arc::new(Content::default());
    app.harvest
        .register("content", Arc::clone(&content) as Arc<dyn Indexer>);
    (content, reads)
}

/// How the stand-in model fails a name holding "poison".
#[derive(Clone, Copy, Debug)]
enum Poison {
    /// An error making its vector.
    Fails,
    /// A vector not made of numbers.
    NotNumbers,
    /// Its rows, read from the model's file, could not be read.
    ModelUnread,
}

struct Poisoned(Poison);

impl Embed for Poisoned {
    fn embed(&self, text: &str) -> anyhow::Result<Option<Vec<f32>>> {
        if !text.contains("poison") {
            return stand_in().embed(text);
        }
        match self.0 {
            Poison::Fails => anyhow::bail!("a name the model chokes on"),
            Poison::NotNumbers => Ok(Some(vec![f32::NAN; 64])),
            Poison::ModelUnread => Err(anyhow::Error::new(crate::model::Unread(
                std::io::Error::other("a read of the model's rows that failed").into(),
            ))),
        }
    }
}

/// A name the model fails on (an error, a vector not made of numbers) is
/// left out alone: the batch it came in is kept by every index, the root
/// proved read, the others found by meaning. A model whose file cannot be
/// read fails as a model: said on the Index page, none in use.
#[test]
fn a_name_the_model_fails_on_is_left_out_alone() {
    for poison in [Poison::Fails, Poison::NotNumbers, Poison::ModelUnread] {
        let tmp = base();
        let root = tmp.path().join("Documents");
        for rel in ["a/invoice.txt", "a/poison.txt", "b/notes.md"] {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        let plugin = Arc::new(SemanticPlugin::with_model(move || {
            Some(Model::with(
                "poisoned".to_owned(),
                Shape::of("poisoned", 64),
                None,
                move || Ok(Arc::new(Poisoned(poison)) as Arc<dyn Embed>),
            ))
        }));
        let app = app_with(tmp.path(), &plugin);
        let (content, _) = with_content(&app);
        let summary = run(&app, std::slice::from_ref(&root));
        if let Poison::ModelUnread = poison {
            assert!(plugin.in_use().is_none(), "{poison:?}");
            assert!(plugin.why_none().is_some(), "{poison:?}");
            continue;
        }
        assert!(summary.whole, "{poison:?}: {summary:?}");
        let status = app.harvest.status(&root);
        assert!(
            matches!(status.proof, Proof::Checked { .. }),
            "{poison:?}: {status:?}"
        );
        assert_eq!(content.held.lock().len(), 3, "{poison:?}");
        let mut found = ranked(&meaning(&plugin, &app), "invoice notes", &root, 10).unwrap();
        found.sort();
        assert_eq!(found, ["invoice.txt", "notes.md"], "{poison:?}");
        assert!(plugin.why_none().is_none(), "{poison:?}");
    }
}

/// Files a plan renamed or moved, a folder and what it holds among them,
/// are followed rather than read again: the index of contents beside,
/// which follows renames too, keeps them without a read, and the index of
/// meaning finds them by their new names, as soon as it is told and after
/// the next run, never at their old.
#[test]
fn renames_are_followed_without_reading_a_file_again() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    let (content, reads) = with_content(&app);
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    let read = reads.load(Ordering::SeqCst);
    assert_eq!(read, 7);
    let (invoice, bill) = (root.join("notes/invoice.txt"), root.join("notes/bill.txt"));
    let (holidays, moved) = (root.join("Vacances"), root.join("Cuisine/Vacances “été”"));
    std::fs::rename(&invoice, &bill).unwrap();
    std::fs::rename(&holidays, &moved).unwrap();
    app.harvest.observe(&[
        skwir_core::op::Change::Rename {
            from: invoice,
            to: bill.clone(),
        },
        skwir_core::op::Change::Move {
            from: holidays,
            to: moved.clone(),
        },
    ]);
    let hints = meaning(&plugin, &app);
    let best = |about: &str, limit: usize| -> Vec<PathBuf> {
        hints
            .scored(MEANING, about, &root, limit, &CancelToken::new())
            .unwrap()
            .into_iter()
            .map(|(path, _)| path)
            .collect()
    };
    for when in ["as told", "after a run"] {
        assert_eq!(best("bill", 1), std::slice::from_ref(&bill), "{when}");
        assert_eq!(
            best("beach holidays", 1),
            [moved.join("plage “été”.jpg")],
            "{when}"
        );
        let all = best("invoice", 20);
        assert_eq!(all.len(), 7, "{when}: {all:?}");
        assert!(all.iter().all(|path| path.exists()), "{when}: {all:?}");
        if when == "as told" {
            assert!(run(&app, std::slice::from_ref(&root)).whole);
            assert_eq!(
                reads.load(Ordering::SeqCst),
                read,
                "files renamed were read again"
            );
            assert!(content.held.lock().contains(&bill));
        }
    }
    let status = app.harvest.status(&root);
    assert!(matches!(status.proof, Proof::Checked { .. }), "{status:?}");
}

/// Asked in a folder the harvest left out of a folder indexed (a private
/// one, ADR-044), the index of meaning says why it covers nothing there,
/// never that it is outside the folders indexed.
#[test]
fn a_folder_left_out_says_why_it_is_not_covered() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    let private = root.join("Privé “x”");
    std::fs::create_dir_all(private.join("deeper")).unwrap();
    std::fs::write(private.join("deeper/journal.txt"), b"x").unwrap();
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    let summary = run_keeping(
        &app,
        std::slice::from_ref(&root),
        &Always,
        Privacy::folders([private.clone()]),
    );
    assert!(summary.whole, "{summary:?}");
    let hints = meaning(&plugin, &app);
    assert!(matches!(proof(&hints, &root), Some(Proof::Checked { .. })));
    let left_out = Some(Proof::NotCovered(skwir_core::coverage::Why::Private));
    assert_eq!(proof(&hints, &private), left_out);
    assert_eq!(proof(&hints, &private.join("deeper")), left_out);
}

/// The names of what `key` ranks near `value` under `root`.
fn near(hints: &Meaning, key: &str, value: &Path, root: &Path, limit: usize) -> Vec<String> {
    hints
        .scored(
            key,
            &value.to_string_lossy(),
            root,
            limit,
            &CancelToken::new(),
        )
        .unwrap()
        .into_iter()
        .map(|(path, _)| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

/// A file whose name says nothing of what its text says, and another
/// saying it in the other language, in folders of their own.
fn texts(root: &Path) {
    for (rel, text) in [
        (
            "misc/x1.txt",
            "Le montant de la facture. La facture est due.",
        ),
        ("other/y2.txt", "Invoice due. Please pay the invoice."),
    ] {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

/// Turned on, each file's text is cut into passages, each kept as a
/// vector: a search by meaning finds a file by what its text says, its
/// name saying nothing of it, and rests on both indexes (not read until
/// the passages caught up). Another length read is another index, every
/// text handed to it again; turned off, the passages are neither fed nor
/// asked.
#[test]
fn texts_are_found_by_what_they_say_while_turned_on() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    texts(&root);
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    // The texts' reader, and an index of contents beside, which had them
    // read before the passages were turned on: their texts are the field's,
    // read once.
    let _content = with_content(&app);
    let hints = meaning(&plugin, &app);
    indexed(&app, std::slice::from_ref(&root));
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    let names_only = ranked(&hints, "invoice", &root, 3).unwrap();
    assert!(!names_only.contains(&"x1.txt".to_owned()), "{names_only:?}");
    assert!(!app.harvest.ids().contains(&CONTENTS_ID));

    plugin.state.set_contents(Some(64));
    assert!(app.harvest.ids().contains(&CONTENTS_ID));
    assert_eq!(proof(&hints, &root), UNREAD);
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    let with_texts = ranked(&hints, "invoice", &root, 3).unwrap();
    assert!(
        with_texts.contains(&"x1.txt".to_owned()) && with_texts.contains(&"y2.txt".to_owned()),
        "{with_texts:?}"
    );
    assert!(
        matches!(proof(&hints, &root), Some(Proof::Checked { .. })),
        "{:?}",
        proof(&hints, &root)
    );
    let passages = plugin.in_use().unwrap().passages().unwrap();
    assert_eq!(passages.kib, 64);
    assert!(passages.indexes.holds(&root));

    // Another length: another index, caught up by reading every text again.
    plugin.state.set_contents(Some(16));
    assert_eq!(plugin.in_use().unwrap().passages().unwrap().kib, 16);
    assert_eq!(proof(&hints, &root), UNREAD);
    assert!(
        !plugin
            .in_use()
            .unwrap()
            .passages()
            .unwrap()
            .indexes
            .holds(&root)
    );
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    assert!(
        plugin
            .in_use()
            .unwrap()
            .passages()
            .unwrap()
            .indexes
            .holds(&root)
    );
    let again = ranked(&hints, "invoice", &root, 3).unwrap();
    assert!(again.contains(&"x1.txt".to_owned()), "{again:?}");

    // Off: no longer fed nor asked; the names still answer.
    plugin.state.set_contents(None);
    assert!(!app.harvest.ids().contains(&CONTENTS_ID));
    assert!(plugin.in_use().unwrap().passages().is_none());
    let names_again = ranked(&hints, "invoice", &root, 3).unwrap();
    assert!(
        !names_again.contains(&"x1.txt".to_owned()),
        "{names_again:?}"
    );
    assert!(matches!(proof(&hints, &root), Some(Proof::Checked { .. })));
}

/// `like:` ranks the files nearest a file in meaning, never the file
/// itself: by its name (made as its row was, below the folder indexed),
/// and, while texts are kept, by its passages, so a file is found like
/// another whose text says the same in the other language, their names
/// and folders saying nothing alike.
#[test]
fn like_finds_what_is_near_a_file_and_never_the_file() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    texts(&root);
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    let _content = with_content(&app);
    let hints = meaning(&plugin, &app);
    indexed(&app, std::slice::from_ref(&root));
    assert!(run(&app, std::slice::from_ref(&root)).whole);

    // By names alone (every file of `tree` holds the same text).
    let bill = root.join("Factures/2024/facture eau mars.pdf");
    let by_name = near(&hints, LIKE, &bill, &root, 3);
    assert!(by_name.contains(&"invoice.txt".to_owned()), "{by_name:?}");
    assert!(
        !by_name.contains(&"facture eau mars.pdf".to_owned()),
        "{by_name:?}"
    );
    assert_eq!(by_name.len(), 3);

    plugin.state.set_contents(Some(64));
    assert!(run(&app, std::slice::from_ref(&root)).whole);

    let x1 = root.join("misc/x1.txt");
    let by_text = near(&hints, LIKE, &x1, &root, 3);
    assert_eq!(
        by_text.first().map(String::as_str),
        Some("y2.txt"),
        "{by_text:?}"
    );
    assert!(!by_text.contains(&"x1.txt".to_owned()), "{by_text:?}");
    // Only `about:` and `like:` are answered.
    assert_eq!(
        hints.scored("other", "x", &root, 3, &CancelToken::new()),
        None
    );
}

/// Find Similar › By Meaning is the plugin's, in the submenu core owns
/// that the query plugin's items fill too: there while it is on, gone
/// with it (the user's choice, 2026-12-09), and back once on again.
#[test]
fn by_meaning_is_offered_only_while_on() {
    let tmp = base();
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    let by_meaning = |app: &App| {
        app.registry
            .menus
            .all()
            .into_iter()
            .filter(|item| {
                &*item.command.name == "query.similar"
                    && item.command.args == serde_json::json!({ "by": "meaning" })
            })
            .map(|item| {
                assert_eq!(item.menu, "context");
                assert_eq!(
                    item.submenu.as_ref().map(|submenu| &*submenu.id),
                    Some("find_similar")
                );
                item.when.clone()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(by_meaning(&app), [Some("single !place".to_owned())]);
    app.plugins.set_enabled(ID, false, &app);
    assert!(by_meaning(&app).is_empty());
    app.plugins.set_enabled(ID, true, &app);
    assert_eq!(by_meaning(&app).len(), 1);
}

/// What a search by meaning rests on, names and passages asked together,
/// proves what both prove: the weaker proof of each kind of fact; of two
/// alike, the one that speaks of the older moment (checked or as of
/// earlier, live for less time); and the holes of both, whichever is
/// weaker.
#[test]
fn two_indexes_prove_what_both_prove() {
    use skwir_core::coverage::Hole;
    let t = |s: u64| std::time::UNIX_EPOCH + Duration::from_secs(s);
    let hole = |path: &str| Hole {
        path: PathBuf::from(path),
        why: Why::Denied,
    };
    let of = |proof: Proof, holes: Vec<Hole>| Coverage {
        names: proof,
        attrs: proof,
        holes,
    };
    // Alike: the older moment, whichever index says it.
    for (a, b, want) in [
        (
            Proof::Checked { at: t(200) },
            Proof::Checked { at: t(100) },
            Proof::Checked { at: t(100) },
        ),
        (
            Proof::AsOf { at: Some(t(100)) },
            Proof::AsOf { at: Some(t(200)) },
            Proof::AsOf { at: Some(t(100)) },
        ),
        (
            Proof::AsOf { at: Some(t(100)) },
            Proof::AsOf { at: None },
            Proof::AsOf { at: None },
        ),
        (
            Proof::Live { since: t(100) },
            Proof::Live { since: t(200) },
            Proof::Live { since: t(200) },
        ),
    ] {
        for (a, b) in [(a, b), (b, a)] {
            let both = weaker(of(a, vec![hole("/r/a")]), of(b, vec![hole("/r/b")]));
            assert_eq!(both.names, want, "{a:?} and {b:?}");
            assert_eq!(both.attrs, want, "{a:?} and {b:?}");
            assert_eq!(both.holes.len(), 2, "{both:?}");
        }
    }
    // Apart: the weaker kind, as of the older moment either speaks of
    // (what was checked at 100 is known as of then), with the stronger's
    // holes too, each once; a live index speaks of no older moment.
    let both = weaker(
        of(
            Proof::Checked { at: t(100) },
            vec![hole("/r/a"), hole("/r/b")],
        ),
        of(Proof::AsOf { at: Some(t(300)) }, vec![hole("/r/b")]),
    );
    assert_eq!(both.names, Proof::AsOf { at: Some(t(100)) });
    assert_eq!(both.holes, [hole("/r/a"), hole("/r/b")]);
    let both = weaker(
        of(Proof::Live { since: t(100) }, Vec::new()),
        of(Proof::Checked { at: t(300) }, Vec::new()),
    );
    assert_eq!(both.names, Proof::Checked { at: t(300) });
    // Names checked, sizes and times only as of: each kind its weaker.
    let mixed = Coverage {
        names: Proof::Checked { at: t(200) },
        attrs: Proof::AsOf { at: Some(t(50)) },
        holes: Vec::new(),
    };
    let both = weaker(mixed, of(Proof::Checked { at: t(100) }, Vec::new()));
    assert_eq!(both.names, Proof::Checked { at: t(100) });
    assert_eq!(both.attrs, Proof::AsOf { at: Some(t(50)) });
    // Nothing covered: why, and no hole.
    let none = weaker(
        of(Proof::Checked { at: t(100) }, vec![hole("/r/a")]),
        Coverage::not_covered(Why::Unread),
    );
    assert_eq!(none, Coverage::not_covered(Why::Unread));
}

/// A text emptied is handed to the passages' index again, which lets go
/// of what it said: an empty file is wanted as any text is (the harvest
/// tells an indexer only of a file gone, and the names' index keeps
/// wanting this one), so a search by meaning never finds a file by a text
/// it no longer holds.
#[test]
fn a_text_emptied_is_no_longer_found_by_what_it_said() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    texts(&root);
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    let _content = with_content(&app);
    let hints = meaning(&plugin, &app);
    indexed(&app, std::slice::from_ref(&root));
    plugin.state.set_contents(Some(64));
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    let x1 = Path::new("misc/x1.txt");
    let kept = || {
        let passages = plugin.in_use().unwrap().passages().unwrap();
        let index = passages.indexes.existing(&root).unwrap();
        index.read().rows_of(x1).unwrap().len()
    };
    assert!(kept() > 0);
    let before = ranked(&hints, "invoice", &root, 3).unwrap();
    assert!(before.contains(&"x1.txt".to_owned()), "{before:?}");

    std::fs::write(root.join(x1), b"").unwrap();
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    assert_eq!(kept(), 0, "the passages of a text emptied are kept");
    let after = ranked(&hints, "invoice", &root, 3).unwrap();
    assert!(!after.contains(&"x1.txt".to_owned()), "{after:?}");
    assert!(after.contains(&"y2.txt".to_owned()), "{after:?}");
}

/// A plan moving a file onto another's name trashes what was there first
/// (a Replace, `op::clash`): told so, in that order, what the passages
/// kept of the text replaced goes, even where the file in its place holds
/// none, as told and after a run (a move from where nothing is held
/// changes nothing, `Store::move_rows`, so that one told again never
/// undoes what another Skwir read there since).
#[test]
fn a_file_put_in_place_of_a_text_leaves_nothing_of_that_text() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    texts(&root);
    let quiet = root.join("notes/dots.txt");
    std::fs::write(&quiet, "… — …").unwrap();
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    let _content = with_content(&app);
    let hints = meaning(&plugin, &app);
    indexed(&app, std::slice::from_ref(&root));
    plugin.state.set_contents(Some(64));
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    let kept = |rel: &str| {
        let passages = plugin.in_use().unwrap().passages().unwrap();
        let index = passages.indexes.existing(&root).unwrap();
        index.read().rows_of(Path::new(rel)).unwrap().len()
    };
    assert!(kept("misc/x1.txt") > 0);
    assert_eq!(kept("notes/dots.txt"), 0);

    // Replace: what was there to the trash, then the file in its place.
    let x1 = root.join("misc/x1.txt");
    let trash = tmp.path().join("trash");
    std::fs::create_dir_all(&trash).unwrap();
    std::fs::rename(&x1, trash.join("x1.txt")).unwrap();
    std::fs::rename(&quiet, &x1).unwrap();
    app.harvest.observe(&[
        skwir_core::op::Change::Trash { path: x1.clone() },
        skwir_core::op::Change::Move {
            from: quiet,
            to: x1.clone(),
        },
    ]);
    for when in ["as told", "after a run"] {
        let found = ranked(&hints, "invoice", &root, 3).unwrap();
        assert!(!found.contains(&"x1.txt".to_owned()), "{when}: {found:?}");
        assert_eq!(kept("misc/x1.txt"), 0, "{when}");
        if when == "as told" {
            assert!(run(&app, std::slice::from_ref(&root)).whole);
        }
    }
}

/// The model is read from the pack found, again after a while unused:
/// another pack put in its place since (a package updated, its manifest
/// another) is refused, never read as the one whose vectors the indexes
/// keep. With the real pack where the tests keep it, else skipped.
#[test]
fn a_pack_other_than_the_one_found_is_never_read() {
    let folder = std::env::home_dir()
        .unwrap()
        .join(".cache/skwir-tests/models");
    let Some(found) =
        skwir_platform::packs::find_in(std::slice::from_ref(&folder), None, crate::pack::OFFERED)
    else {
        eprintln!("skipped: no pack in {}", folder.display());
        return;
    };
    let model = Arc::new(Model::of_pack(&found).unwrap());
    let read = model.embedder().unwrap();
    assert!(read.embed("facture").unwrap().is_some());
    // As found before another was put in its place.
    let mut manifest = found.manifest.clone();
    manifest.files[0].sha256 = "0".repeat(64);
    let before = skwir_platform::packs::Pack {
        manifest,
        ..found.clone()
    };
    let model = Arc::new(Model::of_pack(&before).unwrap());
    assert_ne!(model.shape, Model::of_pack(&found).unwrap().shape);
    let error = model
        .embedder()
        .err()
        .expect("another pack read as the one found");
    assert!(
        format!("{error:#}").contains("no longer holds the model"),
        "{error:#}"
    );
}

/// A model that cannot be read says why on the Index page link by link,
/// each in the reader's language (the pseudo-language here), never its
/// English flattened into one text.
#[test]
fn a_model_that_cannot_be_read_says_why_link_by_link() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    let plugin = Arc::new(SemanticPlugin::with_model(|| {
        Some(Model::with(
            "unread".to_owned(),
            Shape::of("unread", 64),
            None,
            || {
                Err(
                    anyhow::Error::new(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
                        .context("opening model.safetensors"),
                )
            },
        ))
    }));
    let app = app_with(tmp.path(), &plugin);
    run(&app, std::slice::from_ref(&root));
    assert!(plugin.in_use().is_none());
    let why = plugin.why_none().expect("why the model is not used");
    let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied).to_string();
    assert_eq!(
        why.english(),
        format!("The model could not be read: opening model.safetensors: {denied}")
    );
    let pseudo = why.say_in(&[skwir_core::words::PSEUDO.to_owned()]);
    assert!(pseudo.contains("opening model.safetensors"), "{pseudo}");
    assert!(
        !pseudo.contains(&denied),
        "the system's error said in English: {pseudo}"
    );
}

/// The indexes past their room say so beside the room's setting once a
/// run finds them full, and no longer once room is made (the room set
/// larger), whatever the Index page says of every index.
#[test]
fn a_full_index_says_so_beside_its_room() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    // Two batches' files: the room is asked before each.
    for i in 0..skwir_core::harvest::BATCH_FILES + 20 {
        let path = root.join(format!("d{}/facture {i}.txt", i % 5));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    let warning = || {
        app.settings
            .spec(ROOM_MB)
            .map(|spec| spec.warning.english())
            .unwrap_or_default()
    };
    assert!(app.scheduler.wait_idle_here(Duration::from_secs(10)));
    assert_eq!(warning(), "", "full before any run");

    // Less room than one batch takes.
    plugin.state.set_room(1);
    run(&app, std::slice::from_ref(&root));
    assert!(warning().starts_with("Full:"), "{}", warning());

    // Room made: the setting's room, larger than what they hold.
    plugin.on_settings_changed(&app, &[ROOM_MB.to_owned()]);
    until("the warning taken back", || warning().is_empty());
}

/// Turning the index of texts off makes the room it took: the warning
/// beside the room goes at once, though no run reads anything.
#[test]
fn turning_texts_off_takes_the_room_s_warning_back() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    texts(&root);
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    let _content = with_content(&app);
    indexed(&app, std::slice::from_ref(&root));
    plugin.state.set_contents(Some(64));
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    let warning = || {
        app.settings
            .spec(ROOM_MB)
            .map(|spec| spec.warning.english())
            .unwrap_or_default()
    };
    let in_use = plugin.in_use().unwrap();
    let names = in_use.indexes.bytes();
    let passages = in_use.passages().unwrap().indexes.bytes();
    assert!(names > 0 && passages > 0);
    // Room for the names, not for the texts beside.
    plugin.state.set_room(names + passages / 2);
    plugin.state.say_room();
    assert!(warning().starts_with("Full:"), "{}", warning());

    plugin.state.set_contents(None);
    until("the warning taken back", || warning().is_empty());
}

/// A run begun before the model was let go of asks the indexers it began
/// with: what they hold says nothing of the room of the model in use, nor
/// of none.
#[test]
fn an_indexer_of_a_model_let_go_of_says_nothing_of_the_room() {
    let tmp = base();
    let root = tmp.path().join("Documents");
    tree(&root);
    let plugin = Arc::new(SemanticPlugin::with_model(|| Some(words("words"))));
    let app = app_with(tmp.path(), &plugin);
    indexed(&app, std::slice::from_ref(&root));
    assert!(run(&app, std::slice::from_ref(&root)).whole);
    let warning = || {
        app.settings
            .spec(ROOM_MB)
            .map(|spec| spec.warning.english())
            .unwrap_or_default()
    };
    let before = plugin.in_use().unwrap();
    assert!(before.indexes.bytes() > 0);
    let old = Feeder::names(&before, Arc::downgrade(&plugin.state));
    // Let go of, as a removal does; no room left to any index.
    plugin.state.in_use.write().take();
    before.stop();
    plugin.state.set_room(1);
    plugin.state.say_room();
    assert_eq!(warning(), "");
    assert_eq!(old.room_left(), 0, "it is full itself");
    assert_eq!(warning(), "", "said of no model in use");
}

/// Writes a pack of the offered id in `folder`, whole as a pack is found
/// (its manifest, its files at their sizes), though no model: never read
/// here.
fn put_offered(folder: &Path) {
    let id = crate::pack::OFFERED;
    let dir = folder.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let text = b"synthetic";
    for name in ["tokenizer.json", "model.safetensors"] {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let size = text.len();
    let hash = "0".repeat(64);
    std::fs::write(
        dir.join(skwir_platform::packs::MANIFEST),
        format!(
            r#"id = "{id}"
title = "A synthetic model"
task = "text-embedding"
format = "static"
dimension = 4
licence = "MIT"
source = "https://example.org/a-synthetic-model"
layout = 1

[static]
tokenizer = "tokenizer.json"
matrix = "model.safetensors"
tensor = "embeddings"

[[files]]
path = "tokenizer.json"
size = {size}
sha256 = "{hash}"

[[files]]
path = "model.safetensors"
size = {size}
sha256 = "{hash}"
"#
        ),
    )
    .unwrap();
}

/// The model's line on the AI page, as the dialog lists it.
fn line(app: &App) -> serde_json::Value {
    let Ok(Outcome::Value(answer)) = app.dispatch(&Invocation::new(fetch::PACKS)) else {
        panic!("{} answers a value", fetch::PACKS);
    };
    answer["records"][0].clone()
}

/// What a line says, in English.
fn said(value: &serde_json::Value) -> String {
    serde_json::from_value::<skwir_core::words::Words>(value.clone())
        .unwrap()
        .english()
}

/// The AI page lists the model the plugin found on a line of its own,
/// by its pack's id (so the window lists it nowhere else): its name,
/// what it does, what it takes and whose folder it is in; one the system
/// put there is not the user's to remove.
#[test]
fn the_ai_page_says_where_the_model_found_is() {
    let tmp = base();
    let (own, system) = (tmp.path().join("own"), tmp.path().join("system"));
    put_offered(&system);
    let plugin = Arc::new(SemanticPlugin::with_packs(vec![own, system]));
    let app = app_with(tmp.path(), &plugin);
    let spec = app
        .settings
        .spec(fetch::PACKS)
        .expect("its line is declared");
    assert_eq!(spec.page, skwir_core::settings::page::AI);
    let line = line(&app);
    assert_eq!(line["id"], crate::pack::OFFERED);
    assert_eq!(said(&line["name"]), "A synthetic model");
    assert_eq!(line["place"], "system");
    let size = skwir_core::fs::size_words(18).english();
    assert_eq!(
        said(&line["state"]),
        format!("Reads what texts mean · {size} · installed for every user of this computer")
    );
    assert_eq!(line["fixed"], true);
}

/// Removing the model from the user's folder lets go of it first (its
/// indexes stopped, nothing handed them by the harvest), then removes
/// it: its line offers Fetch again, and no Remove. One the system put
/// there is not removed, and stays in use.
#[test]
fn removing_the_model_lets_go_of_it_and_offers_fetch_again() {
    let tmp = base();
    let (own, system) = (tmp.path().join("own"), tmp.path().join("system"));
    put_offered(&own);
    let plugin = Arc::new(SemanticPlugin::with_packs(vec![
        own.clone(),
        system.clone(),
    ]));
    let app = app_with(tmp.path(), &plugin);
    let id = crate::pack::OFFERED;
    let in_use = plugin.in_use().unwrap();
    assert!(in_use.indexes.is_on());
    assert!(app.harvest.ids().contains(&ID));
    let before = line(&app);
    assert_eq!(before["place"], "own");
    assert_eq!(before["fixed"], false, "Remove is offered");
    // It asks first, saying what it does.
    let size = skwir_core::fs::size_words(18).english();
    assert_eq!(
        said(&before["asks"]),
        format!(
            "Removing “A synthetic model” frees {size} in your data folder: searches by meaning find nothing until it is fetched again."
        )
    );
    let at = app
        .settings
        .spec(fetch::PACKS)
        .and_then(|spec| spec.constraints.record_source)
        .unwrap();
    assert_eq!(at.remove, fetch::REMOVE);

    // As an agent or a script asks it, off the window's thread.
    let remove = Invocation::with_args(fetch::REMOVE, &serde_json::json!({ "id": id }));
    app.dispatch(&remove).unwrap();
    assert!(!own.join(id).exists());
    assert!(plugin.in_use().is_none());
    assert!(!in_use.indexes.is_on(), "its indexes let go of");
    assert!(!app.harvest.ids().contains(&ID), "nothing handed to them");
    let after = line(&app);
    assert_eq!(after["fixed"], true);
    assert_eq!(after["actions"][0]["command"], fetch::FETCH);
    assert!(after.get("place").is_none());
    // Removed: nothing to remove again.
    assert!(app.dispatch(&remove).is_err());

    // The system's: refused, kept, still in use.
    put_offered(&system);
    plugin.on_looked_at(&app);
    until("the system's model in use", || plugin.in_use().is_some());
    until("its line says it", || line(&app)["place"] == "system");
    let refused = app.dispatch(&remove).unwrap_err();
    assert_eq!(
        skwir_core::words::Words::of_error(refused).english(),
        "this model was installed by the system or a package, not by you"
    );
    assert!(
        system
            .join(id)
            .join(skwir_platform::packs::MANIFEST)
            .is_file()
    );
    assert!(plugin.in_use().is_some());
}

/// While the model is being removed, a look (a window come to the front)
/// adopts nothing and a fetch asked is refused as the removal's, never
/// begun; nor is Fetch offered meanwhile. Once removed, nothing is in use
/// and its line offers Fetch.
#[test]
fn nothing_is_adopted_nor_fetched_while_the_model_is_removed() {
    let tmp = base();
    let (own, system) = (tmp.path().join("own"), tmp.path().join("system"));
    put_offered(&own);
    let fetched = Arc::new(AtomicBool::new(false));
    let told = Arc::clone(&fetched);
    let plugin = Arc::new(
        SemanticPlugin::with_packs(vec![own.clone(), system]).fetching_with(move |_, _, _| {
            told.store(true, Ordering::SeqCst);
            Ok(())
        }),
    );
    let app = app_with(tmp.path(), &plugin);
    let looked = Arc::new(AtomicBool::new(false));
    let said: Arc<Mutex<Option<String>>> = Arc::default();
    let listed: Arc<Mutex<Option<serde_json::Value>>> = Arc::default();
    {
        let state = Arc::clone(&plugin.state);
        let weak = app.weak();
        let (looked, said, listed) = (Arc::clone(&looked), Arc::clone(&said), Arc::clone(&listed));
        *plugin.state.between.lock() = Some(Box::new(move || {
            let app = weak.upgrade().unwrap();
            // A fetch asked meanwhile, as an agent asks it.
            *said.lock() = Some(match state.fetch_asked(&app) {
                Ok(_) => "begun".to_owned(),
                Err(error) => skwir_core::words::Words::of_error(error).english(),
            });
            *listed.lock() = Some(state.list(&app));
            // A window come to the front meanwhile, looking on a worker:
            // given the time to end where nothing holds it.
            let (state, looked) = (Arc::clone(&state), Arc::clone(&looked));
            let lifetime = state.lifetime.lock().clone();
            let looking = Arc::clone(&looked);
            std::thread::spawn(move || {
                state.look(&lifetime);
                looking.store(true, Ordering::SeqCst);
            });
            let deadline = Instant::now() + Duration::from_secs(1);
            while !looked.load(Ordering::SeqCst) && Instant::now() < deadline {
                std::thread::park_timeout(Duration::from_millis(5));
            }
        }));
    }
    let remove = Invocation::with_args(
        fetch::REMOVE,
        &serde_json::json!({ "id": crate::pack::OFFERED }),
    );
    app.dispatch(&remove).unwrap();
    until("the look ended", || looked.load(Ordering::SeqCst));
    assert_eq!(
        said.lock().as_deref(),
        Some(
            "The model of searches by meaning is being removed: fetch it once its removal has ended"
        )
    );
    assert!(!fetched.load(Ordering::SeqCst), "no fetch begun");
    let during = listed.lock().clone().unwrap();
    assert_eq!(during["records"][0]["actions"], serde_json::json!([]));
    assert!(!own.join(crate::pack::OFFERED).exists());
    assert!(plugin.in_use().is_none(), "the pack removed is not in use");
    assert_eq!(line(&app)["actions"][0]["command"], fetch::FETCH);
}
