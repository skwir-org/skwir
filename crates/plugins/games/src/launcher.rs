//! The launchers whose games are listed, and a game as each says it.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde::Deserialize as _;
use skwir_core::cancel::CancelToken;
use skwir_core::entry::{Entry, EntryId, EntryKind, Provenance, Value, keys};
use skwir_core::games::{self, Art};
use skwir_core::location::Location;
use skwir_core::words;

use crate::machine::{Source, Way};

/// A launcher read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Launcher {
    Steam,
    Heroic,
    Lutris,
    Bottles,
    RetroArch,
    Epic,
}

/// Whether the file `name` is one of `extension`, in whatever case.
pub(crate) fn has_extension(name: &str, extension: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .is_some_and(|own| own.eq_ignore_ascii_case(extension))
}

impl Launcher {
    pub const ALL: [Launcher; 6] = [
        Launcher::Steam,
        Launcher::Heroic,
        Launcher::Lutris,
        Launcher::Bottles,
        Launcher::RetroArch,
        Launcher::Epic,
    ];

    /// Its id: what `games:/<id>` and a game's id name it by.
    pub fn id(self) -> &'static str {
        match self {
            Launcher::Steam => "steam",
            Launcher::Heroic => "heroic",
            Launcher::Lutris => "lutris",
            Launcher::Bottles => "bottles",
            Launcher::RetroArch => "retroarch",
            Launcher::Epic => "epic",
        }
    }

    pub fn parse(id: &str) -> Option<Launcher> {
        Launcher::ALL.into_iter().find(|one| one.id() == id)
    }

    /// Its own name, in every language.
    pub fn name(self) -> &'static str {
        match self {
            Launcher::Steam => "Steam",
            Launcher::Heroic => "Heroic",
            Launcher::Lutris => "Lutris",
            Launcher::Bottles => "Bottles",
            Launcher::RetroArch => "RetroArch",
            Launcher::Epic => "Epic Games",
        }
    }

    /// The place its games are listed in alone.
    pub fn location(self) -> Location {
        Location::new(games::SCHEME, format!("/{}", self.id()))
    }

    /// The program that starts it, looked for in `PATH`.
    pub(crate) fn program(self) -> &'static str {
        match self {
            Launcher::Steam => "steam",
            Launcher::Heroic => "heroic",
            Launcher::Lutris => "lutris",
            Launcher::Bottles => "bottles",
            Launcher::RetroArch => "retroarch",
            Launcher::Epic => "EpicGamesLauncher",
        }
    }

    /// What it keeps in its folder once it has a library.
    pub(crate) fn marks(self) -> &'static [&'static str] {
        match self {
            Launcher::Steam => &["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"],
            Launcher::Heroic => &[
                "legendaryConfig/legendary/installed.json",
                "gog_store/installed.json",
                "nile_config/nile/installed.json",
                "sideload_apps/library.json",
            ],
            Launcher::Lutris => &["pga.db"],
            Launcher::Bottles => &["library.yml"],
            Launcher::RetroArch => &["playlists"],
            Launcher::Epic => &["."],
        }
    }

    /// Whether the file `name` of a folder called `folder` is one a library
    /// of its is read from: what of the folders followed is worth reading
    /// again.
    fn reads(self, folder: &str, name: &str) -> bool {
        match self {
            Launcher::Steam => {
                name.starts_with("appmanifest_") && has_extension(name, "acf")
                    || matches!(
                        name,
                        "libraryfolders.vdf"
                            | "localconfig.vdf"
                            | "shortcuts.vdf"
                            | "sharedconfig.vdf"
                            | crate::steam::COLLECTIONS
                    )
            }
            Launcher::Heroic => {
                matches!(name, "installed.json" | "library.json" | "timestamp.json")
                    || name.ends_with("_library.json")
                    // Its stores' logins are in files of the same name.
                    || (folder, name) == ("store", "config.json")
            }
            Launcher::Lutris => name == "pga.db",
            Launcher::Bottles => name == "library.yml",
            Launcher::RetroArch => has_extension(name, "lpl"),
            Launcher::Epic => has_extension(name, "item"),
        }
    }

    /// Whether `path` is a file some library is read from.
    pub(crate) fn any_reads(path: &Path) -> bool {
        let name = path.file_name().and_then(|name| name.to_str());
        let folder = path
            .parent()
            .and_then(|folder| folder.file_name()?.to_str());
        let folder = folder.unwrap_or_default();
        name.is_some_and(|name| Launcher::ALL.into_iter().any(|one| one.reads(folder, name)))
    }
}

/// What starting a game takes, each part checked as it was read: an id is
/// digits or plain letters, a path is whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Run {
    /// An address of the launcher's own (`steam://rungameid/7`).
    Address(String),
    /// A program of a bottle, by its name.
    InBottle { bottle: String, program: String },
    /// A game of `RetroArch`'s, played by a core.
    ByCore { core: PathBuf, content: PathBuf },
    /// One `RetroArch` was told no core for: it asks for one itself.
    NoCore,
}

/// A picture of a game's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    Cover,
    Hero,
    Icon,
}

/// A game a launcher installed.
#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub source: Arc<Source>,
    /// What its launcher knows it by, unique among the launcher's.
    pub key: String,
    /// The file that says it, by its name, where each game has one.
    pub file: Option<String>,
    pub name: String,
    pub run: Run,
    /// Its page in the launcher, an address of its own; none where the
    /// launcher is only started.
    pub page: Option<String>,
    /// Where it is installed.
    pub folder: Option<PathBuf>,
    /// The user added it to its launcher by hand: what `folder` says is
    /// what they wrote, and it may start whether that is there or not.
    pub by_hand: bool,
    pub size: Option<u64>,
    pub played: Option<SystemTime>,
    pub time: Option<Duration>,
    pub cover: Option<Art>,
    pub hero: Option<Art>,
    pub icon: Option<PathBuf>,
    /// Its pictures outside its launcher's own folder, on any drive: not
    /// looked at yet (`Part::Pictures`).
    pub elsewhere: Vec<(Picture, PathBuf)>,
}

impl Game {
    /// A game known by its key and name alone.
    pub fn new(source: &Arc<Source>, key: impl Into<String>, name: &str, run: Run) -> Game {
        Game {
            source: Arc::clone(source),
            key: key.into(),
            file: None,
            name: name.to_owned(),
            run,
            page: None,
            folder: None,
            by_hand: false,
            size: None,
            played: None,
            time: None,
            cover: None,
            hero: None,
            icon: None,
            elsewhere: Vec::new(),
        }
    }

    /// Its `picture` is the file at `path`, if there is one: looked for
    /// now in its launcher's own folder. Anywhere else it may be on a drive
    /// that does not answer, which must not hold back its library: it is
    /// looked for apart.
    pub fn pictured(&mut self, picture: Picture, path: PathBuf) {
        if path.starts_with(&self.source.root) {
            self.show_as(picture, art(path));
        } else {
            self.elsewhere.push((picture, path));
        }
    }

    /// Its `picture` is `found`, where it has none yet.
    pub fn show_as(&mut self, picture: Picture, found: Option<Art>) {
        match picture {
            Picture::Cover => self.cover = self.cover.take().or(found),
            Picture::Hero => self.hero = self.hero.take().or(found),
            Picture::Icon => self.icon = self.icon.take().or(found.map(|art| art.path)),
        }
    }

    pub fn launcher(&self) -> Launcher {
        self.source.launcher
    }

    /// The same each time it is found, whatever else is. One found in two
    /// libraries of a launcher is one game, but where the launcher numbers
    /// its games itself: each library then has a first game of its own.
    pub fn id(&self) -> EntryId {
        let mut hash = Hash::default();
        hash.add(self.launcher().id().as_bytes());
        if matches!(self.launcher(), Launcher::Lutris | Launcher::Bottles) {
            hash.add(self.source.root.as_os_str().as_encoded_bytes());
        }
        hash.add(b"/");
        hash.add(self.key.as_bytes());
        EntryId::place(hash.0)
    }

    /// Its row.
    pub fn entry(&self) -> Entry {
        let mut entry = Entry::new(self.id(), self.name.as_str(), EntryKind::Directory);
        let launcher = self.launcher();
        games::Game {
            launcher: launcher.id().into(),
            launcher_name: launcher.name().into(),
            cover: self.cover.clone(),
            hero: self.hero.clone(),
            icon: self.icon.clone(),
            played: self.played,
            time: self.time,
            size: self.size,
        }
        .say_on(&mut entry, crate::ID);
        // A value of the row, said as it is listed.
        let kind = words!(
            games_kind = "{ $launcher } game",
            launcher = launcher.name(),
            note = "What a game is, in its row's Type: launcher is the program that installed it (Steam, Heroic, Lutris)."
        );
        entry.metadata.set(
            keys::PLACE_KIND,
            Value::Text(kind.say_plain().into()),
            Provenance::Plugin {
                name: crate::ID.into(),
            },
        );
        entry
    }

    /// The program that plays it and its arguments, each handed over as it
    /// is: no shell reads them. None where its launcher has to be told
    /// first what plays it.
    pub fn play(&self) -> Option<(OsString, Vec<OsString>)> {
        Some(match &self.run {
            Run::NoCore => return None,
            Run::Address(address) => {
                let (program, mut args) = self.source.starts(None);
                args.push(address.into());
                (program, args)
            }
            Run::InBottle { bottle, program } => {
                let (cli, mut args) = self.source.starts(Some("bottles-cli"));
                args.extend(["run", "-b", bottle, "-p", program].map(OsString::from));
                (cli, args)
            }
            Run::ByCore { core, content } => {
                let (program, mut args) = self.source.starts(None);
                args.extend(["-L".into(), core.into(), content.into()]);
                (program, args)
            }
        })
    }

    /// The program that shows it in its launcher, and its arguments.
    pub fn show(&self) -> (OsString, Vec<OsString>) {
        let (program, mut args) = self.source.starts(None);
        args.extend(self.page.as_ref().map(OsString::from));
        (program, args)
    }

    /// The address that plays it, where the desktop's handler of such
    /// addresses may be asked: the launcher is installed as the system's
    /// own, or in a way no program in `PATH` says (an `AppImage`).
    pub fn address(&self) -> Option<&str> {
        match (&self.run, self.source.way) {
            (Run::Address(address), Way::Native) => Some(address),
            _ => None,
        }
    }
}

/// 64-bit FNV-1a.
struct Hash(u64);

impl Default for Hash {
    fn default() -> Self {
        Hash(0xcbf2_9ce4_8422_2325)
    }
}

impl Hash {
    fn add(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// What reading a library found.
#[derive(Debug, Default)]
pub struct Read {
    pub games: Vec<Game>,
    /// The folders whose files say when to read it again, said whether it
    /// could be read or not.
    pub follow: Vec<PathBuf>,
    /// What is read apart, each on the disk it is on: a sleeping drive or a
    /// server that stopped answering holds back its own games alone.
    pub more: Vec<Part>,
    /// Why its own file could not be read, damaged or half written: what
    /// was read of it before stands, and the user is told.
    pub failed: Option<anyhow::Error>,
    /// A file beside it could not be, which says more of its games (their
    /// titles, how long they were played): what was known of each stands.
    pub partly: bool,
    /// The games that could not be read, each by its key or by the file
    /// that says it: one known before stands, another is not listed.
    pub unread: Vec<String>,
    /// Where a launcher's library is, links followed: one is there
    /// (`Part::Launcher`).
    pub there: Option<PathBuf>,
    /// The pictures found outside the launchers' folders.
    pub pictures: Vec<(EntryId, Picture, Art)>,
}

impl Read {
    /// Nothing yet, of what the files in `follow` say.
    pub fn of(follow: Vec<PathBuf>) -> Read {
        Read {
            follow,
            ..Read::default()
        }
    }

    /// As it is, the library's own file not read.
    pub fn failing(mut self, error: impl Into<anyhow::Error>) -> Read {
        self.failed = Some(error.into());
        self
    }
}

/// A part of a library read by itself.
#[derive(Clone, Debug)]
pub enum Part {
    /// Whether a launcher keeps a library somewhere.
    Launcher(Arc<Source>),
    /// A launcher's own library.
    Library(Arc<Source>),
    /// A folder of Steam's games, on a drive of its own maybe.
    SteamFolder(Arc<crate::steam::Shared>, PathBuf),
    /// What Heroic installed from one of its stores.
    HeroicStore(Arc<crate::heroic::Shared>, crate::heroic::Store),
    /// A playlist of `RetroArch`'s.
    Playlist(Arc<Source>, PathBuf),
    /// Pictures outside their launcher's folder, those of one drive, of
    /// the games the part `of` lists.
    Pictures {
        of: Key,
        drive: PathBuf,
        wanted: Vec<(EntryId, Picture, PathBuf)>,
    },
}

/// What a part reads, in the order they lead to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Launcher,
    Library,
    Games,
    Pictures,
}

/// A part's place among the others: the launchers in their order, each
/// one's libraries in the order they are looked for, a library before what
/// it leads to. Of a game listed twice the first is shown, the same one
/// each time.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub launcher: Launcher,
    pub rank: usize,
    pub kind: Kind,
    /// The file or the folder it reads.
    pub path: PathBuf,
    /// What the part it completes reads, for pictures; empty for others.
    of: PathBuf,
}

impl Key {
    fn new(source: &Source, kind: Kind, path: PathBuf) -> Key {
        Key {
            launcher: source.launcher,
            rank: source.rank,
            kind,
            path,
            of: PathBuf::new(),
        }
    }

    /// Whether the part `self` may lead to the part `other`: while it has
    /// not answered, the other stands as it was.
    pub fn leads_to(&self, other: &Key) -> bool {
        let within = match self.kind {
            Kind::Launcher | Kind::Library => self.kind < other.kind,
            Kind::Games => other.kind == Kind::Pictures && other.of == self.path,
            Kind::Pictures => false,
        };
        within && (self.launcher, self.rank) == (other.launcher, other.rank)
    }
}

impl Part {
    /// What names it among the others.
    pub fn key(&self) -> Key {
        match self {
            Part::Launcher(source) => Key::new(source, Kind::Launcher, source.root.clone()),
            Part::Library(source) => Key::new(source, Kind::Library, source.root.clone()),
            Part::SteamFolder(shared, folder) => {
                Key::new(&shared.source, Kind::Games, folder.clone())
            }
            Part::HeroicStore(shared, store) => {
                let source = &shared.source;
                Key::new(source, Kind::Games, source.root.join(store.installed))
            }
            Part::Playlist(source, list) => Key::new(source, Kind::Games, list.clone()),
            Part::Pictures { of, drive, .. } => Key {
                kind: Kind::Pictures,
                path: drive.clone(),
                of: of.path.clone(),
                ..*of
            },
        }
    }

    /// What it reads is there: on that drive, or that server.
    pub fn reads(&self) -> &Path {
        match self {
            Part::Launcher(source) | Part::Library(source) => &source.root,
            Part::SteamFolder(_, folder) => folder,
            Part::HeroicStore(shared, _) => &shared.source.root,
            Part::Playlist(_, list) => list,
            Part::Pictures { drive, wanted, .. } => {
                wanted.first().map_or(drive, |(_, _, path)| path)
            }
        }
    }

    /// The parts that look for the pictures `games`, of the part `of`,
    /// have outside their launcher's folder: one a drive, so that one that
    /// does not answer holds a single look, and its own pictures alone.
    pub fn pictures(of: &Key, games: &[Arc<Game>]) -> Vec<Part> {
        let mut drives: BTreeMap<PathBuf, Vec<_>> = BTreeMap::new();
        for game in games {
            for (picture, path) in &game.elsewhere {
                let drive = skwir_core::fs::reach::volume_of(path);
                drives.entry(drive.unwrap_or_default()).or_default().push((
                    game.id(),
                    *picture,
                    path.clone(),
                ));
            }
        }
        drives
            .into_iter()
            .map(|(drive, wanted)| Part::Pictures {
                of: of.clone(),
                drive,
                wanted,
            })
            .collect()
    }

    /// Read it. Reads: on a worker, in the lane of what it reads.
    pub fn read(&self, cancel: &CancelToken) -> Read {
        match self {
            Part::Launcher(source) => Read {
                there: source.there(),
                ..Read::default()
            },
            Part::Library(source) => match source.launcher {
                Launcher::Steam => crate::steam::read(source, cancel),
                Launcher::Heroic => crate::heroic::read(source),
                Launcher::Lutris => crate::lutris::read(source, cancel),
                Launcher::Bottles => crate::bottles::read(source, cancel),
                Launcher::RetroArch => crate::retroarch::read(source),
                Launcher::Epic => crate::epic::read(source, cancel),
            },
            Part::SteamFolder(shared, folder) => crate::steam::read_folder(shared, folder, cancel),
            Part::HeroicStore(shared, store) => crate::heroic::read_store(shared, *store, cancel),
            Part::Playlist(source, list) => crate::retroarch::read_list(source, list, cancel),
            Part::Pictures { wanted, .. } => Read {
                pictures: wanted
                    .iter()
                    .take_while(|_| !cancel.is_cancelled())
                    .filter_map(|(game, picture, path)| Some((*game, *picture, art(path.clone())?)))
                    .collect(),
                ..Read::default()
            },
        }
    }
}

/// The most a launcher's library file may hold: thousands of games.
pub(crate) const LIBRARY_BYTES: u64 = 32 << 20;

/// The most a file about one game may hold.
pub(crate) const GAME_BYTES: u64 = 1 << 20;

/// The most games read of one launcher, and names of one folder.
pub(crate) const MOST: usize = 50_000;

/// A name as it is listed: its spaces and line ends each one space, no
/// longer than a file's name may be; none where nothing is left.
pub(crate) fn name_of(text: &str) -> Option<String> {
    let mut name = String::new();
    for word in text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
    {
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(word);
        if name.len() > 255 {
            let end = (0..=255).rev().find(|end| name.is_char_boundary(*end));
            name.truncate(end.unwrap_or(0));
            break;
        }
    }
    (!name.is_empty()).then_some(name)
}

/// Whether `id` is one a launcher makes, which an address may hold as it
/// is: letters, digits, `-`, `_` and `.` alone, never a leading `-`.
pub(crate) fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.starts_with(['-', '.'])
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// A moment written in seconds, none for zero or one no clock says.
pub(crate) fn moment(seconds: u64) -> Option<SystemTime> {
    // Past the year 9999 it is damage, not a date.
    (seconds > 0 && seconds < 253_402_300_800)
        .then(|| SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
}

/// A length of time in minutes, none for zero or damage (a century).
pub(crate) fn minutes(minutes: u64) -> Option<Duration> {
    (minutes > 0 && minutes < 100 * 366 * 24 * 60).then(|| Duration::from_secs(minutes * 60))
}

/// The picture at `path`, if there is a file.
pub(crate) fn art(path: PathBuf) -> Option<Art> {
    let meta = std::fs::metadata(&path).ok()?;
    (meta.is_file() && meta.len() > 0).then(|| Art {
        modified: meta.modified().ok(),
        path,
    })
}

/// The first of `names` that is a picture in `folder`.
pub(crate) fn art_in(folder: &std::path::Path, names: &[String]) -> Option<Art> {
    names.iter().find_map(|name| art(folder.join(name)))
}

/// Whether `path` is itself a link, to a drive of its own maybe: said by the
/// folder it is in, never by what it leads to.
pub(crate) fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink())
}

/// `stem` as each kind of picture a launcher keeps.
pub(crate) fn pictures(stem: &str) -> Vec<String> {
    ["png", "jpg", "jpeg", "webp"]
        .iter()
        .map(|extension| format!("{stem}.{extension}"))
        .collect()
}

/// The bytes of the file at `path`, within `limit`; none where there is no
/// file.
pub(crate) fn bytes(path: &Path, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
    match skwir_core::fs::file::read_regular(path, limit) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// What the JSON file of the bytes `bytes` says; nothing where it is whole
/// and says it in another way than is known, so that a launcher that comes
/// to write it anew shows the games hidden rather than none at all. Cut
/// short, it is an error.
pub(crate) fn whole<T: serde::de::DeserializeOwned + Default>(
    bytes: &[u8],
) -> serde_json::Result<T> {
    match serde_json::from_slice(bytes) {
        Err(error) if error.is_data() => {
            tracing::warn!("a launcher's list in a form not known: {error}");
            Ok(T::default())
        }
        read => read,
    }
}

/// The list of games in the JSON file at `path`, of each game the values
/// under `keys` alone; none where there is no file.
pub(crate) fn list(
    path: &Path,
    keys: &'static [&'static str],
) -> anyhow::Result<Option<serde_json::Value>> {
    bytes(path, LIBRARY_BYTES)?
        .map(|bytes| listed(&bytes, keys))
        .transpose()
}

/// A list of games read as it comes: of its objects the values under `keys`
/// and what holds further ones, no deeper than a game stands. The rest,
/// most of such a file (a store's descriptions, its pictures' addresses),
/// is passed over, or it would take many times its size of memory.
pub(crate) fn listed(
    bytes: &[u8],
    keys: &'static [&'static str],
) -> anyhow::Result<serde_json::Value> {
    use serde::de::DeserializeSeed as _;
    let mut read = serde_json::Deserializer::from_slice(bytes);
    let list = Wanted { keys, deep: 0 }.deserialize(&mut read)?;
    read.end()?;
    Ok(list.unwrap_or_default())
}

/// Reads a value of a list of games, none where it is not wanted.
#[derive(Clone, Copy)]
struct Wanted {
    keys: &'static [&'static str],
    /// How many lists and objects it is in.
    deep: usize,
}

impl Wanted {
    /// A list, its games, a game's values: `{"library": [{"id": …}]}`.
    const DEEP: usize = 3;

    fn within(self) -> Wanted {
        Wanted {
            deep: self.deep + 1,
            ..self
        }
    }
}

impl<'de> serde::de::DeserializeSeed<'de> for Wanted {
    type Value = Option<serde_json::Value>;

    fn deserialize<D: serde::Deserializer<'de>>(self, read: D) -> Result<Self::Value, D::Error> {
        if self.deep == Wanted::DEEP + 1 {
            return serde::de::IgnoredAny::deserialize(read).map(|_| None);
        }
        read.deserialize_any(self)
    }
}

impl<'de> serde::de::Visitor<'de> for Wanted {
    type Value = Option<serde_json::Value>;

    fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("a list of games")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
        Ok(Some(value.into()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(Some(value.into()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(Some(value.into()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E> {
        Ok(Some(value.into()))
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
        // No name, path or address is longer.
        Ok((value.len() <= 8192).then(|| value.into()))
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut list: A) -> Result<Self::Value, A::Error> {
        let mut kept = Vec::new();
        while let Some(value) = list.next_element_seed(self.within())? {
            // The games of a list, never a list of words.
            kept.extend(value.filter(|value| value.is_object() && kept.len() < MOST));
        }
        Ok(Some(kept.into()))
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut kept = serde_json::Map::new();
        while let Some(key) = map.next_key::<std::borrow::Cow<'de, str>>()? {
            let wanted = self.keys.contains(&&*key);
            // Under any other key only what holds games: a list, or a game
            // under its id.
            if !wanted && self.deep >= 2 {
                map.next_value::<serde::de::IgnoredAny>()?;
                continue;
            }
            let holds = |value: &serde_json::Value| match value {
                serde_json::Value::Object(games) => !games.is_empty(),
                serde_json::Value::Array(games) => !games.is_empty(),
                _ => false,
            };
            let value = map.next_value_seed(self.within())?;
            if let Some(value) = value
                && (wanted || holds(&value))
                && kept.len() < MOST
            {
                kept.insert(key.into_owned(), value);
            }
        }
        Ok(Some(kept.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_line_no_longer_than_a_file_s() {
        assert_eq!(
            name_of("  A\tgame\n of  two "),
            Some("A game of two".into())
        );
        assert_eq!(name_of("\u{0}\n"), None);
        let long = name_of(&"灯".repeat(200)).unwrap();
        assert!(long.len() <= 255 && long.chars().all(|c| c == '灯'));
    }

    #[test]
    fn an_id_is_only_what_an_address_may_hold() {
        assert!(plain_id("9773aa1a-Example_2.x"));
        for id in ["", "-x", ".", "a b", "a/b", "a%20", "a&b", "a\"", "é"] {
            assert!(!plain_id(id), "{id:?}");
        }
        assert!(!plain_id(&"a".repeat(129)));
    }

    /// Of a list of games what is asked of each is read, whichever way the
    /// games are listed, and the rest passed over.
    #[test]
    fn a_list_keeps_what_is_asked_of_each_game() {
        use serde_json::json;
        const KEYS: &[&str] = &["id", "size"];
        let read = |text: &str| listed(text.as_bytes(), KEYS).unwrap();
        let game = r#"{"id":"a","size":7,"about":"long","tags":["x"],"more":{"id":"b"}}"#;
        assert_eq!(
            read(&format!("[{game}]")),
            json!([{ "id": "a", "size": 7, "more": { "id": "b" } }])
        );
        assert_eq!(
            read(&format!(
                r#"{{"games":[{game}, 5, null],"n":3,"id":"top"}}"#
            )),
            json!({ "games": [{ "id": "a", "size": 7 }], "id": "top" })
        );
        assert_eq!(
            read(&format!(r#"{{"\u0061b":{game}}}"#)),
            json!({ "ab": { "id": "a", "size": 7, "more": { "id": "b" } } })
        );
        assert!(listed(b"[{\"id\":", KEYS).is_err(), "cut short");
        assert!(listed(b"[] x", KEYS).is_err());
        assert!(listed("[".repeat(100_000).as_bytes(), KEYS).is_err());
        // Millions of empty things are held nowhere.
        let empty = format!("[{}{{}}]", "{},".repeat(200_000));
        let list = listed(empty.as_bytes(), KEYS).unwrap();
        assert!(list.as_array().unwrap().len() <= MOST);
    }

    /// Every launcher's id leads back to it, and is no other's.
    #[test]
    fn a_launcher_is_found_by_its_id() {
        for one in Launcher::ALL {
            assert_eq!(Launcher::parse(one.id()), Some(one));
        }
        assert_eq!(Launcher::parse("other"), None);
    }
}
