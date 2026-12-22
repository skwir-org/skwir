//! The window's channel, end to end (ADR-043): an MCP client lists the
//! commands as tools and calls them; a plan is proposed and answered when
//! the user applies or dismisses it, printed, or applied as the user's own
//! action. Over a socket in a temporary folder, never the user's channel.
#![cfg(unix)]

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rmcp::ServiceExt as _;
use serde_json::{Value, json};
use skwir_core::app::AppConfig;
use skwir_core::command::{Invocation, NoArgs, Outcome, Topic};
use skwir_core::op::Mkdir;
use skwir_core::words::Words;
use skwir_core::{App, Plan};
use skwir_plugin_control::channel::Address;
use skwir_plugin_control::client;
use skwir_plugin_control::{PlanMode, serve};

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct Make {
    name: String,
}

/// An app with a command that answers a value and one that plans a folder
/// in `root`.
fn app(root: &Path) -> Arc<App> {
    let app = App::new(AppConfig::ephemeral(root.join("app"))).unwrap();
    app.commands
        .register::<NoArgs, _>(
            "test",
            Topic::Files,
            "test.answer",
            Words::as_written("Answer"),
            Words::as_written("Answers 42"),
            |_, _| Ok(Outcome::Value(json!(42))),
        )
        .reads();
    let folders = root.to_owned();
    app.commands
        .register::<Make, _>(
            "test",
            Topic::Files,
            "test.make",
            Words::as_written("Make a folder"),
            Words::as_written("Makes a folder of this name"),
            move |args, _| {
                let mut plan = Plan::new(Words::as_written("Make a folder"));
                plan.push(Mkdir {
                    path: folders.join(args.name),
                });
                Ok(Outcome::Plan(plan))
            },
        )
        .plans();
    // Acts without a plan: an agent asks first.
    app.commands.register::<NoArgs, _>(
        "test",
        Topic::Files,
        "test.act",
        Words::as_written("Act"),
        Words::as_written("Acts at once"),
        |_, _| Ok(Outcome::Value(json!("acted"))),
    );
    // Answers the window's own question: never an agent's.
    app.commands
        .register::<NoArgs, _>(
            "test",
            Topic::Files,
            "test.answer_dialog",
            Words::as_written("Answer the dialog"),
            Words::as_written("Presses for the user"),
            |_, _| Ok(Outcome::Done),
        )
        .user_only();
    // Names a path in its answer.
    let named = root.to_owned();
    app.commands
        .register::<NoArgs, _>(
            "test",
            Topic::Files,
            "test.paths",
            Words::as_written("Paths"),
            Words::as_written("Answers paths"),
            move |_, _| {
                Ok(Outcome::Value(json!({
                    "entries": [
                        { "name": "id", "path": named.join("keys").join("id") },
                        { "name": "notes.txt", "path": named.join("notes.txt") },
                    ],
                })))
            },
        )
        .reads();
    app
}

/// `root/keys` private, as the Privacy page would list it.
fn keys_private(app: &App, root: &Path) {
    let mut record = toml::Table::new();
    record.insert(
        "path".into(),
        toml::Value::String(root.join("keys").display().to_string()),
    );
    app.settings.set(
        skwir_core::permissions::FOLDERS_KEY,
        toml::Value::Array(vec![toml::Value::Table(record)]),
    );
}

fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(Instant::now() < deadline, "{what} timed out");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn arguments(value: Value) -> serde_json::Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => serde_json::Map::new(),
    }
}

/// A server at a fresh address in `root`, listening.
fn listening(app: &Arc<App>, root: &Path) -> (skwir_plugin_control::Server, Address) {
    let address = Address(root.join("channel").join("control.sock"));
    let server = serve(app, address.clone());
    wait_until("listening", || address.0.exists());
    (server, address)
}

/// A raw MCP caller may put anything in metadata. Unlike `client::call`,
/// this always connects to the agent endpoint, as `skwir mcp` does.
fn untrusted_call(address: &Address, name: &str, args: Value, mode: &str) -> (Value, bool) {
    use rmcp::model::{CallToolRequestParams, MetaObject, RequestMetaObject};

    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let stream = skwir_plugin_control::channel::connect(address)
                .await
                .unwrap();
            let agent = ().serve(stream).await.unwrap();
            let mut request = CallToolRequestParams::new(skwir_plugin_control::tool_name(name))
                .with_arguments(arguments(args));
            request.meta = Some(RequestMetaObject(MetaObject(arguments(json!({
                "skwir/plan": mode,
            })))));
            let answer = agent.call_tool(request).await.unwrap();
            let text: String = answer
                .content
                .iter()
                .filter_map(|block| block.as_text().map(|text| text.text.as_str()))
                .collect();
            let _ = agent.cancel().await;
            (
                serde_json::from_str(&text).unwrap(),
                answer.is_error.unwrap_or(false),
            )
        })
}

#[test]
fn agent_metadata_never_grants_script_permissions() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    keys_private(&app, tmp.path());
    let (_server, address) = listening(&app, tmp.path());
    for mode in ["print", "apply"] {
        let (_, refused) = untrusted_call(&address, "test.answer_dialog", json!({}), mode);
        assert!(refused, "metadata must not grant a user-only command");
        let (seen, failed) = untrusted_call(&address, "test.paths", json!({}), mode);
        assert!(!failed);
        assert_eq!(seen["entries"].as_array().unwrap().len(), 1);
        assert_eq!(seen["entries"][0]["name"], "notes.txt");

        let endpoint = address.clone();
        let call = std::thread::spawn(move || {
            untrusted_call(&endpoint, "test.make", json!({ "name": mode }), mode)
        });
        let mut proposed = Vec::new();
        wait_until("the forged script call proposes", || {
            proposed.extend(app.take_proposals());
            !proposed.is_empty()
        });
        assert!(
            !tmp.path().join(mode).exists(),
            "never applied without review"
        );
        app.dismissed(proposed[0].id);
        let (answer, failed) = call.join().unwrap();
        assert!(!failed);
        assert_eq!(answer["verdict"], "dismissed");
    }
}

#[test]
fn an_agent_lists_the_commands_and_reads_a_value() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    let (_server, address) = listening(&app, tmp.path());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let tools = runtime.block_on(async {
        let stream = skwir_plugin_control::channel::connect(&address)
            .await
            .unwrap();
        let agent = ().serve(stream).await.unwrap();
        let tools = agent.list_all_tools().await.unwrap();
        let _ = agent.cancel().await;
        tools
    });
    let make = tools
        .iter()
        .find(|t| t.name == "test__make")
        .expect("a tool per command");
    assert_eq!(make.input_schema.get("type"), Some(&json!("object")));
    assert!(make.input_schema["properties"].get("name").is_some());
    assert!(tools.iter().all(|t| {
        t.name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    }));
    let answer = client::call(
        &address,
        "test.answer",
        arguments(json!({})),
        PlanMode::Propose,
    )
    .unwrap();
    assert_eq!(answer.value, json!(42));
    assert!(!answer.failed);
}

#[test]
fn an_agents_plan_waits_for_the_user_who_applies_or_dismisses_it() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    let (_server, address) = listening(&app, tmp.path());
    for apply in [true, false] {
        let name = if apply {
            "Applied folder"
        } else {
            "Dismissed folder"
        };
        let call = {
            let address = address.clone();
            std::thread::spawn(move || {
                client::call(
                    &address,
                    "test.make",
                    arguments(json!({ "name": name })),
                    PlanMode::Propose,
                )
            })
        };
        // The window takes the proposal; the user answers it.
        let mut proposed = Vec::new();
        wait_until("a proposal", || {
            proposed.extend(app.take_proposals());
            !proposed.is_empty()
        });
        let plan = proposed.remove(0);
        if apply {
            app.apply_whole(plan);
        } else {
            app.dismissed(plan.id);
        }
        let answer = call.join().unwrap().unwrap();
        assert!(!answer.failed, "{answer:?}");
        assert_eq!(answer.value["plan"], json!("Make a folder"));
        if apply {
            assert_eq!(answer.value["verdict"], json!("applied"));
            assert_eq!(answer.value["applied"], json!(1));
        } else {
            assert_eq!(answer.value["verdict"], json!("dismissed"));
        }
        assert_eq!(tmp.path().join(name).is_dir(), apply);
    }
}

#[test]
fn a_script_prints_a_plan_or_applies_it_as_the_users_own_action() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    let (_server, address) = listening(&app, tmp.path());
    let printed = client::call(
        &address,
        "test.make",
        arguments(json!({ "name": "Printed" })),
        PlanMode::Print,
    )
    .unwrap();
    assert_eq!(printed.value["title"], json!("Make a folder"));
    assert_eq!(printed.value["steps"].as_array().map(Vec::len), Some(1));
    assert!(!tmp.path().join("Printed").exists());
    let applied = client::call(
        &address,
        "test.make",
        arguments(json!({ "name": "Applied" })),
        PlanMode::Apply,
    )
    .unwrap();
    assert_eq!(applied.value["verdict"], json!("applied"));
    assert!(tmp.path().join("Applied").is_dir());
    assert!(app.take_proposals().is_empty(), "applied without review");
}

#[test]
fn an_agent_asks_before_a_command_that_acts_and_never_answers_for_the_user() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    let (_server, address) = listening(&app, tmp.path());
    // Listed for an agent, saying it asks first; the user's own is not.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let tools = runtime.block_on(async {
        let stream = skwir_plugin_control::channel::connect(&address)
            .await
            .unwrap();
        let agent = ().serve(stream).await.unwrap();
        let tools = agent.list_all_tools().await.unwrap();
        let _ = agent.cancel().await;
        tools
    });
    let act = tools.iter().find(|t| t.name == "test__act").unwrap();
    assert!(
        act.description
            .as_deref()
            .unwrap_or_default()
            .contains("asks the user")
    );
    assert!(!tools.iter().any(|t| t.name == "test__answer_dialog"));
    let answer = tools.iter().find(|t| t.name == "test__answer").unwrap();
    assert_eq!(
        answer.annotations.as_ref().and_then(|a| a.read_only_hint),
        Some(true)
    );

    for allow in [true, false] {
        let call = {
            let address = address.clone();
            std::thread::spawn(move || {
                client::call(
                    &address,
                    "test.act",
                    arguments(json!({})),
                    PlanMode::Propose,
                )
            })
        };
        // The window shows the question; the user answers it.
        let mut asked = Vec::new();
        wait_until("a question", || {
            asked.extend(app.take_questions());
            !asked.is_empty()
        });
        assert!(
            asked[0].title.english().contains("“Act”"),
            "{}",
            asked[0].title
        );
        assert!(app.answer(asked[0].id, allow));
        let answer = call.join().unwrap();
        if allow {
            assert_eq!(answer.unwrap().value, json!("acted"));
        } else {
            let error = answer.unwrap();
            assert!(error.failed, "{error:?}");
            assert!(
                error.value["error"]
                    .as_str()
                    .unwrap()
                    .contains("did not allow")
            );
        }
    }
    // What answers the user's own dialogs is refused, never asked.
    let refused = client::call(
        &address,
        "test.answer_dialog",
        arguments(json!({})),
        PlanMode::Propose,
    )
    .unwrap();
    assert!(refused.failed);
    assert!(app.take_questions().is_empty());
    // A script is the user's own: it acts without asking.
    let script = client::call(&address, "test.act", arguments(json!({})), PlanMode::Print).unwrap();
    assert_eq!(script.value, json!("acted"));
}

/// A command that says what an agent's call is in the user's words (a
/// password forgotten, ADR-172, 16) is asked in those words, not by its
/// id and arguments.
#[test]
fn an_agent_is_asked_for_in_the_commands_own_words() {
    use skwir_core::remembered::{Opens, agent_question, consequence};
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    app.commands
        .register::<NoArgs, _>(
            "test",
            Topic::Files,
            "test.forget",
            Words::as_written("Forget"),
            Words::as_written("Forgets a password"),
            |_, _| Ok(Outcome::Value(json!("forgotten"))),
        )
        .asks_agents(|_, _| {
            Some((
                agent_question(skwir_core::words::Name("Photos".into()), Opens::Vault),
                consequence(),
            ))
        });
    let (_server, address) = listening(&app, tmp.path());
    let call = {
        let address = address.clone();
        std::thread::spawn(move || {
            client::call(
                &address,
                "test.forget",
                arguments(json!({})),
                PlanMode::Propose,
            )
        })
    };
    let mut asked = Vec::new();
    wait_until("a question", || {
        asked.extend(app.take_questions());
        !asked.is_empty()
    });
    assert_eq!(
        asked[0].title.english(),
        "An agent asks to forget the password Skwir keeps for “Photos”"
    );
    assert_eq!(asked[0].detail, consequence());
    assert!(app.answer(asked[0].id, false));
    assert!(call.join().unwrap().unwrap().failed, "refused");
}

/// A setting only the user changes (what lets agents do more) is refused to
/// an agent and to a script, and nobody is asked: a yes would change
/// nothing. The user's own window changes it.
#[test]
fn a_setting_only_the_user_changes_is_refused_unasked() {
    use skwir_core::settings::SettingSpec;
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    let words = |text: &str| Words::as_written(text.to_owned());
    app.settings.declare(
        SettingSpec::toggle("test.wider", words("Let agents do more"), words(""), false)
            .for_the_user_alone(),
    );
    let (_server, address) = listening(&app, tmp.path());
    let changes = json!({ "changes": { "test.wider": "true" } });
    for mode in [PlanMode::Propose, PlanMode::Print] {
        let refused =
            client::call(&address, "settings.apply", arguments(changes.clone()), mode).unwrap();
        assert!(refused.failed, "{refused:?}");
        let why = refused.value["error"].as_str().unwrap();
        assert!(why.contains("only the user changes"), "{why}");
        assert!(app.take_questions().is_empty(), "nobody is asked");
        assert_ne!(app.settings.get::<bool>("test.wider"), Some(true));
    }
    app.dispatch(&Invocation::with_args("settings.apply", &changes))
        .unwrap();
    assert_eq!(app.settings.get::<bool>("test.wider"), Some(true));
}

/// What a command does with its arguments decides an agent's call
/// (ADR-044): `sort` changes what a pane shows, unasked, but given
/// `folders_first` the user's setting in all of their windows (ADR-145,
/// 3), which the user allows first, as a call of `settings.apply` asks.
#[test]
fn an_agent_asks_before_sort_changes_the_user_s_folders_first() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    let (_server, address) = listening(&app, tmp.path());
    let first = || {
        app.settings
            .get::<bool>(skwir_core::location::FOLDERS_FIRST)
            .unwrap_or(true)
    };
    let sorted = client::call(
        &address,
        "sort",
        arguments(json!({ "key": "size" })),
        PlanMode::Propose,
    )
    .unwrap();
    assert!(!sorted.failed, "{sorted:?}");
    assert!(
        app.take_questions().is_empty(),
        "a pane's order asks nothing"
    );
    for allow in [false, true] {
        let call = {
            let address = address.clone();
            std::thread::spawn(move || {
                client::call(
                    &address,
                    "sort",
                    arguments(json!({ "folders_first": false })),
                    PlanMode::Propose,
                )
            })
        };
        let mut asked = Vec::new();
        wait_until("a question", || {
            asked.extend(app.take_questions());
            !asked.is_empty()
        });
        assert!(app.answer(asked[0].id, allow));
        let answer = call.join().unwrap().unwrap();
        assert_eq!(answer.failed, !allow, "{answer:?}");
        assert_eq!(first(), !allow, "the setting changed once allowed");
    }
}

#[test]
fn an_agent_never_names_nor_sees_a_private_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    keys_private(&app, tmp.path());
    let (_server, address) = listening(&app, tmp.path());
    let named = client::call(
        &address,
        "test.make",
        arguments(json!({ "name": tmp.path().join("keys").join("x") })),
        PlanMode::Propose,
    )
    .unwrap();
    assert!(named.failed, "{named:?}");
    assert!(named.value["error"].as_str().unwrap().contains("private"));
    assert!(app.take_proposals().is_empty(), "nothing proposed");
    // What a command answers loses what names a private file.
    let answer = client::call(
        &address,
        "test.paths",
        arguments(json!({})),
        PlanMode::Propose,
    )
    .unwrap();
    let seen: Vec<&str> = answer.value["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(seen, ["notes.txt"]);
    // A script is the user's own: it sees what the user sees.
    let script = client::call(
        &address,
        "test.paths",
        arguments(json!({})),
        PlanMode::Print,
    )
    .unwrap();
    assert_eq!(script.value["entries"].as_array().map(Vec::len), Some(2));
}

#[test]
fn a_command_refused_says_why_and_no_window_says_so() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    let (server, address) = listening(&app, tmp.path());
    let unknown = client::call(
        &address,
        "test.nothing",
        arguments(json!({})),
        PlanMode::Propose,
    )
    .unwrap();
    assert!(unknown.failed);
    assert!(
        unknown.value["error"]
            .as_str()
            .is_some_and(|e| !e.is_empty())
    );
    let wrong = client::call(
        &address,
        "test.make",
        arguments(json!({ "nme": 1 })),
        PlanMode::Propose,
    )
    .unwrap();
    assert!(wrong.failed, "{wrong:?}");
    // Turned off: the socket goes, and a call says no window listens.
    drop(server);
    assert!(!address.0.exists());
    let error = client::call(
        &address,
        "test.answer",
        arguments(json!({})),
        PlanMode::Propose,
    )
    .unwrap_err();
    assert!(client::not_listening(&error), "{error:#}");
}

/// The folder made open to others before the window listens (as the
/// marker of the Skwir taking launches made it, written first at a
/// start): closed to them, and only then the socket made there.
#[test]
fn a_folder_of_the_users_open_to_others_is_closed_before_it_listens() {
    use std::os::unix::fs::PermissionsExt as _;
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    let folder = tmp.path().join("open");
    std::fs::create_dir(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    let address = Address(folder.join("control.sock"));
    let server = serve(&app, address.clone());
    wait_until("listening", || address.0.exists());
    let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700, "no socket where others could reach it");
    let answer = client::call(
        &address,
        "test.answer",
        arguments(json!({})),
        PlanMode::Propose,
    )
    .unwrap();
    assert_eq!(answer.value, json!(42));
    drop(server);
}

/// What is not a folder of the user's (here a link to one) is never
/// listened in.
#[test]
fn a_link_in_place_of_the_folder_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    let elsewhere = tmp.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    let folder = tmp.path().join("linked");
    std::os::unix::fs::symlink(&elsewhere, &folder).unwrap();
    let address = Address(folder.join("control.sock"));
    let server = serve(&app, address.clone());
    std::thread::sleep(Duration::from_millis(300));
    assert!(!address.0.exists(), "no socket through the link");
    drop(server);
}

#[test]
fn a_socket_left_by_a_crash_is_replaced_and_one_in_use_is_not_taken() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    let folder = tmp.path().join("channel");
    {
        use std::os::unix::fs::DirBuilderExt as _;
        // As the plugin makes it: the user's alone.
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&folder)
            .unwrap();
    }
    let address = Address(folder.join("control.sock"));
    // A skwir that ended without removing its socket.
    drop(std::os::unix::net::UnixListener::bind(&address.0).unwrap());
    assert!(address.0.exists());
    let first = serve(&app, address.clone());
    wait_until("the first answers", || {
        client::call(
            &address,
            "test.answer",
            arguments(json!({})),
            PlanMode::Propose,
        )
        .is_ok()
    });
    // A second skwir finds it taken and leaves it to the first.
    let second = serve(&app, address.clone());
    drop(second);
    let answer = client::call(
        &address,
        "test.answer",
        arguments(json!({})),
        PlanMode::Propose,
    )
    .unwrap();
    assert_eq!(answer.value, json!(42));
    drop(first);
}

#[test]
fn what_an_agent_counts_leaves_private_files_out() {
    use skwir_core::Location;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("home");
    std::fs::create_dir_all(root.join("keys")).unwrap();
    std::fs::create_dir_all(root.join("diary")).unwrap();
    std::fs::write(root.join("diary").join(".private"), "").unwrap();
    std::fs::write(root.join("notes.txt"), "notes").unwrap();
    let app = app(tmp.path());
    keys_private(&app, &root);
    app.commands
        .register::<NoArgs, _>(
            "test",
            Topic::Files,
            "test.targets",
            Words::as_written("Targets"),
            Words::as_written("The names of what a command is handed"),
            |_, app| {
                let names: Vec<String> = app
                    .targets(None, Vec::new())?
                    .iter()
                    .map(|r| r.path.file_name().unwrap().to_string_lossy().into_owned())
                    .collect();
                Ok(Outcome::Value(json!(names)))
            },
        )
        .reads();
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::from_path(&root)).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
    {
        let mut ws = app.workspace.write();
        let p = ws.pane_mut(pane).unwrap();
        let all: Vec<_> = p.order().to_vec();
        p.selection.set(all);
    }
    let (_server, address) = listening(&app, tmp.path());
    let call = |name: &str, args: Value, mode| {
        client::call(&address, name, arguments(args), mode)
            .unwrap()
            .value
    };
    let names = |listed: &Value| -> Vec<String> {
        listed["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["name"].as_str().unwrap().to_owned())
            .collect()
    };
    // What the pane shows: no number tells of the private folders.
    let shown = call("entries", json!({}), PlanMode::Propose);
    assert_eq!(names(&shown), ["notes.txt"]);
    assert_eq!(shown["total"], 1);
    assert_eq!(shown["selected"], 1);
    // A folder listed without showing it: the same.
    let listed = call("entries", json!({ "location": root }), PlanMode::Propose);
    assert_eq!(names(&listed), ["notes.txt"]);
    assert_eq!(listed["total"], 1);
    // What the selection hands a command for an agent.
    assert_eq!(
        call("test.targets", json!({}), PlanMode::Propose),
        json!(["notes.txt"])
    );
    // A script is the user's own: it counts what the user sees.
    let script = call("entries", json!({}), PlanMode::Print);
    assert_eq!(script["total"], 3);
    assert_eq!(names(&script), ["diary", "keys", "notes.txt"]);
    assert_eq!(
        call("test.targets", json!({}), PlanMode::Print)
            .as_array()
            .map(Vec::len),
        Some(3)
    );
}

/// A plan that asks for review (what a cleaner found) is proposed though
/// a script asks to apply it, and its answer waits for the user's verdict;
/// with no window to show it, it is refused, and nothing applies.
#[test]
fn a_scripts_apply_of_a_plan_asking_review_waits_for_the_user() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path());
    let folders = tmp.path().to_owned();
    app.commands
        .register::<Make, _>(
            "test",
            Topic::Files,
            "test.found",
            Words::as_written("Make what was found"),
            Words::as_written("Makes a folder, after review"),
            move |args, _| {
                let mut plan = Plan::new(Words::as_written("make a folder found"));
                plan.push(Mkdir {
                    path: folders.join(args.name),
                });
                Ok(Outcome::Plan(plan.asking_review()))
            },
        )
        .plans();
    let (_server, address) = listening(&app, tmp.path());
    let refused = client::call(
        &address,
        "test.found",
        arguments(json!({ "name": "No window" })),
        PlanMode::Apply,
    )
    .unwrap();
    assert!(refused.failed, "{refused:?}");
    assert_eq!(refused.value["verdict"], json!("unanswered"));
    assert!(
        refused.value["error"]
            .to_string()
            .contains("no window is open"),
        "{refused:?}"
    );
    assert!(!tmp.path().join("No window").exists());
    assert!(app.take_proposals().is_empty());

    app.set_window_shown();
    let call = {
        let address = address.clone();
        std::thread::spawn(move || {
            client::call(
                &address,
                "test.found",
                arguments(json!({ "name": "Reviewed" })),
                PlanMode::Apply,
            )
        })
    };
    let mut proposed = Vec::new();
    wait_until("a proposal", || {
        proposed.extend(app.take_proposals());
        !proposed.is_empty()
    });
    let plan = proposed.remove(0);
    assert!(
        !tmp.path().join("Reviewed").exists(),
        "not applied unreviewed"
    );
    assert_eq!(
        plan.by.as_ref().map(Words::english).as_deref(),
        Some("A script")
    );
    app.apply_whole(plan);
    let answer = call.join().unwrap().unwrap();
    assert!(!answer.failed, "{answer:?}");
    assert_eq!(answer.value["verdict"], json!("applied"));
    assert!(tmp.path().join("Reviewed").is_dir());
}
