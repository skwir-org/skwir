//! Selecting from the keyboard and the pointer: what the pane shows is
//! what gets selected, and the cursor can move without selecting.

mod common;

use common::*;
use skwir_core::App;
use skwir_core::command::Invocation;

fn selected(app: &App) -> Vec<String> {
    let ws = app.workspace.read();
    let p = ws.pane(active(app)).expect("pane");
    let mut names: Vec<String> = p
        .selection
        .iter()
        .filter_map(|id| p.listing.get(id))
        .map(|e| e.name_str().into_owned())
        .collect();
    names.sort();
    names
}

fn cursor(app: &App) -> Option<String> {
    let ws = app.workspace.read();
    let p = ws.pane(active(app)).expect("pane");
    let id = p.selection.cursor?;
    p.listing.get(id).map(|e| e.name_str().into_owned())
}

fn id_of(app: &App, name: &str) -> serde_json::Value {
    let ws = app.workspace.read();
    let p = ws.pane(active(app)).expect("pane");
    let e = p
        .listing
        .find_by_name(std::ffi::OsStr::new(name))
        .expect("entry");
    serde_json::to_value(e.id).unwrap()
}

fn select_mode(app: &App, name: &str, mode: &str) {
    let id = id_of(app, name);
    app.dispatch(&Invocation::with_args(
        "select",
        &serde_json::json!({ "ids": [id], "mode": mode }),
    ))
    .expect("select");
}

/// Names that sort a, b, c, d, plus a hidden file the pane does not show.
fn tree() -> (tempfile::TempDir, std::sync::Arc<App>) {
    let tmp = tempfile::tempdir().unwrap();
    for name in ["a one", "b's", "c ü", "d", ".hidden"] {
        std::fs::write(tmp.path().join(name), b"x").unwrap();
    }
    let app = app(tmp.path());
    navigate(&app, tmp.path());
    (tmp, app)
}

#[test]
fn select_all_and_invert_take_only_what_the_pane_shows() {
    let (_tmp, app) = tree();
    app.dispatch(&Invocation::new("select_all")).unwrap();
    assert_eq!(selected(&app), ["a one", "b's", "c ü", "d"]);

    select(&app, &["b's"]);
    app.dispatch(&Invocation::new("select_invert")).unwrap();
    assert_eq!(selected(&app), ["a one", "c ü", "d"]);
    // The cursor stays where the keyboard was.
    assert_eq!(cursor(&app).as_deref(), Some("b's"));
}

/// What a script or an agent selects is what the pane shows: a hidden
/// file named is refused, an id not shown is not selected, a name the
/// filter leaves out is refused too.
#[test]
fn what_is_not_shown_is_not_selected() {
    let (_tmp, app) = tree();
    let by_names = |names: &[&str]| {
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": names }),
        ))
    };
    let error = by_names(&["b's", ".hidden"]).unwrap_err().to_string();
    assert!(error.contains("not shown"), "{error}");
    assert!(selected(&app).is_empty(), "nothing of it selected");
    select_mode(&app, ".hidden", "add");
    assert!(selected(&app).is_empty());
    by_names(&["b's"]).unwrap();
    select_mode(&app, ".hidden", "add");
    assert_eq!(selected(&app), ["b's"]);
    app.dispatch(&Invocation::with_args(
        "filter",
        &serde_json::json!({ "text": "ü" }),
    ))
    .unwrap();
    assert!(by_names(&["a one"]).is_err());
    by_names(&["c ü"]).unwrap();
    assert_eq!(selected(&app), ["c ü"]);
}

#[test]
fn the_cursor_moves_without_touching_the_selection() {
    let (_tmp, app) = tree();
    select(&app, &["a one"]);
    select_mode(&app, "c ü", "cursor");
    assert_eq!(selected(&app), ["a one"]);
    assert_eq!(cursor(&app).as_deref(), Some("c ü"));
    select_mode(&app, "c ü", "toggle");
    assert_eq!(selected(&app), ["a one", "c ü"]);
}

#[test]
fn a_range_can_be_added_to_what_is_selected() {
    let (_tmp, app) = tree();
    select(&app, &["a one"]);
    select_mode(&app, "c ü", "toggle");
    // The anchor stays on the first item: the range reaches back to it.
    select_mode(&app, "d", "add_range");
    assert_eq!(selected(&app), ["a one", "b's", "c ü", "d"]);

    select(&app, &["d"]);
    select_mode(&app, "a one", "toggle");
    select_mode(&app, "b's", "range_to");
    assert_eq!(selected(&app), ["b's", "c ü", "d"]);
}

fn sweep(app: &App, unset: bool) {
    app.dispatch(&Invocation::with_args(
        "select_sweep",
        &serde_json::json!({ "unset": unset }),
    ))
    .expect("sweep");
}

/// yazi's keys through the commands: moves leave picked items alone, a
/// pick starts from nothing, a sweep covers a range in the order shown.
#[test]
fn picks_and_sweeps_through_the_commands() {
    let (_tmp, app) = tree();
    select(&app, &["a one"]);
    select_mode(&app, "b's", "follow");
    assert_eq!(selected(&app), ["b's"], "a selection that follows moves");
    select_mode(&app, "b's", "pick");
    select_mode(&app, "d", "follow");
    assert_eq!(selected(&app), ["b's"], "a picked one stays");
    assert_eq!(cursor(&app).as_deref(), Some("d"));
    select_mode(&app, "d", "pick");
    assert_eq!(selected(&app), ["b's", "d"]);

    // A sweep from "a one" to "c ü", over what was picked.
    select_mode(&app, "a one", "follow");
    sweep(&app, false);
    select_mode(&app, "c ü", "follow");
    assert_eq!(selected(&app), ["a one", "b's", "c ü", "d"]);
    app.dispatch(&Invocation::new("select_sweep_end")).unwrap();
    select_mode(&app, "a one", "follow");
    assert_eq!(selected(&app), ["a one", "b's", "c ü", "d"]);

    // An unset sweep takes a range away.
    select_mode(&app, "b's", "follow");
    sweep(&app, true);
    select_mode(&app, "c ü", "follow");
    assert_eq!(selected(&app), ["a one", "d"]);
    // Anything else ends it: a click replaces the selection.
    select(&app, &["c ü"]);
    select_mode(&app, "d", "follow");
    assert_eq!(selected(&app), ["d"]);
}

#[cfg(unix)]
#[test]
fn the_selection_says_what_a_link_leads_to_without_reading() {
    let tmp = home_tempdir();
    let dir = tmp.path();
    std::fs::write(dir.join("a café's photo.jpg"), "not a real picture").unwrap();
    std::os::unix::fs::symlink("a café's photo.jpg", dir.join("holiday")).unwrap();
    // A folder is one whatever its name says.
    std::fs::create_dir(dir.join("an album.jpg")).unwrap();
    let app = app(dir);
    navigate(&app, dir);
    select(&app, &["holiday", "a café's photo.jpg", "an album.jpg"]);
    let mut typed: Vec<(String, Option<String>)> = app
        .selected_typed(active(&app))
        .into_iter()
        .map(|(r, typed)| {
            let own = r.path.file_name().unwrap().to_string_lossy().into_owned();
            (
                own,
                typed.name().map(|name| name.to_string_lossy().into_owned()),
            )
        })
        .collect();
    typed.sort();
    assert_eq!(
        typed,
        [
            (
                "a café's photo.jpg".to_owned(),
                Some("a café's photo.jpg".to_owned())
            ),
            ("an album.jpg".to_owned(), None),
            // The reference is the link's, which operations act on.
            ("holiday".to_owned(), Some("a café's photo.jpg".to_owned())),
        ]
    );
}

fn go(app: &App, command: &str) {
    app.dispatch(&Invocation::with_args(command, &serde_json::json!({})))
        .expect(command);
    assert!(
        app.pump_until_complete(active(app), std::time::Duration::from_secs(10)),
        "{command}: the listing did not complete"
    );
}

/// Back selects again the entry the cursor was on when the pane left the
/// step it goes back to, and Forward the one it was on when Back left: a
/// document's link followed to a file beside it, or a folder entered, is
/// gone back from to where the user was.
#[test]
fn back_and_forward_select_again_what_the_cursor_was_on() {
    let dir = home_tempdir();
    let inner = dir.path().join("it's a folder");
    std::fs::create_dir(&inner).unwrap();
    for name in ["read me.md", "guide.md"] {
        std::fs::write(dir.path().join(name), "").unwrap();
    }
    std::fs::write(inner.join("inside.txt"), "").unwrap();
    let app = app(dir.path());
    navigate(&app, dir.path());
    select(&app, &["read me.md"]);
    // A link to the file beside it: a step of its own, the folder not
    // listed again, that file selected.
    let pane = active(&app);
    let listing = app.workspace.read().pane(pane).unwrap().listing.id();
    app.step_here(pane).expect("a step here");
    assert_eq!(
        app.workspace.read().pane(pane).unwrap().listing.id(),
        listing
    );
    select(&app, &["guide.md"]);
    go(&app, "back");
    assert_eq!(selected(&app), ["read me.md"]);
    assert_eq!(cursor(&app).as_deref(), Some("read me.md"));
    go(&app, "forward");
    assert_eq!(selected(&app), ["guide.md"]);
    // The same folder navigated to again is a step too.
    navigate(&app, dir.path());
    go(&app, "back");
    assert_eq!(selected(&app), ["guide.md"]);
    go(&app, "forward");
    select(&app, &["it's a folder"]);
    navigate(&app, &inner);
    assert!(selected(&app).is_empty(), "a new place starts with nothing");
    go(&app, "back");
    assert_eq!(selected(&app), ["it's a folder"]);
    // And back over each step to the document the link was followed from.
    go(&app, "back");
    assert_eq!(selected(&app), ["guide.md"]);
    go(&app, "back");
    assert_eq!(selected(&app), ["read me.md"]);
}

fn entry_id(app: &App, name: &str) -> skwir_core::EntryId {
    let ws = app.workspace.read();
    let p = ws.pane(active(app)).expect("pane");
    p.listing
        .find_by_name(std::ffi::OsStr::new(name))
        .expect("entry")
        .id
}

/// A change adds what it names and takes out what it says, leaving the
/// rest: what a rubber band sends as it moves, typed as the window sends
/// it or as JSON as an agent does. An id the pane does not show is not
/// added.
#[test]
fn a_change_adds_and_takes_out_only_what_it_names() {
    use skwir_core::app::{SelectArgs, SelectMode};
    let (_tmp, app) = tree();
    select(&app, &["a one", "b's"]);
    let change = |ids: &[&str], removed: &[&str]| {
        app.dispatch_args(
            "select",
            SelectArgs {
                ids: ids.iter().map(|name| entry_id(&app, name)).collect(),
                removed: removed.iter().map(|name| entry_id(&app, name)).collect(),
                mode: SelectMode::Change,
                ..SelectArgs::default()
            },
        )
        .expect("select");
    };
    change(&["d"], &["a one"]);
    assert_eq!(selected(&app), ["b's", "d"]);
    assert_eq!(cursor(&app).as_deref(), Some("d"));

    app.dispatch(&Invocation::with_args(
        "select",
        &serde_json::json!({
            "mode": "change",
            "ids": [id_of(&app, "c ü")],
            "removed": [id_of(&app, "b's"), id_of(&app, "d")],
        }),
    ))
    .expect("select");
    assert_eq!(selected(&app), ["c ü"]);
    assert_eq!(cursor(&app).as_deref(), Some("c ü"));

    change(&[".hidden"], &[]);
    assert_eq!(selected(&app), ["c ü"], "what is not shown is not added");
}

/// A change or a replacement may say where the cursor goes, selected or
/// not: a rubber band with Ctrl leaves it on the last entry it covers,
/// which it may have taken out. One the pane does not show is passed over.
#[test]
fn the_cursor_goes_where_a_change_says() {
    use skwir_core::app::{SelectArgs, SelectMode};
    let (_tmp, app) = tree();
    select(&app, &["a one", "b's", "c ü"]);
    let run = |mode, ids: &[&str], removed: &[&str], cursor: &str| {
        app.dispatch_args(
            "select",
            SelectArgs {
                ids: ids.iter().map(|name| entry_id(&app, name)).collect(),
                removed: removed.iter().map(|name| entry_id(&app, name)).collect(),
                mode,
                cursor: Some(entry_id(&app, cursor)),
                ..SelectArgs::default()
            },
        )
        .expect("select");
    };
    run(SelectMode::Change, &["d"], &["b's"], "b's");
    assert_eq!(selected(&app), ["a one", "c ü", "d"]);
    assert_eq!(cursor(&app).as_deref(), Some("b's"), "taken out");

    run(SelectMode::Replace, &["a one", "d"], &[], "c ü");
    assert_eq!(selected(&app), ["a one", "d"]);
    assert_eq!(cursor(&app).as_deref(), Some("c ü"));

    run(SelectMode::Change, &["b's"], &[], ".hidden");
    assert_eq!(
        cursor(&app).as_deref(),
        Some("b's"),
        "not shown: the last added"
    );
}
