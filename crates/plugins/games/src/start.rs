//! Starting a game, or its launcher at a game's page: the launcher's own
//! program with an address or arguments checked as they were read, each
//! handed over as it is, never through a shell. Nothing is ever run from a
//! game's own files.

use std::ffi::OsString;
use std::process::{ExitStatus, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::words;
use skwir_core::words::Words;

use crate::launcher::{Game, Launcher};
use crate::machine::{System, Way};

/// A program that ends badly this soon did not start the game: said. One
/// that ends later was played, however it ended.
const FAILS_WITHIN: Duration = Duration::from_secs(5);

/// What is started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub launcher: Launcher,
    pub program: OsString,
    pub args: Vec<OsString>,
    /// The launcher's own address, for the desktop's handler of such
    /// addresses where the program is not found by its name.
    pub address: Option<String>,
}

impl Start {
    /// What plays `game`; none where its launcher has to be told first.
    pub fn play(game: &Game) -> Option<Start> {
        let (program, args) = game.play()?;
        Some(Start {
            launcher: game.launcher(),
            program,
            args,
            address: game.address().map(str::to_owned),
        })
    }

    /// What shows `game` in its launcher.
    pub fn show(game: &Game) -> Start {
        let (program, args) = game.show();
        Start {
            launcher: game.launcher(),
            program,
            args,
            address: (game.source.way == Way::Native)
                .then(|| game.page.clone())
                .flatten(),
        }
    }
}

/// Told why a start failed after it returned.
pub type Failed = Box<dyn FnOnce(Words) + Send>;

/// How a start is made: [`here`], or a test's own.
pub type Starter = Arc<dyn Fn(&Start, Failed) -> anyhow::Result<()> + Send + Sync>;

/// Start it on this computer. It looks for programs and may wait for the
/// desktop's opener: call it on a worker.
///
/// # Errors
/// When the launcher is not found, or its program does not start.
pub fn here(start: &Start, failed: Failed) -> anyhow::Result<()> {
    // A Mac and Windows know a launcher by its addresses, which it
    // registers as it is installed; its program is in no `PATH`.
    if System::HERE != System::Linux {
        let address = start
            .address
            .as_deref()
            .ok_or_else(|| not_found(start.launcher))?;
        return skwir_platform::open::open_launcher_uri(address);
    }
    if skwir_core::os_path::find_program(&start.program).is_none() {
        // Installed in a way no program in `PATH` says (an `AppImage`): its
        // addresses still have a handler.
        return match &start.address {
            Some(address) if handled(address) => skwir_platform::open::open_launcher_uri(address),
            _ => Err(not_found(start.launcher).into()),
        };
    }
    let mut command = skwir_platform::process::command(&start.program);
    command
        .args(&start.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let began = Instant::now();
    skwir_platform::process::spawn_watched(&mut command, move |ended| {
        if let Some(why) = ended_badly(ended, began.elapsed()) {
            failed(why);
        }
    })?;
    Ok(())
}

/// Why a program that ran for `ran` did not start what it was asked; none
/// where it did.
fn ended_badly(ended: std::io::Result<ExitStatus>, ran: Duration) -> Option<Words> {
    let status = ended.ok().filter(|_| ran < FAILS_WITHIN)?;
    skwir_platform::process::ended_in_background(status)
}

fn not_found(launcher: Launcher) -> Words {
    words!(
        games_launcher_not_found = "{ $launcher } was not found on this computer",
        launcher = launcher.name(),
        note = "Why a game does not start: the program that installed it (Steam, Lutris) is gone. It ends an error, after what was being done."
    )
}

/// Whether the desktop has an application for addresses of this scheme:
/// asked without one, its opener would show a browser.
#[cfg(target_os = "linux")]
fn handled(address: &str) -> bool {
    address.split_once(':').is_some_and(|(scheme, _)| {
        skwir_platform::apps::Catalog::load()
            .default_for(&format!("x-scheme-handler/{scheme}"))
            .is_some()
    })
}

#[cfg(not(target_os = "linux"))]
fn handled(_address: &str) -> bool {
    true
}
