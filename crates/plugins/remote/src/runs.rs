//! A tool run several times at once on a batch of copies (ADR-078): eight
//! `gio copy`, eight `sftp` sessions, which their server serves together
//! where a mount makes a folder's names one at a time under the kernel's
//! lock. Each held while the plan is paused, stopped with it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use skwir_core::op::transfer::Control;

/// One run of a tool: its command, what it reads on its input, the bytes
/// it copies and the names given it makes whole (a file it copies into
/// the folder copied into, its time kept), told once it ended well.
pub(crate) struct Run {
    pub(crate) command: Command,
    pub(crate) input: Option<Vec<u8>>,
    pub(crate) bytes: u64,
    pub(crate) makes: Vec<OsString>,
}

/// What is told of each run that ended well: its bytes, and the names it
/// made whole ([`Run::makes`]).
pub(crate) type Ran<'a> = &'a (dyn Fn(u64, &[OsString]) + Sync);

/// How a run that began ended ([`at_once_ending`]): where it is among the
/// runs given, whether it ended well (else it failed, or was stopped as it
/// ran), its bytes, the names it was to make whole ([`Run::makes`]), and
/// what it said on its output, where that was asked.
pub(crate) struct Ended<'r> {
    pub(crate) at: usize,
    pub(crate) well: bool,
    pub(crate) bytes: u64,
    pub(crate) makes: &'r [OsString],
    pub(crate) said: &'r [u8],
}

/// What is told of each run that began, as it ends ([`Ended`]).
pub(crate) type Ends<'a> = &'a (dyn Fn(&Ended<'_>) + Sync);

/// A run that ended badly: how, and what it said.
#[derive(Debug)]
pub(crate) struct Failed {
    pub(crate) tool: &'static str,
    pub(crate) status: ExitStatus,
    pub(crate) said: String,
}

impl std::fmt::Display for Failed {
    /// Its words: in the reader's language while an error's chain is said.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let words = skwir_core::words!(
            remote_runs_failed = "{ $tool } failed ({ $status }): { $said }",
            tool = self.tool,
            status = self.status.to_string(),
            said = self.said.as_str(),
            note = "tool: a program's name (sftp, rsync); status: how it ended, as the system \
                    says it (exit status: 1); said: what it printed, in English."
        );
        std::fmt::Display::fmt(&words, f)
    }
}

impl std::error::Error for Failed {}

/// Run each of `runs`, `at_once` at a time, telling `ran` the bytes and
/// the names made of each that ended well; the first that fails stops
/// those not begun.
///
/// # Errors
/// The first run that failed ([`Failed`]), could not start, or the plan's
/// cancel.
pub(crate) fn at_once(
    tool: &'static str,
    runs: Vec<Run>,
    at_once: usize,
    ran: Ran<'_>,
    control: &Control,
) -> anyhow::Result<()> {
    at_once_following(tool, runs, at_once, ran, None, control)
}

/// [`at_once`], what each run's process has open followed by `following`
/// as it runs (ADR-135): how far each name it was given came.
///
/// # Errors
/// As [`at_once`].
pub(crate) fn at_once_following(
    tool: &'static str,
    runs: Vec<Run>,
    at_once: usize,
    ran: Ran<'_>,
    following: Option<&crate::following::Following<'_>>,
    control: &Control,
) -> anyhow::Result<()> {
    let ended = |ended: &Ended<'_>| {
        if ended.well {
            ran(ended.bytes, ended.makes);
        }
    };
    at_once_ending(tool, runs, at_once, (&ended, false), following, control)
}

/// [`at_once_following`], telling `ended` how each run that began ended,
/// well or not, with what it said on its output where `said` (`gio copy
/// -i` asks there of each name it finds taken).
///
/// # Errors
/// As [`at_once`].
pub(crate) fn at_once_ending(
    tool: &'static str,
    runs: Vec<Run>,
    at_once: usize,
    (ended, said): (Ends<'_>, bool),
    following: Option<&crate::following::Following<'_>>,
    control: &Control,
) -> anyhow::Result<()> {
    let workers = at_once.min(runs.len());
    let queue = Mutex::new(
        runs.into_iter()
            .enumerate()
            .collect::<std::collections::VecDeque<_>>(),
    );
    let stop = AtomicBool::new(false);
    let failed: Mutex<Option<anyhow::Error>> = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    control.wait_while_paused();
                    if stop.load(Ordering::Relaxed) || control.is_cancelled() {
                        return;
                    }
                    let Some((at, mut run)) = queue.lock().pop_front() else {
                        return;
                    };
                    let looked = std::sync::atomic::AtomicU32::new(0);
                    let look = |pid: u32| {
                        looked.store(pid, Ordering::Relaxed);
                        if let Some(following) = following {
                            following.look(pid);
                        }
                    };
                    let mut output = Vec::new();
                    let ran_to_end = skwir_platform::process::run_looking(
                        &mut run.command,
                        run.input.as_deref(),
                        control.cancel(),
                        &|| control.is_paused(),
                        &mut |bytes: &[u8]| {
                            if said {
                                output.extend_from_slice(bytes);
                            }
                        },
                        &look,
                    );
                    // What it had open last is done, as it ended.
                    if let Some(following) = following {
                        following.ended(looked.load(Ordering::Relaxed));
                    }
                    // Begun: it ran to its end, or was looked at running.
                    let began = ran_to_end.is_ok() || looked.load(Ordering::Relaxed) != 0;
                    let outcome = ran_to_end.and_then(|finished| {
                        if finished.status.success() {
                            Ok(())
                        } else {
                            Err(Failed {
                                tool,
                                status: finished.status,
                                said: finished.stderr,
                            }
                            .into())
                        }
                    });
                    if began {
                        ended(&Ended {
                            at,
                            well: outcome.is_ok(),
                            bytes: run.bytes,
                            makes: &run.makes,
                            said: &output,
                        });
                    }
                    if let Err(error) = outcome {
                        stop.store(true, Ordering::Relaxed);
                        failed.lock().get_or_insert(error);
                    }
                }
            });
        }
    });
    if let Some(error) = failed.into_inner() {
        return Err(error);
    }
    anyhow::ensure!(!control.is_cancelled(), crate::connector::cancelled());
    Ok(())
}

/// What removing the tree at `path` takes: its files and links, and its
/// folders with their depth below the tree's top, deepest last. Read
/// through the mount, which shows a link as a link (never followed).
pub(crate) fn tree(
    path: &Path,
    depth: usize,
    files: &mut Vec<PathBuf>,
    folders: &mut Vec<(usize, PathBuf)>,
) -> std::io::Result<()> {
    if std::fs::symlink_metadata(path)?.is_dir() {
        for entry in std::fs::read_dir(path)? {
            tree(&entry?.path(), depth + 1, files, folders)?;
        }
        folders.push((depth, path.to_path_buf()));
    } else {
        files.push(path.to_path_buf());
    }
    Ok(())
}
