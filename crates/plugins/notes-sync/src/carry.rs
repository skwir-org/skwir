//! The command that carries the sync folder (ADR-181, 8): for a tool that
//! does not follow a folder by itself (git, rclone), a line the user
//! alone writes, run in the sync folder by the system's shell. What it
//! says to whom, and with which credential, is that tool's.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::op::footprint::{Footprint, Volumes};
use skwir_core::op::{Change, Operation, StepContext, StepStatus, Tenses};
use skwir_core::settings::{self, SettingSpec};
use skwir_core::words;

use crate::ID;
use crate::step::Held;

pub(crate) const COMMAND: &str = "notes-sync.command";
pub(crate) const STEP: &str = "carry_notes";

/// What tells the command which files are this machine's, whose names end
/// in `.$SKWIR_MACHINE.jsonl`: the ones to send, the others being those to
/// fetch, for a tool that compares no times it can trust (WebDAV has a
/// server's clock alone).
const OWN: &str = "SKWIR_MACHINE";

/// How long it may take: a server slow to answer, a password asked of
/// nobody.
pub(crate) const LONGEST: Duration = Duration::from_mins(2);
/// The most of its output kept.
const OUTPUT: u64 = 1 << 20;

pub(crate) fn declared() -> SettingSpec {
    SettingSpec::text(
        COMMAND,
        words!(
            notes_sync_command_setting = "Command to run",
            note = "A setting's title: a command line run in the sync folder around a sync of notes."
        ),
        (
            words!(
                notes_sync_command_setting_description = "Run in the sync folder around a sync, for a tool that does not follow it by itself: git, rclone."
            ),
            words!(
                notes_sync_command_setting_more = "Skwir writes this machine's file, runs the command, then reads the other machines' files; every two minutes at most while syncing automatically. The guide has lines for git and for WebDAV. Skwir keeps no password: the tool uses its own.",
                note = "What a setting's description says after its first sentence, in its tooltip. The guide: Skwir's documentation."
            ),
        ),
        "",
    )
    .page(settings::page::NOTES)
    .section_of(ID, crate::section())
    .for_the_user_alone()
}

/// The command, where one is written.
pub(crate) fn line(app: &App) -> Option<String> {
    let line: String = app.settings.get(COMMAND)?;
    let line = line.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// Run it in the sync folder `place`; nothing where none is written, or
/// the folder is not there yet. Blocking.
///
/// # Errors
/// Why it did not start, or how it ended badly.
pub(crate) fn run(app: &App, place: &Path, cancel: &CancelToken) -> anyhow::Result<()> {
    let Some(line) = line(app).filter(|_| place.is_dir()) else {
        return Ok(());
    };
    // Nothing is written there while it runs, nor is it run twice at once.
    let _turn = crate::place::changing(place);
    let mut command = shell(&line);
    command.current_dir(place).env(OWN, crate::machine(app));
    #[cfg(unix)]
    let run = skwir_platform::process::run_capped_without_terminal;
    #[cfg(not(unix))]
    let run = skwir_platform::process::run_capped;
    let failed = |reason: words::Words| {
        words!(
            notes_sync_command_failed = "The sync folder's command failed: { $reason }",
            reason = reason,
            note = "An error: the command the user set to carry the sync folder (git, rclone) could not run or ended badly. reason: why, with what it wrote."
        )
    };
    let ended = run(&mut command, None, cancel, LONGEST, OUTPUT)
        .map_err(|error| failed(words::Words::of_error(error)))?;
    anyhow::ensure!(
        ended.status.success(),
        failed(skwir_platform::process::ended_said(
            ended.status,
            &ended.stderr
        ))
    );
    Ok(())
}

#[cfg(unix)]
fn shell(line: &str) -> std::process::Command {
    let mut command = skwir_platform::process::command("sh");
    command.arg("-c").arg(line);
    command
}

#[cfg(windows)]
fn shell(line: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt as _;
    let mut command = skwir_platform::process::command("cmd.exe");
    // As typed: `cmd` reads quotes its own way.
    command.raw_arg("/D /S /C \"").raw_arg(line).raw_arg("\"");
    command
}

/// Run the command once a sync's plan has written this machine's files.
/// It says nothing of what is run: the setting alone does.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Carry {
    #[serde(with = "skwir_core::os_path")]
    pub place: std::path::PathBuf,
    #[serde(skip)]
    pub held: Option<Held>,
}

impl skwir_core::op::Kind for Carry {
    const KIND: &'static str = STEP;
}

impl skwir_core::op::Effect for Carry {
    fn footprint(&self, _: &Volumes) -> Option<Footprint> {
        Some(crate::step::kept_in(&self.place))
    }
    fn describe(&self) -> Change {
        Change::Metadata {
            path: self.place.clone(),
            field: "notes-sync.command".into(),
            words: Some(Tenses {
                will: words!(
                    notes_sync_carry_will = "run your command in the sync folder",
                    note = "The last step of a sync, in its review: the command line the user set (git, rclone) is run. Begins in lower case."
                ),
                did: words!(
                    notes_sync_carry_did = "ran your command in the sync folder",
                    note =
                        "What a step of a sync did, said once its plan ran. Begins in lower case."
                ),
                already: None,
            }),
        }
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        StepStatus::Pending { reversible: true }
    }
    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let held = crate::step::plugin(self.held.as_ref())?;
        // Where the settings say now, whatever the plan says.
        let app = held.app()?;
        let place = crate::shared(&app)?;
        run(&app, &place, ctx.cancel_token())?;
        Ok(Some(Box::new(Carried {
            again: self.clone(),
        })))
    }
}

/// The inverse of [`Carry`]: nothing. What was sent stays sent, and what
/// an Undo writes after it is carried by the next sync: run here, the
/// command would send before that is written, and one that fails (no
/// network) would keep the user from undoing anything.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Carried {
    pub again: Carry,
}

pub(crate) const CARRIED: &str = "keep_carried_notes";

impl skwir_core::op::Kind for Carried {
    const KIND: &'static str = CARRIED;
}

impl skwir_core::op::Effect for Carried {
    fn footprint(&self, _: &Volumes) -> Option<Footprint> {
        Some(crate::step::kept_in(&self.again.place))
    }
    fn describe(&self) -> Change {
        Change::Metadata {
            path: self.again.place.clone(),
            field: "notes-sync.command".into(),
            words: Some(Tenses {
                will: words!(
                    notes_sync_carried_will = "leave what your command sent as it is",
                    note = "A step undoing a sync: the command line the user set (git, rclone) is not run. Begins in lower case."
                ),
                did: words!(
                    notes_sync_carried_did = "left what your command sent as it is",
                    note =
                        "What a step undoing a sync did, said once it ran. Begins in lower case."
                ),
                already: None,
            }),
        }
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        StepStatus::Pending { reversible: true }
    }
    fn apply(&self, _ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        Ok(Some(Box::new(self.again.clone())))
    }
}
