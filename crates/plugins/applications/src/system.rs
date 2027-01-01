//! The system's own packages: which manager is here, what it says of what
//! is installed, and the step that installs or removes one for everyone.
//! Questions are asked as the user. The work is root's: Skwir's package
//! helper does it (`skwir-package-worker`), which `pkexec` starts once the
//! system asked for the password in a window of its own, Skwir never
//! seeing it. The file is handed to the helper open, with the sum, the
//! name and the version reviewed: it is the helper that holds the one to
//! the others, in a folder no user enters (ADR-183).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use skwir_core::CancelToken;
use skwir_core::op::{
    self, Cancelled, Change, EntryRef, Operation, StepContext, StepStatus, Tenses,
};
use skwir_core::plugin::{AppRef, Requirement};
use skwir_core::words;
use skwir_core::words::{List, Name, Words};
use skwir_platform::process;

use crate::format::Format;
use crate::package::{self, Adds, Said, Signed, is_name};
use crate::steps::{FIELD, arch_note, claims, conflict, release, says_other, still};
use crate::subject::{AsRead, Subject, changed};
use crate::{digest, record};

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

/// What `program` answers to `args`, asked as the user, and whether it
/// says yes; `None` where it is missing, or does not end in time.
fn answer(
    program: &str,
    args: &[&str],
    cancel: &CancelToken,
    within: Duration,
) -> Option<(bool, String)> {
    let mut command = process::command(tool(program).ok()?);
    command.args(args).env("LC_ALL", "C").current_dir("/");
    let ran = process::run_to_exit(&mut command, None, cancel, within).ok()?;
    let said = String::from_utf8_lossy(&ran.stdout).trim_end().to_owned();
    Some((ran.status.success(), said))
}

/// Ask `program` something, as the user: what it says, `None` where it is
/// missing or says no.
fn ask(program: &str, args: &[&str]) -> Option<String> {
    answer(program, args, &CancelToken::new(), ANSWERS_WITHIN)
        .filter(|(yes, _)| *yes)
        .map(|(_, said)| said.trim().to_owned())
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
        if let Some(known) = KNOWN.get() {
            return Some(*known);
        }
        // None is asked again: one may have been busy.
        Self::find().inspect(|found| {
            let _ = KNOWN.set(*found);
        })
    }

    fn find() -> Option<Self> {
        if Path::new(IMAGE).exists() {
            return None;
        }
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
            .is_some_and(|(yes, _)| yes),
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
    fn besides(self, path: &Path, name: &str, cancel: &CancelToken) -> Besides {
        let Some(at) = path.to_str() else {
            return Besides::default();
        };
        let plans = |program, args: &[&str]| answer(program, args, cancel, PLANS_WITHIN);
        let brought = |names: Vec<String>| {
            let mut names: Vec<String> = names.into_iter().filter(|one| one != name).collect();
            names.sort();
            names.dedup();
            Some(names)
        };
        match self {
            Apt => {
                let said = plans(
                    "apt-get",
                    &["-s", "install", "--no-remove", "--allow-downgrades", at],
                );
                Besides {
                    brings: (said.filter(|(yes, _)| *yes))
                        .and_then(|(_, said)| brought(simulated(&said))),
                    // Told to remove none.
                    removes: Vec::new(),
                }
            }
            Pacman => {
                let said = plans("pacman", &["-U", "--print", "--print-format", "%n", at]);
                let names = |said: &str| said.lines().map(|line| line.trim().to_owned()).collect();
                Besides {
                    brings: (said.filter(|(yes, _)| *yes))
                        .and_then(|(_, said)| brought(names(&said))),
                    removes: Vec::new(),
                }
            }
            // It says no whatever it shows, for it was told to, and yes
            // where there is nothing to do.
            Dnf => match plans("dnf", &["install", "--assumeno", at])
                .and_then(|(yes, said)| planned(&said).or_else(|| yes.then(Default::default)))
            {
                Some((brings, removes)) => Besides {
                    brings: brought(brings),
                    removes,
                },
                // Before dnf 5 it says nothing to a user: what the package
                // itself takes the place of is known all the same.
                None => Besides {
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
                },
            },
        }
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
    let besides = manager.besides(path, &said.name, cancel);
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
    Remove { name: String, called: String },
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
    /// `called`.
    pub fn remove(manager: Manager, name: String, called: &str, app: AppRef) -> Self {
        Package {
            manager,
            asked: Asked::Remove {
                name,
                called: called.to_owned(),
            },
            app,
        }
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
            self.manager.besides(path, &said.name, cancel) == *besides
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
        (said, removes, older): (&Said, &[String], bool),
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
            match said.signed {
                Signed::No => "unsigned",
                Signed::ByAStranger => "signed",
                Signed::Yes => "trusted",
            },
            // Of an encrypted drive, nothing on another (ADR-172, 5).
            if private { "memory" } else { "disk" },
            &size,
            sha256,
            &said.name,
            &said.version,
            if older { "older" } else { "newer" },
        ];
        words.extend(removes.iter().map(String::as_str));
        match as_root(&words, Some(file))? {
            Ended::Done => Ok(()),
            Ended::Changed => Err(changed(path).into()),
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
        }
    }
}

/// Have the helper do it as root: `words` for it, and the file it
/// reads, open.
fn as_root(words: &[&str], file: Option<std::fs::File>) -> anyhow::Result<Ended> {
    let helper = helper().ok_or_else(|| process::not_installed_said(WORKER))?;
    let mut command = process::command(tool("pkexec")?);
    command.arg(helper).args(words).current_dir("/");
    // Never cut short: a package manager stopped halfway leaves the
    // system half changed; the password's window has a Cancel.
    let ran = process::run_until_end_reading(&mut command, file, &CancelToken::new())?;
    if ran.status.success() {
        return Ok(Ended::Done);
    }
    Ok(match ran.status.code() {
        // `pkexec`'s own: its window was closed, or the user may not.
        Some(126) => return Err(Cancelled.into()),
        Some(127) => {
            return Err(words!(
                applications_not_allowed = "The system did not allow it",
                note = "Why a package was neither installed nor removed: no administrator's password was given, or this user may not."
            )
            .into());
        }
        // The helper's (`crates/package-worker`, `Refused`).
        Some(4) => Ended::Changed,
        Some(5) => Ended::NoRoom,
        Some(8) => Ended::Removes(ran.stderr.lines().map(str::to_owned).collect()),
        _ => {
            // What went wrong is at its end.
            let lines: Vec<&str> = ran
                .stderr
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect();
            let end = lines[lines.len().saturating_sub(4)..].join("\n");
            return Err(process::ended_said(ran.status, &end).into());
        }
    })
}

/// How the helper ended, where it did not say why itself.
enum Ended {
    Done,
    Changed,
    NoRoom,
    /// It would have removed these too.
    Removes(Vec<String>),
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
            applications_note_brings_unknown = "{ $manager } may also download and install, or update, what it needs: it did not say what. Undo leaves it.",
            manager = manager.name(),
            note = "Under a step of a plan that installs a package. manager: the program that installs it (dnf)."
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
            Asked::Remove { name, called } => (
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
        let Asked::Install {
            said,
            besides,
            had,
            older,
            ..
        } = &self.asked
        else {
            return vec![words!(
                applications_note_package_remove =
                    "The system asks for an administrator's password. Undo does not bring it back.",
                note = "Under a step of a plan that uninstalls a package of the system's."
            )];
        };
        let mut out = Vec::new();
        if let Some(had) = had.as_ref().filter(|_| *older) {
            out.push(words!(
                applications_note_package_older = "It is older than { $before }, which is installed and which it takes the place of. Undo does not bring that back.",
                before = release(&said.name, None, Some(had)),
                note = "Under a step of a plan that installs a package over a later version of it. before: that one's name and version."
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
            Asked::Remove { .. } if now.is_some() => StepStatus::Pending { reversible: false },
            Asked::Remove { .. } => StepStatus::AlreadyDone,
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
                let what = (&**said, besides.removes.as_slice(), *older);
                self.put_in_place((&path, *read, sha256), what, ctx)?;
                ctx.advance(read.size);
                Ok(op::Effect::undoable(self).then(|| {
                    Box::new(Package {
                        asked: Asked::Remove {
                            name: said.name.clone(),
                            called: said.name.clone(),
                        },
                        ..self.clone()
                    }) as Box<dyn Operation>
                }))
            }
            Asked::Remove { name, .. } => {
                match as_root(&["remove", self.manager.name(), name], None)? {
                    Ended::Done => {}
                    Ended::Changed | Ended::NoRoom | Ended::Removes(_) => {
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
        let sh = trusted_in(&[Path::new("/usr/bin")], "env", 0);
        assert!(sh.is_some_and(|path| path.starts_with("/usr") || path.starts_with("/nix")));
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
        let besides = Dnf.besides(Path::new("/x/p.rpm"), "proof", &CancelToken::new());
        assert_eq!(besides.brings, None);
        assert_eq!(besides.removes, ["oldthing"]);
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
