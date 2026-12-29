//! A copy of a picture in another format (ADR-179), made by the print
//! helper's `--convert` mode (`skwir-print-worker --convert <job.json>`),
//! which links the engine (`skwir-shrink`'s `convert`): run isolated
//! where the system can, reading the file it converts and writing only in
//! its own folder. What it wrote is opened once, a regular file itself
//! and never through a link (`shrink_job::Copy`): what is kept is that
//! file, whatever the helper left at its name.
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use skwir_core::cancel::CancelToken;
use skwir_core::convert::{Job, Made};
use skwir_core::words;

use crate::process::Follow;
use crate::sandbox::Otherwise;
use crate::shrink_job::Copy;

/// The job written in the working folder.
const JOB: &str = "convert.json";

/// How long the helper may say nothing before it is stopped: one picture
/// of the most pixels it reads, decoded and written, which a slow machine
/// does in a minute or two; the rest is a slower one's margin.
const STALL: Duration = Duration::from_mins(10);

/// The most it may take in all.
const CEILING: Duration = Duration::from_hours(1);

/// A copy of `job.input` in `job.to`, written by the helper in `work`, a
/// folder the caller made and removes, as `name`: the copy, opened, and
/// what the helper said of it (what it could not keep). Stopped when
/// `cancel` is cancelled, when it says nothing for [`STALL`], and past
/// [`CEILING`]. Waits for the helper: a worker's work.
pub fn made(
    mut job: Job,
    work: &Path,
    name: &str,
    cancel: &CancelToken,
    follow: &Follow<'_>,
) -> Result<(Copy, Made)> {
    let program = crate::print_job::WORKER.require(words!(
        convert_install = "Install { $program } to convert files",
        program = crate::print_job::WORKER.executable,
        note = "The helper program that converts files to other formats is missing. program: its name."
    ))?;
    let made = ran(&program, &mut job, work, name, cancel, follow)
        .map_err(|error| crate::process::explain(&program, cancel, error))?;
    follow.went(1.0);
    let file = skwir_core::fs::file::open_regular_unfollowed(&job.output).context(words!(
        convert_no_copy = "the helper wrote no copy",
        note = "The helper program that converts files left no copy."
    ))?;
    let size = file
        .metadata()
        .context(words!(
            convert_copy_unread = "the helper's copy could not be read",
            note = "The copy the helper program converted cannot be read."
        ))?
        .len();
    ensure!(
        size > 0,
        words!(
            convert_empty_copy = "the helper wrote an empty copy",
            note = "The helper program that converts files left an empty copy."
        )
    );
    let copy = Copy {
        path: job.output.clone(),
        file,
        size,
    };
    Ok((copy, made))
}

/// [`made`]'s helper run, the job naming the input and the copy where
/// the helper sees them; `job.output` is set to the copy's real path.
fn ran(
    program: &Path,
    job: &mut Job,
    work: &Path,
    name: &str,
    cancel: &CancelToken,
    follow: &Follow<'_>,
) -> Result<Made> {
    let output = work.join(name);
    let _ = std::fs::remove_file(&output);
    let input = job.input.clone();
    let mut run = crate::sandbox::untrusted(program, &input, work, Otherwise::Run)?;
    job.input.clone_from(&run.input);
    job.output = run.work.join(name);
    let written = write_job(job, &work.join(JOB));
    job.input = input;
    job.output.clone_from(&output);
    written?;
    run.command.arg("--convert").arg(run.work.join(JOB));
    let finished =
        crate::process::run_helper_stalling(&mut run.command, cancel, STALL, CEILING, follow);
    let _ = std::fs::remove_file(work.join(JOB));
    let finished = finished?;
    if !finished.status.success() {
        let said = finished.stderr.lines().next().unwrap_or_default().trim();
        bail!(words!(
            convert_failed = "No copy could be made in that format ({ $status }): { $said }",
            status = finished.status.to_string(),
            said = said,
            note = "The helper program that converts files failed. status: how it ended, as the system says; said: the first line it wrote of why."
        ));
    }
    let said = String::from_utf8_lossy(&finished.stdout);
    let line = said
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .context(words!(
            convert_silent = "the convert helper said nothing",
            note = "The helper program that converts files ended without its answer."
        ))?;
    serde_json::from_str(line).context("the convert helper's answer could not be read")
}

/// The job written for the helper to read.
fn write_job(job: &Job, path: &Path) -> Result<()> {
    let file = std::fs::File::create(path).with_context(|| {
        words!(
            convert_unwritten = "{ $path } could not be written",
            path = path.display().to_string(),
            note = "path: the file Skwir writes the helper's job to, in a folder of its own."
        )
    })?;
    let mut writer = std::io::BufWriter::new(file);
    serde_json::to_writer(&mut writer, job)?;
    writer.flush()?;
    Ok(())
}
