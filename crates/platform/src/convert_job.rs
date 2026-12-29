//! A copy of a picture in another format (ADR-179), made by the print
//! helper's `--convert` mode (`skwir-print-worker --convert <job.json>`),
//! which links the engine (`skwir-shrink`'s `convert`): run isolated
//! where the system can, reading the file it converts and writing only in
//! its own folder. What it wrote is opened once, a regular file itself
//! and never through a link (`shrink_job::Copy`): what is kept is that
//! file, whatever the helper left at its name.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use skwir_core::cancel::CancelToken;
use skwir_core::convert::{Format, Job, Made};
use skwir_core::words;

use crate::process::{self, Follow};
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

/// How long `LibreOffice` may take to convert one document: a book of a
/// thousand pages, or a workbook of many sheets, on a slow machine.
const OFFICE_TIMEOUT: Duration = Duration::from_mins(10);

/// A copy of the office document `input` as `LibreOffice` writes it in
/// the format of the ending `extension` (`pdf`, `docx`, `ods`…), made by
/// `office` in `work`, a folder the caller made and removes (ADR-179, 5):
/// isolated, macros off, as the previews convert. The copy, opened as
/// what it is, never through a link.
pub fn by_office(
    office: &Path,
    input: &Path,
    extension: &str,
    work: &Path,
    cancel: &CancelToken,
) -> Result<Copy> {
    crate::preview::convert_office(office, input, work, extension, OFFICE_TIMEOUT, cancel)?;
    let path = work.join(format!("document.{extension}"));
    let file = skwir_core::fs::file::open_regular_unfollowed(&path).context(words!(
        convert_office_none =
            "LibreOffice made no copy (the file may be protected by a password, or damaged)",
        note = "Why a document was not converted: LibreOffice, which converts it, wrote nothing."
    ))?;
    let size = file.metadata()?.len();
    ensure!(
        size > 0,
        words!(
            convert_office_empty = "LibreOffice made an empty copy",
            note = "Why a document was not converted: what LibreOffice wrote is empty."
        )
    );
    Ok(Copy { path, file, size })
}

/// A copy of the document `input`, read by Pandoc's `reader`, as `to`
/// (DOCX, ODT, HTML, Markdown), made by `pandoc` in `work`, a folder the
/// caller made and removes (ADR-179, 5): isolated, and in Pandoc's own
/// sandbox, which reads the file it is named alone and fetches nothing.
/// A page holds its pictures; Markdown names them as the document did.
/// The copy, opened as what it is, never through a link.
pub fn by_pandoc(
    pandoc: &crate::pandoc::Pandoc,
    input: &Path,
    reader: &str,
    to: Format,
    work: &Path,
    cancel: &CancelToken,
) -> Result<Copy> {
    let writer = match to {
        Format::Docx => "docx",
        Format::Odt => "odt",
        Format::Html => "html5",
        Format::Markdown => "markdown",
        _ => bail!("Pandoc does not write {}.", to.name()),
    };
    let name = format!("document.{}", to.extension());
    let mut run = pandoc.untrusted(input, work)?;
    run.command.args(["--from", reader, "--to", writer]);
    if to == Format::Html {
        // A page of its own, its pictures in it: what the document held,
        // never what it names elsewhere (the sandbox reads nothing else).
        run.command.arg("--standalone").arg(if pandoc.embeds() {
            "--embed-resources"
        } else {
            "--self-contained"
        });
    }
    run.command.args(["--output", &name]).arg(&run.input);
    process::run(&mut run.command, cancel, PANDOC_TIMEOUT)?;
    let path = work.join(name);
    let file = skwir_core::fs::file::open_regular_unfollowed(&path).context(words!(
        convert_pandoc_none = "Pandoc made no copy",
        note = "Why a document was not converted: Pandoc, which converts it, wrote nothing."
    ))?;
    let size = file.metadata()?.len();
    ensure!(
        size > 0,
        words!(
            convert_pandoc_empty = "Pandoc made an empty copy",
            note = "Why a document was not converted: what Pandoc wrote is empty."
        )
    );
    Ok(Copy { path, file, size })
}

/// What draws a paged document's pages: Poppler's `pdftoppm` a PDF's,
/// `DjVuLibre`'s `ddjvu` a `DjVu`'s, as the desktop installs them. Each runs
/// isolated where the system isolates, and as the desktop runs it on the
/// same files otherwise (`Otherwise::Run`), as the previews do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pager {
    Poppler,
    DjVuLibre,
}

impl Pager {
    pub const ALL: [Pager; 2] = [Pager::Poppler, Pager::DjVuLibre];

    /// The type of the documents it draws: what descends from it too (an
    /// Illustrator file is a PDF).
    pub fn reads(self) -> &'static str {
        match self {
            Pager::Poppler => "application/pdf",
            Pager::DjVuLibre => "image/vnd.djvu",
        }
    }

    /// The formats it writes: a picture a page, or one PDF of all.
    pub fn writes(self) -> &'static [Format] {
        match self {
            Pager::Poppler => &[Format::Png, Format::Jpeg, Format::Tiff],
            Pager::DjVuLibre => &[Format::Tiff, Format::Pdf],
        }
    }

    fn program(self) -> &'static str {
        match self {
            Pager::Poppler => "pdftoppm",
            Pager::DjVuLibre => "ddjvu",
        }
    }

    /// The pager of a document of type `mime`, as `reads` names it.
    pub fn reading(mime: &str) -> Option<Pager> {
        Pager::ALL.into_iter().find(|pager| pager.reads() == mime)
    }

    /// Its program, where it is installed. Looks on `PATH`: a worker's.
    pub fn find(self) -> Option<PathBuf> {
        process::required(self.program()).ok()
    }
}

/// What a pager made: one copy of the whole document, or a picture a
/// page, in order.
pub enum Paged {
    One(Copy),
    Pages(Vec<PathBuf>),
}

/// How sharp a page is drawn: 150 dots an inch, an A4 page 1240 by 1754
/// pixels, read on a screen and printed small.
const PAGE_DPI: &str = "150";

/// How long a document's pages may take to draw.
const PAGES_TIMEOUT: Duration = Duration::from_mins(30);

/// The pages of the document `input` drawn by `pager` (its `program`) as
/// `to` (a JPEG at `quality`), in `work`, a folder the caller made and removes (ADR-179, 5): a
/// picture a page under `work/pages`, named in page order, or one copy
/// where `to` holds them all (a `DjVu`'s PDF).
pub fn by_pages(
    pager: Pager,
    program: &Path,
    input: &Path,
    to: Format,
    quality: u8,
    work: &Path,
    cancel: &CancelToken,
) -> Result<Paged> {
    ensure!(
        pager.writes().contains(&to),
        "{} does not write {}.",
        pager.program(),
        to.name()
    );
    std::fs::create_dir(work.join("pages"))?;
    let mut run = crate::sandbox::untrusted(program, input, work, Otherwise::Run)?;
    let one = format!("document.{}", to.extension());
    match (pager, to) {
        (Pager::Poppler, _) => {
            let kind = match to {
                Format::Jpeg => "-jpeg",
                Format::Tiff => "-tiff",
                _ => "-png",
            };
            run.command.args(["-r", PAGE_DPI, kind]);
            if to == Format::Jpeg {
                run.command
                    .args(["-jpegopt", &format!("quality={quality}")]);
            }
            // `page-1.png`…, its number as wide as the last page's.
            run.command.arg(&run.input).arg(run.work.join("pages/page"));
        }
        (Pager::DjVuLibre, Format::Pdf) => {
            run.command
                .args(["-format=pdf", "-quality=85"])
                .arg(&run.input)
                .arg(run.work.join(&one));
        }
        (Pager::DjVuLibre, _) => {
            run.command
                // Without loss (PackBits): a JPEG in a TIFF is what few
                // read, Skwir's previews among them.
                .args(["-format=tiff", "-eachpage"])
                .arg(&run.input)
                .arg(run.work.join("pages/page-%06d.tif"));
        }
    }
    process::run(&mut run.command, cancel, PAGES_TIMEOUT)?;
    if !matches!(to, Format::Png | Format::Jpeg | Format::Tiff) {
        let path = work.join(one);
        let file = skwir_core::fs::file::open_regular_unfollowed(&path).context(words!(
            convert_pages_none = "No copy was made",
            note = "Why a paged document (a PDF, a DjVu) was not converted: the program that draws its pages wrote nothing."
        ))?;
        let size = file.metadata()?.len();
        ensure!(
            size > 0,
            words!(convert_pages_empty = "The copy made is empty")
        );
        return Ok(Paged::One(Copy { path, file, size }));
    }
    // What it wrote, in page order: files of its own alone, never a link.
    let mut drawn: Vec<(u64, PathBuf)> = std::fs::read_dir(work.join("pages"))?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name();
            let number = name
                .to_str()?
                .strip_prefix("page-")?
                .split('.')
                .next()?
                .parse()
                .ok()?;
            Some((number, entry.path()))
        })
        .collect();
    drawn.sort_unstable();
    ensure!(
        !drawn.is_empty(),
        words!(
            convert_no_pages = "No page was drawn",
            note = "Why a paged document (a PDF, a DjVu) was not converted: the program that draws its pages drew none."
        )
    );
    Ok(Paged::Pages(
        drawn.into_iter().map(|(_, path)| path).collect(),
    ))
}

/// How long Pandoc may take to convert one document.
const PANDOC_TIMEOUT: Duration = Duration::from_mins(5);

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
