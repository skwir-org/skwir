//! Preference transactions use synthetic settings and isolated files.

// Tests run from a console: no console window to keep away.
#![allow(clippy::disallowed_methods)]
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

use skwir_core::{
    App,
    app::AppConfig,
    command::{Invocation, Outcome},
    plugin::Plugin,
    settings::{SaveBusy, SaveState, SaveTurn, SettingSpec, Settings},
    words::Words,
};

struct Preferences(AtomicUsize);
impl Plugin for Preferences {
    fn id(&self) -> &'static str {
        "sample"
    }
    fn title(&self) -> skwir_core::words::Words {
        Words::as_written("Sample")
    }
    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Tools)
    }
    fn register(&self, app: &App) {
        for spec in [
            SettingSpec::choice(
                "sample.engine",
                Words::as_written("Engine"),
                "engine",
                "first",
                &[("first", "First"), ("second", "Second")],
            ),
            SettingSpec::integer(
                "sample.budget",
                Words::as_written("Budget"),
                "budget",
                64,
                (4, 4096),
            ),
            SettingSpec::toggle(
                "sample.enabled",
                Words::as_written("Enabled"),
                "enabled",
                true,
            ),
            SettingSpec::path("sample.path", Words::as_written("Path"), "path", ""),
        ] {
            app.settings.declare(spec);
        }
    }
    fn requirements(&self) -> Vec<skwir_core::plugin::Requirement> {
        use skwir_core::plugin::Requirement;
        vec![
            Requirement::new("present", Words::as_written("always there"), || true).required(),
            Requirement::program(
                "skwir-test-no-such-tool",
                Words::as_written("never installed"),
            ),
        ]
    }
    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        assert!(keys.iter().all(|key| key.starts_with("sample.")));
        // Re-entry into the schema and values must not deadlock.
        assert!(!app.settings.schema().is_empty());
        assert!(app.settings.get::<String>("sample.engine").is_some());
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// How long a test waits for a save, or for a worker to take a job: a
/// bound on a hang, not a measure. A save syncs its file and its folder
/// (`Settings::write_whole`), which a disk busy with other writers holds:
/// on a btrfs `/tmp`, beside a build and the rest of the suite, every test
/// saving a file stalled 3.2 s at once, one save 4.5 s, and 18 s each with
/// the disk 99% full, where a 5 s wait failed.
const WAIT: Duration = Duration::from_secs(60);

fn fixture(path: Option<std::path::PathBuf>) -> (tempfile::TempDir, Arc<App>, Arc<Preferences>) {
    let tmp = tempfile::tempdir().unwrap();
    let mut config = AppConfig::ephemeral(tmp.path());
    config.settings_path = path;
    let app = App::new(config).unwrap();
    let plugin = Arc::new(Preferences(AtomicUsize::new(0)));
    app.plugins.add(plugin.clone(), &app);
    (tmp, app, plugin)
}

fn apply(app: &App, changes: &serde_json::Value) -> SaveState {
    // This helper exercises the dialog's asynchronous save protocol.
    skwir_core::scheduler::mark_window_thread(&app.scheduler);
    let (tx, rx) = std::sync::mpsc::channel();
    app.set_waker(Some(Arc::new(move || {
        let _ = tx.send(());
    })));
    let Outcome::Value(id) = app
        .dispatch(&Invocation::with_args(
            "settings.apply",
            &serde_json::json!({"changes": changes}),
        ))
        .unwrap()
    else {
        panic!("expected request id")
    };
    // Until its save says how it went: a wake is for anything published.
    let deadline = Instant::now() + WAIT;
    loop {
        let (finished, state) = app.settings.save_status();
        assert_eq!(Some(finished), id.as_u64());
        if state != SaveState::Saving {
            return state;
        }
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("the save ends and wakes the window");
    }
}

#[test]
fn headless_save_finishes_before_returning_and_reports_persistence_errors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let (_tmp, app, plugin) = fixture(Some(path.clone()));
    let command = |value| {
        Invocation::with_args(
            "settings.apply",
            &serde_json::json!({"changes":{"sample.engine":value}}),
        )
    };
    let Outcome::Value(id) = app.dispatch(&command("second")).unwrap() else {
        panic!("expected save id");
    };
    assert_eq!(
        app.settings.save_status(),
        (id.as_u64().unwrap(), SaveState::Saved)
    );
    assert_eq!(
        Settings::load(&path)
            .get::<String>("sample.engine")
            .as_deref(),
        Some("second")
    );
    assert_eq!(
        plugin.0.load(Ordering::SeqCst),
        1,
        "callbacks completed too"
    );

    // The save made to fail. Where modes hold, by a folder it may not
    // write in: the file stays, so the settings' watcher, which reads a
    // file gone as the defaults (`first` here), never sees it missing; a
    // run so slow that it read between a removal and what replaced it
    // took `first` for no change, saved nothing, and passed no error.
    #[cfg(unix)]
    let unblock = {
        use std::os::unix::fs::PermissionsExt;
        let folder = dir.path().to_path_buf();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
        move || {
            std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    };
    #[cfg(not(unix))]
    let unblock = {
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        || {
            std::fs::remove_dir(&path).unwrap();
            // Windows deletes a folder another handle holds (the settings'
            // watcher reading what came there) once that handle is closed:
            // until then it is there still, and a save would find it.
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while std::fs::symlink_metadata(&path).is_ok() {
                assert!(std::time::Instant::now() < deadline, "the folder goes");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
    };
    assert!(app.dispatch(&command("first")).is_err());
    assert!(matches!(app.settings.save_status().1, SaveState::Failed(_)));
    assert_eq!(
        app.settings.get::<String>("sample.engine").as_deref(),
        Some("second")
    );
    unblock();
    app.dispatch(&command("first")).unwrap();
    assert_eq!(
        Settings::load(&path)
            .get::<String>("sample.engine")
            .as_deref(),
        Some("first")
    );
}

#[test]
fn headless_save_refuses_a_file_that_failed_to_load_even_after_its_warning_was_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::create_dir(&path).unwrap();
    let (_tmp, app, _) = fixture(Some(path.clone()));
    // App startup may already have consumed this into a notification.
    let _ = app.settings.take_problem();
    let error = app
        .dispatch(&Invocation::with_args(
            "settings.apply",
            &serde_json::json!({"changes":{"sample.engine":"second"}}),
        ))
        .unwrap_err();
    assert!(format!("{error:#}").contains("saves nothing"));
    assert_eq!(
        app.settings.get::<String>("sample.engine").as_deref(),
        Some("first")
    );
    assert!(path.is_dir());
}

/// A plugin whose settings' callback holds the save that calls it until
/// let go: a save that runs as long as a test needs.
struct Holding {
    entered: std::sync::mpsc::Sender<()>,
    go: std::sync::Mutex<std::sync::mpsc::Receiver<()>>,
}

impl Plugin for Holding {
    fn id(&self) -> &'static str {
        "holding"
    }
    fn title(&self) -> Words {
        Words::as_written("Holding")
    }
    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Tools)
    }
    fn register(&self, app: &App) {
        app.settings.declare(SettingSpec::toggle(
            "holding.on",
            Words::as_written("On"),
            "on",
            true,
        ));
    }
    fn on_settings_changed(&self, _app: &App, _keys: &[String]) {
        let _ = self.entered.send(());
        let _ = self.go.lock().unwrap().recv_timeout(WAIT);
    }
}

/// The next save is claimed once the one running ends
/// (`SaveTurn::after_running`): at once where none runs; while one runs,
/// not before it ends (a wait shorter than it is refused, saying a save
/// runs), and as soon as it does, not at the end of the wait. Claimed, it
/// is the one save: `settings.apply` is refused until it is saved or
/// given back, and how it went is the caller's and the state's alike.
#[test]
fn a_save_s_turn_is_claimed_as_the_save_running_ends() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::ephemeral(dir.path().join("cache"));
    config.settings_path = Some(dir.path().join("settings.toml"));
    let app = App::new(config).unwrap();
    let (entered, saving) = std::sync::mpsc::channel();
    let (go, held) = std::sync::mpsc::channel();
    let holding = Holding {
        entered,
        go: std::sync::Mutex::new(held),
    };
    app.plugins.add(Arc::new(holding), &app);
    let free = SaveTurn::after_running(&app, Duration::ZERO).expect("none running");
    let given_back = free.id();
    free.give_back();
    assert_eq!(app.settings.save_status(), (given_back, SaveState::Idle));

    // The dialog's save, on a worker: this thread is the window's.
    skwir_core::scheduler::mark_window_thread(&app.scheduler);
    let apply = |on: &str| {
        Invocation::with_args(
            "settings.apply",
            &serde_json::json!({"changes": {"holding.on": on}}),
        )
    };
    let Outcome::Value(id) = app.dispatch(&apply("false")).unwrap() else {
        panic!("expected save id");
    };
    saving
        .recv_timeout(WAIT)
        .expect("the save runs its callbacks");
    let (early, still) = std::sync::mpsc::channel();
    let (claimed, turn) = std::sync::mpsc::channel();
    let (save, saved) = std::sync::mpsc::channel::<()>();
    let waiter = {
        let app = Arc::clone(&app);
        std::thread::spawn(move || {
            let _ = early.send(SaveTurn::after_running(&app, Duration::from_millis(20)).err());
            let turn = SaveTurn::after_running(&app, WAIT).expect("claimed as it ends");
            let _ = claimed.send((turn.id(), app.settings.save_status()));
            saved.recv_timeout(WAIT).unwrap();
            let changes =
                std::collections::BTreeMap::from([("holding.on".to_owned(), "true".to_owned())]);
            turn.save(&changes).map_err(|error| error.to_string())
        })
    };
    let refused = still.recv_timeout(WAIT).unwrap().expect("running still");
    assert!(refused.downcast_ref::<SaveBusy>().is_some(), "{refused}");
    assert!(
        refused.to_string().contains("already being saved"),
        "{refused}"
    );
    let let_go = Instant::now();
    go.send(()).unwrap();
    let (turn_id, status) = turn.recv_timeout(WAIT).unwrap();
    assert!(let_go.elapsed() < WAIT / 2, "claimed as it ended");
    assert_eq!(turn_id, id.as_u64().unwrap() + 1);
    assert_eq!(status, (turn_id, SaveState::Saving), "the turn's");
    // No other save while the turn is claimed: refused as busy, which the
    // window's queues take to send their changes again.
    let busy = app.dispatch(&apply("false")).unwrap_err();
    assert!(busy.downcast_ref::<SaveBusy>().is_some(), "{busy}");
    save.send(()).unwrap();
    // Its own save holds its callback too.
    saving.recv_timeout(WAIT).unwrap();
    go.send(()).unwrap();
    assert_eq!(waiter.join().unwrap(), Ok(()));
    assert_eq!(app.settings.save_status(), (turn_id, SaveState::Saved));
    assert_eq!(app.settings.get::<bool>("holding.on"), Some(true));
}

/// A save in its turn that fails says so to its caller, and its state
/// says it too: a save of a record once the Settings dialog closed is
/// told whether its list was kept.
#[cfg(unix)]
#[test]
fn a_save_in_its_turn_that_fails_says_so() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let mut config = AppConfig::ephemeral(dir.path().join("cache"));
    config.settings_path = Some(path.clone());
    let app = App::new(config).unwrap();
    app.plugins
        .add(Arc::new(Preferences(AtomicUsize::new(0))), &app);
    let folder = dir.path().to_path_buf();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    // Root (a container's CI) writes in a folder made read-only: the save
    // cannot be made to fail so there, and nothing is tested.
    let probe = folder.join("probe");
    if std::fs::write(&probe, b"").is_ok() {
        let _ = std::fs::remove_file(&probe);
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        eprintln!("skipped: this user writes in a read-only folder");
        return;
    }
    let turn = SaveTurn::after_running(&app, WAIT).unwrap();
    let id = turn.id();
    let changes =
        std::collections::BTreeMap::from([("sample.engine".to_owned(), "second".to_owned())]);
    let failed = turn.save(&changes);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(failed.is_err());
    let (now, state) = app.settings.save_status();
    assert_eq!(now, id);
    assert!(matches!(state, SaveState::Failed(_)), "{state:?}");
    // A change it refuses gives the turn back, none said to have run.
    let turn = SaveTurn::after_running(&app, WAIT).unwrap();
    let id = turn.id();
    let refused =
        std::collections::BTreeMap::from([("sample.engine".to_owned(), "third".to_owned())]);
    assert!(turn.save(&refused).is_err());
    assert_eq!(app.settings.save_status(), (id, SaveState::Idle));
}

#[test]
fn command_saves_typed_values_preserves_unrelated_data_and_notifies_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "[unrelated]\nname = 'keep'\n").unwrap();
    let (_tmp, app, plugin) = fixture(Some(path.clone()));
    // Simulate another command changing application data while the dialog is open.
    app.settings.set("query.saved", toml::Value::Array(vec![]));
    let changes = serde_json::json!({ "sample.engine": "second", "sample.enabled": "false", "sample.budget": "128", "sample.path": "/example/reader's library.so" });
    assert_eq!(apply(&app, &changes), SaveState::Saved);
    let loaded = Settings::load(&path);
    assert_eq!(
        loaded.get::<String>("sample.path").unwrap(),
        "/example/reader's library.so"
    );
    assert_eq!(loaded.get::<i64>("sample.budget"), Some(128));
    assert_eq!(loaded.get::<bool>("sample.enabled"), Some(false));
    assert_eq!(
        loaded.get::<String>("unrelated.name").as_deref(),
        Some("keep")
    );
    assert_eq!(loaded.get::<Vec<String>>("query.saved"), Some(vec![]));
    assert_eq!(plugin.0.load(Ordering::SeqCst), 1);
    assert_eq!(apply(&app, &changes), SaveState::Saved);
    assert_eq!(
        plugin.0.load(Ordering::SeqCst),
        1,
        "no hook for unchanged settings"
    );
}

#[test]
fn validation_rejects_unknown_keys_wrong_types_choices_and_ranges_as_a_batch() {
    let (_tmp, app, plugin) = fixture(None);
    for bad in [
        serde_json::json!({"unknown.key":"value"}),
        serde_json::json!({"sample.engine":"third"}),
        serde_json::json!({"sample.enabled":"yes"}),
        serde_json::json!({"sample.budget":"3"}),
        serde_json::json!({"sample.budget":"4097"}),
        serde_json::json!({"sample.budget":"oops", "sample.engine":"second"}),
    ] {
        assert!(
            app.dispatch(&Invocation::with_args(
                "settings.apply",
                &serde_json::json!({"changes":bad})
            ))
            .is_err()
        );
    }
    assert_eq!(
        app.settings.get::<String>("sample.engine").as_deref(),
        Some("first")
    );
    assert_eq!(plugin.0.load(Ordering::SeqCst), 0);
}

#[test]
fn failed_persistence_keeps_live_values_and_allows_retry() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let (_tmp, app, plugin) = fixture(Some(path.clone()));
    // A directory at the destination makes atomic replacement fail even as root.
    std::fs::create_dir(&path).unwrap();
    assert!(matches!(
        apply(&app, &serde_json::json!({"sample.engine":"second"})),
        SaveState::Failed(_)
    ));
    assert_eq!(
        app.settings.get::<String>("sample.engine").as_deref(),
        Some("first")
    );
    assert_eq!(plugin.0.load(Ordering::SeqCst), 0);
    std::fs::remove_dir(&path).unwrap();
    assert_eq!(
        apply(&app, &serde_json::json!({"sample.engine":"second"})),
        SaveState::Saved
    );
}

#[test]
fn malformed_parent_is_reported_without_panicking_or_overwriting() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "sample = 7\n").unwrap();
    let (_tmp, app, plugin) = fixture(Some(path.clone()));
    assert!(matches!(
        apply(&app, &serde_json::json!({"sample.engine":"second"})),
        SaveState::Failed(_)
    ));
    assert_eq!(std::fs::read_to_string(path).unwrap(), "sample = 7\n");
    assert_eq!(plugin.0.load(Ordering::SeqCst), 0);
}

#[test]
fn disabled_plugins_cannot_be_edited_or_resurrected_by_a_settings_hook() {
    let (_tmp, app, plugin) = fixture(None);
    assert!(app.plugins.set_enabled("sample", false, &app));
    assert!(
        app.dispatch(&Invocation::with_args(
            "settings.apply",
            &serde_json::json!({"changes":{"sample.engine":"second"}})
        ))
        .is_err()
    );
    app.plugins
        .settings_changed(&["sample.engine".into()], &app);
    assert_eq!(plugin.0.load(Ordering::SeqCst), 0);
    assert!(
        app.settings
            .schema()
            .iter()
            .all(|spec| !spec.key.starts_with("sample."))
    );
    assert_eq!(
        app.settings
            .get::<bool>(skwir_core::settings::PRESERVE_ATTRIBUTES_ON_COPY),
        Some(true)
    );
}

/// A plugin told of the settings it is told of, and of nothing else.
struct Following(std::sync::Mutex<Vec<String>>);

impl Plugin for Following {
    fn id(&self) -> &'static str {
        "following"
    }
    fn title(&self) -> Words {
        Words::as_written("Following")
    }
    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Tools)
    }
    fn register(&self, _app: &App) {}
    fn follows_settings(&self) -> &'static [&'static str] {
        &[skwir_core::fs::SIZE_UNITS_KEY]
    }
    fn on_settings_changed(&self, _app: &App, keys: &[String]) {
        self.0.lock().unwrap().extend_from_slice(keys);
    }
}

/// A plugin hears of its own settings and of those of core's it says it
/// follows: one it only tested for was never told.
#[test]
fn a_plugin_is_told_of_its_settings_and_those_it_follows() {
    let (_tmp, app, _) = fixture(None);
    let following = Arc::new(Following(std::sync::Mutex::default()));
    app.plugins.add(following.clone(), &app);
    let units = skwir_core::fs::SIZE_UNITS_KEY;
    app.plugins.settings_changed(
        &[
            "sample.engine".into(),
            units.into(),
            skwir_core::settings::CLOSE_SPLIT.into(),
            "following.own".into(),
        ],
        &app,
    );
    assert_eq!(*following.0.lock().unwrap(), [units, "following.own"]);
}

#[test]
fn queued_save_is_exclusive_and_revalidates_after_plugin_disable() {
    let tmp = tempfile::tempdir().unwrap();
    let mut config = AppConfig::ephemeral(tmp.path());
    config.workers = 1;
    let app = App::new(config).unwrap();
    skwir_core::scheduler::mark_window_thread(&app.scheduler);
    let plugin = Arc::new(Preferences(AtomicUsize::new(0)));
    app.plugins.add(plugin.clone(), &app);
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Visible,
        "test-blocker",
        app.lifetime().child(),
        move || {
            started_tx.send(()).unwrap();
            release_rx.recv_timeout(WAIT).unwrap();
        },
    );
    started_rx.recv_timeout(WAIT).unwrap();
    let (wake_tx, wake_rx) = std::sync::mpsc::channel();
    app.set_waker(Some(Arc::new(move || {
        let _ = wake_tx.send(());
    })));
    let command = Invocation::with_args(
        "settings.apply",
        &serde_json::json!({"changes":{"sample.engine":"second"}}),
    );
    app.dispatch(&command).unwrap();
    assert!(
        app.dispatch(&command).is_err(),
        "only one save may be in progress"
    );
    assert!(app.plugins.set_enabled("sample", false, &app));
    release_tx.send(()).unwrap();
    wake_rx.recv_timeout(WAIT).unwrap();
    assert!(matches!(app.settings.save_status().1, SaveState::Failed(_)));
    assert_eq!(plugin.0.load(Ordering::SeqCst), 0);
    assert!(
        app.settings
            .schema()
            .iter()
            .all(|spec| !spec.key.starts_with("sample."))
    );
    assert_eq!(
        app.settings
            .get::<bool>(skwir_core::settings::PRESERVE_ATTRIBUTES_ON_COPY),
        Some(true)
    );
    assert_eq!(app.settings.get::<String>("sample.engine"), None);
}

/// A value is written in its unit, a slider of milliseconds in seconds:
/// what is kept stays the whole number agents and scripts read.
#[test]
fn a_value_is_written_in_its_unit() {
    let budget = SettingSpec::integer(
        "sample.budget",
        Words::as_written("Budget"),
        "d",
        64,
        (4, 4096),
    )
    .unit(mb);
    assert_eq!(budget.written(64).english(), "64\u{a0}MB");
    let bare = SettingSpec::integer("sample.count", Words::as_written("Count"), "d", 3, (0, 9));
    assert_eq!(bare.written(3).english(), "3");
    let lines = SettingSpec::integer(
        "sample.lines",
        Words::as_written("Lines"),
        "d",
        1,
        (0, 9000),
    )
    .unit(|n| {
        skwir_core::words!(
            test_lines = "{ $n ->
                [one] { $n } line
               *[other] { $n } lines
            }",
            n = n
        )
    });
    assert_eq!(lines.written(1).english(), "1 line", "it agrees");
    assert_eq!(lines.written(5000).english(), "5,000 lines");
    let wait = SettingSpec::integer(
        "sample.wait_ms",
        Words::as_written("Wait"),
        "d",
        1500,
        (0, 5000),
    )
    .step(250)
    .unit_of(
        |n| skwir_core::words!(test_seconds = "{ $n }\u{a0}s", n = n),
        1000,
    )
    .slider();
    assert_eq!(
        serde_json::to_value(&wait).unwrap()["unit"],
        "n\u{a0}s",
        "an agent reads where the number goes"
    );
    assert_eq!(wait.constraints.per_unit, 1000);
    for (value, written) in [
        (1500, "1.5\u{a0}s"),
        (1000, "1\u{a0}s"),
        (500, "0.5\u{a0}s"),
        (250, "0.25\u{a0}s"),
        (0, "0\u{a0}s"),
        (5000, "5\u{a0}s"),
        (1005, "1.005\u{a0}s"),
        (-1500, "-1.5\u{a0}s"),
    ] {
        assert_eq!(wait.written(value).english(), written, "{value}");
    }
}

/// Megabytes, for the tests' settings.
fn mb(n: skwir_core::words::Arg) -> skwir_core::words::Words {
    skwir_core::words!(test_mb = "{ $n }\u{a0}MB", n = n)
}

#[test]
fn builders_describe_controls_and_the_schema_serializes_for_agents() {
    let budget = SettingSpec::integer(
        "sample.budget",
        Words::as_written("Budget"),
        "d",
        64,
        (4, 4096),
    )
    .unit(mb)
    .step(16)
    .section_of("memory", Words::as_written("Memory"));
    assert_eq!(budget.kind, skwir_core::settings::SettingKind::Integer);
    assert_eq!(budget.owner(), "sample");
    assert_eq!(
        (
            budget.unit.map(|unit| unit.of(16).english()),
            budget.constraints.step
        ),
        (Some("16\u{a0}MB".to_owned()), 16)
    );
    let engine = SettingSpec::choice(
        "sample.engine",
        Words::as_written("Engine"),
        "d",
        "first",
        &[("first", "First"), ("second", "The second")],
    );
    assert_eq!(engine.choice_label("second").english(), "The second");
    assert_eq!(engine.choice_label("unknown").english(), "unknown");
    // What the default comes to, shown beside it alone: a choice by its
    // label, a name as it is, nothing when it comes to itself.
    assert_eq!(engine.choice_shown("first").english(), "First");
    let engine = engine.now("second");
    assert_eq!(engine.choice_shown("first").english(), "First (The second)");
    assert_eq!(engine.choice_shown("second").english(), "The second");
    let english = |words: Option<skwir_core::words::Words>| words.map(|w| w.english());
    assert_eq!(english(engine.now_of("first")), Some("The second".into()));
    assert_eq!(
        engine
            .clone()
            .now("Noto Sans")
            .choice_shown("first")
            .english(),
        "First (Noto Sans)"
    );
    assert_eq!(english(engine.now("first").now_of("first")), None);
    // What Automatic tries, found by its requirements: the first there.
    let tried = SettingSpec::choice(
        "sample.engine",
        Words::as_written("Engine"),
        "d",
        "auto",
        &[("auto", "Automatic"), ("fast", "Fast"), ("slow", "Slow")],
    )
    .tries(&[("fast", "fast-helper"), ("slow", "slow-helper")]);
    assert_eq!(
        english(tried.clone().with_found(|_| true).now_of("auto")),
        Some("Fast".into())
    );
    let without_fast = tried.clone().with_found(|name| name == "slow-helper");
    assert_eq!(english(without_fast.now_of("auto")), Some("Slow".into()));
    assert_eq!(
        english(tried.clone().with_found(|_| false).now_of("auto")),
        None
    );
    // Its owner's word stands.
    assert_eq!(
        english(tried.now("slow").with_found(|_| true).now_of("auto")),
        Some("Slow".into())
    );
    let saved = SettingSpec::data(
        "sample.saved",
        Words::as_written("d"),
        toml::Value::Array(vec![]),
    );
    assert!(!saved.editable());
    assert!(saved.parse("[]").is_err());
    let json = serde_json::to_value(&budget).unwrap();
    assert_eq!(json["kind"], "integer");
    assert_eq!(json["title"], "Budget");
}

/// A choice that does nothing here says why, from its owner or from a
/// requirement found missing; stepping passes over it; a value among them
/// is still a value (it may serve elsewhere), and an agent reads them.
#[test]
fn a_choice_that_does_nothing_here_says_why_and_is_stepped_over() {
    let spec = SettingSpec::choice(
        "sample.engine",
        Words::as_written("Engine"),
        "d",
        "auto",
        &[
            ("auto", "Automatic"),
            ("fast", "Fast"),
            ("slow", "Slow"),
            ("other", "Other"),
            ("chosen", "Chosen"),
        ],
    )
    .tries(&[("fast", "fast-helper"), ("slow", "slow-helper")])
    .needs(&[("chosen", "chosen-helper")])
    .unavailable([("other", Words::as_written("Not on this system"))])
    .with_missing(|name| {
        (name == "fast-helper" || name == "chosen-helper")
            .then(|| Words::as_written(format!("{name} not found")))
    });
    let why = |spec: &SettingSpec, choice: &str| spec.unavailable_why(choice).map(Words::english);
    assert_eq!(why(&spec, "other").as_deref(), Some("Not on this system"));
    assert_eq!(why(&spec, "fast").as_deref(), Some("fast-helper not found"));
    assert_eq!(why(&spec, "slow"), None);
    assert_eq!(
        why(&spec, "chosen").as_deref(),
        Some("chosen-helper not found"),
        "a choice Automatic does not try needs its helper too"
    );
    assert_eq!(why(&spec, "auto"), None);
    // Said once, the owner's word first.
    let again = spec
        .clone()
        .unavailable([("other", Words::as_written("Something else"))]);
    assert_eq!(why(&again, "other").as_deref(), Some("Not on this system"));
    // Stepping goes from one that does something to the next that does,
    // and stays at an end.
    assert_eq!(spec.step_choice("auto", 1), "slow");
    assert_eq!(spec.step_choice("slow", 1), "slow");
    assert_eq!(spec.step_choice("slow", -1), "auto");
    assert_eq!(spec.step_choice("auto", -1), "auto");
    assert_eq!(
        spec.step_choice("fast", 1),
        "slow",
        "from one that does nothing"
    );
    // Still a value: the file, an agent, another machine may hold it.
    assert!(spec.parse("other").is_ok());
    // An agent reads them with the setting.
    let json = serde_json::to_value(&spec).unwrap();
    assert_eq!(json["constraints"]["unavailable"][0]["choice"], "other");
    assert_eq!(
        json["constraints"]["unavailable"][1]["why"],
        "fast-helper not found"
    );
}

#[test]
fn the_revision_advances_on_declare_apply_and_undeclare_only() {
    let (_tmp, app, _) = fixture(None);
    let declared = app.settings.revision();
    assert_eq!(app.settings.text("sample.budget").as_deref(), Some("64"));
    assert_eq!(app.settings.revision(), declared, "reads do not advance it");
    assert_eq!(
        apply(&app, &serde_json::json!({"sample.budget": "128"})),
        SaveState::Saved
    );
    let applied = app.settings.revision();
    assert!(applied > declared);
    assert_eq!(
        apply(&app, &serde_json::json!({"sample.budget": "128"})),
        SaveState::Saved
    );
    assert_eq!(
        app.settings.revision(),
        applied,
        "an unchanged value is not a change"
    );
    app.settings.undeclare("sample.budget");
    assert!(app.settings.revision() > applied);
}

/// A setting stands where it was first declared: declared again, or by a
/// plugin turned on again, it keeps its place.
#[test]
fn a_setting_keeps_the_place_it_was_first_declared_in() {
    let settings = Settings::in_memory();
    for key in ["sample.second", "sample.first", "sample.third"] {
        settings.declare(SettingSpec::toggle(
            key,
            Words::as_written("Title"),
            "Description.",
            true,
        ));
    }
    let order = |key: &str| settings.spec(key).unwrap().order;
    assert!(order("sample.second") < order("sample.first"));
    assert!(order("sample.first") < order("sample.third"));
    let first = order("sample.first");
    settings.declare(SettingSpec::toggle(
        "sample.first",
        Words::as_written("Title"),
        "Again.",
        false,
    ));
    assert_eq!(order("sample.first"), first);
    settings.undeclare("sample.first");
    settings.declare(SettingSpec::toggle(
        "sample.first",
        Words::as_written("Title"),
        "Back.",
        true,
    ));
    assert_eq!(order("sample.first"), first);
}

#[test]
fn plugins_toggle_through_the_command_and_the_choice_is_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let (_tmp, app, _) = fixture(Some(path.clone()));
    let (tx, rx) = std::sync::mpsc::channel();
    app.set_waker(Some(Arc::new(move || {
        let _ = tx.send(());
    })));
    assert!(
        app.dispatch(&Invocation::with_args(
            "plugins.set_enabled",
            &serde_json::json!({"id": "missing", "enabled": false}),
        ))
        .is_err()
    );
    let before = app.plugins.revision();
    app.dispatch(&Invocation::with_args(
        "plugins.set_enabled",
        &serde_json::json!({"id": "sample", "enabled": false}),
    ))
    .unwrap();
    // Without a window (`skwir cmd`), it answers once saved: the process
    // may end then.
    assert!(path.is_file(), "saved before it answered");
    drop(rx);
    assert!(!app.plugins.is_enabled("sample"));
    assert!(app.plugins.revision() > before);
    assert!(
        app.settings.spec("sample.engine").is_none(),
        "a disabled plugin withdraws its settings"
    );
    let loaded = Settings::load(&path);
    assert_eq!(loaded.get::<bool>("plugins.sample.enabled"), Some(false));
    let Outcome::Value(list) = app
        .dispatch(&Invocation::with_args(
            "plugins.list",
            &serde_json::json!({}),
        ))
        .unwrap()
    else {
        panic!("expected a list")
    };
    assert_eq!(list[0]["id"], "sample");
    assert_eq!(list[0]["enabled"], false);
    assert_eq!(list[0]["group"], "tools");
}

#[test]
fn requirements_are_probed_on_demand_and_notifications_can_name_a_setting() {
    let (_tmp, app, _) = fixture(None);
    let found = app.plugins.probe_requirements();
    assert_eq!(found.len(), 2);
    assert!(
        found
            .iter()
            .any(|r| r.name == "present" && r.found && r.required)
    );
    assert!(
        found
            .iter()
            .any(|r| r.name == "skwir-test-no-such-tool" && !r.found)
    );
    app.notify_about_setting(
        skwir_core::app::NotifyLevel::Warning,
        Words::as_written("needs a tool"),
        "sample.engine",
    );
    let notes = app.take_notifications();
    assert_eq!(notes[0].setting.as_deref(), Some("sample.engine"));
}

#[test]
fn startup_opens_the_chosen_folder_or_the_last_one_and_falls_back_to_home() {
    use skwir_core::settings::{
        LAST_LOCATION, STARTUP, STARTUP_FOLDER, remember_location, startup_folder,
    };
    let dir = tempfile::tempdir().unwrap();
    let (_tmp, app, _) = fixture(Some(dir.path().join("settings.toml")));
    let home = std::path::Path::new("/home/example");
    assert_eq!(startup_folder(&app.settings, home), home);
    app.settings.set(
        STARTUP_FOLDER,
        toml::Value::String("/srv/it's shared".into()),
    );
    assert_eq!(
        startup_folder(&app.settings, home),
        std::path::Path::new("/srv/it's shared")
    );
    // Typed in the dialog as in the address field.
    for (typed, folder) in [
        ("~", home.to_path_buf()),
        ("~/Été 2024", home.join("Été 2024")),
        ("~not mine", std::path::PathBuf::from("~not mine")),
    ] {
        app.settings
            .set(STARTUP_FOLDER, toml::Value::String(typed.into()));
        assert_eq!(startup_folder(&app.settings, home), folder, "{typed}");
    }
    // Not remembered unless asked for: the file is not rewritten at every exit.
    assert!(!remember_location(
        &app.settings,
        std::path::Path::new("/example/work")
    ));
    assert_eq!(
        app.settings.get::<String>(LAST_LOCATION).as_deref(),
        Some("")
    );
    app.settings
        .set(STARTUP, toml::Value::String("last".into()));
    assert_eq!(
        startup_folder(&app.settings, home),
        home,
        "nothing remembered yet"
    );
    // Recorded, the caller saving (`tabs::remember`, at exit).
    assert!(remember_location(
        &app.settings,
        std::path::Path::new("/example/work")
    ));
    app.settings.save().unwrap();
    assert_eq!(
        startup_folder(&app.settings, home),
        std::path::Path::new("/example/work")
    );
    let reloaded = Settings::load(dir.path().join("settings.toml"));
    assert_eq!(
        reloaded.get::<String>(LAST_LOCATION).as_deref(),
        Some("/example/work")
    );
}

#[test]
fn a_renamed_preference_keeps_its_value_and_the_file_forgets_the_old_name() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(
        &path,
        "[old]\nwidth = \"wide\"\n\n[kept]\nchoice = \"a\"\nother = 1\n\n[new]\nchoice = \"b\"\n",
    )
    .unwrap();
    let settings = Settings::load(&path);
    settings.rename("old.width", "new.width");
    // A value already stored under the new name is not overwritten.
    settings.rename("kept.choice", "new.choice");
    // Nothing stored under the old name: nothing moves.
    settings.rename("old.missing", "new.missing");
    assert_eq!(settings.get::<String>("new.width").as_deref(), Some("wide"));
    assert_eq!(settings.get::<String>("new.choice").as_deref(), Some("b"));
    assert!(settings.get::<toml::Value>("new.missing").is_none());
    settings.save().unwrap();
    let saved: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
    assert!(saved.get("old").is_none(), "an emptied table goes too");
    assert_eq!(saved["kept"]["choice"].as_str(), Some("a"));
    assert_eq!(saved["new"]["width"].as_str(), Some("wide"));
    // Again at the next start: already moved, nothing changes.
    let settings = Settings::load(&path);
    settings.rename("old.width", "new.width");
    assert_eq!(settings.get::<String>("new.width").as_deref(), Some("wide"));
}

/// A plugin given a new id: its toggle follows it from the former one
/// unless the new one is stored, its own setting moves when it registers,
/// and a file still saying the former names is told the new ones.
#[test]
fn a_renamed_plugin_keeps_its_toggle_and_its_settings() {
    struct Renamed;
    impl Plugin for Renamed {
        fn id(&self) -> &'static str {
            "fresh"
        }
        fn former_ids(&self) -> &'static [&'static str] {
            &["stale"]
        }
        fn title(&self) -> skwir_core::words::Words {
            Words::as_written("Fresh")
        }
        fn group(&self) -> Option<skwir_core::plugin::Group> {
            Some(skwir_core::plugin::Group::Tools)
        }
        fn register(&self, app: &App) {
            app.settings.rename("stale.engine", "fresh.engine");
            app.settings.declare(SettingSpec::choice(
                "fresh.engine",
                Words::as_written("Engine"),
                "engine",
                "first",
                &[("first", "First"), ("second", "Second")],
            ));
        }
    }
    let start = |text: &str| {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.toml");
        std::fs::write(&path, text).unwrap();
        let mut config = AppConfig::ephemeral(tmp.path());
        config.settings_path = Some(path);
        let app = App::new(config).unwrap();
        app.plugins.add(Arc::new(Renamed), &app);
        (tmp, app)
    };
    let stale = "[plugins.stale]\nenabled = false\n\n[stale]\nengine = \"second\"\n";
    let (_tmp, app) = start(stale);
    assert!(!app.plugins.is_enabled("fresh"), "turned off as it was");
    assert!(app.plugins.set_enabled("fresh", true, &app));
    assert_eq!(
        app.settings.get::<String>("fresh.engine").as_deref(),
        Some("second")
    );
    let checked = app
        .settings
        .check(&stale.parse().unwrap(), &["fresh".to_owned()]);
    assert!(checked.problems.is_empty(), "{checked:?}");
    assert_eq!(
        english(&checked.notes),
        [
            (
                "plugins.stale.enabled".to_owned(),
                "now “plugins.fresh.enabled”: Skwir moves it there".to_owned()
            ),
            (
                "stale.engine".to_owned(),
                "now “fresh.engine”: Skwir moves it there".to_owned()
            ),
        ]
    );
    // Stored under the new id, the former one is not read, and the check
    // says so.
    let both = "[plugins.stale]\nenabled = false\n\n[plugins.fresh]\nenabled = true\n\n[stale]\nengine = \"second\"\n\n[fresh]\nengine = \"first\"\n";
    let (_tmp, app) = start(both);
    assert!(app.plugins.is_enabled("fresh"));
    assert_eq!(
        app.settings.get::<String>("fresh.engine").as_deref(),
        Some("first")
    );
    let checked = app
        .settings
        .check(&both.parse().unwrap(), &["fresh".to_owned()]);
    assert_eq!(
        english(&checked.notes),
        [
            (
                "plugins.stale.enabled".to_owned(),
                "not read: “plugins.fresh.enabled” is set, which Skwir reads".to_owned()
            ),
            (
                "stale.engine".to_owned(),
                "not read: “fresh.engine” is set, which Skwir reads".to_owned()
            ),
        ]
    );
}

/// What a check found, by key, in English.
fn english(found: &[(String, Words)]) -> Vec<(String, String)> {
    found
        .iter()
        .map(|(key, said)| (key.clone(), said.english()))
        .collect()
}

#[test]
fn records_are_checked_field_by_field_and_never_hold_a_secret() {
    use skwir_core::settings::{RecordField, SettingSpec};
    let spec = SettingSpec::records(
        "sample.servers",
        Words::as_written("Servers"),
        "",
        Words::as_written("Add server"),
        vec![
            RecordField::text(
                "name",
                Words::as_written("Name"),
                Words::as_written(""),
                Words::as_written(""),
            )
            .required(),
            RecordField::integer(
                "zoom",
                Words::as_written("Zoom"),
                Words::as_written(""),
                (0, 22),
            ),
            RecordField::pairs(
                "headers",
                Words::as_written("Headers"),
                Words::as_written(""),
            ),
            RecordField::secret("key", Words::as_written("Key"), Words::as_written("")),
        ],
    );
    let value = spec
        .parse(r#"[{"id":"a","name":" It's a café ","zoom":"12","headers":[["Referer","x"],["",""]],"key":"keyring"}]"#)
        .unwrap();
    let record = &value.as_array().unwrap()[0];
    assert_eq!(record["name"].as_str(), Some("It's a café"));
    assert_eq!(record["zoom"].as_integer(), Some(12));
    // An empty pair is dropped; a filled one kept.
    assert_eq!(record["headers"].as_array().unwrap().len(), 1);
    // The editor text round-trips as JSON.
    let text = SettingSpec::format_value(&value);
    assert_eq!(spec.parse(&text).unwrap(), value);

    let refused = |text: &str| spec.parse(text).unwrap_err().to_string();
    assert!(refused(r#"[{"id":"a"}]"#).contains("Name is needed"));
    assert!(refused(r#"[{"id":"a","name":"x","zoom":30}]"#).contains("0 to 22"));
    assert!(refused(r#"[{"id":"a","name":"x"},{"id":"a","name":"y"}]"#).contains("share"));
    assert!(refused(r#"[{"name":"x"}]"#).contains("id"));
    // A file's records may leave their ids out, as what reads them does
    // (Home Manager's shortcuts, private folders); two that share one are
    // read, noted by the settings' check and taken apart by the dialog
    // (`a_file_s_repeated_id_is_noted_and_a_change_repeating_it_refused`).
    let file = |text: &str| {
        let table: toml::Table = format!("servers = {text}").parse().unwrap();
        spec.check(&table["servers"])
    };
    file(r#"[{ name = "x" }, { name = "It's y" }]"#).unwrap();
    file(r#"[{ id = "a", name = "x" }, { id = "a", name = "y" }]"#).unwrap();
    assert!(refused(r#"[{"id":"a","name":"x","key":"hunter2"}]"#).contains("keyring"));
    assert!(refused(r#"[{"id":"a","name":"x","headers":[["","v"]]}]"#).contains("needs a name"));
    // Nothing is a list of nothing.
    assert_eq!(spec.parse("").unwrap(), toml::Value::Array(Vec::new()));
}

/// Two records of one id in a file (one copied by hand) are read and
/// noted, never refused there: the dialog gives the later its own id, and
/// a change of the list that still repeats one is refused.
#[test]
fn a_file_s_repeated_id_is_noted_and_a_change_repeating_it_refused() {
    use skwir_core::settings::{RecordField, SettingSpec};
    let (_tmp, app, _plugin) = fixture(None);
    app.settings.declare(SettingSpec::records(
        "sample.servers",
        Words::as_written("Servers"),
        "",
        Words::as_written("Add server"),
        vec![RecordField::text(
            "name",
            Words::as_written("Name"),
            Words::as_written(""),
            Words::as_written(""),
        )],
    ));
    let table: toml::Table = r#"
        [sample]
        servers = [{ id = "a", name = "A" }, { id = "a", name = "copy" }, { id = "b", name = "B" }]
    "#
    .parse()
    .unwrap();
    let checked = app.settings.check(&table, &["sample".to_owned()]);
    assert!(
        !checked
            .problems
            .iter()
            .any(|(key, _)| key == "sample.servers"),
        "{:?}",
        checked.problems
    );
    let noted: Vec<String> = checked
        .notes
        .iter()
        .filter(|(key, _)| key == "sample.servers")
        .map(|(_, note)| note.english())
        .collect();
    assert_eq!(noted.len(), 1, "{noted:?}");
    assert!(noted[0].contains("share the id a"), "{noted:?}");
    let spec = app.settings.spec("sample.servers").unwrap();
    assert_eq!(spec.repeated_ids(&table["sample"]["servers"]), ["a"]);
    let stored = &table["sample"]["servers"];
    assert!(
        spec.parse_over(
            r#"[{"id":"a","name":"A"},{"id":"a","name":"copy"}]"#,
            Some(stored)
        )
        .unwrap_err()
        .to_string()
        .contains("share the id")
    );
    assert!(
        spec.parse_over(
            r#"[{"id":"a","name":"A"},{"id":"a-1","name":"copy"}]"#,
            Some(stored)
        )
        .is_ok()
    );
}

#[test]
fn a_record_s_choice_and_toggle_take_their_values_and_a_newer_one_from_a_file() {
    use skwir_core::settings::{RecordField, SettingSpec};
    let spec = SettingSpec::records(
        "sample.actions",
        Words::as_written("Actions"),
        "",
        Words::as_written("Add action"),
        vec![
            RecordField::choice(
                "runs",
                Words::as_written("Runs"),
                Words::as_written(""),
                "background",
                vec![
                    ("background", Words::as_written("In the background")),
                    ("output", Words::as_written("Copy its output")),
                ],
            ),
            RecordField::toggle(
                "enabled",
                Words::as_written("On"),
                Words::as_written(""),
                true,
            )
            .ticks_row(),
        ],
    );
    let value = spec
        .parse(r#"[{"id":"a","runs":"output","enabled":"false"},{"id":"b","enabled":true}]"#)
        .unwrap();
    let records = value.as_array().unwrap();
    assert_eq!(records[0]["runs"].as_str(), Some("output"));
    assert_eq!(
        records[0]["enabled"].as_bool(),
        Some(false),
        "the dialog's text"
    );
    assert_eq!(records[1]["enabled"].as_bool(), Some(true));
    assert!(
        records[1].get("runs").is_none(),
        "left out, its default is read"
    );
    // The editor text round-trips as JSON.
    assert_eq!(
        spec.parse(&SettingSpec::format_value(&value)).unwrap(),
        value
    );
    let refused = |text: &str| spec.parse(text).unwrap_err().to_string();
    assert!(refused(r#"[{"id":"a","runs":"teleport"}]"#).contains("Runs is one of"));
    assert!(refused(r#"[{"id":"a","enabled":"maybe"}]"#).contains("on or off"));
    // A file's value no choice is, a newer Skwir's, is kept for its owner
    // to leave the record out.
    let table: toml::Table = r#"actions = [{ id = "a", runs = "teleport", enabled = false }]"#
        .parse()
        .unwrap();
    spec.check(&table["actions"]).unwrap();
    // Stored so, it leaves the rest of the list editable: another record
    // added or ticked, "a" itself ticked, its value kept as it is.
    let stored = &table["actions"];
    let ticked = spec
        .parse_over(
            r#"[{"id":"a","runs":"teleport","enabled":true},{"id":"b","runs":"output"}]"#,
            Some(stored),
        )
        .unwrap();
    assert_eq!(
        ticked.as_array().unwrap()[0]["runs"].as_str(),
        Some("teleport")
    );
    // What no record held is refused still: typed, or given another.
    let refused_over = |text: &str| spec.parse_over(text, Some(stored)).unwrap_err().to_string();
    assert!(refused_over(r#"[{"id":"a","runs":"warp"}]"#).contains("Runs is one of"));
    assert!(
        refused_over(r#"[{"id":"a","runs":"teleport"},{"id":"b","runs":"teleport"}]"#)
            .contains("Runs is one of")
    );
}

/// An icon no list reads (a path, a word with spaces), written in a file
/// (by hand), is kept as written while its record holds it, so it leaves
/// the rest of the list editable; one typed or given to another record is
/// refused, and a file checked as it stands (Home Manager's build) is
/// refused it, said by the field (nothing could ever draw it).
#[test]
fn an_icon_written_in_a_file_that_names_none_keeps_the_list_editable() {
    use skwir_core::settings::{RecordField, SettingSpec};
    let spec = SettingSpec::records(
        "sample.actions",
        Words::as_written("Actions"),
        "",
        Words::as_written("Add action"),
        vec![
            RecordField::text(
                "label",
                Words::as_written("Name"),
                Words::as_written(""),
                Words::as_written(""),
            ),
            RecordField::icon("icon", Words::as_written("Icon"), Words::as_written("")),
        ],
    );
    let read = spec
        .parse(r#"[{"id":"a","label":"x","icon":" theme:gimp "}]"#)
        .unwrap();
    assert_eq!(
        read.as_array().unwrap()[0]["icon"].as_str(),
        Some("theme:gimp")
    );
    let refused = |text: &str| spec.parse(text).unwrap_err().to_string();
    assert!(refused(r#"[{"id":"a","icon":"/srv/icons/x.png"}]"#).contains("names no icon"));
    let table: toml::Table =
        r#"actions = [{ id = "a", label = "x", icon = "/srv/icons/x.png" }, { label = "y", icon = "my icon" }]"#
            .parse()
            .unwrap();
    let checked = spec.check(&table["actions"]).unwrap_err().to_string();
    assert!(checked.contains("Icon names no icon"), "{checked}");
    let table: toml::Table = r#"actions = [{ id = "a", label = "x", icon = "/srv/icons/x.png" }]"#
        .parse()
        .unwrap();
    let stored = &table["actions"];
    let added = spec
        .parse_over(
            r#"[{"id":"a","label":"x","icon":"/srv/icons/x.png"},{"id":"b","label":"y","icon":"archive"}]"#,
            Some(stored),
        )
        .unwrap();
    assert_eq!(
        added.as_array().unwrap()[0]["icon"].as_str(),
        Some("/srv/icons/x.png"),
        "kept as written"
    );
    let refused_over = |text: &str| spec.parse_over(text, Some(stored)).unwrap_err().to_string();
    assert!(
        refused_over(r#"[{"id":"a","icon":"/srv/icons/y.png"}]"#).contains("names no icon"),
        "another, typed"
    );
    assert!(
        refused_over(
            r#"[{"id":"a","icon":"/srv/icons/x.png"},{"id":"b","icon":"/srv/icons/x.png"}]"#
        )
        .contains("names no icon"),
        "given to another record"
    );
}

/// A submenu of the menu's is kept by its id (`@open_with`); one the user
/// names is kept as written, one beginning with `@` doubled, so it is
/// never read as the menu's, and said back as written.
#[test]
fn a_submenu_typed_with_an_at_sign_is_never_one_of_the_menu_s() {
    use skwir_core::settings::{submenu_kept, submenu_named, submenu_of, submenu_typed};
    let kept = submenu_kept("open_with");
    assert_eq!(submenu_of(&kept), Some("open_with"));
    assert_eq!(submenu_named(&kept), None);
    for name in ["Work", "@Work", "@", "@@x", "e-mail @home"] {
        let typed = submenu_typed(name);
        assert_eq!(submenu_of(&typed), None, "{name}");
        assert_eq!(submenu_named(&typed), Some(name), "{name}");
    }
    assert_eq!(submenu_typed("@Work"), "@@Work");
    assert_eq!(submenu_typed("Work"), "Work");
}

#[test]
fn a_list_skwir_starts_filled_is_changed_by_its_names_never_by_its_ids() {
    use skwir_core::settings::{RecordField, SettingSpec};
    let named = |name: &str| toml::Table::from_iter([("name".to_owned(), name.into())]);
    let spec = SettingSpec::records(
        "sample.names",
        Words::as_written("Names"),
        "",
        Words::as_written("Add name"),
        vec![
            RecordField::text(
                "name",
                Words::as_written("Name"),
                Words::as_written(""),
                Words::as_written(""),
            )
            .required(),
        ],
    )
    .starting_with([named("README.md"), named("cover.*")]);
    // Its records have ids, which the dialog edits them by, and are what
    // the dialog's text says.
    let start = spec.default.clone();
    let ids: Vec<&str> = start
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["1", "2"]);
    assert_eq!(
        spec.parse(&SettingSpec::format_value(&start)).unwrap(),
        start
    );
    assert!(!spec.records_changed(&start));
    // The same names under other ids, as removed and typed again: as it
    // started.
    let again = spec
        .parse(r#"[{"id":"x","name":"README.md"},{"id":"y","name":"cover.*"}]"#)
        .unwrap();
    assert!(!spec.records_changed(&again));
    // Moved, removed or added to: changed.
    for changed in [
        r#"[{"id":"2","name":"cover.*"},{"id":"1","name":"README.md"}]"#,
        r#"[{"id":"1","name":"README.md"}]"#,
        r#"[{"id":"1","name":"README.md"},{"id":"2","name":"cover.*"},{"id":"z","name":"index.html"}]"#,
        "[]",
    ] {
        assert!(
            spec.records_changed(&spec.parse(changed).unwrap()),
            "{changed}"
        );
    }
    // A list built from nothing is never changed: it is the user's data.
    let built = SettingSpec::records(
        "sample.servers",
        Words::as_written("Servers"),
        "",
        Words::as_written("Add server"),
        Vec::new(),
    );
    assert!(!built.records_changed(&built.parse(r#"[{"id":"a"}]"#).unwrap()));
}

#[test]
fn an_owner_check_runs_after_the_kind() {
    use skwir_core::settings::SettingSpec;
    let spec = SettingSpec::text("sample.url", Words::as_written("Address"), "", "").validate_with(
        |value, _| {
            anyhow::ensure!(
                value
                    .as_str()
                    .is_some_and(|s| s.is_empty() || s.starts_with("https://")),
                "must start with https://"
            );
            Ok(())
        },
    );
    assert!(spec.parse("https://example.org").is_ok());
    assert!(spec.parse("ftp://example.org").is_err());
}

#[test]
fn a_settings_file_that_cannot_be_read_is_kept_aside_and_skwir_starts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "[ui]\nview = \"grid\"\nzoom = = 2\n").unwrap();
    let settings = Settings::load(&path);
    let problem = settings.take_problem().expect("said").english();
    assert!(problem.contains("on line 3"), "{problem}");
    assert!(problem.contains("started with its defaults"), "{problem}");
    assert!(settings.take_problem().is_none(), "said once");
    assert!(!path.exists(), "set aside, not written over");
    let aside: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(aside.len(), 1);
    assert!(
        aside[0].starts_with("settings.toml.unreadable-"),
        "{aside:?}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join(&aside[0])).unwrap(),
        "[ui]\nview = \"grid\"\nzoom = = 2\n",
        "kept as it was"
    );
    assert_eq!(settings.path(), Some(path.as_path()), "a new file is saved");
}

#[test]
fn a_settings_file_that_is_no_text_is_kept_aside_too() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, b"[ui]\nname = \"\xff\xfe\"\n").unwrap();
    let settings = Settings::load(&path);
    assert!(
        settings
            .take_problem()
            .is_some_and(|p| p.english().contains("it is not text"))
    );
    assert!(!path.exists());
}

/// The settings file is shared (another skwir, a hand edit, Home
/// Manager): a save writes the keys this process changed over the file as
/// it stands, and takes in the rest.
#[test]
fn a_save_writes_its_own_keys_over_the_file_as_it_stands() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "[sample]\nengine = 'first'\nold = 1\n").unwrap();
    let settings = Settings::load(&path);
    settings.set("sample.budget", toml::Value::Integer(99));
    settings.rename("sample.old", "sample.new");
    // Meanwhile, written elsewhere.
    std::fs::write(
        &path,
        "[sample]\nengine = 'second'\nold = 1\n[other]\nkept = 'theirs'\n",
    )
    .unwrap();
    settings.save().unwrap();
    let saved: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
    let sample = saved["sample"].as_table().unwrap();
    assert_eq!(sample["engine"].as_str(), Some("second"), "theirs, kept");
    assert_eq!(sample["budget"].as_integer(), Some(99), "ours, written");
    assert_eq!(sample["new"].as_integer(), Some(1), "moved");
    assert!(!sample.contains_key("old"), "the old name gone");
    assert_eq!(saved["other"]["kept"].as_str(), Some("theirs"));
    assert_eq!(
        settings.get::<String>("sample.engine").as_deref(),
        Some("second"),
        "taken in"
    );
}

/// What changed in the file is taken in, under what this process changed
/// and has not saved yet; the declared keys that changed are said.
#[test]
fn an_outside_edit_is_taken_in_under_unsaved_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "[sample]\nengine = 'first'\n").unwrap();
    let settings = Settings::load(&path);
    settings.declare(SettingSpec::choice(
        "sample.engine",
        Words::as_written("Engine"),
        "engine",
        "first",
        &[("first", "First"), ("second", "Second")],
    ));
    settings.set("sample.path", toml::Value::String("/example/mine".into()));
    assert_eq!(settings.reload(), Some(Vec::new()), "nothing new");
    let before = settings.revision();
    std::fs::write(
        &path,
        "[sample]\nengine = 'second'\npath = '/example/theirs'\n[plugins.sample]\nenabled = false\n",
    )
    .unwrap();
    assert_eq!(
        settings.reload(),
        Some(vec![
            "sample.engine".to_owned(),
            "plugins.sample.enabled".to_owned()
        ])
    );
    assert!(settings.revision() > before);
    assert_eq!(
        settings.get::<String>("sample.engine").as_deref(),
        Some("second")
    );
    assert_eq!(
        settings.get::<String>("sample.path").as_deref(),
        Some("/example/mine"),
        "not saved yet, still this process's"
    );
    settings.save().unwrap();
    let saved: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
    assert_eq!(saved["sample"]["path"].as_str(), Some("/example/mine"));
    assert_eq!(saved["sample"]["engine"].as_str(), Some("second"));
}

/// A file that is no TOML (a hand edit under way) is never written over:
/// the save says why, and nothing is taken in from it.
#[test]
fn a_broken_settings_file_is_never_saved_over() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "[sample]\nengine = 'first'\n").unwrap();
    let settings = Settings::load(&path);
    settings.set("sample.budget", toml::Value::Integer(99));
    let broken = "[sample\nengine = ";
    std::fs::write(&path, broken).unwrap();
    assert_eq!(settings.reload(), Some(Vec::new()), "nothing taken in");
    let error = settings.save().unwrap_err().to_string();
    assert!(error.contains("is not valid"), "{error}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
    assert_eq!(
        settings.get::<String>("sample.engine").as_deref(),
        Some("first")
    );
    // Fixed, the next save writes what waited.
    std::fs::write(&path, "[sample]\nengine = 'second'\n").unwrap();
    settings.save().unwrap();
    let saved: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
    assert_eq!(saved["sample"]["budget"].as_integer(), Some(99));
}

/// A state file that is no TOML (cut short) is started over from all this
/// process holds of what it keeps, not only what it changed: neither the
/// file nor this process loses the rest.
#[test]
fn a_broken_state_file_is_started_over_whole() {
    let dir = tempfile::tempdir().unwrap();
    let (path, state) = (
        dir.path().join("settings.toml"),
        dir.path().join("state.toml"),
    );
    let settings = Settings::load(&path).with_state(&state);
    settings.declare(state_spec("ui.session"));
    settings.declare(state_spec("ui.hints"));
    let one = |key: &str, n: i64| {
        let mut table = toml::Table::new();
        table.insert(key.into(), toml::Value::Integer(n));
        toml::Value::Table(table)
    };
    settings.set("ui.session", one("panes", 2));
    settings.set("ui.hints", one("shown", 1));
    settings.save().unwrap();
    std::fs::write(&state, "[ui\nsession = ").unwrap();
    settings.set("ui.session", one("panes", 3));
    settings.save().unwrap();
    let saved = table(&state);
    assert_eq!(saved["ui"]["session"]["panes"].as_integer(), Some(3));
    assert_eq!(
        saved["ui"]["hints"]["shown"].as_integer(),
        Some(1),
        "what was not changed is kept in the file"
    );
    assert_eq!(
        settings.get::<toml::Value>("ui.hints"),
        Some(one("shown", 1)),
        "and in memory"
    );
}

/// A settings file that is no TOML stops only a change of its own keys:
/// the window's state and the user's data are saved all the same, and the
/// data file is taken in when another process changes it (ADR-057).
#[test]
fn a_broken_settings_file_stops_only_its_own_keys() {
    let dir = tempfile::tempdir().unwrap();
    let (path, state, data) = (
        dir.path().join("settings.toml"),
        dir.path().join("state.toml"),
        dir.path().join("data.toml"),
    );
    std::fs::write(&path, "[ui]\ntheme = 'dark'\n").unwrap();
    let settings = Settings::load(&path).with_state(&state).with_data(&data);
    settings.declare(state_spec("ui.session"));
    settings.declare(data_spec("sample.saved"));
    let broken = "[ui\ntheme = ";
    std::fs::write(&path, broken).unwrap();
    let mut session = toml::Table::new();
    session.insert("panes".into(), toml::Value::Integer(2));
    settings.set("ui.session", toml::Value::Table(session));
    settings.set("sample.saved", searches(&["l'été « 2024 »"]));
    settings.save().unwrap();
    assert_eq!(
        table(&state)["ui"]["session"]["panes"].as_integer(),
        Some(2)
    );
    assert_eq!(
        table(&data)["sample"]["saved"],
        searches(&["l'été « 2024 »"])
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);

    // Another process saves a search: taken in, the settings file broken.
    std::fs::write(&data, "[sample]\nsaved = ['mine', 'theirs']\n").unwrap();
    assert_eq!(settings.reload(), Some(vec!["sample.saved".to_owned()]));
    assert_eq!(
        settings.get::<Vec<String>>("sample.saved"),
        Some(vec!["mine".to_owned(), "theirs".to_owned()])
    );

    // A setting's change is refused, what is kept apart saved first.
    settings.set("ui.theme", toml::Value::String("light".into()));
    settings.set("sample.saved", searches(&["after"]));
    let error = settings.save().unwrap_err().to_string();
    assert!(error.contains("is not valid"), "{error}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
    assert_eq!(table(&data)["sample"]["saved"], searches(&["after"]));
}

/// A running skwir follows its settings file: a value changed there
/// reaches its owner, and a plugin turned off there is turned off.
#[test]
fn a_running_skwir_follows_its_settings_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("skwir").join("settings.toml");
    let (_tmp, app, plugin) = fixture(Some(path.clone()));
    let until = |done: &dyn Fn() -> bool| {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(std::time::Instant::now() < deadline, "never happened");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    until(&|| app.settings.is_followed());
    let notified = plugin.0.load(Ordering::SeqCst);
    std::fs::write(&path, "[sample]\nengine = 'second'\n").unwrap();
    until(&|| app.settings.get::<String>("sample.engine").as_deref() == Some("second"));
    until(&|| plugin.0.load(Ordering::SeqCst) > notified);
    assert!(app.plugins.is_enabled("sample"));
    // Put in place whole, as Home Manager's activation does.
    let candidate = path.with_extension("toml.candidate");
    std::fs::write(
        &candidate,
        "[sample]\nengine = 'second'\n\n[plugins.sample]\nenabled = false\n",
    )
    .unwrap();
    std::fs::rename(&candidate, &path).unwrap();
    until(&|| !app.plugins.is_enabled("sample"));
}

fn state_spec(key: &str) -> SettingSpec {
    SettingSpec::state(
        key,
        Words::as_written("state"),
        toml::Value::Table(toml::Table::new()),
    )
}

fn table(path: &std::path::Path) -> toml::Table {
    std::fs::read_to_string(path).unwrap().parse().unwrap()
}

/// What skwir keeps of the window goes to the state file (ADR-056), never
/// to the settings file.
#[test]
fn the_window_s_state_is_kept_apart_from_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let (path, state) = (
        dir.path().join("settings.toml"),
        dir.path().join("state.toml"),
    );
    std::fs::write(&path, "[ui]\ntheme = 'dark'\n").unwrap();
    let settings = Settings::load(&path).with_state(&state);
    settings.declare(state_spec("ui.session"));
    settings.declare(state_spec("core.last_tabs"));
    let mut session = toml::Table::new();
    session.insert("panes".into(), toml::Value::Integer(3));
    settings.set("ui.session", toml::Value::Table(session));
    let mut tabs = toml::Table::new();
    tabs.insert("count".into(), toml::Value::Integer(1));
    settings.set("core.last_tabs", toml::Value::Table(tabs));
    settings.save().unwrap();
    let kept = table(&path);
    assert_eq!(kept["ui"]["theme"].as_str(), Some("dark"));
    assert!(!kept["ui"].as_table().unwrap().contains_key("session"));
    assert!(!kept.contains_key("core"));
    let saved = table(&state);
    assert_eq!(saved["ui"]["session"]["panes"].as_integer(), Some(3));
    assert_eq!(saved["core"]["last_tabs"]["count"].as_integer(), Some(1));
    // Read again, each from its file.
    let again = Settings::load(&path).with_state(&state);
    assert_eq!(again.get::<i64>("ui.session.panes"), Some(3));
    assert_eq!(again.get::<String>("ui.theme").as_deref(), Some("dark"));
}

/// A settings file linked from elsewhere (the user's own configuration)
/// is written where the link leads, and stays a link.
#[cfg(unix)]
#[test]
fn a_linked_settings_file_is_written_where_it_leads() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("dotfiles").join("skwir.toml");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, "[ui]\ntheme = 'dark'\n").unwrap();
    let path = dir.path().join("settings.toml");
    std::os::unix::fs::symlink(&real, &path).unwrap();
    let settings = Settings::load(&path);
    settings.set("ui.theme", toml::Value::String("light".into()));
    settings.save().unwrap();
    assert!(std::fs::symlink_metadata(&path).unwrap().is_symlink());
    assert_eq!(table(&real)["ui"]["theme"].as_str(), Some("light"));
}

/// A settings file that cannot be written (Home Manager's link into the
/// store): the window's state is still saved, and a change of a setting
/// says the settings are read-only, the file untouched.
#[cfg(unix)]
#[test]
fn read_only_settings_still_keep_the_window_s_state() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("store").join("settings.toml");
    std::fs::create_dir_all(store.parent().unwrap()).unwrap();
    std::fs::write(&store, "[ui]\ntheme = 'dark'\n").unwrap();
    std::fs::set_permissions(&store, std::fs::Permissions::from_mode(0o444)).unwrap();
    let path = dir.path().join("settings.toml");
    std::os::unix::fs::symlink(&store, &path).unwrap();
    let state = dir.path().join("state.toml");
    let settings = Settings::load(&path).with_state(&state);
    settings.declare(state_spec("ui.session"));
    assert!(settings.read_only());
    let mut session = toml::Table::new();
    session.insert("panes".into(), toml::Value::Integer(2));
    settings.set("ui.session", toml::Value::Table(session));
    settings.save().unwrap();
    assert_eq!(
        table(&state)["ui"]["session"]["panes"].as_integer(),
        Some(2)
    );
    settings.set("ui.theme", toml::Value::String("light".into()));
    let error = settings.save().unwrap_err().to_string();
    assert!(error.contains("cannot be written"), "{error}");
    assert!(std::fs::symlink_metadata(&path).unwrap().is_symlink());
    assert_eq!(table(&store)["ui"]["theme"].as_str(), Some("dark"));
    assert_eq!(
        settings.get::<String>("ui.theme").as_deref(),
        Some("dark"),
        "undone: what the file says"
    );
    // The state is saved still, the change refused not asked again.
    let mut session = toml::Table::new();
    session.insert("panes".into(), toml::Value::Integer(1));
    settings.set("ui.session", toml::Value::Table(session));
    settings.save().unwrap();
    assert_eq!(
        table(&state)["ui"]["session"]["panes"].as_integer(),
        Some(1)
    );
    assert_eq!(settings.get::<i64>("ui.session.panes"), Some(1));
    // Writable again for the temporary folder's removal.
    std::fs::set_permissions(&store, std::fs::Permissions::from_mode(0o644)).unwrap();
}

fn data_spec(key: &str) -> SettingSpec {
    SettingSpec::data(
        key,
        Words::as_written("made"),
        toml::Value::Array(Vec::new()),
    )
}

fn searches(names: &[&str]) -> toml::Value {
    toml::Value::Array(
        names
            .iter()
            .map(|name| toml::Value::String((*name).to_owned()))
            .collect(),
    )
}

/// What the user made in skwir (saved searches, pinned tags) is kept in
/// the data file, apart from the settings (ADR-057): kept when the settings
/// file cannot be written, a declared value there read until skwir keeps
/// its own.
#[cfg(unix)]
#[test]
fn what_the_user_made_is_kept_when_the_settings_are_read_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(
        &path,
        "[ui]\ntheme = 'dark'\n[sample]\nsaved = ['declared']\n",
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
    let data = dir.path().join("data").join("data.toml");
    let settings = Settings::load(&path).with_data(&data);
    settings.declare(data_spec("sample.saved"));
    assert!(settings.read_only());
    assert_eq!(
        settings.get::<Vec<String>>("sample.saved"),
        Some(vec!["declared".to_owned()]),
        "read where it was declared"
    );
    settings.set("sample.saved", searches(&["declared", "l'été « 2024 »"]));
    settings.save().unwrap();
    assert_eq!(
        table(&data)["sample"]["saved"],
        searches(&["declared", "l'été « 2024 »"])
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[ui]\ntheme = 'dark'\n[sample]\nsaved = ['declared']\n",
        "the settings file untouched"
    );
    // Read again: the data file's, over what the settings file declared.
    let again = Settings::load(&path).with_data(&data);
    assert_eq!(
        again.get::<Vec<String>>("sample.saved"),
        Some(vec!["declared".to_owned(), "l'été « 2024 »".to_owned()])
    );
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
}

/// The user's data goes to the data file, never to the settings file; a
/// change of the data file from outside (another skwir, `skwir cmd`) is
/// taken in, under what this process has not saved yet.
#[test]
fn the_user_s_data_is_kept_apart_and_followed() {
    let dir = tempfile::tempdir().unwrap();
    let (path, data) = (
        dir.path().join("settings.toml"),
        dir.path().join("data.toml"),
    );
    std::fs::write(&path, "[ui]\ntheme = 'dark'\n").unwrap();
    let settings = Settings::load(&path).with_data(&data);
    settings.declare(data_spec("sample.saved"));
    settings.declare(data_spec("sample.pinned"));
    settings.set("ui.theme", toml::Value::String("light".into()));
    settings.set("sample.saved", searches(&["old"]));
    settings.save().unwrap();
    let kept = table(&path);
    assert_eq!(kept["ui"]["theme"].as_str(), Some("light"));
    assert!(!kept.contains_key("sample"));
    assert_eq!(table(&data)["sample"]["saved"], searches(&["old"]));

    // Another process saves a search; this one pinned a tag, not saved.
    settings.set("sample.pinned", searches(&["work"]));
    std::fs::write(&data, "[sample]\nsaved = ['old', 'new']\n").unwrap();
    let keys = settings.reload().expect("followed");
    assert_eq!(keys, vec!["sample.saved".to_owned()]);
    assert_eq!(
        settings.get::<Vec<String>>("sample.saved"),
        Some(vec!["old".to_owned(), "new".to_owned()])
    );
    settings.save().unwrap();
    let both = table(&data);
    assert_eq!(both["sample"]["saved"], searches(&["old", "new"]));
    assert_eq!(both["sample"]["pinned"], searches(&["work"]));
}

/// A data file that is no TOML is the user's: set aside, never written
/// over, and said; skwir starts without it.
#[test]
fn an_unreadable_data_file_is_set_aside_and_said() {
    let dir = tempfile::tempdir().unwrap();
    let (path, data) = (
        dir.path().join("settings.toml"),
        dir.path().join("data.toml"),
    );
    std::fs::write(&data, "saved = [unclosed\n").unwrap();
    let settings = Settings::load(&path).with_data(&data);
    settings.declare(data_spec("sample.saved"));
    let problem = settings.take_problem().expect("said").english();
    assert!(problem.contains("saved searches"), "{problem}");
    assert!(problem.contains("data.toml.unreadable-"), "{problem}");
    let aside: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("data.toml.unreadable-"))
        .collect();
    assert_eq!(aside.len(), 1, "{aside:?}");
    assert_eq!(
        settings.get::<Vec<String>>("sample.saved"),
        Some(Vec::new()),
        "the default"
    );
    settings.set("sample.saved", searches(&["again"]));
    settings.save().unwrap();
    assert_eq!(table(&data)["sample"]["saved"], searches(&["again"]));
}

/// A data file that can be neither read nor set aside is never written,
/// and what it would hold never reaches the settings file either.
#[test]
fn the_user_s_data_never_falls_back_into_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let (path, data) = (
        dir.path().join("settings.toml"),
        dir.path().join("data.toml"),
    );
    // A folder where the file should be: it cannot be read.
    std::fs::create_dir(&data).unwrap();
    let settings = Settings::load(&path).with_data(&data);
    settings.declare(data_spec("sample.saved"));
    assert!(settings.take_problem().is_some(), "said");
    settings.set("sample.saved", searches(&["kept in memory"]));
    settings.set("ui.theme", toml::Value::String("dark".into()));
    settings.save().unwrap();
    assert!(!table(&path).contains_key("sample"), "not in the settings");
    assert!(data.is_dir(), "never written");
    assert_eq!(
        settings.get::<Vec<String>>("sample.saved"),
        Some(vec!["kept in memory".to_owned()])
    );
}

/// What is kept apart from the settings is no setting to declare: a
/// configuration that does is told so, in a note (it is read until skwir
/// keeps its own, never a problem the file would carry forever).
#[test]
fn what_is_kept_apart_is_no_setting_to_declare() {
    let settings = Settings::in_memory();
    settings.declare(data_spec("sample.saved"));
    settings.declare(state_spec("sample.session"));
    let table: toml::Table = "[sample]\nsaved = []\nsession = {}\n".parse().unwrap();
    let checked = settings.check(&table, &[]);
    assert!(checked.problems.is_empty(), "{checked:?}");
    let keys: Vec<&str> = checked.notes.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["sample.saved", "sample.session"], "{checked:?}");
    let notes = english(&checked.notes);
    assert!(notes[0].1.contains("data file"), "{checked:?}");
    assert!(notes[0].1.contains("until Skwir keeps"), "{checked:?}");
    assert!(notes[1].1.contains("state file"), "{checked:?}");
}

/// A key kept apart is its file's, whole: a table the settings file still
/// holds (an earlier skwir's, a hand's) is read only while the data or
/// state file has none, never merged with theirs. A colour taken away
/// stays away, after the load and after a save; the settings file is not
/// written.
#[test]
fn a_key_kept_apart_replaces_the_settings_file_s_copy_whole() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let data = dir.path().join("data.toml");
    let state = dir.path().join("state.toml");
    let declared = "[ui]\ntheme = 'dark'\n[sample.colors]\nfoo = 'red'\nbar = 'green'\n\
                    [sample.session]\nsplit = true\nview = 'list'\n[sample.unkept]\nold = 1\n";
    std::fs::write(&path, declared).unwrap();
    // The user took foo's colour away: the data file no longer has it.
    std::fs::write(&data, "[sample.colors]\nbar = 'blue'\n").unwrap();
    std::fs::write(&state, "[sample.session]\nview = 'grid'\n").unwrap();
    let settings = Settings::load(&path).with_state(&state).with_data(&data);
    let colors = SettingSpec::data(
        "sample.colors",
        Words::as_written("colours"),
        toml::Value::Table(toml::Table::new()),
    );
    settings.declare(colors.clone());
    settings.declare(state_spec("sample.session"));
    settings.declare(SettingSpec::data(
        "sample.unkept",
        Words::as_written("nothing kept yet"),
        toml::Value::Table(toml::Table::new()),
    ));
    let read = |settings: &Settings, key: &str| settings.get::<toml::Value>(key).unwrap();
    let only = |text: &str| text.parse::<toml::Table>().map(toml::Value::Table).unwrap();
    assert_eq!(read(&settings, "sample.colors"), only("bar = 'blue'"));
    assert_eq!(read(&settings, "sample.session"), only("view = 'grid'"));
    assert_eq!(
        read(&settings, "sample.unkept"),
        only("old = 1"),
        "read from the settings until skwir keeps its own"
    );
    // Declared again (its plugin turned on again): still the data file's.
    settings.declare(colors);
    assert_eq!(read(&settings, "sample.colors"), only("bar = 'blue'"));

    settings.set("ui.theme", toml::Value::String("light".into()));
    settings.set("sample.colors", only("bar = 'blue'\nbaz = 'red'"));
    settings.save().unwrap();
    assert_eq!(
        read(&settings, "sample.colors"),
        only("bar = 'blue'\nbaz = 'red'"),
        "after the save, foo stays away"
    );
    assert_eq!(read(&settings, "sample.session"), only("view = 'grid'"));
    assert_eq!(
        table(&data)["sample"]["colors"],
        only("bar = 'blue'\nbaz = 'red'")
    );
    let file = table(&path);
    assert_eq!(file["ui"]["theme"].as_str(), Some("light"));
    assert_eq!(
        file["sample"]["colors"],
        only("foo = 'red'\nbar = 'green'"),
        "the settings file's copy is left as it was"
    );

    // Read again from the files; then the data file changed from outside.
    let again = Settings::load(&path).with_state(&state).with_data(&data);
    again.declare(SettingSpec::data(
        "sample.colors",
        Words::as_written("colours"),
        toml::Value::Table(toml::Table::new()),
    ));
    again.declare(state_spec("sample.session"));
    assert_eq!(
        read(&again, "sample.colors"),
        only("bar = 'blue'\nbaz = 'red'")
    );
    assert_eq!(read(&again, "sample.session"), only("view = 'grid'"));
    std::fs::write(&data, "[sample.colors]\nbaz = 'red'\n").unwrap();
    assert_eq!(again.reload(), Some(vec!["sample.colors".to_owned()]));
    assert_eq!(read(&again, "sample.colors"), only("baz = 'red'"));

    // The settings file's copy is noted as one never read now.
    let checked = again.check(&file, &[]);
    let note = checked
        .notes
        .iter()
        .find(|(key, _)| key == "sample.colors")
        .map(|(_, note)| note.english())
        .unwrap_or_default();
    assert!(note.contains("never this one"), "{checked:?}");
}

/// Settings read from a file are checked as the dialog checks what is
/// typed: their kind, then their choices and ranges; a key no setting has
/// under an owner that declares some is a problem, one under an owner
/// nothing declares only a note; a plugin's `enabled`, against the plugins.
#[test]
fn settings_from_a_file_are_checked_as_the_dialog_checks_them() {
    let (_tmp, app, _plugin) = fixture(None);
    let table: toml::Table = r#"
        [sample]
        engine = 'third'
        budget = 5000
        enabled = 'yes'
        engin = 'first'
        path = "/example/reader's library.so"
        [core]
        startup = 'last'
        [elsewhere]
        thing = 1
        [plugins.sample]
        enabled = 'no'
        [plugins.ghost]
        enabled = true
    "#
    .parse()
    .unwrap();
    // Choices found where skwir runs (a user's themes): another value is
    // noted, never refused.
    app.settings.declare(
        SettingSpec::choice(
            "sample.theme",
            Words::as_written("Theme"),
            "theme",
            "default",
            &[("default", "Default")],
        )
        .more_choices(Words::as_written("the themes you added")),
    );
    let mut table = table;
    table["sample"]
        .as_table_mut()
        .unwrap()
        .insert("theme".into(), toml::Value::String("Mine".into()));
    let plugins = vec!["sample".to_owned()];
    let checked = app.settings.check(&table, &plugins);
    let keys: Vec<&str> = checked.problems.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        keys,
        [
            "plugins.sample.enabled",
            "sample.budget",
            "sample.enabled",
            "sample.engin",
            "sample.engine",
        ]
    );
    let said = |key: &str| {
        checked
            .problems
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, problem)| problem.english())
            .unwrap()
    };
    assert_eq!(said("sample.engine"), "choose one of first or second");
    assert_eq!(said("sample.budget"), "enter a whole number from 4 to 4096");
    assert_eq!(said("sample.enabled"), "expected true or false, not text");
    assert_eq!(said("sample.engin"), "no such setting");
    let noted: Vec<&str> = checked.notes.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        noted,
        ["elsewhere", "plugins.ghost", "sample.theme"],
        "an owner noted once"
    );

    // Through the command, as agents and scripts ask: what is wrong fails.
    let asked = app.dispatch(&Invocation::with_args(
        "settings.check",
        &serde_json::json!({ "settings": { "sample": { "engine": "third" } } }),
    ));
    let error = asked.err().unwrap().to_string();
    assert!(error.contains("sample.engine: choose one of"), "{error}");
    let Outcome::Value(fine) = app
        .dispatch(&Invocation::with_args(
            "settings.check",
            &serde_json::json!({ "settings": { "sample": { "engine": "second" } } }),
        ))
        .unwrap()
    else {
        panic!("expected a value")
    };
    assert_eq!(fine["problems"], serde_json::json!([]));

    // A file named is read only if it is a regular file, and not too
    // large to be one: a pipe or a device is never opened.
    let dir = tempfile::tempdir().unwrap();
    let check = |path: &std::path::Path| {
        app.dispatch(&Invocation::with_args(
            "settings.check",
            &serde_json::json!({ "file": path }),
        ))
        .err()
        .map(|error| error.to_string())
    };
    let named = dir.path().join("it's settings.toml");
    std::fs::write(&named, "[sample]\nengine = 'second'\n").unwrap();
    assert_eq!(check(&named), None);
    let large = dir.path().join("large.toml");
    std::fs::File::create(&large)
        .unwrap()
        .set_len(64 << 20)
        .unwrap();
    assert!(check(&large).is_some_and(|e| e.contains("cannot be read")));
    assert!(check(dir.path()).is_some_and(|e| e.contains("cannot be read")));
    #[cfg(unix)]
    {
        let fifo = dir.path().join("a pipe.toml");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        assert!(check(&fifo).is_some_and(|e| e.contains("cannot be read")));
    }
}
