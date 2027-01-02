//! Shared native viewers for optional structured preview plugins.
use crate::sides::Sides;
use crate::sizes::TextSizes;
use crate::{
    elements::zoom_wheel::{self, Zoomed},
    preview::{PreviewContent, PreviewPhase},
    shell::Shell,
    theme::{Chosen, Theme},
    toolbar::Button,
};
use gpui::{AnyElement, Context, ListAlignment, ListState, Window, div, prelude::*, px};
use skwir_core::inspection::{InspectRequest, Inspection, InspectionKind, Picture};
use skwir_core::words;
use skwir_core::words::Words;
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap, HashSet},
    rc::Rc,
    sync::Arc,
};
/// What each drawing of `blocks` (a formula, its number) is kept under in
/// the atlas once drawn, each once.
fn drawings_of(blocks: &[skwir_core::inspection::Block]) -> Arc<Vec<gpui::SharedString>> {
    let mut seen = HashSet::new();
    blocks
        .iter()
        .flat_map(|block| &block.runs)
        .filter_map(|run| run.drawing.as_deref())
        .flat_map(|drawing| {
            std::iter::once(drawing).chain(drawing.tag.as_deref().map(|tag| &tag.drawing))
        })
        .filter(|drawing| seen.insert(drawing.id))
        .map(crate::inspector_text::drawing_path)
        .collect::<Vec<_>>()
        .into()
}

pub struct Display {
    pub data: Arc<Inspection>,
    /// The inspection's own picture, then one per block, with their ink.
    /// Shared with every frame's list closure, never copied per frame.
    pub images: Arc<[Option<crate::backdrop::Picture>]>,
    /// What its drawings (formulas) are kept under in the atlas once drawn
    /// (`inspector_text::drawing_path`), found on the worker: let go of
    /// with its pictures (`let_go`). A thin `Arc`: a `PreviewContent`
    /// stays small beside its other variants.
    drawings: Arc<Vec<gpui::SharedString>>,
    pub(crate) row_icons: Arc<Vec<Option<crate::icons::Pic>>>,
    /// Case-folded search text per block, then per row, prepared on the
    /// worker so Find never lowercases a document on the UI thread: none
    /// for a block of ASCII text, matched as it is, case ignored
    /// (`contains_folded`), so a document mostly ASCII is not held twice.
    folded: Arc<[Option<Box<str>>]>,
    /// Column widths and kinds of a table, worked out on the worker.
    table: Option<Arc<crate::inspector_rows::Shape>>,
    /// The tables its blocks hold, their columns worked out on the worker.
    pub(crate) tables: Arc<crate::inspector_rows::Tables>,
    /// The request this inspection answered, which its pictures for later
    /// are asked with (`inspector_pictures`); `None` for text the panel read
    /// itself.
    pub origin: Option<
        Box<(
            skwir_core::preview::PreviewRequest,
            skwir_core::inspection::InspectRequest,
        )>,
    >,
    /// A map's places, projected here on the worker (`map_preview`).
    pub map: Option<Arc<crate::elements::map::Shapes>>,
    /// Its lines' altitudes over distance, when they have some.
    pub profile: Option<Arc<crate::elements::profile::Profile>>,
    /// A 3D model's mesh, ready for the GPU and framed, here on the worker
    /// (`model_preview`).
    pub model: Option<Arc<crate::elements::model::Model>>,
    /// The background its code was colored for, when the theme chosen
    /// brings one (`code_preview::Palette`): the code view's, and a code
    /// block's in a document.
    pub code_bg: Option<[u8; 3]>,
    /// The look its code was colored for (`CodeTheme::dark`), whose
    /// tokens it is drawn with whatever skwir's look (`Theme::in_look`).
    pub code_dark: bool,
    /// A text read where it is shown (`Inspection::text`): its first rows,
    /// colored here on the worker, until the view takes them
    /// (`Shell::start_text`).
    pub(crate) text: Option<Box<crate::text_view::Start>>,
    /// The length of the file a byte view shows, read on the worker: how
    /// many rows it has, read where they are shown (`bytes_view`).
    pub(crate) bytes: Option<u64>,
    /// The type its Source is remembered by (`preview::SourceTypes`): the
    /// file's own, as the worker settled it, before a plugin from outside
    /// converted it; `None` for what has no type.
    pub(crate) typed: Option<String>,
    /// What the contents list, worked out here on the worker: a frame only
    /// finds the part shown (`Contents::current`). `None` without contents.
    pub(crate) contents: Option<Arc<Contents>>,
    /// Where the printed pages of the section start (`page_starts`), worked
    /// out here with the contents, from the same anchors.
    page_starts: Vec<(usize, usize)>,
    /// The pictures its blocks name for later (`inspector_pictures`).
    pub(crate) later: Arc<crate::inspector_pictures::Later>,
    /// What colors its code view where it is shown (`coloring`): a code
    /// view held whole is colored as it is drawn.
    pub(crate) colors: Option<Arc<crate::coloring::Colorer>>,
    /// Its first chunk colored here, for its first frame, if that was
    /// quick (`coloring::first_colors`): taken when it arrives.
    pub(crate) first_colors: Option<Box<crate::coloring::FirstColors>>,
    /// How many lanes a history's graph takes (`history_view::lanes`),
    /// worked out here on the worker; 0 without a graph.
    pub(crate) lanes: u16,
}
impl Display {
    /// The picture it is alone, nothing else to read (a model's stored
    /// picture, `models`; what the file says goes to Properties).
    pub(crate) fn lone_picture(&self) -> Option<&crate::backdrop::Picture> {
        let data = &self.data;
        (data.kind == InspectionKind::Text && data.blocks.is_empty() && data.rows.is_empty())
            .then(|| self.images.first()?.as_ref())
            .flatten()
    }

    pub fn new(mut data: Inspection, code: &crate::code_preview::CodeTheme) -> Self {
        // Display conversion runs on a worker. Resolve themed icons for the
        // files a container holds (an archive's members, a message's
        // attachments) here, never by inspecting member paths or doing I/O
        // while drawing rows.
        let row_icons = if kept_rows(data.kind) && data.kind != InspectionKind::History {
            data.rows
                .iter()
                .map(|row| {
                    if row.branch {
                        crate::icons::folder_now(18)
                    } else {
                        row.cells
                            .first()
                            .and_then(|name| crate::icons::for_name_now(name.as_ref(), 18))
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        // Read only where there is code: a theme of the user's is read
        // from bat's folder the first time.
        let mut palette = (data.kind == InspectionKind::Code || data.blocks.iter().any(|b| b.code))
            .then(|| crate::code_preview::Palette::of(code));
        let code_bg = palette.as_ref().and_then(|palette| palette.background);
        let mut colorer = None;
        // A text read where it is shown colors its rows as it reads them:
        // its first ones here, for the view (`text_view`).
        let text = data
            .text
            .as_ref()
            .filter(|_| data.kind == InspectionKind::Code)
            .and_then(|file| {
                crate::text_view::start(file, code)
                    .inspect_err(|error| tracing::debug!(%error, "a text's first rows"))
                    .ok()
                    .map(Box::new)
            });
        if text.is_some() {
            // The view's rows are colored as they are read.
        } else if data.kind == InspectionKind::Code
            && let Some(palette) = palette.take()
        {
            // Colored where it is drawn (`coloring::CodeColors`), not whole
            // before it shows, but for its first lines (below); their links
            // found here.
            for block in &mut data.blocks {
                skwir_platform::links::link_block(block, true);
            }
            let language = data.blocks.first().and_then(|b| b.language.clone());
            let engine = language.as_deref().map(|language| {
                let first_line = data.blocks.first().map(|b| b.text.as_str());
                engine(language, Some(language), first_line, code)
            });
            let grammar = match &engine {
                Some(skwir_platform::highlight::Engine::TreeSitter(grammar)) => {
                    Some(grammar.clone())
                }
                _ => None,
            };
            // Chosen Plain text: bat's plain text.
            let language =
                language.filter(|_| engine != Some(skwir_platform::highlight::Engine::Plain));
            colorer = Some(Arc::new(crate::coloring::Colorer {
                code: crate::code_preview::is_code(grammar.is_some(), language.as_deref()),
                language,
                palette: Arc::new(palette),
                outlined: grammar.as_deref().is_some_and(outlines),
                grammar,
            }));
        } else {
            // Text too long for the code view is raw text all the same: its
            // addresses are found before it is cut, so none is cut in two.
            if data.kind == InspectionKind::Text {
                for block in data.blocks.iter_mut().filter(|block| !block.code) {
                    skwir_platform::links::link_block(block, true);
                }
            }
            data.blocks = skwir_core::inspection::split_blocks(data.blocks);
        }
        let first_colors = colorer
            .as_deref()
            .and_then(|with| crate::coloring::first_colors(&data, with))
            .map(Box::new);
        for block in &mut data.blocks {
            let Some(palette) = palette.as_ref() else {
                break;
            };
            if !block.code || data.kind == InspectionKind::Code {
                continue;
            }
            block.runs = color_block(block, palette, code)
                .into_iter()
                .map(|run| skwir_core::inspection::Run { code: true, ..run })
                .collect();
        }
        if data.kind == InspectionKind::Archive {
            // What an archive says about itself goes in the frame's strip,
            // with what its members weigh unpacked.
            // Not where no size is known: an encrypted file's is not, until
            // it is decrypted.
            if let Some(total) = weight_unpacked(&data.rows) {
                data.notices.push(words!(
                    inspector_unpacked = "{ $size } unpacked",
                    size = words::Size(total),
                    note = "Beside an archive's preview: what its files weigh once unpacked."
                ));
            }
        }
        // A picture decoded with the page is uploaded here, its ink read, on
        // the worker; one for later stays in its block, for its size and its
        // key.
        let images = std::iter::once(data.image.take())
            .chain(data.blocks.iter_mut().map(|b| match b.picture.take() {
                Some(Picture::Ready(image)) => Some(image),
                later => {
                    b.picture = later;
                    None
                }
            }))
            .map(|i| i.and_then(|i| crate::backdrop::Picture::of(&i)))
            .collect();
        // The anchors are looked up once, for every fragment of the contents
        // and every printed page's mark, never block by block for each.
        let anchors = Anchors::of(&data);
        let contents = Contents::of(&data, &anchors).map(Arc::new);
        let page_starts = page_starts(&data, &anchors);
        drop(anchors);
        let later = Arc::new(crate::inspector_pictures::Later::of(&data.blocks));
        let fold = skwir_platform::text_rows::fold;
        let folded = data
            .blocks
            .iter()
            .map(|b| (!b.text.is_ascii()).then(|| fold(&b.text).into_boxed_str()))
            .chain(
                listed(&data)
                    .iter()
                    .map(|r| Some(fold(&r.cells.join("\t")).into_boxed_str())),
            )
            .collect();
        let table = (data.kind == InspectionKind::Table)
            .then(|| Arc::new(crate::inspector_rows::shape(&data.columns, &data.rows)));
        let map = (data.kind == InspectionKind::Map).then(|| {
            Arc::new(
                data.geo
                    .as_deref()
                    .map(crate::elements::map::Shapes::new)
                    .unwrap_or_default(),
            )
        });
        let profile = data
            .geo
            .as_deref()
            .and_then(crate::elements::profile::Profile::of)
            .map(Arc::new);
        // The mesh moves on to the GPU's side whole: its only holder here.
        let model = data.mesh.take().and_then(|mesh| {
            let (positions, indices, colours) = Arc::try_unwrap(mesh)
                .unwrap_or_else(|shared| (*shared).clone())
                .into_parts();
            crate::elements::model::Model::new(positions, indices, colours)
                .ok()
                .map(Arc::new)
        });
        let lanes = if data.kind == InspectionKind::History {
            crate::history_view::lanes(&data.rows)
        } else {
            0
        };
        Self {
            lanes,
            map,
            profile,
            model,
            table,
            tables: Arc::new(crate::inspector_rows::Tables::of(&data.blocks)),
            drawings: drawings_of(&data.blocks),
            data: Arc::new(data),
            images,
            row_icons: Arc::new(row_icons),
            folded,
            origin: None,
            code_bg,
            code_dark: code.dark,
            text,
            bytes: None,
            typed: None,
            contents,
            page_starts,
            later,
            colors: colorer,
            first_colors,
        }
    }
    /// Let go of what the page put in the atlas, in every window: its
    /// pictures and its drawings. Its pixels do not go with its `Arc`s.
    pub(crate) fn let_go(&self, window: &mut gpui::Window, cx: &mut gpui::App) {
        for picture in self.images.iter().flatten() {
            cx.drop_image(Arc::clone(&picture.image), Some(&mut *window));
        }
        for path in self.drawings.iter() {
            cx.drop_svg(path, Some(&mut *window));
        }
    }

    /// Whether the tree-sitter grammar that colors its code says where
    /// its definitions are: its contents are offered from the start, and
    /// come once it is parsed (`State::symbols`). Asked as it arrives,
    /// while the view of a text read where it is shown has not taken its
    /// start.
    fn outlined(&self) -> bool {
        self.text.as_ref().is_some_and(|start| start.outlined)
            || self.colors.as_ref().is_some_and(|with| with.outlined)
    }
    /// The matches of `query` (`folded` too) in block or row `i`: where
    /// they are in a block's text; a row's is the row, at its start.
    fn hits(&self, i: usize, query: &str, folded: &str) -> Vec<std::ops::Range<usize>> {
        let holds = match (&self.folded[i], self.data.blocks.get(i)) {
            (Some(text), _) => text.contains(folded),
            (None, Some(block)) => contains_folded(&block.text, folded),
            (None, None) => false,
        };
        if !holds {
            return Vec::new();
        }
        match self.data.blocks.get(i) {
            Some(block) => skwir_platform::text_rows::matches(&block.text, query),
            None => std::iter::once(0..0).collect(),
        }
    }
    /// The first match of `query` (case ignored, `text_rows::matches`) at
    /// or after `from`: a block or a row (blocks first, then rows offset by
    /// the block count) and a byte in a block's text. Wraps to the
    /// beginning when `wrap`. Its block or row, and where it is there.
    pub fn find(
        &self,
        query: &str,
        from: (usize, usize),
        wrap: bool,
    ) -> Option<(usize, std::ops::Range<usize>)> {
        let (folded, len) = (skwir_platform::text_rows::fold(query), self.folded.len());
        if folded.is_empty() || len == 0 {
            return None;
        }
        let from = (from.0.min(len), from.1);
        let first = |items: std::ops::Range<usize>, later: bool| {
            items.into_iter().find_map(|i| {
                let found = self.hits(i, query, &folded);
                let found = found
                    .into_iter()
                    .find(|r| ((i, r.start) >= from) == later)?;
                Some((i, found))
            })
        };
        first(from.0..len, true).or_else(|| {
            wrap.then(|| first(0..(from.0 + 1).min(len), false))
                .flatten()
        })
    }

    /// The last match before `from`, wrapping to the end when `wrap`:
    /// Shift+F3, as [`Display::find`] is F3.
    pub fn find_back(
        &self,
        query: &str,
        from: (usize, usize),
        wrap: bool,
    ) -> Option<(usize, std::ops::Range<usize>)> {
        let (folded, len) = (skwir_platform::text_rows::fold(query), self.folded.len());
        if folded.is_empty() || len == 0 {
            return None;
        }
        let from = (from.0.min(len), from.1);
        let last = |items: std::ops::Range<usize>, later: bool| {
            items.rev().find_map(|i| {
                let found = self.hits(i, query, &folded);
                let found = found
                    .into_iter()
                    .rev()
                    .find(|r| ((i, r.start) >= from) == later)?;
                Some((i, found))
            })
        };
        last(0..(from.0 + 1).min(len), false)
            .or_else(|| wrap.then(|| last(from.0..len, true)).flatten())
    }
}
/// What colors a text named `name` in `language` (`highlight::engine`),
/// as the settings in `code` choose.
fn engine(
    name: &str,
    language: Option<&str>,
    first_line: Option<&str>,
    code: &crate::code_preview::CodeTheme,
) -> skwir_platform::highlight::Engine {
    skwir_platform::highlight::engine(name, language, first_line, &code.grammars)
}

/// The runs of a document's code block (a fenced block in Markdown, a
/// `<pre>`): by the tree-sitter grammar its language's engine is, opened,
/// colored and let go of (a block is short); by bat's grammar otherwise,
/// or when the helper cannot (logged, not said). Each block is parsed on
/// its own, never joined with the others of its language: blocks parsed
/// together would color across each other (a string or a comment one
/// leaves open colors the next). The helper is waited for under the job's
/// token, so a preview let go of stops waiting.
fn color_block(
    block: &skwir_core::inspection::Block,
    palette: &crate::code_preview::Palette,
    code: &crate::code_preview::CodeTheme,
) -> Vec<skwir_core::inspection::Run> {
    let mut language = block.language.as_deref();
    // A preview moved on from asks the helper nothing more.
    let engine = language
        .filter(|_| !skwir_core::scheduler::job_cancelled())
        .map(|language| engine(language, Some(language), None, code));
    let grammar = match engine {
        Some(skwir_platform::highlight::Engine::TreeSitter(grammar)) => Some(grammar),
        Some(skwir_platform::highlight::Engine::Plain) => {
            // Chosen Plain text: bat's plain text.
            language = None;
            None
        }
        _ => None,
    };
    if let Some(grammar) = grammar {
        match skwir_platform::highlight::tree::color_text(
            &grammar,
            &block.text,
            palette,
            &skwir_core::scheduler::job_token().unwrap_or_default(),
        ) {
            Ok(runs) => return runs,
            Err(error) => tracing::debug!(%error, grammar, "a code block's tree-sitter colors"),
        }
    }
    crate::code_preview::Highlighter::new(language, palette).text(&block.text)
}

/// Whether the tree-sitter grammar named `grammar` has an outline query.
pub(crate) fn outlines(grammar: &str) -> bool {
    skwir_platform::grammars::found().is_some_and(|found| {
        skwir_platform::grammars::named(&found, grammar)
            .is_some_and(|found| !found.grammar.outline.is_empty())
    })
}

/// Whether the book's position counts its printed pages: the preference,
/// when the book lists them.
/// An inspection as it is drawn: what the panel shows (`PreviewState::
/// content` and `inspection`), or the view of the container kept above a
/// member of it (`members::Parked`), drawn the same way.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub display: &'a Display,
    pub state: &'a State,
    /// The container's view kept above a member.
    pub parked: bool,
}

/// The view `parked` names, if there is one.
pub fn view(shell: &Shell, parked: bool) -> Option<View<'_>> {
    if parked {
        let kept = shell.preview.parked()?;
        return Some(View {
            display: &kept.display,
            state: &kept.state,
            parked,
        });
    }
    match &shell.preview.content {
        Some(PreviewContent::Inspection(display)) => Some(View {
            display,
            state: &shell.preview.inspection,
            parked,
        }),
        _ => None,
    }
}

/// Whether an inspection of `kind` has text to find: a map and a model
/// have none, and their bar no find (`bar`, `inspect_find_open`).
fn finds(kind: InspectionKind) -> bool {
    !matches!(kind, InspectionKind::Map | InspectionKind::Model)
}

pub(crate) fn counts_printed(shell: &Shell, data: &Inspection) -> bool {
    shell.prefs.printed_pages && !data.printed_pages.is_empty()
}

/// Where the printed pages of the section shown start, (block, page) in
/// reading order: at the block holding the mark its link names, or at the
/// top for a link to the section itself. A mark reading mode did not keep
/// leaves its page out.
fn page_starts(data: &Inspection, anchors: &Anchors) -> Vec<(usize, usize)> {
    let mut starts: Vec<(usize, usize)> = data
        .printed_pages
        .iter()
        .enumerate()
        .filter(|(_, page)| page.section == data.position)
        .filter_map(|(index, page)| {
            let block = match page.target.split_once('#') {
                Some((_, mark)) => anchors.get(mark)?,
                None => 0,
            };
            Some((block, index))
        })
        .collect();
    starts.sort_unstable();
    starts
}

/// The printed page `starts` (`page_starts`) puts at block `top`: of the
/// last block at or above it where pages start, the first to start there.
/// Two marks in one block are one place to the view, which scrolls to
/// blocks; the first of them is the page its top line is on.
fn page_at(starts: &[(usize, usize)], top: usize) -> Option<usize> {
    let above = &starts[..starts.partition_point(|(block, _)| *block <= top)];
    let (last, _) = above.last()?;
    above
        .iter()
        .find(|(block, _)| block == last)
        .map(|(_, page)| *page)
}

/// The printed page a step from `current` goes to, `back` or on: the
/// nearest page of another section, or of this one starting in a block
/// before or after the current page's (`starts`, `page_starts`). Pages
/// sharing the current page's block are where the view already is; one
/// whose mark reading mode did not keep is nowhere to go. Back lands on
/// the first page of its block, as the view will name it.
fn page_step(
    data: &Inspection,
    starts: &[(usize, usize)],
    current: Option<usize>,
    back: bool,
) -> Option<usize> {
    let block_of = |index: usize| {
        starts
            .iter()
            .find(|(_, page)| *page == index)
            .map(|(block, _)| *block)
    };
    // The current page's block, when it starts in this section.
    let here = current.and_then(block_of);
    let goes = |index: &usize| {
        let page = &data.printed_pages[*index];
        if page.section != data.position {
            return if back {
                page.section < data.position
            } else {
                page.section > data.position
            };
        }
        block_of(*index).is_some_and(|block| {
            here.is_none_or(|here| if back { block < here } else { block > here })
        })
    };
    if back {
        // Of a block several pages start in, the first: what it is called
        // once shown (`page_at`).
        let to = (0..current?).rev().find(goes)?;
        Some(
            block_of(to)
                .and_then(|block| starts.iter().find(|(at, _)| *at == block))
                .map_or(to, |(_, page)| *page),
        )
    } else {
        (current.map_or(0, |index| index + 1)..data.printed_pages.len()).find(goes)
    }
}

/// The size a preview's body text is drawn at before its sizes are read.
pub(crate) const TEXT_SIZE: f32 = 16.;
/// Code is written a step smaller than the body text it is read beside
/// (`code_preview`, `markdown::MarkdownStyle::code_size`): a code view's
/// body is its code's size and this.
const CODE_STEP: f32 = 2.;

/// Bytes are written a little smaller than code (13 px beside 14), a
/// table's cells than the reading text they stand in (13 px beside 16):
/// their sizes from the body's (`State::font_size`).
fn bytes_size(font_size: f32) -> f32 {
    (font_size - CODE_STEP) * 13. / 14.
}

fn table_size(font_size: f32) -> f32 {
    font_size * TABLE_TEXT / 16.
}

/// A table's cells' size at 100 %, which its columns' widths are counted
/// and dragged at (`inspector_rows::shape`, `Dragged`).
const TABLE_TEXT: f32 = 13.;

/// A line of bytes, a little taller than its text.
fn bytes_line(size: f32) -> f32 {
    (size * 18. / 13.).round()
}

/// The part of the window a file is read as (ADR-117): code (a code view,
/// a text read where it is shown, bytes), else reading.
pub(crate) fn part_of(data: &Inspection) -> crate::sizes::Part {
    if matches!(data.kind, InspectionKind::Code | InspectionKind::Hex) || data.text.is_some() {
        crate::sizes::Part::Code
    } else {
        crate::sizes::Part::Reading
    }
}

/// The rows that are content, drawn after the blocks: a table's, an
/// archive's, a message's attachments. A book's rows are its contents, a way
/// through it that the Contents drawer shows, and none of its text.
pub(crate) fn listed(data: &Inspection) -> &[skwir_core::inspection::Row] {
    if data.kind == InspectionKind::Book {
        &[]
    } else {
        &data.rows
    }
}

/// The row of an archive's list that is the file at `path` in the archive:
/// its names, one level below the other, each below the one before.
fn row_at(rows: &[skwir_core::inspection::Row], path: &str) -> Option<usize> {
    let names: Vec<&str> = path.split('/').filter(|name| !name.is_empty()).collect();
    let mut reached = 0;
    for (i, row) in rows.iter().enumerate() {
        // Past what the names reached so far hold.
        if row.depth < reached {
            return None;
        }
        if row.depth == reached
            && row.cells.first().map(String::as_str) == names.get(reached).copied()
        {
            reached += 1;
            if reached == names.len() {
                return Some(i);
            }
        }
    }
    None
}

/// Whether a container's rows stay beside the member opened from them
/// (`members.rs`): the files it holds, an archive's or a message's.
/// A row of an inspection as assistive technology hears it: an archive's
/// member an item of its tree, its level and whether a folder is open; any
/// other an option, its place among those shown. Named by its first cell,
/// described by the others, each after its column's name ("Size: 6 B");
/// the row the arrows reached is said as focused while the inspection
/// holds the keyboard.
fn said_row(
    row: gpui::Stateful<gpui::Div>,
    r: &skwir_core::inspection::Row,
    columns: &[Words],
    kind: InspectionKind,
    position: usize,
    chosen: bool,
    folded: bool,
    a11y: bool,
) -> gpui::Stateful<gpui::Div> {
    let tree = kind == InspectionKind::Archive;
    row.role(if tree {
        gpui::Role::TreeItem
    } else {
        gpui::Role::ListBoxOption
    })
    .when(a11y, |d| {
        let name = r.cells.first().cloned().unwrap_or_default();
        let rest: Vec<String> = r
            .cells
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, cell)| !cell.is_empty())
            .map(|(i, cell)| {
                // A history's branches and tags, each with what it is.
                let cell = if kind == InspectionKind::History && i == 4 {
                    crate::history_view::said_names(cell)
                } else {
                    cell.clone()
                };
                match columns.get(i).filter(|column| !column.is_empty()) {
                    Some(column) => words!(
                        inspector_cell_said = "{ $column }: { $cell }",
                        column = column.clone(),
                        cell = cell,
                        note = "What a screen reader hears of a cell of a row in a preview's table: its column's header (Skwir's, or the file's own), then what it holds, as the file writes it."
                    )
                    .say(),
                    None => cell,
                }
            })
            .collect();
        let d = d
            .aria_label(name)
            .aria_selected(chosen)
            .when(!rest.is_empty(), |d| d.aria_description(rest.join(" · ")));
        if tree {
            d.aria_level(r.depth + 1)
                .when(r.branch, |d| d.aria_expanded(!folded))
        } else {
            d.aria_position_in_set(position)
        }
    })
    .when(chosen, StatefulInteractiveElement::aria_active_descendant)
}

pub(crate) fn kept_rows(kind: InspectionKind) -> bool {
    matches!(
        kind,
        InspectionKind::Archive | InspectionKind::Mail | InspectionKind::History
    )
}

/// The rows shown, in the order shown: those under a folded row are
/// hidden, and a table is ordered by the column chosen.
pub(crate) fn visible_rows(
    data: &Inspection,
    collapsed: &BTreeSet<usize>,
    sort: Option<(usize, bool)>,
) -> Vec<usize> {
    let mut hidden = None;
    let mut visible: Vec<usize> = listed(data)
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            if hidden.is_some_and(|d| r.depth > d) {
                return None;
            }
            hidden = None;
            if collapsed.contains(&i) {
                hidden = Some(r.depth);
            }
            Some(i)
        })
        .collect();
    if let Some((column, ascending)) = sort.filter(|_| data.kind == InspectionKind::Table) {
        crate::inspector_rows::sort(&data.rows, &mut visible, column, ascending);
    }
    visible
}

/// Bring a list item into view. `ListState::scroll_to_reveal_item` walks the
/// measured heights to get there, so it can only reach what the list has
/// already laid out; a heading or a match further down would barely move the
/// view. Anything unmeasured is jumped to instead, landing at the top.
fn scroll_into_view(list: &ListState, item: usize) {
    if list.bounds_for_item(item).is_some() {
        list.scroll_to_reveal_item(item);
    } else {
        list.scroll_to(gpui::ListOffset {
            item_ix: item,
            offset_in_item: px(0.),
        });
    }
}
pub struct State {
    pub focus: Option<gpui::FocusHandle>,
    pub request: InspectRequest,
    list: ListState,
    visible: Arc<Vec<usize>>,
    /// Shared with the frame's list closure: changed only by a click.
    collapsed: Arc<BTreeSet<usize>>,
    pub(crate) selected: Option<usize>,
    pub(crate) selection: Option<crate::inspector_text::Selection>,
    dragging: bool,
    /// The body text's size the file was drawn at last (`font_size`), for
    /// what is estimated before it is drawn.
    font_size: std::cell::Cell<f32>,
    /// The size chosen for the file shown, a percentage of its part's
    /// 100 % (ADR-117): none, its part's setting.
    percent: Option<u32>,
    /// The contents are open: kept from section to section of a file (a
    /// book's chapters), and to the next file while pinned
    /// (`Shell::keep_contents`).
    pub(crate) outline: bool,
    /// The contents' list, following the part shown.
    contents: crate::outline::Follow,
    /// The find field, open under its button like the document reader's.
    find: Option<crate::preview_bar::Field>,
    /// What the find looked for last and the match it is on (a block or
    /// a row, a text's row, and where it is there), marked while the field
    /// is open.
    pub(crate) sought: Option<crate::inspector_text::Sought>,
    /// The chapter field while it is edited (`preview_bar::number_tool`).
    pub(crate) section_input: Option<crate::preview_bar::Field>,
    /// Where the printed pages of the section shown start: (block, page),
    /// in reading order, from the anchors their marks left (`arrived`).
    page_starts: Vec<(usize, usize)>,
    /// The column a table is ordered by, and whether ascending.
    sort: Option<(usize, bool)>,
    /// The widths a table's columns were dragged to (`table_column_edge`).
    pub(crate) dragged: crate::inspector_rows::Dragged,
    /// Scrolling past the end of a section goes to the next one: the wheel
    /// must already rest on the edge (`at_edge`) and then mean it (`turn`).
    turn: crate::reader_scroll::WheelTurn,
    at_edge: i8,
    /// The section before was asked for by scrolling up: show its end.
    land_at_end: bool,
    /// The file of an archive its list is to open at, by its path there,
    /// until the list comes (`State::open_at_member`).
    member_wanted: Option<Arc<str>>,
    /// Pictures the page named for later, decoded as they come into view.
    pub(crate) pictures: crate::inspector_pictures::Pictures,
    /// A code view held whole, colored as it comes into view.
    pub(crate) colors: crate::coloring::CodeColors,
    /// A note opened under its reference.
    pub(crate) notes: crate::note_popover::Notes,
    /// The links in view labelled (Ctrl+Shift+O): typing a label follows
    /// its link.
    pub(crate) labels: Option<crate::links::Labels>,
    /// The diagrams shown as the code they are written in (Show Source),
    /// by block.
    pub(crate) as_source: Rc<std::collections::HashSet<usize>>,
    /// A text read where it is shown (ADR-051), drawn instead of the list.
    pub(crate) text: Option<crate::text_view::TextView>,
    /// A file's bytes read where they are shown, drawn instead of the list.
    pub(crate) bytes: Option<crate::bytes_view::BytesView>,
    /// A table or bytes wider than the panel, scrolled sideways.
    sideways: gpui::ScrollHandle,
    /// Each table of a document wider than the panel, scrolled sideways,
    /// its rows together: by its first row's block.
    pub(crate) tables: Rc<RefCell<HashMap<usize, gpui::ScrollHandle>>>,
    /// The tools the sections of this file offered (`Offered`).
    offered: Offered,
    /// What is read a screen at a time (`inspector_pages`): the pages of
    /// the section shown, shared with the pager drawn over the list.
    pub(crate) pages: Rc<RefCell<crate::inspector_pages::Pages>>,
}

/// What the bar of a file looked at one way has offered: a tool one of its
/// sections offered (a sheet, a chapter, a part) stays for the others,
/// disabled where one has nothing for it, so turning a page never adds a
/// button or takes one away (previews.md, "The toolbar"). Gathered as each
/// section arrives (`State::arrived`); another way of looking at the file
/// (its kind: the source, the bytes, 3D) and another file start again.
#[allow(clippy::struct_excessive_bools)] // One a tool, each offered or not.
#[derive(Clone, Copy, Default)]
struct Offered {
    kind: Option<InspectionKind>,
    contents: bool,
    folds: bool,
    sized: bool,
    whole: bool,
    /// Another file is on its way: what this one offered stays on its bar
    /// while it is shown, and the next section to arrive starts again.
    renewed: bool,
}

impl Offered {
    /// Another file, or another way of looking at it, is asked for: the
    /// tools stay until its first section comes, which offers its own. Cut
    /// at the asking, the bar of what is still shown lost them meanwhile,
    /// and what stood beside them (a member's name) took their room, then
    /// gave it back.
    pub(crate) fn renew(&mut self) {
        self.renewed = true;
    }

    fn add(&mut self, display: &Display) {
        let data = &display.data;
        if self.renewed || self.kind != Some(data.kind) {
            *self = Offered {
                kind: Some(data.kind),
                ..Offered::default()
            };
        }
        // A document's kind, or a code file's grammar, offers them from
        // the start; a section with headings of another kind, from it.
        self.contents |= headed(data.kind) || display.contents.is_some() || display.outlined();
        self.folds |= folds(data);
        self.sized |= !data.blocks.is_empty()
            || matches!(data.kind, InspectionKind::Table | InspectionKind::Hex);
        self.whole |= data.whole_available;
    }
}

impl State {
    /// Whether what is shown is wider than the panel: lines that do not
    /// wrap, a table or bytes. The arrows then move it sideways rather than
    /// step to the section before or after (`Shell::preview_scroll`).
    pub(crate) fn wide(&self) -> bool {
        match &self.text {
            Some(view) => view.scroll.borrow().horizontal().1 > 0.,
            None => self.sideways.max_offset().x > px(0.),
        }
    }

    /// Whether what is shown is read a screen at a time.
    pub(crate) fn paged(&self) -> bool {
        self.pages.borrow().on
    }

    /// Read a screen at a time, or continuously: the spacer that ends a
    /// paged list comes or goes, and pages are cut again from the line at
    /// the top.
    pub(crate) fn set_paged(&mut self, on: bool) {
        let mut pages = self.pages.borrow_mut();
        if pages.on == on {
            return;
        }
        pages.on = on;
        pages.reset();
        drop(pages);
        let count = self.list.item_count();
        if on {
            self.list.splice(count..count, 1);
        } else if count > 0 {
            self.list.splice(count - 1..count, 0);
        }
    }

    /// Bring list item `item` into view; read a screen at a time, the page
    /// shown when it holds it whole, else the page that starts with it.
    fn show_item(&self, item: usize) {
        if !self.paged() {
            return scroll_into_view(&self.list, item);
        }
        if !self.pages.borrow().holds(&self.list, item) {
            self.list.scroll_to(gpui::ListOffset {
                item_ix: item,
                offset_in_item: px(0.),
            });
        }
    }
}
impl Default for State {
    fn default() -> Self {
        Self {
            request: InspectRequest::default(),
            as_source: Rc::default(),
            focus: None,
            list: ListState::new(0, ListAlignment::Top, px(crate::inspector_pages::OVERDRAW)),
            visible: Arc::new(Vec::new()),
            collapsed: Arc::default(),
            selected: None,
            selection: None,
            dragging: false,
            font_size: std::cell::Cell::new(TEXT_SIZE),
            percent: None,
            outline: false,
            contents: crate::outline::Follow::default(),
            find: None,
            sought: None,
            section_input: None,
            page_starts: Vec::new(),
            sort: None,
            dragged: crate::inspector_rows::Dragged::default(),
            turn: crate::reader_scroll::WheelTurn::default(),
            at_edge: 0,
            land_at_end: false,
            member_wanted: None,
            pictures: crate::inspector_pictures::Pictures::default(),
            colors: crate::coloring::CodeColors::default(),
            notes: crate::note_popover::Notes::default(),
            labels: None,
            text: None,
            bytes: None,
            sideways: gpui::ScrollHandle::new(),
            tables: Rc::default(),
            offered: Offered::default(),
            pages: Rc::default(),
        }
    }
}
/// What the list shows at the top of the view, in the data's terms, so the
/// same place can be found again after the visible rows changed.
#[derive(Clone, Copy)]
struct Place {
    /// A block or a row, as `find` numbers them (rows after the blocks);
    /// `None` for the inspection's picture, the first item.
    index: Option<usize>,
    offset: gpui::Pixels,
}
impl State {
    /// Whether the find field is open.
    pub fn finding(&self) -> bool {
        self.find.is_some()
    }
    /// Where a find for `query` starts, forward or `back`, and what it
    /// looks for from now (`sought`): from the match it is on while that is
    /// the item selected (past it, unless the query is new; before it,
    /// `back`), else after the item selected or before it, else from
    /// `top` (an item and a byte in it). A new query is marked at once;
    /// the match it is on goes with the old one.
    pub(crate) fn find_from(
        &mut self,
        query: &str,
        back: bool,
        top: (usize, usize),
    ) -> (usize, usize) {
        let fold = skwir_platform::text_rows::fold;
        let on = self.sought.as_ref().and_then(|sought| {
            let (item, found) = sought.current.clone()?;
            let same = fold(&sought.query) == fold(query);
            (Some(item) == self.selected).then_some((item, found, same))
        });
        let from = match (&on, self.selected, back) {
            (Some((item, found, same)), _, false) => (*item, found.start + usize::from(*same)),
            (Some((item, found, _)), _, true) => (*item, found.start),
            (None, Some(item), false) => (item + 1, 0),
            (None, Some(item), true) => (item, 0),
            (None, None, _) => top,
        };
        let current = on
            .filter(|(_, _, same)| *same)
            .map(|(item, found, _)| (item, found));
        self.sought = Some(crate::inspector_text::Sought {
            query: query.to_owned(),
            current,
            seen: None,
        });
        from
    }
    /// The item highlighted: a block, or a row after the blocks.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }
    /// Whether the keyboard is in this preview: its content or its find
    /// field, which go when the preview does.
    pub fn holds_focus(&self, window: &Window, cx: &gpui::App) -> bool {
        self.focus
            .as_ref()
            .is_some_and(|focus| focus.contains_focused(window, cx))
            || [&self.find, &self.section_input]
                .into_iter()
                .flatten()
                .any(|field| field.is_focused(window, cx))
            || self.notes.holds_focus(window, cx)
    }

    /// Every row is a different height now (the text size or a font
    /// changed): measure them again where they stand, without leaving the
    /// place.
    pub fn remeasure(&self) {
        self.list.remeasure_items(0..self.list.item_count());
    }

    /// The percentage the file is drawn at: the one chosen for it, else
    /// its part's setting.
    pub(crate) fn percent(&self, data: &Inspection, sizes: &crate::sizes::Sizes) -> u32 {
        self.percent.unwrap_or_else(|| sizes.step(part_of(data)))
    }

    /// The size the file's body text is drawn at, in pixels: its part's
    /// 100 % at `percent`, a code view's a step above its code
    /// (`CODE_STEP`). What was measured at another size is measured again.
    pub(crate) fn font_size(&self, data: &Inspection, sizes: &crate::sizes::Sizes) -> f32 {
        let part = part_of(data);
        let size = sizes.hundred(part) * self.percent(data, sizes) as f32 / 100.;
        let body = if part == crate::sizes::Part::Code {
            size + CODE_STEP
        } else {
            size
        };
        if (body - self.font_size.get()).abs() > 0.01 {
            self.font_size.set(body);
            self.remeasure();
        }
        body
    }

    /// Another section of the file came (a book's next chapter): what was
    /// of the last goes, the contents stay open as they were.
    pub fn reset(&mut self, data: &Inspection) {
        self.labels = None;
        self.collapsed = Arc::default();
        self.selected = None;
        self.selection = None;
        self.dragging = false;
        self.sideways.set_offset(gpui::point(px(0.), px(0.)));
        self.tables.borrow_mut().clear();
        self.reindex(data);
    }
    /// A new inspection replaced the content. Its `position` becomes the
    /// request offset so paging and search continue from what is shown; a
    /// book chapter found by search also reveals its first matching block.
    /// `refresh` says it is the same section read again because the file
    /// changed (a log that grew, a file saved elsewhere): the reader keeps
    /// the folds, the selection and the place they were at.
    pub fn arrived(&mut self, display: &Display, refresh: bool) {
        let data = &display.data;
        // Colors are of the text they were found in, read again or not.
        self.colors = crate::coloring::CodeColors::default();
        if refresh {
            let top = self.place(data);
            // The folds a grammar finds come with its parse: those closed
            // stay closed until it comes (`folds_arrived`).
            let parsed = data.kind == InspectionKind::Code
                && data.folds.is_empty()
                && display
                    .colors
                    .as_ref()
                    .is_some_and(|with| with.grammar.is_some());
            if !parsed {
                self.keep_folds(data);
            }
            let items = data.blocks.len() + listed(data).len();
            self.selected = self.selected.filter(|&i| i < items);
            self.selection = None;
            self.labels = None;
            self.dragging = false;
            self.reindex(data);
            self.go_to(data, top);
        } else {
            self.reset(data);
        }
        // The match the find was on was in what went; what it looks for
        // is marked in what came.
        if let Some(sought) = self.sought.as_mut() {
            sought.current = None;
        }
        self.request.offset = data.position;
        self.dragged.keep_for(&data.columns);
        // Whether it is the source is the worker's to say: its type's
        // choice (`preview::SourceTypes`), where the file has one.
        if let Some(origin) = &display.origin {
            self.request.source = origin.1.source;
        }
        self.section_input = None;
        self.offered.add(display);
        self.page_starts.clone_from(&display.page_starts);
        (self.at_edge, self.turn) = (0, crate::reader_scroll::WheelTurn::default());
        self.pages.borrow_mut().reset();
        if data.kind == InspectionKind::Archive
            && let Some(name) = self.member_wanted.take()
        {
            self.open_at_member(Some(data), name);
        }
        if std::mem::take(&mut self.land_at_end) {
            // Scrolled up out of the next section: read on from this one's
            // end; a screen at a time, from its last page.
            if self.paged() {
                self.pages.borrow_mut().last_page(&self.list);
            } else {
                self.list.scroll_to(gpui::ListOffset {
                    item_ix: self.list.item_count().saturating_sub(1),
                    offset_in_item: px(0.),
                });
            }
        }
        // A link into a chapter lands where its fragment points.
        if data.kind == InspectionKind::Book
            && !refresh
            && let Some((_, fragment)) = self
                .request
                .target
                .as_deref()
                .and_then(|target| target.split_once('#'))
            && let Some(item) = data
                .blocks
                .iter()
                .position(|block| block.anchors.iter().any(|name| name == fragment))
                .and_then(|index| self.item_of(data, index))
        {
            self.show_item(item);
        }
        // Landed: the chapter is its number now, like any other (`offset`,
        // set above), not a place inside a container to go back out of.
        if data.kind == InspectionKind::Book {
            self.request.target = None;
        }
        if data.kind == InspectionKind::Book
            && !refresh
            && let Some(query) = self.request.query.as_deref()
            && let Some((i, found)) = display.find(query, (0, 0), false)
        {
            self.reveal(data, i);
            if let Some(sought) = self.sought.as_mut() {
                sought.current = Some((i, found));
            }
        }
    }
    /// The block at the top of the view, read from the list's scroll: the
    /// first while the inspection's picture, the list's first item, is.
    fn top_block(&self, data: &Inspection) -> usize {
        let top = self.list.logical_scroll_top().item_ix.saturating_sub(1);
        top.min(data.blocks.len().saturating_sub(1))
    }
    /// What is at the top of the view, as contents index it: a block, or
    /// past the blocks a row (`blocks.len()` and its index), for what
    /// lists its rows in its contents (a history's tags).
    fn top_index(&self, data: &Inspection) -> usize {
        let top = self.list.logical_scroll_top().item_ix.saturating_sub(1);
        match top.checked_sub(data.blocks.len()) {
            Some(shown) if data.kind == InspectionKind::History => {
                data.blocks.len() + self.visible.get(shown).copied().unwrap_or(shown)
            }
            _ => self.top_block(data),
        }
    }
    /// The printed page at the top of the view: the last to start at or
    /// before it in this section, else the last of the sections before;
    /// `None` before the first (a book's front matter).
    pub(crate) fn printed_page(&self, data: &Inspection) -> Option<usize> {
        let top = self.list.logical_scroll_top().item_ix.saturating_sub(1);
        page_at(&self.page_starts, top).or_else(|| {
            data.printed_pages
                .iter()
                .rposition(|page| page.section < data.position)
        })
    }
    /// The printed page Previous (`back`) or Next goes to from the one at
    /// the top (`page_step`): never one the view is already at.
    pub(crate) fn printed_step(&self, data: &Inspection, back: bool) -> Option<usize> {
        page_step(data, &self.page_starts, self.printed_page(data), back)
    }
    /// Show printed page `index`, of this section, at the top of the view.
    /// `false` when it starts in another section. One of this section
    /// whose mark reading mode did not keep leaves the view where it is.
    fn show_printed(&self, data: &Inspection, index: usize) -> bool {
        if data
            .printed_pages
            .get(index)
            .is_none_or(|page| page.section != data.position)
        {
            return false;
        }
        if let Some(&(block, _)) = self.page_starts.iter().find(|(_, page)| *page == index)
            && let Some(item) = self.item_of(data, block)
        {
            self.list.scroll_to(gpui::ListOffset {
                item_ix: item,
                offset_in_item: px(0.),
            });
        }
        true
    }
    /// The list item that shows block or row `index` (as `find` numbers
    /// them), if it is shown: the code view and a table's rows go through
    /// `visible`, which folds and sorting reorder.
    fn item_of(&self, data: &Inspection, index: usize) -> Option<usize> {
        if data.kind == InspectionKind::Code {
            return self
                .visible
                .iter()
                .position(|&line| line == index)
                .map(|i| i + 1);
        }
        if index < data.blocks.len() {
            return Some(index + 1);
        }
        let row = index - data.blocks.len();
        self.visible
            .iter()
            .position(|&r| r == row)
            .map(|i| data.blocks.len() + i + 1)
    }
    /// What is at the top of the view now.
    fn place(&self, data: &Inspection) -> Place {
        let top = self.list.logical_scroll_top();
        let index = top.item_ix.checked_sub(1).and_then(|i| {
            if data.kind == InspectionKind::Code {
                self.visible.get(i).copied()
            } else if i < data.blocks.len() {
                Some(i)
            } else {
                self.visible
                    .get(i - data.blocks.len())
                    .map(|r| r + data.blocks.len())
            }
        });
        Place {
            index,
            offset: top.offset_in_item,
        }
    }
    /// Scroll back to `place` after the visible rows changed. A line or row
    /// that a fold now hides is stood in for by the nearest one before it,
    /// which is the fold that hides it.
    fn go_to(&self, data: &Inspection, place: Place) {
        let Some(index) = place.index else {
            return self.list.scroll_to(gpui::ListOffset {
                item_ix: 0,
                offset_in_item: place.offset,
            });
        };
        let (item, exact) = if let Some(item) = self.item_of(data, index) {
            (item, true)
        } else {
            let rows = data.kind != InspectionKind::Code;
            let base = if rows { data.blocks.len() } else { 0 };
            let wanted = index.saturating_sub(base);
            let before = self
                .visible
                .iter()
                .enumerate()
                .filter(|(_, v)| **v <= wanted)
                .max_by_key(|(_, v)| **v)
                .map_or(base, |(i, _)| base + i);
            (before + 1, false)
        };
        self.list.scroll_to(gpui::ListOffset {
            item_ix: item.min(self.list.item_count().saturating_sub(1)),
            offset_in_item: if exact { place.offset } else { px(0.) },
        });
    }
    /// Select and scroll to a block or row, expanding anything that hides it.
    fn reveal(&mut self, data: &Inspection, index: usize) {
        self.selected = Some(index);
        self.collapsed = Arc::default();
        self.reindex(data);
        if let Some(item) = self.item_of(data, index) {
            self.show_item(item);
        }
    }
    /// The block list item `item` draws, if it draws one (the first item
    /// is the inspection's picture; rows come after the blocks).
    fn block_of_item(&self, data: &Inspection, item: usize) -> Option<usize> {
        let i = item.checked_sub(1)?;
        if data.kind == InspectionKind::Code {
            self.visible.get(i).copied()
        } else {
            (i < data.blocks.len()).then_some(i)
        }
    }
    /// Label the links of the blocks in view, as last drawn: what the
    /// keyboard can reach of what the pointer can. Whether there are any.
    pub(crate) fn label_links(&mut self, data: &Inspection) -> bool {
        self.label_in_view(data, false)
    }

    /// Label what has a menu among the blocks in view (a diagram's, ADR-167),
    /// the Menu key's and Shift+F10's: a label typed opens its menu, as
    /// the right button does. Whether there is any.
    pub(crate) fn label_menus(&mut self, data: &Inspection) -> bool {
        self.label_in_view(data, true)
    }

    /// The links of the blocks in view labelled, or (`menus`) what has a
    /// menu there.
    fn label_in_view(&mut self, data: &Inspection, menus: bool) -> bool {
        let mut found = Vec::new();
        // Each link as (block, where, target, note); a picture that opens
        // alone is one, on the picture (ADR-167). A diagram's menu is on
        // the diagram, drawn or shown as its source.
        let links = |index: usize, block: &skwir_core::inspection::Block| {
            let diagram = matches!(block.picture, Some(Picture::Vector(_)));
            let (text, opens) = if menus {
                (None, diagram.then(String::new))
            } else {
                (
                    Some(crate::inspector_text::links_in(block, 0..block.text.len())),
                    block.opens.clone().filter(|_| block.picture.is_some()),
                )
            };
            text.into_iter()
                .flatten()
                .map(move |link| (index, link.block.start, link.target, link.note))
                .chain(opens.map(|opens| (index, crate::links::PICTURE, opens, false)))
        };
        if let Some(text) = &self.text {
            // The rows wholly on screen.
            let shown = text.scroll.borrow().shown();
            for row in shown {
                if let Some(block) = text.block(row as usize) {
                    found.extend(links(row as usize, block));
                }
            }
        }
        let bottom = self.list.viewport_bounds().bottom();
        let mut item = self.list.logical_scroll_top().item_ix;
        while let Some(bounds) = self
            .list
            .bounds_for_item(item)
            .filter(|_| self.text.is_none())
        {
            if bounds.top() >= bottom {
                break;
            }
            if let Some(index) = self.block_of_item(data, item)
                && let Some(block) = data.blocks.get(index)
            {
                found.extend(links(index, block));
            }
            item += 1;
        }
        let labels = crate::links::labels(found.len());
        self.labels = (!found.is_empty()).then(|| crate::links::Labels {
            links: found
                .into_iter()
                .zip(labels)
                .map(
                    |((block, at, target, note), label)| crate::links::Labelled {
                        block,
                        at,
                        label,
                        target,
                        note,
                    },
                )
                .collect(),
            typed: String::new(),
            menus,
        });
        self.labels.is_some()
    }
    /// Show line `line` (from 1) of the code view, highlighted, as a link
    /// to it asks (`src/main.rs:12`): in a text read where it is shown, once
    /// it is counted (`text_view`).
    /// Scroll to the block holding the mark `name` (`Block::anchors`: an
    /// `id`, a heading's): whether the text holds it.
    pub(crate) fn show_anchor(&mut self, data: &Inspection, name: &str) -> bool {
        let Some(item) = data
            .blocks
            .iter()
            .position(|block| block.anchors.iter().any(|anchor| anchor == name))
            .and_then(|index| self.item_of(data, index))
        else {
            return false;
        };
        self.show_item(item);
        true
    }
    pub(crate) fn show_line(&mut self, data: &Inspection, line: u32) {
        if let Some(text) = self.text.as_mut() {
            return text.show_line(u64::from(line));
        }
        let index = (line as usize).saturating_sub(1);
        if data.kind == InspectionKind::Code && index < data.blocks.len() {
            self.reveal(data, index);
        }
    }
    /// Block `index`: a row of a text read where it is shown, once read.
    pub(crate) fn block<'a>(
        &'a self,
        data: &'a Inspection,
        index: usize,
    ) -> Option<&'a skwir_core::inspection::Block> {
        match &self.text {
            Some(text) => text.block(index),
            None => data.blocks.get(index),
        }
    }
    /// Highlight a row, scrolled into view if it is shown: the member shown
    /// under a container's view is its highlighted row.
    fn highlight(&mut self, data: &Inspection, row: usize) {
        let index = data.blocks.len() + row;
        self.selected = Some(index);
        if let Some(item) = self.item_of(data, index) {
            self.show_item(item);
        }
    }
    /// The member whose row is highlighted, if one is: what a container's
    /// view previews under it.
    pub(crate) fn highlighted_member(&self, data: &Inspection) -> Option<String> {
        let row = listed(data).get(self.selected?.checked_sub(data.blocks.len())?)?;
        (!row.branch).then(|| row.target.clone()).flatten()
    }
    /// Highlight the row of `target`.
    fn highlight_target(&mut self, data: &Inspection, target: &str) {
        if let Some(row) = listed(data)
            .iter()
            .position(|row| row.target.as_deref() == Some(target))
        {
            self.highlight(data, row);
        }
    }
    /// Open an archive's list at the file `name` in it, its path there: its
    /// row highlighted, in view, the folders above it unfolded. Once the
    /// list comes, where `shown`, what is shown of the file, is none yet.
    pub(crate) fn open_at_member(&mut self, shown: Option<&Inspection>, name: Arc<str>) {
        let Some(data) = shown.filter(|data| data.kind == InspectionKind::Archive) else {
            self.member_wanted = Some(name);
            return;
        };
        if let Some(row) = row_at(&data.rows, &name) {
            self.reveal(data, data.blocks.len() + row);
        }
    }
    /// The arrows over the files of an archive or a message: `step` goes
    /// `delta` rows up or down among those shown, from the highlighted one
    /// (from either end with none); `fold` opens (1) or closes (-1) the
    /// folder highlighted, goes into it once open, and from a closed folder
    /// or a file goes up to the folder holding it. The member reached, if
    /// any, is what to preview: a folder or a file that cannot be opened is
    /// only highlighted.
    pub(crate) fn walk(&mut self, data: &Inspection, action: &str, delta: isize) -> Option<String> {
        let rows = listed(data);
        let current = self
            .selected
            .and_then(|index| index.checked_sub(data.blocks.len()))
            .filter(|&row| row < rows.len());
        let reached = match (action, current) {
            ("step", _) => {
                let at = current.and_then(|row| self.visible.iter().position(|&r| r == row));
                let last = self.visible.len().checked_sub(1)?;
                let to = match at {
                    Some(at) => at.saturating_add_signed(delta).min(last),
                    None if delta > 0 => 0,
                    None => last,
                };
                (Some(to) != at).then(|| self.visible[to])?
            }
            ("fold", Some(row)) => {
                let folder = rows[row].branch;
                let open = folder && !self.collapsed.contains(&row);
                match (delta > 0, folder, open) {
                    // Open a closed folder, close an open one: no row moves.
                    (true, true, false) | (false, true, true) => {
                        self.toggle_collapsed(data, row);
                        return None;
                    }
                    (true, true, true) => {
                        return self.walk(data, "step", 1);
                    }
                    (true, false, _) => return None,
                    // Up to the folder holding it.
                    (false, _, _) => {
                        let depth = rows[row].depth;
                        (0..row).rev().find(|&r| rows[r].depth < depth)?
                    }
                }
            }
            _ => return None,
        };
        self.highlight(data, reached);
        let row = &rows[reached];
        (!row.branch).then(|| row.target.clone()).flatten()
    }
    /// Keep closed only the folds `data` has: a code view's own, else
    /// those its grammar found; an archive's folders.
    fn keep_folds(&mut self, data: &Inspection) {
        let folds: BTreeSet<usize> = if data.kind == InspectionKind::Code {
            self.code_folds(data)
                .iter()
                .map(|fold| fold.start)
                .collect()
        } else {
            (0..data.rows.len())
                .filter(|&i| data.rows[i].branch)
                .collect()
        };
        if folds.is_superset(&self.collapsed) {
            return;
        }
        self.collapsed = Arc::new(self.collapsed.intersection(&folds).copied().collect());
    }
    /// The parse of a code view arrived, with the folds its grammar found
    /// or none: the folds kept closed through a refresh close again where
    /// they still are; the others are forgotten.
    pub(crate) fn folds_arrived(&mut self, data: &Inspection) {
        if data.kind != InspectionKind::Code || !data.folds.is_empty() {
            return;
        }
        self.keep_folds(data);
        if !self.collapsed.is_empty() {
            self.relayout(data);
        }
    }
    fn toggle_collapsed(&mut self, data: &Inspection, index: usize) {
        let collapsed = Arc::make_mut(&mut self.collapsed);
        if !collapsed.remove(&index) {
            collapsed.insert(index);
        }
        self.relayout(data);
    }
    fn collapse_all(&mut self, data: &Inspection, collapse: bool) {
        self.collapsed = Arc::new(if !collapse {
            BTreeSet::new()
        } else if data.kind == InspectionKind::Code {
            self.code_folds(data)
                .iter()
                .map(|fold| fold.start)
                .collect()
        } else {
            data.rows
                .iter()
                .enumerate()
                .filter_map(|(i, r)| r.branch.then_some(i))
                .collect()
        });
        self.relayout(data);
    }
    #[cfg(test)]
    fn visible(&self) -> &[usize] {
        &self.visible
    }
    /// The folds of a code view: its inspection's own, else those the
    /// tree-sitter grammar coloring it found, once it is parsed.
    fn code_folds<'a>(&'a self, data: &'a Inspection) -> &'a [std::ops::Range<usize>] {
        match self.colors.folds() {
            Some(folds) if data.folds.is_empty() => &folds[..],
            _ => &data.folds[..],
        }
    }
    /// A code file's definitions, as the tree-sitter grammar coloring it
    /// found them, once it is parsed.
    pub(crate) fn symbols(&self) -> Option<&Arc<crate::outline::Symbols>> {
        match &self.text {
            Some(text) => text.outline(),
            None => self.colors.outline(),
        }
    }
    /// The line at the top of a code view or a text read where it is
    /// shown, from 0, once it is read.
    fn top_line(&self) -> Option<u64> {
        if let Some(text) = &self.text {
            return text.line_of(text.scroll.borrow().top);
        }
        let top = self.list.logical_scroll_top().item_ix.checked_sub(1)?;
        self.visible.get(top).map(|&line| line as u64)
    }
    /// Whether the byte view shows the file, which it searches whole:
    /// chosen (View as hex) or the automatic one, which both answer as
    /// bytes (`InspectionKind::Hex`).
    fn hex_file(kind: InspectionKind) -> bool {
        kind == InspectionKind::Hex
    }
    /// What a row is worth before it has been drawn. A list only measures
    /// what it renders, so without an estimate for the rest the scrollbar
    /// would describe the few blocks on screen instead of the document.
    /// A code line is one line; anything else is a short paragraph. Measured
    /// rows replace the estimate as they are drawn.
    fn row_estimate(&self, data: &Inspection) -> gpui::Pixels {
        px(match data.kind {
            InspectionKind::Code => crate::code_preview::line_height(self.font_size.get()),
            InspectionKind::Hex | InspectionKind::Archive | InspectionKind::Table => 24.,
            // Its summary over its author and date.
            InspectionKind::History => self.font_size.get() * 2.8 + 8.,
            // Prose wraps: call it two and a half lines and the space around
            // them, between a heading and a long paragraph.
            _ => self.font_size.get() * 1.5 * 2.5 + 16.,
        })
    }
    /// The visible rows changed under the reader (a fold, a sort): rebuild
    /// them and stay where the reader was, instead of the top.
    fn relayout(&mut self, data: &Inspection) {
        let place = self.place(data);
        self.reindex(data);
        self.go_to(data, place);
    }
    /// Work out the visible rows and give the list one item per block and
    /// row. The list forgets where it was: callers say where to go.
    fn reindex(&mut self, data: &Inspection) {
        let estimate = self.row_estimate(data);
        if data.kind == InspectionKind::Code {
            let visible = crate::code_preview::visible(
                self.code_folds(data),
                data.blocks.len(),
                &self.collapsed,
            );
            self.visible = Arc::new(visible);
            self.list
                .reset_with_uniform_height(self.visible.len() + 1, estimate);
            return;
        }
        self.visible = Arc::new(visible_rows(data, &self.collapsed, self.sort));
        // Read a screen at a time, a spacer ends the list (`inspector_pages`).
        let spacer = usize::from(self.paged());
        self.list.reset_with_uniform_height(
            data.blocks.len() + self.visible.len() + 1 + spacer,
            estimate,
        );
    }
}
/// What changes a container's view alone, so it is done on the view kept
/// above a member in the panel's place (`Shell::with_parked`). Anything
/// else (another presentation, a page) shows the container again first.
const VIEW_ONLY: &[&str] = &[
    "search",
    "find_next",
    "find_previous",
    "find_close",
    "select_all",
    "find",
    "text_down",
    "text_move",
    "text_up",
    "copy",
    "sort",
    "select",
    "collapse",
    "expand_all",
    "collapse_all",
    "reset",
    "text_size",
    "larger",
    "smaller",
    "outline",
    "block",
    "line",
    "link",
    "links",
    "links_close",
    "label_key",
    "scroll",
];

impl Shell {
    /// `ui.inspect`: on the inspection shown, or on the view of the
    /// container kept above the member shown when that has the keyboard
    /// (a press in it gives it the keyboard first).
    pub fn inspect_command(
        &mut self,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.container_has_keyboard(window, cx) {
            return self.container_command(args, window, cx);
        }
        // The highlight of an archive's or a message's files is what is
        // previewed: what moved it alone (a find) onto a member opens it.
        // Leaving a member is no such move, though its row is highlighted.
        let action = args["action"].as_str().unwrap_or("auto");
        if !VIEW_ONLY.contains(&action) {
            return self.inspect_here(args, window, cx);
        }
        let before = self.highlighted_member();
        self.inspect_here(args, window, cx);
        if let Some(target) = self.highlighted_member()
            && Some(&target) != before.as_ref()
        {
            let args = serde_json::json!({"action":"target","target":target});
            self.inspect_here(&args, window, cx);
        }
    }

    /// Ctrl and the wheel over an inspection's text: Larger or Smaller text
    /// on the view under the pointer, the panel's or the container's kept
    /// above a member (`parked`).
    pub(crate) fn inspect_text_step(
        &mut self,
        larger: bool,
        parked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let args = serde_json::json!({"action": if larger { "larger" } else { "smaller" }});
        if parked {
            self.with_parked(|this| this.inspect_here(&args, window, cx));
        } else {
            self.inspect_here(&args, window, cx);
        }
    }

    /// The member highlighted in the files of the archive or the message the
    /// panel shows.
    fn highlighted_member(&self) -> Option<String> {
        match &self.preview.content {
            Some(PreviewContent::Inspection(display)) if kept_rows(display.data.kind) => {
                self.preview.inspection.highlighted_member(&display.data)
            }
            _ => None,
        }
    }

    /// Whether a press on a text is selecting it, in the inspection shown
    /// or in the container's view kept above a member: what a release
    /// ends (`inspector_text::released`).
    pub(crate) fn selecting_text(&self) -> bool {
        self.preview.inspection.dragging
            || self
                .preview
                .parked()
                .is_some_and(|kept| kept.state.dragging)
    }

    /// The member highlighted in the container's view kept above a member.
    fn parked_member(&self) -> Option<String> {
        let parked = self.preview.parked()?;
        parked.state.highlighted_member(&parked.display.data)
    }

    /// `ui.inspect` on the container's view kept above a member.
    fn container_command(
        &mut self,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let action = args["action"].as_str().unwrap_or("auto");
        match action {
            "back" => {
                self.close_member(window, cx);
            }
            // Another of its files: previewed in the member's place.
            "target" => self.inspect_here(
                &serde_json::json!({"action":"sibling","target":args["target"]}),
                window,
                cx,
            ),
            "step" | "fold" => {
                let delta = args["delta"].as_i64().unwrap_or(1) as isize;
                let reached = self
                    .with_parked(|this| {
                        let parked = this.preview.content.as_ref();
                        let Some(PreviewContent::Inspection(display)) = parked else {
                            return None;
                        };
                        this.preview.inspection.walk(&display.data, action, delta)
                    })
                    .flatten();
                if let Some(target) = reached {
                    let args = serde_json::json!({"action":"sibling","target":target});
                    self.inspect_here(&args, window, cx);
                }
                cx.notify();
            }
            _ if VIEW_ONLY.contains(&action) => {
                let before = self.parked_member();
                self.with_parked(|this| this.inspect_here(args, window, cx));
                // The highlight leads: a find that moved it onto another
                // member previews that one.
                if let Some(target) = self.parked_member()
                    && Some(&target) != before.as_ref()
                {
                    let args = serde_json::json!({"action":"sibling","target":target});
                    self.inspect_here(&args, window, cx);
                }
            }
            _ => {
                if self.close_member(window, cx) {
                    self.inspect_here(args, window, cx);
                }
            }
        }
    }

    /// `ui.inspect` on the inspection the panel shows.
    pub(crate) fn inspect_here(
        &mut self,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let action = args["action"].as_str().unwrap_or("auto");
        // Out of a member shown under its container's view, or up the
        // trail to one: the container's view takes the panel back as it
        // was left, without reading it again.
        if action == "back" && self.close_member(window, cx) {
            return;
        }
        if action == "ascend"
            && self.ascend_to_container(args["depth"].as_u64().unwrap_or(0) as usize, window, cx)
        {
            return;
        }
        match action {
            "search" => return self.inspect_find_open(window, cx),
            "find_next" | "find_previous" => {
                let Some(find) = &self.preview.inspection.find else {
                    return self.inspect_find_open(window, cx);
                };
                let value = find.text(cx);
                if !value.is_empty() {
                    let back = action == "find_previous";
                    let args = serde_json::json!({"action":"find","value":value,"back":back});
                    self.inspect_here(&args, window, cx);
                }
                return;
            }
            "find_close" => {
                self.preview.inspection.find = None;
                self.preview.inspection.sought = None;
                if let Some(focus) = &self.preview.inspection.focus {
                    window.focus(focus, cx);
                }
                return cx.notify();
            }
            "section_edit" => return self.inspect_section_edit(window, cx),
            // The arrows over an archive's or a message's files: the member
            // reached is previewed under them.
            "step" | "fold" => {
                let delta = args["delta"].as_i64().unwrap_or(1) as isize;
                let Some(PreviewContent::Inspection(display)) = &self.preview.content else {
                    return;
                };
                if !kept_rows(display.data.kind) {
                    return;
                }
                if let Some(target) = self.preview.inspection.walk(&display.data, action, delta) {
                    let args = serde_json::json!({"action":"target","target":target});
                    self.inspect_here(&args, window, cx);
                }
                return cx.notify();
            }
            "section_cancel" => {
                self.preview.inspection.section_input = None;
                if let Some(focus) = &self.preview.inspection.focus {
                    window.focus(focus, cx);
                }
                return cx.notify();
            }
            "section_submit" => {
                let Some(PreviewContent::Inspection(display)) = &self.preview.content else {
                    return;
                };
                // A printed page is found by its number as printed.
                if counts_printed(self, &display.data) {
                    let pages = &display.data.printed_pages;
                    let typed = self
                        .preview
                        .inspection
                        .section_input
                        .as_ref()
                        .map(|field| field.text(cx).trim().to_lowercase())
                        .unwrap_or_default();
                    let Some(index) = pages
                        .iter()
                        .position(|page| page.label.to_lowercase() == typed)
                    else {
                        let (first, last) = (&pages[0].label, &pages[pages.len() - 1].label);
                        return self.set_status(
                            words!(
                                inspector_page_printed_refused = "Enter a page number printed in the book, from { $first } to { $last }",
                                first = first.as_str(),
                                last = last.as_str(),
                                note = "Said where a page typed is none of the book's printed pages. first, last: its first and last printed page numbers."
                            ),
                            true,
                            cx,
                        );
                    };
                    let args = serde_json::json!({"action":"section_cancel"});
                    self.inspect_here(&args, window, cx);
                    let args = serde_json::json!({"action":"printed","index":index});
                    return self.run("ui.inspect", args, window, cx);
                }
                let sections = display.data.sections;
                let number = self
                    .preview
                    .inspection
                    .section_input
                    .as_ref()
                    .and_then(|field| field.text(cx).trim().parse::<u64>().ok())
                    .filter(|n| (1..=sections).contains(n));
                let Some(number) = number else {
                    return self.set_status(
                        words!(
                            inspector_chapter_refused = "Enter a chapter number from 1 to { $last }",
                            last = sections,
                            note = "Said where a chapter typed is none of the book's. last: its last chapter's number."
                        ),
                        true,
                        cx,
                    );
                };
                let args = serde_json::json!({"action":"section_cancel"});
                self.inspect_here(&args, window, cx);
                let args = serde_json::json!({"action":"page","offset":number - 1});
                return self.run("ui.inspect", args, window, cx);
            }
            "offset" => {
                let (pane, generation) = (self.pane, self.preview.generation);
                self.open_prompt(
                    crate::prompts::PromptKind::InspectJump { pane, generation },
                    jump_to_offset(),
                    "",
                    None,
                    window,
                    cx,
                );
                return;
            }
            _ => {}
        }
        let kind = match &self.preview.content {
            Some(PreviewContent::Inspection(display)) => Some(display.data.kind),
            _ => None,
        };
        // A find asked again: what its field said of the last one goes.
        if action == "find"
            && let Some(find) = &self.preview.inspection.find
        {
            find.hush();
        }
        // A text or bytes read where they are shown find, copy and scroll
        // the file.
        if matches!(action, "find" | "copy" | "select_all" | "scroll")
            && self.text_action(action, args, cx)
        {
            return;
        }
        if matches!(action, "find" | "copy" | "jump") && self.bytes_action(action, args, cx) {
            return;
        }
        if action == "scroll" {
            return self.inspect_scroll(args, window, cx);
        }
        if let Some(PreviewContent::Inspection(display)) = &self.preview.content {
            match action {
                // The links in view labelled, or no longer.
                "links" => {
                    let state = &mut self.preview.inspection;
                    if state.labels.take().is_none() && !state.label_links(&display.data) {
                        self.set_status(
                            words!(
                                inspector_no_link = "No link in view",
                                note = "Said where links are asked to be labelled for keys and none is in view."
                            ),
                            false,
                            cx,
                        );
                    }
                    return cx.notify();
                }
                // The Menu key, Shift+F10: a history's chosen commit's
                // menu, else what has a menu in view labelled (a diagram's),
                // a label typed opening it.
                "menus" => {
                    let chosen = self
                        .preview
                        .inspection
                        .selected
                        .filter(|index| *index >= display.data.blocks.len());
                    if display.data.kind == InspectionKind::History {
                        // Each commit has a menu: the chosen one's, as the
                        // files' pane opens the chosen file's.
                        let Some(index) = chosen else {
                            return self.set_status(
                                words!(
                                    inspector_choose_commit = "Choose a commit to open its menu",
                                    note = "Said where the Menu key or Shift+F10 asks for a menu in a history of commits and none is chosen."
                                ),
                                false,
                                cx,
                            );
                        };
                        let pane = self.pane;
                        self.open_commit_menu(false, index, gpui::Point::default(), window, cx);
                        if let Some(menu) = &mut self.menu {
                            menu.highlighted = Some(0);
                            menu.keyboard = Some(crate::menu::KeyboardAnchor::new(
                                crate::menu::MenuHost::Preview(pane, index),
                            ));
                        }
                        return;
                    }
                    // Pressed again, the menus' labels go; over the links'
                    // labels, the menus' take their place.
                    let state = &mut self.preview.inspection;
                    let shown = state.labels.take().is_some_and(|labels| labels.menus);
                    if !shown && !state.label_menus(&display.data) {
                        self.set_status(
                            words!(
                                inspector_no_menu = "Nothing in view has a menu",
                                note = "Said where the Menu key or Shift+F10 asks for the menus of what a preview shows (a diagram's) and nothing in view has one."
                            ),
                            false,
                            cx,
                        );
                    }
                    return cx.notify();
                }
                // A diagram's menu (ADR-167): looked at alone, copied as a
                // picture, saved beside its document, its source.
                "picture_menu" => {
                    let index = args["index"].as_u64().unwrap_or(0) as usize;
                    let Some(block) = display.data.blocks.get(index) else {
                        return;
                    };
                    let Some(Picture::Vector(vector)) = &block.picture else {
                        return;
                    };
                    // From the keyboard (a picture's label with Shift), it
                    // hangs from the diagram as next drawn.
                    let at = match (args["x"].as_f64(), args["y"].as_f64()) {
                        (Some(x), Some(y)) => Some(gpui::point(px(x as f32), px(y as f32))),
                        _ => None,
                    };
                    let inspect = |args: serde_json::Value| {
                        skwir_core::command::Invocation::with_args("ui.inspect", &args)
                    };
                    let shown = self.preview.inspection.as_source.contains(&index);
                    let mut items = Vec::new();
                    if let Some(target) = block.opens.clone().filter(|_| !shown) {
                        items.push(skwir_core::registry::MenuItem::new(
                            "preview",
                            words!(
                                inspector_picture_open = "Open Alone",
                                note = "A menu item of a document's diagram or picture: look at it alone in the preview, where it zooms; Escape gives the page back."
                            ),
                            "image",
                            0,
                            inspect(serde_json::json!({"action": "picture", "target": target})),
                        ));
                    }
                    items.push(skwir_core::registry::MenuItem::new(
                        "preview",
                        words!(
                            inspector_picture_copy = "Copy Picture",
                            note = "A menu item of a document's diagram: copy it to the clipboard as a picture (PNG), to paste into another application."
                        ),
                        "copy",
                        100,
                        inspect(serde_json::json!({"action": "picture_copy", "index": index})),
                    ));
                    items.push(skwir_core::registry::MenuItem::new(
                        "preview",
                        words!(
                            inspector_picture_copy_source = "Copy Source",
                            note = "A menu item of a document's diagram: copy the text it is written in (its Mermaid code)."
                        ),
                        "copy",
                        101,
                        skwir_core::command::Invocation::with_args(
                            "ui.copy_text",
                            &serde_json::json!({
                                "text": &*vector.written,
                                "what": words!(
                                    inspector_the_source = "the diagram's source",
                                    note = "What was copied, said after Copied (Copied the diagram's source)."
                                )
                                .to_data(),
                            }),
                        ),
                    ));
                    // Saved beside the document, where it is a file of a
                    // folder (not a member of another; a README standing
                    // for its folder is one).
                    if self.preview.nested.len() <= usize::from(self.preview.stand_in().is_some()) {
                        for (order, format, title) in [
                            (
                                300,
                                "png",
                                words!(
                                    inspector_picture_save_png = "Save as PNG",
                                    note = "A menu item of a document's diagram: save it as a PNG picture in the document's folder, named after the diagram (undoable)."
                                ),
                            ),
                            (
                                301,
                                "svg",
                                words!(
                                    inspector_picture_save_svg = "Save as SVG",
                                    note = "A menu item of a document's diagram: save it as an SVG drawing in the document's folder, named after the diagram (undoable)."
                                ),
                            ),
                        ] {
                            items.push(skwir_core::registry::MenuItem::new(
                                "preview",
                                title,
                                "",
                                order,
                                inspect(serde_json::json!({
                                    "action": "picture_save",
                                    "index": index,
                                    "format": format,
                                })),
                            ));
                        }
                    }
                    items.push(skwir_core::registry::MenuItem::new(
                        "preview",
                        if shown {
                            words!(
                                inspector_picture_show_diagram = "Show Diagram",
                                note = "A menu item of a document's diagram shown as its source: draw it again."
                            )
                        } else {
                            words!(
                                inspector_picture_show_source = "Show Source",
                                note = "A menu item of a document's diagram: show the code it is written in, in its place, instead of the drawing."
                            )
                        },
                        "code",
                        400,
                        inspect(serde_json::json!({"action": "picture_source", "index": index})),
                    ));
                    // From the keyboard, its first item ready for Enter.
                    let pane = self.pane;
                    if let Some(menu) = self.open_menu(at.unwrap_or_default(), items, window, cx)
                        && at.is_none()
                    {
                        menu.highlighted = Some(0);
                        menu.keyboard = Some(crate::menu::KeyboardAnchor::new(
                            crate::menu::MenuHost::Preview(pane, index),
                        ));
                    }
                    return;
                }
                "picture_source" => {
                    let index = args["index"].as_u64().unwrap_or(0) as usize;
                    let shown = Rc::make_mut(&mut self.preview.inspection.as_source);
                    if !shown.remove(&index) {
                        shown.insert(index);
                    }
                    return cx.notify();
                }
                "picture_copy" | "picture_save" => {
                    let index = args["index"].as_u64().unwrap_or(0) as usize;
                    let Some(Picture::Vector(vector)) = display
                        .data
                        .blocks
                        .get(index)
                        .and_then(|block| block.picture.clone())
                    else {
                        return;
                    };
                    // Its number is the one it opens alone as: a block
                    // split in pieces counts once.
                    let number = display.data.blocks[index]
                        .opens
                        .as_deref()
                        .and_then(skwir_platform::diagram::numbered)
                        .map_or(1, |n| n + 1);
                    // Copied or saved on what it is shown on
                    // (`Vector::ground`): it leaves the window, to a page
                    // of any color.
                    if action == "picture_copy" {
                        return self.copy_diagram(vector, window, cx);
                    }
                    let svg = args["format"].as_str() == Some("svg");
                    return self.save_diagram(vector, number, svg, window, cx);
                }
                "links_close" => {
                    self.preview.inspection.labels = None;
                    return cx.notify();
                }
                "label_key" => {
                    let Some(labels) = self.preview.inspection.labels.as_mut() else {
                        return;
                    };
                    let key = args["key"].as_str().unwrap_or("");
                    if key == "backspace" {
                        labels.typed.pop();
                        return cx.notify();
                    }
                    let mut letters = key.chars();
                    let (Some(letter), None) = (letters.next(), letters.next()) else {
                        return;
                    };
                    if !letter.is_ascii_alphabetic() {
                        return;
                    }
                    labels.typed.push(letter.to_ascii_lowercase());
                    let tab = args["shift"].as_bool() == Some(true) || letter.is_ascii_uppercase();
                    let picked = labels
                        .links
                        .iter()
                        .find(|link| link.label == labels.typed)
                        .map(|link| {
                            // What has a menu labelled: its menu, as the
                            // right button opens it.
                            if labels.menus {
                                return serde_json::json!({
                                    "action": "picture_menu",
                                    "index": link.block,
                                });
                            }
                            if link.at == crate::links::PICTURE {
                                return serde_json::json!({
                                    "action": "picture",
                                    "target": link.target,
                                });
                            }
                            serde_json::json!({
                                "action": "link",
                                "target": link.target,
                                "note": link.note,
                                "tab": tab,
                                "keys": true,
                            })
                        });
                    let matches = labels
                        .links
                        .iter()
                        .any(|link| link.label.starts_with(labels.typed.as_str()));
                    let menus = labels.menus;
                    if picked.is_some() || !matches {
                        self.preview.inspection.labels = None;
                    }
                    cx.notify();
                    match picked {
                        Some(link) => return self.inspect_here(&link, window, cx),
                        None if !matches => {
                            let said = if menus {
                                words!(
                                    inspector_no_menu_label = "Nothing has that label",
                                    note = "Said where what was typed to pick something whose menu opens (a labelled diagram) names none."
                                )
                            } else {
                                words!(
                                    inspector_no_label = "No link has that label",
                                    note = "Said where what was typed to pick a labelled link names none."
                                )
                            };
                            return self.set_status(said, false, cx);
                        }
                        None => return,
                    }
                }
                "text_down" | "text_move" => {
                    if action == "text_move" && !self.preview.inspection.dragging {
                        return;
                    }
                    let index = args["index"].as_u64().unwrap_or(0) as usize;
                    if let Some(block) = self.preview.inspection.block(&display.data, index) {
                        let mut offset =
                            (args["offset"].as_u64().unwrap_or(0) as usize).min(block.text.len());
                        while !block.text.is_char_boundary(offset) {
                            offset -= 1;
                        }
                        let state = &mut self.preview.inspection;
                        state.selected = Some(index);
                        if action == "text_down" {
                            if let Some(focus) = &state.focus {
                                window.focus(focus, cx);
                            }
                            state.selection = Some(crate::inspector_text::Selection {
                                start: (index, offset),
                                end: (index, offset),
                            });
                            state.dragging = true;
                        } else if let Some(selection) = &mut state.selection {
                            selection.end = (index, offset);
                        }
                        cx.notify();
                    }
                    return;
                }
                "text_up" => {
                    self.preview.inspection.dragging = false;
                    return;
                }
                "select_all" => {
                    if let Some(last) = display.data.blocks.len().checked_sub(1) {
                        self.preview.inspection.selection =
                            Some(crate::inspector_text::Selection {
                                start: (0, 0),
                                end: (last, display.data.blocks[last].text.len()),
                            });
                        cx.notify();
                    }
                    return;
                }
                "copy" => {
                    if let Some(text) = self
                        .preview
                        .inspection
                        .selection
                        .and_then(|s| s.text(&display.data.blocks))
                    {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                        return;
                    }

                    let text = self
                        .preview
                        .inspection
                        .selected
                        .and_then(|i| {
                            display
                                .data
                                .blocks
                                .get(i)
                                .map(|b| b.copied(0..b.text.len()).into_owned())
                                .or_else(|| {
                                    listed(&display.data)
                                        .get(i.saturating_sub(display.data.blocks.len()))
                                        .map(|r| match (&r.target, display.data.kind) {
                                            // A commit is copied as its id, whole.
                                            (Some(target), InspectionKind::History) => {
                                                skwir_core::inspection::commit_of(target).to_owned()
                                            }
                                            _ => r.cells.join("\t"),
                                        })
                                })
                        })
                        .unwrap_or_else(|| {
                            // A drawing is copied as what it says.
                            let blocks = display
                                .data
                                .blocks
                                .iter()
                                .map(|b| b.copied(0..b.text.len()).into_owned());
                            let rows = listed(&display.data).iter().map(|r| r.cells.join("\t"));
                            blocks.chain(rows).collect::<Vec<_>>().join("\n")
                        });
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                    return;
                }
                "sort" => {
                    // First click ascending, second descending, third the file's order.
                    let column = args["column"].as_u64().unwrap_or(0) as usize;
                    let state = &mut self.preview.inspection;
                    state.sort = match state.sort {
                        Some((current, true)) if current == column => Some((column, false)),
                        Some((current, false)) if current == column => None,
                        _ => Some((column, true)),
                    };
                    state.selected = None;
                    let data = display.data.clone();
                    state.relayout(&data);
                    cx.notify();
                    return;
                }
                // A row chosen and brought into view, nothing opened (a
                // history's tag, from its contents).
                "row" => {
                    let index = args["index"].as_u64().map(|i| i as usize);
                    let state = &mut self.preview.inspection;
                    state.selected = index;
                    if let Some(item) = index.and_then(|i| state.item_of(&display.data, i)) {
                        state.show_item(item);
                    }
                    cx.notify();
                    return;
                }
                "select" => {
                    self.preview.inspection.selected = args["index"].as_u64().map(|i| i as usize);
                    if let Some(focus) = &self.preview.inspection.focus {
                        window.focus(focus, cx);
                    }
                    cx.notify();
                    return;
                }
                "collapse" => {
                    if let Some(i) = args["index"].as_u64() {
                        self.preview
                            .inspection
                            .toggle_collapsed(&display.data, i as usize);
                    }
                    cx.notify();
                    return;
                }
                "expand_all" | "collapse_all"
                    if matches!(
                        display.data.kind,
                        InspectionKind::Archive | InspectionKind::Code
                    ) =>
                {
                    self.preview
                        .inspection
                        .collapse_all(&display.data, action == "collapse_all");
                    cx.notify();
                    return;
                }
                // A printed page: in this section, brought to the top; in
                // another, that section opened at its mark.
                "printed" => {
                    let index = args["index"].as_u64().unwrap_or(0) as usize;
                    let Some(page) = display.data.printed_pages.get(index) else {
                        return;
                    };
                    if self.preview.inspection.show_printed(&display.data, index) {
                        cx.notify();
                        return;
                    }
                    let args = serde_json::json!({"action":"target","target":page.target});
                    return self.inspect_here(&args, window, cx);
                }
                "reset" | "text_size" => {
                    let (low, high) = (
                        crate::sizes::PREVIEW_STEPS[0],
                        crate::sizes::PREVIEW_STEPS[crate::sizes::PREVIEW_STEPS.len() - 1],
                    );
                    let state = &mut self.preview.inspection;
                    // Reset: back to the size its part's setting says.
                    state.percent = args["percent"]
                        .as_u64()
                        .map(|percent| u32::try_from(percent).unwrap_or(high).clamp(low, high));
                    // The size picker closes on its choice.
                    if let Some(popup) = self.preview.menu.take_if(|popup| popup.kind == "text") {
                        popup.restore(window, cx);
                    }
                    cx.notify();
                    return;
                }
                "larger" | "smaller" => {
                    let sizes = cx.global::<Theme>().sizes;
                    let state = &mut self.preview.inspection;
                    let now = state.percent(&display.data, &sizes);
                    state.percent = Some(crate::sizes::preview_stepped(now, action == "larger"));
                    cx.notify();
                    return;
                }
                "outline" => {
                    self.preview.inspection.outline = !self.preview.inspection.outline;
                    cx.notify();
                    return;
                }
                "block" => {
                    let state = &self.preview.inspection;
                    if let Some(item) = args["index"]
                        .as_u64()
                        .and_then(|i| state.item_of(&display.data, i as usize))
                    {
                        state.show_item(item);
                    }
                    cx.notify();
                    return;
                }
                // A line of code (from 1), as a code file's contents lead:
                // a text read where it is shown finds it on a worker.
                "line" => {
                    if let Some(line) = args["line"].as_u64() {
                        let line = u32::try_from(line).unwrap_or(u32::MAX);
                        self.preview.inspection.show_line(&display.data, line);
                        self.ask_text();
                    }
                    cx.notify();
                    return;
                }
                // The hex provider searches the whole file itself, forward
                // only; Find sets a font's specimen text. Everything else
                // searches the loaded section after the selected item (before
                // it, `back`). A book falls back to its provider for the
                // following chapters.
                "find"
                    if args["back"].as_bool() == Some(true)
                        && State::hex_file(display.data.kind) =>
                {
                    return self.find_said(crate::bytes_view::forward_only(), false, cx);
                }
                "find"
                    if !State::hex_file(display.data.kind)
                        && display.data.kind != InspectionKind::Font =>
                {
                    let query = args["value"].as_str().unwrap_or("").to_owned();
                    let book = display.data.kind == InspectionKind::Book;
                    let back = args["back"].as_bool() == Some(true);
                    let state = &mut self.preview.inspection;
                    let top = if back { (usize::MAX, 0) } else { (0, 0) };
                    let from = state.find_from(&query, back, top);
                    let found = if back {
                        display.find_back(&query, from, !book)
                    } else {
                        display.find(&query, from, !book)
                    };
                    if let Some((i, found)) = found {
                        state.reveal(&display.data, i);
                        if let Some(sought) = state.sought.as_mut() {
                            sought.current = Some((i, found));
                        }
                        cx.notify();
                        return;
                    }
                    if !book || back {
                        let none = if book {
                            words!(
                                inspector_no_earlier_match = "No earlier match in this chapter",
                                note = "In a book's find field, asked for the match before: there is none in this chapter."
                            )
                        } else {
                            words!(
                                inspector_no_match = "No match in this section",
                                note = "In a preview's find field: the words looked for are nowhere in what is shown (a sheet, a page of rows)."
                            )
                        };
                        return self.find_said(none, false, cx);
                    }
                }
                _ => {}
            }
        }
        if action == "way" {
            self.inspect_way(args, window, cx);
            return;
        }
        if action == "link" {
            // A press that ended a selection is not a click on a link; a
            // label typed is.
            if args["keys"].as_bool() != Some(true)
                && self
                    .preview
                    .inspection
                    .selection
                    .is_some_and(|s| s.start != s.end)
            {
                return;
            }
            // A reference to a note opens the note under it, where the
            // reading goes on; only a link to no note goes there.
            if let (Some(reference), Some(target), Some(x), Some(y)) = (
                crate::note_popover::Reference::of(args),
                args["target"].as_str(),
                args["x"].as_f64(),
                args["y"].as_f64(),
            ) && self.open_note(
                target,
                reference,
                gpui::point(px(x as f32), px(y as f32)),
                window,
                cx,
            ) {
                return;
            }
            if let Some(anchor) = args["target"].as_str().and_then(|s| s.strip_prefix('#')) {
                let anchor = skwir_platform::uri::percent_decode(anchor);
                let anchor = String::from_utf8_lossy(&anchor).into_owned();
                self.show_mark(crate::links::Mark::Anchor(anchor), cx);
                return;
            }
            let href = args["target"].as_str().unwrap_or("");
            // Only a book's links to its own pages mean something inside
            // a container: those fall through to the provider below.
            if kind != Some(InspectionKind::Book) || crate::links::is_address(href) {
                let tab = args["tab"].as_bool() == Some(true);
                self.follow_document_link(href, tab, window, cx);
                return;
            }
        }
        // A member of a container is previewed as the file it is: the panel
        // goes down into it and the header's trail is the way back up.
        // A table's rows lead somewhere only in a playlist: a CSV has no targets.
        let container = matches!(
            kind,
            Some(
                InspectionKind::Archive
                    | InspectionKind::Mail
                    | InspectionKind::Table
                    | InspectionKind::History
            )
        );
        match action {
            // A document's picture, looked at as a picture (ADR-167): the
            // provider writes it out, or names its file, and the page is
            // set aside whole, given back as it was on Escape.
            "picture" => {
                let Some(target) = args["target"].as_str() else {
                    return;
                };
                // Only from a page shown: nothing else is set aside.
                if !matches!(self.preview.content, Some(PreviewContent::Inspection(_))) {
                    return;
                }
                if self.preview.nested.len() >= crate::preview::NESTING {
                    self.set_status(too_deep(), false, cx);
                    return;
                }
                let Some(PreviewContent::Inspection(display)) = self.preview.content.take() else {
                    return;
                };
                self.preview.descend = Some(target.to_owned());
                let state = std::mem::take(&mut self.preview.inspection);
                let diagrams = crate::members::drawn_look(&display);
                self.preview.container_asked = Some(crate::members::Parked {
                    display,
                    state,
                    depth: self.preview.nested.len(),
                    focus: cx.focus_handle(),
                    aside: true,
                    diagrams,
                });
                let member = self
                    .preview
                    .member_focus
                    .get_or_insert_with(|| cx.focus_handle())
                    .clone();
                // The picture takes the keyboard, clicked or picked by its
                // label: its Escape gives the page back.
                window.focus(&member, cx);
            }
            "target" if container => {
                if self.preview.nested.len() >= crate::preview::NESTING {
                    self.set_status(too_deep(), false, cx);
                    return;
                }
                self.preview.descend = args["target"].as_str().map(str::to_owned);
                // An archive's or a message's view stays above the member, as
                // it is, its row highlighted; what has the keyboard keeps it.
                if let (Some(target), Some(kind)) = (self.preview.descend.clone(), kind)
                    && kept_rows(kind)
                    && let Some(PreviewContent::Inspection(display)) = self.preview.content.take()
                {
                    let mut state = std::mem::take(&mut self.preview.inspection);
                    state.highlight_target(&display.data, &target);
                    let diagrams = crate::members::drawn_look(&display);
                    self.preview.container_asked = Some(crate::members::Parked {
                        display,
                        state,
                        depth: self.preview.nested.len(),
                        focus: cx.focus_handle(),
                        aside: false,
                        diagrams,
                    });
                    self.preview
                        .member_focus
                        .get_or_insert_with(|| cx.focus_handle());
                }
                // A playlist's rows, as shown, are what Previous and Next walk.
                if kind == Some(InspectionKind::Table)
                    && let Some(PreviewContent::Inspection(display)) = &self.preview.content
                {
                    let targets: Vec<String> = self
                        .preview
                        .inspection
                        .visible
                        .iter()
                        .filter_map(|row| display.data.rows.get(*row)?.target.clone())
                        .collect();
                    self.preview.queue = targets
                        .iter()
                        .position(|target| Some(target) == self.preview.descend.as_ref())
                        .map(|index| crate::preview::Queue {
                            depth: self.preview.nested.len(),
                            targets,
                            index,
                        });
                }
            }
            // The player stepping through a playlist: back up to it, down
            // into another of its tracks.
            "member" => {
                let depth = args["depth"].as_u64().unwrap_or(0) as usize;
                let queue = self.preview.queue.take();
                self.preview_ascend(depth, window, cx);
                self.preview.queue = queue;
                self.preview.descend = args["target"].as_str().map(str::to_owned);
            }
            // Another file of the container whose view is kept above the
            // member shown: previewed in its place.
            "sibling" => {
                let Some(target) = args["target"].as_str() else {
                    return;
                };
                // The member shown already (a click on its own row): not
                // written out and opened again, its place in it kept;
                // unless asked `again` (its colors changed).
                if args["again"].as_bool() != Some(true)
                    && self.preview.descend.is_none()
                    && self
                        .preview
                        .nested
                        .last()
                        .is_some_and(|shown| shown.target() == target)
                {
                    return;
                }
                let Some(mut parked) = self.preview.take_parked() else {
                    return;
                };
                parked.state.highlight_target(&parked.display.data, target);
                self.preview_ascend(parked.depth, window, cx);
                self.preview.container_asked = Some(parked);
                self.preview.descend = Some(target.to_owned());
            }
            // A member that never arrived (too large to extract, refused):
            // the container it was asked from again.
            "back"
                if self.preview.descend.is_some()
                    && self.preview.inspection.request.target.is_none() =>
            {
                let depth = self.preview.nested.len();
                self.preview_ascend(depth, window, cx);
            }
            "back"
                if !self.preview.nested.is_empty()
                    && self.preview.inspection.request.target.is_none() =>
            {
                let depth = self.preview.nested.len() - 1;
                self.leave_stand_in(depth);
                self.preview_ascend(depth, window, cx);
            }
            "ascend" => {
                let depth = args["depth"].as_u64().unwrap_or(0) as usize;
                self.leave_stand_in(depth);
                self.preview_ascend(depth, window, cx);
            }
            _ => {}
        }
        let nested = (action == "target" && container)
            || action == "picture"
            || action == "sibling"
            || action == "ascend"
            || action == "member"
            || (action == "back" && self.preview.inspection.request.target.is_none());
        if nested {
            // Another file is shown, or the container again: how the last
            // one was looked at (a provider, a page, a search) was its own,
            // and so were the tools its sections offered.
            self.preview.inspection.request = InspectRequest::default();
            self.preview.inspection.offered.renew();
            // A track stepped to by the player says so after this.
            self.preview.autoplay = None;
        }
        // Bytes only of a file that is read (the palette offers them for
        // whatever is shown).
        let hex = self
            .app
            .previews
            .bytes_view()
            .filter(|_| self.preview.shows_bytes());
        let state = &mut self.preview.inspection;
        let previous_query = state.request.query.take();
        // Whether Source changed for the file's type (`SourceTypes`).
        let mut remembered = false;
        match action {
            _ if nested => {}
            "hex" => {
                let Some(hex) = hex else {
                    return;
                };
                state.request = InspectRequest {
                    provider: Some(hex.into()),
                    ..InspectRequest::default()
                };
            }
            "auto" => state.request = InspectRequest::default(),
            "source" => {
                // What its button says it does (`on`, from what is shown),
                // so a second click before the first is answered asks the
                // same; without it (a key, the palette), the other way.
                state.request.source = args["on"].as_bool().unwrap_or(!state.request.source);
                state.request.offset = 0;
                // And so for every file of its type from now on: an
                // inspection's, or a picture's written as text.
                let typed = match &self.preview.content {
                    Some(PreviewContent::Inspection(display)) => display.typed.as_ref(),
                    Some(PreviewContent::Image { .. }) => self.preview.picture_source.as_ref(),
                    _ => None,
                };
                if let Some(typed) = typed {
                    self.preview.source_types.set(typed, state.request.source);
                    remembered = true;
                }
            }
            "turn" => {
                // The other way from what is shown, and so for every file of
                // its type from now on (`TurnedTypes`).
                let (turned, typed) = match &self.preview.content {
                    Some(PreviewContent::Inspection(display)) => (
                        display.data.kind != InspectionKind::Model,
                        display.typed.as_ref(),
                    ),
                    _ => return,
                };
                state.request.turned = Some(turned);
                // Asked for this file: past the size a model is turned at
                // unasked, which is never remembered.
                state.request.whole = turned;
                if let Some(typed) = typed {
                    self.preview.turned_types.set(typed, turned);
                    remembered = true;
                }
            }
            // All of this file, past the bounds that keep a preview quick:
            // for this file only, never remembered. The lit button asks
            // for the quick preview again (`on`: false).
            "whole" => state.request.whole = args["on"].as_bool().unwrap_or(true),
            "page" => {
                state.request.offset = args["offset"].as_u64().unwrap_or(0);
                state.request.target = None;
            }
            "target" | "link" => {
                state.request.target = args["target"].as_str().map(str::to_owned);
                state.request.offset = 0;
            }
            "back" => {
                state.request.target = None;
                state.request.offset = 0;
            }
            "find" => {
                let query = args["value"].as_str().map(str::to_owned);
                // Searching providers report where they landed as `position`,
                // which `arrived` stored as the offset: hex the exact match
                // byte, a book its chapter. Resume one past it for the next
                // match of the same query; a book got here because the shown
                // chapter has no further match, so always move on.
                let resume = match kind {
                    Some(InspectionKind::Book) => true,
                    Some(kind) if State::hex_file(kind) => {
                        query.is_some() && query == previous_query
                    }
                    _ => false,
                };
                if resume {
                    state.request.offset = state.request.offset.saturating_add(1);
                }
                state.request.query = query;
            }
            "jump" => {
                let value = args["value"].as_str().unwrap_or("");
                let parsed = if let Some(hex) = value.strip_prefix("0x") {
                    u64::from_str_radix(hex, 16)
                } else {
                    value.parse()
                };
                if let Ok(n) = parsed {
                    state.request.offset = n;
                } else {
                    self.set_status(crate::bytes_view::offset_refused(), true, cx);
                    return;
                }
            }
            _ => return,
        }
        if remembered {
            self.remember_session();
        }
        self.cancel_pending_preview();
        self.preview.media = crate::media::MediaState::default();
        self.let_reader_go(window, cx);
        self.preview.phase = PreviewPhase::Queued;
        self.preview.menu = None;
        cx.notify();
    }
}
impl Shell {
    /// `ui.inspect`'s `way`: another way of looking at the entry (its
    /// history, `provider`), on or off (`on`; the other way from what is
    /// shown without it). For a folder, for every folder it looks at, kept
    /// (`folder_way`): the folder is asked again, its README or count
    /// where it is off. For a file, for that file alone, from the file
    /// itself: a member gone into goes.
    fn inspect_way(
        &mut self,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = args["provider"].as_str() else {
            return;
        };
        if self.preview.info.is_dir {
            let on = args["on"]
                .as_bool()
                .unwrap_or(self.preview.folder_way.as_deref() != Some(id));
            self.preview.folder_way = on.then(|| id.to_owned());
            self.remember_session();
            self.cancel_preview(window, cx);
            cx.notify();
            return;
        }
        let shown = self
            .preview
            .parked()
            .map(|parked| &parked.display)
            .or(match &self.preview.content {
                Some(PreviewContent::Inspection(display)) => Some(display),
                _ => None,
            })
            .and_then(|display| display.origin.as_ref())
            .is_some_and(|origin| origin.1.provider.as_deref() == Some(id));
        let on = args["on"].as_bool().unwrap_or(!shown);
        self.preview_ascend(0, window, cx);
        self.preview.inspection.request = InspectRequest {
            provider: on.then(|| id.to_owned()),
            ..InspectRequest::default()
        };
        self.preview.inspection.offered.renew();
        self.preview.autoplay = None;
        self.cancel_pending_preview();
        self.preview.media = crate::media::MediaState::default();
        self.let_reader_go(window, cx);
        self.preview.phase = PreviewPhase::Queued;
        self.preview.menu = None;
        cx.notify();
    }

    /// Scrolling on past the end of a section goes to the next one, and back
    /// past its start to the one before. The wheel must first come to rest on
    /// the edge and then be pushed again: arriving at the end of a chapter
    /// does not leave it. A trackpad has to mean it (`WheelTurn`).
    pub fn inspect_wheel(
        &mut self,
        event: &gpui::ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Read a screen at a time, the pager turned the page already, and
        // what it left (Shift, sideways) is not the section's.
        if self.preview.inspection.paged() {
            return;
        }
        // A note stays under its reference: the text moving away closes it.
        if self.preview.inspection.notes.open.is_some() {
            self.preview.inspection.notes.close(window, cx);
            cx.notify();
        }
        let Some(PreviewContent::Inspection(display)) = &self.preview.content else {
            return;
        };
        let (previous, next) = (display.data.previous, display.data.next);
        let delta = f32::from(event.delta.pixel_delta(window.line_height()).y);
        if delta == 0. || crate::keymap::secondary(&event.modifiers) {
            return;
        }
        let pending = self.preview.phase != PreviewPhase::Idle;
        let state = &mut self.preview.inspection;
        let bottom = state.list.max_offset_for_scrollbar().y;
        let offset = -state.list.scroll_px_offset_for_scrollbar().y;
        let toward: i8 = if delta < 0. { 1 } else { -1 };
        let here = if toward == 1 {
            offset >= bottom - px(0.5)
        } else {
            offset <= px(0.5)
        };
        let target = if toward == 1 { next } else { previous };
        let (at_edge, pushing) = edge_step(state.at_edge, toward, here && target.is_some());
        if at_edge != state.at_edge {
            state.turn = crate::reader_scroll::WheelTurn::default();
        }
        state.at_edge = at_edge;
        if !pushing {
            return;
        }
        let wheeled = crate::reader_scroll::Wheeled::vertical(event);
        if state.turn.turn(wheeled, pending) != 0
            && let Some(offset) = target
        {
            state.at_edge = 0;
            state.land_at_end = toward == -1;
            // On the view under the wheel, which gives no side the
            // keyboard: as a command, a member's turn went to the
            // container's view kept above it, which closed the member.
            self.inspect_here(
                &serde_json::json!({"action":"page","offset":offset}),
                window,
                cx,
            );
        }
    }

    /// Turn the page of what is read a screen at a time, on (`toward` 1)
    /// or back; past the section's last or first page, to the section
    /// after or before, on its first page or its last. Nothing while a
    /// section is on its way.
    pub(crate) fn inspect_turn(
        &mut self,
        toward: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::inspector_pages::Turn;
        let state = &mut self.preview.inspection;
        // A note stays under its reference: the text moving away closes it.
        if state.notes.open.is_some() {
            state.notes.close(window, cx);
        }
        let turned = {
            let mut pages = state.pages.borrow_mut();
            if toward > 0 {
                pages.forward(&state.list)
            } else {
                pages.back(&state.list)
            }
        };
        match turned {
            Turn::Page => cx.notify(),
            Turn::Wait => {}
            Turn::Section => {
                let Some(PreviewContent::Inspection(display)) = &self.preview.content else {
                    return;
                };
                let target = if toward > 0 {
                    display.data.next
                } else {
                    display.data.previous
                };
                if let Some(offset) = target
                    && self.preview.phase == PreviewPhase::Idle
                {
                    self.preview.inspection.land_at_end = toward < 0;
                    // On the view whose pages turned, the wheel's as the
                    // keys' (`inspect_wheel`).
                    self.inspect_here(
                        &serde_json::json!({"action":"page","offset":offset}),
                        window,
                        cx,
                    );
                }
            }
        }
    }

    /// The wheel over what is read a screen at a time
    /// (`inspector_pages::overlay`): a notch turns a page, and so does a
    /// trackpad's swipe.
    pub(crate) fn inspect_flip(
        &mut self,
        wheeled: crate::reader_scroll::Wheeled,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pending = self.preview.phase != PreviewPhase::Idle;
        let turn = self.preview.inspection.pages.borrow_mut().flip.turn(
            wheeled,
            pending,
            std::time::Instant::now(),
        );
        if turn != 0 {
            self.inspect_turn(turn, window, cx);
        }
    }

    /// `ui.inspect`'s `scroll` on what is not a text (`text_view::scroll`
    /// has that): `to` a step up or down (a row of bytes), a screen less a
    /// step, either end, or a step sideways where a table or bytes are
    /// wider than the panel.
    fn inspect_scroll(
        &mut self,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = &mut self.preview.inspection;
        // A note stays under its reference: the text moving away closes it.
        if state.notes.open.is_some() {
            state.notes.close(window, cx);
        }
        let to = args["to"].as_str().unwrap_or("");
        // Read a screen at a time, the page turns: a screen is a page.
        if state.paged() && state.bytes.is_none() && !matches!(to, "left" | "right") {
            match to {
                "up" | "page_up" => self.inspect_turn(-1, window, cx),
                "down" | "page_down" => self.inspect_turn(1, window, cx),
                "start" => {
                    let state = &self.preview.inspection;
                    state.pages.borrow_mut().first_page(&state.list);
                    cx.notify();
                }
                "end" => {
                    let state = &self.preview.inspection;
                    state.pages.borrow_mut().last_page(&state.list);
                    cx.notify();
                }
                _ => {}
            }
            return;
        }
        match (to, state.bytes.as_ref()) {
            ("left", _) => {
                crate::preview::arrow(&state.sideways, -1, 0);
            }
            ("right", _) => {
                crate::preview::arrow(&state.sideways, 1, 0);
            }
            (_, Some(view)) => crate::text_view::scroll(&view.scroll, args),
            (_, None) => {
                let list = &state.list;
                let view = f32::from(list.viewport_bounds().size.height);
                let step = crate::preview::arrow_step(view);
                let screen = (view - step).max(step);
                let by = match to {
                    "up" => -step,
                    "down" => step,
                    "page_up" => -screen,
                    "page_down" => screen,
                    "start" | "end" => {
                        // Past the last item, the layout settles on the end.
                        let item_ix = if to == "end" { list.item_count() } else { 0 };
                        list.scroll_to(gpui::ListOffset {
                            item_ix,
                            offset_in_item: px(0.),
                        });
                        return cx.notify();
                    }
                    _ => return,
                };
                list.scroll_by(px(by));
            }
        }
        cx.notify();
    }

    /// The chapter field, open on the chapter shown.
    fn inspect_section_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(PreviewContent::Inspection(display)) = &self.preview.content else {
            return;
        };
        if display.data.sections == 0 {
            return;
        }
        let current = if counts_printed(self, &display.data) {
            self.preview
                .inspection
                .printed_page(&display.data)
                .map(|index| display.data.printed_pages[index].label.clone())
                .unwrap_or_default()
        } else {
            (display.data.position + 1).to_string()
        };
        let field = crate::preview_bar::Field::new(
            &crate::preview_bar::label::page_field(),
            "ui.inspect section_submit",
            "ui.inspect section_cancel",
            window,
            cx,
        );
        field.input.update(cx, |input, cx| {
            input.set_text(current, cx);
            input.select_all_now(cx);
            input.focus(window, cx);
        });
        self.preview.inspection.section_input = Some(field);
        cx.notify();
    }

    /// What a find came to instead of a match, or why it did not look:
    /// said in its field, where it was asked (`Field::say`). A find asked
    /// with no field open (a script's `ui.inspect`) is answered by a toast.
    pub(crate) fn find_said(
        &mut self,
        text: impl Into<skwir_core::words::Words>,
        error: bool,
        cx: &mut Context<Self>,
    ) {
        let text = text.into();
        match &self.preview.inspection.find {
            Some(find) => {
                find.say(text, error);
                cx.notify();
            }
            None => self.set_status(text, error, cx),
        }
    }

    fn inspect_find_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Ctrl+F and F3 open no field the bar does not draw: focused
        // undrawn, it would hand the keyboard to the pane.
        if let Some(PreviewContent::Inspection(display)) = &self.preview.content
            && !finds(display.data.kind)
        {
            return;
        }
        if self.preview.inspection.find.is_none() {
            let hex = matches!(
                &self.preview.content,
                Some(PreviewContent::Inspection(display)) if display.data.kind == InspectionKind::Hex
            );
            let placeholder = if hex {
                words!(
                    inspector_find_hex = "Text, or hex: 00 ff 7a",
                    note = "The placeholder of the find field of a file's bytes: words, or bytes written in hexadecimal."
                )
            } else {
                words!(
                    inspector_find = "Find…",
                    note = "The placeholder of a preview's find field."
                )
            };
            self.preview.inspection.find = Some(crate::preview_bar::Field::new(
                &placeholder,
                "ui.preview_match",
                "ui.preview_find_close",
                window,
                cx,
            ));
        }
        if let Some(find) = &self.preview.inspection.find {
            find.input.update(cx, |i, cx| i.focus(window, cx));
        }
        self.preview.menu = None;
        cx.notify();
    }
}

/// One wheel event at a section's edge. `resting` is the edge the wheel had
/// come to rest on (-1 top, 1 bottom, 0 neither), `toward` the way it is going
/// now, `here` whether it is on that edge with a section beyond. Returns the
/// edge it rests on afterwards, and whether this event pushes against it:
/// arriving at the end of a chapter does not leave it, pushing on does.
fn edge_step(resting: i8, toward: i8, here: bool) -> (i8, bool) {
    match (here, resting == toward) {
        (false, _) => (0, false),
        (true, false) => (toward, false),
        (true, true) => (toward, true),
    }
}

fn button(id: &'static str, icon: &'static str, title: &Words, action: &str) -> Button {
    Button::new(id, icon, title.clone(), "ui.inspect").args(serde_json::json!({"action":action}))
}

/// What the hex view's jump is called: its button and its prompt.
fn jump_to_offset() -> Words {
    words!(
        inspector_jump = "Jump to byte offset",
        note = "A button of a file's bytes shown in hexadecimal, and the title of what it opens: go to the byte at a number typed."
    )
}
pub fn toolbar(shell: &Shell, theme: &Theme, cx: &mut Context<Shell>) -> AnyElement {
    match view(shell, false) {
        Some(view) => bar(shell, view, theme, cx),
        None => div().into_any_element(),
    }
}

/// The view of the container kept above a member (`members.rs`), whole:
/// its bar, what it says about itself, its rows, its contents drawer. The
/// panel draws its own in `preview::body` and `preview::content`.
pub fn parked(
    shell: &Shell,
    theme: &Theme,
    grounds: crate::theme::Grounds,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let Some(view) = view(shell, true) else {
        return div().into_any_element();
    };
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_none()
                .bg(grounds.chrome)
                .child(bar(shell, view, theme, cx)),
        )
        // What is read is on paper, as the panel's own is
        // (`preview::content_area`): its notice and its contents on it.
        .child({
            let paper = paper(view.display, theme);
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .bg(grounds.paper(paper))
                .children(
                    notice(view.display)
                        .map(|text| crate::preview::notice_strip(text, theme, paper)),
                )
                .child(crate::outline::around(
                    content(shell, view, theme, cx),
                    outline_drawer(shell, view, theme, cx),
                    paper,
                    shell,
                    theme,
                ))
        })
        .into_any_element()
}

/// The bar of an inspection, the panel's or the container's kept above a
/// member: the same tools, each acting on its own view (the side that has
/// the keyboard, which a press on a button gives it). The container's has
/// no ×, which is the member's, and its More holds what is about the entry.
fn bar(shell: &Shell, view: View<'_>, theme: &Theme, cx: &mut Context<Shell>) -> AnyElement {
    use crate::preview_bar::{Bar, Hex, Item, Looks, Slot, Whole, label};
    let (display, state, parked) = (view.display, view.state, view.parked);
    let data = &display.data;
    let request = &state.request;
    let mut bar = Bar::new(if parked {
        "container-tools"
    } else {
        "inspect-tools"
    });

    if !parked {
        crate::preview_bar::close_tool(&mut bar, shell, theme);
    }
    // Numbered sections (a book's chapters) are gone through as a
    // document's pages are: previous, the number as a field, next.
    let numbered = data.sections > 0;
    // Counted by printed pages, the same tools turn and show those.
    let printed = counts_printed(shell, data);
    let page = printed.then(|| state.printed_page(data)).flatten();
    let (previous, next, titles) = if printed {
        let step = |back| {
            state
                .printed_step(data, back)
                .map(|index| serde_json::json!({"action":"printed","index":index}))
        };
        (
            step(true),
            step(false),
            (
                words!(
                    inspector_previous_page = "Previous page · [",
                    note = "Pointing at a book's previous button, counted by printed pages. [ is the key that does it too."
                ),
                words!(
                    inspector_next_page = "Next page · ]",
                    note = "Pointing at a book's next button, counted by printed pages. ] is the key that does it too."
                ),
                label::go_to_page(),
            ),
        )
    } else if state.bytes.is_some() {
        // Bytes shown whole have no page to turn.
        (
            None,
            None,
            (Words::default(), Words::default(), Words::default()),
        )
    } else {
        let offset = |offset: Option<u64>| {
            offset.map(|offset| serde_json::json!({"action":"page","offset":offset}))
        };
        (
            offset(data.previous),
            offset(data.next),
            (
                words!(
                    inspector_previous_section = "Previous section · [",
                    note = "Pointing at a preview's previous button: the chapter, sheet or page of rows before. [ is the key that does it too."
                ),
                words!(
                    inspector_next_section = "Next section · ]",
                    note = "Pointing at a preview's next button: the chapter, sheet or page of rows after. ] is the key that does it too."
                ),
                words!(
                    inspector_go_to_chapter = "Go to chapter",
                    note = "Pointing at the chapter number between a book's previous and next buttons: a click lets one be typed."
                ),
            ),
        )
    };
    // What a row of More calls each, without the key its tooltip says.
    let names = if printed {
        (
            words!(
                inspector_previous_page_name = "Previous page",
                note =
                    "A book's previous button, as a menu's row names it: counted by printed pages."
            ),
            words!(
                inspector_next_page_name = "Next page",
                note = "A book's next button, as a menu's row names it: counted by printed pages."
            ),
        )
    } else {
        (
            words!(
                inspector_previous_section_name = "Previous section",
                note = "A preview's previous button, as a menu's row names it: the chapter, sheet or page of rows before."
            ),
            words!(
                inspector_next_section_name = "Next section",
                note = "A preview's next button, as a menu's row names it: the chapter, sheet or page of rows after."
            ),
        )
    };
    let step = |id, icon, title: &Words, name: &Words, args: Option<serde_json::Value>| {
        let enabled = args.is_some();
        Button::new(id, icon, title.clone(), "ui.inspect")
            .args(args.unwrap_or_else(|| serde_json::json!({})))
            .enabled(enabled)
            .named(name.clone())
    };
    // A file of more than one section (sheets, pages of rows, parts) has
    // both arrows on every one of them, the one with nowhere to go
    // disabled, as a document's are: every section but a lone one has a
    // neighbour.
    let paged = numbered || previous.is_some() || next.is_some();
    if paged {
        bar.push(Item::button(
            Slot::Navigate,
            2,
            step("inspect-prev", "left", &titles.0, &names.0, previous),
        ));
    }
    if numbered {
        // A page's name as the book prints it is as written; a number is
        // written as the reader's language writes numbers.
        let (value, total) = if printed {
            (
                Words::as_written(page.map_or_else(
                    || "–".to_owned(),
                    |page| data.printed_pages[page].label.clone(),
                )),
                skwir_core::words::Arg::from(
                    data.printed_pages[data.printed_pages.len() - 1]
                        .label
                        .clone(),
                ),
            )
        } else {
            (
                crate::preview_bar::number(data.position + 1),
                skwir_core::words::Arg::from(data.sections),
            )
        };
        // A book that lists its printed pages can be counted either way.
        let unit = (!data.printed_pages.is_empty()).then(|| {
            (
                Button::new("inspect-unit", "", label::count_by(), "ui.preview_menu")
                    .args(serde_json::json!({"kind":"unit"})),
                "unit",
            )
        });
        if unit.is_some() {
            bar.popups
                .push((
                    "unit",
                    crate::preview_bar::unit_popup(words!(
                        inspector_unit_chapters = "Chapters",
                        note = "A choice of how a book's place is counted: by its chapters, not by the numbers printed on its pages."
                    )),
                ));
        }
        crate::preview_bar::number_tool(
            &mut bar,
            ("inspect-section", titles.2.clone()),
            ("ui.preview_goto", serde_json::json!({})),
            (value, total),
            |shell| shell.preview.inspection.section_input.as_ref(),
            unit,
            theme,
        );
    }
    if paged {
        bar.push(Item::button(
            Slot::Navigate,
            2,
            step("inspect-next", "right", &titles.1, &names.1, next),
        ));
    }
    // A picture shown as text (its source, its bytes) is still one of the
    // pane's pictures: the whole screen's walk and slideshow go on.
    if shell.walks_pictures() {
        crate::preview_toolbar::picture_tools(&mut bar, shell);
    }

    // What a section of the file offered stays for its others, disabled
    // where one has nothing for it (`Offered`).
    let offered = state.offered;
    if offered.contents {
        let contents = view.display.contents.is_some() || state.symbols().is_some();
        bar.push(Item::button(
            Slot::Lead,
            1,
            Button::new(
                "inspect-outline",
                "contents",
                label::contents(),
                "ui.preview_contents",
            )
            .active(state.outline && contents)
            .enabled(contents),
        ));
    }

    if data.kind == InspectionKind::Map {
        crate::map_preview::tools(&mut bar, shell);
    }
    if data.kind == InspectionKind::Model {
        crate::model_preview::tools(&mut bar, shell);
    }
    if data.kind == InspectionKind::Hex {
        bar.push(Item::button(
            Slot::View,
            1,
            button("inspect-offset", "move", &jump_to_offset(), "offset"),
        ));
    }
    // Folding is offered where there is something to fold: a code view's
    // grammar may find folds once it is parsed.
    let grammar_folds = data.kind == InspectionKind::Code && state.colors.folds().is_some();
    if offered.folds || grammar_folds {
        let folding = folds(data) || grammar_folds;
        bar.push(Item::button(
            Slot::View,
            0,
            button(
                "inspect-expand-all",
                "unfold",
                &words!(
                    inspector_expand_all = "Expand all",
                    note =
                        "A preview's button: open every part folded (a code view's, a document's)."
                ),
                "expand_all",
            )
            .enabled(folding),
        ));
        bar.push(Item::button(
            Slot::View,
            0,
            button(
                "inspect-collapse-all",
                "fold",
                &words!(
                    inspector_collapse_all = "Collapse all",
                    note = "A preview's button: fold every part that folds."
                ),
                "collapse_all",
            )
            .enabled(folding),
        ));
    }
    // Text size, as a document's zoom: smaller, the size as a picker,
    // larger; the same keeps, so both rows give way alike. Whatever holds
    // text is sized: blocks, a table's rows, bytes (ADR-117).
    let sized =
        !data.blocks.is_empty() || matches!(data.kind, InspectionKind::Table | InspectionKind::Hex);
    if offered.sized {
        bar.push(Item::button(
            Slot::View,
            1,
            button(
                "inspect-smaller",
                "minus",
                &label::smaller_text(),
                "smaller",
            )
            .enabled(sized),
        ));
        bar.push(
            Item::button(
                Slot::View,
                2,
                Button::new(
                    "inspect-text-size",
                    "chevron",
                    text_size(),
                    "ui.preview_menu",
                )
                .args(serde_json::json!({"kind":"text"}))
                .label(crate::sizes::step_words(state.percent(data, &theme.sizes)))
                .enabled(sized),
            )
            .opens("text"),
        );
        bar.push(Item::button(
            Slot::View,
            1,
            button("inspect-larger", "plus", &label::larger_text(), "larger").enabled(sized),
        ));
        bar.popups.push((
            "text",
            std::rc::Rc::new(move |shell, theme, cx| text_size_panel(shell, parked, theme, cx)),
        ));
    }
    // What is read in a column may take the whole panel instead: the
    // Reading width preference, from where it shows. It stands where a
    // document's Fit width does, after the size, and goes to More first.
    if offered.sized && matches!(data.kind, InspectionKind::Markdown | InspectionKind::Book) {
        bar.push(Item::button(
            Slot::View,
            0,
            Button::new(
                "inspect-full-width",
                "width",
                words!(
                    inspector_full_width = "Full width",
                    note = "A preview's button: lines of text as wide as the panel, not the reading width chosen in Settings."
                ),
                "ui.full_width",
            )
                .active(shell.reading_measure.is_none())
                .enabled(sized),
        ));
    }
    // What is read scrolls as one column or turns a screen at a time, as a
    // document's Continuous does: a choice of its own for text
    // (`reading.text_continuous`), lit while it scrolls.
    if offered.sized && reads(data.kind) {
        bar.push(Item::button(
            Slot::View,
            1,
            Button::new(
                "inspect-continuous",
                "continuous",
                label::continuous(),
                "ui.text_continuous",
            )
            .active(shell.prefs.text_continuous)
            .enabled(sized),
        ));
    }
    // How the file is shown, at the bar's end (`look_tools`). Source, lit
    // while the file's own text is shown, never named after the state it
    // is in; what is shown says itself after the tools, rendered or not (a
    // format's name, a page's lines). A model turned in 3D, or shown by its
    // picture. What was cut short to stay quick: all of it, asked, and lit
    // while so, also where the way of looking changed since (the source);
    // 3D reads the whole model as it turns, which is no Full preview. The
    // bytes chosen (the one way of looking asked by provider): View as hex
    // lit, the way back; unchosen, rare enough to live in More, in every
    // preview that has it. Each is lit by what is shown, the request this
    // inspection answered (`Display::origin`), never by one on its way: a
    // bar of what is shown with a light of what is coming would change
    // twice (the bytes' bar without its button, as if shown unasked).
    let shown = display.origin.as_deref().map_or(request, |(_, view)| view);
    let whole = shown.whole && data.kind != InspectionKind::Model;
    crate::preview_bar::look_tools(
        &mut bar,
        Looks {
            source: data.source_available.then_some(shown.source),
            turn: (data.mesh_available && shell.draws_meshes)
                .then_some(data.kind == InspectionKind::Model),
            whole: (offered.whole || whole).then_some(Whole {
                on: whole,
                enabled: whole || data.whole_available,
            }),
            ways: crate::preview_bar::ways(shell, parked, shown.provider.as_deref()),
            hex: if shown.provider.is_some()
                && shown.provider.as_deref() == shell.app.previews.bytes_view()
            {
                Some(Hex::Shown)
            } else {
                (data.kind != InspectionKind::Hex && crate::preview_toolbar::hex_available(shell))
                    .then_some(Hex::Row)
            },
        },
    );
    // A text read where it is shown says its lines as they are counted.
    let counted = state.text.as_ref().map(|text| {
        let (lines, done) = text.lines();
        if done {
            words!(
                inspector_lines = "{ $count ->
                    [one] { $count } line
                   *[other] { $count } lines
                }",
                count = lines,
                note = "In a text preview's bar: how many lines the file has."
            )
        } else {
            words!(
                inspector_lines_so_far = "{ $count ->
                    [one] { $count } line
                   *[other] { $count } lines
                }…",
                count = lines,
                note = "In a text preview's bar while a large file's lines are counted: how many so far."
            )
        }
        .say()
    });
    let title = data.title.say();
    let caption = counted.as_deref().unwrap_or(title.as_str());
    if state.text.is_some() {
        let wrap = words!(
            inspector_wrap_lines = "Wrap lines",
            note = "A text preview's menu row: break the lines too long for the panel."
        );
        bar.push(Item::menu_only(
            Button::new("inspect-wrap", "width", wrap.clone(), "ui.wrap_lines")
                .label(wrap)
                .active(shell.prefs.wrap_lines),
        ));
    }
    // Numbered sections say where they are in their field. What the others
    // say changes with them (a sheet's name, lines as they are counted), so
    // it takes the room the tools leave, cut short, and never decides which
    // of them fit: its natural width is its least.
    if !caption.is_empty() && !numbered {
        let (caption, muted) = (caption.to_owned(), theme.text_muted);
        bar.push(
            Item::widget(Slot::View, 0, move |_, _| {
                crate::preview_bar::spare()
                    .text_small()
                    .truncate()
                    .text_color(muted)
                    .child(caption.clone())
                    .into_any_element()
            })
            .fills(),
        );
    }

    if finds(data.kind) {
        bar.push(
            Item::button(
                Slot::Tools,
                2,
                Button::new("inspect-search", "search", label::find(), "ui.preview_find")
                    .active(state.finding()),
            )
            .opens("find"),
        );
        bar.popups.push((
            "find",
            std::rc::Rc::new(move |shell, theme, cx| find_panel(shell, parked, theme, cx)),
        ));
    }
    // The member under a container's view goes to the whole screen, not
    // the view above it.
    if !parked {
        crate::preview_bar::fullscreen_tool(&mut bar, shell, theme);
    }
    crate::preview_bar::render(
        &bar,
        crate::preview::active_popup(shell, parked),
        shell,
        theme,
        cx,
    )
}
/// What a preview's text size is called: its button and its choices.
fn text_size() -> Words {
    words!(
        inspector_text_size = "Text size",
        note = "Pointing at a preview's text size button and at each size it offers (100%)."
    )
}

/// The text size picker, as a document's zoom picker is: the size its
/// part's setting says, then the sizes to choose from, as percentages of
/// its part's 100 % as the setting writes them (ADR-117).
fn text_size_panel(
    shell: &Shell,
    parked: bool,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> Option<AnyElement> {
    let popup = shell.preview.menu.as_ref()?;
    let view = view(shell, parked)?;
    let percent = view.state.percent(&view.display.data, &theme.sizes);
    let mut presets = div().flex().flex_wrap().gap_1();
    for (id, step) in [
        ("text80", 80),
        ("text100", 100),
        ("text125", 125),
        ("text150", 150),
        ("text200", 200),
    ] {
        presets = presets.child(
            Button::new(id, "", text_size(), "ui.inspect")
                .label(crate::sizes::step_words(step))
                .args(serde_json::json!({"action":"text_size","percent":step}))
                .active(percent == step)
                .render(shell, cx),
        );
    }
    let default_size = words!(
        inspector_text_size_default = "As in Settings",
        note = "A choice of a preview's text size: the size Settings gives this kind of text."
    );
    let default = Button::new("text-default", "revert", default_size.clone(), "ui.inspect")
        .label(default_size)
        .args(serde_json::json!({"action":"reset"}))
        .active(view.state.percent.is_none())
        .menu()
        .render(shell, cx);
    Some(
        crate::toolbar::menu_panel(popup, "ui.preview_menu", theme, cx)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(default)
                    .child(presets),
            )
            .into_any_element(),
    )
}

/// The find field: the same popup, keys and place as the document reader's.
/// A structured preview searches as it goes, so there is no count: Enter and
/// F3 move to the next match and wrap.
pub fn find_panel(
    shell: &Shell,
    parked: bool,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> Option<AnyElement> {
    use crate::preview_bar::label;
    let find = view(shell, parked)?.state.find.as_ref()?;
    let matches = |id, icon, title, delta: i32| {
        Button::new(id, icon, title, "ui.preview_match").args(serde_json::json!({ "delta": delta }))
    };
    let buttons = vec![
        matches(
            "inspect-previous-match",
            "left",
            label::previous_match(),
            -1,
        ),
        matches("inspect-next-match", "right", label::next_match(), 1),
        Button::new(
            "inspect-close-find",
            "close",
            label::close_find(),
            "ui.preview_find_close",
        ),
    ];
    Some(crate::preview_bar::find_popup(
        find,
        crate::keymap::PREVIEW_FIND,
        words!(
            inspector_find_hint = "Enter for the next match",
            note = "Under a preview's find field, before anything is found."
        )
        .say(),
        buttons,
        shell,
        theme,
        cx,
    ))
}

/// The paper an inspection is read on, opaque: a code view's own (its
/// theme's background where it brings one, the other look's where code is
/// kept in it, `reading.code_appearance`), else `bg`. The view's area
/// paints it, once (`preview::content_area`, `parked`); what is laid on it
/// tints it.
pub(crate) fn paper(display: &Display, theme: &Theme) -> gpui::Hsla {
    if display.data.kind != InspectionKind::Code {
        return theme.bg;
    }
    match display.code_bg {
        Some(background) => crate::code_preview::color(background),
        None => theme.in_look(display.code_dark).bg,
    }
}

/// What the frame's notice strip says about this inspection: how it is shown
/// and what was left out, said where it is drawn.
pub fn notice(display: &Display) -> Option<String> {
    display.data.notice().map(|notice| notice.say())
}

/// Whether ASCII `text` holds `folded` (`text_rows::fold`) once folded
/// too, without folding it: ASCII folds to ASCII lowercase, so a query
/// that folds to anything else is never in it, and the rest is compared
/// a byte at a time, case ignored.
fn contains_folded(text: &str, folded: &str) -> bool {
    let (text, needle) = (text.as_bytes(), folded.as_bytes());
    let Some((&first, rest)) = needle.split_first() else {
        return true;
    };
    if !folded.is_ascii() || needle.len() > text.len() {
        return false;
    }
    (0..=text.len() - needle.len()).any(|at| {
        text[at].to_ascii_lowercase() == first
            && text[at + 1..at + needle.len()].eq_ignore_ascii_case(rest)
    })
}

/// Whether what is shown has contents: headings, or a book's chapters.
fn has_contents(data: &Inspection) -> bool {
    data.blocks.iter().any(|block| block.heading > 0)
        || (data.kind == InspectionKind::Book && !data.rows.is_empty())
}

/// Whether files of `kind` are written in headed parts, which Contents
/// lists: a document's headings (Markdown, HTML, a notebook, a word
/// processor's), a book's chapters, a message's. Their bar has Contents
/// whatever one holds, disabled where it has none, as a PDF's is
/// (`reader::toolbar`): the tool is the kind's, never the file's.
fn headed(kind: InspectionKind) -> bool {
    matches!(
        kind,
        InspectionKind::Markdown
            | InspectionKind::Book
            | InspectionKind::Mail
            | InspectionKind::History
    )
}

/// Whether what is shown has something to fold: an archive's folders, a
/// code block's ranges.
fn folds(data: &Inspection) -> bool {
    data.kind == InspectionKind::Archive || !data.folds.is_empty()
}

/// What is shown in the shared contents, while they are open and there
/// are some (`Contents`): the entries worked out with the inspection, the
/// part shown found from the block at the top of the view.
pub fn outline_drawer(
    shell: &Shell,
    view: View<'_>,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> Option<AnyElement> {
    if !view.state.outline {
        return None;
    }
    // A document's own contents; else a code file's definitions.
    let (entries, current) = if let Some(contents) = view.display.contents.as_ref() {
        let top = view.state.top_index(&view.display.data);
        (Arc::clone(&contents.entries), contents.current(top))
    } else {
        let symbols = view.state.symbols()?;
        let current = view.state.top_line().and_then(|line| symbols.current(line));
        (Arc::clone(&symbols.entries), current)
    };
    Some(crate::outline::contents(
        entries,
        current,
        &view.state.contents,
        ("ui.preview_contents", serde_json::json!({})),
        shell,
        theme,
        cx,
    ))
}

/// The entry leading to the heading at `index` among the blocks shown.
fn heading_entry(data: &Inspection, index: usize, depth: usize) -> crate::outline::Entry {
    let heading = &data.blocks[index];
    crate::outline::Entry {
        depth,
        // As it is copied: a formula in it as its TeX, never the character
        // it is drawn over.
        title: heading.copied(0..heading.text.len()).into_owned().into(),
        command: Some((
            "ui.inspect",
            serde_json::json!({"action":"block","index":index}),
        )),
    }
}

/// The first block holding each anchor of what is shown: where a fragment
/// of a book's contents or a printed page's mark points, each looked up
/// here rather than by a walk through the blocks.
pub(crate) struct Anchors(HashMap<Box<str>, usize>);

impl Anchors {
    fn of(data: &Inspection) -> Anchors {
        let mut first: HashMap<Box<str>, usize> = HashMap::new();
        for (index, block) in data.blocks.iter().enumerate() {
            for name in &block.anchors {
                if !first.contains_key(name.as_str()) {
                    first.insert(name.as_str().into(), index);
                }
            }
        }
        Anchors(first)
    }

    fn get(&self, name: &str) -> Option<usize> {
        self.0.get(name).copied()
    }
}

/// What the contents list, worked out once for what is shown (on the
/// worker, `Display::new`), so a frame only finds the part shown, by binary
/// search however long the book or its chapter: a book's own contents,
/// with the headings of the section shown that they do not name under the
/// row they fall under (`book`); else the headings of what is shown.
pub(crate) struct Contents {
    pub(crate) entries: Arc<[crate::outline::Entry]>,
    /// One per row of a book's contents, one without an entry for the
    /// headings of what has no contents of its own.
    parts: Vec<Part>,
    /// Where a part is shown from: (block, part) by block, each the last,
    /// in the contents' order, of the rows opening the section at or above
    /// that block.
    opened: Vec<(usize, usize)>,
    /// The part shown above every row opening the section, or throughout
    /// when none opens it.
    first: Option<usize>,
}

/// A row of a book's contents: its entry, and the headings listed under it,
/// (block, entry) by block.
struct Part {
    entry: Option<usize>,
    headings: Vec<(usize, usize)>,
}

impl Contents {
    /// The contents of `data`; `None` when it has none.
    fn of(data: &Inspection, anchors: &Anchors) -> Option<Contents> {
        // A history's are its tags, found in the pass that lists them.
        if data.kind == InspectionKind::History {
            let tags = Contents::tags(data);
            return (!tags.entries.is_empty()).then_some(tags);
        }
        if !has_contents(data) {
            return None;
        }
        Some(match data.kind {
            InspectionKind::Book if !data.rows.is_empty() => Contents::book(data, anchors),
            _ => Contents::headings(data),
        })
    }

    /// A history's tags, newest first, each with the day of the commit it
    /// is at: the part shown is the tag at or above the commit at the top,
    /// the release it went into (`git describe --contains`), as a heading
    /// is above what it heads; nothing above the newest. One pass over the
    /// rows, on the worker: a row without names is skipped at once.
    fn tags(data: &Inspection) -> Contents {
        let mut entries = Vec::new();
        let mut headings = Vec::new();
        for (row, commit) in data.rows.iter().enumerate() {
            let names: Vec<&str> = crate::history_view::tagged(commit).collect();
            if names.is_empty() {
                continue;
            }
            let index = data.blocks.len() + row;
            let day = commit
                .cells
                .get(3)
                .map_or("", |date| date.get(..10).unwrap_or(date));
            headings.push((index, entries.len()));
            // Joined as the reader's language joins a list.
            let names: skwir_core::words::Arg = skwir_core::words::List::and(names).into();
            entries.push(crate::outline::Entry {
                depth: 0,
                title: if day.is_empty() {
                    words!(
                        inspector_history_names = "{ $names }",
                        names = names,
                        note = "An entry of a Git history's contents: the branches and tags of a commit, joined (main and v1.2), where its day is not known."
                    )
                } else {
                    words!(
                        inspector_history_heading = "{ $names } · { $day }",
                        names = names,
                        day = day,
                        note = "An entry of a Git history's contents: the branches and tags of a commit, joined (main and v1.2), then its day (2024-03-01)."
                    )
                }
                .say()
                .into(),
                command: Some((
                    "ui.inspect",
                    serde_json::json!({"action":"row","index":index}),
                )),
            });
        }
        Contents {
            entries: entries.into(),
            parts: vec![Part {
                entry: None,
                headings,
            }],
            opened: Vec::new(),
            first: Some(0),
        }
    }

    /// The headings of what is shown.
    fn headings(data: &Inspection) -> Contents {
        let headings: Vec<usize> = data
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| block.heading > 0)
            .map(|(index, _)| index)
            .collect();
        let depths = heading_depths(headings.iter().map(|&index| data.blocks[index].heading));
        let entries = headings
            .iter()
            .zip(depths)
            .map(|(&index, depth)| heading_entry(data, index, depth))
            .collect();
        Contents {
            entries,
            parts: vec![Part {
                entry: None,
                headings: headings
                    .into_iter()
                    .enumerate()
                    .map(|(entry, block)| (block, entry))
                    .collect(),
            }],
            opened: Vec::new(),
            first: Some(0),
        }
    }

    /// A book's contents. The headings of the section shown that its rows
    /// do not name are listed under the row they fall under (`shown`), a
    /// step in and indented among themselves. A row without a target (a
    /// part's heading) is only a label.
    fn book(data: &Inspection, anchors: &Anchors) -> Contents {
        let starts = section_starts(data, anchors);
        let named = named_headings(data, &starts);
        // The rows opening the section by the block they start at, each
        // with the last of them in the contents' order starting at or
        // above it: the row a block falls under. One whose fragment the
        // section does not hold is not placed.
        let mut opened: Vec<(usize, usize)> = starts
            .iter()
            .filter_map(|&(row, start)| Some((start?, row)))
            .collect();
        opened.sort_unstable();
        let mut last = 0;
        for (_, row) in &mut opened {
            last = last.max(*row);
            *row = last;
        }
        // Above them all, the first that opens it; for a section the
        // contents do not name (a cover, a chapter split in files), the
        // last of the rows before it.
        let first = match starts.first() {
            Some(&(row, _)) => Some(row),
            None => data
                .rows
                .iter()
                .filter_map(|row| row.section.filter(|&section| section < data.position))
                .max()
                .and_then(|before| {
                    data.rows
                        .iter()
                        .rposition(|row| row.section == Some(before))
                }),
        };
        let shown = |block: usize| {
            let above = opened.partition_point(|&(at, _)| at <= block);
            above.checked_sub(1).map(|i| opened[i].1).or(first)
        };
        let mut under: Vec<Vec<usize>> = vec![Vec::new(); data.rows.len()];
        for (index, block) in data.blocks.iter().enumerate() {
            if block.heading > 0
                && !named.contains(&index)
                && let Some(row) = shown(index)
            {
                under[row].push(index);
            }
        }
        let mut entries = Vec::with_capacity(data.rows.len());
        let mut parts = Vec::with_capacity(data.rows.len());
        for (chapter, headings) in data.rows.iter().zip(&under) {
            let entry = entries.len();
            entries.push(crate::outline::Entry {
                depth: chapter.depth,
                title: chapter.cells.join(" ").into(),
                command: chapter.target.as_ref().map(|target| {
                    (
                        "ui.inspect",
                        serde_json::json!({"action":"target","target":target}),
                    )
                }),
            });
            let depths = heading_depths(headings.iter().map(|&index| data.blocks[index].heading));
            let mut listed = Vec::with_capacity(headings.len());
            for (&index, depth) in headings.iter().zip(depths) {
                listed.push((index, entries.len()));
                entries.push(heading_entry(data, index, chapter.depth + 1 + depth));
            }
            parts.push(Part {
                entry: Some(entry),
                headings: listed,
            });
        }
        Contents {
            entries: entries.into(),
            parts,
            opened,
            first,
        }
    }

    /// The entry of the part at `top`, the block at the top of the view:
    /// of the row it falls under, the last of its headings at or above
    /// `top`, else the row; for headings alone, the last at or above it.
    pub(crate) fn current(&self, top: usize) -> Option<usize> {
        let above = self.opened.partition_point(|&(block, _)| block <= top);
        let row = above
            .checked_sub(1)
            .map(|i| self.opened[i].1)
            .or(self.first)?;
        let part = self.parts.get(row)?;
        let under = part.headings.partition_point(|&(block, _)| block <= top);
        under
            .checked_sub(1)
            .map(|i| part.headings[i].1)
            .or(part.entry)
    }
}

/// Each heading's depth in the contents, from its level (1 to 6): how many
/// of the headings before it it falls under, so a level skipped (2 after
/// 1, then 4) is one step in, not two, and headings that start at level 2
/// start at the margin.
fn heading_depths(levels: impl IntoIterator<Item = u8>) -> Vec<usize> {
    let mut above: Vec<u8> = Vec::new();
    levels
        .into_iter()
        .map(|level| {
            while above.last().is_some_and(|&over| over >= level) {
                above.pop();
            }
            above.push(level);
            above.len() - 1
        })
        .collect()
}

/// The rows of a book's contents that open the section shown, each with
/// the block it starts at: where its fragment points, else the section's
/// start (`None`: a fragment the section does not hold).
fn section_starts(data: &Inspection, anchors: &Anchors) -> Vec<(usize, Option<usize>)> {
    data.rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.section == Some(data.position))
        .map(|(index, row)| {
            let start = match row
                .target
                .as_deref()
                .and_then(|target| target.split_once('#'))
            {
                None => Some(0),
                Some((_, fragment)) => anchors.get(fragment),
            };
            (index, start)
        })
        .collect()
}

/// The headings of the section shown that the rows opening it name, not to
/// be listed again under them: for each row, the first heading from where
/// it starts to where the next one starts that stands where it points or
/// whose words hold the row's, or are held by them ("II. The Storm" for
/// "The Storm", "Chapter 2" for "Chapter 2: The Storm").
fn named_headings(data: &Inspection, starts: &[(usize, Option<usize>)]) -> HashSet<usize> {
    fn words(text: &str) -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    }
    fn holds(outer: &[String], inner: &[String]) -> bool {
        !inner.is_empty() && outer.windows(inner.len()).any(|run| run == inner)
    }
    // Where the rows start, in order: a row's part ends where the next
    // starting after it does.
    let mut begins: Vec<usize> = starts.iter().filter_map(|&(_, start)| start).collect();
    begins.sort_unstable();
    begins.dedup();
    let mut named = HashSet::new();
    for &(row, start) in starts {
        let Some(start) = start else { continue };
        let end = begins
            .get(begins.partition_point(|&begin| begin <= start))
            .copied()
            .unwrap_or(data.blocks.len());
        let title = words(&data.rows[row].cells.join(" "));
        let heading = (start..end).find(|&index| {
            let block = &data.blocks[index];
            block.heading > 0
                && !named.contains(&index)
                && (index == start || {
                    let heading = words(&block.text);
                    holds(&heading, &title) || holds(&title, &heading)
                })
        });
        named.extend(heading);
    }
    named
}

/// Whether what `data` shows is read a screen at a time: what is read,
/// while continuous scrolling of text is off (`ui.text_continuous`).
pub(crate) fn pages_text(shell: &Shell, data: &Inspection) -> bool {
    !shell.prefs.text_continuous && reads(data.kind)
}

impl Shell {
    /// Tell the inspection shown whether it is read a screen at a time,
    /// once the choice changed.
    pub(crate) fn page_text(&mut self) {
        let paged = match &self.preview.content {
            Some(PreviewContent::Inspection(display)) => pages_text(self, &display.data),
            _ => false,
        };
        self.preview.inspection.set_paged(paged);
    }
}

/// Whether `kind` is read, its running text in the reading font: Markdown
/// and HTML, word processors' documents, books the built-in engine
/// reflows, mail (ADR-073). Code and text files are the code font's;
/// tables, archives and the rest the interface's.
fn reads(kind: InspectionKind) -> bool {
    matches!(
        kind,
        InspectionKind::Markdown | InspectionKind::Book | InspectionKind::Mail
    )
}

/// A picture an inspection is alone (`Display::lone_picture`), looked at
/// as pictures are: whole in the panel and never past its own size
/// (`preview::ShownAs::Picture`). A list's first row, it was as wide as the
/// panel, and a tall one ran on past the panel's foot. It is a picture
/// shown in the panel as a picture file is (`preview::shown_picture`):
/// an image named by the file, its size said, holding the inspection's
/// focus and keys (`state`), which the shell gives and asks of it.
fn lone_picture(
    shell: &Shell,
    picture: &crate::backdrop::Picture,
    state: &State,
    theme: &Theme,
) -> AnyElement {
    let size = picture.image.size(0);
    let (width, height) = (size.width.0, size.height.0);
    crate::preview::shown_picture(
        shell,
        "inspect-picture-shown",
        Some((
            gpui::Role::Image,
            Some((
                u32::try_from(width).unwrap_or(0),
                u32::try_from(height).unwrap_or(0),
            )),
        )),
        state
            .focus
            .as_ref()
            .map(|focus| (focus, crate::keymap::INSPECTOR)),
    )
    .child(crate::preview::picture(
        &picture.image,
        crate::preview::Lay {
            own: (width as f32, height as f32),
            zoom: None,
            fit_width: false,
            shown_as: crate::preview::ShownAs::Picture,
        },
        &shell.preview.picture_scroll,
        "inspect-picture",
        None,
        crate::backdrop::behind(picture.ink, theme.bg, theme),
        // Never zoomed: nothing to drag.
        None,
    ))
    .into_any_element()
}

pub fn content(
    shell: &Shell,
    view: View<'_>,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let (display, state) = (view.display, view.state);
    if display.data.kind == InspectionKind::Map {
        return crate::map_preview::content(shell, display, theme);
    }
    if display.data.kind == InspectionKind::Model {
        return crate::model_preview::content(shell, display, theme);
    }
    if let Some(picture) = display.lone_picture() {
        return lone_picture(shell, picture, state, theme);
    }
    let data = display.data.clone();
    let font_size = state.font_size(&data, &theme.sizes);
    let shape = display.table.clone();
    // A table's columns as wide as their content, or as the user dragged
    // them (`State::dragged`): the rows and the header draw the same, at
    // the size the table is written at.
    let table_scale = table_size(font_size) / TABLE_TEXT;
    let widths: Option<Arc<[f32]>> = shape.as_deref().map(|shape| {
        state
            .dragged
            .widths(shape)
            .into_iter()
            .map(|width| (width * table_scale).round())
            .collect()
    });
    let header_widths = widths.clone();
    let images = display.images.clone();
    // The blocks the rows draw, reported after layout so the pictures they
    // show can be asked for (`inspector_pictures`).
    let loaded = Rc::clone(&state.pictures.loaded);
    let failed = Rc::clone(&state.pictures.failed);
    let as_source = Rc::clone(&state.as_source);
    // A diagram's menu opened from the keyboard hangs from it, or from
    // the preview where it is out of view (`MenuHost::Preview`).
    let keyed = shell.preview_menu_anchor(shell.pane);
    let keyed_area = keyed.as_ref().map(|(_, _, area)| area.clone());
    let drawn = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&drawn);
    // A container's view kept above a member decodes nothing more: what it
    // showed is what it keeps.
    let later = !view.parked && !display.later.is_empty();
    // A code view held whole is colored where it is drawn: the lines the
    // rows draw are reported after layout too (`Shell::inspector_colors`).
    let colors = !view.parked && display.colors.is_some() && state.text.is_none();
    let colored = Rc::clone(&state.colors.chunks);
    let lines_drawn = Rc::new(RefCell::new(Vec::new()));
    let lines_seen = Rc::clone(&lines_drawn);
    // Read a screen at a time, the pager over the list cuts its pages
    // (`inspector_pages`), told where each text drew its lines; the list
    // ends with a spacer, room under a section's last page.
    let paging = state.paged() && !view.parked && state.text.is_none() && state.bytes.is_none();
    let spacer = state
        .paged()
        .then(|| state.list.item_count().saturating_sub(1));
    let row_icons = display.row_icons.clone();
    let history_lanes = display.lanes;
    let parked_view = view.parked;
    let visible = state.visible.clone();
    let collapsed = state.collapsed.clone();
    // The folds a code view's grammar found, where it has none of its own.
    let grammar_folds = state.colors.folds().cloned();
    let selected = state.selected;
    let selection = state.selection;
    let mono = theme.code_font.clone();
    let mut hex_font = gpui::font(mono.clone());
    // A byte viewer must preserve individual ASCII characters, even in coding fonts.
    hex_font.features = gpui::FontFeatures(Arc::new(vec![
        ("calt".into(), 0),
        ("liga".into(), 0),
        ("dlig".into(), 0),
    ]));
    let header_font = hex_font.clone();
    let pane = shell.pane;
    let list_style = crate::markdown::MarkdownStyle::new(
        theme,
        font_size,
        // A book is read like a document: the same measure, spacing and rules.
        matches!(
            display.data.kind,
            InspectionKind::Markdown | InspectionKind::Book
        ),
        shell.reading_measure,
    );
    let mut list_style = list_style;
    // What is read is written in the reading font (ADR-073): its blocks,
    // and a note opened under its reference.
    list_style.font = reads(display.data.kind).then(|| theme.reading_font.clone());
    list_style.listener = crate::markdown::Listener::of(shell.a11y);
    let note = (!view.parked)
        .then(|| crate::note_popover::popover(shell, &list_style, theme, cx))
        .flatten();
    list_style.armed_link = shell.armed_link();
    list_style.link_under = shell.link_under();
    if !display.tables.is_empty() {
        list_style.tables = Some((display.tables.clone(), state.tables.clone()));
    }
    list_style.declared = display.data.direction;
    list_style.labels = state.labels.as_ref().map(|labels| Rc::new(labels.shown()));
    // While the find is open, what it looks for is marked; a text read
    // where it is shown is told where the match it is on was drawn.
    list_style.sought = state
        .sought
        .as_ref()
        .filter(|_| state.find.is_some())
        .map(|sought| {
            Rc::new(crate::inspector_text::Sought {
                seen: state
                    .text
                    .as_ref()
                    .filter(|_| display.data.text.is_some())
                    .map(|text| Rc::clone(&text.spot)),
                ..sought.clone()
            })
        });
    list_style.lines = paging.then(|| Rc::clone(&state.pages.borrow().texts));
    // Code in the look its colors are for, which may not be skwir's
    // (`reading.code_appearance`), on the background its theme is for:
    // the code view whole, its gutter too, and a document's code blocks.
    let code_view = display.data.kind == InspectionKind::Code;
    // Its lines read left to right whatever letter starts them where it is
    // code (`code_preview::is_code`), each in its own where it is text.
    let code_lines = display.colors.as_ref().is_some_and(|colors| colors.code);
    let code_theme = theme.in_look(display.code_dark);
    let other_look = code_theme.is_dark != theme.is_dark;
    let mut code_style = if other_look {
        list_style.drawn_in(&code_theme)
    } else {
        list_style.clone()
    };
    if let Some(background) = display.code_bg {
        code_style.code_bg = crate::code_preview::color(background);
    }
    let code_text = code_theme.text;
    let list_theme = if code_view {
        list_style = code_style;
        code_theme.into_owned()
    } else {
        list_style.code_look = Some(Rc::new(code_style));
        theme.clone()
    };
    let measure = list_style.measure;
    let entity = cx.entity().downgrade();
    // A text read where it is shown: its rows, scrolled by row, instead of
    // the list (`text_view`).
    let text = state.text.as_ref().filter(|_| data.text.is_some());
    // A file's bytes, as many rows as it holds (`bytes_view`).
    let bytes = state
        .bytes
        .as_ref()
        .filter(|_| data.kind == InspectionKind::Hex);
    let bytes_rows = bytes.map(|view| {
        crate::bytes_view::element(
            view,
            list_theme.clone(),
            (hex_font.clone(), bytes_size(font_size)),
            selected,
            pane,
            entity.clone(),
            shell.a11y,
        )
    });
    let wrap = shell.prefs.wrap_lines;
    let rows = text.map(|view| {
        crate::text_view::element(
            view,
            crate::text_view::Look {
                theme: list_theme.clone(),
                style: list_style.clone(),
                mono: mono.clone(),
                font_size,
                selected,
                selection,
                pane,
                entity: entity.clone(),
                wrap,
                covered: state.find.as_ref().map(|find| Rc::clone(&find.drawn)),
            },
        )
    });
    let a11y = shell.a11y;
    // A table is as wide as its columns, every row's cells counted (a CSV's
    // rows need not agree with its header): its rows and header stop at the
    // last column's rule, so no tint past it reads as more data.
    let grid = widths.as_deref().map(|widths| widths.iter().sum::<f32>());
    let list = gpui::list(state.list.clone(), move |index, window, _| {
        if Some(index) == spacer {
            // As tall as the window, so taller than the view: the list
            // never moves a last page up to fill the room under it.
            let room = if paging {
                window.viewport_size().height
            } else {
                px(0.)
            };
            return div().h(room).into_any_element();
        }
        let theme = &list_theme;
        if index == 0 {
            // The notice is the frame's strip (`notice`); the first item is
            // only the picture an inspection may carry.
            return match images[0].as_ref() {
                Some(picture) => div()
                    .p_2()
                    .child(picture.img(theme).max_w_full())
                    .into_any_element(),
                None => div().into_any_element(),
            };
        }
        let i = index - 1;
        if data.kind == InspectionKind::Code {
            let line = visible[i];
            let folds = match &grammar_folds {
                Some(folds) if data.folds.is_empty() => &folds[..],
                _ => &data.folds[..],
            };
            let fold = folds
                .binary_search_by_key(&line, |fold| fold.start)
                .ok()
                .map(|i| (&folds[i], collapsed.contains(&line)));
            if colors {
                lines_seen.borrow_mut().push(line);
            }
            let block =
                crate::coloring::CodeColors::row(&colored, line).unwrap_or(&data.blocks[line]);
            return crate::code_preview::CodeRow {
                block,
                code: code_lines,
                index: line,
                number: Some(line as u64 + 1),
                digits: crate::code_preview::digits(data.blocks.len() as u64),
                fold,
                shift: 0.,
                selected: selected == Some(line),
                selection,
                font_size,
                mono: &mono,
                theme,
                style: &list_style,
                pane,
                entity: entity.clone(),
            }
            .render();
        }
        if let Some(block) = data.blocks.get(i) {
            seen.borrow_mut().push(i);
            // A diagram asked to show its source is drawn as the code it
            // was written in, as it would be undrawn.
            let diagram = matches!(block.picture, Some(Picture::Vector(_)));
            let source;
            let block = match &block.picture {
                Some(Picture::Vector(vector)) if as_source.contains(&i) => {
                    source = skwir_core::inspection::Block {
                        text: vector.written.to_string(),
                        code: true,
                        language: Some(skwir_platform::diagram::LANGUAGE.into()),
                        picture: None,
                        opens: None,
                        runs: Vec::new(),
                        // Code reads from the start of its lines.
                        align: skwir_core::inspection::Align::Start,
                        ..block.clone()
                    };
                    &source
                }
                _ => block,
            };
            let picture = match (images[i + 1].as_ref(), &block.picture) {
                (Some(picture), _) => Some(crate::markdown::Shown::ready(picture, theme)),
                (None, Some(Picture::Later { key, width, height })) => {
                    let decoded = loaded.get(key).map(|decoded| &decoded.picture);
                    Some(crate::markdown::Shown {
                        image: decoded.map(|picture| &picture.image),
                        backdrop: decoded.and_then(|picture| {
                            crate::backdrop::behind(picture.ink, theme.bg, theme)
                        }),
                        size: (*width, *height),
                        failed: failed.contains(key),
                        marker: None,
                    })
                }
                // Drawn at the screen's density as it comes into view, in
                // the box of its size at 100 % (`inspector_pictures`).
                (None, Some(Picture::Vector(vector))) => {
                    let key = crate::inspector_pictures::vector_key(vector);
                    let decoded = loaded.get(&key).map(|decoded| &decoded.picture);
                    Some(crate::markdown::Shown {
                        image: decoded.map(|picture| &picture.image),
                        backdrop: None,
                        size: vector.size(),
                        failed: failed.contains(&key),
                        marker: None,
                    })
                }
                _ => None,
            };
            // The keyboard's menu hangs from the diagram where it is drawn
            // (centred), from the block's start where it shows its source.
            let mut marker = keyed
                .as_ref()
                .filter(|(block, ..)| diagram && *block == i)
                .map(|(_, row, _)| row.marker());
            let picture = picture.map(|mut picture| {
                picture.marker = marker.take();
                picture
            });
            let edges = crate::markdown::Edges::of(
                i.checked_sub(1).and_then(|before| data.blocks.get(before)),
                block,
                data.blocks.get(i + 1),
                list_style.reading,
            );
            let drawn = crate::markdown::block(
                block,
                i,
                edges,
                picture,
                selection,
                &list_style,
                &mono,
                pane,
                entity.clone(),
            );
            if !diagram {
                return drawn;
            }
            // A diagram's menu: copied, saved, its source (`picture_menu`).
            let menu = entity.clone();
            // Shown as its source, it keeps its label (Ctrl+Shift+O),
            // which `picture_box` draws only on a picture.
            let label = as_source
                .contains(&i)
                .then(|| crate::markdown::picture_label(i, &list_style))
                .flatten();
            return div()
                .id(("inspect-diagram", i))
                .relative()
                .w_full()
                .child(drawn)
                .children(label)
                .children(marker)
                .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
                    cx.stop_propagation();
                    let at = event.position;
                    let _ = menu.update(cx, |shell, cx| {
                        shell.with_pane(pane, |shell| {
                            shell.run(
                                "ui.inspect",
                                serde_json::json!({
                                    "action": "picture_menu",
                                    "index": i,
                                    "x": f32::from(at.x),
                                    "y": f32::from(at.y),
                                }),
                                window,
                                cx,
                            );
                        });
                    });
                })
                .into_any_element();
        }
        if data.kind == InspectionKind::Hex {
            let ri = visible[i - data.blocks.len()];
            let index = data.blocks.len() + ri;
            let chosen = selected == Some(index);
            return said_hex(
                hex_row(
                    &data.rows[ri],
                    index,
                    chosen,
                    (&hex_font, bytes_size(font_size)),
                    theme,
                    pane,
                    entity.clone(),
                ),
                &data.rows[ri],
                chosen,
                a11y,
            );
        }
        {
            // Where the row is drawn, which a sort makes differ from `ri`.
            let position = i - data.blocks.len();
            let ri = visible[position];
            let r = &data.rows[ri];
            let weak = entity.clone();
            let target = r.target.clone();
            let branch = r.branch;
            let mut row = if data.kind == InspectionKind::Archive {
                crate::archive_preview::row(
                    r,
                    row_icons.get(ri).and_then(Option::as_ref),
                    collapsed.contains(&ri),
                    selected == Some(data.blocks.len() + ri),
                    theme,
                )
                .id(("inspect-row", ri))
            } else if data.kind == InspectionKind::History {
                // A commit's menu, its row pressed with the right button.
                let (menu, index) = (entity.clone(), data.blocks.len() + ri);
                crate::history_view::row(r, history_lanes, selected == Some(index), theme)
                    .id(("inspect-row", ri))
                    .relative()
                    .children(
                        keyed
                            .as_ref()
                            .filter(|(block, ..)| *block == index)
                            .map(|(_, row, _)| row.marker()),
                    )
                    .when(selected != Some(index), |d| d.hover(|d| d.bg(theme.hover)))
                    .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
                        cx.stop_propagation();
                        let _ = menu.update(cx, |s, cx| {
                            s.with_pane(pane, |s| {
                                s.open_commit_menu(parked_view, index, event.position, window, cx);
                            });
                        });
                    })
            } else {
                div()
                    .id(("inspect-row", ri))
                    .p_2()
                    .w_full()
                    .flex()
                    .gap_3()
                    .text_body()
                    .pad_start(px(8. + r.depth.min(32) as f32 * 14.))
                    .when(data.kind == InspectionKind::Table, |d| {
                        // A grid: cells touch, rules between them, numbers
                        // on the right, every other row tinted.
                        d.p_0()
                            .gap_0()
                            .when_some(grid, |d, width| d.w(px(width)))
                            .text_size(px(table_size(font_size)))
                            .when(position % 2 == 1, |d| d.bg(theme.on_bg(theme.zebra)))
                            .when(selected != Some(data.blocks.len() + ri), |d| {
                                d.hover(|d| d.bg(theme.hover))
                            })
                    })
            };
            if branch && data.kind != InspectionKind::Archive {
                row = row.child(if collapsed.contains(&ri) {
                    "▸"
                } else {
                    "▾"
                });
            }
            // A row short of the table's columns draws the rest empty, so
            // its rules go on to the last.
            let count = widths
                .as_ref()
                .map_or(0, |widths| widths.len())
                .max(r.cells.len());
            for column in 0..count {
                let cell = r.cells.get(column).map_or("", String::as_str);
                if matches!(data.kind, InspectionKind::Archive | InspectionKind::History) {
                    break;
                }
                let numeric = shape
                    .as_ref()
                    .is_some_and(|shape| shape.numeric.get(column) == Some(&true));
                // A cell cut by its column says the rest when pointed at.
                let (cell, clip) =
                    crate::elements::clip::text(cell.chars().take(512).collect::<String>());
                row = row.child(
                    div()
                        .id(("cell", column))
                        .optional_tooltip(clip.tooltip(None))
                        .w(px(column_width(
                            widths.as_deref(),
                            data.kind,
                            column,
                            bytes_size(font_size),
                        )))
                        .flex_none()
                        .when(data.kind == InspectionKind::Table, |d| {
                            d.px_2()
                                .py(px(3.))
                                .border_end(px(1.))
                                .border_color(theme.border)
                                .truncate()
                                .when(numeric, gpui::Styled::text_right)
                        })
                        .child(cell),
                );
            }
            let logical_row = data.blocks.len() + ri;
            row = row.cursor_pointer().on_click(move |_, window, cx| {
                let action = if branch {
                    "collapse"
                } else if target.is_some() {
                    "target"
                } else {
                    "select"
                };
                let index = if branch { ri } else { logical_row };
                let _ = weak.update(cx, |s, cx| {
                    s.with_pane(pane, |s| {
                        s.run(
                            "ui.inspect",
                            serde_json::json!({"action":action,"index":index,"target":target}),
                            window,
                            cx,
                        );
                    });
                });
            });
            let chosen = selected == Some(data.blocks.len() + ri);
            row = said_row(
                row,
                r,
                &data.columns,
                data.kind,
                position,
                chosen,
                collapsed.contains(&ri),
                a11y,
            );
            if chosen {
                row = row.chosen(theme);
            }
            row.into_any_element()
        }
    })
    .size_full();
    // A table and bytes scroll sideways when wider than the panel.
    let wide = matches!(
        display.data.kind,
        InspectionKind::Table | InspectionKind::Hex
    );
    // What the vertical bar drives.
    let scrolls = match (text, bytes) {
        (Some(view), _) => crate::elements::scrollbar::Scrolls::Rows(view.scroll.clone()),
        (_, Some(view)) => crate::elements::scrollbar::Scrolls::Rows(view.scroll.clone()),
        _ => crate::elements::scrollbar::Scrolls::Items(state.list.clone()),
    };
    // To assistive technology: an archive a tree of its members, a
    // message's parts and a table's rows a list, anything else a
    // document, named by the file shown.
    let role = match display.data.kind {
        InspectionKind::Archive => gpui::Role::Tree,
        InspectionKind::Mail | InspectionKind::Table | InspectionKind::History => {
            gpui::Role::ListBox
        }
        _ => gpui::Role::Document,
    };
    let mut body = div()
        .id("inspector")
        .role(role)
        .when_some(crate::preview::said(shell), |d, (name, _)| {
            d.aria_label(name).when(role == gpui::Role::ListBox, |d| {
                d.aria_size_of_set(display.data.rows.len())
            })
        })
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        // The files of an archive or a message are walked with the arrows.
        .key_context(
            match (
                kept_rows(display.data.kind),
                state.labels.is_some(),
                text.is_some() || bytes.is_some(),
            ) {
                (true, false, _) if view.parked && shell.members_play() => {
                    "Inspector PreviewMembers plays"
                }
                (true, false, _) => "Inspector PreviewMembers",
                (true, true, _) => "Inspector PreviewMembers labelling",
                (false, false, false) => "Inspector",
                (false, true, false) => "Inspector labelling",
                (false, false, true) => "Inspector PreviewText",
                (false, true, true) => "Inspector PreviewText labelling",
            },
        )
        // While its links are labelled, what is typed picks one.
        .when(state.labels.is_some(), |d| {
            d.on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                let keystroke = &event.keystroke;
                let key = match keystroke.key.as_str() {
                    "backspace" => "backspace".to_owned(),
                    key => keystroke.key_char.clone().unwrap_or_else(|| key.to_owned()),
                };
                let args = serde_json::json!({
                    "action": "label_key",
                    "key": key,
                    "shift": keystroke.modifiers.shift,
                });
                this.run("ui.inspect", args, window, cx);
                cx.stop_propagation();
            }))
        })
        // After the list has scrolled: what is left of the gesture at an edge
        // turns the section, so a book reads on from chapter to chapter.
        .when(!view.parked, |d| {
            d.on_scroll(cx.listener(|this, event, window, cx| {
                this.inspect_wheel(event, window, cx);
            }))
        })
        .when_some(state.focus.as_ref(), gpui::InteractiveElement::track_focus);
    let archive = display.data.kind == InspectionKind::Archive;
    let document = matches!(
        display.data.kind,
        InspectionKind::Text
            | InspectionKind::Markdown
            | InspectionKind::Code
            | InspectionKind::Hex
            | InspectionKind::Book
            | InspectionKind::Mail
    );
    if archive {
        body = body.child(crate::archive_preview::rem(
            theme,
            crate::archive_preview::header(theme),
        ));
    } else if !display.data.columns.is_empty() && display.data.kind != InspectionKind::History {
        let mut header = div().p_2().flex().gap_3().text_small().when(
            display.data.kind == InspectionKind::Hex,
            |d| {
                d.font(header_font)
                    .text_size(px(bytes_size(font_size)))
                    .line_height(px(bytes_line(bytes_size(font_size))))
                    .py_1()
                    .text_color(theme.text_muted)
                    .bg(theme.on_bg(theme.surface))
                    .border_b_1()
                    .border_color(theme.border)
            },
        );
        let table = display.data.kind == InspectionKind::Table;
        let sort = state.sort;
        if table {
            header = header
                // Its titles a step smaller than its cells.
                .text_size(px(table_size(font_size) * 12. / TABLE_TEXT))
                .p_0()
                .gap_0()
                .when_some(grid, |d, width| d.w(px(width)))
                .bg(theme.on_bg(theme.code_bg))
                .border_b_1()
                .border_color(theme.border);
        }
        // A column only some rows reach has a header too, unnamed, so the
        // rules above and below line up.
        let count = header_widths
            .as_ref()
            .map_or(0, |widths| widths.len())
            .max(display.data.columns.len());
        for index in 0..count {
            let column = display.data.columns.get(index).cloned().unwrap_or_default();
            let said = match sort {
                Some((sorted, ascending)) if sorted == index => {
                    crate::views::list::sorted_header(column, ascending).say()
                }
                _ => column.say(),
            };
            let (title, clip) = crate::elements::clip::text(said);
            header = header.child(
                div()
                    .id(("inspect-column", index))
                    .when(table, |d| d.optional_tooltip(clip.tooltip(None)))
                    .w(px(column_width(
                        header_widths.as_deref(),
                        display.data.kind,
                        index,
                        bytes_size(font_size),
                    )))
                    .flex_none()
                    .when(table, |d| {
                        d.relative()
                            .px_2()
                            .py(px(4.))
                            .border_end(px(1.))
                            .border_color(theme.border)
                            .truncate()
                            .cursor_pointer()
                            // A header names its column: always on the left,
                            // whatever the cells do. The hover is a tint, not a
                            // text style, which would replace the cell's own.
                            .hover(|d| d.bg(theme.hover))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.run(
                                    "ui.inspect",
                                    serde_json::json!({"action":"sort","column":index}),
                                    window,
                                    cx,
                                );
                            }))
                    })
                    .child(title)
                    .when(table, |d| d.child(table_column_edge(index, cx))),
            );
        }
        body = body.child(header);
    }
    // A document read at full width is hard to follow: in reading mode the
    // column stops at a comfortable measure and sits in the middle of the
    // pane. This is a maximum, not a measurement: a narrow pane keeps all of
    // its width.
    let body = body.children(keyed_area.map(|area| area.marker()));
    let body = body.child(
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .justify_center()
            // On the code's own paper, which its area paints (`paper`).
            .when(code_view, |d| d.text_color(code_text))
            .child(crate::inspector_pages::cut(
                paging.then(|| Rc::clone(&state.pages)),
                div()
                    .w_full()
                    .h_full()
                    // What is read (a text, code, a page of a book or a
                    // mail, bytes) is the document's, never mirrored with
                    // the window; what Skwir lists of a file (an archive's
                    // members, a table's rows, a history) is (`sides`).
                    .when(document, Sides::left_to_right)
                    .when_some(measure, |d, measure| d.max_w(px(measure)))
                    .map(|d| match rows.or(bytes_rows) {
                        Some(rows) => d.child(rows),
                        // An archive's members at the files' size.
                        None if archive => d.child(crate::archive_preview::rem(theme, list)),
                        None => d.child(list),
                    }),
            ))
            // After the list's layout, which drew the rows: what they show
            // is what to decode. Deferred, never done while painting.
            .when(later, |d| {
                let entity = cx.entity().downgrade();
                d.child(
                    gpui::canvas(
                        move |_, window, cx| {
                            let seen = std::mem::take(&mut *drawn.borrow_mut());
                            window.defer(cx, move |window, cx| {
                                if let Some(shell) = entity.upgrade() {
                                    shell.update(cx, |shell, cx| {
                                        shell.inspector_pictures(seen, window, cx);
                                    });
                                }
                            });
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_0(),
                )
            })
            // So are the lines of a code view, to color.
            .when(colors, |d| {
                let entity = cx.entity().downgrade();
                d.child(
                    gpui::canvas(
                        move |_, window, cx| {
                            let lines = std::mem::take(&mut *lines_drawn.borrow_mut());
                            window.defer(cx, move |_, cx| {
                                if let Some(shell) = entity.upgrade() {
                                    shell.update(cx, |shell, _| shell.inspector_colors(lines));
                                }
                            });
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_0(),
                )
            })
            // The pages, cut after the list laid this frame out, before
            // what is drawn over it.
            .when(paging, |d| {
                d.child(crate::inspector_pages::overlay(
                    Rc::clone(&state.pages),
                    state.list.clone(),
                    spacer.unwrap_or_default(),
                    font_size,
                    cx,
                ))
            })
            // Over what does not scroll sideways: a table or bytes wider
            // than the panel keep their bars in view (below). A page that
            // fits has none, as in the document reader.
            .when(!wide && !paging, |d| {
                d.child(crate::elements::scrollbar::vertical(
                    "inspect-scrollbar",
                    scrolls.clone(),
                ))
            })
            // Lines that do not wrap go on sideways.
            .when_some(text.filter(|_| !wrap), |d, view| {
                d.child(crate::elements::scrollbar::horizontal(
                    "inspect-scrollbar-sideways",
                    crate::elements::scrollbar::Scrolls::Rows(view.scroll.clone()),
                ))
            })
            // Ctrl and the wheel size the text, as the zoom keys do.
            .child(zoom_wheel::overlay(
                Zoomed::Text {
                    parked: view.parked,
                },
                cx,
            )),
    );
    let mut decoded = None;
    if display.data.kind == InspectionKind::Hex
        && let Some(row) = state.selected.and_then(|selected| match &state.bytes {
            Some(bytes) => bytes.row(selected),
            None => selected
                .checked_sub(display.data.blocks.len())
                .and_then(|index| display.data.rows.get(index)),
        })
    {
        // What the bytes of the selected row mean: the questions a byte view
        // is opened to answer.
        let bytes = crate::inspector_rows::bytes_of(row.cells.get(1).map_or("", String::as_str));
        let mut strip = div()
            .flex_none()
            .px_2()
            .py_1()
            .flex()
            .flex_wrap()
            .gap_x_3()
            .text_body()
            .bg(theme.on_bg(theme.surface))
            .border_t_1()
            .border_color(theme.border);
        for (label, value) in crate::inspector_rows::decode(&bytes) {
            strip = strip.child(
                div()
                    .flex()
                    .gap_1()
                    .child(div().text_color(theme.text_muted).child(label))
                    .child(value),
            );
        }
        decoded = Some(strip);
    }
    if wide {
        let width = grid.unwrap_or_else(|| {
            (0..display.data.columns.len())
                .map(|i| column_width(None, display.data.kind, i, bytes_size(font_size)) + 12.)
                .sum()
        }) + 16.;
        // The strip is about the panel, not the table: it stays put while
        // the rows scroll sideways.
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("inspection-horizontal")
                            .flex_1()
                            .min_h_0()
                            .overflow_x_scroll()
                            .track_scroll(&state.sideways)
                            .child(body.w(px(width)).min_w_full().h_full()),
                    )
                    .child(
                        crate::elements::scrollbar::vertical("inspect-scrollbar", scrolls.clone())
                            .across(state.sideways.clone()),
                    )
                    .child(
                        crate::elements::scrollbar::horizontal(
                            "inspect-scrollbar-sideways",
                            state.sideways.clone(),
                        )
                        .across(scrolls),
                    ),
            )
            .children(decoded)
            .into_any_element()
    } else {
        // A deferred draw: the note is over the text, wherever it is laid.
        body.children(note).into_any_element()
    }
}

/// Payload of a drag on the edge of a table's column in the preview.
#[derive(Clone, Copy)]
pub struct TableColumnResize(pub usize);

/// The right edge of a table's header cell, inside its rule: dragged, the
/// column follows the pointer (`Shell::on_table_column_drag`); a double
/// click gives it back the width its content gave it.
fn table_column_edge(column: usize, cx: &mut Context<Shell>) -> gpui::Stateful<gpui::Div> {
    crate::elements::edge::edge(
        ("table-column-edge", column),
        crate::elements::edge::Side::End,
        TableColumnResize(column),
        move |shell| shell.preview.inspection.dragged.forget(column),
        cx,
    )
}

impl Shell {
    /// A table column's edge dragged: the column is as much wider as the
    /// pointer moved toward its end since the drag began (right, left
    /// mirrored), narrower as it moved back.
    pub(crate) fn on_table_column_drag(
        &mut self,
        ev: &gpui::DragMoveEvent<TableColumnResize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let column = ev.drag(cx).0;
        let x = f32::from(ev.event.position.x);
        let preview = &mut self.preview;
        let Some(PreviewContent::Inspection(display)) = &preview.content else {
            return;
        };
        let Some(shape) = display.table.as_deref() else {
            return;
        };
        // Widths are kept at 100 %, whatever the size they are dragged at.
        let scale = table_size(preview.inspection.font_size.get()) / TABLE_TEXT;
        let dragged = &mut preview.inspection.dragged;
        let pressed = self.edge_pressed;
        let (start_x, start_width) = *self
            .edge_start
            .get_or_insert_with(|| (pressed, dragged.width(shape, column).unwrap_or(140.)));
        let moved = f32::from(crate::sides::along(px(x - start_x)));
        dragged.set(column, start_width + moved / scale);
        cx.notify();
    }
}

/// A column's width: a table's from `widths`, the byte view's its own,
/// at the size its bytes are written (`bytes`, 13 px at 100 %).
fn column_width(widths: Option<&[f32]>, kind: InspectionKind, index: usize, bytes: f32) -> f32 {
    if kind == InspectionKind::Hex {
        let width = [140., 400., 148.].get(index).copied().unwrap_or(140.);
        (width * bytes / TABLE_TEXT).round()
    } else {
        widths
            .and_then(|widths| widths.get(index).copied())
            .unwrap_or(140.)
    }
}

/// A row of the byte view: its offset, its bytes and their characters, in
/// the coding font with no ligatures, every other one tinted. A click
/// selects it, and the strip under the view says what its bytes mean.
/// `index` is the row's, as selection counts them.
pub(crate) fn hex_row(
    row: &skwir_core::inspection::Row,
    index: usize,
    selected: bool,
    (font, size): (&gpui::Font, f32),
    theme: &Theme,
    pane: skwir_core::workspace::PaneId,
    entity: gpui::WeakEntity<Shell>,
) -> gpui::Stateful<gpui::Div> {
    // Offsets, bytes and characters left to right on every row, as code is
    // (`code_preview::reads_as_code`), whatever its characters read as.
    let mut line = crate::code_preview::reads_as_code(div())
        .id(("inspect-row", index))
        .p_2()
        .pad_start(px(8.))
        .w_full()
        .flex()
        .gap_3()
        .font(font.clone())
        .text_size(px(size))
        .line_height(px(bytes_line(size)))
        .py(px(1.))
        .whitespace_nowrap()
        .when(index % 2 == 1, |d| d.bg(theme.on_bg(theme.zebra)))
        .when(selected, |d| d.chosen(theme))
        .when(!selected, |d| d.hover(|d| d.bg(theme.hover)));
    for (column, cell) in row.cells.iter().enumerate() {
        line = line.child(
            div()
                .id(("cell", column))
                .w(px(column_width(None, InspectionKind::Hex, column, size)))
                .flex_none()
                .when(column < 2, |d| {
                    d.border_end(px(1.)).border_color(theme.border)
                })
                .child(hex_cell(cell, column, selected, theme)),
        );
    }
    line.cursor_pointer().on_click(move |_, window, cx| {
        let _ = entity.update(cx, |s, cx| {
            s.with_pane(pane, |s| {
                s.run(
                    "ui.inspect",
                    serde_json::json!({"action":"select","index":index}),
                    window,
                    cx,
                );
            });
        });
    })
}

/// A row of bytes as assistive technology reads it: a line of its offset,
/// its bytes and what they read as (`a11y`: while a screen reader listens).
pub(crate) fn said_hex(
    line: gpui::Stateful<gpui::Div>,
    row: &skwir_core::inspection::Row,
    selected: bool,
    a11y: bool,
) -> AnyElement {
    line.role(gpui::Role::Label)
        .when(a11y, |d| {
            let cells: Vec<&str> = row
                .cells
                .iter()
                .map(String::as_str)
                .filter(|cell| !cell.is_empty())
                .collect();
            // A label's words are its value, as gpui's text gives them:
            // its offset, bytes and text, joined as the reader's language
            // joins a list.
            let said = words!(
                inspector_hex_row = "{ $cells }",
                cells = skwir_core::words::List::and(cells),
                note = "What a screen reader hears of a row of a file's bytes: its offset, its bytes and what they read as, joined (00000010, 48 65 6C and Hel)."
            );
            d.aria_value(said.say_plain()).aria_selected(selected)
        })
        .into_any_element()
}

fn hex_cell(text: &str, column: usize, selected: bool, theme: &Theme) -> AnyElement {
    // Offsets and bytes are the data; only what stands for nothing is dimmed:
    // zero bytes, and the dot of an unprintable one. Selected, the row's
    // text is the selection's, all of it.
    let highlights = match column {
        _ if selected => Vec::new(),
        0 => Vec::new(),
        1 => text
            .match_indices("00")
            .map(|(start, value)| {
                (
                    start..start + value.len(),
                    gpui::HighlightStyle {
                        color: Some(theme.text_muted),
                        ..Default::default()
                    },
                )
            })
            .collect(),
        _ => text
            .char_indices()
            .map(|(start, c)| {
                (
                    start..start + c.len_utf8(),
                    gpui::HighlightStyle {
                        color: Some(if c == '.' {
                            theme.text_muted
                        } else {
                            theme.accent
                        }),
                        ..Default::default()
                    },
                )
            })
            .collect(),
    };
    gpui::StyledText::new(text.to_owned())
        .with_highlights(highlights)
        .into_any_element()
}

/// Said where a member deeper than the preview goes is asked to be shown.
fn too_deep() -> skwir_core::words::Words {
    words!(
        inspector_too_deep = "Open that file itself to look deeper",
        note = "Said where a file inside a file inside a file is asked to be shown: the preview goes no deeper."
    )
}

/// What an archive's members weigh unpacked; `None` where it has files and
/// the size of none is known.
fn weight_unpacked(rows: &[skwir_core::inspection::Row]) -> Option<u64> {
    let known = rows.iter().filter_map(|row| row.bytes);
    let total = known.clone().fold(0u64, u64::saturating_add);
    (known.count() > 0 || rows.iter().all(|row| row.branch)).then_some(total)
}

#[cfg(test)]
mod tests {
    /// A weight is said only where one is known: nothing of an encrypted
    /// file, zero of an archive that is empty or holds folders alone.
    #[test]
    fn an_unknown_weight_is_not_said() {
        use super::weight_unpacked;
        use skwir_core::inspection::Row;
        let row = |bytes, branch| Row {
            bytes,
            branch,
            ..Row::default()
        };
        assert_eq!(weight_unpacked(&[row(None, false)]), None);
        assert_eq!(weight_unpacked(&[]), Some(0));
        assert_eq!(weight_unpacked(&[row(None, true)]), Some(0));
        let some = [row(None, true), row(Some(2), false), row(None, false)];
        assert_eq!(weight_unpacked(&some), Some(2));
    }

    /// The contents stay open when the next section comes, as when the
    /// same one is read again; a new file starts from a new state.
    #[test]
    fn the_contents_stay_open_from_chapter_to_chapter() {
        use super::*;
        let chapter = |position| {
            Display::new(
                Inspection {
                    kind: InspectionKind::Book,
                    position,
                    blocks: vec![Block {
                        text: "Text".into(),
                        ..Block::default()
                    }],
                    ..Inspection::default()
                },
                &crate::code_preview::CodeTheme::own(false),
            )
        };
        let mut state = State {
            outline: true,
            ..State::default()
        };
        state.arrived(&chapter(0), false);
        state.arrived(&chapter(1), false);
        assert!(state.outline, "the next chapter keeps them open");
        state.arrived(&chapter(1), true);
        assert!(state.outline, "the chapter read again too");
    }

    /// What a part of a file offered stays for its other parts, which
    /// disable it instead (`bar`); its source, another way of looking,
    /// gathers its own, and so does a new file.
    #[test]
    fn a_tool_a_part_offered_stays_for_the_others() {
        use super::*;
        let part = |kind, position, heading, cut| {
            Display::new(
                Inspection {
                    kind,
                    position,
                    blocks: vec![Block {
                        text: "Text".into(),
                        heading,
                        ..Block::default()
                    }],
                    whole_available: cut,
                    previous: position.checked_sub(1),
                    next: Some(position + 1).filter(|next| *next < 3),
                    ..Inspection::default()
                },
                &crate::code_preview::CodeTheme::own(false),
            )
        };
        let mut state = State::default();
        state.arrived(&part(InspectionKind::Markdown, 0, 1, true), false);
        state.arrived(&part(InspectionKind::Markdown, 1, 0, false), false);
        let offered = state.offered;
        assert!(offered.contents && offered.whole && offered.sized);
        assert!(!offered.folds, "nothing offered folding");
        state.arrived(&part(InspectionKind::Code, 1, 0, false), false);
        assert!(
            !state.offered.contents && !state.offered.whole,
            "the source offers its own"
        );
        let state = State::default();
        assert!(!state.offered.contents, "a new file starts again");
        // Another file asked for: what this one offered stays on its bar
        // until that one's first section, which offers its own alone.
        let mut state = State::default();
        state.arrived(&part(InspectionKind::Markdown, 0, 1, true), false);
        state.offered.renew();
        assert!(
            state.offered.contents && state.offered.whole,
            "kept meanwhile"
        );
        state.arrived(&part(InspectionKind::Markdown, 0, 0, false), false);
        assert!(!state.offered.whole, "the next file's own");
    }

    /// A heading holding a formula is listed with its TeX, as it is copied,
    /// never the character the formula is drawn over.
    #[test]
    fn a_heading_s_formula_is_listed_as_its_tex() {
        use super::*;
        let mut heading = Block {
            heading: 2,
            text: "The case ".into(),
            ..Block::default()
        };
        let drawing = std::sync::Arc::new(skwir_core::inspection::Drawing {
            svg: std::sync::Arc::from([]),
            id: 0,
            width: 1.,
            ascent: 1.,
            descent: 0.,
            margin: 0.,
            text: "$\\alpha$".into(),
            tag: None,
        });
        heading.push_drawing(drawing, &skwir_core::inspection::Run::default());
        let data = Inspection {
            kind: InspectionKind::Markdown,
            blocks: vec![heading],
            ..Inspection::default()
        };
        let contents = Contents::of(&data, &Anchors::of(&data)).unwrap();
        let titles: Vec<&str> = contents.entries.iter().map(|e| e.title.as_ref()).collect();
        assert_eq!(titles, ["The case $\\alpha$"]);
    }

    /// A document, a book or a message without headings has Contents,
    /// disabled, as a PDF without an outline has (`headed`); a text file
    /// has none.
    #[test]
    fn a_document_without_headings_offers_contents_it_has_not() {
        use super::*;
        let shown = |kind| {
            let display = Display::new(
                Inspection {
                    kind,
                    blocks: vec![Block {
                        text: "Text".into(),
                        ..Block::default()
                    }],
                    ..Inspection::default()
                },
                &crate::code_preview::CodeTheme::own(false),
            );
            let mut state = State::default();
            state.arrived(&display, false);
            (state.offered.contents, display.contents.is_some())
        };
        for kind in [
            InspectionKind::Markdown,
            InspectionKind::Book,
            InspectionKind::Mail,
            InspectionKind::History,
        ] {
            assert_eq!(shown(kind), (true, false), "{kind:?}");
        }
        assert_eq!(shown(InspectionKind::Text), (false, false));
    }

    /// A history's contents are its tags, newest first, each with its
    /// commit's day, leading to its row; the part shown is the tag at or
    /// above the commit at the top (the release it went into), none above
    /// the newest.
    #[test]
    fn a_history_s_contents_are_its_tags_where_its_commits_went() {
        use super::*;
        use skwir_core::inspection::{REFS_JOIN, RefKind};
        let commit = |names: &[String]| Row {
            cells: vec![
                "Summary".into(),
                "abc1234".into(),
                "Ada".into(),
                "2026-10-06 10:00".into(),
                names.join(REFS_JOIN),
            ],
            target: Some("abc".into()),
            ..Row::default()
        };
        let rows = vec![
            commit(&[RefKind::Current.written("main")]),
            commit(&[RefKind::Tag.written("v2"), RefKind::Tag.written("v2.0")]),
            commit(&[]),
            commit(&[RefKind::Branch.written("old"), RefKind::Tag.written("v1")]),
            commit(&[]),
        ];
        let data = Inspection {
            kind: InspectionKind::History,
            rows,
            ..Inspection::default()
        };
        let contents = Contents::of(&data, &Anchors::of(&data)).unwrap();
        let titles: Vec<&str> = contents.entries.iter().map(|e| e.title.as_ref()).collect();
        // Joined as the reader's language joins a list.
        assert_eq!(titles, ["v2 and v2.0 · 2026-10-06", "v1 · 2026-10-06"]);
        assert_eq!(
            contents.entries[1]
                .command
                .as_ref()
                .map(|(_, args)| args["index"].clone()),
            Some(serde_json::json!(3))
        );
        let at: Vec<Option<usize>> = (0..5).map(|top| contents.current(top)).collect();
        assert_eq!(at, [None, Some(0), Some(0), Some(1), Some(1)]);
        let untagged = Inspection {
            kind: InspectionKind::History,
            rows: vec![commit(&[RefKind::Current.written("main")])],
            ..Inspection::default()
        };
        assert!(Contents::of(&untagged, &Anchors::of(&untagged)).is_none());
    }

    /// The tags of a long history are listed in one pass: 100,000 commits,
    /// a thousand tagged, measured (`--nocapture` says how long).
    #[test]
    fn a_long_history_s_tags_are_listed_in_one_pass() {
        use super::*;
        use skwir_core::inspection::RefKind;
        let rows: Vec<Row> = (0..100_000)
            .map(|i| Row {
                cells: vec![
                    format!("Commit {i}"),
                    format!("{i:07x}"),
                    "Ada".into(),
                    "2026-10-06 10:00".into(),
                    if i % 100 == 0 {
                        RefKind::Tag.written(&format!("v{i}"))
                    } else {
                        String::new()
                    },
                ],
                target: Some(format!("{i:040x}")),
                ..Row::default()
            })
            .collect();
        let data = Inspection {
            kind: InspectionKind::History,
            rows,
            ..Inspection::default()
        };
        let started = std::time::Instant::now();
        let contents = Contents::of(&data, &Anchors::of(&data)).unwrap();
        let took = started.elapsed();
        eprintln!("100,000 commits, 1,000 tags: listed in {took:?}");
        assert_eq!(contents.entries.len(), 1000);
        assert_eq!(contents.current(99_999), Some(999));
    }

    /// The part shown: a book's chapter by the section shown and where in
    /// it the view is, else the heading at the top of the view.
    #[test]
    fn the_part_shown_is_the_chapter_then_the_heading_at_the_top() {
        use super::*;
        use skwir_core::inspection::Row;
        let row = |target: &str, section| Row {
            cells: vec![target.into()],
            target: Some(target.into()),
            section,
            ..Row::default()
        };
        let rows = vec![
            row("cover.xhtml", Some(0)),
            row("one.xhtml", Some(2)),
            row("one.xhtml#later", Some(2)),
            row("one.xhtml#gone", Some(2)),
            row("two.xhtml#start", Some(3)),
            row("elsewhere.xhtml", None),
        ];
        let anchored = |name: &str| Block {
            anchors: vec![name.into()],
            ..Block::default()
        };
        let book = |position, blocks: Vec<Block>| Inspection {
            kind: InspectionKind::Book,
            position,
            blocks,
            rows: rows.clone(),
            ..Inspection::default()
        };
        // The row of the part shown at `top`: the entry `current` gives,
        // the deepest of its headings aside (this book has none).
        let at = |data: &Inspection, top| {
            let contents = Contents::of(data, &Anchors::of(data))?;
            let entry = contents.current(top)?;
            (0..data.rows.len()).find(|&row| contents.parts[row].entry == Some(entry))
        };
        let one = book(
            2,
            vec![Block::default(), Block::default(), anchored("later")],
        );
        assert_eq!(at(&one, 0), Some(1));
        assert_eq!(
            at(&one, 2),
            Some(2),
            "where its fragment points; one the chapter does not hold, nowhere"
        );
        let two = book(
            3,
            vec![Block::default(), Block::default(), anchored("start")],
        );
        assert_eq!(
            at(&two, 0),
            Some(4),
            "above its fragment, its first row still"
        );
        let between = book(1, vec![Block::default()]);
        assert_eq!(
            at(&between, 0),
            Some(0),
            "a section the contents do not name is the one before's"
        );
        let first = Inspection {
            position: 0,
            ..between.clone()
        };
        assert_eq!(at(&first, 0), Some(0));
        let none = Inspection {
            rows: Vec::new(),
            ..one.clone()
        };
        assert_eq!(at(&none, 0), None);

        let heading = || Block {
            heading: 1,
            text: "Heading".into(),
            ..Block::default()
        };
        let document = Inspection {
            kind: InspectionKind::Markdown,
            blocks: (0..10)
                .map(|n| {
                    if [1, 4, 9].contains(&n) {
                        heading()
                    } else {
                        Block::default()
                    }
                })
                .collect(),
            ..Inspection::default()
        };
        let headings = Contents::of(&document, &Anchors::of(&document)).unwrap();
        assert_eq!(headings.current(0), None, "before the first");
        assert_eq!(headings.current(4), Some(1));
        assert_eq!(headings.current(8), Some(1));
        assert_eq!(headings.current(20), Some(2));
    }

    /// A book lists its contents once: the headings of the chapter shown
    /// that its contents name are their rows, the others stand under the
    /// row they fall under, and the part shown is the deepest.
    #[test]
    fn a_chapters_own_headings_stand_under_its_row() {
        use super::*;
        use skwir_core::inspection::Row;
        let row = |title: &str, target: Option<&str>, depth, section| Row {
            cells: vec![title.into()],
            target: target.map(Into::into),
            depth,
            section,
            ..Row::default()
        };
        let heading = |level, text: &str, anchor: Option<&str>| Block {
            heading: level,
            text: text.into(),
            anchors: anchor.into_iter().map(Into::into).collect(),
            ..Block::default()
        };
        let text = || Block {
            text: "Text".into(),
            ..Block::default()
        };
        let book = Inspection {
            kind: InspectionKind::Book,
            position: 1,
            rows: vec![
                row("Part one", None, 0, None),
                row("Prologue", Some("zero.xhtml"), 1, Some(0)),
                row("1. The Storm", Some("one.xhtml"), 1, Some(1)),
                row("Ashore", Some("one.xhtml#ashore"), 2, Some(1)),
                row("Chapter 2", Some("two.xhtml"), 1, Some(2)),
            ],
            blocks: vec![
                text(),
                heading(1, "The Storm", None),
                heading(3, "At sea", None),
                text(),
                heading(4, "Night", None),
                heading(2, "Some other words", Some("ashore")),
                text(),
                heading(3, "The beach", None),
            ],
            ..Inspection::default()
        };
        let listed = |top| {
            let contents = Contents::of(&book, &Anchors::of(&book)).unwrap();
            let entries: Vec<(String, usize)> = contents
                .entries
                .iter()
                .map(|entry| (entry.title.to_string(), entry.depth))
                .collect();
            (entries, contents.current(top))
        };
        let (entries, current) = listed(0);
        let expected = [
            ("Part one", 0),
            ("Prologue", 1),
            ("1. The Storm", 1),
            ("At sea", 2),
            ("Night", 3),
            ("Ashore", 2),
            ("The beach", 3),
            ("Chapter 2", 1),
        ];
        assert_eq!(
            entries,
            expected.map(|(title, depth)| (title.to_owned(), depth)),
            "the chapter's title and where a row points are named; the rest under their row"
        );
        assert_eq!(current, Some(2), "above its headings, the chapter");
        assert_eq!(listed(3).1, Some(3), "under a heading of its own");
        assert_eq!(listed(4).1, Some(4));
        assert_eq!(listed(5).1, Some(5), "a row of its contents");
        assert_eq!(listed(7).1, Some(6));

        let titles = |data: &Inspection| {
            Contents::of(data, &Anchors::of(data))
                .unwrap()
                .entries
                .iter()
                .skip(4)
                .map(|entry| (entry.title.to_string(), entry.depth))
                .collect::<Vec<_>>()
        };
        let two = |blocks| Inspection {
            position: 2,
            blocks,
            ..book.clone()
        };
        assert_eq!(
            titles(&two(vec![
                text(),
                heading(2, "Chapter 2: Rain", None),
                heading(3, "Inside", None),
            ])),
            [("Chapter 2".to_owned(), 1), ("Inside".to_owned(), 2)],
            "a heading whose words hold the row's"
        );
        assert_eq!(
            titles(&two(vec![
                heading(2, "Rain", None),
                heading(3, "Inside", None)
            ])),
            [("Chapter 2".to_owned(), 1), ("Inside".to_owned(), 2)],
            "the heading where the row points, whatever it says"
        );
        let after = Inspection {
            position: 3,
            blocks: vec![heading(2, "Afterword", None)],
            ..book.clone()
        };
        assert_eq!(
            titles(&after),
            [("Chapter 2".to_owned(), 1), ("Afterword".to_owned(), 2)],
            "a section the contents do not name, under the row before it"
        );
    }

    /// The contents as they were worked out at every frame, kept as the
    /// rule `Contents` must give: the entries, and the part shown at `top`.
    mod old {
        use super::super::{heading_depths, heading_entry};
        use skwir_core::inspection::{Inspection, InspectionKind};

        pub fn contents(
            data: &Inspection,
            top: usize,
        ) -> (Vec<crate::outline::Entry>, Option<usize>) {
            if data.kind == InspectionKind::Book && !data.rows.is_empty() {
                book_entries(data, top)
            } else {
                heading_entries(data, top)
            }
        }

        fn heading_entries(
            data: &Inspection,
            top: usize,
        ) -> (Vec<crate::outline::Entry>, Option<usize>) {
            let headings: Vec<usize> = data
                .blocks
                .iter()
                .enumerate()
                .filter(|(_, block)| block.heading > 0)
                .map(|(index, _)| index)
                .collect();
            let depths = heading_depths(headings.iter().map(|&index| data.blocks[index].heading));
            let entries = headings
                .iter()
                .zip(depths)
                .map(|(&index, depth)| heading_entry(data, index, depth))
                .collect();
            (entries, headings.iter().rposition(|&block| block <= top))
        }

        fn book_entries(
            data: &Inspection,
            top: usize,
        ) -> (Vec<crate::outline::Entry>, Option<usize>) {
            let starts = section_starts(data);
            let named = named_headings(data, &starts);
            let shown = chapter_at(data, &starts, top);
            let place = |block| {
                if starts.is_empty() {
                    shown
                } else {
                    chapter_at(data, &starts, block)
                }
            };
            let mut under: Vec<Vec<usize>> = vec![Vec::new(); data.rows.len()];
            for (index, block) in data.blocks.iter().enumerate() {
                if block.heading > 0
                    && !named.contains(&index)
                    && let Some(row) = place(index)
                {
                    under[row].push(index);
                }
            }
            let mut entries = Vec::with_capacity(data.rows.len());
            let mut current = None;
            for (row, (chapter, headings)) in data.rows.iter().zip(&under).enumerate() {
                if shown == Some(row) {
                    current = Some(entries.len());
                }
                entries.push(crate::outline::Entry {
                    depth: chapter.depth,
                    title: chapter.cells.join(" ").into(),
                    command: chapter.target.as_ref().map(|target| {
                        (
                            "ui.inspect",
                            serde_json::json!({"action":"target","target":target}),
                        )
                    }),
                });
                let depths =
                    heading_depths(headings.iter().map(|&index| data.blocks[index].heading));
                for (&index, depth) in headings.iter().zip(depths) {
                    if shown == Some(row) && index <= top {
                        current = Some(entries.len());
                    }
                    entries.push(heading_entry(data, index, chapter.depth + 1 + depth));
                }
            }
            (entries, current)
        }

        fn section_starts(data: &Inspection) -> Vec<(usize, Option<usize>)> {
            data.rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.section == Some(data.position))
                .map(|(index, row)| {
                    let start = match row
                        .target
                        .as_deref()
                        .and_then(|target| target.split_once('#'))
                    {
                        None => Some(0),
                        Some((_, fragment)) => data
                            .blocks
                            .iter()
                            .position(|block| block.anchors.iter().any(|name| name == fragment)),
                    };
                    (index, start)
                })
                .collect()
        }

        fn chapter_at(
            data: &Inspection,
            starts: &[(usize, Option<usize>)],
            block: usize,
        ) -> Option<usize> {
            if let Some(&(first, _)) = starts.first() {
                return Some(
                    starts
                        .iter()
                        .rfind(|(_, start)| start.is_some_and(|start| start <= block))
                        .map_or(first, |&(row, _)| row),
                );
            }
            let before = data
                .rows
                .iter()
                .filter_map(|row| row.section.filter(|&section| section < data.position))
                .max()?;
            data.rows
                .iter()
                .rposition(|row| row.section == Some(before))
        }

        fn named_headings(data: &Inspection, starts: &[(usize, Option<usize>)]) -> Vec<usize> {
            fn words(text: &str) -> Vec<String> {
                text.split(|c: char| !c.is_alphanumeric())
                    .filter(|word| !word.is_empty())
                    .map(str::to_lowercase)
                    .collect()
            }
            fn holds(outer: &[String], inner: &[String]) -> bool {
                !inner.is_empty() && outer.windows(inner.len()).any(|run| run == inner)
            }
            let mut named = Vec::new();
            for &(row, start) in starts {
                let Some(start) = start else { continue };
                let end = starts
                    .iter()
                    .filter_map(|&(_, other)| other.filter(|&other| other > start))
                    .min()
                    .unwrap_or(data.blocks.len());
                let title = words(&data.rows[row].cells.join(" "));
                let heading = (start..end).find(|&index| {
                    let block = &data.blocks[index];
                    block.heading > 0
                        && !named.contains(&index)
                        && (index == start || {
                            let heading = words(&block.text);
                            holds(&heading, &title) || holds(&title, &heading)
                        })
                });
                named.extend(heading);
            }
            named
        }
    }

    /// Worked out once, the contents are those that were worked out at
    /// every frame, and the part shown at each block the same: for books
    /// whose rows point into the chapter in their own order or out of it,
    /// at fragments it holds or not, at headings that name them or not,
    /// for a chapter the contents do not name, and for headings alone.
    #[test]
    fn contents_worked_out_once_are_those_worked_out_at_every_frame() {
        use super::*;
        use skwir_core::inspection::Row;
        let block = |n: usize| Block {
            heading: if n.is_multiple_of(3) {
                (n % 5) as u8 + 1
            } else {
                0
            },
            text: match n % 4 {
                0 => format!("Chapter {}", n / 4),
                1 => "The storm".into(),
                _ => format!("Part {n} of the storm"),
            },
            anchors: if n.is_multiple_of(2) {
                vec![format!("a{}", n % 17)]
            } else {
                Vec::new()
            },
            ..Block::default()
        };
        let row = |n: usize| Row {
            cells: vec![match n % 3 {
                0 => format!("Chapter {}", n % 9),
                1 => "Storm".into(),
                _ => format!("Row {n}"),
            }],
            target: (n % 7 != 6).then(|| match n % 4 {
                0 => "this.xhtml".to_owned(),
                3 => format!("this.xhtml#gone{n}"),
                _ => format!("this.xhtml#a{}", (n * 5) % 17),
            }),
            depth: n % 3,
            section: match n % 6 {
                0..=2 => Some(4),
                3 => Some(2),
                4 => Some(7),
                _ => None,
            },
            ..Row::default()
        };
        let blocks: Vec<Block> = (0..120).map(block).collect();
        let rows: Vec<Row> = (0..40).map(row).collect();
        let book = |position| Inspection {
            kind: InspectionKind::Book,
            position,
            blocks: blocks.clone(),
            rows: rows.clone(),
            ..Inspection::default()
        };
        let cases = [
            book(4),
            book(5),
            book(3),
            book(1),
            Inspection {
                rows: Vec::new(),
                ..book(4)
            },
            Inspection {
                kind: InspectionKind::Markdown,
                rows: Vec::new(),
                ..book(4)
            },
        ];
        for (case, data) in cases.iter().enumerate() {
            let contents = Contents::of(data, &Anchors::of(data)).unwrap();
            let mut parts = std::collections::BTreeSet::new();
            for top in 0..data.blocks.len() + 2 {
                let (entries, current) = old::contents(data, top);
                assert_eq!(*contents.entries, *entries, "case {case}");
                assert_eq!(contents.current(top), current, "case {case}, top {top}");
                parts.insert(current);
            }
            // What is compared is no trivial book: several parts are shown
            // as the view moves, and the chapter shown lists headings of
            // its own under its rows, in an order of their own.
            if case == 0 {
                assert!(parts.len() > 5, "{parts:?}");
                assert!(contents.entries.len() > data.rows.len() + 5);
                assert!(
                    contents
                        .opened
                        .windows(2)
                        .any(|pair| pair[0].1 == pair[1].1)
                );
            }
        }
    }

    /// A code view held whole keeps its blocks plain, its links found:
    /// its colors are found where it is drawn (`coloring`), its first
    /// lines' beside them (`first_colors`), never written into them.
    #[test]
    fn a_code_view_held_whole_is_colored_where_it_is_drawn() {
        use super::*;
        let line = |text: &str| Block {
            text: text.into(),
            code: true,
            language: Some("toml".into()),
            ..Block::default()
        };
        let display = Display::new(
            Inspection {
                kind: InspectionKind::Code,
                blocks: vec![line("key = 1"), line("# see https://example.invalid/")],
                ..Inspection::default()
            },
            &crate::code_preview::CodeTheme::own(false),
        );
        let colorer = display.colors.as_ref().expect("colored where drawn");
        assert_eq!(colorer.language.as_deref(), Some("toml"));
        let runs: Vec<_> = display.data.blocks.iter().flat_map(|b| &b.runs).collect();
        assert!(runs.iter().all(|run| run.color.is_none()), "none colored");
        assert!(runs.iter().any(|run| run.link.is_some()), "links found");
        let markdown = Display::new(
            Inspection {
                kind: InspectionKind::Markdown,
                blocks: vec![line("key = 1")],
                ..Inspection::default()
            },
            &crate::code_preview::CodeTheme::own(false),
        );
        assert!(
            markdown.colors.is_none(),
            "a document's code, colored with it"
        );
        assert!(
            markdown.data.blocks[0]
                .runs
                .iter()
                .any(|run| run.color.is_some())
        );
    }

    /// A picture with nothing to read beside it (a model's stored one) is
    /// looked at as a picture; one among what is read is a page's.
    #[test]
    fn a_picture_alone_is_looked_at_as_a_picture() {
        use super::*;
        let tall = || skwir_core::thumbs::Image {
            width: 2,
            height: 6,
            rgba: vec![255; 2 * 6 * 4].into(),
        };
        let code = crate::code_preview::CodeTheme::own(false);
        let alone = Display::new(
            Inspection {
                title: Words::as_written("3MF"),
                image: Some(tall()),
                details: vec![skwir_core::inspection::Detail::new(
                    Words::as_written("Plates"),
                    "2",
                )],
                ..Inspection::default()
            },
            &code,
        );
        let picture = alone.lone_picture().expect("a picture alone");
        assert_eq!(picture.image.size(0).height.0, 6);
        let read = Display::new(
            Inspection {
                image: Some(tall()),
                blocks: vec![Block {
                    text: "A specimen".into(),
                    ..Block::default()
                }],
                ..Inspection::default()
            },
            &code,
        );
        assert!(
            read.lone_picture().is_none(),
            "a page's picture, read with it"
        );
    }

    #[test]
    fn headings_are_indented_by_what_they_fall_under() {
        use super::heading_depths;
        assert_eq!(heading_depths([1, 2, 3, 2, 1]), [0, 1, 2, 1, 0]);
        assert_eq!(
            heading_depths([1, 3, 3, 2]),
            [0, 1, 1, 1],
            "a level skipped"
        );
        assert_eq!(heading_depths([2, 3, 2]), [0, 1, 0], "no level 1");
        assert_eq!(
            heading_depths([3, 1, 2]),
            [0, 0, 1],
            "one above all before it"
        );
        assert!(heading_depths([]).is_empty());
    }

    #[test]
    fn a_section_turns_only_when_the_wheel_pushes_on_from_its_edge() {
        use super::edge_step;
        // Scrolling down inside the chapter, then arriving at its end: no push.
        assert_eq!(edge_step(0, 1, false), (0, false));
        assert_eq!(edge_step(0, 1, true), (1, false));
        // The next notch pushes against the end.
        assert_eq!(edge_step(1, 1, true), (1, true));
        // Turning back up from the end is ordinary scrolling again.
        assert_eq!(edge_step(1, -1, false), (0, false));
        // Resting on the bottom does not arm the top: a short chapter that is
        // both at once still needs two notches the same way.
        assert_eq!(edge_step(1, -1, true), (-1, false));
        assert_eq!(edge_step(-1, -1, true), (-1, true));
    }

    use super::*;
    use skwir_core::inspection::{Block, Row};

    fn archive() -> Display {
        let rows = [
            ("alpha", 0, true),
            ("empty", 1, false),
            ("Zoo's", 0, true),
            ("nested", 1, true),
            ("last.txt", 2, false),
            ("child.bin", 1, false),
            ("a.txt", 0, false),
        ]
        .into_iter()
        .map(|(name, depth, branch)| Row {
            cells: vec![name.into(), String::new(), String::new()],
            depth,
            branch,
            ..Row::default()
        })
        .collect();
        Display::new(
            Inspection {
                kind: InspectionKind::Archive,
                rows,
                ..Inspection::default()
            },
            &crate::code_preview::CodeTheme::own(false),
        )
    }

    #[test]
    fn printed_pages_start_where_their_marks_are() {
        use skwir_core::inspection::PrintedPage;
        let page = |label: &str, section, target: &str| PrintedPage {
            label: label.into(),
            section,
            target: target.into(),
        };
        let block = |text: &str, anchors: &[&str]| Block {
            text: text.into(),
            anchors: anchors.iter().map(|a| (*a).to_owned()).collect(),
            ..Block::default()
        };
        let data = Inspection {
            kind: InspectionKind::Book,
            position: 1,
            sections: 3,
            blocks: vec![
                block("Chapter", &["chapter"]),
                block("First", &[]),
                block("Second", &["p8"]),
                block("Third", &[]),
            ],
            printed_pages: vec![
                page("6", 0, "one.xhtml#p6"),
                page("7", 1, "two.xhtml"),
                page("8", 1, "two.xhtml#p8"),
                page("9", 1, "two.xhtml#lost"),
                page("10", 2, "three.xhtml#p10"),
            ],
            ..Inspection::default()
        };
        // Page 7 is the chapter's own start; 8 its mark; 9's mark was not
        // kept, and pages of other chapters are not here.
        assert_eq!(page_starts(&data, &Anchors::of(&data)), [(0, 1), (2, 2)]);
    }

    #[test]
    fn printed_pages_step_past_marks_sharing_a_block() {
        use skwir_core::inspection::PrintedPage;
        let page = |label: &str, section, target: &str| PrintedPage {
            label: label.into(),
            section,
            target: target.into(),
        };
        let data = Inspection {
            kind: InspectionKind::Book,
            position: 1,
            sections: 3,
            printed_pages: vec![
                page("11", 0, "one.xhtml#p11"),
                page("12", 1, "two.xhtml"),
                page("13", 1, "two.xhtml#p13"),
                page("14", 1, "two.xhtml#p14"),
                page("15", 1, "two.xhtml#lost"),
                page("16", 1, "two.xhtml#p16"),
                page("17", 2, "three.xhtml#p17"),
            ],
            ..Inspection::default()
        };
        // 13 and 14 start in block 7; 15's mark was not kept.
        let starts = [(0, 1), (7, 2), (7, 3), (9, 5)];
        // Block 7 at the top is page 13, the first to start there.
        assert_eq!(page_at(&starts, 7), Some(2));
        assert_eq!(page_at(&starts, 8), Some(2));
        assert_eq!(page_at(&starts, 9), Some(5));
        let step = |current, back| page_step(&data, &starts, Some(current), back);
        // On from 12 to 13, then past 14 (where the view is) and 15
        // (nowhere) to 16, then to the next chapter.
        assert_eq!(step(1, false), Some(2));
        assert_eq!(step(2, false), Some(5));
        assert_eq!(step(5, false), Some(6));
        // Back from 16 to 13 (14's block, named by 13), from 13 to 12,
        // from 12 to the chapter before.
        assert_eq!(step(5, true), Some(2));
        assert_eq!(step(2, true), Some(1));
        assert_eq!(step(1, true), Some(0));
        assert_eq!(step(0, true), None);
        // Before any page, Next is this chapter's first.
        assert_eq!(page_step(&data, &starts, None, false), Some(1));
    }

    #[test]
    fn a_file_is_drawn_at_its_part_s_size_unless_one_is_chosen_for_it() {
        use crate::sizes::{Part, Sizes};
        let sizes = Sizes::default()
            .with_step(Part::Reading, 125)
            .with_step(Part::Code, 150);
        let mut state = State::default();
        let prose = Inspection {
            kind: InspectionKind::Markdown,
            ..Inspection::default()
        };
        assert!((state.font_size(&prose, &sizes) - 20.).abs() < 1e-3);
        // Code at 21 px, its body a step above; bytes and tables a little
        // smaller than what they stand beside.
        let code = code(&["{}"], Vec::new());
        assert!((state.font_size(&code.data, &sizes) - 23.).abs() < 1e-3);
        assert_eq!(state.percent(&code.data, &sizes), 150);
        assert!((bytes_size(16.) - 13.).abs() < 1e-3);
        assert!((table_size(16.) - 13.).abs() < 1e-3);
        // Chosen for the file shown: whatever its part's setting says.
        state.percent = Some(200);
        assert!((state.font_size(&prose, &sizes) - 32.).abs() < 1e-3);
        assert_eq!(state.percent(&code.data, &sizes), 200);
    }

    fn code(lines: &[&str], folds: Vec<std::ops::Range<usize>>) -> Display {
        Display::new(
            Inspection {
                kind: InspectionKind::Code,
                blocks: lines
                    .iter()
                    .map(|text| Block {
                        text: (*text).into(),
                        code: true,
                        language: Some("json".into()),
                        ..Block::default()
                    })
                    .collect(),
                folds,
                ..Inspection::default()
            },
            &crate::code_preview::CodeTheme::own(true),
        )
    }

    #[test]
    fn archive_rows_collapse_by_subtree_and_expand_all_restores_them() {
        let display = archive();
        let mut state = State::default();
        state.reset(&display.data);
        assert_eq!(state.visible(), [0, 1, 2, 3, 4, 5, 6]);
        state.toggle_collapsed(&display.data, 2);
        assert_eq!(
            state.visible(),
            [0, 1, 2, 6],
            "Zoo's hides its whole subtree"
        );
        state.toggle_collapsed(&display.data, 2);
        state.toggle_collapsed(&display.data, 3);
        assert_eq!(state.visible(), [0, 1, 2, 3, 5, 6]);
        state.collapse_all(&display.data, true);
        assert_eq!(*state.collapsed, BTreeSet::from([0, 2, 3]));
        assert_eq!(state.visible(), [0, 2, 6]);
        state.collapse_all(&display.data, false);
        assert_eq!(state.visible(), [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(state.list.item_count(), 8, "rows plus the notice item");
    }

    /// `docs/` holding `a.txt` and `b.txt`, then `locked.bin` (no target)
    /// and `z.txt`: an archive's files, each member named by its target.
    fn files() -> Inspection {
        let row = |name: &str, depth: usize, branch: bool, target: Option<&str>| Row {
            cells: vec![name.into()],
            depth,
            branch,
            target: target.map(str::to_owned),
            ..Row::default()
        };
        Inspection {
            kind: InspectionKind::Archive,
            rows: vec![
                row("docs", 0, true, None),
                row("a.txt", 1, false, Some("1")),
                row("b.txt", 1, false, Some("2")),
                row("locked.bin", 0, false, None),
                row("z.txt", 0, false, Some("4")),
            ],
            ..Inspection::default()
        }
    }

    #[test]
    fn the_arrows_walk_an_archives_files_and_say_which_member_to_preview() {
        let data = files();
        let mut state = State::default();
        state.reset(&data);
        // From nothing highlighted, Down starts at the top: a folder is
        // highlighted, nothing is previewed.
        assert_eq!(state.walk(&data, "step", 1), None);
        assert_eq!(state.selected(), Some(0));
        assert_eq!(state.walk(&data, "step", 1).as_deref(), Some("1"));
        assert_eq!(state.walk(&data, "step", 1).as_deref(), Some("2"));
        // A file that cannot be opened is highlighted, not previewed.
        assert_eq!(state.walk(&data, "step", 1), None);
        assert_eq!(state.selected(), Some(3));
        assert_eq!(state.walk(&data, "step", 1).as_deref(), Some("4"));
        // Nothing past the end.
        assert_eq!(state.walk(&data, "step", 1), None);
        assert_eq!(state.selected(), Some(4));
        // From nothing highlighted, Up starts at the bottom.
        let mut state = State::default();
        state.reset(&data);
        assert_eq!(state.walk(&data, "step", -1).as_deref(), Some("4"));
    }

    #[test]
    fn left_and_right_fold_a_folder_and_lead_in_and_out_of_it() {
        let data = files();
        let mut state = State::default();
        state.reset(&data);
        state.highlight(&data, 2);
        // Left from a file goes up to its folder.
        assert_eq!(state.walk(&data, "fold", -1), None);
        assert_eq!(state.selected(), Some(0));
        // Left on an open folder closes it; again, there is nowhere up.
        assert_eq!(state.walk(&data, "fold", -1), None);
        assert_eq!(state.visible(), [0, 3, 4]);
        assert_eq!(state.walk(&data, "fold", -1), None);
        assert_eq!(state.selected(), Some(0));
        // Right opens it, and goes into it once open.
        assert_eq!(state.walk(&data, "fold", 1), None);
        assert_eq!(state.visible(), [0, 1, 2, 3, 4]);
        assert_eq!(state.walk(&data, "fold", 1).as_deref(), Some("1"));
        // Right on a file does nothing.
        assert_eq!(state.walk(&data, "fold", 1), None);
        assert_eq!(state.selected(), Some(1));
    }

    /// Found by the tags of a file in it, an archive's list opens at that
    /// file (ADR-186), whether the list is shown already or on its way.
    #[test]
    fn an_archives_list_opens_at_the_file_a_search_matched() {
        let data = files();
        let mut state = State::default();
        state.reset(&data);
        state.toggle_collapsed(&data, 0);
        state.open_at_member(Some(&data), "docs/b.txt".into());
        assert_eq!(state.selected(), Some(2));
        assert_eq!(state.visible(), [0, 1, 2, 3, 4], "its folder unfolded");
        // A name that is elsewhere, or only the end of one, is not it.
        for (path, row) in [
            ("z.txt", Some(4)),
            ("docs/z.txt", None),
            ("b.txt", None),
            ("docs", Some(0)),
            ("", None),
        ] {
            assert_eq!(super::row_at(&data.rows, path), row, "{path}");
        }

        let display = Display {
            data: Arc::new(files()),
            ..archive()
        };
        let mut state = State::default();
        state.open_at_member(None, "docs/b.txt".into());
        assert_eq!(state.selected(), None);
        state.arrived(&display, false);
        assert_eq!(state.selected(), Some(2));
        // Once: the next file's list starts at its top.
        state.arrived(&display, false);
        assert_eq!(state.selected(), None);
    }

    #[test]
    fn a_member_opened_is_its_containers_highlighted_row() {
        let data = files();
        let mut state = State::default();
        state.reset(&data);
        state.highlight_target(&data, "2");
        assert_eq!(state.selected(), Some(2));
        // A target no row has leaves the highlight where it was.
        state.highlight_target(&data, "9");
        assert_eq!(state.selected(), Some(2));
    }

    #[test]
    fn find_resumes_after_the_selection_and_reveals_folded_lines() {
        let display = code(
            &[
                "{",
                "  \"Needle\": 1,",
                "  \"items\": [",
                "    \"needle\"",
                "  ]",
                "}",
            ],
            vec![0..5, 2..4],
        );
        assert_eq!(display.find("needle", (0, 0), true), Some((1, 3..9)));
        assert_eq!(display.find("needle", (1, 4), true), Some((3, 5..11)));
        assert_eq!(
            display.find("needle", (3, 6), true),
            Some((1, 3..9)),
            "wraps"
        );
        assert_eq!(display.find("needle", (3, 6), false), None);
        assert_eq!(display.find_back("NEEDLE", (3, 5), true), Some((1, 3..9)));
        assert_eq!(
            display.find_back("needle", (1, 3), true),
            Some((3, 5..11)),
            "back around the end"
        );
        assert_eq!(display.find("absent", (0, 0), true), None);
        assert_eq!(display.find("", (0, 0), true), None);
        let mut state = State::default();
        state.reset(&display.data);
        state.collapse_all(&display.data, true);
        assert_eq!(state.visible(), [0, 5]);
        state.reveal(&display.data, 3);
        assert_eq!(state.selected, Some(3));
        assert_eq!(state.visible(), [0, 1, 2, 3, 4, 5]);
    }

    /// Find ignores case alike in text held once, ASCII, and in text held
    /// folded beside it, the rest: 'İ' folds to two characters, 'ß' stays
    /// itself, and the Kelvin sign folds to an ASCII 'k' that finds an
    /// ASCII "K".
    #[test]
    fn find_ignores_case_in_ascii_text_held_once() {
        use super::*;
        let block = |text: &str| Block {
            text: text.into(),
            ..Block::default()
        };
        let display = Display::new(
            Inspection {
                kind: InspectionKind::Markdown,
                blocks: vec![
                    block("Hello World"),
                    block("Straße und Weg"),
                    block("İstanbul"),
                    block("KELVIN scale"),
                    block("Hello again"),
                ],
                ..Inspection::default()
            },
            &crate::code_preview::CodeTheme::own(false),
        );
        let folded: Vec<bool> = display.folded.iter().map(Option::is_some).collect();
        assert_eq!(folded, [false, true, true, false, false], "ASCII held once");
        let find = |query| display.find(query, (0, 0), false).map(|(i, _)| i);
        assert_eq!(display.find("WORLD", (0, 0), false), Some((0, 6..11)));
        assert_eq!(find("hello"), Some(0));
        assert_eq!(
            display.find("HELLO", (0, 1), false).map(|(i, _)| i),
            Some(4)
        );
        assert_eq!(find("STRASSE"), None, "ß is not two letters to fold");
        assert_eq!(find("STRAßE"), Some(1));
        assert_eq!(find("İSTANBUL"), Some(2));
        assert_eq!(find("istanbul"), None, "İ folds to i and a dot above");
        assert_eq!(find("\u{212A}elvin"), Some(3), "the Kelvin sign is a k");
        assert_eq!(find("ünd"), None, "folded beyond ASCII: never in ASCII");
        assert_eq!(find("hello world!"), None);
        assert!(contains_folded("ABC", ""));
        assert!(!contains_folded("AB", "abc"));
    }

    #[test]
    fn find_goes_from_match_to_match_and_marks_them() {
        let display = code(&["a needle and a Needle", "needle"], Vec::new());
        let mut state = State::default();
        state.reset(&display.data);
        // As F3 and Shift+F3 do: from where the find is, to the match.
        let mut step = |query: &str, back: bool| {
            let top = if back { (usize::MAX, 0) } else { (0, 0) };
            let from = state.find_from(query, back, top);
            let found = if back {
                display.find_back(query, from, true)
            } else {
                display.find(query, from, true)
            };
            let (item, range) = found.unwrap();
            state.selected = Some(item);
            state.sought.as_mut().unwrap().current = Some((item, range.clone()));
            (item, range)
        };
        assert_eq!(step("needle", false), (0, 2..8));
        assert_eq!(step("needle", false), (0, 15..21), "the next in its line");
        assert_eq!(step("NEEDLE", false), (1, 0..6), "the same, in capitals");
        assert_eq!(step("needle", true), (0, 15..21));
        assert_eq!(
            step("need", false),
            (0, 15..19),
            "a new query, from the match it was on"
        );
        // Every match of what it looks for is marked, the one it is on
        // more strongly.
        state.find_from("needle", false, (0, 0));
        state.sought.as_mut().unwrap().current = Some((0, 15..21));
        let sought = state.sought.as_ref().unwrap();
        let block = &display.data.blocks[0];
        assert_eq!(
            sought.marks(block, 0, 0..block.text.len()),
            [(2..8, false), (15..21, true)]
        );
        assert_eq!(
            sought.marks(block, 0, 10..block.text.len()),
            [(15..21, true)]
        );
        assert_eq!(
            sought.marks(block, 1, 0..block.text.len())[1],
            (15..21, false)
        );
    }

    #[test]
    fn folding_above_the_view_keeps_the_line_at_the_top() {
        let lines: Vec<String> = (0..12).map(|i| format!("line {i}")).collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let display = code(&lines, vec![2..6, 8..11]);
        let mut state = State::default();
        state.reset(&display.data);
        // Line 7 at the top of the view (item 0 is the picture).
        state.list.scroll_to(gpui::ListOffset {
            item_ix: 8,
            offset_in_item: px(3.),
        });
        state.toggle_collapsed(&display.data, 2);
        let top = state.list.logical_scroll_top();
        assert_eq!(state.visible[top.item_ix - 1], 7, "still line 7");
        assert_eq!(top.offset_in_item, px(3.));
        // Folding the line on top away lands on the fold that hides it.
        state.toggle_collapsed(&display.data, 2);
        state.list.scroll_to(gpui::ListOffset {
            item_ix: 10,
            offset_in_item: px(0.),
        });
        state.toggle_collapsed(&display.data, 8);
        let top = state.list.logical_scroll_top();
        assert_eq!(state.visible[top.item_ix - 1], 8);
    }

    #[test]
    fn find_in_a_sorted_table_scrolls_to_where_the_row_is_drawn() {
        let rows = ["pear", "apple", "fig", "banana"]
            .into_iter()
            .map(|name| Row {
                cells: vec![name.into()],
                ..Row::default()
            })
            .collect();
        let display = Display::new(
            Inspection {
                kind: InspectionKind::Table,
                columns: vec![Words::as_written("Name")],
                rows,
                ..Inspection::default()
            },
            &crate::code_preview::CodeTheme::own(false),
        );
        let mut state = State {
            sort: Some((0, true)),
            ..State::default()
        };
        state.reset(&display.data);
        assert_eq!(state.visible(), [1, 3, 2, 0]);
        // "pear" is row 0 of the file and drawn last.
        state.reveal(&display.data, 0);
        assert_eq!(state.selected, Some(0));
        assert_eq!(state.list.logical_scroll_top().item_ix, 4);
    }

    #[test]
    fn a_refresh_keeps_the_folds_that_still_exist_and_the_place() {
        let display = code(&["{", "  1", "}", "[", "  2", "]"], vec![0..2, 3..5]);
        let mut state = State::default();
        state.reset(&display.data);
        state.collapse_all(&display.data, true);
        state.list.scroll_to(gpui::ListOffset {
            item_ix: 3,
            offset_in_item: px(0.),
        });
        // The file changed: the second fold is gone.
        let fold = 0..2;
        let changed = code(
            &["{", "  1", "}", "3", "4", "5"],
            std::iter::once(fold).collect(),
        );
        state.arrived(&changed, true);
        assert_eq!(*state.collapsed, BTreeSet::from([0]));
        let top = state.list.logical_scroll_top();
        assert_eq!(state.visible[top.item_ix - 1], 3);
        // Another file starts over.
        state.arrived(&changed, false);
        assert!(state.collapsed.is_empty());
    }

    /// A code view whose folds its grammar finds keeps those closed
    /// through a refresh until its parse comes; a parse without them
    /// forgets them.
    #[test]
    fn a_refresh_keeps_a_grammar_s_folds_closed_until_its_parse_comes() {
        let mut display = code(&["{", "  1", "}", "[", "  2", "]"], Vec::new());
        let with = crate::coloring::Colorer {
            language: Some("json".into()),
            palette: Arc::new(crate::code_preview::Palette::of(
                &crate::code_preview::CodeTheme::own(true),
            )),
            grammar: Some("json".into()),
            outlined: false,
            code: true,
        };
        display.colors = Some(Arc::new(with));
        let mut state = State::default();
        state.reset(&display.data);
        state.collapsed = Arc::new(BTreeSet::from([0, 3]));
        state.arrived(&display, true);
        assert_eq!(*state.collapsed, BTreeSet::from([0, 3]), "until the parse");
        state.colors.parse_failed();
        state.folds_arrived(&display.data);
        assert!(state.collapsed.is_empty(), "no folds came");
        // Without a grammar, a refresh keeps only the inspection's own.
        display.colors = None;
        state.collapsed = Arc::new(BTreeSet::from([0]));
        state.arrived(&display, true);
        assert!(state.collapsed.is_empty());
    }

    #[test]
    fn rows_are_searchable_after_blocks_and_a_book_selects_its_match_on_arrival() {
        let display = archive();
        let item = |found: Option<(usize, std::ops::Range<usize>)>| found.map(|(item, _)| item);
        assert_eq!(item(display.find("zoo's", (0, 0), true)), Some(2));
        assert_eq!(item(display.find("child", (3, 0), false)), Some(5));
        let book = Display::new(
            Inspection {
                kind: InspectionKind::Book,
                position: 3,
                blocks: vec![
                    Block {
                        text: "Chapter".into(),
                        heading: 1,
                        ..Block::default()
                    },
                    Block {
                        text: "The Needle sits here.".into(),
                        ..Block::default()
                    },
                ],
                ..Inspection::default()
            },
            &crate::code_preview::CodeTheme::own(false),
        );
        let mut state = State {
            request: InspectRequest {
                query: Some("NEEDLE".into()),
                ..InspectRequest::default()
            },
            ..State::default()
        };
        state.arrived(&book, false);
        assert_eq!(state.request.offset, 3);
        assert_eq!(state.selected, Some(1));
        state.request.query = None;
        state.arrived(&book, false);
        assert_eq!(state.selected, None);
    }
}
