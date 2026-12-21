//! A search by meaning (`about:`, ADR-094) as people, scripts and agents
//! run it: the indexed folder read by the harvest (`index.build`), each
//! file's name made a vector by the multilingual model of its pack, then
//! `about:` ranking the files nearest a word, in either language, best
//! first, its answer resting on the index of meaning.
//!
//! The model is the pack in `~/.cache/skwir-tests/models` (made by
//! `skwir-bench models`, never fetched by a test): absent, the test says
//! so and passes. Fetching it is the user's: an agent's call asks first.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::coverage::Proof;
use skwir_core::plugin::Plugin;

/// The folder holding the test's pack, where it is.
fn packs() -> Option<PathBuf> {
    let folder = dirs::home_dir()?.join(".cache/skwir-tests/models");
    let id = skwir_plugin_semantic::pack::OFFERED;
    skwir_platform::packs::find_in(std::slice::from_ref(&folder), None, id).map(|_| folder)
}

/// What the pane's search of `expr` found, relative to `root`, in the
/// pane's order: nearest first.
fn search(app: &App, expr: &str, root: &Path) -> Vec<String> {
    let pane = app.workspace.read().active_id();
    app.dispatch(&Invocation::with_args(
        "query.search",
        &serde_json::json!({"expr": expr, "root": root}),
    ))
    .unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(30)));
    let Outcome::Value(answer) = app
        .dispatch(&Invocation::with_args("entries", &serde_json::json!({})))
        .unwrap()
    else {
        panic!("entries answers a value");
    };
    assert_eq!(answer["complete"], true, "{answer}");
    answer["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            Path::new(e["path"].as_str().unwrap())
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
}

/// What the pane's listing says it rests on.
fn rests_on(app: &App) -> Option<Proof> {
    let pane = app.workspace.read().active_id();
    app.workspace
        .read()
        .pane(pane)
        .unwrap()
        .listing
        .rests_on()
        .map(|r| r.proof)
}

/// Read the indexed folders now, and wait for `root` to be checked.
fn build(app: &App, root: &Path) {
    app.dispatch(&Invocation::with_args(
        "index.build",
        &serde_json::json!({}),
    ))
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let status = app.harvest.status(root);
        if matches!(status.proof, Proof::Checked { .. }) && !status.running {
            return;
        }
        assert!(Instant::now() < deadline, "not indexed: {status:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Names in French and in English, two of each thing, with what a name
/// may hold (an apostrophe, quotes, a dash, accents, two spaces).
const TREE: [&str; 10] = [
    "Cuisine/recette de la tarte aux pommes.md",
    "Kitchen/apple pie recipe.md",
    "Factures/facture d'électricité – mars.pdf",
    "Bills/electricity bill March.pdf",
    "Vacances/photos de plage “été”.jpg",
    "Holidays/beach holiday photos.jpg",
    "Voiture/assurance auto 2024.pdf",
    "Car/car insurance renewal.pdf",
    "notes/compte rendu  réunion d'équipe.txt",
    "notes/team meeting minutes.txt",
];

/// The harvest reads the folder's names, and `about:` finds files by what
/// their names mean in either language: a word in English ranks the
/// French name with the English one first, and a French word the English
/// with the French, its answer resting on the index of meaning.
#[test]
fn about_finds_names_by_meaning_across_languages() {
    let Some(packs) = packs() else {
        eprintln!(
            "skipped: no pack {} in ~/.cache/skwir-tests/models (`skwir-bench models` makes it)",
            skwir_plugin_semantic::pack::OFFERED
        );
        return;
    };
    let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    let tmp = tempfile::tempdir_in(base).unwrap();
    let root = skwir_core::os_path::canonical(tmp.path())
        .unwrap()
        .join("indexed");
    for rel in TREE {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    app.settings
        .set("plugins.semantic.enabled", toml::Value::Boolean(true));
    let semantic = Arc::new(skwir_plugin_semantic::SemanticPlugin::with_packs(vec![
        packs,
    ]));
    for plugin in [
        Arc::new(skwir_plugin_query::QueryPlugin::default()) as Arc<dyn Plugin>,
        Arc::new(skwir_plugin_index::IndexPlugin::default()),
        Arc::clone(&semantic) as Arc<dyn Plugin>,
    ] {
        app.plugins.add(plugin, &app);
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    while semantic.in_use().is_none() {
        assert!(
            Instant::now() < deadline,
            "no model: {:?}",
            semantic.why_none()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    app.settings.set(
        "index.roots",
        toml::Value::Array(vec![toml::Value::String(root.display().to_string())]),
    );
    build(&app, &root);

    let first_two = |about: &str| {
        let found = search(&app, &format!("about:{about}"), &root);
        assert_eq!(found.len(), TREE.len(), "every file ranked: {found:?}");
        assert!(
            matches!(rests_on(&app), Some(Proof::Checked { .. })),
            "rests on the index of meaning"
        );
        let mut two = found[..2].to_vec();
        two.sort();
        two
    };
    assert_eq!(
        first_two("recipe"),
        [
            "Cuisine/recette de la tarte aux pommes.md",
            "Kitchen/apple pie recipe.md"
        ]
    );
    assert_eq!(
        first_two("vacances"),
        [
            "Holidays/beach holiday photos.jpg",
            "Vacances/photos de plage “été”.jpg"
        ]
    );
    assert_eq!(
        first_two("invoice"),
        [
            "Bills/electricity bill March.pdf",
            "Factures/facture d'électricité – mars.pdf"
        ]
    );
    // Asked in a folder of the root: its files alone.
    let notes = search(&app, "about:meeting", &root.join("notes"));
    assert_eq!(notes.len(), 2, "{notes:?}");
}

/// With the plugin on and no model on this computer, `about:` in a folder
/// indexed says the index of meaning has not read it, never that the
/// folder is outside those indexed.
#[test]
fn about_without_a_model_says_its_folder_is_not_read() {
    let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    let tmp = tempfile::tempdir_in(base).unwrap();
    let root = skwir_core::os_path::canonical(tmp.path())
        .unwrap()
        .join("indexed");
    for rel in TREE {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    app.settings
        .set("plugins.semantic.enabled", toml::Value::Boolean(true));
    let semantic = Arc::new(skwir_plugin_semantic::SemanticPlugin::with_model(|| None));
    for plugin in [
        Arc::new(skwir_plugin_query::QueryPlugin::default()) as Arc<dyn Plugin>,
        Arc::new(skwir_plugin_index::IndexPlugin::default()),
        Arc::clone(&semantic) as Arc<dyn Plugin>,
    ] {
        app.plugins.add(plugin, &app);
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    while semantic.why_none().is_none() {
        assert!(Instant::now() < deadline, "no model, and nothing says why");
        std::thread::sleep(Duration::from_millis(10));
    }
    app.settings.set(
        "index.roots",
        toml::Value::Array(vec![toml::Value::String(root.display().to_string())]),
    );
    // Told to the index plugin as the settings' window tells it, which
    // reads it back as a start does: no run reads it for an index of
    // meaning with no model.
    app.plugins
        .settings_changed(&["index.roots".to_owned()], &app);
    let deadline = Instant::now() + Duration::from_secs(20);
    while !app.harvest.roots().contains(&root) {
        assert!(
            Instant::now() < deadline,
            "the folder indexed never read back"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let pane = app.workspace.read().active_id();
    app.dispatch(&Invocation::with_args(
        "query.search",
        &serde_json::json!({"expr": "about:invoice", "root": root}),
    ))
    .unwrap();
    let complete = app.pump_until_complete(pane, Duration::from_secs(30));
    let failed = app
        .workspace
        .read()
        .pane(pane)
        .unwrap()
        .listing
        .error()
        .map(skwir_core::words::Words::say);
    assert!(complete && failed.is_none(), "{failed:?}");
    assert_eq!(
        rests_on(&app),
        Some(Proof::NotCovered(skwir_core::coverage::Why::Unread))
    );
}

/// Fetching the model makes a request of its own: an agent's call asks
/// the user first, the question naming both servers and what each reads,
/// and nothing is fetched until the user allows it; refused, nothing is.
#[test]
fn an_agent_is_asked_before_the_model_is_fetched() {
    use skwir_plugin_control::PlanMode;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    let tmp = tempfile::tempdir_in(base).unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    app.settings
        .set("plugins.semantic.enabled", toml::Value::Boolean(true));
    let fetches = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&fetches);
    let there = Arc::new(AtomicBool::new(false));
    let put = Arc::clone(&there);
    // A stand-in: never the network in a test. Fetched, no model is
    // found all the same (none is made here).
    let semantic = Arc::new(
        skwir_plugin_semantic::SemanticPlugin::with_model(|| None).fetching_with(move |_, _, _| {
            counted.fetch_add(1, Ordering::SeqCst);
            put.store(true, Ordering::SeqCst);
            Ok(())
        }),
    );
    app.plugins
        .add(Arc::clone(&semantic) as Arc<dyn Plugin>, &app);
    let spec = app.commands.get("semantic.fetch").unwrap();
    assert_eq!(
        skwir_core::permissions::for_agent(&app.settings, &spec),
        skwir_core::permissions::AgentGate::Asks
    );
    let offer = skwir_plugin_semantic::pack::offered();
    let original = offer.made.as_ref().unwrap();
    let description = spec.description.say();
    for server in [
        skwir_plugin_semantic::fetch::server_of(&offer),
        skwir_plugin_semantic::fetch::server_of(&original.from),
    ] {
        assert!(
            !server.is_empty() && description.contains(&server),
            "{description}"
        );
    }

    for allow in [false, true] {
        let answering = {
            let app = Arc::clone(&app);
            std::thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(20);
                loop {
                    if let Some(question) = app.take_questions().pop() {
                        assert!(question.detail.say().contains("semantic.fetch"));
                        assert!(app.answer(question.id, allow));
                        return;
                    }
                    assert!(Instant::now() < deadline, "the agent's call asked nothing");
                    std::thread::sleep(Duration::from_millis(10));
                }
            })
        };
        let asked = Invocation::new("semantic.fetch");
        let answer = skwir_plugin_control::run(&app, &asked, PlanMode::Propose, &|| false);
        answering.join().unwrap();
        if allow {
            // Allowed: fetched once; no model there, which it says.
            let error = answer.expect_err("no model found after the stand-in");
            assert!(error.to_string().contains("No model"), "{error:#}");
            assert_eq!(fetches.load(Ordering::SeqCst), 1);
            assert!(there.load(Ordering::SeqCst));
        } else {
            let error = answer.expect_err("refused");
            assert!(error.to_string().contains("did not allow"), "{error:#}");
            assert_eq!(fetches.load(Ordering::SeqCst), 0, "fetched unasked");
        }
    }
}
