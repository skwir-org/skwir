//! Settings changes refresh providers without disabling the owning plugin.
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use skwir_core::{
    App,
    app::AppConfig,
    command::Invocation,
    settings::{SaveState, SettingSpec},
    words::Words,
};

/// What follows the first sentence of `text`, in English, where a full
/// stop ends one (a capital, a digit or skwir after it); not every full
/// stop does: a name, a file's extension, "12 Mar.". A test's reading,
/// never the window's: the window shows each message whole.
fn second_sentence(text: &str) -> Option<&str> {
    text.match_indices(". ").find_map(|(at, _)| {
        let next = &text[at + 2..];
        (next.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit())
            || next.starts_with("skwir"))
        .then_some(next)
    })
}

#[test]
fn changing_document_engine_refreshes_only_document_previews() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    app.plugins.add(
        Arc::new(skwir_plugin_documents::PreviewPlugin::default()),
        &app,
    );
    app.plugins
        .add(Arc::new(skwir_plugin_media::PreviewPlugin::default()), &app);
    let revision = app.previews.revision();
    let providers = app.previews.ids();
    let (tx, rx) = std::sync::mpsc::channel();
    app.set_waker(Some(Arc::new(move || {
        let _ = tx.send(());
    })));
    app.dispatch(&Invocation::with_args(
        "settings.apply",
        &BTreeMap::from([(
            "changes",
            BTreeMap::from([("documents.backend", "poppler")]),
        )]),
    ))
    .unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        match app.settings.save_status().1 {
            SaveState::Saved => break,
            SaveState::Failed(error) => panic!("{error}"),
            _ => {
                rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                    .unwrap();
            }
        }
    }
    assert!(app.previews.revision() > revision);
    let mut after = app.previews.ids();
    let mut before = providers;
    after.sort_unstable();
    before.sort_unstable();
    assert_eq!(after, before);
    assert!(app.plugins.is_enabled("documents"));
    assert!(app.plugins.is_enabled("media"));
    assert_eq!(
        app.settings.get::<String>("documents.backend").as_deref(),
        Some("poppler")
    );
}

/// The shell's player reads preferences the audio and video plugin
/// declares (ADR-016): the two agree on their names, kinds, defaults and
/// choices, or the player would follow a key nobody can set.
#[test]
fn the_player_reads_what_the_media_plugin_declares() {
    use skwir_core::settings::SettingKind;
    use skwir_ui::settings::{
        AUTOPLAY_DEFAULT, AUTOPLAY_KEY, CONTINUE_CHOICES, CONTINUE_KEY, KEEP_PLAYING_DEFAULT,
        KEEP_PLAYING_KEY,
    };
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    app.plugins
        .add(Arc::new(skwir_plugin_media::PreviewPlugin::default()), &app);
    let spec = |key: &str| {
        app.settings
            .spec(key)
            .unwrap_or_else(|| panic!("{key} is not declared"))
    };
    for (key, default) in [
        (KEEP_PLAYING_KEY, KEEP_PLAYING_DEFAULT),
        (AUTOPLAY_KEY, AUTOPLAY_DEFAULT),
    ] {
        let spec = spec(key);
        assert_eq!(spec.kind, SettingKind::Toggle, "{key}");
        assert_eq!(spec.default, toml::Value::Boolean(default), "{key}");
    }
    let spec = spec(CONTINUE_KEY);
    assert_eq!(spec.kind, SettingKind::Choice);
    assert_eq!(spec.constraints.choices, CONTINUE_CHOICES);
    assert_eq!(
        spec.default,
        toml::Value::String(CONTINUE_CHOICES[0].into())
    );
    assert!(
        app.plugins.set_enabled("media", false, &app),
        "the plugin switches off"
    );
    assert!(
        app.settings.spec(CONTINUE_KEY).is_none(),
        "and its preferences go with it"
    );
}

/// The books plugin was the EPUB plugin (ADR-106): what was set under
/// `epub` (its toggle, its engine) follows it to `books`.
#[test]
fn what_was_set_for_the_epub_plugin_follows_the_books_plugin() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    app.settings
        .set("plugins.epub.enabled", toml::Value::Boolean(false));
    app.settings
        .set("epub.backend", toml::Value::String("mupdf".into()));
    app.plugins
        .add(Arc::new(skwir_plugin_books::PreviewPlugin), &app);
    assert!(!app.plugins.is_enabled("books"), "turned off as it was");
    assert!(app.plugins.set_enabled("books", true, &app));
    assert_eq!(
        app.settings.get::<String>("books.backend").as_deref(),
        Some("mupdf")
    );
    assert!(app.settings.get::<toml::Value>("epub.backend").is_none());
}

/// Every page of the dialog reads alike (`docs/invariants/settings.md`):
/// a title in sentence case that is not its plugin's name, a description
/// in sentences. Every plugin on, and the shell's own preferences.
#[test]
fn every_setting_has_a_title_and_a_description_in_sentences() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    for plugin in skwir::plugins() {
        let id = plugin.id();
        app.plugins.add(plugin, &app);
        if !app.plugins.is_enabled(id) {
            assert!(app.plugins.set_enabled(id, true, &app), "{id}: toggle on");
        }
    }
    skwir_ui::settings::declare(&app);
    let plugins = app.plugins.list();
    let mut problems = Vec::new();
    for spec in app
        .settings
        .schema()
        .into_iter()
        .filter(SettingSpec::editable)
    {
        let key = &spec.key;
        let (title, description) = (spec.title.english(), spec.description.english());
        if !title.starts_with(char::is_uppercase) {
            problems.push(format!("{key}: its title starts in lowercase"));
        }
        if plugins.iter().any(|plugin| {
            plugin.id == spec.owner() && plugin.title.english().eq_ignore_ascii_case(&title)
        }) {
            problems.push(format!("{key}: its title is its plugin's name"));
        }
        // A row says its description, one sentence standing alone
        // (ADR-072); what follows is a message of its own (`more`).
        if !description.ends_with('.') {
            problems.push(format!("{key}: its description does not end a sentence"));
        }
        if let Some(second) = second_sentence(&description) {
            problems.push(format!(
                "{key}: its description is more than one sentence; give the rest as its more: {second}"
            ));
        }
        let words = description.split_whitespace().count();
        if words > 30 {
            problems.push(format!(
                "{key}: its description has {words} words, more than 30: {description}"
            ));
        }
        if let Some(more) = spec.more.as_ref().map(Words::english)
            && !more.ends_with('.')
        {
            problems.push(format!("{key}: its more does not end a sentence"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Settings are shown by subject (ADR-072): every setting of skwir's own
/// plugins names one of the dialog's pages, so none keeps a page of its
/// own, and the Tags plugin's settings stand with where notes are kept.
#[test]
fn every_setting_is_on_the_page_of_its_subject() {
    use skwir_ui::settings::Page;
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    for plugin in skwir::plugins() {
        let id = plugin.id();
        app.plugins.add(plugin, &app);
        if !app.plugins.is_enabled(id) {
            assert!(app.plugins.set_enabled(id, true, &app), "{id}: toggle on");
        }
    }
    skwir_ui::settings::declare(&app);
    let schema: Vec<SettingSpec> = app
        .settings
        .schema()
        .into_iter()
        .filter(SettingSpec::editable)
        .collect();
    let own: Vec<&str> = schema
        .iter()
        .filter(|spec| matches!(Page::of_spec(spec), Page::Plugin(_)))
        .map(|spec| spec.key.as_str())
        .collect();
    assert!(own.is_empty(), "on a plugin's own page: {own:?}");
    let page = |key: &str| {
        Page::of_spec(
            schema
                .iter()
                .find(|spec| spec.key == key)
                .unwrap_or_else(|| panic!("{key} is not declared")),
        )
    };
    assert_eq!(page("tags.sidebar"), page("notes.xdg.write"));
    assert_eq!(page("core.preserve_attributes_on_copy"), Page::Notes);
    assert_eq!(page("terminal.program"), page("shell.program"));
    assert_eq!(page("documents.backend"), page("reading.continuous"));
    assert_eq!(page("reading.text_continuous"), page("reading.continuous"));
    assert_eq!(page("remote.servers"), Page::Network);
    // KDE's network folders are Linux's: elsewhere where servers are kept
    // is not asked.
    if skwir_plugin_remote::servers::KDE_FOLDERS {
        assert_eq!(page("remote.servers_kept_in"), Page::Network);
    } else {
        assert!(
            schema
                .iter()
                .all(|spec| spec.key != "remote.servers_kept_in")
        );
    }
    assert_eq!(page("remote.connectors"), Page::Network);
}

/// The short view stays short (ADR-072): a folded page shows its
/// essentials, at most four lines a page and twenty in all, with every
/// plugin on; a table counts as one (the stores of notes), its lines
/// essential or folded together. A setting is folded unless its owner
/// argues it in.
#[test]
fn few_settings_are_essential() {
    use skwir_ui::settings::{Block, Page, blocks, page_order};
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    for plugin in skwir::plugins() {
        let id = plugin.id();
        app.plugins.add(plugin, &app);
        if !app.plugins.is_enabled(id) {
            assert!(app.plugins.set_enabled(id, true, &app), "{id}: toggle on");
        }
    }
    skwir_ui::settings::declare(&app);
    let mut schema: Vec<SettingSpec> = app
        .settings
        .schema()
        .into_iter()
        .filter(SettingSpec::editable)
        .collect();
    page_order(&mut schema);
    let mut pages: Vec<Page> = schema.iter().map(Page::of_spec).collect();
    pages.dedup();
    let mut lines: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for page in pages {
        let on: Vec<&SettingSpec> = schema
            .iter()
            .filter(|spec| Page::of_spec(spec) == page)
            .collect();
        for block in blocks(&on) {
            match block {
                Block::Section { rows, .. } => {
                    for row in rows.into_iter().filter(|row| on[*row].essential) {
                        lines
                            .entry(format!("{page:?}"))
                            .or_default()
                            .push(on[row].key.clone());
                    }
                }
                Block::Table { lines: table, .. } => {
                    let essential: Vec<bool> = table
                        .iter()
                        .flat_map(|(_, rows)| rows.iter().map(|row| on[*row].essential))
                        .collect();
                    assert!(
                        essential.iter().all(|e| *e == essential[0]),
                        "{page:?}: a table's lines are essential or folded together"
                    );
                    if essential[0] {
                        lines
                            .entry(format!("{page:?}"))
                            .or_default()
                            .push(format!("a table of {}", table.len()));
                    }
                }
            }
        }
    }
    let crowded: Vec<String> = lines
        .iter()
        .filter(|(_, keys)| keys.len() > 4)
        .map(|(page, keys)| format!("{page}: {keys:?}"))
        .collect();
    assert!(crowded.is_empty(), "more than four: {crowded:?}");
    let all: usize = lines.values().map(Vec::len).sum();
    assert!(all <= 20, "{all} essential lines: {lines:?}");
    // The stores of notes are one of them.
    assert!(
        lines["Notes"]
            .iter()
            .any(|line| line.starts_with("a table"))
    );
}

/// An agent asking what passwords Skwir remembers is told their ids and
/// groups, never a name (a drive's, a vault's folder), and asked to forget
/// one Skwir does not keep it is refused at once, nobody asked: a yes
/// would change nothing.
#[test]
fn an_agent_learns_no_name_of_the_passwords_kept() {
    use skwir_core::remembered::{Kept, Remembered};
    use skwir_plugin_control::{PlanMode, run};
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    skwir_ui::commands::declare_all(&app);
    app.registry.remembered.add(
        "probe",
        Remembered {
            group: Words::as_written("Probes"),
            order: 1,
            kept: Arc::new(|_| {
                vec![Kept {
                    id: "1111-luks".to_owned(),
                    setting: "probe.passwords".to_owned(),
                    record: "1111-luks".to_owned(),
                    field: "password".to_owned(),
                    name: Some(Words::as_written("the drive's name")),
                }]
            }),
            forget: Arc::new(|_, _| Ok(())),
        },
    );
    let asked = |name: &str, args: serde_json::Value| {
        run(
            &app,
            &Invocation::with_args(name, &args),
            PlanMode::Propose,
            &|| false,
        )
    };
    let told = asked("ui.remembered", serde_json::json!({})).unwrap().value;
    assert_eq!(
        told["records"],
        serde_json::json!([{ "id": "probe:1111-luks", "group": "probe" }])
    );
    assert_eq!(told["groups"][0]["id"], "probe");
    assert!(!told.to_string().contains("the drive's name"), "{told}");

    app.plugins
        .add(Arc::new(skwir_plugin_places::PlacesPlugin::default()), &app);
    app.plugins.add(
        Arc::new(skwir_plugin_encryption::EncryptionPlugin::default()),
        &app,
    );
    app.plugins
        .add(Arc::new(skwir_plugin_remote::RemotePlugin::default()), &app);
    for (command, args, why) in [
        (
            "places.forget_passphrase",
            serde_json::json!({ "volume": "2222-luks" }),
            "Skwir keeps no passphrase for this volume",
        ),
        (
            "encryption.forget_password",
            serde_json::json!({ "vault": tmp.path().join("l'été vault") }),
            "Skwir keeps no password for this vault",
        ),
        (
            "remote.forget_password",
            serde_json::json!({ "server": "smb://me@nas" }),
            "Skwir keeps no password for smb://me@nas",
        ),
    ] {
        // Asked, it would wait for an answer that never comes.
        let refused = asked(command, args).expect_err(command);
        assert_eq!(refused.to_string(), why);
        assert!(app.take_questions().is_empty(), "{command}: nobody asked");
    }
}
