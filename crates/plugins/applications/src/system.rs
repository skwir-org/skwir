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
use skwir_core::words::{Name, Words};
use skwir_platform::process;

use crate::format::Format;
use crate::package::{self, Adds, Said, Signed, is_name};
use crate::steps::{FIELD, arch_note, claims, conflict, release, says_other, still};
use crate::subject::{AsRead, Subject, changed};
use crate::{digest, record};

/// How long a question to a package manager may take.
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);

/// The helper that runs as root.
pub const WORKER: &str = "skwir-package-worker";

/// The managers packages are installed and removed with here: each was
/// tried in a system of its own (`tools/test/packages`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Manager {
    Apt,
    Dnf,
    Zypper,
    Pacman,
    Apk,
}

use Manager::{Apk, Apt, Dnf, Pacman, Zypper};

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

/// Ask `program` something, as the user: what it says, `None` where it is
/// missing or says no.
fn ask(program: &str, args: &[&str]) -> Option<String> {
    let mut command = process::command(tool(program).ok()?);
    command.args(args).env("LC_ALL", "C");
    let ran = process::run_to_exit(&mut command, None, &CancelToken::new(), ANSWERS_WITHIN).ok()?;
    ran.status
        .success()
        .then(|| String::from_utf8_lossy(&ran.stdout).trim().to_owned())
        .filter(|said| !said.is_empty())
}

impl Manager {
    /// Its name, and the one the helper knows it by.
    pub fn name(self) -> &'static str {
        match self {
            Apt => "apt",
            Dnf => "dnf",
            Zypper => "zypper",
            Pacman => "pacman",
            Apk => "apk",
        }
    }

    /// The one that installs files of `format` here, if it is there.
    pub fn of(format: Format) -> Option<Self> {
        let candidates: &[Manager] = match format {
            Format::Deb => &[Apt],
            Format::Rpm => &[Dnf, Zypper],
            Format::Pacman => &[Pacman],
            Format::Apk => &[Apk],
            _ => &[],
        };
        candidates.iter().copied().find(|one| one.is_here())
    }

    fn is_here(self) -> bool {
        let program = if self == Apt { "apt-get" } else { self.name() };
        tool(program).is_ok()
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
            Dnf | Zypper => {
                let said = ask("rpm", &["-q", "--qf", "%{VERSION}-%{RELEASE}\\n", name])?;
                last(&said)
            }
            Pacman => last(&ask("pacman", &["-Q", name])?),
            // Its own record: no word of `apk`'s says one version alone in
            // each of its releases.
            Apk => apk_installed(&ask("cat", &["/lib/apk/db/installed"])?, name),
        }
    }

    /// Whether `path`, a package somebody signed, is signed by a key this
    /// computer trusts, by its manager's own word.
    fn trusts(self, path: &Path) -> bool {
        let Some(path) = path.to_str() else {
            return false;
        };
        match self {
            Dnf | Zypper => ask("rpmkeys", &["--checksig", path])
                .is_some_and(|said| said.ends_with("signatures OK")),
            Apk => ask("apk", &["verify", path]).is_some(),
            Apt | Pacman => false,
        }
    }

    /// Who installed the file at `path`, and the package's name.
    pub fn owner(path: &Path) -> Option<(Self, String)> {
        let at = path.to_str().filter(|path| path.starts_with('/'))?;
        let has = |program| tool(program).is_ok();
        let named = |manager: Manager, name: &str| {
            let name = name.trim();
            is_name(name).then(|| (manager, name.to_owned()))
        };
        if has("pacman")
            && let Some(said) = ask("pacman", &["-Qqo", at])
        {
            return named(Pacman, said.lines().next()?);
        }
        if has("dpkg-query")
            && let Some(said) = ask("dpkg-query", &["-S", at])
        {
            // `name:amd64: /path`, others that share it before a comma.
            let line = said.lines().find(|line| !line.starts_with("diversion"))?;
            let owners = line.strip_suffix(at)?.trim_end().strip_suffix(':')?;
            return named(Apt, owners);
        }
        if let Some(manager) = [Dnf, Zypper].into_iter().find(|one| has(one.name()))
            && let Some(said) = ask("rpm", &["-qf", "--qf", "%{NAME}\\n", at])
        {
            return named(manager, said.lines().next()?);
        }
        if has("apk")
            && let Some(said) = ask("apk", &["info", "-qW", at])
        {
            return named(Apk, strip_version(said.lines().next()?));
        }
        None
    }
}

/// The version of `name` that Alpine's record of what is installed says:
/// blocks of lines, `P:` a name and `V:` its version.
fn apk_installed(record: &str, name: &str) -> Option<String> {
    let block = record.split("\n\n").find(|block| {
        block
            .lines()
            .any(|line| line.strip_prefix("P:") == Some(name))
    })?;
    let version = block.lines().find_map(|line| line.strip_prefix("V:"))?;
    Some(version.to_owned())
}

/// Alpine's `name-1.2.3-r0` less its version.
fn strip_version(name: &str) -> &str {
    let mut parts = name.rsplitn(3, '-');
    let (release, version, rest) = (parts.next(), parts.next(), parts.next());
    match (release, version, rest) {
        (Some(release), Some(version), Some(rest))
            if release.starts_with('r') && version.starts_with(|c: char| c.is_ascii_digit()) =>
        {
            rest
        }
        _ => name,
    }
}

const ALL: [Manager; 5] = [Apt, Dnf, Zypper, Pacman, Apk];

/// Whether a manager known here is on this system.
fn has_manager() -> bool {
    ALL.iter().any(|manager| manager.is_here())
}

/// Whether what packages brought is removed from here.
pub fn removes() -> bool {
    has_manager() && helper().is_some()
}

/// What installing packages needs of others, where there is a manager to
/// do it.
pub fn requirements() -> Vec<Requirement> {
    if !has_manager() {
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

/// What the package at `path` says, and who installs it here. A worker's.
///
/// # Errors
/// When nothing here installs it, or it is refused.
pub fn look(
    path: &Path,
    format: Format,
    cancel: &CancelToken,
) -> anyhow::Result<(Manager, Said, Option<String>)> {
    let manager = Manager::of(format).ok_or_else(|| {
        words!(
            applications_no_manager = "Nothing on this computer installs { $name }: { $format }",
            name = Name::of(path),
            format = format.words(),
            note = "Why a package is not installed: this system installs packages of another kind. name: the file's; format: what it is (Debian package, RPM package)."
        )
    })?;
    anyhow::ensure!(helper().is_some(), no_helper(path));
    let said = read(manager, path, format, cancel)?;
    anyhow::ensure!(
        said.signed != Signed::ByAStranger || !matches!(manager, Zypper | Apk),
        words!(
            applications_untrusted = "{ $name } is signed by somebody this computer does not know, and { $manager } installs no such package",
            name = Name::of(path),
            manager = manager.name(),
            note = "Why a package dropped on Applications is not installed. name: the file's; manager: the program that installs packages (zypper, apk)."
        )
    );
    let had = manager.installed(&said.name);
    Ok((manager, said, had))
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
        /// The version installed before, if any: undoing would remove
        /// more than was installed.
        had: Option<String>,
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
    /// The step that installs `subject`, a package of `manager`'s that
    /// says `said`, over the version `had`.
    pub fn install(
        subject: &Subject,
        entry: EntryRef,
        (manager, said, had): (Manager, &Said, Option<&String>),
        app: AppRef,
    ) -> Self {
        Package {
            manager,
            asked: Asked::Install {
                entry,
                read: subject.read,
                sha256: subject.sha256.clone(),
                format: subject.format,
                said: Box::new(said.clone()),
                had: had.cloned(),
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

    /// Whether the file at `path` is the package this step says: its words
    /// may be anyone's (`apply_plan`).
    fn as_said(
        &self,
        path: &Path,
        format: Format,
        said: &Said,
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
        Ok(())
    }

    fn put_in_place(
        &self,
        (path, read, sha256): (&Path, AsRead, &str),
        said: &Said,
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
        let ended = as_root(
            &[
                "install",
                self.manager.name(),
                match said.signed {
                    Signed::No => "unsigned",
                    Signed::ByAStranger => "signed",
                    Signed::Yes => "trusted",
                },
                // Of an encrypted drive, nothing on another (ADR-172, 5).
                if private { "memory" } else { "disk" },
                &read.size.to_string(),
                sha256,
                &said.name,
                &said.version,
            ],
            Some(file),
        )?;
        match ended {
            Ended::Done => Ok(()),
            Ended::Changed => Err(changed(path).into()),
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
        let Asked::Install { said, had, .. } = &self.asked else {
            return vec![words!(
                applications_note_package_remove =
                    "The system asks for an administrator's password. Undo does not bring it back.",
                note = "Under a step of a plan that uninstalls a package of the system's."
            )];
        };
        let mut out = Vec::new();
        if let Some(had) = had {
            out.push(words!(
                applications_note_package_update = "It takes the place of { $before }, and Undo does not bring that back.",
                before = release(&said.name, None, Some(had)),
                note = "Under a step of a plan that installs a package over the one installed. before: that one's name and version."
            ));
        }
        out.extend(arch_note(&said.name, said.arch));
        out.push(signature(said.signed));
        out.push(words!(
            applications_note_package = "The system asks for an administrator's password, and { $manager } may download what it needs. A package's own scripts run as an administrator.",
            manager = self.manager.name(),
            note = "Under a step of a plan that installs a package of the system's. manager: the program that installs it (apt, pacman)."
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
                had,
                ..
            } => {
                if now != *had {
                    return if now.as_deref() == Some(&said.version) {
                        StepStatus::AlreadyDone
                    } else {
                        conflict(record::changed_since())
                    };
                }
                let ready = still(entry, *read)
                    .and_then(|path| self.as_said(&path, *format, said, ctx.cancel_token()));
                match ready {
                    Ok(()) => StepStatus::Pending {
                        reversible: had.is_none(),
                    },
                    Err(error) => conflict(Words::of_error(error)),
                }
            }
            Asked::Remove { .. } if now.is_some() => StepStatus::Pending { reversible: false },
            Asked::Remove { .. } => StepStatus::AlreadyDone,
        }
    }

    fn undoable(&self) -> bool {
        matches!(self.asked, Asked::Install { had: None, .. })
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
                had,
            } => {
                let path = still(entry, *read)?;
                self.as_said(&path, *format, said, ctx.cancel_token())?;
                self.put_in_place((&path, *read, sha256), said, ctx)?;
                ctx.advance(read.size);
                Ok(had.is_none().then(|| {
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
                    Ended::Changed | Ended::NoRoom => anyhow::bail!("the helper is another's"),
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
        assert_eq!(Manager::of(Format::Pacman), None);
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

    #[test]
    fn alpine_s_record_says_each_package_s_version() {
        let record = "C:x\nP:garden\nV:3.1-r0\nA:x86_64\n\nC:y\nP:garden-doc\nV:9-r9\n\n";
        assert_eq!(apk_installed(record, "garden").as_deref(), Some("3.1-r0"));
        assert_eq!(apk_installed(record, "gard"), None);
        assert_eq!(strip_version("garden-doc-3.1-r0"), "garden-doc");
        assert_eq!(strip_version("garden-doc"), "garden-doc");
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
        assert!(!Zypper.trusts(Path::new("/x/other.rpm")));
        assert!(!Pacman.trusts(Path::new("/x/known.pkg.tar.zst")));
    }
}
