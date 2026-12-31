//! The games of this computer (ADR-184): what a game's row says of it,
//! read by the plugin that lists them (`games`) and by the view that
//! shows them by their covers, which know each other by these fields
//! alone. A game is a place (`EntryId::place`), never a folder: no gesture
//! on files (Delete, Rename, Cut) can reach what a launcher installed.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::entry::{Entry, Metadata, Provenance, Value, keys};

/// The scheme of the games' place.
pub const SCHEME: &str = "games";

/// The view of its own the place asks (`LocationProvider::view`).
pub const VIEW: &str = "games";

/// The launcher that installed it, by its id (`steam`): text.
pub const LAUNCHER: &str = "games.launcher";
/// The launcher's own name (`Steam`): text, never translated.
pub const LAUNCHER_NAME: &str = "games.launcher_name";
/// Its cover, in portrait: a picture on this disk ([`Art`]).
pub const COVER: &str = "games.cover";
/// Its wide picture, behind the game played last: a picture ([`Art`]).
pub const HERO: &str = "games.hero";

/// A picture a launcher keeps of a game, on this disk.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Art {
    pub path: PathBuf,
    /// When it last changed: a cover chosen anew at the same path is
    /// another picture.
    pub modified: Option<SystemTime>,
}

impl Art {
    /// It as a row's field; none where its path is no text, as a field
    /// holds text.
    pub fn value(&self) -> Option<Value> {
        let mut parts = vec![Value::Text(self.path.to_str()?.into())];
        parts.extend(self.modified.map(Value::Time));
        Some(Value::List(parts))
    }

    /// The picture `key` ([`COVER`], [`HERO`]) of a row.
    pub fn of(metadata: &Metadata, key: &str) -> Option<Art> {
        let Value::List(parts) = metadata.value(key)? else {
            return None;
        };
        let path = PathBuf::from(parts.first()?.as_str()?);
        path.is_absolute().then(|| Art {
            path,
            modified: parts.get(1).and_then(Value::as_time),
        })
    }
}

/// What a game's row says of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    pub launcher: Arc<str>,
    pub launcher_name: Arc<str>,
    pub cover: Option<Art>,
    pub hero: Option<Art>,
    /// Its icon, a small picture on this disk (`keys::ICON`, so every view
    /// draws it).
    pub icon: Option<PathBuf>,
    /// When it was last played, as its launcher noted it.
    pub played: Option<SystemTime>,
    /// How long it was played in all.
    pub time: Option<Duration>,
    /// What it takes on the disk.
    pub size: Option<u64>,
}

impl Game {
    /// Say it on `entry`, in the plugin `by`'s name.
    pub fn say_on(&self, entry: &mut Entry, by: &str) {
        let by = || Provenance::Plugin { name: by.into() };
        let mut set = |key: &str, value: Option<Value>| {
            if let Some(value) = value {
                entry.metadata.set(key, value, by());
            }
        };
        set(LAUNCHER, Some(Value::Text(Arc::clone(&self.launcher))));
        set(
            LAUNCHER_NAME,
            Some(Value::Text(Arc::clone(&self.launcher_name))),
        );
        set(COVER, self.cover.as_ref().and_then(Art::value));
        set(HERO, self.hero.as_ref().and_then(Art::value));
        // The desktop's for games where it has none, never a folder's.
        let icon = self.icon.as_deref().and_then(Path::to_str);
        set(
            keys::ICON,
            Some(Value::Text(icon.unwrap_or("input-gaming").into())),
        );
        set(keys::ACCESSED, self.played.map(Value::Time));
        set(
            keys::DURATION,
            self.time
                .and_then(|time| u64::try_from(time.as_millis()).ok())
                .map(Value::UInt),
        );
        set(keys::SIZE, self.size.map(Value::UInt));
    }

    /// What `metadata` says of a game; none where it is no game's.
    pub fn of(metadata: &Metadata) -> Option<Game> {
        let text = |key: &str| match metadata.value(key)? {
            Value::Text(text) => Some(Arc::clone(text)),
            _ => None,
        };
        Some(Game {
            launcher: text(LAUNCHER)?,
            launcher_name: text(LAUNCHER_NAME)?,
            cover: Art::of(metadata, COVER),
            hero: Art::of(metadata, HERO),
            icon: text(keys::ICON)
                .map(|icon| PathBuf::from(&*icon))
                .filter(|icon| icon.is_absolute()),
            played: metadata.value(keys::ACCESSED).and_then(Value::as_time),
            time: metadata
                .value(keys::DURATION)
                .and_then(Value::as_u64)
                .map(Duration::from_millis),
            size: metadata.value(keys::SIZE).and_then(Value::as_u64),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::{EntryId, EntryKind};

    /// A game's row gives back what was said on it; another row is none.
    #[test]
    fn a_row_says_its_game() {
        let mut entry = Entry::new(EntryId::place(7), "Harbour Lights", EntryKind::Directory);
        assert_eq!(Game::of(&entry.metadata), None);
        let game = Game {
            launcher: "steam".into(),
            launcher_name: "Steam".into(),
            cover: Some(Art {
                path: std::env::temp_dir().join("cover.jpg"),
                modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(5)),
            }),
            hero: None,
            icon: None,
            played: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(9)),
            time: Some(Duration::from_mins(90)),
            size: Some(12),
        };
        game.say_on(&mut entry, "games");
        assert_eq!(Game::of(&entry.metadata), Some(game));
    }

    /// A picture named by a path that leads from nowhere is none: only a
    /// whole path is read.
    #[test]
    fn a_picture_is_named_by_a_whole_path() {
        let mut entry = Entry::new(EntryId::place(7), "x", EntryKind::Directory);
        entry.metadata.set(
            COVER,
            Value::List(vec![Value::Text("covers/a.jpg".into())]),
            Provenance::Plugin { name: "x".into() },
        );
        assert_eq!(Art::of(&entry.metadata, COVER), None);
    }
}
