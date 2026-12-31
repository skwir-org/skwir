//! Plugins in groups (ADR-153): a plugin is on when its own tick and its
//! group's switch both are; a switch never turns on a plugin off by
//! default; Essentials has none. Synthetic plugins over isolated files.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use skwir_core::App;
use skwir_core::app::AppConfig;
use skwir_core::command::Invocation;
use skwir_core::plugin::{Group, Plugin};
use skwir_core::settings::Settings;
use skwir_core::words::Words;

/// A plugin that counts how often it was registered and turned off.
struct Sample {
    id: &'static str,
    group: Group,
    by_default: bool,
    registered: AtomicUsize,
    disabled: AtomicUsize,
}

impl Sample {
    fn new(id: &'static str, group: Group, by_default: bool) -> Arc<Self> {
        Arc::new(Self {
            id,
            group,
            by_default,
            registered: AtomicUsize::new(0),
            disabled: AtomicUsize::new(0),
        })
    }
}

impl Plugin for Sample {
    fn id(&self) -> &'static str {
        self.id
    }
    fn title(&self) -> Words {
        Words::as_written(self.id)
    }
    fn group(&self) -> Option<Group> {
        Some(self.group)
    }
    fn enabled_by_default(&self) -> bool {
        self.by_default
    }
    fn register(&self, _app: &App) {
        self.registered.fetch_add(1, Ordering::SeqCst);
    }
    fn on_disable(&self, _app: &App) {
        self.disabled.fetch_add(1, Ordering::SeqCst);
    }
}

struct Fixture {
    _tmp: tempfile::TempDir,
    path: std::path::PathBuf,
    app: Arc<App>,
    reader: Arc<Sample>,
    keys: Arc<Sample>,
    tool: Arc<Sample>,
}

/// A documents plugin on by default, one off by default (a key scheme's
/// kind), and a plugin of another group, over a settings file of their own.
fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("skwir").join("settings.toml");
    let mut config = AppConfig::ephemeral(tmp.path().join("state"));
    config.settings_path = Some(path.clone());
    let app = App::new(config).unwrap();
    let reader = Sample::new("reader", Group::Documents, true);
    let keys = Sample::new("keys", Group::Documents, false);
    let tool = Sample::new("tool", Group::Tools, true);
    for plugin in [&reader, &keys, &tool] {
        app.plugins.add(Arc::clone(plugin) as Arc<dyn Plugin>, &app);
    }
    Fixture {
        _tmp: tmp,
        path,
        app,
        reader,
        keys,
        tool,
    }
}

fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "{what}: never happened");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A group switched off turns its plugins off and keeps their ticks; a tick
/// changed meanwhile is kept and counts once the group is on again; a
/// plugin off by default stays off through it all.
#[test]
fn a_group_switched_off_turns_its_plugins_off_and_keeps_their_ticks() {
    let f = fixture();
    let app = &f.app;
    assert!(app.plugins.is_enabled("reader"));
    assert!(!app.plugins.is_enabled("keys"));

    assert!(app.plugins.set_group(Group::Documents, false, app));
    assert!(!app.plugins.is_enabled("reader"), "off with its group");
    assert!(app.plugins.is_ticked("reader"), "its tick kept");
    assert_eq!(f.reader.disabled.load(Ordering::SeqCst), 1);
    assert!(app.plugins.is_enabled("tool"), "another group's untouched");
    assert_eq!(
        app.settings.get::<bool>("plugin_groups.documents.enabled"),
        Some(false)
    );
    assert!(!app.registry.gate().is_open("reader"), "its gate closed");

    // Ticked while the group is off: kept, still off.
    assert!(app.plugins.set_enabled("keys", true, app));
    assert!(app.plugins.is_ticked("keys"));
    assert!(!app.plugins.is_enabled("keys"));
    assert_eq!(f.keys.registered.load(Ordering::SeqCst), 0);
    // Unticked while the group is off.
    assert!(app.plugins.set_enabled("reader", false, app));
    assert_eq!(
        f.reader.disabled.load(Ordering::SeqCst),
        1,
        "no second turn"
    );

    assert!(app.plugins.set_group(Group::Documents, true, app));
    assert!(
        app.plugins.is_enabled("keys"),
        "ticked while off: on with its group"
    );
    assert!(
        !app.plugins.is_enabled("reader"),
        "unticked while off: stays off"
    );
    assert_eq!(f.keys.registered.load(Ordering::SeqCst), 1);

    let listed = app.plugins.list();
    let reader = listed.iter().find(|p| p.id == "reader").unwrap();
    assert!(!reader.ticked && !reader.enabled && reader.group_enabled);
    assert_eq!(reader.group, Some(Group::Documents));
    assert_eq!(f.tool.disabled.load(Ordering::SeqCst), 0);
}

/// A switch never turns on a plugin off by default: switched off and on,
/// a group leaves it as its own tick says.
#[test]
fn no_switch_turns_on_a_plugin_off_by_default() {
    let f = fixture();
    let app = &f.app;
    for on in [false, true, false, true] {
        app.plugins.set_group(Group::Documents, on, app);
        assert!(!app.plugins.is_enabled("keys"));
    }
    assert_eq!(f.keys.registered.load(Ordering::SeqCst), 0);
    assert_eq!(
        f.reader.registered.load(Ordering::SeqCst),
        3,
        "on, then twice again"
    );
}

/// Essentials has no switch: the host refuses it, and so does the command.
#[test]
fn essentials_has_no_switch() {
    let f = fixture();
    let app = &f.app;
    assert!(!app.plugins.set_group(Group::Essentials, false, app));
    assert!(
        app.settings
            .get::<bool>("plugin_groups.essentials.enabled")
            .is_none()
    );
    assert!(
        app.dispatch(&Invocation::with_args(
            "plugins.set_group",
            &serde_json::json!({"group": "essentials", "enabled": false}),
        ))
        .is_err()
    );
    assert!(
        app.dispatch(&Invocation::with_args(
            "plugins.set_group",
            &serde_json::json!({"group": "previews", "enabled": false}),
        ))
        .is_err(),
        "no such group"
    );
}

/// Without a window (`skwir cmd`), the command switches the group and
/// answers once the choice is saved: the process may end then.
#[test]
fn a_group_switched_by_a_script_is_saved_before_it_answers() {
    let f = fixture();
    f.app
        .dispatch(&Invocation::with_args(
            "plugins.set_group",
            &serde_json::json!({"group": "documents", "enabled": false}),
        ))
        .unwrap();
    assert!(!f.app.plugins.is_enabled("reader"));
    let saved = Settings::load(&f.path);
    assert_eq!(
        saved.get::<bool>("plugin_groups.documents.enabled"),
        Some(false)
    );
}

/// A running skwir follows its settings file: a group switched there (by
/// hand, by Home Manager, by another skwir) turns its plugins off, and
/// back on.
#[test]
fn a_group_switched_in_the_file_reaches_the_host() {
    let f = fixture();
    let app = &f.app;
    until("followed", || app.settings.is_followed());
    std::fs::write(&f.path, "[plugin_groups.documents]\nenabled = false\n").unwrap();
    until("the group off", || !app.plugins.is_enabled("reader"));
    assert!(app.plugins.is_enabled("tool"));
    std::fs::write(&f.path, "[plugin_groups.documents]\nenabled = true\n").unwrap();
    until("the group on", || app.plugins.is_enabled("reader"));
}

/// A settings file's groups are checked as its plugins are: a switch is a
/// table of `enabled`, a boolean; Essentials has none; a group Skwir does
/// not have is only noted.
#[test]
fn a_settings_file_s_groups_are_checked() {
    let f = fixture();
    let check = |text: &str| {
        let table: toml::Table = text.parse().unwrap();
        f.app.settings.check(&table, &["reader".to_owned()])
    };
    let fine = check("[plugin_groups.documents]\nenabled = false\n");
    assert!(
        fine.problems.is_empty() && fine.notes.is_empty(),
        "{fine:?}"
    );
    let essentials = check("[plugin_groups.essentials]\nenabled = false\n");
    assert_eq!(essentials.problems.len(), 1, "{essentials:?}");
    let typed = check("[plugin_groups.documents]\nenabled = 'no'\nopen = true\n");
    assert_eq!(typed.problems.len(), 2, "{typed:?}");
    let flat = check("[plugin_groups]\ndocuments = false\n");
    assert_eq!(flat.problems.len(), 1, "{flat:?}");
    let unknown = check("[plugin_groups.previews]\nenabled = false\n");
    assert!(unknown.problems.is_empty(), "{unknown:?}");
    assert_eq!(unknown.notes.len(), 1, "{unknown:?}");
}

/// One start of the window over the same files: stock taken, the plugins
/// added, what was found kept and saved.
struct Start {
    app: Arc<App>,
}

fn start(dir: &std::path::Path, running: &str, plugins: &[Arc<Sample>]) -> Start {
    let mut config = AppConfig::ephemeral(dir.join("cache"));
    config.settings_path = Some(dir.join("settings.toml"));
    config.state_path = Some(dir.join("state.toml"));
    let app = App::new(config).unwrap();
    app.plugins.take_stock(&app, running);
    for plugin in plugins {
        app.plugins.add(Arc::clone(plugin) as Arc<dyn Plugin>, &app);
    }
    app.plugins.found_all(&app);
    // What was found and decided is saved on a worker: waited for here, as
    // the next start reads it.
    let state = dir.join("state.toml");
    until("the record saved", || {
        std::fs::read_to_string(&state).is_ok_and(|text| text.contains("plugins_known"))
    });
    app.settings.save().unwrap();
    Start { app }
}

/// A start without the window (`skwir cmd`, `skwir view`, `skwir index`)
/// of `running` over the files in `dir`: it decides in memory alone. Its
/// one test makes a settings file read-only by its mode, Unix's alone.
#[cfg(unix)]
fn apart(dir: &std::path::Path, running: &str, plugins: &[Arc<Sample>]) -> Arc<App> {
    let mut config = AppConfig::ephemeral(dir.join("cache"));
    config.settings_path = Some(dir.join("settings.toml"));
    config.state_path = Some(dir.join("state.toml"));
    let app = App::new(config).unwrap();
    app.plugins.take_stock_apart(&app, running);
    for plugin in plugins {
        app.plugins.add(Arc::clone(plugin) as Arc<dyn Plugin>, &app);
    }
    app.plugins.found_all(&app);
    app
}

fn plugin_info(app: &App, id: &str) -> skwir_core::plugin::PluginInfo {
    app.plugins
        .list()
        .into_iter()
        .find(|plugin| plugin.id == id)
        .unwrap()
}

/// The start that first keeps the record (a new user's, or the first
/// after the update that brings it) records everything as known: nothing
/// is an addition, nothing New, nothing written in the settings, whatever
/// `core.later_plugins` says.
#[test]
fn the_first_record_adds_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(
        tmp.path().join("settings.toml"),
        "[core]\nlater_plugins = false\n",
    )
    .unwrap();
    let reader = Sample::new("reader", Group::Documents, true);
    let first = start(tmp.path(), "0.8.0", &[Arc::clone(&reader)]);
    assert!(first.app.plugins.is_enabled("reader"));
    assert!(!plugin_info(&first.app, "reader").new);
    assert!(
        Group::ALL
            .iter()
            .all(|group| !first.app.plugins.group_is_new(*group))
    );
    let settings = std::fs::read_to_string(tmp.path().join("settings.toml")).unwrap();
    assert!(
        !settings.contains("[plugins") && !settings.contains("[plugin_groups"),
        "nothing decided: {settings}"
    );
}

/// What a later version adds, with `core.later_plugins` on (the default):
/// it comes on, marked New while that version runs, and is New no more
/// under the next.
#[test]
fn what_a_later_version_adds_comes_on_by_default_marked_new() {
    let tmp = tempfile::tempdir().unwrap();
    let reader = Sample::new("reader", Group::Documents, true);
    start(tmp.path(), "0.8.0", &[Arc::clone(&reader)]);
    let added = Sample::new("added", Group::Documents, true);
    let next = start(
        tmp.path(),
        "0.9.0",
        &[Arc::clone(&reader), Arc::clone(&added)],
    );
    assert!(next.app.plugins.is_enabled("added"));
    assert!(plugin_info(&next.app, "added").new);
    assert!(!plugin_info(&next.app, "reader").new);
    drop(next);
    let later = start(tmp.path(), "0.10.0", &[reader, added]);
    assert!(
        !plugin_info(&later.app, "added").new,
        "New only where it came"
    );
}

/// A plugin known before under another id (`Plugin::former_ids`).
struct Renamed(Arc<Sample>);
impl Plugin for Renamed {
    fn id(&self) -> &'static str {
        "new-name"
    }
    fn former_ids(&self) -> &'static [&'static str] {
        &["old-name"]
    }
    fn title(&self) -> Words {
        Words::as_written("renamed")
    }
    fn group(&self) -> Option<Group> {
        Some(Group::Tools)
    }
    fn register(&self, app: &App) {
        self.0.register(app);
    }
}

/// With `core.later_plugins` off (ADR-153, 3's table): an addition to a
/// group that is on is written unticked; one to a group that is off waits
/// for its group, on with it; Essentials' comes; one off by default stays
/// off, unwritten; a group the record does not name is switched off; a
/// plugin known under a former id is no addition.
#[test]
fn what_a_later_version_adds_is_left_off_as_the_switch_says() {
    let tmp = tempfile::tempdir().unwrap();
    let reader = Sample::new("reader", Group::Documents, true);
    let player = Sample::new("player", Group::Media, true);
    let renamed_before = Sample::new("old-name", Group::Tools, true);
    start(
        tmp.path(),
        "0.8.0",
        &[Arc::clone(&reader), Arc::clone(&player), renamed_before],
    );
    // The user's choices since: later additions off, Audio and video off;
    // and a record that names no Finding group, as one a version before it
    // left.
    let settings = tmp.path().join("settings.toml");
    std::fs::write(
        &settings,
        "[core]\nlater_plugins = false\n\n[plugin_groups.media]\nenabled = false\n",
    )
    .unwrap();
    let state = tmp.path().join("state.toml");
    let text = std::fs::read_to_string(&state).unwrap();
    let mut table: toml::Table = text.parse().unwrap();
    table["core"]["plugins_known"]["groups"]
        .as_table_mut()
        .unwrap()
        .remove("finding");
    std::fs::write(&state, toml::to_string(&table).unwrap()).unwrap();

    let to_documents = Sample::new("to-documents", Group::Documents, true);
    let to_media = Sample::new("to-media", Group::Media, true);
    let to_essentials = Sample::new("to-essentials", Group::Essentials, true);
    let keys = Sample::new("keys", Group::Documents, false);
    let mut config = AppConfig::ephemeral(tmp.path().join("cache"));
    config.settings_path = Some(settings.clone());
    config.state_path = Some(state.clone());
    let app = App::new(config).unwrap();
    app.plugins.take_stock(&app, "0.9.0");
    for plugin in [
        &reader,
        &player,
        &to_documents,
        &to_media,
        &to_essentials,
        &keys,
    ] {
        app.plugins.add(Arc::clone(plugin) as Arc<dyn Plugin>, &app);
    }
    app.plugins.add(
        Arc::new(Renamed(Sample::new("new-name", Group::Tools, true))),
        &app,
    );
    app.plugins.found_all(&app);

    assert!(!app.plugins.is_enabled("to-documents"), "written unticked");
    assert_eq!(
        app.settings.get::<bool>("plugins.to-documents.enabled"),
        Some(false)
    );
    assert!(plugin_info(&app, "to-documents").new);
    assert!(!app.plugins.is_enabled("to-media"), "off with its group");
    assert_eq!(
        app.settings.get::<bool>("plugins.to-media.enabled"),
        None,
        "not written"
    );
    assert!(app.plugins.is_enabled("to-essentials"), "Essentials come");
    assert_eq!(
        app.settings.get::<bool>("plugins.keys.enabled"),
        None,
        "off already"
    );
    assert!(
        app.plugins.is_enabled("new-name"),
        "known under its former id"
    );
    assert!(!plugin_info(&app, "new-name").new);
    assert_eq!(
        app.settings.get::<bool>("plugin_groups.finding.enabled"),
        Some(false),
        "a group the record does not name, switched off"
    );
    assert!(app.plugins.group_is_new(Group::Finding));
    assert!(!app.plugins.group_is_new(Group::Documents));
    // The group that was off, switched on: its addition comes on with it.
    assert!(app.plugins.set_group(Group::Media, true, &app));
    assert!(app.plugins.is_enabled("to-media"));
}

/// The record as the state file holds it: its plugins' and groups' ids.
#[cfg(unix)]
fn recorded(dir: &std::path::Path) -> (Vec<String>, Vec<String>) {
    let text = std::fs::read_to_string(dir.join("state.toml")).unwrap();
    let table: toml::Table = text.parse().unwrap();
    let ids = |of: &str| {
        table["core"]["plugins_known"][of]
            .as_table()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    };
    (ids("plugins"), ids("groups"))
}

/// A settings file that cannot be written (Home Manager's) still has what
/// later versions add left off as it says (ADR-153, 3, amended): decided
/// in memory at each start, nothing written in it, the addition left out
/// of the record (New until then) until a start that can write it; the
/// first record adds nothing there too.
#[cfg(unix)]
#[test]
fn a_settings_file_that_cannot_be_written_decides_in_memory_at_each_start() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let settings = tmp.path().join("settings.toml");
    let declared = "[core]\nlater_plugins = false\n";
    std::fs::write(&settings, declared).unwrap();
    let mode = |mode| {
        std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    mode(0o444);
    let reader = Sample::new("reader", Group::Documents, true);
    let first = start(tmp.path(), "0.8.0", &[Arc::clone(&reader)]);
    assert!(!first.app.settings.writable());
    assert!(
        first.app.plugins.is_enabled("reader"),
        "the first adds nothing"
    );
    drop(first);
    // A record that names no Finding group, as one a version before it left.
    let state = tmp.path().join("state.toml");
    let mut table: toml::Table = std::fs::read_to_string(&state).unwrap().parse().unwrap();
    table["core"]["plugins_known"]["groups"]
        .as_table_mut()
        .unwrap()
        .remove("finding");
    std::fs::write(&state, toml::to_string(&table).unwrap()).unwrap();

    let added = Sample::new("added", Group::Documents, true);
    let jump = Sample::new("jump", Group::Finding, true);
    let plugins = [Arc::clone(&reader), Arc::clone(&added), Arc::clone(&jump)];
    for running in ["0.9.0", "0.9.0", "0.10.0"] {
        let next = start(tmp.path(), running, &plugins);
        let app = &next.app;
        assert!(app.plugins.is_enabled("reader"));
        assert!(!app.plugins.is_enabled("added"), "{running}: held off");
        assert!(!app.plugins.is_ticked("added"));
        assert!(plugin_info(app, "added").new, "{running}: New until kept");
        assert_eq!(app.settings.get::<bool>("plugins.added.enabled"), None);
        assert!(!app.plugins.is_enabled("jump"), "off with its group");
        let finding = app
            .plugins
            .groups(app, false)
            .into_iter()
            .find(|group| group.id == Group::Finding)
            .unwrap();
        assert_eq!(finding.switch, Some(false), "{running}: switched off");
        assert!(app.plugins.group_is_new(Group::Finding));
        drop(next);
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), declared);
        let (plugins, groups) = recorded(tmp.path());
        assert!(!plugins.contains(&"added".to_owned()), "{plugins:?}");
        assert!(plugins.contains(&"jump".to_owned()), "waits for its group");
        assert!(!groups.contains(&"finding".to_owned()), "{groups:?}");
    }

    // A start that can write keeps the decision, and records it.
    mode(0o644);
    let kept = start(tmp.path(), "0.11.0", &plugins);
    assert!(!kept.app.plugins.is_enabled("added"));
    drop(kept);
    let written: toml::Table = std::fs::read_to_string(&settings).unwrap().parse().unwrap();
    assert_eq!(
        written["plugins"]["added"]["enabled"].as_bool(),
        Some(false)
    );
    assert_eq!(
        written["plugin_groups"]["finding"]["enabled"].as_bool(),
        Some(false)
    );
    let (plugins, groups) = recorded(tmp.path());
    assert!(plugins.contains(&"added".to_owned()));
    assert!(groups.contains(&"finding".to_owned()));
}

const WAIT: Duration = Duration::from_secs(10);

/// The window's start over files of its own (`settings` written first, if
/// any), with a documents plugin and a tool, taking stock as the window
/// does.
fn window_start(
    dir: &std::path::Path,
    settings: Option<&str>,
    plugins: &[Arc<Sample>],
) -> Arc<App> {
    let path = dir.join("settings.toml");
    if let Some(text) = settings {
        std::fs::write(&path, text).unwrap();
    }
    let mut config = AppConfig::ephemeral(dir.join("cache"));
    config.settings_path = Some(path);
    config.state_path = Some(dir.join("state.toml"));
    let app = App::new(config).unwrap();
    app.plugins.take_stock(&app, "0.8.0");
    for plugin in plugins {
        app.plugins.add(Arc::clone(plugin) as Arc<dyn Plugin>, &app);
    }
    app.plugins.found_all(&app);
    assert!(app.scheduler.wait_idle(WAIT));
    app
}

fn two() -> Vec<Arc<Sample>> {
    vec![
        Sample::new("reader", Group::Documents, true),
        Sample::new("tool", Group::Tools, true),
    ]
}

/// A window of the user's own comes to the front: what it was asked.
fn look(app: &App) -> Vec<skwir_core::app::Notification> {
    let window = app.workspace.read().active_window_id();
    app.set_window_focused(window, true);
    assert!(app.scheduler.wait_idle(WAIT));
    app.take_notifications()
        .into_iter()
        .filter(|notification| {
            notification.stays && notification.owner.as_deref() == Some("plugins")
        })
        .collect()
}

/// With no choice of plugins in the settings, the window's start asks
/// once how much of Skwir to use, at the first look: three answers, the
/// last opening the Plugins page. A second look asks nothing; counted
/// asked once a window draws it, another start on the same files asks
/// nothing either.
#[test]
fn asked_once_where_nothing_was_chosen() {
    let tmp = tempfile::tempdir().unwrap();
    let app = window_start(tmp.path(), None, &two());
    let asked = look(&app);
    assert_eq!(asked.len(), 1, "asked once");
    let commands: Vec<String> = asked[0]
        .actions
        .iter()
        .map(|action| action.command.name.to_string())
        .collect();
    assert_eq!(
        commands,
        ["plugins.answer", "plugins.answer", "ui.settings"]
    );
    assert!(asked[0].actions.iter().all(|action| action.answers));
    assert_ne!(
        app.settings.get::<bool>("core.plugins_asked"),
        Some(true),
        "not counted before a window draws it"
    );
    assert!(look(&app).is_empty(), "a second look asks nothing");
    app.question_drawn("plugins", asked[0].question.unwrap());
    assert!(app.scheduler.wait_idle(WAIT));
    assert_eq!(app.settings.get::<bool>("core.plugins_asked"), Some(true));
    drop(app);
    let again = window_start(tmp.path(), None, &two());
    assert!(look(&again).is_empty(), "nor does another start");
}

/// Asked but never drawn (it waited behind another question, and its
/// window went), the question is not counted asked: the next start asks it
/// again, and counts it once drawn there.
#[test]
fn asked_again_where_it_was_never_drawn() {
    let tmp = tempfile::tempdir().unwrap();
    let app = window_start(tmp.path(), None, &two());
    let asked = look(&app);
    assert_eq!(asked.len(), 1);
    drop(app);
    let again = window_start(tmp.path(), None, &two());
    let asked_again = look(&again);
    assert_eq!(asked_again.len(), 1, "asked again");
    again.question_drawn("plugins", asked_again[0].question.unwrap());
    assert!(again.scheduler.wait_idle(WAIT));
    assert_eq!(again.settings.get::<bool>("core.plugins_asked"), Some(true));
}

/// Someone who made any choice of plugins knows the Plugins page: a tick,
/// a switch or `core.later_plugins` in the settings, and nothing is asked.
#[test]
fn not_asked_of_one_who_chose() {
    for chose in [
        "[plugins.reader]\nenabled = true\n",
        "[plugin_groups.media]\nenabled = true\n",
        "[core]\nlater_plugins = true\n",
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let app = window_start(tmp.path(), Some(chose), &two());
        assert!(look(&app).is_empty(), "{chose}");
    }
}

/// Only the window's start asks (not a viewer's program, nor a script's),
/// and only where there is something to choose.
#[test]
fn not_asked_without_the_window_s_start_or_a_choice() {
    let tmp = tempfile::tempdir().unwrap();
    let mut config = AppConfig::ephemeral(tmp.path().join("cache"));
    config.settings_path = Some(tmp.path().join("settings.toml"));
    let app = App::new(config).unwrap();
    for plugin in two() {
        app.plugins.add(plugin as Arc<dyn Plugin>, &app);
    }
    assert!(look(&app).is_empty(), "no stock taken");

    let essentials = tempfile::tempdir().unwrap();
    let app = window_start(
        essentials.path(),
        None,
        &[Sample::new("browse", Group::Essentials, true)],
    );
    assert!(look(&app).is_empty(), "nothing to choose");
}

/// A settings file that cannot be written cannot keep the answer: nothing
/// is asked.
#[cfg(unix)]
#[test]
fn not_asked_where_the_answer_cannot_be_kept() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("settings.toml");
    std::fs::write(&path, "").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
    let app = window_start(tmp.path(), None, &two());
    assert!(look(&app).is_empty());
}

/// The answers (ADR-153, 6): Essentials only switches every group and
/// what later versions add off, and says so with an Undo that keeps
/// everything again; Keep everything writes them on. No tick is set.
#[test]
fn each_answer_writes_the_switches() {
    let tmp = tempfile::tempdir().unwrap();
    let plugins = two();
    let app = window_start(tmp.path(), None, &plugins);
    assert_eq!(look(&app).len(), 1);
    skwir_core::scheduler::mark_window_thread(&app.scheduler);
    app.dispatch(&Invocation::with_args(
        "plugins.answer",
        &serde_json::json!({"keep": "essentials"}),
    ))
    .unwrap();
    assert!(app.scheduler.wait_idle(WAIT));
    assert!(!app.plugins.is_enabled("reader") && !app.plugins.is_enabled("tool"));
    assert_eq!(app.settings.get::<bool>("core.later_plugins"), Some(false));
    assert_eq!(
        app.settings.get::<bool>("plugin_groups.tools.enabled"),
        Some(false)
    );
    assert!(
        app.settings.stored::<toml::Value>("plugins").is_none(),
        "no tick"
    );
    let said = app.take_notifications();
    let undo = said
        .iter()
        .flat_map(|notification| &notification.actions)
        .find(|action| &*action.command.name == "plugins.answer")
        .expect("an Undo");
    assert_eq!(undo.command.args["keep"], "everything");
    app.dispatch(&undo.command).unwrap();
    assert!(app.scheduler.wait_idle(WAIT));
    assert!(app.plugins.is_enabled("reader") && app.plugins.is_enabled("tool"));
    assert_eq!(app.settings.get::<bool>("core.later_plugins"), Some(true));
    let saved = Settings::load(tmp.path().join("settings.toml"));
    assert_eq!(
        saved.get::<bool>("plugin_groups.documents.enabled"),
        Some(true)
    );
}

/// A choice of plugins made while the question waits (a tick turned on
/// the Plugins page) makes it moot: it goes unseen.
#[test]
fn a_choice_made_takes_the_question_back() {
    let tmp = tempfile::tempdir().unwrap();
    let app = window_start(tmp.path(), None, &two());
    let window = app.workspace.read().active_window_id();
    app.set_window_focused(window, true);
    assert!(app.scheduler.wait_idle(WAIT));
    assert!(app.plugins.set_enabled("tool", false, &app));
    let asked: Vec<_> = app
        .take_notifications()
        .into_iter()
        .filter(|notification| notification.owner.as_deref() == Some("plugins"))
        .collect();
    assert!(asked.is_empty(), "{asked:?}");
    // Drawn by a window that took it before (the first question this app
    // asked), it no longer stands: nothing is counted.
    app.question_drawn("plugins", 1);
    assert!(app.scheduler.wait_idle(WAIT));
    assert_ne!(app.settings.get::<bool>("core.plugins_asked"), Some(true));
}

/// `plugins.groups` lists every group: its switch (none for Essentials),
/// how many of its plugins are on, whether it is new, and what it lacks,
/// probed where it is asked off the window's thread.
#[test]
fn every_group_is_listed_with_its_switch_and_counts() {
    let f = fixture();
    f.app.plugins.set_group(Group::Documents, false, &f.app);
    let skwir_core::command::Outcome::Value(groups) = f
        .app
        .dispatch(&Invocation::with_args(
            "plugins.groups",
            &serde_json::json!({}),
        ))
        .unwrap()
    else {
        panic!("a value")
    };
    let groups = groups.as_array().unwrap();
    assert_eq!(groups.len(), Group::ALL.len());
    let of = |id: &str| groups.iter().find(|group| group["id"] == id).unwrap();
    assert!(of("essentials")["switch"].is_null());
    assert_eq!(of("documents")["switch"], false);
    assert_eq!(of("documents")["on"], 0);
    assert_eq!(of("documents")["of"], 2);
    assert_eq!(of("tools")["on"], 1);
    assert_eq!(of("documents")["title"], "Documents and reading");
    assert!(
        of("documents")["lacks"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
}

/// A player whose helper is missing or found, with a plugin set that helper
/// plays with (`Requirement::within`).
struct Player {
    helper: bool,
}

impl Plugin for Player {
    fn id(&self) -> &'static str {
        "player"
    }
    fn title(&self) -> Words {
        Words::as_written("player")
    }
    fn group(&self) -> Option<Group> {
        Some(Group::Media)
    }
    fn register(&self, _app: &App) {}
    fn requirements(&self) -> Vec<skwir_core::plugin::Requirement> {
        use skwir_core::plugin::Requirement;
        let helper = self.helper;
        vec![
            Requirement::new("player-helper", Words::as_written("Playback"), move || {
                helper
            })
            .helper(),
            Requirement::new("more-formats", Words::as_written("More formats"), || false)
                .within("player-helper"),
        ]
    }
}

/// What is part of what another requirement brings is listed only where
/// that one is found: without its helper, nothing is known of a plugin set
/// it plays with, and only the helper is said missing.
#[test]
fn a_part_of_a_missing_helper_is_not_said_missing() {
    for helper in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(Player { helper }), &app);
        let probed = app.plugins.probe_requirements();
        let names: Vec<(&str, bool)> = probed
            .iter()
            .map(|status| (status.name.as_str(), status.found))
            .collect();
        if helper {
            assert_eq!(names, [("player-helper", true), ("more-formats", false)]);
        } else {
            assert_eq!(names, [("player-helper", false)]);
        }
    }
}

/// A start without the window decides what a later version adds as the
/// window's start does (ADR-153, 3, amended), in memory alone, settings
/// that can be written or not: a script, a viewer and the window agree on
/// which plugins are on, and nothing is written in the settings nor kept
/// in the record, which stays the window's to keep.
#[cfg(unix)]
#[test]
fn a_start_without_the_window_decides_as_the_window_does_in_memory() {
    use std::os::unix::fs::PermissionsExt;
    for writable in [true, false] {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("settings.toml");
        let declared = "[core]\nlater_plugins = false\n";
        std::fs::write(&settings, declared).unwrap();
        let reader = Sample::new("reader", Group::Documents, true);
        drop(start(tmp.path(), "0.8.0", &[Arc::clone(&reader)]));
        if !writable {
            std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(0o444)).unwrap();
        }
        let written = std::fs::read_to_string(&settings).unwrap();
        let state = tmp.path().join("state.toml");
        let recorded = std::fs::read_to_string(&state).unwrap();
        let added = Sample::new("added", Group::Documents, true);
        let plugins = [Arc::clone(&reader), Arc::clone(&added)];

        let script = apart(tmp.path(), "0.9.0", &plugins);
        assert!(script.plugins.is_enabled("reader"), "writable: {writable}");
        assert!(!script.plugins.is_enabled("added"), "writable: {writable}");
        assert_eq!(script.settings.get::<bool>("plugins.added.enabled"), None);
        drop(script);
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), written);
        assert_eq!(std::fs::read_to_string(&state).unwrap(), recorded);

        // The window's start decides alike; one apart after it agrees.
        let window = start(tmp.path(), "0.9.0", &plugins);
        assert!(!window.app.plugins.is_enabled("added"));
        drop(window);
        let viewer = apart(tmp.path(), "0.9.0", &plugins);
        assert!(!viewer.plugins.is_enabled("added"), "writable: {writable}");
        assert_eq!(
            viewer.settings.stored::<bool>("plugins.added.enabled"),
            writable.then_some(false),
            "written by the window's start alone, where it can"
        );
        if !writable {
            std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
    }
}

/// A plugin off by default that is worth offering where `here` is.
struct Offered {
    id: &'static str,
    here: bool,
    looked: AtomicUsize,
}

impl Offered {
    fn new(id: &'static str, here: bool) -> Arc<Self> {
        Arc::new(Self {
            id,
            here,
            looked: AtomicUsize::new(0),
        })
    }
}

impl Plugin for Offered {
    fn id(&self) -> &'static str {
        self.id
    }
    fn title(&self) -> Words {
        Words::as_written(self.id)
    }
    fn group(&self) -> Option<Group> {
        Some(Group::Tools)
    }
    fn enabled_by_default(&self) -> bool {
        false
    }
    fn register(&self, _app: &App) {}
    fn suggested(&self) -> Option<skwir_core::plugin::Suggestion> {
        self.looked.fetch_add(1, Ordering::SeqCst);
        let here = self.here;
        Some(skwir_core::plugin::Suggestion {
            question: Words::as_written("There are some here. List them?"),
            accept: Words::as_written("List them"),
            look: Box::new(move |_, found| {
                if here {
                    // Two launchers found: one question.
                    found.tell();
                    found.tell();
                }
            }),
        })
    }
}

/// The settings of who was asked how much of Skwir to use, and kept it all.
const KEPT: &str = "[core]\nlater_plugins = true\n[plugin_groups.tools]\nenabled = true\n";

/// The window's start with `plugins`, then a look: what it offers.
fn offers(
    dir: &std::path::Path,
    settings: Option<&str>,
    plugins: &[&Arc<Offered>],
) -> (Arc<App>, Vec<skwir_core::app::Notification>) {
    let app = window_start(dir, settings, &[]);
    for plugin in plugins {
        app.plugins.add(Arc::clone(plugin) as Arc<dyn Plugin>, &app);
    }
    let window = app.workspace.read().active_window_id();
    app.set_window_focused(window, true);
    assert!(app.scheduler.wait_idle(WAIT));
    let offered = app
        .take_notifications()
        .into_iter()
        .filter(|n| n.owner.as_deref() == Some(skwir_core::plugin::SUGGESTION_OWNER))
        .collect();
    (app, offered)
}

/// A plugin off by default whose use is found here is offered in a toast
/// that stays, one a start and each once ever, counted as it is drawn; its
/// button turns it on, and what is not found is not offered.
#[test]
fn a_plugin_is_offered_once_where_its_use_is_found() {
    let tmp = tempfile::tempdir().unwrap();
    let (none, games, more) = (
        Offered::new("none", false),
        Offered::new("games", true),
        Offered::new("more", true),
    );
    let all = [&none, &games, &more];
    let (app, asked) = offers(tmp.path(), Some(KEPT), &all);
    assert_eq!(asked.len(), 1, "one a start");
    assert!(asked[0].stays);
    let command = &asked[0].actions[0].command;
    assert_eq!(&*command.name, "plugins.set_enabled");
    assert_eq!(command.args["id"], "games");
    assert!(
        !app.plugins.is_enabled("games"),
        "only the user turns it on"
    );
    let window = app.workspace.read().active_window_id();
    app.set_window_focused(window, true);
    assert!(app.scheduler.wait_idle(WAIT));
    assert_eq!(
        games.looked.load(Ordering::SeqCst),
        1,
        "looked once a start"
    );
    drop(app);

    // Never drawn, it was not counted; drawn, and closed, it was.
    let (app, asked) = offers(tmp.path(), None, &all);
    assert_eq!(asked[0].actions[0].command.args["id"], "games");
    app.question_drawn(
        skwir_core::plugin::SUGGESTION_OWNER,
        asked[0].question.unwrap(),
    );
    assert!(app.scheduler.wait_idle(WAIT));
    drop(app);
    let (app, asked) = offers(tmp.path(), None, &all);
    assert_eq!(asked[0].actions[0].command.args["id"], "more", "the next");
    assert_eq!(games.looked.load(Ordering::SeqCst), 2, "looked for no more");

    app.dispatch(&asked[0].actions[0].command).unwrap();
    assert!(app.scheduler.wait_idle(WAIT));
    assert!(app.plugins.is_enabled("more"));
    let question = asked[0].question.unwrap();
    assert!(!app.question_stands(skwir_core::plugin::SUGGESTION_OWNER, question));
}

/// Nothing is looked for, nor offered, to who chose less (the group off,
/// what later versions add off), who ticked or unticked the plugin, or
/// where how much of Skwir to use is being asked.
#[test]
fn a_plugin_is_not_offered_to_who_chose() {
    for chose in [
        "[plugin_groups.tools]\nenabled = false\n",
        "[core]\nlater_plugins = false\n",
        "[plugins.games]\nenabled = false\n",
        "[plugins.games]\nenabled = true\n",
        "",
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let games = Offered::new("games", true);
        let (_app, asked) = offers(tmp.path(), Some(chose), &[&games]);
        assert!(asked.is_empty(), "{chose:?}");
        assert_eq!(games.looked.load(Ordering::SeqCst), 0, "{chose:?}");
    }
}

/// Turned off as it already is, by its default, it is chosen: kept, and
/// offered no more.
#[test]
fn a_plugin_turned_off_while_off_is_chosen() {
    let tmp = tempfile::tempdir().unwrap();
    let games = Offered::new("games", true);
    let (app, asked) = offers(tmp.path(), Some(KEPT), &[&games]);
    let question = asked[0].question.unwrap();
    assert!(app.plugins.set_enabled("games", false, &app));
    assert!(!app.question_stands(skwir_core::plugin::SUGGESTION_OWNER, question));
    let kept = app.settings.stored::<bool>("plugins.games.enabled");
    assert_eq!(kept, Some(false));
}

/// The group switched off while the plugin is offered takes the question
/// back; another plugin's tick does not.
#[test]
fn a_plugin_offered_is_taken_back_with_its_group() {
    let tmp = tempfile::tempdir().unwrap();
    let (games, other) = (Offered::new("games", true), Offered::new("other", false));
    let (app, asked) = offers(tmp.path(), Some(KEPT), &[&games, &other]);
    let question = asked[0].question.unwrap();
    let stands = || app.question_stands(skwir_core::plugin::SUGGESTION_OWNER, question);
    assert!(app.plugins.set_enabled("other", true, &app));
    assert!(stands());
    assert!(app.plugins.set_group(Group::Tools, false, &app));
    assert!(!stands());
}
