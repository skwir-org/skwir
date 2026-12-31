//! Each launcher's library, read from files made here as the launchers
//! write them: every game, name and account in them is made up.

mod common;

use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use common::{
    COMES_WITHIN, Computer, at, home, install, library_folders, manifest, played, quoted,
    shortcuts, write,
};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::entry::EntryId;
use skwir_core::location::Location;
use skwir_plugin_games::GamesPlugin;
use skwir_plugin_games::machine::{Machine, System};

/// The games on every drive, what of them was played, both layouts of the
/// pictures, the user's own first; no tool, no half download, no way out
/// of the library.
#[test]
fn steam_s_games_are_read_from_all_its_folders() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    let drive = tmp.path().join("Drive, été");
    library_folders(&steam, &[&steam, &drive, Path::new("/nowhere/unplugged")]);
    install(&steam, 9_000_001, "Harbour Lights");
    install(&steam, 9_000_002, "منارة الميناء");
    install(&drive, 9_000_003, "港の灯  \\\"二\\\"");
    install(&drive, 9_000_004, "Old Pictures");
    // Not games, or not whole.
    install(&steam, 1_628_350, "A runtime by its number");
    install(&steam, 9_000_005, "A tool by what it says");
    write(
        steam.join("steamapps/common/game 9000005/toolmanifest.vdf"),
        "\"manifest\" { }",
    );
    write(
        steam.join("steamapps/appmanifest_9000006.acf"),
        manifest(9_000_006, "Half downloaded", "x", 1026),
    );
    write(
        steam.join("steamapps/appmanifest_9000007.acf"),
        &manifest(9_000_007, "Cut short", "x", 4)[..60],
    );
    write(steam.join("steamapps/appmanifest_9000008.acf"), [0xff; 90]);
    write(
        steam.join("steamapps/appmanifest_9000009.acf"),
        manifest(9_000_009, "Way out", "../../../..", 4),
    );
    // Two accounts: the one noted last is the one read.
    let account = steam.join("userdata/77");
    played(
        &account,
        &[(9_000_001, 1_700_000_500, 90), (9_000_003, 0, 0)],
    );
    let other = steam.join("userdata/55");
    played(&other, &[(9_000_001, 1_800_000_000, 9000)]);
    let old = std::fs::File::options()
        .write(true)
        .open(other.join("config/localconfig.vdf"))
        .unwrap();
    old.set_modified(at(1_000_000_000)).unwrap();
    shortcuts(
        &account,
        &[
            (0x9000_0001, "Lantern", false),
            (0x9000_0002, "Hidden", true),
        ],
    );
    let cache = steam.join("appcache/librarycache");
    // Today's pictures: a folder a game, some in a folder of their hash.
    let icon = format!("{}.jpg", "a1".repeat(20));
    write(cache.join("9000001").join("library_600x900.jpg"), "x");
    write(cache.join("9000001").join("f00d/library_hero.jpg"), "x");
    write(cache.join("9000001").join(&icon), "x");
    write(cache.join("9000002").join("beef/library_capsule.jpg"), "x");
    // Those of before.
    write(cache.join("9000004_library_600x900.jpg"), "x");
    write(cache.join("9000004_library_hero.jpg"), "x");
    write(cache.join("9000004_icon.jpg"), "x");
    // The user's own.
    let grid = account.join("config/grid");
    write(grid.join("9000002p.png"), "x");
    write(grid.join(format!("{}p.jpg", 0x9000_0001_u32)), "x");

    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert_eq!(
        computer.names(),
        [
            "Harbour Lights",
            "Lantern",
            "Old Pictures",
            "Way out",
            "منارة الميناء",
            "港の灯 \"二\"",
        ]
    );

    let (id, game) = computer.game("Harbour Lights");
    assert_eq!(&*game.launcher, "steam");
    assert_eq!(&*game.launcher_name, "Steam");
    assert_eq!(game.played, Some(at(1_700_000_500)));
    assert_eq!(game.time, Some(Duration::from_mins(90)));
    assert_eq!(game.size, Some(9_000_001_000));
    let path = |art: Option<skwir_core::games::Art>| art.unwrap().path;
    let own = cache.join("9000001");
    assert_eq!(path(game.cover), own.join("library_600x900.jpg"));
    assert_eq!(path(game.hero), own.join("f00d/library_hero.jpg"));
    assert_eq!(game.icon, Some(own.join(&icon)));
    {
        let workspace = computer.app.workspace.read();
        let pane = workspace.pane(computer.pane).unwrap();
        // A place that leads to its folder: no file of its own to delete.
        assert_eq!(pane.path_of(id), None);
        assert_eq!(
            pane.location_of(id).and_then(|at| at.path()),
            Some(steam.join("steamapps/common/game 9000001"))
        );
    }
    let (_, game) = computer.game("منارة الميناء");
    assert_eq!(path(game.cover), grid.join("9000002p.png"));
    let (_, game) = computer.game("Old Pictures");
    assert_eq!(path(game.cover), cache.join("9000004_library_600x900.jpg"));
    assert_eq!(path(game.hero), cache.join("9000004_library_hero.jpg"));
    assert_eq!(game.icon, Some(cache.join("9000004_icon.jpg")));
    let (_, game) = computer.game("港の灯 \"二\"");
    assert_eq!((game.played, game.time, game.cover), (None, None, None));
    let (id, _) = computer.game("Way out");
    let workspace = computer.app.workspace.read();
    assert_eq!(
        workspace.pane(computer.pane).unwrap().location_of(id),
        None,
        "a folder's name is never a way out of the library"
    );
    drop(workspace);

    let (_, game) = computer.game("Lantern");
    assert_eq!(game.played, Some(at(1_700_000_000)));
    assert!(game.cover.is_some());
    let run = u64::from(0x9000_0001_u32) << 32 | 0x0200_0000;
    assert_eq!(
        computer.plays("Lantern"),
        ["steam".to_owned(), format!("steam://rungameid/{run}")]
    );
    assert_eq!(
        computer.plays("Harbour Lights"),
        ["steam", "steam://rungameid/9000001"]
    );
    assert_eq!(
        computer.starts("games.show_in_launcher", "Harbour Lights"),
        ["steam", "steam://nav/games/details/9000001"]
    );
}

/// An older Steam wrote its folders as paths alone; one reached by two
/// names is one; a Flatpak's and a snap's start as they are installed.
#[test]
fn steam_is_found_however_it_is_installed() {
    let (tmp, home) = home();
    let steam = home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
    let drive = tmp.path().join("drive");
    write(
        steam.join("steamapps/libraryfolders.vdf"),
        format!(
            "\"LibraryFolders\" {{ \"TimeNextStatsReport\" \"1\" \"1\" \"{}\" }}",
            quoted(&drive)
        ),
    );
    install(&steam, 9_000_001, "Boxed");
    install(&drive, 9_000_002, "Elsewhere");
    let snap = home.join("snap/steam/common/.local/share/Steam");
    library_folders(&snap, &[&snap]);
    install(&snap, 9_000_003, "Snapped");
    #[cfg(unix)]
    {
        // One Steam, by its two names.
        let native = home.join(".local/share/Steam");
        library_folders(&native, &[&native]);
        install(&native, 9_000_004, "Twice");
        std::fs::create_dir_all(home.join(".steam")).unwrap();
        std::os::unix::fs::symlink(&native, home.join(".steam/steam")).unwrap();
    }
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:/steam");
    let names = computer.names();
    assert!(names.starts_with(&["Boxed".into(), "Elsewhere".into(), "Snapped".into()]));
    assert_eq!(names.len(), if cfg!(unix) { 4 } else { 3 });
    assert_eq!(
        computer.plays("Elsewhere"),
        [
            "flatpak",
            "run",
            "com.valvesoftware.Steam",
            "steam://rungameid/9000002"
        ]
    );
    assert_eq!(
        computer.plays("Snapped"),
        ["snap", "run", "steam", "steam://rungameid/9000003"]
    );
}

/// A library that is damaged is said, the others shown all the same.
#[test]
fn a_damaged_library_is_said_and_holds_back_no_other() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    write(
        steam.join("steamapps/libraryfolders.vdf"),
        "\"libraryfolders\" { \"0\" { \"path\"",
    );
    write(home.join(".local/share/lutris/pga.db"), [7; 4096]);
    write(
        home.join(".local/share/bottles/library.yml"),
        "a1:\n  bottle: {name: Night, path: Night}\n  name: Snowfall\n",
    );
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert_eq!(computer.names(), ["Snowfall"]);
    let said = computer.said();
    assert_eq!(said.len(), 2, "{said:?}");
    for launcher in ["Steam", "Lutris"] {
        let words = format!("The games of {launcher} could not be read");
        assert!(said.iter().any(|said| said.contains(&words)), "{said:?}");
    }
    let database = "Lutris could not be read: file is not a database";
    assert!(said.iter().any(|said| said.ends_with(database)), "{said:?}");
    // Alone, it is the place's own error.
    computer
        .app
        .navigate(computer.pane, &Location::parse("games:/lutris"))
        .unwrap();
    computer
        .app
        .pump_until_complete(computer.pane, COMES_WITHIN);
    let failed = || computer.failed().is_some();
    assert!(failed());
    // Until it can be read.
    let folder = computer.home.join(".local/share/lutris");
    std::fs::remove_file(folder.join("pga.db")).unwrap();
    lutris(
        &folder,
        "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, installed INTEGER)",
        &["INSERT INTO games VALUES (1, 'Paper Moons', 1)"],
    );
    computer.until(|| computer.names() == ["Paper Moons"] && !failed());
}

/// Heroic's stores, each its own files; covers by the hash of their
/// address; what is shared between games, and more of one, left out.
#[test]
fn heroic_s_games_are_read_from_every_store() {
    let (tmp, home) = home();
    let heroic = home.join(".config/heroic");
    let games = home.join("Games");
    std::fs::create_dir_all(games.join("glass")).unwrap();
    let whole = |name: &str| games.join(name).to_str().unwrap().to_owned();
    let json = |path: &str, value: serde_json::Value| write(heroic.join(path), value.to_string());
    json(
        "legendaryConfig/legendary/installed.json",
        serde_json::json!({
            "Glass01": { "app_name": "Glass01", "title": "Glass Garden",
                "install_path": whole("glass"), "install_size": 4096, "is_dlc": false },
            "Glass02": { "app_name": "Glass02", "title": "Glass Garden: More", "is_dlc": true },
            "x y&z": { "title": "An id no address holds" },
        }),
    );
    json(
        "store_cache/legendary_library.json",
        serde_json::json!({ "library": [
            { "app_name": "Glass01", "title": "Glass Garden",
              "art_square": "https://example.invalid/glass.jpg",
              "art_cover": "https://example.invalid/wide.jpg" } ] }),
    );
    json(
        "gog_store/installed.json",
        serde_json::json!({ "installed": [
            { "appName": "1234", "install_path": whole("quiet"), "install_size": 7 },
            { "appName": "gog-redist", "install_path": whole("redist") } ] }),
    );
    json(
        "store_cache/gog_library.json",
        serde_json::json!({ "games": [ { "app_name": "1234", "title": "حديقة هادئة" } ] }),
    );
    json(
        "nile_config/nile/installed.json",
        serde_json::json!([ { "id": "amzn-1", "path": whole("Ember Road"), "size": 9 } ]),
    );
    let cover = home.join("my covers/a b.png");
    write(&cover, "x");
    json(
        "sideload_apps/library.json",
        serde_json::json!({ "games": [
            { "app_name": "own1", "title": "Own Game", "is_installed": true,
              "folder_name": whole("own"),
              "art_square": format!("file://{}", cover.to_str().unwrap().replace(' ', "%20")) },
            { "app_name": "own2", "title": "Gone", "is_installed": false } ] }),
    );
    json(
        "store/timestamp.json",
        serde_json::json!({ "Glass01": { "firstPlayed": "2023-01-01T00:00:00.000Z",
            "lastPlayed": "2023-11-14T22:13:20.000Z", "totalPlayed": 61 } }),
    );
    // As Heroic keeps a picture: by the hash of the address asked.
    let asked = "https://example.invalid/glass.jpg?h=400&resize=1&w=300";
    write(heroic.join("images-cache").join(sha256(asked)), "x");

    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert_eq!(
        computer.names(),
        ["Ember Road", "Glass Garden", "Own Game", "حديقة هادئة"]
    );
    let (_, game) = computer.game("Glass Garden");
    assert_eq!(&*game.launcher_name, "Heroic");
    assert_eq!(game.size, Some(4096));
    assert_eq!(game.time, Some(Duration::from_mins(61)));
    assert_eq!(game.played, Some(at(1_700_000_000)));
    assert_eq!(
        game.cover.unwrap().path,
        heroic.join("images-cache").join(sha256(asked))
    );
    assert_eq!(game.hero, None, "never fetched");
    // A picture out of Heroic's folder, on any drive, comes after the games.
    computer.until(|| computer.game("Own Game").1.cover.is_some());
    let (_, game) = computer.game("Own Game");
    assert_eq!(game.cover.unwrap().path, cover);
    assert_eq!(
        computer.plays("Glass Garden"),
        ["heroic", "heroic://launch/legendary/Glass01"]
    );
    // Its files are not there: said, and nothing is started.
    computer.said();
    computer.run("games.play", "Ember Road").unwrap();
    let mut said = Vec::new();
    let deadline = std::time::Instant::now() + COMES_WITHIN;
    while said.len() < 2 && std::time::Instant::now() < deadline {
        computer.app.pump();
        said.extend(computer.said());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        said.iter().any(|s| s.contains("drive connected")),
        "{said:?}"
    );
    assert!(computer.started.lock().is_empty());
}

fn sha256(text: &str) -> String {
    use sha2::Digest as _;
    sha2::Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut name, byte| {
            let _ = write!(name, "{byte:02x}");
            name
        })
}

fn lutris(folder: &Path, table: &str, rows: &[&str]) {
    std::fs::create_dir_all(folder).unwrap();
    let database = rusqlite::Connection::open(folder.join("pga.db")).unwrap();
    database.execute_batch(table).unwrap();
    for row in rows {
        database.execute_batch(row).unwrap();
    }
}

#[test]
fn lutris_games_are_read_from_its_database() {
    let (tmp, home) = home();
    let folder = home.join(".local/share/lutris");
    lutris(
        &folder,
        "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, runner TEXT, \
         directory TEXT, installed INTEGER, lastplayed INTEGER, playtime REAL, hidden INTEGER)",
        &[
            "INSERT INTO games VALUES (1, 'Paper Moons', 'paper-moons', 'linux', '', 1, 1700000000, 2.5, 0)",
            "INSERT INTO games VALUES (2, 'Steam''s own', 's', 'steam', '', 1, 0, 0, 0)",
            "INSERT INTO games VALUES (3, 'Not installed', 'n', 'linux', '', 0, 0, 0, 0)",
            "INSERT INTO games VALUES (4, 'Hidden', 'h', 'linux', '', 1, 0, 0, 1)",
            "INSERT INTO games VALUES (5, 'Odd', '../../x', 'wine', 'relative', 1, -5, 'text', NULL)",
            "INSERT INTO games VALUES (6, NULL, 'none', 'wine', '', 1, 0, 0, 0)",
        ],
    );
    write(folder.join("coverart/paper-moons.jpg"), "x");
    write(folder.join("banners/paper-moons.jpg"), "x");
    write(
        home.join(".local/share/icons/hicolor/128x128/apps/lutris_paper-moons.png"),
        "x",
    );
    // An older one, with fewer columns, as a Flatpak.
    lutris(
        &home.join(".var/app/net.lutris.Lutris/data/lutris"),
        "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, installed INTEGER)",
        &["INSERT INTO games VALUES (9, 'Older', 'older', 1)"],
    );
    write(
        home.join(".var/app/net.lutris.Lutris/cache/lutris/coverart/older.jpg"),
        "x",
    );
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:/lutris");
    assert_eq!(computer.names(), ["Odd", "Older", "Paper Moons"]);
    let (_, game) = computer.game("Paper Moons");
    assert_eq!(game.played, Some(at(1_700_000_000)));
    assert_eq!(game.time, Some(Duration::from_mins(150)));
    assert!(game.cover.is_some() && game.hero.is_some() && game.icon.is_some());
    let (_, odd) = computer.game("Odd");
    assert_eq!((odd.played, odd.time, odd.cover), (None, None, None));
    assert!(computer.game("Older").1.cover.is_some());
    assert_eq!(
        computer.plays("Paper Moons"),
        ["lutris", "lutris:rungameid/1"]
    );
    assert_eq!(
        computer.plays("Older"),
        ["flatpak", "run", "net.lutris.Lutris", "lutris:rungameid/9"]
    );
    // It is read as it is: nothing of SQLite's is left beside it.
    let beside: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(beside.len(), 3, "{beside:?}");
}

const LUTRIS: &str =
    "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, installed INTEGER, hidden INTEGER)";

/// Lutris came to keep the games hidden in a category of its own, its
/// column left as it was.
#[test]
fn games_hidden_in_lutris_are_left_out() {
    let (tmp, home) = home();
    lutris(
        &home.join(".local/share/lutris"),
        LUTRIS,
        &[
            "INSERT INTO games VALUES (1, 'Shown', 1, 0), (2, 'Hidden', 1, 0), \
             (3, 'Shown again', 1, 1), (4, 'A favorite', 1, 0)",
            "CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT)",
            "CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER)",
            "INSERT INTO categories VALUES (1, 'favorite'), (2, '.hidden')",
            "INSERT INTO games_categories VALUES (4, 1), (2, 2), (NULL, 2)",
        ],
    );
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert_eq!(computer.names(), ["A favorite", "Shown", "Shown again"]);
}

/// Each Lutris numbers its own games from one.
#[test]
fn two_lutris_with_the_same_numbers_list_both_games() {
    let (tmp, home) = home();
    for (folder, name) in [
        (".local/share/lutris", "Here"),
        (".var/app/net.lutris.Lutris/data/lutris", "Boxed"),
    ] {
        let row = format!("INSERT INTO games VALUES (1, '{name}', 1, 0)");
        lutris(&home.join(folder), LUTRIS, &[&row]);
    }
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert_eq!(computer.names(), ["Boxed", "Here"]);
    assert_eq!(
        computer.plays("Boxed"),
        ["flatpak", "run", "net.lutris.Lutris", "lutris:rungameid/1"]
    );
    assert_eq!(computer.plays("Here"), ["lutris", "lutris:rungameid/1"]);
}

/// What only looks like a database, or asks for more than one holds, is
/// refused at once.
#[test]
fn a_hostile_lutris_database_is_refused() {
    // Rows made of nothing, each as large as SQLite lets them be.
    let view = "CREATE VIEW games AS SELECT 1 AS id, 1 AS installed, \
         CAST(zeroblob(900000000) AS TEXT) AS name";
    let (tmp, home_of) = home();
    lutris(&home_of.join(".local/share/lutris"), view, &[]);
    let computer = Computer::on(System::Linux, tmp, home_of);
    let _ = computer
        .app
        .navigate(computer.pane, &Location::parse("games:"));
    computer.until(|| computer.failed().is_some());
    // A column made up as it is read is none of the table's.
    let made_up = "CREATE TABLE games (id INTEGER PRIMARY KEY, installed INTEGER, \
         name TEXT GENERATED ALWAYS AS (CAST(zeroblob(900000000) AS TEXT)))";
    let (tmp, home) = home();
    lutris(
        &home.join(".local/share/lutris"),
        made_up,
        &["INSERT INTO games (id, installed) VALUES (1, 1)"],
    );
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert!(computer.names().is_empty());
}

/// A pipe called as the library is waits for nobody.
#[cfg(target_os = "linux")]
#[test]
fn a_pipe_called_as_a_library_is_refused() {
    let (tmp, home) = home();
    let folder = home.join(".local/share/lutris");
    std::fs::create_dir_all(&folder).unwrap();
    rustix::fs::mknodat(
        rustix::fs::CWD,
        folder.join("pga.db"),
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    let computer = Computer::on(System::Linux, tmp, home);
    computer
        .app
        .navigate(computer.pane, &Location::parse("games:"))
        .unwrap();
    computer.until(|| computer.failed().is_some());
}

/// A game in an archive's folder, and those `RetroArch` was told no core
/// for: listed, and said to need one rather than started.
#[test]
fn retroarch_s_archives_and_games_without_a_core() {
    let (tmp, home) = home();
    let roms = home.join("roms");
    std::fs::create_dir_all(&roms).unwrap();
    let whole = |name: &str| roms.join(name).to_str().unwrap().to_owned();
    let list = home.join(".config/retroarch/playlists/Console A.lpl");
    write(
        &list,
        serde_json::json!({ "default_core_path": "", "items": [
            { "path": whole("pack.zip#sub/a.rom"), "label": "Packed", "core_path": whole("x.so") },
            { "path": whole("b #2/c.rom"), "label": "Numbered", "core_path": whole("x.so") },
            { "path": whole("d.rom"), "label": "Coreless", "core_path": "DETECT" } ] })
        .to_string(),
    );
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert_eq!(computer.names(), ["Coreless", "Numbered", "Packed"]);
    let leads = |name: &str| {
        let workspace = computer.app.workspace.read();
        let pane = workspace.pane(computer.pane).unwrap();
        pane.location_of(computer.game(name).0)
    };
    assert_eq!(leads("Packed"), Some(Location::from_path(&roms)));
    assert_eq!(
        leads("Numbered"),
        Some(Location::from_path(roms.join("b #2")))
    );
    assert_eq!(
        computer.plays("Packed"),
        [
            "retroarch",
            "-L",
            &whole("x.so"),
            &whole("pack.zip#sub/a.rom")
        ]
    );
    let refused = computer.run("games.play", "Coreless").unwrap_err();
    assert!(refused.to_string().contains("core"), "{refused}");
    assert!(computer.started.lock().is_empty());
    assert_eq!(
        computer.starts("games.show_in_launcher", "Coreless"),
        ["retroarch"]
    );
}

#[test]
fn bottles_and_retroarch_s_games_start_by_their_own_programs() {
    let (tmp, home) = home();
    let bottles = home.join(".var/app/com.usebottles.bottles/data/bottles");
    write(
        bottles.join("library.yml"),
        "a1:\n  bottle:\n    name: Night Shift\n    path: Night-Shift\n  icon: com.x\n  id: q\n  name: 'Snow: $(fall)'\n  thumbnail: grid:cover.png\nb2:\n  bottle: {name: B, path: ../..}\n  name: --help\n",
    );
    write(bottles.join("bottles/Night-Shift/grids/cover.png"), "x");
    let retro = home.join(".config/retroarch");
    let rom = home.join("roms/moon & co.rom");
    write(&rom, "x");
    let core = home.join("cores/some_libretro.so");
    let playlist = serde_json::json!({
        "version": "1.5", "default_core_path": core.to_str().unwrap(),
        "items": [
            { "path": rom.to_str().unwrap(), "label": "Moon & Co", "core_path": "DETECT" },
            { "path": "relative.rom", "label": "Relative", "core_path": "DETECT" },
            { "path": rom.to_str().unwrap(), "label": "" } ] });
    write(retro.join("playlists/Console A.lpl"), playlist.to_string());
    write(retro.join("playlists/Old.lpl"), "lines\nof text\n");
    write(
        retro.join("thumbnails/Console A/Named_Boxarts/Moon _ Co.png"),
        "x",
    );
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert_eq!(computer.names(), ["Moon & Co", "Snow: $(fall)"]);
    assert!(
        computer
            .games()
            .iter()
            .all(|(.., game)| game.cover.is_some())
    );
    assert_eq!(
        computer.plays("Snow: $(fall)"),
        [
            "flatpak",
            "run",
            "--command=bottles-cli",
            "com.usebottles.bottles",
            "run",
            "-b",
            "Night Shift",
            "-p",
            "Snow: $(fall)"
        ]
    );
    assert_eq!(
        computer.plays("Moon & Co"),
        [
            "retroarch",
            "-L",
            core.to_str().unwrap(),
            rom.to_str().unwrap()
        ]
    );
}

/// Epic's launcher on Windows and a Mac, and Steam there: their layouts
/// read here, their programs started only there.
#[test]
fn windows_and_a_mac_s_libraries_are_read() {
    let item = |app: &str, name: &str, more: serde_json::Value| {
        let mut item = serde_json::json!({
            "AppName": app, "DisplayName": name, "CatalogNamespace": "ns", "CatalogItemId": "it",
            "AppCategories": ["public", "games"], "MainGameAppName": app, "InstallSize": 5 });
        item.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        item.to_string()
    };
    for (system, epic, steam) in [
        (
            System::Windows,
            "ProgramData/Epic/EpicGamesLauncher/Data/Manifests",
            "Program Files (x86)/Steam",
        ),
        (
            System::Mac,
            "Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests",
            "Library/Application Support/Steam",
        ),
    ] {
        let (tmp, home) = home();
        let steam = home.join(steam);
        library_folders(&steam, &[&steam]);
        install(&steam, 9_000_001, "Harbour Lights");
        let epic = home.join(epic);
        let none = serde_json::json!({});
        write(epic.join("A.item"), item("Fox", "Red Fox", none.clone()));
        let part = serde_json::json!({ "MainGameAppName": "Fox" });
        write(epic.join("B.item"), item("FoxMore", "More Fox", part));
        let engine = serde_json::json!({ "AppCategories": ["engines"] });
        write(epic.join("C.item"), item("Eng", "An engine", engine));
        let half = serde_json::json!({ "bIsIncompleteInstall": true });
        write(epic.join("D.item"), item("Half", "Half", half));
        write(epic.join("E.item"), item("a\"&b", "Bad id", none));
        write(epic.join("F.item"), "{");
        let computer = Computer::on(system, tmp, home);
        computer.show("games:");
        assert_eq!(computer.names(), ["Harbour Lights", "Red Fox"]);
        computer.run("games.play", "Red Fox").unwrap();
        computer.until(|| !computer.started.lock().is_empty());
        assert_eq!(
            computer.started.lock()[0].address.as_deref(),
            Some("com.epicgames.launcher://apps/ns%3Ait%3AFox?action=launch&silent=true")
        );
    }
}

/// The sidebar shows the place while a launcher has a library, and the
/// launchers can be shown one at a time where there are several.
#[test]
fn the_place_is_offered_while_there_is_a_library() {
    let (tmp, home) = home();
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert!(computer.names().is_empty());
    assert!(!computer.offered());

    let steam = computer.home.join(".local/share/Steam");
    library_folders(&steam, &[&steam]);
    install(&steam, 9_000_001, "Harbour Lights");
    computer.app.plugins.looked_at(&computer.app);
    computer.until(|| computer.offered());
    let trail = |location: &str| computer.app.trail(&Location::parse(location)).unwrap();
    assert!(trail("games:").toggles.is_empty(), "one launcher alone");

    write(
        computer.home.join(".local/share/bottles/library.yml"),
        "a1:\n  bottle: {name: Night, path: Night}\n  name: Snowfall\n",
    );
    computer.app.plugins.looked_at(&computer.app);
    computer.until(|| trail("games:").toggles.len() == 2);
    let steam_s = trail("games:/steam");
    assert_eq!(steam_s.crumbs.len(), 2);
    assert!(steam_s.toggles[0].on && !steam_s.toggles[1].on);
    assert_eq!(steam_s.toggles[0].location, Location::parse("games:"));
    computer.show("games:/bottles");
    assert_eq!(computer.names(), ["Snowfall"]);
    assert!(
        computer
            .app
            .navigate(computer.pane, &Location::parse("games:/nothing"))
            .is_err()
    );
}

/// What a launcher writes while the place is shown comes by itself: a
/// game installed, played, taken away. A game half written meanwhile keeps
/// its row until its launcher is done.
#[test]
fn the_place_follows_its_launchers() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    library_folders(&steam, &[&steam]);
    install(&steam, 9_000_001, "Harbour Lights");
    install(&steam, 9_000_002, "Lantern");
    played(&steam.join("userdata/77"), &[(9_000_001, 1_700_000_000, 5)]);
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    let (id, _) = computer.game("Harbour Lights");

    install(&steam, 9_000_003, "Paper Moons");
    std::fs::remove_file(steam.join("steamapps/appmanifest_9000002.acf")).unwrap();
    played(&steam.join("userdata/77"), &[(9_000_001, 1_700_000_900, 7)]);
    computer.until(|| computer.names() == ["Harbour Lights", "Paper Moons"]);
    computer.until(|| computer.game("Harbour Lights").1.time == Some(Duration::from_mins(7)));
    assert_eq!(computer.game("Harbour Lights").0, id, "its row is the same");
}

/// `whole` as it is while its launcher writes it.
fn cut(path: &Path) -> Vec<u8> {
    let whole = std::fs::read(path).unwrap();
    std::fs::write(path, &whole[..whole.len() / 2]).unwrap();
    whole
}

/// A library read while its launcher writes it keeps the games it had, on
/// every drive, with what was known of them; it is said once, and read
/// again when it is whole.
#[test]
fn a_library_cut_short_keeps_its_games_until_it_is_whole() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    let (drive, another) = (tmp.path().join("drive"), tmp.path().join("another"));
    library_folders(&steam, &[&steam, &drive]);
    install(&steam, 9_000_001, "Harbour Lights");
    install(&drive, 9_000_002, "Lantern");
    install(&another, 9_000_004, "Snowfall");
    let account = steam.join("userdata/77");
    played(&account, &[(9_000_002, 1_700_000_000, 5)]);
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    let both = ["Harbour Lights", "Lantern"];
    assert_eq!(computer.names(), both);

    // What was played, cut short: said to nobody, the times stand.
    cut(&account.join("config/localconfig.vdf"));
    install(&steam, 9_000_005, "Early Train");
    computer.until(|| computer.names().len() == 3);
    let time = || computer.game("Lantern").1.time;
    assert_eq!(time(), Some(Duration::from_mins(5)));

    cut(&steam.join("steamapps/libraryfolders.vdf"));
    computer.hears("could not be read");
    assert_eq!(computer.names(), ["Early Train", both[0], both[1]]);
    assert_eq!(computer.failed(), None);
    // Its drives are followed all the same.
    install(&drive, 9_000_003, "Paper Moons");
    computer.until(|| computer.names().len() == 4);
    assert!(computer.said().is_empty(), "said once");

    library_folders(&steam, &[&steam, &drive, &another]);
    computer.until(|| computer.names().len() == 5);
}

/// Heroic's stores and `RetroArch`'s playlists each stand alone: one being
/// written keeps its games, and holds back no other's.
#[test]
fn a_store_or_a_playlist_cut_short_keeps_its_games() {
    let (tmp, home) = home();
    let heroic = home.join(".config/heroic");
    let gog = heroic.join("gog_store/installed.json");
    let folder = home.join("Games/quiet harbour");
    write(
        &gog,
        serde_json::json!({ "installed": [
            { "appName": "1234", "install_path": folder.to_str().unwrap() } ] })
        .to_string(),
    );
    let offered = heroic.join("store_cache/gog_library.json");
    write(
        &offered,
        serde_json::json!({ "games": [ { "app_name": "1234", "title": "Quiet Harbour" } ] })
            .to_string(),
    );
    let own = |titles: &[&str]| {
        let games: Vec<_> = titles
            .iter()
            .map(|title| serde_json::json!({ "app_name": title, "title": title }))
            .collect();
        write(
            heroic.join("sideload_apps/library.json"),
            serde_json::json!({ "games": games }).to_string(),
        );
    };
    own(&["One"]);
    let playlist = |name: &str, label: &str| {
        let path = home.join(".config/retroarch/playlists").join(name);
        let rom = home.join(format!("roms/{label}.rom"));
        let list = serde_json::json!({ "default_core_path": "/cores/x_libretro.so",
            "items": [ { "path": rom.to_str().unwrap(), "label": label } ] });
        write(&path, list.to_string());
        path
    };
    let moon = playlist("A.lpl", "Moon");
    let computer = Computer::on(System::Linux, tmp, home.clone());
    computer.show("games:");
    assert_eq!(computer.names(), ["Moon", "One", "Quiet Harbour"]);

    // Its titles alone: the name known stands, and nothing is said.
    cut(&offered);
    own(&["One", "Two"]);
    computer.until(|| computer.names().len() == 4);
    assert_eq!(computer.names(), ["Moon", "One", "Quiet Harbour", "Two"]);
    assert!(computer.said().is_empty());

    cut(&gog);
    cut(&moon);
    playlist("B.lpl", "Tide");
    computer.until(|| computer.names().len() == 5);
    assert_eq!(
        computer.names(),
        ["Moon", "One", "Quiet Harbour", "Tide", "Two"]
    );
    computer.hears("could not be read");
}

/// A place whose only library is damaged says so for as long as it is,
/// however long that is.
#[test]
fn a_damaged_library_stays_an_error() {
    let (tmp, home) = home();
    write(home.join(".local/share/lutris/pga.db"), [7; 4096]);
    let within = Duration::from_millis(400);
    let computer = Computer::waiting(System::Linux, tmp, home, within);
    computer
        .app
        .navigate(computer.pane, &Location::parse("games:"))
        .unwrap();
    computer.until(|| computer.failed().is_some());
    let until = std::time::Instant::now() + within * 3;
    while std::time::Instant::now() < until {
        computer.app.pump();
        assert!(computer.failed().is_some(), "it went by itself");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Two Steams that share a drive: its games are started by the same one
/// each time, the system's before a Flatpak's.
#[test]
fn a_drive_two_steams_share_is_the_first_one_s() {
    for _ in 0..12 {
        let (tmp, home) = home();
        let drive = tmp.path().join("drive");
        install(&drive, 9_000_001, "Shared");
        for steam in [
            ".local/share/Steam",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ] {
            let steam = home.join(steam);
            library_folders(&steam, &[&steam, &drive]);
        }
        let computer = Computer::on(System::Linux, tmp, home);
        computer.show("games:");
        assert_eq!(computer.names(), ["Shared"]);
        assert_eq!(
            computer.plays("Shared"),
            ["steam", "steam://rungameid/9000001"]
        );
    }
}

/// The place is shown in its own view, where a folder is shown in the
/// pane's; opening a game plays it; its sorts are said in its own words.
#[test]
fn the_place_says_how_it_is_shown() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    library_folders(&steam, &[&steam]);
    install(&steam, 9_000_001, "Harbour Lights");
    let computer = Computer::on(System::Linux, tmp, home);
    let folder = Location::from_path(&computer.home);
    let view = || {
        let workspace = computer.app.workspace.read();
        let pane = workspace.pane(computer.pane).unwrap();
        pane.place_view().map(ToString::to_string)
    };
    for place in ["games:", "games:/steam"] {
        computer.show(place);
        assert_eq!(view().as_deref(), Some(skwir_core::games::VIEW));
        let opens = computer.app.opens_with(computer.pane).unwrap();
        assert_eq!(&*opens.name, "games.play");
        let sorts = computer.app.criteria(&Location::parse(place)).unwrap();
        let said: Vec<String> = sorts.iter().map(|sort| sort.title.english()).collect();
        assert_eq!(said, ["Name", "Last played", "Play time", "Size"]);
    }
    computer.app.navigate(computer.pane, &folder).unwrap();
    assert_eq!(view(), None);
    assert!(computer.app.opens_with(computer.pane).is_none());
    assert!(computer.app.criteria(&folder).is_none());
}

/// One game at a time is played, of those of the place alone.
#[test]
fn playing_asks_for_one_game() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    library_folders(&steam, &[&steam]);
    install(&steam, 9_000_001, "Harbour Lights");
    install(&steam, 9_000_002, "Lantern");
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    let play = |args: serde_json::Value| {
        computer
            .app
            .dispatch(&Invocation::with_args("games.play", &args))
    };
    assert!(play(serde_json::json!({})).is_err(), "none is selected");
    let ids: Vec<EntryId> = computer.games().iter().map(|(_, id, _)| *id).collect();
    assert!(play(serde_json::json!({ "ids": ids })).is_err());
    let select = Invocation::with_args("select", &serde_json::json!({ "names": ["Lantern"] }));
    computer.app.dispatch(&select).unwrap();
    play(serde_json::json!({})).unwrap();
    computer.until(|| computer.started.lock().len() == 1);
    // Its menu, answered from memory.
    let menu = |args: serde_json::Value| {
        let answer = computer
            .app
            .dispatch(&Invocation::with_args("games.menu", &args));
        let Ok(Outcome::Value(answer)) = answer else {
            panic!("a menu answers items");
        };
        let items = answer["items"].as_array().unwrap().clone();
        items.len()
    };
    assert_eq!(menu(serde_json::json!({})), 4);
    assert_eq!(menu(serde_json::json!({ "ids": ids })), 1);
    computer.run("games.show_files", "Harbour Lights").unwrap();
    assert_eq!(
        computer
            .app
            .pane_location(computer.pane)
            .and_then(|at| at.path()),
        Some(steam.join("steamapps/common/game 9000001"))
    );
    assert_eq!(menu(serde_json::json!({})), 0, "elsewhere there is none");
}

/// Hundreds of games are listed at once.
#[test]
fn a_large_library_is_listed_promptly() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    library_folders(&steam, &[&steam]);
    for n in 0..1500 {
        install(&steam, 9_100_000 + n, &format!("Game {n}"));
        let folder = steam.join(format!("appcache/librarycache/{}", 9_100_000 + n));
        write(folder.join("ab/library_600x900.jpg"), "x");
    }
    let computer = Computer::on(System::Linux, tmp, home);
    let began = std::time::Instant::now();
    computer.show("games:");
    let took = began.elapsed();
    assert_eq!(computer.names().len(), 1500);
    assert!(
        computer
            .games()
            .iter()
            .all(|(.., game)| game.cover.is_some())
    );
    eprintln!("1,500 games listed in {took:?}");
    assert!(took < Duration::from_secs(10), "{took:?}");
}

/// The account's collections, as Steam keeps them on this disk: a list of
/// names, each with what it holds, the collection a text of its own.
fn collections(account: &Path, hidden: Option<&[u32]>) {
    let held = |id: &str, games: &[u32]| {
        let value = serde_json::json!({ "id": id, "name": "", "added": games, "removed": [] });
        serde_json::json!({
            "key": format!("user-collections.{id}"), "timestamp": 1_700_000_000,
            "value": value.to_string(), "version": "12", "conflictResolutionMethod": "custom",
        })
    };
    let entry = |held: serde_json::Value| serde_json::json!([held["key"], held]);
    let hidden = hidden.map_or_else(
        || {
            serde_json::json!({ "key": "user-collections.hidden", "timestamp": 1_700_000_001,
                "is_deleted": true, "version": "13" })
        },
        |hidden| held("hidden", hidden),
    );
    let all = serde_json::json!([
        entry(held("favorite", &[9_000_001, 9_000_002])),
        entry(hidden),
        ["showcases.x", { "key": "showcases.x", "timestamp": 1, "value": "{", "version": "1" }],
    ]);
    write(
        account.join("config/cloudstorage/cloud-storage-namespace-1.json"),
        all.to_string(),
    );
}

/// `localconfig.vdf` with the games of others the account hid.
fn hidden_here(account: &Path, hidden: &[u32]) {
    let value = serde_json::json!({ "hidden": { "id": "hidden", "added": hidden, "removed": [] } });
    let value = value.to_string().replace('"', "\\\"");
    write(
        account.join("config/localconfig.vdf"),
        format!(
            "\"UserLocalConfigStore\" {{ \"streaming_v2\" {{ \"SharedAuth\" \"secret\" }} \
             \"WebStorage\" {{ \"other\" \"{{\" \"user-collections\" \"{value}\" }} }}"
        ),
    );
}

/// What an older Steam said of each game.
fn hidden_before(account: &Path, hidden: &[u32]) {
    let mut apps = String::new();
    for id in hidden {
        let _ = write!(apps, "\"{id}\" {{ \"tags\" {{ }} \"Hidden\" \"1\" }} ");
    }
    write(
        account.join("7/remote/sharedconfig.vdf"),
        format!(
            "\"UserRoamingConfigStore\" {{ \"Software\" {{ \"Valve\" {{ \"Steam\" {{ \"Apps\" \
             {{ {apps} \"9000009\" {{ \"Hidden\" \"0\" }} }} }} }} }} }}"
        ),
    );
}

/// Hidden in Steam, a game is not listed: Steam's own by the collection its
/// cloud keeps, those of others by this computer's; what is hidden or shown
/// meanwhile follows. A file cut short hides and shows nothing.
#[test]
fn games_hidden_in_steam_are_left_out() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    library_folders(&steam, &[&steam]);
    for (id, name) in [(9_000_001, "One"), (9_000_002, "Two"), (9_000_009, "Nine")] {
        install(&steam, id, name);
    }
    let account = steam.join("userdata/77");
    hidden_here(&account, &[0x9000_0002]);
    // Out of date since Steam keeps collections.
    hidden_before(&account, &[9_000_009]);
    collections(&account, Some(&[9_000_002]));
    let others = [
        (0x9000_0001, "Lantern", false),
        (0x9000_0002, "Hidden now", false),
        (0x9000_0003, "Hidden before", true),
    ];
    shortcuts(&account, &others);
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert_eq!(computer.names(), ["Lantern", "Nine", "One"]);

    // Cut short while Steam writes them: as they were.
    let file = account.join("config/cloudstorage/cloud-storage-namespace-1.json");
    cut(&file);
    install(&steam, 9_000_003, "Three");
    computer.hears("Steam could not be read");
    assert_eq!(computer.names(), ["Lantern", "Nine", "One", "Three"]);
    collections(&account, Some(&[9_000_001]));
    computer.until(|| computer.names() == ["Lantern", "Nine", "Three", "Two"]);
    cut(&account.join("config/localconfig.vdf"));
    std::fs::remove_file(steam.join("steamapps/appmanifest_9000003.acf")).unwrap();
    computer.until(|| computer.names() == ["Lantern", "Nine", "Two"]);

    // None hidden any more.
    collections(&account, None);
    hidden_here(&account, &[]);
    let all = ["Hidden now", "Lantern", "Nine", "One", "Two"];
    computer.until(|| computer.names() == all);
    // Hidden again, then in a way not known: none is.
    collections(&account, Some(&[9_000_001]));
    computer.until(|| !computer.names().contains(&"One".to_owned()));
    write(&file, "{\"version\": 2}");
    computer.until(|| computer.names() == all);
}

/// Before Steam had collections, each game said it was hidden.
#[test]
fn games_hidden_in_an_older_steam_are_left_out() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    library_folders(&steam, &[&steam]);
    install(&steam, 9_000_001, "One");
    install(&steam, 9_000_002, "Two");
    install(&steam, 9_000_009, "Nine");
    let account = steam.join("userdata/77");
    played(&account, &[]);
    hidden_before(&account, &[9_000_002]);
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert_eq!(computer.names(), ["Nine", "One"]);
    hidden_before(&account, &[9_000_001]);
    computer.until(|| computer.names() == ["Nine", "Two"]);
}

/// Hidden in Heroic, a game is not listed, whichever store it is from; its
/// settings cut short hide and show nothing.
#[test]
fn games_hidden_in_heroic_are_left_out() {
    let (tmp, home) = home();
    let heroic = home.join(".config/heroic");
    let game = |id: &str, name: &str| {
        serde_json::json!({ "app_name": id, "title": name, "runner": "sideload",
            "is_installed": true, "install": {} })
    };
    let library = serde_json::json!({ "games": [game("a", "Seen"), game("b", "Unseen")] });
    write(
        heroic.join("sideload_apps/library.json"),
        library.to_string(),
    );
    let settings = heroic.join("store/config.json");
    let hides = |id: &str| {
        let hidden = serde_json::json!([{ "appName": id, "title": "x" }]);
        serde_json::json!({ "userInfo": { "user": "nobody" }, "games": { "hidden": hidden } })
            .to_string()
    };
    write(&settings, hides("b"));
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    assert_eq!(computer.names(), ["Seen"]);
    cut(&settings);
    computer.hears("Heroic could not be read");
    assert_eq!(computer.names(), ["Seen"]);
    write(&settings, hides("a"));
    computer.until(|| computer.names() == ["Unseen"]);
    // Written in a way not known, it hides none.
    write(&settings, "{\"games\": {\"hidden\": \"a\"}}");
    computer.until(|| computer.names() == ["Seen", "Unseen"]);
}

/// What Epic's launcher says of a game, cut short while it writes it, keeps
/// the game as it was; the file gone, the game is gone.
#[test]
fn a_game_of_epic_s_cut_short_stays_until_it_is_whole() {
    let (tmp, home) = home();
    let epic = home.join("ProgramData/Epic/EpicGamesLauncher/Data/Manifests");
    let item = |id: &str, name: &str| {
        serde_json::json!({ "AppName": id, "DisplayName": name, "CatalogNamespace": "ns",
            "CatalogItemId": "it", "MainGameAppName": id, "AppCategories": ["games"] })
        .to_string()
    };
    // Named by the installation, not by the game.
    write(epic.join("0A1B.item"), item("Fox", "Red Fox"));
    write(epic.join("2C3D.item"), item("Owl", "Grey Owl"));
    let computer = Computer::on(System::Windows, tmp, home);
    computer.show("games:");
    let both = ["Grey Owl", "Red Fox"];
    assert_eq!(computer.names(), both);
    cut(&epic.join("0A1B.item"));
    write(epic.join("4E5F.item"), item("Elk", "Elk"));
    computer.until(|| computer.names().len() == 3);
    assert_eq!(computer.names(), ["Elk", "Grey Owl", "Red Fox"]);
    // Emptied, then whole, by another name.
    write(epic.join("0A1B.item"), "");
    std::fs::remove_file(epic.join("4E5F.item")).unwrap();
    computer.until(|| computer.names() == both);
    write(epic.join("0A1B.item"), item("Fox", "Red Fox 2"));
    computer.until(|| computer.names() == ["Grey Owl", "Red Fox 2"]);
    std::fs::remove_file(epic.join("0A1B.item")).unwrap();
    computer.until(|| computer.names() == ["Grey Owl"]);
}

/// Whether the plugin, off, is offered on a computer whose home is `home`.
fn is_offered(tmp: &Path, home: &Path) -> bool {
    use skwir_core::app::{App, AppConfig};
    let mut config = AppConfig::ephemeral(tmp.join("cache"));
    config.settings_path = Some(tmp.join("settings.toml"));
    config.state_path = Some(tmp.join("state.toml"));
    // Asked how much of Skwir to use before, and kept it all.
    let kept = "[core]\nlater_plugins = true\n[plugin_groups.tools]\nenabled = true\n";
    write(tmp.join("settings.toml"), kept);
    let app = App::new(config).unwrap();
    app.plugins.take_stock(&app, "0.11.0");
    let of = Machine::at(System::Linux, home);
    let plugin = GamesPlugin::of(of, std::sync::Arc::new(|_, _| Ok(())));
    app.plugins.add(std::sync::Arc::new(plugin), &app);
    app.plugins.found_all(&app);
    let window = app.workspace.read().active_window_id();
    app.set_window_focused(window, true);
    assert!(app.scheduler.wait_idle(COMES_WITHIN));
    assert!(!app.plugins.is_enabled("games"));
    let asked = app.take_notifications();
    let owner = Some(skwir_core::plugin::SUGGESTION_OWNER);
    asked.iter().any(|said| said.owner.as_deref() == owner)
}

/// It is offered where a game is that the place would list: not for a
/// launcher alone, nor for games hidden in it.
#[test]
fn the_plugin_is_offered_where_a_game_is() {
    let (tmp, home) = home();
    assert!(!is_offered(tmp.path(), &home), "no launcher");
    let steam = home.join(".local/share/Steam");
    let drive = tmp.path().join("drive");
    library_folders(&steam, &[&steam, &drive]);
    let account = steam.join("userdata/7");
    played(&account, &[]);
    assert!(!is_offered(tmp.path(), &home), "nothing installed");
    shortcuts(&account, &[(5, "Kept Quiet", true)]);
    assert!(!is_offered(tmp.path(), &home), "hidden");
    install(&drive, 9_000_001, "Harbour Lights");
    assert!(is_offered(tmp.path(), &home), "on another drive");
}

/// A game added by hand starts though the folder written for it is gone.
#[test]
fn a_game_added_by_hand_starts_whatever_its_folder() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    library_folders(&steam, &[&steam]);
    let account = steam.join("userdata/7");
    played(&account, &[]);
    shortcuts(&account, &[(5, "Paper Boats", false)]);
    let computer = Computer::on(System::Linux, tmp, home);
    computer.show("games:");
    let run = 5_u64 << 32 | 0x0200_0000;
    assert_eq!(
        computer.plays("Paper Boats"),
        ["steam".to_owned(), format!("steam://rungameid/{run}")]
    );
}

/// The place is off until it is asked for.
#[test]
fn the_plugin_starts_off() {
    use skwir_core::plugin::Plugin as _;
    let (_tmp, home) = home();
    let of = Machine::at(System::Linux, &home);
    let plugin = GamesPlugin::of(of, std::sync::Arc::new(|_, _| Ok(())));
    assert!(!plugin.enabled_by_default());
}
