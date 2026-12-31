//! An archive that holds an application: what its listing says before
//! anything is written (which of its files is the program, its desktop
//! entry, its icon), and why one is refused. An archive is a stranger's:
//! one that would write outside its folder, links out of it, holds a
//! device or more than an application does is refused whole, never made
//! safe by leaving parts out.

use std::path::{Component, Path};

use skwir_core::CancelToken;
use skwir_core::words;
use skwir_core::words::{Name, Size, Words};
use skwir_platform::archive::{self, Listing, Member};
use skwir_platform::inspection::limits::Bounds;

use crate::desktop_entry::Brought;
use crate::format::{Arch, System};
use crate::icon::Icon;

/// The most an application's files weigh, unpacked.
pub const LARGEST: u64 = 16 * 1024 * 1024 * 1024;
/// The largest desktop entry read.
const ENTRY: i64 = 256 * 1024;

/// What an archive holds.
#[derive(Debug)]
pub struct Held {
    /// The system its application is for.
    pub system: System,
    /// The program in it, by its path there.
    pub program: String,
    pub entry: Option<Brought>,
    pub icon: Option<Icon>,
    /// The computer its program is for, where the program says.
    pub arch: Option<Arch>,
    /// What it weighs, unpacked.
    pub size: u64,
}

/// Whether `name`, in lower case, has the extension `end`.
fn ends(name: &str, end: &str) -> bool {
    name.ends_with(end)
}

/// Whether `head`, a file's start, is a program's that Linux runs: an ELF
/// program, or a script that names what runs it.
pub fn is_program(head: &[u8]) -> bool {
    head.starts_with(b"\x7fELF") || head.starts_with(b"#!")
}

/// Whether what the archive lists is an application for sure, its entry or
/// a program named as the archive is, not only a file that may be one:
/// what a menu offers to install.
pub fn is_told(listing: &Listing, hint: &str) -> bool {
    let brings = desktop_entry(&listing.members, hint).is_some();
    program(&listing.members, None, hint)
        .is_some_and(|found| found.system == System::Linux && (brings || found.rank <= NAMED))
}

/// A path of an archive's as names, `./` left out: `None` where it is not
/// one inside the folder it is unpacked in.
fn inside(name: &str) -> Option<Vec<&str>> {
    // What another system would read as a path of its own, and what would
    // begin a line of its own in what is written of it.
    if name.contains('\\')
        || name.as_bytes().get(1) == Some(&b':')
        || name.chars().any(char::is_control)
    {
        return None;
    }
    let mut out = Vec::new();
    for part in Path::new(name).components() {
        match part {
            Component::Normal(part) => out.push(part.to_str()?),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}

/// Whether the link at `at` saying `to` stays inside: up no further than
/// its own folder is deep, and only at its start, so that no other link on
/// its way changes where `..` leads.
pub fn stays_inside(at: &[&str], to: &str) -> bool {
    let mut depth = at.len().saturating_sub(1);
    let mut down = false;
    if to.is_empty() || to.contains('\0') {
        return false;
    }
    for part in Path::new(to).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if down || depth == 0 => return false,
            Component::ParentDir => depth -= 1,
            Component::Normal(_) => down = true,
            Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    true
}

/// Why the archive at `path` is refused, by what it lists; its unpacked
/// size otherwise.
pub fn vet(path: &Path, listing: &Listing) -> Result<u64, Words> {
    let name = || Name::of(path);
    if !listing.complete {
        return Err(words!(
            applications_archive_too_many = "{ $name } holds more files than an application does",
            name = name(),
            note = "Why an archive dropped on Applications is not installed. name: the file's."
        ));
    }
    let mut size = 0u64;
    for member in &listing.members {
        let unsafe_member = || {
            words!(
                applications_archive_unsafe =
                    "{ $name } is not safe to unpack: { $file } would reach outside its folder",
                name = name(),
                file = Name(member.name.clone()),
                note = "Why an archive dropped on Applications is refused. name: the archive's; file: the path of a file inside it, as written."
            )
        };
        let Some(at) = inside(&member.name) else {
            return Err(unsafe_member());
        };
        if let Some(to) = &member.link
            && !stays_inside(&at, to)
        {
            return Err(unsafe_member());
        }
        if let Some(first) = &member.hardlink
            && inside(first).is_none()
        {
            return Err(unsafe_member());
        }
        if member.encrypted {
            return Err(words!(
                applications_archive_encrypted =
                    "{ $name } is encrypted: extract it first, then install what it holds",
                name = name(),
                note = "Why an archive dropped on Applications is not installed. name: the file's."
            ));
        }
        let known = member.regular
            || member.directory
            || member.link.is_some()
            || member.hardlink.is_some();
        if !known {
            return Err(words!(
                applications_archive_device =
                    "{ $name } holds { $file }, a device or a pipe: no application needs one",
                name = name(),
                file = Name(member.name.clone()),
                note = "Why an archive dropped on Applications is refused. name: the archive's; file: the path inside it of a special file (a device, a named pipe)."
            ));
        }
        if member.regular {
            let own = u64::try_from(member.size).unwrap_or(u64::MAX);
            size = size.saturating_add(own);
        }
    }
    if size > LARGEST {
        return Err(words!(
            applications_archive_too_large =
                "{ $name } holds more than { $size }, more than an application does",
            name = name(),
            size = Size(LARGEST),
            note = "Why an archive dropped on Applications is refused. name: the file's; size: the most one may hold (16 GB)."
        ));
    }
    Ok(size)
}

/// What the archive at `path` holds, read by the archive helper: its
/// listing, its entry and its icon. Nothing is written. A worker's.
///
/// # Errors
/// When it does not read, is refused ([`vet`]), or holds no application.
pub fn read(path: &Path, hint: &str, cancel: &CancelToken) -> anyhow::Result<Held> {
    let archive = archive::Session::open(path, cancel)?;
    let listing = archive.list(Bounds::WHOLE, cancel)?;
    let size = vet(path, &listing)?;
    let mut entry = None;
    if let Some(member) = desktop_entry(&listing.members, hint)
        && let Ok(text) = archive.read_one(member, Bounds::QUICK, cancel)
    {
        entry = Brought::read(&String::from_utf8_lossy(&text));
    }
    let none = || {
        words!(
            applications_archive_no_program = "{ $name } holds no application",
            name = Name::of(path),
            note = "Why an archive dropped on Applications is not installed: none of its files is a program. name: the file's."
        )
    };
    let Some(found) = program(&listing.members, entry.as_ref(), hint) else {
        return Err(none().into());
    };
    // Its first bytes say whether it is a program, and for which computer;
    // one too large to read here is looked at once unpacked.
    let mut arch = None;
    if found.system == System::Linux
        && let Ok(bytes) = archive.read_one(found.member, Bounds::WHOLE, cancel)
    {
        if !is_program(&bytes) {
            return Err(none().into());
        }
        arch = Arch::of_elf(&bytes);
    }
    let icon = icon(&listing.members, entry.as_ref(), hint)
        .and_then(|member| archive.read_one(member, Bounds::QUICK, cancel).ok())
        .and_then(Icon::of);
    Ok(Held {
        system: found.system,
        program: found.path,
        entry,
        icon,
        arch,
        size,
    })
}

/// A member's path as names; none for one outside, which [`vet`] refused.
fn at(member: &Member) -> Vec<&str> {
    inside(&member.name).unwrap_or_default()
}

/// The name of `member` less its extension, in lower case.
fn stem(member: &Member) -> String {
    let name = member.file_name().to_lowercase();
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_owned(),
        _ => name,
    }
}

/// The desktop entry the archive brings: the shallowest, one named like
/// the archive first.
fn desktop_entry<'a>(members: &'a [Member], hint: &str) -> Option<&'a Member> {
    let hint = hint.to_lowercase();
    members
        .iter()
        .filter(|m| m.regular && m.size <= ENTRY && m.file_name().ends_with(".desktop"))
        .min_by_key(|m| (at(m).len(), !stem(m).contains(&hint)))
}

/// How sure [`program`] is, the surest first: the file the entry runs.
const RUN: u8 = 0;
/// One named as the archive is.
const NAMED: u8 = 1;
/// A script named so.
const SCRIPT: u8 = 2;
/// One that may be a program.
const MAYBE: u8 = 3;

/// A program found among an archive's members.
struct Found<'a> {
    system: System,
    path: String,
    member: &'a Member,
    rank: u8,
}

/// Files without an extension that sources hold, and are no programs.
const SOURCES: [&str; 10] = [
    "makefile",
    "gnumakefile",
    "configure",
    "dockerfile",
    "gradlew",
    "license",
    "readme",
    "copying",
    "changelog",
    "version",
];

/// The program among `members`, and the system it is for: another's told
/// by a Mac's bundle or by Windows' programs alone; Linux' the file its
/// entry runs, else one named like the archive, else the largest with no
/// extension that is not in a folder of libraries or of data.
fn program<'a>(members: &'a [Member], entry: Option<&Brought>, hint: &str) -> Option<Found<'a>> {
    let hint = hint.to_lowercase();
    // `Name.app/Contents/Info.plist`, at most in one folder more.
    let bundle = members.iter().find(|member| {
        let at = at(member);
        let app = at.iter().position(|part| ends(part, ".app"));
        app.is_some_and(|app| app <= 1 && at[app + 1..] == ["Contents", "Info.plist"])
    });
    if let Some(member) = bundle {
        return Some(Found {
            system: System::Mac,
            path: at(member).join("/"),
            member,
            rank: MAYBE,
        });
    }
    let run = entry.and_then(Brought::program_name);
    let linux = members
        .iter()
        .filter(|m| m.regular && m.size > 0)
        .filter_map(|m| {
            let path = at(m);
            let (name, folders) = path.split_last()?;
            let lower = name.to_lowercase();
            let named = lower == hint;
            let rank = if Some(*name) == run {
                RUN
            } else if lower.ends_with(".appimage") || named {
                NAMED
            } else if stem(m) == hint && ends(&lower, ".sh") {
                SCRIPT
            } else {
                let data = [
                    "lib",
                    "lib64",
                    "libexec",
                    "share",
                    "doc",
                    "docs",
                    "include",
                    "etc",
                    "src",
                    "locales",
                    "resources",
                ];
                let plain = !name.contains('.')
                    && !SOURCES.contains(&lower.as_str())
                    && !folders.iter().any(|f| data.contains(f));
                if !plain || m.size < 1024 {
                    return None;
                }
                MAYBE
            };
            Some(((rank, path.len(), std::cmp::Reverse(m.size)), m))
        })
        .min_by_key(|(key, _)| *key);
    if let Some(((rank, ..), member)) = linux {
        return Some(Found {
            system: System::Linux,
            path: at(member).join("/"),
            member,
            rank,
        });
    }
    members
        .iter()
        .filter(|m| m.regular && m.file_name().to_lowercase().ends_with(".exe"))
        .min_by_key(|m| at(m).len())
        .map(|member| Found {
            system: System::Windows,
            path: at(member).join("/"),
            member,
            rank: MAYBE,
        })
}

/// The icon the archive brings: the one its entry names, else one named
/// like the archive; a drawing before a picture, the largest first.
fn icon<'a>(members: &'a [Member], entry: Option<&Brought>, hint: &str) -> Option<&'a Member> {
    let hint = hint.to_lowercase();
    let named = entry
        .and_then(|entry| entry.icon.as_deref())
        .and_then(|icon| icon.rsplit('/').next())
        .map(|icon| {
            let icon = icon.to_lowercase();
            icon.strip_suffix(".png")
                .or_else(|| icon.strip_suffix(".svg"))
                .unwrap_or(&icon)
                .to_owned()
        });
    let largest = i64::try_from(crate::icon::LARGEST).unwrap_or(i64::MAX);
    members
        .iter()
        .filter(|m| m.regular && m.size > 0 && m.size <= largest)
        .filter_map(|m| {
            let lower = m.file_name().to_lowercase();
            let drawing = ends(&lower, ".svg");
            if !drawing && !ends(&lower, ".png") {
                return None;
            }
            let stem = stem(m);
            let rank = if Some(&stem) == named.as_ref() {
                3
            } else if stem == hint {
                2
            } else if ["icon", "logo"].contains(&stem.as_str()) || stem.starts_with(&hint) {
                1
            } else {
                return None;
            };
            Some(((rank, drawing, m.size), m))
        })
        .max_by_key(|(key, _)| *key)
        .map(|(_, member)| member)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn file(name: &str, size: i64) -> Member {
        Member {
            name: name.into(),
            size,
            regular: true,
            ..Member::default()
        }
    }

    fn listing(members: Vec<Member>) -> Listing {
        Listing {
            members,
            complete: true,
        }
    }

    #[test]
    fn a_link_stays_inside_or_is_refused() {
        let at = |path: &'static str| path.split('/').collect::<Vec<_>>();
        assert!(stays_inside(&at("app/bin/run"), "../lib/run"));
        assert!(stays_inside(&at("app/bin/run"), "../../top"));
        assert!(!stays_inside(&at("app/bin/run"), "../../../out"));
        assert!(!stays_inside(&at("app/run"), "/etc/passwd"));
        // Through another link, `..` may lead anywhere.
        assert!(!stays_inside(&at("app/run"), "here/../../out"));
        assert!(!stays_inside(&at("run"), ".."));
        assert!(!stays_inside(&at("run"), ""));
    }

    #[test]
    fn hostile_listings_are_refused() {
        let refused = |member: Member| vet(Path::new("a.zip"), &listing(vec![member])).unwrap_err();
        for name in ["../out", "/etc/cron.d/x", "a/../../x", "a\\..\\x", "C:/x"] {
            let said = refused(file(name, 1)).say_plain();
            assert!(said.contains("not safe"), "{name}: {said}");
        }
        let link = Member {
            name: "a/b".into(),
            link: Some("../../../home".into()),
            ..Member::default()
        };
        assert!(refused(link).say_plain().contains("not safe"));
        let hard = Member {
            hardlink: Some("/etc/passwd".into()),
            ..file("a", 0)
        };
        assert!(refused(hard).say_plain().contains("not safe"));
        let device = Member {
            name: "dev".into(),
            ..Member::default()
        };
        assert!(refused(device).say_plain().contains("a device"));
        let bomb = file("a", i64::MAX);
        assert!(refused(bomb).say_plain().contains("more than"));
        let locked = Member {
            encrypted: true,
            ..file("a", 1)
        };
        assert!(refused(locked).say_plain().contains("encrypted"));
        let cut = Listing {
            members: vec![file("a", 1)],
            complete: false,
        };
        assert!(vet(Path::new("a.zip"), &cut).is_err());
        assert_eq!(
            vet(Path::new("a.zip"), &listing(vec![file("./a/b", 5)])),
            Ok(5)
        );
    }

    #[test]
    fn the_program_is_the_one_the_entry_runs_else_the_one_named_so() {
        let members = [
            file("garden-1.0/LICENSE", 40_000),
            file("garden-1.0/lib/helper", 90_000_000),
            file("garden-1.0/garden", 5_000),
            file("garden-1.0/other", 80_000_000),
        ];
        let found = |entry: Option<&Brought>, hint| {
            program(&members, entry, hint).map(|found| (found.system, found.path))
        };
        assert_eq!(
            found(None, "garden"),
            Some((System::Linux, "garden-1.0/garden".into()))
        );
        assert_eq!(
            found(None, "download"),
            Some((System::Linux, "garden-1.0/other".into()))
        );
        let entry =
            Brought::read("[Desktop Entry]\nType=Application\nName=G\nExec=/opt/g/other %U\n");
        assert_eq!(
            found(entry.as_ref(), "garden"),
            Some((System::Linux, "garden-1.0/other".into()))
        );
    }

    #[test]
    fn an_archive_for_another_system_is_told() {
        let of = |names: &[&str]| {
            let members: Vec<Member> = names.iter().map(|name| file(name, 5000)).collect();
            program(&members, None, "garden").map(|found| found.system)
        };
        assert_eq!(
            of(&["Garden/garden.exe", "Garden/a.dll"]),
            Some(System::Windows)
        );
        assert_eq!(
            of(&[
                "Garden.app/Contents/Info.plist",
                "Garden.app/Contents/MacOS/Garden"
            ]),
            Some(System::Mac)
        );
        assert_eq!(of(&["notes.txt", "photo.jpg", "README"]), None);
        assert_eq!(of(&["src-1.0/Makefile", "src-1.0/configure"]), None);
    }

    #[test]
    fn an_archive_is_read_without_writing_it_out() {
        if !fixtures::archive_helper() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("garden-1.0.tar.gz");
        std::fs::write(&path, fixtures::application("garden", "Garden")).unwrap();
        let held = read(&path, "garden", &CancelToken::new()).unwrap();
        assert_eq!(held.program, "garden-1.0/garden");
        assert_eq!(held.entry.unwrap().name, "Garden");
        assert!(held.icon.is_some());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    /// A new line in a path would begin a key of its own in the entry.
    #[test]
    fn a_path_with_a_control_character_is_not_inside() {
        assert_eq!(inside("app/run"), Some(vec!["app", "run"]));
        for name in [
            "app/a\nHidden=true",
            "app/\u{1b}[2J",
            "a\rb",
            "a\0b",
            "a\u{85}b",
        ] {
            assert_eq!(inside(name), None, "{name:?}");
        }
    }
}
