//! Bottles' library: the programs the user put in it (`library.yml`), each
//! a program of a bottle.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use skwir_core::cancel::CancelToken;
use yaml_rust2::parser::{Event, Parser};

use crate::launcher::{GAME_BYTES, Game, MOST, Picture, Read, Run, is_link, name_of};
use crate::machine::Source;

/// Read the library at `source`.
pub fn read(source: &Arc<Source>, cancel: &CancelToken) -> Read {
    let root = &source.root;
    let mut read = Read::of(vec![root.clone()]);
    // Thousands of programs; more of it would take the parser seconds.
    let text = skwir_core::fs::file::read_regular_text(&root.join("library.yml"), GAME_BYTES);
    let listed = match text
        .map_err(Into::into)
        .and_then(|text| programs(&text, cancel))
    {
        Ok(listed) => listed,
        Err(error) => return read.failing(error),
    };
    for one in listed {
        if cancel.is_cancelled() {
            break;
        }
        read.games.extend(game(source, one));
    }
    read
}

/// A program of the library, as its file says it.
#[derive(Debug, Default, PartialEq, Eq)]
struct Program {
    id: String,
    name: String,
    bottle: String,
    folder: String,
    thumbnail: String,
    icon: String,
}

/// The programs `text` lists, each under an id: read as the parser meets
/// them, so an alias (which Bottles writes none of) is never followed, and
/// a file that names itself over and over holds nothing.
fn programs(text: &str, cancel: &CancelToken) -> anyhow::Result<Vec<Program>> {
    let mut parser = Parser::new_from_str(text);
    let mut programs: Vec<Program> = Vec::new();
    // The keys the value met is under, the outermost first; a key none yet
    // where the next text is one.
    let mut under: Vec<Option<String>> = Vec::new();
    let mut lists = 0_usize;
    loop {
        if cancel.is_cancelled() {
            return Ok(programs);
        }
        let (event, _) = parser
            .next_token()
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        match event {
            Event::StreamEnd => return Ok(programs),
            Event::MappingStart(..) => {
                anyhow::ensure!(under.len() < 32, "keys too deep");
                if under.len() == 1 {
                    if programs.len() == MOST {
                        return Ok(programs);
                    }
                    programs.push(Program {
                        id: under[0].clone().unwrap_or_default(),
                        ..Program::default()
                    });
                }
                under.push(None);
            }
            Event::MappingEnd => {
                under.pop();
                took(&mut under);
            }
            Event::SequenceStart(..) => lists += 1,
            Event::SequenceEnd => {
                lists = lists.saturating_sub(1);
                if lists == 0 {
                    took(&mut under);
                }
            }
            Event::Scalar(value, ..) if lists == 0 => {
                match under.last_mut() {
                    Some(key @ None) => {
                        *key = Some(value);
                        continue;
                    }
                    Some(Some(_)) => {
                        let path: Vec<&str> = under
                            .iter()
                            .map(|key| key.as_deref().unwrap_or(""))
                            .collect();
                        if let (Some(program), [_, rest @ ..]) = (programs.last_mut(), &path[..]) {
                            match rest {
                                ["name"] => program.name = value,
                                ["thumbnail"] => program.thumbnail = value,
                                ["icon"] => program.icon = value,
                                ["bottle", "name"] => program.bottle = value,
                                ["bottle", "path"] => program.folder = value,
                                _ => {}
                            }
                        }
                    }
                    None => {}
                }
                took(&mut under);
            }
            Event::Alias(_) if lists == 0 => took(&mut under),
            _ => {}
        }
    }
}

/// A key's value was met: what comes next is a key.
fn took(under: &mut [Option<String>]) {
    if let Some(key) = under.last_mut() {
        *key = None;
    }
}

/// Whether `name` names one thing in a folder.
fn one_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..") && !name.contains(['/', '\\', '\0'])
}

fn game(source: &Arc<Source>, one: Program) -> Option<Game> {
    let name = name_of(&one.name)?;
    let words = |text: &str| {
        !text.is_empty()
            && !text.starts_with('-')
            && text.len() <= 512
            && !text.chars().any(char::is_control)
    };
    // Named to its command as it is: a name that reads as an option is
    // none of its programs'.
    if !words(&one.bottle) || !words(&one.name) || one.id.is_empty() {
        return None;
    }
    let mut game = Game::new(
        source,
        one.id,
        &name,
        Run::InBottle {
            bottle: one.bottle,
            program: one.name,
        },
    );
    let bottle = one_name(&one.folder).then(|| source.root.join("bottles").join(&one.folder));
    // One moved to another drive, a link left in its place, is not looked
    // into with the others: that drive may not answer.
    let moved = bottle.as_deref().is_some_and(is_link);
    let bottle = bottle.filter(|bottle| moved || bottle.is_dir());
    // `grid:<file>`: a cover it kept in the bottle.
    let cover = one.thumbnail.strip_prefix("grid:");
    if let Some(file) = cover.filter(|file| one_name(file))
        && let Some(bottle) = &bottle
    {
        let cover = bottle.join("grids").join(file);
        if moved {
            game.elsewhere.push((Picture::Cover, cover));
        } else {
            game.pictured(Picture::Cover, cover);
        }
    }
    let icon = PathBuf::from(&one.icon);
    if icon.is_absolute() {
        game.pictured(Picture::Icon, icon);
    }
    game.folder = bottle.map(|bottle| {
        let drive = bottle.join("drive_c");
        if !moved && Path::is_dir(&drive) {
            drive
        } else {
            bottle
        }
    });
    Some(game)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn programs(text: &str) -> anyhow::Result<Vec<Program>> {
        super::programs(text, &CancelToken::new())
    }

    #[test]
    fn programs_are_read_as_bottles_writes_them() {
        let read = programs(
            "0b1:\n  bottle:\n    name: Night Shift\n    path: Night-Shift\n  icon: com.x\n  id: x1\n  name: 'Harbour: Lights'\n  tags: [a, {b: c}]\n  thumbnail: grid:a.png\n0b2: {name: \"\\u6E2F\", bottle: {name: B, path: B}}\n",
        )
        .unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].id, "0b1");
        assert_eq!(read[0].name, "Harbour: Lights");
        assert_eq!(read[0].bottle, "Night Shift");
        assert_eq!(read[0].folder, "Night-Shift");
        assert_eq!(read[0].thumbnail, "grid:a.png");
        assert_eq!((&*read[1].name, &*read[1].bottle), ("港", "B"));
        assert!(programs("a: {b: [").is_err());
        assert_eq!(programs("").unwrap(), Vec::new());
        assert_eq!(programs("null").unwrap(), Vec::new());
    }

    /// Aliases that multiply when followed are not followed.
    #[test]
    fn an_alias_is_never_followed() {
        let mut text = String::from("a: &a [x, x, x, x, x, x, x, x]\n");
        for (now, before) in ('b'..='z').zip('a'..='y') {
            use std::fmt::Write as _;
            let _ = writeln!(
                text,
                "{now}: &{now} [{}*{before}]",
                format!("*{before}, ").repeat(8)
            );
        }
        assert_eq!(programs(&text).unwrap(), Vec::new());
    }
}
