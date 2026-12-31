//! Theme tokens, chosen from the window appearance and stored as a GPUI global.
//!
//! Every surface draws from these and from the scales below, so a menu, a
//! toast, a dialog and a row agree without anyone comparing hex values:
//!
//! - surfaces: what is read (lists, text, code, tables, bytes, prose) is on
//!   `bg` in `text`; `surface` is chrome (bars, headers, the sidebar, the
//!   letterbox around a picture or a page), told apart from `bg` at
//!   1.08:1 at least (`CHROME`). `code_bg` sets a code block or a
//!   table header apart on `bg`, unless the code theme chosen brings its
//!   own background (`code`, `code_preview::Palette`), `zebra` tints
//!   alternate rows. `picture_backdrop` is behind a picture whose ink,
//!   on nothing, would not read on what it is laid on
//!   (`backdrop::behind`). Code kept in the other look
//!   (`reading.code_appearance`) is drawn with that look's tokens
//!   (`in_look`). `text_muted` is for secondary facts (line numbers,
//!   captions), never for the data. `frame` is the window's ground under
//!   its cards (`cards`, ADR-123), a step under the files' ground: the
//!   desktop's own sidebar color where it names one under `bg`, else the
//!   chrome's own gray in a light look, `CHROME` under `bg` in a dark one,
//!   giving way to the text drawn on it. `bar` is the ground of the bars
//!   (a pane's row and footer, the preview panel's): `surface`, but as
//!   cards in a light look (its chrome under `bg`) `BAR` (1.07:1) under
//!   `bg` towards the frame, which lies far enough under `bg` to leave
//!   the bars `EDGE` (1.025:1) above it at least (`ROOM`). As cards,
//!   each card is outlined on the frame in `card_edge`, the `border` the
//!   lines between areas were drawn in, in either look. `sunken_bg` and
//!   `sunken_bar` are a split's other pane's grounds, a step down
//!   towards the frame.
//! - the window's own grounds: each of the window's areas (the files, the
//!   terminal; a preview's paper or letterbox; the bars, the sidebar, the
//!   tabs, the panel's bars, the dock) paints its ground once,
//!   `window_bg`, `preview_grounds` or `window_bar`, over nothing
//!   else of the window: what is behind the window shows through them as
//!   much as their opacity lets it (`Opacity`). As cards, the frame
//!   (`window_frame`) is painted once around them (`elements::frame`),
//!   and what lies on it (the sidebar, the tabs) paints no ground
//!   (`chrome_ground`), nor do the lines between areas (`lines`). A band laid on an area
//!   (an alternate row, a column's header, a code block, a notice, a bar
//!   a view draws in the files) tints its ground (`on_bg`,
//!   `color::overlay`), as `hover` does, and lets through what the ground
//!   lets through. A part of a bar in a ground of its own (the address
//!   field, the view buttons' group, the tab shown) paints it at the bar's
//!   opacity in a hole of the bar's ground (`elements::ground`). What is
//!   drawn on an area as a thing of its own (a picture, a page, a
//!   selection, a chip) and what is drawn over the window (a menu, a
//!   dialog, Peek, the whole screen) keeps `bg` and `surface`, opaque. A part both draw is handed the
//!   grounds it paints (`Grounds`).
//! - color: the fields of [`Theme`]. `accent_text` is the accent written
//!   as text (a link, a key, what is chosen on `term`); `accent` marks and
//!   fills. State colors are tokens too: `hover`, laid over whatever is
//!   under the pointer on any ground, `selection_*` for what is chosen
//!   (`selection_bg` under it, and everything drawn on it in
//!   `selection_text`, which reads there: `Chosen::chosen`, a ground whose
//!   ink its words, icons, shortcuts and chevrons are drawn in whatever
//!   color they name, or a run of text recolored where only part of it is
//!   chosen; never `text`, a muted icon or the accent left on a desktop's
//!   selection, which may be dark in a light look, or the accent itself;
//!   what is no ink is chosen where it is drawn: a mark drawn as a shape,
//!   a box, a dot, a bar or a ring, in `selection_text`, a box's tick a
//!   fill of `selection_text` with `selection_bg` on it, a picture asked
//!   in `icons::Ink::beside`),
//!   `success`/`warning`/`error` for outcomes, `scrim` behind a dialog,
//!   `stage` behind a picture, a page or a film on the whole screen,
//!   `over_picture` under a pill laid where a picture may lie (a tile's
//!   corner), as see-through as lets `text` read on it whatever the
//!   picture holds, `find_*` for what a find found in text,
//!   `drop_target` under a drag, `on_accent` for text and glyphs on an
//!   `accent` fill, `cached` and `cached_muted` under a progress bar's
//!   fill for what is written and not yet sent, `lanes` for a history's graph (the tags' hues),
//!   `on_tags` for a glyph on a tag's color (a swatch's
//!   check), `handle` for an edge being dragged, `band` and
//!   `band_edge` for the rubber band, `term` behind what the query
//!   understood in the address field (a term's value, the scope's token),
//!   `block_hover` and `block_hover_edge` for a block of the Usage map
//!   pointed at, over any fill, `block_selected` for the ring around a
//!   chosen one, `block_text` for what is written on one, `block_rest` for
//!   a block that stands for several entries (the smaller ones, the
//!   hidden ones), and `block_reclaim` for the line around a block whose
//!   room can be had back (a cache, a trash); its fills are `block`,
//!   `block_age` and `block_kind`, lighter or darker where the desktop
//!   asks for more contrast, so `block_text` reads on them at its ratio.
//!   `map_*` draw a map: its graticule, a track, and a route with the
//!   places and areas of a file; land, water and borders are the offline
//!   background's.
//!   `tags` are the colors a tag can wear, `rating` a rating's stars.
//!   `terminal` is the sixteen ANSI colours a terminal's programs name; its
//!   default text and background are `text` and `bg`.
//!   `border` is the lines between areas and what is drawn over the
//!   window's edge (a menu, a popup), and the frame of a control its
//!   words, icons or fill show already (a button, segments, a dropdown, a
//!   chip); `control_edge` the edge that alone shows where a control is (a
//!   field, a switch's track when off, a slider's track): the desktop's
//!   outline where it names one, which stands to be seen, else `border`.
//!   Do not derive a hover from `border` or `surface` locally.
//! - radius: `rounded_sm` inside controls (segments, menu rows, key caps),
//!   `rounded_md` for controls and rows, `rounded_lg` for panels (menus,
//!   toasts, cards, dialogs), `rounded_xl` for the window's own cards
//!   (`elements::frame`) and the window's corners where skwir draws its
//!   frame (`title_bar`), `rounded_full` for pills and the window's
//!   buttons.
//! - elevation: `shadow_md` for menus and popovers, `shadow_lg` for toasts
//!   and dialogs, `window_shadow` for the window where skwir draws its
//!   frame (`title_bar`, within its margin); nothing else casts a shadow.
//! - fonts: `font` for the interface, `reading_font` for the running text
//!   of what is read, `code_font` for what is read a character at a time
//!   (`fonts.rs`, ADR-073), resolved with the look; what is drawn names
//!   one of them, never a family, and keeps no copy: a tooltip or a
//!   window of its own reads the theme too.
//! - text sizes: each part of the window (the interface, the files,
//!   reading, code) is written at a size of its own, `sizes` (ADR-117,
//!   `sizes.rs`), and drawn in a rem of its own (the window's, a view's
//!   `elements::rem`); every place names one of the sizes there
//!   (`sizes::TextSizes`: `text_body`, `text_small`, `text_title`),
//!   never gpui's scale or a literal.
//! - spacing: multiples of 4 px; rows are 26 px, controls 28 px, bars 42 px
//!   (a pane's row, the sidebar's header, the tab strip: their edges meet),
//!   the gutter between the window's cards 6 px (`frame::GUTTER`, the user's),
//!   at 100 %: a length that holds text is scaled with its part
//!   (`sizes::Scale`).
//!
//! A look is derived (`Theme::derive`, ADR-071) from a few colors, its
//! `Base`: what the desktop's scheme names for that look (Plasma's, a
//! GTK3 theme's: `Desktop::schemes`) or the palette chosen
//! (`palettes.rs`), else skwir's own (`Base::own`) wearing the desktop's
//! accent; either way in the contrast the desktop asks for (`Desktop`,
//! `Theme::of`, `desktop_style`). A scheme is one
//! look's: the other look is skwir's own, and Automatic takes the
//! scheme's look when it has one look's (`Theme::look`). The other
//! grounds and lines (`zebra`, `code_bg`, `hover`,
//! `border`, a derived selection) are `Steps` in Oklab from `bg` towards
//! `text`, tinted by the accent, `hover` as an overlay that shows its step
//! on `bg` (`color::overlay`); the marks of the accent (`band`,
//! `handle`, `chart`, `term`…) are it, fainter. Then the contrast is
//! guarded: text reads at 4.5:1 on every ground it is drawn on (`hover`
//! laid on `bg` and on `surface`), `accent_text` there and on `term`, the
//! accent at 3:1 on `bg` and `surface` (7:1 and 4.5:1 when the desktop
//! asks for more, `Contrast::More`), a color that does not moved in
//! lightness, its hue kept (`color::readable`); text on a fill (the
//! accent, the selection) keeps its side of it, and the fill gives way
//! when no lightness of the text on that side reads (`color::readable_on`):
//! a desktop's white on its middle blue stays white, the accent as far as
//! it stays a mark (`on_mark`). A desktop's selection that is its accent is
//! drawn as the accent, fill and ink (`Base::accent_ink`). A new
//! token is derived here, or kept (`Kept`) when no desktop's colors
//! change what it means; never a literal beside the others.

use gpui::{Global, Hsla, SharedString, WindowAppearance, rgb};
use skwir_platform::mime::Kind;

use crate::color::{self, Oklab};

/// The color tokens every module renders with.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub bg: Hsla,
    pub surface: Hsla,
    /// The window's frame, around and between its cards (`cards`): a step
    /// under the files' ground (`bg`), so a card stands above it in either
    /// look: the desktop's own sidebar color where it names one under
    /// `bg`, else in a light look the chrome's own gray (`surface`), far
    /// enough under `bg` to leave the bars their room (`frame`). The
    /// sidebar and the tabs are drawn on it.
    pub frame: Hsla,
    /// The ground of the bars of the window's areas (a pane's row and
    /// footer, the preview panel's header and toolbar): `surface`, but as
    /// cards (`as_cards`) in a light look, whose chrome lies under `bg`,
    /// the gray `BAR` under `bg` towards the frame (`color::along`), `EDGE`
    /// above the frame at least, so a card's bars stand apart from both.
    pub bar: Hsla,
    /// The grounds of a split's pane commands do not act on, as cards
    /// (`as_cards`): `bg` and `bar` a step down towards `frame`, as far as
    /// the text drawn on them still reads; `bg` and `bar` otherwise.
    pub sunken_bg: Hsla,
    pub sunken_bar: Hsla,
    /// The outline of each card on the frame, as cards (`as_cards`), in
    /// either look, as Dolphin outlines its views: `border`, the color the
    /// lines between areas were drawn in apart by lines (a desktop's own
    /// where it names one), kept `CHROME` apart from the frame at least.
    /// None apart by lines.
    pub card_edge: Option<Hsla>,
    /// A code block, an inline code span or a table header, on `bg`.
    pub code_bg: Hsla,
    /// Alternate rows of a table or of a byte dump, on `bg`.
    pub zebra: Hsla,
    /// Laid over the row or control under the pointer, whatever it is
    /// on (`bg`, `surface`): translucent, it darkens or lightens either
    /// by as much (`color::overlay`). Where it must hide what is under
    /// it, it is laid on its ground (`bg.blend(hover)`).
    pub hover: Hsla,
    /// The ground of a window's button skwir draws (`title_bar`), round as
    /// a desktop's are, translucent as `hover` is; `control_hover` under
    /// the pointer.
    pub control: Hsla,
    pub control_hover: Hsla,
    /// Windows' Close under the pointer (`title_bar`, its caption
    /// buttons), and what is drawn on it: Windows' own, whatever the look.
    pub caption_close: Hsla,
    pub on_caption_close: Hsla,
    /// The lines between areas, a card's edge (`card_edge`), the edge of
    /// what is drawn over the window (a menu, a popup, a dialog), and the
    /// frame of a control known by what it holds: a button, a group of
    /// segments, a chip, a dropdown.
    pub border: Hsla,
    /// The edge that alone shows where a control is: a field, empty until
    /// typed in, a switch's track when off, a slider's track. The
    /// desktop's outline where it names one (3:1, as a field's edge is),
    /// else `border`. Never a button's frame or a group of segments, which
    /// would stand out of the desktop's own (Mandara's, ADR-071).
    pub control_edge: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    /// The accent written as text (a link, a term's key, what is chosen
    /// on `term`): it reads as text does wherever text is drawn, and on
    /// `term`. `accent` itself is a mark and a fill, read at 3:1.
    pub accent_text: Hsla,
    pub selection_bg: Hsla,
    pub selection_text: Hsla,
    pub error: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    /// Dims the window behind a modal dialog.
    pub scrim: Hsla,
    /// Behind a picture, a page or a film shown on the whole screen: black
    /// in either look, as a cinema's or a slide projector's.
    pub stage: Hsla,
    /// A line or row pointed at without being chosen: the line clicked in
    /// the code view, the setting a link named. The selection's ground at
    /// half its opacity, or less where `text` and `text_muted`, drawn on it
    /// as they are, would not read on it laid on `bg` and `surface`.
    pub highlight: Hsla,
    /// An edge that is dragged (the preview panel's side, the dock's top)
    /// under the pointer.
    pub handle: Hsla,
    /// The rubber band sweeping files: its fill and its edge.
    pub band: Hsla,
    pub band_edge: Hsla,
    /// Behind what the query understood in the address field: a term's
    /// value, the scope's token (ADR-098), the depth chosen. A mark of the
    /// accent, as the band is, a little stronger: it is behind text that
    /// reads on it, `text` or `accent_text`.
    pub term: Hsla,
    /// Laid over a picture of a page: selected text, and a search match.
    pub page_selection: Hsla,
    pub page_match: Hsla,
    /// What a find looks for, wherever text holds it (`find_match`), and
    /// the match it is on (`find_current`, its text `find_current_text`,
    /// dark on it in either look), marked as a browser marks them: a word
    /// found in a long line is seen at a glance.
    pub find_match: Hsla,
    pub find_current: Hsla,
    pub find_current_text: Hsla,
    /// A folder, row or place that a drag would drop into: the selection's
    /// ground at 60 %, or less where the text on it would not read, as
    /// `highlight`.
    pub drop_target: Hsla,
    /// Text and glyphs on an `accent` fill: the desktop's ink for it
    /// (`Base::accent_ink`), else white, or dark on a light accent, the one
    /// that reads, else the one that stands out more (`color::ink_on`); the
    /// accent deepens under white rather than the ink turn dark gray, unless
    /// that hides it as a mark (`on_mark`).
    pub on_accent: Hsla,
    /// What is written on a block of the Usage map, over any of its fills
    /// (`block`, `block_age`, `block_kind`).
    pub block_text: Hsla,
    /// The colors a tag wears, in the order of
    /// `skwir_core::metadata::TAG_COLORS` (red, orange, yellow, green, teal,
    /// blue, purple, pink, gray): a tag's dot is one, its chip `tag_fill`
    /// of it.
    pub tags: [Hsla; 9],
    /// The lines of a history's graph of merges, one a lane in turn
    /// (ADR-133, `inspection::GraphRow`): the tags' hues (`hues`), marks
    /// that read on what is read.
    pub lanes: [Hsla; 8],
    /// A glyph drawn on each of `tags` (the check in a swatch chosen):
    /// white, or the darkest of the look, chosen as `on_accent` is
    /// (`color::ink_on`), guarded as a mark is (`Theme::on_tag`).
    pub on_tags: [Hsla; 9],
    /// A rating's stars.
    pub rating: Hsla,
    /// Where a picture will be once it is loaded.
    pub placeholder: Hsla,
    /// Behind a picture whose ink, on nothing, would not read on what it is
    /// laid on: light, so a drawing's dark lines read on the dark look.
    pub picture_backdrop: Hsla,
    /// The ground of a pill laid where a picture may lie (a tile's corner,
    /// `arriving::PillOn::Picture`), under `text`: `bg`, as see-through as
    /// lets `text` read at its ratio whatever the picture holds
    /// (`over_picture`), whole where nothing less does.
    pub over_picture: Hsla,
    /// Bars of a chart; the one under the pointer is `accent`.
    pub chart: Hsla,
    /// Under a progress bar's fill (`accent`), how far a copy into a mount
    /// that sends to its server after wrote: written there, not yet sent
    /// (ADR-113, amended). `cached_muted` under a paused or stopping one's
    /// `text_muted`.
    pub cached: Hsla,
    pub cached_muted: Hsla,
    /// Laid over the Usage map's block under the pointer, and the line
    /// inside its edge.
    pub block_hover: Hsla,
    pub block_hover_edge: Hsla,
    /// The ring around a chosen block of the Usage map, on `bg`.
    pub block_selected: Hsla,
    /// The dashed line inside a block of the Usage map whose room can be
    /// had back, on any fill.
    pub block_reclaim: Hsla,
    /// A block of the Usage map that stands for several entries, under
    /// text in `text`.
    pub block_rest: Hsla,
    /// A map's graticule, on `bg`.
    pub map_grid: Hsla,
    /// A recorded track on a map, and a planned route, places and areas:
    /// told apart at a glance, and from the graticule.
    pub map_track: Hsla,
    pub map_route: Hsla,
    /// What the offline background draws: land, water, and borders.
    pub map_land: Hsla,
    pub map_water: Hsla,
    pub map_border: Hsla,
    /// The ANSI colours, black to white then their bright kin, readable on
    /// `bg`. They are VS Code's defaults for its light and dark themes,
    /// whose backgrounds are close to ours.
    pub terminal: [Hsla; 16],
    pub is_dark: bool,
    /// What this look took from the desktop, which the other look takes
    /// too (`in_look`).
    pub desktop: Desktop,
    /// The colors code is drawn in and their look: skwir's own colors and
    /// look unless the Reading page chooses (`code_preview::CodeTheme`).
    pub code: crate::code_preview::CodeTheme,
    /// The colors a document's diagrams are drawn in
    /// (`reading.diagram_colors`): Mermaid's theme for the look, or these
    /// tokens (`Theme::diagram_look`).
    pub diagrams: skwir_core::inspection::DiagramLook,
    /// The families skwir writes in, by role (`fonts.rs`, ADR-073): the
    /// interface's, the running text of what is read, what is read a
    /// character at a time. Read where it is drawn, never copied.
    pub font: SharedString,
    pub reading_font: SharedString,
    pub code_font: SharedString,
    /// The text size of each part of the window (`sizes.rs`, ADR-117):
    /// read where it is drawn, as the fonts are.
    pub sizes: crate::sizes::Sizes,
    /// How much of the window's own grounds hides what is behind it
    /// (`window_bg`, `window_bar`).
    pub opacity: Opacity,
    /// The window's areas are cards on its frame (`ui.cards`, ADR-123):
    /// the panes, the preview and the terminal rounded and apart, the
    /// sidebar and the tabs on the frame, no lines between them.
    pub cards: bool,
}

/// How opaque the window's own grounds are, from 0 to 1: the files' (`bg`:
/// the files, the terminal), what a preview shows (its paper, `bg`, and
/// its letterbox, `surface`, whatever it shows, Properties beside it),
/// and the chrome's (`surface`: the bars, the sidebar, the tabs, the
/// preview panel's bars, the dock). Whole unless chosen otherwise
/// (`Opacity::chosen`, ADR-119).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opacity {
    pub files: f32,
    pub preview: f32,
    pub interface: f32,
}

impl Default for Opacity {
    fn default() -> Self {
        Opacity {
            files: 1.,
            preview: 1.,
            interface: 1.,
        }
    }
}

/// The grounds a preview's parts paint: the paper what is read is on
/// (`read`), the letterbox around a picture, a page or a film
/// (`letterbox`), and the chrome around them (`chrome`: its bars). The
/// panel's own (`Theme::preview_grounds`), opaque (`Theme::grounds`) where
/// it is drawn over the window: Peek, the whole screen (whose letterbox is
/// the stage). A part both draw (a preview's content, Properties, a
/// container's kept rows) is handed the one it paints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grounds {
    pub read: Hsla,
    pub letterbox: Hsla,
    pub chrome: Hsla,
}

impl Grounds {
    /// The paper of what brings its own (a code view's theme's
    /// background), as see-through as `read`.
    pub fn paper(self, own: Hsla) -> Hsla {
        own.opacity(self.read.a)
    }
}

impl Opacity {
    /// What the settings choose (`ui.background_opacity`,
    /// `ui.files_background_opacity`,
    /// `ui.preview_background_opacity`), the value under a slider's knob
    /// first (`settings::previewed`); whole where the desktop asks for
    /// more contrast, which no ground that lets the desktop through can
    /// keep (ADR-119).
    pub fn chosen(app: &skwir_core::App, contrast: Contrast) -> Self {
        if contrast == Contrast::More {
            return Opacity::default();
        }
        let of = |key: &str| {
            let percent = crate::settings::previewed(&app.settings, key)
                .and_then(|value| value.parse::<i64>().ok())
                .or_else(|| app.settings.get::<i64>(key))
                .unwrap_or(100)
                .clamp(crate::settings::OPACITY_LEAST, 100);
            #[allow(clippy::cast_precision_loss)] // a percentage
            let whole = percent as f32 / 100.;
            whole
        };
        Opacity {
            files: of(crate::settings::FILES_OPACITY_KEY),
            preview: of(crate::settings::PREVIEW_OPACITY_KEY),
            interface: of(crate::settings::OPACITY_KEY),
        }
    }

    /// Whether something behind the window shows through it.
    pub fn see_through(self) -> bool {
        self.files < 1. || self.preview < 1. || self.interface < 1.
    }
}

fn palette(hex: [u32; 16]) -> [Hsla; 16] {
    hex.map(|value| rgb(value).into())
}

impl Global for Theme {}

/// The steps of `Theme::block_age`.
pub const AGES: usize = 5;

/// The hues of `Theme::block`.
pub const BLOCK_HUES: usize = 8;

/// What a block of the Usage map is drawn in: closed, and open, what it
/// holds laid on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockFill {
    pub closed: Hsla,
    /// Paler, so the blocks laid on it stand out.
    pub open: Hsla,
}

/// The Usage map's fills of a look, as Oklch's lightness and chroma: one
/// lightness for every hue, so no entry looks heavier than another, and
/// `block_text` reads on each, at the ratio the desktop's contrast asks
/// of text (`Contrast::ratios`): further from the text where it asks for
/// more, the map's hues kept.
struct Blocks {
    /// An open block: one of the folder shown's own entries, and one
    /// inside it.
    trays: [(f32, f32); 2],
    folder: (f32, f32),
    file: (f32, f32),
    /// Newest to oldest, in one hue (`AGE_HUE`): the oldest fade into the
    /// ground.
    ages: [(f32, f32); AGES],
    /// A file's kind, whole.
    kind: (f32, f32),
}

const LIGHT_BLOCKS: Blocks = Blocks {
    trays: [(0.945, 0.028), (0.905, 0.045)],
    folder: (0.835, 0.075),
    file: (0.875, 0.05),
    ages: [
        (0.68, 0.13),
        (0.745, 0.105),
        (0.805, 0.08),
        (0.855, 0.05),
        (0.90, 0.015),
    ],
    kind: (0.80, 0.105),
};

const DARK_BLOCKS: Blocks = Blocks {
    trays: [(0.275, 0.022), (0.315, 0.032)],
    folder: (0.445, 0.062),
    file: (0.39, 0.045),
    ages: [
        (0.52, 0.12),
        (0.46, 0.095),
        (0.40, 0.07),
        (0.345, 0.04),
        (0.29, 0.012),
    ],
    kind: (0.49, 0.095),
};

/// `LIGHT_BLOCKS` where the desktop asks for more contrast: 7:1.
const LIGHT_BLOCKS_MORE: Blocks = Blocks {
    trays: [(0.95, 0.025), (0.915, 0.04)],
    folder: (0.85, 0.068),
    file: (0.885, 0.045),
    ages: [
        (0.755, 0.11),
        (0.795, 0.09),
        (0.835, 0.065),
        (0.875, 0.04),
        (0.915, 0.013),
    ],
    kind: (0.83, 0.095),
};

/// `DARK_BLOCKS` where the desktop asks for more contrast: 7:1.
const DARK_BLOCKS_MORE: Blocks = Blocks {
    trays: [(0.245, 0.02), (0.28, 0.028)],
    folder: (0.385, 0.055),
    file: (0.345, 0.04),
    ages: [
        (0.41, 0.10),
        (0.385, 0.08),
        (0.345, 0.06),
        (0.305, 0.035),
        (0.26, 0.011),
    ],
    kind: (0.395, 0.08),
};

/// The hues of the folder shown's entries, in degrees, around the whole
/// wheel: two entries side by side are told apart by hue, not by a shade
/// of one.
const HUES: [f32; BLOCK_HUES] = [255., 30., 165., 75., 300., 120., 210., 345.];
const AGE_HUE: f32 = 50.;

/// The color of Oklch's `l`, `c` and `hue` (degrees).
fn oklch(l: f32, c: f32, hue: f32) -> Hsla {
    let (sin, cos) = hue.to_radians().sin_cos();
    Oklab {
        l,
        a: c * cos,
        b: c * sin,
    }
    .to_hsla(1.)
}

/// How much contrast the desktop asks for (ADR-071).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Contrast {
    #[default]
    Normal,
    /// More: GNOME's high contrast, macOS's "Increase contrast".
    More,
}

impl Contrast {
    /// What text needs on what it is drawn on, and the accent on the
    /// grounds it marks (WCAG 2: 1.4.3 and 1.4.11, more as 1.4.6).
    fn ratios(self) -> (f32, f32) {
        match self {
            Contrast::Normal => (4.5, 3.),
            Contrast::More => (7., 4.5),
        }
    }
}

/// What a look takes from the desktop (ADR-071, `desktop_style::colors`):
/// its accent, the contrast it asks for, and the scheme the user chose
/// there, a look's each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Desktop {
    /// The accent a look without a scheme of its own wears.
    pub accent: Option<Hsla>,
    pub contrast: Contrast,
    pub schemes: Schemes,
}

/// The desktop's schemes (Plasma's, a GTK3 theme's), a look's each: what
/// that look is made of in place of skwir's own colors.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Schemes {
    pub light: Option<Base>,
    pub dark: Option<Base>,
}

impl Schemes {
    /// The scheme of the look `dark` names.
    pub fn of(&self, dark: bool) -> Option<&Base> {
        if dark {
            self.dark.as_ref()
        } else {
            self.light.as_ref()
        }
    }

    /// Whether the look is dark when only one look has a scheme: the
    /// scheme's look (Plasma's, a theme without a dark variant), which
    /// `ui.theme`'s Automatic takes. `None` for both or neither.
    pub fn one_look(&self) -> Option<bool> {
        match (self.light, self.dark) {
            (Some(_), None) => Some(false),
            (None, Some(_)) => Some(true),
            _ => None,
        }
    }
}

/// The colors a look is made of: skwir's own (`Base::own`), or what a
/// desktop's scheme names (ADR-071). The other tokens are derived from
/// them (`Theme::derive`), and so is each left `None`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Base {
    pub dark: bool,
    pub bg: Hsla,
    pub surface: Hsla,
    pub text: Hsla,
    pub text_muted: Option<Hsla>,
    pub zebra: Option<Hsla>,
    /// The lines between areas, as faint as the desktop draws them.
    pub border: Option<Hsla>,
    /// A line the desktop draws to be seen, near 3:1 on `bg` (a field's
    /// edge: a desktop colors file's `border`, Omarchy's `muted`): its
    /// controls' edges (`control_edge`), and where `border` is `None`
    /// the lines, made as faint as Skwir's own (`lines_from`).
    pub outline: Option<Hsla>,
    pub accent: Hsla,
    /// The ink the desktop draws on its accent, where it names one: its
    /// selection's text where its selection is its accent (GTK's
    /// `theme_selected_fg_color`, Plasma's selection's text, a Windows
    /// contrast theme's highlighted text). Kept on its side of the accent
    /// as far as the accent stays a mark (`on_mark`), and the selection is
    /// then the accent's, fill and ink alike. Where no fill keeps it there
    /// (white on a dark chrome at more contrast), and where it is `None`,
    /// Skwir chooses the accent's ink (`color::ink_on`); the selection keeps
    /// its side apart.
    pub accent_ink: Option<Hsla>,
    /// The selection's background and its text.
    pub selection: Option<(Hsla, Hsla)>,
    pub error: Hsla,
    pub warning: Hsla,
    pub success: Hsla,
    /// The sixteen colors a terminal's programs name, where the look has
    /// its own (a community palette's, `palettes.rs`); else `Kept`'s.
    pub terminal: Option<[Hsla; 16]>,
    /// The sidebar's own ground, where the desktop's scheme names one
    /// apart from its window's (libadwaita's `sidebar_bg_color`): the
    /// frame where it lies under the files (`frame`).
    pub sidebar: Option<Hsla>,
}

impl Base {
    /// Skwir's own colors, of the dark look or the light one: the Skwir
    /// palette's (`palettes::SKWIR`).
    pub fn own(dark: bool) -> Self {
        crate::palettes::SKWIR.base(dark).unwrap_or_else(|| {
            unreachable!("the Skwir palette has both looks");
        })
    }
}

/// Where a derived color lies, in Oklab: `along` the way from `bg` (0)
/// to `text` (1), past it beyond 1, its hue moved `tint` of the way to
/// the accent's (0 none, 1 the accent's own).
#[derive(Clone, Copy, Debug)]
struct Step {
    along: f32,
    tint: f32,
}

impl Step {
    const fn new(along: f32, tint: f32) -> Self {
        Step { along, tint }
    }

    fn of(self, bg: Oklab, text: Oklab, accent: Oklab) -> Hsla {
        let at = bg.mix(text, self.along);
        Oklab {
            l: at.l,
            a: at.a + (accent.a - at.a) * self.tint,
            b: at.b + (accent.b - at.b) * self.tint,
        }
        .to_hsla(1.)
    }
}

/// The lines between areas of a look made from a line the desktop draws
/// to be seen (`Base::outline`, 3:1 on `bg`): its color, as near `bg` as
/// the look's own lines stand (`Steps::border`), so a desktop's hue is worn
/// at Skwir's weight. One nearer `bg` already is kept.
fn lines_from(outline: Hsla, bg: Hsla, text: Hsla, dark: bool) -> Hsla {
    let steps = if dark { &DARK } else { &LIGHT };
    let own = steps
        .border
        .of(Oklab::of(bg), Oklab::of(text), Oklab::of(bg));
    color::along(bg, outline, color::ratio(own, bg))
}

/// How far the chrome (`surface`) stands from what is read (`bg`) at
/// least: skwir's own looks stand at 1.09:1, a notes app's sidebar from
/// its page at 1.08:1 (Obsidian's, ADR-071's amendment of 2026-10-27).
const CHROME: f32 = 1.08;

/// A look's steps: fitted to the hand-picked palettes they replaced
/// (2026-10-19), which skwir's base, stepped, gives again within two
/// units of a channel (the dark selection within five: it takes the
/// accent's hue). A dark look steps further: its grays are told apart by
/// less.
struct Steps {
    zebra: Step,
    code_bg: Step,
    hover: Step,
    control: Step,
    control_hover: Step,
    map_grid: Step,
    block_rest: Step,
    border: Step,
    text_muted: Step,
    selection_bg: Step,
    selection_text: Step,
}

const LIGHT: Steps = Steps {
    zebra: Step::new(0.021, 0.01),
    code_bg: Step::new(0.036, 0.015),
    hover: Step::new(0.05, 0.065),
    control: Step::new(0.085, 0.),
    control_hover: Step::new(0.13, 0.),
    map_grid: Step::new(0.081, 0.),
    block_rest: Step::new(0.121, 0.),
    border: Step::new(0.138, 0.),
    text_muted: Step::new(0.59, 0.),
    selection_bg: Step::new(0.092, 0.2),
    selection_text: Step::new(0.906, 0.6),
};

const DARK: Steps = Steps {
    zebra: Step::new(0.031, 0.),
    code_bg: Step::new(0.078, 0.057),
    hover: Step::new(0.105, 0.114),
    control: Step::new(0.12, 0.),
    control_hover: Step::new(0.18, 0.),
    map_grid: Step::new(0.084, 0.),
    block_rest: Step::new(0.153, 0.),
    border: Step::new(0.164, 0.),
    text_muted: Step::new(0.654, 0.),
    selection_bg: Step::new(0.286, 0.76),
    selection_text: Step::new(1.11, 0.),
};

/// What no desktop's colors change: a color that means something of its
/// own (a tag's, a find's, a map's land and water), or that is drawn on
/// skwir's own fills (the Usage map's) or belongs to no desktop's scheme
/// (a terminal's sixteen).
struct Kept {
    scrim: Hsla,
    stage: Hsla,
    page_match: Hsla,
    find_match: Hsla,
    find_current: Hsla,
    find_current_text: Hsla,
    tags: [Hsla; 9],
    rating: Hsla,
    picture_backdrop: Hsla,
    block_text: Hsla,
    block_hover: Hsla,
    caption_close: Hsla,
    on_caption_close: Hsla,
    block_hover_edge: Hsla,
    block_reclaim: Hsla,
    map_route: Hsla,
    map_land: Hsla,
    map_water: Hsla,
    map_border: Hsla,
    terminal: [Hsla; 16],
}

impl Kept {
    fn light() -> Self {
        Kept {
            scrim: gpui::hsla(0., 0., 0., 0.25),
            stage: gpui::black(),
            page_match: Hsla::from(rgb(0xffce33)).opacity(0.4),
            find_match: Hsla::from(rgb(0xffce33)).opacity(0.5),
            find_current: rgb(0xff9632).into(),
            find_current_text: rgb(0x1f1f1f).into(),
            tags: [
                0xd93025, 0xe8710a, 0xc49a00, 0x1e8e3e, 0x00897b, 0x2f6feb, 0x8e44d8, 0xd6336c,
                0x73787f,
            ]
            .map(|value| rgb(value).into()),
            rating: rgb(0xe0a100).into(),
            picture_backdrop: gpui::white(),
            block_text: rgb(0x1f1f1f).into(),
            block_hover: gpui::black().opacity(0.045),
            caption_close: gpui::rgb(0xc42b1c).into(),
            on_caption_close: gpui::white(),
            block_hover_edge: Hsla::from(rgb(0x1f1f1f)).opacity(0.35),
            block_reclaim: Hsla::from(rgb(0x1f1f1f)).opacity(0.55),
            map_route: rgb(0x9333ea).into(),
            map_land: rgb(0xf3f1ec).into(),
            map_water: rgb(0xd5e3f0).into(),
            map_border: rgb(0xb3aaa0).into(),
            terminal: palette([
                0x000000, 0xcd3131, 0x00bc00, 0x949800, 0x0451a5, 0xbc05bc, 0x0598bc, 0x555555,
                0x666666, 0xcd3131, 0x14ce14, 0xb5ba00, 0x0451a5, 0xbc05bc, 0x0598bc, 0xa5a5a5,
            ]),
        }
    }

    fn dark() -> Self {
        Kept {
            scrim: gpui::hsla(0., 0., 0., 0.5),
            stage: gpui::black(),
            page_match: Hsla::from(rgb(0xffce33)).opacity(0.4),
            find_match: Hsla::from(rgb(0xffce33)).opacity(0.35),
            find_current: rgb(0xff9632).into(),
            find_current_text: rgb(0x1f1f1f).into(),
            tags: [
                0xff7b72, 0xffa657, 0xe3c55b, 0x7ee787, 0x56d4c4, 0x6ea8fe, 0xc49cff, 0xff8fb3,
                0xa9aeb6,
            ]
            .map(|value| rgb(value).into()),
            rating: rgb(0xf2c14b).into(),
            picture_backdrop: rgb(0xd8d8d8).into(),
            block_text: rgb(0xe6e6e6).into(),
            block_hover: gpui::white().opacity(0.07),
            caption_close: gpui::rgb(0xc42b1c).into(),
            on_caption_close: gpui::white(),
            block_hover_edge: Hsla::from(rgb(0xe6e6e6)).opacity(0.4),
            block_reclaim: Hsla::from(rgb(0xe6e6e6)).opacity(0.55),
            map_route: rgb(0xc084fc).into(),
            map_land: rgb(0x2b2a27).into(),
            map_water: rgb(0x18212b).into(),
            map_border: rgb(0x57514a).into(),
            terminal: palette([
                0x000000, 0xcd3131, 0x0dbc79, 0xe5e510, 0x2472c8, 0xbc3fbc, 0x11a8cd, 0xe5e5e5,
                0x666666, 0xf14c4c, 0x23d18b, 0xf5f543, 0x3b8eea, 0xd670d6, 0x29b8db, 0xe5e5e5,
            ]),
        }
    }
}

/// Of what each of the tags' colors has, that of those with a hue: all but
/// gray, the last, which among a history's lanes or a diagram's parts would
/// read as one set aside.
fn hues(tags: [Hsla; 9]) -> [Hsla; 8] {
    std::array::from_fn(|index| tags[index])
}

/// How far a card's bars stand from the files in a light look
/// (`Theme::as_cards`): between the 1.09:1 of the bars that lay on the
/// chrome's gray and the 1.045:1 of bars halfway to a frame as light as
/// it, as the user found the toolbar too close to the files (2026-11-08).
const BAR: f32 = 1.07;

/// How far a card's bars stand from the frame at least: little, as the
/// card's outline sets its edge apart (`card_edge`); at 1.045:1, without
/// one, the frame was darker than the desktop's and the header still
/// blended into the sidebar and the tabs (the user, 2026-11-08).
const EDGE: f32 = 1.025;

/// How far the frame of a light look lies under the files at least: room
/// for the bars between (`BAR`, `EDGE`).
const ROOM: f32 = BAR * EDGE;

/// The window's frame under its cards (ADR-123, amended 2026-11-08): a step
/// under the files' ground, as a desktop's window lies under its view. The
/// sidebar's own color where the desktop names one under the files
/// (`sidebar`, libadwaita's, ADR-071 amended 2026-11-08); else, in a light
/// look, whose chrome lies under the files, the chrome's own gray
/// (`surface`: the desktop's window color, under `bg` by `CHROME` at
/// least), the sidebar's as it was apart by lines. Either lies `ROOM` under
/// the files at least, so the bars fit between (`Theme::as_cards`). In a
/// dark look, whose chrome is lighter than the files, it is as far under
/// them as the chrome stands from what is read (`CHROME`), its hue kept.
/// It gives way to the text drawn on it (the sidebar's, the tabs') as a
/// fill under text does: no darker than `text` reads on at `ratio`, a
/// pointer's `hover` laid on it, and never above the desktop's own color
/// where the text reads on that, nor above the files' ground. The muted
/// text drawn there moves instead, while the window is drawn as cards.
fn frame(
    bg: Hsla,
    surface: Hsla,
    sidebar: Option<Hsla>,
    text: Hsla,
    hover: Hsla,
    ratio: f32,
) -> Hsla {
    let under = |color: Hsla| color::luminance(color) < color::luminance(bg);
    let (own, below) = match sidebar.filter(|sidebar| under(*sidebar)) {
        Some(sidebar) => (sidebar, color::below(sidebar, &[bg], ROOM)),
        None if under(surface) => (surface, color::below(surface, &[bg], ROOM)),
        None => (bg, color::below(bg, &[bg, surface], CHROME)),
    };
    let reads = |frame: Hsla| color::reads(text, &[frame, frame.blend(hover)], ratio);
    if reads(below) {
        return below;
    }
    // From the desktop's own where the text reads on it, else from the
    // files' ground, the furthest step down they read on.
    let start = if reads(own) { own } else { bg };
    let (from, to) = (Oklab::of(start), Oklab::of(below));
    (1..=16)
        .rev()
        .map(|step| {
            #[allow(clippy::cast_precision_loss)] // a step of sixteen
            let at = step as f32 / 16.;
            Oklab {
                l: from.l + (to.l - from.l) * at,
                a: from.a + (to.a - from.a) * at,
                b: from.b + (to.b - from.b) * at,
            }
            .to_hsla(start.a)
        })
        .find(|frame| reads(*frame))
        .unwrap_or(start)
}

/// How far a lowered pane's grounds step towards the frame (`as_cards`):
/// halfway, the frame lying near the files as cards (`ROOM`).
const SUNKEN: f32 = 0.5;

/// `from` moved `share` of the way to `to` in Oklab, or as far as `ok`
/// still holds, in sixteenths of it; `from` where no step does.
fn toward(from: Hsla, to: Hsla, share: f32, ok: impl Fn(Hsla) -> bool) -> Hsla {
    let (a, b) = (Oklab::of(from), Oklab::of(to));
    (1..=16)
        .rev()
        .map(|step| {
            #[allow(clippy::cast_precision_loss)] // a step of sixteen
            let at = share * step as f32 / 16.;
            Oklab {
                l: a.l + (b.l - a.l) * at,
                a: a.a + (b.a - a.a) * at,
                b: a.b + (b.b - a.b) * at,
            }
            .to_hsla(from.a)
        })
        .find(|color| ok(*color))
        .unwrap_or(from)
}

/// `fg` made to read at `ratio` on each of `grounds` (`color::readable`),
/// said when even black or white cannot.
fn guarded(name: &str, fg: Hsla, grounds: &[Hsla], ratio: f32) -> Hsla {
    let fg = color::readable(fg, grounds, ratio);
    if !color::reads(fg, grounds, ratio) {
        tracing::debug!("theme: {name} cannot read at {ratio}:1 on all its grounds");
    }
    fg
}

/// The ink on a fill that is also a mark on `grounds` (the accent: a
/// focus ring, a switch that is on), and the fill: the ink kept on its
/// side, the fill giving way (`color::readable_on`) no further than it
/// still stands out on `grounds` at `mark`. Where no fill is both (a
/// middle blue under white on a dark chrome: Mint-Y-Dark's, set apart
/// lighter from its view; any dark look at more contrast, where a fill
/// white reads on at 7:1 is too deep to mark the chrome at 4.5:1), the
/// fill stays, and the ink takes
/// the lightness nearest its own that reads on it, whichever side
/// (`color::readable`), the fill giving way only where none does.
fn on_mark(ink: Hsla, fill: Hsla, grounds: &[Hsla], text: f32, mark: f32) -> (Hsla, Hsla) {
    let (on, moved) = color::readable_on(ink, fill, text);
    if moved == fill || color::reads(moved, grounds, mark) || !color::reads(fill, grounds, mark) {
        return (on, moved);
    }
    // Between the two, the deepest fill that still marks the chrome, where
    // the ink reads on it: both guards aim a little past their ratios, and
    // may leave nothing between their aims where a fill is both
    // (Mint-Y-Dark's blue under white, 4.5:1 and 3:1 within 0.0002 of
    // luminance).
    let marked = color::nearest(moved, fill, |fill| color::reads(fill, grounds, mark));
    if color::reads(on, &[marked], text) {
        return (on, marked);
    }
    let on = color::readable(ink, &[fill], text);
    if color::reads(on, &[fill], text) {
        (on, fill)
    } else {
        (on, color::readable(fill, &[on], text))
    }
}

/// The selection's ground laid on what it is on as a band (a line pointed
/// at, a drop's target), at most `most` opaque, less where `inks` (the text
/// and the muted text drawn there as they are) would not read on it laid on
/// each of `grounds` (a desktop's selection dark in a light look), in
/// twentieths.
fn band(selection: Hsla, inks: [Hsla; 2], grounds: [Hsla; 2], ratio: f32, most: f32) -> Hsla {
    (1..=20)
        .rev()
        .map(|step| {
            #[allow(clippy::cast_precision_loss)] // a step of twenty
            selection.opacity(most.min(step as f32 / 20.))
        })
        .find(|band| {
            inks.iter()
                .all(|ink| color::reads(*ink, &grounds.map(|ground| ground.blend(*band)), ratio))
        })
        .unwrap_or_else(|| selection.opacity(0.))
}

/// `bg` as see-through as `text` still reads on it at `ratio` whatever is
/// under it, in twentieths, else whole (`Theme::over_picture`). What lies
/// under it lays it between `bg` over black and `bg` over white, each
/// channel between theirs, as gpui blends (`Hsla::blend`, as its 8-bit
/// surfaces do): `text` reads on both and stands on one side of both, so
/// no color under it brings the two together.
fn over_picture(bg: Hsla, text: Hsla, ratio: f32) -> Hsla {
    let ink = color::luminance(text);
    (1..=20)
        .map(|step| {
            #[allow(clippy::cast_precision_loss)] // a step of twenty
            bg.opacity(step as f32 / 20.)
        })
        .find(|ground| {
            let under = [gpui::black().blend(*ground), gpui::white().blend(*ground)];
            let [black, white] = under.map(|on| color::luminance(on) < ink);
            black == white && color::reads(text, &under, ratio)
        })
        .unwrap_or(bg)
}

/// Skwir's own looks, derived once: code kept in the other look asks for
/// one as it is drawn (`Theme::in_look`).
static OWN: std::sync::LazyLock<[Theme; 2]> = std::sync::LazyLock::new(|| {
    [false, true].map(|dark| Theme::derive(&Base::own(dark), Contrast::Normal))
});

impl Theme {
    pub fn light() -> Self {
        OWN[0].clone()
    }

    pub fn dark() -> Self {
        OWN[1].clone()
    }

    /// Every token of the look `base` makes, its contrast guarded.
    pub fn derive(base: &Base, contrast: Contrast) -> Self {
        let (text_ratio, mark_ratio) = contrast.ratios();
        let steps = if base.dark { &DARK } else { &LIGHT };
        let kept = if base.dark {
            Kept::dark()
        } else {
            Kept::light()
        };
        let bg = base.bg;
        // The chrome stands apart from what is read, at least as far as a
        // notes app's sidebar from its page: a scheme whose window is as
        // light as its view (a GTK theme's) has it moved towards its text
        // or away, whichever is nearer, its hue kept.
        let surface = color::readable(base.surface, &[bg], CHROME);
        // The accent marks `bg` and `surface` (a focus ring, a switch that
        // is on) and is a fill under `on_accent`: the desktop's ink for it,
        // else white or the darkest of the look, the one that reads, else
        // the one that stands out more (`color::ink_on`: white on a middle
        // blue), the accent giving way to it.
        let accent = guarded("accent", base.accent, &[bg, surface], mark_ratio);
        let darkest = if color::luminance(base.text) < color::luminance(bg) {
            base.text
        } else {
            bg
        };
        // The desktop's ink where it keeps its side as the accent stays a
        // mark; else Skwir's choice, as on any accent.
        let lighter = |ink: Hsla, ground: Hsla| color::luminance(ink) > color::luminance(ground);
        let marked = |ink| on_mark(ink, accent, &[bg, surface], text_ratio, mark_ratio);
        let (on_accent, accent) = base
            .accent_ink
            .map(|ink| (lighter(ink, accent), marked(ink)))
            .filter(|(side, (on, fill))| lighter(*on, *fill) == *side)
            .map_or_else(
                || marked(color::ink_on(accent, gpui::white(), darkest, text_ratio)),
                |(_, kept)| kept,
            );
        // A glyph on a tag's color, which no desktop changes, is chosen the
        // same way, and read as a mark.
        let on_tags = kept.tags.map(|tag| {
            let on = color::ink_on(tag, gpui::white(), darkest, mark_ratio);
            guarded("on_tag", on, &[tag], mark_ratio)
        });

        let (from, to, hue) = (Oklab::of(bg), Oklab::of(base.text), Oklab::of(accent));
        let step = |step: Step| step.of(from, to, hue);
        let zebra = base.zebra.unwrap_or_else(|| step(steps.zebra));
        let code_bg = step(steps.code_bg);
        let hover = color::overlay(bg, step(steps.hover));
        let control = color::overlay(bg, step(steps.control));
        let control_hover = color::overlay(bg, step(steps.control_hover));
        let term = accent.opacity(0.18);
        // The lines: the desktop's own, else made from its outline as
        // faint as Skwir's, else Skwir's step. More contrast wears the
        // outline the desktop drew at 3:1 where it names one.
        let border = base
            .border
            .or_else(|| {
                let outline = base.outline?;
                Some(lines_from(outline, bg, base.text, base.dark))
            })
            .unwrap_or_else(|| step(steps.border));
        let border = match contrast {
            Contrast::Normal => border,
            Contrast::More => guarded("border", base.outline.unwrap_or(border), &[bg, surface], 3.),
        };
        // The edge that alone shows a control (a field, an off switch):
        // the outline as the desktop drew it, else the lines' color
        // (Skwir's own look unchanged).
        let control_edge = match (base.outline, contrast) {
            (None, _) => border,
            (Some(outline), Contrast::Normal) => outline,
            (Some(outline), Contrast::More) => guarded("control_edge", outline, &[bg, surface], 3.),
        };
        // The selection's text stays on its side: a desktop's white on its
        // blue, which reads at 3:1 (Mint's) or 2.5:1 (Breeze's), deepens the
        // blue. One that is the desktop's accent (GTK's, Plasma's by
        // default) is drawn as the accent is, fill and ink, as the desktop
        // draws them, wherever the accent kept that side too; where no fill
        // is both under it and a mark on the chrome (white on a dark
        // chrome set apart lighter, Mint-Y-Dark's; any dark look asking
        // for more contrast), the accent's ink turns, and the selection
        // keeps its side apart from it.
        let (ground, ink) = base
            .selection
            .unwrap_or_else(|| (step(steps.selection_bg), step(steps.selection_text)));
        let is_accent = base.selection.is_some()
            && color::hex(ground) == color::hex(base.accent)
            && Some(ink) == base.accent_ink;
        let (selection_bg, selection_text) =
            if is_accent && lighter(on_accent, accent) == lighter(ink, ground) {
                (accent, on_accent)
            } else {
                let (ink, ground) = color::readable_on(ink, ground, text_ratio);
                (ground, ink)
            };
        let grounds = [
            bg,
            surface,
            code_bg,
            zebra,
            bg.blend(hover),
            surface.blend(hover),
        ];
        let text = guarded("text", base.text, &grounds, text_ratio);
        let text_muted = base.text_muted.unwrap_or_else(|| step(steps.text_muted));
        let text_muted = guarded("text_muted", text_muted, &grounds, text_ratio);
        let frame = frame(bg, surface, base.sidebar, text, hover, text_ratio);
        let termed = [grounds.as_slice(), &[bg.blend(term), surface.blend(term)]].concat();
        let accent_text = guarded("accent_text", accent, &termed, text_ratio);
        let outcome = |name, color| guarded(name, color, &[bg, surface], text_ratio);
        let band = |most| {
            band(
                selection_bg,
                [text, text_muted],
                [bg, surface],
                text_ratio,
                most,
            )
        };

        Theme {
            bg,
            surface,
            frame,
            bar: surface,
            sunken_bg: bg,
            sunken_bar: surface,
            card_edge: None,
            code_bg,
            zebra,
            hover,
            control,
            control_hover,
            border,
            control_edge,
            text,
            text_muted,
            accent,
            accent_text,
            selection_bg,
            selection_text,
            error: outcome("error", base.error),
            success: outcome("success", base.success),
            warning: outcome("warning", base.warning),
            scrim: kept.scrim,
            stage: kept.stage,
            highlight: band(0.5),
            handle: accent.opacity(0.35),
            band: accent.opacity(0.14),
            band_edge: accent.opacity(0.8),
            term,
            page_selection: accent.opacity(0.35),
            page_match: kept.page_match,
            find_match: kept.find_match,
            find_current: kept.find_current,
            find_current_text: kept.find_current_text,
            drop_target: band(0.6),
            on_accent,
            block_text: kept.block_text,
            tags: kept.tags,
            lanes: hues(kept.tags),
            on_tags,
            rating: kept.rating,
            placeholder: border.opacity(0.6),
            picture_backdrop: kept.picture_backdrop,
            over_picture: over_picture(bg, text, text_ratio),
            chart: accent.opacity(0.6),
            cached: accent.opacity(0.35),
            cached_muted: text_muted.opacity(0.35),
            block_hover: kept.block_hover,
            caption_close: kept.caption_close,
            on_caption_close: kept.on_caption_close,
            block_hover_edge: kept.block_hover_edge,
            block_selected: accent,
            block_reclaim: kept.block_reclaim,
            block_rest: step(steps.block_rest),
            map_grid: step(steps.map_grid),
            map_track: accent,
            map_route: kept.map_route,
            map_land: kept.map_land,
            map_water: kept.map_water,
            map_border: kept.map_border,
            terminal: base.terminal.unwrap_or(kept.terminal),
            is_dark: base.dark,
            desktop: Desktop {
                contrast,
                ..Desktop::default()
            },
            code: crate::code_preview::CodeTheme::own(base.dark),
            // Made again once the look's colors are known (`diagram_look`).
            diagrams: skwir_core::inspection::DiagramLook {
                dark: base.dark,
                ..Default::default()
            },
            font: crate::fonts::Families::default().ui,
            reading_font: crate::fonts::Families::default().reading,
            code_font: crate::fonts::Families::default().code,
            sizes: crate::sizes::Sizes::default(),
            opacity: Opacity::default(),
            cards: false,
        }
    }

    /// `bg` where it is the window's own ground, under nothing else of
    /// the window: the files' area (the files, the terminal, the Quick
    /// filters) paints it once, and what is behind the window shows
    /// through it at the opacity chosen. Anything drawn on it as a thing
    /// of its own (a selection, a field, a card) and anything over the
    /// window (a menu, a dialog) keeps `bg`, opaque.
    pub fn window_bg(&self) -> Hsla {
        self.bg.opacity(self.opacity.files)
    }

    /// `token` as a tint laid on what is read's ground, `bg`: a band on
    /// it (an alternate row, a column's header, a code block, a notice, a
    /// bar a view draws in the files) shows `token` there, and lets
    /// through what the ground lets through (`color::overlay`), never a
    /// second ground under it.
    pub fn on_bg(&self, token: Hsla) -> Hsla {
        crate::color::overlay(self.bg, token)
    }

    /// The preview panel's grounds: what it shows, read or looked at, at
    /// the preview's opacity, its bars at the chrome's.
    pub fn preview_grounds(&self) -> Grounds {
        Grounds {
            read: self.bg.opacity(self.opacity.preview),
            letterbox: self.surface.opacity(self.opacity.preview),
            chrome: self.window_bar(),
        }
    }

    /// The opaque grounds, for an area drawn over the window.
    pub fn grounds(&self) -> Grounds {
        Grounds {
            read: self.bg,
            letterbox: self.surface,
            chrome: self.surface,
        }
    }

    /// `bar` where it is the window's own ground: the chrome's areas (the
    /// bars, the preview panel's bars; apart by lines the sidebar and the
    /// tabs too) each paint it once, as `window_bg`.
    pub fn window_bar(&self) -> Hsla {
        self.bar.opacity(self.opacity.interface)
    }

    /// The window's shadow where skwir draws its frame (`title_bar`):
    /// within its margin (`title_bar::MARGIN`), as a desktop's window
    /// casts one, fainter while another window is the one used.
    pub fn window_shadow(&self, active: bool) -> Vec<gpui::BoxShadow> {
        let depth = match (self.is_dark, active) {
            (false, true) => 0.22,
            (false, false) => 0.12,
            (true, true) => 0.45,
            (true, false) => 0.3,
        };
        vec![
            gpui::BoxShadow::new(gpui::px(0.), gpui::px(2.), gpui::black().opacity(depth))
                .blur_radius(gpui::px(8.))
                .spread_radius(gpui::px(1.)),
        ]
    }

    /// `frame` where it is the window's own ground, at the chrome's
    /// opacity: painted once around the cards (`elements::frame`), the
    /// sidebar and the tabs on it painting none of their own.
    pub fn window_frame(&self) -> Hsla {
        self.frame.opacity(self.opacity.interface)
    }

    /// `card_edge` drawn on the frame, at the frame's opacity: a line of
    /// it, as what is written there.
    pub fn window_card_edge(&self) -> Option<Hsla> {
        self.card_edge
            .map(|edge| edge.opacity(self.opacity.interface))
    }

    /// The ground the chrome around the cards paints (the sidebar, its
    /// header, the tab strip): none on the frame (`cards`), else
    /// `window_bar`.
    pub fn chrome_ground(&self) -> Option<Hsla> {
        (!self.cards).then(|| self.window_bar())
    }

    /// Whether the window draws lines between its areas: not between
    /// cards (`cards`), whose gutters set them apart.
    pub fn lines(&self) -> bool {
        !self.cards
    }

    /// How much of a bar's height its line under it takes: a pixel, none
    /// as a card's (`lines`).
    pub fn line_width(&self) -> f32 {
        if self.lines() { 1. } else { 0. }
    }

    /// The fills of block `index` of a chart of folder contents (the
    /// Usage map), `depth` folders inside the one shown: a pale tint of
    /// one of `HUES` for a folder, paler for a file, palest open. What
    /// is inside a block keeps its hue (`index` is the outer block's).
    pub fn block(&self, index: usize, folder: bool, depth: usize) -> BlockFill {
        let blocks = self.blocks();
        let hue = HUES[index % BLOCK_HUES];
        let (l, c) = if folder { blocks.folder } else { blocks.file };
        let (open, chroma) = blocks.trays[depth.min(1)];
        BlockFill {
            closed: oklch(l, c, hue),
            open: oklch(open, chroma, hue),
        }
    }

    /// The fills of a block of the Usage map changed `age` steps ago
    /// (`AGES`: within a day, a week, a month, a year, longer), `depth`
    /// folders inside the one shown: a warm tint, strongest when new,
    /// fading to the ground when old.
    pub fn block_age(&self, age: usize, depth: usize) -> BlockFill {
        let blocks = self.blocks();
        let (l, c) = blocks.ages[age.min(AGES - 1)];
        let (open, _) = blocks.trays[depth.min(1)];
        BlockFill {
            closed: oklch(l, c, AGE_HUE),
            open: oklch(open, c * 0.45, AGE_HUE),
        }
    }

    /// The fills of a block of the Usage map whose files are mostly of
    /// `kind` (`None`: of no kind the names say), `share` of its bytes,
    /// `depth` folders inside the one shown: a file wears its kind whole,
    /// a folder of mixed files greyer.
    pub fn block_kind(&self, kind: Option<Kind>, share: f32, depth: usize) -> BlockFill {
        let blocks = self.blocks();
        let hue = match kind {
            Some(Kind::Video) => 350.,
            Some(Kind::Image) => 150.,
            Some(Kind::Audio) => 55.,
            Some(Kind::Document) => 255.,
            Some(Kind::Spreadsheet) => 175.,
            Some(Kind::Presentation) => 90.,
            Some(Kind::Text) => 300.,
            Some(Kind::Archive) => 25.,
            Some(Kind::Font) => 325.,
            Some(Kind::Program) => 215.,
            Some(Kind::Folder) | None => 0.,
        };
        let worn = if kind.is_none_or(|k| k == Kind::Folder) {
            0.
        } else {
            0.3 + 0.7 * share.clamp(0., 1.)
        };
        let (l, c) = blocks.kind;
        let (open, _) = blocks.trays[depth.min(1)];
        BlockFill {
            closed: oklch(l, c * worn, hue),
            open: oklch(open, 0.04 * worn, hue),
        }
    }

    /// The Usage map's fills of this look.
    fn blocks(&self) -> &'static Blocks {
        match (self.is_dark, self.desktop.contrast) {
            (false, Contrast::Normal) => &LIGHT_BLOCKS,
            (true, Contrast::Normal) => &DARK_BLOCKS,
            (false, Contrast::More) => &LIGHT_BLOCKS_MORE,
            (true, Contrast::More) => &DARK_BLOCKS_MORE,
        }
    }

    /// The tag color of palette index `index` (`metadata::TAG_COLORS`).
    pub fn tag(&self, index: usize) -> Hsla {
        self.tags[index % self.tags.len()]
    }

    /// A glyph drawn on the tag color of palette index `index`.
    pub fn on_tag(&self, index: usize) -> Hsla {
        self.on_tags[index % self.on_tags.len()]
    }

    /// The fill of a chip of a tag wearing color `index` (see `tags`),
    /// under text in `text`.
    pub fn tag_fill(&self, index: usize) -> Hsla {
        let color = self.tag(index);
        color.opacity(if self.is_dark { 0.3 } else { 0.18 })
    }

    /// The fill of a tag's chip laid over a picture (a tile's): its
    /// `tag_fill` on `bg`, opaque, so it reads on whatever is under it.
    pub fn tag_solid(&self, index: usize) -> Hsla {
        self.bg.blend(self.tag_fill(index))
    }

    /// The fill of the chip of the tag a pane shows: its pill in the
    /// sidebar, the last of the address's trail.
    pub fn tag_shown(&self, index: usize) -> Hsla {
        self.tag(index).opacity(0.45)
    }

    /// The tokens of the look `dark` names: these, or the other look's,
    /// which code kept in it is drawn with (`reading.code_appearance`): its
    /// gutter, its selection, the background skwir's own colors are on.
    pub fn in_look(&self, dark: bool) -> std::borrow::Cow<'_, Theme> {
        if dark == self.is_dark {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut other = Theme::of(dark, self.desktop);
        other.code = self.code.clone();
        other.set_fonts(self.families());
        std::borrow::Cow::Owned(other)
    }

    /// The look `dark` names, wearing what it takes from the desktop:
    /// skwir's own when that is nothing, else derived once and kept while
    /// the desktop says the same (`in_look` asks as it draws).
    pub fn of(dark: bool, desktop: Desktop) -> Self {
        static MADE: std::sync::Mutex<Vec<Theme>> = std::sync::Mutex::new(Vec::new());
        if desktop == Desktop::default() {
            return if dark { Theme::dark() } else { Theme::light() };
        }
        let mut made = MADE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(theme) = made
            .iter()
            .find(|theme| theme.is_dark == dark && theme.desktop == desktop)
        {
            return theme.clone();
        }
        let theme = Theme::made(dark, desktop);
        // The two looks of what the desktop says now.
        if made.len() == 2 {
            made.remove(0);
        }
        made.push(theme.clone());
        theme
    }

    /// The look `dark` names, wearing `desktop`, derived again: what
    /// `of` keeps, and a palette's card in the settings, which is not
    /// worn.
    pub fn made(dark: bool, desktop: Desktop) -> Self {
        if desktop == Desktop::default() {
            return if dark { Theme::dark() } else { Theme::light() };
        }
        // The desktop's scheme of this look, else skwir's own wearing the
        // desktop's accent.
        let base = desktop.schemes.of(dark).copied().unwrap_or_else(|| Base {
            accent: desktop.accent.unwrap_or(Base::own(dark).accent),
            ..Base::own(dark)
        });
        let mut theme = Theme::derive(&base, desktop.contrast);
        theme.desktop = desktop;
        theme
    }

    /// Whether the look is dark: as `ui.theme` says (`chosen`), Automatic
    /// taking the look of the desktop's scheme when it has one look's (a
    /// scheme is that look's: the other look is skwir's own, ADR-071),
    /// else the desktop's `appearance`.
    pub fn look(chosen: Option<&str>, desktop: &Desktop, appearance: WindowAppearance) -> bool {
        match chosen {
            Some("light") => false,
            Some("dark") => true,
            _ => desktop.schemes.one_look().unwrap_or(matches!(
                appearance,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            )),
        }
    }

    /// The families it writes in.
    pub fn families(&self) -> crate::fonts::Families {
        crate::fonts::Families {
            ui: self.font.clone(),
            reading: self.reading_font.clone(),
            code: self.code_font.clone(),
        }
    }

    pub fn set_fonts(&mut self, families: crate::fonts::Families) {
        self.font = families.ui;
        self.reading_font = families.reading;
        self.code_font = families.code;
    }

    /// The `ui.theme` preference, else the look of the desktop's scheme
    /// when it has one look's, else the desktop's appearance; in what the
    /// desktop's style lends it (`desktop_style::colors`), and its fonts
    /// as `text` draws them (`fonts::resolve`).
    pub fn resolve(
        app: &skwir_core::App,
        appearance: WindowAppearance,
        text: &gpui::TextSystem,
    ) -> Self {
        let desktop = crate::desktop_style::colors(&app.settings);
        let dark = Self::look(
            app.settings
                .get::<String>(crate::settings::THEME_KEY)
                .as_deref(),
            &desktop,
            appearance,
        );
        let mut theme = Theme::of(dark, desktop);
        theme.code = crate::code_preview::CodeTheme::chosen(app, theme.is_dark);
        // Default is the palette's own code theme, where it has one for
        // the look code is drawn in.
        if &*theme.code.name == crate::code_preview::DEFAULT
            && let Some(name) = crate::desktop_style::palette_code(&app.settings, theme.code.dark)
        {
            theme.code.name = name.into();
        }
        theme.set_fonts(crate::fonts::resolve(app, text));
        theme.sizes = crate::sizes::Sizes::resolve(app);
        theme.opacity = Opacity::chosen(app, theme.desktop.contrast);
        if app
            .settings
            .get::<bool>(crate::settings::CARDS_KEY)
            .unwrap_or(crate::settings::CARDS_DEFAULT)
        {
            theme.as_cards();
        }
        theme.diagrams = theme.diagram_look(
            app.settings
                .get::<String>(crate::settings::DIAGRAM_COLORS_KEY)
                .as_deref()
                == Some("skwir"),
        );
        theme
    }

    /// How a document's diagrams are colored in this look: Mermaid's own
    /// theme for it, or (`own`) these tokens, a shape `code_bg` on `bg` as
    /// a code block is, lines `text_muted`, a note a tint of `warning`,
    /// what is under way or critical tints of `accent` and `error`, parts
    /// told apart by color the tags', branches the lanes'.
    pub fn diagram_look(&self, own: bool) -> skwir_core::inspection::DiagramLook {
        // A note's tint of `warning`, and a fill's of a mark, under `text`.
        const NOTE: f32 = 0.22;
        const TINT: f32 = 0.3;
        let bytes = |color: Hsla| {
            let [_, r, g, b] = crate::color::hex(color).to_be_bytes();
            [r, g, b]
        };
        skwir_core::inspection::DiagramLook {
            dark: self.is_dark,
            more_contrast: self.desktop.contrast == Contrast::More,
            page: bytes(self.bg),
            own: own.then(|| skwir_core::inspection::DiagramColors {
                ground: bytes(self.bg),
                surface: bytes(self.code_bg),
                fill: bytes(self.zebra),
                line: bytes(self.text_muted),
                text: bytes(self.text),
                muted: bytes(self.border),
                accent: bytes(self.accent),
                link: bytes(self.accent_text),
                note: bytes(self.bg.blend(self.warning.opacity(NOTE))),
                active: bytes(self.bg.blend(self.accent.opacity(TINT))),
                critical: bytes(self.bg.blend(self.error.opacity(TINT))),
                critical_line: bytes(self.error),
                palette: hues(self.tags).map(bytes),
                on_palette: hues(self.on_tags).map(bytes),
                lanes: self.lanes.map(bytes),
            }),
        }
    }

    /// The look drawn as cards on the window's frame (`ui.cards`,
    /// ADR-123): in a light look, whose chrome lies under the files, the
    /// bars lie between the frame (the chrome's gray, or the desktop's
    /// sidebar) and the files, `BAR` under the files and `EDGE` above the
    /// frame at least (`color::along`), so a card's bars stand apart from
    /// both; the text
    /// and the muted text the sidebar and the tabs write on the frame read
    /// there and on the bars, a pointer's hover laid on them, moved where
    /// they do not, as the guard moves a color (`Theme::derive`). Only
    /// then: apart by lines, the window is drawn as before.
    pub fn as_cards(&mut self) {
        let (text_ratio, mark_ratio) = self.desktop.contrast.ratios();
        if color::luminance(self.surface) < color::luminance(self.bg) {
            // A set step under the files, the card's edge on the frame what
            // is left: `EDGE` at least, where the frame gave way to text.
            let room = color::ratio(self.frame, self.bg);
            self.bar = color::along(self.bg, self.frame, BAR.min(room / EDGE).max(1.));
        }
        // The card's edge drawn on the frame, in either look, as the lines
        // between areas were.
        self.card_edge = Some(color::readable(self.border, &[self.frame], CHROME));
        let hover = self.hover;
        let grounds = [
            self.bg,
            self.surface,
            self.bar,
            self.code_bg,
            self.zebra,
            self.frame,
        ]
        .into_iter()
        .flat_map(|ground| [ground, ground.blend(hover)])
        .collect::<Vec<_>>();
        self.text = guarded("text", self.text, &grounds, text_ratio);
        self.text_muted = guarded("text_muted", self.text_muted, &grounds, text_ratio);
        self.over_picture = over_picture(self.bg, self.text, text_ratio);
        // A step down towards the frame, halfway, giving way to the text
        // drawn there as the frame does.
        let (text, muted) = (self.text, self.text_muted);
        let reads = |ground: Hsla| {
            [text, muted]
                .iter()
                .all(|t| color::reads(*t, &[ground, ground.blend(hover)], text_ratio))
        };
        self.sunken_bg = toward(self.bg, self.frame, SUNKEN, reads);
        self.sunken_bar = toward(self.bar, self.frame, SUNKEN, reads);
        // The new grounds carry the accent and the outcomes too (the
        // sidebar's marks, a tab's, a footer's words): each still reads on
        // what `derive` guarded it on, and there.
        let new = [self.frame, self.bar, self.sunken_bar, self.sunken_bg];
        let on_new = [[self.bg, self.surface].as_slice(), new.as_slice()].concat();
        // A selection that is the accent (`derive`) stays one with it while
        // the accent's ink keeps its side.
        let one = (self.selection_bg, self.selection_text) == (self.accent, self.on_accent);
        let accent = guarded("accent", self.accent, &on_new, mark_ratio);
        (self.on_accent, self.accent) =
            on_mark(self.on_accent, accent, &on_new, text_ratio, mark_ratio);
        let lighter = |ink: Hsla, ground: Hsla| color::luminance(ink) > color::luminance(ground);
        if one
            && (self.selection_bg, self.selection_text) != (self.accent, self.on_accent)
            && lighter(self.on_accent, self.accent)
                == lighter(self.selection_text, self.selection_bg)
        {
            (self.selection_bg, self.selection_text) = (self.accent, self.on_accent);
            let (inks, grounds) = ([self.text, self.text_muted], [self.bg, self.surface]);
            self.highlight = band(self.accent, inks, grounds, text_ratio, 0.5);
            self.drop_target = band(self.accent, inks, grounds, text_ratio, 0.6);
        }
        let termed = [
            grounds.as_slice(),
            &new.map(|ground| ground.blend(hover)),
            new.as_slice(),
            &[self.bg.blend(self.term), self.surface.blend(self.term)],
        ]
        .concat();
        self.accent_text = guarded("accent_text", self.accent_text, &termed, text_ratio);
        self.error = guarded("error", self.error, &on_new, text_ratio);
        self.warning = guarded("warning", self.warning, &on_new, text_ratio);
        self.success = guarded("success", self.success, &on_new, text_ratio);
        self.cards = true;
    }

    /// The ground of the files of the pane drawn: a step down where it is
    /// a split's pane commands do not act on (`lowered`, as cards).
    pub fn files_ground(&self, lowered: bool) -> Hsla {
        if lowered {
            self.sunken_bg.opacity(self.opacity.files)
        } else {
            self.window_bg()
        }
    }

    /// The ground of the bars of the pane drawn (its row, its footer, its
    /// timeline, a banner): a step down where it is lowered, as
    /// `files_ground`.
    pub fn bar_ground(&self, lowered: bool) -> Hsla {
        if lowered {
            self.sunken_bar.opacity(self.opacity.interface)
        } else {
            self.window_bar()
        }
    }

    /// What the chrome around the panes shows where it is whole (the tab
    /// strip, the sidebar): the frame as cards, else `surface`.
    pub fn chrome_color(&self) -> Hsla {
        if self.cards { self.frame } else { self.surface }
    }
}

/// What is chosen (a row, a chip, a highlighted item), drawn so:
/// `selection_bg` under it, and everything drawn on it in `selection_text`,
/// which the guard keeps reading there: its words, its icons, its muted
/// shortcut and its chevron alike, whatever color each names (gpui's
/// `Styled::ground`). A desktop's selection may be dark in a light look,
/// or the accent itself (Noctalia's), where `text`, a muted icon or the
/// accent left on it does not read. What has a background of its own on
/// it (a tag's chip, a field) keeps its own colors, and so does all of it
/// under the pointer once a hover's background replaces the selection's.
/// Marks drawn as shapes (a box's border, a dot) are not ink: they are
/// chosen in `selection_text` where they are drawn.
pub trait Chosen: gpui::Styled + Sized {
    fn chosen(self, theme: &Theme) -> Self {
        self.ground(theme.selection_bg, theme.selection_text)
    }
}

impl<T: gpui::Styled> Chosen for T {}

#[cfg(test)]
mod tests {
    use super::*;

    /// A band laid on what is read (an alternate row, a column's header, a
    /// code block, a notice) tints its ground: on the ground whole, the
    /// token it is; on one that lets the desktop through, about as
    /// see-through as the ground, never a second ground under it. The
    /// preview panel's grounds are the preview's, its bars the chrome's
    /// (ADR-119).
    #[test]
    fn a_band_on_what_is_read_tints_its_ground() {
        for theme in [Theme::light(), Theme::dark()] {
            for token in [theme.zebra, theme.code_bg, theme.surface] {
                let tint = theme.on_bg(token);
                let (on, want) = (theme.bg.blend(tint).to_rgb(), token.to_rgb());
                for (got, want) in [(on.r, want.r), (on.g, want.g), (on.b, want.b)] {
                    assert!((got - want).abs() < 1. / 255., "{got} {want}");
                }
                // Over a ground at 60 %, it hides little more than it.
                let ground = 0.6;
                let laid = tint.a + ground * (1. - tint.a);
                assert!(laid < ground + 0.1, "{laid}");
            }
            let mut theme = theme;
            theme.opacity = Opacity {
                files: 1.,
                preview: 0.6,
                interface: 0.8,
            };
            let grounds = theme.preview_grounds();
            assert!((grounds.read.a - 0.6).abs() < 1e-6);
            assert!((grounds.letterbox.a - 0.6).abs() < 1e-6);
            assert!((grounds.chrome.a - 0.8).abs() < 1e-6);
            assert!((theme.window_bg().a - 1.).abs() < 1e-6);
            // A code view's own paper, as see-through as the rest.
            assert!((grounds.paper(theme.surface).a - 0.6).abs() < 1e-6);
            assert!(theme.opacity.see_through());
        }
    }

    /// A color, what it is drawn on, the ratio it must read at there, and
    /// whether those grounds are fills that give way (`readable_on`).
    struct Group {
        name: &'static str,
        fg: Hsla,
        grounds: Vec<Hsla>,
        ratio: f32,
        fill: bool,
    }

    /// `ground` laid on what a picture may hold: grays from black to
    /// white, and the primaries and their mixes at full strength.
    fn under_pictures(ground: Hsla) -> Vec<Hsla> {
        let grays = (0..=16u32).map(|step| {
            let v = (step * 255 / 16) & 0xff;
            Hsla::from(rgb(v << 16 | v << 8 | v))
        });
        let hues = [
            0xff_0000, 0x00_ff00, 0x00_00ff, 0xff_ff00, 0x00_ffff, 0xff_00ff,
        ]
        .map(|hex| Hsla::from(rgb(hex)));
        grays
            .chain(hues)
            .map(|picture| picture.blend(ground))
            .collect()
    }

    fn groups(t: &Theme, contrast: Contrast) -> Vec<Group> {
        let (text, mark) = contrast.ratios();
        let grounds = vec![
            t.bg,
            t.surface,
            t.code_bg,
            t.zebra,
            t.bg.blend(t.hover),
            t.surface.blend(t.hover),
        ];
        let termed = [
            grounds.as_slice(),
            &[t.bg.blend(t.term), t.surface.blend(t.term)],
        ]
        .concat();
        let on = |name, fg, grounds: &[Hsla], ratio, fill| Group {
            name,
            fg,
            grounds: grounds.to_vec(),
            ratio,
            fill,
        };
        let mut groups = vec![
            on("text", t.text, &grounds, text, false),
            on("text_muted", t.text_muted, &grounds, text, false),
            on(
                "selection_text",
                t.selection_text,
                &[t.selection_bg],
                text,
                true,
            ),
            on("on_accent", t.on_accent, &[t.accent], text, true),
            on("error", t.error, &[t.bg, t.surface], text, false),
            on("warning", t.warning, &[t.bg, t.surface], text, false),
            on("success", t.success, &[t.bg, t.surface], text, false),
            on("accent", t.accent, &[t.bg, t.surface], mark, false),
            on("accent_text", t.accent_text, &termed, text, false),
            on("surface", t.surface, &[t.bg], CHROME, false),
            on(
                "text",
                t.text,
                &[t.frame, t.frame.blend(t.hover)],
                text,
                false,
            ),
        ];
        if t.cards {
            groups.push(on(
                "text_muted",
                t.text_muted,
                &[t.frame, t.frame.blend(t.hover)],
                text,
                false,
            ));
        }
        groups.push(on(
            "over_picture",
            t.text,
            &under_pictures(t.over_picture),
            text,
            false,
        ));
        if contrast == Contrast::More {
            groups.push(on("border", t.border, &[t.bg, t.surface], 3., false));
            groups.push(on(
                "control_edge",
                t.control_edge,
                &[t.bg, t.surface],
                3.,
                false,
            ));
        }
        for (fg, tag) in t.on_tags.iter().zip(t.tags) {
            groups.push(on("on_tag", *fg, &[tag], mark, false));
        }
        groups
    }

    #[test]
    fn skwir_s_looks_read_in_either_contrast() {
        for dark in [false, true] {
            for contrast in [Contrast::Normal, Contrast::More] {
                let theme = Theme::derive(&Base::own(dark), contrast);
                for g in groups(&theme, contrast) {
                    assert!(
                        color::reads(g.fg, &g.grounds, g.ratio),
                        "{} in the {} look, {contrast:?}",
                        g.name,
                        if dark { "dark" } else { "light" }
                    );
                }
            }
        }
    }

    #[test]
    fn any_scheme_reads_wherever_a_color_could() {
        // A scheme of any colors, a light one or a dark one: each color
        // reads on its grounds, unless no color could (a ground of middle
        // gray under text asked to read at 7:1); a fill always gives way.
        let mut seed = 0x2545_f491_u32;
        let mut next = move |low: u32, high: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            low + seed % (high - low + 1)
        };
        let mut gray = |low, high| {
            let [r, g, b] = [(); 3].map(|()| next(low, high));
            Hsla::from(rgb(r << 16 | g << 8 | b))
        };
        for case in 0..400 {
            let dark = case % 2 == 1;
            let (ground, ink) = if dark {
                ((0, 90), (120, 255))
            } else {
                ((170, 255), (0, 140))
            };
            let bg = gray(ground.0, ground.1);
            let accent = gray(0, 255);
            // A desktop's selection that is its accent, with the ink it
            // names for both, whichever side of it.
            let accent_ink = (case % 7 == 0).then(|| gray(0, 255));
            let selection = match accent_ink {
                Some(ink) => Some((accent, ink)),
                None => (case % 4 == 0).then(|| (gray(0, 255), gray(0, 255))),
            };
            let base = Base {
                dark,
                bg,
                surface: gray(ground.0, ground.1),
                text: gray(ink.0, ink.1),
                text_muted: (case % 3 == 0).then(|| gray(0, 255)),
                zebra: None,
                border: (case % 5 == 0).then(|| gray(0, 255)),
                outline: None,
                accent,
                accent_ink,
                selection,
                error: gray(0, 255),
                warning: gray(0, 255),
                success: gray(0, 255),
                terminal: None,
                sidebar: (case % 3 == 1).then(|| gray(0, 255)),
            };
            for contrast in [Contrast::Normal, Contrast::More] {
                let theme = Theme::derive(&base, contrast);
                for g in groups(&theme, contrast) {
                    let could = [gpui::black(), gpui::white()]
                        .iter()
                        .any(|c| color::reads(*c, &g.grounds, g.ratio));
                    assert!(
                        color::reads(g.fg, &g.grounds, g.ratio) || (!g.fill && !could),
                        "case {case}, {}, {contrast:?}: {base:?}",
                        g.name
                    );
                }
                // As cards, the text and the muted text read on every ground
                // they are guarded on, a sidebar's frame among them.
                let mut cards = theme.clone();
                cards.as_cards();
                let (ratio, _) = contrast.ratios();
                let grounds = [
                    cards.bg,
                    cards.surface,
                    cards.bar,
                    cards.code_bg,
                    cards.zebra,
                    cards.frame,
                ]
                .into_iter()
                .flat_map(|ground| [ground, ground.blend(cards.hover)])
                .collect::<Vec<_>>();
                let could = [gpui::black(), gpui::white()]
                    .iter()
                    .any(|c| color::reads(*c, &grounds, ratio));
                for text in [cards.text, cards.text_muted] {
                    assert!(
                        color::reads(text, &grounds, ratio) || !could,
                        "case {case}, cards, {contrast:?}: {base:?}"
                    );
                }
                // A pill over a picture, its ground made again for the
                // text the cards moved.
                assert!(
                    color::reads(cards.text, &under_pictures(cards.over_picture), ratio)
                        || !color::reads(cards.text, &[cards.bg], ratio),
                    "case {case}, cards over_picture, {contrast:?}: {base:?}"
                );
                // And what marks them: the accent, what is written on it,
                // the words that say how something went.
                let (_, mark) = contrast.ratios();
                let new = [
                    cards.bg,
                    cards.surface,
                    cards.frame,
                    cards.bar,
                    cards.sunken_bar,
                    cards.sunken_bg,
                ];
                let reachable = |ratio| {
                    [gpui::black(), gpui::white()]
                        .iter()
                        .any(|c| color::reads(*c, &new, ratio))
                };
                assert!(
                    color::reads(cards.accent, &new, mark) || !reachable(mark),
                    "case {case}, cards accent, {contrast:?}: {base:?}"
                );
                assert!(
                    color::reads(cards.on_accent, &[cards.accent], ratio),
                    "case {case}, cards on_accent, {contrast:?}: {base:?}"
                );
                for said in [cards.accent_text, cards.error, cards.warning, cards.success] {
                    assert!(
                        color::reads(said, &new, ratio) || !reachable(ratio),
                        "case {case}, cards outcome, {contrast:?}: {base:?}"
                    );
                }
            }
        }
    }

    /// The frame lies a step under the files' ground and under the
    /// chrome's: the chrome's own gray where that lies under the files (a
    /// light look), `ROOM` under them at least, else `CHROME` under them.
    /// As cards, a card's bars stand `BAR` from the files and `EDGE` from
    /// the frame at least; apart by lines, nothing moves (ADR-123, amended
    /// 2026-11-08).
    #[test]
    fn the_frame_lies_a_step_under_the_files() {
        let y = color::luminance;
        let mut themes = vec![Theme::light(), Theme::dark()];
        themes.extend(
            crate::palettes::PALETTES
                .iter()
                .flat_map(|palette| [false, true].map(|dark| palette.base(dark)))
                .flatten()
                .map(|base| Theme::derive(&base, Contrast::Normal)),
        );
        for t in &themes {
            for ground in [t.bg, t.surface] {
                assert!(
                    y(t.frame) <= y(ground),
                    "{:?} under {ground}",
                    t.frame.to_rgb()
                );
            }
            let chrome_under = y(t.surface) < y(t.bg);
            // `ROOM` under the files in a light look, `CHROME` in a dark
            // one; less only where the text drawn on it would read no more,
            // never above the chrome's gray where the text reads on that.
            // Nothing lies under a black ground.
            let room = if chrome_under { ROOM } else { CHROME };
            let reach = (y(t.bg) + 0.05) / room - 0.05;
            if reach >= 0. && color::ratio(t.frame, t.bg) < room - 1e-3 {
                let below = color::below(t.frame, &[t.bg], room);
                assert!(
                    !color::reads(t.text, &[below, below.blend(t.hover)], 4.5),
                    "frame {:06x} on {:06x}",
                    color::hex(t.frame),
                    color::hex(t.bg)
                );
            }
            assert_eq!(
                (t.bar, t.sunken_bg, t.sunken_bar),
                (t.surface, t.bg, t.surface)
            );
            let mut cards = t.clone();
            cards.as_cards();
            assert_eq!(cards.frame, t.frame);
            // The bars `BAR` from the files and `EDGE` from the frame where
            // it has the room; in a dark look the chrome's gray, further.
            let (to_frame, to_files) = (
                color::ratio(cards.bar, cards.frame),
                color::ratio(cards.bar, cards.bg),
            );
            if chrome_under {
                let room = color::ratio(cards.frame, cards.bg);
                let aimed = BAR.min(room / EDGE);
                assert!((to_files - aimed).abs() < 0.003, "{to_files} for {aimed}");
                assert!(to_frame >= EDGE.min(room) - 0.003, "{to_frame}");
            } else {
                assert_eq!(cards.bar, cards.surface);
                assert!(to_frame >= CHROME - 0.003 && to_files >= CHROME - 0.003);
            }
            // The text and the muted text read on each ground the cards add,
            // a hover laid on it; a split's other pane is a step down, never
            // above the pane's own.
            // Outlined in the lines' color, a step apart from the frame.
            let edge = cards.card_edge.expect("cards are outlined");
            assert!(color::ratio(edge, cards.frame) >= CHROME - 0.003);
            for ground in [cards.frame, cards.bar, cards.sunken_bg, cards.sunken_bar] {
                for text in [cards.text, cards.text_muted] {
                    assert!(color::reads(
                        text,
                        &[ground, ground.blend(cards.hover)],
                        4.5
                    ));
                }
            }
            for (sunken, ground) in [(cards.sunken_bg, cards.bg), (cards.sunken_bar, cards.bar)] {
                assert!(y(sunken) <= y(ground) + 1e-4);
                assert!(y(sunken) >= y(cards.frame) - 1e-4);
            }
        }
        // Skwir's own: the dark frame as it was drawn, the light one under
        // the chrome's gray (#f0f0f0), stepped down to make room, the bars
        // and the other pane's files between.
        let channel = |color: Hsla| color::hex(color) >> 16;
        assert!((0x15..=0x17).contains(&channel(Theme::dark().frame)));
        let mut light = Theme::light();
        light.as_cards();
        assert!((0xee..=0xf0).contains(&channel(light.frame)));
        assert!((0xf1..=0xf3).contains(&channel(light.bar)));
        assert!((0xf3..=0xf6).contains(&channel(light.sunken_bg)));
        // Its cards outlined in the lines' color, `border`: darker than
        // the frame in the light look, lighter in the dark one, as the
        // lines were; the look apart by lines none.
        let edge = light.card_edge.expect("a light look's cards are outlined");
        assert_eq!(edge, light.border);
        assert!(color::luminance(edge) < color::luminance(light.frame));
        let mut dark = Theme::dark();
        dark.as_cards();
        let edge = dark.card_edge.expect("a dark look's cards are outlined");
        assert_eq!(edge, dark.border);
        assert!(color::luminance(edge) > color::luminance(dark.frame));
        assert_eq!(Theme::light().card_edge, None);
    }

    /// A desktop's own sidebar color is the frame where it lies under the
    /// files, `ROOM` under them at least, the bars between it and them; a
    /// dark look's, lighter than its files, is not (ADR-071 and ADR-123,
    /// amended 2026-11-08).
    #[test]
    fn a_desktop_s_sidebar_is_the_frame_under_the_files() {
        let color = |value: u32| Hsla::from(rgb(value));
        let base = |[bg, surface, text]: [u32; 3], sidebar: Option<u32>, dark| Base {
            dark,
            bg: color(bg),
            surface: color(surface),
            text: color(text),
            sidebar: sidebar.map(color),
            ..Base::own(dark)
        };
        let cards = |base: &Base| {
            let mut theme = Theme::derive(base, Contrast::Normal);
            theme.as_cards();
            theme
        };
        let fits = |t: &Theme| {
            let (to_frame, to_files) = (color::ratio(t.bar, t.frame), color::ratio(t.bar, t.bg));
            (to_files - BAR).abs() < 0.003 && to_frame >= EDGE - 0.003
        };
        // A shell's sheet (Noctalia's colors): the window as light as the
        // view, the sidebar apart, as Dolphin's window under its view.
        let shell = [0xfaf9f9, 0xfaf9f9, 0x1a1c1c];
        // Its sidebar (1.105:1) leaves the bars their room: worn as it is.
        let worn = cards(&base(shell, Some(0xeeeeed), false));
        assert_eq!(color::hex(worn.frame), 0xeeeeed);
        assert!(fits(&worn));
        // Without it, the chrome's gray, as the window is set apart, moved
        // down to the room the bars take: lighter than the sidebar's.
        let without = cards(&base(shell, None, false));
        assert!(color::luminance(without.frame) <= color::luminance(without.surface));
        assert!((color::ratio(without.frame, without.bg) - ROOM).abs() < 0.003);
        assert!(color::luminance(without.frame) > color::luminance(worn.frame));
        assert!(fits(&without));
        // adw-gtk3's, its sidebar 1.19:1 under its view.
        let adw = cards(&base([0xffffff, 0xfafafb, 0x333334], Some(0xebebed), false));
        assert_eq!(color::hex(adw.frame), 0xebebed);
        assert!(fits(&adw));
        // A sidebar nearer the files than the room the bars take is moved
        // to it.
        let near = cards(&base([0xffffff, 0xf0f0f0, 0x202020], Some(0xfcfcfc), false));
        assert!(color::ratio(near.frame, near.bg) >= ROOM - 0.003);
        assert!(fits(&near));
        // adw-gtk3-dark's sidebar, lighter than its files: the frame stays
        // a step under them, the bars the chrome's.
        let night = [0x1d1d20, 0x242428, 0xffffff];
        let dark = cards(&base(night, Some(0x2e2e32), true));
        assert_eq!(dark.frame, cards(&base(night, None, true)).frame);
        assert_eq!(dark.bar, dark.surface);
        // Apart by lines, nothing else moves: the bars are the chrome's.
        let lines = Theme::derive(&base(shell, Some(0xeeeeed), false), Contrast::Normal);
        assert_eq!(
            (lines.bar, lines.sunken_bar),
            (lines.surface, lines.surface)
        );
    }

    /// A desktop's selection dark in a light look (Noctalia's teal, its
    /// text white): what is chosen is written in its own text color, and
    /// a line pointed at is a fainter band, on which the text and the
    /// muted text still read.
    #[test]
    fn a_dark_selection_is_written_on_in_its_own_color() {
        let color = |value: u32| Hsla::from(rgb(value));
        let base = Base {
            bg: color(0xfaf9f9),
            surface: color(0xeeeeed),
            text: color(0x1a1c1c),
            selection: Some((color(0x416165), color(0xffffff))),
            ..Base::own(false)
        };
        let theme = Theme::derive(&base, Contrast::Normal);
        assert!(color::reads(
            theme.selection_text,
            &[theme.selection_bg],
            4.5
        ));
        assert!(!color::reads(theme.text, &[theme.selection_bg], 4.5));
        assert!(theme.drop_target.a < 0.6);
        assert!(theme.highlight.a < 0.5);
        for t in [theme.text, theme.text_muted] {
            let on = [
                theme.bg.blend(theme.highlight),
                theme.surface.blend(theme.highlight),
            ];
            assert!(color::reads(t, &on, 4.5));
        }
        // Skwir's own light look keeps its bands; its dark one's muted text
        // read on neither at half and more (0.4 each).
        let (light, dark) = (Theme::light(), Theme::dark());
        assert!((light.highlight.a - 0.5).abs() < 1e-3 && (light.drop_target.a - 0.6).abs() < 1e-3);
        assert!(dark.highlight.a < 0.5 && dark.drop_target.a < 0.6);
    }

    #[test]
    fn skwir_s_steps_give_its_hand_picked_colors_again() {
        let near = |a: Hsla, b: u32, units: f32| {
            let (a, b) = (a.to_rgb(), rgb(b));
            [a.r - b.r, a.g - b.g, a.b - b.b]
                .iter()
                .all(|d| d.abs() * 255. <= units)
        };
        let light = Theme::light();
        for (token, was) in [
            (light.zebra, 0xf4f5f6),
            (light.code_bg, 0xf0f1f3),
            (light.bg.blend(light.hover), 0xe9eef7),
            (light.border, 0xd8d8d8),
            (light.block_rest, 0xdcdcdc),
            (light.map_grid, 0xe6e6e6),
            (light.selection_bg, 0xd6e4ff),
            (light.selection_text, 0x0b2a6b),
        ] {
            assert!(near(token, was, 2.5), "{was:06x}: {:?}", token.to_rgb());
        }
        let dark = Theme::dark();
        for (token, was) in [
            (dark.zebra, 0x232323),
            (dark.code_bg, 0x292b2f),
            (dark.bg.blend(dark.hover), 0x2b3038),
            (dark.border, 0x3a3a3a),
            (dark.block_rest, 0x383838),
            (dark.map_grid, 0x2c2c2c),
            // A little lighter than picked (0x9a9a9a): it reads on the
            // hover laid on the sidebar too (2026-10-27).
            (dark.text_muted, 0x9e9e9e),
            (dark.selection_text, 0xffffff),
        ] {
            assert!(near(token, was, 2.5), "{was:06x}: {:?}", token.to_rgb());
        }
        // The selection takes the accent's hue, a little bluer than it was.
        assert!(near(dark.selection_bg, 0x2c4f8a, 5.));
    }

    #[test]
    fn real_schemes_read_in_either_contrast() {
        // As read 2026-10-20 from Breeze 6.7.5's schemes, adw-gtk3 6.5 and
        // Materia 20210322, and 2026-12-07 from Linux Mint 22.3's Mint-Y-Aqua
        // (`kde_scheme`, `gtk_theme`): bg, surface, text, text_muted, zebra,
        // border, accent, selection, error, warning, success; 0 where the
        // scheme says none. Each reads, and the selection's text stays on
        // its side of the selection.
        let schemes: [(&str, [u32; 12]); 8] = [
            (
                "Breeze Light",
                [
                    0xffffff, 0xeff0f1, 0x232629, 0x707d8a, 0xf7f7f7, 0, 0x3daee9, 0x3daee9,
                    0xffffff, 0xda4453, 0xf67400, 0x27ae60,
                ],
            ),
            (
                "Breeze Dark",
                [
                    0x141618, 0x202326, 0xfcfcfc, 0xa1a9b1, 0x1d1f22, 0, 0x3daee9, 0x3daee9,
                    0xfcfcfc, 0xda4453, 0xf67400, 0x27ae60,
                ],
            ),
            (
                "adw-gtk3",
                [
                    0xffffff, 0xfafafb, 0x333334, 0, 0, 0, 0x3584e4, 0x3584e4, 0xffffff, 0xba161e,
                    0xbe8908, 0x26a169,
                ],
            ),
            (
                "adw-gtk3 dark",
                [
                    0x1d1d20, 0x222226, 0xffffff, 0, 0, 0, 0x3584e4, 0x3584e4, 0xffffff, 0xd9777e,
                    0xefc96c, 0x7dc7a5,
                ],
            ),
            (
                "Materia",
                [
                    0xffffff, 0xf9f9f9, 0x212121, 0, 0, 0xe0e0e0, 0x1967d2, 0x1967d2, 0xffffff,
                    0xd93025, 0xf9ab00, 0x1e8e3e,
                ],
            ),
            (
                "Materia dark",
                [
                    0x1e1e1e, 0x121212, 0xe2e2e2, 0, 0, 0x393939, 0x8ab4f8, 0x8ab4f8, 0x000000,
                    0xf28b82, 0xfdd663, 0x81c995,
                ],
            ),
            (
                "Mint-Y-Aqua",
                [
                    0xffffff, 0xf8f8f9, 0x303030, 0, 0, 0xc8c8ce, 0x1f9ede, 0x1f9ede, 0xffffff,
                    0xfc4138, 0xf27835, 0x73d216,
                ],
            ),
            (
                "Mint-Y-Dark-Aqua",
                [
                    0x2e2e33, 0x2e2e33, 0xdadada, 0, 0, 0x202023, 0x1f9ede, 0x1f9ede, 0xffffff,
                    0xfc4138, 0xf27835, 0x73d216,
                ],
            ),
        ];
        for (
            name,
            [
                bg,
                surface,
                text,
                muted,
                zebra,
                border,
                accent,
                sel_bg,
                sel_text,
                error,
                warning,
                success,
            ],
        ) in schemes
        {
            let color = |value: u32| Hsla::from(rgb(value));
            let some = |value: u32| (value != 0).then(|| color(value));
            let base = Base {
                dark: name.contains("Dark") || name.contains("dark"),
                bg: color(bg),
                surface: color(surface),
                text: color(text),
                text_muted: some(muted),
                zebra: some(zebra),
                border: some(border),
                outline: None,
                accent: color(accent),
                // Each one's selection is its accent: the ink it names for
                // both (`desktop_style::base`).
                accent_ink: (sel_bg == accent).then(|| color(sel_text)),
                selection: Some((color(sel_bg), color(sel_text))),
                error: color(error),
                warning: color(warning),
                success: color(success),
                terminal: None,
                sidebar: None,
            };
            assert!(base.accent_ink.is_some(), "{name}");
            for contrast in [Contrast::Normal, Contrast::More] {
                let theme = Theme::derive(&base, contrast);
                for g in groups(&theme, contrast) {
                    assert!(
                        color::reads(g.fg, &g.grounds, g.ratio),
                        "{} of {name}, {contrast:?}",
                        g.name
                    );
                }
                // The selection's text on the side the desktop chose; the
                // selection drawn as the accent, fill and ink, wherever the
                // accent's ink kept that side too, as cards as well.
                let lighter =
                    |text: Hsla, ground: Hsla| color::luminance(text) > color::luminance(ground);
                let chosen = lighter(color(sel_text), color(sel_bg));
                let mut cards = theme.clone();
                cards.as_cards();
                for t in [&theme, &cards] {
                    let one = (t.selection_bg, t.selection_text) == (t.accent, t.on_accent);
                    assert_eq!(
                        lighter(t.selection_text, t.selection_bg),
                        chosen,
                        "the selection's text of {name}, {contrast:?}, cards: {}",
                        t.cards
                    );
                    assert_eq!(
                        one,
                        lighter(t.on_accent, t.accent) == chosen,
                        "{name}, {contrast:?}, cards: {}",
                        t.cards
                    );
                }
                // Apart only where no fill is both under white and a mark on
                // a dark chrome: Mint-Y-Dark's, set apart lighter from its
                // view (`CHROME`), and any dark look at more contrast, where
                // a fill white reads on at 7:1 marks no dark chrome at 4.5:1.
                let apart = chosen
                    && base.dark
                    && (contrast == Contrast::More || name == "Mint-Y-Dark-Aqua");
                assert_eq!(
                    (theme.selection_bg, theme.selection_text) != (theme.accent, theme.on_accent),
                    apart,
                    "{name}, {contrast:?}"
                );
            }
        }
    }

    /// Where a fill white reads on at 4.5:1 and one that marks the chrome
    /// at 3:1 lie within a sliver of each other (Mint-Y-Dark-Aqua's blue,
    /// `#1f9ede`, on its view's `#2e2e33`, a chrome a little darker:
    /// luminance 0.18333 at most for the one, 0.18319 at least for the
    /// other), the accent lies in it, white on it: the guards' aims, a little
    /// past each ratio, leave nothing between them there.
    #[test]
    fn the_accent_lies_between_its_ink_and_its_chrome() {
        let color = |value: u32| Hsla::from(rgb(value));
        let base = Base {
            dark: true,
            bg: color(0x2e2e33),
            surface: color(0x26262a),
            text: color(0xdadada),
            accent: color(0x1f9ede),
            accent_ink: Some(gpui::white()),
            selection: Some((color(0x1f9ede), gpui::white())),
            ..Base::own(true)
        };
        let theme = Theme::derive(&base, Contrast::Normal);
        assert_eq!(theme.surface, base.surface, "set apart already");
        assert_eq!(theme.on_accent, gpui::white());
        let (ink, mark) = (
            color::ratio(theme.on_accent, theme.accent),
            color::ratio(theme.accent, theme.bg),
        );
        assert!(ink >= 4.5 && mark >= 3., "{ink} {mark}");
        // Within the margin the guards aim at: neither aim reached.
        assert!(ink < 4.5 * 1.002 && mark < 3. * 1.002, "{ink} {mark}");
        assert!((hue_of(theme.accent) - hue_of(color(0x1f9ede))).abs() < 0.02);
        assert_eq!(theme.selection_bg, theme.accent);
    }

    /// Where no fill is both under a dark desktop's white and a mark on
    /// its chrome, the accent stays as the desktop has it and its ink turns
    /// dark, moved as any foreground (`on_mark`'s last step): Breeze Dark's
    /// blue asking for more contrast; Mint-Y-Dark-Aqua's, whose chrome is
    /// set apart lighter, as drawn. Its selection keeps the white, on its
    /// blue deepened.
    #[test]
    fn a_dark_desktop_s_accent_stays_and_its_ink_turns() {
        let color = |value: u32| Hsla::from(rgb(value));
        let white = gpui::white();
        let (grounds, blue) = ([color(0x141618), color(0x202326)], color(0x3daee9));
        let (on, fill) = on_mark(white, blue, &grounds, 7., 4.5);
        assert_eq!(fill, blue);
        assert!(color::luminance(on) < color::luminance(blue));
        assert!(color::reads(on, &[fill], 7.));
        let base = Base {
            dark: true,
            bg: color(0x2e2e33),
            surface: color(0x2e2e33),
            text: color(0xdadada),
            border: Some(color(0x202023)),
            outline: None,
            accent: color(0x1f9ede),
            accent_ink: Some(white),
            selection: Some((color(0x1f9ede), white)),
            ..Base::own(true)
        };
        let theme = Theme::derive(&base, Contrast::Normal);
        assert_eq!(color::hex(theme.accent), 0x1f9ede);
        assert!(color::luminance(theme.on_accent) < color::luminance(theme.accent));
        assert!(color::reads(theme.on_accent, &[theme.accent], 4.5));
        assert!(color::reads(theme.accent, &[theme.bg, theme.surface], 3.));
        assert_eq!(theme.selection_text, white);
        assert!(color::luminance(theme.selection_bg) < color::luminance(theme.accent));
        assert!(color::reads(white, &[theme.selection_bg], 4.5));
    }

    fn hue_of(color: Hsla) -> f32 {
        let lab = Oklab::of(color);
        lab.b.atan2(lab.a)
    }

    /// A pill over a picture lets some of it through in skwir's own looks;
    /// more contrast asks more of its ground.
    #[test]
    fn a_pill_over_a_picture_lets_it_through() {
        for dark in [false, true] {
            let normal = Theme::derive(&Base::own(dark), Contrast::Normal)
                .over_picture
                .a;
            let more = Theme::derive(&Base::own(dark), Contrast::More)
                .over_picture
                .a;
            assert!(
                normal < 1. && normal <= more,
                "dark: {dark}: {normal}, {more}"
            );
        }
    }

    #[test]
    fn every_palette_reads_in_either_contrast() {
        for palette in &crate::palettes::PALETTES {
            for dark in [false, true] {
                let Some(base) = palette.base(dark) else {
                    continue;
                };
                for contrast in [Contrast::Normal, Contrast::More] {
                    let theme = Theme::derive(&base, contrast);
                    for g in groups(&theme, contrast) {
                        assert!(
                            color::reads(g.fg, &g.grounds, g.ratio),
                            "{} of {}, dark: {dark}, {contrast:?}",
                            g.name,
                            palette.name().english()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_palette_looks_like_itself_as_drawn() {
        // The guard may move a palette's chrome, text and accent only a
        // little at the contrast most ask for: one it rewrites is no
        // longer that palette. Solarized's text, 4.13:1 on its light
        // ground and less on its chrome under a hover, moves the most
        // (0.063 in Oklab's lightness). An accent neither ink reads on
        // deepens under white instead of taking dark gray (ADR-071, point
        // 5, amended 2026-12-07): Everforest's light olive, 0.109.
        const MOST: f32 = 0.07;
        const FILL: f32 = 0.11;
        for palette in &crate::palettes::PALETTES {
            for dark in [false, true] {
                let Some(base) = palette.base(dark) else {
                    continue;
                };
                let theme = Theme::derive(&base, Contrast::Normal);
                assert_eq!(theme.bg, base.bg, "a ground never moves");
                for (name, written, drawn) in [
                    ("surface", base.surface, theme.surface),
                    ("text", base.text, theme.text),
                    ("accent", base.accent, theme.accent),
                ] {
                    let moved = (Oklab::of(drawn).l - Oklab::of(written).l).abs();
                    let most = if name == "accent" { FILL } else { MOST };
                    assert!(
                        moved <= most,
                        "{name} of {}, dark: {dark}, moved {moved:.3}",
                        palette.name().english()
                    );
                }
                if let Some(terminal) = base.terminal {
                    assert_eq!(theme.terminal, terminal, "its own terminal colors");
                }
            }
        }
    }

    /// A desktop's white on its middle blue (Linux Mint's Mint-Y, 3:1;
    /// KDE's Breeze, 2.5:1) stays white, the blue deepened under it, its
    /// hue kept: WCAG 2's ratio alone made it dark gray, which reads
    /// poorly to the eye. Mint's accent, which no ink reads on, takes
    /// white too.
    #[test]
    fn white_on_a_desktop_s_middle_blue_stays_white() {
        let color = |value: u32| Hsla::from(rgb(value));
        let hue = |c: Hsla| {
            let lab = Oklab::of(c);
            lab.b.atan2(lab.a)
        };
        for (name, bg, text, blue) in [
            ("Mint-Y", 0xffffff, 0x303030, 0x1f9ede),
            ("Breeze", 0xeff0f1, 0x232629, 0x3daee9),
        ] {
            let base = Base {
                bg: color(bg),
                surface: color(bg),
                text: color(text),
                accent: color(blue),
                selection: Some((color(blue), gpui::white())),
                ..Base::own(false)
            };
            for contrast in [Contrast::Normal, Contrast::More] {
                let theme = Theme::derive(&base, contrast);
                let (ratio, _) = contrast.ratios();
                let fill = theme.selection_bg;
                assert_eq!(theme.selection_text, gpui::white(), "{name}");
                assert!(color::reads(gpui::white(), &[fill], ratio), "{name}");
                assert!(color::luminance(fill) < color::luminance(color(blue)));
                assert!((hue(fill) - hue(color(blue))).abs() < 0.02, "{name}");
            }
        }
        let mint = Base {
            text: color(0x303030),
            accent: color(0x1f9ede),
            ..Base::own(false)
        };
        let theme = Theme::derive(&mint, Contrast::Normal);
        assert_eq!(theme.on_accent, gpui::white());
        assert!(color::reads(theme.on_accent, &[theme.accent], 4.5));
    }

    #[test]
    fn a_scheme_s_own_colors_are_kept_where_they_read() {
        let muted = Hsla::from(rgb(0x555555));
        let selection = (Hsla::from(rgb(0x3daee9)), Hsla::from(rgb(0x000000)));
        let base = Base {
            text_muted: Some(muted),
            selection: Some(selection),
            ..Base::own(false)
        };
        let theme = Theme::derive(&base, Contrast::Normal);
        assert_eq!(theme.text_muted, muted);
        assert_eq!((theme.selection_bg, theme.selection_text), selection);
    }

    #[test]
    fn what_is_written_on_a_block_reads_on_every_fill() {
        let kinds = [
            None,
            Some(Kind::Folder),
            Some(Kind::Video),
            Some(Kind::Image),
            Some(Kind::Audio),
            Some(Kind::Document),
            Some(Kind::Spreadsheet),
            Some(Kind::Presentation),
            Some(Kind::Text),
            Some(Kind::Archive),
            Some(Kind::Font),
            Some(Kind::Program),
        ];
        // At the ratio text needs at each contrast the desktop asks for:
        // 7:1 where it asks for more.
        let looks = [Contrast::Normal, Contrast::More]
            .into_iter()
            .flat_map(|contrast| [false, true].map(|dark| (dark, contrast)));
        for (dark, contrast) in looks {
            let t = Theme::derive(&Base::own(dark), contrast);
            let (least, _) = contrast.ratios();
            let mut fills = Vec::new();
            for depth in 0..2 {
                for index in 0..BLOCK_HUES {
                    fills.push(t.block(index, true, depth));
                    fills.push(t.block(index, false, depth));
                }
                fills.extend((0..AGES).map(|age| t.block_age(age, depth)));
                for kind in kinds {
                    fills.extend([0., 0.5, 1.].map(|share| t.block_kind(kind, share, depth)));
                }
            }
            for ground in fills.iter().flat_map(|fill| [fill.closed, fill.open]) {
                let ratio = color::ratio(t.block_text, ground);
                assert!(
                    ratio >= least,
                    "{ratio:.2}:1 on {ground:?}, dark: {dark}, {contrast:?}"
                );
            }
        }
    }

    #[test]
    fn the_three_pairs_that_did_not_read_now_do() {
        // 2026-10-19: muted text on the light sidebar (4.35:1), a warning
        // on the light look (4.06:1), white on the dark look's accent
        // (2.42:1).
        let (light, dark) = (Theme::light(), Theme::dark());
        assert!(color::ratio(light.text_muted, light.surface) >= 4.5);
        assert!(color::ratio(light.warning, light.bg) >= 4.5);
        assert!(color::ratio(dark.on_accent, dark.accent) >= 4.5);
        assert!(color::luminance(dark.on_accent) < color::luminance(dark.accent));
        assert_eq!(light.on_accent, gpui::white());
    }
}
