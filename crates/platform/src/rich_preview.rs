//! Native reading-mode HTML: semantic blocks, inline styles and local images.
//! Scripts, frames and remote resources are never executed or fetched.
//!
//! A page is read for its structure (headings, paragraphs, lists, quotes,
//! code, tables, rules, pictures) and for the part of its own styling that
//! says how text reads (`style`): a publisher's classes carry the italics of
//! most books, and `display: none` hides what the page hides. XHTML is read
//! as XML (`xml`), so a chapter that closes `<title/>` itself is not lost.
//!
//! What a book puts beside its text keeps its place in the reading: a
//! footnote (`epub:type="footnote"`, `role="doc-footnote"`) moves to the end
//! of the page, under a rule, where its link still reaches it; a printed
//! page number (`pagebreak`) is not read into the sentence, but stays a place
//! to link to. Every `id` is a link target of the block it lands in.
mod page;
mod style;
pub(crate) mod xml;

pub use page::{Drawing, page, stated_size};

use std::sync::Arc;

use crate::inspection::{check, limits, read_bounded};
use ego_tree::{NodeId, NodeRef, iter::Edge};
use scraper::{ElementRef, Html, Node, node::Element};
use skwir_core::{
    CancelToken,
    direction::Direction,
    inspection::{Align, Block, BlockKind, Flow, Picture, Run, Script},
    thumbs::Image,
};
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};
pub use style::Parsed;
use style::{Display, Sheets, Style};

/// A page read for its structure.
#[derive(Debug, Default)]
pub struct Page {
    pub blocks: Vec<Block>,
    /// The page went on past its bounds' `blocks` and the rest was left
    /// out: the caller says so in its notice (`inspection::blocks_notice`),
    /// and the page's source shows it whole.
    pub truncated: bool,
    /// The way the page says it reads (`declared`): `dir` on its root,
    /// else on its body. `None` where it says nothing, never told from its
    /// text.
    pub direction: Option<Direction>,
}

/// How a page's markup is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Markup {
    Html,
    /// Read as XML first, as HTML only when it is not well-formed.
    Xhtml,
}

/// What a page names outside itself, resolved by the caller within the
/// page's own bounds: a Markdown file's folder, a book's container, a
/// message's parts.
pub trait Resources {
    /// A picture the page names: decoded now, or named for the view to ask
    /// for when it shows it (`Picture::Later`).
    fn picture(&mut self, src: &str) -> Option<Picture>;
    /// A linked stylesheet's text.
    fn stylesheet(&mut self, _href: &str) -> Option<String> {
        None
    }
    /// A linked stylesheet parsed, its URLs found at `base`: what reads
    /// several pages linking the same sheets keeps them parsed (an EPUB's
    /// chapters); otherwise `stylesheet`'s text, parsed now.
    fn parsed_stylesheet(&mut self, href: &str, base: &str) -> Option<Arc<Parsed>> {
        let css = self.stylesheet(href)?;
        (css.len() <= limits::TEXT_INPUT).then(|| Arc::new(Parsed::new(&css, base)))
    }
    /// A file the page names, as it is (a font, a picture a fixed page
    /// draws), within the same bounds.
    fn file(&mut self, _href: &str) -> Option<Vec<u8>> {
        None
    }
}
/// Pictures decoded with the page by `decode`, at most
/// `limits::EMBEDDED_IMAGES` of them: what cannot be read again later (a
/// message's parts).
pub fn pictures<F: FnMut(&str) -> Option<Image>>(decode: F) -> Pictures<F> {
    Pictures { decode, asked: 0 }
}
pub struct Pictures<F> {
    decode: F,
    asked: usize,
}
impl<F: FnMut(&str) -> Option<Image>> Resources for Pictures<F> {
    fn picture(&mut self, src: &str) -> Option<Picture> {
        if self.asked >= limits::EMBEDDED_IMAGES {
            return None;
        }
        self.asked += 1;
        (self.decode)(src).map(Picture::Ready)
    }
}
/// Pictures as `name` gives them, decoded or for later: the raw HTML of a
/// Markdown document shares the document's own loader.
pub fn named<F: FnMut(&str) -> Option<Picture>>(name: F) -> Named<F> {
    Named(name)
}
pub struct Named<F>(F);
impl<F: FnMut(&str) -> Option<Picture>> Resources for Named<F> {
    fn picture(&mut self, src: &str) -> Option<Picture> {
        (self.0)(src)
    }
}

/// A page on disk: its pictures and stylesheets are read only from its own
/// folder (`local_path`), and its pictures only when they are shown.
pub struct Local<'a> {
    pub base: &'a std::path::Path,
    pub cancel: &'a CancelToken,
}
impl Resources for Local<'_> {
    fn picture(&mut self, src: &str) -> Option<Picture> {
        local_picture(self.base, src, self.cancel)
    }
    fn stylesheet(&mut self, href: &str) -> Option<String> {
        let path = local_path(self.base, href)?;
        let refusal = skwir_core::words!(
            rich_preview_stylesheet_limit = "A stylesheet exceeds the { $size } preview limit",
            size = skwir_core::words::Size(limits::TEXT_INPUT as u64),
            note = "Why a page's stylesheet beside it is not read. size: the largest read (2 MB)."
        );
        let bytes = read_bounded(&path, limits::TEXT_INPUT, refusal, self.cancel).ok()?;
        Some(crate::inspection::decode(&bytes).0.into_owned())
    }
}

/// The page `source`, its blocks within `bounds`.
pub fn html(
    source: &str,
    markup: Markup,
    bounds: limits::Bounds,
    cancel: &CancelToken,
    resources: impl Resources,
) -> anyhow::Result<Page> {
    html_with(source, markup, bounds, cancel, resources, Math::default())
}

/// Where a page's formulas go and how its text's TeX is found, as its
/// caller says (`html_with`): a notebook's output is part of the
/// notebook, whose formulas are typeset in one batch, and JupyterLab's
/// MathJax typesets it, which the output itself does not load.
#[derive(Default)]
pub struct Math<'a> {
    /// The batch the page's formulas join, typeset by its owner with the
    /// rest of its page; none, the page's own, typeset once it is read.
    pub batch: Option<&'a mut crate::math::Pending>,
    /// How its text's TeX is found where its own scripts say nothing.
    pub tex: Option<crate::math::delimited::Rules>,
}

/// [`html`], its formulas where `math` says.
pub fn html_with(
    source: &str,
    markup: Markup,
    bounds: limits::Bounds,
    cancel: &CancelToken,
    mut resources: impl Resources,
    mut math: Math<'_>,
) -> anyhow::Result<Page> {
    let most = bounds.blocks();
    let doc = document(source, markup);
    let direction = declared(&doc);
    let mut sheets = stylesheets(&doc, &mut resources);
    check(cancel)?;
    let Pairs {
        shown,
        drawn,
        maths,
    } = pairs(&doc);
    let mut walk = Walk {
        tex: typesetter(&doc).or(math.tex),
        formulas: math
            .batch
            .as_deref_mut()
            .map(std::mem::take)
            .unwrap_or_default(),
        maths,
        direction,
        ..Walk::default()
    };
    let mut stack: Vec<Context> = vec![Context::default()];
    // A subtree that is not read: hidden, too deep, or a picture. Hidden,
    // the places it names stay where it stood (a printed page's mark a
    // book's style hides): a link to one still lands.
    let mut skip: Option<(NodeId, bool)> = None;
    for (visited, edge) in doc.tree.root().traverse().enumerate() {
        if visited % 256 == 0 {
            check(cancel)?;
        }
        if walk.blocks.len() + walk.notes.len() > most {
            return Ok(walk.page(most, cancel, math.batch));
        }
        match edge {
            Edge::Open(node) => {
                if let Some((_, hidden)) = skip {
                    if hidden && let Some(e) = node.value().as_element() {
                        let parent = stack.last().expect("the root context");
                        walk.anchor(parent, e, node.id());
                    }
                    continue;
                }
                let parent = stack.last().expect("the root context").clone();
                match node.value() {
                    // Between a table's rows and cells, white space is the
                    // source's layout, not a cell's text.
                    Node::Text(text)
                        if text.trim().is_empty()
                            && node
                                .parent()
                                .and_then(|p| p.value().as_element().map(Element::name))
                                .is_some_and(|name| {
                                    matches!(
                                        name,
                                        "table" | "thead" | "tbody" | "tfoot" | "tr" | "colgroup"
                                    )
                                }) => {}
                    Node::Text(_) if drawn.contains(&node.id()) => {}
                    Node::Text(text) => walk.read(&parent, text),
                    Node::Element(e) => {
                        let element = ElementRef::wrap(node).expect("an element");
                        let style = sheets.compute(element, &parent.style);
                        // A drawing of a formula that stands beside it
                        // goes; the formula shows, whatever the page hid.
                        let hidden = (style.display == Display::None
                            && !shown.contains(&node.id()))
                            || drawn.contains(&node.id());
                        if hidden {
                            walk.anchor(&parent, e, node.id());
                            skip = Some((node.id(), true));
                            continue;
                        }
                        // Words hidden from view and there for a screen
                        // reader are said where they stand, not shown (a
                        // formula's copy beside its drawing is shown).
                        if style.unseen && !parent.style.unseen && !shown.contains(&node.id()) {
                            if !parent.unsaid && e.attr("aria-hidden") != Some("true") {
                                walk.unseen(&parent, &words_of(node));
                            }
                            walk.anchor(&parent, e, node.id());
                            skip = Some((node.id(), true));
                            continue;
                        }
                        if stack.len() > limits::HTML_DEPTH
                            || matches!(e.name(), "annotation" | "annotation-xml")
                        {
                            skip = Some((node.id(), false));
                            continue;
                        }
                        // A list's items are numbered as the walk meets
                        // them: counting each one's siblings before it was
                        // quadratic, a list of a million items a hang.
                        let item = if e.name() == "li" {
                            let count =
                                walk.items.entry(node.parent().map(|p| p.id())).or_default();
                            *count = count.saturating_add(1);
                            *count - 1
                        } else {
                            0
                        };
                        let context = parent.enter(node, e, style, item);
                        walk.anchor(&context, e, node.id());
                        if walk.open(&context, node, e, &mut resources) {
                            skip = Some((node.id(), false));
                            continue;
                        }
                        stack.push(context);
                    }
                    _ => {}
                }
            }
            Edge::Close(node) => {
                if skip.is_some_and(|(skipped, _)| skipped == node.id()) {
                    skip = None;
                    continue;
                }
                if skip.is_some() || !node.value().is_element() {
                    continue;
                }
                let context = stack.pop().expect("an open element");
                if node.value().as_element().is_some_and(|e| e.name() == "rt")
                    && !has_child(node.parent(), "rp")
                {
                    walk.push(&context, ")");
                }
            }
        }
    }
    Ok(walk.page(most, cancel, math.batch))
}

/// The way the page `doc` says it reads: `dir` on its root (`<html>`),
/// else on its `<body>`, `ltr` or `rtl` in any case. `auto` (told by its
/// text), another value, and none say nothing; nor does a `dir` deeper in,
/// which says how that part reads, not the page.
fn declared(doc: &Html) -> Option<Direction> {
    let of = |element: ElementRef<'_>| {
        let dir = element.value().attr("dir")?.trim();
        if dir.eq_ignore_ascii_case("rtl") {
            Some(Direction::RightToLeft)
        } else if dir.eq_ignore_ascii_case("ltr") {
            Some(Direction::LeftToRight)
        } else {
            None
        }
    };
    let root = doc.root_element();
    of(root).or_else(|| {
        root.children()
            .filter_map(ElementRef::wrap)
            .find(|element| element.value().name() == "body")
            .and_then(of)
    })
}

/// The page's tree: XHTML read as XML when it is well-formed.
fn document(source: &str, markup: Markup) -> Html {
    match markup {
        Markup::Xhtml => xml::parse(source),
        Markup::Html => None,
    }
    .unwrap_or_else(|| Html::parse_document(source))
}

/// The page's stylesheets in document order: linked ones through
/// `resources`, each with its own folder for the URLs inside it, and
/// `<style>` elements.
fn stylesheets(doc: &Html, resources: &mut impl Resources) -> Sheets {
    let mut sheets = Sheets::new();
    let mut linked = HashSet::new();
    for node in doc.tree.root().descendants() {
        let Some(element) = ElementRef::wrap(node) else {
            continue;
        };
        let e = element.value();
        if e.name.ns == markup5ever::ns!(svg) {
            continue;
        }
        match e.name() {
            "style" => sheets.add(&element.text().collect::<String>(), ""),
            "link"
                if e.attr("rel").is_some_and(|rel| {
                    let mut kinds = rel.split_ascii_whitespace();
                    kinds.clone().any(|k| k.eq_ignore_ascii_case("stylesheet"))
                        && !kinds.any(|k| k.eq_ignore_ascii_case("alternate"))
                }) =>
            {
                // One linked again is read once, none once the CSS read
                // fills what is taken of it.
                if let Some(href) = e.attr("href")
                    && !sheets.full()
                    && linked.insert(href.to_owned())
                {
                    let base = href.split(['#', '?']).next().unwrap_or(href);
                    let base = base.rsplit_once('/').map_or("", |(base, _)| base);
                    if let Some(sheet) = resources.parsed_stylesheet(href, base) {
                        sheets.add_parsed(&sheet);
                    }
                }
            }
            _ => {}
        }
    }
    sheets
}

/// What an open element passes to its content.
// Each flag is an independent piece of the context an element is in (inside
// a `pre`, a `code`, a quote, a note, a page number), not states of one thing.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone)]
struct Context {
    style: Style,
    /// The nearest block, and its style.
    block: Option<NodeId>,
    block_style: Style,
    /// Left indent of the page's own margins, summed over the blocks.
    indent: f32,
    heading: u8,
    /// Inside `pre`: a code box.
    pre: bool,
    code: bool,
    quote: bool,
    /// The nearest block is a `p`: its first block begins a paragraph.
    paragraph: bool,
    /// Inside what the page tells MathJax to leave alone
    /// (`mathjax_ignore`, `tex2jax_ignore`): pandas' tables, where it sets
    /// `display.html.use_mathjax` off.
    untypeset: bool,
    lists: u32,
    /// How the nearest list numbers its items (`None`: bullets), and
    /// where it starts.
    list: Option<(Option<crate::inspection::Numbering>, u32)>,
    /// The nearest list item and its marker.
    item: Option<(NodeId, String)>,
    link: Option<String>,
    /// The link's own name, which a note may link back to.
    link_name: Option<String>,
    language: Option<String>,
    row: Option<NodeId>,
    /// The note the content is part of, and whether it is one that moves to
    /// the end of the page (a footnote) rather than one already there.
    note: Option<NodeId>,
    moved: bool,
    /// The link is a reference to a note.
    reference: bool,
    /// Inside a list of notes, whose items are notes.
    list_of_notes: bool,
    /// A printed page number: kept as a place to link to, never read.
    silent: bool,
    /// Shown and not said: inside what the page tells screen readers to
    /// skip (`aria-hidden="true"`).
    unsaid: bool,
}
impl Default for Context {
    fn default() -> Self {
        Self {
            style: Style::default(),
            block: None,
            block_style: Style::default(),
            indent: 0.,
            heading: 0,
            pre: false,
            code: false,
            quote: false,
            paragraph: false,
            untypeset: false,
            lists: 0,
            list: None,
            item: None,
            link: None,
            link_name: None,
            language: None,
            row: None,
            note: None,
            moved: false,
            reference: false,
            list_of_notes: false,
            silent: false,
            unsaid: false,
        }
    }
}
impl Context {
    /// `item` is the element's place among its list's items, for a `li`.
    fn enter(&self, node: NodeRef<'_, Node>, e: &Element, style: Style, item: u32) -> Self {
        let mut context = self.clone();
        context.style = style;
        let name = e.name();
        context.unsaid |= e.attr("aria-hidden") == Some("true");
        if style.display == Display::Block {
            context.block = Some(node.id());
            context.block_style = style;
            context.paragraph = name == "p";
            // Quotes, lists and tables have a shape of their own; a page's
            // margins on them would indent them twice. The page's own
            // margins around everything are not the text's.
            if !matches!(
                name,
                "html" | "body" | "blockquote" | "ul" | "ol" | "li" | "pre" | "table" | "tr"
            ) {
                context.indent = (context.indent + style.indent).clamp(0., INDENT);
            }
        }
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                context.heading = name.as_bytes()[1] - b'0';
            }
            "pre" => context.pre = true,
            "code" => context.code = true,
            "blockquote" => context.quote = true,
            "ul" | "ol" => {
                context.lists += 1;
                let start = e
                    .attr("start")
                    .and_then(|start| start.parse::<u32>().ok())
                    .unwrap_or(1);
                let numbering = (name == "ol")
                    .then(|| crate::inspection::Numbering::of_html(e.attr("type").unwrap_or("1")));
                context.list = Some((numbering, start));
            }
            "li" => {
                let marker = match context.list {
                    Some((Some(numbering), start)) => {
                        format!("{}.", numbering.number(start.saturating_add(item)))
                    }
                    _ => "•".into(),
                };
                context.item = Some((node.id(), marker));
            }
            "a" => {
                if let Some(href) = e.attr("href") {
                    context.link = Some(href.to_owned());
                    context.link_name = e.id().or_else(|| e.attr("name")).map(str::to_owned);
                    context.reference = false;
                }
            }
            "tr" => context.row = Some(node.id()),
            _ => {}
        }
        // MathJax's classes, as JupyterLab's and MathJax 2's name them.
        for class in e.attr("class").unwrap_or_default().split_ascii_whitespace() {
            match class {
                "mathjax_ignore" | "tex2jax_ignore" => context.untypeset = true,
                "mathjax_process" | "tex2jax_process" => context.untypeset = false,
                _ => {}
            }
        }
        if let Some(language) = e.attr("class").and_then(|c| {
            c.split_whitespace()
                .find_map(|c| c.strip_prefix("language-"))
        }) {
            context.language = Some(language.to_owned());
        }
        let kinds: Vec<&str> = e
            .attr("epub:type")
            .into_iter()
            .chain(e.attr("role"))
            .flat_map(str::split_ascii_whitespace)
            .collect();
        let is = |wanted: &[&str]| kinds.iter().any(|kind| wanted.contains(kind));
        // A footnote leaves the text for the end of the page; an endnote is
        // already where it belongs. Both are notes a reference can open, and
        // so is an item of a list of endnotes that does not say so itself.
        let footnote = is(&["footnote", "note", "doc-footnote"]);
        let endnote =
            is(&["endnote", "rearnote", "doc-endnote"]) || (name == "li" && self.list_of_notes);
        if (footnote || endnote) && self.note.is_none() {
            context.note = Some(node.id());
            context.moved = footnote;
        }
        if is(&["endnotes", "rearnotes", "footnotes", "doc-endnotes"]) {
            context.list_of_notes = true;
        }
        if is(&["noteref", "doc-noteref"]) {
            context.reference = true;
        }
        if is(&["pagebreak", "doc-pagebreak"]) {
            context.silent = true;
        }
        context
    }
}

/// How far a page's margins may indent its text, in ems.
const INDENT: f32 = 8.;

#[derive(Default)]
struct Walk {
    /// The page's formulas, typeset once it is read (`page`).
    formulas: crate::math::Pending,
    /// How the page's own typesetter finds formulas in its text, if it
    /// loads one (`typesetter`).
    tex: Option<crate::math::delimited::Rules>,
    /// The TeX of each MathML element that has one, found once for the
    /// page (`pairs`), taken as it is read.
    maths: HashMap<NodeId, MathTex>,
    blocks: Vec<Block>,
    /// Footnotes, moved to the end of the page.
    notes: Vec<Block>,
    /// The notes of the page in the order they began, which numbers them.
    note_ids: Vec<NodeId>,
    current: Block,
    /// Whether `current` is part of a note, and keeps its spaces.
    current_note: bool,
    current_pre: bool,
    /// The element whose content `current` holds.
    group: Option<NodeId>,
    /// Whether `current` is a table row, and whether its cells so far are
    /// all headers: a row is a header row when every cell is a `th`, so a
    /// body row led by its own header (pandas' row numbers) stays a body
    /// row.
    row: Option<bool>,
    /// Cells opened in the current row.
    cells: usize,
    /// List items that already got their marker: it belongs to the first
    /// block of an item, not to every paragraph inside it.
    marked: HashSet<NodeId>,
    /// How many items each list met so far, by the list's node.
    items: HashMap<Option<NodeId>, u32>,
    /// Link targets waiting for the next block that has content.
    pending: Vec<String>,
    /// SVG drawings rasterized with the page.
    drawn: usize,
    /// The size of each block's text relative to the root, for `page`.
    sizes: Vec<(f32, bool)>,
    note_sizes: Vec<(f32, bool)>,
    current_size: f32,
    /// The way the page says it reads, for the `Page`.
    direction: Option<Direction>,
}
impl Walk {
    /// Whether `current` has anything in it.
    fn filled(&self) -> bool {
        !self.current.text.is_empty() || self.current.picture.is_some()
    }

    /// Content from `context` is about to be added: close the block before
    /// it if it belongs to another one, and describe the block it goes in.
    fn begin(&mut self, context: &Context) {
        if self.group != context.block {
            if self.filled() {
                self.finish();
            }
            self.group = context.block;
            self.row = (context.row.is_some() && context.row == context.block).then_some(true);
            self.cells = 0;
            // The first block of a `p`; the half after a picture in it goes
            // on in the same group.
            self.current.flow = if context.paragraph {
                Flow::Paragraph
            } else {
                Flow::Next
            };
        }
        if !self.filled() {
            self.current.anchors.append(&mut self.pending);
            self.current_note = context.moved;
            self.current_pre = context.pre || context.block_style.pre;
            self.current_size = context.block_style.size;
        }
        let note = context.note.map(|id| {
            let ordinal = self.note_ids.iter().position(|seen| *seen == id);
            u32::try_from(ordinal.unwrap_or_else(|| {
                self.note_ids.push(id);
                self.note_ids.len() - 1
            }))
            .unwrap_or(u32::MAX)
        });
        let block = &mut self.current;
        block.note = note;
        block.heading = context.heading;
        block.code = context.pre;
        block.quote = context.quote;
        block.language.clone_from(&context.language);
        block.align = context.block_style.align;
        block.indent = context.indent;
        if let Some((item, marker)) = &context.item {
            block.list_depth = context.lists.max(1);
            if block.text.is_empty() && block.marker.is_none() && self.marked.insert(*item) {
                block.marker = Some(marker.clone());
            }
        } else {
            block.list_depth = 0;
        }
    }

    /// Close `current`: a table row gets its cells, the ranges between its
    /// tabs, and running text loses the spaces it ended on.
    fn finish(&mut self) {
        let mut block = std::mem::take(&mut self.current);
        if !self.current_pre && block.kind == BlockKind::Text && block.picture.is_none() {
            let end = block.text.trim_end_matches([' ', '\n']).len();
            block.text.truncate(end);
            block.runs.retain_mut(|run| {
                run.range.end = run.range.end.min(end);
                run.range.start < run.range.end
            });
            for (at, _) in &mut block.unseen {
                *at = (*at).min(end);
            }
        }
        if let Some(headers) = self.row.take() {
            let header = headers && self.cells > 0;
            let mut cells = Vec::new();
            let mut start = 0;
            for (index, _) in block.text.match_indices('\t') {
                cells.push(start..index);
                start = index + 1;
            }
            cells.push(start..block.text.len());
            block.kind = BlockKind::TableRow { cells, header };
        }
        let size = (self.current_size, block.heading == 0 && !block.code);
        if self.current_note {
            self.notes.push(block);
            self.note_sizes.push(size);
        } else {
            self.blocks.push(block);
            self.sizes.push(size);
        }
        self.current_note = false;
    }

    /// Record the link targets an element names.
    fn anchor(&mut self, context: &Context, e: &Element, id: NodeId) {
        let names = e
            .id()
            .into_iter()
            .chain(e.attr("name").filter(|_| e.name() == "a"));
        for name in names {
            // Inside a block that has begun, a name is a place in it; one on
            // a block, or before any text, is the block that comes next.
            if context.block != Some(id) && self.group == context.block && self.filled() {
                self.current.anchors.push(name.to_owned());
            } else {
                self.pending.push(name.to_owned());
            }
        }
    }

    fn text(&mut self, context: &Context, text: &str) {
        if context.silent {
            return;
        }
        let pre = context.pre || context.style.pre;
        let text = if pre {
            text.to_owned()
        } else {
            let mut out = String::new();
            let mut space = self.group != context.block
                || self.current.text.is_empty()
                || self.current.text.ends_with([' ', '\n', '\t']);
            // CSS collapses spaces, tabs and line breaks, never a
            // non-breaking space, which is there to be kept.
            for c in text.chars() {
                if matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}') {
                    if !space {
                        out.push(' ');
                        space = true;
                    }
                } else {
                    out.push(c);
                    space = false;
                }
            }
            out
        };
        if text.is_empty() {
            return;
        }
        self.begin(context);
        let start = self.current.text.len();
        self.current.text.push_str(&text);
        self.current.runs.push(Run {
            color: None,
            range: start..self.current.text.len(),
            bold: context.style.bold,
            italic: context.style.italic,
            strikethrough: context.style.strike,
            underline: context.style.underline,
            script: context.style.script,
            small_caps: context.style.small_caps,
            // A link a book marks as a note reference, or one set raised
            // like a note's number, as most books without the marks do.
            note: context.link.is_some()
                && (context.reference || context.style.script == Script::Superscript),
            name: context.link_name.clone(),
            code: context.code,
            link: context.link.clone(),
            found: false,
            drawing: None,
            unsaid: context.unsaid,
        });
    }

    /// Words said where they stand and not shown (`Block::unseen`).
    fn unseen(&mut self, context: &Context, words: &str) {
        if context.silent || words.trim().is_empty() {
            return;
        }
        self.begin(context);
        let at = self.current.text.len();
        self.current.unseen.push((at, words.to_owned()));
    }

    /// A text of the page, its formulas typeset where the page's own
    /// typesetter would have found them (`tex`): never in code, which
    /// MathJax and KaTeX leave alone.
    fn read(&mut self, context: &Context, text: &str) {
        use crate::math::delimited::{self, Taken};
        let Some(rules) = self
            .tex
            .filter(|_| !context.silent && !context.pre && !context.code && !context.untypeset)
            .filter(|_| text.contains(['$', '\\']))
        else {
            return self.text(context, text);
        };
        let (marked, taken) = delimited::take(text, rules);
        if taken.is_empty() {
            return self.text(context, &delimited::unescaped(text, rules));
        }
        for part in delimited::split(&marked) {
            match part.map_err(|number| &taken[number]) {
                Ok(text) => self.text(context, &delimited::unescaped(text, rules)),
                Err(Taken::Formula {
                    tex,
                    display,
                    written,
                }) => match self.formulas.ask(tex, *display, written.clone()) {
                    Some(drawing) => self.formula(context, drawing, *display),
                    None => self.undrawn(context, tex, written, *display),
                },
                Err(Taken::Written(written)) => self.text(context, written),
            }
        }
    }

    /// A formula drawn in its line, in the run's styles there (a link, its
    /// emphasis); `display`, on a line of its own, centered, unless it is
    /// in a table's row, which is one line.
    fn formula(
        &mut self,
        context: &Context,
        drawing: Arc<skwir_core::inspection::Drawing>,
        display: bool,
    ) {
        let run = Run {
            bold: context.style.bold,
            italic: context.style.italic,
            link: context.link.clone(),
            unsaid: context.unsaid,
            ..Run::default()
        };
        self.begin(context);
        if !display || self.row.is_some() {
            self.current.push_drawing(drawing, &run);
            return;
        }
        if self.filled() {
            self.finish();
            self.begin(context);
        }
        self.current.align = Align::Center;
        self.current.push_drawing(drawing, &run);
        self.finish();
    }

    /// A formula not drawn here (without the helper, past the page's
    /// bound): what it was written as, as code, as `Pending::typeset` shows
    /// one the helper refuses; one set apart, the code block of its TeX.
    fn undrawn(&mut self, context: &Context, tex: &str, written: &str, display: bool) {
        if context.silent {
            return;
        }
        self.begin(context);
        if !display || self.row.is_some() {
            let code = Context {
                code: true,
                ..context.clone()
            };
            return self.text(&code, written);
        }
        if self.filled() {
            self.finish();
            self.begin(context);
        }
        self.current.code = true;
        self.current.language = Some("latex".into());
        self.current.text.push_str(tex.trim());
        self.finish();
    }

    /// Text the reader adds around the page's own (a ruby reading's
    /// brackets), in the page's style but outside its runs.
    fn push(&mut self, context: &Context, text: &str) {
        if context.silent {
            return;
        }
        self.begin(context);
        self.current.text.push_str(text);
    }

    /// An element opens. Returns whether its content is already read: a
    /// picture, which is one thing however it is drawn.
    fn open(
        &mut self,
        context: &Context,
        node: NodeRef<'_, Node>,
        e: &Element,
        resources: &mut impl Resources,
    ) -> bool {
        if e.name.ns == markup5ever::ns!(svg) && e.name() == "svg" {
            if !context.silent {
                self.svg(context, node, resources);
            }
            return true;
        }
        if e.name() == "math" {
            // MathML is typeset from the TeX it carries (pandoc's,
            // LaTeXML's, KaTeX's), else from its markup written as TeX, in
            // its line or on one of its own. It reads as the TeX it
            // carries; else as what the page says it reads as (its
            // `alttext`), else as its words: never as TeX the reader wrote
            // from its markup, which only typesets.
            let display = e.attr("display") == Some("block");
            let alt = e
                .attr("alttext")
                .map(str::trim)
                .filter(|alt| !alt.is_empty());
            let tex = self.maths.remove(&node.id());
            if !context.silent
                && let Some(tex) = &tex
                && let Some(drawing) = match tex {
                    MathTex::Carried(tex) => self.formulas.ask(tex, display, written(tex, display)),
                    MathTex::Converted(tex) => {
                        let reads =
                            alt.map_or_else(|| words_of(node).trim().to_owned(), str::to_owned);
                        self.formulas.ask_reading(tex, display, reads)
                    }
                }
            {
                self.formula(context, drawing, display);
                return true;
            }
            // Not drawn: as the page says it reads; else the TeX it
            // carries, as code; else its markup is read, as it reads.
            if let Some(alt) = alt {
                self.text(context, alt);
                return true;
            }
            if let Some(MathTex::Carried(tex)) = &tex {
                self.undrawn(context, tex, &written(tex, display), display);
                return true;
            }
        }
        match e.name() {
            "br" => {
                if !self.current.text.is_empty() && !context.silent {
                    self.begin(context);
                    self.current.text.push('\n');
                }
            }
            // Cells are ranges of the row's text, joined by tabs, as Markdown's
            // are: emphasis and links inside a cell stay ordinary runs. An
            // empty cell is a column too.
            "td" | "th" => {
                if context.row.is_some() && context.row == context.block {
                    self.begin(context);
                    if let Some(header) = self.row.as_mut() {
                        *header &= e.name() == "th";
                    }
                    if self.cells > 0 {
                        self.current.text.push('\t');
                    }
                    self.cells += 1;
                }
            }
            "hr" => {
                if self.filled() {
                    self.finish();
                }
                self.blocks.push(Block {
                    kind: BlockKind::Rule,
                    ..Block::default()
                });
                self.sizes.push((1., false));
            }
            "input" if e.attr("type") == Some("checkbox") => {
                let mark = if e.attr("checked").is_some() {
                    "☑ "
                } else {
                    "☐ "
                };
                self.push(context, mark);
            }
            "img" if !context.silent => {
                let alt = e.attr("alt").unwrap_or_default();
                let picture = e.attr("src").and_then(|src| resources.picture(src));
                self.picture(context, alt, picture);
            }
            "rt" if !has_child(node.parent(), "rp") => self.push(context, "("),
            _ => {}
        }
        false
    }

    /// An SVG picture: the image it frames (a cover page), or the drawing
    /// itself.
    fn svg(&mut self, context: &Context, node: NodeRef<'_, Node>, resources: &mut impl Resources) {
        let framed = node.descendants().find_map(|n| {
            let e = n.value().as_element()?;
            (e.name() == "image")
                .then(|| e.attrs().find(|(name, _)| *name == "href").map(|(_, v)| v))
                .flatten()
        });
        let title = node
            .children()
            .find(|n| n.value().as_element().is_some_and(|e| e.name() == "title"))
            .and_then(ElementRef::wrap)
            .map(|title| title.text().collect::<String>())
            .unwrap_or_default();
        let picture = if let Some(href) = framed {
            resources.picture(href)
        } else if self.drawn < limits::EMBEDDED_IMAGES {
            // A drawing is decoded with the page: it is part of it, with
            // nothing to read again later.
            self.drawn += 1;
            crate::inspection::image(svg_source(node).as_bytes())
                .ok()
                .map(Picture::Ready)
        } else {
            None
        };
        self.picture(context, title.trim(), picture);
    }

    /// A picture ends the block it sits in and keeps its quote and list.
    /// In a table row it stands between the cells before and after it.
    fn picture(&mut self, context: &Context, alt: &str, picture: Option<Picture>) {
        self.begin(context);
        let row = self.row;
        if !self.current.text.is_empty() {
            self.finish();
            self.begin(context);
        }
        self.current.set_picture(picture, alt);
        self.row = None;
        self.finish();
        self.row = row;
    }

    /// The page read, its first `most` blocks, its formulas typeset or
    /// handed back to the `batch` they joined.
    fn page(
        mut self,
        most: usize,
        cancel: &CancelToken,
        batch: Option<&mut crate::math::Pending>,
    ) -> Page {
        if self.filled() {
            self.finish();
        }
        if !self.pending.is_empty()
            && let Some(last) = self.blocks.last_mut()
        {
            last.anchors.append(&mut self.pending);
        }
        if !self.notes.is_empty() {
            self.blocks.push(Block {
                kind: BlockKind::Rule,
                ..Block::default()
            });
            self.sizes.push((1., false));
            self.blocks.append(&mut self.notes);
            self.sizes.append(&mut self.note_sizes);
        }
        sizes(&mut self.blocks, &self.sizes);
        let truncated = self.blocks.len() > most;
        self.blocks.truncate(most);
        let formulas = std::mem::take(&mut self.formulas);
        match batch {
            Some(batch) => *batch = formulas,
            None => formulas.typeset(&mut self.blocks, cancel),
        }
        Page {
            blocks: self.blocks,
            truncated,
            direction: self.direction,
        }
    }
}

/// The rules a page's own typesetter finds formulas in its text by, if it
/// loads one: MathJax (`MathJax`'s script, or its configuration), or KaTeX's
/// auto-render, which typeset the page's TeX in the browser. `$…$` is one
/// only where their configuration says so, as nbconvert's does: neither
/// takes it by default, where prices are written.
fn typesetter(doc: &Html) -> Option<crate::math::delimited::Rules> {
    let mut loads = false;
    let mut dollars = false;
    for node in doc.tree.nodes() {
        let Some(e) = node.value().as_element().filter(|e| e.name() == "script") else {
            continue;
        };
        let src = e.attr("src").unwrap_or_default().to_ascii_lowercase();
        let own: String = node
            .children()
            .filter_map(|child| child.value().as_text().map(|text| &**text))
            .collect();
        loads |= src.contains("mathjax")
            || (src.contains("katex") && src.contains("auto-render"))
            || e.attr("type")
                .is_some_and(|kind| kind.eq_ignore_ascii_case("text/x-mathjax-config"))
            || own.contains("MathJax")
            || own.contains("renderMathInElement");
        // Its configuration, spaces aside: `['$','$']` among MathJax's
        // inline delimiters, `left: "$", right: "$"` among KaTeX's.
        let bare: String = own.chars().filter(|c| !c.is_whitespace()).collect();
        dollars |= [
            "['$','$']",
            "[\"$\",\"$\"]",
            "left:\"$\",right:\"$\"",
            "left:'$',right:'$'",
        ]
        .iter()
        .any(|written| bare.contains(written));
    }
    loads.then(|| crate::math::delimited::mathjax(dollars))
}

/// The words an element holds, as a screen reader reads them: its text, its
/// white space one space each, its scripts and styles left out.
fn words_of(node: NodeRef<'_, Node>) -> String {
    let mut words = String::new();
    let mut space = false;
    for text in node.descendants().filter_map(|child| {
        let script = child
            .parent()
            .and_then(|p| p.value().as_element())
            .is_some_and(|e| matches!(e.name(), "script" | "style" | "template"));
        child.value().as_text().filter(|_| !script)
    }) {
        for letter in text.chars() {
            if letter.is_whitespace() {
                space = true;
            } else {
                if space {
                    words.push(' ');
                    space = false;
                }
                words.push(letter);
            }
        }
    }
    if space {
        words.push(' ');
    }
    words
}

/// A page's formulas set beside a drawing of themselves: MathML that
/// carries its TeX next to a drawing the page tells screen readers to skip
/// (`aria-hidden`), one copy for the ear and one for the eye. KaTeX hides
/// the MathML by its stylesheet and draws its own spans; MathJax 3 draws its
/// glyphs with the MathML after them; Wikipedia hides the MathML
/// (`display: none`) and shows a picture. The reader typesets the TeX
/// whichever copy the page hid, as it draws neither the spans nor a
/// picture it does not fetch; a drawing with no formula beside it (KaTeX's
/// `html` output) stays.
#[derive(Default)]
struct Pairs {
    /// What holds a formula (the `math`, or the element just around it),
    /// shown even where the page hides it.
    shown: HashSet<NodeId>,
    /// The drawings beside them, left out, and the white space between,
    /// which would stand where a drawing went.
    drawn: HashSet<NodeId>,
    /// The TeX of each MathML element that has one (`tex_of`), found here
    /// once for the walk to take.
    maths: HashMap<NodeId, MathTex>,
}

fn pairs(doc: &Html) -> Pairs {
    let mut pairs = Pairs::default();
    let hidden_from_readers = |node: NodeRef<'_, Node>| {
        node.value()
            .as_element()
            .is_some_and(|e| e.attr("aria-hidden") == Some("true"))
    };
    for math in doc.tree.nodes() {
        let is_math = math
            .value()
            .as_element()
            .is_some_and(|e| e.name() == "math");
        let Some(tex) = is_math.then(|| tex_of(math)).flatten() else {
            continue;
        };
        pairs.maths.insert(math.id(), tex);
        let branches =
            std::iter::once(math).chain(math.parent().filter(|p| p.value().is_element()));
        for branch in branches {
            let drawings: Vec<(NodeRef<'_, Node>, Vec<NodeId>)> =
                [beside(branch, false), beside(branch, true)]
                    .into_iter()
                    .flatten()
                    .filter(|(node, _)| hidden_from_readers(*node))
                    .collect();
            if drawings.is_empty() {
                continue;
            }
            pairs.shown.insert(branch.id());
            for (drawing, passed) in drawings {
                pairs.drawn.insert(drawing.id());
                pairs.drawn.extend(passed);
            }
            break;
        }
    }
    pairs
}

/// The element beside `node`, the way `next` goes, past white space and
/// comments, and those it passed.
fn beside(node: NodeRef<'_, Node>, next: bool) -> Option<(NodeRef<'_, Node>, Vec<NodeId>)> {
    let mut at = node;
    let mut passed = Vec::new();
    loop {
        at = if next {
            at.next_sibling()?
        } else {
            at.prev_sibling()?
        };
        match at.value() {
            Node::Element(_) => return Some((at, passed)),
            Node::Text(text) if text.trim().is_empty() => passed.push(at.id()),
            Node::Comment(_) => passed.push(at.id()),
            _ => return None,
        }
    }
}

/// The TeX of a MathML element: the one it carries beside its markup
/// (`<annotation encoding="application/x-tex">`), else its markup written
/// as TeX (`math::mathml`), if every element of it is known.
fn tex_of(math: NodeRef<'_, Node>) -> Option<MathTex> {
    annotated(math)
        .map(MathTex::Carried)
        .or_else(|| crate::math::mathml::tex(math).map(MathTex::Converted))
}

/// The TeX a MathML element is typeset from (`tex_of`).
enum MathTex {
    /// The page's own: what the formula reads as.
    Carried(String),
    /// Its markup written as TeX by the reader, which only typesets: the
    /// formula reads as the page says (its `alttext`) or as its words.
    Converted(String),
}

/// The TeX a MathML element carries beside its markup, if it does.
fn annotated(math: NodeRef<'_, Node>) -> Option<String> {
    let annotation = math.descendants().find(|node| {
        node.value().as_element().is_some_and(|e| {
            e.name() == "annotation"
                && e.attr("encoding").is_some_and(|encoding| {
                    matches!(
                        encoding.to_ascii_lowercase().as_str(),
                        "application/x-tex" | "tex" | "latex"
                    )
                })
        })
    })?;
    let tex: String = annotation
        .descendants()
        .filter_map(|node| node.value().as_text().map(|text| &**text))
        .collect();
    let tex = tex.trim();
    (!tex.is_empty()).then(|| tex.to_owned())
}

/// A formula as its TeX is written in Markdown: what a formula drawn is
/// copied as, and shown as where it cannot be.
fn written(tex: &str, display: bool) -> String {
    if display {
        format!("$${tex}$$")
    } else {
        format!("${tex}$")
    }
}

/// Set each block's `size` relative to the page's body text: the size most of
/// its running text is set in, whatever the page calls it. A book that sets
/// every paragraph at `1.1em` reads at the reader's size; its title page and
/// its small print stay larger and smaller than that.
fn sizes(blocks: &mut [Block], sizes: &[(f32, bool)]) {
    let mut weights: Vec<(f32, usize)> = Vec::new();
    for (block, &(size, running)) in blocks.iter().zip(sizes) {
        if !running {
            continue;
        }
        match weights.iter_mut().find(|(s, _)| (s - size).abs() < 0.01) {
            Some((_, weight)) => *weight += block.text.len(),
            None => weights.push((size, block.text.len())),
        }
    }
    let body = weights
        .iter()
        .max_by_key(|(_, weight)| *weight)
        .map_or(1., |(size, _)| *size);
    for (block, &(size, running)) in blocks.iter_mut().zip(sizes) {
        let scale = (size / body).clamp(0.75, 2.);
        block.size = (running && (scale - 1.).abs() > 0.08).then_some(scale);
    }
}

fn has_child(node: Option<NodeRef<'_, Node>>, name: &str) -> bool {
    node.is_some_and(|node| {
        node.children()
            .any(|n| n.value().as_element().is_some_and(|e| e.name() == name))
    })
}

/// An SVG element written out on its own, for the rasterizer: the namespace
/// its page implied declared, and nothing but local names, which SVG 2 reads
/// (`href` as well as `xlink:href`).
fn svg_source(node: NodeRef<'_, Node>) -> String {
    let mut out = String::new();
    for edge in node.traverse() {
        match edge {
            Edge::Open(n) => match n.value() {
                Node::Element(e) => {
                    let _ = write!(out, "<{}", e.name());
                    if n.id() == node.id() {
                        out.push_str(r#" xmlns="http://www.w3.org/2000/svg""#);
                    }
                    for (name, value) in e.attrs() {
                        if name.contains(':') || name.starts_with("xmlns") {
                            continue;
                        }
                        let _ =
                            write!(out, r#" {name}="{}""#, escape(value).replace('"', "&quot;"));
                    }
                    out.push('>');
                }
                Node::Text(text) => out.push_str(&escape(text)),
                _ => {}
            },
            Edge::Close(n) => {
                if let Some(e) = n.value().as_element() {
                    let _ = write!(out, "</{}>", e.name());
                }
            }
        }
    }
    out
}
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The file a document names, only if it resolves (symlinks included)
/// inside the document's directory.
fn local_path(base: &std::path::Path, href: &str) -> Option<std::path::PathBuf> {
    if href.contains(':') || href.starts_with(['/', '\\']) {
        return None;
    }
    let href = href.split(['#', '?']).next()?;
    let href = percent_encoding::percent_decode_str(href)
        .decode_utf8()
        .ok()?;
    // Decoded, it may name a root or another machine (`%5C%5Cserver`), or
    // climb out of the folder (`../../net/host/a.png`): refused by name.
    // Joined, the first would replace the folder, and canonicalizing
    // either would reach the machine, an automount or a mount that stopped
    // answering before anything checked it was beside the document.
    if href.starts_with(['/', '\\']) {
        return None;
    }
    let named = below(std::path::Path::new(href.as_ref()))?;
    let base = skwir_core::os_path::canonical(base).ok()?;
    let path = skwir_core::os_path::canonical(base.join(named)).ok()?;
    path.starts_with(&base).then_some(path)
}

/// What a relative name names below the folder it is read in, its `.` and
/// `..` taken by name alone, without the filesystem: `None` when it climbs
/// above that folder. Links inside the folder are the caller's to resolve.
fn below(named: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut parts = Vec::new();
    for part in named.components() {
        match part {
            std::path::Component::Normal(part) => parts.push(part),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                parts.pop()?;
            }
            std::path::Component::RootDir | std::path::Component::Prefix(_) => return None,
        }
    }
    Some(parts.iter().collect())
}
/// The file a document's picture `href` names beside it, as `local_image`
/// reads it: looked at alone, as the file it is (ADR-167).
pub fn local_file(base: &std::path::Path, href: &str) -> Option<std::path::PathBuf> {
    local_path(base, href)
}

/// Resolve only local descendants of the document directory, including symlinks.
pub fn local_image(base: &std::path::Path, href: &str, cancel: &CancelToken) -> Option<Image> {
    let path = local_path(base, href)?;
    let refusal = crate::inspection::image_too_large(limits::BINARY_INPUT);
    let bytes = read_bounded(&path, limits::BINARY_INPUT, refusal, cancel).ok()?;
    crate::inspection::image(&bytes).ok()
}
/// What is read first of a picture beside a document for its size
/// (`local_picture`).
const PICTURE_FIRST_BYTES: usize = 4096;

/// A picture beside a document, named for later (`local_image` decodes it
/// by the same `href`) with the size it will be shown at, read from its
/// header.
pub fn local_picture(base: &std::path::Path, href: &str, cancel: &CancelToken) -> Option<Picture> {
    let path = local_path(base, href)?;
    // A photo's size is found by seeking to its frame; another picture's
    // read from its first bytes (where a PNG, a GIF, a WebP or a BMP says
    // it), else from a longer head, else from all of it: a page of three
    // hundred pictures read 256 KB of each.
    let (width, height) = crate::exif::jpeg_size(&path)
        .and_then(|(width, height)| crate::inspection::shown_size(width, height))
        .or_else(|| {
            let first = crate::inspection::read(&path, 0, PICTURE_FIRST_BYTES, cancel).ok()?;
            crate::inspection::picture_size(&first)
                .or_else(|| {
                    if first.len() < PICTURE_FIRST_BYTES {
                        return None;
                    }
                    let head =
                        crate::inspection::read(&path, 0, limits::PICTURE_HEADER, cancel).ok()?;
                    crate::inspection::picture_size(&head)
                })
                .or_else(|| {
                    let refusal = crate::inspection::image_too_large(limits::BINARY_INPUT);
                    let whole = read_bounded(&path, limits::BINARY_INPUT, refusal, cancel).ok()?;
                    crate::inspection::picture_size(&whole)
                })
        })?;
    Some(Picture::Later {
        key: href.to_owned(),
        width,
        height,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::inspection::Align;

    /// A page says which way it reads by `dir` on its root, else on its
    /// body, HTML or XHTML: `rtl` and `ltr` in any case are taken; `auto`,
    /// another value, a part's own `dir`, and a page written in a script
    /// read right to left that says nothing, say nothing.
    #[test]
    fn a_page_says_which_way_it_reads_on_its_root_else_its_body() {
        let cancel = CancelToken::new();
        let read = |source: &str, markup| {
            html(
                source,
                markup,
                limits::Bounds::QUICK,
                &cancel,
                pictures(|_| None),
            )
            .unwrap()
            .direction
        };
        let (rtl, ltr) = (Some(Direction::RightToLeft), Some(Direction::LeftToRight));
        for (source, direction) in [
            (r#"<html dir="rtl"><body><p>Text</p></body></html>"#, rtl),
            (r#"<html><body dir="rtl"><p>Text</p></body></html>"#, rtl),
            (r#"<html dir="auto"><body><p>Text</p></body></html>"#, None),
            (r#"<html dir="RTL"><p>Text</p></html>"#, rtl),
            (
                r#"<html dir="ltr"><body dir="rtl"><p>Text</p></body></html>"#,
                ltr,
            ),
            (
                r#"<html dir="auto"><body dir="rtl"><p>Text</p></body></html>"#,
                rtl,
            ),
            (
                r#"<html dir="sideways"><body><p>Text</p></body></html>"#,
                None,
            ),
            (r#"<html><body><p dir="rtl">Text</p></body></html>"#, None),
            ("<html><body><p>שלום עולם</p></body></html>", None),
            ("<p>Text</p>", None),
        ] {
            assert_eq!(read(source, Markup::Html), direction, "{source}");
        }
        let xhtml = r#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml" dir="rtl"><head><title/></head><body><p>Text</p></body></html>"#;
        assert_eq!(read(xhtml, Markup::Xhtml), rtl);
        let body = xhtml
            .replace(r#" dir="rtl">"#, ">")
            .replace("<body>", r#"<body dir="ltr">"#);
        assert_eq!(read(&body, Markup::Xhtml), ltr);
        // A page cut by its bounds says it all the same.
        let long = format!(
            r#"<html dir="rtl"><body>{}</body></html>"#,
            "<p>Text</p>".repeat(limits::Bounds::QUICK.blocks() + 10)
        );
        let page = html(
            &long,
            Markup::Html,
            limits::Bounds::QUICK,
            &cancel,
            pictures(|_| None),
        )
        .unwrap();
        assert!(page.truncated);
        assert_eq!(page.direction, rtl);
    }

    #[test]
    fn semantic_text_does_not_include_active_content() {
        let blocks=html("<h1>Title</h1><p>A <strong>bold</strong> <a href='https://example.invalid'>link</a></p><script>secret()</script>", Markup::Html, limits::Bounds::QUICK, &CancelToken::new(), pictures(|_|None)).unwrap().blocks;
        assert_eq!(blocks[0].heading, 1);
        assert!(blocks.iter().any(|b| b.runs.iter().any(|r| r.bold)));
        assert!(!blocks.iter().any(|b| b.text.contains("secret")));
    }

    #[test]
    fn lists_tables_rules_and_centring_are_structure_not_typed_characters() {
        use skwir_core::inspection::BlockKind;
        let source = r#"<h1 style="text-align: center">A Title</h1>
            <p><span style="font-style:italic">said</span> and <span style="font-weight: 700">done</span></p>
            <ol start="3"><li>three</li><li><p>four</p><p>still four</p><ul><li>inner</li></ul></li></ol>
            <hr/>
            <table>
              <tr><th>Name</th> <th>Qty</th></tr>
              <tr>
                <td><em>pear</em></td>
                <td>12</td>
              </tr>
            </table>
            <ol type="a" start="2"><li>bee</li></ol><ol type="I"><li>one</li><li>two</li></ol>
            <center><img src="cover.png" alt="Cover"/></center>"#;
        let blocks = html(
            source,
            Markup::Html,
            limits::Bounds::QUICK,
            &CancelToken::new(),
            pictures(|_| None),
        )
        .unwrap()
        .blocks;
        let text: Vec<_> = blocks.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(
            text,
            [
                "A Title",
                "said and done",
                "three",
                "four",
                "still four",
                "inner",
                "",
                "Name\tQty",
                "pear\t12",
                "bee",
                "one",
                "two",
                "Cover"
            ],
            "white space between cells is not theirs"
        );
        assert_eq!(
            [blocks[0].align, blocks[1].align, blocks[12].align],
            [Align::Center, Align::Start, Align::Center]
        );
        let typed: Vec<_> = blocks[9..12].iter().map(|b| b.marker.as_deref()).collect();
        assert_eq!(
            typed,
            [Some("b."), Some("I."), Some("II.")],
            "an ordered list counts as its type says"
        );
        assert!(blocks[1].runs[0].italic && blocks[1].runs.iter().any(|run| run.bold));
        let list: Vec<_> = blocks[2..6]
            .iter()
            .map(|b| (b.list_depth, b.marker.as_deref()))
            .collect();
        assert_eq!(
            list,
            [(1, Some("3.")), (1, Some("4.")), (1, None), (2, Some("•"))],
            "numbered from `start`; a second paragraph of an item has no marker"
        );
        assert_eq!(blocks[6].kind, BlockKind::Rule);
        assert_eq!(
            blocks[7].kind,
            BlockKind::TableRow {
                cells: vec![0..4, 5..8],
                header: true
            }
        );
        assert_eq!(
            blocks[8].kind,
            BlockKind::TableRow {
                cells: vec![0..4, 5..7],
                header: false
            }
        );
        assert!(blocks[8].runs[0].italic, "a cell keeps its emphasis");
    }

    #[test]
    fn embedded_images_stay_bounded() {
        let source = (0..limits::EMBEDDED_IMAGES + 3).fold(String::new(), |mut s, i| {
            use std::fmt::Write;
            let _ = write!(s, "<img src='{i}.png' alt='image {i}'>");
            s
        });
        let mut requested = Vec::new();
        let blocks = html(
            &source,
            Markup::Html,
            limits::Bounds::QUICK,
            &CancelToken::new(),
            pictures(|src| {
                requested.push(src.to_owned());
                None
            }),
        )
        .unwrap()
        .blocks;
        assert_eq!(requested.len(), limits::EMBEDDED_IMAGES);
        assert_eq!(blocks.len(), limits::EMBEDDED_IMAGES + 3);
    }

    #[test]
    fn a_long_page_is_cut_short_not_refused() {
        let paragraphs = |n: usize| "<p>line</p>".repeat(n);
        let whole = html(
            &paragraphs(limits::BLOCKS),
            Markup::Html,
            limits::Bounds::QUICK,
            &CancelToken::new(),
            pictures(|_| None),
        )
        .unwrap();
        assert_eq!(
            (whole.blocks.len(), whole.truncated),
            (limits::BLOCKS, false)
        );
        let long = html(
            &paragraphs(limits::BLOCKS + 5),
            Markup::Html,
            limits::Bounds::QUICK,
            &CancelToken::new(),
            pictures(|_| None),
        )
        .unwrap();
        assert_eq!((long.blocks.len(), long.truncated), (limits::BLOCKS, true));
        // Full preview reads on.
        let all = html(
            &paragraphs(limits::BLOCKS + 5),
            Markup::Html,
            limits::Bounds::WHOLE,
            &CancelToken::new(),
            pictures(|_| None),
        )
        .unwrap();
        assert_eq!(
            (all.blocks.len(), all.truncated),
            (limits::BLOCKS + 5, false)
        );
    }

    /// A `p` begins a paragraph; an item's own words do not.
    #[test]
    fn a_block_says_whether_it_begins_a_paragraph() {
        let blocks = read(
            "<blockquote><p>One.</p><p>Two.</p></blockquote>\
             <ul><li>tight</li><li>items</li></ul><ul><li><p>loose</p></li></ul>",
            Markup::Html,
        );
        let begun: Vec<(&str, bool)> = blocks
            .iter()
            .map(|block| (block.text.as_str(), block.flow == Flow::Paragraph))
            .collect();
        assert_eq!(
            begun,
            [
                ("One.", true),
                ("Two.", true),
                ("tight", false),
                ("items", false),
                ("loose", true)
            ]
        );
    }

    fn read(source: &str, markup: Markup) -> Vec<Block> {
        html(
            source,
            markup,
            limits::Bounds::QUICK,
            &CancelToken::new(),
            pictures(|_| None),
        )
        .unwrap()
        .blocks
    }
    fn texts(blocks: &[Block]) -> Vec<&str> {
        blocks.iter().map(|b| b.text.as_str()).collect()
    }

    /// A book's emphasis and alignment live in its stylesheet's classes, as
    /// Calibre and `InDesign` write them; linked sheets come from the caller.
    #[test]
    fn a_publisher_stylesheet_carries_emphasis_alignment_and_hiding() {
        struct Book;
        impl Resources for Book {
            fn picture(&mut self, _: &str) -> Option<Picture> {
                None
            }
            fn stylesheet(&mut self, href: &str) -> Option<String> {
                (href == "../Styles/style.css").then(|| ".calibre7 { font-weight: bold }".into())
            }
        }
        let source = r#"<html><head><link rel="stylesheet" type="text/css" href="../Styles/style.css"/>
            <style>.calibre5 { font-style: italic } .c { text-align: center } .hide { display: none }
            .u { text-decoration: underline }</style></head>
            <body><p class="c">CHAPTER ONE</p>
            <p class="calibre3">She said <span class="calibre5">never</span> and <span class="calibre7">meant</span> <span class="u">it</span>.</p>
            <p class="hide">hidden</p><p style="display:none">also hidden</p></body></html>"#;
        let blocks = html(
            source,
            Markup::Html,
            limits::Bounds::QUICK,
            &CancelToken::new(),
            Book,
        )
        .unwrap()
        .blocks;
        assert_eq!(
            texts(&blocks),
            ["CHAPTER ONE", "She said never and meant it."]
        );
        assert_eq!(blocks[0].align, Align::Center);
        let styled: Vec<_> = blocks[1]
            .runs
            .iter()
            .map(|r| {
                (
                    &blocks[1].text[r.range.clone()],
                    r.italic,
                    r.bold,
                    r.underline,
                )
            })
            .collect();
        assert_eq!(
            styled,
            [
                ("She said ", false, false, false),
                ("never", true, false, false),
                (" and ", false, false, false),
                ("meant", false, true, false),
                (" ", false, false, false),
                ("it", false, false, true),
                (".", false, false, false),
            ]
        );
    }

    /// XHTML closes `<title/>` itself; read as HTML it would swallow the page.
    #[test]
    fn xhtml_is_read_as_xml_and_falls_back_to_html() {
        let xhtml = r#"<?xml version="1.0" encoding="utf-8"?>
            <html xmlns="http://www.w3.org/1999/xhtml"><head><title/><script src="a.js"/></head>
            <body><p>First&nbsp;paragraph.</p><div class="spacer"/><p>Second.</p></body></html>"#;
        assert_eq!(
            texts(&read(xhtml, Markup::Xhtml)),
            ["First\u{a0}paragraph.", "Second."]
        );
        let broken = "<html><body><p>Unclosed<br><p>Still read.</body></html>";
        assert_eq!(
            texts(&read(broken, Markup::Xhtml)),
            ["Unclosed", "Still read."]
        );
    }

    /// Every `id` is somewhere to land: a section's is its first block, a
    /// word's is the block around it, an old `<a name>` too.
    #[test]
    fn every_id_is_a_link_target() {
        let source = r#"<section id="ch3"><h2>Three</h2><p>Para <span id="p12"></span>with <a name="old"></a>anchors.</p></section>
            <p id="own">Own.</p><span id="end"></span>"#;
        let blocks = read(source, Markup::Html);
        let anchors: Vec<_> = blocks.iter().map(|b| b.anchors.join(" ")).collect();
        assert_eq!(anchors, ["ch3", "p12 old", "own end"]);
    }

    /// A footnote leaves the running text for the end of the page, where its
    /// link reaches it; a printed page number is a target, not a word.
    #[test]
    fn footnotes_move_to_the_end_and_page_numbers_are_not_read() {
        let source = r##"<p>Text with a note<a epub:type="noteref" id="r1" href="#n1">1</a> continues.</p>
            <aside epub:type="footnote" id="n1"><p><a href="#r1">1.</a> The note body.</p></aside>
            <p>Before<span epub:type="pagebreak" id="page_12" title="12">12</span> after.</p>
            <div role="doc-footnote" id="n2">Second note.</div>"##;
        let blocks = read(source, Markup::Html);
        assert_eq!(
            texts(&blocks),
            [
                "Text with a note1 continues.",
                "Before after.",
                "",
                "1. The note body.",
                "Second note."
            ]
        );
        assert_eq!(blocks[1].anchors, ["page_12"]);
        // A mark the book's style hides is a place all the same.
        let hidden = r#"<p>Before<span epub:type="pagebreak" id="page_13" style="display: none"><b id="inner">13</b></span> after.</p>"#;
        let read_hidden = read(hidden, Markup::Html);
        assert_eq!(texts(&read_hidden), ["Before after."]);
        assert_eq!(read_hidden[0].anchors, ["page_13", "inner"]);
        assert_eq!(blocks[2].kind, BlockKind::Rule);
        assert_eq!(blocks[3].anchors, ["n1"]);
        assert_eq!(blocks[0].anchors, ["r1"], "the note's way back");
        assert_eq!(blocks[4].anchors, ["n2"]);
    }

    #[test]
    fn ruby_definitions_and_whitespace_read_as_text() {
        let source = r"<p><ruby>漢字<rt>かんじ</rt></ruby>を読む</p>
            <p><ruby>字<rp>(</rp><rt>じ</rt><rp>)</rp></ruby></p>
            <dl><dt>Term</dt><dd>Definition</dd></dl>
            <p>  one
              <i>two</i>
              three  </p>";
        let blocks = read(source, Markup::Html);
        assert_eq!(
            texts(&blocks),
            [
                "漢字(かんじ)を読む",
                "字(じ)",
                "Term",
                "Definition",
                "one two three"
            ]
        );
        assert!(
            (blocks[3].indent - 2.).abs() < 1e-4,
            "a definition is indented"
        );
    }

    /// A title page set larger than the text stays larger; the size a book
    /// sets all its paragraphs in is the reader's size.
    #[test]
    fn sizes_are_relative_to_the_body_text() {
        let source = r#"<style>body { font-size: 1.1em } p { font-size: 1.1em } p.title { font-size: 2.2em }
            p.small { font-size: 0.88em }</style>
            <p class="title">Title</p><p>Body text that is long enough to be the body.</p>
            <p>More body text in the same size.</p><p class="small">Small print.</p>"#;
        let sizes: Vec<_> = read(source, Markup::Html).iter().map(|b| b.size).collect();
        assert_eq!(sizes[1..3], [None, None]);
        assert!((sizes[0].unwrap() - 2.).abs() < 0.01, "{sizes:?}");
        assert!((sizes[3].unwrap() - 0.8).abs() < 0.01, "{sizes:?}");
    }

    #[test]
    fn empty_cells_keep_their_column_and_pictures_leave_the_row() {
        let source = r#"<table><tr><td></td><td>b</td></tr><tr><td><img src="a.png" alt="A"/></td><td>c</td></tr></table>"#;
        let blocks = read(source, Markup::Html);
        assert_eq!(
            blocks[0].kind,
            BlockKind::TableRow {
                cells: vec![0..0, 1..2],
                header: false
            }
        );
        assert_eq!(blocks[1].kind, BlockKind::Text, "a picture is not a row");
        assert_eq!(blocks[1].text, "A");
    }

    /// A cover page frames its picture in SVG; a drawing is rasterized.
    #[test]
    fn svg_frames_a_picture_or_is_one() {
        let source = r#"<div><svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 600 800"><title>Cover</title><image width="600" height="800" xlink:href="../Images/cover.jpg"/></svg></div>
            <p>Text <svg width="20" height="10" viewBox="0 0 20 10"><rect width="20" height="10" fill="red"/><text>not read</text></svg> after.</p>"#;
        for markup in [Markup::Html, Markup::Xhtml] {
            let mut asked = Vec::new();
            let blocks = html(
                source,
                markup,
                limits::Bounds::QUICK,
                &CancelToken::new(),
                pictures(|src| {
                    asked.push(src.to_owned());
                    Some(Image {
                        width: 1,
                        height: 1,
                        rgba: vec![0; 4].into(),
                    })
                }),
            )
            .unwrap()
            .blocks;
            assert_eq!(asked, ["../Images/cover.jpg"]);
            // The cover's title stands in for it, and it is shown.
            assert_eq!(texts(&blocks), ["", "Text", "", "after."]);
            assert_eq!(blocks[0].alt, "Cover");
            let Some(Picture::Ready(drawing)) = &blocks[2].picture else {
                panic!("the drawing is decoded with the page");
            };
            assert_eq!((drawing.width, drawing.height), (20, 10));
            assert_eq!(&drawing.rgba[..4], &[255, 0, 0, 255]);
        }
    }

    /// A picture beside a document is named with the size it will be
    /// shown at, and decoded only when asked for by that name.
    #[test]
    fn local_pictures_are_named_for_later_at_their_shown_size() {
        let tmp = tempfile::tempdir().unwrap();
        let docs = tmp.path().join("doc's dir");
        std::fs::create_dir_all(&docs).unwrap();
        image::RgbaImage::from_pixel(3200, 800, image::Rgba([9, 9, 9, 255]))
            .save_with_format(docs.join("wide one.png"), image::ImageFormat::Png)
            .unwrap();
        std::fs::write(
            docs.join("drawing.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30"><rect width="40" height="30"/></svg>"#,
        )
        .unwrap();
        let cancel = CancelToken::new();
        let source = r#"<p><img src="wide%20one.png" alt="Wide"/><img src="drawing.svg"/><img src="../outside.png"/></p>"#;
        let blocks = html(
            source,
            Markup::Html,
            limits::Bounds::QUICK,
            &cancel,
            Local {
                base: &docs,
                cancel: &cancel,
            },
        )
        .unwrap()
        .blocks;
        let pictures: Vec<_> = blocks
            .iter()
            .map(|b| match &b.picture {
                Some(Picture::Later { key, width, height }) => {
                    Some((key.as_str(), *width, *height))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            pictures,
            [
                Some(("wide%20one.png", 1600, 400)),
                Some(("drawing.svg", 40, 30)),
                None
            ]
        );
        let decoded = local_image(&docs, "wide%20one.png", &cancel).unwrap();
        assert_eq!(
            (decoded.width, decoded.height),
            (1600, 400),
            "shown as named"
        );
    }

    /// MathML as pandoc writes it: its markup, and its TeX beside it.
    const MATHML: &str = r#"<p>Mass is <math alttext="m"><semantics><mi>m</mi>
        <annotation encoding="application/x-tex">m</annotation></semantics></math>, and
        <math display="block"><semantics><mrow><mi>E</mi><mo>=</mo><mi>m</mi><msup><mi>c</mi><mn>2</mn></msup></mrow>
        <annotation encoding="application/x-tex">E = mc^2</annotation></semantics></math>
        follows.</p><p>Plain <math><mi>x</mi></math> MathML.</p>"#;

    fn use_math_worker(worker: &std::path::Path) {
        // SAFETY: no other thread of this test process reads the environment;
        // nextest runs each test in a process of its own.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var(crate::math::WORKER.variable, worker);
        }
    }

    #[test]
    fn mathml_with_its_tex_is_typeset_in_its_line_or_apart() {
        let Some(worker) = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.join("skwir-math-worker")))
            .filter(|path| path.is_file())
        else {
            eprintln!("skipped: skwir-math-worker is not built");
            return;
        };
        use_math_worker(&worker);
        let blocks = read(MATHML, Markup::Html);
        let said: Vec<_> = blocks
            .iter()
            .map(|block| block.said(0..block.text.len()).into_owned())
            .collect();
        assert_eq!(
            said,
            [
                "Mass is $m$, and",
                "$$E = mc^2$$",
                "follows.",
                "Plain x MathML."
            ],
            "MathML without its TeX is typeset from its markup, and says its words"
        );
        assert_eq!(blocks[1].align, Align::Center);
        assert!(blocks[..2].iter().all(|block| {
            block
                .runs
                .iter()
                .any(|run| run.drawing.as_ref().is_some_and(|d| !d.svg.is_empty()))
        }));
    }

    /// A page that loads MathJax, as nbconvert writes one: its TeX in its
    /// text, `$` among its delimiters by its configuration.
    const MATHJAX: &str = r#"<html><head>
        <script>MathJax = {tex: {inlineMath: [ ['$','$'], ["\\(","\\)"] ]}};</script>
        <script src="https://cdn.jsdelivr.net/npm/mathjax@3/es5/tex-chtml.js"></script>
        </head><body><p>Let $x$ and \(y\) be, and</p><p>$$z = 1$$</p>
        <p>but <code>$c$</code> is code.</p></body></html>"#;

    #[test]
    fn a_page_loading_mathjax_has_its_tex_typeset_where_mathjax_finds_it() {
        let Some(worker) = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.join("skwir-math-worker")))
            .filter(|path| path.is_file())
        else {
            eprintln!("skipped: skwir-math-worker is not built");
            return;
        };
        use_math_worker(&worker);
        let blocks = read(MATHJAX, Markup::Html);
        let said: Vec<_> = blocks
            .iter()
            .map(|block| block.said(0..block.text.len()).into_owned())
            .collect();
        assert_eq!(
            said,
            [
                "Let $x$ and \\(y\\) be, and",
                "$$z = 1$$",
                "but $c$ is code."
            ]
        );
        let drawn = |block: &Block| {
            block
                .runs
                .iter()
                .filter(|run| run.drawing.is_some())
                .count()
        };
        assert_eq!(drawn(&blocks[0]), 2);
        assert_eq!(blocks[1].align, Align::Center);
        assert_eq!(drawn(&blocks[2]), 0, "code is not typeset");
        // A page that loads nothing has its TeX as text.
        let plain = read("<p>Let $x$ and \\(y\\) be.</p>", Markup::Html);
        assert_eq!(plain[0].text, "Let $x$ and \\(y\\) be.");
        // MathJax without `$` among its delimiters: a price is a price.
        let prices = read(
            r#"<script src="mathjax/tex-mml-chtml.js"></script><p>$5 and \(z\) and $10</p>"#,
            Markup::Html,
        );
        assert_eq!(
            prices[0].said(0..prices[0].text.len()),
            "$5 and \\(z\\) and $10"
        );
        assert_eq!(drawn(&prices[0]), 1);
    }

    /// A page read by its caller's rules into its caller's batch, as a
    /// notebook's output is: its `$` formulas found, `\$` a dollar, what
    /// pandas marks `tex2jax_ignore` left alone, and its formulas waiting
    /// for the batch's owner to typeset them.
    #[test]
    fn a_page_read_by_its_caller_s_rules_joins_its_batch() {
        let Some(worker) = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.join("skwir-math-worker")))
            .filter(|path| path.is_file())
        else {
            eprintln!("skipped: skwir-math-worker is not built");
            return;
        };
        use_math_worker(&worker);
        let mut batch = crate::math::Pending::default();
        let mut page = html_with(
            r#"<p>Let $x$ cost \$5.</p><table class="dataframe tex2jax_ignore"><tr><td>$5 and $10</td></tr></table>"#,
            Markup::Html,
            limits::Bounds::QUICK,
            &CancelToken::new(),
            pictures(|_| None),
            Math {
                batch: Some(&mut batch),
                tex: Some(crate::math::delimited::mathjax(true)),
            },
        )
        .unwrap();
        assert_eq!(said(&page.blocks), ["Let $x$ cost $5.", "$5 and $10"]);
        let drawing = |blocks: &[Block]| {
            blocks[0]
                .runs
                .iter()
                .find_map(|run| run.drawing.clone())
                .expect("a formula")
        };
        assert!(drawing(&page.blocks).svg.is_empty(), "left for the batch");
        assert!(page.blocks[1].runs.iter().all(|run| run.drawing.is_none()));
        batch.typeset(&mut page.blocks, &CancelToken::new());
        assert!(drawing(&page.blocks).svg.starts_with(b"<svg"));
    }

    /// Formulas set beside a drawing of themselves, as KaTeX (its MathML,
    /// then its spans), MathJax 3 (its glyphs, then its MathML) and Wikipedia
    /// (its MathML hidden, then a picture) write them; and KaTeX's `html`
    /// output, a drawing with no formula beside it.
    const PAIRS: &str = r#"
        <p>Energy <span class="katex"><span class="katex-mathml"><math><semantics><mrow><mi>E</mi><mo>=</mo><mi>m</mi><msup><mi>c</mi><mn>2</mn></msup></mrow><annotation encoding="application/x-tex">E = mc^2</annotation></semantics></math></span><span class="katex-html" aria-hidden="true"><span class="base"><span class="strut" style="height:0.68em"></span><span class="mord mathnormal">E</span><span class="mrel">=</span><span class="mord mathnormal">m</span><span class="mord"><span class="mord mathnormal">c</span><span class="msupsub">2</span></span></span></span></span> here.</p>
        <p>Then <mjx-container class="MathJax" jax="CHTML"><mjx-math class="MJX-TEX" aria-hidden="true"><mjx-mi>y</mjx-mi></mjx-math><mjx-assistive-mml><math><semantics><mi>y</mi><annotation encoding="application/x-tex">y</annotation></semantics></math></mjx-assistive-mml></mjx-container> too.</p>
        <p>Area <span class="mwe-math-element"><span class="mwe-math-mathml-inline" style="display: none;"><math alttext="{\displaystyle \pi r^{2}}"><semantics><mrow><mi>&#x3C0;</mi></mrow><annotation encoding="application/x-tex">{\displaystyle \pi r^{2}}</annotation></semantics></math></span>
        <img src="https://wikimedia.org/api/rest_v1/media/math/render/svg/0" class="mwe-math-fallback-image-inline" aria-hidden="true" alt="{\displaystyle \pi r^{2}}"></span>.</p>
        <p>Only <span class="katex"><span class="katex-html" aria-hidden="true"><span class="mord mathnormal">x</span></span></span>.</p>"#;

    fn said(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .map(|block| block.said(0..block.text.len()).into_owned())
            .collect()
    }

    #[test]
    fn a_formula_beside_a_drawing_of_itself_is_typeset_once() {
        let Some(worker) = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.join("skwir-math-worker")))
            .filter(|path| path.is_file())
        else {
            eprintln!("skipped: skwir-math-worker is not built");
            return;
        };
        use_math_worker(&worker);
        let blocks = read(PAIRS, Markup::Html);
        assert_eq!(
            said(&blocks),
            [
                "Energy $E = mc^2$ here.",
                "Then $y$ too.",
                "Area ${\\displaystyle \\pi r^{2}}$.",
                "Only .",
            ],
            "KaTeX's `html` output is shown, not said, as KaTeX marks it"
        );
        assert_eq!(blocks[3].copied(0..blocks[3].text.len()), "Only x.");
        let drawn: Vec<usize> = blocks
            .iter()
            .map(|block| {
                block
                    .runs
                    .iter()
                    .filter(|run| run.drawing.is_some())
                    .count()
            })
            .collect();
        assert_eq!(drawn, [1, 1, 1, 0]);
    }

    #[test]
    fn without_its_helper_a_formula_beside_its_drawing_reads_as_its_tex() {
        use_math_worker(std::path::Path::new("/nonexistent/skwir-math-worker"));
        assert_eq!(
            texts(&read(PAIRS, Markup::Html)),
            [
                "Energy $E = mc^2$ here.",
                "Then $y$ too.",
                "Area {\\displaystyle \\pi r^{2}}.",
                "Only x.",
            ]
        );
    }

    /// What a page shows the eye and tells the ear apart: an icon and a
    /// rating's stars shown and not said (`aria-hidden`), a label said and
    /// not shown (visually hidden), one that is both, neither.
    #[test]
    fn what_is_hidden_from_readers_is_shown_and_what_is_hidden_from_view_is_said() {
        let source = r#"<style>.sr-only { position: absolute; width: 1px; height: 1px;
            overflow: hidden; clip: rect(0 0 0 0) }</style>
            <p><i class="icon" aria-hidden="true">✎</i> Edit, rated
            <span aria-hidden="true">★★★★☆</span><span class="sr-only">4 out of 5</span>.
            <span class="sr-only" aria-hidden="true">nothing</span></p>"#;
        let blocks = read(source, Markup::Html);
        assert_eq!(texts(&blocks), ["✎ Edit, rated ★★★★☆."]);
        let block = &blocks[0];
        assert_eq!(block.said(0..block.text.len()), " Edit, rated 4 out of 5.");
        assert_eq!(block.copied(0..block.text.len()), "✎ Edit, rated ★★★★☆.");
    }

    /// MathML as an EPUB writes it, with no TeX beside it: its markup
    /// written as TeX is what the helper typesets.
    #[test]
    fn mathml_without_its_tex_is_typeset_from_its_markup() {
        let Some(worker) = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.join("skwir-math-worker")))
            .filter(|path| path.is_file())
        else {
            eprintln!("skipped: skwir-math-worker is not built");
            return;
        };
        use_math_worker(&worker);
        let source = r#"<p>Roots: <math display="block"><mi>x</mi><mo>=</mo><mfrac><mrow><mo>−</mo><mi>b</mi><mo>±</mo><msqrt><msup><mi>b</mi><mn>2</mn></msup><mo>−</mo><mn>4</mn><mi>a</mi><mi>c</mi></msqrt></mrow><mrow><mn>2</mn><mi>a</mi></mrow></mfrac></math></p>
            <p>and <math alttext="a two by two matrix"><mrow><mo>(</mo><mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr><mtr><mtd><mn>3</mn></mtd><mtd><mn>4</mn></mtd></mtr></mtable><mo>)</mo></mrow></math>.</p>"#;
        let blocks = read(source, Markup::Html);
        let drawn: Vec<_> = blocks
            .iter()
            .flat_map(|block| &block.runs)
            .filter_map(|run| run.drawing.as_ref())
            .collect();
        assert_eq!(drawn.len(), 2, "{:?}", texts(&blocks));
        assert!(drawn.iter().all(|drawing| !drawing.svg.is_empty()));
        assert!(drawn[0].descent > 0.5, "the fraction's denominator below");
        // It reads as its words, or as the page says it reads: never as the
        // TeX written from its markup to typeset it.
        assert_eq!(drawn[0].text, "x=−b±b2−4ac2a");
        assert_eq!(drawn[1].text, "a two by two matrix");
        let said: Vec<String> = blocks
            .iter()
            .map(|block| block.said(0..block.text.len()).into_owned())
            .collect();
        assert!(
            said.iter().any(|said| said == "and a two by two matrix."),
            "{said:?}"
        );
    }

    #[test]
    fn without_its_helper_mathml_reads_as_it_says() {
        /// The text of `block`'s code runs.
        fn code(block: &Block) -> Vec<&str> {
            block
                .runs
                .iter()
                .filter(|run| run.code)
                .map(|run| &block.text[run.range.clone()])
                .collect()
        }
        use_math_worker(std::path::Path::new("/nonexistent/skwir-math-worker"));
        let blocks = read(MATHML, Markup::Html);
        assert!(
            blocks
                .iter()
                .all(|block| block.runs.iter().all(|run| run.drawing.is_none()))
        );
        let text = texts(&blocks).join(" ");
        assert!(text.contains("Mass is m, and"), "{text}");
        assert!(
            text.contains("E = mc^2"),
            "its TeX where it has no alttext: {text}"
        );
        // What is not drawn shows as it was written, as code; set apart,
        // as the code block of its TeX.
        let source = r#"<script>MathJax = {tex: {inlineMath: [['$','$']]}};</script>
            <p>Let $x$ be</p><p>$$y = 1$$</p>
            <p><math><semantics><mi>z</mi><annotation encoding="application/x-tex">z</annotation></semantics></math> and <math alttext="w"><mi>w</mi></math></p>"#;
        let blocks = read(source, Markup::Html);
        let shown: Vec<(&str, bool, Option<&str>)> = blocks
            .iter()
            .map(|block| (block.text.as_str(), block.code, block.language.as_deref()))
            .collect();
        assert_eq!(
            shown,
            [
                ("Let $x$ be", false, None),
                ("y = 1", true, Some("latex")),
                ("$z$ and w", false, None),
            ]
        );
        assert_eq!(code(&blocks[0]), ["$x$"]);
        assert_eq!(code(&blocks[2]), ["$z$"], "an alttext is words, not code");
        // MathML that carries no TeX reads as its words, never as the TeX
        // the reader would typeset it from.
        let square = read(
            "<p>Square <math><msup><mi>x</mi><mn>2</mn></msup></math>.</p>",
            Markup::Html,
        );
        assert_eq!(texts(&square), ["Square x2."]);
    }

    /// A table as pandas writes one: a head row of headers, body rows led
    /// by their own header (the row's number), `vertical-align` on every
    /// cell.
    #[test]
    fn a_row_led_by_its_header_is_a_body_row_and_cells_are_not_raised() {
        use skwir_core::inspection::{BlockKind, Script};
        let source = r#"<style scoped>
                .dataframe tbody tr th { vertical-align: top; }
                .dataframe thead th { text-align: right; }
            </style>
            <table class="dataframe">
              <thead><tr><th></th><th>city</th></tr></thead>
              <tbody><tr><th>0</th><td>Lyon</td></tr></tbody>
            </table>"#;
        let blocks = read(source, Markup::Html);
        let rows: Vec<_> = blocks
            .iter()
            .filter_map(|block| match &block.kind {
                BlockKind::TableRow { header, .. } => Some((block.text.as_str(), *header)),
                _ => None,
            })
            .collect();
        assert_eq!(rows, [("\tcity", true), ("0\tLyon", false)]);
        assert!(
            blocks
                .iter()
                .flat_map(|block| &block.runs)
                .all(|run| run.script == Script::Baseline),
            "a cell's vertical-align places it in the cell"
        );
    }

    /// Note references and exponents are raised, formulas' counts lowered,
    /// and small capitals marked, whether by tag or by class.
    #[test]
    fn scripts_and_small_capitals_are_runs() {
        use skwir_core::inspection::Script;
        let source = r#"<style>.nr { vertical-align: super; font-size: 0.75em }
            .sc { font-variant: small-caps } sup.flat { vertical-align: baseline }</style>
            <p>E = mc<sup>2</sup>, H<sub>2</sub>O, a note<a href="n.xhtml"><span class="nr">3</span></a>,
            <span class="sc">Chapter</span>, <sup>raised <span style="vertical-align: baseline">still</span></sup>,
            <sup class="flat">flat</sup></p>"#;
        let blocks = read(source, Markup::Html);
        let runs: Vec<_> = blocks[0]
            .runs
            .iter()
            .map(|r| (&blocks[0].text[r.range.clone()], r.script, r.small_caps))
            .filter(|(text, _, _)| !text.trim().is_empty() && !text.starts_with(','))
            .collect();
        let find = |wanted: &str| {
            runs.iter()
                .find(|(text, _, _)| text.trim() == wanted)
                .map_or_else(
                    || panic!("no run {wanted}: {runs:?}"),
                    |(_, script, small_caps)| (*script, *small_caps),
                )
        };
        let twos: Vec<_> = runs
            .iter()
            .filter(|(text, _, _)| *text == "2")
            .map(|(_, script, _)| *script)
            .collect();
        assert_eq!(twos, [Script::Superscript, Script::Subscript]);
        assert_eq!(find("3"), (Script::Superscript, false));
        assert_eq!(find("Chapter"), (Script::Baseline, true));
        assert_eq!(
            find("still"),
            (Script::Superscript, false),
            "raised with its parent"
        );
        assert_eq!(
            find("flat"),
            (Script::Baseline, false),
            "a sheet can undo the tag's"
        );
    }

    /// A reference knows it opens a note, and a note's blocks know which
    /// note they are: a footnote, an endnote, an item of a list of notes.
    #[test]
    fn notes_and_their_references() {
        let source = r##"<p>Marked<a epub:type="noteref" href="#n1">1</a>,
            raised<a href="notes.xhtml#n2"><sup>2</sup></a>,
            and a <a href="other.xhtml">plain link</a>.</p>
            <aside epub:type="footnote" id="n1"><p>First para.</p><p>Second para.</p></aside>
            <section epub:type="endnotes"><ol>
              <li id="e1"><p>Endnote one.</p><ul><li>Inside it.</li></ul></li>
              <li id="e2">Endnote two.</li>
            </ol></section>"##;
        let blocks = read(source, Markup::Html);
        let links: Vec<_> = blocks[0]
            .runs
            .iter()
            .filter(|run| run.link.is_some())
            .map(|run| (&blocks[0].text[run.range.clone()], run.note))
            .collect();
        assert_eq!(links, [("1", true), ("2", true), ("plain link", false)]);
        let notes: Vec<_> = blocks.iter().map(|b| (b.text.as_str(), b.note)).collect();
        assert_eq!(
            notes,
            [
                (blocks[0].text.as_str(), None),
                ("Endnote one.", Some(1)),
                ("Inside it.", Some(1)),
                ("Endnote two.", Some(2)),
                ("", None),
                ("First para.", Some(0)),
                ("Second para.", Some(0)),
            ]
        );
    }

    /// A link keeps its own name, by which a note set as plain text links
    /// back to it; an `a` named the old way is named too, and a name around
    /// a link is not the link's.
    #[test]
    fn a_link_keeps_its_own_name() {
        let source = r##"<p>Plain<a href="../Text/notes.xhtml#ftn1" id="bodyftn1">[1]</a>,
            old<a href="#_ftn2" name="_ftnref2"><span>[2]</span></a>,
            <span id="around"><a href="#n3">three</a></span>
            and <a href="other.xhtml">a plain link</a>.</p>"##;
        let blocks = read(source, Markup::Html);
        let links: Vec<_> = blocks[0]
            .runs
            .iter()
            .filter(|run| run.link.is_some())
            .map(|run| {
                (
                    &blocks[0].text[run.range.clone()],
                    run.note,
                    run.name.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            links,
            [
                ("[1]", false, Some("bodyftn1")),
                ("[2]", false, Some("_ftnref2")),
                ("three", false, None),
                ("a plain link", false, None),
            ]
        );
    }

    #[cfg(unix)]
    fn png(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
        let path = dir.join(name);
        image::RgbaImage::from_pixel(1, 1, image::Rgba([9, 9, 9, 255]))
            .save_with_format(&path, image::ImageFormat::Png)
            .unwrap();
        path
    }

    #[test]
    #[cfg(unix)]
    fn local_images_never_leave_the_document_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let docs = tmp.path().join("doc's dir");
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(docs.join("nested")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        png(&docs, "in side.png");
        png(&docs.join("nested"), "deep.png");
        let secret = png(&outside, "secret.png");
        std::os::unix::fs::symlink(&secret, docs.join("escape.png")).unwrap();
        std::os::unix::fs::symlink(&outside, docs.join("dir link")).unwrap();
        std::os::unix::fs::symlink(docs.join("nested/deep.png"), docs.join("alias.png")).unwrap();
        let cancel = CancelToken::new();
        let load = |href: &str| local_image(&docs, href, &cancel).is_some();
        assert!(load("in%20side.png"));
        assert!(load("nested/deep.png?x=1#frag"));
        assert!(load("alias.png"), "symlink inside the directory is fine");
        assert!(load("nested/../in side.png"));
        assert!(!load("escape.png"), "symlink to a file outside");
        assert!(
            !load("dir link/secret.png"),
            "symlink to a directory outside"
        );
        assert!(!load("../outside/secret.png"));
        assert!(
            !load(&secret.to_string_lossy()),
            "absolute paths are rejected"
        );
        assert!(!load("file:///etc/hostname"));
        assert!(!load("https://example.invalid/x.png"));
        assert!(!load("missing.png"));
        // Another machine, however it is written: never reached.
        assert!(local_path(&docs, "\\\\server\\share\\x.png").is_none());
        assert!(local_path(&docs, "%5C%5Cserver%5Cshare%5Cx.png").is_none());
        assert!(local_path(&docs, "%2Fetc%2Fhostname").is_none());
    }

    #[test]
    fn a_name_climbing_out_of_the_folder_is_refused_by_name() {
        let below = |name: &str| below(std::path::Path::new(name));
        let here = |parts: &[&str]| Some(parts.iter().collect::<std::path::PathBuf>());
        assert_eq!(below("nested/../it's here.png"), here(&["it's here.png"]));
        assert_eq!(below("./a/./b/../café.png"), here(&["a", "café.png"]));
        // Refused before anything is resolved on disk: an automount, a
        // mount that stopped answering, are never reached.
        assert_eq!(below("../../net/host/a.png"), None);
        assert_eq!(below("a/../../b.png"), None);
        assert_eq!(below("/net/host/a.png"), None);
    }
}
