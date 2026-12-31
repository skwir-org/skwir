//! A computer of a test's own, and the files its launchers write.

// Each test file that includes this module uses a part of it.
#![allow(dead_code)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use parking_lot::Mutex;
use skwir_core::app::{App, AppConfig};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::entry::EntryId;
use skwir_core::games::Game;
use skwir_core::location::Location;
use skwir_core::workspace::PaneId;
use skwir_plugin_games::GamesPlugin;
use skwir_plugin_games::machine::{Machine, System};
use skwir_plugin_games::start::Start;

/// How long a test waits for what must come.
pub const COMES_WITHIN: Duration = Duration::from_secs(12);

pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) {
    let path = path.as_ref();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// A computer of a test's own: its home, the app looking at it, and what
/// was started on it.
pub struct Computer {
    pub app: Arc<App>,
    pub pane: PaneId,
    pub started: Arc<Mutex<Vec<Start>>>,
    pub home: PathBuf,
    _tmp: tempfile::TempDir,
}

/// The home a test fills before its app looks.
pub fn home() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    (tmp, home)
}

impl Computer {
    pub fn on(system: System, tmp: tempfile::TempDir, home: PathBuf) -> Computer {
        Computer::waiting(system, tmp, home, Duration::from_secs(10))
    }

    /// One whose libraries are waited for `within` at most.
    pub fn waiting(
        system: System,
        tmp: tempfile::TempDir,
        home: PathBuf,
        within: Duration,
    ) -> Computer {
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let started: Arc<Mutex<Vec<Start>>> = Arc::default();
        let starts = Arc::clone(&started);
        let plugin = GamesPlugin::of(
            Machine::at(system, &home),
            Arc::new(move |start, _failed| {
                starts.lock().push(start.clone());
                Ok(())
            }),
        )
        .answers_within(within);
        app.plugins.add(Arc::new(plugin), &app);
        // Off until it is asked for.
        assert!(app.plugins.set_enabled("games", true, &app));
        let pane = app.workspace.read().active_id();
        Computer {
            app,
            pane,
            started,
            home,
            _tmp: tmp,
        }
    }

    /// Open `location`, not waiting for what is there.
    pub fn go(&self, location: &str) {
        self.app
            .navigate(self.pane, &Location::parse(location))
            .unwrap();
    }

    /// Whether the listing is whole.
    pub fn is_whole(&self) -> bool {
        let workspace = self.app.workspace.read();
        let pane = workspace.pane(self.pane).unwrap();
        pane.listing.is_complete()
    }

    /// Whether the sidebar shows the place.
    pub fn offered(&self) -> bool {
        let places = self.app.registry.places.all();
        places
            .iter()
            .any(|place| &*place.location.scheme == "games")
    }

    #[track_caller]
    pub fn show(&self, location: &str) {
        self.go(location);
        assert!(self.app.pump_until_complete(self.pane, COMES_WITHIN));
    }

    /// The games listed, by their names, each with its row.
    pub fn games(&self) -> Vec<(String, EntryId, Game)> {
        let workspace = self.app.workspace.read();
        let pane = workspace.pane(self.pane).unwrap();
        let mut games: Vec<_> = pane
            .unfiltered_order()
            .iter()
            .filter_map(|id| pane.entry(*id))
            .map(|entry| {
                let game = Game::of(&entry.metadata).expect("every row is a game's");
                (entry.name.to_string_lossy().into_owned(), entry.id, game)
            })
            .collect();
        games.sort_by(|a, b| a.0.cmp(&b.0));
        games
    }

    pub fn names(&self) -> Vec<String> {
        self.games().into_iter().map(|(name, ..)| name).collect()
    }

    #[track_caller]
    pub fn game(&self, name: &str) -> (EntryId, Game) {
        let (_, id, game) = self
            .games()
            .into_iter()
            .find(|(one, ..)| one == name)
            .unwrap_or_else(|| panic!("{name} is not listed"));
        (id, game)
    }

    pub fn run(&self, command: &str, name: &str) -> anyhow::Result<Outcome> {
        let (id, _) = self.game(name);
        self.app.dispatch(&Invocation::with_args(
            command,
            &serde_json::json!({ "pane": self.pane, "ids": [id] }),
        ))
    }

    /// What playing `name` starts.
    pub fn plays(&self, name: &str) -> Vec<String> {
        self.starts("games.play", name)
    }

    pub fn starts(&self, command: &str, name: &str) -> Vec<String> {
        self.run(command, name).unwrap();
        self.until(|| !self.started.lock().is_empty());
        let start = self.started.lock().remove(0);
        std::iter::once(&start.program)
            .chain(&start.args)
            .map(|part| part.to_str().unwrap().to_owned())
            .collect()
    }

    #[track_caller]
    pub fn until(&self, so: impl Fn() -> bool) {
        assert!(self.comes(so), "it never came");
    }

    pub fn comes(&self, so: impl Fn() -> bool) -> bool {
        let deadline = std::time::Instant::now() + COMES_WITHIN;
        while std::time::Instant::now() < deadline {
            self.app.pump();
            if so() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    /// Why the place could not be listed, while it says so.
    pub fn failed(&self) -> Option<String> {
        let workspace = self.app.workspace.read();
        let pane = workspace.pane(self.pane).unwrap();
        pane.listing.error().map(ToString::to_string)
    }

    /// Wait for a message that holds `words`.
    #[track_caller]
    pub fn hears(&self, words: &str) {
        self.until(|| self.said().iter().any(|said| said.contains(words)));
    }

    /// What was said to the user meanwhile.
    pub fn said(&self) -> Vec<String> {
        self.app
            .take_notifications()
            .into_iter()
            .map(|said| said.text.to_string())
            .collect()
    }
}

pub fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

pub fn quoted(path: &Path) -> String {
    path.to_str().unwrap().replace('\\', "\\\\")
}

pub fn manifest(id: u32, name: &str, folder: &str, flags: u32) -> String {
    format!(
        "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{folder}\"\n\t\"SizeOnDisk\"\t\t\"{}\"\n\t\"UserConfig\"\n\t{{\n\t}}\n}}\n",
        u64::from(id) * 1000
    )
}

/// Put a game in the library folder `folder`.
pub fn install(folder: &Path, id: u32, name: &str) {
    let within = format!("game {id}");
    write(
        folder.join(format!("steamapps/appmanifest_{id}.acf")),
        manifest(id, name, &within, 4),
    );
    std::fs::create_dir_all(folder.join("steamapps/common").join(within)).unwrap();
}

pub fn library_folders(steam: &Path, folders: &[&Path]) {
    let mut text = String::from("\"libraryfolders\"\n{\n");
    for (n, folder) in folders.iter().enumerate() {
        let _ = writeln!(
            text,
            "\t\"{n}\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"apps\"\n\t\t{{\n\t\t}}\n\t}}",
            quoted(folder)
        );
    }
    text.push_str("}\n");
    write(steam.join("steamapps/libraryfolders.vdf"), text);
}

pub fn played(account: &Path, games: &[(u32, u64, u64)]) {
    let mut apps = String::new();
    for (id, last, minutes) in games {
        let _ = writeln!(
            apps,
            "\"{id}\" {{ \"LastPlayed\" \"{last}\" \"Playtime\" \"{minutes}\" }}"
        );
    }
    write(
        account.join("config/localconfig.vdf"),
        format!(
            "\"UserLocalConfigStore\" {{ \"Software\" {{ \"Valve\" {{ \"Steam\" {{ \"apps\" {{ {apps} }} }} }} }} }}"
        ),
    );
}

/// `shortcuts.vdf` with the games of others: a number, a name, hidden.
pub fn shortcuts(account: &Path, games: &[(u32, &str, bool)]) {
    let games: Vec<_> = games
        .iter()
        .map(|(id, name, hidden)| (*id, *name, *hidden, ""))
        .collect();
    shortcuts_pictured(account, &games);
}

/// [`shortcuts`], each with its icon.
pub fn shortcuts_pictured(account: &Path, games: &[(u32, &str, bool, &str)]) {
    let mut bytes = b"\x00shortcuts\x00".to_vec();
    for (n, (id, name, hidden, icon)) in games.iter().enumerate() {
        bytes.extend(format!("\0{n}\0").as_bytes());
        bytes.extend(b"\x02appid\x00");
        bytes.extend(id.to_le_bytes());
        bytes.extend(format!("\x01AppName\0{name}\0").as_bytes());
        bytes.extend(b"\x01Exe\x00\"/opt/x/run\"\x00");
        // Moved since: the game starts all the same.
        bytes.extend(b"\x01StartDir\x00\"/opt/x gone/\"\x00");
        bytes.extend(format!("\x01icon\0{icon}\0").as_bytes());
        bytes.extend(b"\x02IsHidden\x00");
        bytes.extend(u32::from(*hidden).to_le_bytes());
        bytes.extend(b"\x02LastPlayTime\x00");
        bytes.extend(1_700_000_000_u32.to_le_bytes());
        bytes.extend(b"\x00tags\x00\x08\x08");
    }
    bytes.extend(b"\x08\x08");
    write(account.join("config/shortcuts.vdf"), bytes);
}
