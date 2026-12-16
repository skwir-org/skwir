//! What a file is printed as (ADR-111): the PDF it is, or the one its
//! preview's reader reads (an office document converted), else a PDF the
//! print helper makes of what its preview shows: its provider's
//! inspection, its pages drawn, a picture, a drawing, its text. Then the
//! pages chosen, in the order and on the sides chosen.
//!
//! A booklet is bound on the edge asked (`Booklet::bound`), else as the
//! document reads (`Whole::reads`): as it says it reads (a PDF's
//! `/ViewerPreferences /Direction`, a book's page progression, HTML's
//! `dir`), else, what Skwir lays out itself, as its text tells (`told`);
//! else on the left. The window's language is never asked: a Hebrew book
//! is bound on the right in an English window, an English one on the left
//! in any.
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use skwir_core::App;
use skwir_core::cancel::CancelToken;
use skwir_core::direction::Direction;
use skwir_core::document::Compose;
use skwir_core::inspection::{InspectRequest, InspectionKind, Picture};
use skwir_core::op::EntryRef;
use skwir_core::preview::{HeldSlot, PreviewRequest};
use skwir_core::print::{self as paper, Face, Job, PageSet, Pages, Paper, Part};
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_platform::print_job::{self, Roles};
use skwir_platform::process::Follow;

/// The pages of a document drawn as pictures are drawn this large on
/// their longer side: the most the readers draw (`document::MAX_SIDE`),
/// about 350 dpi on A4.
const PAGE_SIDE: u32 = skwir_core::document::MAX_SIDE;

/// What the preview shows of the file besides the file: the page it is on
/// (from 1), what is selected in it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shown {
    pub page: Option<u32>,
    pub selection: Option<String>,
}

/// How what is printed is laid out and which of it.
#[derive(Clone, Debug)]
pub(crate) struct Layout {
    pub paper: Paper,
    /// The pages of the document, chosen in Skwir's dialog.
    pub pages: Pages,
    /// What the system's dialog chose of what is sent, its sides once
    /// folded: all of it unless its range was changed there (Skwir hands
    /// it all, and offers no current page or selection there).
    pub sent: Pages,
    pub page_set: PageSet,
    pub reverse: bool,
    /// Each page drawn at this of its size about its middle (1 as it
    /// is): the system's dialog's scale, which its printing leaves to the
    /// application.
    pub scale: f32,
    /// Folded as a booklet, two pages to a side of `paper` turned
    /// landscape.
    pub booklet: Option<Booklet>,
}

impl Layout {
    /// Whether a document is sent as it is: every page, in order, at its
    /// size, unfolded. Its pages are then neither counted nor composed.
    fn as_it_is(&self) -> bool {
        self.pages == Pages::All
            && self.booklet.is_none()
            && !matches!(self.sent, Pages::Ranges(_))
            && self.page_set == PageSet::All
            && !self.reverse
            && unscaled(self.scale)
    }
}

/// Whether `scale` draws a page as it is.
fn unscaled(scale: f32) -> bool {
    (scale - 1.0).abs() < 1e-3
}

/// How a booklet folds (ADR-111): `per_side` pages to a side of a sheet
/// (2, folded once, in signatures of `signature` pages, one for all
/// without; 4 or 8, folded twice or three times, a gathering a sheet), its
/// pages' white margins trimmed, its backs turned half a turn for a
/// printer that turns the sheet over the other edge, bound on the edge
/// `bound` names.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Booklet {
    #[serde(default)]
    pub per_side: paper::booklet::PerSide,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<u32>,
    #[serde(default)]
    pub trim: bool,
    #[serde(default)]
    pub turn_backs: bool,
    /// The edge it is bound on, chosen or told by the caller (the dialog,
    /// an agent's `bound`, a document's direction the preview knew); as
    /// the document reads without, told as it is made (`picked`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bound: Option<paper::booklet::Bound>,
}

/// What a page of a PDF keeps clear of a booklet sheet's edges, and of its
/// fold, in points (about 6 mm and 4 mm): a page Skwir lays out at half a
/// sheet keeps its own margins instead.
const EDGE: f32 = 18.0;
const FOLD: f32 = 12.0;

/// A PDF ready to print or keep.
pub(crate) struct Ready {
    pub pdf: PathBuf,
    /// Its pages, when counted: a PDF sent as it is is not.
    pub pages: Option<u32>,
    /// What was left out (a text cut at its bound), to say.
    pub notice: Option<Words>,
    /// How to fold its sheets, for a booklet folded more than once.
    pub folding: Option<Words>,
}

/// The PDF of `paths` as `layout` asks, made in `work` (a folder of its
/// own the caller removes): the file itself when one is printed whole as
/// it is, else a new one. Several files are printed as one document, each
/// whole, in their order (`joined`); what the preview shows of one
/// (`shown`) is only ever one file's.
#[allow(clippy::too_many_arguments)] // What is made, and how it is followed.
pub(crate) fn ready(
    app: &App,
    paths: &[PathBuf],
    shown: &Shown,
    layout: &Layout,
    work: &Path,
    cancel: &CancelToken,
    follow: &Follow<'_>,
) -> anyhow::Result<Ready> {
    // A booklet's page is half its sheet: what Skwir lays out is laid out
    // at that size, its text not shrunk.
    let paper = page_paper(layout);
    let (whole, shown) = match paths {
        // One file: what is picked of it is all that is made of it where
        // it can be named before it is (`named`).
        [path] => {
            let picking = Picking {
                pages: &layout.pages,
                current: shown.page.and_then(|page| page.checked_sub(1)),
            };
            (
                whole(
                    app,
                    path,
                    shown,
                    Some(&picking),
                    &paper,
                    work,
                    cancel,
                    follow,
                )?,
                shown.clone(),
            )
        }
        _ => (
            joined(app, paths, &paper, work, cancel, follow)?,
            Shown::default(),
        ),
    };
    picked(app, whole, &shown, layout, work, cancel)
}

/// The pages chosen of one file, picked as it is made: `current` the page
/// its preview shows, from 0.
struct Picking<'a> {
    pages: &'a Pages,
    current: Option<u32>,
}

/// The most pages [`named`] names before a document is counted: a pick of
/// more is made whole and picked from after.
const MOST_NAMED: u64 = 100_000;

/// The pages `pages` picks (from 0, in order, each once) when they can be
/// named before the document is made and counted, so only those are
/// made: the page shown (`current`, from 0), the pages of ranges that each
/// end. `None` when they are picked once it is counted: every page, a
/// selection (made into its own document), a range to the end, more than
/// [`MOST_NAMED`].
fn named(pages: &Pages, current: Option<u32>) -> Option<Vec<u32>> {
    match pages {
        Pages::All | Pages::Selection => None,
        Pages::Current => current.map(|page| vec![page]),
        Pages::Ranges(ranges) => {
            let mut total = 0u64;
            for range in ranges {
                let last = range.last?;
                total += u64::from(last.saturating_sub(range.first)) + 1;
                if total > MOST_NAMED {
                    return None;
                }
            }
            let mut named: Vec<u32> = ranges
                .iter()
                .flat_map(|range| range.first.saturating_sub(1)..range.last.unwrap_or_default())
                .collect();
            named.sort_unstable();
            named.dedup();
            Some(named)
        }
    }
}

/// "It has n pages", said of pages asked past them.
fn past(count: u32) -> Words {
    words!(
        print_past = "{ $count ->
            [one] It has { $count } page; those past it were left out
           *[other] It has { $count } pages; those past them were left out
        }",
        count = count,
        note = "Said once printed or saved: pages were asked past the document's last."
    )
}

/// Why nothing is made: none of the pages asked is the document's.
fn no_page_asked() -> Words {
    words!(
        print_no_page_asked = "No page of it is among those asked",
        note =
            "Why a print or a PDF was not made: the pages asked are all past the document's last."
    )
}

/// What `path` is, when it shows nothing that can be printed.
fn nothing_printable(path: &Path) -> Words {
    words!(
        print_nothing_printable = "{ $name } shows nothing that can be printed",
        name = Name::of(path),
        note =
            "Why a file was not printed: its preview shows nothing to print (a song, a program)."
    )
}

/// A document Skwir makes of `parts` (a contact sheet, a folder's
/// listing), titled `title`, as `layout` asks.
pub(crate) fn made(
    app: &App,
    title: &str,
    parts: Vec<Part>,
    layout: &Layout,
    work: &Path,
    cancel: &CancelToken,
    follow: &Follow<'_>,
) -> anyhow::Result<Ready> {
    let named = named(&layout.pages, None);
    let whole = laid_out(
        app,
        title,
        &page_paper(layout),
        Laid {
            parts,
            named,
            notice: None,
            reads: None,
        },
        work,
        cancel,
        follow,
    )?;
    picked(app, whole, &Shown::default(), layout, work, cancel)
}

/// What the print helper is handed to lay out: `parts`, of the pages
/// `named` alone when given (from 0), what was left out of them before
/// (`notice`), and the way the document says it reads (`Job::reads`).
struct Laid {
    parts: Vec<Part>,
    named: Option<Vec<u32>>,
    notice: Option<Words>,
    reads: Option<Direction>,
}

/// The PDF the print helper makes of what `laid` hands it, titled
/// `title`, what was asked past its end said. Its `reads` is the one
/// `laid` declares, else what its text tells (`told`).
fn laid_out(
    app: &App,
    title: &str,
    paper: &Paper,
    laid: Laid,
    work: &Path,
    cancel: &CancelToken,
    follow: &Follow<'_>,
) -> anyhow::Result<Whole> {
    let Laid {
        parts,
        named,
        notice,
        reads,
    } = laid;
    let told = reads.or_else(|| told(&parts));
    let mut job = job(app, title, paper, parts, reads);
    job.pages = named;
    let made = print_job::make(&mut job, work, cancel, follow)?;
    let clipped = job
        .pages
        .as_ref()
        .and_then(|named| named.last())
        .is_some_and(|&last| last >= made.laid_out);
    Ok(Whole {
        pdf: job.output,
        pages: Some(made.pages),
        notice: notice.or_else(|| clipped.then(|| past(made.laid_out))),
        made: true,
        picked: job.pages.is_some(),
        reads: told,
    })
}

/// The way what Skwir lays out reads where it declares nothing, as its
/// text tells: its first reading text's (a flow's text blocks, its code
/// and its tables' rows aside), by the first of their letters that has a
/// direction ([`skwir_core::direction::of_text`]), as the window lays out a block
/// (`crates/ui/src/markdown.rs`'s `Reads`). A block of digits alone tells
/// nothing, and the next is asked. `None` where nothing is read as text
/// (code, a table, pictures) or no letter tells.
fn told(parts: &[Part]) -> Option<Direction> {
    parts.iter().find_map(|part| match part {
        Part::Flow { blocks } => blocks
            .iter()
            .filter(|block| matches!(block.kind, paper::BlockKind::Text))
            .find_map(|block| skwir_core::direction::of_text(&block.text)),
        _ => None,
    })
}

/// The paper a page is laid out on: a booklet's is half its sheet, so
/// what Skwir lays out is not shrunk.
fn page_paper(layout: &Layout) -> Paper {
    match layout.booklet {
        Some(booklet) => layout.paper.page_of(booklet.per_side),
        None => layout.paper,
    }
}

/// How to fold a booklet of `per_side` pages a side, said once it is
/// made: none for one fold, which a booklet's sheets show.
pub(crate) fn folding(per_side: paper::booklet::PerSide) -> Option<Words> {
    match per_side {
        paper::booklet::PerSide::Two => None,
        paper::booklet::PerSide::Four => Some(words!(
            print_fold_twice = "Fold each sheet in half twice, page 1 outside and upright, cut its top fold open, and put the sheets one after another",
            note = "Said once a booklet of four pages a side is printed or saved: how to fold it."
        )),
        paper::booklet::PerSide::Eight => Some(words!(
            print_fold_three_times = "Fold each sheet in half three times, page 1 outside and upright, cut its closed folds open, and put the sheets one after another",
            note = "Said once a booklet of eight pages a side is printed or saved: how to fold it."
        )),
    }
}

/// The pages of `whole` that `layout` picks, folded as a booklet when it
/// says, on the sides and in the order it chose.
fn picked(
    app: &App,
    whole: Whole,
    shown: &Shown,
    layout: &Layout,
    work: &Path,
    cancel: &CancelToken,
) -> anyhow::Result<Ready> {
    let Whole {
        pdf,
        pages,
        notice,
        made,
        picked: made_picked,
        reads,
    } = whole;
    // Every page in order at its size: the file as it is, uncounted.
    if layout.as_it_is() {
        return Ok(Ready {
            pdf,
            pages,
            notice,
            folding: None,
        });
    }
    // A PDF counted here says the way it reads as it is counted.
    let (count, reads) = if let Some(count) = pages {
        (count, reads)
    } else {
        let counted = counted(app, &pdf, cancel)?;
        (counted.pages, reads.or(counted.reads))
    };
    // A page of a PDF keeps clear of a booklet sheet's edges and fold; one
    // Skwir laid out at half a sheet has its own margins.
    let (edge, fold) = if made { (0.0, 0.0) } else { (EDGE, FOLD) };
    let current = shown.page.and_then(|page| page.checked_sub(1));
    // What is selected was made into its own document, and what was
    // picked as it was made is all it holds: all of it.
    let picked = if made_picked {
        paper::Picked {
            pages: (0..count).collect(),
            clipped: false,
        }
    } else {
        layout.pages.pick(count, current)
    };
    anyhow::ensure!(!picked.pages.is_empty(), no_page_asked());
    let notice = notice.or_else(|| picked.clipped.then(|| past(count)));
    // A booklet: the pages picked folded in their order, then the sides
    // and the order chosen applied to its sheets' sides. Bound on the edge
    // asked, else as the document reads, else on the left.
    let (pdf, count, picked) = match layout.booklet {
        Some(booklet) => {
            let bound = booklet
                .bound
                .unwrap_or_else(|| paper::booklet::Bound::reading(reads.unwrap_or_default()));
            let sheets = paper::booklet::sheets_bound(
                &picked.pages,
                booklet.signature,
                booklet.per_side,
                bound,
            );
            let sheet = layout.paper.sheet_of(booklet.per_side);
            let folded = work.join("booklet.pdf");
            let sides = skwir_platform::document::compose(
                &pdf,
                Compose::Booklet {
                    sheets,
                    per_side: booklet.per_side,
                    width: sheet.width,
                    height: sheet.height,
                    fold,
                    edge,
                    trim: booklet.trim,
                    turn_backs: booklet.turn_backs,
                },
                None,
                &folded,
                cancel,
            )?
            .with_context(|| {
                words!(
                    print_booklet_needs_pdfium =
                        "Folding a booklet needs PDFium, which is not there",
                    note =
                        "PDFium is the name of the library that reads and writes PDFs, as written."
                )
            })?;
            (folded, sides, (0..sides).collect())
        }
        None => (pdf, count, picked.pages),
    };
    // How to fold it, said once it is made.
    let folding = layout.booklet.and_then(|b| folding(b.per_side));
    // The system dialog's range, of what is sent: by place, as its sides
    // are.
    let picked = match &layout.sent {
        sent @ Pages::Ranges(_) => {
            let places = u32::try_from(picked.len()).unwrap_or(u32::MAX);
            let kept: Vec<u32> = sent
                .pick(places, None)
                .pages
                .iter()
                .filter_map(|&at| picked.get(at as usize).copied())
                .collect();
            anyhow::ensure!(
                !kept.is_empty(),
                words!(
                    print_no_page_dialog = "No page of it is among those the print dialog asked",
                    note = "Why nothing was printed: the pages chosen in the system's print dialog are all past the document's last."
                )
            );
            kept
        }
        _ => picked,
    };
    let mut order = layout.page_set.keep(&picked);
    if layout.reverse {
        order.reverse();
    }
    // Printed whole, in order, at its size: the file as it is.
    if unscaled(layout.scale)
        && order.len() == count as usize
        && order
            .iter()
            .enumerate()
            .all(|(at, &page)| at as u32 == page)
    {
        return Ok(Ready {
            pdf,
            pages: Some(count),
            notice,
            folding,
        });
    }
    let out = work.join("pages.pdf");
    let pages = skwir_platform::document::compose(
        &pdf,
        Compose::Pages {
            pages: order.iter().copied().map(Some).collect(),
            scale: layout.scale,
        },
        None,
        &out,
        cancel,
    )?
    .with_context(|| {
        words!(
            print_pages_need_pdfium = "Printing its pages needs PDFium, which is not there",
            note = "PDFium is the name of the library that reads and writes PDFs, as written."
        )
    })?;
    Ok(Ready {
        pdf: out,
        pages: Some(pages),
        notice,
        folding,
    })
}

/// A file as printed: its PDF and pages (when counted: a PDF is counted
/// only when picking needs it), what was left out of it, whether Skwir
/// made it (laid out at the size asked, with its margins), whether it
/// holds only the pages picked, picked as it was made, and the way it
/// reads: as it says (`Source`), else as its text tells (`told`); a PDF's
/// own read once it is counted.
struct Whole {
    pdf: PathBuf,
    pages: Option<u32>,
    notice: Option<Words>,
    made: bool,
    picked: bool,
    reads: Option<Direction>,
}

/// `path` as its preview shows it, made on `paper` in `work` when Skwir
/// makes it: of the pages `picking` asks alone where they are known
/// before it is made, whole without.
#[allow(clippy::too_many_arguments)] // What is made, and how it is followed.
fn whole(
    app: &App,
    path: &Path,
    shown: &Shown,
    picking: Option<&Picking<'_>>,
    paper: &Paper,
    work: &Path,
    cancel: &CancelToken,
    follow: &Follow<'_>,
) -> anyhow::Result<Whole> {
    // A reader's pages drawn first, then laid out by the helper.
    let (drawing, making) = (follow.part(0.0, 0.6), follow.part(0.6, 1.0));
    Ok(
        match source(app, path, shown, picking, work, cancel, &drawing)? {
            Source::Pdf { pdf, pages, reads } => Whole {
                pdf,
                pages,
                notice: None,
                made: false,
                picked: false,
                reads,
            },
            Source::Parts {
                parts,
                notice,
                picked,
                reads,
            } => {
                // Pages drawn as pictures were picked as they were drawn; text
                // is laid out whole, the pages named written alone.
                let named = picking
                    .filter(|_| !picked)
                    .and_then(|picking| named(picking.pages, picking.current));
                let mut whole = laid_out(
                    app,
                    &display_name(path),
                    paper,
                    Laid {
                        parts,
                        named,
                        notice,
                        reads,
                    },
                    work,
                    cancel,
                    &making,
                )?;
                whole.picked |= picked;
                whole
            }
        },
    )
}

/// Several files as one document, each whole as its preview shows it, in
/// their order, each made in a folder of its own in `work`, then joined
/// by the PDF helper (`Compose::Append`). One that cannot be printed (a
/// song) is left out and said; none, and that is the error.
fn joined(
    app: &App,
    paths: &[PathBuf],
    paper: &Paper,
    work: &Path,
    cancel: &CancelToken,
    follow: &Follow<'_>,
) -> anyhow::Result<Whole> {
    let mut wholes: Vec<Whole> = Vec::with_capacity(paths.len());
    let mut said = Vec::new();
    for (n, path) in paths.iter().enumerate() {
        anyhow::ensure!(!cancel.is_cancelled(), crate::cancelled());
        let own = work.join(n.to_string());
        std::fs::create_dir(&own)?;
        let name = || Name::of(path);
        #[allow(clippy::cast_precision_loss)]
        let share = |at: usize| at as f64 / paths.len() as f64;
        let part = follow.part(share(n), share(n + 1));
        match whole(
            app,
            path,
            &Shown::default(),
            None,
            paper,
            &own,
            cancel,
            &part,
        ) {
            Ok(mut part) => {
                if let Some(notice) = part.notice.take() {
                    said.push(words!(
                        print_notice_of_file = "{ $name }: { $notice }",
                        name = name(),
                        notice = notice,
                        note = "Said once several files were printed as one: what was left out of this one."
                    ));
                }
                // The helper is told the documents' paths as text.
                if part.pdf.to_str().is_none() {
                    let named = own.join("named.pdf");
                    std::fs::hard_link(&part.pdf, &named)
                        .or_else(|_| std::fs::copy(&part.pdf, &named).map(drop))
                        .with_context(|| {
                            words!(
                                print_keeping = "Keeping { $name } to print it",
                                name = name(),
                                note = "What could not be done, before why: a copy of a file's PDF made to print it."
                            )
                        })?;
                    part.pdf = named;
                }
                wholes.push(part);
            }
            Err(error) if !cancel.is_cancelled() => {
                said.push(words!(
                    print_left_out = "{ $name } was left out: { $error }",
                    name = name(),
                    error = error,
                    note = "Said once several files were printed as one: this one could not be, and why."
                ));
            }
            Err(error) => return Err(error),
        }
    }
    let notice = crate::sentences(said);
    let Some(first) = wholes.first() else {
        let none = words!(print_none_printable = "None of them can be printed");
        anyhow::bail!(match notice {
            Some(why) => crate::then(none, why),
            None => none,
        });
    };
    if wholes.len() == 1 {
        let only = wholes.remove(0);
        return Ok(Whole { notice, ..only });
    }
    // Several as one read as the first does, where it says or tells.
    let reads = first.reads;
    let out = work.join("joined.pdf");
    let pages = skwir_platform::document::compose(
        &first.pdf,
        Compose::Append(wholes[1..].iter().map(|whole| whole.pdf.clone()).collect()),
        None,
        &out,
        cancel,
    )?
    .with_context(|| {
        words!(
            print_joined_needs_pdfium =
                "Printing several files as one needs PDFium, which is not there",
            note = "PDFium is the name of the library that reads and writes PDFs, as written."
        )
    })?;
    Ok(Whole {
        pdf: out,
        pages: Some(pages),
        notice,
        made: wholes.iter().all(|whole| whole.made),
        picked: false,
        reads,
    })
}

/// What is printed before its pages are picked, and the way it says it
/// reads where it says so (`reads`): an inspection's or a document
/// reader's (`DocumentInfo::direction`); a PDF's own is read once it is
/// counted.
enum Source {
    /// A PDF, and how many pages it has when known.
    Pdf {
        pdf: PathBuf,
        pages: Option<u32>,
        reads: Option<Direction>,
    },
    /// Parts the helper makes a PDF of, what was left out of them, and
    /// whether they hold only the pages picked (a reader's drawn).
    Parts {
        parts: Vec<Part>,
        notice: Option<Words>,
        picked: bool,
        reads: Option<Direction>,
    },
}

impl Source {
    /// Parts laid out whole, the way they read said by none.
    fn parts(parts: Vec<Part>, notice: Option<Words>) -> Source {
        Source::Parts {
            parts,
            notice,
            picked: false,
            reads: None,
        }
    }
}

/// What `path` is printed as, as its preview shows it: the order the
/// window asks providers in (`converted`, `inspect`, a reader's pages),
/// then what the window shows itself (a drawing, a picture, a text).
fn source(
    app: &App,
    path: &Path,
    shown: &Shown,
    picking: Option<&Picking<'_>>,
    work: &Path,
    cancel: &CancelToken,
    follow: &Follow<'_>,
) -> anyhow::Result<Source> {
    // What is read is what the entry opens (a link's target), typed by its
    // own name: the link's names where it goes and what it is called.
    let path: &Path =
        &skwir_core::fs::content_path(path).with_context(|| nothing_printable(path))?;
    let request = typed(path)?;
    let mime = request.mime.clone();
    if let Some(selection) = &shown.selection {
        return Ok(Source::parts(
            vec![selected(path, mime.as_deref(), selection)],
            None,
        ));
    }
    // A PDF is counted only when its pages are picked (`picked`), and
    // says then the way it reads.
    if mime.as_deref() == Some("application/pdf") {
        return Ok(Source::Pdf {
            pdf: path.to_owned(),
            pages: None,
            reads: None,
        });
    }
    if let Some(converted) = app.previews.converted(&request, cancel)? {
        // A plugin's own file in its place: printed as that file is.
        return source(app, &converted.path, shown, picking, work, cancel, follow);
    }
    let view = InspectRequest::default();
    if let Some(inspection) = app.previews.inspect(&request, &view, cancel)? {
        if inspection.kind == InspectionKind::Font {
            return Ok(Source::parts(vec![specimen(path)], None));
        }
        let palette = print_job::light_palette(app);
        let mut written = 0usize;
        let mut pictures = |picture: &Picture| -> Option<PathBuf> {
            let image = match picture {
                Picture::Ready(image) => image.clone(),
                Picture::Later { key, .. } => app
                    .previews
                    .picture(&request, &view, key, cancel)
                    .ok()
                    .flatten()?,
                // On paper as sharp as on screen: a pixel of the page is
                // 1/96 inch, drawn here at 300 dots to the inch.
                Picture::Vector(vector) => {
                    skwir_platform::inspection::vector(vector, 300. / 96.).ok()?
                }
            };
            written += 1;
            let png = work.join(format!("picture-{written}.png"));
            write_png(&image, &png).ok()?;
            Some(png)
        };
        let parts = print_job::parts(&inspection, &palette, &mut pictures, cancel)?;
        if !parts.parts.is_empty() {
            return Ok(Source::Parts {
                parts: parts.parts,
                notice: parts.notice,
                picked: false,
                reads: inspection.direction,
            });
        }
    }
    if let Some(session) = app.previews.open_document(&request, cancel)? {
        if let Some(pdf) = session.pdf() {
            // Kept while the session lives: copied for printing.
            let copy = work.join("document.pdf");
            std::fs::copy(pdf, &copy).with_context(|| {
                words!(
                    print_keeping_document = "Keeping the document's PDF to print it",
                    note = "What could not be done, before why: a copy of the PDF a document's reader made, to print it."
                )
            })?;
            let info = session.info();
            return Ok(Source::Pdf {
                pdf: copy,
                pages: Some(info.pages),
                reads: info.direction,
            });
        }
        return drawn(&*session, picking, work, cancel, follow);
    }
    builtin(path, mime.as_deref(), &request, work, cancel)
}

/// A request about `path` (what an entry opens), typed as the preview
/// worker types it, so it prints as it shows: the bytes are asked only
/// where the name says nothing or several types claim it. One that cannot
/// be held is told so further on.
fn typed(path: &Path) -> anyhow::Result<PreviewRequest> {
    let mut request = request(
        path,
        skwir_platform::mime::of_request(path, None).map(|mime| mime.as_str().to_owned()),
    )?;
    let undecided = path
        .file_name()
        .filter(|name| request.mime.is_none() || skwir_platform::mime::ambiguous(name));
    if let Some(name) = undecided
        && let Ok(held) = request.held()
    {
        request.mime = skwir_platform::mime::identify(name, &held).map(|mime| mime.0);
    }
    Ok(request)
}

/// What the dialog is told of a file before it asks (`crate::told`): how
/// many pages it has, a PDF's, and the way it reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Told {
    pub pages: Option<u32>,
    pub reads: Option<Direction>,
}

/// What is known of `path` before it is printed, asked in the order it is
/// made then (`source`): a PDF's pages and the way it says it reads, as
/// [`counted`] reads them; another's way, as its provider's inspection
/// says it, else as its text laid out tells ([`told`]); one with no
/// inspection, read as pages (a comic, a `DjVu`, a book laid out in pages),
/// its pages and its way from the reader its preview opens, as a PDF's.
/// Nothing is made or drawn and nothing converted: an office document
/// (which its reader converts first) or a file a plugin converts is told
/// nothing here, and is bound as it reads once made. On a worker, in its
/// lane: the caller bounds the wait, and a reader still starting when it
/// ends is let go of.
pub(crate) fn looked_at(app: &App, path: &Path, cancel: &CancelToken) -> anyhow::Result<Told> {
    let path: &Path =
        &skwir_core::fs::content_path(path).with_context(|| nothing_printable(path))?;
    let request = typed(path)?;
    if request.mime.as_deref() == Some("application/pdf") {
        let counted = counted(app, path, cancel)?;
        return Ok(Told {
            pages: Some(counted.pages),
            reads: counted.reads,
        });
    }
    let view = InspectRequest::default();
    let Some(inspection) = app.previews.inspect(&request, &view, cancel)? else {
        if skwir_platform::preview::is_office(path, request.mime.as_deref()) {
            return Ok(Told::default());
        }
        let lifetime = cancel.child();
        return Ok(match app.previews.open_document(&request, &lifetime)? {
            Some(session) => {
                let info = session.info();
                Told {
                    pages: Some(info.pages),
                    reads: info.direction,
                }
            }
            None => Told::default(),
        });
    };
    if inspection.direction.is_some() {
        return Ok(Told {
            pages: None,
            reads: inspection.direction,
        });
    }
    // Printed as code (`print_job::parts` reads its text again, whole)
    // or as a specimen, it tells nothing: no flow.
    let as_code = inspection.kind == InspectionKind::Code
        || (inspection.kind == InspectionKind::Text && inspection.text.is_some());
    if as_code || inspection.kind == InspectionKind::Font {
        return Ok(Told::default());
    }
    let palette = print_job::light_palette(app);
    let parts = print_job::parts(&inspection, &palette, &mut |_| None, cancel)?;
    Ok(Told {
        pages: None,
        reads: told(&parts.parts),
    })
}

/// What the window shows itself: a drawing, a picture, a text.
fn builtin(
    path: &Path,
    mime: Option<&str>,
    request: &PreviewRequest,
    work: &Path,
    cancel: &CancelToken,
) -> anyhow::Result<Source> {
    let name = display_name(path);
    if matches!(mime, Some("image/svg+xml" | "image/svg+xml-compressed")) {
        return Ok(Source::parts(
            vec![Part::Drawing {
                svg: path.to_owned(),
                alt: name,
            }],
            None,
        ));
    }
    let image = mime
        .map(|mime| skwir_platform::mime::Mime(mime.to_owned()))
        .is_some_and(|mime| {
            skwir_platform::mime::is_kind(&mime, skwir_platform::mime::Kind::Image)
        });
    if image {
        return Ok(Source::parts(vec![picture(path, mime, work)?], None));
    }
    let held = request.held()?;
    if skwir_platform::inspection::is_text(held.head()) {
        let inspection = skwir_platform::inspection::plain(&held, mime, cancel)?;
        let palette = skwir_platform::highlight::Palette::of(
            &skwir_platform::highlight::CodeTheme::own(false),
        );
        let parts = print_job::parts(&inspection, &palette, &mut |_| None, cancel)?;
        return Ok(Source::parts(parts.parts, parts.notice));
    }
    anyhow::bail!(nothing_printable(path))
}

/// A request about `path`, holding it whole as a Full preview does.
fn request(path: &Path, mime: Option<String>) -> anyhow::Result<PreviewRequest> {
    Ok(PreviewRequest {
        entry: EntryRef::from_path(path).with_context(|| {
            words!(
                print_not_there = "{ $name } is not there",
                name = Name::of(path)
            )
        })?,
        mime,
        page: 1,
        seconds: None,
        max_side: PAGE_SIDE,
        text_size: None,
        fit: None,
        held: HeldSlot::keeping(skwir_core::preview::WHOLE_FULL),
    })
}

/// The PDF `ready` names opened, when a helper made it in `work`: taken
/// only as the regular file it is, never through a link at its end nor a
/// pipe, which a helper that misbehaved may leave there (its sandbox lets
/// it make one to any path). What is kept of it is read from what this
/// opened; what is sent is the file this found there, which nothing
/// replaces once the helpers ended (their sandbox ends every process in
/// it). `None` for a file of the user's, printed whole as it is.
pub(crate) fn open_made(ready: &Ready, work: &Path) -> anyhow::Result<Option<std::fs::File>> {
    if !ready.pdf.starts_with(work) {
        return Ok(None);
    }
    let file = skwir_core::fs::file::open_regular_unfollowed(&ready.pdf)
        .with_context(|| {
            words!(
                print_not_own_file = "The PDF made is not a file of its own",
                note = "Why a PDF made by a helper program was refused: it is a link or a pipe, not a file."
            )
        })?;
    Ok(Some(file))
}

/// What a PDF says of itself as it is counted: its pages, and the way it
/// reads where it says so (its `/ViewerPreferences /Direction`:
/// `DocumentInfo::direction`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Counted {
    pub pages: u32,
    pub reads: Option<Direction>,
}

/// How many pages the PDF at `path` has and the way it says it reads, as
/// the document reader the settings choose reads it (its engine, its
/// `PDFium`), else `PDFium` where no reader is on.
pub(crate) fn counted(app: &App, path: &Path, cancel: &CancelToken) -> anyhow::Result<Counted> {
    let lifetime = cancel.child();
    let request = request(path, Some("application/pdf".to_owned()))?;
    let session = match app.previews.open_document(&request, &lifetime)? {
        Some(session) => session,
        None => skwir_platform::document::open(
            path,
            &[skwir_platform::document::Engine::Pdfium],
            &lifetime,
        )?
        .with_context(|| {
            words!(
                print_count_needs_reader =
                    "Counting a PDF's pages needs a document reader, which is not there"
            )
        })?,
    };
    let info = session.info();
    Ok(Counted {
        pages: info.pages,
        reads: info.direction,
    })
}

/// What is selected, as its own document: lines in the code font, colored
/// as the file's language.
fn selected(path: &Path, mime: Option<&str>, selection: &str) -> Part {
    let language = skwir_platform::highlight::language_of(path, mime);
    let palette =
        skwir_platform::highlight::Palette::of(&skwir_platform::highlight::CodeTheme::own(false));
    let mut colors = skwir_platform::highlight::Highlighter::new(language.as_deref(), &palette);
    let lines = selection
        .split('\n')
        .map(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let runs = colors
                .line(line)
                .into_iter()
                .map(|run| paper::Run {
                    start: u32::try_from(run.range.start).unwrap_or(u32::MAX),
                    end: u32::try_from(run.range.end).unwrap_or(u32::MAX),
                    color: run.color,
                    bold: run.bold,
                    italic: run.italic,
                    ..paper::Run::default()
                })
                .collect();
            paper::Line {
                text: line.to_owned(),
                runs,
            }
        })
        .collect();
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let plain = !skwir_platform::highlight::prints_as_code(
        &name,
        language.as_deref(),
        selection.lines().next(),
    );
    Part::Code {
        lines,
        numbers: false,
        first: 1,
        plain,
    }
}

/// A font shown in itself.
fn specimen(path: &Path) -> Part {
    Part::Specimen {
        face: Face {
            path: path.to_owned(),
            index: 0,
        },
        name: display_name(path),
        sample: words!(
            print_font_sample = "The quick brown fox jumps over the lazy dog 0123456789",
            note = "The words a font is printed in, at several sizes: a sentence using every letter of the language, then the digits."
        )
        .say_plain(),
        sizes: vec![10.0, 14.0, 20.0, 32.0, 48.0],
    }
}

/// A picture: a JPEG, PNG, GIF or WebP as it is, with how to turn it,
/// when within `Picture::MOST_PIXELS`; another, or one larger, decoded
/// and turned (within the platform's limits) and written as a PNG. A
/// camera's raw file is the JPEG it carries, as the window shows it
/// (`as_printed`, ADR-148).
fn picture(path: &Path, mime: Option<&str>, work: &Path) -> anyhow::Result<Part> {
    let alt = display_name(path);
    let typed = as_printed(path, mime);
    let reader = typed.reader()?;
    let embedded = matches!(
        mime,
        Some("image/jpeg" | "image/png" | "image/gif" | "image/webp")
    );
    // As it is, only within what the print helper decodes, and with how
    // its EXIF says to turn it: the helper turns it as the window does.
    let (width, height, orientation) = skwir_platform::picture::stored(reader)?;
    let within = u64::from(width) * u64::from(height) <= paper::Picture::MOST_PIXELS;
    let (path, (width, height), orientation) = if embedded && within {
        (path.to_owned(), (width, height), orientation)
    } else {
        let decoded = skwir_platform::picture::decode(typed.reader()?, image::Limits::default())?;
        let png = work.join("picture.png");
        decoded.save_with_format(&png, image::ImageFormat::Png)?;
        (png, (decoded.width(), decoded.height()), 0)
    };
    Ok(Part::Pictures {
        pictures: vec![paper::Picture {
            path,
            width,
            height,
            alt,
            caption: None,
            orientation,
        }],
        sheet: false,
    })
}

/// Pictures of a contact sheet are written this large on their longer
/// side: about 300 dpi at a third of A4's width, far less than a photo.
const SHEET_SIDE: u32 = 800;

/// A contact sheet of the pictures among `paths`, in their order, each
/// shrunk (`SHEET_SIDE`) and written in `work`, named under it; what is no
/// picture or cannot be read is left out, and said.
pub(crate) fn sheet(
    paths: &[PathBuf],
    work: &Path,
    cancel: &CancelToken,
) -> anyhow::Result<(Part, Option<Words>)> {
    let mut pictures = Vec::with_capacity(paths.len());
    let mut left_out = Vec::new();
    for (n, path) in paths.iter().enumerate() {
        anyhow::ensure!(!cancel.is_cancelled(), crate::cancelled());
        let name = display_name(path);
        // What a link opens, typed by its own name.
        let content = skwir_core::fs::content_path(path);
        let mime = content
            .as_deref()
            .and_then(|content| skwir_platform::mime::of_request(content, None));
        let image = mime.as_ref().is_some_and(|mime| {
            skwir_platform::mime::is_kind(mime, skwir_platform::mime::Kind::Image)
        });
        let read = content
            .filter(|_| image)
            .map(|content| {
                let stem = work.join(format!("sheet-{n}"));
                sheet_picture(
                    &content,
                    mime.as_ref().map(|mime| mime.0.as_str()),
                    &stem,
                    &name,
                )
            })
            .transpose();
        match read {
            Ok(Some(picture)) => pictures.push(picture),
            Ok(None) => left_out.push(name),
            Err(error) => {
                tracing::debug!(%error, "a picture of a contact sheet");
                left_out.push(name);
            }
        }
    }
    anyhow::ensure!(
        !pictures.is_empty(),
        words!(
            print_no_picture = "None of them is a picture",
            note = "Why a contact sheet was not made: none of the files chosen is a picture."
        )
    );
    let notice = (!left_out.is_empty()).then(|| {
        words!(
            print_not_pictures = "{ $count ->
                [1] { $name } is not a picture and was left out
               *[other] { $count } files are not pictures and were left out
            }",
            count = left_out.len(),
            name = Name(left_out[0].clone()),
            note = "Said once a contact sheet was printed or saved: the file left out of it, or how many."
        )
    });
    Ok((
        Part::Pictures {
            pictures,
            sheet: true,
        },
        notice,
    ))
}

/// The picture `path` of type `mime` as it is printed: a camera's raw file
/// as the JPEG it carries, found and read once (`picture::Typed`); one
/// that carries none (a phone's DNG) as image reads its TIFF shape, the
/// small picture it begins with, as before Skwir read raw files: printed
/// small rather than not at all.
fn as_printed<'a>(path: &'a Path, mime: Option<&str>) -> skwir_platform::picture::Typed<'a, Path> {
    skwir_platform::picture::Typed::new(path, mime)
        .unwrap_or(skwir_platform::picture::Typed::File(path))
}

/// A picture of a contact sheet, of type `mime`: decoded, turned, shrunk,
/// written as a JPEG at `stem` (a PNG where it is see-through); a raw
/// file's, the JPEG it carries.
fn sheet_picture(
    path: &Path,
    mime: Option<&str>,
    stem: &Path,
    name: &str,
) -> anyhow::Result<paper::Picture> {
    let reader = as_printed(path, mime).reader()?;
    let image = skwir_platform::picture::decode_fitted(
        reader,
        SHEET_SIDE,
        skwir_platform::picture::Threads::Caller,
    )?;
    let (width, height) = (image.width(), image.height());
    let written = if image.color().has_alpha() {
        let png = stem.with_extension("png");
        image.save_with_format(&png, image::ImageFormat::Png)?;
        png
    } else {
        let jpeg = stem.with_extension("jpg");
        let file = std::io::BufWriter::new(std::fs::File::create(&jpeg)?);
        image
            .to_rgb8()
            .write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(file, 85))?;
        jpeg
    };
    Ok(paper::Picture {
        path: written,
        width,
        height,
        alt: name.to_owned(),
        caption: Some(name.to_owned()),
        orientation: 0,
    })
}

/// A document's pages drawn as pictures, each written as a PNG: those
/// `picking` asks alone (its count known), every one without.
fn drawn(
    session: &dyn skwir_core::document::DocumentSession,
    picking: Option<&Picking<'_>>,
    work: &Path,
    cancel: &CancelToken,
    follow: &Follow<'_>,
) -> anyhow::Result<Source> {
    let count = session.info().pages;
    let chosen = match picking {
        Some(picking) => picking.pages.pick(count, picking.current),
        None => paper::Picked {
            pages: (0..count).collect(),
            clipped: false,
        },
    };
    anyhow::ensure!(!chosen.pages.is_empty(), no_page_asked());
    let mut pages = Vec::with_capacity(chosen.pages.len());
    #[allow(clippy::cast_precision_loss)]
    let many = chosen.pages.len() as f64;
    for (at, page) in chosen.pages.iter().map(|page| page + 1).enumerate() {
        anyhow::ensure!(!cancel.is_cancelled(), crate::cancelled());
        #[allow(clippy::cast_precision_loss)]
        follow.went(at as f64 / many);
        let drawn = session.render(page, PAGE_SIDE, cancel)?;
        let (width, height) = (drawn.width, drawn.height);
        let image = skwir_core::thumbs::Image {
            width,
            height,
            rgba: drawn.into_rgba().into(),
        };
        let png = work.join(format!("page-{page}.png"));
        write_png(&image, &png)?;
        pages.push(paper::Picture {
            path: png,
            width,
            height,
            alt: words!(
                print_page_alt = "Page { $page }",
                page = page,
                note = "What a page drawn as a picture is in a PDF made, for a screen reader: its number."
            )
            .say_plain(),
            caption: None,
            orientation: 0,
        });
    }
    Ok(Source::Parts {
        parts: vec![Part::Pages { pages }],
        notice: chosen.clipped.then(|| past(count)),
        picked: picking.is_some(),
        reads: session.info().direction,
    })
}

fn write_png(image: &skwir_core::thumbs::Image, path: &Path) -> anyhow::Result<()> {
    let buffer = image::RgbaImage::from_raw(image.width, image.height, image.rgba.to_vec())
        .with_context(|| words!(print_wrong_size = "a picture of the wrong size"))?;
    buffer.save_with_format(path, image::ImageFormat::Png)?;
    Ok(())
}

/// The families a print is written in, `style` the desktop's fonts:
/// each role's chosen family, else, where it says Automatic, the one Fonts
/// from lends (`ui.fonts_from`: Automatic's, GTK's or Qt's alone, Skwir's
/// own carried families), reading falling back to the interface's as the
/// window's does, then the generic family.
fn roles(app: &App, style: &skwir_platform::desktop_style::DesktopStyle) -> Roles {
    use skwir_platform::desktop_style::{Fonts, TOOLKITS};
    let [own_interface, own_code] =
        skwir_platform::fonts::CARRIED.map(|family| Some(family.to_owned()));
    let lent = match app.settings.get::<String>("ui.fonts_from").as_deref() {
        Some("skwir") => Fonts {
            interface: own_interface,
            monospace: own_code,
            ..Fonts::default()
        },
        Some("gtk") if TOOLKITS => style.gtk.clone().unwrap_or_default(),
        Some("qt") if TOOLKITS => style.qt.clone().unwrap_or_default(),
        _ => Fonts {
            interface: style.font.clone(),
            document: style.document_font.clone(),
            monospace: style.monospace_font.clone(),
            ..Fonts::default()
        },
    };
    let chosen = |key: &str| {
        app.settings
            .get::<String>(key)
            .filter(|family| !family.is_empty() && family != "auto")
    };
    let interface = chosen("ui.font").or(lent.interface);
    Roles {
        text: chosen("reading.font")
            .or(lent.document)
            .or(interface)
            .unwrap_or_else(|| "serif".to_owned()),
        code: chosen("ui.code_font")
            .or(lent.monospace)
            .unwrap_or_else(|| "monospace".to_owned()),
    }
}

/// The job of `parts`, titled `name`, laid out on `paper` in the fonts the
/// Reading page chooses, as the window writes in them: where a font says
/// Automatic, the desktop's as Fonts from reads them, else the
/// interface's for reading; in the light look. `reads` is the way the
/// document says it reads, the PDF's own reading direction then; the
/// helper tells it by its text without.
fn job(app: &App, name: &str, paper: &Paper, parts: Vec<Part>, reads: Option<Direction>) -> Job {
    let roles = roles(app, &skwir_platform::desktop_style::read_fonts());
    let (fonts, fallback) = print_job::faces(&roles);
    let name = name.to_owned();
    Job {
        paper: *paper,
        output: PathBuf::new(),
        title: name.clone(),
        author: None,
        language: None,
        window: skwir_core::direction::window(),
        reads,
        header: Some(name),
        numbers: true,
        fonts,
        fallback,
        pages: None,
        parts,
    }
}

pub(crate) fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A print writes in the families the window writes in: each role's
    /// chosen, else what Fonts from lends, reading falling back to the
    /// interface's.
    #[test]
    fn a_print_writes_in_the_fonts_the_window_writes_in() {
        use skwir_platform::desktop_style::{DesktopStyle, Fonts};
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let style = DesktopStyle {
            font: Some("Noto Sans".into()),
            monospace_font: Some("Hack".into()),
            gtk: Some(Fonts {
                from: Some(skwir_platform::desktop_style::Read::gtk("GTK")),
                interface: Some("Cantarell".into()),
                monospace: Some("Source Code Pro".into()),
                ..Fonts::default()
            }),
            ..DesktopStyle::default()
        };
        let written = |app: &App| {
            let roles = roles(app, &style);
            (roles.text, roles.code)
        };
        // Automatic: the desktop's, reading in its interface font as it
        // names no document font.
        assert_eq!(written(&app), ("Noto Sans".into(), "Hack".into()));
        if skwir_platform::desktop_style::TOOLKITS {
            app.settings.set("ui.fonts_from", "gtk".into());
            assert_eq!(
                written(&app),
                ("Cantarell".into(), "Source Code Pro".into())
            );
        }
        app.settings.set("ui.fonts_from", "skwir".into());
        assert_eq!(written(&app), ("Inter".into(), "JetBrains Mono".into()));
        // A family chosen is written in, whatever Fonts from says.
        app.settings.set("reading.font", "Literata".into());
        app.settings.set("ui.code_font", "auto".into());
        assert_eq!(written(&app), ("Literata".into(), "JetBrains Mono".into()));
    }

    /// A contact sheet takes the pictures among the files, shrunk and
    /// named, a see-through one kept see-through, and says what it left.
    /// A file whose name says nothing prints as its bytes say, as its
    /// preview shows it: a PDF as one, a script and a selection of it in
    /// their colors, and a text that says nothing as the text it is.
    #[test]
    fn a_name_that_says_nothing_prints_as_the_bytes_say() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let printed = |name: &str, bytes: &[u8], selection: Option<&str>| {
            let path = tmp.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            let shown = Shown {
                page: None,
                selection: selection.map(str::to_owned),
            };
            source(
                &app,
                &path,
                &shown,
                None,
                tmp.path(),
                &CancelToken::new(),
                &Follow::none(),
            )
            .unwrap()
        };
        let colors = |printed: Source| {
            let Source::Parts { parts, .. } = printed else {
                panic!("a text is laid out");
            };
            let [Part::Code { lines, .. }] = parts.as_slice() else {
                panic!("a text is code");
            };
            lines
                .iter()
                .flat_map(|line| &line.runs)
                .map(|run| run.color)
                .collect::<std::collections::HashSet<_>>()
                .len()
        };
        let pdf = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n\x00\x01\x02";
        assert!(matches!(
            printed("rapport", pdf, None),
            Source::Pdf { pages: None, .. }
        ));
        let script = b"#!/bin/sh\nif true; then echo \"hi\"; fi\n";
        assert!(colors(printed("l'été", script, None)) > 1);
        let line = Some("if true; then echo \"hi\"; fi");
        assert!(colors(printed("l'été", script, line)) > 1, "a selection");
        assert!(colors(printed("notes", b"just some words\n", None)) <= 1);
    }

    /// Pages named before a document is counted: the page shown, closed
    /// ranges in order, each once; every page, a range to the end and a
    /// pick too long are picked once it is counted.
    #[test]
    fn pages_are_named_before_counting_only_when_they_can_be() {
        let typed = |text: &str| Pages::Ranges(paper::parse(text).unwrap());
        assert_eq!(named(&typed("7, 1-3, 2"), None), Some(vec![0, 1, 2, 6]));
        assert_eq!(named(&typed("1-3, 10-"), None), None);
        assert_eq!(named(&Pages::Current, Some(4)), Some(vec![4]));
        assert_eq!(named(&Pages::All, Some(4)), None);
        assert_eq!(named(&Pages::Selection, None), None);
        assert_eq!(named(&typed("1-4294967295"), None), None);
        let most = u32::try_from(MOST_NAMED).unwrap();
        assert_eq!(
            named(&typed(&format!("1-{most}")), None).map(|pages| pages.len()),
            Some(usize::try_from(MOST_NAMED).unwrap())
        );
    }

    #[test]
    fn a_contact_sheet_takes_the_pictures_shrunk_and_says_what_it_left() {
        let tmp = tempfile::tempdir().unwrap();
        let (big, clear, text) = (
            tmp.path().join("wide photo.png"),
            tmp.path().join("clear.png"),
            tmp.path().join("notes.txt"),
        );
        image::RgbImage::from_pixel(2000, 1000, image::Rgb([200, 30, 30]))
            .save(&big)
            .unwrap();
        image::RgbaImage::from_pixel(10, 20, image::Rgba([0, 0, 0, 0]))
            .save(&clear)
            .unwrap();
        std::fs::write(&text, "not a picture").unwrap();
        let work = tmp.path().join("work");
        std::fs::create_dir(&work).unwrap();
        let cancel = CancelToken::new();
        let (part, notice) = sheet(&[big, text.clone(), clear], &work, &cancel).unwrap();
        let Part::Pictures {
            pictures,
            sheet: true,
        } = part
        else {
            panic!("a contact sheet");
        };
        assert_eq!(pictures.len(), 2);
        assert_eq!((pictures[0].width, pictures[0].height), (SHEET_SIDE, 400));
        assert_eq!(pictures[0].caption.as_deref(), Some("wide photo.png"));
        assert!(pictures[0].path.starts_with(&work));
        assert_eq!(
            pictures[0].path.extension().and_then(|e| e.to_str()),
            Some("jpg")
        );
        assert_eq!(
            pictures[1].path.extension().and_then(|e| e.to_str()),
            Some("png"),
            "see-through, kept so"
        );
        assert!(notice.unwrap().english().contains("notes.txt"));
        assert!(sheet(&[text], &work, &cancel).is_err(), "no picture");
    }

    /// A camera's raw file prints as the JPEG it carries, as the window
    /// shows it (ADR-148), never as its TIFF shape: here a directory
    /// naming a JPEG of 64 × 48 and no picture of its own.
    #[test]
    fn a_raw_file_prints_as_the_jpeg_it_carries() {
        let tmp = tempfile::tempdir().unwrap();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
            .encode_image(&image::RgbImage::from_pixel(
                64,
                48,
                image::Rgb([20, 90, 200]),
            ))
            .unwrap();
        let mut raw = b"II*\0\x08\0\0\0".to_vec();
        raw.extend_from_slice(&2u16.to_le_bytes());
        let at = 8 + 2 + 2 * 12 + 4;
        for (tag, value) in [(0x0201u16, at), (0x0202, jpeg.len() as u32)] {
            raw.extend_from_slice(&tag.to_le_bytes());
            raw.extend_from_slice(&4u16.to_le_bytes());
            raw.extend_from_slice(&1u32.to_le_bytes());
            raw.extend_from_slice(&value.to_le_bytes());
        }
        raw.extend_from_slice(&0u32.to_le_bytes());
        raw.extend_from_slice(&jpeg);
        let path = tmp.path().join("a photo’s name.nef");
        std::fs::write(&path, raw).unwrap();
        let Part::Pictures { pictures, .. } =
            picture(&path, Some("image/x-nikon-nef"), tmp.path()).unwrap()
        else {
            panic!("a picture");
        };
        assert_eq!((pictures[0].width, pictures[0].height), (64, 48));
        // One that carries no JPEG, only the small picture its directory
        // holds (a phone's DNG), prints as that picture: here 4 × 2 grey.
        let mut tiff = b"II*\0\x08\0\0\0".to_vec();
        let tags: [(u16, u32); 9] = [
            (256, 4),
            (257, 2),
            (258, 8),
            (259, 1),
            (262, 1),
            (273, 8 + 2 + 9 * 12 + 4),
            (277, 1),
            (278, 2),
            (279, 8),
        ];
        tiff.extend_from_slice(&(tags.len() as u16).to_le_bytes());
        for (tag, value) in tags {
            tiff.extend_from_slice(&tag.to_le_bytes());
            tiff.extend_from_slice(&4u16.to_le_bytes());
            tiff.extend_from_slice(&1u32.to_le_bytes());
            tiff.extend_from_slice(&value.to_le_bytes());
        }
        tiff.extend_from_slice(&0u32.to_le_bytes());
        tiff.extend_from_slice(&[0, 80, 160, 240, 240, 160, 80, 0]);
        let phone = tmp.path().join("a phone’s photo.dng");
        std::fs::write(&phone, tiff).unwrap();
        let Part::Pictures { pictures, .. } =
            picture(&phone, Some("image/x-adobe-dng"), tmp.path()).unwrap()
        else {
            panic!("a picture");
        };
        assert_eq!((pictures[0].width, pictures[0].height), (4, 2));
    }
}
