use super::*;
use skwir_core::app::AppConfig;
use skwir_core::command::Invocation;
use skwir_core::location::Location;
use std::path::{Path, PathBuf};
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
    app.settings
        .set(ACTIONS_KEY, toml::Value::Array(actions));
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
            record("c3", "Sum", "sha256sum %F", &[("count", "several"), ("submenu", "Check")]),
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
        ["Run “Open in Code”", "Run “Shrink”", "Run “Sum” from “Check”"]
    );
    let mut off = record("b2", "Shrink", "shrink %F", &[]);
    off.as_table_mut()
        .unwrap()
        .insert("enabled".into(), toml::Value::Boolean(false));
    with_actions(&app, &plugin, vec![off]);
    assert!(ours(&app).is_empty() && forms(&app).is_empty(), "an action off is nowhere");
    with_actions(&app, &plugin, vec![record("a1", "Open in Code", "code %F", &[])]);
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
    app.plugins.add(Arc::new(CustomActionsPlugin::default()), &app);
    let apply = |actions: Vec<toml::Value>| {
        let text = serde_json::to_string(&toml::Value::Array(actions)).unwrap();
        app.dispatch(&Invocation::with_args(
            "settings.apply",
            &serde_json::json!({ "changes": { ACTIONS_KEY: text } }),
        ))
    };
    let error = apply(vec![record("a1", "Print", "lpr %F | cat", &[])]).unwrap_err();
    assert!(format!("{error:#}").contains("means something to a shell"), "{error:#}");
    let error = apply(vec![record("a1", "Edit", "editor", &[])]).unwrap_err();
    assert!(format!("{error:#}").contains("names no files"), "{error:#}");
    let error = apply(vec![record("a1", "Edit", "editor %F", &[("types", "image dir")])]).unwrap_err();
    assert!(format!("{error:#}").contains("names no type"), "{error:#}");
    apply(vec![record("a1", "Edit", "editor %F", &[("types", "image, .gpx")])]).unwrap();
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

#[cfg(unix)]
fn wait_for(record: &Path) -> Vec<String> {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !record.exists() {
        assert!(std::time::Instant::now() < deadline, "the program never ran");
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
    let names = ["it's a b.txt", "$(touch made).txt", "two\nlines.txt", "; rm -rf x"];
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
    with_actions(
        &app,
        &plugin,
        vec![
            record("a1", "Record", &line, &[("applies", "files")]),
            record("b2", "Folder", &format!("'{}' %f", program.display()), &[("applies", "here")]),
            record("c3", "Texts", &line, &[("types", ".txt"), ("applies", "both")]),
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
    expected.push(dir.to_string_lossy().into_owned());
    assert_eq!(lines, expected);
    assert!(!dir.join("made").exists() && !tmp.path().join("made").exists());

    std::fs::remove_file(&record_path).unwrap();
    run("b2", &[]).unwrap();
    assert_eq!(wait_for(&record_path), [dir.to_string_lossy(), dir.to_string_lossy()]);

    let error = run("a1", &[dir.join("sub")]).unwrap_err();
    assert_eq!(format!("{error:#}"), "“Record” is for files");
    let error = run("c3", &[dir.join("sub")]).unwrap_err();
    assert!(format!("{error:#}").contains("is for “.txt”"), "{error:#}");
    let error = run("zz", &entries).unwrap_err();
    assert!(format!("{error:#}").contains("no custom action"), "{error:#}");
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
            record("b2", "Fails", "sh -c \"echo nope >&2; exit 3\" sh %F", &[("runs", "output")]),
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
    assert_eq!(text, "a b.txt\na b.txt\n", "one run for each, their output joined");
    assert_eq!(said.english(), "the output of “Name”");
    let error = run("b2").unwrap_err();
    assert_eq!(format!("{error:#}"), "it ended with status 3: nope");
}
