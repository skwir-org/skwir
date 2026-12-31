//! Heroic's library: what it installed from each store (Epic's through
//! legendary, GOG's, Amazon's through nile) and the games added by hand,
//! from the lists it keeps of each; their titles and covers from the lists
//! it last fetched, the covers themselves as it kept them. Never the files
//! its logins are in (`user.json`, `auth.json`).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use serde_json::Value;
use sha2::Digest as _;
use skwir_core::cancel::CancelToken;
use skwir_core::games::Art;

use crate::launcher::{Game, MOST, Part, Read, Run, art, list, minutes, name_of, plain_id};
use crate::machine::Source;

/// A store, as Heroic names what installs from it.
#[derive(Clone, Copy, Debug)]
pub struct Store {
    /// As its addresses name it.
    runner: &'static str,
    /// What is installed from it.
    pub(crate) installed: &'static str,
    /// What it offers this user, as last fetched: titles and covers.
    offered: &'static str,
}

const STORES: [Store; 4] = [
    Store {
        runner: "legendary",
        installed: "legendaryConfig/legendary/installed.json",
        offered: "store_cache/legendary_library.json",
    },
    Store {
        runner: "gog",
        installed: "gog_store/installed.json",
        offered: "store_cache/gog_library.json",
    },
    Store {
        runner: "nile",
        installed: "nile_config/nile/installed.json",
        offered: "store_cache/nile_library.json",
    },
    Store {
        runner: "sideload",
        installed: "sideload_apps/library.json",
        offered: "sideload_apps/library.json",
    },
];

/// What is read of a game in a store's lists.
const KEYS: &[&str] = &[
    "app_name",
    "appName",
    "id",
    "title",
    "is_dlc",
    "is_installed",
    "install_path",
    "path",
    "folder_name",
    "install_size",
    "size",
    "art_square",
    "art_background",
    "art_cover",
    "art_icon",
];

/// What every store is read with.
#[derive(Debug)]
pub struct Shared {
    pub(crate) source: Arc<Source>,
    /// What was played, by a game's id.
    played: Value,
    /// That could not be read.
    partly: bool,
}

/// `list`, nothing where there is none; whether it could not be read.
fn beside(path: &Path, keys: &'static [&'static str]) -> (Value, bool) {
    match list(path, keys) {
        Ok(list) => (list.unwrap_or_default(), false),
        Err(error) => {
            tracing::warn!("{}: {error:#}", path.display());
            (Value::Null, true)
        }
    }
}

/// Read the library at `source`: its stores, each a part of its own.
pub fn read(source: &Arc<Source>) -> Read {
    let root = &source.root;
    let (played, partly) = beside(
        &root.join("store/timestamp.json"),
        &["lastPlayed", "totalPlayed"],
    );
    let shared = Arc::new(Shared {
        source: Arc::clone(source),
        played,
        partly,
    });
    let mut read = Read::of(vec![root.join("store"), root.join("store_cache")]);
    read.more = STORES
        .into_iter()
        .map(|store| Part::HeroicStore(Arc::clone(&shared), store))
        .collect();
    read
}

/// Read what is installed from `store`.
pub fn read_store(shared: &Shared, store: Store, cancel: &CancelToken) -> Read {
    let root = &shared.source.root;
    let path = root.join(store.installed);
    let mut read = Read::of(path.parent().map(Path::to_path_buf).into_iter().collect());
    let installed = match list(&path, KEYS) {
        Ok(Some(installed)) => installed,
        Ok(None) => return read,
        Err(error) => return read.failing(error),
    };
    let (offered, partly) = beside(&root.join(store.offered), KEYS);
    read.partly = shared.partly || partly;
    let offered = by_id(&offered);
    for (id, one) in listed(&installed).into_iter().take(MOST) {
        if cancel.is_cancelled() {
            break;
        }
        read.games.extend(game(
            &shared.source,
            store,
            id,
            one,
            &offered,
            &shared.played,
        ));
    }
    read
}

/// What a list of games holds, each with its id: a list, one under
/// `installed`, `library` or `games`, or each under its id.
fn listed(list: &Value) -> Vec<(&str, &Value)> {
    let within = ["installed", "library", "games"]
        .iter()
        .find_map(|key| list.get(key)?.as_array());
    if let Some(games) = within.or_else(|| list.as_array()) {
        return games
            .iter()
            .filter_map(|game| Some((id_of(game)?, game)))
            .collect();
    }
    list.as_object()
        .into_iter()
        .flatten()
        .filter(|(_, game)| game.is_object())
        .map(|(id, game)| (id_of(game).unwrap_or(id), game))
        .collect()
}

fn id_of(game: &Value) -> Option<&str> {
    ["app_name", "appName", "id"]
        .iter()
        .find_map(|key| game.get(key)?.as_str())
}

fn by_id(list: &Value) -> HashMap<&str, &Value> {
    listed(list).into_iter().collect()
}

fn game(
    source: &Arc<Source>,
    store: Store,
    id: &str,
    installed: &Value,
    offered: &HashMap<&str, &Value>,
    played: &Value,
) -> Option<Game> {
    let is = |key: &str| installed.get(key).and_then(Value::as_bool);
    if !plain_id(id)
        || is("is_dlc") == Some(true)
        || is("is_installed") == Some(false)
        // What GOG's games share, which Heroic lists beside them.
        || id == "gog-redist"
    {
        return None;
    }
    let offered = offered.get(id).copied();
    let text = |key: &str| {
        installed
            .get(key)
            .or_else(|| offered?.get(key))
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
    };
    let folder = text("install_path")
        .or_else(|| text("path"))
        .or_else(|| text("folder_name"))
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute());
    let name = text("title").and_then(name_of).or_else(|| {
        // Not in what it last fetched: the folder it is in.
        name_of(folder.as_deref()?.file_name()?.to_str()?)
    })?;
    let mut game = Game::new(
        source,
        format!("{}/{id}", store.runner),
        &name,
        Run::Address(format!("heroic://launch/{}/{id}", store.runner)),
    );
    game.folder = folder;
    game.size = ["install_size", "size"]
        .iter()
        .find_map(|key| installed.get(key)?.as_u64())
        .filter(|size| *size > 0);
    if let Some(played) = played.get(id) {
        game.played = played
            .get("lastPlayed")
            .and_then(Value::as_str)
            .and_then(written);
        game.time = played
            .get("totalPlayed")
            .and_then(Value::as_f64)
            .filter(|minutes| minutes.is_finite() && *minutes > 0.)
            .and_then(|played| minutes(played.round() as u64));
    }
    let kept = source.root.join("images-cache");
    // Its square art is the one in portrait, as Heroic names them.
    game.cover = text("art_square").and_then(|address| picture(&kept, address));
    game.hero = ["art_background", "art_cover"]
        .iter()
        .find_map(|key| picture(&kept, text(key)?));
    game.icon = text("art_icon")
        .and_then(|address| picture(&kept, address))
        .map(|icon| icon.path);
    Some(game)
}

/// A moment as Heroic writes one (`2030-01-31T10:20:30.000Z`).
fn written(text: &str) -> Option<SystemTime> {
    SystemTime::try_from(text.parse::<jiff::Timestamp>().ok()?).ok()
}

/// The picture at `address`, as Heroic kept it in `kept`: by the SHA-256 of
/// the address it was fetched from, sized as its grid asks for it. One
/// added by hand is a file of its own.
fn picture(kept: &Path, address: &str) -> Option<Art> {
    if let Some(path) = address.strip_prefix("file://") {
        let bytes = skwir_platform::uri::percent_decode(path);
        let path = PathBuf::from(skwir_core::os_path::from_bytes(bytes));
        return path.is_absolute().then(|| art(path))?;
    }
    if !address.starts_with("https://") && !address.starts_with("http://") {
        let path = PathBuf::from(address);
        return path.is_absolute().then(|| art(path))?;
    }
    ["", "?h=800&resize=1&w=600", "?h=400&resize=1&w=300"]
        .iter()
        .find_map(|sized| art(kept.join(kept_as(&format!("{address}{sized}")))))
}

/// What Heroic names the picture it fetched from `address`.
pub(crate) fn kept_as(address: &str) -> String {
    let hash = sha2::Sha256::digest(address.as_bytes());
    hash.iter().fold(String::new(), |mut name, byte| {
        let _ = write!(name, "{byte:02x}");
        name
    })
}
