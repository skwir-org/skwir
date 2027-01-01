//! What this program is asked: read from its arguments, each held to what
//! it may be, and the copy of the file it installs, held to its sum.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{Read, Seek as _, SeekFrom, Write as _};
use std::os::fd::AsFd;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

use sha2::Digest as _;

use crate::Refused;
use crate::manager::{Manager, is_system};

/// Where the copy is made: in memory, else on the disk. Only root writes
/// in either.
const MEMORY: &str = "/run";
const DISK: &str = "/var/cache";
/// Room left beside the copy, for the rest of the system.
const SPARE: u64 = 64 * 1024 * 1024;

/// What is asked.
#[derive(Debug, PartialEq, Eq)]
pub enum Job {
    Install(Install),
    Remove { manager: Manager, name: String },
}

/// What the review said of who signed the package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signed {
    /// Nobody: a manager that asks is told so then alone.
    No,
    /// Somebody, whom the computer may not know.
    BySomebody,
    /// A maker the computer trusts.
    Trusted,
}

/// The most packages a review names as removed.
const REMOVES: usize = 64;

/// The file on the standard input, as it was reviewed.
#[derive(Debug, PartialEq, Eq)]
pub struct Install {
    pub manager: Manager,
    pub signed: Signed,
    /// Whether the copy stays in memory: the file is on an encrypted
    /// drive, and is not to lie in the clear on another.
    pub memory: bool,
    pub size: u64,
    pub sha256: String,
    pub name: String,
    pub version: String,
    /// Whether the version installed is a later one, which the review said.
    pub older: bool,
    /// The packages the review said it removes: no other may go.
    pub removes: Vec<String>,
}

/// Whether `name` is one a package may have: never read as an option, a
/// path or a pattern.
fn is_name(name: &str) -> bool {
    is_word(name, "+-._@:")
}

fn is_version(version: &str) -> bool {
    is_word(version, "+-._~^:")
}

/// A letter or a digit, then those and `more`, 255 at most.
fn is_word(word: &str, more: &str) -> bool {
    word.len() <= 255
        && word.starts_with(|c: char| c.is_ascii_alphanumeric())
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || more.contains(c))
}

impl Job {
    /// What `args` ask.
    ///
    /// # Errors
    /// Anything this program does not take, whoever asked.
    pub fn read(args: &[String]) -> Result<Self, Refused> {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match args.as_slice() {
            [
                "install",
                manager,
                signed,
                kept,
                size,
                sha256,
                name,
                version,
                order,
                removes @ ..,
            ] => {
                let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
                let sum = sha256.len() == 64 && sha256.chars().all(hex);
                let named = removes.len() <= REMOVES && removes.iter().all(|name| is_name(name));
                if !sum || !named || !is_name(name) || !is_version(version) {
                    return Err(Refused::Asked);
                }
                Ok(Job::Install(Install {
                    manager: Manager::named(manager).ok_or(Refused::Asked)?,
                    signed: match *signed {
                        "unsigned" => Signed::No,
                        "signed" => Signed::BySomebody,
                        "trusted" => Signed::Trusted,
                        _ => return Err(Refused::Asked),
                    },
                    memory: match *kept {
                        "memory" => true,
                        "disk" => false,
                        _ => return Err(Refused::Asked),
                    },
                    size: size.parse().map_err(|_| Refused::Asked)?,
                    sha256: (*sha256).to_owned(),
                    name: (*name).to_owned(),
                    version: (*version).to_owned(),
                    older: match *order {
                        "older" => true,
                        "newer" => false,
                        _ => return Err(Refused::Asked),
                    },
                    removes: removes.iter().map(|name| (*name).to_owned()).collect(),
                }))
            }
            ["remove", manager, name] if is_name(name) => Ok(Job::Remove {
                manager: Manager::named(manager).ok_or(Refused::Asked)?,
                name: (*name).to_owned(),
            }),
            _ => Err(Refused::Asked),
        }
    }

    /// Do it.
    ///
    /// # Errors
    /// When it is refused, or the manager did not.
    pub fn run(&self) -> Result<(), Refused> {
        if !rustix::process::geteuid().is_root() {
            return Err(Refused::NotRoot);
        }
        // Nothing here reads the caller's folder; its mask is not ours.
        std::env::set_current_dir("/")?;
        rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o022));
        match self {
            Job::Remove { manager, name } => {
                manager.is_the_system_s()?;
                manager.remove(name)
            }
            Job::Install(install) => {
                // Asked first: no copy is made for a manager that is not here.
                install.manager.is_the_system_s()?;
                let folder = Folder::new(&install.folder()?)?;
                let copy = folder.0.join(install.manager.file_name());
                let input = std::io::stdin();
                install.copy(File::from(input.as_fd().try_clone_to_owned()?), &copy)?;
                install
                    .manager
                    .holds(&copy, &install.name, &install.version)?;
                if install.signed == Signed::Trusted {
                    install.manager.trusts(&copy)?;
                }
                install
                    .manager
                    .install(&copy, install.older, &install.removes)
            }
        }
    }
}

impl Install {
    /// The folder to make the copy's in: in memory where it fits.
    fn folder(&self) -> Result<PathBuf, Refused> {
        let whole = self.size.checked_add(SPARE).ok_or(Refused::Room)?;
        let room = |at: &str, wanted: u64| {
            let system = rustix::fs::statfs(at).ok()?;
            let free = u64::try_from(system.f_bsize).ok()? * system.f_bavail;
            (free >= wanted && is_system(Path::new(at))).then_some(system)
        };
        // Twice over, as what is in memory is not there for the rest.
        let memory = room(MEMORY, whole.saturating_mul(2)).is_some_and(|system| {
            // `linux/magic.h`: tmpfs, ramfs.
            matches!(system.f_type, 0x0102_1994 | 0x8584_58f6)
        });
        self.goes_in(memory, || room(DISK, whole).is_some())
            .map(PathBuf::from)
    }

    /// In memory where that `fits`, else on the disk where that has `room`
    /// and it may lie there.
    fn goes_in(&self, fits: bool, room: impl Fn() -> bool) -> Result<&'static str, Refused> {
        if fits {
            Ok(MEMORY)
        } else if !self.memory && room() {
            Ok(DISK)
        } else {
            Err(Refused::Room)
        }
    }

    /// Copy `input`, read once from its start and no further than the size
    /// it had, to `copy`, and hold what is there to the sum. Nothing else
    /// is asked of it: what it is does not matter once the sum is right,
    /// and a file in a folder the user mounted (FUSE) answers root nothing
    /// more.
    fn copy(&self, mut input: File, copy: &Path) -> Result<(), Refused> {
        input.seek(SeekFrom::Start(0))?;
        let mut to = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(copy)?;
        // One more than it had says that it grew.
        let copied = std::io::copy(&mut input.take(self.size + 1), &mut to)?;
        to.flush()?;
        // Read back: it is the copy that is summed, not what came in.
        to.seek(SeekFrom::Start(0))?;
        if copied != self.size || sum(&mut to)? != self.sha256 {
            return Err(Refused::Changed);
        }
        Ok(())
    }
}

/// The SHA-256 of what `from` holds from here on.
fn sum(from: &mut impl Read) -> std::io::Result<String> {
    let mut hash = sha2::Sha256::new();
    let mut buffer = vec![0u8; 256 * 1024];
    loop {
        let read = from.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(hash.finalize().iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    }))
}

/// A folder only this user enters, new, removed with what it holds.
struct Folder(PathBuf);

impl Folder {
    fn new(within: &Path) -> std::io::Result<Self> {
        let own = std::process::id();
        // One may be left there by a program killed halfway.
        for n in 0..1000 {
            let path = within.join(format!("skwir-package-{own}-{n}"));
            match std::fs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Ok(Folder(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(std::io::ErrorKind::AlreadyExists.into())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::MetadataExt as _;

    use super::*;

    const SUM: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    fn words(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    fn hello() -> Install {
        match Job::read(&words(&format!(
            "install apt unsigned disk 5 {SUM} garden 1.0 newer"
        ))) {
            Ok(Job::Install(install)) => install,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn only_what_it_takes_is_done() {
        let good = format!("install apt unsigned disk 5 {SUM} garden 1:1.0~rc1-1 newer");
        assert!(Job::read(&words(&good)).is_ok());
        assert!(Job::read(&words("remove pacman gtk4+x@2")).is_ok());
        for (said, is) in [("signed", Signed::BySomebody), ("trusted", Signed::Trusted)] {
            let read = Job::read(&words(&good.replacen("unsigned", said, 1)));
            assert!(matches!(read, Ok(Job::Install(install)) if install.signed == is));
        }
        for (from, to) in [
            ("apt", "flatpak"),
            ("apt", "/tmp/apt"),
            ("unsigned", "whatever"),
            ("disk", "/tmp"),
            (" 5 ", " -5 "),
            (" 5 ", " five "),
            ("2cf24", "2CF24"),
            ("2cf24", "2cf2"),
            ("garden", "--purge"),
            ("garden", "../garden"),
            ("garden", "gard*n"),
            ("garden", "a;b"),
            ("garden", "a\nb"),
            ("garden", ""),
            ("1:1.0", "-1.0"),
            ("1:1.0", "1.0,safe"),
            (" newer", ""),
            ("newer", "latest"),
            ("newer", "newer -r"),
            ("newer", "newer a,b"),
            ("install", "Install"),
        ] {
            let bad = good.replacen(from, to, 1);
            assert_eq!(Job::read(&words(&bad)), Err(Refused::Asked), "{bad}");
        }
        for bad in [
            "",
            "remove",
            "remove apt",
            "remove apt -r",
            "remove apt a b",
            "install apt",
        ] {
            assert_eq!(Job::read(&words(bad)), Err(Refused::Asked), "{bad}");
        }
        // What it may remove, named.
        let read = |end: &str| Job::read(&words(&good.replacen("newer", end, 1)));
        assert!(matches!(read("older kite weeds"), Ok(Job::Install(install))
            if install.older && install.removes == ["kite", "weeds"]));
        let many = format!("newer{}", " kite".repeat(REMOVES + 1));
        assert_eq!(read(&many), Err(Refused::Asked));
    }

    /// Any other bytes than those reviewed are refused, and any other kind
    /// of file, before a manager is given anything.
    #[test]
    fn only_the_bytes_reviewed_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        let given = |bytes: &str, to: &str| {
            std::fs::write(&file, bytes).unwrap();
            hello().copy(File::open(&file).unwrap(), &dir.path().join(to))
        };
        assert_eq!(given("hello", "a"), Ok(()));
        assert_eq!(std::fs::read(dir.path().join("a")).unwrap(), b"hello");
        let mode = dir.path().join("a").metadata().unwrap().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(given("hellO", "b"), Err(Refused::Changed));
        assert_eq!(given("hello!", "c"), Err(Refused::Changed));
        assert_eq!(given("hell", "d"), Err(Refused::Changed));
        // Never written over, or through a link.
        std::os::unix::fs::symlink(dir.path().join("a"), dir.path().join("e")).unwrap();
        assert!(matches!(given("hello", "e"), Err(Refused::Io(_))));
        let endless = File::open("/dev/zero").unwrap();
        let refused = hello().copy(endless, &dir.path().join("f"));
        assert_eq!(refused, Err(Refused::Changed));
    }

    /// Read from its start, wherever whoever opened it left it.
    #[test]
    fn a_file_read_before_is_read_whole() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, "hello").unwrap();
        let mut input = File::open(&file).unwrap();
        input.seek(SeekFrom::End(0)).unwrap();
        hello().copy(input, &dir.path().join("copy")).unwrap();
    }

    #[test]
    fn its_folder_is_its_own_and_goes() {
        let dir = tempfile::tempdir().unwrap();
        let (one, two) = (
            Folder::new(dir.path()).unwrap(),
            Folder::new(dir.path()).unwrap(),
        );
        assert_ne!(one.0, two.0);
        assert_eq!(one.0.metadata().unwrap().mode() & 0o777, 0o700);
        std::fs::write(one.0.join("file"), "x").unwrap();
        let path = one.0.clone();
        drop(one);
        assert!(!path.exists());
        assert!(two.0.exists());
    }

    /// What is on an encrypted drive goes on no other, whatever room there
    /// is.
    #[test]
    fn what_stays_in_memory_never_goes_on_the_disk() {
        let mut install = hello();
        assert_eq!(install.goes_in(true, || true), Ok(MEMORY));
        assert_eq!(install.goes_in(false, || true), Ok(DISK));
        assert_eq!(install.goes_in(false, || false), Err(Refused::Room));
        install.memory = true;
        assert_eq!(install.goes_in(true, || true), Ok(MEMORY));
        assert_eq!(install.goes_in(false, || true), Err(Refused::Room));
        install.size = u64::MAX / 4;
        assert_eq!(install.folder(), Err(Refused::Room));
    }

    /// Asked by a user, it does nothing.
    #[test]
    fn it_runs_as_root_alone() {
        if rustix::process::geteuid().is_root() {
            return;
        }
        let job = Job::read(&words("remove apt garden")).unwrap();
        assert_eq!(job.run(), Err(Refused::NotRoot));
    }
}
