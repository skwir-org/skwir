//! The system's fonts as skwir asks of them (ADR-073): which families can
//! write a text skwir shows, which of those are monospaced, and the family
//! one of fontconfig's aliases stands for. On Linux fontconfig answers:
//! its program `fc-list`, as the `MuPDF` worker asks it, and its index
//! of the fonts skwir draws with for an alias (`system_fonts`); on macOS
//! Core Text (the font collection, each face's
//! character set and traits), on Windows DirectWrite (the system's
//! collection, each family's first face). fontconfig's aliases are
//! Linux's: elsewhere a name is taken as it is. Skwir's own fonts, Inter and JetBrains Mono, come with its packages
//! (`CARRIED`, `bundled`, ADR-118).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The largest font file a package carries is read whole up to this.
const FONT_FILE: u64 = 8 << 20;

/// The families skwir's packages carry (ADR-118): Inter for the interface,
/// JetBrains Mono for code. A family's files are named as its release
/// names them (`tools/package/fonts.py`): the family without its spaces,
/// a dash, the style (`Inter-SemiBold.ttf`, `JetBrainsMono-Italic.ttf`).
pub const CARRIED: [&str; 2] = ["Inter", "JetBrains Mono"];

/// The font files of `families` (of `CARRIED`) skwir's packages carry,
/// each with its family, read whole: those in `skwir/fonts` of its data
/// folder beside the program (`share` next to it on Windows, above it on
/// Linux, a Mac's `Resources/share`). None for a build not packaged, nor
/// for a family not asked. Reads the disk: call it off the window's
/// thread (`fonts::read_ahead` in the UI).
pub fn bundled(families: &[&str]) -> Vec<(&'static str, Vec<u8>)> {
    let Some(folder) = skwir_core::folders::program().and_then(bundled_beside) else {
        return Vec::new();
    };
    read_carried(&folder, families)
}

/// The font files of `families` (of `CARRIED`) skwir's packages carry, as
/// `bundled` finds them, by path: for a program that opens them itself
/// (the print helper). None for a build not packaged.
pub fn bundled_files(families: &[&str]) -> Vec<PathBuf> {
    skwir_core::folders::program()
        .and_then(bundled_beside)
        .map(|folder| carried_in(&folder, families))
        .unwrap_or_default()
        .into_iter()
        .map(|(_, path)| path)
        .collect()
}

/// The font files of `families` in `folder`, as `bundled` reads them.
fn read_carried(folder: &Path, families: &[&str]) -> Vec<(&'static str, Vec<u8>)> {
    carried_in(folder, families)
        .into_iter()
        .filter_map(
            |(family, path)| match crate::file::read_regular(&path, FONT_FILE) {
                Ok(bytes) => Some((family, bytes)),
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "a font skwir carries is unread");
                    None
                }
            },
        )
        .collect()
}

/// The font files of `families` in `folder`, each with its family, in
/// order of their names.
fn carried_in(folder: &Path, families: &[&str]) -> Vec<(&'static str, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<(&'static str, PathBuf)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("ttf") || ext.eq_ignore_ascii_case("otf")
                })
        })
        .filter_map(|path| {
            let family = family_of(path.file_name()?.to_str()?)?;
            families.contains(&family).then_some((family, path))
        })
        .collect();
    files.sort();
    files
}

/// The family of `CARRIED` a carried file's name says it is of.
fn family_of(name: &str) -> Option<&'static str> {
    CARRIED.into_iter().find(|family| {
        name.strip_prefix(&*family.replace(' ', ""))
            .is_some_and(|rest| rest.starts_with('-'))
    })
}

/// The folder of the fonts a package put beside the program in `bin`.
fn bundled_beside(bin: &Path) -> Option<PathBuf> {
    crate::carried::beside(bin, "fonts", Path::is_dir)
}

/// Whether `name` is one of fontconfig's generic families, which no text
/// system but fontconfig resolves: GNOME named `Sans 11` and
/// `Monospace 11` before its 48th release.
pub fn is_alias(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "sans" | "sans-serif" | "serif" | "monospace" | "mono" | "system-ui"
    )
}

/// The family `name` stands for: itself, unless it is an alias
/// (`is_alias`), which is the family fontconfig matches it to where it
/// can, as the fonts skwir draws with take it (`system_fonts`). The first
/// time, it may load fontconfig's configuration: on a worker.
pub fn unalias(name: &str) -> String {
    if !is_alias(name) {
        return name.to_owned();
    }
    imp::matched(name).unwrap_or_else(|| name.to_owned())
}

/// What the system says of its families, each by every name the text
/// system may know it by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Families {
    /// The families with a face that writes Latin: gpui writes in a face
    /// only when it has the letter `m`, the others (Balinese, Arabic,
    /// emoji) being fallbacks for what the one written in lacks.
    pub latin: HashSet<String>,
    /// Of those, the ones whose glyphs are of one width (or two, CJK's).
    pub monospaced: HashSet<String>,
}

/// The families as the system says them, or `None` where it does not
/// (`fc-list` missing, a collection that could not be read). It runs
/// `fc-list`, or reads every face's facts: on a worker.
pub fn families() -> Option<Families> {
    imp::families()
}

/// The families of `fc-list ':charset=6d' --format
/// '%{spacing}\t%{family}\n'`: the faces with an `m`, monospaced when
/// their spacing is fontconfig's mono (100), dual (90, CJK's double width)
/// or charcell (110); a proportional face prints no spacing. A family has
/// its names apart by commas.
// Read only where fontconfig answers; tested on every system.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse(listed: &str) -> Families {
    let mut families = Families::default();
    for (spacing, names) in listed.lines().filter_map(|line| line.split_once('\t')) {
        let mono = matches!(spacing.trim(), "90" | "100" | "110");
        for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            families.latin.insert(name.to_owned());
            if mono {
                families.monospaced.insert(name.to_owned());
            }
        }
    }
    families
}

#[cfg(target_os = "linux")]
mod imp {
    use std::process::Command;
    use std::time::Duration;

    /// What fontconfig lists of every face: a line each, a few hundred
    /// bytes; a system with thousands of faces stays well under this.
    const LISTED: u64 = 4 * 1024 * 1024;

    fn run(command: &mut Command, output: u64) -> Option<String> {
        let finished = crate::process::run_capped(
            command,
            None,
            &skwir_core::CancelToken::new(),
            Duration::from_secs(5),
            output,
        )
        .ok()?;
        finished
            .status
            .success()
            .then(|| String::from_utf8_lossy(&finished.stdout).into_owned())
    }

    /// The family fontconfig's index takes `alias` for, the one a
    /// drawing, a book's page and a print job are set in.
    pub(super) fn matched(alias: &str) -> Option<String> {
        crate::system_fonts::system().unalias(alias)
    }

    pub(super) fn families() -> Option<super::Families> {
        let listed = run(
            crate::process::command("fc-list").args([
                ":charset=6d",
                "--format",
                "%{spacing}\t%{family}\n",
            ]),
            LISTED,
        )?;
        Some(super::parse(&listed))
    }
}

/// Core Text's faces: a family of a face with an `m`, by its name and the
/// name it has in the user's language, monospaced where its traits say.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // Core Text's font collection.
mod imp {
    use objc2_core_foundation::{CFCharacterSet, CFDictionary, CFNumber, CFString, CFType};
    use objc2_core_text::{
        CTFontCollection, CTFontDescriptor, CTFontSymbolicTraits, kCTFontCharacterSetAttribute,
        kCTFontFamilyNameAttribute, kCTFontSymbolicTrait, kCTFontTraitsAttribute,
    };

    pub(super) fn matched(_: &str) -> Option<String> {
        None
    }

    pub(super) fn families() -> Option<super::Families> {
        // SAFETY: every face installed, no options; descriptors read only
        // through their documented attributes, each checked for its type.
        unsafe {
            let collection = CTFontCollection::from_available_fonts(None);
            let descriptors = collection.matching_font_descriptors()?;
            let descriptors = descriptors.cast_unchecked::<CTFontDescriptor>();
            let mut families = super::Families::default();
            for descriptor in descriptors.iter() {
                let writes_latin = descriptor
                    .attribute(kCTFontCharacterSetAttribute)
                    .and_then(|set| set.downcast::<CFCharacterSet>().ok())
                    .is_some_and(|set| set.is_long_character_member(u32::from('m')));
                if !writes_latin {
                    continue;
                }
                let mono = descriptor
                    .attribute(kCTFontTraitsAttribute)
                    .and_then(|traits| traits.downcast::<CFDictionary>().ok())
                    .and_then(|traits| {
                        traits
                            .cast_unchecked::<CFString, CFType>()
                            .get(kCTFontSymbolicTrait)
                    })
                    .and_then(|value| value.downcast::<CFNumber>().ok())
                    .and_then(|number| number.as_i64())
                    .is_some_and(|bits| {
                        u32::try_from(bits & i64::from(u32::MAX)).unwrap_or(0)
                            & CTFontSymbolicTraits::TraitMonoSpace.0
                            != 0
                    });
                let names = [
                    descriptor.attribute(kCTFontFamilyNameAttribute),
                    descriptor
                        .localized_attribute(kCTFontFamilyNameAttribute, std::ptr::null_mut()),
                ];
                for name in names
                    .into_iter()
                    .flatten()
                    .filter_map(|name| name.downcast::<CFString>().ok())
                {
                    let name = name.to_string();
                    if mono {
                        families.monospaced.insert(name.clone());
                    }
                    families.latin.insert(name);
                }
            }
            Some(families)
        }
    }
}

/// DirectWrite's families: one whose first face has an `m`, by each of
/// its names (one a language), monospaced where that face says.
#[cfg(windows)]
#[allow(unsafe_code)] // DirectWrite's font collection.
mod imp {
    use ::windows::Win32::Graphics::DirectWrite::{
        DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_WEIGHT_NORMAL, DWriteCreateFactory, IDWriteFactory, IDWriteFont1,
        IDWriteLocalizedStrings,
    };
    use ::windows::core::Interface as _;

    pub(super) fn matched(_: &str) -> Option<String> {
        None
    }

    /// Every name of `names`.
    fn each(names: &IDWriteLocalizedStrings) -> Vec<String> {
        // SAFETY: indices below the count, each name read into a buffer
        // of the length the strings say it has, and its NUL.
        unsafe {
            (0..names.GetCount())
                .filter_map(|index| {
                    let length = names.GetStringLength(index).ok()?;
                    let mut name = vec![0u16; usize::try_from(length).ok()? + 1];
                    names.GetString(index, &mut name).ok()?;
                    name.truncate(usize::try_from(length).ok()?);
                    Some(String::from_utf16_lossy(&name))
                })
                .collect()
        }
    }

    pub(super) fn families() -> Option<super::Families> {
        // SAFETY: the shared factory and its system collection, each
        // family and face asked through their interfaces within counts
        // they give.
        unsafe {
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .inspect_err(|error| tracing::debug!("the system's fonts: {error}"))
                .ok()?;
            let mut collection = None;
            factory
                .GetSystemFontCollection(&raw mut collection, false)
                .ok()?;
            let collection = collection?;
            let mut families = super::Families::default();
            for index in 0..collection.GetFontFamilyCount() {
                let Ok(family) = collection.GetFontFamily(index) else {
                    continue;
                };
                let Ok(face) = family.GetFirstMatchingFont(
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                ) else {
                    continue;
                };
                if !face
                    .HasCharacter(u32::from('m'))
                    .is_ok_and(::windows::core::BOOL::as_bool)
                {
                    continue;
                }
                let mono = face
                    .cast::<IDWriteFont1>()
                    .is_ok_and(|face| face.IsMonospacedFont().as_bool());
                let Ok(names) = family.GetFamilyNames() else {
                    continue;
                };
                for name in each(&names) {
                    if mono {
                        families.monospaced.insert(name.clone());
                    }
                    families.latin.insert(name);
                }
            }
            Some(families)
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod imp {
    pub(super) fn matched(_: &str) -> Option<String> {
        None
    }

    pub(super) fn families() -> Option<super::Families> {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_fonts_a_package_carries_are_found_beside_the_program() {
        let root = tempfile::tempdir().unwrap();
        let program = |layout: &str| {
            let at = root.path().join(layout);
            std::fs::create_dir_all(&at).unwrap();
            at
        };
        // Linux's: share above bin.
        let bin = program("linux/usr/bin");
        std::fs::create_dir_all(root.path().join("linux/usr/share/skwir/fonts")).unwrap();
        assert!(super::bundled_beside(&bin).is_some_and(|f| f.ends_with("share/skwir/fonts")));
        // Windows': share beside the program.
        let win = program("windows/skwir");
        std::fs::create_dir_all(win.join("share/skwir/fonts")).unwrap();
        assert!(super::bundled_beside(&win).is_some());
        // A Mac's bundle: Resources/share beside MacOS.
        let mac = program("mac/skwir.app/Contents/MacOS");
        std::fs::create_dir_all(
            root.path()
                .join("mac/skwir.app/Contents/Resources/share/skwir/fonts"),
        )
        .unwrap();
        assert!(super::bundled_beside(&mac).is_some());
        // A build not packaged carries none.
        assert_eq!(super::bundled_beside(&program("build/debug")), None);
    }

    #[test]
    fn only_the_families_asked_are_read_each_file_with_its_family() {
        let folder = tempfile::tempdir().unwrap();
        for name in [
            "Inter-Regular.ttf",
            "Inter-SemiBold.ttf",
            "InterDisplay-Bold.ttf",
            "JetBrainsMono-Italic.ttf",
            "JetBrainsMono-Regular.otf",
            "Other-Regular.ttf",
            "README.txt",
        ] {
            std::fs::write(folder.path().join(name), name).unwrap();
        }
        let read = |families: &[&str]| -> Vec<(&str, String)> {
            super::read_carried(folder.path(), families)
                .into_iter()
                .map(|(family, bytes)| (family, String::from_utf8(bytes).unwrap()))
                .collect()
        };
        assert_eq!(
            read(&["JetBrains Mono"]),
            [
                ("JetBrains Mono", "JetBrainsMono-Italic.ttf".to_owned()),
                ("JetBrains Mono", "JetBrainsMono-Regular.otf".to_owned()),
            ]
        );
        // Inter Display is another family, whatever its name starts with.
        assert_eq!(
            read(&["Inter"]),
            [
                ("Inter", "Inter-Regular.ttf".to_owned()),
                ("Inter", "Inter-SemiBold.ttf".to_owned()),
            ]
        );
        assert_eq!(read(&super::CARRIED).len(), 4);
        assert!(read(&[]).is_empty());
        assert!(super::read_carried(&folder.path().join("none"), &super::CARRIED).is_empty());
    }

    use super::*;

    #[test]
    fn fontconfig_s_generic_names_are_aliases_and_a_family_is_not() {
        for alias in [
            "Sans",
            "sans-serif",
            "Serif",
            "Monospace",
            "mono",
            " system-ui ",
        ] {
            assert!(is_alias(alias), "{alias}");
        }
        for family in [
            "Noto Sans",
            "DejaVu Sans Mono",
            "Hack",
            "Sans Forgetica",
            "",
        ] {
            assert!(!is_alias(family), "{family}");
        }
        // A family is itself, without asking fontconfig.
        assert_eq!(unalias("Noto Sans"), "Noto Sans");
    }

    #[test]
    fn the_monospaced_families_are_those_fontconfig_spaces_by_cells() {
        let listed = "\tDejaVu Sans\n\
                      100\tDejaVu Sans Mono\n\
                      100\tNotoSansM Nerd Font Mono,NotoSansM NFM\n\
                      90\tNoto Sans Mono CJK JP\n\
                      110\tTerminus\n\
                      \tNoto Serif,Noto Serif Display\n\
                      a line without a tab\n";
        let families = parse(listed);
        let sorted = |set: &HashSet<String>| {
            let mut names: Vec<String> = set.iter().cloned().collect();
            names.sort_unstable();
            names
        };
        assert_eq!(
            sorted(&families.monospaced),
            [
                "DejaVu Sans Mono",
                "Noto Sans Mono CJK JP",
                "NotoSansM NFM",
                "NotoSansM Nerd Font Mono",
                "Terminus",
            ]
        );
        assert_eq!(families.latin.len(), 8, "every name listed writes Latin");
        assert!(families.latin.contains("Noto Serif Display"));
    }

    /// Windows' fonts, read from DirectWrite: its own, monospaced or not;
    /// Wine's few, whatever they say of their spacing.
    #[cfg(windows)]
    #[test]
    fn windows_fonts_are_read_from_directwrite() {
        let families = super::families().expect("the system's collection");
        assert!(!families.latin.is_empty());
        assert!(families.monospaced.is_subset(&families.latin));
        if !skwir_core::system::under_wine("Windows' own fonts") {
            assert!(families.monospaced.contains("Consolas"), "{families:?}");
            assert!(families.latin.contains("Segoe UI"));
            assert!(!families.monospaced.contains("Segoe UI"));
        }
    }
}
