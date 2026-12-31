//! Steam's library, from its own files: the folders of games on every
//! drive (`libraryfolders.vdf`), a file for each game installed
//! (`appmanifest_*.acf`), what the account used last played and how long
//! (`localconfig.vdf`, which may hold a key: two sections of it, the
//! others passed over), the games of others added to it
//! (`shortcuts.vdf`), those the account hid, and the pictures it keeps of
//! each. Never the files its logins are in (`loginusers.vdf`,
//! `config.vdf`).
//!
//! **Hidden games** are a collection, `hidden`, which Steam keeps as it
//! does the others (its own `steamui`, as `SteamDatabase/SteamTracking`
//! publishes it): its own games in the cloud's file on this disk
//! ([`COLLECTIONS`]), those of others in `localconfig.vdf`, as they are
//! this computer's alone. Before there were collections (2019), each game
//! said it in `sharedconfig.vdf`, which is read where the cloud's file is
//! not there. Between the two (until 2025) they were in the database of
//! the browser Steam draws itself with, which is not read: Steam moves
//! them as it updates itself.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use anyhow::ensure;
use serde::Deserialize;
use serde::de::{IgnoredAny, SeqAccess, Visitor};
use skwir_core::cancel::CancelToken;
use skwir_core::fs::file::read_regular;
use skwir_core::games::Art;

use crate::launcher::{
    self, GAME_BYTES, Game, LIBRARY_BYTES, MOST, Part, Picture, Read, Run, art, is_link, moment,
    name_of, pictures,
};
use crate::machine::Source;
use crate::vdf;

/// The account's collections, as Steam's cloud and this computer agreed on
/// them last, in its `config/cloudstorage`. What this computer has not sent
/// yet is in it too: `….modified.json` beside it lists names alone.
pub(crate) const COLLECTIONS: &str = "cloud-storage-namespace-1.json";

/// Whether a game is installed whole, in its file's `StateFlags`: set
/// while it is updated too, never while it is first downloaded.
const INSTALLED: u64 = 4;

/// What Steam installs beside games, which its library calls tools: what
/// games share (their redistributables) and the runtimes games run in,
/// by the numbers Steam gives them. Proton and the Linux runtimes since
/// say what they are themselves (`toolmanifest.vdf`).
const TOOLS: [u64; 7] = [
    228_980, 1_070_560, 1_161_040, 1_391_110, 1_628_350, 1_826_330, 4_183_110,
];

/// When each game was last played, and how long in all.
type Played = HashMap<u64, (Option<SystemTime>, Option<Duration>)>;

/// What every folder of games is read with: the account's play, and where
/// the pictures are.
#[derive(Debug)]
pub struct Shared {
    pub(crate) source: Arc<Source>,
    played: Played,
    /// What was played could not be read.
    partly: bool,
    /// The games the account hid.
    hidden: HashSet<u64>,
    /// Steam's own folder, links followed.
    real: PathBuf,
    pictures: Pictures,
}

/// Steam's pictures of its games: those the user chose first (the
/// account's `grid`), then those it downloaded (`librarycache`), in its
/// layout of today (a folder a game) or before (a file a picture).
#[derive(Debug, Default)]
struct Pictures {
    grid: PathBuf,
    grid_names: HashSet<String>,
    cache: PathBuf,
    cache_names: HashSet<String>,
}

/// The names in `folder`, at most `MOST` of each kind; none where it is
/// not there.
fn names(folder: &Path) -> HashSet<String> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .take(MOST * 8)
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect()
}

impl Pictures {
    fn of(root: &Path, account: Option<&Path>) -> Pictures {
        let grid = account.map(|account| account.join("config/grid"));
        let cache = root.join("appcache/librarycache");
        Pictures {
            grid_names: grid.as_deref().map(names).unwrap_or_default(),
            grid: grid.unwrap_or_default(),
            cache_names: names(&cache),
            cache,
        }
    }

    /// The first of `stems` the user chose a picture for.
    fn chosen(&self, stems: &[String]) -> Option<Art> {
        stems
            .iter()
            .flat_map(|stem| pictures(stem))
            .filter(|name| self.grid_names.contains(name))
            .find_map(|name| art(self.grid.join(name)))
    }

    /// The cover, the wide picture and the icon of game `id`.
    fn of_game(&self, id: u64) -> (Option<Art>, Option<Art>, Option<PathBuf>) {
        let cover = self.chosen(&[format!("{id}p")]);
        let hero = self.chosen(&[format!("{id}_hero")]);
        let icon = self.chosen(&[format!("{id}_icon")]);
        let flat = |names: &[&str]| {
            names
                .iter()
                .map(|name| format!("{id}_{name}"))
                .filter(|name| self.cache_names.contains(name))
                .find_map(|name| art(self.cache.join(name)))
        };
        let own = if self.cache_names.contains(&id.to_string()) {
            Own::read(&self.cache.join(id.to_string()))
        } else {
            Own::default()
        };
        (
            cover
                .or(own.cover)
                .or_else(|| flat(&["library_600x900.jpg", "library_600x900.png"])),
            hero.or(own.hero)
                .or_else(|| flat(&["library_hero.jpg", "library_hero.png"])),
            icon.map(|icon| icon.path)
                .or(own.icon)
                .or_else(|| flat(&["icon.jpg"]).map(|icon| icon.path)),
        )
    }
}

/// The pictures in a game's own folder of `librarycache`: at its top, or
/// each in a folder named by its hash, as Steam came to keep them.
#[derive(Default)]
struct Own {
    cover: Option<Art>,
    hero: Option<Art>,
    icon: Option<PathBuf>,
}

impl Own {
    fn read(folder: &Path) -> Own {
        let mut own = Own::default();
        let mut below = Vec::new();
        for entry in std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .take(64)
            .flatten()
        {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                below.push(entry.path());
            } else {
                own.take(entry.path());
            }
        }
        // The same pictures whichever order the disk lists them in.
        below.sort();
        for folder in below {
            for entry in std::fs::read_dir(folder)
                .into_iter()
                .flatten()
                .take(16)
                .flatten()
            {
                own.take(entry.path());
            }
        }
        own
    }

    fn take(&mut self, path: PathBuf) {
        let Some((stem, extension)) = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.rsplit_once('.'))
        else {
            return;
        };
        if !matches!(extension, "jpg" | "png" | "webp") {
            return;
        }
        match stem {
            "library_600x900" | "library_capsule" if self.cover.is_none() => {
                self.cover = art(path);
            }
            "library_hero" if self.hero.is_none() => self.hero = art(path),
            // Its icon is named by its hash alone.
            _ if self.icon.is_none()
                && stem.len() == 40
                && stem.bytes().all(|b| b.is_ascii_hexdigit()) =>
            {
                self.icon = Some(path);
            }
            _ => {}
        }
    }
}

/// Read the library at `source`: its folders of games, each a part of its
/// own, and the games of others added to it.
pub fn read(source: &Arc<Source>, cancel: &CancelToken) -> Read {
    let root = &source.root;
    let mut read = Read::of(vec![root.join("steamapps"), root.join("config")]);
    let account = account(root);
    let within = ["config", "config/cloudstorage", "7/remote"];
    read.follow.extend(
        account
            .iter()
            .flat_map(|account| within.map(|within| account.join(within))),
    );
    // Not known which are hidden, none is listed that was not before.
    let mut hidden = match account.as_deref().map(hidden).transpose() {
        Ok(hidden) => hidden.unwrap_or_default(),
        Err(error) => return read.failing(error),
    };
    let folders = folders(root).unwrap_or_else(|error| {
        // Its own folder is known all the same.
        read.failed = Some(error);
        vec![root.clone()]
    });
    let settings = account.as_deref().map(settings).transpose();
    let settings = settings.inspect_err(|error| {
        tracing::warn!("what Steam's games were played: {error:#}");
    });
    let partly = settings.is_err();
    let settings = settings.ok().flatten().unwrap_or_default();
    hidden.extend(settings.hidden);
    let shortcuts = match account.as_deref().map(shortcuts).transpose() {
        Ok(shortcuts) => shortcuts.flatten(),
        Err(error) => {
            read.failed.get_or_insert(error);
            None
        }
    };
    let shared = Arc::new(Shared {
        source: Arc::clone(source),
        played: settings.played,
        partly,
        hidden,
        real: skwir_core::os_path::canonical(root).unwrap_or_else(|_| root.clone()),
        pictures: Pictures::of(root, account.as_deref()),
    });
    read.more = folders
        .into_iter()
        .map(|folder| Part::SteamFolder(Arc::clone(&shared), folder))
        .collect();
    for shortcut in shortcuts.iter().flat_map(vdf::Value::keys).take(MOST) {
        if cancel.is_cancelled() {
            break;
        }
        let Some(game) = shortcut_game(&shared, &shortcut.1) else {
            continue;
        };
        if partly {
            // Whether it is hidden is not known: as it was before.
            read.unread.push(game.key);
        } else {
            read.games.push(game);
        }
    }
    read
}

/// The folders games are installed in, Steam's own first, as Steam names
/// them: none is looked at here, as one on a drive that does not answer
/// would hold back the others'.
fn folders(root: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut read = None;
    for within in ["steamapps", "config"] {
        match read_regular(&root.join(within).join("libraryfolders.vdf"), GAME_BYTES) {
            Ok(bytes) => {
                read = Some(vdf::text(&bytes)?);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    let mut folders = vec![root.to_path_buf()];
    let Some(read) = read else {
        return Ok(folders);
    };
    let Some(listed) = read.get("libraryfolders") else {
        // Emptied, to be written anew.
        anyhow::bail!("no folder in it");
    };
    for (key, folder) in listed.keys() {
        if key.parse::<u32>().is_err() {
            continue;
        }
        // A path alone, as an older Steam wrote it, or one with the rest.
        let path = folder
            .text()
            .or_else(|| folder.get("path").and_then(vdf::Value::text));
        folders.extend(path.map(PathBuf::from).filter(|path| path.is_absolute()));
    }
    let mut seen = HashSet::new();
    folders.retain(|folder| seen.insert(folder.clone()));
    folders.truncate(256);
    Ok(folders)
}

/// The folder of the account used last: the one whose play was noted last,
/// so that no login is read to know it.
fn account(root: &Path) -> Option<PathBuf> {
    std::fs::read_dir(root.join("userdata"))
        .ok()?
        .take(1024)
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let number = name.to_str().and_then(|name| name.parse::<u64>().ok());
            number.is_some_and(|number| number > 0)
        })
        .filter_map(|entry| {
            let folder = entry.path();
            let noted = std::fs::metadata(folder.join("config/localconfig.vdf"))
                .and_then(|meta| meta.modified())
                .ok()?;
            Some((noted, folder))
        })
        .max()
        .map(|(_, folder)| folder)
}

/// What is read of the account's settings.
#[derive(Default)]
struct Settings {
    played: Played,
    /// The games of others it hid.
    hidden: HashSet<u64>,
}

/// When each game was last played by `account`, how long in all, and which
/// games of others it hid: the two sections of its settings that say so,
/// the rest (which may hold what is nobody's business here) passed over as
/// it is read.
fn settings(account: &Path) -> anyhow::Result<Settings> {
    #[derive(Deserialize)]
    struct Collections {
        hidden: Option<Collection>,
    }
    let file = account.join("config/localconfig.vdf");
    let Some(bytes) = launcher::bytes(&file, LIBRARY_BYTES)? else {
        return Ok(Settings::default());
    };
    let store = "UserLocalConfigStore";
    let apps = vdf::text_at(&bytes, &[store, "Software", "Valve", "Steam", "apps"])?;
    let played = apps
        .as_ref()
        .map_or(&[][..], vdf::Value::keys)
        .iter()
        .filter_map(|(id, app)| {
            let number = |key: &str| app.get(key).and_then(vdf::Value::number).unwrap_or(0);
            Some((
                id.parse().ok()?,
                (
                    moment(number("LastPlayed")),
                    launcher::minutes(number("Playtime")),
                ),
            ))
        })
        .collect();
    let hidden = vdf::text_at(&bytes, &[store, "WebStorage", "user-collections"])?
        .as_ref()
        .and_then(vdf::Value::text)
        .and_then(|text| serde_json::from_str::<Collections>(text).ok()?.hidden)
        .map(Collection::games)
        .unwrap_or_default();
    Ok(Settings { played, hidden })
}

/// A collection, as Steam writes one: by the numbers of its games.
#[derive(Deserialize)]
struct Collection {
    #[serde(default)]
    added: Vec<serde_json::Value>,
}

impl Collection {
    fn games(self) -> HashSet<u64> {
        self.added
            .iter()
            .filter_map(serde_json::Value::as_u64)
            .collect()
    }
}

/// The games of Steam's own `account` hid.
fn hidden(account: &Path) -> anyhow::Result<HashSet<u64>> {
    let collections = account.join("config/cloudstorage").join(COLLECTIONS);
    if let Some(bytes) = launcher::bytes(&collections, LIBRARY_BYTES)? {
        return hidden_in(&bytes);
    }
    let Some(bytes) = launcher::bytes(&account.join("7/remote/sharedconfig.vdf"), LIBRARY_BYTES)?
    else {
        return Ok(HashSet::new());
    };
    let path = [
        "UserRoamingConfigStore",
        "Software",
        "Valve",
        "Steam",
        "Apps",
    ];
    let apps = vdf::text_at(&bytes, &path)?;
    Ok(apps
        .as_ref()
        .map_or(&[][..], vdf::Value::keys)
        .iter()
        .filter(|(_, app)| app.get("Hidden").and_then(vdf::Value::number) == Some(1))
        .filter_map(|(id, _)| id.parse().ok())
        .collect())
}

/// The games hidden by the file of the collections: a list of names, each
/// with what it holds, `["user-collections.hidden", {"value": "{…}"}]`, the
/// collection a text of its own. The others are passed over.
fn hidden_in(bytes: &[u8]) -> anyhow::Result<HashSet<u64>> {
    #[derive(Deserialize)]
    struct Held {
        #[serde(default)]
        is_deleted: bool,
        value: Option<String>,
    }
    /// What the hidden games' collection holds, if this is it.
    struct Named(Option<Held>);
    impl<'de> Deserialize<'de> for Named {
        fn deserialize<D: serde::Deserializer<'de>>(read: D) -> Result<Self, D::Error> {
            struct Pair;
            impl<'de> Visitor<'de> for Pair {
                type Value = Named;

                fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    out.write_str("a name and what it holds")
                }

                fn visit_seq<A: SeqAccess<'de>>(self, mut pair: A) -> Result<Named, A::Error> {
                    let name = pair.next_element::<std::borrow::Cow<'de, str>>()?;
                    let held = if name.as_deref() == Some("user-collections.hidden") {
                        pair.next_element()?
                    } else {
                        None
                    };
                    while pair.next_element::<IgnoredAny>()?.is_some() {}
                    Ok(Named(held))
                }
            }
            read.deserialize_seq(Pair)
        }
    }
    let named: Vec<Named> = launcher::whole(bytes)?;
    // Steam keeps the last of a name, and takes one it cannot read for none.
    Ok(named
        .into_iter()
        .filter_map(|Named(held)| held)
        .next_back()
        .filter(|held| !held.is_deleted)
        .and_then(|held| serde_json::from_str::<Collection>(&held.value?).ok())
        .map(Collection::games)
        .unwrap_or_default())
}

/// The games of others `account` added to Steam, if it added some.
fn shortcuts(account: &Path) -> anyhow::Result<Option<vdf::Value>> {
    let read = launcher::bytes(&account.join("config/shortcuts.vdf"), GAME_BYTES * 8)?;
    let Some(bytes) = read else {
        return Ok(None);
    };
    Ok(vdf::binary(&bytes)?.get("shortcuts").cloned())
}

fn shortcut_game(shared: &Shared, shortcut: &vdf::Value) -> Option<Game> {
    let text = |key: &str| shortcut.get(key).and_then(vdf::Value::text);
    if shortcut.get("IsHidden").and_then(vdf::Value::number) == Some(1) {
        return None;
    }
    let shown = text("AppName")?;
    let name = name_of(shown)?;
    // Steam's number for it; one written before Steam kept it is made of
    // what it is made of there.
    let id = shortcut
        .get("appid")
        .and_then(vdf::Value::number)
        .and_then(|id| u32::try_from(id).ok())
        .filter(|id| *id != 0)
        .unwrap_or_else(|| {
            let exe = text("Exe").unwrap_or_default();
            crc32(format!("{exe}{shown}").as_bytes()) | 0x8000_0000
        });
    if shared.hidden.contains(&u64::from(id)) {
        return None;
    }
    let run = u64::from(id) << 32 | 0x0200_0000;
    let mut game = game(shared, run, &name);
    (game.cover, game.hero, game.icon) = shared.pictures.of_game(u64::from(id));
    let icon = text("icon").map(|icon| PathBuf::from(icon.trim_matches('"')));
    if game.icon.is_none()
        && let Some(icon) = icon.filter(|icon| icon.is_absolute())
    {
        game.pictured(Picture::Icon, icon);
    }
    game.by_hand = true;
    game.folder = text("StartDir")
        .map(|folder| PathBuf::from(folder.trim_matches('"')))
        .filter(|folder| folder.is_absolute() && folder.parent().is_some());
    game.played = shortcut
        .get("LastPlayTime")
        .and_then(vdf::Value::number)
        .and_then(moment);
    Some(game)
}

fn game(shared: &Shared, run: u64, name: &str) -> Game {
    let mut game = Game::new(
        &shared.source,
        run.to_string(),
        name,
        Run::Address(format!("steam://rungameid/{run}")),
    );
    game.page = Some(format!("steam://nav/games/details/{run}"));
    game
}

/// The games installed in `folder`; none where its drive is not there.
pub fn read_folder(shared: &Shared, folder: &Path, cancel: &CancelToken) -> Read {
    // Steam's own, listed by another name: read already.
    if folder != shared.source.root
        && skwir_core::os_path::canonical(folder).is_ok_and(|real| real == shared.real)
    {
        return Read::default();
    }
    let apps = folder.join("steamapps");
    let mut read = Read::of(vec![apps.clone()]);
    read.partly = shared.partly;
    let listed = match std::fs::read_dir(&apps) {
        Ok(listed) => listed,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return read,
        Err(error) => return read.failing(error),
    };
    let manifests = listed.flatten().filter(|entry| {
        let name = entry.file_name();
        name.to_str().is_some_and(|name| {
            name.starts_with("appmanifest_") && crate::launcher::has_extension(name, "acf")
        })
    });
    for entry in manifests.take(MOST) {
        if cancel.is_cancelled() {
            break;
        }
        let file = entry.file_name().into_string().ok();
        match installed(shared, &apps, &entry.path()) {
            Ok(game) => read.games.extend(game.map(|game| Game { file, ..game })),
            // Half written, or damaged: this one stays as it was known.
            Err(error) => {
                tracing::debug!("{}: {error:#}", entry.path().display());
                read.unread.extend(file);
            }
        }
    }
    read
}

/// The game the file `manifest` is about; none where it is not installed
/// whole, or is no game.
fn installed(shared: &Shared, apps: &Path, manifest: &Path) -> anyhow::Result<Option<Game>> {
    let read = vdf::text(&read_regular(manifest, GAME_BYTES)?)?;
    ensure!(!read.keys().is_empty(), "nothing in it yet");
    let app = read.get("AppState").unwrap_or(&read);
    let number = |key: &str| app.get(key).and_then(vdf::Value::number);
    let text = |key: &str| app.get(key).and_then(vdf::Value::text);
    let (Some(id), Some(name)) = (number("appid"), text("name").and_then(name_of)) else {
        return Ok(None);
    };
    if id == 0
        || u32::try_from(id).is_err()
        || TOOLS.contains(&id)
        || shared.hidden.contains(&id)
        || number("StateFlags").unwrap_or(0) & INSTALLED == 0
    {
        return Ok(None);
    }
    // One name of a folder, never a way out of it.
    let folder = text("installdir")
        .filter(|name| !matches!(*name, "" | "." | "..") && !name.contains(['/', '\\', ':']))
        .map(|name| apps.join("common").join(name));
    // One moved to another drive, a link left in its place, is not looked
    // into: that drive may not answer, and Steam puts no tool behind a link.
    if let Some(folder) = &folder
        && !is_link(folder)
        && folder.join("toolmanifest.vdf").exists()
    {
        return Ok(None);
    }
    let mut game = game(shared, id, &name);
    game.folder = folder;
    game.size = number("SizeOnDisk").filter(|size| *size > 0);
    let (played, time) = shared.played.get(&id).copied().unwrap_or_default();
    game.played = played.max(number("LastPlayed").and_then(moment));
    game.time = time;
    (game.cover, game.hero, game.icon) = shared.pictures.of_game(id);
    Ok(Some(game))
}

/// The CRC-32 Steam numbered an added game by (IEEE's, reflected).
fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_added_game_is_numbered_as_steam_numbers_it() {
        // CRC-32's own check value.
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }
}
