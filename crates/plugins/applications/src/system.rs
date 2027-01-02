//! The system's own packages: which manager is here, what it says of what
//! is installed, and the step that installs or removes one for everyone.
//! Questions are asked as the user. The work is root's: Skwir's package
//! helper does it (`skwir-package-worker`), which `pkexec` starts once the
//! system asked for the password in a window of its own, Skwir never
//! seeing it. The file is handed to the helper open, with the sum, the
//! name and the version reviewed: it is the helper that holds the one to
//! the others, in a folder no user enters (ADR-183).

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use skwir_core::CancelToken;
use skwir_core::op::{
    self, Cancelled, Change, EntryRef, Operation, StepContext, StepStatus, Tenses,
};
use skwir_core::plugin::{AppRef, Requirement};
use skwir_core::words;
use skwir_core::words::{Arg, List, Name, Words};
use skwir_platform::process;

use crate::format::Format;
use crate::package::{self, Adds, Said, Signed, is_name};
use crate::refusal::{self, Refusal};
use crate::steps::{FIELD, arch_note, claims, conflict, release, says_other, still};
use crate::subject::{AsRead, Subject, changed};
use crate::{catalog, digest, record};

/// How long a question to a package manager may take.
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);
/// How long one may take to say what it would do: dnf may first fetch its
/// lists of packages.
const PLANS_WITHIN: Duration = Duration::from_mins(1);

/// The helper that runs as root.
pub const WORKER: &str = "skwir-package-worker";

/// The managers packages are installed and removed with here: each was
/// tried in a system of its own (`tools/test/packages`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Manager {
    Apt,
    Dnf,
    Pacman,
}

use Manager::{Apt, Dnf, Pacman};

/// What says which system this is: the manager that installed it is the
/// system's own.
const SYSTEM: [&str; 2] = ["/usr/lib/os-release", "/etc/os-release"];
/// There where the system is an image, changed whole: no manager installs
/// into it.
const IMAGE: &str = "/run/ostree-booted";
/// Where a system's packages put nearly all they hold.
const FILES: &str = "/usr";

/// Whether the system's own files are changed by its updates alone, never
/// by a manager: it is an image, or nothing can be written where packages
/// go, by root either (mounted so, or a volume of Btrfs' that is, as
/// `SteamOS` has its own). The helper holds it to the same.
fn is_whole() -> bool {
    use rustix::fs::{Access, StatVfsMountFlags, access, statvfs};
    Path::new(IMAGE).exists()
        || statvfs(FILES).is_ok_and(|system| system.f_flag.contains(StatVfsMountFlags::RDONLY))
        || access(FILES, Access::WRITE_OK) == Err(rustix::io::Errno::ROFS)
}

/// Where the system keeps its own programs, NixOS those with rights of
/// their own (`pkexec`), and its packages Skwir's helpers.
const PROGRAMS: [&str; 5] = [
    "/run/wrappers/bin",
    "/usr/bin",
    "/usr/sbin",
    "/bin",
    "/sbin",
];
const HELPERS: [&str; 2] = ["/usr/lib/skwir", "/usr/libexec/skwir"];

/// `program` in the first of `folders` that has it, its links followed: it
/// and every folder above it `owner`'s, and nobody else's to write.
fn trusted_in(folders: &[&Path], program: &str, owner: u32) -> Option<PathBuf> {
    use std::os::unix::fs::MetadataExt as _;
    let own = |path: &Path| {
        path.symlink_metadata()
            .is_ok_and(|meta| meta.uid() == owner && meta.mode() & 0o022 == 0)
    };
    folders.iter().find_map(|folder| {
        let real = skwir_core::os_path::canonical(folder.join(program)).ok()?;
        (real.is_file() && real.ancestors().all(own)).then_some(real)
    })
}

/// The system's own `program`, never the first of that name on `PATH`,
/// which the user's own folders may lead.
fn trusted(folders: &[&str], program: &str) -> Option<PathBuf> {
    // A test's stand-ins are its user's, in the folder `PATH` names.
    if cfg!(test) {
        return skwir_core::os_path::find_program(program);
    }
    let folders: Vec<&Path> = folders.iter().map(Path::new).collect();
    trusted_in(&folders, program, 0)
}

/// The system's own `program`, one of its package manager's.
///
/// # Errors
/// When it is not there.
pub fn tool(program: &str) -> anyhow::Result<PathBuf> {
    trusted(&PROGRAMS, program).ok_or_else(|| process::not_installed_said(program).into())
}

/// Skwir's package helper, where the system's own packages put it: one
/// that a program of the user's could change is never given to root.
pub fn helper() -> Option<PathBuf> {
    trusted(&HELPERS, WORKER)
}

/// What a program answered.
struct Answer {
    /// Whether it ended well.
    yes: bool,
    said: String,
    /// What it wrote beside it: its start, whole lines.
    errors: String,
}

/// What `program` answers to `args`, asked as the user; `None` where it is
/// missing, or does not end in time.
fn answer(program: &str, args: &[&str], cancel: &CancelToken, within: Duration) -> Option<Answer> {
    /// As much of it as is kept whole, for sure.
    const WHOLE: usize = 4000;
    let mut command = process::command(tool(program).ok()?);
    command
        .args(args)
        .env("LC_ALL", "C")
        // dpkg does nothing where it does not find what root has.
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
        .current_dir("/");
    let ran = process::run_to_exit(&mut command, None, cancel, within).ok()?;
    let mut errors = ran.stderr;
    if errors.len() > WHOLE {
        errors.truncate(errors.rfind('\n').unwrap_or(0));
    }
    Some(Answer {
        yes: ran.status.success(),
        said: String::from_utf8_lossy(&ran.stdout).trim_end().to_owned(),
        errors,
    })
}

/// Ask `program` something, as the user: what it says, `None` where it is
/// missing or says no.
fn ask(program: &str, args: &[&str]) -> Option<String> {
    answer(program, args, &CancelToken::new(), ANSWERS_WITHIN)
        .filter(|answer| answer.yes)
        .map(|answer| answer.said.trim().to_owned())
        .filter(|said| !said.is_empty())
}

/// What a manager does besides installing a package: said in the review,
/// and what it removes held to it by the helper.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Besides {
    /// The packages it installs or updates with it, `None` where it did
    /// not say.
    pub brings: Option<Vec<String>>,
    /// The packages it removes for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removes: Vec<String>,
}

impl Manager {
    /// Its name, and the one the helper knows it by.
    pub fn name(self) -> &'static str {
        match self {
            Apt => "apt",
            Dnf => "dnf",
            Pacman => "pacman",
        }
    }

    /// The one this system is made with: what installed the file that says
    /// which system it is. Another distribution's may be installed beside,
    /// and knows nothing of what is there.
    pub fn of_the_system() -> Option<Self> {
        static KNOWN: std::sync::OnceLock<Manager> = std::sync::OnceLock::new();
        if cfg!(test) {
            return Self::find();
        }
        // Asked each time: some are made writable, and read-only again.
        if is_whole() {
            return None;
        }
        if let Some(known) = KNOWN.get() {
            return Some(*known);
        }
        // None is asked again: one may have been busy.
        Self::find().inspect(|found| {
            let _ = KNOWN.set(*found);
        })
    }

    fn find() -> Option<Self> {
        let its = |manager: &Manager| {
            let program = if *manager == Apt {
                "apt-get"
            } else {
                manager.name()
            };
            let (asks, words): (_, &[&str]) = match manager {
                Apt => ("dpkg-query", &["-S"]),
                Dnf => ("rpm", &["-qf"]),
                Pacman => ("pacman", &["-Qqo"]),
            };
            tool(program).is_ok()
                && SYSTEM
                    .iter()
                    .any(|file| ask(asks, &[words, &[*file]].concat()).is_some())
        };
        [Pacman, Apt, Dnf]
            .into_iter()
            .find(its)
            // openSUSE's packages are zypper's, with a dnf beside or not.
            .filter(|one| {
                *one != Dnf
                    || !std::fs::read_to_string(SYSTEM[1]).is_ok_and(|release| is_suse(&release))
            })
    }

    /// The one that installs files of `format` here, if it is there.
    pub fn of(format: Format) -> Option<Self> {
        let wanted = match format {
            Format::Deb => Apt,
            Format::Rpm => Dnf,
            Format::Pacman => Pacman,
            _ => return None,
        };
        Self::of_the_system().filter(|one| *one == wanted)
    }

    /// The version of `name` installed, if it is.
    fn installed(self, name: &str) -> Option<String> {
        if !is_name(name) {
            return None;
        }
        let last = |said: &str| said.split_whitespace().last().map(str::to_owned);
        match self {
            Apt => {
                let said = ask(
                    "dpkg-query",
                    &["-W", "-f=${db:Status-Status} ${Version}\\n", name],
                )?;
                last(said.strip_prefix("installed ")?)
            }
            Dnf => {
                let said = ask(
                    "rpm",
                    &[
                        "-q",
                        "--qf",
                        "%|EPOCH?{%{EPOCH}:}|%{VERSION}-%{RELEASE}\\n",
                        name,
                    ],
                )?;
                last(&said)
            }
            Pacman => last(&ask("pacman", &["-Q", name])?),
        }
    }

    /// Whether `version` is an older one than `had`, by the manager's own
    /// rules. Both are versions: nothing in them is an option or a quote.
    pub fn is_older(self, version: &str, had: &str) -> bool {
        if ![version, had].iter().all(|one| package::is_version(one)) {
            return false;
        }
        match self {
            Apt => answer(
                "dpkg",
                &["--compare-versions", version, "lt", had],
                &CancelToken::new(),
                ANSWERS_WITHIN,
            )
            .is_some_and(|answer| answer.yes),
            Pacman => ask("vercmp", &[version, had]).is_some_and(|said| said == "-1"),
            Dnf => {
                let (epoch, rest) = evr(version);
                let (its, before) = evr(had);
                let compared = format!("%{{lua:print(rpm.vercmp(\"{epoch}\", \"{its}\"))}}");
                let parts = |rest: &str| {
                    let (version, release) = rest.rsplit_once('-').unwrap_or((rest, ""));
                    (version.to_owned(), release.to_owned())
                };
                let ((v, r), (had_v, had_r)) = (parts(rest), parts(before));
                let words = [
                    "--eval",
                    &compared,
                    "--eval",
                    &format!("%{{lua:print(rpm.vercmp(\"{v}\", \"{had_v}\"))}}"),
                    "--eval",
                    &format!("%{{lua:print(rpm.vercmp(\"{r}\", \"{had_r}\"))}}"),
                ];
                // The first that is not the same says it.
                ask("rpm", &words).is_some_and(|said| {
                    said.split_whitespace().find(|one| *one != "0") == Some("-1")
                })
            }
        }
    }

    /// What installing the package at `path`, called `name`, does to
    /// others, by the manager's own word. Nothing is changed by it, nor
    /// downloaded but dnf's lists of packages.
    ///
    /// # Errors
    /// When the manager would not install it, in words that say why.
    fn besides(self, path: &Path, name: &str, cancel: &CancelToken) -> anyhow::Result<Besides> {
        let Some(at) = path.to_str() else {
            return Ok(Besides::default());
        };
        // What the manager answered where it said yes, and no answer where
        // its no is no word about the package.
        let agreed = |answer: Option<Answer>| -> anyhow::Result<Option<String>> {
            match answer {
                Some(answer) if answer.yes => Ok(Some(answer.said)),
                Some(Answer { said, errors, .. }) => {
                    match refusal::of_install(self, &said, &errors) {
                        Some(why) => Err(self.refuses(name, why).into()),
                        None => Ok(None),
                    }
                }
                None => Ok(None),
            }
        };
        let plans = |program, args: &[&str]| answer(program, args, cancel, PLANS_WITHIN);
        let brought = |names: Vec<String>| {
            let mut names: Vec<String> = names.into_iter().filter(|one| one != name).collect();
            names.sort();
            names.dedup();
            Some(names)
        };
        Ok(match self {
            Apt => {
                // As the helper has it done (`install_words`).
                let words = [
                    "-s",
                    "install",
                    "--no-remove",
                    "--reinstall",
                    "--allow-downgrades",
                    at,
                ];
                let said = agreed(plans("apt-get", &words))?;
                Besides {
                    brings: said.and_then(|said| brought(simulated(&said))),
                    // Told to remove none.
                    removes: Vec::new(),
                }
            }
            Pacman => {
                let words = ["-U", "--print", "--print-format", "%n", at];
                let said = agreed(plans("pacman", &words))?;
                let against = against(at);
                if !against.is_empty() {
                    return Err(self.refuses(name, Refusal::Beside(against)).into());
                }
                let names = |said: &str| said.lines().map(|line| line.trim().to_owned()).collect();
                Besides {
                    brings: said.and_then(|said| brought(names(&said))),
                    removes: Vec::new(),
                }
            }
            Dnf => {
                // Asked to install the version that is there, it would do
                // nothing; asked to do so again with one that is not, too.
                let verb = if is_there(at, name) {
                    "reinstall"
                } else {
                    "install"
                };
                let answer = plans("dnf", &[verb, "--assumeno", at]);
                // It says no whatever it shows, for it was told to.
                let shown = answer.as_ref().and_then(|answer| planned(&answer.said));
                if let Some((brings, removes)) = shown {
                    return Ok(Besides {
                        brings: brought(brings),
                        removes,
                    });
                }
                agreed(answer)?;
                // Before dnf 5 it says nothing to a user: what the package
                // itself takes the place of is known all the same.
                Besides {
                    brings: None,
                    removes: ask("rpm", &["-qp", "--obsoletes", at])
                        .into_iter()
                        .flat_map(|said| {
                            said.lines()
                                .filter_map(|line| line.split_whitespace().next())
                                .filter(|one| *one != name && is_name(one))
                                .filter(|one| ask("rpm", &["-q", one]).is_some())
                                .map(str::to_owned)
                                .collect::<Vec<_>>()
                        })
                        .collect(),
                }
            }
        })
    }

    /// Why this manager does not install the package `name`.
    fn refuses(self, name: &str, why: Refusal) -> Words {
        match why {
            Refusal::Beside(others) => words!(
                applications_not_beside = "{ $name } cannot be installed beside { $packages }, which { $manager } would have to remove for it. Uninstall first what you no longer want.",
                name = Name(name.to_owned()),
                packages = some_of(&others),
                manager = self.name(),
                note = "Why a package is not installed, said before a password is asked for. name: the package's; packages: the names of others, as a list; manager: the program that installs it (apt, pacman)."
            ),
            Refusal::Says(why) => words!(
                applications_cannot_install = "{ $manager } cannot install { $name }: { $why }",
                manager = self.name(),
                name = Name(name.to_owned()),
                why = Words::shown(Words::as_written(why)),
                note = "Why a package is not installed, said before a password is asked for. manager: the program that installs it (apt, dnf, pacman); name: the package's; why: what that program says, in its own words, a line or several."
            ),
        }
    }

    /// Why this manager would not remove the package `name`, of the
    /// application `called`: asked as the user, before a password is. `None`
    /// where it would, or does not say.
    fn keeps(self, name: &str, called: &str, cancel: &CancelToken) -> Option<Kept> {
        let (program, words): (_, &[&str]) = match self {
            Apt => ("dpkg", &["--dry-run", "-r"]),
            Dnf => ("rpm", &["-e", "--test"]),
            Pacman => ("pacman", &["-Rp"]),
        };
        let answer = answer(program, &[words, &[name]].concat(), cancel, ANSWERS_WITHIN)?;
        if answer.yes {
            return None;
        }
        // Dpkg's log is root's: that it cannot write there is no answer, in
        // the words of Debian 13 (`could not open log`) or later ones.
        let errors: Vec<&str> = (answer.errors.lines())
            .filter(|line| !line.contains(" open log "))
            .collect();
        let said = [answer.said, errors.join("\n")].join("\n");
        (!said.contains("Permission denied")).then(|| self.kept(called, &said))
    }

    /// Why the application `called` was not uninstalled, by what this
    /// manager `said` of its package.
    fn kept(self, called: &str, said: &str) -> Kept {
        let by = refusal::needed_by(self, said);
        let why = if by.is_empty() {
            words!(
                applications_cannot_uninstall = "{ $manager } cannot uninstall { $name }: { $why }",
                manager = self.name(),
                name = Name(called.to_owned()),
                why = Words::shown(Words::as_written(refusal::why(self, said))),
                note = "Why an application is not uninstalled. manager: the program that would remove its package (dpkg, rpm, pacman); name: the application's; why: what that program says, in its own words, a line or several."
            )
        } else {
            words!(
                applications_needed = "{ $name } cannot be uninstalled: { $count ->
                    [one] { $packages } needs it
                   *[other] { $packages } need it
                }",
                name = Name(called.to_owned()),
                count = by.len(),
                packages = some_of(&by),
                note = "Why an application is not uninstalled: other packages need its own. name: the application's; packages: those packages' names, as a list; count: how many they are."
            )
        };
        Kept { by, why }
    }

    /// The applications the package `name` brought, as the desktop shows
    /// them: all go with it. `None` where its manager does not say.
    fn brought(self, name: &str) -> Option<Vec<String>> {
        let files = match self {
            Apt => ask("dpkg-query", &["-L", name])?,
            Dnf => ask("rpm", &["-ql", name])?,
            Pacman => ask("pacman", &["-Qlq", name])?,
        };
        let entries: Vec<&Path> = files
            .lines()
            .filter(|file| file.ends_with(".desktop"))
            .map(Path::new)
            .collect();
        if entries.is_empty() {
            return Some(Vec::new());
        }
        let mut names = catalog::names_of(&entries);
        names.sort();
        names.dedup();
        Some(names)
    }

    /// Whether `path`, a package somebody signed, is signed by a key this
    /// computer trusts, by its manager's own word.
    fn trusts(self, path: &Path) -> bool {
        let Some(path) = path.to_str() else {
            return false;
        };
        match self {
            Dnf => ask("rpmkeys", &["--checksig", path])
                .is_some_and(|said| said.ends_with("signatures OK")),
            Apt | Pacman => false,
        }
    }

    /// The package that brought the file at `path`, and the system's
    /// manager, which installed it.
    pub fn owner(path: &Path) -> Option<(Self, String)> {
        let at = path.to_str().filter(|path| path.starts_with('/'))?;
        let manager = Self::of_the_system()?;
        let said = match manager {
            Pacman => ask("pacman", &["-Qqo", at])?,
            Dnf => ask("rpm", &["-qf", "--qf", "%{NAME}\\n", at])?,
            Apt => {
                // `name:amd64: /path`, others that share it before a comma.
                let said = ask("dpkg-query", &["-S", at])?;
                let line = said.lines().find(|line| !line.starts_with("diversion"))?;
                let owners = line.strip_suffix(at)?.trim_end().strip_suffix(':')?;
                owners.to_owned()
            }
        };
        let name = said.lines().next()?.trim();
        is_name(name).then(|| (manager, name.to_owned()))
    }
}

/// An RPM's epoch, 0 where it says none, and the rest of its version.
fn evr(version: &str) -> (&str, &str) {
    version.split_once(':').unwrap_or(("0", version))
}

/// Whether an `os-release` is openSUSE's, or of a system made from it.
fn is_suse(release: &str) -> bool {
    release
        .lines()
        .filter(|line| line.starts_with("ID=") || line.starts_with("ID_LIKE="))
        .any(|line| line.contains("suse"))
}

/// Whether the very package the RPM at `at` is, called `name`, is
/// installed: its version, and what it is built for. Another build of it
/// may be.
fn is_there(at: &str, name: &str) -> bool {
    const WHOLE: &str = "%{NAME} %|EPOCH?{%{EPOCH}:}|%{VERSION}-%{RELEASE} %{ARCH}\\n";
    let its = |asks, of| ask("rpm", &[asks, "--qf", WHOLE, of]);
    its("-qp", at).is_some_and(|file| {
        its("-q", name).is_some_and(|there| there.lines().any(|one| one == file))
    })
}

/// The packages installed that pacman would have to remove for the one at
/// `at`: it leaves them out of what it says it would do.
fn against(at: &str) -> Vec<String> {
    let Some(file) = ask("pacman", &["-Qip", at]) else {
        return Vec::new();
    };
    let there = ask("pacman", &["-Qi"]).unwrap_or_default();
    refusal::conflicts(&file, &there, |a, b| {
        match ask("vercmp", &[a, b]).as_deref() {
            Some("-1") => Ordering::Less,
            Some("1") => Ordering::Greater,
            _ => Ordering::Equal,
        }
    })
}

/// Why a package stays.
struct Kept {
    /// The packages that need it, where that is why.
    by: Vec<String>,
    why: Words,
}

/// The `names` of packages, as a list no longer than is read: the first of
/// them, then how many others there are.
fn some_of(names: &[String]) -> List {
    const FIRST: usize = 8;
    // One other takes as much room as its name.
    let first = if names.len() > FIRST + 1 {
        FIRST
    } else {
        names.len()
    };
    let others = names.len() - first;
    let others = (others > 0).then(|| {
        Arg::from(words!(
            applications_others = "{ $count ->
                [one] { $count } other
               *[other] { $count } others
            }",
            count = others,
            note = "The last of a list of packages' names, which is too long to say whole: how many more there are."
        ))
    });
    List::and(
        names[..first]
            .iter()
            .map(|name| Arg::from(name.as_str()))
            .chain(others),
    )
}

/// The packages apt says it would install: `Inst name [old] (new …)`.
fn simulated(said: &str) -> Vec<String> {
    said.lines()
        .filter_map(|line| line.strip_prefix("Inst ")?.split_whitespace().next())
        .map(|name| name.split(':').next().unwrap_or(name).to_owned())
        .collect()
}

/// The packages dnf says it would install and those it would remove, by
/// the table it shows before it asks; `None` where it shows none. An older
/// version making way for another of the same package is none removed. The
/// helper reads the same table as root, and lets no other go
/// (`crates/package-worker`, `removed`).
fn planned(said: &str) -> Option<(Vec<String>, Vec<String>)> {
    let (mut brings, mut goes) = (Vec::new(), Vec::new());
    let (mut removes, mut of) = (false, "");
    for line in said.lines() {
        if line.starts_with("Transaction Summary") {
            return Some((brings, goes));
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
                goes.push(name.to_owned());
            }
        } else if !line.starts_with("  ") {
            of = first;
            // The table's own head is above the first of its lists.
            if first != "Package" {
                if removes { &mut goes } else { &mut brings }.push(first.to_owned());
            }
        }
    }
    None
}

/// Whether what packages brought is removed from here.
pub fn removes() -> bool {
    Manager::of_the_system().is_some() && helper().is_some()
}

/// What installing packages needs of others, where there is a manager to
/// do it.
pub fn requirements() -> Vec<Requirement> {
    if Manager::of_the_system().is_none() {
        return Vec::new();
    }
    let purpose = || {
        words!(
            applications_requirement_packages = "Installing and uninstalling the system's packages",
            note = "What stops working without Skwir's package helper, or without the program that asks for an administrator's password (pkexec), on the Plugins page."
        )
    };
    vec![
        // The one the system's packages installed, and no other: see
        // `helper`.
        Requirement::new(WORKER, purpose(), || {
            helper().is_some_and(|helper| process::probe(&helper, &[]))
        })
        .helper()
        .installed_by(skwir_platform::packaged::installer(WORKER)),
        Requirement::new("pkexec", purpose(), || tool("pkexec").is_ok()),
    ]
}

/// Whether packages of `format` are installed from here.
pub fn takes(format: Format) -> bool {
    Manager::of(format).is_some() && helper().is_some()
}

/// A package looked at: who installs it here, what it says, what comes and
/// goes with it, and the version installed already.
#[derive(Clone, Debug, PartialEq)]
pub struct Looked {
    pub manager: Manager,
    pub said: Said,
    pub besides: Besides,
    pub had: Option<String>,
}

/// What the package at `path` says, and who installs it here. A worker's.
///
/// # Errors
/// When nothing here installs it, or it is refused.
pub fn look(path: &Path, format: Format, cancel: &CancelToken) -> anyhow::Result<Looked> {
    let manager = Manager::of(format).ok_or_else(|| {
        if is_whole() {
            return words!(
                applications_read_only = "{ $name } cannot be installed from here ({ $format }): this system's own files are changed by its updates alone. An AppImage or a Flatpak of it can be installed",
                name = Name::of(path),
                format = format.words(),
                note = "Why a package dropped on Applications is not installed: the system is an image, or its files are read-only (Fedora Silverblue, SteamOS). name: the file's; format: what it is (Debian package, RPM package)."
            );
        }
        words!(
            applications_other_manager = "{ $name } cannot be installed from here ({ $format }): this system's packages are of another kind, or of a manager Skwir does not work with yet",
            name = Name::of(path),
            format = format.words(),
            note = "Why a package dropped on Applications is not installed. name: the file's; format: what it is (Debian package, RPM package)."
        )
    })?;
    anyhow::ensure!(helper().is_some(), no_helper(path));
    let said = read(manager, path, format, cancel)?;
    let had = manager.installed(&said.name);
    let besides = manager.besides(path, &said.name, cancel)?;
    Ok(Looked {
        manager,
        said,
        besides,
        had,
    })
}

fn no_helper(path: &Path) -> Words {
    words!(
        applications_no_helper = "{ $name } is a package of the system's: to install it from here, Skwir must be installed by your distribution's package too, with its package helper",
        name = Name::of(path),
        note = "Why a package dropped on Applications is not installed: this copy of Skwir (an AppImage, one unpacked in the home folder) is not installed by the system, so no part of it may run as an administrator. name: the file's."
    )
}

/// What the package at `path` says, and whether `manager` trusts who
/// signed it.
fn read(
    manager: Manager,
    path: &Path,
    format: Format,
    cancel: &CancelToken,
) -> anyhow::Result<Said> {
    let mut said = package::read(path, format, cancel)?;
    if said.signed == Signed::ByAStranger && manager.trusts(path) {
        said.signed = Signed::Yes;
    }
    Ok(said)
}

/// What a package manager is asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Asked {
    /// Install the package this file is.
    Install {
        entry: EntryRef,
        read: AsRead,
        /// The file's sum: nothing else is given to the manager.
        sha256: String,
        format: Format,
        said: Box<Said>,
        /// What comes and goes with it.
        besides: Box<Besides>,
        /// The version installed before, if any: undoing would remove
        /// more than was installed.
        had: Option<String>,
        /// Whether that one is a later one.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        older: bool,
    },
    /// Remove the package `name`, of the application `called`.
    Remove {
        name: String,
        called: String,
        /// The applications it brought, that one too: all go. `None` where
        /// that is not known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        brought: Option<Vec<String>>,
    },
}

/// A package installed or removed by its manager, for everyone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Package {
    pub manager: Manager,
    pub asked: Asked,
    /// The app it is done in, as the plugin holds it.
    #[serde(skip)]
    #[schemars(skip)]
    pub app: AppRef,
}

impl op::Kind for Package {
    const KIND: &'static str = "package";
}

impl Package {
    /// The step that installs `subject`, a package `looked` at. A
    /// worker's: asks the manager which of two versions is the later.
    pub fn install(subject: &Subject, entry: EntryRef, looked: &Looked, app: AppRef) -> Self {
        let Looked { manager, said, .. } = looked;
        Package {
            manager: *manager,
            asked: Asked::Install {
                entry,
                read: subject.read,
                sha256: subject.sha256.clone(),
                format: subject.format,
                said: Box::new(said.clone()),
                besides: Box::new(looked.besides.clone()),
                had: looked.had.clone(),
                older: (looked.had.as_ref())
                    .is_some_and(|had| manager.is_older(&said.version, had)),
            },
            app,
        }
    }

    /// The step that removes the package `name`, of the application
    /// `called`. A worker's: asks the manager what else it brought, and
    /// whether it lets it go, now that the packages `gone` are.
    ///
    /// # Errors
    /// When the manager would not remove it: what needs it, or why else.
    pub fn remove(
        manager: Manager,
        name: String,
        called: &str,
        gone: &[&str],
        app: AppRef,
    ) -> anyhow::Result<Self> {
        if let Some(Kept { by, why }) = manager.keeps(&name, called, &CancelToken::new()) {
            let bare = |name: &str| name.split(':').next().unwrap_or(name).to_owned();
            let gone: Vec<String> = gone.iter().map(|one| bare(one)).collect();
            anyhow::ensure!(
                !by.is_empty() && by.iter().all(|one| gone.contains(one)),
                why
            );
        }
        Ok(Package {
            manager,
            asked: Asked::Remove {
                brought: manager.brought(&name),
                name,
                called: called.to_owned(),
            },
            app,
        })
    }

    /// The package's name.
    pub fn name(&self) -> &str {
        match &self.asked {
            Asked::Install { said, .. } => &said.name,
            Asked::Remove { name, .. } => name,
        }
    }

    /// Whether the file at `path` is the package this step says, and does
    /// what it says: its words may be anyone's (`apply_plan`).
    fn as_said(
        &self,
        path: &Path,
        format: Format,
        (said, besides, older): (&Said, &Besides, Option<(&str, bool)>),
        cancel: &CancelToken,
    ) -> anyhow::Result<()> {
        let is = Format::of(path)?;
        anyhow::ensure!(
            is == format && Manager::of(format) == Some(self.manager),
            says_other(path, is.words())
        );
        let now = read(self.manager, path, format, cancel)?;
        anyhow::ensure!(
            now == *said,
            says_other(path, release(&now.name, None, Some(&now.version)))
        );
        // What comes with it is as the system's lists had it then.
        anyhow::ensure!(
            self.manager.besides(path, &said.name, cancel)? == *besides
                && older.is_none_or(|(had, older)| {
                    self.manager.is_older(&said.version, had) == older
                }),
            record::changed_since()
        );
        Ok(())
    }

    fn put_in_place(
        &self,
        (path, read, sha256): (&Path, AsRead, &str),
        (said, removes, had): (&Said, &[String], Option<(&str, bool)>),
        ctx: &StepContext,
    ) -> anyhow::Result<()> {
        let file = skwir_core::fs::file::open_regular(path)?;
        // Before a password is asked for it. What is installed is held to
        // it again, by the helper.
        let sum = digest::of(path, &|_| Ok(ctx.check_cancelled()?))?;
        anyhow::ensure!(sum == sha256, changed(path));
        let private = self
            .app
            .get()
            .is_none_or(|app| app.cache.keeper().is_private(path));
        let size = read.size.to_string();
        let mut words = vec![
            "install",
            self.manager.name(),
            if said.signed == Signed::Yes {
                "trusted"
            } else {
                "untrusted"
            },
            // Of an encrypted drive, nothing on another (ADR-172, 5).
            if private { "memory" } else { "disk" },
            &size,
            sha256,
            &said.name,
            &said.version,
            if had.is_some_and(|(_, older)| older) {
                "older"
            } else {
                "newer"
            },
            // Looked at again there: another manager may work meanwhile.
            had.map_or("-", |(had, _)| had),
        ];
        words.extend(removes.iter().map(String::as_str));
        match as_root(&words, Some(file))? {
            Ended::Done => Ok(()),
            Ended::Changed => Err(changed(path).into()),
            Ended::Since => Err(record::changed_since().into()),
            Ended::Busy => Err(another_at_work().into()),
            Ended::Removes(names) => Err(words!(
                applications_would_remove = "Nothing was installed: { $manager } would also remove { $packages }, which the review did not say",
                manager = self.manager.name(),
                packages = List::and(names),
                note = "Why a package was not installed. manager: the program that installs packages (dnf); packages: the names of others, as a list."
            )
            .into()),
            Ended::NoRoom if private => Err(words!(
                applications_no_memory = "There is not enough memory to install { $name }: it is on an encrypted drive, so no copy of it is made on a disk",
                name = Name::of(path),
                note = "Why a package was not installed. name: the file's."
            )
            .into()),
            Ended::NoRoom => Err(words!(
                applications_no_room = "There is no room on the system's disk to install { $name }",
                name = Name::of(path),
                note = "Why a package was not installed. name: the file's."
            )
            .into()),
            Ended::Said(status, said) => {
                Err(process::ended_said(status, &refusal::why(self.manager, &said)).into())
            }
        }
    }
}

/// Have the helper do it as root: `words` for it, and the file it
/// reads, open.
fn as_root(words: &[&str], file: Option<std::fs::File>) -> anyhow::Result<Ended> {
    let helper = helper().ok_or_else(|| process::not_installed_said(WORKER))?;
    let mut command = process::command(tool("pkexec")?);
    // Without a program of the desktop's that asks for the password, pkexec
    // would ask in the terminal Skwir was started from, where nobody looks.
    command.arg("--disable-internal-agent");
    command.arg(helper).args(words).current_dir("/");
    // Never cut short: a package manager stopped halfway leaves the
    // system half changed; the password's window has a Cancel.
    let ran = process::run_until_end_reading(&mut command, file, &CancelToken::new())?;
    if ran.status.success() {
        return Ok(Ended::Done);
    }
    Ok(match ran.status.code() {
        // `pkexec`'s own: its window was closed, or it did not start the
        // helper.
        Some(126) => return Err(Cancelled.into()),
        Some(127) => return Err(not_started(ran.status, &ran.stderr).into()),
        // The helper's (`crates/package-worker`, `Refused`).
        Some(4) => Ended::Changed,
        Some(5) => Ended::NoRoom,
        Some(9) => Ended::Since,
        Some(10) => Ended::Busy,
        Some(8) => Ended::Removes(ran.stderr.lines().map(str::to_owned).collect()),
        _ => Ended::Said(ran.status, ran.stderr),
    })
}

/// Why `pkexec` did not start the helper, which ended with `status` (127)
/// whatever the reason: its own words, in English in every language, are
/// all that tells one from another. Nobody to ask for the password is one;
/// a wrong password, a user who may not, and Cancel in Plasma's window are
/// the same to it.
fn not_started(status: std::process::ExitStatus, said: &str) -> Words {
    if said.contains("authentication agent") {
        return words!(
            applications_no_agent = "Nothing was changed: no program is running that asks for an administrator's password. Most desktops start one with the session; on Hyprland, Sway and others like them, install a polkit agent (hyprpolkitagent, lxqt-policykit…) and have it started there",
            note = "Why a package was neither installed nor removed. hyprpolkitagent and lxqt-policykit are packages' names; polkit is the system's own part that asks who may do what."
        );
    }
    if said.contains("Not authorized") || said.is_empty() {
        return words!(
            applications_not_allowed = "Nothing was changed: no administrator's password was given, or not the right one, or this user may not do it",
            note = "Why a package was neither installed nor removed: the system does not say which of them it is."
        );
    }
    process::ended_said(status, said)
}

/// Why the helper did not start the package manager: another is at work,
/// and was for as long as the helper waits.
fn another_at_work() -> Words {
    words!(
        applications_another_at_work = "Nothing was changed: another program has been installing or removing packages for more than a minute. Try again once it is done",
        note = "Why a package was neither installed nor removed."
    )
}

/// How the helper ended, where it did not say why itself.
enum Ended {
    Done,
    Changed,
    NoRoom,
    /// Another version is installed than the review said.
    Since,
    /// Another package manager is at work.
    Busy,
    /// It would have removed these too.
    Removes(Vec<String>),
    /// With this status, the manager having said this.
    Said(std::process::ExitStatus, String),
}

/// The applications a package adds, each as the desktop will show it.
fn added(adds: &[Adds]) -> Option<Words> {
    let names: Vec<String> = adds
        .iter()
        .map(|one| match &one.shown {
            Some(shown) => format!("{shown} ({})", one.name),
            None => one.name.clone(),
        })
        .collect();
    (!names.is_empty()).then(|| {
        words!(
            applications_note_adds = "In your applications it will be called: { $names }.",
            names = Name(names.join(", ")),
            note = "Under a step of a plan that installs a package. names: the applications it adds, as the user will see them, each with its own name in brackets where that is another, a comma between them."
        )
    })
}

/// The applications the package `name` `brought` beside the one `called`,
/// which go with it.
fn goes_too(name: &str, called: &str, brought: Option<&[String]>) -> Option<Words> {
    let Some(brought) = brought else {
        return Some(words!(
            applications_note_brought_unknown = "All that the package { $package } brought goes with it, other applications too if it has any.",
            package = name,
            note = "Under a step of a plan that uninstalls a package, where its manager did not say what it holds. package: the package's name."
        ));
    };
    let others: Vec<Name> = (brought.iter())
        .filter(|one| *one != called)
        .map(|one| Name(one.clone()))
        .collect();
    (!others.is_empty()).then(|| {
        words!(
            applications_note_brought = "The package { $package } also brought { $names }, uninstalled with it.",
            package = name,
            names = List::and(others),
            note = "Under a step of a plan that uninstalls a package which holds several applications. package: the package's name; names: the other applications', as a list."
        )
    })
}

/// What is installed or updated with the package.
fn brings(manager: Manager, besides: &Besides) -> Option<Words> {
    match &besides.brings {
        Some(names) if names.is_empty() => None,
        Some(names) => Some(words!(
            applications_note_brings = "{ $manager } also downloads and installs, or updates, { $packages }. Undo leaves them.",
            manager = manager.name(),
            packages = List::and(names.iter().map(String::as_str)),
            note = "Under a step of a plan that installs a package: what it needs comes with it. manager: the program that installs it (apt, pacman); packages: the names of the others, as a list."
        )),
        None => Some(words!(
            applications_note_brings_unknown = "{ $manager } may also download and install, or update, what it needs. It did not say what, nor whether it can be installed: if not, nothing is changed. Undo leaves what came with it.",
            manager = manager.name(),
            note = "Under a step of a plan that installs a package: dnf before its version 5 tells it to an administrator alone. manager: the program that installs it (dnf)."
        )),
    }
}

/// What is known of who made the package.
fn signature(signed: Signed) -> Words {
    match signed {
        Signed::No => words!(
            applications_note_unsigned = "This package is not signed: nothing here can tell who made it, nor whether it was changed since. Go on only if you trust where you got it.",
            note = "Under a step of a plan that installs a package of the system's."
        ),
        Signed::ByAStranger => words!(
            applications_note_stranger = "This package is signed by somebody this computer does not know: nothing here can tell who made it. Go on only if you trust where you got it.",
            note = "Under a step of a plan that installs a package of the system's."
        ),
        Signed::Yes => words!(
            applications_note_signed = "This package is signed by a maker this computer trusts.",
            note = "Under a step of a plan that installs a package of the system's."
        ),
    }
}

impl op::Effect for Package {
    fn describe(&self) -> Change {
        let by = self.manager.name();
        let (path, words) = match &self.asked {
            Asked::Install { entry, said, .. } => {
                let what = release(&said.name, None, Some(&said.version));
                (
                    entry.path.clone(),
                    Tenses {
                        will: words!(
                            applications_package_install_from = "install { $application } from { $file } for everyone, with { $manager }",
                            application = what.clone(),
                            file = Name::of(&entry.path),
                            manager = by,
                            note = "A step of a plan, in its review. application: the package's name and version; file: the file it is installed from; manager: the program that installs it (apt, pacman). Begins in lower case."
                        ),
                        did: words!(
                            applications_package_installed = "installed { $application }",
                            application = what.clone(),
                            note = "What a step did, a package manager having done it. Begins in lower case."
                        ),
                        already: Some(words!(
                            applications_package_there = "{ $application } was installed already",
                            application = what,
                            note = "Said when a package to install is installed already, of the same version."
                        )),
                    },
                )
            }
            Asked::Remove { name, called, .. } => (
                PathBuf::from(name),
                Tenses {
                    will: words!(
                        applications_package_uninstall = "uninstall { $name } (package { $package }) for everyone, with { $manager }",
                        name = Name(called.clone()),
                        package = name.clone(),
                        manager = by,
                        note = "A step of a plan, in its review. name: the application's; package: the name its manager knows it by; manager: the program that removes it (apt, pacman). Begins in lower case."
                    ),
                    did: words!(
                        applications_package_uninstalled = "uninstalled { $name }",
                        name = Name(called.clone()),
                        note = "What a step did, a package manager having done it. Begins in lower case."
                    ),
                    already: Some(words!(
                        applications_package_not_there = "{ $name } was uninstalled already",
                        name = Name(called.clone()),
                        note = "Said when a package to uninstall is not installed any more."
                    )),
                },
            ),
        };
        Change::Metadata {
            path,
            field: FIELD.to_owned(),
            words: Some(words),
        }
    }

    fn notes(&self) -> Vec<Words> {
        let (said, besides, had, older) = match &self.asked {
            Asked::Install {
                said,
                besides,
                had,
                older,
                ..
            } => (said, besides, had, older),
            Asked::Remove {
                name,
                called,
                brought,
            } => {
                let mut out: Vec<Words> = goes_too(name, called, brought.as_deref())
                    .into_iter()
                    .collect();
                out.push(words!(
                    applications_note_package_remove =
                        "The system asks for an administrator's password. Undo does not bring it back.",
                    note = "Under a step of a plan that uninstalls a package of the system's."
                ));
                return out;
            }
        };
        let mut out = Vec::new();
        if let Some(had) = had.as_ref().filter(|_| *older) {
            out.push(words!(
                applications_note_package_older = "It is older than { $before }, which is installed and which it takes the place of. Undo does not bring that back.",
                before = release(&said.name, None, Some(had)),
                note = "Under a step of a plan that installs a package over a later version of it. before: that one's name and version."
            ));
        } else if had.as_ref() == Some(&said.version) {
            out.push(words!(
                applications_note_package_again = "This version is installed already: it is installed again, from this file. Undo does not bring the files that are there back.",
                note = "Under a step of a plan that installs a package over the same version of it, whose files may be others."
            ));
        } else if let Some(had) = had {
            out.push(words!(
                applications_note_package_update = "It takes the place of { $before }, and Undo does not bring that back.",
                before = release(&said.name, None, Some(had)),
                note = "Under a step of a plan that installs a package over the one installed. before: that one's name and version."
            ));
        }
        if !besides.removes.is_empty() {
            out.push(words!(
                applications_note_removes = "{ $manager } removes { $packages } for it, and Undo does not bring that back.",
                manager = self.manager.name(),
                packages = List::and(besides.removes.iter().map(String::as_str)),
                note = "Under a step of a plan that installs a package which takes the place of others. manager: the program that installs it (dnf); packages: the names of those removed, as a list."
            ));
        }
        out.extend(arch_note(&said.name, said.arch));
        out.push(signature(said.signed));
        out.extend(brings(self.manager, besides));
        out.push(words!(
            applications_note_package = "The system asks for an administrator's password. A package's own scripts run as an administrator.",
            note = "Under a step of a plan that installs a package of the system's."
        ));
        out.extend(added(&said.adds));
        out.extend(claims(&said.opens));
        if said.unread {
            out.push(words!(
                applications_note_unread = "It also adds applications that could not be read: what they are called, and what they open, is not known.",
                note = "Under a step of a plan that installs a package: some of its menu entries are links, too large, damaged or too many to look at."
            ));
        }
        out
    }

    fn check(&self, ctx: &StepContext) -> StepStatus {
        if !is_name(self.name()) {
            return conflict(words!(
                applications_not_a_package = "{ $name } is no package's name",
                name = Name(self.name().to_owned()),
                note = "Why a package is neither installed nor removed. name: what was given as its name."
            ));
        }
        let now = self.manager.installed(self.name());
        match &self.asked {
            Asked::Install {
                entry,
                read,
                format,
                said,
                besides,
                had,
                older,
                ..
            } => {
                if now != *had {
                    return if now.as_deref() == Some(&said.version) {
                        StepStatus::AlreadyDone
                    } else {
                        conflict(record::changed_since())
                    };
                }
                let ready = still(entry, *read).and_then(|path| {
                    let older = had.as_deref().map(|had| (had, *older));
                    self.as_said(&path, *format, (said, besides, older), ctx.cancel_token())
                });
                match ready {
                    Ok(()) => StepStatus::Pending {
                        reversible: op::Effect::undoable(self),
                    },
                    Err(error) => conflict(Words::of_error(error)),
                }
            }
            Asked::Remove { .. } if now.is_none() => StepStatus::AlreadyDone,
            // What goes with it is what the review said. What needs it is
            // asked last: another step may remove that first.
            Asked::Remove {
                name,
                brought: Some(brought),
                ..
            } if self.manager.brought(name).as_ref() != Some(brought) => {
                conflict(record::changed_since())
            }
            Asked::Remove { .. } => StepStatus::Pending { reversible: false },
        }
    }

    fn undoable(&self) -> bool {
        matches!(&self.asked, Asked::Install { had: None, besides, .. } if besides.removes.is_empty())
    }

    fn work(&self, _: &StepContext, _: Option<u64>) -> u64 {
        match &self.asked {
            Asked::Install { read, .. } => read.size,
            Asked::Remove { .. } => 0,
        }
    }

    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        anyhow::ensure!(is_name(self.name()), "not a package's name");
        ctx.check_cancelled()?;
        match &self.asked {
            Asked::Install {
                entry,
                read,
                sha256,
                format,
                said,
                besides,
                had,
                older,
            } => {
                let path = still(entry, *read)?;
                let was = had.as_deref().map(|had| (had, *older));
                self.as_said(&path, *format, (said, besides, was), ctx.cancel_token())?;
                let what = (&**said, besides.removes.as_slice(), was);
                self.put_in_place((&path, *read, sha256), what, ctx)?;
                ctx.advance(read.size);
                Ok(op::Effect::undoable(self).then(|| {
                    Box::new(Package {
                        asked: Asked::Remove {
                            name: said.name.clone(),
                            called: said.name.clone(),
                            brought: None,
                        },
                        ..self.clone()
                    }) as Box<dyn Operation>
                }))
            }
            Asked::Remove { name, called, .. } => {
                if let Some(kept) = self.manager.keeps(name, called, ctx.cancel_token()) {
                    return Err(kept.why.into());
                }
                match as_root(&["remove", self.manager.name(), name], None)? {
                    Ended::Done => {}
                    Ended::Said(_, said) if !said.is_empty() => {
                        return Err(self.manager.kept(called, &said).why.into());
                    }
                    Ended::Said(status, said) => {
                        return Err(process::ended_said(status, &said).into());
                    }
                    Ended::Busy => return Err(another_at_work().into()),
                    Ended::Changed | Ended::NoRoom | Ended::Since | Ended::Removes(_) => {
                        anyhow::bail!("the helper is another's")
                    }
                }
                // It is gone, whatever becomes of what was noted of it.
                if let Err(why) = forget(name) {
                    tracing::warn!("{name} stays on the record: {why:#}");
                }
                Ok(None)
            }
        }
    }
}

/// Take the package `name`, which its manager removed, off the records
/// that say it was installed. One with anything else recorded that is
/// still there stays.
fn forget(name: &str) -> anyhow::Result<()> {
    // `dpkg` may name what it is built for too (`garden:amd64`).
    let name = name.split(':').next().unwrap_or(name);
    for (_, home, apps) in record::all() {
        for app in apps {
            let its = app.rest.get("package").and_then(toml::Value::as_str) == Some(name)
                && !app.is_files();
            if its && app.recorded().all(|path| path.symlink_metadata().is_err()) {
                home.put(&app.id, Some(&app), None)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::stand_in;

    /// `PATH` with nothing but `dir`: no program of this computer's runs.
    fn only(dir: &Path) {
        // nextest runs each test in a process of its own.
        // SAFETY: no other thread of this test process reads the environment.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("PATH", dir);
        }
    }

    /// What runs as root is the system's own program, whatever folder leads
    /// `PATH`, and a link in the system's folder to one that is not is none.
    #[test]
    fn a_program_others_may_write_is_never_run_as_root() {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        // Its folder's own folders are root's: all of them are looked at.
        assert_eq!(trusted_in(&[Path::new("/tmp")], "x", 0), None);
        let env = trusted_in(&[Path::new("/usr/bin")], "env", 0);
        // NixOS has a link there into its store, which a group may write.
        let has_one = !Path::new("/etc/NIXOS").exists();
        assert_eq!(env.is_some_and(|path| path.starts_with("/usr")), has_one);
        let dir = tempfile::tempdir().unwrap();
        let worker = stand_in(dir.path(), WORKER, "");
        std::fs::set_permissions(&worker, std::fs::Permissions::from_mode(0o755)).unwrap();
        let user = worker.metadata().unwrap().uid();
        assert_eq!(trusted_in(&[dir.path()], WORKER, user), None, "below /tmp");
        assert_eq!(trusted_in(&[dir.path()], WORKER, 0), None, "not root's");
        for folder in PROGRAMS.iter().chain(&HELPERS) {
            assert!(!folder.contains("home") && !folder.contains("local"));
        }
    }

    #[test]
    fn a_manager_says_what_is_installed_and_whose_a_file_is() {
        let dir = tempfile::tempdir().unwrap();
        only(dir.path());
        stand_in(dir.path(), "apt-get", "");
        assert_eq!(Manager::of(Format::Deb), None, "it installed no system");
        assert!(!removes());
        stand_in(
            dir.path(),
            "dpkg-query",
            "case \"$1 $3 $2\" in\n\
             '-W gone '*) echo 'config-files 1.0' ;;\n\
             '-W garden '*) echo 'installed 3.1-1' ;;\n\
             '-S '*shared*) echo \"a, b: $2\" ;;\n\
             '-S '*) echo \"diversion by dash from: $2\"; echo \"garden:amd64: $2\" ;;\nesac",
        );
        assert_eq!(Apt.installed("garden").as_deref(), Some("3.1-1"));
        assert_eq!(Apt.installed("gone"), None, "its settings alone stay");
        assert_eq!(Apt.installed("--purge"), None);
        assert_eq!(
            Manager::owner(Path::new("/usr/share/applications/a.desktop")),
            Some((Apt, "garden:amd64".to_owned()))
        );
        assert_eq!(
            Manager::owner(Path::new("/usr/shared")),
            None,
            "two have it"
        );
        assert_eq!(Manager::owner(Path::new("-a")), None);
    }

    /// Another distribution's manager, installed beside the system's own,
    /// is never the one.
    #[test]
    fn only_the_manager_that_has_the_system_is_asked() {
        let dir = tempfile::tempdir().unwrap();
        only(dir.path());
        for program in ["apt-get", "dnf", "dpkg-query"] {
            stand_in(dir.path(), program, "exit 1");
        }
        stand_in(dir.path(), "rpm", "exit 1");
        stand_in(
            dir.path(),
            "pacman",
            "[ \"$2\" = /etc/os-release ] && echo filesystem",
        );
        assert_eq!(Manager::of_the_system(), Some(Pacman));
        assert_eq!(Manager::of(Format::Deb), None);
        assert_eq!(Manager::of(Format::Rpm), None);
        assert_eq!(Manager::of(Format::Apk), None);
        assert!(is_suse("NAME=x\nID=\"opensuse-leap\"\n"));
        assert!(!is_suse("NAME=suse\nID=fedora\n"));
    }

    /// What each says it would do, as it prints it.
    #[test]
    fn what_comes_and_goes_with_a_package_is_read() {
        assert_eq!(
            simulated(
                "NOTE: This is only a simulation!\nInst tree (2.2.1-1 Debian:13.8/stable [amd64])\n\
                 Inst libc6:i386 [2.41-1] (2.41-2 x [i386])\nInst proof (3.0 local-deb [all])\nConf tree (2.2.1-1)\n"
            ),
            ["tree", "libc6", "proof"]
        );
        let names = |said| planned(said).map(|(brings, goes)| (brings.join(" "), goes.join(" ")));
        let five = "Package               Arch   Version        Repository        Size\n\
            Installing:\n proof                noarch 0:2.0-1        @commandline   0.0   B\n\
            \x20  replacing oldthing noarch 0:1.0-1        @commandline   0.0   B\n\
            Upgrading:\n tree  x86_64 0:2.3.1-2.fc45 fedora       120.9 KiB\n\
            \x20  replacing tree  x86_64 0:2.3.0-2.fc45 fedora       120.9 KiB\n\
            Removing dependent packages:\n weeds noarch 0:1-1 fedora 1 B\n\n\
            Transaction Summary:\n Replacing:          1 package\n";
        assert_eq!(
            names(five),
            Some(("proof tree".to_owned(), "oldthing weeds".to_owned()))
        );
        let four = "Dependencies resolved.\n=====\n Package  Architecture  Version\n=====\n\
            Installing:\n proof         noarch         2.0-1          @commandline    5.9 k\n\
            \x20    replacing  python3.12.noarch 1.0-1\n\n\
            Transaction Summary\n=====\nInstall  2 Packages\n";
        assert_eq!(
            names(four),
            Some(("proof".to_owned(), "python3.12".to_owned()))
        );
        assert_eq!(names("Failed to resolve the transaction\n"), None);
    }

    /// Where dnf says nothing to a user, what the package itself takes the
    /// place of is said all the same.
    #[test]
    fn a_silent_dnf_leaves_what_the_package_says() {
        let dir = tempfile::tempdir().unwrap();
        only(dir.path());
        stand_in(dir.path(), "dnf", "echo no >&2; exit 1");
        stand_in(
            dir.path(),
            "rpm",
            "case \"$*\" in '-qp --obsoletes '*) echo 'oldthing < 2.0'; echo never; echo proof ;;\n\
             '-q oldthing') echo oldthing-1 ;; *) exit 1 ;; esac",
        );
        let besides = Dnf
            .besides(Path::new("/x/p.rpm"), "proof", &CancelToken::new())
            .unwrap();
        assert_eq!(besides.brings, None);
        assert_eq!(besides.removes, ["oldthing"]);
    }

    /// Asked to install the version that is there, dnf would change nothing
    /// and say that all went well.
    #[test]
    fn dnf_is_asked_to_install_again_what_is_there() {
        let dir = tempfile::tempdir().unwrap();
        only(dir.path());
        let asked = dir.path().join("asked");
        stand_in(
            dir.path(),
            "dnf",
            &format!("echo $1 > {}; exit 1", asked.display()),
        );
        for (there, verb) in [
            ("proof 2.0-1 noarch", "reinstall"),
            ("proof 2.0-1 i686\nproof 2.0-1 noarch", "reinstall"),
            ("proof 1.0-1 noarch", "install"),
            ("proof 2.0-1 i686", "install"),
        ] {
            stand_in(
                dir.path(),
                "rpm",
                &format!("case $1 in -qp) echo 'proof 2.0-1 noarch' ;; -q) echo '{there}' ;; esac"),
            );
            Dnf.besides(Path::new("/x/p.rpm"), "proof", &CancelToken::new())
                .unwrap();
            let told = std::fs::read_to_string(&asked).unwrap();
            assert_eq!(told.trim(), verb, "{there}");
        }
    }

    /// As dpkg 1.22 and 1.23 print it, asked by a user.
    #[test]
    fn what_needs_a_package_is_read_past_dpkg_s_log() {
        let dir = tempfile::tempdir().unwrap();
        only(dir.path());
        let keeps = |could, rest| {
            let log = format!("dpkg: {could} open log '/var/log/dpkg.log': Permission denied");
            let script = format!("printf '%s\\n' \"{log}\" '{rest}' >&2; exit 1");
            stand_in(dir.path(), "dpkg", &script);
            Apt.keeps("garden", "Garden", &CancelToken::new())
        };
        for could in ["could not", "cannot"] {
            let needed = "dpkg: dependency problems prevent removal of garden:\n \
                kite depends on garden.\n seeds:amd64 depends on garden (>= 2).\n";
            let kept = keeps(could, needed).unwrap();
            assert_eq!(kept.by, ["kite", "seeds"]);
            assert_eq!(
                kept.why.english(),
                "“Garden” cannot be uninstalled: kite and seeds need it"
            );
            let essential = "dpkg: error processing package garden (--remove):\n \
                this is an essential package; it should not be removed";
            let why = keeps(could, essential).unwrap().why.english();
            assert!(why.contains("an essential package"), "{why}");
            assert!(!why.contains("log"), "{why}");
            // A question only root is answered stops nothing.
            assert!(keeps(could, "dpkg: error: status: Permission denied").is_none());
        }
    }

    /// What `pkexec` says where it starts nothing, as polkit 126 writes it:
    /// its status is the same for all.
    #[test]
    fn nobody_to_ask_for_a_password_is_told_from_a_wrong_one() {
        use std::os::unix::process::ExitStatusExt as _;
        let status = std::process::ExitStatus::from_raw(127 << 8);
        let why = |said| not_started(status, said).english();
        for nobody in [
            "Error executing command as another user: No authentication agent found.",
            "Error creating textual authentication agent: Error opening current controlling \
             terminal for the process (`/dev/tty'): No such device or address",
        ] {
            assert!(why(nobody).contains("install a polkit agent"), "{nobody}");
        }
        let wrong = "Error executing command as another user: Not authorized\n\n\
            This incident has been reported.";
        // Cancel in Plasma's window, too.
        assert!(why(wrong).contains("no administrator's password was given, or not the right one"));
        assert!(why("").contains("no administrator's password"));
        let other = why("Error getting authority: Could not connect: No such file or directory");
        assert!(other.contains("Error getting authority"), "{other}");
    }

    #[test]
    fn a_long_list_of_packages_is_cut_short() {
        let said = |many: usize| {
            let all: Vec<String> = (0..many).map(|n| format!("p{n}")).collect();
            words!(
                test_applications_some = "{ $packages }",
                packages = some_of(&all)
            )
            .english()
        };
        assert_eq!(said(2), "p0 and p1");
        assert!(said(9).ends_with("p7, and p8"), "{}", said(9));
        assert!(said(10).ends_with("p7, and 2 others"), "{}", said(10));
    }

    /// Signed by somebody unknown is told from signed by somebody known.
    #[test]
    fn a_manager_s_own_word_is_what_is_trusted() {
        let dir = tempfile::tempdir().unwrap();
        only(dir.path());
        stand_in(
            dir.path(),
            "rpmkeys",
            "case $2 in *known*) echo \"$2: digests signatures OK\" ;;\n\
             *plain*) echo \"$2: digests OK\" ;;\n\
             *) echo \"$2: digests SIGNATURES NOT OK\"; exit 1 ;; esac",
        );
        assert!(Dnf.trusts(Path::new("/x/known.rpm")));
        assert!(!Dnf.trusts(Path::new("/x/plain.rpm")));
        assert!(!Dnf.trusts(Path::new("/x/other.rpm")));
        assert!(!Pacman.trusts(Path::new("/x/known.pkg.tar.zst")));
    }
}
