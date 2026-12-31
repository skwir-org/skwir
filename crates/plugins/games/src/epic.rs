//! The Epic Games launcher's library, on Windows and on a Mac: a file for
//! each game installed (`Manifests/*.item`). It keeps no cover on the
//! disk by a game's name, so its games are drawn by their names.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use skwir_core::cancel::CancelToken;

use crate::launcher::{GAME_BYTES, Game, MOST, Read, Run, bytes, name_of, plain_id};
use crate::machine::Source;

/// Read the library at `source`.
pub fn read(source: &Arc<Source>, cancel: &CancelToken) -> Read {
    let root = &source.root;
    let mut read = Read::of(vec![root.clone()]);
    let listed = match std::fs::read_dir(root) {
        Ok(listed) => listed,
        Err(error) => return read.failing(error),
    };
    for entry in listed.flatten().take(MOST) {
        if cancel.is_cancelled() {
            break;
        }
        let path = entry.path();
        if path.extension().is_some_and(|kind| kind == "item")
            && let Ok(Some(bytes)) = bytes(&path, GAME_BYTES)
            && let Ok(item) = serde_json::from_slice(&bytes)
        {
            read.games.extend(game(source, &item));
        }
    }
    read
}

fn game(source: &Arc<Source>, item: &Value) -> Option<Game> {
    let text = |key: &str| item.get(key).and_then(Value::as_str);
    let app = text("AppName").filter(|id| plain_id(id))?;
    let kinds = item.get("AppCategories").and_then(Value::as_array);
    let is_game = kinds.is_none_or(|kinds| kinds.iter().any(|kind| kind == "games"));
    let whole = item.get("bIsIncompleteInstall").and_then(Value::as_bool) != Some(true);
    // A part of another game: what plays is the game.
    let part = text("MainGameAppName").is_some_and(|main| !main.is_empty() && main != app);
    if !is_game || !whole || part {
        return None;
    }
    let name = text("DisplayName").and_then(name_of)?;
    // As its own shortcuts name a game: the store's three ids, or the last
    // alone where the file lacks the others.
    let ids = [text("CatalogNamespace"), text("CatalogItemId")];
    let named = match ids {
        [Some(space), Some(one)] if plain_id(space) && plain_id(one) => {
            format!("{space}%3A{one}%3A{app}")
        }
        _ => app.to_owned(),
    };
    let mut game = Game::new(
        source,
        app,
        &name,
        Run::Address(format!(
            "com.epicgames.launcher://apps/{named}?action=launch&silent=true"
        )),
    );
    game.folder = text("InstallLocation")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute());
    game.size = item
        .get("InstallSize")
        .and_then(Value::as_u64)
        .filter(|size| *size > 0);
    Some(game)
}
