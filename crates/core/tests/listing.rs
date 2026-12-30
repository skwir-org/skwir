//! The path provider streams, never blocks the caller, and follows changes.

mod common;

use std::time::{Duration, Instant};

use common::*;
use skwir_core::location::{ListingEvent, Location};
use skwir_core::scheduler::Priority;

const N: usize = 20_000;

#[test]
fn listing_streams_without_blocking_the_caller() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("big");
    std::fs::create_dir(&dir).unwrap();
    for i in 0..N {
        std::fs::File::create(dir.join(format!("f{i:05}"))).unwrap();
    }
    let app = app(tmp.path());

    let t0 = Instant::now();
    let open = app.open_location(&Location::from_path(&dir)).unwrap();
    let open_took = t0.elapsed();
    let first = open
        .events()
        .recv_timeout(Duration::from_secs(5))
        .expect("first event");
    let first_took = t0.elapsed();
    let ListingEvent::Added(batch) = first else {
        panic!("expected Added, got {first:?}")
    };
    assert!(!batch.is_empty() && batch.len() <= 1024);

    let mut listing = skwir_core::Listing::default();
    listing.apply(ListingEvent::Added(batch));
    let deadline = Instant::now() + Duration::from_secs(10);
    while !listing.is_complete() {
        let ev = open
            .events()
            .recv_deadline(deadline)
            .expect("listing completes");
        listing.apply(ev);
    }
    assert_eq!(listing.len(), N);

    // Generous: CI runners are slow. Locally open is ~100us. How soon the
    // first batch comes is the bench's (`stream_first_batch_us`, on the
    // reference machine): a shared runner took 210 ms once (a Mac's,
    // 2026-12-03). Here, that it streamed: a batch of the folder, first.
    assert!(
        open_took < Duration::from_millis(50),
        "open blocked for {open_took:?}"
    );
    eprintln!("first batch after {first_took:?}");

    // Lazy stat: nothing is hydrated until asked; asking hydrates exactly those.
    assert!(listing.iter().all(|e| !e.metadata.is_hydrated()));
    let ids: Vec<_> = listing.ids().take(3).collect();
    open.hydrate(&ids, Priority::Visible);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let ev = open
            .events()
            .recv_deadline(deadline)
            .expect("hydrate result");
        listing.apply(ev);
        if ids
            .iter()
            .all(|id| listing.get(*id).unwrap().metadata.is_hydrated())
        {
            break;
        }
    }
    assert_eq!(
        listing.iter().filter(|e| e.metadata.is_hydrated()).count(),
        3
    );
}

#[test]
fn watcher_reports_create_rename_and_delete() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("w");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("one"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);

    std::fs::write(dir.join("two"), b"2").unwrap();
    wait(&app, pane, |l| {
        l.len() == 2 && l.find_by_name("two".as_ref()).is_some()
    });

    let two = listed(&app, pane, "two");
    select(&app, &["two"]);
    let (seen, _) = app.workspace.read().pane(pane).unwrap().renames_since(0);
    std::fs::rename(dir.join("two"), dir.join("deux")).unwrap();
    wait(&app, pane, |l| {
        l.find_by_name("deux".as_ref()).is_some() && l.find_by_name("two".as_ref()).is_none()
    });
    let deux = listed(&app, pane, "deux");
    assert_eq!(deux.file(), two.file(), "the file survives a rename");
    assert_eq!(selected(&app, pane), [deux.id], "and its row its selection");
    // What keeps the entry beside the pane follows it too.
    let ws = app.workspace.read();
    let (now, renames) = ws.pane(pane).unwrap().renames_since(seen);
    assert_eq!(renames.collect::<Vec<_>>(), [(two.id, deux.id)]);
    assert_eq!(now, seen + 1);
    assert_eq!(ws.pane(pane).unwrap().renames_since(now).1.count(), 0);
    drop(ws);

    std::fs::remove_file(dir.join("deux")).unwrap();
    wait(&app, pane, |l| l.len() == 1);
}

/// An editor saves by writing a new file and renaming it onto the name:
/// the row under the name is the new file's, and keeps its selection and
/// the cursor, whether the new file was listed under its own name first
/// or not.
#[test]
fn a_file_saved_over_by_a_rename_keeps_its_selection() {
    let tmp = home_tempdir();
    let dir = tmp.path().join("saved");
    std::fs::create_dir(&dir).unwrap();
    for name in ["a.txt", "it's notes.txt", "z.txt"] {
        std::fs::write(dir.join(name), b"before").unwrap();
    }
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    let name = "it's notes.txt";
    for listed_first in [false, true] {
        let before = listed(&app, pane, name);
        select(&app, &[name]);
        let staged = dir.join(".goutputstream-é1");
        std::fs::write(&staged, b"after").unwrap();
        if listed_first {
            wait(&app, pane, |l| {
                l.find_by_name(staged.file_name().unwrap()).is_some()
            });
        }
        std::fs::rename(&staged, dir.join(name)).unwrap();
        wait(&app, pane, |l| {
            l.find_by_name(name.as_ref())
                .is_some_and(|e| e.file() != before.file())
                && l.find_by_name(staged.file_name().unwrap()).is_none()
        });
        let after = listed(&app, pane, name);
        assert_eq!(
            selected(&app, pane),
            [after.id],
            "listed first: {listed_first}"
        );
        let ws = app.workspace.read();
        assert_eq!(ws.pane(pane).unwrap().selection.cursor, Some(after.id));
    }
}

/// The entry the pane lists under `name`.
fn listed(
    app: &skwir_core::App,
    pane: skwir_core::workspace::PaneId,
    name: &str,
) -> skwir_core::Entry {
    let ws = app.workspace.read();
    let listing = &ws.pane(pane).unwrap().listing;
    listing.find_by_name(name.as_ref()).unwrap().clone()
}

fn selected(
    app: &skwir_core::App,
    pane: skwir_core::workspace::PaneId,
) -> Vec<skwir_core::EntryId> {
    app.workspace
        .read()
        .pane(pane)
        .unwrap()
        .selection
        .iter()
        .collect()
}

/// Two names of one file (hard links) are two entries (ADR-049): each
/// listed, told apart, one renamed keeps its selection and leaves the
/// other alone, one removed takes only its own row.
#[cfg(unix)]
#[test]
fn two_names_of_one_file_are_two_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("linked");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), b"one file").unwrap();
    std::fs::hard_link(dir.join("a.txt"), dir.join("b.txt")).unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    wait(&app, pane, |l| l.len() == 2 && l.is_complete());
    let (a, b) = (listed(&app, pane, "a.txt"), listed(&app, pane, "b.txt"));
    assert_eq!(a.file(), b.file(), "one file");
    assert_ne!(a.id, b.id, "two entries");

    select(&app, &["a.txt"]);
    std::fs::rename(dir.join("a.txt"), dir.join("c.txt")).unwrap();
    wait(&app, pane, |l| {
        l.find_by_name("c.txt".as_ref()).is_some() && l.find_by_name("a.txt".as_ref()).is_none()
    });
    let c = listed(&app, pane, "c.txt");
    assert_eq!(
        selected(&app, pane),
        [c.id],
        "the renamed name keeps its selection"
    );
    assert_eq!(
        listed(&app, pane, "b.txt").id,
        b.id,
        "the other name is left alone"
    );

    std::fs::remove_file(dir.join("b.txt")).unwrap();
    wait(&app, pane, |l| l.len() == 1);
    assert_eq!(
        listed(&app, pane, "c.txt").id,
        c.id,
        "only its own row goes"
    );
}

fn wait(
    app: &skwir_core::App,
    pane: skwir_core::workspace::PaneId,
    pred: impl Fn(&skwir_core::Listing) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        app.pump();
        if pred(&app.workspace.read().pane(pane).unwrap().listing) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "condition not met before timeout"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn pending_opens_report_errors_asynchronously_and_can_be_replaced() {
    use skwir_core::{App, app::AppConfig, cancel::CancelToken, command::Invocation};
    let tmp = tempfile::tempdir().unwrap();
    // Held, its one worker is never stood in for: the open must wait.
    let config = AppConfig {
        workers: 1,
        stand_ins: false,
        ..AppConfig::ephemeral(tmp.path())
    };
    let app = App::new(config).unwrap();
    let pane = active(&app);
    let (entered, ready) = std::sync::mpsc::channel();
    let (release, blocked) = std::sync::mpsc::channel();
    app.scheduler.spawn(
        Priority::Visible,
        "test.gate",
        CancelToken::new(),
        move || {
            entered.send(()).unwrap();
            let _ = blocked.recv_timeout(Duration::from_secs(10));
        },
    );
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    let missing = tmp.path().join("Sleeping drive's missing folder");
    app.dispatch(&Invocation::with_args(
        "navigate",
        &serde_json::json!({"location":missing}),
    ))
    .unwrap();
    let first = app
        .workspace
        .read()
        .pane(pane)
        .unwrap()
        .open
        .clone()
        .unwrap();
    let lifetime = app.workspace.read().pane(pane).unwrap().location_lifetime();
    assert!(
        !app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .listing
            .is_complete()
    );
    assert!(
        first.events().is_empty(),
        "opening must wait on the worker, not the caller"
    );
    app.dispatch(&Invocation::with_args(
        "navigate",
        &serde_json::json!({"location":tmp.path()}),
    ))
    .unwrap();
    assert!(lifetime.is_cancelled());
    // The open left waits for the view to keep it or let it go; the UI's
    // next sync tells it, and a view that keeps nothing lets it go.
    app.keep_locations(pane, &[]);
    release.send(()).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert!(
        first.events().is_empty(),
        "cancelled open must not publish late events"
    );
    app.dispatch(&Invocation::new("back")).unwrap();
    wait(&app, pane, |listing| listing.error().is_some());
    assert_eq!(
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .location()
            .unwrap()
            .path(),
        Some(missing.clone())
    );
    std::fs::create_dir(&missing).unwrap();
    std::fs::write(missing.join("Awake.txt"), b"example").unwrap();
    app.dispatch(&Invocation::new("refresh")).unwrap();
    wait(&app, pane, |listing| {
        listing.is_complete() && listing.find_by_name("Awake.txt".as_ref()).is_some()
    });
    assert!(
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .listing
            .error()
            .is_none()
    );
}

/// While the window gets the folder gone to ready (ADR-120, ADR-163), a
/// view may draw the files of the one left (`Pane::drawn_entry`): its
/// listing stays once the view lets the folder go, its location closed; no
/// command finds those files (`Pane::entry`). They stay drawable once the
/// folder gone to is whole (the window may wait for its preview), until the
/// window draws another (`App::drawn`), or past their bound.
#[test]
fn the_folder_left_is_drawn_until_the_window_lets_it_go() {
    use skwir_core::{App, app::AppConfig, cancel::CancelToken, command::Invocation};
    let tmp = tempfile::tempdir().unwrap();
    let (left, gone_to) = (tmp.path().join("folder left"), tmp.path().join("gone to"));
    std::fs::create_dir(&left).unwrap();
    std::fs::create_dir(&gone_to).unwrap();
    std::fs::write(left.join("it's here.txt"), b"x").unwrap();
    std::fs::write(gone_to.join("new one.txt"), b"y").unwrap();
    // One worker, never stood in for: held, it keeps the folder unfilled.
    let config = AppConfig {
        workers: 1,
        stand_ins: false,
        ..AppConfig::ephemeral(tmp.path())
    };
    let app = App::new(config).unwrap();
    let pane = active(&app);
    let go = |to: &std::path::Path| {
        app.dispatch(&Invocation::with_args(
            "navigate",
            &serde_json::json!({ "location": to }),
        ))
        .unwrap();
    };
    go(&left);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    window_draws_shown(&app, pane);
    let id = app
        .workspace
        .read()
        .pane(pane)
        .unwrap()
        .listing
        .iter()
        .next()
        .unwrap()
        .id;
    let drawn = |app: &App| {
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .drawn_entry(id)
            .map(|e| e.name_str().into_owned())
    };
    let (entered, ready) = std::sync::mpsc::channel();
    let (release, blocked) = std::sync::mpsc::channel::<()>();
    app.scheduler.spawn(
        Priority::Visible,
        "test.gate",
        CancelToken::new(),
        move || {
            entered.send(()).unwrap();
            let _ = blocked.recv_timeout(Duration::from_secs(10));
        },
    );
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    go(&gone_to);
    // The view keeps nothing: the folder left is let go, but its files.
    app.keep_locations(pane, &[]);
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert!(
            p.listing.is_held(),
            "the folder gone to waits for its worker"
        );
        assert!(
            p.entry(id).is_none(),
            "no command finds the folder left's files"
        );
    }
    assert_eq!(
        drawn(&app),
        Some("it's here.txt".to_owned()),
        "a view still draws them"
    );
    // The folder gone to whole: still drawable, until the window draws it.
    release.send(()).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    app.keep_locations(pane, &[]);
    assert_eq!(
        drawn(&app),
        Some("it's here.txt".to_owned()),
        "the window may wait for the rest of what changes"
    );
    window_draws_shown(&app, pane);
    assert_eq!(drawn(&app), None, "gone once the window draws the folder");
    assert!(!app.workspace.read().pane(pane).unwrap().keeps_any());

    // Never let go by the window: past their bound, drawn no more, and let
    // go of at the next sync.
    go(&left);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    window_draws_shown(&app, pane);
    go(&gone_to);
    app.keep_locations(pane, &[]);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    std::thread::sleep(Duration::from_millis(320));
    app.keep_locations(pane, &[]);
    assert_eq!(drawn(&app), None, "drawn for the bound at most");
    assert!(
        !app.workspace.read().pane(pane).unwrap().keeps_any(),
        "let go of"
    );
}

/// What the window draws as `pane`'s files: the listing it shows now
/// (`App::drawn`), as the window's list adopts it.
fn window_draws_shown(app: &skwir_core::App, pane: skwir_core::workspace::PaneId) -> u64 {
    let listing = app.workspace.read().pane(pane).unwrap().listing.id();
    app.drawn(pane, listing);
    listing
}

/// The entry `id` as the window draws it in `pane`, by its name.
fn drawn_name(
    app: &skwir_core::App,
    pane: skwir_core::workspace::PaneId,
    id: skwir_core::EntryId,
) -> Option<String> {
    app.workspace
        .read()
        .pane(pane)
        .unwrap()
        .drawn_entry(id)
        .map(|e| e.name_str().into_owned())
}

/// Go to `to`, its listing not waited for: a step quicker than a sync.
fn step(app: &skwir_core::App, to: &std::path::Path) {
    app.dispatch(&skwir_core::command::Invocation::with_args(
        "navigate",
        &serde_json::json!({ "location": to }),
    ))
    .unwrap();
}

/// The columns view (ADR-160): the folder under the cursor, kept beside
/// the pane, is entered whole at once, and the folder left becomes a
/// column above. While the window still draws the folder left as the
/// pane's files (ADR-163), they stay drawable from that column: none of
/// its rows is drawn blank. Once the window draws the folder entered, the
/// column stays and its files are no longer the pane's to draw.
#[test]
fn a_folder_left_kept_as_a_column_stays_drawable() {
    let tmp = tempfile::tempdir().unwrap();
    let parent = tmp.path().join("l'été 2024");
    let entered = parent.join("a folder");
    std::fs::create_dir_all(&entered).unwrap();
    std::fs::write(parent.join("beside it.txt"), b"x").unwrap();
    std::fs::write(entered.join("inside.txt"), b"y").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &parent);
    let parent_listing = window_draws_shown(&app, pane);
    let beside = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        p.listing.find_by_name("beside it.txt".as_ref()).unwrap().id
    };
    // The folder under the cursor, kept as the next column, listed whole.
    let (parent_at, entered_at) = (Location::from_path(&parent), Location::from_path(&entered));
    app.keep_locations(pane, std::slice::from_ref(&entered_at));
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app
        .workspace
        .read()
        .pane(pane)
        .unwrap()
        .kept(&entered_at)
        .is_some_and(skwir_core::Listing::is_complete)
    {
        assert!(Instant::now() < deadline, "the next column is listed");
        app.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    step(&app, &entered);
    // The window's sync: the folder left is a column above.
    app.keep_locations(pane, std::slice::from_ref(&parent_at));
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert!(p.listing.is_complete(), "the column entered, whole");
        assert!(p.kept(&parent_at).is_some(), "the folder left, a column");
        assert!(p.can_draw(parent_listing), "the window may hold its files");
        assert!(p.entry(beside).is_none(), "no command finds them");
    }
    assert_eq!(
        drawn_name(&app, pane, beside).as_deref(),
        Some("beside it.txt"),
        "drawn from the column it became"
    );
    window_draws_shown(&app, pane);
    assert_eq!(drawn_name(&app, pane, beside), None);
    let ws = app.workspace.read();
    let p = ws.pane(pane).unwrap();
    assert!(!p.can_draw(parent_listing));
    assert!(p.kept(&parent_at).is_some(), "the column stays");
}

/// Two steps quicker than the window's hold (ADR-163): A to B, then B to
/// C, before the window drew B. The window still draws A, which stays
/// drawable whatever the pane goes to meanwhile, a sync between the steps
/// or none, until the window draws another (or past its bound).
#[test]
fn the_folder_drawn_stays_drawable_through_two_quick_steps() {
    let tmp = tempfile::tempdir().unwrap();
    let [a, b, c] = ["first", "second one", "third's"].map(|name| tmp.path().join(name));
    for (dir, file) in [(&a, "a.txt"), (&b, "b.txt"), (&c, "c.txt")] {
        std::fs::create_dir(dir).unwrap();
        std::fs::write(dir.join(file), b"x").unwrap();
    }
    let app = app(tmp.path());
    let pane = active(&app);
    let in_a = |app: &skwir_core::App| {
        let ws = app.workspace.read();
        ws.pane(pane)
            .unwrap()
            .listing
            .find_by_name("a.txt".as_ref())
            .unwrap()
            .id
    };

    // A sync between the steps: the list view keeps nothing beside.
    navigate(&app, &a);
    let drawn = window_draws_shown(&app, pane);
    let file = in_a(&app);
    step(&app, &b);
    app.keep_locations(pane, &[]);
    step(&app, &c);
    app.keep_locations(pane, &[]);
    assert!(app.workspace.read().pane(pane).unwrap().can_draw(drawn));
    assert_eq!(drawn_name(&app, pane, file).as_deref(), Some("a.txt"));
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    window_draws_shown(&app, pane);
    assert_eq!(drawn_name(&app, pane, file), None, "the window drew C");
    assert!(!app.workspace.read().pane(pane).unwrap().can_draw(drawn));

    // No sync between: both steps before the window looks.
    navigate(&app, &a);
    let drawn = window_draws_shown(&app, pane);
    let file = in_a(&app);
    step(&app, &b);
    step(&app, &c);
    assert_eq!(drawn_name(&app, pane, file).as_deref(), Some("a.txt"));
    app.keep_locations(pane, &[]);
    assert!(app.workspace.read().pane(pane).unwrap().can_draw(drawn));
    assert_eq!(drawn_name(&app, pane, file).as_deref(), Some("a.txt"));
    // Never drawn another: past its bound, let go of.
    std::thread::sleep(Duration::from_millis(320));
    app.keep_locations(pane, &[]);
    assert_eq!(
        drawn_name(&app, pane, file),
        None,
        "drawn for the bound at most"
    );
    assert!(!app.workspace.read().pane(pane).unwrap().can_draw(drawn));
}

/// Folders opened in place (the tree, ADR-025) are drawn with the folder
/// that shows them: left while the window draws it, their files stay
/// drawable with it until the window draws the folder gone to.
#[test]
fn folders_opened_in_place_stay_drawable_with_the_folder_left() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let opened = root.join("a folder");
    let elsewhere = tmp.path().join("elsewhere");
    std::fs::create_dir_all(&opened).unwrap();
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::write(opened.join("inside it.txt"), b"x").unwrap();
    std::fs::write(elsewhere.join("other.txt"), b"y").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &root);
    let folder = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        p.listing.find_by_name("a folder".as_ref()).unwrap().id
    };
    app.dispatch(&skwir_core::command::Invocation::with_args(
        "expand",
        &serde_json::json!({ "ids": [folder], "mode": "expand" }),
    ))
    .unwrap();
    let opened_at = Location::from_path(&opened);
    let deadline = Instant::now() + Duration::from_secs(10);
    let inside = loop {
        app.pump();
        let found = app
            .workspace
            .read()
            .pane(pane)
            .unwrap()
            .kept(&opened_at)
            .filter(|listing| listing.is_complete())
            .and_then(|listing| listing.find_by_name("inside it.txt".as_ref()))
            .map(|e| e.id);
        if let Some(id) = found {
            break id;
        }
        assert!(Instant::now() < deadline, "the folder opened in place");
        std::thread::sleep(Duration::from_millis(5));
    };
    window_draws_shown(&app, pane);
    assert_eq!(
        drawn_name(&app, pane, inside).as_deref(),
        Some("inside it.txt")
    );
    step(&app, &elsewhere);
    assert_eq!(
        drawn_name(&app, pane, inside).as_deref(),
        Some("inside it.txt"),
        "drawn with the folder left"
    );
    app.keep_locations(pane, &[]);
    assert_eq!(
        drawn_name(&app, pane, inside).as_deref(),
        Some("inside it.txt")
    );
    assert!(
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .entry(inside)
            .is_none()
    );
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    window_draws_shown(&app, pane);
    assert_eq!(drawn_name(&app, pane, inside), None);
}

/// Sorted by what a stat finds, a folder is read whole before it is shown:
/// each entry hydrated once its listing completes, so it appears in that
/// order at once, in its groups, never moving as rows are read (ADR-120,
/// amended). Sorted by name, nothing of it is read before it is drawn.
#[test]
fn a_folder_sorted_by_date_is_read_before_it_appears() {
    use skwir_core::command::Invocation;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("dated notes");
    std::fs::create_dir(&dir).unwrap();
    for (name, secs) in [
        ("b old.txt", 1_740_787_200),
        ("a new.txt", 1_793_491_200),
        ("c middle's.txt", 1_767_225_600),
    ] {
        let path = dir.join(name);
        std::fs::write(&path, b"x").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    }
    let app = app(tmp.path());
    let pane = active(&app);
    let shown = |app: &skwir_core::App| -> (Vec<String>, usize) {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        let names = p
            .order()
            .iter()
            .map(|id| p.entry(*id).unwrap().name_str().into_owned())
            .collect();
        let read = p
            .listing
            .iter()
            .filter(|e| e.metadata.is_hydrated())
            .count();
        (names, read)
    };
    navigate(&app, &dir);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(shown(&app).1, 0, "by name, nothing read before it is drawn");
    navigate(&app, tmp.path());
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    // The folder left let go, as the window's next sync does: going back
    // opens it anew rather than taking it as it stood.
    app.keep_locations(pane, &[]);
    app.dispatch(&Invocation::with_args(
        "sort",
        &serde_json::json!({ "key": "modified" }),
    ))
    .unwrap();
    navigate(&app, &dir);
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    let (names, read) = shown(&app);
    assert_eq!(read, 3, "every entry read before the folder is shown");
    assert_eq!(
        names,
        ["a new.txt", "c middle's.txt", "b old.txt"],
        "newest first, at once"
    );
}

/// A metadata provider that answers only once let go (`open`): one that
/// reads slowly, as the tags of 385 000 files are read. It rates each file
/// by its name (`RATED`) and counts the entries it was asked of.
#[derive(Default)]
struct Slow {
    open: std::sync::Mutex<bool>,
    let_go: std::sync::Condvar,
    asked: std::sync::atomic::AtomicUsize,
}

/// The files of `dated`, each with its rating and when it was modified:
/// newest first `a`, `c`, `b`; highest rated first `b`, `c`, `a`.
const RATED: [(&str, u64, u64); 3] = [
    ("b old.txt", 5, 1_740_787_200),
    ("a new.txt", 1, 1_793_491_200),
    ("c middle's.txt", 3, 1_767_225_600),
];

impl Slow {
    fn set(&self, open: bool) {
        *self.open.lock().unwrap() = open;
        self.let_go.notify_all();
    }

    fn asked(&self) -> usize {
        self.asked.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl skwir_core::metadata::MetadataProvider for Slow {
    fn id(&self) -> &'static str {
        "slow"
    }
    fn fill(&self, _: &std::path::Path, entries: &mut [skwir_core::Entry]) {
        use skwir_core::entry::{Provenance, Value, keys};
        self.asked
            .fetch_add(entries.len(), std::sync::atomic::Ordering::SeqCst);
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut open = self.open.lock().unwrap();
        while !*open {
            let left = deadline.saturating_duration_since(Instant::now());
            let (now, waited) = self.let_go.wait_timeout(open, left).unwrap();
            open = now;
            if waited.timed_out() {
                break;
            }
        }
        drop(open);
        for e in entries {
            if let Some((_, rating, _)) = RATED.iter().find(|(name, ..)| e.name == *name) {
                e.metadata
                    .set(keys::RATING, Value::UInt(*rating), Provenance::User);
            }
        }
    }
}

/// `dir` made with the files of [`RATED`], each modified when it says.
fn dated(dir: &std::path::Path) {
    std::fs::create_dir(dir).unwrap();
    for (name, _, secs) in RATED {
        let path = dir.join(name);
        std::fs::write(&path, b"x").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    }
}

/// The names the pane shows, in its order, and how many of its entries
/// are stat-ed and how many filled by the metadata providers.
fn shown_read(
    app: &skwir_core::App,
    pane: skwir_core::workspace::PaneId,
) -> (Vec<String>, usize, usize) {
    let ws = app.workspace.read();
    let p = ws.pane(pane).unwrap();
    let names = p
        .order()
        .iter()
        .map(|id| p.entry(*id).unwrap().name_str().into_owned())
        .collect();
    let stated = p
        .listing
        .iter()
        .filter(|e| e.metadata.is_hydrated())
        .count();
    let filled = p.listing.iter().filter(|e| e.metadata.is_filled()).count();
    (names, stated, filled)
}

/// Sorted by a date, a folder is whole once its entries are stat-ed: the
/// metadata providers' pass (tags, a rating), which an order by a date
/// does not read, is not waited for, and reads what the rows drawn ask
/// for after, as in any listing (ADR-121, amended 2026-11-24). Sorted by
/// a rating, it waits for that pass.
#[test]
fn a_folder_sorted_by_date_waits_for_no_provider() {
    use skwir_core::command::Invocation;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("dated notes, l'été");
    dated(&dir);
    let app = app(tmp.path());
    let slow = std::sync::Arc::new(Slow::default());
    app.metadata.register("slow", slow.clone());
    let pane = active(&app);
    let sort = |key: &str| {
        app.dispatch(&Invocation::with_args(
            "sort",
            &serde_json::json!({ "key": key }),
        ))
        .unwrap();
    };
    // Sorted while elsewhere, the folder then opened anew: how often the
    // providers were asked before it was, counted before it is opened, as
    // a worker may ask them before the opening returns.
    let opened_sorted_by = |key: &str| {
        slow.set(true);
        navigate(&app, tmp.path());
        app.keep_locations(pane, &[]);
        sort(key);
        wait(&app, pane, |l| !l.is_sorting() && l.reading().is_none());
        slow.set(false);
        let before = slow.asked();
        app.dispatch(&Invocation::with_args(
            "navigate",
            &serde_json::json!({ "location": dir }),
        ))
        .unwrap();
        before
    };

    let before = opened_sorted_by("modified");
    assert!(
        app.pump_until_complete(pane, Duration::from_secs(10)),
        "whole while the providers have not answered"
    );
    assert_eq!(slow.asked(), before, "no provider asked before it is whole");
    let (names, stated, filled) = shown_read(&app, pane);
    assert_eq!(names, ["a new.txt", "c middle's.txt", "b old.txt"]);
    assert_eq!((stated, filled), (3, 0), "every entry stat-ed, none filled");

    // The rows drawn ask for the rest, as in any listing.
    let ids: Vec<_> = app
        .workspace
        .read()
        .pane(pane)
        .unwrap()
        .listing
        .ids()
        .collect();
    app.dispatch(&Invocation::with_args(
        "hydrate",
        &serde_json::json!({ "ids": ids, "pane": pane }),
    ))
    .unwrap();
    slow.set(true);
    wait(&app, pane, |l| l.iter().all(|e| e.metadata.is_filled()));

    // By a rating: whole only once the providers answered.
    let before = opened_sorted_by("rating");
    // The providers asked, however late a loaded machine's worker comes
    // to them, or however early, and the folder not whole meanwhile.
    let deadline = Instant::now() + Duration::from_secs(10);
    while slow.asked() == before {
        assert!(Instant::now() < deadline, "the providers asked");
        assert!(
            !app.pump_until_complete(pane, Duration::from_millis(20)),
            "waits for the providers"
        );
    }
    assert!(
        !app.pump_until_complete(pane, Duration::from_millis(300)),
        "waits for the providers"
    );
    slow.set(true);
    assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
    let (names, stated, filled) = shown_read(&app, pane);
    assert_eq!(names, ["b old.txt", "c middle's.txt", "a new.txt"]);
    assert_eq!((stated, filled), (3, 3));
}

/// An order asked anew of a folder shown waits for as much as it reads:
/// by a date, for the stats alone, made while the providers have not
/// answered; by a rating, for the providers too (ADR-121, amended
/// 2026-11-24).
#[test]
fn an_order_asked_anew_by_date_waits_for_no_provider() {
    use skwir_core::command::Invocation;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("dated notes, l'été");
    dated(&dir);
    let app = app(tmp.path());
    let slow = std::sync::Arc::new(Slow::default());
    app.metadata.register("slow", slow.clone());
    let pane = active(&app);
    navigate(&app, &dir);
    let sort = |key: &str| {
        app.dispatch(&Invocation::with_args(
            "sort",
            &serde_json::json!({ "key": key }),
        ))
        .unwrap();
    };
    let names = |app: &skwir_core::App| shown_read(app, pane).0;

    sort("modified");
    wait(&app, pane, |l| !l.is_sorting() && l.reading().is_none());
    assert_eq!(names(&app), ["a new.txt", "c middle's.txt", "b old.txt"]);
    assert_eq!(slow.asked(), 0, "no provider asked");
    assert_eq!(shown_read(&app, pane).1, 3, "every entry stat-ed");

    sort("rating");
    let deadline = Instant::now() + Duration::from_millis(300);
    while Instant::now() < deadline {
        app.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(slow.asked() > 0, "the providers asked");
    assert!(
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .listing
            .reading()
            .is_some(),
        "the order waits for them"
    );
    assert_eq!(
        names(&app),
        ["a new.txt", "c middle's.txt", "b old.txt"],
        "the order before stays meanwhile"
    );
    slow.set(true);
    let deadline = Instant::now() + Duration::from_secs(10);
    while names(&app) != ["b old.txt", "c middle's.txt", "a new.txt"] {
        assert!(Instant::now() < deadline, "by rating: {:?}", names(&app));
        app.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn forward_returns_where_back_came_from_and_a_new_navigation_forgets_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (first, second, third) = (
        tmp.path().join("first folder"),
        tmp.path().join("second folder"),
        tmp.path().join("third folder"),
    );
    for dir in [&first, &second, &third] {
        std::fs::create_dir(dir).unwrap();
    }
    let app = app(tmp.path());
    let pane = app.workspace.read().active_id();
    let at = |app: &skwir_core::App| {
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .location()
            .unwrap()
            .path()
    };
    let go = |path: &std::path::Path| {
        app.dispatch(&skwir_core::command::Invocation::with_args(
            "navigate",
            &serde_json::json!({ "location": path }),
        ))
        .unwrap();
    };
    go(&first);
    go(&second);
    app.dispatch(&skwir_core::command::Invocation::new("forward"))
        .unwrap();
    assert_eq!(
        at(&app),
        Some(second.clone()),
        "nothing ahead: forward stays"
    );
    app.dispatch(&skwir_core::command::Invocation::new("back"))
        .unwrap();
    assert_eq!(at(&app), Some(first.clone()));
    app.dispatch(&skwir_core::command::Invocation::new("forward"))
        .unwrap();
    assert_eq!(at(&app), Some(second.clone()));
    app.dispatch(&skwir_core::command::Invocation::new("back"))
        .unwrap();
    go(&third);
    app.dispatch(&skwir_core::command::Invocation::new("forward"))
        .unwrap();
    assert_eq!(
        at(&app),
        Some(third),
        "navigating drops the forward history"
    );
    // A history menu goes through several at once, and never past the ends:
    // first, third, second.
    go(&second);
    let steps = |name: &str, steps: usize| {
        app.dispatch(&skwir_core::command::Invocation::with_args(
            name,
            &serde_json::json!({ "steps": steps }),
        ))
        .unwrap();
    };
    steps("back", 2);
    assert_eq!(at(&app), Some(first.clone()));
    steps("back", 5);
    assert_eq!(at(&app), Some(first), "nothing that far back");
    steps("forward", 2);
    assert_eq!(at(&app), Some(second));
}

fn entry_id(
    app: &skwir_core::App,
    pane: skwir_core::workspace::PaneId,
    name: &str,
) -> skwir_core::EntryId {
    app.workspace
        .read()
        .pane(pane)
        .unwrap()
        .listing
        .find_by_name(name.as_ref())
        .unwrap()
        .id
}

#[test]
fn a_refresh_keeps_metadata_and_restats() {
    use skwir_core::command::Invocation;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("r");
    std::fs::create_dir(&dir).unwrap();
    for name in ["a", "b", "c"] {
        std::fs::write(dir.join(name), name).unwrap();
    }
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    let ids: Vec<_> = app
        .workspace
        .read()
        .pane(pane)
        .unwrap()
        .listing
        .ids()
        .collect();
    app.dispatch(&Invocation::with_args(
        "hydrate",
        &serde_json::json!({ "ids": ids }),
    ))
    .unwrap();
    wait(&app, pane, |l| l.iter().all(|e| e.metadata.is_hydrated()));

    std::fs::write(dir.join("a"), b"grown").unwrap();
    app.dispatch(&Invocation::new("refresh")).unwrap();
    let a = entry_id(&app, pane, "a");
    let size = |l: &skwir_core::Listing| {
        l.get(a)
            .and_then(|e| e.metadata.value(skwir_core::entry::keys::SIZE))
            .and_then(skwir_core::Value::as_u64)
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        app.pump();
        let ws = app.workspace.read();
        let listing = &ws.pane(pane).unwrap().listing;
        assert!(
            listing.iter().all(|e| e.metadata.is_hydrated()),
            "a refresh never blanks what was known"
        );
        if size(listing) == Some(5) {
            break;
        }
        drop(ws);
        assert!(Instant::now() < deadline, "the refresh did not re-stat");
        std::thread::sleep(Duration::from_millis(5));
    }
}

// A folder's own move is told by inotify on Linux, a Mac's watch of its
// root, and Windows' watch of the folder holding it.
#[test]
fn a_listing_follows_its_folder_when_it_moves_and_says_when_it_is_gone() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("before");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("f"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    let id = entry_id(&app, pane, "f");
    let path_of = || {
        let ws = app.workspace.read();
        ws.pane(pane).unwrap().open.as_ref().unwrap().path_of(id)
    };
    assert_eq!(path_of(), Some(dir.join("f")));

    let moved = tmp.path().join("after");
    std::fs::rename(&dir, &moved).unwrap();
    // Wine tells the rename, and keeps the folder held at its old path.
    if skwir_core::system::under_wine("a held folder's path once it is renamed") {
        return;
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while path_of() != Some(moved.join("f")) {
        assert!(
            Instant::now() < deadline,
            "path_of still says {:?}",
            path_of()
        );
        std::thread::sleep(Duration::from_millis(5));
    }

    std::fs::remove_dir_all(&moved).unwrap();
    wait(&app, pane, |l| l.is_empty() && l.error().is_some());
    // Said gone where it was, never followed first where its system keeps
    // what a deletion left open (Windows' `\$Extend\$Deleted`).
    assert_eq!(location(&app, pane), Some(Location::from_path(&moved)));
}

/// Where the pane shows.
fn location(app: &skwir_core::App, pane: skwir_core::workspace::PaneId) -> Option<Location> {
    app.workspace.read().pane(pane).unwrap().location().cloned()
}

/// A folder shown that moves into another folder (on Windows, its name
/// told gone from the folder that held it, as a removal is) is followed
/// there and watched there: what comes in it then is listed, its removal
/// said where it went. A test of the whole, which covers: each way the
/// following may go is `path_provider`'s
/// `a_folder_moved_is_watched_where_it_stays`.
#[test]
fn a_folder_shown_moved_into_another_is_followed_and_watched_there() {
    let tmp = home_tempdir();
    let dir = tmp.path().join("it's here").join("shown");
    let into = tmp.path().join("over there, été");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir(&into).unwrap();
    std::fs::write(dir.join("f"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);

    let moved = into.join("it’s moved");
    std::fs::rename(&dir, &moved).unwrap();
    if skwir_core::system::under_wine("a held folder's path once it is renamed") {
        return;
    }
    wait_pane(&app, pane, |p| {
        p.location() == Some(&Location::from_path(&moved))
    });
    std::fs::write(moved.join("new"), b"2").unwrap();
    wait(&app, pane, |l| l.find_by_name("new".as_ref()).is_some());

    std::fs::remove_dir_all(&moved).unwrap();
    wait(&app, pane, |l| l.is_empty() && l.error().is_some());
    assert_eq!(location(&app, pane), Some(Location::from_path(&moved)));
}

/// A folder shown moved twice at once is followed to where it went last,
/// and watched there. A test of the whole, which covers: both moves are
/// made before the first is told, so the folder is found where it went
/// last at once; how a move told while its watch moves is followed is
/// tested apart (`path_provider`'s
/// `a_folder_moved_is_watched_where_it_stays`), and this one, repeated on
/// the runners, meets it only by chance.
#[test]
fn a_folder_shown_moved_twice_at_once_is_followed_to_the_last() {
    let tmp = home_tempdir();
    let dir = tmp.path().join("first");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("f"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);

    let (second, last) = (tmp.path().join("second"), tmp.path().join("last, ü"));
    std::fs::rename(&dir, &second).unwrap();
    std::fs::rename(&second, &last).unwrap();
    if skwir_core::system::under_wine("a held folder's path once it is renamed") {
        return;
    }
    wait_pane(&app, pane, |p| {
        p.location() == Some(&Location::from_path(&last))
    });
    std::fs::write(last.join("new"), b"2").unwrap();
    wait(&app, pane, |l| l.find_by_name("new".as_ref()).is_some());

    std::fs::remove_dir_all(&last).unwrap();
    wait(&app, pane, |l| l.is_empty() && l.error().is_some());
    assert_eq!(location(&app, pane), Some(Location::from_path(&last)));
}

/// Rename `from`, a folder above one shown, to `to`, unless the system
/// refuses it: Windows refuses to rename or move a folder while a folder
/// below it is open, whatever the handle shares, and the watch of the
/// folder shown holds it open (Wine lets it be renamed). False where
/// refused.
fn renamed_above(from: &std::path::Path, to: &std::path::Path) -> bool {
    match std::fs::rename(from, to) {
        Ok(()) => true,
        Err(refused) if cfg!(windows) && refused.kind() == std::io::ErrorKind::PermissionDenied => {
            eprintln!("Windows refuses to rename a folder above one shown: {refused}");
            false
        }
        Err(other) => panic!("{} not renamed: {other}", from.display()),
    }
}

/// A folder above the folder shown that another program renames, or
/// moves elsewhere on its volume, moves the folder shown: it is followed
/// where it went, and watched there. Linux and Windows watch the folders
/// above (`watch::watch_above`); a Mac's watch of a folder tells a folder
/// above it moved (`FSEvents`' root watch).
#[test]
fn a_folder_shown_moves_with_a_folder_above_it_moved_by_another_program() {
    let tmp = home_tempdir();
    let above = tmp.path().join("above");
    let dir = above.join("between").join("it's shown");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("f"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);

    let moved = tmp.path().join("above, moved");
    if !renamed_above(&above, &moved) {
        assert_eq!(location(&app, pane), Some(Location::from_path(&dir)));
        return;
    }
    if skwir_core::system::under_wine("a held folder's path once a folder above it is renamed") {
        return;
    }
    let now = moved.join("between").join("it's shown");
    wait_pane(&app, pane, |p| {
        p.location() == Some(&Location::from_path(&now))
    });
    std::fs::write(now.join("new"), b"2").unwrap();
    wait(&app, pane, |l| l.find_by_name("new".as_ref()).is_some());

    let elsewhere = tmp.path().join("elsewhere, été");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::rename(moved.join("between"), elsewhere.join("between")).unwrap();
    let now = elsewhere.join("between").join("it's shown");
    wait_pane(&app, pane, |p| {
        p.location() == Some(&Location::from_path(&now))
    });
    std::fs::write(now.join("newer"), b"3").unwrap();
    wait(&app, pane, |l| l.find_by_name("newer".as_ref()).is_some());
}

/// A folder shown put in a trash, by whoever put it there (here as a
/// shell would, a rename into it), is said moved to the trash where it was
/// shown, never shown there: in freedesktop's trash on every system (a
/// drive goes from one to another), and in a Mac's or Windows' own where
/// each is. Brought back by another program, it is shown again (Linux,
/// whose watch follows the folder itself). Moved within a trash, it is
/// followed.
#[test]
fn a_folder_shown_put_in_a_trash_is_said_moved_to_the_trash() {
    let tmp = home_tempdir();
    // A Mac's and Windows' own beside.
    let trashes = [
        tmp.path().join(".Trash-1000").join("files"),
        #[cfg(target_os = "macos")]
        tmp.path()
            .join(".Trashes")
            .join(rustix::process::getuid().as_raw().to_string()),
        #[cfg(windows)]
        tmp.path().join("$Recycle.Bin").join("S-1-5-21-1-2-3-1001"),
    ];
    let app = app(tmp.path());
    let pane = active(&app);
    for (n, trash) in trashes.iter().enumerate() {
        std::fs::create_dir_all(trash).unwrap();
        let name = format!("it's shown {n}, été");
        let dir = tmp.path().join(&name);
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("f"), b"1").unwrap();
        navigate(&app, &dir);
        // Windows' Recycle Bin names what it holds its own way.
        let item = if trash.ends_with("S-1-5-21-1-2-3-1001") {
            trash.join("$RAB12CD")
        } else {
            trash.join(&name)
        };
        std::fs::rename(&dir, &item).unwrap();
        if skwir_core::system::under_wine("a held folder's path once it is renamed") {
            return;
        }
        wait(&app, pane, |l| {
            l.is_empty()
                && l.error()
                    .is_some_and(|e| e.english() == "This folder was moved to the trash.")
        });
        assert_eq!(location(&app, pane), Some(Location::from_path(&dir)));
        #[cfg(target_os = "linux")]
        {
            std::fs::rename(&item, &dir).unwrap();
            wait(&app, pane, |l| {
                l.error().is_none() && l.find_by_name("f".as_ref()).is_some()
            });
            assert_eq!(location(&app, pane), Some(Location::from_path(&dir)));
        }
    }

    let inside = trashes[0].join("inside, été");
    std::fs::create_dir(&inside).unwrap();
    navigate(&app, &inside);
    let renamed = trashes[0].join("renamed inside");
    std::fs::rename(&inside, &renamed).unwrap();
    wait_pane(&app, pane, |p| {
        p.location() == Some(&Location::from_path(&renamed))
    });
}

/// A folder shown that Skwir puts in the trash is said so, and shown
/// again as its Undo brings it back: an Undo undoes.
#[test]
fn a_folder_shown_put_in_the_trash_is_shown_again_by_its_undo() {
    trashed_and_undone();
}

/// As [`a_folder_shown_put_in_the_trash_is_shown_again_by_its_undo`], what
/// Skwir holds of the folder let go of before each step moves it, and
/// taken up again after, as on Windows (ADR-149, amended 2026-12-15).
#[test]
fn a_folder_shown_put_in_the_trash_after_letting_go_is_shown_again_by_its_undo() {
    skwir_core::fs::let_go_before_steps();
    trashed_and_undone();
}

/// A folder shown put in the trash by a plan of Skwir's, then brought
/// back by its Undo: said so, then shown again.
fn trashed_and_undone() {
    use skwir_core::op::{EntryRef, Plan, Trash};
    let tmp = home_tempdir();
    let dir = tmp.path().join("it's trashed, été");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("f"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);

    let mut plan = Plan::new(skwir_core::words::Words::as_written("trash"));
    plan.push(Trash {
        entry: EntryRef::from_path(dir.clone()).unwrap(),
    });
    let done = app.executor.execute_blocking(&plan, app.lifetime());
    if skwir_core::system::under_wine("the shell's Recycle Bin") {
        return;
    }
    assert!(
        done.error.is_none() && done.applied == 1,
        "{:?}",
        done.error
    );
    wait(&app, pane, |l| {
        l.is_empty()
            && l.error()
                .is_some_and(|e| e.english() == "This folder was moved to the trash.")
    });
    let undone = app.executor.undo_blocking(app.lifetime()).unwrap();
    assert!(undone.error.is_none(), "{:?}", undone.error);
    wait(&app, pane, |l| {
        l.error().is_none() && l.find_by_name("f".as_ref()).is_some()
    });
    assert_eq!(location(&app, pane), Some(Location::from_path(&dir)));
}

/// A folder shown on a filesystem of its own (a btrfs subvolume), which
/// Skwir puts in the trash as a copy and brings back as a copy, is shown
/// again by its Undo, as one put in a trash on its own filesystem is: an
/// Undo means the same on every filesystem.
#[cfg(target_os = "linux")]
#[test]
// A subvolume is made by the system's tool, not a program Skwir starts.
#[allow(clippy::disallowed_methods)]
fn a_folder_shown_put_in_a_trash_elsewhere_is_shown_again_by_its_undo() {
    use skwir_core::op::{EntryRef, Plan, Trash};
    use std::os::unix::fs::MetadataExt;
    let tmp = home_tempdir();
    let sub = tmp.path().join("it's a subvolume");
    let made = std::process::Command::new("btrfs")
        .args(["subvolume", "create"])
        .arg(&sub)
        .output()
        .is_ok_and(|out| out.status.success());
    let trash = skwir_core::xdg::data_home().map(|data| data.join("Trash"));
    let elsewhere = |trash: &std::path::Path| {
        std::fs::create_dir_all(trash).is_ok()
            && std::fs::metadata(&sub).unwrap().dev() != std::fs::metadata(trash).unwrap().dev()
    };
    if !made || !trash.as_deref().is_some_and(elsewhere) {
        eprintln!("skipped: no btrfs subvolume beside the test's folder");
        return;
    }
    let dir = sub.join("it's trashed, été");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("f"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);

    let mut plan = Plan::new(skwir_core::words::Words::as_written("trash"));
    plan.push(Trash {
        entry: EntryRef::from_path(dir.clone()).unwrap(),
    });
    let done = app.executor.execute_blocking(&plan, app.lifetime());
    assert!(
        done.error.is_none() && done.applied == 1,
        "{:?}",
        done.error
    );
    wait(&app, pane, |l| {
        l.is_empty()
            && l.error()
                .is_some_and(|e| e.english() == "This folder was moved to the trash.")
    });
    let undone = app.executor.undo_blocking(app.lifetime()).unwrap();
    assert!(undone.error.is_none(), "{:?}", undone.error);
    assert!(dir.join("f").exists(), "brought back");
    wait(&app, pane, |l| {
        l.error().is_none() && l.find_by_name("f".as_ref()).is_some()
    });
    assert_eq!(location(&app, pane), Some(Location::from_path(&dir)));
    // An empty subvolume is removed as a folder by its owner.
    std::fs::remove_dir_all(&dir).unwrap();
    let _ = std::fs::remove_dir(&sub);
}

/// A folder above the shown one moved by a plan of Skwir's moves the shown
/// folder with it: shown where it went, on every system, the plan telling
/// it whatever a watch tells.
#[test]
fn a_folder_shown_moves_with_a_folder_above_it_moved_by_skwir() {
    use skwir_core::op::{EntryRef, Move, Plan};
    let tmp = home_tempdir();
    let above = tmp.path().join("it's above, été");
    let dir = above.join("shown");
    let into = tmp.path().join("over there");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir(&into).unwrap();
    std::fs::write(dir.join("f"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);

    let mut plan = Plan::new(skwir_core::words::Words::as_written("move"));
    plan.push(Move {
        entry: EntryRef::from_path(above.clone()).unwrap(),
        dest_dir: into.clone(),
        new_name: None,
    });
    // Windows refuses to move a folder while anything below it is open
    // (`renamed_above`): what Skwir holds there is let go of first, and
    // taken up again where it went (ADR-149, amended 2026-12-15).
    let done = app.executor.execute_blocking(&plan, app.lifetime());
    assert!(
        done.error.is_none() && done.applied == 1,
        "{:?}",
        done.error
    );
    let now = into.join("it's above, été").join("shown");
    wait_pane(&app, pane, |p| {
        p.location() == Some(&Location::from_path(&now))
    });
    std::fs::write(now.join("new"), b"2").unwrap();
    wait(&app, pane, |l| l.find_by_name("new".as_ref()).is_some());
}

/// A plan of Skwir's that makes a file in a folder has that folder's row
/// read again in the folder shown above it: no watch of the folder above
/// tells a change inside a folder it holds, and the row's time is what the
/// folder's cover is kept by (ADR-177, 5).
#[test]
fn a_folder_s_row_is_read_again_when_skwir_works_in_it() {
    use skwir_core::op::{Copy, EntryRef, Plan};
    let tmp = home_tempdir();
    let shown = tmp.path().join("it's shown, été");
    let inner = shown.join("inner folder");
    std::fs::create_dir_all(&inner).unwrap();
    let picture = tmp.path().join("a picture.png");
    std::fs::write(&picture, b"1").unwrap();
    // Its time well before the plan, so the plan's moves it visibly.
    let long_ago = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let mut open = std::fs::OpenOptions::new();
    open.read(true);
    // Windows opens a folder only for its backup semantics, and sets its
    // times only where it was opened to write its attributes.
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        /// `FILE_WRITE_ATTRIBUTES`, `FILE_FLAG_BACKUP_SEMANTICS`.
        const WRITE_ATTRIBUTES: u32 = 0x100;
        const BACKUP_SEMANTICS: u32 = 0x0200_0000;
        open.access_mode(WRITE_ATTRIBUTES)
            .custom_flags(BACKUP_SEMANTICS);
    }
    open.open(&inner)
        .unwrap()
        .set_times(
            std::fs::FileTimes::new()
                .set_accessed(long_ago)
                .set_modified(long_ago),
        )
        .unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &shown);
    let modified = |l: &skwir_core::Listing| {
        l.find_by_name("inner folder".as_ref()).and_then(|entry| {
            entry
                .metadata
                .value(skwir_core::entry::keys::MODIFIED)
                .and_then(skwir_core::Value::as_time)
        })
    };
    // Its row read, as a view asks for the rows it draws.
    let id = std::cell::Cell::new(None);
    wait(&app, pane, |l| {
        id.set(
            l.find_by_name("inner folder".as_ref())
                .map(|entry| entry.id),
        );
        id.get().is_some()
    });
    app.dispatch_args(
        "hydrate",
        skwir_core::app::HydrateArgs {
            ids: vec![id.get().unwrap()],
            pane: Some(pane),
            off_screen: false,
        },
    )
    .unwrap();
    wait(&app, pane, |l| modified(l).is_some());

    let mut plan = Plan::new(skwir_core::words::Words::as_written("copy"));
    plan.push(Copy {
        entry: EntryRef::from_path(picture.clone()).unwrap(),
        dest_dir: inner.clone(),
        new_name: None,
        preserve_attributes: false,
    });
    let done = app.executor.execute_blocking(&plan, app.lifetime());
    assert!(
        done.error.is_none() && done.applied == 1,
        "{:?}",
        done.error
    );
    let now = std::fs::metadata(&inner).unwrap().modified().unwrap();
    assert!(now > long_ago + Duration::from_secs(1));
    wait(&app, pane, |l| {
        modified(l).is_some_and(|time| time > long_ago + Duration::from_secs(1))
    });
}

/// The columns view (ADR-160) keeps the folders above the one shown
/// listed (`App::keep_locations`), each held, and Skwir renames the one in
/// the middle: Windows refuses that while anything below it is open, so
/// what Skwir holds there is let go of first, and taken up again where it
/// went (ADR-149, amended 2026-12-15; here on every system, as on
/// Windows). The rename goes through, and the pane shows the folder shown
/// where it went, watched there.
#[test]
fn the_columns_view_renames_a_folder_above_the_one_shown() {
    use skwir_core::op::{EntryRef, Plan, Rename};
    skwir_core::fs::let_go_before_steps();
    let tmp = home_tempdir();
    let top = tmp.path().join("top, été");
    let middle = top.join("it's in the middle");
    let dir = middle.join("shown");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("f"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    let columns = [Location::from_path(&top), Location::from_path(&middle)];
    app.keep_locations(pane, &columns);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !columns.iter().all(|column| {
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .kept(column)
            .is_some_and(skwir_core::Listing::is_complete)
    }) {
        assert!(Instant::now() < deadline, "the columns are listed");
        app.pump();
        std::thread::sleep(Duration::from_millis(5));
    }

    let mut plan = Plan::new(skwir_core::words::Words::as_written("rename"));
    plan.push(Rename {
        entry: EntryRef::from_path(middle.clone()).unwrap(),
        new_name: "renamed, été".into(),
    });
    let done = app.executor.execute_blocking(&plan, app.lifetime());
    assert!(
        done.error.is_none() && done.applied == 1,
        "{:?}",
        done.error
    );
    let now = top.join("renamed, été").join("shown");
    wait_pane(&app, pane, |p| {
        p.location() == Some(&Location::from_path(&now))
    });
    std::fs::write(now.join("new"), b"2").unwrap();
    wait(&app, pane, |l| l.find_by_name("new".as_ref()).is_some());
}

/// A folder shown that Skwir moves to another volume, copied there, then
/// deleted where it was, is shown where it went, as the folder made there:
/// a btrfs subvolume of the test's filesystem is another volume to a move.
/// Skipped where none can be made (another filesystem, no `btrfs`).
#[cfg(target_os = "linux")]
#[test]
// A subvolume is made by the system's tool, not a program Skwir starts.
#[allow(clippy::disallowed_methods)]
fn a_folder_shown_moved_to_another_volume_by_skwir_is_shown_where_it_went() {
    use skwir_core::op::{EntryRef, Move, Plan};
    use std::os::unix::fs::MetadataExt;
    let tmp = home_tempdir();
    let sub = tmp.path().join("it's a subvolume");
    let made = std::process::Command::new("btrfs")
        .args(["subvolume", "create"])
        .arg(&sub)
        .output()
        .is_ok_and(|out| out.status.success());
    let into = tmp.path().join("over there");
    std::fs::create_dir(&into).unwrap();
    if !made || std::fs::metadata(&sub).unwrap().dev() == std::fs::metadata(&into).unwrap().dev() {
        eprintln!("skipped: no btrfs subvolume beside the test's folder");
        return;
    }
    let dir = sub.join("it's shown, été");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("f"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);

    let mut plan = Plan::new(skwir_core::words::Words::as_written("move"));
    plan.push(Move {
        entry: EntryRef::from_path(dir.clone()).unwrap(),
        dest_dir: into.clone(),
        new_name: None,
    });
    let done = app.executor.execute_blocking(&plan, app.lifetime());
    assert!(
        done.error.is_none() && done.applied == 1,
        "{:?}",
        done.error
    );
    assert!(!dir.exists(), "copied, then deleted where it was");
    let now = into.join("it's shown, été");
    wait_pane(&app, pane, |p| {
        p.location() == Some(&Location::from_path(&now))
    });
    wait(&app, pane, |l| {
        l.error().is_none() && l.find_by_name("f".as_ref()).is_some()
    });
    // An empty subvolume is removed as a folder by its owner.
    let _ = std::fs::remove_dir(&sub);
}

/// Wait until `done` holds of the pane, pumping it.
fn wait_pane(
    app: &skwir_core::App,
    pane: skwir_core::workspace::PaneId,
    done: impl Fn(&skwir_core::workspace::Pane) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        app.pump();
        if done(app.workspace.read().pane(pane).unwrap()) {
            return;
        }
        assert!(Instant::now() < deadline, "the pane never got there");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A folder shown that moves is shown where it went: its address, the
/// folder commands work in (a paste, a new folder) and its step of the
/// history, while a new folder at its old name is another.
#[test]
fn a_folder_shown_that_moves_is_shown_where_it_went() {
    let tmp = home_tempdir();
    let dir = tmp.path().join("it's here");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("f"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    let f = entry_id(&app, pane, "f");

    let moved = tmp.path().join("it’s moved, été");
    std::fs::rename(&dir, &moved).unwrap();
    if skwir_core::system::under_wine("a held folder's path once it is renamed") {
        return;
    }
    std::fs::create_dir(&dir).unwrap();
    wait_pane(&app, pane, |p| {
        p.location() == Some(&Location::from_path(&moved))
    });
    assert_eq!(app.pane_dir(pane).unwrap(), moved);
    assert_eq!(app.work_dir(pane).unwrap(), moved);
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert_eq!(p.history[p.history_pos], Location::from_path(&moved));
        assert_eq!(p.path_of(f), Some(moved.join("f")));
    }
    // Shown again from the history, it is listed where it went.
    app.dispatch(&skwir_core::command::Invocation::new("up"))
        .unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    app.dispatch(&skwir_core::command::Invocation::new("back"))
        .unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(app.pane_dir(pane).unwrap(), moved);
    assert_eq!(listed(&app, pane, "f").id, f);
}

/// An entry that cannot be stat-ed (here a folder that lets its names be
/// read but not looked up) stays listed: only one gone leaves.
#[cfg(unix)]
#[test]
fn an_entry_that_cannot_be_stat_ed_stays_listed() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = home_tempdir();
    let dir = tmp.path().join("no lookups");
    std::fs::create_dir(&dir).unwrap();
    for name in ["it's a.txt", "b é.txt"] {
        std::fs::write(dir.join(name), b"x").unwrap();
    }
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    let ids: Vec<_> = {
        let ws = app.workspace.read();
        ws.pane(pane).unwrap().listing.ids().collect()
    };
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o444)).unwrap();
    // Root looks up anything: then there is nothing to test.
    if std::fs::symlink_metadata(dir.join("b é.txt")).is_ok() {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    app.dispatch(&skwir_core::command::Invocation::with_args(
        "hydrate",
        &serde_json::json!({ "ids": ids }),
    ))
    .unwrap();
    assert!(app.scheduler.wait_idle_here(Duration::from_secs(5)));
    app.pump();
    let listed = app.workspace.read().pane(pane).unwrap().listing.len();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(listed, 2, "rows that cannot be read stay");
}

/// `./` and `../` are the folder shown's, never the process's: a path
/// location is opened only absolute.
#[test]
fn a_relative_path_is_read_from_the_folder_shown() {
    use skwir_core::command::Invocation;
    let tmp = home_tempdir();
    let (here, there) = (
        tmp.path().join("a b/it's here"),
        tmp.path().join("a b/l'été"),
    );
    std::fs::create_dir_all(&here).unwrap();
    std::fs::create_dir_all(there.join("inner")).unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &here);
    for (typed, reached) in [
        ("../l'été", there.clone()),
        ("./inner/..", there.clone()),
        ("inner", there.join("inner")),
    ] {
        app.dispatch(&Invocation::with_args(
            "navigate",
            &serde_json::json!({ "location": typed }),
        ))
        .unwrap();
        assert_eq!(app.pane_dir(pane).unwrap(), reached, "{typed}");
    }
    assert!(
        app.open_location(&Location::from_path("relative/folder"))
            .is_err()
    );
}

/// A folder opened in place that is renamed is opened in place under
/// its new name: its files are where they are now, and it closes.
#[cfg(target_os = "linux")]
#[test]
fn a_folder_opened_in_place_that_is_renamed_stays_open_under_its_new_name() {
    use skwir_core::command::Invocation;
    let tmp = home_tempdir();
    let root = tmp.path().join("root");
    let photos = root.join("Photos");
    let inner = photos.join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(photos.join("it's a.jpg"), b"x").unwrap();
    std::fs::write(inner.join("deep.txt"), b"x").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &root);
    let expand = |id: skwir_core::EntryId, mode: &str| {
        app.dispatch(&Invocation::with_args(
            "expand",
            &serde_json::json!({ "ids": [id], "mode": mode }),
        ))
        .expect("expand");
    };
    let kept_id = |dir: &std::path::Path, name: &str| {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        p.kept(&Location::from_path(dir))
            .expect("opened")
            .find_by_name(name.as_ref())
            .expect("listed")
            .id
    };
    let complete = |dir: &std::path::Path| {
        let at = Location::from_path(dir);
        move |p: &skwir_core::workspace::Pane| {
            p.kept(&at).is_some_and(skwir_core::Listing::is_complete)
        }
    };
    expand(entry_id(&app, pane, "Photos"), "expand");
    wait_pane(&app, pane, complete(&photos));
    expand(kept_id(&photos, "inner"), "expand");
    wait_pane(&app, pane, complete(&inner));
    let (a, deep) = (kept_id(&photos, "it's a.jpg"), kept_id(&inner, "deep.txt"));

    let renamed = root.join("Photos 2024 – été");
    std::fs::rename(&photos, &renamed).unwrap();
    let (now, inner_now) = (
        Location::from_path(&renamed),
        Location::from_path(renamed.join("inner")),
    );
    wait_pane(&app, pane, |p| {
        p.is_expanded(&now)
            && p.listing
                .find_by_name("Photos 2024 – été".as_ref())
                .is_some()
    });
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert!(!p.is_expanded(&Location::from_path(&photos)));
        assert!(
            p.is_expanded(&inner_now),
            "what is open inside goes with it"
        );
        assert_eq!(p.path_of(a), Some(renamed.join("it's a.jpg")));
        assert_eq!(p.path_of(deep), Some(renamed.join("inner/deep.txt")));
        assert!(p.kept(&now).is_some() && p.kept(&inner_now).is_some());
    }
    // Closed by its new name, with what is open inside it.
    expand(entry_id(&app, pane, "Photos 2024 – été"), "collapse");
    wait_pane(&app, pane, |p| p.expanded().is_empty());
}

#[cfg(unix)]
#[test]
#[cfg_attr(target_os = "macos", ignore = "APFS refuses a name that is not UTF-8")]
fn folders_whose_names_are_not_utf8_can_be_reached() {
    use skwir_core::command::Invocation;
    use skwir_core::os_path::PathArg;
    use std::os::unix::ffi::OsStrExt;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join(std::ffi::OsStr::from_bytes(b"caf\xe9"));
    let inner = dir.join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    let navigate = Invocation::with_args(
        "navigate",
        &serde_json::json!({ "location": PathArg::from(inner.as_path()) }),
    );
    app.dispatch(&navigate).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    app.dispatch(&Invocation::new("up")).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(app.pane_dir(pane).unwrap(), dir);
    assert!(
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .listing
            .find_by_name("inner".as_ref())
            .is_some()
    );
}

/// The name of the entry the cursor of `pane` is on.
fn cursor_name(app: &skwir_core::app::App, pane: skwir_core::workspace::PaneId) -> Option<String> {
    let ws = app.workspace.read();
    let p = ws.pane(pane)?;
    let id = p.selection.cursor?;
    Some(p.entry(id)?.name.to_string_lossy().into_owned())
}

#[test]
fn up_selects_the_folder_left_and_navigate_the_entry_named() {
    use skwir_core::command::Invocation;
    use skwir_core::os_path::PathArg;
    let tmp = tempfile::tempdir().unwrap();
    // An apostrophe and a space, among others before and after it.
    for name in ["a folder", "l'été", "z folder"] {
        std::fs::create_dir_all(tmp.path().join(name).join("inner")).unwrap();
    }
    std::fs::write(tmp.path().join("l'été").join("note.txt"), "x").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    let deep = tmp.path().join("l'été").join("inner");
    navigate(&app, &deep);
    app.dispatch(&Invocation::new("up")).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(cursor_name(&app, pane).as_deref(), Some("inner"));
    app.dispatch(&Invocation::new("up")).unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(app.pane_dir(pane).unwrap(), tmp.path());
    assert_eq!(cursor_name(&app, pane).as_deref(), Some("l'été"));

    // Into a folder with one of its entries selected, as a click in the
    // column of the folder under the cursor goes.
    app.dispatch(&Invocation::with_args(
        "navigate",
        &serde_json::json!({
            "location": PathArg::from(tmp.path().join("l'été").as_path()),
            "select": "note.txt",
        }),
    ))
    .unwrap();
    assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
    assert_eq!(cursor_name(&app, pane).as_deref(), Some("note.txt"));
    let ws = app.workspace.read();
    let selected: Vec<_> = ws.pane(pane).unwrap().selection.iter().collect();
    assert_eq!(selected.len(), 1, "the entry named, alone");
}

/// Wherever a pane goes up to (a place of the trail, the sidebar's, several
/// levels at once), the way back down is selected there, as in every file
/// manager; quietly: a hidden folder left turns no hidden files on.
#[test]
fn a_folder_above_gone_to_has_the_way_back_down_selected() {
    use skwir_core::command::Invocation;
    use skwir_core::os_path::PathArg;
    let tmp = tempfile::tempdir().unwrap();
    let deep = tmp.path().join("l'été").join("in ner").join("deep");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::create_dir_all(tmp.path().join("a folder")).unwrap();
    std::fs::create_dir_all(tmp.path().join(".a hidden one").join("inside")).unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    let go = |to: &std::path::Path, select: Option<&str>| {
        let mut args = serde_json::json!({ "location": PathArg::from(to) });
        if let Some(name) = select {
            args["select"] = serde_json::json!(name);
        }
        app.dispatch(&Invocation::with_args("navigate", &args))
            .unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        cursor_name(&app, pane)
    };
    go(&deep, None);
    assert_eq!(
        go(&tmp.path().join("l'été"), None).as_deref(),
        Some("in ner"),
        "two levels up, the folder on the way"
    );
    go(&deep, None);
    assert_eq!(go(tmp.path(), None).as_deref(), Some("l'été"));
    assert_eq!(
        go(&tmp.path().join("a folder"), None),
        None,
        "a folder beside is no way down"
    );
    go(&deep, None);
    assert_eq!(
        go(tmp.path(), Some("a folder")).as_deref(),
        Some("a folder"),
        "an entry asked for wins"
    );

    let hidden = tmp.path().join(".a hidden one").join("inside");
    go(&hidden, None);
    assert_eq!(go(tmp.path(), None), None);
    let up = || {
        app.dispatch(&Invocation::new("up")).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        cursor_name(&app, pane)
    };
    go(&hidden, None);
    assert_eq!(up().as_deref(), Some("inside"), "Up goes up the same way");
    assert_eq!(up(), None);
    assert_eq!(app.pane_dir(pane).unwrap(), tmp.path());
    let ws = app.workspace.read();
    assert!(
        !ws.pane(pane).unwrap().sort.show_hidden,
        "hidden files stay hidden"
    );
}

#[test]
fn virtual_locations_hydrate_by_path_in_one_batch() {
    use skwir_core::location::OpenContext;
    let tmp = tempfile::tempdir().unwrap();
    let (a, b) = (tmp.path().join("a"), tmp.path().join("sub"));
    std::fs::write(&a, b"123").unwrap();
    std::fs::create_dir(&b).unwrap();
    let app = app(tmp.path());
    let ctx = OpenContext {
        scheduler: app.scheduler.clone(),
        cancel: app.lifetime().child(),
        batch_size: 64,
        waker: None,
        metadata: std::sync::Arc::clone(&app.metadata),
        fields: std::sync::Arc::clone(&app.fields),
        hints: std::sync::Arc::clone(&app.hints),
        names: std::sync::Arc::clone(&app.names),
        companions: std::sync::Arc::clone(&app.companions),
        hidden_shown: false,
        reads: skwir_core::location::Needs::Nothing,
        folders_only: false,
    };
    let (sink, rx) = ctx.channel();
    let id = |ino| skwir_core::EntryId {
        file: skwir_core::FileId::new(0, ino),
        at: 0,
    };
    let gone = skwir_core::fs::hydrate_paths(
        &[
            (id(1), a.clone()),
            (id(2), b.clone()),
            (id(3), tmp.path().join("missing")),
        ],
        &app.metadata,
        &sink,
        &ctx.cancel,
    );
    assert_eq!(gone, [id(3)]);
    let ListingEvent::Updated(found) = rx.try_recv().unwrap() else {
        panic!("expected one Updated first")
    };
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|e| e.metadata.is_hydrated()));
    assert!(found.iter().any(|e| e.id == id(2) && e.is_dir()));
    assert!(matches!(rx.try_recv().unwrap(), ListingEvent::Removed(ids) if ids == [id(3)]));
}

/// What is there and cannot be read (a folder that cannot be opened) is
/// answered too, `Unreadable`: the listing then holds it hydrated and
/// unread, so nothing waits for it, and a stat that succeeds later says
/// what it is.
#[cfg(unix)]
#[test]
fn what_cannot_be_read_is_answered_unreadable() {
    use skwir_core::location::{Listing, OpenContext};
    use skwir_core::{Entry, EntryKind};
    use std::os::unix::fs::PermissionsExt;
    let tmp = home_tempdir();
    let locked = tmp.path().join("it's locked");
    std::fs::create_dir(&locked).unwrap();
    let note = locked.join("a note.txt");
    std::fs::write(&note, b"read me").unwrap();
    let mode = |mode| {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    // Passed through, never read.
    mode(0o300);
    if std::fs::read_dir(&locked).is_ok() {
        // Whoever reads every folder (root) cannot be refused one.
        mode(0o700);
        return;
    }
    let app = app(tmp.path());
    let ctx = OpenContext {
        scheduler: app.scheduler.clone(),
        cancel: app.lifetime().child(),
        batch_size: 64,
        waker: None,
        metadata: std::sync::Arc::clone(&app.metadata),
        fields: std::sync::Arc::clone(&app.fields),
        hints: std::sync::Arc::clone(&app.hints),
        names: std::sync::Arc::clone(&app.names),
        companions: std::sync::Arc::clone(&app.companions),
        hidden_shown: false,
        reads: skwir_core::location::Needs::Nothing,
        folders_only: false,
    };
    let (sink, rx) = ctx.channel();
    let id = skwir_core::EntryId {
        file: skwir_core::FileId::new(0, 1),
        at: 0,
    };
    let mut listing = Listing::default();
    listing.apply(ListingEvent::Added(vec![Entry::new(
        id,
        "a note.txt",
        EntryKind::File,
    )]));
    let items = [(id, note.clone())];
    let gone = skwir_core::fs::hydrate_paths(&items, &app.metadata, &sink, &ctx.cancel);
    assert!(gone.is_empty());
    let answered = rx.try_recv().expect("answered");
    assert!(
        matches!(&answered, ListingEvent::Unreadable(ids) if ids == &[id]),
        "{answered:?}"
    );
    let before = listing.version();
    assert!(listing.apply(answered));
    let entry = listing.get(id).unwrap();
    assert!(entry.metadata.is_hydrated(), "nothing waits for it");
    assert!(entry.metadata.is_unread());
    assert!(
        listing
            .updated_since(before)
            .is_some_and(|mut ids| ids.any(|changed| changed == id)),
        "a filter tests it again"
    );
    // Readable again, a stat says what it is.
    mode(0o700);
    skwir_core::fs::hydrate_paths(&items, &app.metadata, &sink, &ctx.cancel);
    let stated = rx.try_recv().expect("stat-ed");
    assert!(matches!(&stated, ListingEvent::Updated(_)), "{stated:?}");
    listing.apply(stated);
    let entry = listing.get(id).unwrap();
    assert!(entry.metadata.is_hydrated() && !entry.metadata.is_unread());
}

/// A location the pane keeps beside the one it shows (a column of the
/// columns view) is adopted when the pane goes there: its listing, complete
/// and the same, rather than the folder listed again. The folder left
/// becomes kept when the view wants it, and goes when it does not.
#[test]
fn going_up_adopts_the_kept_listing_and_going_down_keeps_the_one_left() {
    let tmp = tempfile::tempdir().unwrap();
    let parent = tmp.path().join("parent");
    let child = parent.join("child");
    std::fs::create_dir_all(&child).unwrap();
    for i in 0..50 {
        std::fs::File::create(parent.join(format!("f{i:02}"))).unwrap();
    }
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &parent);
    let listed = app.workspace.read().pane(pane).unwrap().listing.id();

    // Down: the view keeps the folder left, as a column.
    navigate(&app, &child);
    let above = Location::from_path(&parent);
    app.keep_locations(pane, std::slice::from_ref(&above));
    {
        let ws = app.workspace.read();
        let kept = ws.pane(pane).unwrap().kept(&above).expect("kept");
        assert_eq!(kept.id(), listed, "the pane's own listing, not a new one");
        assert!(kept.is_complete());
    }

    // Up: adopted as it is.
    app.navigate(pane, &above).unwrap();
    {
        let ws = app.workspace.read();
        let shown = &ws.pane(pane).unwrap().listing;
        assert_eq!(shown.id(), listed);
        assert!(shown.is_complete());
        assert_eq!(shown.len(), 51);
    }

    // A view that keeps nothing lets the folder left go: going down again
    // lists it anew.
    app.keep_locations(pane, &[]);
    navigate(&app, &child);
    app.keep_locations(pane, &[]);
    app.navigate(pane, &above).unwrap();
    assert_ne!(
        app.workspace.read().pane(pane).unwrap().listing.id(),
        listed
    );
}

#[test]
fn a_filter_shows_only_names_holding_it_until_the_pane_shows_another_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("it's a folder");
    std::fs::create_dir(&dir).unwrap();
    for name in [
        "Report 2026.pdf",
        "it's a report.txt",
        "notes.md",
        "REPORTS",
    ] {
        std::fs::write(dir.join(name), b"example").unwrap();
    }
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    let shown = |app: &skwir_core::App| -> Vec<String> {
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        let mut names: Vec<String> = p
            .order()
            .iter()
            .map(|id| p.entry(*id).unwrap().name.to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    let filter = |text: Option<&str>| {
        app.dispatch(&skwir_core::command::Invocation::with_args(
            "filter",
            &serde_json::json!({ "text": text }),
        ))
        .unwrap();
    };
    select(&app, &["notes.md"]);
    filter(Some("rep"));
    // Case ignored for a filter in lower case; what is no longer shown is
    // no longer selected.
    assert_eq!(
        shown(&app),
        ["REPORTS", "Report 2026.pdf", "it's a report.txt"]
    );
    assert!(
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .selection
            .is_empty()
    );
    // Select all takes what is shown, nothing hidden by the filter.
    app.dispatch(&skwir_core::command::Invocation::new("select_all"))
        .unwrap();
    assert_eq!(app.workspace.read().pane(pane).unwrap().selection.len(), 3);
    // A capital asks for that case.
    filter(Some("Rep"));
    assert_eq!(shown(&app), ["Report 2026.pdf"]);
    filter(None);
    assert_eq!(shown(&app).len(), 4);
    // Another folder shows everything again.
    filter(Some("rep"));
    navigate(&app, tmp.path());
    let ws = app.workspace.read();
    assert_eq!(ws.pane(pane).unwrap().filter(), None);
}

#[cfg(unix)]
#[test]
fn a_link_is_listed_as_what_it_leads_to() {
    use skwir_core::entry::{EntryKind, Value, keys};
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("links");
    std::fs::create_dir_all(dir.join("real folder")).unwrap();
    std::fs::write(dir.join("a note's text.txt"), "hello, some words").unwrap();
    let link = |target: &str, name: &str| std::os::unix::fs::symlink(target, dir.join(name));
    link("real folder", "a folder link").unwrap();
    link("a note's text.txt", "a file link").unwrap();
    // A chain: the type is the last link's target's.
    link("a file link", "a link to a link").unwrap();
    link("nowhere", "a broken link").unwrap();
    let app = app(tmp.path());

    let open = app.open_location(&Location::from_path(&dir)).unwrap();
    let mut listing = skwir_core::Listing::default();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !listing.is_complete() {
        listing.apply(open.events().recv_deadline(deadline).expect("listing"));
    }
    let find = |listing: &skwir_core::Listing, name: &str| {
        listing
            .iter()
            .find(|e| e.name == name)
            .unwrap_or_else(|| panic!("{name} listed"))
            .clone()
    };
    let kind = |e: &skwir_core::Entry| e.target.as_ref().map(|target| target.kind);
    let folder = find(&listing, "a folder link");
    assert_eq!(
        folder.kind,
        EntryKind::Symlink,
        "the entry is the link itself"
    );
    assert_eq!(kind(&folder), Some(EntryKind::Directory));
    assert!(folder.is_dir() && !folder.is_broken_link());
    let file = find(&listing, "a file link");
    assert_eq!(kind(&file), Some(EntryKind::File));
    assert!(!file.is_dir());
    assert_eq!(file.type_name(), "a note's text.txt");
    // What is read to show it is the file itself, named by its own
    // identity: a reference to it resolves.
    let note = skwir_core::os_path::canonical(dir.join("a note's text.txt")).unwrap();
    let content = file.content(&dir.join("a file link")).unwrap();
    assert_eq!(content.path, note);
    assert_eq!(content.resolve().unwrap(), note);
    assert_eq!(
        find(&listing, "a link to a link").type_name(),
        "a note's text.txt"
    );
    let broken = find(&listing, "a broken link");
    assert!(broken.is_broken_link());
    assert_eq!(broken.type_name(), "a broken link");
    assert_eq!(broken.inode_type(), Some("inode/symlink"));
    assert_eq!(
        broken.content(&dir.join("a broken link")),
        None,
        "nothing is read at a missing target"
    );

    // Folders sort first, and a link to one with them, from the first
    // listing: rows off screen are never hydrated.
    let order: Vec<_> = listing
        .sorted(skwir_core::location::SortSpec::default())
        .iter()
        .map(|id| {
            listing
                .get(*id)
                .unwrap()
                .name
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        order[..2],
        ["a folder link".to_owned(), "real folder".to_owned()]
    );

    // A stat (hydration, a watcher) says the same, and what a link says of
    // size is what it leads to; a broken link says its own.
    let ids = [folder.id, file.id, broken.id];
    open.hydrate(&ids, Priority::Visible);
    while !ids
        .iter()
        .all(|id| listing.get(*id).unwrap().metadata.is_hydrated())
    {
        listing.apply(open.events().recv_deadline(deadline).expect("hydrated"));
    }
    let folder = listing.get(folder.id).unwrap();
    assert_eq!(folder.kind, EntryKind::Symlink);
    assert_eq!(kind(folder), Some(EntryKind::Directory));
    let size = |e: &skwir_core::Entry| e.metadata.value(keys::SIZE).and_then(Value::as_u64);
    let file = listing.get(file.id).unwrap();
    assert_eq!(size(file), Some(17), "the text's size, not the link's");
    assert_eq!(file.type_name(), "a note's text.txt");
    let broken = listing.get(broken.id).unwrap();
    assert_eq!(size(broken), Some("nowhere".len() as u64));
    assert!(broken.is_broken_link());
}

#[cfg(target_os = "linux")]
#[test]
fn a_pipe_or_a_socket_is_listed_as_what_it_is_and_never_read() {
    use skwir_core::entry::EntryKind;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("special");
    std::fs::create_dir_all(&dir).unwrap();
    // Named as pictures: the name says nothing of what they are.
    rustix::fs::mknodat(
        rustix::fs::CWD,
        dir.join("a pipe.png"),
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    let _socket = std::os::unix::net::UnixListener::bind(dir.join("a socket.jpg")).unwrap();
    std::os::unix::fs::symlink("a pipe.png", dir.join("a link to a pipe")).unwrap();
    let app = app(tmp.path());

    let open = app.open_location(&Location::from_path(&dir)).unwrap();
    let mut listing = skwir_core::Listing::default();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !listing.is_complete() {
        listing.apply(open.events().recv_deadline(deadline).expect("listing"));
    }
    let find = |name: &str| {
        listing
            .iter()
            .find(|e| e.name == name)
            .unwrap_or_else(|| panic!("{name} listed"))
            .clone()
    };
    let pipe = find("a pipe.png");
    assert_eq!(pipe.kind, EntryKind::Fifo);
    assert_eq!(pipe.inode_type(), Some("inode/fifo"));
    assert_eq!(pipe.content(&dir.join("a pipe.png")), None);
    let socket = find("a socket.jpg");
    assert_eq!(socket.kind, EntryKind::Socket);
    assert_eq!(socket.inode_type(), Some("inode/socket"));
    assert_eq!(socket.content(&dir.join("a socket.jpg")), None);
    // A link to a pipe is shown as one, and nothing is read through it.
    let link = find("a link to a pipe");
    assert_eq!(link.kind, EntryKind::Symlink);
    assert_eq!(link.opens(), EntryKind::Fifo);
    assert_eq!(link.inode_type(), Some("inode/fifo"));
    assert_eq!(link.content(&dir.join("a link to a pipe")), None);
    assert!(!link.is_dir() && !link.is_broken_link());

    // A device, as a stat reads it.
    let null = skwir_core::fs::stat_path(std::path::Path::new("/dev/null")).unwrap();
    assert_eq!(null.kind, EntryKind::CharDevice);
    assert_eq!(null.inode_type(), Some("inode/chardevice"));
    assert_eq!(null.content(std::path::Path::new("/dev/null")), None);
}

/// A folder's own attributes changing (its tags, its permissions) is a
/// change of the location, not of what it lists: the listing says so
/// (`itself_version`) and its entries stay as they are.
#[cfg(unix)]
#[test]
fn a_folder_whose_own_attributes_change_says_so() {
    let tmp = home_tempdir();
    let dir = tmp.path().join("Trip d'été");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("one"), b"1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    let before = app
        .workspace
        .read()
        .pane(pane)
        .unwrap()
        .listing
        .itself_version();
    skwir_core::fs::xattr::set(&dir, "user.xdg.tags", b"holiday").unwrap();
    wait(&app, pane, |l| l.itself_version() != before);
    let ws = app.workspace.read();
    let listing = &ws.pane(pane).unwrap().listing;
    assert_eq!(listing.len(), 1, "what it lists is unchanged");
}

/// A path read alone is read as a listing reads its entries: stat-ed,
/// then filled by the metadata providers, the root included.
#[test]
fn a_path_read_alone_is_filled_by_the_providers() {
    use skwir_core::entry::{Entry, Provenance, Value};
    use skwir_core::metadata::MetadataProvider;
    struct Probe;
    impl MetadataProvider for Probe {
        fn id(&self) -> &'static str {
            "probe"
        }
        fn fill(&self, dir: &std::path::Path, entries: &mut [Entry]) {
            for e in entries {
                let seen = dir.join(&e.name).exists();
                e.metadata
                    .set("probe.seen", Value::Bool(seen), Provenance::Filesystem);
            }
        }
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("it's a folder");
    std::fs::create_dir(&dir).unwrap();
    let app = app(tmp.path());
    app.metadata.register("probe", std::sync::Arc::new(Probe));
    for path in [dir.as_path(), std::path::Path::new("/")] {
        let entry = skwir_core::fs::hydrate_path(path, &app.metadata).unwrap();
        assert!(entry.is_dir() && entry.metadata.is_hydrated());
        assert_eq!(
            entry.metadata.value("probe.seen"),
            Some(&Value::Bool(true)),
            "{} filled at its own path",
            path.display()
        );
    }
    assert!(skwir_core::fs::hydrate_path(&dir.join("missing"), &app.metadata).is_none());
}

/// `._x` as the companion of `x`.
struct Aside;

impl skwir_core::companions::Companion for Aside {
    fn id(&self) -> &'static str {
        "aside"
    }
    fn of(&self, name: &std::ffi::OsStr) -> Vec<std::path::PathBuf> {
        let mut aside = std::ffi::OsString::from("._");
        aside.push(name);
        vec![aside.into()]
    }
    fn owner(&self, name: &std::ffi::OsStr) -> Option<std::ffi::OsString> {
        let s = name.to_str()?.strip_prefix("._")?;
        (!s.is_empty()).then(|| s.into())
    }
}

/// A companion keeps its file's notes (a Mac's `._` file): a change to it
/// is a change to the file's, and the file is read again.
#[test]
fn a_file_whose_companion_changes_is_read_again() {
    use skwir_core::entry::{Entry, Provenance, Value};
    use skwir_core::metadata::MetadataProvider;
    use std::sync::atomic::{AtomicU64, Ordering};
    /// Counts how many times it read each file.
    #[derive(Default)]
    struct Count(AtomicU64);
    impl MetadataProvider for Count {
        fn id(&self) -> &'static str {
            "count"
        }
        fn fill(&self, _: &std::path::Path, entries: &mut [Entry]) {
            for e in entries {
                let n = self.0.fetch_add(1, Ordering::Relaxed) + 1;
                e.metadata
                    .set("count.reads", Value::UInt(n), Provenance::Filesystem);
            }
        }
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("STICK");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("it's a.txt"), b"1").unwrap();
    std::fs::write(dir.join("._it's a.txt"), b"attributes").unwrap();
    let app = app(tmp.path());
    app.metadata
        .register("count", std::sync::Arc::new(Count::default()));
    app.companions.register("test", std::sync::Arc::new(Aside));
    let pane = active(&app);
    navigate(&app, &dir);
    let reads = |l: &skwir_core::Listing| {
        l.find_by_name("it's a.txt".as_ref())
            .and_then(|e| e.metadata.value("count.reads").cloned())
    };
    let hydrated = |l: &skwir_core::Listing| reads(l).is_some();
    let ids: Vec<_> = app
        .workspace
        .read()
        .pane(pane)
        .unwrap()
        .listing
        .ids()
        .collect();
    app.dispatch(&skwir_core::command::Invocation::with_args(
        "hydrate",
        &serde_json::json!({ "ids": ids, "pane": pane }),
    ))
    .unwrap();
    wait(&app, pane, hydrated);
    let before = reads(&app.workspace.read().pane(pane).unwrap().listing);
    std::fs::write(dir.join("._it's a.txt"), b"other attributes").unwrap();
    wait(&app, pane, |l| hydrated(l) && reads(l) != before);
}

/// A companion whose file is listed is hidden, even with hidden files,
/// until companions are asked for; one whose file is gone is a hidden file
/// as any other.
#[test]
fn companions_hide_beside_their_file_and_orphans_do_not() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("STICK");
    std::fs::create_dir(&dir).unwrap();
    for name in ["it's a.txt", "._it's a.txt", "._gone.txt", ".hidden"] {
        std::fs::write(dir.join(name), b"x").unwrap();
    }
    let app = app(tmp.path());
    app.companions.register("test", std::sync::Arc::new(Aside));
    let pane = active(&app);
    navigate(&app, &dir);
    wait(&app, pane, |l| l.len() == 4);
    let shown = |hidden: bool| {
        app.workspace
            .write()
            .pane_mut(pane)
            .unwrap()
            .sort
            .show_hidden = hidden;
        // An order asked anew is made on a worker, the one before shown
        // until it is back (ADR-121).
        wait(&app, pane, |l| !l.is_sorting());
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        let mut names: Vec<String> = p
            .order()
            .iter()
            .map(|id| p.entry(*id).unwrap().name_str().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(shown(false), ["it's a.txt"]);
    assert_eq!(shown(true), ["._gone.txt", ".hidden", "it's a.txt"]);
    app.companions.set_shown(true);
    assert_eq!(
        shown(true),
        ["._gone.txt", "._it's a.txt", ".hidden", "it's a.txt"]
    );
    app.companions.set_shown(false);
    // The file goes: its companion is an orphan, shown as a hidden file.
    std::fs::remove_file(dir.join("it's a.txt")).unwrap();
    wait(&app, pane, |l| l.len() == 3);
    assert_eq!(shown(true), ["._gone.txt", "._it's a.txt", ".hidden"]);
}

/// A folder of companions for its whole folder, as `TagSpaces`' `.ts`.
struct Marks;

impl skwir_core::companions::Companion for Marks {
    fn id(&self) -> &'static str {
        "marks"
    }
    fn of(&self, name: &std::ffi::OsStr) -> Vec<std::path::PathBuf> {
        vec![std::path::Path::new(".marks").join(name)]
    }
    fn owner(&self, _name: &std::ffi::OsStr) -> Option<std::ffi::OsString> {
        None
    }
    fn is_folder(&self, name: &std::ffi::OsStr) -> bool {
        name == ".marks"
    }
}

/// A folder holding only what keeps others' notes (`.ts`) says why it
/// shows nothing: hidden files alone do not show it, a file a dot hides
/// beside it does, and the command that shows hidden and companion files
/// shows it, turning companions on in the settings.
#[test]
fn what_hides_a_folders_entries_is_said() {
    use skwir_core::location::Unshown;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("it's noted");
    std::fs::create_dir_all(dir.join(".marks")).unwrap();
    std::fs::write(dir.join(".marks").join("gone.json"), b"{}").unwrap();
    let app = app(tmp.path());
    app.companions.register("test", std::sync::Arc::new(Marks));
    app.companions.register("test", std::sync::Arc::new(Aside));
    let pane = active(&app);
    navigate(&app, &dir);
    wait(&app, pane, |l| l.len() == 1);
    let unshown = |hidden: bool| {
        app.workspace
            .write()
            .pane_mut(pane)
            .unwrap()
            .sort
            .show_hidden = hidden;
        wait(&app, pane, |l| !l.is_sorting());
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        (p.order().len(), p.listing.unshown(p.sort))
    };
    assert_eq!(unshown(false), (0, Unshown::Companions));
    assert_eq!(unshown(true), (0, Unshown::Companions));
    // An orphan companion is a hidden file as any other.
    std::fs::write(dir.join("._gone.txt"), b"x").unwrap();
    wait(&app, pane, |l| l.len() == 2);
    assert_eq!(unshown(false), (0, Unshown::Hidden));
    assert_eq!(unshown(true), (1, Unshown::Companions));

    unshown(false);
    app.dispatch(&skwir_core::command::Invocation::with_args(
        "show_companions",
        &serde_json::json!({ "pane": pane }),
    ))
    .unwrap();
    wait_pane(&app, pane, |p| p.order().len() == 2);
    let ws = app.workspace.read();
    let p = ws.pane(pane).unwrap();
    assert!(p.sort.show_hidden);
    assert!(app.companions.shown());
    assert_eq!(app.settings.get(skwir_core::companions::SHOW), Some(true));
    assert_eq!(p.listing.unshown(p.sort), Unshown::Nothing);
}

/// Folders first is the user's setting, in every pane: turned off from
/// the settings' command, the pane shown sorts its folders with its files
/// (on a worker, the order before shown until then), and a pane made
/// afterwards, a split's or a new tab's, sorts so too.
#[test]
fn folders_first_turned_off_sorts_every_pane_with_the_files() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("mixed");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("a file's.txt"), b"x").unwrap();
    std::fs::create_dir(dir.join("b folder")).unwrap();
    std::fs::write(dir.join("c ünï.txt"), b"x").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    let names = |p: &skwir_core::workspace::Pane| -> Vec<String> {
        p.order()
            .iter()
            .map(|id| p.entry(*id).unwrap().name_str().into_owned())
            .collect()
    };
    wait_pane(&app, pane, |p| {
        names(p) == ["b folder", "a file's.txt", "c ünï.txt"]
    });
    app.dispatch(&skwir_core::command::Invocation::with_args(
        "settings.apply",
        &serde_json::json!({
            "changes": { skwir_core::location::FOLDERS_FIRST: "false" }
        }),
    ))
    .expect("settings.apply");
    // The setting is saved and applied on a worker.
    wait_pane(&app, pane, |p| {
        !p.sort.folders_first && names(p) == ["a file's.txt", "b folder", "c ünï.txt"]
    });
    let split = app.workspace.write().add_pane();
    let (_, tab) = app.workspace.write().add_tab(0);
    let ws = app.workspace.read();
    assert!(!ws.folders_first());
    for made in [split, tab] {
        assert!(!ws.pane(made).unwrap().sort.folders_first, "{made:?}");
    }
}

/// What Windows marks hidden is left out with the dot-files, from the
/// listing on, and shown with them.
#[cfg(windows)]
#[test]
fn a_file_windows_hides_is_hidden() {
    use std::os::windows::fs::OpenOptionsExt;
    /// `FILE_ATTRIBUTE_HIDDEN`.
    const HIDDEN: u32 = 2;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("it's a folder");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("shown.txt"), b"x").unwrap();
    std::fs::write(dir.join(".dotted"), b"x").unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .attributes(HIDDEN)
        .open(dir.join("desktop.ini"))
        .unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    wait(&app, pane, |l| l.len() == 3);
    let shown = |hidden: bool| {
        app.workspace
            .write()
            .pane_mut(pane)
            .unwrap()
            .sort
            .show_hidden = hidden;
        // An order asked anew is made on a worker, the one before shown
        // until it is back (ADR-121).
        wait(&app, pane, |l| !l.is_sorting());
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        let mut names: Vec<String> = p
            .order()
            .iter()
            .map(|id| p.entry(*id).unwrap().name_str().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(shown(false), ["shown.txt"]);
    assert_eq!(shown(true), [".dotted", "desktop.ini", "shown.txt"]);
}

/// A folder deleted while shown says it is not there, the way out its
/// parent, and its listing lets go of the directory that went: made
/// again, a refresh lists the new one, never the one deleted (ADR-149).
#[cfg(target_os = "linux")]
#[test]
fn a_folder_deleted_while_shown_is_listed_anew_once_made_again() {
    let tmp = home_tempdir();
    let dir = tmp.path().join("it's deleted, été");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("old.txt"), "1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &dir);
    std::fs::remove_dir_all(&dir).unwrap();
    wait_pane(&app, pane, |p| {
        p.listing.failure() == Some(skwir_core::Failure::Missing) && p.listing.is_empty()
    });
    assert!(
        skwir_core::fs::wait_let_go(&dir, Duration::from_secs(20)),
        "the folder deleted is let go of"
    );
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("new.txt"), "2").unwrap();
    app.dispatch(&skwir_core::command::Invocation::new("refresh"))
        .unwrap();
    wait_pane(&app, pane, |p| {
        p.listing.failure().is_none() && p.listing.find_by_name("new.txt".as_ref()).is_some()
    });
    let ws = app.workspace.read();
    let listing = &ws.pane(pane).unwrap().listing;
    assert!(listing.find_by_name("old.txt".as_ref()).is_none());
}

/// A folder left whose listing failed meanwhile (deleted, its volume let
/// go of) is never shown again as it was: going back to it opens it anew,
/// what is at its path now (ADR-149).
#[cfg(target_os = "linux")]
#[test]
fn a_folder_left_that_was_lost_is_opened_anew_going_back() {
    let tmp = home_tempdir();
    let first = tmp.path().join("it's first");
    let second = tmp.path().join("second");
    std::fs::create_dir(&first).unwrap();
    std::fs::create_dir(&second).unwrap();
    std::fs::write(first.join("old.txt"), "1").unwrap();
    let app = app(tmp.path());
    let pane = active(&app);
    navigate(&app, &first);
    navigate(&app, &second);
    // Kept as the folder left (no window lets it go), it is lost: its
    // listing lets go of the folder once it said so.
    std::fs::remove_dir_all(&first).unwrap();
    assert!(skwir_core::fs::wait_let_go(&first, Duration::from_secs(10)));
    std::fs::create_dir(&first).unwrap();
    std::fs::write(first.join("new.txt"), "2").unwrap();
    app.dispatch(&skwir_core::command::Invocation::new("back"))
        .unwrap();
    wait_pane(&app, pane, |p| {
        p.listing.failure().is_none() && p.listing.find_by_name("new.txt".as_ref()).is_some()
    });
}

/// A folder opened again from its path (a mount made over it, ADR-149)
/// shows what its path leads to now: here a link turned to another
/// folder. What it listed before goes as the new is listed.
#[cfg(unix)]
#[test]
fn a_folder_opened_again_shows_what_its_path_leads_to_now() {
    let tmp = home_tempdir();
    let (first, second) = (tmp.path().join("first"), tmp.path().join("second"));
    std::fs::create_dir(&first).unwrap();
    std::fs::create_dir(&second).unwrap();
    std::fs::write(first.join("it's one.txt"), "1").unwrap();
    std::fs::write(second.join("two.txt"), "2").unwrap();
    let link = tmp.path().join("it leads, été");
    std::os::unix::fs::symlink(&first, &link).unwrap();
    let app = app(tmp.path());
    let open = app.open_location(&Location::from_path(&link)).unwrap();
    let events = open.events();
    let until_complete = |names: &mut Vec<String>, gone: &mut usize| {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match events.recv_timeout(left).expect("listed") {
                ListingEvent::Added(entries) => names.extend(
                    entries
                        .iter()
                        .map(|e| e.name.to_string_lossy().into_owned()),
                ),
                ListingEvent::Removed(ids) => *gone += ids.len(),
                ListingEvent::Complete => return,
                _ => {}
            }
        }
    };
    let (mut names, mut gone) = (Vec::new(), 0);
    until_complete(&mut names, &mut gone);
    assert_eq!(names, ["it's one.txt"]);
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&second, &link).unwrap();
    open.reopen();
    let (mut names, mut gone) = (Vec::new(), 0);
    until_complete(&mut names, &mut gone);
    assert_eq!(
        (names.as_slice(), gone),
        (["two.txt".to_owned()].as_slice(), 1)
    );
    // What it holds is the folder its link leads to now: a volume let go
    // of there reaches it, never one the link led to before.
    assert_eq!(open.holds(), Some(std::fs::canonicalize(&second).unwrap()));
    open.close();
}

/// A folder shown is held open until its listing lets go of it, a moment
/// after it is closed, on a worker: what unmounts a remote waits for that
/// (`fs::wait_let_go`), as the system refuses to unmount a folder held.
#[test]
fn a_folder_closed_is_let_go_of_and_said_so() {
    let tmp = home_tempdir();
    let shown = tmp.path().join("it's shown");
    std::fs::create_dir(&shown).unwrap();
    std::fs::write(shown.join("a.txt"), "a").unwrap();
    let app = app(tmp.path());
    let open = app.open_location(&Location::from_path(&shown)).unwrap();
    let events = open.events();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if let ListingEvent::Complete = events.recv_timeout(left).expect("listed") {
            break;
        }
    }
    assert!(
        !skwir_core::fs::wait_let_go(tmp.path(), Duration::ZERO),
        "held"
    );
    open.close();
    assert!(skwir_core::fs::wait_let_go(
        tmp.path(),
        Duration::from_secs(20)
    ));
}

/// A file another program writes is marked so as it is told (ADR-135,
/// `keys::WRITING`), a stat of it meanwhile (a row hydrated) marks it too,
/// and once it is closed it is marked no more.
#[cfg(target_os = "linux")]
#[test]
fn a_file_written_keeps_its_mark_until_it_is_closed() {
    use skwir_core::entry::{Value, keys};
    use std::io::Write as _;
    let tmp = home_tempdir();
    let dir = tmp.path().join("l'été");
    std::fs::create_dir(&dir).unwrap();
    let app = app(tmp.path());
    let open = app.open_location(&Location::from_path(&dir)).unwrap();
    let mut listing = skwir_core::Listing::default();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !listing.is_complete() {
        listing.apply(open.events().recv_deadline(deadline).expect("complete"));
    }
    let writing = |listing: &skwir_core::Listing| {
        listing
            .iter()
            .find(|e| e.name == "it's coming.part")
            .map(|e| e.metadata.value(keys::WRITING) == Some(&Value::Bool(true)))
    };
    // Applies what comes until `done` holds of the listing.
    let until = |listing: &mut skwir_core::Listing, done: &dyn Fn(&skwir_core::Listing) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done(listing) {
            listing.apply(open.events().recv_deadline(deadline).expect("told"));
        }
    };
    let mut file = std::fs::File::create(dir.join("it's coming.part")).unwrap();
    file.write_all(b"the first part").unwrap();
    until(&mut listing, &|l| writing(l) == Some(true));
    // Its row hydrated while it is written: still marked.
    let id = listing
        .iter()
        .find(|e| e.name == "it's coming.part")
        .map(|e| e.id)
        .unwrap();
    open.hydrate(&[id], Priority::Visible);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let ev = open.events().recv_deadline(deadline).expect("hydrated");
        let stated =
            matches!(&ev, ListingEvent::Updated(batch) if batch.iter().any(|e| e.id == id));
        listing.apply(ev);
        if stated {
            break;
        }
    }
    assert_eq!(writing(&listing), Some(true), "a stat says it is written");
    drop(file);
    until(&mut listing, &|l| writing(l) == Some(false));
}
