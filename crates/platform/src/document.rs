//! On-demand native PDF sessions. A manager thread owns every child and temporary
//! file, so closing a preview never waits or removes files on the UI thread.
//!
//! The manager sleeps in one `select!` over jobs, worker replies and
//! cancellation, like the media session's. Every request carries an id and
//! the worker answers each one once, in order, so a request that was given
//! up on is answered too: its reply is drained, not a reason to restart the
//! worker. A cancelled request tells the worker to stop (`Cancel`, which a
//! search notices at its next page); only a worker that stays busy past a
//! short grace, times out or breaks the protocol is killed and reopened.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use anyhow::Context;
use crossbeam_channel::{Receiver, Sender};
use skwir_core::CancelToken;
use skwir_core::document::{
    DocumentInfo, DocumentPage, DocumentSession, MAX_PAGE_SIZE, MAX_PART_SIDE, MAX_REPLY,
    PIXELS_FILE, SearchHit, WorkerReply, WorkerRequest,
};
use skwir_core::fs::Whereabouts;
use skwir_core::fs::kept_open::WhileOpen;
use skwir_core::words;

use crate::line_channel::LineChannel;
use crate::process::Failure;

/// Worker spawn, library load and the document's first parse.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(15);
/// One page render or one whole-document search.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a document may take to be composed for printing (ADR-111).
const COMPOSE_TIMEOUT: Duration = Duration::from_secs(600);
/// How long an abandoned request may keep the worker busy once it has been
/// told to stop: a page that is being rendered finishes, a search stops at
/// its next page. Longer than that, the worker is restarted.
const ABANDONED_GRACE: Duration = Duration::from_secs(2);

struct Job {
    request: WorkerRequest,
    cancel: CancelToken,
    reply: Sender<anyhow::Result<Response>>,
}
enum Response {
    Page(DocumentPage),
    Matches(Vec<SearchHit>),
    Located(Option<u32>),
    /// Pages' text, a string each (`WorkerRequest::Text`).
    Text(Vec<String>),
    /// A document composed, in the scratch folder, of this many pages.
    Composed(PathBuf, u32),
    /// Pages sent to a printer.
    Printed(u32),
}

pub struct WorkerSession {
    info: DocumentInfo,
    jobs: Sender<Job>,
    /// The file it reads, when that is a PDF (`DocumentSession::pdf`).
    pdf: Option<PathBuf>,
    /// Its helper failed a `Text` request (an older build's knows none):
    /// pages are drawn for their text from then on.
    draws_text: std::sync::atomic::AtomicBool,
}

#[derive(Clone, Copy, Debug)]
pub enum Engine {
    Pdfium,
    Poppler,
    /// Chosen explicitly only: `auto` does not try it (ADR-014).
    Mupdf,
    /// `DjVu` by `DjVuLibre`, the reference library: its worker links it, and
    /// is a package of its own (ADR-061).
    Djvulibre,
    /// `DjVu` by djvu-rs, in Rust: every package carries its worker.
    DjvuRs,
}

impl Engine {
    /// Its value in the engine settings (`documents.backend`,
    /// `djvu.engine`).
    pub fn key(self) -> &'static str {
        match self {
            Engine::Pdfium => "pdfium",
            Engine::Poppler => "poppler",
            Engine::Mupdf => "mupdf",
            Engine::Djvulibre => "djvulibre",
            Engine::DjvuRs => "djvu-rs",
        }
    }

    /// Its name, as the Documents page says it.
    pub fn label(self) -> &'static str {
        match self {
            Engine::Pdfium => "PDFium",
            Engine::Poppler => "Poppler",
            Engine::Mupdf => "MuPDF",
            Engine::Djvulibre => "DjVuLibre",
            Engine::DjvuRs => "djvu-rs",
        }
    }
}

/// The engine's worker executable: its environment override, beside our
/// binary, or on `PATH`. Plugins that require it name this, not the literals.
pub fn worker_path(engine: Engine) -> Option<PathBuf> {
    worker(engine).find()
}

/// The engine's worker.
pub fn worker(engine: Engine) -> crate::process::Worker {
    let (variable, executable) = match engine {
        Engine::Pdfium => ("SKWIR_PDF_WORKER", "skwir-pdf-worker"),
        Engine::Poppler => ("SKWIR_POPPLER_WORKER", "skwir-poppler-worker"),
        Engine::Mupdf => ("SKWIR_MUPDF_WORKER", "skwir-mupdf-worker"),
        Engine::Djvulibre => ("SKWIR_DJVULIBRE_WORKER", "skwir-djvulibre-worker"),
        Engine::DjvuRs => ("SKWIR_DJVU_WORKER", "skwir-djvu-worker"),
    };
    crate::process::Worker {
        variable,
        executable,
    }
}

/// What the manager starts a worker with.
struct Launch {
    executable: PathBuf,
    /// What the worker reads: the document where it is now (a preview's,
    /// moved with it when renamed), or a copy of it.
    pdf: Whereabouts,
    scratch: PathBuf,
    setup: Setup,
    /// Whether it runs isolated where the system can (`sandbox`): always,
    /// but for tests that watch a stand-in worker's process.
    isolate: bool,
}

/// What an engine is told beside the document: `PDFium`'s library, and the
/// pages a reflowable document is laid out into.
#[derive(Clone, Debug, Default)]
pub(crate) struct Setup {
    pub library: Option<PathBuf>,
    pub layout: Option<Layout>,
    /// Only its first page is drawn (a thumbnail): the engine reads no
    /// outline nor labels (`document::FIRST_PAGE`).
    pub first_page: bool,
    /// Other documents it reads, at their own paths, isolated
    /// (`Compose::Append`).
    pub also: Vec<PathBuf>,
}

/// The pages a reflowable document (a book) is laid out into: their size
/// and the size of body text, in points. Only `MuPDF` lays documents out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub em: f32,
}
impl Layout {
    /// Book pages (A5), body text at `text_size` pixels, the reader's own
    /// measure of text: 16 px is 12 pt.
    pub fn book(text_size: Option<f32>) -> Self {
        Self {
            width: 420.,
            height: 595.,
            em: text_size.unwrap_or(16.).clamp(8., 48.) * 0.75,
        }
    }
}

/// A book laid out into pages by `MuPDF`, its text at `text_size` pixels, for
/// the reader: the same session as a PDF's, over pages the engine made.
/// `None` when the `MuPDF` worker is absent. Called on a scheduler worker.
pub fn open_book(
    source: impl Into<Whereabouts>,
    text_size: Option<f32>,
    lifetime: CancelToken,
) -> anyhow::Result<Option<Arc<dyn DocumentSession>>> {
    let source = source.into();
    let setup = Setup {
        library: None,
        layout: Some(Layout::book(text_size)),
        ..Setup::default()
    };
    WorkerSession::open(
        Engine::Mupdf,
        source.clone(),
        source,
        crate::file::memory_dir("skwir-pages-")?,
        setup,
        lifetime,
    )
}

/// `PDFium`'s library as the settings name it, shared by what opens
/// documents (the reader, thumbnails, the requirement's probe), so one
/// change reaches them all. `None`: the one a package carries beside the
/// helper, else the system's (ADR-041).
pub type PdfiumChoice = Arc<parking_lot::RwLock<Option<PathBuf>>>;

/// The `PDFium` library the settings name (`documents.pdfium_library`),
/// kept here for the whole program: the plugin that declares the setting
/// sets it and clears it when turned off, and every `PDFium` helper
/// started without one of its own is told it (`start`), so the reader,
/// thumbnails and printing (its pages composed, Windows' printer) open the
/// same library and no caller can forget it. The platform's because two
/// plugins must agree on it, and neither reads the other's settings.
static PDFIUM: std::sync::LazyLock<PdfiumChoice> = std::sync::LazyLock::new(PdfiumChoice::default);

/// The `PDFium` library the program keeps ([`PDFIUM`]), shared: what the
/// documents plugin fills from its setting.
pub fn pdfium_choice() -> PdfiumChoice {
    Arc::clone(&PDFIUM)
}

/// The library the `PDFium` helper `launch` starts is told: its own, else
/// the one the program keeps; none for another engine's helper.
fn pdfium_library(launch: &Launch) -> Option<PathBuf> {
    let pdfium = || worker_path(Engine::Pdfium).is_some_and(|path| path == launch.executable);
    launch
        .setup
        .library
        .clone()
        .or_else(|| pdfium().then(|| PDFIUM.read().clone()).flatten())
}

/// The engines `auto` tries, in its order: `PDFium` (the one skwir's
/// packages carry), then Poppler. `MuPDF` only when chosen (ADR-014).
pub const AUTO: [Engine; 2] = [Engine::Pdfium, Engine::Poppler];

/// The engines that read `DjVu`, in `auto`'s order: `DjVuLibre` where it is
/// installed, then djvu-rs, which skwir's packages carry (ADR-061).
pub const DJVU_AUTO: [Engine; 2] = [Engine::Djvulibre, Engine::DjvuRs];

/// The document at `source` read by the first of `engines` whose worker
/// there is, for the reader: where it is now, when `source` is
/// [`Whereabouts`] a preview shares. `None` when there is none: an engine
/// gives way to the next only when it is absent, never when it fails on
/// the document (that is the document's error). Called on a scheduler
/// worker.
pub fn open(
    source: impl Into<Whereabouts>,
    engines: &[Engine],
    lifetime: &CancelToken,
) -> anyhow::Result<Option<Arc<dyn DocumentSession>>> {
    let source = source.into();
    for &engine in engines {
        if let Some(session) = WorkerSession::open(
            engine,
            source.clone(),
            source.clone(),
            crate::file::memory_dir("skwir-pages-")?,
            Setup::default(),
            lifetime.clone(),
        )? {
            return Ok(Some(session));
        }
    }
    Ok(None)
}

/// The first page of the PDF at `pdf`, at most `side` pixels on its
/// longer side, drawn by the first of `engines` there is, `PDFium` told
/// `library` when the settings name one: what a thumbnail draws, as the
/// reader would. `None` when no engine is. A session opened for one page
/// and closed. Called on a scheduler worker.
pub fn first_page(
    pdf: &Path,
    side: u32,
    engines: &[Engine],
    library: Option<&Path>,
    cancel: &CancelToken,
) -> anyhow::Result<Option<skwir_core::thumbs::Image>> {
    for &engine in engines {
        let setup = Setup {
            library: library
                .filter(|_| matches!(engine, Engine::Pdfium))
                .map(Path::to_owned),
            first_page: true,
            ..Setup::default()
        };
        let Some(session) = WorkerSession::open(
            engine,
            pdf.to_owned(),
            pdf.to_owned(),
            crate::file::memory_dir("skwir-pages-")?,
            setup,
            cancel.child(),
        )?
        else {
            continue;
        };
        let page = session.render(1, side, cancel)?;
        return Ok(Some(skwir_core::thumbs::Image {
            width: page.width,
            height: page.height,
            rgba: page.into_rgba().into(),
        }));
    }
    Ok(None)
}

/// Write the pages of the PDF at `pdf` as `compose` lists them to `dest`
/// (ADR-111), by `PDFium` (told `library`, else the one the program keeps,
/// [`PDFIUM`]): the one engine that writes PDFs here. It is written in a
/// folder of its own beside `dest`, on the caller's disk (a composed book
/// is as large as the book, never one for memory), then put in its place.
/// How many pages it holds; `None` when `PDFium` is not there. Called on a
/// scheduler worker.
pub fn compose(
    pdf: &Path,
    compose: skwir_core::document::Compose,
    library: Option<&Path>,
    dest: &Path,
    cancel: &CancelToken,
) -> anyhow::Result<Option<u32>> {
    let Some(executable) = worker_path(Engine::Pdfium) else {
        return Ok(None);
    };
    let also = match &compose {
        skwir_core::document::Compose::Append(others) => others.clone(),
        _ => Vec::new(),
    };
    let setup = Setup {
        library: library.map(Path::to_owned),
        also,
        ..Setup::default()
    };
    let beside = dest
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let scratch = tempfile::Builder::new()
        .prefix("compose-")
        .tempdir_in(beside)
        .context(words!(
            document_compose_folder = "a folder to compose the document in",
            note = "What could not be made when pages were joined into a PDF, before the system's reason: a temporary folder beside the result."
        ))?;
    let Some(session) = WorkerSession::start(
        executable,
        pdf.into(),
        pdf.into(),
        scratch,
        setup,
        cancel.child(),
        true,
    )?
    else {
        return Ok(None);
    };
    match session.request(WorkerRequest::Compose(compose), cancel)? {
        Response::Composed(path, pages) => {
            // Moved before the session ends: its folder goes with it.
            std::fs::rename(&path, dest).context(words!(
                document_compose_keep = "keep the composed document",
                note = "What could not be done when pages were joined into a PDF, before the system's reason: putting the result in its place."
            ))?;
            Ok(Some(pages))
        }
        _ => anyhow::bail!("unexpected document reply"),
    }
}

/// Print every page of the PDF at `pdf` on Windows' printer `printer`, its
/// settings `devmode` as the print dialog left them, by `PDFium` drawing
/// each page on the printer (ADR-111), told `library`, else the one the
/// program keeps ([`PDFIUM`]). How many pages it sent; `None` when
/// `PDFium` is not there. Called on a scheduler worker.
pub fn print_on(
    pdf: &Path,
    printer: &str,
    devmode: &[u8],
    title: &str,
    library: Option<&Path>,
    cancel: &CancelToken,
) -> anyhow::Result<Option<u32>> {
    let Some(executable) = worker_path(Engine::Pdfium) else {
        return Ok(None);
    };
    let setup = Setup {
        library: library.map(Path::to_owned),
        ..Setup::default()
    };
    let Some(session) = WorkerSession::start(
        executable,
        pdf.into(),
        pdf.into(),
        crate::file::memory_dir("skwir-print-")?,
        setup,
        cancel.child(),
        true,
    )?
    else {
        return Ok(None);
    };
    let request = WorkerRequest::Print {
        printer: printer.to_owned(),
        devmode: devmode.to_vec(),
        title: title.to_owned(),
    };
    match session.request(request, cancel)? {
        Response::Printed(pages) => Ok(Some(pages)),
        _ => anyhow::bail!("unexpected document reply"),
    }
}

impl WorkerSession {
    /// Called on a scheduler worker. None means the optional worker/library is
    /// absent; malformed or encrypted documents produce an ordinary error.
    /// `pdf` is what its worker reads, `source` the document whose
    /// version the session keeps: the same, or the original of a copy.
    /// Each follows the file shown when it is [`Whereabouts`] a preview
    /// shares (`Held::whereabouts_for_program`), so a worker started again
    /// after a rename reads it where it is.
    pub(crate) fn open(
        engine: Engine,
        pdf: impl Into<Whereabouts>,
        source: impl Into<Whereabouts>,
        scratch: tempfile::TempDir,
        setup: Setup,
        lifetime: CancelToken,
    ) -> anyhow::Result<Option<Arc<dyn DocumentSession>>> {
        let Some(executable) = worker_path(engine) else {
            return Ok(None);
        };
        Self::open_with_worker(
            executable,
            pdf.into(),
            source.into(),
            scratch,
            setup,
            lifetime,
            true,
        )
    }

    fn open_with_worker(
        executable: PathBuf,
        pdf: Whereabouts,
        source: Whereabouts,
        scratch: tempfile::TempDir,
        setup: Setup,
        lifetime: CancelToken,
        isolate: bool,
    ) -> anyhow::Result<Option<Arc<dyn DocumentSession>>> {
        Ok(
            Self::start(executable, pdf, source, scratch, setup, lifetime, isolate)?
                .map(|session| Arc::new(session) as Arc<dyn DocumentSession>),
        )
    }

    /// The session itself: `open_with_worker`'s, for what asks more of it
    /// than a reader does (`compose`).
    fn start(
        executable: PathBuf,
        pdf: Whereabouts,
        source: Whereabouts,
        scratch: tempfile::TempDir,
        setup: Setup,
        lifetime: CancelToken,
        isolate: bool,
    ) -> anyhow::Result<Option<WorkerSession>> {
        // What it reads, kept by the session's scratch folder or the file
        // itself, is a PDF when it says so in its first bytes.
        let read = pdf.now();
        let is_pdf = crate::file::open_regular(&read).is_ok_and(|mut file| {
            let mut magic = [0u8; 5];
            std::io::Read::read_exact(&mut file, &mut magic).is_ok() && &magic == b"%PDF-"
        });
        let (jobs, rx) = crossbeam_channel::unbounded::<Job>();
        let (ready, startup) = crossbeam_channel::bounded(1);
        let cancelled = lifetime.subscribe();
        std::thread::Builder::new()
            .name("skwir-pdf-session".into())
            .spawn(move || {
                // The document its helper reads, kept open while it runs
                // and let go of when a plan takes it (ADR-136).
                let mut open = WhileOpen::new(pdf.clone());
                open.opening(&lifetime);
                let launch = Launch {
                    executable,
                    pdf,
                    scratch: scratch.path().to_owned(),
                    setup,
                    isolate,
                };
                let started = || -> anyhow::Result<(Worker, DocumentInfo)> {
                    let (worker, greeting) = start(&launch, &lifetime)?;
                    match greeting {
                        WorkerReply::Ready(info) if info.pages > 0 => Ok((worker, info)),
                        WorkerReply::Unavailable(message) => Err(Unavailable(message).into()),
                        WorkerReply::Error(message) => anyhow::bail!("{message}"),
                        _ => anyhow::bail!("invalid document worker greeting"),
                    }
                };
                let setup = || -> anyhow::Result<(Worker, DocumentInfo, SessionVersion)> {
                    let version = session_version(&source.now())?;
                    // An engine without its library is no failure of
                    // its helper: the next engine is tried.
                    let (worker, info) = started().map_err(|error| {
                        if error.is::<Unavailable>() {
                            error
                        } else {
                            crate::process::explain(&launch.executable, &lifetime, error)
                        }
                    })?;
                    Ok((worker, info, version))
                };
                match setup() {
                    Ok((worker, info, version)) => {
                        if ready.send(Ok(info)).is_ok() {
                            Manager {
                                launch,
                                source,
                                version,
                                lifetime,
                                worker: Some(worker),
                                open,
                            }
                            .run(&rx);
                        }
                    }
                    Err(error) => {
                        let _ = ready.send(Err(error));
                    }
                }
                // The manager dropped its worker (kill and reap) on this
                // thread; only now is the scratch directory removed.
                drop(scratch);
            })?;
        crossbeam_channel::select! {
            recv(startup) -> verdict => match verdict {
                Ok(Ok(info)) => Ok(Some(Self {
                    info,
                    jobs,
                    pdf: is_pdf.then_some(read),
                    draws_text: std::sync::atomic::AtomicBool::new(false),
                })),
                Ok(Err(error)) if error.is::<Unavailable>() => Ok(None),
                Ok(Err(error)) => Err(error),
                Err(_) => anyhow::bail!(words!(
                    document_worker_stopped = "document worker stopped during startup",
                    note = "Why a PDF or another document could not be opened: the program that reads it stopped before it was ready."
                )),
            },
            recv(cancelled.receiver()) -> _ => anyhow::bail!("document open cancelled"),
        }
    }

    fn request(&self, request: WorkerRequest, cancel: &CancelToken) -> anyhow::Result<Response> {
        anyhow::ensure!(!cancel.is_cancelled(), "document request cancelled");
        let (reply, rx) = crossbeam_channel::bounded(1);
        self.jobs
            .send(Job {
                request,
                cancel: cancel.clone(),
                reply,
            })
            .context("document session closed")?;
        let cancelled = cancel.subscribe();
        crossbeam_channel::select! {
            recv(rx) -> result => result.unwrap_or_else(|_| anyhow::bail!("document session closed")),
            recv(cancelled.receiver()) -> _ => anyhow::bail!("document request cancelled"),
        }
    }
}

/// The worker says its library is missing: `auto` tries the next engine.
#[derive(Debug)]
struct Unavailable(String);
impl std::fmt::Display for Unavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unavailable: {}", self.0)
    }
}
impl std::error::Error for Unavailable {}

impl DocumentSession for WorkerSession {
    fn info(&self) -> &DocumentInfo {
        &self.info
    }
    fn pdf(&self) -> Option<&Path> {
        self.pdf.as_deref()
    }
    /// The helpers draw at the scale asked (`PDFium`, Poppler, `MuPDF`,
    /// `DjVuLibre`), or keep what a page decoded for its next drawing
    /// (djvu-rs).
    fn draws_small_quickly(&self) -> bool {
        true
    }
    fn draws_parts(&self) -> bool {
        true
    }
    fn render(&self, page: u32, side: u32, cancel: &CancelToken) -> anyhow::Result<DocumentPage> {
        match self.request(
            WorkerRequest::Render {
                page,
                side,
                part: None,
            },
            cancel,
        )? {
            Response::Page(page) => {
                anyhow::ensure!(page.part.is_none(), "the helper drew a part of the page");
                Ok(page)
            }
            Response::Matches(_)
            | Response::Located(_)
            | Response::Text(_)
            | Response::Composed(..)
            | Response::Printed(_) => {
                anyhow::bail!("unexpected document search result")
            }
        }
    }
    /// The helpers draw the part alone, at the scale asked (ADR-147).
    fn render_part(
        &self,
        page: u32,
        side: u32,
        part: skwir_core::document::Part,
        cancel: &CancelToken,
    ) -> anyhow::Result<DocumentPage> {
        match self.request(
            WorkerRequest::Render {
                page,
                side,
                part: Some(part),
            },
            cancel,
        )? {
            // A helper that knows no part (one older than the reader) draws
            // the page whole: shown as the part, it would be the whole page
            // squeezed into the part's place.
            Response::Page(page) => {
                anyhow::ensure!(page.part.is_some(), "the helper drew no part of the page");
                Ok(page)
            }
            Response::Matches(_)
            | Response::Located(_)
            | Response::Text(_)
            | Response::Composed(..)
            | Response::Printed(_) => {
                anyhow::bail!("unexpected document search result")
            }
        }
    }
    fn search(&self, query: &str, cancel: &CancelToken) -> anyhow::Result<Vec<SearchHit>> {
        anyhow::ensure!(
            query.len() <= 4096,
            words!(
                document_search_too_long = "search query exceeds limit",
                note = "Why a search in a PDF's text was not run: what was typed is too long."
            )
        );
        match self.request(
            WorkerRequest::Search {
                query: query.into(),
            },
            cancel,
        )? {
            Response::Matches(hits) => Ok(hits),
            Response::Page(_)
            | Response::Located(_)
            | Response::Text(_)
            | Response::Composed(..)
            | Response::Printed(_) => {
                anyhow::bail!("unexpected document reply")
            }
        }
    }
    fn locate(&self, text: &str, near: u32, cancel: &CancelToken) -> anyhow::Result<Option<u32>> {
        anyhow::ensure!(
            text.len() <= 4096,
            words!(
                document_locate_too_long = "text to locate exceeds limit",
                note = "Why a passage of a document was not looked for in its pages: the passage is too long."
            )
        );
        match self.request(
            WorkerRequest::Locate {
                text: text.into(),
                near,
            },
            cancel,
        )? {
            Response::Located(page) => Ok(page.filter(|page| (1..=self.info.pages).contains(page))),
            Response::Page(_)
            | Response::Matches(_)
            | Response::Text(_)
            | Response::Composed(..)
            | Response::Printed(_) => {
                anyhow::bail!("unexpected document reply")
            }
        }
    }
    /// Read by the helper without drawing the pages: a page each from the
    /// first asked, as many as its answer carries (`TEXT_RUN` at most).
    /// Where the helper fails it (an older build's exits on it, one past
    /// the deadline is stopped), pages are drawn for their text from then
    /// on, a page at a time, as before.
    fn text(
        &self,
        pages: std::ops::RangeInclusive<u32>,
        cancel: &CancelToken,
    ) -> anyhow::Result<Vec<String>> {
        use std::sync::atomic::Ordering;
        let first = *pages.start();
        let last = (*pages.end())
            .min(self.info.pages)
            .min(first.saturating_add(skwir_core::document::TEXT_RUN - 1));
        if first == 0 || first > last {
            return Ok(Vec::new());
        }
        if !self.draws_text.load(Ordering::Acquire) {
            match self.request(WorkerRequest::Text { first, last }, cancel) {
                Ok(Response::Text(mut text)) => {
                    text.truncate((last - first + 1) as usize);
                    return Ok(text);
                }
                Ok(
                    Response::Page(_)
                    | Response::Matches(_)
                    | Response::Located(_)
                    | Response::Composed(..)
                    | Response::Printed(_),
                ) => anyhow::bail!("unexpected document reply"),
                Err(error) if cancel.is_cancelled() => return Err(error),
                Err(error) => {
                    tracing::debug!(%error, "pages drawn for their text: the helper read none alone");
                    self.draws_text.store(true, Ordering::Release);
                }
            }
        }
        skwir_core::document::text_drawn(self, first..=last, cancel)
    }
}

pub(crate) type FileVersion = (u64, SystemTime, Option<SystemTime>);
/// Size, modification and change time (`fs::stat::changed`, which Windows
/// answers too): what a preview's cache keys what it made of a file by,
/// which a change of anything said of the file only makes again.
pub(crate) fn file_version(path: &Path) -> anyhow::Result<FileVersion> {
    let m = path.metadata()?;
    let changed = skwir_core::fs::stat::changed(path, &m);
    Ok((m.len(), m.modified()?, changed))
}

/// The version of the document a session reads: its size and time
/// modified, as what a preview holds takes it (ADR-101, `Held`). Never
/// its change time, which a tag written as an attribute, a mode changed
/// or a rename moves without a byte of it changing (ADR-162, amended):
/// the next page would be refused as another version's.
type SessionVersion = (u64, SystemTime);

fn session_version(path: &Path) -> anyhow::Result<SessionVersion> {
    let m = path.metadata()?;
    Ok((m.len(), m.modified()?))
}

/// The session's manager thread: the one owner of the worker process.
struct Manager {
    launch: Launch,
    /// The document whose version is kept, where it is now.
    source: Whereabouts,
    version: SessionVersion,
    lifetime: CancelToken,
    worker: Option<Worker>,
    /// The document as its worker keeps it open: a plan that takes it
    /// ends the worker, and the next request waits for the plan to end.
    open: WhileOpen,
}

impl Manager {
    fn run(mut self, jobs: &Receiver<Job>) {
        let cancelled = self.lifetime.subscribe();
        loop {
            // No worker, no document open: a plan does not wait for one.
            if self.worker.is_none() {
                self.open.closed();
            }
            let asked = self.open.asked();
            // Replies to requests given up on arrive while idle too: take
            // them as they come, so the worker is never stuck writing one.
            let idle = self
                .worker
                .as_ref()
                .map_or_else(crossbeam_channel::never, |w| w.channel.replies().clone());
            crossbeam_channel::select! {
                recv(jobs) -> job => {
                    let Ok(job) = job else { break };
                    let result = self.handle(&job);
                    let _ = job.reply.send(result);
                }
                recv(idle) -> reply => {
                    if let Some(worker) = &mut self.worker && worker.accept(reply).is_err() {
                        self.worker = None;
                    }
                }
                // A plan takes the document: the worker ends (killed and
                // reaped), and so its file is closed.
                recv(asked) -> _ => {
                    self.worker = None;
                    self.open.closed();
                }
                recv(cancelled.receiver()) -> _ => break,
            }
        }
    }

    fn handle(&mut self, job: &Job) -> anyhow::Result<Response> {
        let cancel = job.cancel.linked(&self.lifetime);
        anyhow::ensure!(!cancel.is_cancelled(), "document request cancelled");
        self.unchanged()?;
        let reply = match self.exchange(&job.request, &cancel) {
            Ok(reply) => reply,
            Err(Failure::Cancelled) => anyhow::bail!("document request cancelled"),
            Err(Failure::Broken(error)) => {
                // Timed out, exited or broke the protocol: a new one serves
                // the next request.
                self.worker = None;
                return Err(crate::process::explain(
                    &self.launch.executable,
                    &cancel,
                    error,
                ));
            }
        };
        self.unchanged()?;
        self.read(reply)
            .map_err(|error| crate::process::explain(&self.launch.executable, &cancel, error))
    }

    /// What the helper answered a request, as a response.
    fn read(&self, reply: WorkerReply) -> anyhow::Result<Response> {
        match reply {
            WorkerReply::Page {
                content,
                width,
                height,
                order,
                part,
            } => {
                // A page whole within what a page may hold (a tall one past
                // `MAX_SIDE`, ADR-147), a part of one within as much: never
                // more pixels than a square page at `MAX_SIDE`, the bound an
                // engine draws a part within (`Part::drawn`).
                anyhow::ensure!(
                    width > 0
                        && height > 0
                        && width <= MAX_PART_SIDE
                        && height <= MAX_PART_SIDE
                        && u64::from(width) * u64::from(height)
                            <= skwir_core::document::MAX_PAGE_PIXELS,
                    "invalid document bitmap size"
                );
                anyhow::ensure!(
                    part.is_none_or(|part| {
                        [part.left, part.top, part.right, part.bottom]
                            .iter()
                            .all(|share| share.is_finite() && (0. ..=1.).contains(share))
                            && part.left < part.right
                            && part.top < part.bottom
                    }),
                    "invalid document part"
                );
                anyhow::ensure!(
                    [content.width, content.height]
                        .iter()
                        .all(|side| side.is_finite() && *side > 0. && *side <= MAX_PAGE_SIZE),
                    "invalid document page size"
                );
                let bytes = u64::from(width) * u64::from(height) * 4;
                // Read as a file, no more than the page: the worker reads
                // an untrusted document, and what it leaves could be a pipe.
                let pixels = self.launch.scratch.join(PIXELS_FILE);
                let read = crate::file::read_regular(&pixels, bytes)?;
                // Read: emptied, so a page kept in memory (`memory_dir`) is
                // not held twice until the next.
                if let Ok(file) = std::fs::OpenOptions::new().write(true).open(&pixels) {
                    let _ = file.set_len(0);
                }
                anyhow::ensure!(read.len() as u64 == bytes, "invalid document bitmap length");
                Ok(Response::Page(DocumentPage {
                    width,
                    height,
                    pixels: read,
                    order,
                    content: Arc::new(content),
                    part,
                }))
            }
            WorkerReply::Matches(hits) => Ok(Response::Matches(hits)),
            WorkerReply::Located(page) => Ok(Response::Located(page)),
            WorkerReply::Text(pages) => Ok(Response::Text(pages)),
            WorkerReply::Printed { pages } => Ok(Response::Printed(pages)),
            WorkerReply::Composed { pages } => Ok(Response::Composed(
                self.launch
                    .scratch
                    .join(skwir_core::document::COMPOSED_FILE),
                pages,
            )),
            // A page the worker could not render is that page's error; the
            // worker itself is fine and keeps the document open.
            WorkerReply::Error(message) | WorkerReply::Unavailable(message) => {
                anyhow::bail!("{message}")
            }
            WorkerReply::Ready(_) => anyhow::bail!("unexpected document greeting"),
        }
    }

    fn unchanged(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            session_version(&self.source.now())? == self.version,
            words!(
                document_changed = "document changed; reopen the preview",
                note = "Why a page of a document is not shown: the file was rewritten since it was opened."
            )
        );
        Ok(())
    }

    /// Send `request` and wait for its reply, starting a worker if there is
    /// none and replacing one that stays busy with an abandoned request.
    fn exchange(
        &mut self,
        request: &WorkerRequest,
        cancel: &CancelToken,
    ) -> Result<WorkerReply, Failure> {
        let cancelled = cancel.subscribe();
        if let Some(worker) = &mut self.worker
            && worker.busy()
        {
            let grace = crossbeam_channel::after(ABANDONED_GRACE);
            match worker.settle(&cancelled, &grace) {
                Ok(()) => {}
                Err(Failure::Cancelled) => return Err(Failure::Cancelled),
                Err(Failure::Broken(_)) => self.worker = None,
            }
        }
        if self.worker.is_none() {
            // Opened again once a plan that took it has ended.
            self.open.opening(cancel);
            let (worker, greeting) = start(&self.launch, cancel).map_err(|error| {
                if cancel.is_cancelled() {
                    Failure::Cancelled
                } else {
                    Failure::Broken(error)
                }
            })?;
            if !matches!(greeting, WorkerReply::Ready(_)) {
                return Err(Failure::Broken(
                    words!(
                        document_reopen = "the document worker was started again but did not open the document",
                        note = "Why a page of a document is not shown: the program that reads it was started again and did not open it."
                    )
                    .into(),
                ));
            }
            self.worker = Some(worker);
        }
        // A plan that takes the document cancels the request in flight.
        let cancel = self.open.linked(cancel);
        let cancelled = cancel.subscribe();
        let worker = self.worker.as_mut().expect("started above");
        let id = worker.send(request).map_err(Failure::Broken)?;
        // Writing a document of thousands of pages takes longer than a page.
        let deadline = crossbeam_channel::after(
            if matches!(
                request,
                WorkerRequest::Compose(_) | WorkerRequest::Print { .. }
            ) {
                COMPOSE_TIMEOUT
            } else {
                REQUEST_TIMEOUT
            },
        );
        match worker.wait(id, &cancelled, &deadline) {
            Err(Failure::Cancelled) => {
                // Tell the worker to stop; its answers are drained later.
                if worker.send(&WorkerRequest::Cancel).is_err() {
                    self.worker = None;
                }
                Err(Failure::Cancelled)
            }
            other => other,
        }
    }
}

/// The document's worker, as the manager talks to it.
type Worker = crate::process::Helper<WorkerReply>;

/// Start a worker for `launch`: it and its greeting.
fn start(launch: &Launch, cancel: &CancelToken) -> anyhow::Result<(Worker, WorkerReply)> {
    anyhow::ensure!(!cancel.is_cancelled(), "document open cancelled");
    // `PDFium`'s library: the one asked, else the one the settings name
    // (`PDFIUM`), for every `PDFium` helper started.
    let library = pdfium_library(launch);
    // Where the document is now: renamed since the session began, it is
    // read there.
    let pdf = launch.pdf.now();
    // A document is a file nobody vouched for: its engine runs isolated
    // where the system can (ADR-041), as skwir's other helpers on such
    // files do, reading its own folder (where a package carries
    // PDFium) and the library the settings name.
    let run = if launch.isolate {
        let mut readable: Vec<&Path> = launch.executable.parent().into_iter().collect();
        readable.extend(library.as_deref());
        readable.extend(launch.setup.also.iter().map(PathBuf::as_path));
        crate::sandbox::untrusted_reading(
            &launch.executable,
            &pdf,
            &launch.scratch,
            crate::sandbox::Otherwise::Run,
            &readable,
        )?
    } else {
        crate::sandbox::plain(&launch.executable, &pdf, &launch.scratch)
    };
    let mut command = run.command;
    // Run as it is (no sandbox here), a document whose path is no
    // UTF-8 is named by a link in the session's own folder: an engine
    // (MuPDF) takes its path as text, and refused it.
    #[cfg(unix)]
    let input = if run.isolated || run.input.to_str().is_some() {
        run.input.clone()
    } else {
        let inside = crate::sandbox::inside_name(&run.input);
        let name = Path::new(&inside).file_name().unwrap_or_default();
        let link = run.work.join(name);
        if std::fs::symlink_metadata(&link).is_err() {
            std::os::unix::fs::symlink(&run.input, &link)?;
        }
        link
    };
    #[cfg(not(unix))]
    let input = run.input.clone();
    command.arg(&input).arg(&run.work);
    if let Some(Layout { width, height, em }) = launch.setup.layout {
        command.arg(format!("--layout={width},{height},{em}"));
    }
    if launch.setup.first_page {
        command.arg(skwir_core::document::FIRST_PAGE);
    }
    if let Some(library) = &library {
        command.env("SKWIR_PDFIUM_LIBRARY", library);
    }
    let mut worker = Worker::saying(
        LineChannel::spawn(&mut command, MAX_REPLY, "skwir-pdf")?,
        "document worker",
        crate::process::Says {
            exited: || {
                words!(
                    document_worker_exited = "document worker exited unexpectedly",
                    note = "Why a page of a PDF or another document is not shown: the program that reads it stopped."
                )
            },
            timed_out: || {
                words!(
                    document_worker_timed_out = "document worker timed out",
                    note = "Why a page of a PDF or another document is not shown: the program that reads it took too long."
                )
            },
        },
    );
    let cancelled = cancel.subscribe();
    let deadline = crossbeam_channel::after(STARTUP_TIMEOUT);
    match worker.wait(0, &cancelled, &deadline) {
        Ok(greeting) => Ok((worker, greeting)),
        Err(Failure::Cancelled) => anyhow::bail!("document open cancelled"),
        // Its library is not there: the engine is not installed, and
        // one chosen automatically gives way to the next.
        Err(Failure::Broken(_)) if worker.channel.missing_runtime() => {
            Err(Unavailable("the engine's library is missing".into()).into())
        }
        Err(Failure::Broken(error)) => Err(error),
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    fn wait_until(mut condition: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while !condition() {
            assert!(Instant::now() < deadline, "worker condition timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    struct Fixture {
        _root: tempfile::TempDir,
        scratch: PathBuf,
        source: PathBuf,
        /// Where the session reads it, as a preview shares it.
        at: Whereabouts,
        lifetime: CancelToken,
        session: Option<Arc<dyn DocumentSession>>,
    }
    impl Fixture {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let source = root.path().join("Synthetic document.pdf");
            std::fs::write(&source, b"synthetic").unwrap();
            let executable = root.path().join("worker");
            let shell = crate::process::required("sh").unwrap();
            // Answers every request once, in order, with the request's id;
            // "slow" takes a moment, "hang" never finishes.
            let script = format!(
                concat!(
                    "#!{}\n",
                    "printf '%s' \"$$\" > \"$2/pid\"\n",
                    "printf '%s' \"$1\" > \"$2/input\"\n",
                    "printf '%s\\n' '{{\"id\":0,\"body\":{{\"Ready\":{{\"pages\":3,\"outlines\":[]}}}}}}'\n",
                    "while IFS= read -r line; do\n",
                    " id=${{line#*\\\"id\\\":}}; id=${{id%%,*}}\n",
                    " case \"$line\" in\n",
                    " *hang*) touch \"$2/requested\"; sleep 30;;\n",
                    " *slow*) touch \"$2/requested\"; sleep 0.3; printf '{{\"id\":%s,\"body\":{{\"Matches\":[]}}}}\\n' \"$id\";;\n",
                    " *Cancel*) printf '{{\"id\":%s,\"body\":{{\"Error\":\"cancelled\"}}}}\\n' \"$id\";;\n",
                    " *) printf '{{\"id\":%s,\"body\":{{\"Matches\":[]}}}}\\n' \"$id\";;\n",
                    " esac\n",
                    "done\n"
                ),
                shell.display()
            );
            std::fs::write(&executable, script).unwrap();
            std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let scratch_path = scratch.path().to_owned();
            let lifetime = CancelToken::new();
            let at = Whereabouts::from(source.as_path());
            let session = WorkerSession::open_with_worker(
                executable,
                at.clone(),
                at.clone(),
                scratch,
                Setup::default(),
                lifetime.clone(),
                // It reports its process id, which isolation renumbers.
                false,
            )
            .unwrap()
            .unwrap();
            Self {
                _root: root,
                source,
                at,
                scratch: scratch_path,
                lifetime,
                session: Some(session),
            }
        }
        fn pid(&self) -> u32 {
            std::fs::read_to_string(self.scratch.join("pid"))
                .unwrap()
                .parse()
                .unwrap()
        }
    }

    /// Run as it is, a worker is handed a document whose path is no UTF-8
    /// by a link of a UTF-8 name: `MuPDF` takes its path as text.
    #[test]
    fn a_document_named_in_no_utf8_is_handed_by_a_link() {
        use std::os::unix::ffi::OsStrExt;
        let helpers = tempfile::tempdir().unwrap();
        let documents = tempfile::tempdir().unwrap();
        let source = documents
            .path()
            .join(std::ffi::OsStr::from_bytes(b"caf\xe9 report.pdf"));
        std::fs::write(&source, b"%PDF synthetic").unwrap();
        let executable = helpers.path().join("worker");
        let shell = crate::process::required("sh").unwrap();
        let script = format!(
            concat!(
                "#!{shell}\n",
                "printf '%s' \"$1\" > \"$2/args\"\n",
                "head -c 4 \"$1\" > \"$2/read\"\n",
                "printf '%s\\n' '{{\"id\":0,\"body\":{{\"Ready\":{{\"pages\":1,\"outlines\":[]}}}}}}'\n",
                "while IFS= read -r line; do :; done\n"
            ),
            shell = shell.display(),
        );
        std::fs::write(&executable, script).unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let scratch_path = scratch.path().to_owned();
        let session = WorkerSession::open_with_worker(
            executable,
            source.as_path().into(),
            source.into(),
            scratch,
            Setup::default(),
            CancelToken::new(),
            false,
        )
        .unwrap()
        .unwrap();
        let read = |name: &str| std::fs::read_to_string(scratch_path.join(name)).unwrap();
        assert_eq!(
            read("args"),
            scratch_path.join("document.pdf").to_str().unwrap()
        );
        assert_eq!(read("read"), "%PDF");
        drop(session);
    }

    #[test]
    fn a_worker_reads_its_document_isolated_and_nothing_else() {
        if !crate::sandbox::available() {
            eprintln!("bubblewrap cannot isolate here");
            return;
        }
        let helpers = tempfile::tempdir().unwrap();
        let documents = tempfile::tempdir().unwrap();
        let source = documents.path().join("A report’s [draft].pdf");
        std::fs::write(&source, b"%PDF synthetic").unwrap();
        // Beside the document, as anything of the user's is.
        let private = documents.path().join("private.txt");
        std::fs::write(&private, "not for the worker").unwrap();
        let executable = helpers.path().join("worker");
        let shell = crate::process::required("sh").unwrap();
        let script = format!(
            concat!(
                "#!{shell}\n",
                "printf '%s %s' \"$1\" \"$2\" > \"$2/args\"\n",
                "head -c 4 \"$1\" > \"$2/read\"\n",
                "cat '{private}' > \"$2/private\" 2>/dev/null\n",
                "printf '%s\\n' '{{\"id\":0,\"body\":{{\"Ready\":{{\"pages\":1,\"outlines\":[]}}}}}}'\n",
                "while IFS= read -r line; do :; done\n"
            ),
            shell = shell.display(),
            private = private.display(),
        );
        std::fs::write(&executable, script).unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let scratch_path = scratch.path().to_owned();
        let session = WorkerSession::open_with_worker(
            executable,
            source.as_path().into(),
            source.into(),
            scratch,
            Setup::default(),
            CancelToken::new(),
            true,
        )
        .unwrap()
        .unwrap();
        assert_eq!(session.info().pages, 1);
        let read = |name: &str| std::fs::read_to_string(scratch_path.join(name)).unwrap();
        assert_eq!(read("args"), "/input/document.pdf /work");
        assert_eq!(read("read"), "%PDF");
        assert_eq!(
            read("private"),
            "",
            "a file beside the document stays out of reach"
        );
        drop(session);
    }

    /// A plan that takes the document (ADR-136) cancels the request in
    /// flight and ends the worker before it goes on: Windows refuses to
    /// remove a file an engine keeps open. The next request waits for the
    /// plan to end, then opens it again in a new worker.
    #[test]
    fn a_plan_taking_the_document_ends_its_worker_first() {
        use skwir_core::fs::kept_open::let_go_of;
        use skwir_core::op::PlanId;
        let fixture = Fixture::new();
        let first = fixture.pid();
        let session = Arc::clone(fixture.session.as_ref().unwrap());
        let asking = Arc::clone(&session);
        let hung = std::thread::spawn(move || asking.search("hang", &CancelToken::new()));
        wait_until(|| fixture.scratch.join("requested").exists());
        let started = Instant::now();
        let source = fixture.source.clone();
        let taking = let_go_of(
            PlanId(u64::MAX - 3),
            |path| path == source,
            Duration::from_secs(5),
        );
        assert_eq!(taking.count(), 1);
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "closed, not waited out"
        );
        assert!(
            !Path::new(&format!("/proc/{first}")).exists(),
            "reaped before the plan goes on"
        );
        assert!(
            hung.join().unwrap().is_err(),
            "the request in flight cancelled"
        );
        let asking = Arc::clone(&session);
        let (done, answered) = crossbeam_channel::bounded(1);
        std::thread::spawn(move || {
            let _ = done.send(asking.search("after", &CancelToken::new()).is_ok());
        });
        assert!(
            answered.recv_timeout(Duration::from_millis(200)).is_err(),
            "waits for the plan to end"
        );
        drop(taking);
        assert_eq!(answered.recv_timeout(Duration::from_secs(5)), Ok(true));
        assert_ne!(fixture.pid(), first, "a new worker");
    }

    #[test]
    fn closing_or_disabling_reaps_idle_worker_and_removes_scratch() {
        for disable in [false, true] {
            let mut fixture = Fixture::new();
            let pid = fixture.pid();
            if disable {
                fixture.lifetime.cancel();
            } else {
                drop(fixture.session.take());
            }
            wait_until(|| {
                !Path::new(&format!("/proc/{pid}")).exists() && !fixture.scratch.exists()
            });
            if let Some(session) = &fixture.session {
                assert!(session.search("needle", &CancelToken::new()).is_err());
            }
        }
    }

    /// Cancel `query` once the worker has it, and return the error.
    fn cancel_search(fixture: &Fixture, query: &'static str) -> String {
        let session = fixture.session.as_ref().unwrap().clone();
        let token = CancelToken::new();
        let cancelled = token.clone();
        let request = std::thread::spawn(move || session.search(query, &cancelled));
        wait_until(|| fixture.scratch.join("requested").exists());
        token.cancel();
        request.join().unwrap().unwrap_err().to_string()
    }

    #[test]
    fn a_cancelled_request_is_drained_and_the_worker_kept() {
        let fixture = Fixture::new();
        let pid = fixture.pid();
        assert!(cancel_search(&fixture, "slow").contains("cancelled"));
        let session = fixture.session.as_ref().unwrap();
        for _ in 0..3 {
            assert!(
                session
                    .search("needle", &CancelToken::new())
                    .unwrap()
                    .is_empty()
            );
        }
        assert_eq!(fixture.pid(), pid, "the document stayed open");
    }

    #[test]
    fn a_worker_stuck_on_an_abandoned_request_is_replaced() {
        let fixture = Fixture::new();
        let original_pid = fixture.pid();
        assert!(cancel_search(&fixture, "hang").contains("cancelled"));
        assert!(
            fixture
                .session
                .as_ref()
                .unwrap()
                .search("needle", &CancelToken::new())
                .unwrap()
                .is_empty()
        );
        wait_until(|| !Path::new(&format!("/proc/{original_pid}")).exists());
        assert_ne!(fixture.pid(), original_pid);
    }

    /// What changes no byte of the document moves its change time alone
    /// (a mode changed here, as a tag written as an attribute does): the
    /// same version, its next request answered (ADR-162, amended).
    #[test]
    fn a_change_time_moved_alone_is_the_same_version() {
        let fixture = Fixture::new();
        let changed = || {
            let meta = std::fs::metadata(&fixture.source).unwrap();
            skwir_core::fs::stat::changed(&fixture.source, &meta)
        };
        let before = changed();
        // Changed again until it shows: the time is counted in ticks.
        let mut mode = 0o600;
        wait_until(|| {
            std::fs::set_permissions(&fixture.source, std::fs::Permissions::from_mode(mode))
                .unwrap();
            mode ^= 0o040;
            changed() != before
        });
        let session = fixture.session.as_ref().unwrap();
        assert!(
            session
                .search("needle", &CancelToken::new())
                .unwrap()
                .is_empty()
        );
    }

    /// A document renamed while it is shown, the preview following it
    /// (`Held::moved_to`): its next request is answered, the change time a
    /// rename moves no rewrite; a worker started again opens it under its
    /// new name; rewritten there, it is another version.
    #[test]
    fn a_session_follows_its_document_renamed() {
        let fixture = Fixture::new();
        let session = fixture.session.as_ref().unwrap();
        let renamed = fixture.source.with_file_name("Renamed – l'été [v2].pdf");
        std::fs::rename(&fixture.source, &renamed).unwrap();
        fixture.at.moved_to(renamed.clone());
        assert!(
            session
                .search("needle", &CancelToken::new())
                .unwrap()
                .is_empty()
        );
        let first = fixture.pid();
        assert!(cancel_search(&fixture, "hang").contains("cancelled"));
        assert!(
            session
                .search("needle", &CancelToken::new())
                .unwrap()
                .is_empty()
        );
        wait_until(|| fixture.pid() != first);
        assert_eq!(
            std::fs::read_to_string(fixture.scratch.join("input")).unwrap(),
            renamed.to_str().unwrap()
        );
        std::fs::write(&renamed, b"changed synthetic document").unwrap();
        let error = session.search("needle", &CancelToken::new()).unwrap_err();
        assert!(error.to_string().contains("document changed"));
    }

    #[test]
    fn source_change_invalidates_session() {
        let fixture = Fixture::new();
        std::fs::write(&fixture.source, b"changed synthetic document").unwrap();
        let error = fixture
            .session
            .as_ref()
            .unwrap()
            .search("needle", &CancelToken::new())
            .unwrap_err();
        assert!(error.to_string().contains("document changed"));
    }
}
