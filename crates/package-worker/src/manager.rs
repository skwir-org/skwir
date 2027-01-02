//! The package managers it knows, the words each is given, and how one is
//! run: the system's own program, with an environment made here, told to
//! its end.

use std::io::{Read as _, Write as _};
use std::os::unix::fs::MetadataExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use crate::Refused;

/// Where the system keeps its own programs, and all the `PATH` there is.
const FOLDERS: [&str; 4] = ["/usr/sbin", "/usr/bin", "/sbin", "/bin"];
/// The most of what a manager says passed on: its end.
const SAID: usize = 64 * 1024;
/// How long the rest of what a manager said is waited for once it ended.
const REST: Duration = Duration::from_secs(2);
/// How long systemd may take to move this program.
const MOVES: Duration = Duration::from_secs(5);
/// How long another package manager at work is waited for.
const BUSY: Duration = Duration::from_secs(60);

/// What says which system this is: the manager that installed it is the
/// system's own.
const SYSTEM: [&str; 2] = ["/usr/lib/os-release", "/etc/os-release"];
/// There where the system is an image, changed whole: no manager installs
/// into it.
const IMAGE: &str = "/run/ostree-booted";
/// Where a system's packages put nearly all they hold.
const FILES: &str = "/usr";

/// A package manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manager {
    Apt,
    Dnf,
    Pacman,
}

use Manager::{Apt, Dnf, Pacman};

/// Whether `path` and every folder above it are root's, and nobody else's
/// to write.
pub fn is_system(path: &Path) -> bool {
    path.is_absolute()
        && path.ancestors().all(|path| {
            path.symlink_metadata()
                .is_ok_and(|meta| meta.uid() == 0 && meta.mode() & 0o022 == 0)
        })
}

/// Whether nothing can be written at `path`, by root either: mounted so, or
/// a volume that is (Btrfs', as `SteamOS` has its own).
fn is_read_only(path: &str) -> bool {
    use rustix::fs::{Access, StatVfsMountFlags, access, statvfs};
    statvfs(path).is_ok_and(|system| system.f_flag.contains(StatVfsMountFlags::RDONLY))
        || access(path, Access::WRITE_OK) == Err(rustix::io::Errno::ROFS)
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

/// Leave the session of the user who asked for a scope of the system's own,
/// and with this program all it starts from here on: logging out ends what
/// is in the session, and a manager ended halfway leaves its package half
/// installed. Where systemd does not run the system, or does not do it,
/// this goes on where it is.
pub fn leave_the_session() {
    if !Path::new("/run/systemd/system").is_dir() {
        return;
    }
    let own = std::process::id().to_string();
    let scope = format!("skwir-package-{own}.scope");
    let Ok(mut command) = command("busctl") else {
        return;
    };
    command
        .args(["--system", "--timeout=5", "call"])
        .args(["org.freedesktop.systemd1", "/org/freedesktop/systemd1"])
        .args(["org.freedesktop.systemd1.Manager", "StartTransientUnit"])
        .args(["ssa(sv)a(sa(sv))", &scope, "fail", "4"])
        .args([
            "Description",
            "s",
            "A package installed or removed by skwir",
        ])
        .args(["PIDs", "au", "1", &own])
        .args(["Slice", "s", "system.slice"])
        .args(["CollectMode", "s", "inactive-or-failed", "0"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if !command.status().is_ok_and(|status| status.success()) {
        return;
    }
    // It answers that it will, and does so a moment later.
    let begun = Instant::now();
    while begun.elapsed() < MOVES {
        if std::fs::read_to_string("/proc/self/cgroup").is_ok_and(|all| is_in(&all, &scope)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether a process whose `/proc/self/cgroup` reads `all` is in `scope`.
fn is_in(all: &str, scope: &str) -> bool {
    all.lines()
        .any(|line| line.rsplit_once('/').is_some_and(|(_, last)| last == scope))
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
        [Apt, Dnf, Pacman]
            .into_iter()
            .find(|manager| manager.name() == name)
    }

    fn name(self) -> &'static str {
        match self {
            Apt => "apt",
            Dnf => "dnf",
            Pacman => "pacman",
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
            Dnf => "package.rpm",
            Pacman => "package.pkg.tar",
        }
    }

    /// Whether it is the manager this system is made with, and changes it:
    /// another distribution's, installed beside, knows nothing of what is
    /// there, and would write over it.
    ///
    /// # Errors
    /// When it is not, or is not here.
    pub fn is_the_system_s(self) -> Result<(), Refused> {
        found(self.program())?;
        let (asks, words): (_, &[&str]) = match self {
            Apt => ("dpkg-query", &["-S"]),
            Dnf => ("rpm", &["-qf"]),
            Pacman => ("pacman", &["-Qqo"]),
        };
        let its = |file: &&str| ask(asks, words, Path::new(file)).is_ok();
        // openSUSE's packages are zypper's, with a dnf beside or not.
        let others = self == Dnf
            && std::fs::read_to_string(SYSTEM[1]).is_ok_and(|release| is_suse(&release));
        let whole = Path::new(IMAGE).exists() || is_read_only(FILES);
        if SYSTEM.iter().any(its) && !others && !whole {
            Ok(())
        } else {
            Err(Refused::Missing)
        }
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
            Dnf => ask(
                "rpm",
                &[
                    "-qp",
                    "--qf",
                    "%{NAME} %|EPOCH?{%{EPOCH}:}|%{VERSION}-%{RELEASE}\\n",
                ],
                copy,
            )?,
            Pacman => ask("pacman", &["-Qp"], copy)?,
        };
        if said.trim_end() == format!("{name} {version}") {
            Ok(())
        } else {
            Err(Refused::Changed)
        }
    }

    /// Whether a maker this computer trusts signed `copy`, where the
    /// review said so: dnf does not ask that of a file.
    ///
    /// # Errors
    /// When it is not so.
    pub fn trusts(self, copy: &Path) -> Result<(), Refused> {
        match self {
            Dnf => ask("rpmkeys", &["--checksig"], copy)?
                .trim_end()
                .ends_with("signatures OK")
                .then_some(())
                .ok_or(Refused::Changed),
            // Their files hold no signature.
            Apt | Pacman => Err(Refused::Asked),
        }
    }

    /// Install the package that `copy` is, called `name`, over a later
    /// version where it is `older`, and over the same version whatever its
    /// files are, removing nothing but what `removes` names.
    ///
    /// # Errors
    /// When the manager did not, or would remove others.
    pub fn install(
        self,
        copy: &Path,
        name: &str,
        older: bool,
        removes: &[String],
    ) -> Result<(), Refused> {
        // First: what is there may be another's work in a moment.
        self.wait_for_others();
        // Asked to install the version that is there, dnf does nothing and
        // says that all went well; asked to install again one that is not,
        // it does so too.
        let again = self == Dnf && is_there(copy, name);
        // Apt is told to remove nothing, and pacman does not without being
        // answered; dnf removes what a package says it takes the place of.
        if self == Dnf {
            let said = command("dnf")?
                .args([verb(again), "--assumeno"])
                .arg(copy)
                .output()?;
            // None: it cannot be installed, and says why; or dnf would do
            // nothing, and nothing is not installed.
            let Some(all) = removed(&String::from_utf8_lossy(&said.stdout)) else {
                let mut errors = std::io::stderr();
                let _ = errors.write_all(&said.stdout);
                let _ = errors.write_all(&said.stderr);
                return Err(Refused::Manager);
            };
            let others: Vec<String> = all
                .into_iter()
                .filter(|name| !removes.contains(name))
                .collect();
            if !others.is_empty() {
                return Err(Refused::Removes(others));
            }
        }
        let mut command = command(self.program())?;
        command.args(self.install_words(older, again)).arg(copy);
        run(&mut command)
    }

    fn install_words(self, older: bool, again: bool) -> Vec<&'static str> {
        match self {
            Apt => {
                let mut words = vec![
                    // Settings the user changed stay as they are, where
                    // dpkg would ask, and end as nobody answers.
                    "-o",
                    "Dpkg::Options::=--force-confdef",
                    "-o",
                    "Dpkg::Options::=--force-confold",
                    // One at work since `wait_for_others` is waited for too.
                    "-o",
                    "DPkg::Lock::Timeout=60",
                    "install",
                    "-y",
                    // Never at the price of another package.
                    "--no-remove",
                    // Else the version that is there stays as it is,
                    // another build of it or not, and apt says that all
                    // went well.
                    "--reinstall",
                ];
                if older {
                    words.push("--allow-downgrades");
                }
                words
            }
            Dnf => vec![verb(again), "-y"],
            Pacman => vec!["-U", "--noconfirm"],
        }
    }

    /// Remove `name`, and nothing with it: refused where something needs
    /// it.
    ///
    /// # Errors
    /// When the manager did not.
    pub fn remove(self, name: &str) -> Result<(), Refused> {
        self.wait_for_others();
        let (program, words): (_, &[&str]) = match self {
            Apt => ("dpkg", &["-r"]),
            Dnf => ("rpm", &["-e"]),
            Pacman => ("pacman", &["-R", "--noconfirm"]),
        };
        let mut command = command(program)?;
        command.args(words).arg(name);
        run(&mut command)
    }

    /// Wait until no other package manager is at work, a minute at most:
    /// most give up at once where one is, the password given already. Its
    /// lock is asked, never what the manager says of it: each says it in
    /// its own words, and some versions of dnf do not.
    fn wait_for_others(self) {
        let said = |program, words: &[&str], what| {
            ask(program, words, Path::new(what)).map(|said| PathBuf::from(said.trim_end()))
        };
        let lock = match self {
            Apt => Ok(PathBuf::from("/var/lib/dpkg/lock-frontend")),
            Dnf => said("rpm", &["--eval"], "%{_rpmlock_path}"),
            Pacman => said("pacman-conf", &[], "DBPath").map(|folder| folder.join("db.lck")),
        };
        let Ok(lock) = lock else { return };
        let begun = Instant::now();
        // Pacman's is there only while it works.
        while begun.elapsed() < BUSY
            && (if self == Pacman {
                lock.exists()
            } else {
                is_held(&lock)
            })
        {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Whether another process holds the file `lock` locked, as dpkg and rpm do
/// while they work. It is asked, and never taken: a manager that starts at
/// that moment would find it held.
fn is_held(lock: &Path) -> bool {
    use rustix::process::{Flock, FlockType, fcntl_getlk};
    std::fs::File::open(lock).is_ok_and(|file| {
        fcntl_getlk(&file, &Flock::from(FlockType::WriteLock)).is_ok_and(|held| held.is_some())
    })
}

/// Whether the very package the RPM `copy` is, called `name`, is installed:
/// its version, and what it is built for. Another build of it may be.
fn is_there(copy: &Path, name: &str) -> bool {
    const WHOLE: &str = "%{NAME} %|EPOCH?{%{EPOCH}:}|%{VERSION}-%{RELEASE} %{ARCH}\\n";
    let its = |asks: &str, of: &Path| ask("rpm", &[asks, "--qf", WHOLE], of);
    match (its("-qp", copy), its("-q", Path::new(name))) {
        (Ok(copy), Ok(there)) => there.lines().any(|one| one == copy.trim_end()),
        _ => false,
    }
}

/// What dnf is asked, to install a package, or one that is there `again`.
fn verb(again: bool) -> &'static str {
    if again { "reinstall" } else { "install" }
}

/// Whether an `os-release` is openSUSE's, or of a system made from it.
fn is_suse(release: &str) -> bool {
    release
        .lines()
        .filter(|line| line.starts_with("ID=") || line.starts_with("ID_LIKE="))
        .any(|line| line.contains("suse"))
}

/// The packages dnf says it would remove, by the table `said` it shows
/// before it asks; `None` where it shows none. An older version making way
/// for another of the same package is none.
fn removed(said: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let (mut removes, mut of) = (false, "");
    for line in said.lines() {
        if line.starts_with("Transaction Summary") {
            return Some(out);
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(first) = words.first().copied() else {
            continue;
        };
        if !line.starts_with(' ') {
            removes = first == "Removing";
        } else if first == "replacing" {
            // `replacing name arch …`; before dnf 5, `replacing name.arch version`.
            let name = words.get(1).copied().unwrap_or_default();
            let name = match name.rsplit_once('.') {
                Some((name, _)) if words.len() == 3 => name,
                _ => name,
            };
            if name != of {
                out.push(name.to_owned());
            }
        } else if !line.starts_with("  ") {
            of = first;
            if removes {
                out.push(first.to_owned());
            }
        }
    }
    None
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
    fn a_later_version_gives_way_only_where_it_was_said() {
        for manager in [Apt, Dnf, Pacman] {
            let words = |older| manager.install_words(older, false);
            let lets = |older| words(older).contains(&"--allow-downgrades");
            assert!(!lets(false), "{manager:?}");
            assert_eq!(lets(true), manager == Apt, "{manager:?}");
        }
    }

    /// As `/proc/self/cgroup` says it, in a session and out of it.
    #[test]
    fn a_program_is_known_to_have_left_the_session() {
        let scope = "skwir-package-7.scope";
        assert!(is_in("0::/system.slice/skwir-package-7.scope\n", scope));
        let session = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/skwir.scope\n";
        assert!(!is_in(session, scope));
        assert!(!is_in("0::/system.slice/skwir-package-77.scope\n", scope));
        assert!(!is_in("", scope));
    }

    /// A lock nobody holds, or that is not there, holds nobody up. One held
    /// takes another process: `tools/test/packages.sh` has a manager at
    /// work for that.
    #[test]
    fn a_lock_nobody_holds_is_not_waited_for() {
        let folder = tempfile::tempdir().unwrap();
        let lock = folder.path().join("lock");
        assert!(!is_held(&lock));
        std::fs::write(&lock, "").unwrap();
        assert!(!is_held(&lock));
        // Apt waits for one taken between that and its own start.
        assert!(
            Apt.install_words(false, false)
                .contains(&"DPkg::Lock::Timeout=60")
        );
    }

    /// Apt and dnf leave the files of the version that is there unless they
    /// are told otherwise; pacman writes them anew.
    #[test]
    fn the_same_version_is_installed_again() {
        assert!(Apt.install_words(false, false).contains(&"--reinstall"));
        assert_eq!(Dnf.install_words(false, true), ["reinstall", "-y"]);
        assert_eq!(Dnf.install_words(false, false), ["install", "-y"]);
    }

    /// A system mounted so is changed by no manager. That of a volume of
    /// Btrfs' is `access`'s to say.
    #[test]
    fn a_folder_nothing_is_written_in_is_told() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_read_only(dir.path().to_str().unwrap()));
        assert!(!is_read_only("/nowhere/at/all"));
    }

    /// Both dnf's tables, as they print them.
    #[test]
    fn what_dnf_would_remove_is_read_in_what_it_shows() {
        let five = "Package               Arch   Version        Repository        Size\n\
            Installing:\n proof                noarch 0:2.0-1        @commandline   0.0   B\n\
            \x20  replacing oldthing noarch 0:1.0-1        @commandline   0.0   B\n\
            \x20  replacing python3.12 noarch 0:1.0-1      @commandline   0.0   B\n\
            Upgrading:\n tree  x86_64 0:2.3.1-2.fc45 fedora       120.9 KiB\n\
            \x20  replacing tree  x86_64 0:2.3.0-2.fc45 fedora       120.9 KiB\n\
            Removing dependent packages:\n weeds noarch 0:1-1 fedora 1 B\n\n\
            Transaction Summary:\n Replacing:          1 package\n";
        assert_eq!(removed(five).unwrap(), ["oldthing", "python3.12", "weeds"]);
        let four = "Dependencies resolved.\n=====\n Package  Architecture  Version\n=====\n\
            Installing:\n proof         noarch         2.0-1          @commandline    5.9 k\n\
            \x20    replacing  oldthing.noarch 1.0-1\n\
            \x20    replacing  python3.12.noarch 1.0-1\n\
            Installing dependencies:\n tree  x86_64  1.8.0-10.el9  baseos  55 k\n\n\
            Transaction Summary\n=====\nInstall  2 Packages\n";
        assert_eq!(removed(four).unwrap(), ["oldthing", "python3.12"]);
        // It says nothing, or nothing that reads: not "none".
        assert_eq!(removed(""), None);
        assert_eq!(removed("Nothing to do.\n"), None);
        // Another build of the version installed, asked for again.
        let again = "Reinstalling:\n proof             noarch 0:1.0-1 @commandline   3.0   B\n\
            \x20  replacing proof noarch 0:1.0-1 <unknown>      2.0   B\n\
            \x20  replacing other noarch 0:1.0-1 <unknown>      2.0   B\n\n\
            Transaction Summary:\n";
        assert_eq!(removed(again).unwrap(), ["other"]);
    }

    #[test]
    fn opensuse_is_told_by_its_release() {
        assert!(is_suse("NAME=x\nID=\"opensuse-tumbleweed\"\n"));
        assert!(is_suse("ID=gecko\nID_LIKE=\"suse opensuse\"\n"));
        assert!(!is_suse("NAME=\"not suse\"\nID=fedora\n"));
    }

    /// A program, or a folder above it, that anyone but root may write is
    /// none of the system's.
    /// Whether the system has programs in the folders they are looked for
    /// in. `NixOS` has links there into its store, which a group may write:
    /// they are not run, and no manager installs into such a system.
    fn has_programs() -> bool {
        !Path::new("/etc/NIXOS").exists()
    }

    #[test]
    fn only_the_system_s_own_programs_run() {
        assert!(is_system(Path::new("/usr/bin")));
        assert!(!is_system(Path::new("/tmp")));
        assert!(!is_system(Path::new("/var/tmp")));
        assert!(!is_system(Path::new("usr/bin")));
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_system(dir.path()));
        assert_eq!(found("skwir-no-such-program"), Err(Refused::Missing));
        let mine = dir.path().join("pacman");
        std::fs::write(&mine, "").unwrap();
        assert_eq!(found_in(&[dir.path()], "pacman"), Err(Refused::Missing));
        let env = found_in(&[dir.path(), Path::new("/usr/bin")], "env");
        assert_eq!(env.is_ok(), has_programs());
    }

    #[test]
    fn a_manager_has_none_of_the_caller_s_environment() {
        if !has_programs() {
            return;
        }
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
    fn a_manager_is_run_to_its_end_and_heard() {
        if !has_programs() {
            return;
        }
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
        if !has_programs() {
            return;
        }
        let mut leaves = command("sh").unwrap();
        leaves.args(["-c", "echo done; sleep 30 & exit 0"]);
        let begun = std::time::Instant::now();
        let (status, said) = heard(&mut leaves).unwrap();
        assert!(status.success());
        assert_eq!(said, b"done\n");
        assert!(begun.elapsed() < Duration::from_secs(20));
    }
}
