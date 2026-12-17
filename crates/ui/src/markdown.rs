//! Reading typography for previewed documents.
//!
//! One place decides how a document reads: body and heading sizes, vertical
//! rhythm, code blocks, quotes, lists, tables and rules. The inspector builds
//! a [`MarkdownStyle`] from the theme and renders every block through it, so a
//! document looks the same wherever it is shown and the numbers only change
//! here. `reading` selects the roomier Markdown layout; without it the style
//! keeps the compact spacing used by source, archives and tables.
//!
//! A block is drawn in one pass: the container carries the spacing, the quote
//! border and the list indent whatever the block holds, and only its middle
//! differs between text, a picture, a code box and a table row. Nothing may
//! return early and skip the frame, or code inside a quote loses its border.
use crate::{inspector_text, theme::Theme};
use gpui::{
    AnyElement, DefiniteLength, FontWeight, Hsla, Pixels, RenderImage, SharedString, WeakEntity,
    div, prelude::*, px,
};
use skwir_core::{
    inspection::{Align, Block, BlockKind, Flow},
    workspace::PaneId,
};
use std::sync::Arc;

/// Heading size relative to the body, indexed by heading level.
const HEADING_SCALE: [f32; 7] = [1., 1.75, 1.4, 1.2, 1., 0.875, 0.85];

#[derive(Clone)]
pub struct MarkdownStyle {
    pub text: Hsla,
    pub text_muted: Hsla,
    pub link: Hsla,
    pub selection_bg: Hsla,
    /// What is selected is written in it, on `selection_bg` (`Chosen`).
    pub selection_text: Hsla,
    pub border: Hsla,
    pub body_size: f32,
    pub line_height: f32,
    /// Padding above and below an ordinary block.
    pub block_spacing: f32,
    /// Padding around what stands apart: a code box, a thematic break.
    pub section_spacing: f32,
    heading_sizes: [f32; 7],
    pub heading_top: f32,
    pub heading_bottom: f32,
    /// Whether the top two heading levels are underlined.
    pub heading_rule: bool,
    pub code_size: f32,
    pub code_padding: f32,
    pub code_bg: Hsla,
    pub inline_code_bg: Hsla,
    pub table_header_bg: Hsla,
    /// The paper the blocks lie on, opaque: a code block's box, inline
    /// code and a table's header tint it (`color::overlay`) and let
    /// through what it lets through (ADR-119).
    pub page: Hsla,
    pub link_underline: bool,
    pub quote_text: Hsla,
    pub quote_border: Hsla,
    pub list_indent: f32,
    /// The least space between a marker and its item's text: a marker
    /// wider than the indent (`1.2.1.`, `1497.`) pushes the text on.
    pub marker_gap: f32,
    /// Space between the text column and the edge of the pane.
    pub page_padding: f32,
    pub marker_color: Hsla,
    /// Where a picture will be, until it is decoded.
    pub placeholder: Hsla,
    /// The widest the text column may be, when reading asks for a measure.
    pub measure: Option<f32>,
    pub reading: bool,
    /// The family the blocks are written in, when not the interface's:
    /// the reading font, for what is read (`Theme::reading_font`).
    pub font: Option<SharedString>,
    /// The found link under the pointer while Ctrl (Cmd) is held: the text
    /// it is drawn in and its range there, drawn and followed as a link
    /// this frame (`links.rs`).
    pub armed_link: Option<(gpui::ElementId, std::ops::Range<usize>)>,
    /// While the preview's corner says where a link leads: where each text
    /// drawn writes its written link under the pointer, for the frame to
    /// confirm it (`links::Under`).
    pub link_under: Option<crate::links::Under>,
    /// While the links in view are labelled: by block, each label at the
    /// start of its link (`links.rs`).
    pub labels: Option<std::rc::Rc<std::collections::HashMap<usize, Vec<(usize, SharedString)>>>>,
    /// A label's fill and its text.
    pub label_fill: Hsla,
    pub label_text: Hsla,
    /// While a find is open: what it marks (`inspector_text::Sought`), in
    /// the theme's `find_*`.
    pub sought: Option<std::rc::Rc<inspector_text::Sought>>,
    pub find_match: Hsla,
    pub find_current: Hsla,
    pub find_current_text: Hsla,
    /// What a code block is drawn with, when not this: its theme's
    /// background, and the tokens of the look `reading.code_appearance`
    /// keeps code in (`code`).
    pub code_look: Option<std::rc::Rc<MarkdownStyle>>,
    /// While the text is read a screen at a time: where each text drew its
    /// lines this frame, for the pager to end a page between two
    /// (`inspector_pages`).
    pub lines: Option<crate::inspector_pages::Texts>,
    /// The document's tables (their columns, worked out on the worker) and
    /// the sideways scroll of each, shared by its rows.
    /// The way the document says it reads (`Inspection::direction`: HTML's
    /// `dir`, a book's page progression): its tables' columns run from the
    /// right where it says right to left, as it is printed
    /// (`print::Job::reads`). Its blocks read each in its own direction
    /// whatever it says.
    pub declared: Option<skwir_core::direction::Direction>,
    pub tables: Option<(
        std::sync::Arc<crate::inspector_rows::Tables>,
        std::rc::Rc<std::cell::RefCell<std::collections::HashMap<usize, gpui::ScrollHandle>>>,
    )>,
    /// Who listens (`Shell::a11y`): only for a screen reader is what a
    /// block says, where it is not what it shows, built (`Block::said`).
    pub listener: Listener,
}

/// Who listens to what the blocks say (`MarkdownStyle::listener`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Listener {
    #[default]
    Nobody,
    ScreenReader,
}

impl Listener {
    /// A screen reader, where one listens (`Shell::a11y`).
    pub fn of(a11y: bool) -> Self {
        if a11y {
            Self::ScreenReader
        } else {
            Self::Nobody
        }
    }
}

/// The widest a reading column may be, in ems of its text, for a
/// `reading.width` choice: `None` is the whole panel. An em holds about
/// two characters of running text, so Comfortable is about 85 a line.
pub fn measure(choice: &str) -> Option<f32> {
    match choice {
        "narrow" => Some(32.),
        "wide" => Some(56.),
        "full" => None,
        _ => Some(42.),
    }
}

impl MarkdownStyle {
    /// `measure` is the reading column's width in ems (`measure`), for a
    /// style that reads.
    pub fn new(theme: &Theme, body_size: f32, reading: bool, measure: Option<f32>) -> Self {
        let heading_sizes = std::array::from_fn(|level| match level {
            0 => body_size,
            _ if reading => body_size * HEADING_SCALE[level],
            _ => body_size + (7 - level) as f32 * 2.,
        });
        Self {
            text: theme.text,
            text_muted: theme.text_muted,
            link: theme.accent_text,
            selection_bg: theme.selection_bg,
            selection_text: theme.selection_text,
            border: theme.border,
            body_size,
            line_height: if reading { 1.5 } else { 1.35 },
            block_spacing: 8.,
            section_spacing: if reading { 16. } else { 8. },
            heading_sizes,
            heading_top: if reading { 20. } else { 8. },
            heading_bottom: 8.,
            heading_rule: reading,
            code_size: (body_size - 2.).max(8.),
            code_padding: if reading { 12. } else { 8. },
            code_bg: theme.code_bg,
            inline_code_bg: theme.code_bg,
            table_header_bg: theme.code_bg,
            page: theme.bg,
            link_underline: reading,
            quote_text: if reading {
                theme.text_muted
            } else {
                theme.text
            },
            quote_border: theme.accent,
            list_indent: if reading { 24. } else { 20. },
            marker_gap: body_size * 0.4,
            page_padding: if reading { 28. } else { 8. },
            marker_color: if reading {
                theme.text_muted
            } else {
                theme.text
            },
            placeholder: theme.surface,
            measure: measure.filter(|_| reading).map(|ems| body_size * ems),
            reading,
            font: None,
            armed_link: None,
            link_under: None,
            labels: None,
            label_fill: theme.accent,
            label_text: theme.on_accent,
            sought: None,
            find_match: theme.find_match,
            find_current: theme.find_current,
            find_current_text: theme.find_current_text,
            code_look: None,
            lines: None,
            declared: None,
            tables: None,
            listener: Listener::Nobody,
        }
    }

    /// This style in the colors of `theme`, a look of its own, its sizes,
    /// measure and links kept: what code in that look is drawn with.
    pub fn drawn_in(&self, theme: &Theme) -> Self {
        Self {
            measure: self.measure,
            armed_link: self.armed_link.clone(),
            link_under: self.link_under.clone(),
            labels: self.labels.clone(),
            sought: self.sought.clone(),
            lines: self.lines.clone(),
            tables: self.tables.clone(),
            listener: self.listener,
            // Its blocks lie on the same page.
            page: self.page,
            ..Self::new(theme, self.body_size, self.reading, None)
        }
    }

    /// What a code block is drawn with (`code_look`).
    pub fn code(&self) -> &Self {
        self.code_look.as_deref().unwrap_or(self)
    }

    pub fn heading_size(&self, level: u8) -> f32 {
        self.heading_sizes[usize::from(level.clamp(1, 6))]
    }
}

/// A block's picture as a row draws it: decoded, still on its way, or
/// `failed` to decode, and the size it is shown at either way.
pub struct Shown<'a> {
    pub image: Option<&'a Arc<RenderImage>>,
    /// What it is drawn on, when it lets the page through and its ink would
    /// not read there (`backdrop::behind`).
    pub backdrop: Option<gpui::Hsla>,
    pub size: (u32, u32),
    pub failed: bool,
    /// What marks it for the keyboard's menu (the Menu key), which hangs
    /// from the picture itself wherever the block places it.
    pub marker: Option<AnyElement>,
}
impl<'a> Shown<'a> {
    /// One decoded with the page, on the page's `bg`.
    pub fn ready(picture: &'a crate::backdrop::Picture, theme: &crate::theme::Theme) -> Self {
        let size = picture.image.size(0);
        Self {
            image: Some(&picture.image),
            backdrop: crate::backdrop::behind(picture.ink, theme.bg, theme),
            size: (
                u32::try_from(size.width.0).unwrap_or(1),
                u32::try_from(size.height.0).unwrap_or(1),
            ),
            failed: false,
            marker: None,
        }
    }
}

/// How a block that flows (a paragraph, an item, a picture, a table's row;
/// not a heading, code or a rule, which keep their own spacing) is set
/// apart from the blocks beside it, read from those blocks alone: by the
/// block spacing above and below, as a paragraph is, but where it goes on
/// the block before it. The rest of a line cut for its length
/// (`Flow::Rest`) goes on its block, a table's row on the row before it,
/// and in reading mode an item of a tight list (one that begins no
/// paragraph) on the item before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edges {
    pub above: Space,
    pub below: Space,
}

/// The space on one side of a block (`Edges`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Space {
    /// None: it goes on the block beside it.
    None,
    /// The block spacing, inside a quotation's bar.
    #[default]
    Inside,
    /// The block spacing, outside a quotation's bar: in reading mode, at
    /// the edge of a list or a quotation (entering or leaving one; a list
    /// nested in a list is its list's).
    Outside,
}

impl Edges {
    /// `block`'s, between `before` and `after`.
    pub fn of(before: Option<&Block>, block: &Block, after: Option<&Block>, reading: bool) -> Self {
        let apart = |one: &Block, next: &Block| {
            one.quote != next.quote || (one.list_depth == 0) != (next.list_depth == 0)
        };
        let row = |block: &Block| matches!(block.kind, BlockKind::TableRow { .. });
        let goes_on = |one: &Block, next: &Block| {
            next.flow == Flow::Rest
                || !apart(one, next)
                    && ((row(one) && row(next))
                        || (reading
                            && one.list_depth > 0
                            && next.marker.is_some()
                            && next.flow != Flow::Paragraph))
        };
        let grouped = reading && (block.list_depth > 0 || block.quote);
        let side = |beside: Option<&Block>,
                    goes: &dyn Fn(&Block) -> bool,
                    edge: &dyn Fn(&Block) -> bool| {
            match beside {
                Some(beside) if goes(beside) => Space::None,
                Some(beside) if !(grouped && edge(beside)) => Space::Inside,
                None if !grouped => Space::Inside,
                _ => Space::Outside,
            }
        };
        Self {
            above: side(before, &|before| goes_on(before, block), &|before| {
                apart(before, block)
            }),
            below: side(after, &|after| goes_on(block, after), &|after| {
                apart(block, after)
            }),
        }
    }
}

/// The direction a block reads in, which lays it out, as a page marking each
/// paragraph `dir="auto"` does (GitHub's Markdown): its text's first strong
/// letter's (`gpui::LayoutDirection::of_text`, UAX #9's P2 and P3). A
/// paragraph, a heading or a list item in Hebrew or Arabic starts at its
/// right in any window, English included: its lines aligned there, its
/// marker, its quotation's bar and its indent on that side. Code reads left
/// to right, as editors keep it, and a table's row runs as the document
/// says it reads (`MarkdownStyle::declared`, left to right where it says
/// nothing; each cell reads in its own, `table_row`). A block
/// with no such letter (digits, a picture alone) reads left to right, as
/// `dir="auto"` has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reads {
    LeftToRight,
    RightToLeft,
}

impl Reads {
    fn of(block: &Block) -> Self {
        if block.code || block.kind != BlockKind::Text {
            return Self::LeftToRight;
        }
        Self::of_text(&block.text)
    }

    fn of_text(text: &str) -> Self {
        match gpui::LayoutDirection::of_text(text) {
            Some(gpui::LayoutDirection::RightToLeft) => Self::RightToLeft,
            _ => Self::LeftToRight,
        }
    }

    /// `element` laid out in this direction: right to left, a row from its
    /// right and its texts at their start there (gpui's `TextAlign::Start`),
    /// as the document's root lays a block out left to right. Every line
    /// of what it holds reads in it too (gpui's `TextDirection`, UAX #9's
    /// HL1), as a page's `dir="auto"` gives each line of a paragraph the
    /// paragraph's direction: a line after a hard break (`<br>`, a
    /// Markdown one) that starts with a letter of the other way keeps the
    /// block's order, never one of its own; the print helper's parley lays
    /// a block out with one base direction alike. A list's marker so, as a
    /// browser lays out a marker (`::marker`, the item's own direction):
    /// "1." beside Hebrew is drawn with its full stop on the left, the
    /// number read first from the right, where a marker read alone (digits
    /// and a stop, no strong letter) would read left to right.
    fn lay_out<E: Styled>(self, element: E) -> E {
        let (layout, text) = match self {
            Self::LeftToRight => (
                gpui::LayoutDirection::LeftToRight,
                gpui::TextDirection::LeftToRight,
            ),
            Self::RightToLeft => (
                gpui::LayoutDirection::RightToLeft,
                gpui::TextDirection::RightToLeft,
            ),
        };
        element
            .layout_direction(layout)
            .text_direction(text)
            .text_align(gpui::TextAlign::Start)
    }

    /// The padding on the block's start: the document's own margin, a
    /// side of the block's, never the window's (`sides`).
    fn pad_start<E: Styled>(self, element: E, length: impl Clone + Into<DefiniteLength>) -> E {
        match self {
            Self::LeftToRight => element.pl(length),
            Self::RightToLeft => element.pr(length),
        }
    }

    /// The padding on the block's end.
    fn pad_end<E: Styled>(self, element: E, length: impl Clone + Into<DefiniteLength>) -> E {
        match self {
            Self::LeftToRight => element.pr(length),
            Self::RightToLeft => element.pl(length),
        }
    }

    /// A bar along the block's start (a quotation's).
    fn bar_at_start<E: Styled>(self, element: E, width: Pixels) -> E {
        match self {
            Self::LeftToRight => element.border_l(width),
            Self::RightToLeft => element.border_r(width),
        }
    }
}

pub fn block(
    block: &Block,
    index: usize,
    edges: Edges,
    picture: Option<Shown<'_>>,
    selection: Option<inspector_text::Selection>,
    style: &MarkdownStyle,
    mono: &SharedString,
    pane: PaneId,
    entity: WeakEntity<crate::shell::Shell>,
) -> AnyElement {
    let id = ("inspect-block", index);
    let reads = Reads::of(block);
    // A block that flows is set apart as a paragraph is, but where it goes
    // on the block before it (`Edges`); in reading mode the space at the
    // edge of a list or a quotation is outside the quotation's bar.
    let flows = block.kind != BlockKind::Rule && block.heading == 0 && !block.code;
    let space = px(style.block_spacing);
    let outside = |side: Space| flows && side == Space::Outside;
    let inside = |side: Space| side == Space::Inside;
    let row = div()
        .id(id)
        .w_full()
        .px(px(style.page_padding))
        .when(outside(edges.above), |row| row.pt(space))
        .when(outside(edges.below), |row| row.pb(space))
        .when_some(style.font.clone(), gpui::Styled::font_family);
    // Inside the page's margins: the block's spacing, and a quotation's bar
    // at the text's start (its left, its right read right to left), running
    // through that spacing to the next block of the quotation.
    let mut frame = div().w_full().min_w_0();
    frame = if block.kind == BlockKind::Rule {
        frame.py(px(style.section_spacing))
    } else if block.heading > 0 {
        frame.pt(px(style.heading_top)).pb(px(style.heading_bottom))
    } else if block.code {
        frame.py(px(style.section_spacing))
    } else {
        frame
            .when(inside(edges.above), |frame| frame.pt(space))
            .when(inside(edges.below), |frame| frame.pb(space))
    };
    if block.quote {
        frame = reads
            .bar_at_start(frame, px(2.))
            .border_color(style.quote_border);
        frame = reads.pad_start(frame, gpui::rems(1.));
    }
    // A picture alone on its line sits on the line's baseline, as a browser
    // sets it: an item's marker beside it lines up with its foot.
    let pictured = picture.is_some() && block.text.is_empty();
    let content = match &block.kind {
        // Only the middle differs: a rule inside a quote or a list item
        // keeps the border and the indent like any other block.
        BlockKind::Rule => div()
            .flex_1()
            .min_w_0()
            .h(px(1.))
            .bg(style.border)
            .into_any_element(),
        BlockKind::TableRow { cells, header } => {
            table_row(block, index, cells, *header, selection, style, pane, entity)
        }
        _ if block.code => {
            let code = code_box(block, index, selection, style, mono, pane, entity);
            // Why the code is not drawn as what it describes (a diagram
            // refused), on one line under it, read after it.
            match &block.not_drawn {
                Some(reason) => div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(code)
                    .child(
                        div()
                            .text_color(style.text_muted)
                            .text_size(px(style.code_size))
                            .child(skwir_platform::diagram::failed(reason).say()),
                    )
                    .into_any_element(),
                None => code,
            }
        }
        BlockKind::Text => match picture {
            None => text_body(block, index, selection, style, pane, entity),
            // A picture is the block's middle, in its item's column; its
            // description is not text of the block (`Block::set_picture`).
            Some(picture) => div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .when(!block.text.is_empty(), |d| {
                    d.child(text_body(
                        block,
                        index,
                        selection,
                        style,
                        pane,
                        entity.clone(),
                    ))
                })
                .child(picture_box(block, index, picture, style, pane, entity))
                .into_any_element(),
        },
    };
    // The document's own margins (a letter, a verse, a definition) indent
    // the whole block, marker included, from its start.
    let indent = block.indent.max(0.) * style.body_size;
    let line = reads.lay_out(
        div()
            .flex()
            .flex_row()
            .items_start()
            .when(pictured, Styled::items_end)
            .w_full()
            .min_w_0(),
    );
    let mut line = reads.pad_start(line, px(indent));
    if block.list_depth > 0 {
        // The marker column is reserved for every block of the item, not only
        // the one that shows the bullet, so an item's later paragraphs, its
        // code and its pictures line up under its first line. It reads in
        // the item's direction, which `line` says (`Reads::lay_out`).
        let marker = div()
            .flex_none()
            .min_w(px(style.list_indent))
            .text_color(style.marker_color)
            .child(block.marker.clone().unwrap_or_default());
        line = reads
            .pad_start(
                line,
                px(indent + style.list_indent * (block.list_depth - 1) as f32),
            )
            .child(reads.pad_end(marker, px(style.marker_gap)));
    }
    row.child(frame.child(line.child(content)))
        .into_any_element()
}

/// The label of block `index`'s picture while the links in view are
/// labelled (Ctrl+Shift+O), at its corner: on the picture, or on a
/// diagram shown as its source.
pub fn picture_label(index: usize, style: &MarkdownStyle) -> Option<AnyElement> {
    let label = style
        .labels
        .as_ref()?
        .get(&index)?
        .iter()
        .find(|(at, _)| *at == crate::links::PICTURE)
        .map(|(_, label)| label.clone())?;
    Some(
        div()
            .absolute()
            .top_1()
            .left_1()
            .px_1()
            .rounded_sm()
            .bg(style.label_fill)
            .text_color(style.label_text)
            .font_weight(FontWeight::BOLD)
            .text_size(px(style.body_size))
            .child(label)
            .into_any_element(),
    )
}

/// A block's picture, where its text would be. One the page centred (a
/// cover, a logo) stays in the middle of its column. Its box is the size it
/// is shown at before it is decoded too, so nothing moves when it arrives,
/// or fails to: the width, no wider than the column, and the height its
/// proportions give.
fn picture_box(
    block: &Block,
    index: usize,
    picture: Shown<'_>,
    style: &MarkdownStyle,
    pane: PaneId,
    entity: WeakEntity<crate::shell::Shell>,
) -> impl IntoElement {
    let (width, height) = picture.size;
    // Its label while the links in view are labelled (Ctrl+Shift+O).
    let label = picture_label(index, style);
    let frame = div()
        .id(("inspect-picture", index))
        .relative()
        .flex_none()
        .w(px(width.max(1) as f32))
        .max_w_full()
        .map(|mut d| {
            d.style().aspect_ratio = Some(width.max(1) as f32 / height.max(1) as f32);
            d
        });
    let frame = match picture.image {
        Some(image) => frame.child(
            gpui::img(image.clone())
                .size_full()
                .when_some(picture.backdrop, gpui::Styled::bg),
        ),
        // One that cannot be decoded says what it stands for, as a
        // browser does.
        None if picture.failed => frame
            .bg(style.placeholder)
            .overflow_hidden()
            .p_2()
            .text_color(style.text_muted)
            .text_size(px(style.body_size))
            .line_height(px(style.body_size * style.line_height))
            .child(block.alt.clone()),
        None => frame.bg(style.placeholder),
    };
    // A screen reader hears a picture as one, by what the page says of it
    // (a diagram by its title, or as a diagram).
    let frame = frame.when(style.listener == Listener::ScreenReader, |frame| {
        let name = match &block.picture {
            _ if !block.alt.is_empty() => block.alt.clone(),
            Some(skwir_core::inspection::Picture::Vector(_)) => skwir_core::words!(
                preview_diagram_said = "Diagram",
                note = "What a screen reader names a diagram drawn in a document preview, where its source gives it no title or description of its own."
            )
            .say(),
            _ => String::new(),
        };
        frame
            .role(gpui::Role::Image)
            .when(!name.is_empty(), |frame| frame.aria_label(name))
    });
    // Looked at alone in the picture viewer, as a picture file is
    // (ADR-167): Escape gives the page back where it was.
    let frame = match block.opens.clone() {
        Some(target) => frame
            .cursor_pointer()
            .on_click(move |_, window, cx| {
                let target = target.clone();
                let _ = entity.update(cx, |shell, cx| {
                    shell.with_pane(pane, |shell| {
                        shell.run(
                            "ui.inspect",
                            serde_json::json!({ "action": "picture", "target": target }),
                            window,
                            cx,
                        );
                    });
                });
            })
            .children(label),
        None => frame,
    };
    let frame = frame.children(picture.marker);
    div()
        .w_full()
        .flex()
        .map(|d| match block.align {
            Align::Start => d,
            Align::Center => d.justify_center(),
            Align::End => d.justify_end(),
        })
        .child(frame)
}

fn text_body(
    block: &Block,
    index: usize,
    selection: Option<inspector_text::Selection>,
    style: &MarkdownStyle,
    pane: PaneId,
    entity: WeakEntity<crate::shell::Shell>,
) -> AnyElement {
    let text = inspector_text::render(block, index, selection, style, pane, entity);
    let mut body = div().flex_1().min_w_0().text_color(style.text);
    if block.heading > 0 {
        let size = style.heading_size(block.heading);
        body = body
            .text_size(px(size))
            .line_height(px(size * 1.25))
            .font_weight(FontWeight::SEMIBOLD);
        if block.heading <= 2 && style.heading_rule {
            body = body.border_b_1().border_color(style.border).pb_1();
        }
    } else {
        // A paragraph the document sets apart by its size (a title page
        // line, small print) keeps that proportion to the body.
        let size = style.body_size * block.size.unwrap_or(1.);
        body = body
            .text_size(px(size))
            .line_height(px(size * style.line_height));
    }
    // At the line's start (its left, its right where the block reads right
    // to left: `Reads`), its middle, or its end.
    body = match block.align {
        Align::Start => body,
        Align::Center => body.text_center(),
        Align::End => body.text_align(gpui::TextAlign::End),
    };
    if block.quote {
        body = body.text_color(style.quote_text);
    }
    body.child(text).into_any_element()
}

fn table_row(
    block: &Block,
    index: usize,
    cells: &[std::ops::Range<usize>],
    header: bool,
    selection: Option<inspector_text::Selection>,
    style: &MarkdownStyle,
    pane: PaneId,
    entity: WeakEntity<crate::shell::Shell>,
) -> AnyElement {
    // Its table's columns, and the scroll its rows share when they need
    // more than the panel: each row lays its cells out alike from them, so
    // the columns line up, and scrolls sideways with the others.
    let table = style.tables.as_ref().and_then(|(tables, scrolls)| {
        let (first, columns) = tables.columns(index)?;
        let scroll = scrolls
            .borrow_mut()
            .entry(first)
            .or_insert_with(gpui::ScrollHandle::new)
            .clone();
        Some((columns.clone(), scroll, tables.ends(index)))
    });
    let em = style.body_size;
    // A cell's padding (`px_2`) and its border.
    let room = 17.;
    // The columns run as the document says it reads: from the right where
    // it says right to left, else from the left.
    let columns = match style.declared {
        Some(skwir_core::direction::Direction::RightToLeft) => Reads::RightToLeft,
        _ => Reads::LeftToRight,
    };
    let mut row = columns
        .lay_out(div())
        .flex()
        .border_b_1()
        .border_color(style.border)
        .when(header, |d| {
            d.font_weight(FontWeight::BOLD)
                .bg(crate::color::overlay(style.page, style.table_header_bg))
        })
        .map(|d| match &table {
            Some((columns, ..)) => d.w_full().min_w(px(
                columns.least_total() * em + room * columns.least.len() as f32
            )),
            None => d.flex_1().min_w_0(),
        });
    // The cells are ranges of the row's own text, so each column draws its
    // stretch of it and keeps the emphasis, code and links written there.
    let id: SharedString = format!("inspection-cell-{index}").into();
    for (column, cell) in cells.iter().enumerate() {
        let width = table.as_ref().and_then(|(columns, ..)| {
            Some((*columns.least.get(column)?, *columns.wanted.get(column)?))
        });
        // The columns run as the document does; a cell's text reads in its
        // own direction, from its right in Hebrew or Arabic (`Reads`).
        let reads = Reads::of_text(block.text.get(cell.clone()).unwrap_or_default());
        row = row.child(
            reads
                .lay_out(div())
                // As wide as its content would have it, sharing what is
                // left or short in that proportion, never narrower than its
                // longest word.
                .map(|d| match width {
                    Some((least, wanted)) => d
                        .flex_basis(px(wanted * em + room))
                        .flex_grow(wanted)
                        .flex_shrink(1.)
                        .min_w(px(least * em + room)),
                    None => d.flex_1().min_w_0(),
                })
                .px_2()
                .py_1()
                .when(column + 1 < cells.len(), |d| {
                    d.border_r_1().border_color(style.border)
                })
                .text_size(px(style.body_size))
                .child(inspector_text::part(
                    block,
                    index,
                    (id.clone(), column).into(),
                    cell.clone(),
                    selection,
                    style,
                    pane,
                    entity.clone(),
                )),
        );
    }
    let Some((_, scroll, last)) = table else {
        return row.into_any_element();
    };
    div()
        .flex_1()
        .min_w_0()
        .relative()
        .child(
            div()
                .id(gpui::ElementId::from((
                    SharedString::from("inspection-table"),
                    index,
                )))
                .w_full()
                .overflow_x_scroll()
                .track_scroll(&scroll)
                .child(row),
        )
        // The table's bar, under its last row, while it is wider than the
        // panel.
        .when(last, |d| {
            d.child(crate::elements::scrollbar::horizontal(
                gpui::ElementId::from((SharedString::from("inspection-table-bar"), index)),
                scroll,
            ))
        })
        .into_any_element()
}

fn code_box(
    block: &Block,
    index: usize,
    selection: Option<inspector_text::Selection>,
    style: &MarkdownStyle,
    mono: &SharedString,
    pane: PaneId,
    entity: WeakEntity<crate::shell::Shell>,
) -> AnyElement {
    let style = style.code();
    let text = inspector_text::render(block, index, selection, style, pane, entity);
    // Its lines left to right whatever letter starts them, as an editor
    // lays code out: an Arabic comment keeps its `//` at its left.
    let mut container = crate::code_preview::reads_as_code(div())
        .flex_1()
        .min_w_0()
        .bg(crate::color::overlay(style.page, style.code_bg))
        .text_color(style.text)
        .rounded_md()
        .border_1()
        .border_color(style.border)
        .p(px(style.code_padding))
        .font_family(mono.clone())
        .text_size(px(style.code_size))
        .line_height(px(style.code_size * style.line_height));
    if let Some(language) = &block.language {
        container = container.child(
            div()
                .pb_1()
                .text_size(px((style.body_size - 4.).max(8.)))
                .text_color(style.text_muted)
                .child(language.clone()),
        );
    }
    container.child(text).into_any_element()
}

#[cfg(test)]
mod reading_width_tests {
    use super::*;

    use Space::{Inside, None as Flush, Outside};

    /// Each block's space above and below, between the blocks beside it.
    fn spaced(blocks: &[Block], reading: bool) -> Vec<(Space, Space)> {
        (0..blocks.len())
            .map(|i| {
                let edges = Edges::of(
                    i.checked_sub(1).map(|before| &blocks[before]),
                    &blocks[i],
                    blocks.get(i + 1),
                    reading,
                );
                (edges.above, edges.below)
            })
            .collect()
    }

    fn item(depth: u32, flow: Flow) -> Block {
        Block {
            list_depth: depth,
            marker: Some("•".into()),
            flow,
            ..Block::default()
        }
    }

    fn paragraph() -> Block {
        Block {
            flow: Flow::Paragraph,
            ..Block::default()
        }
    }

    #[test]
    fn a_tight_list_keeps_together_and_is_set_apart_as_a_whole() {
        let quoted = Block {
            quote: true,
            ..paragraph()
        };
        let blocks = [
            paragraph(),
            item(1, Flow::Next),
            item(2, Flow::Next),
            item(1, Flow::Next),
            quoted.clone(),
            quoted,
            item(1, Flow::Next),
            paragraph(),
        ];
        assert_eq!(
            spaced(&blocks, true),
            [
                (Inside, Inside),
                (Outside, Flush),
                (Flush, Flush),
                (Flush, Outside),
                (Outside, Inside),
                (Inside, Outside),
                (Outside, Outside),
                (Inside, Inside),
            ],
            "a tight list's items together, a nested list its list's; a quotation's \
             paragraphs apart inside its bar, the quotation apart outside it"
        );
    }

    #[test]
    fn a_loose_list_s_items_a_half_a_table_s_rows_and_a_cut_line_are_spaced_as_written() {
        let half = Block {
            list_depth: 1,
            ..Block::default()
        };
        let row = |header| Block {
            kind: BlockKind::TableRow {
                cells: vec![0..0, 0..0],
                header,
            },
            ..Block::default()
        };
        let rest = Block {
            flow: Flow::Rest,
            ..Block::default()
        };
        let blocks = [
            item(1, Flow::Paragraph),
            item(1, Flow::Paragraph),
            half,
            item(1, Flow::Next),
            row(true),
            row(false),
            row(false),
            paragraph(),
            rest,
        ];
        assert_eq!(
            spaced(&blocks, true),
            [
                (Outside, Inside),
                (Inside, Inside),
                (Inside, Flush),
                (Flush, Outside),
                (Inside, Flush),
                (Flush, Flush),
                (Flush, Inside),
                (Inside, Flush),
                (Flush, Inside),
            ],
            "a loose list's items apart, a tight item after a half on it; a table's \
             rows flush; a cut line's rest on its block"
        );
        // Compact, a list's items are spaced too, a table's rows flush.
        assert_eq!(
            spaced(&blocks, false)[2..7],
            [
                (Inside, Inside),
                (Inside, Inside),
                (Inside, Flush),
                (Flush, Flush),
                (Flush, Inside),
            ]
        );
    }

    #[test]
    fn the_reading_column_follows_the_preference_and_the_text_size() {
        let theme = Theme::light();
        let column = |size, choice| MarkdownStyle::new(&theme, size, true, measure(choice)).measure;
        assert_eq!(column(16., "comfortable"), Some(16. * 42.));
        assert_eq!(column(20., "comfortable"), Some(20. * 42.));
        assert!(column(16., "narrow") < column(16., "comfortable"));
        assert!(column(16., "wide") > column(16., "comfortable"));
        assert_eq!(column(16., "full"), None);
        // An unknown value reads as the default.
        assert_eq!(column(16., "other"), column(16., "comfortable"));
        // Only a reading style has a column.
        assert_eq!(
            MarkdownStyle::new(&theme, 16., false, measure("comfortable")).measure,
            None
        );
    }
}

#[cfg(test)]
mod reads_tests {
    use super::*;

    /// A block reads in its text's first strong letter's direction, as a
    /// paragraph marked `dir="auto"` does; code and a table's row left to
    /// right whatever they hold.
    #[test]
    fn a_block_reads_in_its_text_s_direction() {
        let text = |text: &str| Block {
            text: text.into(),
            ..Block::default()
        };
        assert_eq!(Reads::of(&text("שלום, עולם")), Reads::RightToLeft);
        assert_eq!(Reads::of(&text("مرحبا بالعالم")), Reads::RightToLeft);
        assert_eq!(Reads::of(&text("2026 — مرحبا")), Reads::RightToLeft);
        assert_eq!(Reads::of(&text("Hello שלום")), Reads::LeftToRight);
        assert_eq!(Reads::of(&text("Été")), Reads::LeftToRight);
        assert_eq!(Reads::of(&text("2026")), Reads::LeftToRight, "no letter");
        assert_eq!(Reads::of(&text("")), Reads::LeftToRight);
        let code = Block {
            code: true,
            ..text("// שלום")
        };
        assert_eq!(Reads::of(&code), Reads::LeftToRight);
        let row = Block {
            kind: BlockKind::TableRow {
                cells: vec![0..8, 9..10],
                header: false,
            },
            ..text("שלום\tx")
        };
        assert_eq!(Reads::of(&row), Reads::LeftToRight);
        assert_eq!(Reads::of_text(&row.text[0..8]), Reads::RightToLeft);
    }

    /// Every line of a block reads in the block's direction, as each line
    /// of a paragraph marked `dir="auto"` does: one after a hard break that
    /// starts with a letter of the other way is not a paragraph of its
    /// own, which gpui would read in that letter's direction.
    #[test]
    fn every_line_of_a_block_reads_in_its_direction() {
        let text = |text: &str| Block {
            text: text.into(),
            ..Block::default()
        };
        let hebrew_then_latin = text("שלום עולם\nHello, and more");
        let latin_then_hebrew = text("Hello world\nשלום עולם, and more");
        assert_eq!(Reads::of(&hebrew_then_latin), Reads::RightToLeft);
        assert_eq!(Reads::of(&latin_then_hebrew), Reads::LeftToRight);
        let said = |reads: Reads| {
            let mut laid = reads.lay_out(div());
            let style = laid.style();
            (style.text.layout_direction, style.text.text_direction)
        };
        assert_eq!(
            said(Reads::RightToLeft),
            (
                Some(gpui::LayoutDirection::RightToLeft),
                Some(gpui::TextDirection::RightToLeft)
            )
        );
        assert_eq!(
            said(Reads::LeftToRight),
            (
                Some(gpui::LayoutDirection::LeftToRight),
                Some(gpui::TextDirection::LeftToRight)
            )
        );
    }
}
