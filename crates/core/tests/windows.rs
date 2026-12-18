//! Windows (ADR-122): each shows its own tabs, one at a time; the tabs
//! hidden in each sleep; a window's last tab closing closes the window,
//! which comes back whole; tabs move between windows; every window comes
//! back after a restart with its tabs and its shape.

mod common;

use std::path::Path;
use std::time::Duration;

use common::{active, app, home_tempdir, navigate};
use skwir_core::App;
use skwir_core::command::{Invocation, Outcome};
use skwir_core::location::Location;
use skwir_core::tabs::{LAST_TABS, LAST_WINDOWS, SavedTabs, SavedWindows};
use skwir_core::words::Words;
use skwir_core::workspace::{PaneId, TabId, WindowId};

const WAIT: Duration = Duration::from_secs(10);

#[allow(clippy::needless_pass_by_value)] // Callers write `json!(…)` in place.
fn run(app: &App, name: &str, args: serde_json::Value) -> Outcome {
    app.dispatch(&Invocation::with_args(name, &args))
        .unwrap_or_else(|e| panic!("{name}: {e:#}"))
}

#[allow(clippy::needless_pass_by_value)]
fn value(app: &App, name: &str, args: serde_json::Value) -> serde_json::Value {
    match run(app, name, args) {
        Outcome::Value(value) => value,
        other => panic!("{name}: no value but {other:?}"),
    }
}

fn windows(app: &App) -> Vec<WindowId> {
    app.workspace
        .read()
        .windows()
        .iter()
        .map(|w| w.id)
        .collect()
}

fn active_window(app: &App) -> WindowId {
    app.workspace.read().active_window_id()
}

fn tabs_of(app: &App, window: WindowId) -> Vec<TabId> {
    let ws = app.workspace.read();
    ws.window(window)
        .map(|w| w.tabs().iter().map(|t| t.id).collect())
        .unwrap_or_default()
}

fn shown_in(app: &App, window: WindowId) -> TabId {
    app.workspace
        .read()
        .window(window)
        .expect("window")
        .shown()
        .id
}

fn pane_of(app: &App, tab: TabId) -> PaneId {
    app.workspace.read().tab(tab).expect("tab").active
}

fn location_of(app: &App, pane: PaneId) -> Option<Location> {
    app.workspace.read().pane(pane)?.shown().cloned()
}

fn is_dormant(app: &App, pane: PaneId) -> bool {
    app.workspace.read().pane(pane).expect("pane").is_dormant()
}

fn id<T: serde::de::DeserializeOwned>(value: &serde_json::Value, key: &str) -> T {
    serde_json::from_value(value[key].clone()).unwrap_or_else(|e| panic!("{key}: {e}"))
}

/// Folders whose names carry what breaks naive handling: an apostrophe,
/// spaces, Unicode.
fn tree(root: &Path) {
    for dir in ["it's a folder", "second folder", "tröisième"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join("a file.txt"), b"x").unwrap();
}

#[test]
fn a_new_window_shows_the_pane_s_folder_and_commands_act_in_it() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let first = active_window(&app);
    let from = active(&app);
    let made = value(&app, "window.new", serde_json::json!({}));
    let window: WindowId = id(&made, "window");
    let pane: PaneId = id(&made, "pane");
    assert_eq!(windows(&app), vec![first, window]);
    assert_eq!(
        active_window(&app),
        window,
        "the new window is the one in use"
    );
    assert_eq!(active(&app), pane);
    assert_eq!(location_of(&app, pane), location_of(&app, from));
    assert!(app.pump_until_complete(pane, WAIT), "its folder is listed");
    assert_eq!(
        app.workspace.read().window(window).unwrap().made_from(),
        Some(first)
    );

    // A tab opened without a pane named goes to the window in use.
    run(
        &app,
        "tab.new",
        serde_json::json!({ "location": dir.path().join("second folder") }),
    );
    assert_eq!(tabs_of(&app, first).len(), 1);
    assert_eq!(tabs_of(&app, window).len(), 2);
    // One opened from a pane goes to that pane's window.
    run(
        &app,
        "tab.new",
        serde_json::json!({ "pane": from, "location": dir.path().join("tröisième") }),
    );
    assert_eq!(tabs_of(&app, first).len(), 2);

    let listed = value(&app, "window.list", serde_json::json!({}));
    let listed = listed.as_array().unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[1]["active"], serde_json::json!(true));
    let tabs = value(&app, "tab.list", serde_json::json!({}));
    let in_new = tabs
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["window"] == serde_json::json!(window))
        .count();
    assert_eq!(in_new, 2, "tab.list says each tab's window");
}

#[test]
fn each_window_shows_its_tab_and_lets_its_hidden_tabs_sleep() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let first = active_window(&app);
    let a = active(&app);
    let made = value(
        &app,
        "window.new",
        serde_json::json!({ "location": dir.path().join("it's a folder") }),
    );
    let b = id::<PaneId>(&made, "pane");
    assert!(app.pump_until_complete(b, WAIT));
    let opened = value(
        &app,
        "tab.new",
        serde_json::json!({ "location": dir.path().join("second folder") }),
    );
    let c: PaneId = id(&opened, "pane");
    assert!(app.pump_until_complete(c, WAIT));
    // The second window shows its new tab: its first sleeps, the first
    // window's tab stays listed, shown there.
    assert!(is_dormant(&app, b));
    assert!(
        !is_dormant(&app, a),
        "another window's tab shown stays listed"
    );
    assert_eq!(
        shown_in(&app, first),
        app.workspace.read().tab_of(a).unwrap()
    );

    // Shown again by position in the window in use.
    run(&app, "tab.select", serde_json::json!({ "index": 0 }));
    assert!(!is_dormant(&app, b));
    assert!(is_dormant(&app, c));
    assert!(!is_dormant(&app, a));
}

#[test]
fn a_window_s_last_tab_closes_it_and_it_comes_back_whole() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let first = active_window(&app);
    let made = value(
        &app,
        "window.new",
        serde_json::json!({ "location": dir.path().join("it's a folder") }),
    );
    let second: WindowId = id(&made, "window");
    let pane: PaneId = id(&made, "pane");
    assert!(app.pump_until_complete(pane, WAIT));
    app.navigate(pane, &Location::from_path(dir.path().join("tröisième")))
        .unwrap();
    assert!(app.pump_until_complete(pane, WAIT));
    let other = value(
        &app,
        "tab.new",
        serde_json::json!({ "location": dir.path().join("second folder"), "show": false }),
    );
    let other_tab: TabId = id(&other, "tab");
    app.workspace
        .write()
        .set_shape(second, Some(toml::Value::String("its shape".into())));

    // Closing its tabs one by one: the last one takes the window.
    run(&app, "tab.close", serde_json::json!({ "tab": other_tab }));
    assert_eq!(windows(&app).len(), 2);
    run(&app, "tab.close", serde_json::json!({}));
    assert_eq!(windows(&app), vec![first], "a window's last tab closes it");
    assert_eq!(active_window(&app), first);

    // Reopened: the window, its tab, its history and its shape.
    let reopened = value(&app, "tab.reopen", serde_json::json!({}));
    let back: WindowId = id(&reopened, "window");
    assert_eq!(windows(&app).len(), 2);
    assert_eq!(active_window(&app), back);
    let shown = pane_of(&app, shown_in(&app, back));
    assert_eq!(
        location_of(&app, shown),
        Some(Location::from_path(dir.path().join("tröisième")))
    );
    assert!(app.pump_until_complete(shown, WAIT));
    run(&app, "back", serde_json::json!({ "pane": shown }));
    assert_eq!(
        location_of(&app, shown),
        Some(Location::from_path(dir.path().join("it's a folder")))
    );
    assert_eq!(
        app.workspace.read().window(back).unwrap().shape(),
        Some(&toml::Value::String("its shape".into()))
    );
    assert_eq!(
        app.workspace.read().window(back).unwrap().made_from(),
        Some(first)
    );

    // The last window's last tab stays, and so does the last window.
    run(&app, "window.close", serde_json::json!({ "window": back }));
    run(&app, "tab.close", serde_json::json!({}));
    assert_eq!(windows(&app), vec![first]);
    assert_eq!(tabs_of(&app, first).len(), 1);
    assert!(
        app.dispatch(&Invocation::with_args(
            "window.close",
            &serde_json::json!({})
        ))
        .is_err(),
        "the last window closes only from the window"
    );
}

#[test]
fn tabs_move_between_windows_and_out_to_new_ones() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let first = active_window(&app);
    let kept = shown_in(&app, first);
    let opened = value(
        &app,
        "tab.new",
        serde_json::json!({ "location": dir.path().join("second folder") }),
    );
    let moving: TabId = id(&opened, "tab");
    let made = value(
        &app,
        "window.new",
        serde_json::json!({ "location": dir.path().join("tröisième") }),
    );
    let second: WindowId = id(&made, "window");
    let theirs = shown_in(&app, second);

    // To another window: shown there, that window in use; the window it
    // left shows its other tab, and the tab shown there before sleeps.
    let moved = value(
        &app,
        "tab.move",
        serde_json::json!({ "tab": moving, "window": second, "to": 0 }),
    );
    assert_eq!(id::<WindowId>(&moved, "window"), second);
    assert_eq!(tabs_of(&app, second), vec![moving, theirs]);
    assert_eq!(shown_in(&app, second), moving);
    assert_eq!(active_window(&app), second);
    assert_eq!(tabs_of(&app, first), vec![kept]);
    assert!(!is_dormant(&app, pane_of(&app, kept)));
    assert!(!is_dormant(&app, pane_of(&app, moving)));
    assert!(is_dormant(&app, pane_of(&app, theirs)));

    // Out to a new window of its own, made from its window.
    let out = value(
        &app,
        "tab.move",
        serde_json::json!({ "tab": theirs, "new_window": true }),
    );
    let third: WindowId = id(&out, "window");
    assert_eq!(tabs_of(&app, third), vec![theirs]);
    assert_eq!(
        app.workspace.read().window(third).unwrap().made_from(),
        Some(second)
    );
    assert!(!is_dormant(&app, pane_of(&app, theirs)), "shown there");
    // A tab alone in its window goes nowhere new.
    assert!(
        app.dispatch(&Invocation::with_args(
            "tab.move",
            &serde_json::json!({ "tab": theirs, "new_window": true })
        ))
        .is_err()
    );
    // Alone in its window, moved to another: its window goes with it.
    run(
        &app,
        "tab.move",
        serde_json::json!({ "tab": theirs, "window": first }),
    );
    assert_eq!(windows(&app), vec![first, second]);
    assert_eq!(tabs_of(&app, first), vec![kept, theirs]);
    assert_eq!(active_window(&app), first);
}

/// What the windows record for the next start is no change of a setting:
/// what depends on the settings (the theme, the keymap, the privacy rules)
/// is not worked out again at each folder changed.
#[test]
fn recording_the_windows_moves_no_setting() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    app.settings.set(
        skwir_core::settings::STARTUP,
        toml::Value::String("last".into()),
    );
    navigate(&app, dir.path());
    let before = app.settings.revision();
    assert!(
        skwir_core::tabs::record(&app),
        "the windows are recorded for the first time"
    );
    assert_eq!(app.settings.revision(), before);
    assert!(app.settings.get::<SavedWindows>(LAST_WINDOWS).is_some());
}

#[test]
fn a_restart_s_windows_come_back_once_whatever_the_startup() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    run(&app, "tab.new", serde_json::json!({}));
    // The startup a folder, as by default: nothing of the windows kept.
    assert!(skwir_core::tabs::last_windows(&app.settings).is_none());
    skwir_core::tabs::keep_for_restart(&app).unwrap();
    let kept = skwir_core::tabs::restarted_windows(&app.settings).expect("kept");
    assert_eq!(kept.windows.len(), 1);
    assert_eq!(kept.windows[0].tabs.len(), 2, "both tabs");
    assert!(
        skwir_core::tabs::restarted_windows(&app.settings).is_none(),
        "taken once: the start after it alone"
    );
    assert!(skwir_core::tabs::last_windows(&app.settings).is_none());
}

#[test]
fn closing_the_active_window_goes_to_the_one_used_before_it() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let first = active_window(&app);
    let new_window = |app: &App| -> WindowId {
        let v = value(app, "window.new", serde_json::json!({}));
        id(&v, "window")
    };
    let second = new_window(&app);
    let third = new_window(&app);
    for window in [first, second, first, third] {
        run(
            &app,
            "window.select",
            serde_json::json!({ "window": window }),
        );
    }
    assert_eq!(active_window(&app), third);
    // The order they were made in would give the second, which took its
    // place; the first was used after it.
    run(&app, "window.close", serde_json::json!({ "window": third }));
    assert_eq!(active_window(&app), first);
    // A window that is not active going changes nothing.
    run(
        &app,
        "window.close",
        serde_json::json!({ "window": second }),
    );
    assert_eq!(active_window(&app), first);
}

/// A window that answered another program's dialog goes from the core
/// whatever else is there (ADR-141): never kept as the last window, nor
/// remembered to be reopened. Were it the last, a window of the user's
/// own takes its place.
#[test]
fn a_dialog_s_window_goes_from_the_core_the_last_one_too() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let own = active_window(&app);
    let (dialog, _, _) = app.open_window(Location::from_path(dir.path())).unwrap();
    app.workspace
        .write()
        .set_kind(dialog, skwir_core::workspace::WindowKind::Chooser);
    assert_eq!(app.close_window_apart(dialog, dir.path()).unwrap(), None);
    assert_eq!(windows(&app), [own], "gone, the user's left");

    let (dialog, _, _) = app.open_window(Location::from_path(dir.path())).unwrap();
    app.workspace
        .write()
        .set_kind(dialog, skwir_core::workspace::WindowKind::Chooser);
    // The user's window closed while the dialog's was up: it is the last.
    run(&app, "window.close", serde_json::json!({ "window": own }));
    assert_eq!(windows(&app), [dialog]);
    let placed = app
        .close_window_apart(dialog, dir.path())
        .unwrap()
        .expect("one takes its place");
    assert_eq!(windows(&app), [placed]);
    let ws = app.workspace.read();
    let window = ws.window(placed).unwrap();
    assert!(!window.chooses(), "the user's own");
    assert_eq!(
        ws.pane(window.shown().active)
            .and_then(|p| p.location().cloned()),
        Some(Location::from_path(dir.path()))
    );
    drop(ws);
    // What comes back is the user's window, never a dialog's.
    run(&app, "tab.reopen", serde_json::json!({}));
    assert_eq!(windows(&app).len(), 2, "the user's window again");
    let _ = app.dispatch(&Invocation::new("tab.reopen"));
    assert_eq!(windows(&app).len(), 2, "nothing more: no dialog's window");
}

/// A dialog's window tells whether the user went to one of their windows
/// since it last had the focus (ADR-157): the uses of the user's own
/// windows are counted, a dialog's not.
#[test]
fn the_uses_of_the_user_s_own_windows_are_counted() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let own = active_window(&app);
    let (dialog, _, _) = app.open_window(Location::from_path(dir.path())).unwrap();
    app.workspace
        .write()
        .set_kind(dialog, skwir_core::workspace::WindowKind::Chooser);
    let mut ws = app.workspace.write();
    ws.set_active_window(dialog);
    let before = ws.own_uses();
    ws.set_active_window(own);
    assert_eq!(ws.own_uses(), before + 1, "the user's window used");
    ws.set_active_window(own);
    assert_eq!(ws.own_uses(), before + 1, "still the same window: no use");
    ws.set_active_window(dialog);
    assert_eq!(ws.own_uses(), before + 1, "a dialog's window is no use");
}

/// A viewer's window (ADR-151, 2) is the program's, not the user's own: its
/// pane shows the file's folder, it holds one tab, it is neither listed nor
/// kept for the next start, and closed it is not reopened.
#[test]
fn a_viewer_s_window_is_not_the_user_s_own() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let own = active_window(&app);
    let folder = dir.path().join("it's a folder");
    let (viewer, tab, pane) = app
        .open_viewer_window(Location::from_path(&folder))
        .unwrap();
    {
        let ws = app.workspace.read();
        let window = ws.window(viewer).unwrap();
        assert!(window.views() && !window.is_own() && !window.holds_tabs());
        assert_eq!(ws.active_window_id(), viewer, "made active");
    }
    assert_eq!(location_of(&app, pane), Some(Location::from_path(&folder)));
    // A tab asked there opens in place: it holds one.
    let second = Location::from_path(dir.path().join("second folder"));
    assert_eq!(
        app.new_tab(Some(pane), Some(second.clone()), false)
            .unwrap(),
        (tab, pane)
    );
    assert_eq!(tabs_of(&app, viewer), [tab]);
    // Not the user's: neither listed nor kept.
    let listed = value(&app, "window.list", serde_json::json!({}));
    let listed: Vec<WindowId> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|w| id(w, "id"))
        .collect();
    assert_eq!(listed, [own]);
    assert_eq!(app.saved_windows().windows.len(), 1, "the user's alone");
    // Closed, it goes, and what comes back is never it.
    assert_eq!(app.close_window_apart(viewer, dir.path()).unwrap(), None);
    assert_eq!(windows(&app), [own]);
    let _ = app.dispatch(&Invocation::new("tab.reopen"));
    assert_eq!(windows(&app), [own], "no viewer's window again");
}

/// A dialog's window holds one tab (ADR-144, 2): a place asked in a tab
/// there (a middle click, Ctrl+Enter, a volume mounted for a tab) opens in
/// place, a step Back returns from, and no tab moves into it, so its
/// Close tab stays its last, which cancels the dialog.
#[test]
fn a_dialog_s_window_opens_a_tab_asked_in_place() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let own = active_window(&app);
    let (dialog, tab, pane) = app.open_window(Location::from_path(dir.path())).unwrap();
    app.workspace
        .write()
        .set_kind(dialog, skwir_core::workspace::WindowKind::Chooser);
    let second = Location::from_path(dir.path().join("second folder"));
    let opened = app
        .new_tab(Some(pane), Some(second.clone()), false)
        .unwrap();
    assert_eq!(opened, (tab, pane), "in place");
    assert_eq!(tabs_of(&app, dialog), [tab], "one tab");
    assert_eq!(location_of(&app, pane), Some(second));
    run(&app, "back", serde_json::json!({ "pane": pane }));
    assert_eq!(
        location_of(&app, pane),
        Some(Location::from_path(dir.path()))
    );
    // As a saved place is kept, and as the command a place's menu runs.
    let third = Location::from_path(dir.path().join("tröisième"));
    let kept = app
        .new_tab_as_kept(Some(pane), third.clone(), Some("x"), true)
        .unwrap();
    assert_eq!(kept, (tab, pane));
    assert_eq!(location_of(&app, pane), Some(third));
    let quote = Location::from_path(dir.path().join("it's a folder"));
    let asked = serde_json::json!({ "pane": pane, "location": quote.arg(), "show": false });
    run(&app, "tab.new", asked.clone());
    assert_eq!(tabs_of(&app, dialog), [tab]);
    assert_eq!(location_of(&app, pane), Some(quote));
    // Run there where it names a place, listed nowhere (what Enter does
    // there); a new tab of what is shown, not run.
    assert_eq!(
        app.in_dialogs("tab.new", &asked),
        skwir_core::command::InDialogs::Asked
    );
    assert!(!app.in_dialogs("tab.new", &serde_json::json!({})).runs());
    // No tab of the user's moves into it.
    let theirs = shown_in(&app, own);
    assert!(app.move_tab_to_window(theirs, Some(dialog), None).is_err());
    assert_eq!(tabs_of(&app, dialog), [tab]);
    assert_eq!(tabs_of(&app, own), [theirs]);
    // In a window of the user's own, a tab is a tab.
    let (_, other) = app
        .new_tab(
            Some(pane_of(&app, theirs)),
            Some(Location::from_path(dir.path())),
            false,
        )
        .unwrap();
    assert_ne!(other, pane_of(&app, theirs));
    assert_eq!(tabs_of(&app, own).len(), 2);
}

/// What asks the user an answer goes to the window whose action asked it,
/// a dialog's too, from the window's thread and from the workers its work
/// starts; what no window asked goes to a window of the user's own; what
/// no window takes waits in the core (ADR-144, 1).
#[test]
fn a_question_goes_to_the_window_that_asked_it() {
    use skwir_core::app::{Asker, asking_in};
    let dir = home_tempdir();
    let app = app(dir.path());
    let own = active(&app);
    let (_, _, dialog) = app.open_window(Location::from_path(dir.path())).unwrap();
    assert!(!app.can_ask(), "no window shown, none asking");
    {
        let _asking = asking_in(Some(dialog));
        assert!(app.can_ask(), "the dialog asks");
        app.ask_as(
            Asker::Connection,
            Words::as_written("trust"),
            Words::as_written(""),
        );
        let (sent, done) = crossbeam_channel::bounded(1);
        let worker = std::sync::Arc::clone(&app);
        app.scheduler.spawn(
            skwir_core::scheduler::Priority::Normal,
            "test-asks",
            app.lifetime().child(),
            move || {
                worker.ask_password(Words::as_written("password"), Words::as_written("ok"));
                sent.send(()).unwrap();
            },
        );
        done.recv_timeout(Duration::from_secs(10))
            .expect("the worker asked");
    }
    // An agent's call, asked by no window.
    app.ask(Words::as_written("agent"), Words::as_written(""));
    let to = |pane: Option<PaneId>| {
        Some(if pane == Some(dialog) {
            "dialog"
        } else {
            "own"
        })
    };
    let questions: Vec<(&str, String)> = app
        .take_questions_to(to)
        .into_iter()
        .map(|(window, q)| (window, q.title.english()))
        .collect();
    assert_eq!(
        questions,
        [("dialog", "trust".to_owned()), ("own", "agent".to_owned())]
    );
    let secrets: Vec<&str> = app
        .take_secret_questions_to(to)
        .into_iter()
        .map(|(window, _)| window)
        .collect();
    assert_eq!(
        secrets,
        ["dialog"],
        "from the worker the dialog's work started"
    );
    // With no window to take it, it waits for one.
    {
        let _asking = asking_in(Some(own));
        app.ask_as(
            Asker::Connection,
            Words::as_written("later"),
            Words::as_written(""),
        );
    }
    assert!(app.take_questions_to(|_| None::<()>).is_empty());
    assert_eq!(app.take_questions().len(), 1, "still asked");
}

/// Another program's dialog's Undo, Redo and Retry take back what that
/// window did alone, never the user's last action in a window of their
/// own (ADR-144, 1); a window of the user's own takes back anyone's.
#[test]
fn a_dialog_s_undo_takes_back_what_it_did_alone() {
    use skwir_core::app::asking_in;
    use skwir_core::op::ExecEvent;
    let dir = home_tempdir();
    let app = app(dir.path());
    let own = active(&app);
    let (dialog_window, _, dialog) = app.open_window(Location::from_path(dir.path())).unwrap();
    app.workspace
        .write()
        .set_kind(dialog_window, skwir_core::workspace::WindowKind::Chooser);
    let finished = || {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            let event = app
                .executor
                .events()
                .recv_deadline(deadline)
                .expect("it finishes");
            if matches!(event, ExecEvent::Finished { .. }) {
                return;
            }
        }
    };
    let make = |pane, name: &str| {
        let args = serde_json::json!({ "name": name, "in": dir.path() });
        let Outcome::Plan(plan) = run(&app, "mkdir", args) else {
            panic!("mkdir makes a plan");
        };
        let _asking = asking_in(Some(pane));
        app.apply_whole(plan);
        finished();
    };
    make(dialog, "made in the dialog");
    make(own, "made in their window");
    let title = |only| {
        app.executor
            .undo_target_of(only)
            .map(|(title, _)| title.english())
            .unwrap_or_default()
    };
    assert!(
        title(Some(dialog)).contains("made in the dialog"),
        "{}",
        title(Some(dialog))
    );
    assert!(
        title(None).contains("made in their window"),
        "{}",
        title(None)
    );
    {
        // Asked in the dialog's window, as its Ctrl+Z is.
        let _asking = asking_in(Some(dialog));
        assert!(
            app.executor
                .undo_in(dialog, app.lifetime().child())
                .is_some()
        );
    }
    finished();
    assert!(
        !dir.path().join("made in the dialog").exists(),
        "the dialog's taken back"
    );
    assert!(
        dir.path().join("made in their window").exists(),
        "the user's kept"
    );
    // What it undid, it redoes; a window of the user's own undid nothing.
    assert!(app.executor.can_redo_of(Some(dialog)));
    assert!(!app.executor.can_redo_of(Some(own)));
    {
        let _asking = asking_in(Some(dialog));
        assert!(
            app.executor
                .redo_in(dialog, app.lifetime().child())
                .is_some()
        );
    }
    finished();
    assert!(dir.path().join("made in the dialog").exists(), "made again");
    assert!(app.executor.redo_in(own, app.lifetime().child()).is_none());
}

#[test]
fn the_active_pane_is_in_the_active_window() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let first = active_window(&app);
    let a = active(&app);
    let hidden = value(
        &app,
        "tab.new",
        serde_json::json!({ "location": dir.path().join("second folder"), "show": false }),
    );
    let hidden: PaneId = id(&hidden, "pane");
    let made = value(&app, "window.new", serde_json::json!({}));
    let second: WindowId = id(&made, "window");
    assert_eq!(active_window(&app), second);
    // Going to a pane of the other window goes to that window.
    assert!(app.workspace.write().set_active(a));
    assert_eq!(active_window(&app), first);
    assert_eq!(active(&app), a);
    // A pane of a tab its window does not show is not one to go to.
    assert!(!app.workspace.write().set_active(hidden));
    run(
        &app,
        "window.select",
        serde_json::json!({ "window": second }),
    );
    assert_eq!(active_window(&app), second);
}

#[test]
fn every_window_comes_back_with_its_tabs_and_its_shape() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let first = active_window(&app);
    run(
        &app,
        "tab.new",
        serde_json::json!({ "location": dir.path().join("it's a folder"), "show": false }),
    );
    let made = value(
        &app,
        "window.new",
        serde_json::json!({ "location": dir.path().join("second folder") }),
    );
    let second: WindowId = id(&made, "window");
    run(
        &app,
        "tab.new",
        serde_json::json!({ "location": dir.path().join("tröisième") }),
    );
    {
        let mut ws = app.workspace.write();
        ws.set_shape(first, Some(toml::Value::String("first".into())));
        ws.set_shape(second, Some(toml::Value::String("second".into())));
        ws.set_active_window(first);
    }
    let saved = app.saved_windows();
    assert_eq!(saved.windows.len(), 2);
    assert_eq!(saved.active, 0);
    assert_eq!(saved.windows[1].tabs.len(), 2);
    assert_eq!(saved.windows[1].shown, 1);

    // What the state keeps reads back the same.
    let kept = toml::Value::try_from(&saved).unwrap();
    assert_eq!(kept.clone().try_into::<SavedWindows>().unwrap(), saved);

    // Recorded only to come back to; read back from there.
    let settings = &app.settings;
    assert!(!skwir_core::tabs::record(&app));
    settings.set(
        skwir_core::settings::STARTUP,
        toml::Value::String("last".into()),
    );
    assert!(skwir_core::tabs::record(&app));
    assert_eq!(
        settings.get::<SavedWindows>(LAST_WINDOWS),
        Some(saved.clone())
    );
    let saved = skwir_core::tabs::last_windows(settings).expect("windows to restore");

    let next = common::app(dir.path());
    assert!(next.restore_windows(&saved));
    let back = windows(&next);
    assert_eq!(back.len(), 2);
    assert_eq!(
        active_window(&next),
        back[0],
        "the window in use comes back in use"
    );
    let ws = next.workspace.read();
    assert_eq!(
        ws.window(back[0]).unwrap().shape(),
        Some(&toml::Value::String("first".into()))
    );
    assert_eq!(
        ws.window(back[1]).unwrap().shape(),
        Some(&toml::Value::String("second".into()))
    );
    assert_eq!(ws.window(back[1]).unwrap().tabs().len(), 2);
    let shown_second = ws.window(back[1]).unwrap().shown().clone();
    assert_eq!(
        ws.tab_index(shown_second.id),
        Some(1),
        "each window's tab shown comes back shown"
    );
    assert!(
        ws.panes()
            .iter()
            .all(skwir_core::workspace::Pane::is_dormant)
    );
    drop(ws);
    next.resume_shown().unwrap();
    let dormant = next
        .workspace
        .read()
        .panes()
        .iter()
        .filter(|p| p.is_dormant())
        .count();
    assert_eq!(dormant, 2, "each window opens the one location it shows");
}

/// The tabs as they were used: each window's shown tab, the window used
/// last first, then the others, the one left last first, a tab never
/// shown last; windows left out by the caller (a dialog's) give none.
#[test]
fn tabs_come_as_they_were_used() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let first = active_window(&app);
    let a0 = tabs_of(&app, first)[0];
    let new_tab = |folder: &str| -> TabId {
        let made = value(
            &app,
            "tab.new",
            serde_json::json!({ "location": dir.path().join(folder), "show": false }),
        );
        id(&made, "tab")
    };
    let (a1, a2, never) = (
        new_tab("it's a folder"),
        new_tab("second folder"),
        new_tab("tröisième"),
    );
    app.select_tab(a1).unwrap();
    app.select_tab(a2).unwrap();
    let made = value(
        &app,
        "window.new",
        serde_json::json!({ "location": dir.path().join("tröisième") }),
    );
    let second: WindowId = id(&made, "window");
    let b0 = tabs_of(&app, second)[0];
    let order = |which: &dyn Fn(&skwir_core::workspace::WindowTabs) -> bool| -> Vec<TabId> {
        app.workspace
            .read()
            .tabs_by_use(which)
            .iter()
            .map(|t| t.id)
            .collect()
    };
    assert_eq!(order(&|_| true), [b0, a2, a1, a0, never]);
    assert_eq!(order(&|w| w.id != second), [a2, a1, a0, never]);
}

/// A skwir started for another program's dialog makes no startup choice
/// until a launch comes, its dialog's window up and active then: the
/// windows left come back in place of the user's own untouched window,
/// and the dialog's keeps its tab.
#[test]
fn windows_come_back_beside_a_dialog_s_window() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    run(
        &app,
        "tab.new",
        serde_json::json!({ "location": dir.path().join("it's a folder"), "show": false }),
    );
    let saved = app.saved_windows();
    assert_eq!(saved.windows.len(), 1);

    let next = common::app(dir.path());
    let own = active_window(&next);
    let (dialog, dialog_tab, _) = next
        .open_window(Location::from_path(dir.path().join("second folder")))
        .unwrap();
    next.workspace
        .write()
        .set_kind(dialog, skwir_core::workspace::WindowKind::Chooser);
    assert_eq!(active_window(&next), dialog, "the dialog's is in use");
    assert!(next.restore_windows(&saved));

    let back = windows(&next);
    assert_eq!(back.len(), 2, "the user's window and the dialog's");
    assert!(back.contains(&own), "restored in the user's own window");
    assert_eq!(tabs_of(&next, dialog), vec![dialog_tab]);
    assert_eq!(tabs_of(&next, own).len(), 2);
    assert_eq!(active_window(&next), own, "the windows left come forward");
}

/// Each pane comes back sorted and grouped as it was left, hidden files
/// with it, while folders first stays the user's; a tab sorted as a new
/// one keeps no sort, and a sort this Skwir cannot read (a later one's
/// criterion) is a new pane's, the windows still restored.
#[test]
fn each_pane_comes_back_sorted_and_grouped_as_it_was() {
    use skwir_core::grouping::GroupBy;
    use skwir_core::location::{SortKey, SortSpec};
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    run(
        &app,
        "tab.new",
        serde_json::json!({ "location": dir.path().join("it's a folder"), "show": false }),
    );
    run(
        &app,
        "sort",
        serde_json::json!({ "key": "size", "ascending": false }),
    );
    run(
        &app,
        "group",
        serde_json::json!({ "by": "kind", "ascending": false }),
    );
    run(&app, "toggle_hidden", serde_json::json!({}));
    let left = SortSpec {
        key: SortKey::Size,
        ascending: false,
        show_hidden: true,
        group: GroupBy::Key(SortKey::Kind),
        group_ascending: false,
        ..SortSpec::default()
    };
    let pane = active(&app);
    assert_eq!(app.workspace.read().pane(pane).unwrap().sort, left);
    let mut saved = app.saved_windows();
    let tabs = &saved.windows[0].tabs;
    assert_eq!(tabs[0].sorts, vec![left]);
    assert!(tabs[1].sorts.is_empty(), "sorted as a new pane: none kept");
    // How entries are arranged is the user's: what a tab kept of it (an
    // earlier Skwir's, a hand edit) is never what comes back.
    saved.windows[0].tabs[0].sorts[0].folders_first = false;
    saved.windows[0].tabs[0].sorts[0].hidden_place = skwir_core::location::HiddenPlace::Last;
    let kept = toml::Value::try_from(&saved).unwrap();
    assert_eq!(kept.clone().try_into::<SavedWindows>().unwrap(), saved);

    let next = common::app(dir.path());
    assert!(next.restore_windows(&saved));
    let window = active_window(&next);
    let sorts: Vec<SortSpec> = tabs_of(&next, window)
        .into_iter()
        .map(|tab| {
            next.workspace
                .read()
                .pane(pane_of(&next, tab))
                .unwrap()
                .sort
        })
        .collect();
    assert_eq!(sorts, vec![left, SortSpec::default()]);

    // A criterion this Skwir does not know: that pane sorts as a new one.
    let mut later = kept;
    later["windows"][0]["tabs"][0]["sorts"][0]["key"] = toml::Value::String("brightness".into());
    let read: SavedWindows = later.try_into().expect("the windows read");
    assert_eq!(read.windows[0].tabs[0].sorts, vec![SortSpec::default()]);
    assert!(common::app(dir.path()).restore_windows(&read));
}

#[test]
fn tabs_kept_before_there_were_windows_come_back_as_one() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    run(
        &app,
        "tab.new",
        serde_json::json!({ "location": dir.path().join("it's a folder") }),
    );
    let window = app.saved_windows().windows.remove(0);
    let before = SavedTabs {
        tabs: window.tabs,
        shown: window.shown,
    };
    let settings = &app.settings;
    settings.set(
        skwir_core::settings::STARTUP,
        toml::Value::String("last".into()),
    );
    settings.set(LAST_TABS, toml::Value::try_from(&before).unwrap());
    let saved = skwir_core::tabs::last_windows(settings).expect("the tabs kept");
    assert_eq!(saved.windows.len(), 1);
    assert_eq!(saved.windows[0].tabs, before.tabs);
    assert_eq!(saved.windows[0].shown, before.shown);

    // Recorded anew: as windows, the former key gone.
    assert!(skwir_core::tabs::record(&app));
    assert!(settings.get::<SavedWindows>(LAST_WINDOWS).is_some());
    let former = settings.get::<toml::Value>(LAST_TABS);
    assert!(
        former
            .as_ref()
            .is_none_or(|v| v.as_table().is_some_and(toml::Table::is_empty)),
        "{former:?}"
    );
    assert!(!skwir_core::tabs::record(&app), "nothing more to write");
}

/// A wake says what it is for (ADR-122): every window when it says
/// nothing (the queue, the tasks, a plugin's), the window a window's waker
/// names, the pane whose listing sent it; taking it leaves nothing.
#[test]
fn a_wake_says_what_it_is_for() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    let wakes = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    app.set_waker(Some({
        let wakes = std::sync::Arc::clone(&wakes);
        std::sync::Arc::new(move || {
            wakes.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        })
    }));
    navigate(&app, dir.path());
    let pane = active(&app);
    assert!(app.pump_until_complete(pane, WAIT));
    let window = active_window(&app);
    let _ = app.take_woken();

    // One window's waker: that window alone.
    let before = wakes.load(std::sync::atomic::Ordering::Relaxed);
    (app.window_waker(window))();
    assert!(wakes.load(std::sync::atomic::Ordering::Relaxed) > before);
    let woken = app.take_woken();
    assert!(woken.windows.contains(&window));
    assert!(!woken.all);
    assert_eq!(app.take_woken(), skwir_core::app::Woken::default());

    // What says nothing, the tasks' included: every window.
    app.wake();
    assert!(app.take_woken().all);
    let task = app.tasks.start(
        skwir_core::words::Words::as_written("a task"),
        skwir_core::CancelToken::new(),
    );
    assert!(app.take_woken().all);
    drop(task);

    // A file come into the folder shown: its pane.
    let _ = app.take_woken();
    std::fs::write(dir.path().join("arrived.txt"), b"new").unwrap();
    let deadline = std::time::Instant::now() + WAIT;
    let mut panes = std::collections::HashSet::new();
    while !panes.contains(&pane) && std::time::Instant::now() < deadline {
        panes.extend(app.take_woken().panes);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(panes.contains(&pane), "the listing woke its pane");
}

/// A plugin counting the windows that came to the front.
struct Looking(std::sync::atomic::AtomicUsize);

impl skwir_core::plugin::Plugin for Looking {
    fn id(&self) -> &'static str {
        "looking"
    }
    fn title(&self) -> skwir_core::words::Words {
        Words::as_written("Looking")
    }
    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Tools)
    }
    fn register(&self, _app: &App) {}
    fn on_looked_at(&self, _app: &App) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Someone looks while a window has the keyboard, told in either order
/// going from one window to another and let go of as a window goes; each
/// window coming to the front tells the enabled plugins, on a worker.
#[test]
fn a_window_with_the_keyboard_is_looked_at_and_tells_the_plugins() {
    let dir = home_tempdir();
    let app = app(dir.path());
    navigate(&app, dir.path());
    let looking = std::sync::Arc::new(Looking(std::sync::atomic::AtomicUsize::new(0)));
    app.plugins.add(looking.clone(), &app);
    let told = || looking.0.load(std::sync::atomic::Ordering::SeqCst);
    let first = active_window(&app);
    let second: WindowId = id(&value(&app, "window.new", serde_json::json!({})), "window");
    assert!(!app.looked_at(), "no window has the keyboard yet");

    app.set_window_focused(first, true);
    assert!(app.looked_at());
    assert!(app.scheduler.wait_idle(WAIT));
    assert_eq!(told(), 1);

    // To the second: the first may be told it lost the keyboard after
    // the second took it.
    app.set_window_focused(second, true);
    app.set_window_focused(first, false);
    assert!(app.looked_at(), "the second has it");
    assert!(app.looked_at_own(), "a window of the user's own");
    // Answering another program's dialog (ADR-141), it is looked at, but
    // not as the user's own: what asks the user waits.
    app.workspace
        .write()
        .set_kind(second, skwir_core::workspace::WindowKind::Chooser);
    assert!(app.looked_at() && !app.looked_at_own());
    app.workspace
        .write()
        .set_kind(second, skwir_core::workspace::WindowKind::Own);
    app.set_window_focused(second, false);
    assert!(!app.looked_at(), "another program has it");
    assert!(!app.looked_at_own());
    assert!(app.scheduler.wait_idle(WAIT));
    assert_eq!(told(), 2, "losing the keyboard tells nobody");

    // A window that goes with the keyboard lets go of it.
    app.set_window_focused(first, true);
    app.set_window_focused(first, false);
    assert!(!app.looked_at());
    assert!(app.scheduler.wait_idle(WAIT));
    assert_eq!(told(), 3);

    app.plugins.set_enabled("looking", false, &app);
    app.set_window_focused(second, true);
    assert!(app.scheduler.wait_idle(WAIT));
    assert_eq!(told(), 3, "a disabled plugin is not told");
}
