use std::path::Path;

use skwir_core::app::AppConfig;

use super::*;

/// A folder of the test's own, on a real file system.
fn base() -> tempfile::TempDir {
    let base = std::env::home_dir().unwrap().join(".cache/skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    tempfile::tempdir_in(base).unwrap()
}

/// Writes the pack `id` in `folder`, whole: its manifest and the files it
/// names, at their sizes.
pub(super) fn put(folder: &Path, id: &str) {
    let dir = folder.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let text = b"synthetic";
    for name in ["tokenizer.json", "model.safetensors"] {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let size = text.len();
    let hash = "0".repeat(64);
    std::fs::write(
        dir.join("model.toml"),
        format!(
            r#"id = "{id}"
title = "Model {id}"
task = "text-embedding"
format = "static"
dimension = 4
licence = "MIT"
source = "https://example.org/{id}"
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

/// What the list answers, asked as an agent asks it (off the window's
/// thread: read where it is asked).
fn listed(app: &App) -> Vec<(String, String, String)> {
    let Ok(Outcome::Value(answer)) = app.dispatch(&Invocation::new(LIST)) else {
        panic!("{LIST} answers a value");
    };
    answer["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| {
            (
                record["id"].as_str().unwrap().to_owned(),
                record["place"].as_str().unwrap().to_owned(),
                <Words as serde::Deserialize>::deserialize(&record["detail"])
                    .unwrap()
                    .english(),
            )
        })
        .collect()
}

/// The user's folder and the system's, in a test's own data folders, and
/// the list registered to look there.
fn app_with_packs(tmp: &Path) -> (Arc<App>, PathBuf, PathBuf) {
    let own = tmp.join("data/skwir/models");
    let system = tmp.join("system/skwir/models");
    let app = App::new(AppConfig::ephemeral(tmp.join("state"))).unwrap();
    let placed = vec![(own.clone(), Place::Own), (system.clone(), Place::System)];
    register_in(&app, Arc::new(move || placed.clone()));
    (app, own, system)
}

/// Every model found is listed with whose folder it is in, unless another
/// list of the AI page says it (a plugin's own line); the list is declared
/// on the page while it has a line, and not before anything is read.
#[test]
fn every_model_found_is_listed_unless_a_line_of_its_own_says_it() {
    let tmp = base();
    let (app, own, system) = app_with_packs(tmp.path());
    put(&own, "words");
    put(&system, "names");
    assert!(app.settings.spec(KEY).is_none());
    let said = |place: &str| {
        let size = skwir_core::fs::size_words(18).english();
        format!("Reads what texts mean · {size} · {place}")
    };
    assert_eq!(
        listed(&app),
        [
            (
                "names".to_owned(),
                "system".to_owned(),
                said("installed for every user of this computer")
            ),
            (
                "words".to_owned(),
                "own".to_owned(),
                said("in your data folder")
            ),
        ]
    );
    let spec = app
        .settings
        .spec(KEY)
        .expect("declared once a model is found");
    assert_eq!(spec.page, page::AI);

    // A line of its own on the page says one of them: listed there alone.
    let says: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(vec!["words"]));
    let answers = Arc::clone(&says);
    app.commands
        .register::<NoArgs, _>(
            OWNER,
            Topic::Skwir,
            "probe.line",
            Words::as_written("Probe"),
            Words::as_written("A line of the AI page"),
            move |_, _| {
                let records: Vec<serde_json::Value> = answers
                    .lock()
                    .iter()
                    .map(|id| serde_json::json!({ "id": id }))
                    .collect();
                Ok(Outcome::Value(serde_json::json!({ "records": records })))
            },
        )
        .data();
    app.settings.declare(
        SettingSpec::records(
            "ui.probe_line",
            Words::as_written("Probe"),
            Words::as_written("A line of the AI page."),
            Words::default(),
            Vec::new(),
        )
        .records_kept_by(RecordSource::new("probe.line", "", "", ""))
        .page(page::AI)
        .section(section::AI_MODELS),
    );
    let ids = |app: &App| -> Vec<String> { listed(app).into_iter().map(|(id, ..)| id).collect() };
    assert_eq!(ids(&app), ["names"]);

    // Every one said there: nothing left to list, and the list goes.
    says.lock().push("names");
    assert!(ids(&app).is_empty());
    assert!(app.settings.spec(KEY).is_none());

    // The line gone (its plugin turned off): every model listed again.
    app.settings.undeclare("ui.probe_line");
    assert_eq!(ids(&app), ["names", "words"]);
    assert!(app.settings.spec(KEY).is_some());
}

/// What the lists of the AI page other than the window's stand at moves
/// as one of them is told changed, and as one comes or goes; it is
/// nothing while there is none.
#[test]
fn the_other_lists_of_the_page_are_followed() {
    let line = |key: &str, source: &RecordSource| {
        SettingSpec::records(
            key,
            Words::as_written("Line"),
            Words::as_written("A line."),
            Words::default(),
            Vec::new(),
        )
        .records_kept_by(source.clone())
        .page(page::AI)
    };
    let (one, own) = (
        RecordSource::new("one.list", "", "", ""),
        RecordSource::new(LIST, "", "", ""),
    );
    let mut specs = vec![line(KEY, &own)];
    assert_eq!(others_at(specs.iter()), None);
    specs.push(line("one.line", &one));
    let at = others_at(specs.iter());
    assert!(at.is_some());
    own.changed();
    assert_eq!(
        others_at(specs.iter()),
        at,
        "the window's own list is not followed"
    );
    one.changed();
    let moved = others_at(specs.iter());
    assert_ne!(moved, at);
    specs.push(line("two.line", &RecordSource::new("two.list", "", "", "")));
    assert_ne!(others_at(specs.iter()), moved);
}

/// Remove removes a model from the user's own folder and lists again,
/// never one the system put there (its line offers no Remove); one a
/// plugin's line says is handed to that line's Remove, which lets go of it
/// first.
#[test]
fn remove_takes_the_user_s_own_and_hands_a_plugin_s_to_it() {
    let tmp = base();
    let (app, own, system) = app_with_packs(tmp.path());
    put(&own, "words");
    put(&system, "names");
    let fixed = |app: &App, id: &str| -> bool {
        let Ok(Outcome::Value(answer)) = app.dispatch(&Invocation::new(LIST)) else {
            panic!("{LIST} answers a value");
        };
        answer["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|record| record["id"] == id)
            .and_then(|record| record["fixed"].as_bool())
            .unwrap()
    };
    assert!(!fixed(&app, "words"), "the user's own: Remove offered");
    assert!(fixed(&app, "names"), "the system's: none");
    let at = app
        .settings
        .spec(KEY)
        .and_then(|spec| spec.constraints.record_source)
        .unwrap();
    assert_eq!(at.remove, REMOVE);
    let remove = |id: &str| {
        app.dispatch(&Invocation::with_args(
            REMOVE,
            &serde_json::json!({ "id": id }),
        ))
    };

    // The system's: refused, kept.
    let refused = remove("names").unwrap_err();
    assert_eq!(
        Words::of_error(refused).english(),
        "this model was installed by the system or a package, not by you"
    );
    assert!(system.join("names/model.toml").is_file());

    // The user's own: removed, listed no more.
    remove("words").unwrap();
    assert!(!own.join("words").exists());
    let ids: Vec<String> = listed(&app).into_iter().map(|(id, ..)| id).collect();
    assert_eq!(ids, ["names"]);
    assert!(remove("words").is_err(), "none left to remove");

    // A plugin's line says it: handed to its Remove, untouched here.
    put(&own, "words");
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let told = Arc::clone(&asked);
    app.commands
        .register::<NoArgs, _>(
            OWNER,
            Topic::Skwir,
            "probe.line",
            Words::as_written("Probe"),
            Words::as_written("A line of the AI page"),
            |_, _| {
                Ok(Outcome::Value(
                    serde_json::json!({ "records": [{ "id": "words" }] }),
                ))
            },
        )
        .data();
    app.commands.register::<RecordId, _>(
        OWNER,
        Topic::Skwir,
        "probe.remove",
        Words::as_written("Probe's Remove"),
        Words::as_written("Removes a model of the probe's line"),
        move |args: RecordId, _| {
            told.lock().push(args.id);
            Ok(Outcome::Done)
        },
    );
    app.settings.declare(
        SettingSpec::records(
            "ui.probe_line",
            Words::as_written("Probe"),
            Words::as_written("A line of the AI page."),
            Words::default(),
            Vec::new(),
        )
        .records_kept_by(RecordSource::new("probe.line", "", "", "probe.remove"))
        .page(page::AI)
        .section(section::AI_MODELS),
    );
    remove("words").unwrap();
    assert_eq!(*asked.lock(), ["words"]);
    assert!(own.join("words/model.toml").is_file());
}
