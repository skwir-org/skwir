//! The colors a desktop writes for its applications (ADR-071, amended
//! 2026-12-18; `docs/desktop-colors.md`): a shell that computes its own
//! palette (Mandara, from a theme or from the wallpaper) writes it, by
//! role, in the session's runtime folder, where it lasts as long as the
//! session. Read first under Colors from's Automatic, and followed.
//!
//! What the format says of its reader, kept here: a version other than 1
//! is not read; a key not known is ignored; a color neither `#rrggbb` nor
//! `#rrggbbaa` (its alpha ignored) is as if it were missing; a look
//! lacking `background`, `text` or `accent` is not read, nor a file with
//! no look left or no name.

use icu_properties::CodePointMapData;
use icu_properties::props::GeneralCategory;
use std::path::{Path, PathBuf};

use crate::desktop_style::{Read, Rgb, Scheme, Schemes};

/// The file's name in the runtime folder.
const FILE: &str = "desktop-colors.toml";
/// The largest file read.
const LIMIT: u64 = 64 << 10;
/// The longest name said.
const LONGEST_NAME: usize = 40;

/// What a desktop wrote: its name, said where its colors are named
/// ("Automatic (Mandara)"), and its looks.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Written {
    pub name: String,
    pub schemes: Schemes,
}

impl Written {
    /// Where its colors are said to come from: the desktop, by its name.
    pub fn read(&self) -> Read {
        Read::Desktop(std::borrow::Cow::Owned(self.name.clone()))
    }
}

/// Where the desktop writes it: in the session's runtime folder, none
/// without one.
pub(crate) fn path() -> Option<PathBuf> {
    crate::xdg::runtime_dir().map(|folder| folder.join(FILE))
}

/// What the desktop wrote, where it wrote it now.
pub(crate) fn read() -> Option<Written> {
    read_at(&path()?)
}

/// What the file at `path` says, if it is there and read.
pub(crate) fn read_at(path: &Path) -> Option<Written> {
    let text = match crate::file::read_regular_text(path, LIMIT) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::debug!("{} is not read: {error}", path.display());
            return None;
        }
    };
    let written = parse(&text);
    if written.is_none() {
        tracing::debug!("{} says no colors Skwir reads", path.display());
    }
    written
}

/// The file's text read, if it says what the format asks.
pub(crate) fn parse(text: &str) -> Option<Written> {
    let table: toml::Table = text.parse().ok()?;
    if table.get("version").and_then(toml::Value::as_integer) != Some(1) {
        return None;
    }
    let name = table.get("name")?.as_str()?.trim();
    if name.is_empty() || name.chars().count() > LONGEST_NAME || name.chars().any(unseen) {
        return None;
    }
    // A look is the one its table names, and read only where its colors
    // are that look's: a dark palette written as the light one would be
    // worn as a light look with a dark ground.
    let look = |key: &str| table.get(key)?.as_table().and_then(scheme);
    let schemes = Schemes {
        light: look("light").filter(|scheme| !scheme.is_dark()),
        dark: look("dark").filter(Scheme::is_dark),
    };
    if schemes.is_empty() {
        return None;
    }
    Some(Written {
        name: name.to_owned(),
        schemes,
    })
}

/// Whether `c` is not drawn as itself: a control character (Unicode's
/// Cc), or a format character (Cf), which would turn the text said around
/// it ("Automatic (name)") right to left, or hide in it.
fn unseen(c: char) -> bool {
    matches!(
        CodePointMapData::<GeneralCategory>::new().get(c),
        GeneralCategory::Control | GeneralCategory::Format
    )
}

/// A look's colors as a scheme, if it names its ground, its text and its
/// accent. Its accent is kept over the system's: the desktop wrote it for
/// its applications.
fn scheme(look: &toml::Table) -> Option<Scheme> {
    let color = |key: &str| look.get(key)?.as_str().and_then(hex);
    let bg = color("background")?;
    // The file's `border` is a line drawn to be seen (3:1, a field's
    // edge), where a desktop's `border` elsewhere is as faint as the lines
    // between its areas: Skwir makes those from it (`Scheme::outline`).
    let selection = color("selection").zip(color("selection_text"));
    let terminal = look.get("terminal").and_then(|colors| {
        let colors = colors.as_array()?;
        let colors: Vec<Rgb> = colors
            .iter()
            .map(|color| color.as_str().and_then(hex))
            .collect::<Option<_>>()?;
        <[Rgb; 16]>::try_from(colors).ok()
    });
    Some(Scheme {
        bg,
        surface: color("chrome").unwrap_or(bg),
        text: color("text")?,
        text_muted: color("text_muted"),
        zebra: None,
        border: None,
        outline: color("border"),
        accent: Some(color("accent")?),
        selection,
        error: color("error"),
        warning: color("warning"),
        success: color("success"),
        sidebar: color("sidebar"),
        accent_kept: true,
        accent_ink: color("accent_text"),
        terminal,
    })
}

/// `#rrggbb`, or `#rrggbbaa` with its alpha left out.
fn hex(value: &str) -> Option<Rgb> {
    let digits = value.strip_prefix('#')?;
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| {
        u8::from_str_radix(&digits[i * 2..i * 2 + 2], 16)
            .ok()
            .map(|value| f32::from(value) / 255.)
    };
    Some([channel(0)?, channel(1)?, channel(2)?])
}

#[cfg(test)]
// The channels compared are the same numbers divided alike: equal exactly.
// Colors are written as a desktop writes them, `0xrrggbb`.
#[allow(clippy::float_cmp, clippy::unreadable_literal)]
mod tests {
    use super::*;

    fn rgb(hex: u32) -> Rgb {
        [16, 8, 0].map(|shift| f32::from(((hex >> shift) & 0xff) as u8) / 255.)
    }

    /// A file as Mandara writes it, one look at a time, of the test's own
    /// colors.
    const DARK: &str = "version = 1\n\
        name = \"Mandara\"\n\n\
        [dark]\n\
        background = \"#16131a\"\n\
        chrome = \"#1d1a22\"\n\
        sidebar = \"#1a171e\"\n\
        text = \"#e8e1ea\"\n\
        text_muted = \"#cbc3cf\"\n\
        border = \"#4a4450\"\n\
        accent = \"#D4BBFF\"\n\
        accent_text = \"#3b2463\"\n\
        error = \"#ff8a80\"\n\
        warning = \"#ffc66d\"\n\
        success = \"#7bd88f\"\n\
        terminal = [\"#16131a\", \"#ff8a80\", \"#7bd88f\", \"#ffc66d\", \"#8ab4f8\", \"#d4bbff\", \"#7fdbca\", \"#e8e1ea\", \
                    \"#4a4450\", \"#ffab9f\", \"#9be3a8\", \"#ffd68f\", \"#a8c7fa\", \"#e2d0ff\", \"#a0e8da\", \"#ffffff\"]\n";

    #[test]
    fn a_look_s_colors_are_its_scheme() {
        let written = parse(DARK).expect("read");
        assert_eq!(written.name, "Mandara");
        assert_eq!(written.read(), Read::Desktop("Mandara".into()));
        assert!(written.schemes.light.is_none());
        let dark = written.schemes.dark.expect("the dark look");
        assert_eq!(dark.bg, rgb(0x16131a));
        assert_eq!(dark.surface, rgb(0x1d1a22));
        assert_eq!(dark.sidebar, Some(rgb(0x1a171e)));
        assert_eq!(dark.text, rgb(0xe8e1ea));
        assert_eq!(dark.text_muted, Some(rgb(0xcbc3cf)));
        assert_eq!(
            (dark.border, dark.outline),
            (None, Some(rgb(0x4a4450))),
            "a line drawn to be seen: the lines between areas are made fainter from it"
        );
        assert_eq!(dark.accent, Some(rgb(0xd4bbff)), "either case");
        assert_eq!(dark.accent_ink, Some(rgb(0x3b2463)));
        assert_eq!(dark.selection, None, "derived from the accent");
        assert_eq!(dark.error, Some(rgb(0xff8a80)));
        assert_eq!(dark.warning, Some(rgb(0xffc66d)));
        assert_eq!(dark.success, Some(rgb(0x7bd88f)));
        let terminal = dark.terminal.expect("sixteen");
        assert_eq!((terminal[1], terminal[15]), (rgb(0xff8a80), rgb(0xffffff)));
        assert!(
            dark.accent_kept,
            "the desktop named it for its applications"
        );
        assert!(dark.is_dark());
    }

    #[test]
    fn what_is_missing_is_left_to_derive() {
        let written = parse(
            "version = 1\nname = \"A shell\"\n[light]\n\
             background = \"#fdf8fd\"\ntext = \"#1d1a20\"\naccent = \"#6b4fa0\"\n\
             selection = \"#e9ddff\"\n",
        )
        .expect("read");
        let light = written.schemes.light.expect("the light look");
        assert_eq!(
            light.surface, light.bg,
            "the chrome stepped from the ground later"
        );
        assert_eq!(
            (
                light.text_muted,
                light.border,
                light.outline,
                light.sidebar,
                light.accent_ink
            ),
            (None, None, None, None, None)
        );
        assert_eq!(light.selection, None, "its text missing, neither is read");
        assert_eq!((light.error, light.terminal), (None, None));
        assert!(!light.is_dark());
    }

    #[test]
    fn an_alpha_is_left_out_and_a_color_written_otherwise_is_missing() {
        assert_eq!(hex("#16131aff"), Some(rgb(0x16131a)));
        assert_eq!(
            hex("#16131a80"),
            Some(rgb(0x16131a)),
            "the colors are opaque"
        );
        for wrong in [
            "16131a",
            "#fff",
            "#16131",
            "#16131a8",
            "#1613zz",
            "#16131a\n",
            "purple",
        ] {
            assert_eq!(hex(wrong), None, "{wrong:?}");
        }
        // A wrong optional color is missing; a wrong required one drops
        // its look, and the file with it when no look is left.
        let one = |look: &str| format!("version = 1\nname = \"N\"\n[dark]\n{look}");
        let border = parse(&one(
            "background = \"#000000\"\ntext = \"#ffffff\"\naccent = \"#8ab4f8\"\nborder = \"grey\"\n",
        ))
        .expect("read");
        assert_eq!(border.schemes.dark.unwrap().outline, None);
        assert!(
            parse(&one(
                "background = \"#000000\"\ntext = \"#ffffff\"\naccent = \"blue\"\n"
            ))
            .is_none()
        );
        assert!(parse(&one("background = \"#000000\"\naccent = \"#8ab4f8\"\n")).is_none());
        // A terminal of fifteen, or with one wrong color, is missing.
        let fifteen = one(&format!(
            "background = \"#000000\"\ntext = \"#ffffff\"\naccent = \"#8ab4f8\"\nterminal = [{}]\n",
            vec!["\"#101010\""; 15].join(", ")
        ));
        assert_eq!(
            parse(&fifteen).unwrap().schemes.dark.unwrap().terminal,
            None
        );
        let wrong = one(&format!(
            "background = \"#000000\"\ntext = \"#ffffff\"\naccent = \"#8ab4f8\"\nterminal = [{}, \"red\"]\n",
            vec!["\"#101010\""; 15].join(", ")
        ));
        assert_eq!(parse(&wrong).unwrap().schemes.dark.unwrap().terminal, None);
    }

    /// The file as Mandara 0.56.0 writes it (`mandara_theme::
    /// desktop_colors::render`), byte for byte in its layout: one look, a
    /// line left after the header, every role, the terminal over two lines
    /// with a comma after its last color. Its colors are made up.
    #[test]
    fn the_file_as_mandara_writes_it_is_read_whole() {
        let written = parse(
            "version = 1\nname = \"Mandara\"\n\n[light]\n\
             background = \"#fdf8fd\"\nchrome = \"#f3edf5\"\nsidebar = \"#f8f2fa\"\n\
             text = \"#1d1a20\"\ntext_muted = \"#4a4550\"\nborder = \"#7b7580\"\n\
             accent = \"#6b4fa0\"\naccent_text = \"#ffffff\"\nerror = \"#b3261e\"\n\
             warning = \"#8a5a00\"\nsuccess = \"#1e6b3a\"\n\
             terminal = [\n    \"#1d1a20\", \"#b3261e\", \"#1e6b3a\", \"#8a5a00\", \
             \"#3a5ba0\", \"#6b4fa0\", \"#1f6f6a\", \"#e6e0e9\",\n    \"#4a4550\", \
             \"#d0453b\", \"#2f8a50\", \"#a87400\", \"#5276c4\", \"#8a6cc2\", \"#2f8f88\", \
             \"#fdf8fd\",\n]\n",
        )
        .expect("read");
        assert_eq!(written.name, "Mandara");
        assert!(written.schemes.dark.is_none());
        let light = written.schemes.light.expect("its look");
        assert_eq!((light.bg, light.surface), (rgb(0xfdf8fd), rgb(0xf3edf5)));
        assert_eq!(light.sidebar, Some(rgb(0xf8f2fa)));
        assert_eq!((light.border, light.outline), (None, Some(rgb(0x7b7580))));
        assert_eq!(light.accent_ink, Some(rgb(0xffffff)));
        assert_eq!(
            (light.error, light.success),
            (Some(rgb(0xb3261e)), Some(rgb(0x1e6b3a)))
        );
        let terminal = light.terminal.expect("sixteen");
        assert_eq!((terminal[0], terminal[15]), (rgb(0x1d1a20), rgb(0xfdf8fd)));
    }

    #[test]
    fn both_looks_are_read_each_in_its_place() {
        let both = format!(
            "{DARK}\n[light]\nbackground = \"#fdf8fd\"\ntext = \"#1d1a20\"\naccent = \"#6b4fa0\"\n"
        );
        let written = parse(&both).expect("read");
        assert_eq!(written.schemes.dark.unwrap().bg, rgb(0x16131a));
        assert_eq!(written.schemes.light.unwrap().bg, rgb(0xfdf8fd));
    }

    #[test]
    fn a_look_whose_colors_are_the_other_s_is_not_read() {
        let swapped = "version = 1\nname = \"Shell\"\n\
            [light]\nbackground = \"#16131a\"\ntext = \"#e8e1ea\"\naccent = \"#d4bbff\"\n";
        assert!(
            parse(swapped).is_none(),
            "a dark palette written as the light"
        );
        let both = format!(
            "{DARK}\n[light]\nbackground = \"#101010\"\ntext = \"#f0f0f0\"\naccent = \"#6b4fa0\"\n"
        );
        let written = parse(&both).expect("the dark look read");
        assert!(written.schemes.light.is_none());
        assert!(written.schemes.dark.is_some());
    }

    #[test]
    fn a_file_the_format_does_not_say_is_not_read() {
        let body = "[dark]\nbackground = \"#000000\"\ntext = \"#ffffff\"\naccent = \"#8ab4f8\"\n";
        let file = |head: &str| format!("{head}\n{body}");
        assert!(parse(&file("version = 1\nname = \"Shell\"")).is_some());
        assert!(
            parse(&file("version = 2\nname = \"Shell\"")).is_none(),
            "a later version"
        );
        assert!(parse(&file("version = \"1\"\nname = \"Shell\"")).is_none());
        assert!(parse(&file("name = \"Shell\"")).is_none(), "no version");
        assert!(parse(&file("version = 1")).is_none(), "no name");
        assert!(parse(&file("version = 1\nname = \"  \"")).is_none());
        assert!(
            parse(&file(&format!(
                "version = 1\nname = \"{}\"",
                "n".repeat(41)
            )))
            .is_none()
        );
        assert!(
            parse(&file(&format!(
                "version = 1\nname = \"{}\"",
                "é".repeat(40)
            )))
            .is_some()
        );
        assert!(parse(&file("version = 1\nname = \"Shell\\u001b[31m\"")).is_none());
        for unseen in ["\\u202e", "\\u2067", "\\u200f", "\\ufeff", "\\U000E0041"] {
            assert!(
                parse(&file(&format!("version = 1\nname = \"Shell{unseen}\""))).is_none(),
                "{unseen}: a format character"
            );
        }
        assert!(
            parse("version = 1\nname = \"Shell\"\n").is_none(),
            "no look"
        );
        assert!(
            parse("version = 1\nname = \"Shell\"\n[dusk]\nbackground = \"#000000\"\n").is_none()
        );
        assert!(parse("not = toml = at all").is_none());
        // What a later version 1 adds is ignored.
        let added =
            file("version = 1\nname = \"Shell\"\nwallpaper = \"/a.png\"") + "corner_radius = 12\n";
        assert!(parse(&added).is_some());
    }

    #[test]
    fn the_file_is_read_where_it_is_and_nothing_where_it_is_not() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(FILE);
        assert_eq!(read_at(&path), None, "not written");
        std::fs::write(&path, DARK).unwrap();
        assert_eq!(read_at(&path).unwrap().name, "Mandara");
        std::fs::write(&path, "x".repeat(usize::try_from(LIMIT).unwrap() + 1)).unwrap();
        assert_eq!(read_at(&path), None, "larger than a palette");
    }
}
