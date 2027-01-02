//! Phase 4 gate: every plugin can be disabled at runtime with no trace left
//! in any registry, and re-enabled.

// Tests run from a console: no console window to keep away.
#![allow(clippy::disallowed_methods)]

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use skwir_core::app::{App, AppConfig};
use skwir_core::plugin::Plugin;

/// Everything a plugin could have contributed, as comparable sets.
#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    commands: BTreeSet<String>,
    keymap: usize,
    /// A key scheme's bindings (the vim plugin's).
    schemes: usize,
    menus: usize,
    /// Items made when a menu opens (the default application named).
    menu_sources: usize,
    property_sources: usize,
    /// Who shows places: by owner, not by count, as what a plugin shows
    /// follows the machine (its mounts and volumes, which other tests and
    /// the desktop change meanwhile).
    places: Vec<std::sync::Arc<str>>,
    /// Who knows of the remotes mounted (ADR-077), alike.
    remotes: Vec<std::sync::Arc<str>>,
    /// Who offers to open again a volume or a server not open now
    /// (ADR-149), alike: what was mounted this run.
    reopens: Vec<std::sync::Arc<str>>,
    /// What the address field offers (ADR-098), by who offers it.
    suggesters: Vec<std::sync::Arc<str>>,
    /// What reads the words typed over a folder (the query plugin).
    filter_readers: Vec<std::sync::Arc<str>>,
    /// What makes the keys sorts and groups need (the query plugin, ADR-130).
    sorters: Vec<std::sync::Arc<str>>,
    /// What is kept said about Skwir itself, in About and More (ADR-142: a
    /// newer version out), by who says it.
    news: Vec<std::sync::Arc<str>>,
    remembered: Vec<std::sync::Arc<str>>,
    /// Who remembers how far documents were read (issue #90).
    reading: Vec<std::sync::Arc<str>>,
    /// Who asks the harvest to read roots or says what it keeps (the
    /// skwird plugin's drives).
    harvest_owners: Vec<std::sync::Arc<str>>,
    /// What keeps a kind of location in the sidebar (bookmarks, searches).
    keepers: Vec<String>,
    /// Other ways to see a folder, each a button of its address (its tags).
    aspects: Vec<String>,
    views: usize,
    panels: usize,
    providers: BTreeSet<&'static str>,
    metadata: Vec<&'static str>,
    /// Fields read on demand (a picture's position).
    fields: Vec<&'static str>,
    /// What says the files' state in a version control (ADR-134: Git).
    vcs: Vec<&'static str>,
    /// Indexes a search asks first (the tags plugin's, Baloo).
    hints: Vec<&'static str>,
    /// Indexes of names a search asks whether they cover its root
    /// (ADR-150: plocate's, skwird's).
    names: Vec<&'static str>,
    /// Where notes are kept (ADR-027: the desktop's attributes, the Finder's).
    notes: Vec<&'static str>,
    /// Files beside a file (ADR-028: a Mac's `._` files).
    companions: Vec<&'static str>,
    transfers: Vec<&'static str>,
    /// Operation kinds plans are made of (tags, positions).
    ops: Vec<&'static str>,
    previews: Vec<&'static str>,
    thumbs: Vec<&'static str>,
    settings: BTreeSet<String>,
    /// Who listens to what plays (the desktop's media controls).
    player: Vec<String>,
    /// Who runs the terminal panel's shells.
    terminals: Option<String>,
    /// Who draws map backgrounds.
    tiles: Option<String>,
    /// Who places a pane's files on its map.
    maps: Option<String>,
}

/// What is registered once the jobs the plugins started have ended: the
/// places plugin publishes what it finds at once and the volumes `lsblk`
/// lists from a worker, and re-enabled it shows at once those it measured
/// last, so a snapshot taken while that worker runs depends on when it
/// ends. Work on a thread of a plugin's own is waited for by nothing here:
/// what it registers is registered at once too, as the remote plugin
/// publishes what it knows before its servers are read on theirs.
fn snapshot(app: &App) -> Snapshot {
    // A remote's lane may wait for good on a server gone (a mount of the
    // machine's whose server stopped answering): not what is compared.
    assert!(
        app.scheduler.wait_idle_here(Duration::from_secs(10)),
        "jobs still running after 10 s: {:?}",
        app.scheduler.running_here()
    );
    Snapshot {
        commands: app
            .commands
            .list()
            .into_iter()
            .map(|c| c.name.to_string())
            .collect(),
        keymap: app.registry.keymap.all().len(),
        schemes: app.registry.schemes.all().len(),
        menus: app.registry.menus.all().len(),
        menu_sources: app.registry.menu_sources.all().len(),
        property_sources: app.registry.property_sources.all().len(),
        places: app.registry.places.owners(),
        remotes: app.registry.remotes.owners(),
        reopens: app.registry.reopens.owners(),
        suggesters: app.registry.suggesters.owners(),
        filter_readers: app.registry.filter_readers.owners(),
        sorters: app.registry.sorters.owners(),
        news: app.registry.news.owners(),
        remembered: app.registry.remembered.owners(),
        reading: app.registry.reading.owners(),
        harvest_owners: app.harvest.owners(),
        keepers: app
            .registry
            .keepers
            .all()
            .into_iter()
            .map(|k| k.scheme)
            .collect(),
        aspects: app
            .registry
            .aspects
            .all()
            .into_iter()
            .map(|a| a.scheme)
            .collect(),
        views: app.registry.views.all().len(),
        panels: app.registry.panels.all().len(),
        providers: [
            "path",
            "query",
            "shelf",
            "recent",
            "tags",
            "trash",
            "sftp",
            "ssh",
            "smb",
            "cifs",
            "dav",
            "davs",
            "webdav",
            "webdavs",
            "ftp",
            "ftps",
            "nfs",
            "afp",
            "rclone",
            "s3",
            "mtp",
            "gphoto2",
            "afc",
            "nearby",
            "roots",
            "games",
            "applications",
        ]
        .into_iter()
        .filter(|s| app.provider(s).is_some())
        .collect(),
        metadata: app.metadata.ids(),
        fields: app.fields.ids(),
        vcs: app.vcs.ids(),
        hints: app.hints.ids(),
        names: app.names.ids(),
        notes: app.notes.ids(),
        companions: app.companions.ids(),
        transfers: app.transfers.names(),
        ops: app.ops.kinds(),
        previews: app.previews.ids(),
        thumbs: app.thumbnails.provider_ids(),
        settings: app.settings.schema().into_iter().map(|s| s.key).collect(),
        player: app.player.listeners(),
        terminals: app.terminals.owner(),
        tiles: app.tiles.owner(),
        maps: app.maps.owner(),
    }
}

/// The binary's own list: a plugin it registers is a plugin tested here.
fn all_plugins() -> Vec<Arc<dyn Plugin>> {
    skwir::plugins()
}

/// Every plugin built in names its group as ADR-153's table lists it: what
/// turns it on and off with others of its kind, and where the Plugins page
/// shows it. Every group holds one at least; a plugin from outside skwir
/// names none (listed apart, its tick alone).
#[test]
fn every_plugin_built_in_names_its_group() {
    use skwir_core::plugin::Group;
    let mut table: std::collections::BTreeMap<&str, Group> = [
        ("archives", Group::Essentials),
        ("open-with", Group::Essentials),
        ("ops-basic", Group::Essentials),
        ("places", Group::Essentials),
        ("query", Group::Essentials),
        ("thumbnails", Group::Essentials),
        ("trash", Group::Essentials),
        ("updates", Group::Essentials),
        ("books", Group::Documents),
        ("comics", Group::Documents),
        ("djvu", Group::Documents),
        ("documents", Group::Documents),
        ("email", Group::Documents),
        ("fonts", Group::Documents),
        ("markdown", Group::Documents),
        ("print", Group::Documents),
        ("reading-progress", Group::Documents),
        ("structured-data", Group::Documents),
        ("tables", Group::Documents),
        ("media", Group::Media),
        ("mpris", Group::Media),
        ("playlists", Group::Media),
        ("circuits", Group::MapsModels),
        ("geo", Group::MapsModels),
        ("map-tiles", Group::MapsModels),
        ("models", Group::MapsModels),
        ("name-tags", Group::TagsNotes),
        ("folder-icons", Group::TagsNotes),
        ("notes-sync", Group::TagsNotes),
        ("tags", Group::TagsNotes),
        ("tagspaces", Group::TagsNotes),
        ("xmp", Group::TagsNotes),
        ("remote", Group::Remote),
        ("fulltext", Group::Finding),
        ("index", Group::Finding),
        ("jump", Group::Finding),
        ("semantic", Group::Finding),
        ("skwird", Group::Finding),
        ("timeline", Group::Finding),
        ("usage", Group::Finding),
        ("checksums", Group::Tools),
        ("applications", Group::Tools),
        ("encryption", Group::Tools),
        ("cleaners", Group::Tools),
        ("control", Group::Tools),
        ("convert", Group::Tools),
        ("custom-actions", Group::Tools),
        ("edit-as-buffer", Group::Tools),
        ("games", Group::Tools),
        ("git", Group::Tools),
        ("hex", Group::Tools),
        ("rename-bulk", Group::Tools),
        ("shelf", Group::Tools),
        ("shell", Group::Tools),
        ("shrink", Group::Tools),
        ("terminal", Group::Tools),
        ("vim", Group::Tools),
    ]
    .into_iter()
    .collect();
    // The free desktops' media keys are a plugin of theirs alone.
    if !cfg!(any(target_os = "linux", target_os = "freebsd")) {
        table.remove("mpris");
    }
    let mut held = BTreeSet::new();
    for plugin in all_plugins() {
        let id = plugin.id();
        if plugin.origin().is_some() {
            assert_eq!(
                plugin.group(),
                None,
                "{id}, from outside, belongs to no group"
            );
            continue;
        }
        let named = table
            .remove(id)
            .unwrap_or_else(|| panic!("{id}: a plugin built in is in ADR-153's table"));
        assert_eq!(plugin.group(), Some(named), "{id}'s group");
        held.insert(named);
    }
    assert!(
        table.is_empty(),
        "the table's plugins are built in: {table:?}"
    );
    for group in Group::ALL {
        assert!(held.contains(&group), "{group:?} holds a plugin");
    }
}

/// A viewer's program registers only the plugins that say they serve it
/// (`Plugin::for_viewer`, ADR-151): one that shows files (a preview, a way
/// of looking, a thumbnail, a map's background) and does not say so would
/// be missing there.
#[test]
fn every_plugin_that_shows_files_serves_the_viewer() {
    let tmp = tempfile::tempdir().unwrap();
    let mut serving = Vec::new();
    for plugin in all_plugins() {
        let id = plugin.id();
        let app = App::new(AppConfig::ephemeral(tmp.path().join(id))).unwrap();
        app.plugins.add(Arc::clone(&plugin), &app);
        if !plugin.enabled_by_default() {
            assert!(app.plugins.set_enabled(id, true, &app), "{id}: toggle on");
        }
        let registered = snapshot(&app);
        let shows = !registered.previews.is_empty()
            || !registered.thumbs.is_empty()
            || registered.tiles.is_some();
        assert!(
            !shows || plugin.for_viewer(),
            "{id} shows files: it serves the viewer (`Plugin::for_viewer`)"
        );
        if plugin.for_viewer() {
            serving.push(id);
        }
    }
    // What the file manager alone has is never started for a viewer.
    for id in ["remote", "query", "skwird", "places", "terminal", "control"] {
        assert!(!serving.contains(&id), "{id} is the file manager's");
    }
}

#[test]
fn every_plugin_disables_without_a_trace_and_re_enables() {
    let tmp = tempfile::tempdir().unwrap();
    for plugin in all_plugins() {
        let id = plugin.id();
        let app = App::new(AppConfig::ephemeral(tmp.path().join(id))).unwrap();
        let before = snapshot(&app);
        app.plugins.add(Arc::clone(&plugin), &app);
        // A plugin off by default (a key scheme) contributes nothing until
        // it is turned on.
        if !plugin.enabled_by_default() {
            assert_eq!(snapshot(&app), before, "{id} is off until turned on");
            assert!(app.plugins.set_enabled(id, true, &app), "{id}: toggle on");
        }
        let enabled = snapshot(&app);
        assert_ne!(before, enabled, "{id} must contribute something");
        assert!(app.plugins.set_enabled(id, false, &app), "{id}: toggle off");
        assert_eq!(
            snapshot(&app),
            before,
            "{id} left something behind after disable"
        );
        assert!(app.plugins.set_enabled(id, true, &app), "{id}: toggle on");
        // The remotes the remote plugin knows are the machine's mounts as it
        // finds them, any it did not make included, and other tests mount
        // and unmount servers while this one runs: an owner with none is
        // not listed. Re-enabled, only it may know of them; the disable
        // above stays strict.
        let mut again = snapshot(&app);
        assert!(
            again.remotes.iter().all(|owner| &**owner == id),
            "{id}: remotes known by another owner: {:?}",
            again.remotes
        );
        // A server it knows is a place it shows: where it shows no other
        // (Nearby is Linux's), it shows one only while it knows a server,
        // and those mounts came or went meanwhile (a Mac's run, 2026-12-03).
        if again.remotes != enabled.remotes {
            again.places.retain(|owner| &**owner != id);
            again.places.extend(
                enabled
                    .places
                    .iter()
                    .filter(|owner| &***owner == id)
                    .cloned(),
            );
            again.places.sort();
        }
        again.remotes.clone_from(&enabled.remotes);
        // What it offers to connect again follows those mounts alike
        // (ADR-149): its own alone.
        assert!(
            again.reopens.iter().all(|owner| &**owner == id),
            "{id}: reopens offered by another owner: {:?}",
            again.reopens
        );
        again.reopens.clone_from(&enabled.reopens);
        assert_eq!(
            again, enabled,
            "{id} re-enable must restore its contributions"
        );
    }
}

/// Each group with a switch (ADR-153, 2), switched off, withdraws all of its
/// plugins as turning each off does: what the app holds is what it held
/// with none of them; switched on, its plugins come back. One app per group,
/// with every plugin built in, as the window has them.
#[test]
fn a_group_switched_off_withdraws_its_plugins_without_a_trace() {
    use skwir_core::plugin::Group;
    let tmp = tempfile::tempdir().unwrap();
    for group in Group::ALL.into_iter().filter(|group| group.has_switch()) {
        let app = App::new(AppConfig::ephemeral(tmp.path().join(group.id()))).unwrap();
        let others = App::new(AppConfig::ephemeral(
            tmp.path().join(format!("{}-not", group.id())),
        ))
        .unwrap();
        // Each app its own plugins: one registered in two apps takes
        // its work back from the first (a plugin keeps one lifetime), so
        // the first's jobs not yet run never would (the tags' sidebar
        // place, under a whole run's load).
        for plugin in all_plugins() {
            if plugin.group() != Some(group) {
                others.plugins.add(plugin, &others);
            }
        }
        for plugin in all_plugins() {
            app.plugins.add(plugin, &app);
        }
        let all = snapshot(&app);
        assert!(app.plugins.set_group(group, false, &app), "{group:?} off");
        let mut off = snapshot(&app);
        // The machine's mounts as the remote plugin finds them, which other
        // tests make and undo meanwhile: compared elsewhere, strictly.
        let without = snapshot(&others);
        off.remotes.clone_from(&without.remotes);
        off.reopens.clone_from(&without.reopens);
        assert_eq!(off, without, "{group:?} off left something of its plugins");
        assert!(app.plugins.set_group(group, true, &app), "{group:?} on");
        let mut again = snapshot(&app);
        again.remotes.clone_from(&all.remotes);
        again.reopens.clone_from(&all.reopens);
        // Back, its plugins register after those that stayed on, as one
        // plugin turned on again does: what they hold, in another order.
        assert_eq!(
            unordered(again),
            unordered(all),
            "{group:?} on again brings its plugins back"
        );
    }
}

/// What a snapshot holds, whatever the order its owners registered in.
fn unordered(mut snapshot: Snapshot) -> Snapshot {
    for list in [
        &mut snapshot.places,
        &mut snapshot.remotes,
        &mut snapshot.reopens,
        &mut snapshot.suggesters,
        &mut snapshot.filter_readers,
        &mut snapshot.sorters,
        &mut snapshot.news,
        &mut snapshot.remembered,
    ] {
        list.sort();
    }
    for list in [
        &mut snapshot.keepers,
        &mut snapshot.aspects,
        &mut snapshot.player,
    ] {
        list.sort();
    }
    for list in [
        &mut snapshot.metadata,
        &mut snapshot.fields,
        &mut snapshot.vcs,
        &mut snapshot.hints,
        &mut snapshot.names,
        &mut snapshot.notes,
        &mut snapshot.companions,
        &mut snapshot.transfers,
        &mut snapshot.ops,
        &mut snapshot.previews,
        &mut snapshot.thumbs,
    ] {
        list.sort_unstable();
    }
    snapshot
}

/// No group's switch turns on a plugin off by default (Vim keys, Agents and
/// scripts): its own tick says, whatever the switch does.
#[test]
fn no_switch_turns_on_a_plugin_off_by_default() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    let off: Vec<&'static str> = all_plugins()
        .iter()
        .filter(|plugin| !plugin.enabled_by_default())
        .map(|plugin| plugin.id())
        .collect();
    assert!(off.contains(&"vim") && off.contains(&"control"), "{off:?}");
    for plugin in all_plugins() {
        app.plugins.add(plugin, &app);
    }
    for group in skwir_core::plugin::Group::ALL {
        for on in [false, true] {
            app.plugins.set_group(group, on, &app);
            for id in &off {
                assert!(
                    !app.plugins.is_enabled(id),
                    "{id} stays off ({group:?} {on})"
                );
            }
        }
    }
}

/// What describes a plugin (its title, what it does) is said in the
/// reader's language on the Plugins page while it is off, from the
/// catalogs Skwir ships for its crate, none of them registered; nothing
/// else it says (its commands) is, and turned on again it speaks as before.
/// Every plugin built in, each with a catalog of this test's own: a plugin
/// from outside is `crates/extend/tests/words.rs`'s.
#[test]
fn every_plugin_off_is_described_in_the_reader_s_language() {
    use std::collections::BTreeMap;
    use std::fmt::Write as _;

    use skwir_core::words::{Message, Shipped, Words};
    let tmp = tempfile::tempdir().unwrap();
    let message = |words: &Words| words.message_of();
    // Each plugin's crate, and its messages that describe it or name a
    // command of it, read with every plugin on.
    let on = App::new(AppConfig::ephemeral(tmp.path().join("all"))).unwrap();
    for plugin in all_plugins() {
        let id = plugin.id();
        on.plugins.add(plugin, &on);
        assert!(on.plugins.set_enabled(id, true, &on));
    }
    let commands = on.commands.list();
    let mut ids: BTreeMap<&'static str, Vec<&'static str>> = BTreeMap::new();
    for plugin in all_plugins() {
        let Some(title) = message(&plugin.title()) else {
            continue;
        };
        let said = commands
            .iter()
            .filter(|command| &*command.owner == plugin.id())
            .filter_map(|command| message(&command.title));
        let described = message(&plugin.description()).into_iter();
        ids.entry(title.domain).or_default().extend(
            std::iter::once(title)
                .chain(described)
                .chain(said)
                .filter(|said| said.domain == title.domain)
                .map(|said| said.id),
        );
    }
    drop(on);
    let shipped: Vec<Shipped> = ids
        .into_iter()
        .map(|(domain, mut ids)| {
            ids.sort_unstable();
            ids.dedup();
            let source = ids.iter().fold(String::new(), |mut source, id| {
                let _ = writeln!(source, "{id} = essai {id}");
                source
            });
            Shipped {
                domain,
                language: "fr",
                source: Box::leak(source.into_boxed_str()),
            }
        })
        .collect();
    skwir_core::words::ship(Box::leak(shipped.into_boxed_slice()));
    let essai = |message: &Message| format!("essai {}", message.id);
    for plugin in all_plugins() {
        let id = plugin.id();
        let Some(title) = message(&plugin.title()) else {
            continue;
        };
        let app = App::new(AppConfig::ephemeral(tmp.path().join(id))).unwrap();
        // Chosen after the app is made, which speaks what its settings say.
        skwir_core::locale::set_chosen(Some("fr".into()));
        app.plugins.add(Arc::clone(&plugin), &app);
        assert!(app.plugins.set_enabled(id, true, &app), "{id}: toggle on");
        let listed = |app: &App| {
            app.plugins
                .list()
                .into_iter()
                .find(|listed| listed.id == id)
                .unwrap()
        };
        let commands: Vec<_> = app
            .commands
            .list()
            .into_iter()
            .filter(|command| &*command.owner == id)
            .filter(|command| message(&command.title).is_some_and(|m| m.domain == title.domain))
            .collect();
        let speaks = |on: bool| {
            for command in &commands {
                let said = command.title.say_plain();
                if on {
                    assert_eq!(said, essai(message(&command.title).unwrap()), "{id} on");
                } else {
                    assert_eq!(
                        said,
                        command.title.english(),
                        "{id} off: {} not said from its catalogs",
                        command.name
                    );
                }
            }
        };
        assert_eq!(listed(&app).title.say_plain(), essai(title), "{id} on");
        speaks(true);
        assert!(app.plugins.set_enabled(id, false, &app), "{id}: toggle off");
        assert!(
            skwir_core::words::languages_of(title.domain).is_empty(),
            "{id} off: no catalog of it registered"
        );
        let off = listed(&app);
        assert_eq!(off.title.say_plain(), essai(title), "{id} off: described");
        assert_eq!(
            off.title.english(),
            plugin.title().english(),
            "{id}: agents"
        );
        if let Some(description) = message(&plugin.description()) {
            assert_eq!(off.description.say_plain(), essai(description), "{id} off");
        }
        speaks(false);
        assert!(app.plugins.set_enabled(id, true, &app), "{id}: toggle on");
        assert_eq!(
            listed(&app).title.say_plain(),
            essai(title),
            "{id} on again"
        );
        speaks(true);
    }
}

/// What the Usage view lent a pane (ADR-116: the entries it draws inside
/// the folder's own) goes when its plugin is turned off, with the rest of
/// what it contributed: no pane keeps, selected or not, entries a view no
/// longer registered drew. Turned on again, nothing is lent until the view
/// draws.
#[test]
fn what_the_usage_view_lent_goes_when_it_is_turned_off() {
    use skwir_core::entry::{Entry, EntryKind};
    use skwir_core::workspace::{Loaned, Pane};
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    let usage = all_plugins()
        .into_iter()
        .find(|plugin| plugin.id() == "usage")
        .unwrap();
    app.plugins.add(usage, &app);
    let file = tmp.path().join("l'été").join("it's inside.txt");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"x").unwrap();
    let id = skwir_core::fs::stat_path(&file).expect("there").id;
    let pane = app.workspace.read().active().id;
    {
        let mut ws = app.workspace.write();
        let p = ws.pane_mut(pane).unwrap();
        p.lend(
            "usage",
            [Loaned {
                entry: Entry::new(id, "it's inside.txt", EntryKind::File),
                path: file.clone(),
                seen: 0,
            }],
        );
        p.selection.set([id]);
    }
    let lent = |app: &App| app.workspace.read().pane(pane).is_some_and(Pane::has_lent);
    assert!(lent(&app));
    assert!(app.plugins.set_enabled("usage", false, &app));
    assert!(!lent(&app), "turned off, what its view lent goes");
    assert!(
        app.workspace
            .read()
            .pane(pane)
            .unwrap()
            .selection
            .is_empty(),
        "and leaves the selection"
    );
    assert!(app.plugins.set_enabled("usage", true, &app));
    assert!(!lent(&app), "lent again only as the view draws");
}

/// The `PDFium` library the documents plugin's setting names is the one
/// the platform keeps for every `PDFium` helper (printing opens it too)
/// while the plugin is on, and none once it is turned off.
#[test]
fn the_pdfium_library_named_goes_with_the_documents_plugin() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    app.settings.set(
        "documents.pdfium_library",
        toml::Value::String("/example/libpdfium.so".into()),
    );
    let documents = all_plugins()
        .into_iter()
        .find(|plugin| plugin.id() == "documents")
        .unwrap();
    app.plugins.add(documents, &app);
    let kept = skwir_platform::document::pdfium_choice();
    assert_eq!(
        kept.read().as_deref(),
        Some(std::path::Path::new("/example/libpdfium.so"))
    );
    assert!(app.plugins.set_enabled("documents", false, &app));
    assert_eq!(*kept.read(), None, "turned off, it leaves no trace");
    assert!(app.plugins.set_enabled("documents", true, &app));
    assert!(kept.read().is_some(), "turned on again, named again");
}

#[test]
fn all_plugins_coexist_and_every_command_has_a_schema() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    for p in all_plugins() {
        app.plugins.add(p, &app);
    }
    let names: Vec<String> = app
        .commands
        .list()
        .into_iter()
        .map(|c| c.name.to_string())
        .collect();
    let unique: BTreeSet<&String> = names.iter().collect();
    assert_eq!(
        unique.len(),
        names.len(),
        "duplicate command names: {names:?}"
    );
    for c in app.commands.list() {
        assert!(
            c.args_schema.as_object().is_some(),
            "{} has no schema",
            c.name
        );
    }
    let ids: BTreeSet<&str> = all_plugins().iter().map(|p| p.id()).collect();
    assert_eq!(ids.len(), all_plugins().len(), "duplicate plugin ids");
    assert_eq!(app.plugins.list().len(), ids.len());
}

/// Every menu source takes what its menu asks it with (`MenuSource`): the
/// pane, which every menu gives, and a place's `location`, a tag's `tags`
/// or the preview's file (`entries`). One refusing them leaves its items out, saying nothing: the
/// tag pill in the sidebar lost its tag's menu so.
#[test]
fn every_menu_source_takes_what_its_menu_gives() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
    for p in all_plugins() {
        app.plugins.add(p, &app);
    }
    let pane = app.workspace.read().active_id();
    let sources = app.registry.menu_sources.all();
    assert!(sources.iter().any(|s| s.menu == "place"));
    assert!(sources.iter().any(|s| s.menu == "preview"));
    for source in sources {
        let command = match source.menu.as_str() {
            "place" => source
                .command
                .clone()
                .with("location", "sftp://nas.example/srv"),
            "tag" => source
                .command
                .clone()
                .with("tags", serde_json::json!(["work"])),
            // The file the preview shows (`Shell::preview_entry_items`).
            "preview" => source.command.clone().with(
                "entries",
                serde_json::json!([{ "id": { "dev": 1, "ino": 2 }, "path": "/srv/a.png" }]),
            ),
            _ => source.command.clone(),
        }
        .with("pane", pane);
        if let Err(error) = app.dispatch(&command) {
            let said = format!("{error:#}");
            assert!(
                !said.contains("invalid arguments"),
                "{} in the {} menu: {said}",
                command.name,
                source.menu
            );
        }
    }
}

/// The libarchive helper: `SKWIR_ARCHIVE_WORKER`, else the one built into
/// the target directory this test runs from. Without it the test says so
/// and passes, unless `SKWIR_REQUIRE_WORKERS` is set.
#[cfg(target_os = "linux")]
fn archive_worker() -> Option<std::path::PathBuf> {
    let worker = std::env::var_os("SKWIR_ARCHIVE_WORKER")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            let exe = std::env::current_exe().ok()?;
            let built = exe.parent()?.parent()?.join("skwir-archive-worker");
            built.is_file().then_some(built)
        });
    if worker.is_none() {
        assert!(
            std::env::var_os("SKWIR_REQUIRE_WORKERS").is_none(),
            "skwir-archive-worker is not built"
        );
        eprintln!("skipped: skwir-archive-worker is not built");
    }
    worker
}

/// An archive of `format` at `path`, holding `names`, made by the helper.
#[cfg(target_os = "linux")]
fn make_archive(worker: &std::path::Path, path: &std::path::Path, format: &str, names: &[&str]) {
    use std::fmt::Write as _;
    use std::io::Write as _;
    let mut child = std::process::Command::new(worker)
        .arg(path)
        .args(["--create", format])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for name in names {
        let hex: String = name.bytes().fold(String::new(), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        });
        writeln!(input, "{{\"name\":\"{hex}\",\"kind\":\"file\",\"size\":4}}").unwrap();
        input.write_all(b"page").unwrap();
    }
    writeln!(input, "{{\"end\":true}}").unwrap();
    drop(input);
    assert!(child.wait().unwrap().success());
}

/// The archive helpers this test process started, serving (`--serve`),
/// found through their parents: the sandbox's processes around one say
/// its command line too.
#[cfg(target_os = "linux")]
fn serving_helpers() -> Vec<u32> {
    let me = std::process::id();
    let parent = |pid: u32| -> Option<u32> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // After the command's name in parentheses: its state, then its parent.
        stat.rsplit_once(')')?
            .1
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()
    };
    let descends = |mut pid: u32| {
        for _ in 0..16 {
            match parent(pid) {
                Some(up) if up == me => return true,
                Some(up) if up > 1 => pid = up,
                _ => return false,
            }
        }
        false
    };
    std::fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .filter(|&pid| {
            std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|line| {
                let args: Vec<&[u8]> = line.split(|b| *b == 0).collect();
                args.iter()
                    .any(|arg| arg.ends_with(b"skwir-archive-worker"))
                    && args.contains(&b"--serve".as_slice())
            })
        })
        .filter(|&pid| descends(pid))
        .collect()
}

#[cfg(target_os = "linux")]
fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(std::time::Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A comic read and an archive's members walked keep a helper while they
/// are shown (ADR-105): turned off then, either plugin ends its helper, the
/// reader or the preview still holding what it opened.
#[cfg(target_os = "linux")]
#[test]
fn comics_and_archives_end_their_helpers_when_turned_off_while_reading() {
    use skwir_core::preview::{HeldSlot, PreviewRequest};
    let Some(worker) = archive_worker() else {
        return;
    };
    // SAFETY: nextest runs each test in a process of its own, and nothing
    // else reads the environment before this.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("SKWIR_ARCHIVE_WORKER", &worker);
    }
    let base = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    let dir = tempfile::Builder::new()
        .prefix("toggle-helpers-")
        .tempdir_in(base)
        .unwrap();
    let app = App::new(AppConfig::ephemeral(dir.path().join("state"))).unwrap();
    for plugin in all_plugins() {
        if ["comics", "archives"].contains(&plugin.id()) {
            app.plugins.add(plugin, &app);
        }
    }
    let request = |path: &std::path::Path, mime: &str| PreviewRequest {
        entry: skwir_core::op::EntryRef::from_path(path).unwrap(),
        mime: Some(mime.into()),
        page: 1,
        seconds: None,
        max_side: 64,
        text_size: None,
        fit: None,
        held: HeldSlot::default(),
    };
    let cancel = skwir_core::CancelToken::new();

    let comic = dir.path().join("l’été comic #3.cbt");
    make_archive(
        &worker,
        &comic,
        "tar",
        &["Book/page1.png", "Book/page2.png"],
    );
    let reading = request(&comic, "application/x-cbt");
    let session = app
        .previews
        .open_document(&reading, &cancel)
        .unwrap()
        .expect("a comic");
    assert_eq!(session.info().pages, 2);
    until("the comic's helper", || !serving_helpers().is_empty());
    assert!(app.plugins.set_enabled("comics", false, &app));
    until("the comic's helper gone", || serving_helpers().is_empty());

    let zip = dir.path().join("it's an archive.zip");
    make_archive(&worker, &zip, "zip", &["a.txt", "b.txt"]);
    let shown = request(&zip, "application/zip");
    let view = skwir_core::inspection::InspectRequest::default();
    let listing = app
        .previews
        .inspect(&shown, &view, &cancel)
        .unwrap()
        .expect("a listing");
    let target = listing.rows[1].target.clone().unwrap();
    let into = dir.path().join("members");
    std::fs::create_dir(&into).unwrap();
    app.previews
        .extract(&shown, &view, &target, &into, &cancel)
        .unwrap()
        .expect("a member");
    until("the archive's helper", || !serving_helpers().is_empty());
    assert!(app.plugins.set_enabled("archives", false, &app));
    until("the archive's helper gone", || serving_helpers().is_empty());
    drop((session, reading, shown));
}
