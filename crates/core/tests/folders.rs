//! The Folders pane (ADR-154): a pane of the window outside its tabs,
//! showing the window's roots, listing folders alone, walking down to the
//! folder the files show, and opening again what it had open.

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::*;
use skwir_core::command::Invocation;
use skwir_core::registry::Place;
use skwir_core::roots::Unfolded;
use skwir_core::words::Words;
use skwir_core::workspace::{Pane, PaneId, Under, WindowId};
use skwir_core::{App, Listing, Location};

/// `rel`, written with `/`, below `base`, a name at a time: the path the
/// app lists on every system (on Windows a `/` kept inside one `join`
/// would name no folder the pane keeps).
fn under(base: &Path, rel: &str) -> std::path::PathBuf {
    rel.split('/')
        .fold(base.to_path_buf(), |path, name| path.join(name))
}

fn wait(app: &App, pane: PaneId, what: &str, done: impl Fn(&Pane) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.pump();
        if done(app.workspace.read().pane(pane).expect("pane")) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {what}: {:?}",
            drawn(app, pane)
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The names in the order the pane shows them, indented by depth.
fn drawn(app: &App, pane: PaneId) -> Vec<String> {
    drawn_in(app.workspace.read().pane(pane).expect("pane"))
}

/// [`drawn`], of the pane `p`.
fn drawn_in(p: &Pane) -> Vec<String> {
    p.order()
        .iter()
        .map(|id| {
            let e = p.entry(*id).expect("every id in the order is an entry");
            format!("{}{}", "  ".repeat(p.depth(*id)), e.name_str())
        })
        .collect()
}

/// `root` offered as a root place, keyed `disk`, named "Disk".
fn offer_root(app: &App, root: &Path) {
    offer(app, "disk", "Disk", root);
}

/// `root` offered as a root place, keyed `key`, named `name`.
fn offer(app: &App, key: &str, name: &str, root: &Path) {
    let place = Place {
        key: Some(key.to_owned()),
        root: true,
        ..Place::new(
            "devices",
            Words::name_alone(name.to_owned()),
            "drive-harddisk",
            Location::from_path(root),
        )
    };
    assert!(app.registry.places.add("core", place));
}

/// A tree of folders and files under `root`.
fn tree(root: &Path) {
    std::fs::create_dir_all(under(root, "a/x")).unwrap();
    std::fs::create_dir_all(root.join("b")).unwrap();
    std::fs::write(root.join("file.txt"), b"f").unwrap();
    std::fs::write(under(root, "a/inside.txt"), b"i").unwrap();
}

/// Folders kept from the last start under the root of `key`, that root
/// not open.
fn waiting(key: &str, folders: Vec<std::path::PathBuf>) -> Unfolded {
    Unfolded {
        folders: folders.into_iter().map(|f| (f, key.to_owned())).collect(),
        roots: Vec::new(),
    }
}

/// The Folders pane of the active window, shown, its roots listed.
fn folders(app: &App) -> (WindowId, PaneId) {
    let window = app.workspace.read().active_window_id();
    let pane = app.show_folders(window, true).expect("shown");
    wait(app, pane, "the roots", |p| {
        p.listing.is_complete() && !p.listing.is_empty()
    });
    (window, pane)
}

#[test]
fn the_folders_pane_is_the_windows_and_no_tabs() {
    let dir = home_tempdir();
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    let ws = app.workspace.read();
    assert_eq!(
        ws.window_of(pane),
        Some(window),
        "its window answers for it"
    );
    assert_eq!(ws.tab_of(pane), None, "it is in no tab");
    assert_ne!(
        ws.active_id(),
        pane,
        "commands naming no pane never reach it"
    );
    assert!(ws.pane(pane).is_some_and(Pane::is_folders));
    drop(ws);
    // It shows its roots and nothing else.
    let went = app.dispatch(&Invocation::with_args(
        "navigate",
        &serde_json::json!({ "location": dir.path().to_string_lossy(), "pane": pane }),
    ));
    assert!(went.is_err());
    assert_eq!(
        app.workspace
            .read()
            .pane(pane)
            .and_then(|p| p.location().cloned()),
        Some(skwir_core::roots::location(window))
    );
}

#[test]
fn it_shows_the_roots_and_folders_alone_down_to_the_folder_shown() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    assert_eq!(drawn(&app, pane), ["Disk"]);
    app.reveal_in_folders(window, Some(&under(dir.path(), "a/x")), Under::Any);
    wait(&app, pane, "the walk to a/x", |p| {
        p.selection
            .cursor
            .and_then(|id| p.entry(id))
            .is_some_and(|e| e.name_str() == "x")
    });
    assert_eq!(
        drawn(&app, pane),
        ["Disk", "  a", "    x", "  b"],
        "no file"
    );
    let ws = app.workspace.read();
    let p = ws.pane(pane).expect("pane");
    let root = p
        .kept(&Location::from_path(dir.path()))
        .expect("the root opened");
    assert!(
        root.find_by_name("file.txt".as_ref()).is_none(),
        "a folders-only listing holds no file at all"
    );
}

#[test]
fn a_file_made_later_is_not_listed_a_folder_is() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    // The folders above the one shown are opened, not that one.
    app.reveal_in_folders(window, Some(&under(dir.path(), "a/x")), Under::Any);
    wait(&app, pane, "a opened", |p| {
        p.kept(&Location::from_path(dir.path().join("a")))
            .is_some_and(Listing::is_complete)
    });
    std::fs::write(under(dir.path(), "a/later.txt"), b"l").unwrap();
    std::fs::create_dir(under(dir.path(), "a/later")).unwrap();
    wait(&app, pane, "the folder made later", |p| {
        p.kept(&Location::from_path(dir.path().join("a")))
            .is_some_and(|l| l.find_by_name("later".as_ref()).is_some())
    });
    let ws = app.workspace.read();
    let a = ws
        .pane(pane)
        .and_then(|p| p.kept(&Location::from_path(dir.path().join("a"))))
        .expect("a");
    assert!(a.find_by_name("later.txt".as_ref()).is_none());
}

#[test]
fn a_root_hidden_comes_back_while_it_holds_the_folder_shown() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    app.dispatch(&Invocation::with_args(
        "folders.choose",
        &serde_json::json!({ "key": "disk", "shown": false }),
    ))
    .expect("choose");
    wait(&app, pane, "the root hidden", |p| p.listing.is_empty());
    // The folder shown is in no root chosen: the one holding it is added.
    app.reveal_in_folders(window, Some(&dir.path().join("b")), Under::Any);
    wait(&app, pane, "the root added", |p| !p.listing.is_empty());
    assert_eq!(
        app.workspace
            .read()
            .window(window)
            .and_then(|w| w.folders_choice().added.clone()),
        Some("disk".to_owned())
    );
    // Shown elsewhere (no folder), it goes again.
    app.reveal_in_folders(window, None, Under::Any);
    wait(&app, pane, "the root gone again", |p| p.listing.is_empty());
}

/// A folder kept under a root that shows and no longer holds it (its
/// place's folder changed) is forgotten: no opening under that root would
/// release it, and it would be remembered for good (ADR-155, 8).
#[test]
fn a_folder_its_root_no_longer_holds_is_forgotten() {
    let dir = home_tempdir();
    tree(dir.path());
    let elsewhere = home_tempdir();
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, _) = folders(&app);
    app.restore_folders(
        window,
        waiting(
            "disk",
            vec![elsewhere.path().join("x"), dir.path().join("a")],
        ),
        None,
        None,
        false,
    );
    app.pump();
    assert_eq!(
        app.folders_open(window).folders,
        [(dir.path().join("a"), "disk".to_owned())],
        "what Disk holds waits, the rest is forgotten"
    );
}

#[test]
fn what_waits_opens_once_the_folder_above_is_opened() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    // Neither Home's mount nor the folder shown's: it waits.
    app.restore_folders(
        window,
        waiting("disk", vec![dir.path().join("a")]),
        None,
        None,
        false,
    );
    app.pump();
    assert_eq!(drawn(&app, pane), ["Disk"], "nothing opened at once");
    assert_eq!(
        app.folders_open(window).folders,
        [(dir.path().join("a"), "disk".to_owned())],
        "remembered still, under its root"
    );
    let row = {
        let ws = app.workspace.read();
        ws.pane(pane)
            .and_then(|p| p.listing.ids().next())
            .expect("the root")
    };
    app.dispatch(&Invocation::with_args(
        "expand",
        &serde_json::json!({ "ids": [row], "pane": pane }),
    ))
    .expect("expand");
    wait(&app, pane, "a opened as it was left", |p| {
        p.is_expanded(&Location::from_path(dir.path().join("a")))
            && p.kept(&Location::from_path(dir.path().join("a")))
                .is_some_and(Listing::is_complete)
    });
    assert_eq!(drawn(&app, pane), ["Disk", "  a", "    x", "  b"]);
}

#[test]
fn what_is_on_the_mounts_read_anyway_opens_at_once() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    // Disk open, and a in it.
    app.restore_folders(
        window,
        Unfolded {
            folders: vec![
                (dir.path().to_path_buf(), "disk".to_owned()),
                (dir.path().join("a"), "disk".to_owned()),
            ],
            roots: vec!["disk".to_owned()],
        },
        Some(dir.path()),
        None,
        false,
    );
    wait(&app, pane, "a opened", |p| {
        p.kept(&Location::from_path(dir.path().join("a")))
            .is_some_and(Listing::is_complete)
    });
    assert_eq!(drawn(&app, pane), ["Disk", "  a", "    x", "  b"]);
}

#[test]
fn a_root_hidden_from_its_own_menu() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    let row = skwir_core::roots::row_id("disk");
    app.dispatch(&Invocation::with_args(
        "select",
        &serde_json::json!({ "ids": [row], "pane": pane }),
    ))
    .expect("select");
    app.dispatch(&Invocation::with_args(
        "folders.hide",
        &serde_json::json!({ "pane": pane }),
    ))
    .expect("hide");
    wait(&app, pane, "the root hidden", |p| p.listing.is_empty());
    assert_eq!(
        app.workspace.read().window(window).and_then(|w| w
            .folders_choice()
            .shown
            .get("disk")
            .copied()),
        Some(false)
    );
}

/// What the Folders pane is asked to make or paste goes in the folder under
/// its cursor (ADR-154, 7), and that alone: it shows its roots, which are
/// no folder (`pane_dir`, what a command that lists or edits the folder
/// shown reads, has none), and the folder holding its selection is the one
/// above (`work_dir`, where a command on the selection runs).
#[test]
fn what_is_made_from_the_tree_goes_in_the_folder_under_its_cursor() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    app.reveal_in_folders(window, Some(&dir.path().join("a")), Under::Any);
    wait(&app, pane, "the walk to a", |p| {
        p.selection
            .cursor
            .and_then(|id| p.entry(id))
            .is_some_and(|e| e.name_str() == "a")
    });
    let a = dir.path().join("a");
    assert_eq!(app.works_in(pane).expect("a folder"), a);
    assert!(app.pane_dir(pane).is_err(), "the tree shows no folder");
    assert_eq!(
        app.work_dir(pane).expect("a folder"),
        dir.path(),
        "the selection's own folder"
    );

    let made = plan(
        &app,
        "mkdir",
        serde_json::json!({ "name": "l'été 2", "pane": pane }),
    );
    apply(&app, &made);
    assert!(a.join("l'été 2").is_dir(), "made under the cursor");
    // Its root's row leads to the root's folder.
    let row = skwir_core::roots::row_id("disk");
    app.dispatch(&Invocation::with_args(
        "select",
        &serde_json::json!({ "ids": [row], "pane": pane }),
    ))
    .expect("select");
    assert_eq!(app.works_in(pane).expect("the root"), dir.path());
}

/// A folder under two roots (Home under `/`) is open once in the tree,
/// where it was opened last (ADR-154, 6): opened under the other root, it
/// moves there with what is open inside it, listed once, and the row it
/// left folds; closing that row leaves it open. A walk to a folder inside
/// lands under the deepest root holding it, moving it there.
#[test]
fn a_folder_under_two_roots_opens_where_it_is_opened() {
    let dir = home_tempdir();
    tree(dir.path());
    std::fs::create_dir_all(under(dir.path(), "a/x/deep")).unwrap();
    let app = app(dir.path());
    offer_root(&app, dir.path());
    offer(&app, "inner", "Inner", &dir.path().join("a"));
    let (window, pane) = folders(&app);
    assert_eq!(drawn(&app, pane), ["Disk", "Inner"]);
    let a = Location::from_path(dir.path().join("a"));
    let expand = |id: skwir_core::EntryId, mode: &str| {
        app.dispatch(&Invocation::with_args(
            "expand",
            &serde_json::json!({ "ids": [id], "mode": mode, "pane": pane }),
        ))
        .expect("expand");
    };
    // The row of `name` in the listing of `folder`, once listed.
    let row = |folder: &Path, name: &str| {
        let at = Location::from_path(folder);
        wait(&app, pane, name, |p| {
            p.kept(&at)
                .is_some_and(|l| l.find_by_name(name.as_ref()).is_some())
        });
        let ws = app.workspace.read();
        let p = ws.pane(pane).expect("pane");
        p.kept(&at)
            .and_then(|l| l.find_by_name(name.as_ref()))
            .map(|e| e.id)
            .expect("listed")
    };
    // Disk, then `a` under it, then `x` inside `a`.
    expand(skwir_core::roots::row_id("disk"), "toggle");
    let a_under_disk = row(dir.path(), "a");
    expand(a_under_disk, "toggle");
    expand(row(&dir.path().join("a"), "x"), "toggle");
    row(&under(dir.path(), "a/x"), "deep");
    let under_disk = ["Disk", "  a", "    x", "      deep", "  b", "Inner"];
    assert_eq!(drawn(&app, pane), under_disk);
    let under_inner = ["Disk", "  a", "  b", "Inner", "  x", "    deep"];
    let once = |p: &Pane| p.expanded().iter().filter(|o| o.location == a).count() == 1;

    expand(skwir_core::roots::row_id("inner"), "toggle");
    assert_eq!(
        drawn(&app, pane),
        under_inner,
        "moved under Inner with what is open inside it"
    );
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).expect("pane");
        assert!(once(p), "open once");
        assert!(!p.is_open_at(a_under_disk), "the row it left folds");
        assert!(
            p.kept(&a).is_some_and(Listing::is_complete),
            "listed once, as it was"
        );
    }
    expand(a_under_disk, "collapse");
    assert_eq!(
        drawn(&app, pane),
        under_inner,
        "the row it left closes nothing"
    );

    expand(a_under_disk, "toggle");
    assert_eq!(drawn(&app, pane), under_disk, "moved back");
    assert!(once(app.workspace.read().pane(pane).expect("pane")));

    app.reveal_in_folders(window, Some(&under(dir.path(), "a/x/deep")), Under::Any);
    wait(&app, pane, "the walk to deep", |p| {
        p.selection.cursor.is_some_and(|id| {
            p.entry(id).is_some_and(|e| e.name_str() == "deep") && p.depth(id) == 2
        })
    });
    assert_eq!(
        drawn(&app, pane),
        under_inner,
        "the walk took the deepest root"
    );
}

/// A folder left open that waits for the one above it reopens under the
/// copy the user opened, even where a deeper root holds it too (ADR-154,
/// 6 and 10): the walk the opening releases goes through what is open
/// where it is, and never moves the row just opened to another root.
#[test]
fn what_an_opening_releases_reopens_under_the_copy_opened() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_root(&app, dir.path());
    offer(&app, "inner", "Inner", &dir.path().join("a"));
    let (window, pane) = folders(&app);
    let expand = |id: skwir_core::EntryId| {
        app.dispatch(&Invocation::with_args(
            "expand",
            &serde_json::json!({ "ids": [id], "mode": "toggle", "pane": pane }),
        ))
        .expect("expand");
    };
    expand(skwir_core::roots::row_id("disk"));
    let disk = Location::from_path(dir.path());
    wait(&app, pane, "Disk listed", |p| {
        p.kept(&disk)
            .is_some_and(|l| l.find_by_name("a".as_ref()).is_some())
    });
    // Left open last time, on no mount a start reads: it waits for the
    // folder above it.
    let x = under(dir.path(), "a/x");
    app.restore_folders(window, waiting("disk", vec![x.clone()]), None, None, false);
    app.pump();
    assert_eq!(drawn(&app, pane), ["Disk", "  a", "  b", "Inner"]);
    let a_under_disk = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).expect("pane");
        p.kept(&disk)
            .and_then(|l| l.find_by_name("a".as_ref()))
            .map(|e| e.id)
            .expect("a")
    };
    expand(a_under_disk);
    wait(&app, pane, "x reopened", |p| {
        p.is_expanded(&Location::from_path(&x))
    });
    assert_eq!(
        drawn(&app, pane),
        ["Disk", "  a", "    x", "  b", "Inner"],
        "under the copy opened, Inner folded"
    );
    let ws = app.workspace.read();
    let p = ws.pane(pane).expect("pane");
    assert!(p.is_open_at(a_under_disk), "the row opened stays open");
    assert!(!p.is_open_at(skwir_core::roots::row_id("inner")));
}

/// An agent's call opens in the tree only what it may open: its walk goes
/// on at the pumps after the call, each folder on the way opened as that
/// call, and so does what an opening releases of the folders kept from the
/// last start (ADR-154, 10). A private folder on the way is not listed nor
/// shown open, the reveal marks nothing, and what the user had open there,
/// the private folder and what is below it, waits for the user.
#[test]
fn an_agent_opens_in_the_tree_only_what_it_may_open() {
    use skwir_core::permissions::{Privacy, as_agent};
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    let private = dir.path().join("a");
    // Kept from the last start, waiting for the folder above it: the
    // private folder itself and one inside it.
    let kept = [private.clone(), private.join("x")];
    app.restore_folders(window, waiting("disk", kept.to_vec()), None, None, false);
    // The tree marks its root, as it would the folder the files show.
    let row = skwir_core::roots::row_id("disk");
    app.dispatch(&Invocation::with_args(
        "select",
        &serde_json::json!({ "ids": [row], "pane": pane }),
    ))
    .expect("select");
    let reveal = |folder: &Path| {
        as_agent(Privacy::folders([private.clone()]), || {
            app.dispatch(&Invocation::with_args(
                "folders.reveal",
                &serde_json::json!({ "folder": folder.to_string_lossy() }),
            ))
        })
    };
    let settled = || {
        let deadline = Instant::now() + Duration::from_millis(300);
        while Instant::now() < deadline {
            app.pump();
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let at = Location::from_path(&private);
    reveal(&private.join("x")).expect("asked");
    settled();
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).expect("pane");
        assert!(p.kept(&at).is_none(), "the private folder is not listed");
        assert!(!p.is_expanded(&at), "nor shown open");
        assert!(
            p.selection.is_empty(),
            "the reveal refused on the way marks nothing (ADR-154, 8)"
        );
        let open = p.folders_open();
        for folder in &kept {
            assert!(
                open.iter().any(|(f, _)| f == folder),
                "{} waits for the user, remembered",
                folder.display()
            );
        }
    }
    reveal(&dir.path().join("b")).expect("asked");
    wait(&app, pane, "the walk to b", |p| {
        p.selection
            .cursor
            .and_then(|id| p.entry(id))
            .is_some_and(|e| e.name_str() == "b")
    });
    settled();
    let ws = app.workspace.read();
    let p = ws.pane(pane).expect("pane");
    assert!(
        p.kept(&at).is_none(),
        "the private folder is still not listed"
    );
    assert!(
        kept.iter()
            .all(|folder| p.folders_open().iter().any(|(f, _)| f == folder)),
        "what the user kept still waits"
    );
}

/// A root renamed in the sidebar is renamed in the tree (ADR-154, 3): the
/// roots follow the names the user gives places, not only places that
/// come and go.
#[test]
fn a_root_renamed_in_the_sidebar_is_renamed_in_the_tree() {
    let dir = home_tempdir();
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (_, pane) = folders(&app);
    assert_eq!(drawn(&app, pane), ["Disk"]);
    app.registry.set_place_titles(
        [(
            ("devices".to_owned(), "disk".to_owned()),
            "L'été".to_owned(),
        )]
        .into(),
    );
    wait(&app, pane, "the root renamed", |p| {
        p.listing.iter().any(|e| e.name_str() == "L'été")
    });
    assert_eq!(drawn(&app, pane), ["L'été"]);
}

/// A walk that cannot reach the folder the files show marks nothing
/// (ADR-154, 8), not the folder it marked before; one through a folder
/// that cannot be read ends there rather than waiting for good, and is
/// not kept for the next start.
#[cfg(unix)]
#[test]
fn a_walk_that_cannot_reach_its_folder_marks_nothing_and_ends() {
    use std::os::unix::fs::PermissionsExt;
    let dir = home_tempdir();
    tree(dir.path());
    let locked = dir.path().join("locked");
    let inner = locked.join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    app.reveal_in_folders(window, Some(&dir.path().join("a")), Under::Any);
    wait(&app, pane, "a selected", |p| {
        p.selection
            .cursor
            .and_then(|id| p.entry(id))
            .is_some_and(|e| e.name_str() == "a")
    });
    app.reveal_in_folders(window, Some(&under(dir.path(), "gone/x")), Under::Any);
    wait(&app, pane, "nothing selected", |p| p.selection.is_empty());
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    app.restore_folders(
        window,
        waiting("disk", vec![inner.clone()]),
        Some(dir.path()),
        None,
        false,
    );
    wait(&app, pane, "the walk through it ended", |p| {
        !p.folders_open().iter().any(|(f, _)| *f == inner)
    });
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A Folders pane hidden sleeps whatever the tabs do (ADR-154, 1): tabs
/// that stop sleeping do not list it again.
#[test]
fn a_hidden_folders_pane_sleeps_when_tabs_stop_sleeping() {
    let dir = home_tempdir();
    let app = app(dir.path());
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    app.show_folders(window, false).expect("hidden");
    let asleep = || {
        app.workspace
            .read()
            .pane(pane)
            .is_some_and(Pane::is_dormant)
    };
    assert!(asleep(), "hidden, asleep");
    app.settings.set(skwir_core::tabs::SLEEP_KEY, false.into());
    app.apply_tabs_sleep();
    assert!(asleep(), "still asleep");
}

/// A tab opened from the tree opens its folder, sorted and lensed as the
/// files are: the tree is sorted as a tree, by name, and is no tab's to
/// lend its shape (ADR-154, 7).
#[test]
fn a_tab_opened_from_the_tree_is_sorted_as_the_files_are() {
    use skwir_core::SortKey;
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    navigate(&app, dir.path());
    let files = active(&app);
    offer_root(&app, dir.path());
    let (window, pane) = folders(&app);
    app.dispatch(&Invocation::with_args(
        "sort",
        &serde_json::json!({ "key": "modified", "ascending": false, "pane": files }),
    ))
    .expect("sorted");
    app.reveal_in_folders(window, Some(&dir.path().join("b")), Under::Any);
    wait(&app, pane, "b selected", |p| {
        p.selection
            .cursor
            .and_then(|id| p.entry(id))
            .is_some_and(|e| e.name_str() == "b")
    });
    let opened = app
        .dispatch(&Invocation::with_args(
            "tab.open",
            &serde_json::json!({ "pane": pane }),
        ))
        .expect("opened");
    let tab = match opened {
        skwir_core::command::Outcome::Value(v) => v["tabs"][0].clone(),
        other => panic!("{other:?}"),
    };
    let tab: skwir_core::workspace::TabId = serde_json::from_value(tab).expect("a tab");
    let ws = app.workspace.read();
    let new = ws
        .windows()
        .iter()
        .flat_map(skwir_core::workspace::WindowTabs::tabs)
        .find(|t| t.id == tab)
        .and_then(|t| t.panes.first().copied())
        .and_then(|p| ws.pane(p))
        .expect("its pane");
    assert_eq!(
        new.shown(),
        Some(&Location::from_path(dir.path().join("b")))
    );
    assert_eq!(new.own_sort().key, SortKey::Modified, "the files' order");
    assert!(!new.own_sort().ascending);
}

/// `root` offered as a place of the sidebar that is no root of a section's
/// tree, keyed `key`, named `name`: under the places, it unfolds all the
/// same (ADR-155, 2).
fn offer_place(app: &App, key: &str, name: &str, root: &Path) {
    let place = Place {
        key: Some(key.to_owned()),
        ..Place::new(
            "places",
            Words::name_alone(name.to_owned()),
            "folder",
            Location::from_path(root),
        )
    };
    assert!(app.registry.places.add("core", place));
}

/// Home at the tree's top and Docs at its `a`, given as the sidebar gives
/// its places, the Folders pane made by unfolding nothing.
fn under_the_places(app: &App, dir: &Path) -> (WindowId, PaneId) {
    offer_place(app, "home", "Home", dir);
    offer_place(app, "docs", "Docs", &dir.join("a"));
    let window = app.workspace.read().active_window_id();
    app.give_roots(window, Some(vec!["home".to_owned(), "docs".to_owned()]));
    folders(app)
}

/// The folder selected in `pane`, by name.
fn selected(app: &App, pane: PaneId) -> Option<String> {
    let ws = app.workspace.read();
    let p = ws.pane(pane).expect("pane");
    p.selection
        .cursor
        .and_then(|id| p.entry(id))
        .map(|e| e.name_str().into_owned())
}

/// Under the places, the roots are the places the sidebar gives, root or
/// not, and nothing is added for a folder none holds (ADR-155, 2).
#[test]
fn under_the_places_the_roots_are_the_places_given() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_root(&app, &dir.path().join("b"));
    let (window, pane) = under_the_places(&app, dir.path());
    assert_eq!(
        drawn(&app, pane),
        ["Docs", "Home"],
        "not Disk, a root not given"
    );
    app.give_roots(window, Some(vec!["docs".to_owned()]));
    wait(&app, pane, "Home gone with its place", |p| {
        p.listing.len() == 1
    });
    // A folder no place given holds: nothing added, nothing marked.
    app.reveal_in_folders(window, Some(&dir.path().join("b")), Under::Any);
    let settle = Instant::now() + Duration::from_millis(200);
    while Instant::now() < settle {
        app.pump();
    }
    assert_eq!(drawn(&app, pane), ["Docs"]);
    assert_eq!(selected(&app, pane), None);
}

/// A place unfolds and folds (ADR-155, 2), the Folders pane made for it.
#[test]
fn a_place_unfolds_and_folds() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_place(&app, "home", "Home", dir.path());
    let window = app.workspace.read().active_window_id();
    app.give_roots(window, Some(vec!["home".to_owned()]));
    app.unfold_place(window, "home", true).expect("unfolded");
    let pane = app
        .workspace
        .read()
        .window(window)
        .and_then(skwir_core::workspace::WindowTabs::folders)
        .expect("the Folders pane made");
    wait(&app, pane, "Home's folders", |p| {
        p.kept(&Location::from_path(dir.path()))
            .is_some_and(Listing::is_complete)
    });
    assert_eq!(drawn(&app, pane), ["Home", "  a", "  b"]);
    app.unfold_place(window, "home", false).expect("folded");
    app.pump();
    assert_eq!(drawn(&app, pane), ["Home"]);
}

/// A place whose folder is open under another place unfolds all the same
/// (ADR-154, 6; ADR-155, 2): Docs unfolded while its folder is open under
/// Home takes it with what is open inside it, listed once, and Home's row
/// of it folds; Home unfolded again, nothing else changes there.
#[test]
fn a_place_open_under_another_place_unfolds() {
    let dir = home_tempdir();
    tree(dir.path());
    std::fs::create_dir_all(under(dir.path(), "a/x/deep")).unwrap();
    let app = app(dir.path());
    let (window, pane) = under_the_places(&app, dir.path());
    let a = Location::from_path(dir.path().join("a"));
    app.unfold_place(window, "home", true).expect("unfolded");
    app.reveal_in_folders(window, Some(&under(dir.path(), "a/x/deep")), Under::Open);
    wait(&app, pane, "deep under Home", |p| {
        p.selection
            .cursor
            .and_then(|id| p.entry(id))
            .is_some_and(|e| e.name_str() == "deep")
    });
    assert_eq!(
        drawn(&app, pane),
        ["Docs", "Home", "  a", "    x", "      deep", "  b"],
        "Docs' folder open under Home, Docs folded"
    );
    let a_under_home = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).expect("pane");
        p.kept(&Location::from_path(dir.path()))
            .and_then(|l| l.find_by_name("a".as_ref()))
            .map(|e| e.id)
            .expect("a under Home")
    };

    app.unfold_place(window, "docs", true).expect("unfolded");
    wait(&app, pane, "Docs unfolded", |p| {
        p.is_open_at(skwir_core::roots::row_id("docs"))
    });
    assert_eq!(
        drawn(&app, pane),
        ["Docs", "  x", "    deep", "Home", "  a", "  b"],
        "moved under Docs with what is open inside it"
    );
    {
        let ws = app.workspace.read();
        let p = ws.pane(pane).expect("pane");
        assert!(!p.is_open_at(a_under_home), "Home's row of it folds");
        assert_eq!(
            p.expanded().iter().filter(|o| o.location == a).count(),
            1,
            "open once"
        );
        assert!(
            p.kept(&a).is_some_and(Listing::is_complete),
            "listed once, as it was"
        );
    }
    assert_eq!(
        selected(&app, pane).as_deref(),
        Some("deep"),
        "still chosen"
    );
    assert_eq!(app.folders_open(window).roots, ["home", "docs"]);
}

/// Collapse everything, as a start finds the tree, the pane awake.
fn as_at_a_start(app: &App, window: WindowId, pane: PaneId) {
    app.show_folders(window, true).expect("shown");
    wait(app, pane, "awake", |p| p.listing.is_complete());
    app.dispatch(&Invocation::with_args(
        "expand",
        &serde_json::json!({ "pane": pane, "mode": "collapse_all" }),
    ))
    .expect("folded");
    app.pump();
}

/// The window remembers what the tree had open while the tree is put away
/// (F7 off, the sidebar hidden: the pane asleep, its listing let go) as
/// while it shows, and a start opens it again (ADR-155, 8).
#[test]
fn the_tree_put_away_remembers_what_it_had_open() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    let (window, pane) = under_the_places(&app, dir.path());
    app.unfold_place(window, "home", true).expect("unfolded");
    app.reveal_in_folders(window, Some(&under(dir.path(), "a/x")), Under::Open);
    wait(&app, pane, "x under Home", |p| {
        p.kept(&Location::from_path(dir.path().join("a")))
            .is_some_and(Listing::is_complete)
    });
    let awake = app.folders_open(window);
    assert_eq!(awake.roots, ["home"]);
    assert!(
        awake
            .folders
            .contains(&(dir.path().join("a"), "home".to_owned()))
    );

    // F7 off: the pane sleeps, and a save of the window's shape then.
    app.show_folders(window, false).expect("put away");
    app.pump();
    let asleep = app.folders_open(window);
    assert_eq!(asleep, awake, "the same, asleep");

    // A start: Home and `a` open again under it.
    as_at_a_start(&app, window, pane);
    assert_eq!(drawn(&app, pane), ["Docs", "Home"]);
    app.restore_folders(window, asleep, Some(dir.path()), None, false);
    // What is drawn, waited for: `a`'s listing, kept from before the
    // fold, may be complete before Home opens again.
    wait(&app, pane, "a open again under Home", |p| {
        drawn_in(p) == ["Docs", "Home", "  a", "    x", "  b"]
    });
}

/// What was open under a place no longer shown (hidden, its section put
/// away), saved while the tree is put away too, is kept with that place
/// and comes back under it alone (ADR-155, 8): never under another place
/// holding it, Docs' folders under Home, where the user never opened them.
#[test]
fn what_was_open_under_a_place_gone_comes_back_under_it_alone() {
    let dir = home_tempdir();
    tree(dir.path());
    std::fs::create_dir_all(under(dir.path(), "a/x/deep")).unwrap();
    let app = app(dir.path());
    let (window, pane) = under_the_places(&app, dir.path());
    app.unfold_place(window, "home", true).expect("unfolded");
    app.unfold_place(window, "docs", true).expect("unfolded");
    app.reveal_in_folders(window, Some(&under(dir.path(), "a/x/deep")), Under::Open);
    wait(&app, pane, "deep under Docs", |p| {
        p.selection
            .cursor
            .and_then(|id| p.entry(id))
            .is_some_and(|e| e.name_str() == "deep")
    });
    let under_docs = ["Docs", "  x", "    deep", "Home", "  a", "  b"];
    assert_eq!(drawn(&app, pane), under_docs);

    // Docs hidden, then the tree put away: saved asleep.
    app.give_roots(window, Some(vec!["home".to_owned()]));
    wait(&app, pane, "Docs gone with its place", |p| {
        p.listing.len() == 1
    });
    app.show_folders(window, false).expect("put away");
    app.pump();
    let kept = app.folders_open(window);
    assert!(
        kept.folders
            .contains(&(under(dir.path(), "a/x"), "docs".to_owned())),
        "kept under Docs: {kept:?}"
    );
    assert!(kept.roots.contains(&"home".to_owned()), "{kept:?}");

    // A start with Docs hidden: Home open, `a` folded under it.
    as_at_a_start(&app, window, pane);
    assert_eq!(drawn(&app, pane), ["Home"]);
    app.restore_folders(window, kept, Some(dir.path()), None, false);
    wait(&app, pane, "Home open again", |p| {
        p.kept(&Location::from_path(dir.path()))
            .is_some_and(Listing::is_complete)
    });
    let settle = Instant::now() + Duration::from_millis(200);
    while Instant::now() < settle {
        app.pump();
    }
    assert_eq!(drawn(&app, pane), ["Home", "  a", "  b"]);

    // Docs shown again comes folded; unfolded, what it had open with it.
    app.give_roots(window, Some(vec!["home".to_owned(), "docs".to_owned()]));
    wait(&app, pane, "Docs back", |p| p.listing.len() == 2);
    assert_eq!(drawn(&app, pane), ["Docs", "Home", "  a", "  b"]);
    app.unfold_place(window, "docs", true).expect("unfolded");
    wait(&app, pane, "x open under Docs", |p| {
        p.kept(&Location::from_path(under(dir.path(), "a/x")))
            .is_some_and(Listing::is_complete)
    });
    assert_eq!(drawn(&app, pane), under_docs);
}

/// Under the places, the files are followed only under a place unfolded
/// (ADR-155, 7): a folded place stays folded, and a place that is the
/// folder shown is marked whether unfolded or not.
#[test]
fn the_files_are_followed_under_a_place_unfolded_alone() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    let (window, pane) = under_the_places(&app, dir.path());
    let x = under(dir.path(), "a/x");
    app.reveal_in_folders(window, Some(&x), Under::Open);
    let settle = Instant::now() + Duration::from_millis(200);
    while Instant::now() < settle {
        app.pump();
    }
    assert_eq!(drawn(&app, pane), ["Docs", "Home"], "nothing unfolded");
    assert_eq!(selected(&app, pane), None, "nothing marked");
    app.unfold_place(window, "home", true).expect("unfolded");
    app.reveal_in_folders(window, Some(&x), Under::Open);
    wait(&app, pane, "x under Home", |p| {
        p.selection
            .cursor
            .and_then(|id| p.entry(id))
            .is_some_and(|e| e.name_str() == "x")
    });
    assert_eq!(
        drawn(&app, pane),
        ["Docs", "Home", "  a", "    x", "  b"],
        "under Home, the place unfolded, not Docs below it"
    );
    // The folder of Docs itself: its row, Home left as it is.
    app.reveal_in_folders(window, Some(&dir.path().join("a")), Under::Open);
    wait(&app, pane, "Docs marked", |p| {
        p.selection.cursor == Some(skwir_core::roots::row_id("docs"))
    });
    assert_eq!(drawn(&app, pane), ["Docs", "Home", "  a", "    x", "  b"]);
}

/// A folder comes back under the root it was open under (ADR-155, 8):
/// under Home, not under the Docs place below it, and the other way round.
#[test]
fn a_folder_comes_back_under_the_root_it_was_open_under() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    let (window, pane) = under_the_places(&app, dir.path());
    let x = under(dir.path(), "a/x");
    app.unfold_place(window, "home", true).expect("unfolded");
    app.reveal_in_folders(window, Some(&x), Under::Open);
    wait(&app, pane, "x under Home", |p| {
        p.is_expanded(&Location::from_path(dir.path().join("a")))
    });
    let kept = app.folders_open(window);
    assert_eq!(kept.roots, ["home"]);
    assert!(
        kept.folders
            .contains(&(dir.path().join("a"), "home".to_owned()))
    );
    let restore = |kept: Unfolded| {
        app.dispatch(&Invocation::with_args(
            "expand",
            &serde_json::json!({ "pane": pane, "mode": "collapse_all" }),
        ))
        .expect("folded");
        app.pump();
        assert_eq!(drawn(&app, pane), ["Docs", "Home"]);
        app.restore_folders(window, kept, Some(dir.path()), None, false);
    };
    restore(kept);
    wait(&app, pane, "a under Home again", |p| {
        p.kept(&Location::from_path(dir.path().join("a")))
            .is_some_and(Listing::is_complete)
    });
    assert_eq!(drawn(&app, pane), ["Docs", "Home", "  a", "    x", "  b"]);
    // Now Docs unfolded alone.
    app.dispatch(&Invocation::with_args(
        "expand",
        &serde_json::json!({ "pane": pane, "mode": "collapse_all" }),
    ))
    .expect("folded");
    app.unfold_place(window, "docs", true).expect("unfolded");
    wait(&app, pane, "Docs open", |p| {
        p.kept(&Location::from_path(dir.path().join("a")))
            .is_some_and(Listing::is_complete)
    });
    let kept = app.folders_open(window);
    assert_eq!(kept.roots, ["docs"]);
    restore(kept);
    wait(&app, pane, "Docs open again", |p| {
        p.is_open_at(skwir_core::roots::row_id("docs"))
            && p.kept(&Location::from_path(dir.path().join("a")))
                .is_some_and(Listing::is_complete)
    });
    assert_eq!(drawn(&app, pane), ["Docs", "  x", "Home"]);
}

/// A place unfolded and the files followed at once, as the sidebar does
/// when its first place unfolds (ADR-155, 7): the folder shown is selected
/// under it once the walks are done.
#[test]
fn a_place_unfolded_then_followed_at_once_selects_the_folder() {
    let dir = home_tempdir();
    tree(dir.path());
    let app = app(dir.path());
    offer_place(&app, "home", "Home", dir.path());
    let window = app.workspace.read().active_window_id();
    app.give_roots(window, Some(vec!["home".to_owned()]));
    app.unfold_place(window, "home", true).expect("unfolded");
    app.reveal_in_folders(window, Some(&under(dir.path(), "a/x")), Under::Open);
    let pane = app
        .workspace
        .read()
        .window(window)
        .and_then(skwir_core::workspace::WindowTabs::folders)
        .expect("the Folders pane made");
    wait(&app, pane, "x selected", |p| {
        p.selection
            .cursor
            .and_then(|id| p.entry(id))
            .is_some_and(|e| e.name_str() == "x")
    });
}
