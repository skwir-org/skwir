//! Tags shown by the labels of the user's dictionaries (ADR-175): read from
//! the file a setting names, followed as it changes, drawn and found by, and
//! never in a file, a query, a plan or what an agent is answered.
// Tags kept in the files' extended attributes: Unix's (Windows keeps
// none, ADR-027).
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::tag_labels;
use skwir_core::workspace::PaneId;
use skwir_plugin_tags::location::Address;
use skwir_plugin_tags::{read_tags, write_tags};

/// A folder where extended attributes work: not `/tmp`, often a tmpfs.
fn home_tempdir() -> tempfile::TempDir {
    let base = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    tempfile::Builder::new()
        .prefix("tag-labels-")
        .tempdir_in(base)
        .unwrap()
}

fn until(app: &App, what: &str, f: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !f() {
        app.pump();
        assert!(Instant::now() < deadline, "waited for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

struct Setup {
    // Dropped before the folder it reads.
    app: Arc<App>,
    root: PathBuf,
    dictionary: PathBuf,
    pane: PaneId,
    _tmp: tempfile::TempDir,
}

fn setup() -> Setup {
    let tmp = home_tempdir();
    let root = tmp.path().join("it's drawn");
    std::fs::create_dir(&root).unwrap();
    for (name, tags) in [
        ("a.png", ["blue_hair", "komi:原创"]),
        ("b.png", ["azure_hair", "sky"]),
    ] {
        std::fs::write(root.join(name), b"x").unwrap();
        write_tags(&root.join(name), &tags.map(str::to_owned)).unwrap();
    }
    let dictionary = tmp.path().join("tags zh.csv");
    std::fs::write(
        &dictionary,
        "blue_hair,蓝发\nazure_hair,蓝发\n原创,original\n",
    )
    .unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    app.plugins
        .add(Arc::new(skwir_plugin_query::QueryPlugin::default()), &app);
    app.plugins
        .add(Arc::new(skwir_plugin_tags::TagsPlugin::default()), &app);
    let pane = app.workspace.read().active_id();
    Setup {
        app,
        root,
        dictionary,
        pane,
        _tmp: tmp,
    }
}

/// The setting changed, as the window changes it.
fn choose(s: &Setup, key: &str, value: &str) {
    let set = Invocation::with_args(
        "settings.apply",
        &serde_json::json!({ "changes": { key: value } }),
    );
    s.app.dispatch(&set).unwrap();
}

/// The dictionaries, in this order, a record each.
fn choose_files(s: &Setup, paths: &[&Path]) {
    let records: Vec<_> = paths
        .iter()
        .map(|path| serde_json::json!({ "id": path, "path": path }))
        .collect();
    choose(s, "tags.labels", &serde_json::to_string(&records).unwrap());
}

fn value(app: &App, name: &str, args: serde_json::Value) -> serde_json::Value {
    let invocation = Invocation {
        name: name.into(),
        args,
    };
    match app.dispatch(&invocation).unwrap() {
        Outcome::Value(v) => v,
        other => panic!("{name}: {other:?}"),
    }
}

/// The tags' places of the folder, each its name and what it is drawn as.
fn places(s: &Setup) -> Vec<(String, String)> {
    let ws = s.app.workspace.read();
    let pane = ws.pane(s.pane).unwrap();
    let mut places: Vec<(String, String)> = pane
        .listing
        .iter()
        .filter(|e| e.is_place())
        .map(|e| {
            (
                e.name_str().into_owned(),
                e.drawn_name().to_string_lossy().into_owned(),
            )
        })
        .collect();
    places.sort();
    places
}

fn go_to_tags(s: &Setup) {
    let tags = Address {
        scope: Some(s.root.clone()),
        ..Address::default()
    }
    .location();
    s.app.navigate(s.pane, &tags).unwrap();
    assert!(s.app.pump_until_complete(s.pane, Duration::from_secs(10)));
}

fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(name, drawn)| ((*name).to_owned(), (*drawn).to_owned()))
        .collect()
}

#[test]
fn a_dictionary_labels_tags_where_they_are_drawn_and_nowhere_else() {
    let s = setup();
    let app = &s.app;
    go_to_tags(&s);
    let raw = pairs(&[
        ("azure_hair", "azure_hair"),
        ("blue_hair", "blue_hair"),
        ("komi:原创", "komi:原创"),
        ("sky", "sky"),
    ]);
    assert_eq!(places(&s), raw, "no dictionary, no label");
    assert_eq!(tag_labels::revision(), 0, "nor anything read for one");

    choose_files(&s, &[&s.dictionary]);
    // Two of one label say which they are; a tag's part after a colon is
    // no tag of its own; one the dictionary lacks is as it was.
    let labelled = pairs(&[
        ("azure_hair", "蓝发 · azure_hair"),
        ("blue_hair", "蓝发 · blue_hair"),
        ("komi:原创", "komi:原创"),
        ("sky", "sky"),
    ]);
    until(app, "the places drawn by their labels", || {
        places(&s) == labelled
    });

    // An agent is told the tags.
    let listed = value(app, "entries", serde_json::json!({})).to_string();
    assert!(
        listed.contains("blue_hair") && !listed.contains("蓝发"),
        "{listed}"
    );
    // A label typed is offered as the tag it is of, which the term takes.
    // In the folder, its files' tags read as rows in view are.
    s.app
        .navigate(s.pane, &skwir_core::location::Location::from_path(&s.root))
        .unwrap();
    assert!(app.pump_until_complete(s.pane, Duration::from_secs(10)));
    let ids: Vec<_> = {
        let ws = app.workspace.read();
        let listing = &ws.pane(s.pane).unwrap().listing;
        listing.iter().map(|e| e.id).collect()
    };
    app.dispatch(&Invocation::with_args(
        "hydrate",
        &serde_json::json!({ "ids": ids, "pane": s.pane }),
    ))
    .unwrap();
    until(app, "the files' tags read", || {
        let ws = app.workspace.read();
        let listing = &ws.pane(s.pane).unwrap().listing;
        listing.iter().all(|e| e.metadata.is_filled())
    });
    let offered = value(
        app,
        "query.complete",
        serde_json::json!({ "text": "#蓝发", "pane": s.pane }),
    );
    let first = &offered["items"][0];
    assert!(
        ["#blue_hair", "#azure_hair"].contains(&first["text"].as_str().unwrap()),
        "{offered}"
    );
    assert!(!offered.to_string().contains("蓝发"), "{offered}");
    // Words filter the places by either.
    go_to_tags(&s);
    app.dispatch(&Invocation::with_args(
        "filter",
        &serde_json::json!({ "text": "蓝", "pane": s.pane }),
    ))
    .unwrap();
    until(app, "the places filtered by a label", || {
        let ws = app.workspace.read();
        let pane = ws.pane(s.pane).unwrap();
        let order = pane.order();
        let shown = order.iter().filter_map(|id| pane.entry(*id));
        let mut shown: Vec<_> = shown.map(|e| e.name_str().into_owned()).collect();
        shown.sort();
        shown == ["azure_hair", "blue_hair"]
    });

    // Nothing was written.
    let read = |name: &str| read_tags(&s.root.join(name));
    assert_eq!(read("a.png"), ["blue_hair", "komi:原创"]);
    assert_eq!(read("b.png"), ["azure_hair", "sky"]);

    // Off, the plugin leaves no label.
    assert!(app.plugins.set_enabled("tags", false, app));
    assert_eq!(tag_labels::label("blue_hair"), None);
}

#[test]
fn a_dictionary_is_followed_and_one_that_cannot_be_read_says_so() {
    let s = setup();
    let app = &s.app;
    let label = |tag: &str| tag_labels::label(tag);
    let said = || -> Vec<String> {
        app.take_notifications()
            .iter()
            .map(|n| n.text.english())
            .collect()
    };
    choose_files(&s, &[&s.dictionary]);
    until(app, "it read", || label("blue_hair").is_some());
    // An editor puts another file in its place.
    let beside = s.dictionary.with_extension("new");
    std::fs::write(&beside, "blue_hair,bleu\nsky,ciel\n").unwrap();
    std::fs::rename(&beside, &s.dictionary).unwrap();
    until(app, "it read again", || {
        label("sky").as_deref() == Some("ciel")
    });
    assert_eq!(said(), Vec::<String>::new());

    // Broken: said once, with the line, what was read before kept.
    std::fs::write(&s.dictionary, "blue_hair,bleu\nsky,ciel,x\n").unwrap();
    let heard = std::cell::RefCell::new(Vec::new());
    until(app, "it said", || {
        heard.borrow_mut().extend(said());
        !heard.borrow().is_empty()
    });
    let heard = heard.into_inner();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].contains("line 2 has 3 columns"), "{heard:?}");
    assert_eq!(label("sky").as_deref(), Some("ciel"));

    // How they are shown changes what is drawn, not what finds them.
    choose(&s, "tags.shown", "tag");
    until(app, "tags shown as they are", || {
        tag_labels::drawn("sky").name == "sky"
    });
    assert_eq!(label("sky").as_deref(), Some("ciel"));

    // No file: no label. One that is not there says so.
    choose_files(&s, &[]);
    until(app, "none", || label("sky").is_none());
    choose_files(&s, &[&s.root.join("none.csv")]);
    let heard = std::cell::RefCell::new(Vec::new());
    until(app, "it said", || {
        heard.borrow_mut().extend(said());
        !heard.borrow().is_empty()
    });
    assert!(heard.borrow()[0].contains("none.csv"), "{heard:?}");
}

/// Several dictionaries: the first that has a tag names it, whatever order
/// they are read in; one that cannot be read keeps what it had and holds
/// back no other; those changed together are shown at once.
#[test]
fn several_dictionaries_are_asked_in_their_order() {
    let s = setup();
    let app = &s.app;
    let label = |tag: &str| tag_labels::label(tag);
    let mine = s.dictionary.with_file_name("mine.json");
    std::fs::write(&mine, r#"{"blue hair": "mine"}"#).unwrap();
    choose_files(&s, &[&mine, &s.dictionary]);
    until(app, "both read", || label("azure_hair").is_some());
    assert_eq!(label("blue_hair").as_deref(), Some("mine"));
    let first = tag_labels::revision();
    assert_eq!(first, 1, "both shown at once");

    // The other order, then the first alone: of what was read, at once.
    choose_files(&s, &[&s.dictionary, &mine]);
    until(app, "the other order", || {
        label("blue_hair").as_deref() == Some("蓝发")
    });
    choose_files(&s, &[&mine]);
    until(app, "one taken off", || label("azure_hair").is_none());
    assert_eq!(label("blue_hair").as_deref(), Some("mine"));
    choose_files(&s, &[&mine, &s.dictionary]);
    until(app, "it back", || label("azure_hair").is_some());

    // Changed together: one change of what is shown.
    let before = tag_labels::revision();
    std::fs::write(&mine, r#"{"blue hair": "again"}"#).unwrap();
    std::fs::write(&s.dictionary, "azure_hair,azur\n").unwrap();
    until(app, "both read again", || {
        label("azure_hair").as_deref() == Some("azur")
            && label("blue_hair").as_deref() == Some("again")
    });
    assert_eq!(tag_labels::revision(), before + 1);

    // One broken: said, its labels kept, the other's change shown.
    app.take_notifications();
    std::fs::write(&mine, r#"{"blue hair": "#).unwrap();
    std::fs::write(&s.dictionary, "azure_hair,bleu\n").unwrap();
    until(app, "the other read", || {
        label("azure_hair").as_deref() == Some("bleu")
    });
    assert_eq!(label("blue_hair").as_deref(), Some("again"));
    let heard = std::cell::RefCell::new(Vec::new());
    until(app, "it said", || {
        let said = app.take_notifications();
        heard
            .borrow_mut()
            .extend(said.iter().map(|n| n.text.english()));
        !heard.borrow().is_empty()
    });
    let heard = heard.into_inner();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].contains("mine.json"), "{heard:?}");
}

/// What a large dictionary costs, printed for the record (`--no-capture`);
/// it is held whole, each tag found.
#[test]
fn a_hundred_thousand_labels_are_held() {
    let pairs = |n: usize| (0..n).map(|i| (format!("some_tag_{i}"), format!("标签{i}")));
    let made = Instant::now();
    let labels = tag_labels::Labels::new(pairs(100_000));
    let made = made.elapsed();
    let asked = Instant::now();
    for i in (0..100_000).step_by(10) {
        assert_eq!(
            labels.get(&format!("some_tag_{i}")),
            Some(&*format!("标签{i}"))
        );
    }
    println!(
        "100,000 labels made in {made:?}, one found in {:?}",
        asked.elapsed() / 10_000
    );
    assert_eq!(labels.len(), 100_000);
}

/// The tags Skwir gives from the start are stored by one name in every
/// language and shown in the window's (ADR-182), after the user's own
/// dictionaries; what they are in files and commands never changes. Not on
/// a Mac, where the Finder names its own (`ready::said`).
#[cfg(not(target_os = "macos"))]
#[test]
fn the_tags_named_after_colors_are_shown_in_the_windows_language() {
    use skwir_core::words::{Shipped, ship};
    static FRENCH: [Shipped; 1] = [Shipped {
        domain: "skwir-plugin-tags",
        language: "fr",
        source: include_str!("../../plugins/tags/l10n/fr.ftl"),
    }];
    ship(&FRENCH);
    let s = setup();
    let app = &s.app;
    let speak = |language: &str| choose(&s, skwir_core::locale::LANGUAGE_KEY, language);
    let drawn = |tag: &str| tag_labels::drawn(tag).name;
    speak("en");
    let before = tag_labels::revision();
    assert_eq!(drawn("Red"), "Red");
    assert_eq!(tag_labels::label("Red"), None, "its own name is no label");
    speak("fr");
    assert_eq!(tag_labels::revision(), before + 1);
    assert_eq!(drawn("Red"), "Rouge");
    assert_eq!(drawn("red"), "Rouge");
    assert_eq!(drawn("Gray"), "Gris");
    assert_eq!(drawn("Wine/Red"), "Red", "the user's own tag");
    assert_eq!(drawn("sky"), "sky");

    // The files' menu says them so, and gives the one name.
    app.navigate(s.pane, &skwir_core::location::Location::from_path(&s.root))
        .unwrap();
    assert!(app.pump_until_complete(s.pane, Duration::from_secs(5)));
    app.dispatch(&Invocation::with_args(
        "select",
        &serde_json::json!({ "names": ["a.png"] }),
    ))
    .unwrap();
    let menu = value(app, "tags.files_menu", serde_json::json!({}));
    let red = &menu["items"][0];
    assert_eq!(red["command"]["args"]["tag"], "Red");
    let said: skwir_core::registry::MenuItem = serde_json::from_value(red.clone()).unwrap();
    // Drawn, a name is isolated from what is around it; as data, the tag.
    assert_eq!(
        said.title.say().trim_matches(['\u{2068}', '\u{2069}']),
        "Rouge"
    );
    assert_eq!(said.title.say_plain(), "Red");

    // Typed as it is shown, it is found, though no file has it yet; and a
    // file's own Rouge beside it is told from it.
    let editor = value(app, "tags.selected", serde_json::json!({}));
    let known: Vec<String> = serde_json::from_value(editor["known"].clone()).unwrap();
    assert!(known.contains(&"Red".to_owned()), "{known:?}");
    let given = app
        .dispatch(&Invocation::with_args(
            "tags.add",
            &serde_json::json!({ "tags": ["Rouge"], "pane": s.pane }),
        ))
        .unwrap();
    let skwir_core::command::Outcome::Plan(given) = given else {
        panic!("a plan")
    };
    assert!(
        app.executor
            .execute_blocking(&given, app.lifetime())
            .error
            .is_none()
    );
    until(app, "both told apart", || {
        let menu = value(app, "tags.files_menu", serde_json::json!({}));
        let items: Vec<skwir_core::registry::MenuItem> =
            serde_json::from_value(menu["items"].clone()).unwrap();
        let said = |tag: &str| {
            items
                .iter()
                .find(|item| item.command.args["tag"] == tag)
                .map(|item| item.title.say().replace(['\u{2068}', '\u{2069}'], ""))
        };
        said("Rouge").as_deref() == Some("Rouge") && said("Red").as_deref() == Some("Rouge · Red")
    });

    // The user's dictionary first; and the tag itself where they ask it.
    let mine = s.root.with_file_name("mine.json");
    std::fs::write(&mine, r#"{"Red": "Urgent"}"#).unwrap();
    choose_files(&s, &[&mine]);
    until(app, "mine read", || drawn("Red") == "Urgent");
    assert_eq!(drawn("Blue"), "Bleu");
    choose_files(&s, &[]);
    until(app, "none", || drawn("Red") == "Rouge");
    choose(&s, "tags.shown", "tag");
    assert_eq!(drawn("Red"), "Red");
    choose(&s, "tags.shown", "label");

    speak("en");
    assert_eq!(drawn("Red"), "Red");
    speak("fr");
    app.plugins.set_enabled("tags", false, app);
    assert_eq!(drawn("Red"), "Red", "withdrawn with the plugin");
}
