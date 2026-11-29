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

/// A settings file that cannot be written (Home Manager's) cannot keep a
/// decision: nothing is decided, an addition comes as its plugin says,
/// whatever the file says of later versions.
#[cfg(unix)]
#[test]
fn a_settings_file_that_cannot_be_written_decides_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let reader = Sample::new("reader", Group::Documents, true);
    start(tmp.path(), "0.8.0", &[Arc::clone(&reader)]);
    let settings = tmp.path().join("settings.toml");
    std::fs::write(&settings, "[core]\nlater_plugins = false\n").unwrap();
    std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(0o444)).unwrap();
    let added = Sample::new("added", Group::Documents, true);
    let mut config = AppConfig::ephemeral(tmp.path().join("cache"));
    config.settings_path = Some(settings);
    config.state_path = Some(tmp.path().join("state.toml"));
    let app = App::new(config).unwrap();
    assert!(!app.settings.writable());
    app.plugins.take_stock(&app, "0.9.0");
    app.plugins.add(reader as Arc<dyn Plugin>, &app);
    app.plugins.add(added as Arc<dyn Plugin>, &app);
    assert!(app.plugins.is_enabled("added"));
    assert_eq!(app.settings.get::<bool>("plugins.added.enabled"), None);
}
