//! The one program of Skwir's that runs as root (ADR-183): `pkexec` starts
//! it once the user's password was given, and it installs a package of the
//! system's, or removes one, by the system's own manager.
//!
//! Any program of the user's can write the file the user reviewed, so
//! nothing said of that file is believed here. It comes as the standard
//! input, already open: no path of the user's is opened, followed or
//! named. It is copied into a folder only root enters, and there held to
//! the sum of what was reviewed, then to the name and the version the
//! manager itself reads in it, and to the maker the computer trusts, where
//! the review said that one signed it (`job`). Only that copy is given to
//! the manager the system is made with, which runs from the system's own
//! folders with none of the caller's environment, and removes no package
//! but those named as it was reviewed (`manager`).
//!
//! `skwir-package-worker install <manager>
//! <trusted|untrusted> <memory|disk> <size> <sha256> <name> <version>
//! <newer|older> <version installed|-> [<a package it may remove>…] < file`,
//! `skwir-package-worker remove <manager> <name>`; `--probe` answers
//! whether it runs, `--build` which build of skwir it is. What went wrong
//! is told by the code it ends with ([`Refused`]), and what the manager
//! said is on the standard error.

#[cfg(target_os = "linux")]
mod apart;
#[cfg(target_os = "linux")]
mod job;
#[cfg(target_os = "linux")]
mod manager;

fn main() {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        // An argument that is no text is none this program takes.
        .map(|arg| arg.into_string().unwrap_or_default())
        .collect();
    match args.first().map(String::as_str) {
        // `platform::process::explain`, a call of it having failed.
        Some("--build") => println!("{}", env!("SKWIR_BUILD")),
        // `platform::process::probe`: it needs nothing but itself.
        Some("--probe") if cfg!(target_os = "linux") => {}
        _ => std::process::exit(run(&args)),
    }
}

#[cfg(target_os = "linux")]
fn run(args: &[String]) -> i32 {
    match job::Job::read(args).and_then(|job| job.run()) {
        Ok(()) => 0,
        Err(refused) => refused.code(),
    }
}

#[cfg(not(target_os = "linux"))]
fn run(_: &[String]) -> i32 {
    eprintln!("skwir-package-worker installs Linux packages alone");
    2
}

/// Why nothing was done, or the manager did not. Its code is what the
/// caller tells it by (`skwir_plugin_applications::system`); `pkexec` keeps
/// 126 and 127 for itself.
#[cfg(target_os = "linux")]
#[derive(Debug, PartialEq, Eq)]
enum Refused {
    /// The manager ended with an error, which it said.
    Manager,
    /// Not asked as it takes it.
    Asked,
    /// It does not run as root.
    NotRoot,
    /// The file is not the one reviewed.
    Changed,
    /// No room for the copy.
    Room,
    /// The manager is not there, not the system's own, or not root's alone
    /// to change; or the system's files are changed by no manager.
    Missing,
    /// A read or a write failed.
    Io(std::io::ErrorKind),
    /// It would remove packages the review did not name: these.
    Removes(Vec<String>),
    /// Another version of it is installed than the review said, or none, or
    /// one where there was none.
    Since,
    /// Another package manager is at work, and was for as long as is waited.
    Busy,
}

#[cfg(target_os = "linux")]
impl Refused {
    fn code(&self) -> i32 {
        match self {
            Refused::Manager => 1,
            Refused::Asked => 2,
            Refused::NotRoot => 3,
            Refused::Changed => 4,
            Refused::Room => 5,
            Refused::Missing => 6,
            Refused::Io(kind) => {
                eprintln!("{kind}");
                7
            }
            Refused::Removes(names) => {
                eprintln!("{}", names.join("\n"));
                8
            }
            Refused::Since => 9,
            Refused::Busy => 10,
        }
    }
}

#[cfg(target_os = "linux")]
impl From<std::io::Error> for Refused {
    fn from(error: std::io::Error) -> Self {
        match error.kind() {
            std::io::ErrorKind::StorageFull => Refused::Room,
            kind => Refused::Io(kind),
        }
    }
}
