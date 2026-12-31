//! `RetroArch`'s playlists: the games found by its scans, a playlist a
//! console (`playlists/*.lpl`), and the box art it keeps of each.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use skwir_core::cancel::CancelToken;

use crate::launcher::{Game, LIBRARY_BYTES, MOST, Part, Read, Run, art_in, bytes, listed, name_of};
use crate::machine::Source;

/// What is read of a playlist.
const KEYS: &[&str] = &["default_core_path", "items", "path", "label", "core_path"];

/// Read the library at `source`: its playlists, each a part of its own.
pub fn read(source: &Arc<Source>) -> Read {
    let playlists = source.root.join("playlists");
    let mut read = Read::of(vec![playlists.clone()]);
    let found = match std::fs::read_dir(&playlists) {
        Ok(found) => found,
        Err(error) => return read.failing(error),
    };
    read.more = found
        .take(1024)
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|kind| kind == "lpl"))
        .map(|path| Part::Playlist(Arc::clone(source), path))
        .collect();
    read
}

/// Read the playlist `list`.
pub fn read_list(source: &Arc<Source>, list: &Path, cancel: &CancelToken) -> Read {
    let mut read = Read::default();
    let games = match bytes(list, LIBRARY_BYTES) {
        Ok(Some(text)) if is_json(&text) => listed(&text, KEYS),
        // Gone meanwhile, or an older one, lines of text: not read.
        Ok(_) => return read,
        Err(error) => return read.failing(error),
    };
    let games = match games {
        Ok(games) => games,
        Err(error) => return read.failing(error),
    };
    let console = list.file_stem().unwrap_or_default();
    let art = source.root.join("thumbnails").join(console);
    let core = games.get("default_core_path").and_then(Value::as_str);
    let items = games.get("items").and_then(Value::as_array);
    for item in items.into_iter().flatten().take(MOST) {
        if cancel.is_cancelled() {
            break;
        }
        read.games.extend(game(source, item, core, &art));
    }
    read
}

/// Whether a playlist is written as `RetroArch` writes them since 1.7.6. An
/// empty one is one it is about to write.
fn is_json(text: &[u8]) -> bool {
    let first = text.iter().find(|byte| !byte.is_ascii_whitespace());
    first.is_none_or(|first| *first == b'{')
}

/// The file `content` is, or is in: `pack.zip#sub/a.rom` is a game in an
/// archive, whose name ends as `RetroArch` knows them.
fn file_of(content: &Path) -> PathBuf {
    let whole = content.to_string_lossy();
    whole
        .match_indices('#')
        .map(|(at, _)| &whole[..at])
        .find(|file| {
            ["zip", "7z", "apk"]
                .iter()
                .any(|kind| crate::launcher::has_extension(file, kind))
        })
        .map_or_else(|| content.to_path_buf(), PathBuf::from)
}

fn game(source: &Arc<Source>, item: &Value, core: Option<&str>, art: &Path) -> Option<Game> {
    let text = |key: &str| item.get(key).and_then(Value::as_str);
    let label = text("label")?;
    let name = name_of(label)?;
    let whole = |path: &str| Some(PathBuf::from(path)).filter(|path| path.is_absolute());
    let content = whole(text("path")?)?;
    // Its own core, else the playlist's; RetroArch asks about one with
    // neither, and plays it once told.
    let core = text("core_path")
        .and_then(whole)
        .or_else(|| core.and_then(whole));
    let key = content.to_string_lossy().into_owned();
    let folder = file_of(&content).parent().map(Path::to_path_buf);
    let run = core.map_or(Run::NoCore, |core| Run::ByCore { core, content });
    let mut game = Game::new(source, key, &name, run);
    game.folder = folder;
    // Its label, what a file's name cannot hold replaced.
    let kept: String = label
        .chars()
        .map(|c| if "&*/:`<>?\\|\"".contains(c) { '_' } else { c })
        .collect();
    game.cover = art_in(&art.join("Named_Boxarts"), &[format!("{kept}.png")]);
    game.hero = art_in(&art.join("Named_Snaps"), &[format!("{kept}.png")]);
    Some(game)
}
