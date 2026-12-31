//! What a package of the system's says of itself: its name, version and
//! the computer it is for, whether it is signed, the applications it adds
//! and what they open. Read from its own records, nothing run of it and
//! nothing put on the disk but in a folder of memory. A package that says
//! a thing twice is refused: its manager would take one of the two, and
//! this reader may have shown the other (ADR-183).

use std::io::{BufReader, Read as _};
use std::path::Path;
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use skwir_core::CancelToken;
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_platform::apps::Translator;
use skwir_platform::archive::{Listing, Member, Session};
use skwir_platform::inspection::limits::Bounds;
use skwir_platform::{keyfile, process};

use crate::desktop_entry::{self, Brought};
use crate::format::{Arch, Format};

/// The largest desktop entry read.
const ENTRY: i64 = 256 * 1024;
/// The most applications a package is said to add.
const ENTRIES: usize = 64;

/// Whether anybody answers for a package.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Signed {
    /// Nobody signed it, or nothing here looks at it.
    #[default]
    No,
    /// Somebody did, whose key this computer does not know.
    ByAStranger,
    /// By a key this computer trusts, which its manager checked.
    Yes,
}

/// An application a package adds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Adds {
    pub name: String,
    /// The name it is shown under in the user's language, where that is
    /// another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
}

/// What a package says: what the review says of it, and what is installed
/// is held to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Said {
    /// The name its manager knows it by.
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<Arch>,
    pub signed: Signed,
    /// The applications it adds to the menu.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adds: Vec<Adds>,
    /// The kinds of file and address they say they open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<String>,
    /// Whether it adds others that could not be read, a link or too large.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
}

/// Whether `name` is one a package manager takes: it begins with a letter
/// or a digit, so it is never read as an option, and holds nothing else a
/// package's name has not.
pub fn is_name(name: &str) -> bool {
    name.len() <= 255
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-._@:".contains(c))
}

/// Whether `version` is one, said in full by the review: a package whose
/// version reads as something else is refused, not shown without it.
fn is_version(version: &str) -> bool {
    desktop_entry::version(version).as_deref() == Some(version.trim_start_matches(['v', 'V']))
}

/// What the records of a package name.
struct Named {
    name: String,
    version: String,
    arch: String,
    signed: Signed,
}

/// What the package at `path` says, a worker's.
///
/// # Errors
/// When its records do not read, name no package, or say a thing twice.
pub fn read(path: &Path, format: Format, cancel: &CancelToken) -> anyhow::Result<Said> {
    if format == Format::Apk && is_adb(path)? {
        return Err(words!(
            applications_apk_v3 = "{ $name } is an Alpine Linux package of the newer kind (version 3), which is not supported yet",
            name = Name::of(path),
            note = "Why a package dropped on Applications is not installed. name: the file's."
        )
        .into());
    }
    let (named, (brought, unread_ones)) = match format {
        Format::Rpm => {
            let Some(named) = rpm(path)? else {
                return Err(unread(path).into());
            };
            let session = Session::open(path, cancel)?;
            let listing = session.list(Bounds::WHOLE, cancel)?;
            (Some(named), entries(&session, &listing, cancel)?)
        }
        Format::Deb => (deb(path, cancel)?, deb_entries(path, cancel)?),
        _ => {
            let session = Session::open(path, cancel)?;
            let listing = session.list(Bounds::WHOLE, cancel)?;
            let named = pkginfo(&session, &listing, format, cancel)?;
            (named, entries(&session, &listing, cancel)?)
        }
    };
    let named = named
        .filter(|named| is_name(&named.name) && is_version(&named.version))
        .ok_or_else(|| unread(path))?;
    let reader = Translator::for_reader();
    let mut said = Said {
        arch: Arch::said(&named.arch),
        name: named.name,
        version: named.version,
        signed: named.signed,
        unread: unread_ones,
        ..Said::default()
    };
    for one in brought {
        for kind in &one.opens {
            if !said.opens.contains(kind) {
                said.opens.push(kind.clone());
            }
        }
        let adds = Adds {
            shown: one.shown(&reader),
            name: one.name,
        };
        if !said.adds.contains(&adds) {
            said.adds.push(adds);
        }
    }
    Ok(said)
}

/// Whether the Alpine package at `path` is of version 3: a database of
/// its own form, no archive.
fn is_adb(path: &Path) -> anyhow::Result<bool> {
    let mut head = Vec::new();
    skwir_core::fs::file::open_regular(path)?
        .take(3)
        .read_to_end(&mut head)?;
    Ok(head == b"ADB")
}

/// A package whose records do not read, or do not say one thing.
fn unread(path: &Path) -> Words {
    words!(
        applications_package_unclear = "{ $name } does not say clearly what it installs: it may be damaged, or made to mislead",
        name = Name::of(path),
        note = "Why a package dropped on Applications is not installed: its own records name no package, or name two. name: the file's."
    )
}

/// The one member of `listing` that `wanted` picks; `None` where there is
/// none, or more than one.
fn only(listing: &Listing, wanted: impl Fn(&str) -> bool) -> Option<&Member> {
    let mut found = listing
        .members
        .iter()
        .filter(|member| wanted(member.name.strip_prefix("./").unwrap_or(&member.name)));
    let first = found.next().filter(|member| member.regular)?;
    found.next().is_none().then_some(first)
}

/// The one value each of `wanted` has in `text`, its lines `key` `sep`
/// `value`; `None` where one is not said, or twice.
fn fields<const N: usize>(text: &str, sep: char, wanted: [&str; N]) -> Option<[String; N]> {
    let mut out: [Option<String>; N] = [const { None }; N];
    for line in text.lines() {
        // Debian's records go on over lines that begin with a space, and
        // read their keys in any case.
        if sep == ':' && line.starts_with([' ', '\t']) {
            continue;
        }
        let Some((key, value)) = line.split_once(sep) else {
            continue;
        };
        let key = key.trim();
        let Some(at) = wanted.iter().position(|one| one.eq_ignore_ascii_case(key)) else {
            continue;
        };
        if out[at].replace(value.trim().to_owned()).is_some() {
            return None;
        }
    }
    out.iter()
        .all(Option::is_some)
        .then(|| out.map(Option::unwrap_or_default))
}

/// A Debian package: an archive of archives, one of its records. Nothing
/// looks at a signature in it: a repository's index is what is signed.
fn deb(path: &Path, cancel: &CancelToken) -> anyhow::Result<Option<Named>> {
    let session = Session::open(path, cancel)?;
    let listing = session.list(Bounds::WHOLE, cancel)?;
    let Some(records) = only(&listing, |name| name.starts_with("control.tar")) else {
        return Ok(None);
    };
    let name = Path::new(&records.name).file_name().unwrap_or_default();
    let dir = skwir_platform::file::memory_dir("skwir-package-")?;
    let inner = dir.path().join(name);
    std::fs::write(&inner, session.read_one(records, Bounds::QUICK, cancel)?)?;
    let session = Session::open(inner, cancel)?;
    let listing = session.list(Bounds::WHOLE, cancel)?;
    let Some(control) = only(&listing, |name| name == "control") else {
        return Ok(None);
    };
    let text = session.read_one(control, Bounds::QUICK, cancel)?;
    let said = fields(
        &String::from_utf8_lossy(&text),
        ':',
        ["Package", "Version", "Architecture"],
    );
    Ok(said.map(|[name, version, arch]| Named {
        name,
        version,
        arch,
        signed: Signed::No,
    }))
}

/// pacman's and Alpine's, which say alike: `pkgname = foot`. pacman's are
/// signed beside, in a file of its own, which it is not given; Alpine's
/// hold their signature first.
fn pkginfo(
    session: &Session,
    listing: &Listing,
    format: Format,
    cancel: &CancelToken,
) -> anyhow::Result<Option<Named>> {
    let Some(record) = only(listing, |name| name == ".PKGINFO") else {
        return Ok(None);
    };
    let text = session.read_one(record, Bounds::QUICK, cancel)?;
    let said = fields(
        &String::from_utf8_lossy(&text),
        '=',
        ["pkgname", "pkgver", "arch"],
    );
    let has = listing
        .members
        .iter()
        .any(|member| member.name.starts_with(".SIGN."));
    let signed = if format == Format::Apk && has {
        Signed::ByAStranger
    } else {
        Signed::No
    };
    Ok(said.map(|[name, version, arch]| Named {
        name,
        version,
        arch,
        signed,
    }))
}

/// An RPM: after its lead, a header of signatures, then the package's own,
/// each an index of tags into a store of values.
fn rpm(path: &Path) -> anyhow::Result<Option<Named>> {
    /// The tags of a signature of its header or of all of it, by any key.
    const SIGNATURES: [u32; 8] = [259, 262, 267, 268, 278, 1002, 1005, 1012];
    let mut file = skwir_core::fs::file::open_regular(path)?;
    let mut lead = [0u8; 96];
    file.read_exact(&mut lead)?;
    let mut header = |padded: bool| -> anyhow::Result<Option<(Vec<u8>, Vec<u8>)>> {
        let mut head = [0u8; 16];
        file.read_exact(&mut head)?;
        if head[..3] != [0x8e, 0xad, 0xe8] {
            return Ok(None);
        }
        let at = |i: usize| {
            u64::from(u32::from_be_bytes([
                head[i],
                head[i + 1],
                head[i + 2],
                head[i + 3],
            ]))
        };
        let (index, store) = (at(8) * 16, at(12));
        // A signature is small; a header names every file of the package.
        if index + store > 64 * 1024 * 1024 {
            return Ok(None);
        }
        let (mut tags, mut values) = (Vec::new(), Vec::new());
        file.by_ref().take(index).read_to_end(&mut tags)?;
        file.by_ref().take(store).read_to_end(&mut values)?;
        if padded {
            let rest = (8 - store % 8) % 8;
            file.by_ref().take(rest).read_to_end(&mut Vec::new())?;
        }
        Ok(Some((tags, values)))
    };
    let Some((signatures, _)) = header(true)? else {
        return Ok(None);
    };
    let Some((tags, values)) = header(false)? else {
        return Ok(None);
    };
    let tag = |entry: &[u8; 16]| u32::from_be_bytes([entry[0], entry[1], entry[2], entry[3]]);
    let field = |wanted: u32| -> Option<String> {
        let mut found = tags
            .as_chunks::<16>()
            .0
            .iter()
            .filter(|entry| tag(entry) == wanted);
        let entry = found.next()?;
        if found.next().is_some() {
            return None;
        }
        let at = u32::from_be_bytes(entry[8..12].try_into().ok()?);
        let value = values.get(usize::try_from(at).ok()?..)?;
        let end = value.iter().position(|b| *b == 0)?;
        Some(String::from_utf8_lossy(&value[..end]).into_owned())
    };
    let is_signed = signatures
        .as_chunks::<16>()
        .0
        .iter()
        .any(|entry| SIGNATURES.contains(&tag(entry)));
    Ok(field(1000)
        .zip(field(1001))
        .zip(field(1002).zip(field(1022)))
        .map(|((name, version), (release, arch))| Named {
            name,
            version: format!("{version}-{release}"),
            arch,
            signed: if is_signed {
                Signed::ByAStranger
            } else {
                Signed::No
            },
        }))
}

/// Whether the member called `name` is an entry of the menu.
fn is_entry(name: &str) -> bool {
    let name = name.trim_start_matches("./").trim_start_matches('/');
    name.strip_prefix("usr/")
        .map(|name| name.strip_prefix("local/").unwrap_or(name))
        .and_then(|name| name.strip_prefix("share/applications/"))
        .is_some_and(|name| {
            Path::new(name)
                .extension()
                .is_some_and(|end| end == "desktop")
        })
}

/// The entries of the menu a package holds, and whether it has others that
/// could not be read.
type Entries = (Vec<Brought>, bool);

/// Add the entry `text` is to `out`, where the menu shows it or it opens
/// something.
fn add_entry(text: &[u8], (out, unread): &mut Entries) {
    let text = String::from_utf8_lossy(text);
    let hidden = keyfile::entries(&text).any(|(group, key, value)| {
        group == "Desktop Entry" && key == "NoDisplay" && value.trim() == "true"
    });
    match Brought::read(&text) {
        Some(brought) if hidden && brought.opens.is_empty() => {}
        Some(brought) if out.len() < ENTRIES => out.push(brought),
        // One that is hidden, or no application's, does not show.
        None if hidden => {}
        _ => *unread = true,
    }
}

/// The entries of the menu the package holds.
fn entries(session: &Session, listing: &Listing, cancel: &CancelToken) -> anyhow::Result<Entries> {
    let mut out = Entries::default();
    for member in listing.members.iter().filter(|one| is_entry(&one.name)) {
        if member.regular && member.size <= ENTRY {
            add_entry(&session.read_one(member, Bounds::QUICK, cancel)?, &mut out);
        } else {
            out.1 = true;
        }
    }
    Ok(out)
}

/// The entries of the menu a Debian package holds: in an archive within
/// it, which Debian's own tool, there wherever such a package installs,
/// takes out as it is read. Nothing of it is written or run.
fn deb_entries(path: &Path, cancel: &CancelToken) -> anyhow::Result<Entries> {
    let mut command = process::command(crate::system::tool("dpkg-deb")?);
    command
        .arg("--fsys-tarfile")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = Ended(command.spawn()?);
    let mut out = Entries::default();
    if let Some(tar) = child.0.stdout.take() {
        let mut tar = tar::Archive::new(BufReader::new(tar));
        for file in tar.entries()? {
            anyhow::ensure!(!cancel.is_cancelled(), skwir_core::op::Cancelled);
            let mut file = file?;
            if !is_entry(&String::from_utf8_lossy(&file.path_bytes())) {
                continue;
            }
            if file.header().entry_type().is_file()
                && i64::try_from(file.size()).is_ok_and(|size| size <= ENTRY)
            {
                let mut text = Vec::new();
                file.read_to_end(&mut text)?;
                add_entry(&text, &mut out);
            } else {
                out.1 = true;
            }
        }
        // What pads it after its end, to the last: cut short, the tool
        // would say it failed.
        let (mut rest, mut buffer) = (tar.into_inner(), [0u8; 16 * 1024]);
        while rest.read(&mut buffer)? > 0 {
            anyhow::ensure!(!cancel.is_cancelled(), skwir_core::op::Cancelled);
        }
    }
    anyhow::ensure!(child.0.wait()?.success(), unread(path));
    Ok(out)
}

/// A program that ends with what started it.
struct Ended(std::process::Child);

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{ar, archive_helper, deb, elf, entry, pacman, pkginfo, rpm, tar_gz};

    const CONTROL: &str =
        "Package: garden\nVersion: 2.4-1\nArchitecture: amd64\nDescription: x\n more: x\n";
    const TAGS: [(u32, &str); 4] = [
        (1000, "garden"),
        (1001, "2.4"),
        (1002, "1"),
        (1022, "x86_64"),
    ];

    /// What `bytes` say as the file `name`: `dpkg-deb` finds `data` in it.
    fn said_with(name: &str, bytes: &[u8], data: &[u8]) -> anyhow::Result<Said> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("data"), data).unwrap();
        crate::fixtures::stand_in(
            dir.path(),
            "dpkg-deb",
            &format!("/bin/cat {}/data", dir.path().display()),
        );
        // nextest runs each test in a process of its own.
        // SAFETY: no other thread of this test process reads the environment.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("PATH", dir.path());
        }
        let path = dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        read(&path, Format::of(&path)?, &CancelToken::new())
    }

    fn said(name: &str, bytes: &[u8]) -> anyhow::Result<Said> {
        said_with(name, bytes, &[])
    }

    fn refused(what: &str, name: &str, bytes: &[u8]) {
        let error = said(name, bytes).unwrap_err().to_string();
        assert!(error.contains("does not say clearly"), "{what}: {error}");
    }

    #[test]
    fn packages_say_their_name_and_version() {
        if !archive_helper() {
            return;
        }
        for (file, bytes) in [
            ("a.deb", deb(CONTROL)),
            ("a.rpm", rpm(&[], &TAGS, &[])),
            (
                "other-9.9-1-any.pkg.tar.gz",
                pacman(&pkginfo("garden", "2.4-1"), &[]),
            ),
            ("a.apk", pacman(&pkginfo("garden", "2.4-1"), &[])),
        ] {
            let package = said(file, &bytes).unwrap();
            // Never the file's name, which anyone gives it.
            assert_eq!(package.name, "garden", "{file}");
            assert_eq!(package.version, "2.4-1", "{file}");
            assert_eq!(package.arch, Some(Arch::X86_64), "{file}");
            assert_eq!(package.signed, Signed::No, "{file}");
        }
    }

    /// Its manager takes one of the two, and the review would show either.
    #[test]
    fn a_package_that_says_a_thing_twice_is_refused() {
        if !archive_helper() {
            return;
        }
        for more in ["Package: other\n", "package : other\n", "VERSION: 9\n"] {
            refused(more, "a.deb", &deb(&format!("{CONTROL}{more}")));
        }
        let records = |control: &str| tar_gz(&[("./control", control.as_bytes(), 0o644)]);
        let two = tar_gz(&[
            ("./control", CONTROL.as_bytes(), 0o644),
            ("control", CONTROL.as_bytes(), 0o644),
        ]);
        let deb_of = |members: &[(&str, Vec<u8>)]| ar(members);
        refused(
            "two records",
            "a.deb",
            &deb_of(&[
                ("debian-binary", b"2.0\n".to_vec()),
                ("control.tar.gz", two),
            ]),
        );
        refused(
            "two archives of records",
            "a.deb",
            &deb_of(&[
                ("debian-binary", b"2.0\n".to_vec()),
                ("control.tar.gz", records(CONTROL)),
                ("control.tar", records(CONTROL)),
            ]),
        );
        let info = pkginfo("garden", "2.4-1");
        for more in ["pkgname = other\n", "pkgver=9-1\n"] {
            let bytes = pacman(&format!("{info}{more}"), &[]);
            refused(more, "a.pkg.tar.gz", &bytes);
            refused(more, "a.apk", &bytes);
        }
        let bytes = pacman(&info, &[(".PKGINFO", info.as_bytes(), 0o644)]);
        refused("two records", "a.pkg.tar.gz", &bytes);
        for more in [(1000, "other"), (1001, "9")] {
            let mut tags = TAGS.to_vec();
            tags.push(more);
            refused(more.1, "a.rpm", &rpm(&[], &tags, &[]));
        }
    }

    #[test]
    fn a_name_or_a_version_that_reads_as_something_else_is_refused() {
        if !archive_helper() {
            return;
        }
        for name in ["--purge", "-Rdd", "a b", "a;b", "../a", ""] {
            refused(name, "a.pkg.tar.gz", &pacman(&pkginfo(name, "1-1"), &[]));
        }
        for version in [
            "",
            "-1",
            "1.0, checked by your administrator",
            "safe.to.use",
        ] {
            refused(
                version,
                "a.pkg.tar.gz",
                &pacman(&pkginfo("a", version), &[]),
            );
        }
        for version in ["1:2.0~rc1+git^12-1", "r120.abcdef0-1"] {
            let package = said("a.pkg.tar.gz", &pacman(&pkginfo("a", version), &[])).unwrap();
            assert_eq!(package.version, version);
        }
    }

    #[test]
    fn a_signature_is_told_from_none() {
        if !archive_helper() {
            return;
        }
        for tag in [267, 268, 1002, 1005] {
            let signed = said("a.rpm", &rpm(&[(tag, "x")], &TAGS, &[])).unwrap();
            assert_eq!(signed.signed, Signed::ByAStranger, "{tag}");
        }
        // A sum is none.
        let sums = rpm(&[(269, "x"), (1004, "x"), (273, "x")], &TAGS, &[]);
        assert_eq!(said("a.rpm", &sums).unwrap().signed, Signed::No);
        let sign: (&str, &[u8], u32) = (".SIGN.RSA.x.rsa.pub", b"x", 0o644);
        let bytes = pacman(&pkginfo("a", "1-r0"), &[sign]);
        assert_eq!(said("a.apk", &bytes).unwrap().signed, Signed::ByAStranger);
        // pacman looks at no such thing.
        assert_eq!(said("a.pkg.tar.gz", &bytes).unwrap().signed, Signed::No);
    }

    /// The names the menu will show, and what they open, whichever file of
    /// the package says so.
    #[test]
    fn what_a_package_adds_and_opens_is_read() {
        if !archive_helper() {
            return;
        }
        skwir_core::locale::set_system(vec!["fr".to_owned()]);
        let shown = entry("Garden", "1").replace("Exec=", "Name[fr]=Banque\nExec=");
        let hidden = entry("Handler", "1") + "NoDisplay=true\nMimeType=x-scheme-handler/pay;\n";
        let quiet = entry("Quiet", "1") + "NoDisplay=true\n";
        let elf = elf();
        let files: [(&str, &[u8], u32); 5] = [
            (
                "./usr/share/applications/garden.desktop",
                shown.as_bytes(),
                0o644,
            ),
            ("usr/share/applications/b.desktop", hidden.as_bytes(), 0o644),
            ("usr/share/applications/c.desktop", quiet.as_bytes(), 0o644),
            ("usr/share/doc/d.desktop", shown.as_bytes(), 0o644),
            ("usr/bin/x", &elf, 0o755),
        ];
        let tar = {
            let mut out = Vec::new();
            std::io::Read::read_to_end(
                &mut flate2::read::GzDecoder::new(&tar_gz(&files)[..]),
                &mut out,
            )
            .unwrap();
            out
        };
        for (name, bytes) in [
            ("a.pkg.tar.gz", pacman(&pkginfo("a", "1-1"), &files)),
            ("a.rpm", rpm(&[], &TAGS, &files)),
            ("a.deb", deb(CONTROL)),
        ] {
            let package = said_with(name, &bytes, &tar).unwrap();
            let names: Vec<_> = package
                .adds
                .iter()
                .map(|one| (one.name.as_str(), one.shown.as_deref()))
                .collect();
            assert_eq!(
                names,
                [("Garden", Some("Banque")), ("Handler", None)],
                "{name}"
            );
            assert_eq!(package.opens, ["x-scheme-handler/pay"], "{name}");
            assert!(!package.unread, "{name}");
        }
    }

    /// A tar goes on after its end, padded: `dpkg-deb` writes that too, and
    /// fails where nobody reads it, more of it than a pipe holds.
    #[test]
    fn a_debian_package_padded_at_its_end_is_read() {
        if !archive_helper() {
            return;
        }
        let garden = entry("Garden", "1");
        let files: [(&str, &[u8], u32); 1] =
            [("usr/share/applications/a.desktop", garden.as_bytes(), 0o644)];
        let mut tar = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::GzDecoder::new(&tar_gz(&files)[..]),
            &mut tar,
        )
        .unwrap();
        tar.resize(tar.len() + 1024 * 1024, 0);
        let package = said_with("a.deb", &deb(CONTROL), &tar).unwrap();
        assert_eq!(package.adds.len(), 1);
    }

    /// An entry that is not read is said to be there: the review would
    /// leave out what it opens.
    #[test]
    fn an_entry_too_large_to_read_is_said() {
        if !archive_helper() {
            return;
        }
        let large = entry("Garden", "1") + "#" + &"x".repeat(300 * 1024);
        let files: [(&str, &[u8], u32); 1] =
            [("usr/share/applications/a.desktop", large.as_bytes(), 0o644)];
        let mut tar = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::GzDecoder::new(&tar_gz(&files)[..]),
            &mut tar,
        )
        .unwrap();
        for (name, bytes) in [
            ("a.pkg.tar.gz", pacman(&pkginfo("a", "1-1"), &files)),
            ("a.deb", deb(CONTROL)),
        ] {
            let package = said_with(name, &bytes, &tar).unwrap();
            assert!(package.unread && package.adds.is_empty(), "{name}");
        }
    }

    #[test]
    fn an_alpine_package_of_version_3_is_said_to_be_one() {
        let error = said("garden.apk", b"ADBd\0\0\0\0").unwrap_err();
        assert!(error.to_string().contains("not supported yet"), "{error}");
    }

    #[test]
    fn a_damaged_package_says_so() {
        let bytes = rpm(&[], &TAGS, &[]);
        said("a.rpm", &bytes[..120]).unwrap_err();
        // A header that says it holds more than a header does.
        let mut bytes = bytes;
        bytes[96 + 8..96 + 16].fill(0xff);
        said("a.rpm", &bytes).unwrap_err();
    }
}
