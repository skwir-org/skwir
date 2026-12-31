//! What an application's file is: its format, told by its bytes and its
//! name together, which system it is for, and the kind of computer it was
//! built for. Nothing here runs the file.

use std::ffi::OsStr;
use std::io::Read as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use skwir_core::words;
use skwir_core::words::{Name, Words};

/// How much of a file's start tells what it is.
const HEAD: usize = 4096;

/// A format applications come in. Its written names are the ones other
/// installers of the desktop's keep in the record both read
/// (`record::Entry::format`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Format {
    AppImage,
    FlatpakBundle,
    FlatpakRef,
    TarGz,
    TarXz,
    TarZst,
    Tar,
    TarBz2,
    Zip,
    /// A package of the system's own manager, which installs for everyone
    /// (`system`): Debian's, Fedora's and openSUSE's, Arch's.
    Deb,
    Rpm,
    Pacman,
    /// Alpine's, not Android's.
    Apk,
    /// Void's: not installed from here yet.
    Xbps,
    /// What a Mac installs: a disk image, an application's bundle, a
    /// package.
    Mac,
    /// What Windows installs: `.msi`, `.msix`, a program.
    Windows,
    /// Android's packages, which no computer here installs.
    Android,
}

/// The system a format's applications run on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Linux,
    Mac,
    Windows,
    Android,
    /// An archive: what it holds says.
    Any,
}

impl System {
    /// Its name, which no language changes.
    fn named(self) -> &'static str {
        match self {
            System::Linux => "Linux",
            System::Mac => "macOS",
            System::Windows => "Windows",
            System::Android => "Android",
            System::Any => "",
        }
    }
}

/// What each format's names end with, the longest first: a package of
/// pacman's is a tar too.
const ENDS: [(&str, Format); 29] = [
    (".pkg.tar.zst", Format::Pacman),
    (".pkg.tar.xz", Format::Pacman),
    (".pkg.tar.gz", Format::Pacman),
    (".pkg.tar", Format::Pacman),
    (".appimage", Format::AppImage),
    (".flatpakref", Format::FlatpakRef),
    (".flatpak", Format::FlatpakBundle),
    (".tar.gz", Format::TarGz),
    (".tgz", Format::TarGz),
    (".tar.xz", Format::TarXz),
    (".txz", Format::TarXz),
    (".tar.zst", Format::TarZst),
    (".tzst", Format::TarZst),
    (".tar.bz2", Format::TarBz2),
    (".tbz2", Format::TarBz2),
    (".tbz", Format::TarBz2),
    (".tar", Format::Tar),
    (".zip", Format::Zip),
    (".deb", Format::Deb),
    (".rpm", Format::Rpm),
    (".apk", Format::Apk),
    (".xbps", Format::Xbps),
    (".dmg", Format::Mac),
    (".app", Format::Mac),
    (".pkg", Format::Mac),
    (".msi", Format::Windows),
    (".msix", Format::Windows),
    (".appx", Format::Windows),
    (".exe", Format::Windows),
];

/// `name` less what says its format.
pub fn stem(name: &str) -> &str {
    let lower = name.to_ascii_lowercase();
    ENDS.iter()
        .find(|(end, _)| lower.len() > end.len() && lower.ends_with(end))
        .map_or(name, |(end, _)| &name[..name.len() - end.len()])
}

impl Format {
    /// The format a name says, reading nothing: what a menu offers
    /// Install for. An archive is one, whatever it holds.
    pub fn named(name: &OsStr) -> Option<Format> {
        let name = name.to_string_lossy().to_ascii_lowercase();
        let ends = |end: &str| name.len() > end.len() && name.ends_with(end);
        ENDS.iter()
            .find(|(end, _)| ends(end))
            .map(|(_, format)| *format)
    }

    /// The format of the file at `path`, by its bytes; where several
    /// formats begin alike (packages are archives), its name says which.
    /// Reads its head: a worker's.
    ///
    /// # Errors
    /// When it cannot be read, or is no application's file.
    pub fn of(path: &Path) -> anyhow::Result<Format> {
        let said = Self::named(path.file_name().unwrap_or_default());
        if path.is_dir() {
            // A Mac's application is a folder.
            return said
                .filter(|said| *said == Format::Mac)
                .ok_or_else(|| no_application(path).into());
        }
        let mut head = Vec::with_capacity(HEAD);
        skwir_core::fs::file::open_regular(path)?
            .take(HEAD as u64)
            .read_to_end(&mut head)?;
        by_bytes(&head, said).ok_or_else(|| no_application(path).into())
    }

    /// The system its applications run on.
    pub fn system(self) -> System {
        match self {
            Format::AppImage
            | Format::FlatpakBundle
            | Format::FlatpakRef
            | Format::Deb
            | Format::Rpm
            | Format::Pacman
            | Format::Apk
            | Format::Xbps => System::Linux,
            Format::Mac => System::Mac,
            Format::Windows => System::Windows,
            Format::Android => System::Android,
            Format::TarGz
            | Format::TarXz
            | Format::TarZst
            | Format::Tar
            | Format::TarBz2
            | Format::Zip => System::Any,
        }
    }

    /// Whether it is an archive of any files, an application's among them.
    pub fn is_archive(self) -> bool {
        self.system() == System::Any
    }

    /// Whether it is a Flatpak, or says where one is.
    pub fn is_flatpak(self) -> bool {
        matches!(self, Format::FlatpakBundle | Format::FlatpakRef)
    }

    /// Whether files of it are installed from here, for the user alone: an
    /// archive where it holds an application.
    pub fn installs(self) -> bool {
        self == Format::AppImage || self.is_flatpak() || self.is_archive()
    }

    /// Whether it is a package that a manager known here installs.
    pub fn is_package(self) -> bool {
        matches!(
            self,
            Format::Deb | Format::Rpm | Format::Pacman | Format::Apk
        )
    }

    /// What it is called, in a review.
    pub fn words(self) -> Words {
        match self {
            Format::AppImage => Words::as_written("AppImage"),
            Format::FlatpakBundle | Format::FlatpakRef => Words::as_written("Flatpak"),
            format if format.is_archive() => words!(
                applications_format_archive = "Archive",
                note = "A format applications come in: a zip or tar archive holding the application's files."
            ),
            Format::Deb => words!(
                applications_format_deb = "Debian package",
                note = "A format applications come in: a .deb file."
            ),
            Format::Rpm => words!(
                applications_format_rpm = "RPM package",
                note = "A format applications come in: a .rpm file."
            ),
            Format::Pacman => words!(
                applications_format_pacman = "Arch Linux package",
                note = "A format applications come in: a .pkg.tar.zst file."
            ),
            Format::Apk => words!(
                applications_format_apk = "Alpine Linux package",
                note = "A format applications come in: a .apk file of Alpine Linux, not Android's."
            ),
            format => Words::as_written(format.system().named()),
        }
    }
}

/// The format `head`, a file's start, says, its name `said` choosing
/// between those that begin alike.
fn by_bytes(head: &[u8], said: Option<Format>) -> Option<Format> {
    let named = |format: Format| (said == Some(format)).then_some(format);
    if head.starts_with(b"\x7fELF") {
        let marked = matches!(head.get(8..11), Some(b"AI\x01" | b"AI\x02"));
        return (marked || said == Some(Format::AppImage)).then_some(Format::AppImage);
    }
    if head.starts_with(b"!<arch>\ndebian-binary") {
        return Some(Format::Deb);
    }
    if head.starts_with(b"\xed\xab\xee\xdb") {
        return Some(Format::Rpm);
    }
    if head.starts_with(b"xar!") {
        return Some(Format::Mac);
    }
    if head.starts_with(b"MZ") {
        return Some(Format::Windows);
    }
    if head.starts_with(b"PK\x03\x04") {
        return Some(match said {
            // Windows' `.msix` is a zip; so is Android's `.apk`, which
            // Alpine's, a tar, only shares its name with.
            Some(Format::Windows) => Format::Windows,
            Some(Format::Apk) => Format::Android,
            _ => Format::Zip,
        });
    }
    // Alpine's packages of version 3, a database of their own form.
    if head.starts_with(b"ADB") {
        return named(Format::Apk);
    }
    let text = String::from_utf8_lossy(head);
    let first = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'));
    if first == Some("[Flatpak Ref]") {
        return Some(Format::FlatpakRef);
    }
    // Its magic has bytes of its own after its name.
    if head.starts_with(b"flatpak") {
        return named(Format::FlatpakBundle);
    }
    let archive = if head.starts_with(b"\x1f\x8b") {
        Format::TarGz
    } else if head.starts_with(b"\xfd7zXZ\0") {
        Format::TarXz
    } else if head.starts_with(b"\x28\xb5\x2f\xfd") {
        Format::TarZst
    } else if head.starts_with(b"BZh") && said != Some(Format::Mac) {
        Format::TarBz2
    } else if head.get(257..262) == Some(b"ustar") {
        Format::Tar
    } else {
        // A Mac's disk image says what it is at its end alone, and an
        // `.msi` begins as any old office document: by their names.
        return named(Format::Mac).or_else(|| named(Format::Windows));
    };
    match said {
        Some(package @ (Format::Pacman | Format::Apk | Format::Xbps)) => Some(package),
        // A file only compressed (`notes.gz`) holds no application.
        said => said.is_some_and(Format::is_archive).then_some(archive),
    }
}

/// What a file that is no application's says.
pub fn no_application(path: &Path) -> Words {
    words!(
        applications_no_application = "{ $name } is no application Skwir can install",
        name = Name::of(path),
        note = "Why a file dropped on Applications is not installed: it is of no format applications come in, or it is not what its name says. name: the file's."
    )
}

/// Why the file at `path`, for `system`, is not installed here.
pub fn for_another_system(path: &Path, system: System) -> Words {
    words!(
        applications_other_system =
            "{ $name } is for { $system }: it cannot be installed on { $here }",
        name = Name::of(path),
        system = system.named(),
        here = skwir_core::system::named(),
        note = "Why a file dropped on Applications is not installed. name: the file's; system, here: names of systems (Windows, macOS, Linux, Android), the one it is for and this computer's."
    )
}

/// Why the package at `path`, of a manager not known here yet, is not
/// installed.
pub fn system_package(path: &Path) -> Words {
    words!(
        applications_system_package = "{ $name } is a package of the system's, installed for everyone: this kind cannot be installed from here yet",
        name = Name::of(path),
        note = "Why a file dropped on Applications is not installed: a .xbps package, which the system's package manager installs. name: the file's."
    )
}

/// A kind of processor programs are built for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Arch {
    X86_64,
    Aarch64,
    I686,
    Armv7,
    Other,
}

impl Arch {
    /// This computer's.
    pub fn here() -> Self {
        Self::said(std::env::consts::ARCH).unwrap_or(Arch::Other)
    }

    /// The one a package names; `None` for any (`all`, `noarch`) or none.
    pub fn said(word: &str) -> Option<Self> {
        Some(match word.trim() {
            "" | "any" | "all" | "noarch" => return None,
            "x86_64" | "amd64" | "x86-64" | "x86_64-musl" => Arch::X86_64,
            "aarch64" | "arm64" | "aarch64-musl" => Arch::Aarch64,
            "i386" | "i486" | "i586" | "i686" | "x86" => Arch::I686,
            "arm" | "armv7" | "armv7h" | "armhf" | "armv7hl" | "armv7l" => Arch::Armv7,
            _ => Arch::Other,
        })
    }

    /// An ELF program's, by its header.
    pub fn of_elf(head: &[u8]) -> Option<Self> {
        if !head.starts_with(b"\x7fELF") {
            return None;
        }
        let at = [*head.get(18)?, *head.get(19)?];
        let machine = if head.get(5) == Some(&2) {
            u16::from_be_bytes(at)
        } else {
            u16::from_le_bytes(at)
        };
        Some(match machine {
            62 => Arch::X86_64,
            183 => Arch::Aarch64,
            3 => Arch::I686,
            40 => Arch::Armv7,
            _ => Arch::Other,
        })
    }

    /// Whether this computer runs programs built for it: its own, and the
    /// 32-bit ones of its family.
    pub fn runs_here(self) -> bool {
        let here = Self::here();
        self == here || (here == Arch::X86_64 && self == Arch::I686)
    }

    /// Its name, which no language changes.
    pub fn named(self) -> &'static str {
        match self {
            Arch::X86_64 => "x86_64",
            Arch::Aarch64 => "aarch64",
            Arch::I686 => "i686",
            Arch::Armv7 => "armv7",
            Arch::Other => "?",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_its_format() {
        let of = |name: &str| Format::named(OsStr::new(name));
        assert_eq!(of("a-1.0-1-x86_64.pkg.tar.zst"), Some(Format::Pacman));
        assert_eq!(of("a.deb"), Some(Format::Deb));
        assert_eq!(of("a.xbps"), Some(Format::Xbps));
        assert_eq!(of("A.AppImage"), Some(Format::AppImage));
        assert_eq!(of("a.tar.zst"), Some(Format::TarZst));
        assert_eq!(of("a.pkg"), Some(Format::Mac));
        assert_eq!(of("notes.txt"), None);
        assert_eq!(of(".zip"), None, "a hidden file named so");
    }

    #[test]
    fn a_name_less_its_format_is_the_application_s() {
        assert_eq!(stem("Pixel.Garden-2.4.tar.GZ"), "Pixel.Garden-2.4");
        assert_eq!(stem("حديقة.AppImage"), "حديقة");
        assert_eq!(stem("İ.zip"), "İ");
        assert_eq!(stem("notes"), "notes");
    }

    #[test]
    fn bytes_win_over_the_name() {
        let zip = b"PK\x03\x04rest";
        let gzip = b"\x1f\x8b\x08";
        assert_eq!(
            by_bytes(b"MZ\x90", Some(Format::AppImage)),
            Some(Format::Windows)
        );
        assert_eq!(by_bytes(zip, Some(Format::Apk)), Some(Format::Android));
        assert_eq!(by_bytes(zip, Some(Format::Windows)), Some(Format::Windows));
        assert_eq!(by_bytes(gzip, None), None, "only compressed");
        assert_eq!(by_bytes(gzip, Some(Format::Pacman)), Some(Format::Pacman));
        assert_eq!(by_bytes(b"\x7fELF\x02\x01\x01\0\0\0\0", None), None);
        assert_eq!(
            by_bytes(b"\x7fELF\x02\x01\x01\0AI\x02", None),
            Some(Format::AppImage)
        );
        assert_eq!(by_bytes(b"hello", Some(Format::Deb)), None);
    }

    #[test]
    fn what_a_file_is_not_is_said() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("fake.deb");
        std::fs::write(&file, "a text").unwrap();
        let error = Format::of(&file).unwrap_err().to_string();
        assert!(error.contains("no application"), "{error}");
    }
}
