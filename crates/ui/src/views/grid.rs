//! The grid (gallery) view: thumbnail tiles in a `UniformGrid`, whose
//! column count and gutters are decided in prepaint from the element's real
//! width.
//!
//! A tile is what the pointer can hit: the picture, standing on the bottom of
//! its box so the name is always right under it, and up to three lines of
//! name. An icon fills the box like a square thumbnail does; smaller, it
//! would float above its name with a blank on top. The gutters between tiles
//! belong to the rubber band.
//!
//! A row is as tall as its longest name needs, so a row of short names gives
//! its space back; a tile beside a longer name keeps its own height, hanging
//! from the top of the row, so its highlight hugs its own picture and name
//! (as Dolphin's does). That takes knowing how many lines each name wraps to
//! before anything is drawn: `GridView::measure` counts them with the text
//! system's line wrapper, once per change of the order drawn (arrivals
//! count once placed in it), the zoom or the font, never per frame. The
//! label is then clamped to that count, so a wrapper that disagrees with
//! the shaper by a word costs an ellipsis, not a name drawn over the next
//! row. A name cut keeps its first lines whole and its end on the last
//! (vendored patch 0037: Zed's gpui cuts a clamped text in the middle to a
//! single line).
//!
//! Under the name, a line for each caption the user chose (`CAPTIONS`, off
//! until chosen): its tags, or one of the list's details. Every tile has
//! the same lines, said or blank, so its height is still its name's and
//! the captions', never what its metadata holds.

use crate::sides::Sides;
use crate::sizes::TextSizes;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use gpui::{AnyElement, Context, Window, div, prelude::*, px, size};
use skwir_core::EntryId;
use skwir_core::thumbs::ThumbSize;
use skwir_core::words;
use skwir_core::words::Words;

use crate::elements::uniform_grid::{
    GridGroups, HeadingAt, TileHeights, UniformGridScrollHandle,
    math::{Over, Top},
    uniform_grid,
};
use crate::elements::zoom_wheel::{self, Zoomed};
use crate::icons;
use crate::shell::Shell;
use crate::sizes::{Part, Scale};
use crate::theme::Theme;
use crate::thumbs::ThumbView;
use crate::view::{Nav, PaneView};
use crate::views::arriving::PillOn;
use crate::views::groups::{self, Tile};
use crate::views::list::{COLUMNS, Detail, PerColumn, RowData, files_scale};

/// Zoom steps for `ui.zoom`: the side of a tile's box.
pub const ZOOMS: [u32; 5] = [64, 96, 128, 192, 256];
/// The step a new window opens at, and Ctrl+0 returns to.
pub const DEFAULT_ZOOM: u32 = 128;

/// What a tile can say under its name, a line each: its tags, or one of
/// the list's details (`views::list::COLUMNS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caption {
    Tags,
    Detail(Detail),
}

/// A caption: everything about it, once. Settings, the View menu and the
/// tiles read `CAPTIONS`.
pub struct CaptionSpec {
    pub caption: Caption,
    /// Whether tiles say it (`ui.grid_caption_*`), off until chosen. What
    /// it is called and what Settings says of it are `label_words`,
    /// `title_words` and `description_words`.
    pub setting: &'static str,
}

impl CaptionSpec {
    /// The criterion that sorts by what it says: the View menu lists the
    /// captions in the sort's order and groups.
    pub fn sorts_by(&self) -> skwir_core::SortKey {
        match self.caption {
            Caption::Tags => skwir_core::SortKey::Tags,
            Caption::Detail(detail) => detail.column().sort,
        }
    }

    /// What the View menu calls it: the title of the criterion it says
    /// (`SortKey::title_words`).
    pub fn label_words(&self) -> Words {
        self.sorts_by().title_words()
    }

    /// What Settings calls it.
    pub fn title_words(&self) -> Words {
        match self.caption {
            Caption::Tags => words!(
                grid_caption_tags_title = "Tags under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Folder) => words!(
                grid_caption_folder_title = "Folder under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Deleted) => words!(
                grid_caption_deleted_title = "Deletion under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Size) => words!(
                grid_caption_size_title = "Size under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Dimensions) => words!(
                grid_caption_dimensions_title = "Dimensions under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Duration) => words!(
                grid_caption_duration_title = "Duration under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Modified) => words!(
                grid_caption_modified_title = "Modification under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Created) => words!(
                grid_caption_created_title = "Creation under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Accessed) => words!(
                grid_caption_accessed_title = "Last access under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Taken) => words!(
                grid_caption_taken_title = "When taken under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Type) => words!(
                grid_caption_type_title = "Type under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Kind) => words!(
                grid_caption_kind_title = "Kind under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Owner) => words!(
                grid_caption_owner_title = "Owner under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Matched) => words!(
                grid_caption_matched_title = "Where it matched under names",
                note = "A setting's name: whether each tile of the grid says under its name where a search for words found them in it (Page 87)."
            ),
            Caption::Detail(Detail::Vcs) => words!(
                grid_caption_vcs_title = "Git state under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Rating) => words!(
                grid_caption_rating_title = "Rating under names",
                note = "A setting's name: whether each tile of the grid says this under its name."
            ),
        }
    }

    /// What Settings says of it.
    pub fn description_words(&self) -> Words {
        match self.caption {
            Caption::Tags => words!(
                grid_caption_tags_description =
                    "Under each name in the grid, a line of its tags, as many as fit, then dots.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Folder) => words!(
                grid_caption_folder_description = "Under each name in the grid, the folder it is in, where files from many folders are listed: a search, a tag, the shelf, Recent.",
                note = "A setting's description: whether each tile of the grid says this under its name. Recent is a place in the sidebar."
            ),
            Caption::Detail(Detail::Deleted) => words!(
                grid_caption_deleted_description = "Under each name in the grid, when it was put in the trash, where the trash's files are listed.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Size) => words!(
                grid_caption_size_description = "Under each name in the grid, the size of the file, or how many files a place holds.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Dimensions) => words!(
                grid_caption_dimensions_description = "Under each name in the grid, a picture's size in pixels, where a plugin reads it.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Duration) => words!(
                grid_caption_duration_description = "Under each name in the grid, how long a sound or a film lasts, where a plugin reads it.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Modified) => words!(
                grid_caption_modified_description =
                    "Under each name in the grid, when it last changed.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Created) => words!(
                grid_caption_created_description =
                    "Under each name in the grid, when it was made, where the system keeps it.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Accessed) => words!(
                grid_caption_accessed_description =
                    "Under each name in the grid, when it was last read, as the system keeps it.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Taken) => words!(
                grid_caption_taken_description = "Under each name in the grid, when a picture or a film was taken, by its camera's clock, where a plugin reads it.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Type) => words!(
                grid_caption_type_description =
                    "Under each name in the grid, each file's type, such as PDF document.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Kind) => words!(
                grid_caption_kind_description = "Under each name in the grid, what kind of file it is, such as Image or Document.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Owner) => words!(
                grid_caption_owner_description = "Under each name in the grid, who owns it.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Matched) => words!(
                grid_caption_matched_description = "Under each name in the grid, in a search for words in files, where in the document they were found: its first page, slide or chapter that holds them.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
            Caption::Detail(Detail::Vcs) => words!(
                grid_caption_vcs_description = "Under each name in the grid, what Git says of it in a repository: changed, staged, new, in conflict or ignored.",
                note = "A setting's description: whether each tile of the grid says this under its name. Git is a program's name."
            ),
            Caption::Detail(Detail::Rating) => words!(
                grid_caption_rating_description = "Under each name in the grid, the stars it was given, where its notes are kept.",
                note = "A setting's description: whether each tile of the grid says this under its name."
            ),
        }
    }

    /// What Settings says of it after its description, in its tooltip,
    /// where it says more.
    pub fn more_words(&self) -> Option<Words> {
        match self.caption {
            Caption::Tags => Some(words!(
                grid_caption_tags_more = "The picture is then left to itself.",
                note = "What the grid's tags caption setting says after its description, in its tooltip: the tags are not drawn over the picture."
            )),
            Caption::Detail(_) => None,
        }
    }
}

/// The captions in the order they stand under a name: the tags, then the
/// details as the list's columns stand.
pub const CAPTIONS: [CaptionSpec; 1 + crate::views::list::DETAILS] = [
    CaptionSpec {
        caption: Caption::Tags,
        setting: "ui.grid_caption_tags",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Folder),
        setting: "ui.grid_caption_folder",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Matched),
        setting: "ui.grid_caption_matched",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Deleted),
        setting: "ui.grid_caption_deleted",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Size),
        setting: "ui.grid_caption_size",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Dimensions),
        setting: "ui.grid_caption_dimensions",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Duration),
        setting: "ui.grid_caption_duration",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Modified),
        setting: "ui.grid_caption_modified",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Created),
        setting: "ui.grid_caption_created",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Accessed),
        setting: "ui.grid_caption_accessed",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Taken),
        setting: "ui.grid_caption_taken",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Type),
        setting: "ui.grid_caption_type",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Kind),
        setting: "ui.grid_caption_kind",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Owner),
        setting: "ui.grid_caption_owner",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Vcs),
        setting: "ui.grid_caption_vcs",
    },
    CaptionSpec {
        caption: Caption::Detail(Detail::Rating),
        setting: "ui.grid_caption_rating",
    },
];

impl Shell {
    /// Whether `caption` can be said here: the tags while a store keeps
    /// them, a detail where its column can be shown
    /// (`Shell::column_applies`).
    pub fn caption_applies(&self, caption: Caption) -> bool {
        match caption {
            Caption::Tags => self.app.notes.held().tags,
            Caption::Detail(detail) => self.column_applies(detail),
        }
    }

    /// The captions the grid's tiles say here: those chosen that apply.
    pub fn grid_captions(&self) -> Vec<Caption> {
        CAPTIONS
            .iter()
            .zip(&self.captions)
            .filter(|(spec, chosen)| **chosen && self.caption_applies(spec.caption))
            .map(|(spec, _)| spec.caption)
            .collect()
    }

    /// `ui.grid_caption`: say one caption under the names or no longer,
    /// a preference saved as the dialog's switch is.
    pub fn toggle_grid_caption(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(at) = CAPTIONS.iter().position(|spec| spec.setting == key) else {
            return;
        };
        let shown = !self.captions[at];
        self.captions[at] = shown;
        cx.notify();
        crate::settings::remember(self, CAPTIONS[at].setting, shown.to_string(), cx);
    }
}

#[derive(Default)]
pub struct GridView {
    scroll: UniformGridScrollHandle,
    /// Lines each name needs, in sorted order.
    lines: Rc<[u8]>,
    /// Lines per entry at `wrapped_at` (zoom, font and text size). A
    /// listing streaming in, or re-sorted, wraps only the names it has not
    /// seen, and looks up the others by their id alone: an id is its name
    /// in its folder (`EntryId::in_folder`, `at_path`), so one counted is
    /// counted for good. Hashing each name again at each order was a tenth
    /// of a second for 100,000 results, at each quarter more of them.
    wrapped: skwir_core::hashing::Map<EntryId, u8>,
    wrapped_at: Option<(u32, gpui::SharedString, u32)>,
    /// What `lines` was counted for: the order drawn and the zoom. Not the
    /// listing's versions: hydration advances one with every batch, and
    /// arrivals the names' with every batch while a folder streams in,
    /// though they are drawn only once placed in the order (`stale`).
    lines_for: Option<(std::sync::Arc<[EntryId]>, u32)>,
    /// Advances with `lines` and `captions`, so the grid sums its rows
    /// again.
    revision: u64,
    /// How many captions the tiles were counted with.
    captions: usize,
    /// Lines each tile's name needs, in the order drawn: `lines`, with
    /// what arrives among them (ADR-135); `lines` itself while nothing
    /// does.
    tile_lines: Rc<[u8]>,
    /// What `tile_lines` was made for: the rows, and `lines`.
    tiles_for: Option<((usize, usize, usize), usize)>,
    /// Lines the name of what arrives needs, by a hash of the name.
    arriving_wrapped: HashMap<u64, u8>,
    /// The rows last drawn: what a position asked for is a tile of.
    drawn: crate::views::groups::RowMap,
    /// The order those rows were of, and the pane's folds then
    /// (`Pane::folds_version`): a fold keeps the view on what was at its
    /// top (`GridView::keep_top`).
    drawn_order: std::sync::Arc<[EntryId]>,
    folds_at: Option<u64>,
    /// What a rename moved, made tiles of the rows as they are when it
    /// draws (`PaneView::reveal_among`).
    among: Option<crate::view::Among>,
}

/// Whether the lines counted for `last` (an order and a zoom) are not
/// those of `order` at `zoom`. The order is the listing's sort as placed
/// (`Listing::sorted`): a name changed in place sorts again, a new order;
/// arrivals change nothing drawn until placed, which they are by quarters
/// while a folder streams in. So a frame that brings only arrivals or
/// metadata counts nothing.
fn stale(
    last: Option<&(std::sync::Arc<[EntryId]>, u32)>,
    order: &std::sync::Arc<[EntryId]>,
    zoom: u32,
) -> bool {
    !last.is_some_and(|(counted, at)| {
        *at == zoom && (std::sync::Arc::ptr_eq(counted, order) || **counted == **order)
    })
}

/// What wraps the tiles' names: the interface font at the files' Body
/// size, as they are drawn (ADR-073, ADR-117).
fn names_wrapper(cx: &gpui::App) -> gpui::LineWrapperHandle {
    let theme = cx.global::<Theme>();
    cx.text_system().line_wrapper(
        gpui::font(theme.font.clone()),
        theme.sizes.body(Part::Files),
    )
}

/// Border and padding around a tile's content, on each side.
const FRAME: f32 = 5.;
/// Between the picture and the name.
const LABEL_GAP: f32 = 2.;
/// A tile's height is counted in lines of name, so the line height is
/// fixed: at 100 %, for names in the body text as the list writes them,
/// drawn at the files' scale (ADR-117), as close as 0.3.0's small names
/// were (1.2 times the text).
const LABEL_LINE: f32 = 17.;
/// A name takes what it needs up to this, then ends with an ellipsis.
const MAX_LINES: u8 = 3;
/// A caption's line, as tall as a tag's chip, at 100 %.
const CAPTION_LINE: f32 = crate::tags::CHIP_HEIGHT;
/// The least space between tiles. Spare width widens the gutters between
/// columns up to `MAX_GUTTER`; the rest becomes the margins.
const GUTTER: (f32, f32) = (12., 8.);
const MAX_GUTTER: f32 = 24.;

/// A label is as wide as the box, but never narrower than this at 100 %:
/// at the small steps a box-wide label would break most names in the
/// middle of a word.
const MIN_LABEL: f32 = 90.;

impl GridView {
    /// A name's width: the picture's, or the least a name needs at its
    /// size. The picture keeps the zoom's size whatever the text's.
    fn label_width(zoom: u32, scale: Scale) -> f32 {
        (zoom as f32 + 2.).max(scale.f(MIN_LABEL))
    }

    fn tile_width(zoom: u32, scale: Scale) -> f32 {
        Self::label_width(zoom, scale) + 2. * FRAME
    }

    fn tile_height(zoom: u32, lines: u8, captions: usize, scale: Scale) -> f32 {
        let captions = if captions == 0 {
            0.
        } else {
            LABEL_GAP + captions as f32 * scale.f(CAPTION_LINE)
        };
        zoom as f32 + 2. * FRAME + LABEL_GAP + f32::from(lines) * scale.f(LABEL_LINE) + captions
    }

    /// Count the lines every name wraps to, when what they depend on changed.
    /// The entry drawn over the one at `position` (`up`) or under it, in
    /// its column, past what arrives there (ADR-135), as the tiles were
    /// last laid out.
    fn tile_step(
        &self,
        slots: &crate::elements::uniform_grid::math::Slots,
        position: usize,
        up: bool,
    ) -> Option<usize> {
        let mut tile = self.drawn.tile_of(position);
        loop {
            tile = if up {
                slots.above(tile)
            } else {
                slots.below(tile)
            }?;
            match self.drawn.at_tile(tile)? {
                Tile::Entry(position) => return Some(position),
                Tile::Arriving(_) => {}
            }
        }
    }

    /// How many rows a vertical key goes, up below zero: one, a page or
    /// half of one as the last prepaint shows them.
    fn steps(&self, nav: Nav) -> Option<isize> {
        let rows = self.scroll.rows_visible();
        let (page, half) = (rows.saturating_sub(1).max(1), (rows / 2).max(1));
        Some(match nav {
            Nav::Up => -1,
            Nav::Down => 1,
            Nav::PageUp => -(page as isize),
            Nav::PageDown => page as isize,
            Nav::HalfPageUp => -(half as isize),
            Nav::HalfPageDown => half as isize,
            Nav::Left | Nav::Right | Nav::Home | Nav::End => return None,
        })
    }

    /// The entry `steps` rows up or down from the one at `from`, each the
    /// tile drawn over or under (`tile_step`), as far as the rows go.
    fn walk(&self, from: usize, steps: usize, up: bool) -> usize {
        let slots = self.scroll.slots();
        let mut at = from;
        for _ in 0..steps {
            match self.tile_step(&slots, at, up) {
                Some(next) => at = next,
                None => break,
            }
        }
        at
    }

    /// Put the keys on the heading of the pane's group `n` (ADR-131, 1),
    /// brought into view as the list brings its row.
    fn stop_on(&self, shell: &mut Shell, n: usize, cx: &mut Context<Shell>) {
        shell.stop_on_heading(n, cx);
        if let Some(drawn) = shell.ui().list.rows.drawn_of(n) {
            self.scroll.scroll_to_heading(drawn);
        }
    }

    /// A fold (or an unfold), from a heading, its menu or the palette,
    /// keeps the view on what was at its very top (ADR-131, 2), as the
    /// list keeps its row (`RowMap::kept_row`): a heading there, by its
    /// group, at the top; a row, by its first tile, where it is now, as
    /// far into it, or, folded away, its group's heading at the top; never
    /// the tile that took its number, nor the line under the pinned
    /// heading, which a group opened at the top would push out of view.
    fn keep_top(&mut self, shell: &Shell, rows: &crate::views::groups::RowMap) {
        let folds = shell
            .app
            .workspace
            .read()
            .pane(shell.pane)
            .map(skwir_core::workspace::Pane::folds_version);
        if folds == self.folds_at {
            return;
        }
        // A scroll asked meanwhile (a heading the keys went to) wins.
        let was = std::mem::replace(&mut self.folds_at, folds);
        if was.is_none() || self.scroll.asked() {
            return;
        }
        let (tile, within) = match self.scroll.top() {
            Some(Top::Row(tile, within)) => (tile, within),
            Some(Top::Heading(d)) => {
                if let Some(d) = rows.drawn_like(&self.drawn, d) {
                    self.scroll.scroll_heading_to_top(d);
                }
                return;
            }
            None => return,
        };
        let Some(Tile::Entry(at)) = self.drawn.at_tile(tile) else {
            return;
        };
        let Some(&id) = self.drawn_order.get(at) else {
            return;
        };
        if let Some(now) = shell.ui().list.index_of(id) {
            self.scroll.scroll_row_to_top((rows.tile_of(now), within));
            return;
        }
        // Folded away: its group's heading at the top.
        let drawn = self
            .drawn
            .group_of(at)
            .and_then(|n| rows.group_like(&self.drawn, n))
            .and_then(|n| rows.drawn_of(n));
        if let Some(drawn) = drawn {
            self.scroll.scroll_heading_to_top(drawn);
        }
    }

    fn measure(&mut self, shell: &Shell, cx: &gpui::App) {
        let list = &shell.ui().list;
        // Names wrap in the interface font at the files' size, which may
        // change while shown (ADR-073, ADR-117).
        let theme = cx.global::<crate::theme::Theme>();
        let font = theme.font.clone();
        let font_size = theme.sizes.body(Part::Files);
        let scale = files_scale(theme);
        let at = (shell.zoom, font.clone(), f32::from(font_size).to_bits());
        if self.wrapped_at.as_ref() == Some(&at)
            && !stale(self.lines_for.as_ref(), &list.sorted, shell.zoom)
        {
            return;
        }
        let ws = shell.app.workspace.read();
        // The entries drawn: the folder left's while the one gone to is
        // filled elsewhere (`Pane::drawn_entry`).
        let pane = ws.pane(shell.pane);
        let started = std::time::Instant::now();
        if self.wrapped_at.as_ref() != Some(&at) {
            self.wrapped.clear();
            self.wrapped_at = Some(at);
        }
        let mut wrapper = names_wrapper(cx);
        let width = px(Self::label_width(shell.zoom, scale));
        let mut wrapped_now = 0usize;
        let counted = &mut self.wrapped;
        self.lines = list
            .sorted
            .iter()
            .map(|id| {
                if let Some(lines) = counted.get(id) {
                    return *lines;
                }
                let Some(entry) = pane.and_then(|pane| pane.drawn_entry(*id)) else {
                    return 1;
                };
                wrapped_now += 1;
                // As the tile draws it, its controls shown.
                let lines = crate::name_lines::count(
                    &crate::views::entry::DrawnName::of(entry.drawn_name()),
                    width,
                    usize::from(MAX_LINES),
                    &mut wrapper,
                ) as u8;
                counted.insert(*id, lines);
                lines
            })
            .collect();
        // Entries that left keep no memory: bounded by the listing.
        if self.wrapped.len() > 2 * self.lines.len() + 1024 {
            let ids: skwir_core::hashing::Set<EntryId> = list.sorted.iter().copied().collect();
            self.wrapped.retain(|id, _| ids.contains(id));
        }
        self.lines_for = Some((list.sorted.clone(), shell.zoom));
        self.revision += 1;
        tracing::debug!(
            names = self.lines.len(),
            wrapped = wrapped_now,
            took_us = started.elapsed().as_micros() as u64,
            "grid names measured"
        );
    }

    /// The lines of each tile, what arrives among the entries (ADR-135):
    /// made again when the rows or the entries' lines change, each name of
    /// what arrives wrapped once.
    fn measure_tiles(&mut self, shell: &Shell, cx: &gpui::App) {
        let list = &shell.ui().list;
        let rows = &list.rows;
        let made_for = (rows.key(), Rc::as_ptr(&self.lines).cast::<()>().addr());
        if self.tiles_for == Some(made_for) {
            return;
        }
        self.tiles_for = Some(made_for);
        self.revision += 1;
        if !rows.arrives() {
            self.tile_lines = Rc::clone(&self.lines);
            return;
        }
        let scale = files_scale(cx.global::<crate::theme::Theme>());
        let mut wrapper = names_wrapper(cx);
        let width = px(Self::label_width(shell.zoom, scale));
        let counted = &mut self.arriving_wrapped;
        let lines = &self.lines;
        self.tile_lines = (0..rows.tiles())
            .map(|tile| match rows.at_tile(tile) {
                Some(Tile::Entry(position)) => lines.get(position).copied().unwrap_or(1),
                Some(Tile::Arriving(i)) => {
                    let Some(arriving) = list.arriving.get(i) else {
                        return 1;
                    };
                    let name = crate::views::entry::DrawnName::of(&arriving.arrival.like.name);
                    let hash = {
                        let mut hasher = std::hash::DefaultHasher::new();
                        name.hash(&mut hasher);
                        hasher.finish()
                    };
                    *counted.entry(hash).or_insert_with(|| {
                        crate::name_lines::count(&name, width, usize::from(MAX_LINES), &mut wrapper)
                            as u8
                    })
                }
                None => 1,
            })
            .collect();
        // Bounded by what arrives: the names of what landed let go of.
        if self.arriving_wrapped.len() > 4 * list.arriving.len() + 256 {
            self.arriving_wrapped.clear();
        }
    }

    /// An icon fills its box, like a square thumbnail does: a theme's glyph
    /// already keeps a margin inside its canvas, so an icon drawn smaller
    /// than the box floats above its name with a blank on top. The theme
    /// size asked for is never smaller than the box, so a raster theme is
    /// scaled down, not up.
    fn icon(zoom: u32) -> (f32, u16) {
        let theme = match zoom {
            0..=64 => 64,
            65..=96 => 96,
            97..=128 => 128,
            _ => 256,
        };
        (zoom as f32, theme)
    }
}

/// A name as its tile writes it: on more than one line, broken where it
/// reads best (`name_lines`), in the lines `measure` counted, so the row
/// keeps its height.
fn shown_name(
    name: &crate::views::entry::DrawnName,
    lines: u8,
    zoom: u32,
    scale: Scale,
    theme: &Theme,
    cx: &gpui::App,
) -> gpui::SharedString {
    let name = name.shared();
    if lines < 2 {
        return name;
    }
    crate::name_lines::broken(
        &name,
        usize::from(lines),
        px(GridView::label_width(zoom, scale)),
        &gpui::font(theme.font.clone()),
        theme.sizes.body(Part::Files),
        cx,
    )
    .unwrap_or(name)
}

/// Where a folder's cover lies on its icon, as parts of the icon's side:
/// its width, and how far its bottom is above the icon's. Its height is
/// its width over the cover's ratio (the thumbnails plugin's, 3:2). A
/// folder's front, as icon themes draw it, takes the lower two thirds of
/// the icon's square or more, and the cover sits on it.
const COVER_WIDTH: f32 = 0.64;
const COVER_RATIO: f32 = 1.5;
const COVER_BOTTOM: f32 = 0.12;

/// A folder's cover (ADR-177, amended 2026-12-31) as its tile draws it:
/// the folder's icon whole, as a folder without one is drawn, the cover's
/// prints on its front, so it is never taken for a picture file.
fn covered(
    cover: gpui::Img,
    icon: &crate::icons::Found,
    side: f32,
    chosen: bool,
    theme: &Theme,
) -> AnyElement {
    let width = (side * COVER_WIDTH).round();
    let height = (width / COVER_RATIO).round();
    div()
        .relative()
        .flex_none()
        .child(icons::entry_picture(
            icon,
            true,
            side,
            icons::Mark::None,
            chosen,
            theme,
        ))
        .child(
            div()
                .absolute()
                .left(px(((side - width) / 2.).round()))
                .bottom(px((side * COVER_BOTTOM).round()))
                .w(px(width))
                .h(px(height))
                .child(cover.size_full().object_fit(gpui::ObjectFit::Contain)),
        )
        .into_any_element()
}

/// A tile: `group` says what a screen reader hears of its group where it
/// is the group's first (`groups::said`).
fn cell(
    shell: &mut Shell,
    theme: &Theme,
    row: &RowData,
    lines: u8,
    captions: &[Caption],
    group: Option<String>,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let zoom = shell.zoom;
    let scale = files_scale(theme);
    let (ix, look, id) = (row.ix, &row.look, row.look.id);
    let act = Shell::tag_act(shell.pane, Some(id), false, cx);
    let on = shell.ui().list.arriving_on.get(&id).cloned();
    let pictures = shell
        .app
        .workspace
        .read()
        .pane(shell.pane)
        .and_then(|pane| pane.drawn_entry(id))
        .map(mosaic_of)
        .unwrap_or_default();
    // A filled box shows the short side of the thumbnail at full size.
    let fill = shell.prefs.grid_fill;
    let size = if zoom > 128 || (fill && zoom > 96) {
        ThumbSize::Large
    } else {
        ThumbSize::Normal
    };
    let thumb = match shell.thumb_or_cover(id, size) {
        // A folder's cover on its way: its icon meanwhile, never a box.
        ThumbView::Pending if look.is_dir => ThumbView::Unavailable,
        thumb => thumb,
    };
    let icon_px = GridView::icon(zoom).0;
    let picture: AnyElement = match thumb {
        // A folder's: its icon, its pictures on it. On the icon, not the
        // window's ground: no backdrop (`backdrop::behind`), whatever its
        // ink.
        ThumbView::Ready(thumb) if look.is_dir => covered(
            gpui::img(std::sync::Arc::clone(&thumb.image)),
            &look.icon,
            icon_px,
            look.on_selection(),
            theme,
        ),
        // Cover scales the picture past its box and leaves the clipping to us.
        ThumbView::Ready(thumb) if fill => div()
            .size(px(zoom as f32))
            .overflow_hidden()
            .child(
                thumb
                    .img(theme)
                    .size_full()
                    .object_fit(gpui::ObjectFit::Cover),
            )
            .into_any_element(),
        ThumbView::Ready(thumb) => {
            let own = thumb.image.size(0);
            let (width, height) = fitted(
                (own.width.0.max(1) as f32, own.height.0.max(1) as f32),
                zoom as f32,
            );
            thumb
                .img(theme)
                .w(px(width))
                .h(px(height))
                .object_fit(gpui::ObjectFit::Contain)
                .rounded_sm()
                .into_any_element()
        }
        ThumbView::Pending => div()
            .size(px(zoom as f32 * 0.6))
            .rounded_md()
            .bg(theme.placeholder)
            .into_any_element(),
        // Marked below, with the thumbnail's mark.
        ThumbView::Unavailable => icons::entry_picture(
            &look.icon,
            look.is_dir,
            icon_px,
            icons::Mark::None,
            look.on_selection(),
            theme,
        ),
    };
    // A place with pictures (a tag's) shows a few of them.
    let picture = match &look.place {
        Some((_, Some(color))) if !pictures.is_empty() => {
            mosaic(shell, pictures, zoom as f32, size, *color, theme)
        }
        _ => picture,
    };
    // Known by its entry: what is inside it, by its place in it.
    let el = crate::views::entry::highlight(
        div()
            .id(crate::elements::known_by("tile", look.id))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .p(px(FRAME - 1.))
            .gap(px(LABEL_GAP))
            .rounded_md(),
        look,
        theme,
    )
    // Something landing on it (a folder merged into): its tint under it,
    // its pill at its top right (ADR-135).
    .children(
        on.as_ref()
            .map(|arriving| crate::views::arriving::tint(arriving, theme)),
    )
    .child(
        div()
            .size(px(zoom as f32))
            .flex_none()
            .flex()
            .items_end()
            .justify_center()
            .child(
                div()
                    .relative()
                    .flex_none()
                    .child(icons::marked(picture, icon_px, look.mark(), theme))
                    .when_some(
                        look.read_progress
                            .and_then(skwir_core::reading_progress::ReadProgress::fraction),
                        |d, frac| d.child(crate::views::entry::progress_bar(frac, theme)),
                    )
                    // Over the picture's top edge, as wide as the picture:
                    // the tile keeps the height its name gives it. Said
                    // under the name instead when that is chosen.
                    .when(
                        !look.tags.is_empty() && !captions.contains(&Caption::Tags),
                        |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .top(px(-3.))
                                    .left(px(-3.))
                                    .right(px(-3.))
                                    .flex()
                                    .child(crate::views::entry::tags(
                                        look,
                                        crate::tags::StripOn::Picture { zoom: zoom as f32 },
                                        theme,
                                        Some(act.clone()),
                                    )),
                            )
                        },
                    ),
            ),
    )
    .child(crate::elements::clip::clipped(
        div()
            .id(("label", ix))
            .w_full()
            // Names are the body text, as in the list (ADR-117).
            .text_body()
            .line_height(scale.px(LABEL_LINE))
            .text_center()
            .overflow_hidden()
            .text_ellipsis_middle()
            .line_clamp(usize::from(lines)),
        shown_name(&look.name, lines, zoom, scale, theme, cx),
    ))
    .when(!captions.is_empty(), |d| {
        d.child(caption_lines(row, captions, scale, theme, act.clone()))
    })
    .children(
        on.as_ref()
            .map(|arriving| crate::views::arriving::pill(arriving, PillOn::Picture, theme))
            .or_else(|| {
                look.writing
                    .then(|| crate::views::arriving::writing_pill(PillOn::Picture, theme))
            })
            .map(|pill| {
                div()
                    .absolute()
                    .top(px(FRAME))
                    .inset_end(px(FRAME))
                    .child(pill)
            }),
    );
    let seat = crate::views::entry::Seat {
        index: ix,
        tree: None,
        group,
    };
    crate::views::entry::behave(el, look, seat, shell, cx).into_any_element()
}

/// What arrives's tile (ADR-135): its picture (its icon: nothing is there
/// yet to make a thumbnail of), its name and its captions, dimmed, a tint
/// behind it from its left, its pill at its top right.
#[allow(clippy::too_many_arguments)]
fn arriving_cell(
    shell: &mut Shell,
    theme: &Theme,
    row: &RowData,
    arriving: &skwir_core::op::arriving::Arriving,
    i: usize,
    lines: u8,
    captions: &[Caption],
    cx: &mut Context<Shell>,
) -> AnyElement {
    let zoom = shell.zoom;
    let scale = files_scale(theme);
    let look = &row.look;
    let icon_px = GridView::icon(zoom).0;
    let picture = icons::entry_picture(
        &look.icon,
        look.is_dir,
        icon_px,
        icons::Mark::None,
        false,
        theme,
    );
    let dim = crate::views::arriving::OPACITY;
    let act = Shell::tag_act(shell.pane, None, false, cx);
    let el = div()
        .id(("arriving-tile", i))
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .p(px(FRAME - 1.))
        .gap(px(LABEL_GAP))
        .rounded_md()
        .overflow_hidden()
        // The ring an entry's highlight draws, unseen: what arrives lines
        // up with the tiles around it.
        .border_1()
        .border_color(gpui::transparent_black())
        .child(crate::views::arriving::tint(arriving, theme))
        .child(
            div()
                .size(px(zoom as f32))
                .flex_none()
                .flex()
                .items_end()
                .justify_center()
                .opacity(dim)
                .child(icons::marked(picture, icon_px, look.mark(), theme)),
        )
        .child(crate::elements::clip::clipped(
            div()
                .id(("arriving-label", i))
                .w_full()
                .opacity(dim)
                .text_body()
                .line_height(scale.px(LABEL_LINE))
                .text_center()
                .overflow_hidden()
                .text_ellipsis_middle()
                .line_clamp(usize::from(lines)),
            shown_name(&look.name, lines, zoom, scale, theme, cx),
        ))
        .when(!captions.is_empty(), |d| {
            d.child(caption_lines(row, captions, scale, theme, act).opacity(dim))
        })
        .child(div().absolute().top(px(FRAME)).inset_end(px(FRAME)).child(
            crate::views::arriving::pill(arriving, PillOn::Picture, theme),
        ));
    let el = crate::views::arriving::acting(el, arriving, shell, cx);
    crate::views::arriving::expose(el, &look.name, arriving, shell.a11y).into_any_element()
}

/// A tile's captions under its name, a line each, said or blank.
fn caption_lines(
    row: &RowData,
    captions: &[Caption],
    scale: Scale,
    theme: &Theme,
    act: crate::tags::TagAct,
) -> gpui::Div {
    let look = &row.look;
    // Drawn in the selection's ink where chosen (`Chosen`).
    let muted = theme.text_muted;
    div()
        .w_full()
        .flex()
        .flex_col()
        .children(captions.iter().enumerate().map(|(k, caption)| {
            let line = div()
                .h(scale.px(CAPTION_LINE))
                .w_full()
                .min_w_0()
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden();
            let text = |text: &str, whole: &str| {
                crate::elements::clip::clipped_with(
                    div()
                        .id(("caption", row.ix * CAPTIONS.len() + k))
                        .min_w_0()
                        .truncate()
                        .text_small()
                        .text_color(muted),
                    text.to_owned(),
                    (!whole.is_empty()).then(|| whole.to_owned().into()),
                )
            };
            match caption {
                Caption::Tags => line.child(
                    crate::views::entry::tags(
                        look,
                        crate::tags::StripOn::Row {
                            selected: look.on_selection(),
                        },
                        theme,
                        Some(act.clone()),
                    )
                    .centered(),
                ),
                Caption::Detail(Detail::Rating) => line.children(
                    row.rating
                        .map(|stars| crate::tags::stars(stars, 12., theme)),
                ),
                Caption::Detail(detail) => {
                    let said = &row.said[*detail];
                    line.child(text(&said.text, &said.whole))
                }
            }
        }))
}

/// The details `captions` say, as the list's columns would.
pub(crate) fn caption_columns(captions: &[Caption]) -> PerColumn<bool> {
    let mut columns = PerColumn([false; COLUMNS.len()]);
    for caption in captions {
        if let Caption::Detail(detail) = caption {
            columns[*detail] = true;
        }
    }
    columns
}

/// A thumbnail's size on its tile: its own, shrunk until its longer side
/// is the box's, never enlarged. Given whole, not left to the image's
/// `max_w` and `max_h`: an image keeps its own aspect ratio over its
/// `max_h`, so a portrait taller than its box was clamped in width only
/// and stood over the name above it, out of its own highlight.
fn fitted((width, height): (f32, f32), side: f32) -> (f32, f32) {
    let scale = (side / width).min(side / height).min(1.);
    (width * scale, height * scale)
}

/// The pictures a place's tile shows (`keys::PLACE_PICTURES`): each one's
/// identity and path, and when it was modified.
fn mosaic_of(
    e: &skwir_core::Entry,
) -> Vec<(skwir_core::op::EntryRef, Option<std::time::SystemTime>)> {
    use skwir_core::Value;
    let Some(Value::List(items)) = e.metadata.value(skwir_core::entry::keys::PLACE_PICTURES) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let Value::List(parts) = item else {
                return None;
            };
            let [path, dev, ino, modified] = parts.as_slice() else {
                return None;
            };
            let id = skwir_core::FileId::new(dev.as_u64()?, ino.as_u64()?);
            let path = std::path::PathBuf::from(path.as_str()?);
            Some((skwir_core::op::EntryRef::new(id, path), modified.as_time()))
        })
        .collect()
}

/// A place's pictures on its tile, as a thumbnail fills a box: one alone,
/// else four quarters, those it lacks left blank; framed in its tag's
/// color, so a place is never taken for one of its files.
#[allow(
    clippy::too_many_arguments,
    reason = "what one tile draws, read once by its caller"
)]
fn mosaic(
    shell: &mut Shell,
    pictures: Vec<(skwir_core::op::EntryRef, Option<std::time::SystemTime>)>,
    side: f32,
    quality: ThumbSize,
    color: usize,
    theme: &Theme,
) -> AnyElement {
    const GAP: f32 = 2.;
    const FRAME: f32 = 3.;
    let one = pictures.len() == 1;
    let inner = side - 2. * FRAME;
    let cell = if one { inner } else { (inner - GAP) / 2. };
    let mut cells: Vec<AnyElement> = pictures
        .into_iter()
        .take(4)
        .map(|(entry, mtime)| {
            let frame = div()
                .size(px(cell))
                .flex_none()
                .overflow_hidden()
                .rounded_sm()
                .bg(theme.placeholder);
            match shell.thumb_of(entry, mtime, quality) {
                ThumbView::Ready(thumb) => frame
                    .child(
                        thumb
                            .img(theme)
                            .size_full()
                            .object_fit(gpui::ObjectFit::Cover),
                    )
                    .into_any_element(),
                _ => frame.into_any_element(),
            }
        })
        .collect();
    while !one && cells.len() < 4 {
        cells.push(
            div()
                .size(px(cell))
                .flex_none()
                .rounded_sm()
                .bg(theme.hover)
                .into_any_element(),
        );
    }
    div()
        .size(px(side))
        .p(px(FRAME - 1.))
        .rounded_md()
        .border_1()
        .border_color(theme.tag(color))
        .bg(theme.tag_fill(color))
        .child(
            div()
                .size(px(inner))
                .flex()
                .flex_wrap()
                .gap(px(GAP))
                .children(cells),
        )
        .into_any_element()
}

/// A heading's height in the grid, at 100 %: a list row's, with room
/// above it to set the groups apart.
const HEADING: f32 = 32.;

/// The grid's groups as the grid element draws them: each heading made as
/// the list makes its rows' (`groups::heading`), its words where the
/// tiles' pictures begin; the one pinned on the files' ground.
fn grid_groups(
    rows: crate::views::groups::RowMap,
    scale: Scale,
    shell: &Shell,
    cx: &Context<Shell>,
) -> GridGroups {
    let theme = cx.global::<Theme>().clone();
    let ground = theme.files_ground(shell.lowered());
    let a11y = shell.a11y;
    let height = scale.f(HEADING);
    let spans = rows.clone();
    let (pane, weak) = (shell.pane, cx.weak_entity());
    // The heading the keys are on, and where the keyboard's menu hangs.
    let stopped = shell.heading_stop();
    let anchor = shell.host_row_anchor(crate::menu::MenuHost::Pane(pane));
    GridGroups {
        rows,
        height,
        pack: shell.prefs.grid_pack_folders
            && shell.sort_spec().group_key() == Some(skwir_core::SortKey::Folder),
        heading: Rc::new(move |drawn, at, layout, _, _| {
            let left = layout.inset;
            // A group no file is in yet (ADR-135): its own heading, dimmed,
            // nothing to fold, pinned on the files' ground as the others.
            let n = match spans.drawn().get(drawn) {
                Some(groups::Drawn::Group(n)) => *n,
                Some(groups::Drawn::Fresh(k)) => {
                    let Some(fresh) = spans.fresh().get(*k) else {
                        return div().into_any_element();
                    };
                    let left = Some(left + FRAME);
                    return match at {
                        HeadingAt::Pinned { .. } => {
                            groups::pinned_fresh(fresh, height, left, scale, &theme, ground)
                                .id(("pinned-fresh", *k))
                                .into_any_element()
                        }
                        HeadingAt::Place => groups::fresh_heading(
                            fresh,
                            layout.first_row,
                            height,
                            left,
                            scale,
                            &theme,
                        )
                        .id(("fresh-heading", *k))
                        .into_any_element(),
                    };
                }
                None => return div().into_any_element(),
            };
            let span = &spans.spans()[n];
            let left = Some(left + FRAME);
            let on = stopped == Some(n);
            let act = |el, ground| groups::acting(el, n, pane, weak.clone(), &theme, ground);
            let chevron = Some(groups::chevron(
                n,
                spans.folded(n),
                pane,
                weak.clone(),
                scale,
                &theme,
            ));
            // The whole heading is what is heard and in the tooltip; one
            // sharing its line says the group's short words (a folder's own
            // name), as the group gives them.
            let label = groups::label(span);
            let title = if layout.shared {
                groups::short_label(span)
            } else {
                label.clone()
            };
            let pinned = matches!(at, HeadingAt::Pinned { .. });
            let heading = groups::heading_saying(
                (title, crate::format::number(span.count)),
                layout.first_row || pinned,
                height,
                left,
                scale,
                &theme,
                chevron,
            )
            .when(!layout.leading, |d| {
                d.border_start(px(1.)).border_color(theme.border)
            });
            let (heading, bg, heard) = match at {
                HeadingAt::Place => (heading.id(("heading", n)), None, a11y),
                HeadingAt::Pinned { alone } => (
                    groups::pinned_frame(heading, height, &theme, ground).id(("pinned-heading", n)),
                    Some(ground),
                    a11y && alone,
                ),
            };
            let heading = heading
                .when(layout.shared, |d| {
                    d.tooltip(move |_, cx| crate::toolbar::tooltip(label.to_string().into(), cx))
                })
                .children(
                    anchor
                        .as_ref()
                        .filter(|_| on)
                        .map(crate::elements::popover::PopoverAnchor::marker),
                );
            groups::expose(act(groups::ring(heading, on, &theme), bg), span, on, heard)
                .into_any_element()
        }),
    }
}

impl PaneView for GridView {
    fn zooms(&self) -> crate::view::Zooms {
        crate::view::Zooms::Tiles
    }

    fn icon_sizes(&self, shell: &Shell) -> Option<(u16, f32)> {
        let (drawn, asked) = GridView::icon(shell.zoom);
        Some((asked, drawn))
    }

    fn role(&self) -> gpui::Role {
        gpui::Role::ListBox
    }

    fn id(&self) -> &'static str {
        crate::view::GRID
    }

    fn draws_headings(&self) -> bool {
        true
    }

    #[cfg(test)]
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn render(&mut self, shell: &mut Shell, _: &mut Window, cx: &mut Context<Shell>) -> AnyElement {
        self.measure(shell, cx);
        self.measure_tiles(shell, cx);
        let captions: Rc<[Caption]> = shell.grid_captions().into();
        if captions.len() != self.captions {
            self.captions = captions.len();
            self.revision += 1;
        }
        let lines = self.tile_lines.clone();
        let zoom = shell.zoom;
        let scale = files_scale(cx.global::<Theme>());
        let pane = shell.pane;
        let said = Rc::clone(&captions);
        // The groups under their headings, and
        // what arrives among the tiles (ADR-135).
        let rows = shell.ui().list.rows.clone();
        self.keep_top(shell, &rows);
        if let Some((ixs, then)) = self
            .among
            .take()
            .and_then(|among| among.placed(&shell.ui().list))
        {
            let tiles: Rc<[usize]> = ixs.iter().map(|ix| rows.tile_of(*ix)).collect();
            self.scroll.reveal_among(tiles, then);
        }
        // What keeps its place as the grid changes size: the cursor's tile,
        // then those selected among the tiles it drew, asked only then.
        let keeps = {
            let drawn = self.drawn.clone();
            let order = std::sync::Arc::clone(&self.drawn_order);
            let rows = rows.clone();
            let scroll = self.scroll.clone();
            cx.processor(move |this: &mut Shell, (): (), _, _| {
                this.with_pane(pane, |this| {
                    // Each entry the last frame drew, with its tile then.
                    let (tiles, shown): (Vec<usize>, Vec<EntryId>) = scroll
                        .shown()
                        .filter_map(|tile| match drawn.at_tile(tile)? {
                            Tile::Entry(at) => Some((tile, *order.get(at)?)),
                            Tile::Arriving(_) => None,
                        })
                        .unzip();
                    let list = &this.ui().list;
                    crate::views::kept(this, &shown)
                        .into_iter()
                        .filter_map(|at| Some((tiles[at], rows.tile_of(list.index_of(shown[at])?))))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
            })
        };
        self.drawn = rows.clone();
        self.drawn_order = std::sync::Arc::clone(&shell.ui().list.sorted);
        let count = rows.tiles();
        let entries = shell.ui().list.sorted.len();
        let first_of = {
            let rows = rows.clone();
            move |ix: usize| {
                rows.group_of(ix)
                    .filter(|n| rows.spans()[*n].start == ix)
                    .map(|n| groups::said(&rows.spans()[n]))
            }
        };
        let drawn = rows.clone();
        let render = cx.processor(
            move |this: &mut Shell, (range, cols): (Range<usize>, usize), _, cx| {
                this.with_pane(pane, |this| {
                    let theme = cx.global::<Theme>().clone();
                    let shown = drawn.entries_in_tiles(range.clone());
                    let list = &mut this.ui_mut().list;
                    list.visible_rows = range.len().div_ceil(cols.max(1)).max(1);
                    list.visible_items = shown.len();
                    let ids: Vec<EntryId> = shown
                        .clone()
                        .filter_map(|ix| this.ui().list.sorted.get(ix).copied())
                        .collect();
                    // Metadata for the whole visible range in one request.
                    this.request_hydrate(ids);
                    // What every tile shows, and the details its captions
                    // say, read as the list reads its rows.
                    let rows =
                        this.rows_showing(shown, GridView::icon(zoom).1, caption_columns(&said));
                    let arriving = if drawn.arrives() {
                        this.arriving_data(
                            range.clone().filter_map(|tile| match drawn.at_tile(tile)? {
                                Tile::Arriving(i) => Some(i),
                                Tile::Entry(_) => None,
                            }),
                            GridView::icon(zoom).1,
                            caption_columns(&said),
                        )
                    } else {
                        Vec::new()
                    };
                    // An entry gone between the order's reading and its
                    // own is a blank: the tiles after it keep their places.
                    let mut rows = rows.iter().peekable();
                    let mut arriving = arriving.iter().peekable();
                    let cells = range
                        .map(|tile| {
                            let lines = lines.get(tile).copied().unwrap_or(1);
                            match drawn.at_tile(tile) {
                                Some(Tile::Entry(ix)) => match rows.next_if(|row| row.ix == ix) {
                                    Some(row) => {
                                        cell(this, &theme, row, lines, &said, first_of(ix), cx)
                                    }
                                    None => div().into_any_element(),
                                },
                                Some(Tile::Arriving(i)) => {
                                    let it = this.ui().list.arriving.get(i).cloned();
                                    match (arriving.next_if(|(n, _)| *n == i), it) {
                                        (Some((_, row)), Some(it)) => arriving_cell(
                                            this, &theme, row, &it, i, lines, &said, cx,
                                        ),
                                        _ => div().into_any_element(),
                                    }
                                }
                                None => div().into_any_element(),
                            }
                        })
                        .collect::<Vec<_>>();
                    let app = std::sync::Arc::clone(&this.app);
                    this.icons.request(&app);
                    cells
                })
                .unwrap_or_default()
            },
        );
        let grid = uniform_grid(
            ("grid", pane.0 as usize),
            count,
            px(GridView::tile_width(zoom, scale)),
            TileHeights {
                revision: self.revision,
                of: {
                    let lines = self.tile_lines.clone();
                    let captions = captions.len();
                    Rc::new(move |ix| {
                        GridView::tile_height(
                            zoom,
                            lines.get(ix).copied().unwrap_or(1),
                            captions,
                            scale,
                        )
                    })
                },
            },
            move |range, cols, window, cx| render((range, cols), window, cx),
        )
        .gap(size(px(GUTTER.0), px(GUTTER.1)))
        .max_gap(px(MAX_GUTTER))
        .groups(
            rows.grouped()
                .then(|| grid_groups(rows.clone(), scale, shell, cx)),
        )
        .track_scroll(self.scroll.clone())
        .keeps(move |window, cx| keeps((), window, cx))
        .size_full()
        .px_1();
        let marquee = crate::elements::marquee::Marquee {
            pane,
            shell: cx.weak_entity(),
            source: crate::elements::marquee::Source::Grid(self.scroll.clone(), rows),
            count: entries,
            scroll: self.scroll.0.borrow().base_handle.clone(),
            drag: shell.marquee.clone(),
            elsewhere: None,
        };
        // Ctrl and the wheel resize the tiles.
        let wheel = zoom_wheel::overlay(Zoomed::View(pane), cx);
        div()
            .relative()
            .size_full()
            .child(grid)
            .child(marquee)
            .child(wheel)
            .child(crate::elements::scrollbar::vertical(
                ("grid-scrollbar", pane.0 as usize),
                crate::elements::scrollbar::Scrolls::Offset(
                    self.scroll.0.borrow().base_handle.clone(),
                ),
            ))
            .into_any_element()
    }

    fn scroll_to(&mut self, ix: usize) {
        self.scroll.scroll_to_item(self.drawn.tile_of(ix));
    }

    fn scroll_to_middle(&mut self, ix: usize) {
        self.scroll.scroll_to_item_middle(self.drawn.tile_of(ix));
    }

    fn reveal_among(&mut self, among: crate::view::Among, _: &crate::list::ListState) {
        self.among = Some(among);
    }

    /// The entry at the top: what arrives there told by the entry after it.
    fn scroll_anchor(&self) -> Option<(usize, f32)> {
        let (tile, within) = self.scroll.anchor();
        let entry = self.drawn.entry_of_tile(tile).unwrap_or(tile);
        Some((entry, within))
    }

    fn at_very_top(&self) -> bool {
        crate::elements::kept::at_top(-self.scroll.offset_y())
    }

    fn restore_anchor(&mut self, (ix, within): (usize, f32)) {
        self.scroll
            .scroll_to_anchor((self.drawn.tile_of(ix), within));
    }

    /// Up and Down go to the tile drawn over or under the cursor, in its
    /// column, past a heading, or to the last of a shorter row; from the
    /// first row or the last, to the order's end. A page goes as many rows.
    fn nav_delta(&self, nav: Nav, shell: &Shell) -> Option<isize> {
        // Geometry from the last prepaint, never from a measured width.
        let cols = self.scroll.cols() as isize;
        let steps = match nav {
            Nav::Left => return Some(-1),
            Nav::Right => return Some(1),
            Nav::Home | Nav::End => return None,
            _ => self.steps(nav)?,
        };
        let count = shell.ui().list.sorted.len();
        let Some(cursor) = shell.cursor_index().filter(|ix| *ix < count) else {
            return Some(steps * cols);
        };
        let at = match self.walk(cursor, steps.unsigned_abs(), steps < 0) {
            // Past the first row or the last: to the order's end.
            at if at == cursor => {
                if steps < 0 {
                    0
                } else {
                    count - 1
                }
            }
            at => at,
        };
        Some(at as isize - cursor as isize)
    }

    /// Grouped, the plain arrows stop on headings (ADR-131, 1): Up from a
    /// group's first row, Down from its last, and from a heading to its
    /// group's first tile or the group before's last; on one, Left folds it
    /// and Right opens it, and a page goes from it as many rows. A heading
    /// the keys stop on is brought into view, folded or not.
    fn nav(
        &mut self,
        nav: Nav,
        step: crate::list::Step,
        shell: &mut Shell,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> bool {
        let rows = shell.ui().list.rows.clone();
        if step != crate::list::Step::Select || !rows.grouped() {
            return false;
        }
        let spans = rows.spans();
        let count = shell.ui().list.sorted.len();
        let tile = |shell: &mut Shell, ix: usize, window: &mut Window, cx: &mut Context<Shell>| {
            shell.cursor_to(ix as isize, crate::list::Step::Select, window, cx);
            true
        };
        match (nav, shell.heading_stop()) {
            (Nav::Down, Some(n)) => {
                if !rows.folded(n) {
                    return tile(shell, spans[n].start, window, cx);
                }
                // Folded on a line groups share: what is under the line in
                // its column, as from a tile there.
                let slots = self.scroll.slots();
                if let Some(d) = rows.drawn_of(n)
                    && slots.peers(d).len() > 1
                {
                    if let Some(to) = under_line(&rows, &slots, d, slots.heading_column(d)) {
                        self.stop_on(shell, to, cx);
                    }
                    return true;
                }
                if n + 1 < spans.len() {
                    self.stop_on(shell, n + 1, cx);
                }
                true
            }
            // On a line groups share, what is drawn over the heading in its
            // column: a tile, or a heading whose group draws none.
            (Nav::Up, Some(n))
                if rows
                    .drawn_of(n)
                    .is_some_and(|d| self.scroll.slots().peers(d).len() > 1) =>
            {
                let slots = self.scroll.slots();
                let over = rows.drawn_of(n).and_then(|d| slots.over_heading(d));
                match over {
                    Some(Over::Tile(mut at)) => loop {
                        match self.drawn.at_tile(at) {
                            Some(Tile::Entry(position)) => {
                                return tile(shell, position, window, cx);
                            }
                            Some(Tile::Arriving(_)) => match slots.above(at) {
                                Some(up) => at = up,
                                None => return true,
                            },
                            None => return true,
                        }
                    },
                    Some(Over::Heading(d)) => {
                        if let Some(groups::Drawn::Group(g)) = rows.drawn().get(d) {
                            self.stop_on(shell, *g, cx);
                        }
                        true
                    }
                    None => true,
                }
            }
            (Nav::Up, Some(n)) => {
                // Skip siblings on this same heading line, including
                // arrival-only headings which cannot take focus.
                let slots = self.scroll.slots();
                let first = rows
                    .drawn_of(n)
                    .map_or(0, |d| slots.peers(d).start)
                    .min(rows.drawn().len());
                let Some(before) = rows.drawn()[..first].iter().rev().find_map(|d| match d {
                    groups::Drawn::Group(g) => Some(*g),
                    groups::Drawn::Fresh(_) => None,
                }) else {
                    return true;
                };
                if !rows.folded(n)
                    && let Some(ix) = self.tile_step(&slots, spans[n].start, true)
                    && let Some(over) = rows.group_of(ix)
                    && let Some(d) = rows.drawn_of(before)
                    && let Some(other) = rows.drawn_of(over)
                    && let Some(current) = rows.drawn_of(n)
                    && slots.peers(d).contains(&other)
                    && (slots.peers(d).len() > 1 || slots.peers(current).len() > 1)
                {
                    return tile(shell, ix, window, cx);
                }
                if rows.folded(before) {
                    self.stop_on(shell, before, cx);
                    true
                } else {
                    tile(
                        shell,
                        spans[before].start + spans[before].len - 1,
                        window,
                        cx,
                    )
                }
            }
            (Nav::Left, Some(n)) => {
                shell.fold_from_heading(n, "fold", window, cx);
                true
            }
            (Nav::Right, Some(n)) => {
                shell.fold_from_heading(n, "unfold", window, cx);
                true
            }
            // A page from a heading: from the tile under it down, from the
            // one before it up, as the list goes a page of rows from it.
            (Nav::PageUp | Nav::PageDown | Nav::HalfPageUp | Nav::HalfPageDown, Some(n)) => {
                let Some(steps) = self.steps(nav) else {
                    return false;
                };
                let up = steps < 0;
                let from = if up {
                    rows.drawn_of(n).and_then(|d| {
                        let slots = self.scroll.slots();
                        let first = slots.peers(d).start;
                        rows.drawn()
                            .get(first..=d)?
                            .iter()
                            .find_map(|g| match g {
                                groups::Drawn::Group(i) => Some(spans[*i].start),
                                groups::Drawn::Fresh(_) => None,
                            })?
                            .checked_sub(1)
                    })
                } else {
                    Some(spans[n].start).filter(|start| *start < count)
                };
                if let Some(from) = from {
                    let to = self.walk(from, steps.unsigned_abs() - 1, up);
                    tile(shell, to, window, cx);
                }
                true
            }
            (Nav::Up | Nav::Down, None) => {
                let Some(ix) = shell.cursor_index() else {
                    // Every group folded: no tile to be on, the keys go to
                    // the first heading or the last.
                    if count == 0 {
                        let n = if nav == Nav::Down { 0 } else { spans.len() - 1 };
                        self.stop_on(shell, n, cx);
                        return true;
                    }
                    return false;
                };
                let Some(group) = rows.group_of(ix) else {
                    return false;
                };
                let slots = self.scroll.slots();
                let next = self.tile_step(&slots, ix, nav == Nav::Up);
                // Within its group, as the tiles go.
                if next.and_then(|next| rows.group_of(next)) == Some(group) {
                    return false;
                }
                let to = if nav == Nav::Up {
                    group
                } else {
                    let Some(drawn) = rows.drawn_of(group) else {
                        return false;
                    };
                    let col = slots.column_of(rows.tile_of(ix));
                    let Some(to) = under_line(&rows, &slots, drawn, col) else {
                        return false;
                    };
                    to
                };
                if to < spans.len() {
                    self.stop_on(shell, to, cx);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    fn reset(&mut self) {
        self.folds_at = None;
        self.among = None;
        self.scroll.scroll_to_item_strict(0);
    }
}

/// The pane's group whose heading is under the line of drawn group
/// `drawn` in column `col`: on the next line, the group whose heading
/// stands over that column, else its first. None past the last line.
fn under_line(
    rows: &groups::RowMap,
    slots: &crate::elements::uniform_grid::math::Slots,
    drawn: usize,
    col: usize,
) -> Option<usize> {
    let start = slots.peers(drawn).end.min(rows.drawn().len());
    let (offset, &groups::Drawn::Group(first)) = rows.drawn()[start..]
        .iter()
        .enumerate()
        .find(|(_, d)| matches!(d, groups::Drawn::Group(_)))?
    else {
        return None;
    };
    Some(
        match rows.drawn().get(slots.at_column(start + offset, col)) {
            Some(groups::Drawn::Group(g)) => *g,
            _ => first,
        },
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use skwir_core::{EntryId, FileId};

    use super::{CAPTIONS, COLUMNS, Caption, Detail, fitted, stale};

    /// Names are counted again for another order or zoom, never for a
    /// frame that brought only arrivals not yet placed, or metadata.
    #[test]
    fn names_are_counted_for_the_order_drawn_and_its_zoom() {
        let id = |ino| EntryId {
            file: FileId::new(1, ino),
            at: ino,
        };
        let order: Arc<[EntryId]> = Arc::from([id(1), id(2), id(3)]);
        assert!(stale(None, &order, 96), "nothing counted yet");
        let counted = (Arc::clone(&order), 96);
        assert!(!stale(Some(&counted), &order, 96), "the same order");
        let again: Arc<[EntryId]> = Arc::from([id(1), id(2), id(3)]);
        assert!(!stale(Some(&counted), &again, 96), "sorted alike again");
        let placed: Arc<[EntryId]> = Arc::from([id(1), id(4), id(2), id(3)]);
        assert!(stale(Some(&counted), &placed, 96), "arrivals placed");
        let resorted: Arc<[EntryId]> = Arc::from([id(3), id(2), id(1)]);
        assert!(stale(Some(&counted), &resorted, 96), "another order");
        assert!(stale(Some(&counted), &order, 128), "another zoom");
    }

    /// The captions are the tags, then the list's columns as they stand,
    /// each called and kept as its column is: a column added to the list
    /// is a caption the grid offers.
    #[test]
    fn the_captions_are_the_tags_then_the_lists_columns() {
        assert_eq!(CAPTIONS[0].caption, Caption::Tags);
        let details: Vec<Detail> = CAPTIONS[1..]
            .iter()
            .map(|spec| match spec.caption {
                Caption::Detail(detail) => detail,
                Caption::Tags => panic!("the tags once, first"),
            })
            .collect();
        let columns: Vec<Detail> = COLUMNS.iter().map(|column| column.detail).collect();
        assert_eq!(details, columns);
        for (spec, column) in CAPTIONS[1..].iter().zip(&COLUMNS) {
            assert_eq!(spec.sorts_by(), column.sort, "called as the column is");
            assert_eq!(spec.setting, format!("ui.grid_caption_{}", column.key));
        }
    }

    #[test]
    fn a_thumbnail_fits_its_box_whatever_its_shape() {
        // A normal thumbnail (128 px) at the 96 px step: a portrait is as
        // tall as the box, never taller, a landscape as wide.
        assert_eq!(fitted((85., 128.), 96.), (63.75, 96.));
        assert_eq!(fitted((128., 85.), 96.), (96., 63.75));
        // A large one (256 px) at the 192 px step, a strip at 64 px.
        assert_eq!(fitted((192., 256.), 192.), (144., 192.));
        assert_eq!(fitted((43., 128.), 64.), (21.5, 64.));
        // A picture smaller than the box stays its size.
        assert_eq!(fitted((40., 60.), 128.), (40., 60.));
    }

    /// The files of the packing test: groups of 20, 1, 2, 1 and 20 tiles
    /// by the first letter of their names.
    #[cfg(target_os = "linux")]
    fn packed_names() -> Vec<String> {
        let mut names = Vec::new();
        for (letter, count) in [('a', 20), ('b', 1), ('c', 2), ('d', 1), ('e', 20)] {
            names.extend((0..count).map(|i| format!("{letter}{i:02}.txt")));
        }
        names
    }

    /// A pinch over the grid sizes its tiles a step at a time, as Ctrl
    /// and the wheel do (issue 59): a quarter wider is a step larger, a
    /// fifth narrower a step smaller, a pinch held still none.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_pinch_sizes_the_tiles() {
        use crate::menu::tests::{ShellWindow, draw, on_shell, pointer, press, with_shell_files};
        use gpui::{AppContext as _, PinchEvent, PlatformInput, TouchPhase, point, px};

        fn pinch(shell: ShellWindow, phase: TouchPhase, delta: f32, cx: &mut gpui::AsyncApp) {
            cx.update(|cx| {
                cx.update_window(shell.into(), |_, window, cx| {
                    window.dispatch_event(
                        PlatformInput::Pinch(PinchEvent {
                            position: point(px(600.), px(400.)),
                            delta,
                            modifiers: gpui::Modifiers::default(),
                            phase,
                        }),
                        cx,
                    );
                })
                .expect("the window is up");
            });
        }

        with_shell_files(&["a.png", "b.png", "c.png"], async move |shell, cx| {
            on_shell(shell, cx, |shell, window, cx| {
                shell.run("ui.view", serde_json::json!({ "id": "grid" }), window, cx);
            });
            draw(shell, cx);
            pointer(shell, point(px(600.), px(400.)), false, cx);
            draw(shell, cx);
            let zoom = |shell: ShellWindow, cx: &mut gpui::AsyncApp| {
                on_shell(shell, cx, |shell, _, _| shell.zoom)
            };
            assert_eq!(zoom(shell, cx), super::DEFAULT_ZOOM);
            // A key pressed since the pointer moved: the fingers are over
            // the grid all the same.
            press(shell, "down", cx);
            draw(shell, cx);
            pinch(shell, TouchPhase::Started, 0., cx);
            pinch(shell, TouchPhase::Moved, 0.1, cx);
            assert_eq!(zoom(shell, cx), super::DEFAULT_ZOOM, "not yet a quarter");
            pinch(shell, TouchPhase::Moved, 0.15, cx);
            assert_eq!(zoom(shell, cx), 192, "a quarter wider in all");
            pinch(shell, TouchPhase::Ended, 0., cx);
            draw(shell, cx);
            pinch(shell, TouchPhase::Started, 0., cx);
            pinch(shell, TouchPhase::Moved, -0.21, cx);
            assert_eq!(zoom(shell, cx), super::DEFAULT_ZOOM, "a fifth narrower");
        });
    }

    /// Grouped by Folder with small groups side by side (#70), the arrows
    /// keep to the lines drawn: Down from a group's last row stops on the
    /// heading under its column on a shared line, Up from a heading there
    /// goes to the tile above it; a group folded among them keeps its
    /// columns, the keys on its heading, Down from it going past the line
    /// and Up to the tile over it; a page goes on from one.
    #[test]
    #[cfg(target_os = "linux")]
    fn the_keys_follow_groups_sharing_a_line() {
        use crate::menu::tests::{ShellWindow, draw, on_shell, press, with_shell_files};
        use skwir_core::grouping::{Group, Keys, Of};
        use skwir_core::location::SortKey;

        // A grouping by Folder of the test's own, by the names' first
        // letter: the query plugin's is no dependency of the window's.
        let groups: std::collections::HashMap<char, Arc<Group>> = "abcde"
            .chars()
            .map(|letter| {
                let mut group = Group::new(1, &format!("~/photos/{letter}"));
                group.short = Some(Arc::from(letter.to_string()));
                (letter, Arc::new(group))
            })
            .collect();
        let groups = Arc::new(groups);
        let names = packed_names();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        with_shell_files(&refs, async move |shell, cx| {
            on_shell(shell, cx, |shell, window, cx| {
                let groups = Arc::clone(&groups);
                let sorter = skwir_core::registry::Sorter {
                    keys: Arc::new(move |sort, group| {
                        (group == Some(SortKey::Folder)).then(|| {
                            let mut keys = Keys::new(sort, group);
                            let groups = Arc::clone(&groups);
                            keys.group = Some(Arc::new(move |of: &Of<'_>| {
                                let first = of.entry.name.to_string_lossy().chars().next();
                                Arc::clone(&groups[&first.unwrap()])
                            }));
                            keys
                        })
                    }),
                };
                shell.app.registry.sorters.add("test", sorter);
                // The switch is read back from the settings, as the
                // program declares them.
                crate::settings::declare(&shell.app);
                shell.run("ui.view", serde_json::json!({ "id": "grid" }), window, cx);
                shell.run("group", serde_json::json!({ "by": "folder" }), window, cx);
                shell.run("ui.grid_pack_folders", serde_json::json!({}), window, cx);
            });
            let slots = |shell: ShellWindow, cx: &mut gpui::AsyncApp| {
                on_shell(shell, cx, |shell, _, _| {
                    shell
                        .with_view(|view, _| {
                            view.as_any()
                                .and_then(|any| any.downcast_ref::<super::GridView>())
                                .map(|grid| grid.scroll.slots())
                        })
                        .flatten()
                })
            };
            // The order is made on a worker, then laid out as drawn.
            let mut laid = None;
            for _ in 0..200 {
                draw(shell, cx);
                let grouped = on_shell(shell, cx, |shell, _, _| shell.ui().list.rows.spans().len());
                if grouped == 5
                    && let Some(s) = slots(shell, cx).filter(|s| s.rows() > 0)
                {
                    laid = Some(s);
                    break;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(20))
                    .await;
            }
            let laid = laid.expect("grouped and laid out");
            let cols = laid.columns.cols;
            assert!(cols >= 4, "room for the small groups: {cols} columns");
            assert_eq!(laid.peers(1), 1..4, "b, c and d share a line");
            assert_eq!(laid.peers(0), 0..1);
            assert_eq!(laid.peers(4), 4..5, "e is too large to join them");

            let (b, c, d) = (20, 21, 23);
            let last_row = (19 / cols) * cols;
            let to = |shell: ShellWindow, ix: usize, cx: &mut gpui::AsyncApp| {
                on_shell(shell, cx, |shell, window, cx| {
                    shell.cursor_to(ix as isize, crate::list::Step::Select, window, cx);
                });
                draw(shell, cx);
            };
            let key = |shell: ShellWindow, key: &'static str, cx: &mut gpui::AsyncApp| {
                press(shell, key, cx);
                draw(shell, cx);
                on_shell(shell, cx, |shell, _, _| {
                    (shell.heading_stop(), shell.cursor_index())
                })
            };

            // Down from a's last row: the heading under each column.
            to(shell, last_row, cx);
            assert_eq!(key(shell, "down", cx).0, Some(1), "column 0: b's heading");
            to(shell, last_row + 1, cx);
            assert_eq!(key(shell, "down", cx).0, Some(2), "column 1: c's heading");
            // From c's heading, its first tile; Up from it, its heading.
            assert_eq!(key(shell, "down", cx), (None, Some(c)));
            assert_eq!(key(shell, "up", cx).0, Some(2));
            // Up from a heading on the shared line: the tile above it.
            assert_eq!(
                key(shell, "up", cx),
                (None, Some(last_row + 1)),
                "the tile of a above c"
            );
            to(shell, b, cx);
            assert_eq!(key(shell, "up", cx).0, Some(1));
            assert_eq!(key(shell, "up", cx), (None, Some(last_row)));

            // c folded: it keeps its place on the line, nothing under it,
            // and the keys stay on its heading.
            to(shell, c, cx);
            assert_eq!(key(shell, "up", cx).0, Some(2));
            let open = slots(shell, cx).unwrap();
            assert_eq!(key(shell, "left", cx).0, Some(2), "folded, the keys on it");
            let folded = slots(shell, cx).unwrap();
            assert_eq!(folded.peers(1), 1..4, "the line still shared");
            for group in 1..4 {
                assert_eq!(folded.heading_rect(group), open.heading_rect(group));
            }
            // Down from it: past the line, e's heading; Up from there, the
            // tile over its column, b's.
            assert_eq!(key(shell, "down", cx).0, Some(4), "past the line");
            assert_eq!(key(shell, "up", cx), (None, Some(b)));
            // Down from a's row over c: onto c, folded; Up, the tile over it.
            to(shell, last_row + 1, cx);
            assert_eq!(key(shell, "down", cx).0, Some(2));
            assert_eq!(key(shell, "up", cx), (None, Some(last_row + 1)));
            to(shell, last_row + 1, cx);
            assert_eq!(key(shell, "down", cx).0, Some(2));
            assert_eq!(key(shell, "right", cx).0, Some(2), "opened again");
            assert_eq!(slots(shell, cx).unwrap(), open, "as it was");

            // A page from a heading on the shared line goes on from there.
            to(shell, d, cx);
            assert_eq!(key(shell, "up", cx).0, Some(3));
            let (stop, down) = key(shell, "pagedown", cx);
            assert_eq!(stop, None);
            assert!(down.unwrap() >= d, "a page down from d's heading: {down:?}");
            to(shell, d, cx);
            key(shell, "up", cx);
            let (stop, up) = key(shell, "pageup", cx);
            assert_eq!(stop, None);
            assert!(
                up.unwrap() < b,
                "a page up goes above the shared line: {up:?}"
            );
        });
    }
}
