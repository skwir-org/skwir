//! Lutris' library, from the SQLite database it keeps of it (`pga.db`),
//! read as it is on the disk, never locked nor written.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::limits::Limit;
use rusqlite::{Connection, OpenFlags, Row};
use skwir_core::cancel::CancelToken;

use crate::launcher::{Game, MOST, Read, Run, art_in, minutes, moment, name_of, pictures};
use crate::machine::{Source, Way};

/// The most bytes a value of the database may hold: a name, a path.
const CELL: i32 = 1 << 20;

/// Read the library at `source`.
pub fn read(source: &Arc<Source>, cancel: &CancelToken) -> Read {
    let mut read = Read::of(vec![source.root.clone()]);
    match games(source, cancel) {
        Ok(games) => {
            read.games = games;
            read
        }
        Err(error) => read.failing(plain(error)),
    }
}

/// `error` as `SQLite` words it, once and without its number.
fn plain(error: anyhow::Error) -> anyhow::Error {
    match error.downcast() {
        Ok(rusqlite::Error::SqliteFailure(_, Some(said))) => anyhow::Error::msg(said),
        Ok(error) => error.into(),
        Err(error) => error,
    }
}

fn games(source: &Arc<Source>, cancel: &CancelToken) -> anyhow::Result<Vec<Game>> {
    let database = open(&source.root.join("pga.db"), cancel)?;
    let has = columns(&database, "games")?;
    anyhow::ensure!(
        has.iter().any(|column| column == "installed"),
        "no table of games in it"
    );
    let categories = hidden(&database)?;
    // Each only where this Lutris has it: an older one keeps fewer.
    let column = |name: &str| {
        if !has.iter().any(|column| column == name) {
            format!("NULL AS {name}")
        } else if matches!(name, "name" | "slug" | "runner" | "directory") {
            format!("substr({name}, 1, 4096)")
        } else {
            name.to_owned()
        }
    };
    let asked: Vec<String> = [
        "id",
        "name",
        "slug",
        "runner",
        "directory",
        "lastplayed",
        "playtime",
        "hidden",
    ]
    .into_iter()
    .map(column)
    .collect();
    let mut statement = database.prepare(&format!(
        "SELECT {} FROM games WHERE installed = 1 LIMIT {MOST}",
        asked.join(", ")
    ))?;
    let art = Folders::of(source);
    let mut games = Vec::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        games.extend(game(source, &art, categories.as_ref(), row));
    }
    Ok(games)
}

/// The games in Lutris' category of the hidden ones, where it keeps
/// categories; it keeps the column of before too, as it last was.
fn hidden(database: &Connection) -> anyhow::Result<Option<HashSet<i64>>> {
    let has = |table: &str, asked: [&str; 2]| {
        let columns = columns(database, table)?;
        let has = |name: &str| columns.iter().any(|column| column == name);
        anyhow::Ok(asked.into_iter().all(has))
    };
    if !has("categories", ["id", "name"])? || !has("games_categories", ["game_id", "category_id"])?
    {
        return Ok(None);
    }
    let mut statement = database.prepare(&format!(
        "SELECT game_id FROM games_categories WHERE category_id IN \
         (SELECT id FROM categories WHERE name = '.hidden') LIMIT {MOST}"
    ))?;
    let ids = statement.query_map([], |row| row.get::<_, Option<i64>>(0))?;
    Ok(Some(ids.filter_map(|id| id.ok().flatten()).collect()))
}

fn open(path: &Path, cancel: &CancelToken) -> anyhow::Result<Connection> {
    // SQLite opens whatever it is named, and waits at a pipe.
    skwir_core::fs::file::open_regular(path)?;
    // As it is: no lock taken that Lutris would wait for, nothing written
    // beside it.
    let uri = format!("{}?immutable=1", skwir_platform::uri::sqlite_uri(path));
    let mut database = Connection::open_with_flags(
        uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    database.pragma_update(None, "trusted_schema", false)?;
    database.set_limit(Limit::SQLITE_LIMIT_LENGTH, CELL)?;
    let cancel = cancel.clone();
    // Whatever a damaged file makes of the question, it ends.
    let mut left = 100_000_u32;
    database.progress_handler(
        1000,
        Some(move || {
            left = left.saturating_sub(1);
            left == 0 || cancel.is_cancelled()
        }),
    )?;
    Ok(database)
}

/// The columns of `table` that are written in the file; none where it is no
/// table of its own (a view makes up its rows as they are read).
fn columns(database: &Connection, table: &str) -> anyhow::Result<Vec<String>> {
    let tables: i64 = database.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = ?1 AND rootpage > 0",
        [table],
        |row| row.get(0),
    )?;
    if tables != 1 {
        return Ok(Vec::new());
    }
    let mut statement = database.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = statement
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<_, _>>()?;
    Ok(names)
}

/// Where Lutris keeps its pictures: with its data since 0.5.14, in its
/// cache before; its icons among the desktop's.
struct Folders {
    covers: Vec<PathBuf>,
    banners: Vec<PathBuf>,
    icons: Option<PathBuf>,
}

impl Folders {
    fn of(source: &Source) -> Folders {
        // The user's data and cache as this Lutris has them: a Flatpak's
        // are its own.
        let data = source.root.parent();
        let cache = match source.way {
            Way::Flatpak(_) => data
                .and_then(Path::parent)
                .map(|app| app.join("cache/lutris")),
            _ => skwir_core::xdg::tools::cache_home().map(|cache| cache.join("lutris")),
        };
        let both = |name: &str| {
            std::iter::once(source.root.join(name))
                .chain(cache.as_ref().map(|cache| cache.join(name)))
                .collect()
        };
        Folders {
            covers: both("coverart"),
            banners: both("banners"),
            icons: data.map(|data| data.join("icons/hicolor/128x128/apps")),
        }
    }
}

fn game(
    source: &Arc<Source>,
    art: &Folders,
    hidden: Option<&HashSet<i64>>,
    row: &Row<'_>,
) -> Option<Game> {
    let id: i64 = row.get(0).ok()?;
    let name = name_of(&row.get::<_, String>(1).ok()?)?;
    let text = |at: usize| row.get::<_, Option<String>>(at).ok().flatten();
    // Steam's own games, which Lutris lists as it finds them there.
    if id <= 0 || text(3).as_deref() == Some("steam") {
        return None;
    }
    let is_hidden = hidden.map_or_else(
        || row.get::<_, Option<i64>>(7).ok().flatten() == Some(1),
        |hidden| hidden.contains(&id),
    );
    if is_hidden {
        return None;
    }
    let mut game = Game::new(
        source,
        id.to_string(),
        &name,
        Run::Address(format!("lutris:rungameid/{id}")),
    );
    game.folder = text(4)
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute() && folder.parent().is_some());
    game.played = row
        .get::<_, Option<i64>>(5)
        .ok()
        .flatten()
        .and_then(|seconds| moment(u64::try_from(seconds).ok()?));
    // In hours.
    game.time = row
        .get::<_, Option<f64>>(6)
        .ok()
        .flatten()
        .filter(|hours| hours.is_finite() && *hours > 0.)
        .and_then(|hours| minutes((hours * 60.).round() as u64));
    let slug = text(2).filter(|slug| crate::launcher::plain_id(slug));
    if let Some(slug) = slug {
        let names = pictures(&slug);
        game.cover = art.covers.iter().find_map(|folder| art_in(folder, &names));
        game.hero = art.banners.iter().find_map(|folder| art_in(folder, &names));
        game.icon = art
            .icons
            .as_ref()
            .and_then(|icons| art_in(icons, &pictures(&format!("lutris_{slug}"))))
            .map(|icon| icon.path);
    }
    Some(game)
}
