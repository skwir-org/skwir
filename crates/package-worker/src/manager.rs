//! The package managers it knows, the words each is given, and how one is
//! run: the system's own program, with an environment made here, told to
//! its end.

use std::io::{Read as _, Write as _};
use std::os::unix::fs::MetadataExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use crate::Refused;
use crate::job::Signed;

/// Where the system keeps its own programs, and all the `PATH` there is.
const FOLDERS: [&str; 4] = ["/usr/sbin", "/usr/bin", "/sbin", "/bin"];
/// The most of what a manager says passed on: its end.
const SAID: usize = 64 * 1024;
/// How long the rest of what a manager said is waited for once it ended.
const REST: Duration = Duration::from_secs(2);

/// A package manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manager {
    Apt,
    Dnf,
    Zypper,
    Pacman,
    Apk,
}

use Manager::{Apk, Apt, Dnf, Pacman, Zypper};

/// Whether `path` and every folder above it are root's, and nobody else's
/// to write.
pub fn is_system(path: &Path) -> bool {
    path.is_absolute()
        && path.ancestors().all(|path| {
            path.symlink_metadata()
                .is_ok_and(|meta| meta.uid() == 0 && meta.mode() & 0o022 == 0)
        })
}

/// The system's own `program`, its links followed.
fn found(program: &str) -> Result<PathBuf, Refused> {
    found_in(&FOLDERS.map(Path::new), program)
}

fn found_in(folders: &[&Path], program: &str) -> Result<PathBuf, Refused> {
    folders
        .iter()
        .filter_map(|folder| folder.join(program).canonicalize().ok())
        .find(|path| path.is_file() && is_system(path))
        .ok_or(Refused::Missing)
}

/// `program` with none of the environment this program was started in.
#[expect(
    clippy::disallowed_methods,
    reason = "it runs on Linux alone, and shares no code with the window"
)]
fn command(program: &str) -> Result<Command, Refused> {
    // Called by its own name: some are one program with several.
    let mut command = Command::new(found(program)?);
    command
        .arg0(program)
        .env_clear()
        .env("PATH", FOLDERS.join(":"))
        .env("HOME", "/root")
        .env("LC_ALL", "C.UTF-8")
        .env("TERM", "dumb")
        // No question is asked: there is nobody to answer one.
        .env("DEBIAN_FRONTEND", "noninteractive")
        .current_dir("/")
        .stdin(Stdio::null())
        // Ctrl+C in the terminal Skwir was started from is not the
        // manager's: stopped halfway it leaves the system half changed.
        .process_group(0);
    Ok(command)
}

/// What `program` answers to `args`.
fn ask(program: &str, args: &[&str], file: &Path) -> Result<String, Refused> {
    let said = command(program)?
        .args(args)
        .arg(file)
        .stderr(Stdio::null())
        .output()?;
    if !said.status.success() {
        return Err(Refused::Changed);
    }
    Ok(String::from_utf8_lossy(&said.stdout).into_owned())
}

impl Manager {
    /// The one called `name`.
    pub fn named(name: &str) -> Option<Self> {
        [Apt, Dnf, Zypper, Pacman, Apk]
            .into_iter()
            .find(|manager| manager.name() == name)
    }

    fn name(self) -> &'static str {
        match self {
            Apt => "apt",
            Dnf => "dnf",
            Zypper => "zypper",
            Pacman => "pacman",
            Apk => "apk",
        }
    }

    /// The program that installs with it.
    fn program(self) -> &'static str {
        match self {
            Apt => "apt-get",
            other => other.name(),
        }
    }

    /// What the copy is called: a manager tells a file from a package's
    /// name by it. Never what the user's file is.
    pub fn file_name(self) -> &'static str {
        match self {
            Apt => "package.deb",
            Dnf | Zypper => "package.rpm",
            Pacman => "package.pkg.tar",
            Apk => "package.apk",
        }
    }

    /// Whether it is on this system.
    ///
    /// # Errors
    /// When it is not.
    pub fn is_here(self) -> Result<(), Refused> {
        found(self.program()).map(drop)
    }

    /// Whether `copy` holds the package `name` of `version`, as the
    /// manager's own tools read it: what was reviewed was read by Skwir,
    /// from a file that was still anyone's to write.
    ///
    /// # Errors
    /// When it holds another, or does not read.
    pub fn holds(self, copy: &Path, name: &str, version: &str) -> Result<(), Refused> {
        let said = match self {
            Apt => ask(
                "dpkg-deb",
                &["--showformat", "${Package} ${Version}\\n", "--show"],
                copy,
            )?,
            Dnf | Zypper => ask(
                "rpm",
                &["-qp", "--qf", "%{NAME} %{VERSION}-%{RELEASE}\\n"],
                copy,
            )?,
            Pacman => ask("pacman", &["-Qp"], copy)?,
            // It has no word for that: its record, by the system's `tar`.
            Apk => {
                let said = command("tar")?
                    .arg("-xzOf")
                    .arg(copy)
                    .arg(".PKGINFO")
                    .stderr(Stdio::null())
                    .output()?;
                record(&String::from_utf8_lossy(&said.stdout)).ok_or(Refused::Changed)?
            }
        };
        if said.trim_end() == format!("{name} {version}") {
            Ok(())
        } else {
            Err(Refused::Changed)
        }
    }

    /// Whether a maker this computer trusts signed `copy`, where the
    /// review said so: dnf does not ask that of a file. Apk refuses any
    /// other itself.
    ///
    /// # Errors
    /// When it is not so.
    pub fn trusts(self, copy: &Path) -> Result<(), Refused> {
        match self {
            Dnf | Zypper => ask("rpmkeys", &["--checksig"], copy)?
                .trim_end()
                .ends_with("signatures OK")
                .then_some(())
                .ok_or(Refused::Changed),
            Apk => Ok(()),
            // Their files hold no signature.
            Apt | Pacman => Err(Refused::Asked),
        }
    }

    /// Install the package that `copy` is.
    ///
    /// # Errors
    /// When the manager did not.
    pub fn install(self, copy: &Path, signed: Signed) -> Result<(), Refused> {
        let mut command = command(self.program())?;
        command
            .args(self.install_words(signed == Signed::No))
            .arg(copy);
        run(&mut command)
    }

    fn install_words(self, unsigned: bool) -> Vec<&'static str> {
        let mut words = match self {
            // Never at the price of another package. It reads the copy as
            // root: its own user may not enter the folder.
            Apt => vec![
                "-o",
                "APT::Sandbox::User=root",
                "install",
                "-y",
                "--no-remove",
            ],
            Dnf => vec!["install", "-y"],
            Zypper => vec!["--non-interactive", "install"],
            Pacman => vec!["-U", "--noconfirm"],
            Apk => vec!["add"],
        };
        // These two refuse what nobody they know signed.
        match self {
            Zypper if unsigned => words.push("--allow-unsigned-rpm"),
            Apk if unsigned => words.push("--allow-untrusted"),
            _ => {}
        }
        words
    }

    /// Remove `name`, and nothing with it: refused where something needs
    /// it.
    ///
    /// # Errors
    /// When the manager did not.
    pub fn remove(self, name: &str) -> Result<(), Refused> {
        let (program, words): (_, &[&str]) = match self {
            Apt => ("dpkg", &["-r"]),
            Dnf | Zypper => ("rpm", &["-e"]),
            Pacman => ("pacman", &["-R", "--noconfirm"]),
            Apk => ("apk", &["del"]),
        };
        let mut command = command(program)?;
        command.args(words).arg(name);
        run(&mut command)
    }
}

/// The name and the version Alpine's record `text` says, each once.
fn record(text: &str) -> Option<String> {
    let field = |wanted: &str| {
        let mut said = text.lines().filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == wanted).then(|| value.trim())
        });
        let first = said.next()?;
        said.next().is_none().then_some(first)
    };
    Some(format!("{} {}", field("pkgname")?, field("pkgver")?))
}

/// Run `command` to its end, and pass on what it said.
fn run(command: &mut Command) -> Result<(), Refused> {
    let (status, said) = heard(command)?;
    let _ = std::io::stderr().write_all(&said);
    if status.success() {
        Ok(())
    } else {
        Err(Refused::Manager)
    }
}

/// How `command` ended, and the end of what it said, whoever still
/// listens: it is read here, so that a window closed meanwhile does not
/// stop it. Its end is its own: what a package leaves running may hold its
/// output open for good.
fn heard(command: &mut Command) -> Result<(ExitStatus, Vec<u8>), Refused> {
    let (mut said, says) = std::io::pipe()?;
    let mut child = command
        .stdout(says.try_clone()?)
        .stderr(says)
        .spawn()
        .map_err(|_| Refused::Missing)?;
    // The command keeps its ends of the pipe until it is given others.
    command.stdout(Stdio::null()).stderr(Stdio::null());
    let end = Arc::new(Mutex::new(Vec::new()));
    let (over, all) = mpsc::channel::<()>();
    let hears = Arc::clone(&end);
    std::thread::spawn(move || {
        let _over = over;
        let mut buffer = [0u8; 8192];
        while let Ok(read @ 1..) = said.read(&mut buffer) {
            let Ok(mut end) = hears.lock() else { return };
            end.extend_from_slice(&buffer[..read]);
            let more = end.len().saturating_sub(SAID);
            end.drain(..more);
        }
    });
    let status = child.wait()?;
    // Over as soon as nobody holds the output.
    let _ = all.recv_timeout(REST);
    let end = end.lock().map(|mut end| std::mem::take(&mut *end));
    Ok((status, end.unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_unsigned_is_let_through_only_where_it_was_said() {
        let loose = ["--allow-untrusted", "--allow-unsigned-rpm"];
        for manager in [Apt, Dnf, Zypper, Pacman, Apk] {
            let lets = |unsigned| {
                let words = manager.install_words(unsigned);
                loose.iter().any(|loose| words.contains(loose))
            };
            assert!(!lets(false), "{manager:?}");
            assert_eq!(lets(true), matches!(manager, Zypper | Apk), "{manager:?}");
        }
    }

    /// A program, or a folder above it, that anyone but root may write is
    /// none of the system's.
    #[test]
    fn only_the_system_s_own_programs_run() {
        assert!(is_system(Path::new("/usr/bin")));
        assert!(!is_system(Path::new("/tmp")));
        assert!(!is_system(Path::new("/var/tmp")));
        assert!(!is_system(Path::new("usr/bin")));
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_system(dir.path()));
        assert_eq!(found("skwir-no-such-program"), Err(Refused::Missing));
        let mine = dir.path().join("apk");
        std::fs::write(&mine, "").unwrap();
        assert_eq!(found_in(&[dir.path()], "apk"), Err(Refused::Missing));
        assert!(found_in(&[dir.path(), Path::new("/usr/bin")], "env").is_ok());
    }

    #[test]
    fn a_manager_has_none_of_the_caller_s_environment() {
        let env = command("env").unwrap().output().unwrap();
        let env = String::from_utf8(env.stdout).unwrap();
        let mut names: Vec<&str> = env
            .lines()
            .filter_map(|line| Some(line.split_once('=')?.0))
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["DEBIAN_FRONTEND", "HOME", "LC_ALL", "PATH", "TERM"]);
        assert!(
            env.contains("PATH=/usr/sbin:/usr/bin:/sbin:/bin\n"),
            "{env}"
        );
    }

    #[test]
    fn a_record_that_says_two_names_says_none() {
        assert_eq!(
            record("# x\npkgname = garden\npkgver = 1-r0\ndepend = a\ndepend = b\n").as_deref(),
            Some("garden 1-r0")
        );
        assert_eq!(
            record("pkgname = garden\npkgver = 1\npkgname=other\n"),
            None
        );
        assert_eq!(record("pkgname = garden\n"), None);
    }

    #[test]
    fn a_manager_is_run_to_its_end_and_heard() {
        assert_eq!(run(&mut command("true").unwrap()), Ok(()));
        assert_eq!(run(&mut command("false").unwrap()), Err(Refused::Manager));
        // More than the pipe holds, and more than is kept.
        let mut long = command("sh").unwrap();
        long.args(["-c", "yes | head -c 400000; echo why >&2; exit 3"]);
        let (status, said) = heard(&mut long).unwrap();
        assert_eq!(status.code(), Some(3));
        assert_eq!(said.len(), SAID);
        assert!(said.ends_with(b"why\n"));
    }

    #[test]
    fn what_a_package_leaves_running_is_not_waited_for() {
        let mut leaves = command("sh").unwrap();
        leaves.args(["-c", "echo done; sleep 30 & exit 0"]);
        let begun = std::time::Instant::now();
        let (status, said) = heard(&mut leaves).unwrap();
        assert!(status.success());
        assert_eq!(said, b"done\n");
        assert!(begun.elapsed() < Duration::from_secs(20));
    }
}
