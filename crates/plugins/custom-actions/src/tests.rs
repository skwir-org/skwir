use super::*;
use skwir_core::app::AppConfig;
use skwir_core::command::Invocation;
// What the tests on Unix alone use: scripts standing in for programs.
#[cfg(unix)]
use skwir_core::location::Location;
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::Duration;

fn record(id: &str, label: &str, line: &str, more: &[(&str, &str)]) -> toml::Value {
    let mut table = toml::Table::new();
    table.insert("id".into(), id.into());
    table.insert("label".into(), label.into());
    table.insert("line".into(), line.into());
    for (key, value) in more {
        table.insert((*key).into(), (*value).into());
    }
    toml::Value::Table(table)
}

fn with_actions(app: &App, plugin: &CustomActionsPlugin, actions: Vec<toml::Value>) {
    app.settings.set(ACTIONS_KEY, toml::Value::Array(actions));
    plugin.on_settings_changed(app, &[ACTIONS_KEY.to_owned()]);
}

fn ours(app: &App) -> Vec<(String, String)> {
    app.registry
        .menus
        .all()
        .iter()
        .filter(|m| {
            &*m.command.name == RUN
                || m.command.args.get("command").and_then(|c| c.as_str()) == Some(RUN)
        })
        .map(|m| (m.menu.clone(), m.title.english()))
        .collect()
}

fn forms(app: &App) -> Vec<String> {
    app.commands
        .get(RUN)
        .map(|spec| spec.forms.iter().map(|f| f.title.english()).collect())
        .unwrap_or_default()
}

#[test]
fn the_list_is_in_the_menus_and_the_palette_and_goes_with_the_plugin() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    assert!(ours(&app).is_empty() && forms(&app).is_empty());
    with_actions(
        &app,
        &plugin,
        vec![
            record("a1", "Open in Code", "code %F", &[]),
            record("b2", "Shrink", "shrink %F", &[("enabled", "x")]),
            record(
                "c3",
                "Sum",
                "sha256sum %F",
                &[("count", "several"), ("submenu", "Check")],
            ),
        ],
    );
    // "x" is no boolean: the record is on, as its default says.
    assert_eq!(
        ours(&app),
        [
            ("context".to_owned(), "Open in Code".to_owned()),
            ("preview".to_owned(), "Open in Code".to_owned()),
            ("context".to_owned(), "Shrink".to_owned()),
            ("preview".to_owned(), "Shrink".to_owned()),
            ("context".to_owned(), "Sum".to_owned()),
        ]
    );
    assert_eq!(
        forms(&app),
        [
            "Run “Open in Code”",
            "Run “Shrink”",
            "Run “Sum” from “Check”"
        ]
    );
    let mut off = record("b2", "Shrink", "shrink %F", &[]);
    off.as_table_mut()
        .unwrap()
        .insert("enabled".into(), toml::Value::Boolean(false));
    with_actions(&app, &plugin, vec![off]);
    assert!(
        ours(&app).is_empty() && forms(&app).is_empty(),
        "an action off is nowhere"
    );
    with_actions(
        &app,
        &plugin,
        vec![record("a1", "Open in Code", "code %F", &[])],
    );
    assert!(app.plugins.set_enabled(ID, false, &app));
    assert!(ours(&app).is_empty() && app.commands.get(RUN).is_none());
    assert!(app.plugins.set_enabled(ID, true, &app));
    assert_eq!(ours(&app).len(), 2, "back as the list says");
    assert_eq!(forms(&app), ["Run “Open in Code”"]);
}

#[test]
fn a_list_that_cannot_run_as_written_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    app.plugins
        .add(Arc::new(CustomActionsPlugin::default()), &app);
    let apply = |actions: Vec<toml::Value>| {
        let text = serde_json::to_string(&toml::Value::Array(actions)).unwrap();
        app.dispatch(&Invocation::with_args(
            "settings.apply",
            &serde_json::json!({ "changes": { ACTIONS_KEY: text } }),
        ))
    };
    let error = apply(vec![record("a1", "Print", "lpr %F | cat", &[])]).unwrap_err();
    assert!(
        format!("{error:#}").contains("means something to a shell"),
        "{error:#}"
    );
    let error = apply(vec![record("a1", "Edit", "editor", &[])]).unwrap_err();
    assert!(format!("{error:#}").contains("names no files"), "{error:#}");
    let error = apply(vec![record(
        "a1",
        "Edit",
        "editor %F",
        &[("types", "image dir")],
    )])
    .unwrap_err();
    assert!(format!("{error:#}").contains("names no type"), "{error:#}");
    // Open With's and the menu's own: two menus, one line of the palette.
    let error = apply(vec![
        record("a1", "Edit", "editor %F", &[]),
        record("b2", "Edit", "editor %F", &[("submenu", "@open_with")]),
    ])
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("the palette would say them alike"),
        "{error:#}"
    );
    apply(vec![record(
        "a1",
        "Edit",
        "editor %F",
        &[("types", "image, .gpx")],
    )])
    .unwrap();
}

/// A program that writes its arguments and the folder it ran in, one a
/// line, into `record` once it has them all.
#[cfg(unix)]
fn recorder(dir: &Path, record: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let program = dir.join("recorder");
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\n{{ printf '%s\\n' \"$@\"; pwd; }} > '{0}.tmp'\nmv '{0}.tmp' '{0}'\n",
            record.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    program
}

/// A terminal that writes into `record`, as [`recorder`] does, the option
/// that hands it a command and the command itself, as the script it is
/// given runs it (one that says when it ended, `open::watched_in`): its
/// line is the last but one.
#[cfg(all(unix, not(target_os = "macos")))]
fn recording_terminal(dir: &Path, record: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let terminal = dir.join("recording terminal");
    std::fs::write(
        &terminal,
        format!(
            "#!/bin/sh\n[ \"$2\" = /bin/sh ] || exit 1\n\
             ran=$(tail -n 2 \"$3\" | head -n 1)\n\
             {{ printf '%s\\n' \"$1\"; eval \"printf '%s\\\\n' $ran\"; pwd; }} > '{0}.tmp'\n\
             mv '{0}.tmp' '{0}'\n",
            record.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&terminal, std::fs::Permissions::from_mode(0o755)).unwrap();
    terminal
}

#[cfg(unix)]
fn wait_for(record: &Path) -> Vec<String> {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !record.exists() {
        assert!(
            std::time::Instant::now() < deadline,
            "the program never ran"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    std::fs::read_to_string(record)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[cfg(unix)]
#[test]
fn an_action_gives_each_name_whole_and_says_what_it_cannot_take() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("d");
    std::fs::create_dir(&dir).unwrap();
    let names = [
        "it's a b.txt",
        "$(touch made).txt",
        "two\nlines.txt",
        "; rm -rf x",
    ];
    for name in names {
        std::fs::write(dir.join(name), b"x").unwrap();
    }
    std::fs::create_dir(dir.join("sub")).unwrap();
    let record_path = tmp.path().join("argv.txt");
    let program = recorder(tmp.path(), &record_path);
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    let line = format!("'{}' --all %F", program.display());
    // How many arguments it was given, which a line each cannot tell where
    // a name holds a newline.
    let count_path = tmp.path().join("count.txt");
    let counts = format!(
        "sh -c \"echo \\$# > '{0}.tmp' && mv '{0}.tmp' '{0}'\" sh %F",
        count_path.display()
    );
    with_actions(
        &app,
        &plugin,
        vec![
            record("a1", "Record", &line, &[("applies", "files")]),
            record("d4", "Count", &counts, &[("applies", "files")]),
            record(
                "b2",
                "Folder",
                &format!("'{}' %f", program.display()),
                &[("applies", "here")],
            ),
            record(
                "c3",
                "Texts",
                &line,
                &[("types", ".txt"), ("applies", "both")],
            ),
        ],
    );
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::from_path(&dir)).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let entries: Vec<PathBuf> = names.iter().map(|n| dir.join(n)).collect();
    let run = |action: &str, entries: &[PathBuf]| {
        app.dispatch(&Invocation::with_args(
            RUN,
            &serde_json::json!({ "action": action, "entries": entries, "pane": pane }),
        ))
    };
    run("a1", &entries).unwrap();
    let lines = wait_for(&record_path);
    // Each name one argument, newline and all, the folder where they are.
    let mut expected: Vec<String> = vec!["--all".into()];
    for name in names {
        expected.extend(dir.join(name).to_string_lossy().lines().map(str::to_owned));
    }
    let (here, lines) = lines.split_last().expect("the folder where it ran");
    assert_eq!(lines, expected);
    // As the program finds itself there: a Mac's temporary folder is
    // reached through a link (`/var` to `/private/var`).
    assert_eq!(
        std::fs::canonicalize(here).unwrap(),
        std::fs::canonicalize(&dir).unwrap()
    );
    assert!(!dir.join("made").exists() && !tmp.path().join("made").exists());
    run("d4", &entries).unwrap();
    assert_eq!(
        wait_for(&count_path),
        [names.len().to_string()],
        "each name one argument, its newline within it"
    );

    std::fs::remove_file(&record_path).unwrap();
    run("b2", &[]).unwrap();
    // The folder given, then the one it runs in, as the program finds
    // itself there (a Mac's `/private/var`).
    let recorded = wait_for(&record_path);
    assert_eq!(recorded.len(), 2, "{recorded:?}");
    assert_eq!(recorded[0], dir.to_string_lossy());
    assert_eq!(
        std::fs::canonicalize(&recorded[1]).unwrap(),
        std::fs::canonicalize(&dir).unwrap()
    );

    let error = run("a1", &[dir.join("sub")]).unwrap_err();
    assert_eq!(format!("{error:#}"), "“Record” is for files");
    let error = run("c3", &[dir.join("sub")]).unwrap_err();
    assert!(format!("{error:#}").contains("is for “.txt”"), "{error:#}");
    let error = run("zz", &entries).unwrap_err();
    assert!(
        format!("{error:#}").contains("no custom action"),
        "{error:#}"
    );
}

#[cfg(unix)]
#[test]
fn an_action_s_output_is_copied_and_its_failure_said() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("a b.txt");
    std::fs::write(&file, b"x").unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    with_actions(
        &app,
        &plugin,
        vec![
            record("a1", "Name", "basename %f", &[("runs", "output")]),
            record(
                "b2",
                "Fails",
                "sh -c \"echo nope >&2; exit 3\" sh %F",
                &[("runs", "output")],
            ),
        ],
    );
    let run = |action: &str| {
        app.dispatch(&Invocation::with_args(
            RUN,
            &serde_json::json!({ "action": action, "entries": [&file, &file] }),
        ))
    };
    let Outcome::Clipboard { text, said } = run("a1").unwrap() else {
        panic!("no output copied");
    };
    assert_eq!(
        text, "a b.txt\na b.txt\n",
        "one run for each, their output joined"
    );
    assert_eq!(said.english(), "the output of “Name”");
    let error = run("b2").unwrap_err();
    assert_eq!(format!("{error:#}"), "it ended with status 3: nope");
}

/// What is copied is bound in all its runs, what each says of its work
/// (its errors) on its own: near the bound, a warning fails nothing.
#[cfg(unix)]
#[test]
fn what_is_copied_is_bound_in_all_and_a_warning_fails_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let (big, small) = (tmp.path().join("big"), tmp.path().join("small"));
    for file in [&big, &small] {
        std::fs::write(file, b"x").unwrap();
    }
    // Writes the bound but a few bytes for "big", else a word and a
    // warning on its way.
    let writer = tmp.path().join("writer");
    std::fs::write(
        &writer,
        format!(
            "#!/bin/sh
case \"$1\" in
*big) head -c {} /dev/zero | tr '\\0' x ;;
*) echo 'a warning on the way' >&2; printf ok ;;
esac
",
            super::run::OUTPUT_SIZE - 8
        ),
    )
    .unwrap();
    std::fs::set_permissions(&writer, std::fs::Permissions::from_mode(0o755)).unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    with_actions(
        &app,
        &plugin,
        vec![record(
            "a1",
            "Write",
            &format!("'{}' %f", writer.display()),
            &[("runs", "output")],
        )],
    );
    let run = |entries: &[&Path]| {
        app.dispatch(&Invocation::with_args(
            RUN,
            &serde_json::json!({ "action": "a1", "entries": entries }),
        ))
    };
    let Ok(Outcome::Clipboard { text, .. }) = run(&[&big, &small]) else {
        panic!("copied, the warning aside");
    };
    assert_eq!(text.len() as u64, super::run::OUTPUT_SIZE - 6);
    assert!(text.ends_with("xok"));
    let error = format!("{:#}", run(&[&big, &big]).unwrap_err());
    assert!(
        error.starts_with("together its runs wrote more than ")
            && error.ends_with(", too much to copy"),
        "{error}"
    );
}

/// An action run as an operation is shown in Activity while it runs,
/// as long as it takes, and gone once it ends; Cancel there stops it; a
/// failure says what the program wrote. Copy its output is shown so too.
#[cfg(unix)]
#[test]
fn an_operation_is_shown_until_it_ends_and_cancel_stops_it() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("a b.txt");
    std::fs::write(&file, b"x").unwrap();
    // Waits until told to go on, as a long conversion would.
    let waiter = tmp.path().join("waiter");
    std::fs::write(
        &waiter,
        "#!/bin/sh\nwhile [ ! -e \"$1.go\" ]; do sleep 0.02; done\necho done > \"$1.ran\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&waiter, std::fs::Permissions::from_mode(0o755)).unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    let waits = format!("'{}' %f", waiter.display());
    with_actions(
        &app,
        &plugin,
        vec![
            record("a1", "Wait", &waits, &[("runs", "operation")]),
            record("b2", "Copied", &waits, &[("runs", "output")]),
            record(
                "c3",
                "Fails",
                "sh -c \"echo nope >&2; exit 3\" sh %F",
                &[("runs", "operation")],
            ),
        ],
    );
    let run = |action: &str| {
        app.dispatch(&Invocation::with_args(
            RUN,
            &serde_json::json!({ "action": action, "entries": [&file] }),
        ))
    };
    let shown = || -> Vec<(u64, String)> {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let running: Vec<(u64, String)> = app
                .tasks
                .running()
                .into_iter()
                .map(|task| (task.id, task.title.english()))
                .collect();
            if !running.is_empty() {
                return running;
            }
            assert!(std::time::Instant::now() < deadline, "never shown");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let go = tmp.path().join("a b.txt.go");
    std::thread::scope(|scope| {
        let ran = scope.spawn(|| run("a1"));
        assert_eq!(shown()[0].1, "“Wait” on “a b.txt”");
        std::fs::write(&go, b"").unwrap();
        assert!(matches!(ran.join().unwrap(), Ok(Outcome::Done)));
    });
    assert!(app.tasks.running().is_empty(), "gone once it ended");
    assert!(tmp.path().join("a b.txt.ran").exists());

    std::fs::remove_file(&go).unwrap();
    for action in ["a1", "b2"] {
        std::thread::scope(|scope| {
            let ran = scope.spawn(|| run(action));
            let (id, _) = shown()[0].clone();
            assert!(app.tasks.cancel(id));
            let error = ran.join().unwrap().unwrap_err();
            assert!(format!("{error:#}").ends_with("was stopped"), "{error:#}");
        });
        assert!(app.tasks.running().is_empty());
    }

    let error = run("c3").unwrap_err();
    assert_eq!(format!("{error:#}"), "it ended with status 3: nope");
}

/// An operation's runs, one a file, go several at once: each here waits
/// until another started, which one after another never would. One
/// failing stops none of the others, and is said once all ended.
#[cfg(unix)]
#[test]
fn an_operation_s_runs_go_at_once_and_a_failure_stops_none() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let names = ["a.txt", "bad.txt", "c.txt"];
    for name in names {
        std::fs::write(tmp.path().join(name), b"x").unwrap();
    }
    let together = tmp.path().join("together");
    std::fs::write(
        &together,
        "#!/bin/sh\n\
         touch \"$1.started\"\n\
         i=0\n\
         while :; do\n\
           set -- \"$1\" \"$(dirname \"$1\")\"/*.started\n\
           [ $# -ge 3 ] && break\n\
           i=$((i+1)); [ $i -gt 200 ] && exit 9\n\
           sleep 0.02\n\
         done\n\
         case \"$1\" in *bad*) echo broken >&2; exit 4;; esac\n\
         touch \"$1.done\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&together, std::fs::Permissions::from_mode(0o755)).unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    with_actions(
        &app,
        &plugin,
        vec![record(
            "a1",
            "Together",
            &format!("'{}' %f", together.display()),
            &[("runs", "operation")],
        )],
    );
    let entries: Vec<PathBuf> = names.iter().map(|name| tmp.path().join(name)).collect();
    let error = app
        .dispatch(&Invocation::with_args(
            RUN,
            &serde_json::json!({ "action": "a1", "entries": entries }),
        ))
        .unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "1 of 3 runs failed: it ended with status 4: broken"
    );
    for done in ["a.txt.done", "c.txt.done"] {
        assert!(tmp.path().join(done).exists(), "{done}: the others ran");
    }
    assert!(app.tasks.running().is_empty());
}

/// What no pane lists (named by a script or an agent) is typed as a
/// listing types it: a folder is a folder, a link what it leads to.
#[cfg(unix)]
#[test]
fn what_no_pane_lists_is_typed_as_a_listing_types_it() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("sub");
    std::fs::create_dir(&folder).unwrap();
    let file = tmp.path().join("a.txt");
    std::fs::write(&file, b"x").unwrap();
    let to_folder = tmp.path().join("to sub");
    std::os::unix::fs::symlink(&folder, &to_folder).unwrap();
    let record_path = tmp.path().join("argv.txt");
    let program = recorder(tmp.path(), &record_path);
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    let line = format!("'{}' %F", program.display());
    with_actions(
        &app,
        &plugin,
        vec![
            record("f1", "Folders", &line, &[("applies", "folders")]),
            record("f2", "Files", &line, &[("applies", "files")]),
        ],
    );
    let run = |action: &str, entries: &[&Path]| {
        app.dispatch(&Invocation::with_args(
            RUN,
            &serde_json::json!({ "action": action, "entries": entries }),
        ))
    };
    run("f1", &[&folder, &to_folder]).unwrap();
    assert_eq!(
        wait_for(&record_path)[..2],
        [folder.to_string_lossy(), to_folder.to_string_lossy()]
    );
    let error = run("f2", &[&folder]).unwrap_err();
    assert_eq!(format!("{error:#}"), "“Files” is for files");
    let error = run("f1", &[&file]).unwrap_err();
    assert_eq!(format!("{error:#}"), "“Folders” is for folders");
}

/// An agent runs no action in a private folder: the folder shown is no
/// argument it wrote, and what runs there would answer it.
#[cfg(unix)]
#[test]
fn an_agent_runs_no_action_in_a_private_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let secret = tmp.path().join("secret");
    std::fs::create_dir(&secret).unwrap();
    std::fs::write(secret.join(skwir_core::permissions::MARKER), b"").unwrap();
    std::fs::write(secret.join("key.txt"), b"x").unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    with_actions(
        &app,
        &plugin,
        vec![record(
            "h1",
            "Where",
            "pwd",
            &[("applies", "here"), ("runs", "output")],
        )],
    );
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::from_path(&secret)).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert!(app.privacy().holds(&secret));
    let run = || {
        app.dispatch(&Invocation::with_args(
            RUN,
            &serde_json::json!({ "action": "h1", "pane": pane }),
        ))
    };
    let refused = skwir_core::permissions::as_agent(app.privacy(), run).unwrap_err();
    assert!(
        refused
            .chain()
            .any(<dyn std::error::Error + 'static>::is::<skwir_core::permissions::Refused>),
        "{refused:#}"
    );
    // The user's own call runs there.
    let Ok(Outcome::Clipboard { text, .. }) = run() else {
        panic!("the user's call copies what it wrote");
    };
    assert!(text.trim_end().ends_with("secret"), "{text:?}");
}

/// An operation asked from the window is waited for on a thread of its
/// own: no worker, and no remote's lane, is held while its program runs.
#[cfg(unix)]
#[test]
fn an_operation_from_the_window_holds_no_worker_while_it_runs() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("a.txt");
    std::fs::write(&file, b"x").unwrap();
    let waiter = tmp.path().join("waiter");
    std::fs::write(
        &waiter,
        "#!/bin/sh\nwhile [ ! -e \"$1.go\" ]; do sleep 0.02; done\necho done > \"$1.ran\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&waiter, std::fs::Permissions::from_mode(0o755)).unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    with_actions(
        &app,
        &plugin,
        vec![record(
            "a1",
            "Wait",
            &format!("'{}' %f", waiter.display()),
            &[("runs", "operation")],
        )],
    );
    // This test's thread stands for the window's.
    skwir_core::scheduler::mark_window_thread(&app.scheduler);
    let asked = app.dispatch(&Invocation::with_args(
        RUN,
        &serde_json::json!({ "action": "a1", "entries": [&file] }),
    ));
    assert!(matches!(asked, Ok(Outcome::Done)));
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let shared = skwir_core::scheduler::Lane::SHARED;
    while app.tasks.running().is_empty() || app.scheduler.stalled(shared).is_some() {
        assert!(
            std::time::Instant::now() < deadline,
            "the operation is shown, and no job of the lane runs meanwhile"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut go = file.as_os_str().to_owned();
    go.push(".go");
    std::fs::write(&go, b"").unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !app.tasks.running().is_empty() {
        assert!(std::time::Instant::now() < deadline, "it ends");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(tmp.path().join("a.txt.ran").exists());
}

/// A request's runs in the background go in turns, a few at once, the
/// next as one ends; programs left open (a window of their own) hold back
/// no other action.
#[cfg(unix)]
#[test]
fn runs_in_the_background_go_in_turns_and_hold_back_no_other_action() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("d");
    std::fs::create_dir(&dir).unwrap();
    // Stays open until told to end, as a program with a window would.
    let open = tmp.path().join("open");
    std::fs::write(
        &open,
        "#!/bin/sh\ntouch \"$1.started\"\nwhile [ ! -e \"$1.go\" ]; do sleep 0.05; done\ntouch \"$1.ended\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
    let record_path = tmp.path().join("argv.txt");
    let recorder = recorder(tmp.path(), &record_path);
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    with_actions(
        &app,
        &plugin,
        vec![
            record("a1", "Open", &format!("'{}' %f", open.display()), &[]),
            record("b2", "Record", &format!("'{}' %F", recorder.display()), &[]),
        ],
    );
    let files: Vec<PathBuf> = (0..=super::run::BACKGROUND_AT_ONCE)
        .map(|at| dir.join(format!("f{at:02}")))
        .collect();
    for file in &files {
        std::fs::write(file, b"x").unwrap();
    }
    let marked = |file: &Path, mark: &str| {
        let mut name = file.as_os_str().to_owned();
        name.push(mark);
        PathBuf::from(name)
    };
    let wait_until = |what: &str, done: &dyn Fn() -> bool| {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(std::time::Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let (first, last) = files.split_at(super::run::BACKGROUND_AT_ONCE);
    app.dispatch(&Invocation::with_args(
        RUN,
        &serde_json::json!({ "action": "a1", "entries": &files }),
    ))
    .unwrap();
    wait_until("the first turns never started", &|| {
        first.iter().all(|f| marked(f, ".started").exists())
    });
    // Another action runs while all those stay open.
    app.dispatch(&Invocation::with_args(
        RUN,
        &serde_json::json!({ "action": "b2", "entries": [&files[0]] }),
    ))
    .unwrap();
    assert_eq!(wait_for(&record_path)[0], files[0].to_string_lossy());
    // None of the first ended: the last waits its turn.
    assert!(!marked(&last[0], ".started").exists());
    std::fs::write(marked(&first[0], ".go"), b"").unwrap();
    wait_until("the next never started once one ended", &|| {
        marked(&last[0], ".started").exists()
    });
    for file in &files {
        std::fs::write(marked(file, ".go"), b"").unwrap();
    }
    wait_until("every run ends", &|| {
        files.iter().all(|f| marked(f, ".ended").exists())
    });
}

/// A Nautilus script is told what Nautilus tells it: many read the chosen
/// paths from its variables, not from their arguments.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn a_nautilus_script_is_told_what_nautilus_tells_it() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("d");
    std::fs::create_dir(&dir).unwrap();
    let files = [dir.join("a b.txt"), dir.join("c.txt")];
    for file in &files {
        std::fs::write(file, b"x").unwrap();
    }
    let record_path = tmp.path().join("told.txt");
    let scripts = tmp.path().join("data/nautilus/scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    let script = scripts.join("Show");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n{{ printf '%s' \"$NAUTILUS_SCRIPT_SELECTED_FILE_PATHS\"; printf '%s\\n' \"$NAUTILUS_SCRIPT_CURRENT_URI\"; }} > '{0}.tmp'\nmv '{0}.tmp' '{0}'\n",
            record_path.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::reading(others::Dirs {
        data: tmp.path().join("data"),
        config: tmp.path().join("config"),
    }));
    app.plugins.add(plugin.clone(), &app);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while forms(&app).is_empty() {
        assert!(std::time::Instant::now() < deadline, "nothing was read");
        std::thread::sleep(Duration::from_millis(10));
    }
    app.dispatch(&Invocation::with_args(
        RUN,
        &serde_json::json!({ "action": "nautilus:Show", "entries": &files }),
    ))
    .unwrap();
    assert_eq!(
        wait_for(&record_path),
        [
            files[0].to_string_lossy().into_owned(),
            files[1].to_string_lossy().into_owned(),
            skwir_platform::uri::file_uri(&dir),
        ],
        "each path on a line, and the folder's address"
    );
}

/// A Nautilus variable past what one may hold is left out, and the
/// script still runs, its arguments naming every file: a variable too
/// long fails the whole start (E2BIG), arguments and all.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn a_nautilus_variable_too_long_is_left_out_and_the_script_runs() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("d");
    std::fs::create_dir(&dir).unwrap();
    // A thousand paths of more than 131 bytes: past 128 KiB together.
    let files: Vec<PathBuf> = (0..1000)
        .map(|at| dir.join(format!("{at:04}-{}", "x".repeat(130))))
        .collect();
    for file in &files {
        std::fs::write(file, b"x").unwrap();
    }
    let record_path = tmp.path().join("told.txt");
    let scripts = tmp.path().join("data/nautilus/scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    let script = scripts.join("Count");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n{{ echo \"$#\"; echo \"${{NAUTILUS_SCRIPT_SELECTED_FILE_PATHS+set}}\"; echo \"${{NAUTILUS_SCRIPT_SELECTED_URIS+set}}\"; echo \"$NAUTILUS_SCRIPT_CURRENT_URI\"; }} > '{0}.tmp'\nmv '{0}.tmp' '{0}'\n",
            record_path.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    // As skwir started from a Nautilus script holds the selection it had:
    // what is left out is unset, never this. One test per process under
    // nextest, before any thread of the app: setting it is sound here.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("NAUTILUS_SCRIPT_SELECTED_FILE_PATHS", "/inherited\n");
        std::env::set_var("NAUTILUS_SCRIPT_SELECTED_URIS", "file:///inherited\n");
    }
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::reading(others::Dirs {
        data: tmp.path().join("data"),
        config: tmp.path().join("config"),
    }));
    app.plugins.add(plugin.clone(), &app);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while forms(&app).is_empty() {
        assert!(std::time::Instant::now() < deadline, "nothing was read");
        std::thread::sleep(Duration::from_millis(10));
    }
    app.dispatch(&Invocation::with_args(
        RUN,
        &serde_json::json!({ "action": "nautilus:Count", "entries": &files }),
    ))
    .unwrap();
    assert_eq!(
        wait_for(&record_path),
        [
            "1000".to_owned(),
            String::new(),
            String::new(),
            skwir_platform::uri::file_uri(&dir),
        ],
        "every file an argument; the paths and addresses unset, not inherited; the folder's told"
    );
}

/// One action of PCManFM-Qt's or Caja's shown both for what is chosen and
/// on the folder's background reads apart in the palette and in Settings'
/// list (CO-3): the second says it runs in the folder shown.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn a_found_action_on_the_folder_s_background_reads_apart() {
    let tmp = tempfile::tempdir().unwrap();
    let actions = tmp.path().join("data/file-manager/actions");
    std::fs::create_dir_all(&actions).unwrap();
    std::fs::write(
        actions.join("terminal.desktop"),
        "[Desktop Entry]\nType=Action\nName=Open Terminal\nTargetLocation=true\nProfiles=p;\n[X-Action-Profile p]\nExec=true %f\n",
    )
    .unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::reading(others::Dirs {
        data: tmp.path().join("data"),
        config: tmp.path().join("config"),
    }));
    app.plugins.add(plugin.clone(), &app);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while forms(&app).len() < 2 {
        assert!(std::time::Instant::now() < deadline, "nothing was read");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        forms(&app),
        [
            "Run “Open Terminal” (PCManFM-Qt, Caja)",
            "Run “Open Terminal” in the folder shown (PCManFM-Qt, Caja)"
        ]
    );
    let listed = plugin.state.found_list(&app);
    let labels: Vec<String> = listed["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| {
            skwir_core::words::data::deserialize(record["label"].clone())
                .unwrap()
                .english()
        })
        .collect();
    assert_eq!(
        labels,
        ["Open Terminal", "Open Terminal (in the folder shown)"]
    );
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn other_file_managers_actions_are_offered_until_turned_off() {
    let tmp = tempfile::tempdir().unwrap();
    let actions = tmp.path().join("data/nemo/actions");
    std::fs::create_dir_all(&actions).unwrap();
    std::fs::write(
        actions.join("count.nemo_action"),
        "[Nemo Action]\nName=Count lines\nExec=wc -l %F\n",
    )
    .unwrap();
    std::fs::write(
        actions.join("parent.nemo_action"),
        "[Nemo Action]\nName=In parent\nExec=tool %P\n",
    )
    .unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::reading(others::Dirs {
        data: tmp.path().join("data"),
        config: tmp.path().join("config"),
    }));
    app.plugins.add(plugin.clone(), &app);
    // Read on a worker once registered.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while forms(&app).is_empty() {
        assert!(std::time::Instant::now() < deadline, "nothing was read");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        forms(&app),
        ["Run “Count lines” (Nemo)"],
        "what is left out is not offered, and the palette says whose it is"
    );
    assert_eq!(
        ours(&app),
        [
            ("context".to_owned(), "Count lines".to_owned()),
            ("preview".to_owned(), "Count lines".to_owned()),
        ],
        "the menus say it as written"
    );
    // One of the user's of that name reads apart in the palette.
    with_actions(
        &app,
        &plugin,
        vec![record("a1", "Count lines", "wc -w %F", &[])],
    );
    assert_eq!(
        forms(&app),
        ["Run “Count lines”", "Run “Count lines” (Nemo)"]
    );
    with_actions(&app, &plugin, Vec::new());
    let listed = plugin.state.found_list(&app);
    let records = listed["records"].as_array().unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["tick"]["on"], true);
    assert!(
        records[1].get("tick").is_none(),
        "nothing turns on what cannot run"
    );
    assert_eq!(listed["groups"][0]["id"], "nemo");

    let wait = |key: &str, id: &str, there: bool| {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while app
            .settings
            .get::<Vec<String>>(key)
            .unwrap_or_default()
            .iter()
            .any(|kept| kept == id)
            != there
        {
            assert!(
                std::time::Instant::now() < deadline,
                "{key} never kept {id}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        // What publishes once it is kept.
        std::thread::sleep(Duration::from_millis(100));
    };
    app.dispatch(&Invocation::with_args(
        FOUND_TICK,
        &serde_json::json!({ "id": "nemo:count", "on": false }),
    ))
    .unwrap();
    wait(HIDDEN_KEY, "nemo:count", true);
    assert!(forms(&app).is_empty());
    app.dispatch(&Invocation::with_args(
        FOUND_TICK,
        &serde_json::json!({ "id": "nemo:count", "on": true }),
    ))
    .unwrap();
    wait(HIDDEN_KEY, "nemo:count", false);
    assert_eq!(forms(&app), ["Run “Count lines” (Nemo)"]);
    app.dispatch(&Invocation::with_args(
        FOUND_FOLLOW,
        &serde_json::json!({ "manager": "nemo", "on": false }),
    ))
    .unwrap();
    wait(OFF_KEY, "nemo", true);
    assert!(
        forms(&app).is_empty(),
        "a file manager not followed offers nothing"
    );
    assert!(
        app.dispatch(&Invocation::with_args(
            FOUND_FOLLOW,
            &serde_json::json!({ "manager": "finder", "on": true }),
        ))
        .is_err()
    );
}

#[test]
fn a_key_and_an_agent_reach_an_action_by_its_id() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    with_actions(
        &app,
        &plugin,
        vec![record("a1", "Open in Code", "code %F", &[])],
    );
    // A key bound to the action, as the Keyboard page binds its form.
    let bindings = app.settings.spec(skwir_core::keymap::BINDINGS_KEY).unwrap();
    let bound = |args: &str| {
        let text = serde_json::json!([
            { "id": "k1", "keys": "ctrl-alt-o", "command": RUN, "args": args }
        ])
        .to_string();
        bindings.parse(&text)
    };
    bound(r#"{"action": "a1"}"#).unwrap();
    assert!(
        bound(r#"{"acton": "a1"}"#).is_err(),
        "an argument it does not take"
    );
    // An agent is asked before it runs one; it reads the list unasked.
    let spec = app.commands.get(RUN).unwrap();
    assert!(matches!(
        skwir_core::permissions::for_agent_call(
            &app.settings,
            &spec,
            &serde_json::json!({ "action": "a1" })
        ),
        skwir_core::permissions::AgentGate::Asks
    ));
    let Outcome::Value(listed) = app.dispatch(&Invocation::new(LIST)).unwrap() else {
        panic!("the list is data");
    };
    assert_eq!(listed[0]["id"], "a1");
    assert_eq!(listed[0]["line"], "code %F");
    assert_eq!(listed[0]["applies"], "both");
}

#[test]
fn open_with_offers_to_add_an_action_whatever_the_list_holds() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    let offered = |app: &App| {
        app.registry
            .menus
            .all()
            .iter()
            .filter(|m| &*m.command.name == ADD)
            .map(|m| m.submenu.as_ref().map(|s| s.id.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(offered(&app), [Some("open_with".into())]);
    // The list's items are put in place whole: it stays.
    with_actions(
        &app,
        &plugin,
        vec![record("a1", "Open in Code", "code %F", &[])],
    );
    assert_eq!(offered(&app), [Some("open_with".into())]);
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn a_terminal_closes_with_its_program_unless_kept_open() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("it's a b.txt");
    std::fs::write(&file, b"x").unwrap();
    let record_path = tmp.path().join("argv.txt");
    let terminal = recording_terminal(tmp.path(), &record_path);
    // One test per process under nextest; setting the environment is sound here.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("TERMINAL", &terminal);
    }
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    with_actions(
        &app,
        &plugin,
        vec![
            record("t1", "Edit", "vim %F", &[("runs", "terminal")]),
            record(
                "t2",
                "Look",
                "less %F",
                &[("runs", "terminal"), ("ends", "keep")],
            ),
        ],
    );
    let ran = |action: &str| {
        let _ = std::fs::remove_file(&record_path);
        app.dispatch(&Invocation::with_args(
            RUN,
            &serde_json::json!({ "action": action, "entries": [&file] }),
        ))
        .unwrap();
        wait_for(&record_path)
    };
    let closes = ran("t1");
    assert_eq!(
        closes[..3],
        [
            "-e".to_owned(),
            "vim".into(),
            file.to_string_lossy().into_owned()
        ],
        "the program alone: the terminal closes with it"
    );
    let keeps = ran("t2");
    assert_eq!(
        keeps[..2],
        ["-e".to_owned(), "/bin/sh".into()],
        "kept open on the user's shell"
    );
    assert!(keeps.iter().any(|arg| arg == "less"));
}

/// What a command line runs is said under its field as it is typed, or
/// why it cannot run: the list's own refusals, a program not installed.
#[test]
fn a_command_line_says_what_it_runs_or_why_it_cannot() {
    let say = |text: &str, values: &[(&str, &str)]| -> Result<String, String> {
        let values = values
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        match described(text, &values) {
            Ok(Outcome::Value(value)) => Ok(value
                .get("says")
                .and_then(|says| serde_json::from_value::<Words>(says.clone()).ok())
                .map(|says| says.english())
                .unwrap_or_default()),
            Ok(_) => Ok(String::new()),
            Err(error) => Err(format!("{error:#}")),
        }
    };
    let program = if cfg!(windows) { "cmd" } else { "sh" };
    assert_eq!(say("  ", &[]), Ok(String::new()));
    assert_eq!(
        say(&format!("{program} %F"), &[]),
        Ok(format!("Runs “{program}” once, given every chosen item."))
    );
    assert_eq!(
        say(&format!("{program} %f"), &[]),
        Ok(format!("Runs “{program}” once for each chosen item."))
    );
    assert_eq!(
        say(program, &[("applies", "here")]),
        Ok(format!("Runs “{program}” in the folder shown."))
    );
    assert_eq!(
        say(&format!("{program} %f"), &[("applies", "here")]),
        Ok(format!("Runs “{program}”, given the folder shown."))
    );
    let refused = say(program, &[]).unwrap_err();
    assert!(refused.contains("names no files"), "{refused}");
    let refused = say(&format!("{program} %f"), &[("runs", "terminal")]).unwrap_err();
    assert!(refused.contains("at once"), "{refused}");
    let refused = say("skwir-no-such-program-here %F", &[]).unwrap_err();
    assert!(refused.ends_with("is not installed"), "{refused}");
    assert!(say("a 'b %F", &[]).is_err());
}

/// A submenu's icon is the submenu's: given in one action's form, every
/// action naming it holds it; one put in the submenu takes it; taken off
/// in one, gone from all. An action's own icon, and the submenu's, show
/// in the menu; none shows by default.
#[test]
fn a_submenu_s_icon_is_the_same_in_every_action_naming_it() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let plugin = Arc::new(CustomActionsPlugin::default());
    app.plugins.add(plugin.clone(), &app);
    let icons = |app: &App| -> Vec<(String, String)> {
        let Some(toml::Value::Array(records)) = app.settings.get::<toml::Value>(ACTIONS_KEY) else {
            return Vec::new();
        };
        records
            .iter()
            .map(|r| {
                let text = |key: &str| {
                    r.get(key)
                        .and_then(toml::Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                };
                (text("id"), text("submenu_icon"))
            })
            .collect()
    };
    let a = |icon: &str| {
        record(
            "a1",
            "Play",
            "true %F",
            &[
                ("submenu", "Media"),
                ("submenu_icon", icon),
                ("icon", "play"),
            ],
        )
    };
    let b = |icon: &str| {
        record(
            "b2",
            "Cut",
            "true %F",
            &[("submenu", "Media"), ("submenu_icon", icon)],
        )
    };
    let c = record("c3", "Alone", "true %F", &[]);
    with_actions(&app, &plugin, vec![a("music"), b(""), c.clone()]);
    assert_eq!(
        icons(&app),
        [
            ("a1".into(), "music".into()),
            ("b2".into(), "music".into()),
            ("c3".into(), String::new())
        ]
    );

    // Changed in the second's form: the submenu's now, the first's too.
    with_actions(
        &app,
        &plugin,
        vec![a("music"), b("theme:folder-music"), c.clone()],
    );
    assert_eq!(icons(&app)[0].1, "theme:folder-music");

    // One put in the submenu takes its icon.
    let d = record("d4", "Join", "true %F", &[("submenu", "Media")]);
    with_actions(
        &app,
        &plugin,
        vec![
            a("theme:folder-music"),
            b("theme:folder-music"),
            c.clone(),
            d,
        ],
    );
    assert_eq!(icons(&app)[3].1, "theme:folder-music");

    // The menu shows the action's icon and the submenu's; none by default.
    let items = app.registry.menus.all();
    let of = |title: &str| {
        items
            .iter()
            .find(|i| i.menu == "context" && i.title.english() == title)
            .cloned()
            .unwrap()
    };
    assert_eq!(of("Play").icon.as_deref(), Some("play"));
    assert_eq!(
        of("Play").submenu.and_then(|s| s.icon).as_deref(),
        Some("theme:folder-music")
    );
    assert_eq!(of("Alone").icon, None);

    // Taken off in one: gone from all.
    let records = vec![
        a(""),
        b("theme:folder-music"),
        c,
        record(
            "d4",
            "Join",
            "true %F",
            &[("submenu", "Media"), ("submenu_icon", "theme:folder-music")],
        ),
    ];
    with_actions(&app, &plugin, records);
    assert!(
        icons(&app).iter().all(|(_, icon)| icon.is_empty()),
        "{:?}",
        icons(&app)
    );

    // Moved into a submenu by typing its name, the icon of the one it left
    // still in its form: it takes the submenu's, which stays (IP-9).
    let put = |id: &str, submenu: &str, icon: &str| {
        record(
            id,
            id,
            "true %F",
            &[("submenu", submenu), ("submenu_icon", icon)],
        )
    };
    with_actions(
        &app,
        &plugin,
        vec![put("e5", "Images", "image"), put("f6", "Sound", "music")],
    );
    with_actions(
        &app,
        &plugin,
        vec![put("e5", "Images", "image"), put("f6", "Images", "music")],
    );
    assert_eq!(
        icons(&app),
        [("e5".into(), "image".into()), ("f6".into(), "image".into())]
    );
    // Moved and given another icon in its form: the submenu's now.
    with_actions(
        &app,
        &plugin,
        vec![
            put("e5", "Images", "image"),
            put("f6", "Images", "image"),
            put("g7", "Sound", "music"),
        ],
    );
    with_actions(
        &app,
        &plugin,
        vec![
            put("e5", "Images", "image"),
            put("f6", "Images", "image"),
            put("g7", "Images", "theme:folder-pictures"),
        ],
    );
    assert!(
        icons(&app)
            .iter()
            .all(|(_, icon)| icon == "theme:folder-pictures"),
        "{:?}",
        icons(&app)
    );

    // Moved by typing into one that has no icon: it has none either, as
    // chosen among the suggestions (C2-1).
    with_actions(
        &app,
        &plugin,
        vec![put("h8", "Docs", ""), put("i9", "Sound", "music")],
    );
    with_actions(
        &app,
        &plugin,
        vec![put("h8", "Docs", ""), put("i9", "Docs", "music")],
    );
    assert_eq!(
        icons(&app),
        [("h8".into(), String::new()), ("i9".into(), String::new())]
    );
    // Moved by typing into one named for the first time: it keeps the
    // icon its form showed.
    with_actions(
        &app,
        &plugin,
        vec![put("h8", "Docs", ""), put("i9", "Letters", "")],
    );
    with_actions(
        &app,
        &plugin,
        vec![put("h8", "Docs", ""), put("i9", "Sound", "music")],
    );
    with_actions(
        &app,
        &plugin,
        vec![put("h8", "Docs", ""), put("i9", "Songs", "music")],
    );
    assert_eq!(icons(&app)[1].1, "music");

    // One a file holds that names no icon (a path) stays with its record
    // alone: never given to another, moved or added there (C2-2).
    with_actions(
        &app,
        &plugin,
        vec![
            put("j1", "Tools", "/srv/icons/tools.png"),
            put("k2", "Other", "archive"),
        ],
    );
    with_actions(
        &app,
        &plugin,
        vec![
            put("j1", "Tools", "/srv/icons/tools.png"),
            put("k2", "Tools", "archive"),
            put("l3", "Tools", ""),
        ],
    );
    assert_eq!(
        icons(&app),
        [
            ("j1".into(), "/srv/icons/tools.png".into()),
            ("k2".into(), String::new()),
            ("l3".into(), String::new())
        ]
    );
}
