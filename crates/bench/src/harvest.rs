//! The harvest (ADR-089, ADR-092) and the text it reads (ADR-091),
//! measured on files the bench makes under `--root` (`harvest/`), never a
//! real file: text files of made-up text ([`crate::trigram::synthetic`],
//! as the trigram budgets index it), PDFs written here (pages of made-up
//! words in Helvetica, as a word processor exports text), and text files
//! of a mebibyte each, 32 of them a batch's worth (`BATCH_BYTES`).
//!
//! What is read goes through the plugins a window has: the index plugin's
//! providers (a text file's bytes, a PDF's text by the platform's helper)
//! and the fulltext plugin's index, in an app of their own whose cache is a
//! scratch folder beside the files (a fresh one each run: nothing was read
//! before). The harvest runs on the bench's thread at its priority, not
//! the lowest a window's run takes (`harvest::lower_this_thread`): what it
//! can do, not what a loaded machine leaves it.
//!
//! - `extract_text_us`: a thousand of the text files' text through
//!   `Fields::get_all`, each stat-ed and read, as a caller that knows
//!   nothing of them asks (ADR-091).
//! - `extract_pdf_us`: one ten-page PDF's text through `Fields::get_all`:
//!   the helper started, the document read without drawing, the helper
//!   ended. Measured only where a helper is beside the bench (the release
//!   build's `skwir-pdf-worker`, `PDFium` found).
//! - `harvest_text_us`: a run of the harvest over the text files, every
//!   one new: walked, read and handed to the index of contents, its
//!   segment written, the root's record saved.
//! - `harvest_yield_us`: from the user's input to the harvest asking its
//!   pace again, where it pauses (ADR-092, 2): the input comes as a batch
//!   of large text files begins, which reads the most a batch may (32 MiB,
//!   or for `BATCH_TIME`, whichever comes first) and is indexed before the
//!   pace is asked.
//!
//! `skwir-bench harvest` says the same as files and megabytes a second,
//! with a run of the text files whose pages were dropped from the page
//! cache first (`fadvise`: their folders and inodes stay cached, which
//! only root can drop), the PDFs' run, each batch's time, the pause after
//! an input as the batch before a checkpoint begins and as a batch of PDFs
//! begins (each read by a helper of its own, so a batch of them ends by
//! its time), the CPU the process takes while the harvest is paused, and
//! how soon it reads again once the user leaves the window alone. Counts,
//! sizes and times, never a path.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde_json::json;
use skwir_core::app::AppConfig;
use skwir_core::entry::{Value, keys};
use skwir_core::harvest::{Pace, Paused, Run, Scope, Summary};
use skwir_core::{App, CancelToken};

use crate::measure::Stat;

/// The made-up text of the text files: as much as the trigram budgets
/// index, in some 2,600 files of 256 bytes to 64 KB.
const TEXT_BYTES: u64 = 31 << 20;
/// Of them, those whose text `extract_text_us` reads (ADR-091: a
/// thousand).
const EXTRACTED: usize = 1_000;
/// The PDFs, and the pages of each: a batch and a half (64 a batch).
const PDFS: usize = 96;
const PDF_PAGES: usize = 10;
/// Lines of a PDF's page.
const PDF_LINES: usize = 50;
/// The large text files: three batches' worth (32 a batch).
const LARGE: usize = 96;
const LARGE_BYTES: usize = 1 << 20;
/// What the harvest reads of a file at most (`index.max_mb`'s default).
const MAX_BYTES: u64 = 16 << 20;
/// No input to the app for this long before a batch is read, as the index
/// plugin's window pace asks (`run::QUIET`).
const QUIET: Duration = Duration::from_secs(2);
/// The pace is asked once before the walk (a root of fewer than 256
/// folders is not asked again within it), then before each batch: in the
/// large files, the input comes at this ask, as the second batch begins,
/// the first one's read and indexed.
const INPUT_AT_ASK: usize = 3;
/// In the text files, at this ask: as the batch begins after which the
/// harvest's checkpoint writes what the index holds and the root's record
/// (`SAVE_EVERY`, 32 batches).
const INPUT_AT_CHECKPOINT: usize = 33;
/// In the PDFs, at this ask: as the first batch begins, PDFs each read by
/// a helper of its own, as many as `BATCH_TIME` lets it read.
const INPUT_AT_PDFS: usize = 2;
/// How long `skwir-bench harvest` keeps the user acting once the harvest
/// paused (an input every [`TYPING`]), the process's CPU measured meanwhile.
const HELD: Duration = Duration::from_secs(5);
const TYPING: Duration = Duration::from_millis(500);
/// Longest a run is waited for.
const DEADLINE: Duration = Duration::from_mins(10);
/// What the files made here are, written in their marker: another, and
/// they are made again.
const MADE: &str = "harvest 2\n";

/// The files made for the harvest, under `--root`.
pub struct Data {
    /// The text files' root, and the files, in the order they were made.
    pub texts: PathBuf,
    pub text_files: Vec<PathBuf>,
    pub text_bytes: u64,
    /// The PDFs' root, and the PDFs.
    pub pdfs: PathBuf,
    pub pdf_files: Vec<PathBuf>,
    /// The large text files' root.
    pub large: PathBuf,
}

/// The files under `root/harvest`, made unless its marker says they are
/// there already: the same on every run and every machine.
///
/// # Errors
/// When they cannot be written.
pub fn data(root: &Path) -> Result<Data> {
    let dir = root.join("harvest");
    let data = Data {
        texts: dir.join("texts"),
        text_files: Vec::new(),
        text_bytes: 0,
        pdfs: dir.join("pdfs"),
        pdf_files: Vec::new(),
        large: dir.join("large"),
    };
    let marker = dir.join(".skwir-bench-complete");
    let texts = crate::trigram::synthetic(TEXT_BYTES);
    let text_files: Vec<PathBuf> = (0..texts.len())
        .map(|i| data.texts.join(format!("d{:02}/file-{i:06}.txt", i % 50)))
        .collect();
    let pdf_files: Vec<PathBuf> = (0..PDFS)
        .map(|i| data.pdfs.join(format!("d{:02}/report-{i:03}.pdf", i % 4)))
        .collect();
    if std::fs::read_to_string(&marker).ok().as_deref() != Some(MADE) {
        eprintln!("bench: making the harvest's files...");
        if dir.exists() {
            std::fs::remove_dir_all(&dir).with_context(|| format!("{}", dir.display()))?;
        }
        for (path, text) in text_files.iter().zip(&texts) {
            write(path, text)?;
        }
        let mut words = Words::new();
        for path in &pdf_files {
            write(path, &pdf(&words.pages(PDF_PAGES, PDF_LINES)))?;
        }
        large(&data.large)?;
        std::fs::write(&marker, MADE)?;
    }
    let text_bytes = texts.iter().map(|t| t.len() as u64).sum();
    Ok(Data {
        text_files,
        text_bytes,
        pdf_files,
        ..data
    })
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes).with_context(|| format!("{}", path.display()))
}

/// [`LARGE`] text files of [`LARGE_BYTES`] each, made of the made-up text
/// cut at a character's boundary and ended by new lines.
fn large(dir: &Path) -> Result<()> {
    let mut pending: Vec<u8> = Vec::with_capacity(2 * LARGE_BYTES);
    let mut made = 0;
    for text in crate::trigram::synthetic((LARGE * LARGE_BYTES) as u64 + (1 << 20)) {
        pending.extend_from_slice(&text);
        while pending.len() > LARGE_BYTES && made < LARGE {
            let mut cut = LARGE_BYTES;
            while cut > 0 && pending[cut] & 0xC0 == 0x80 {
                cut -= 1;
            }
            let mut file: Vec<u8> = pending.drain(..cut).collect();
            file.resize(LARGE_BYTES, b'\n');
            write(&dir.join(format!("part-{made:03}.log")), &file)?;
            made += 1;
        }
    }
    if made < LARGE {
        bail!("made {made} large files of {LARGE}");
    }
    Ok(())
}

/// Made-up words in ASCII, the same on every run, for the PDFs' pages
/// (their standard font's encoding).
struct Words(u64);

const SYLLABLES: [&str; 20] = [
    "ka", "lo", "mi", "ne", "ru", "sa", "to", "vi", "be", "do", "fa", "gu", "hi", "je", "po", "re",
    "si", "tu", "va", "zen",
];

impl Words {
    fn new() -> Words {
        Words(0x7064_6673)
    }

    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn word(&mut self) -> String {
        (0..=self.below(3))
            .map(|_| SYLLABLES[self.below(SYLLABLES.len())])
            .collect()
    }

    /// `pages` of `lines` lines of about 85 characters.
    fn pages(&mut self, pages: usize, lines: usize) -> Vec<Vec<String>> {
        (0..pages)
            .map(|_| {
                (0..lines)
                    .map(|_| {
                        let mut line = String::new();
                        while line.len() < 80 {
                            if !line.is_empty() {
                                line.push(' ');
                            }
                            line.push_str(&self.word());
                        }
                        line
                    })
                    .collect()
            })
            .collect()
    }
}

/// A PDF of `pages`, each a page of lines in Helvetica: written by hand,
/// its objects then their offsets, as a word processor's export holds
/// text, so every reader takes it.
fn pdf(pages: &[Vec<String>]) -> Vec<u8> {
    let count = 3 + 2 * pages.len();
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = vec![0; count + 1];
    let mut object = |out: &mut Vec<u8>, id: usize, body: &str| {
        offsets[id] = out.len();
        out.extend_from_slice(format!("{id} 0 obj\n{body}\nendobj\n").as_bytes());
    };
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", 4 + 2 * i))
        .collect();
    object(&mut out, 1, "<< /Type /Catalog /Pages 2 0 R >>");
    object(
        &mut out,
        2,
        &format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            pages.len()
        ),
    );
    object(
        &mut out,
        3,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    );
    for (i, lines) in pages.iter().enumerate() {
        let mut content = String::from("BT /F1 10 Tf 12 TL 56 740 Td\n");
        for line in lines {
            content.push('(');
            for c in line.chars() {
                if matches!(c, '(' | ')' | '\\') {
                    content.push('\\');
                }
                content.push(c);
            }
            content.push_str(") Tj T*\n");
        }
        content.push_str("ET");
        object(
            &mut out,
            4 + 2 * i,
            &format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
                 /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                5 + 2 * i
            ),
        );
        object(
            &mut out,
            5 + 2 * i,
            &format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        );
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", count + 1).as_bytes());
    for offset in &offsets[1..] {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            count + 1
        )
        .as_bytes(),
    );
    out
}

/// An app as a window has one for the harvest: the index plugin's
/// providers and the fulltext plugin's index, the settings naming `roots`,
/// everything it keeps in a scratch folder of its own, removed with it.
struct Harnessed {
    app: Arc<App>,
    _state: tempfile::TempDir,
}

impl Harnessed {
    fn new(scratch: &Path, roots: &[&Path]) -> Result<Harnessed> {
        std::fs::create_dir_all(scratch)?;
        let state = tempfile::Builder::new()
            .prefix("state-")
            .tempdir_in(scratch)?;
        let app = App::new(AppConfig::ephemeral(state.path()))?;
        // Before the index plugin reads them: no folder of the user's is
        // asked of.
        app.settings.set(
            "index.roots",
            toml::Value::Array(
                roots
                    .iter()
                    .map(|root| toml::Value::String(root.display().to_string()))
                    .collect(),
            ),
        );
        app.plugins
            .add(Arc::new(skwir_plugin_index::IndexPlugin::default()), &app);
        app.plugins.add(
            Arc::new(skwir_plugin_fulltext::FulltextPlugin::default()),
            &app,
        );
        // The index plugin's thread reads the roots' records back as it
        // starts (none here): done before the run.
        std::thread::sleep(Duration::from_millis(50));
        Ok(Harnessed { app, _state: state })
    }

    /// A run of the harvest over `root` as `pace` lets it, `cancel`
    /// ending it: what the index plugin's runs ask, the journal of a names
    /// index aside (walked).
    fn run(&self, root: &Path, pace: &dyn Pace, cancel: &CancelToken) -> Summary {
        let app = &self.app;
        let scope = Scope {
            roots: vec![root.to_owned()],
            hidden: false,
            max_bytes: MAX_BYTES,
            left_out: app.left_out_of_index(),
            privacy: app.privacy(),
        };
        let slot = app.cache.namespace(skwir_plugin_index::ID);
        app.harvest.run(&Run {
            scope: &scope,
            fields: &app.fields,
            slot: &slot,
            pace,
            cancel,
            names: None,
            only: None,
        })
    }
}

impl Drop for Harnessed {
    fn drop(&mut self) {
        self.app.lifetime().cancel();
    }
}

/// Where the runs' apps keep what they keep, beside the files.
fn scratch(root: &Path) -> PathBuf {
    root.join("harvest-state")
}

/// The text of `files` through `Fields::get_all`, each stat-ed and read:
/// the time, and how many said they hold text.
fn extract(app: &App, files: &[PathBuf]) -> (Duration, usize) {
    let cancel = CancelToken::new();
    let t = Instant::now();
    let texts = files
        .iter()
        .filter(|path| {
            matches!(
                app.fields
                    .get_all(&[keys::TEXT], path, None, &cancel)
                    .pop()
                    .flatten(),
                Some(Value::Text(_))
            )
        })
        .count();
    (t.elapsed(), texts)
}

/// The engine whose helper reads a PDF here, as `document::AUTO` tries
/// them: `None` where no helper is beside the bench.
fn pdf_helper() -> Option<&'static str> {
    use skwir_platform::document::{AUTO, Engine, worker_path};
    AUTO.iter()
        .find(|&&engine| worker_path(engine).is_some())
        .map(|engine| match engine {
            Engine::Pdfium => "pdfium",
            Engine::Poppler => "poppler",
            _ => "another",
        })
}

/// The process's time on a CPU, every thread's, to the nanosecond, from
/// `/proc/self/task/*/schedstat`: `None` where there is none (another
/// system).
fn cpu_time() -> Option<Duration> {
    let tasks = std::fs::read_dir("/proc/self/task").ok()?;
    let mut ns = 0u64;
    for task in tasks.flatten() {
        let stat = std::fs::read_to_string(task.path().join("schedstat")).ok()?;
        ns += stat.split_whitespace().next()?.parse::<u64>().ok()?;
    }
    Some(Duration::from_nanos(ns))
}

/// Drop `files`' pages from the page cache, so the next read of them is
/// the disk's (their folders' entries and inodes stay cached: that needs
/// root): how many were dropped, `None` where there is no `fadvise`.
#[cfg(target_os = "linux")]
#[allow(clippy::unnecessary_wraps)] // the other systems' answer is None
fn evict(files: &[PathBuf]) -> Option<usize> {
    Some(
        files
            .iter()
            .filter(|path| {
                skwir_platform::file::open_regular(path).is_ok_and(|f| {
                    rustix::fs::fadvise(&f, 0, None, rustix::fs::Advice::DontNeed).is_ok()
                })
            })
            .count(),
    )
}

#[cfg(not(target_os = "linux"))]
fn evict(_: &[PathBuf]) -> Option<usize> {
    None
}

/// The load average of the last minute, said beside every measurement.
fn load() -> Option<f64> {
    std::fs::read_to_string("/proc/loadavg")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// `bytes` in mebibytes, to a tenth.
fn mib(bytes: u64) -> f64 {
    (bytes as f64 / f64::from(1 << 20) * 10.0).round() / 10.0
}

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1e5).round() / 100.0
}

/// The pace of a window (the index plugin's `run::WindowPace`): a batch is
/// read only after [`QUIET`] without input to the app. The user's input
/// is stamped here as the window's handler stamps it (`App::note_input`),
/// at the ask `input_at` counts, which the batch then begins; every ask is
/// noted, when and whether it let the harvest read.
struct Watched<'a> {
    app: &'a App,
    asked: Mutex<Asked>,
    changed: Condvar,
    input_at: Option<usize>,
}

#[derive(Default)]
struct Asked {
    asks: Vec<(Instant, bool)>,
    input: Option<Instant>,
    /// The run ended.
    ended: bool,
}

impl Asked {
    /// The first ask after the input, and whether it paused the harvest.
    fn after_input(&self) -> Option<(Instant, bool)> {
        let input = self.input?;
        self.asks
            .iter()
            .find(|(at, _)| *at > input)
            .map(|&(at, reads)| (at, !reads))
    }

    /// The time between each ask that let the harvest read and the next
    /// ask, up to `until`: the walk's (before the first batch), then each
    /// batch's.
    fn batches(&self, until: Option<Instant>) -> Vec<Duration> {
        self.asks
            .windows(2)
            .filter(|w| w[0].1 && until.is_none_or(|until| w[1].0 <= until))
            .map(|w| w[1].0 - w[0].0)
            .collect()
    }
}

impl<'a> Watched<'a> {
    fn new(app: &'a App, input_at: Option<usize>) -> Self {
        Watched {
            app,
            asked: Mutex::new(Asked::default()),
            changed: Condvar::new(),
            input_at,
        }
    }

    /// Wait until `ready` says what it waits for, or the run ended, at most
    /// `long`.
    fn wait_for<T>(&self, long: Duration, ready: impl Fn(&Asked) -> Option<T>) -> Option<T> {
        let deadline = Instant::now() + long;
        let mut asked = self.asked.lock().expect("not poisoned");
        loop {
            if let Some(found) = ready(&asked) {
                return Some(found);
            }
            if asked.ended {
                return None;
            }
            let left = deadline.checked_duration_since(Instant::now())?;
            asked = self
                .changed
                .wait_timeout(asked, left)
                .expect("not poisoned")
                .0;
        }
    }

    fn ended(&self) {
        self.asked.lock().expect("not poisoned").ended = true;
        self.changed.notify_all();
    }
}

impl Pace for Watched<'_> {
    fn may_read(&self) -> Result<(), Paused> {
        let paused = self.app.since_input().is_some_and(|since| since < QUIET);
        let mut asked = self.asked.lock().expect("not poisoned");
        asked.asks.push((Instant::now(), !paused));
        if !paused && asked.input.is_none() && Some(asked.asks.len()) == self.input_at {
            self.app.note_input();
            asked.input = Some(Instant::now());
        }
        self.changed.notify_all();
        if paused { Err(Paused::Input) } else { Ok(()) }
    }
}

/// What a run whose user acts as a batch begins says.
struct Yield {
    /// From the input to the harvest's next ask of its pace.
    took: Duration,
    /// Whether that ask paused it (the batch took less than [`QUIET`]).
    paused: bool,
    /// The walk's and the batches' times before the input.
    batches: Vec<Duration>,
    /// Only where the user kept acting a while ([`yielded`] with `held`):
    /// the process's CPU meanwhile, how soon the harvest read again once
    /// the user stopped, and whether the run then read the root whole.
    held: Option<Held>,
}

struct Held {
    cpu: Option<Duration>,
    over: Duration,
    resumed: Option<Duration>,
    whole: bool,
    read: u64,
}

/// A run over `root`, the user acting as the batch the `input_at`th ask
/// begins: cancelled once the harvest asked its pace again, or, with
/// `held`, the user acting a while longer before leaving it alone, and the
/// run read to its end.
fn yielded(root: &Path, scratch: &Path, input_at: usize, held: bool) -> Result<Yield> {
    let harnessed = Harnessed::new(scratch, &[root])?;
    let pace = Watched::new(&harnessed.app, Some(input_at));
    let cancel = CancelToken::new();
    std::thread::scope(|s| {
        let run = s.spawn(|| {
            let summary = harnessed.run(root, &pace, &cancel);
            pace.ended();
            summary
        });
        let after = pace.wait_for(DEADLINE, Asked::after_input);
        let Some((asked_at, paused)) = after else {
            cancel.cancel();
            let _ = run.join();
            bail!("the harvest did not ask its pace again after the input");
        };
        let (input, batches) = {
            let asked = pace.asked.lock().expect("not poisoned");
            let input = asked.input.expect("stamped");
            (input, asked.batches(Some(input)))
        };
        let took = asked_at - input;
        if !held {
            cancel.cancel();
            let _ = run.join();
            return Ok(Yield {
                took,
                paused,
                batches,
                held: None,
            });
        }
        // The user goes on acting: the harvest stays paused, asking every
        // half second.
        let before = cpu_time();
        let t = Instant::now();
        while t.elapsed() < HELD {
            std::thread::sleep(TYPING);
            harnessed.app.note_input();
        }
        let last = Instant::now();
        let cpu = before.zip(cpu_time()).map(|(b, a)| a.saturating_sub(b));
        let over = t.elapsed();
        let resumed = pace.wait_for(DEADLINE, |asked| {
            asked
                .asks
                .iter()
                .find(|(at, reads)| *reads && *at > last)
                .map(|(at, _)| *at - last)
        });
        let summary = run.join().expect("the run did not panic");
        Ok(Yield {
            took,
            paused,
            batches,
            held: Some(Held {
                cpu,
                over,
                resumed,
                whole: summary.whole,
                read: summary.read,
            }),
        })
    })
}

/// What a run of the harvest over `root`, every file new and no input,
/// says: its time, the process's CPU meanwhile, its summary, and the walk's
/// and each batch's time.
struct Harvested {
    took: Duration,
    cpu: Option<Duration>,
    summary: Summary,
    batches: Vec<Duration>,
}

fn harvested(scratch: &Path, root: &Path) -> Result<Harvested> {
    let harnessed = Harnessed::new(scratch, &[root])?;
    let pace = Watched::new(&harnessed.app, None);
    let cancel = CancelToken::new();
    let cpu = cpu_time();
    let t = Instant::now();
    let summary = harnessed.run(root, &pace, &cancel);
    let took = t.elapsed();
    let cpu = cpu.zip(cpu_time()).map(|(b, a)| a.saturating_sub(b));
    let batches = pace.asked.lock().expect("not poisoned").batches(None);
    Ok(Harvested {
        took,
        cpu,
        summary,
        batches,
    })
}

/// The budgets' measurements, those `want` names: `extract_text_us`,
/// `extract_pdf_us`, `harvest_text_us`, `harvest_yield_us`, in that order
/// (none for what is not wanted, nor a PDF where no helper reads one).
pub fn budgets(root: &Path, runs: usize, want: impl Fn(&str) -> bool) -> [Stat; 4] {
    let none = || Stat::NONE;
    let data = match data(root) {
        Ok(data) => data,
        Err(error) => {
            eprintln!("bench: the harvest's files: {error:#}");
            return [none(), none(), none(), none()];
        }
    };
    let scratch = scratch(root);
    let _ = std::fs::remove_dir_all(&scratch);
    let extract_text = if want("extract_text_us") {
        let files = &data.text_files[..EXTRACTED];
        Stat::of(
            (0..runs)
                .filter_map(|_| {
                    let harnessed = Harnessed::new(&scratch, &[&data.texts]).ok()?;
                    let (took, texts) = extract(&harnessed.app, files);
                    (texts == files.len()).then_some(took).or_else(|| {
                        eprintln!("bench: {texts} of {} files said text", files.len());
                        None
                    })
                })
                .collect(),
        )
    } else {
        none()
    };
    let extract_pdf = if want("extract_pdf_us") && pdf_helper().is_some() {
        Stat::of(
            (0..runs)
                .filter_map(|_| {
                    let harnessed = Harnessed::new(&scratch, &[&data.pdfs]).ok()?;
                    let (took, texts) = extract(&harnessed.app, &data.pdf_files[..1]);
                    (texts == 1).then_some(took)
                })
                .collect(),
        )
    } else {
        none()
    };
    let harvest_text = if want("harvest_text_us") {
        Stat::of(
            (0..runs)
                .filter_map(|_| {
                    let run = harvested(&scratch, &data.texts).ok()?;
                    let all = run.summary.whole && run.summary.read == data.text_files.len() as u64;
                    if !all {
                        eprintln!("bench: the harvest's run: {:?}", run.summary);
                    }
                    all.then_some(run.took)
                })
                .collect(),
        )
    } else {
        none()
    };
    let harvest_yield = if want("harvest_yield_us") {
        Stat::of(
            (0..runs)
                .filter_map(
                    |_| match yielded(&data.large, &scratch, INPUT_AT_ASK, false) {
                        Ok(y) if y.paused => Some(y.took),
                        // The input had passed when the pace was asked
                        // again: the harvest did not pause for it at all.
                        Ok(y) => {
                            eprintln!(
                                "bench: the harvest did not pause: the input was {} ms past",
                                ms(y.took)
                            );
                            None
                        }
                        Err(error) => {
                            eprintln!("bench: the harvest's pause: {error:#}");
                            None
                        }
                    },
                )
                .collect(),
        )
    } else {
        none()
    };
    let _ = std::fs::remove_dir_all(&scratch);
    [extract_text, extract_pdf, harvest_text, harvest_yield]
}

fn emit(v: &serde_json::Value) {
    println!("{v}");
}

/// `skwir-bench harvest`: every measurement `runs` times, as JSON lines.
///
/// # Errors
/// When the files cannot be made.
pub fn report(root: &Path, runs: usize) -> Result<()> {
    let data = data(root)?;
    let scratch = scratch(root);
    let _ = std::fs::remove_dir_all(&scratch);
    let pdf_pages = PDFS * PDF_PAGES;
    let pdf_bytes: u64 = data
        .pdf_files
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .sum();
    emit(&json!({
        "phase": "files",
        "text_files": data.text_files.len(),
        "text_mib": mib(data.text_bytes),
        "pdfs": PDFS,
        "pdf_pages": pdf_pages,
        "pdf_kb": pdf_bytes / 1024,
        "large_files": LARGE,
        "large_mib_each": LARGE_BYTES >> 20,
        "pdf_helper": pdf_helper(),
    }));
    // A thousand text files' text through the providers.
    let files = &data.text_files[..EXTRACTED];
    let bytes: u64 = files
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .sum();
    let mut took = Vec::new();
    for _ in 0..runs {
        let harnessed = Harnessed::new(&scratch, &[&data.texts])?;
        let (t, texts) = extract(&harnessed.app, files);
        if texts != files.len() {
            bail!("{texts} of {} text files said text", files.len());
        }
        took.push(t);
    }
    let best = took.iter().min().copied().unwrap_or_default();
    emit(&json!({
        "phase": "extract_text",
        "files": files.len(),
        "kb": bytes / 1024,
        "runs_ms": took.iter().map(|d| ms(*d)).collect::<Vec<_>>(),
        "files_per_s": (files.len() as f64 / best.as_secs_f64()).round(),
        "mib_per_s": (mib(bytes) / best.as_secs_f64() * 10.0).round() / 10.0,
        "load": load(),
    }));
    // One PDF's text, by the helper.
    if pdf_helper().is_some() {
        let mut took = Vec::new();
        let mut said = 0;
        for _ in 0..runs {
            let harnessed = Harnessed::new(&scratch, &[&data.pdfs])?;
            let (t, texts) = extract(&harnessed.app, &data.pdf_files[..1]);
            said += texts;
            took.push(t);
        }
        // What it said is the PDF's words: its first and its last.
        let harnessed = Harnessed::new(&scratch, &[&data.pdfs])?;
        let text = harnessed
            .app
            .fields
            .get(keys::TEXT, &data.pdf_files[0], &CancelToken::new());
        let pages = Words::new().pages(PDF_PAGES, PDF_LINES);
        let first = pages[0][0].split(' ').next().unwrap_or_default();
        let last = pages[PDF_PAGES - 1][PDF_LINES - 1]
            .rsplit(' ')
            .next()
            .unwrap_or_default();
        let words = match text.as_ref().and_then(Value::as_str) {
            Some(text) => text.trim_start().starts_with(first) && text.trim_end().ends_with(last),
            None => false,
        };
        emit(&json!({
            "phase": "extract_pdf",
            "pages": PDF_PAGES,
            "runs_ms": took.iter().map(|d| ms(*d)).collect::<Vec<_>>(),
            "said_text": said,
            "its_words": words,
            "text_kb": text.as_ref().and_then(Value::as_str).map(|t| t.len() / 1024),
            "load": load(),
        }));
    } else {
        emit(&json!({
            "phase": "extract_pdf",
            "measured": false,
            "why": "no PDF helper beside the bench (cargo build --release -p skwir-pdf-worker)",
        }));
    }
    // Runs of the harvest: the text files, again with their pages dropped
    // from the page cache first, then the PDFs.
    let mut evicted = Vec::new();
    for (phase, root, count, bytes) in [
        (
            "harvest_text",
            &data.texts,
            data.text_files.len(),
            data.text_bytes,
        ),
        (
            "harvest_text_cold",
            &data.texts,
            data.text_files.len(),
            data.text_bytes,
        ),
        ("harvest_pdf", &data.pdfs, data.pdf_files.len(), pdf_bytes),
    ] {
        let cold = phase == "harvest_text_cold";
        if cold && evict(&data.text_files).is_none() {
            emit(&json!({"phase": phase, "measured": false, "why": "no fadvise here"}));
            continue;
        }
        let mut lines = Vec::new();
        for _ in 0..runs {
            if cold {
                evicted.push(evict(&data.text_files));
            }
            lines.push(harvested(&scratch, root)?);
        }
        let best = lines.iter().map(|l| l.took).min().unwrap_or_default();
        // The walk's time first, then the batches'.
        let longest = |l: &Harvested| l.batches.iter().skip(1).max().copied().unwrap_or_default();
        emit(&json!({
            "phase": phase,
            "files": count,
            "runs_ms": lines.iter().map(|l| ms(l.took)).collect::<Vec<_>>(),
            "cpu_ms": lines.iter().map(|l| l.cpu.map(ms)).collect::<Vec<_>>(),
            "read": lines.iter().map(|l| l.summary.read).collect::<Vec<_>>(),
            "unread": lines.iter().map(|l| l.summary.unread).collect::<Vec<_>>(),
            "whole": lines.iter().all(|l| l.summary.whole),
            "files_per_s": (count as f64 / best.as_secs_f64()).round(),
            "mib_per_s": (mib(bytes) / best.as_secs_f64() * 10.0).round() / 10.0,
            "walk_ms": lines.iter().map(|l| l.batches.first().copied().map(ms)).collect::<Vec<_>>(),
            "batches": lines.iter().map(|l| l.batches.len().saturating_sub(1)).collect::<Vec<_>>(),
            "longest_batch_ms": lines.iter().map(|l| ms(longest(l))).collect::<Vec<_>>(),
            "evicted": cold.then(|| std::mem::take(&mut evicted)),
            "load": load(),
        }));
    }
    // The pause after the user's input: as a batch of large files begins
    // (the budget's), as the batch before the checkpoint begins, as a batch
    // of PDFs begins. A batch that takes longer than the quiet is not
    // paused after: the pace finds the input past (`paused` false).
    let mut yields = vec![
        ("yield", &data.large, INPUT_AT_ASK),
        ("yield_checkpoint", &data.texts, INPUT_AT_CHECKPOINT),
    ];
    if pdf_helper().is_some() {
        yields.push(("yield_pdfs", &data.pdfs, INPUT_AT_PDFS));
    }
    for (phase, root, input_at) in yields {
        for run in 0..runs {
            let y = yielded(root, &scratch, input_at, phase == "yield" && run == 0)?;
            let mut line = json!({
                "phase": phase,
                "yield_ms": ms(y.took),
                "paused": y.paused,
                "walk_ms": y.batches.first().copied().map(ms),
                "batches_before": y.batches.len().saturating_sub(1),
                "longest_batch_before_ms": ms(y.batches.iter().skip(1).max().copied().unwrap_or_default()),
                "load": load(),
            });
            if let Some(held) = y.held {
                line["held_s"] = json!(ms(held.over) / 1000.0);
                line["cpu_while_paused_ms"] = json!(held.cpu.map(ms));
                line["cpu_while_paused_percent"] = json!(
                    held.cpu
                        .map(|c| (c.as_secs_f64() / held.over.as_secs_f64() * 1e4).round() / 100.0)
                );
                line["read_again_after_last_input_ms"] = json!(held.resumed.map(ms));
                line["then_whole"] = json!(held.whole);
                line["then_read"] = json!(held.read);
            }
            emit(&line);
        }
    }
    // ADR-093's helper (models) is not built: nothing of it to measure.
    emit(&json!({
        "phase": "model_helper_pss",
        "measured": false,
        "why": "the models' helper (ADR-093) is not built",
    }));
    let _ = std::fs::remove_dir_all(&scratch);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The PDF written by hand is one a reader takes: its offsets point at
    /// its objects, and its text is in its pages' streams.
    #[test]
    fn a_pdf_s_offsets_point_at_its_objects() {
        let pages = Words::new().pages(2, 3);
        let bytes = pdf(&pages);
        // Its header's comment is binary, as a PDF's says it holds some:
        // offsets are of its bytes.
        let after = memchr::memmem::rfind(&bytes, b"startxref\n").unwrap() + 10;
        let tail = std::str::from_utf8(&bytes[after..]).unwrap();
        let at: usize = tail.lines().next().unwrap().parse().unwrap();
        let table = std::str::from_utf8(&bytes[at..]).unwrap();
        assert!(table.starts_with("xref\n0 8\n"), "{table}");
        // Each line of the table is twenty bytes.
        assert_eq!(table.lines().nth(2).unwrap().len() + 1, 20);
        let offsets: Vec<usize> = table
            .lines()
            .skip(3)
            .take(7)
            .map(|line| line[..10].parse().unwrap())
            .collect();
        for (i, offset) in offsets.iter().enumerate() {
            let object = format!("{} 0 obj\n", i + 1);
            assert!(bytes[*offset..].starts_with(object.as_bytes()), "{object}");
        }
        let line = format!("({}) Tj", pages[1][2]);
        assert!(memchr::memmem::find(&bytes, line.as_bytes()).is_some());
    }
}
