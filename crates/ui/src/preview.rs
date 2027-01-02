//! Preview panel and peek overlay for the cursor entry: images (decoded on
//! a worker, cancelled when the cursor moves), text with syntax highlighting,
//! directories, document pages and seekable video stills via preview plugins,
//! and a generic card for everything else.

use crate::sizes::TextSizes;
use crate::sizes::sized;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use skwir_core::inspection::TooLarge;
use skwir_core::op::EntryRef;
use skwir_core::preview::{Held, HeldSlot, PreviewInfo, PreviewRequest, WHOLE, WHOLE_FULL};
use skwir_core::sealed::Scratch;
pub(crate) use skwir_core::stand_ins::StandIns;
use skwir_core::stand_ins::lowered_into;
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;
use skwir_platform::inspection::limits::Bounds;
use std::sync::Arc;

use gpui::{
    AnyElement, Context, DragMoveEvent, FocusHandle, MouseButton, ObjectFit, RenderImage, Window,
    div, img, prelude::*, px,
};
use skwir_core::entry::keys;
use skwir_core::scheduler::Priority;
use skwir_core::{CancelToken, EntryId};

use crate::format;
use crate::icons;
use crate::kept_preview::Left;
use crate::keymap;
use crate::shell::Shell;
use crate::theme::Theme;

/// Whether a book laid out at `laid_out_at` pixels (`None`: not known) is
/// to be laid out again to be at `wanted` (ADR-117).
fn book_size_moved(laid_out_at: Option<f32>, wanted: f32) -> bool {
    laid_out_at.is_none_or(|at| (at - wanted).abs() > f32::EPSILON)
}
/// The zoom range of a picture or a page, as a share of its pixels. The
/// floor is low enough that Zoom out from Fit always shrinks: a large page in
/// a narrow panel is shown well under a quarter of its size.
const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 4.0;
/// The side a picture is decoded at while the room it is shown in is not
/// known (the content's area never laid out within `Area::WAIT`), and what
/// a provider is asked to draw (`PreviewRequest::max_side`).
const IMAGE_MAX_SIDE: u32 = 2048;
/// What the diagrams saved keep in the cache at most (`Shell::save_diagram`).
const DIAGRAMS_KEPT: u64 = 64 * 1024 * 1024;

/// The room a picture is fitted in: the content's area as laid out for its
/// preview (`watch_area`, `Area::room_for`), its width and height in device
/// pixels, and the window's scale, the device pixels a picture's own pixel
/// covers at 100 %.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Room {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) scale: f32,
}

impl Room {
    /// The longer side, in device pixels, a picture of `own` pixels covers
    /// fitted in the room as Fit lays it (`Lay::scale`): whole, never
    /// enlarged past 100 %.
    pub(crate) fn side(&self, (width, height): (u32, u32)) -> u32 {
        let (width, height) = (f64::from(width.max(1)), f64::from(height.max(1)));
        let longer = width.max(height);
        // Its longer side at 100 %, as wide as the room, as tall: the
        // longer over a side is 1 exactly where they are one, so a picture
        // as wide as the room is asked at the room's width, not a pixel more.
        let side = (longer * f64::from(self.scale))
            .min(f64::from(self.width) * (longer / width))
            .min(f64::from(self.height) * (longer / height));
        // A side a rounding above a whole pixel is that pixel.
        let side = (side - 1e-3).ceil();
        if side.is_finite() {
            side.max(1.) as u32
        } else {
            1
        }
    }

    /// Whether a picture fitted in this room covers what one fitted in
    /// `other` does, whatever its own size.
    fn holds(&self, other: &Self) -> bool {
        self.width >= other.width && self.height >= other.height && self.scale >= other.scale
    }
}

/// What a picture is decoded to cover (ADR-146): the room it is fitted in,
/// its side worked out from its own size once its header is read, or the
/// side a zoom or a larger room asked for (`Sharpen`). It is decoded at
/// that side, at most its own, within `limits::PICTURE_HELD`: a JPEG at
/// the least of its reduced scales covering it, then shrunk to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cover {
    Fit(Room),
    /// Fitted while stepping: a JPEG at the smaller scale that is at most
    /// a tenth short of the room's side, quicker than the next one up,
    /// decoded at its side once the walk stops (`settle_picture`).
    Quick(Room),
    Side(u32),
}

impl Cover {
    /// The longer side a picture of `own` pixels is asked at.
    fn side(&self, own: (u32, u32)) -> u32 {
        match self {
            Self::Fit(room) | Self::Quick(room) => room.side(own),
            Self::Side(side) => *side,
        }
    }

    /// The least a picture asked `side` is decoded at: a tenth short where
    /// it is quick.
    fn least(&self, side: u32) -> u32 {
        match self {
            Self::Quick(_) => (side as f32 * QUICK_SHORT).ceil() as u32,
            Self::Fit(_) | Self::Side(_) => side,
        }
    }
}

/// How short of its side a picture decoded while stepping may be
/// (`Cover::Quick`): a tenth.
const QUICK_SHORT: f32 = 0.9;

/// How long a walk rests on a picture decoded short (`Cover::Quick`)
/// before it is decoded at its side (`Shell::settle_picture`): longer than
/// a step held or pressed in turn, shorter than a look.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(600);

/// What a picture is asked to cover where the room it is shown in is not
/// known: `IMAGE_MAX_SIDE`, a drawing its own size (`decode_drawing`).
fn cover_or_default(cover: Option<Cover>) -> Cover {
    cover.unwrap_or(Cover::Side(IMAGE_MAX_SIDE))
}

/// What shows of a picture zoomed past what is held of it whole (ADR-146,
/// 5): the region in view and a margin round it, decoded at the side the
/// zoom covers, drawn over the whole (`picture`). One at a time, of the
/// file shown; let go with the content (`replace_preview_content`).
pub(crate) struct Detail {
    /// The file it is of.
    key: PreviewKey,
    /// Left, top, width and height, in the picture's own pixels as shown.
    region: [u32; 4],
    /// The longer side the whole would have at its scale.
    side: u32,
    image: Arc<RenderImage>,
}

pub enum PreviewContent {
    Inspection(crate::inspector::Display),
    Image {
        image: Arc<RenderImage>,
        width: u32,
        height: u32,
        detail: Option<PreviewInfo>,
        /// The document's page it shows, its text in lines
        /// (`elements::document::Page`).
        document: Option<Arc<crate::elements::document::Page>>,
        /// What the file says about the picture (EXIF), read on the worker
        /// that decoded it, for the panel's Properties.
        facts: Vec<skwir_core::inspection::Detail>,
        /// How many pixels it can have, which bounds a zoom's sharpening.
        pixels: Pixels,
        /// What it draws, when some of it lets its background through
        /// (`backdrop::ink`), read where it was decoded: `None` for a page
        /// or a film, drawn opaque.
        ink: Option<f32>,
    },
    Dir {
        items: usize,
        folders: usize,
    },
    Generic,
    /// Why it is not shown: said where it is drawn.
    Error(Words),
    /// Not shown only because it is large, past a bound that keeps a
    /// preview quick (`inspection::TooLarge`): Full preview reads it.
    TooLarge(Words),
}

/// How many pixels a picture can be drawn with (`Sharpen::most`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pixels {
    /// A raster: its own, at most.
    Own,
    /// A drawing (SVG): as many as it is asked for, past its own size.
    Any,
    /// What another program drew (a thumbnailer, for a format skwir does
    /// not decode): what it gave is all there is.
    Drawn,
}

/// The player a preview result brings.
enum Media {
    /// A session of its own, just opened.
    Opened(Arc<dyn skwir_core::media::MediaSession>),
    /// The file is the pinned track: the panel shows the session that plays
    /// it rather than open a second one.
    Pinned,
    /// No poster comes for the player just opened: its frames are the
    /// film's picture.
    NoPoster,
    /// No player opens for the film or track whose picture came (Still
    /// frames, no GStreamer): the picture is its preview.
    NoPlayer,
}

/// What the preview shows of the file it shows, held whole while the
/// next file's preview is on its way (ADR-120's hold, the user's 2026-12-06
/// choice): its header, its bars and its content switch together, in one
/// frame, once the next one's is whole (its content, its type, its icon
/// drawn: `Shell::next_whole`), or after `HOLD`, as it stands then. A
/// switch never shows a frame with the next file's name over no content
/// and an empty toolbar. What asks for the next file (its key, its
/// version, its request, its generation) is never held: only what is
/// drawn. See `Shell::sync_preview`.
pub(crate) struct Showing {
    info: Info,
    content: Option<PreviewContent>,
    placeholder: Option<PreviewContent>,
    placeholder_page: bool,
    detail: Option<Detail>,
    detail_asked: crate::latest::Latest<anyhow::Result<Detail>>,
    detail_wanted: Option<([u32; 4], u32)>,
    media: crate::media::MediaState,
    reader: crate::reader::ReaderState,
    inspection: crate::inspector::State,
    nested: Vec<Arc<Nested>>,
    containers: Vec<Option<crate::members::Parked>>,
    page: u32,
    placed_in: Option<skwir_core::location::Location>,
    seconds: Option<f64>,
    zoom: Option<f32>,
    fit_width: bool,
    picture_scroll: gpui::ScrollHandle,
    picture_side: u32,
    exact: bool,
    settle: Option<gpui::Task<()>>,
    settled: u32,
    text_percent: Option<u32>,
    map: crate::map_preview::MapState,
    model: crate::model_preview::ModelState,
    shown: skwir_core::inspection::InspectRequest,
    closed_links: Option<Words>,
    picture_source: Option<String>,
    ways: Vec<(&'static str, skwir_core::preview::Way)>,
    noted: Option<skwir_core::entry::Entry>,
}

impl Showing {
    /// What `cancel_preview` leaves: nothing shown yet, `reader` the
    /// window's reader as its settings make it.
    fn fresh(reader: crate::reader::ReaderState) -> Self {
        Self {
            info: Info::default(),
            content: None,
            placeholder: None,
            placeholder_page: false,
            detail: None,
            detail_asked: crate::latest::Latest::default(),
            detail_wanted: None,
            media: crate::media::MediaState::default(),
            reader,
            inspection: crate::inspector::State::default(),
            nested: Vec::new(),
            containers: Vec::new(),
            page: 1,
            placed_in: None,
            seconds: None,
            zoom: None,
            fit_width: false,
            picture_scroll: gpui::ScrollHandle::new(),
            picture_side: 0,
            exact: false,
            settle: None,
            settled: 0,
            text_percent: None,
            map: crate::map_preview::MapState::default(),
            model: crate::model_preview::ModelState::default(),
            shown: skwir_core::inspection::InspectRequest::default(),
            closed_links: None,
            picture_source: None,
            ways: Vec::new(),
            noted: None,
        }
    }

    /// Trade what `state` shows for this.
    fn swap(&mut self, state: &mut PreviewState) {
        use std::mem::swap;
        swap(&mut self.info, &mut state.info);
        swap(&mut self.content, &mut state.content);
        swap(&mut self.placeholder, &mut state.placeholder);
        swap(&mut self.placeholder_page, &mut state.placeholder_page);
        swap(&mut self.detail, &mut state.detail);
        swap(&mut self.detail_asked, &mut state.detail_asked);
        swap(&mut self.detail_wanted, &mut state.detail_wanted);
        swap(&mut self.media, &mut state.media);
        swap(&mut self.reader, &mut state.reader);
        swap(&mut self.inspection, &mut state.inspection);
        swap(&mut self.nested, &mut state.nested);
        swap(&mut self.containers, &mut state.containers);
        swap(&mut self.page, &mut state.page);
        swap(&mut self.placed_in, &mut state.placed_in);
        swap(&mut self.seconds, &mut state.seconds);
        swap(&mut self.zoom, &mut state.zoom);
        swap(&mut self.fit_width, &mut state.fit_width);
        swap(&mut self.picture_scroll, &mut state.picture_scroll);
        swap(&mut self.picture_side, &mut state.picture_side);
        swap(&mut self.exact, &mut state.exact);
        swap(&mut self.settle, &mut state.settle);
        swap(&mut self.settled, &mut state.settled);
        swap(&mut self.text_percent, &mut state.text_percent);
        swap(&mut self.map, &mut state.map);
        swap(&mut self.model, &mut state.model);
        swap(&mut self.shown, &mut state.shown);
        swap(&mut self.closed_links, &mut state.closed_links);
        swap(&mut self.picture_source, &mut state.picture_source);
        swap(&mut self.ways, &mut state.ways);
        swap(&mut self.noted, &mut state.noted);
    }
}

/// A switch to another file that has begun (`Shell::sync_preview`): what
/// the file left showed, set aside while the next file is asked for, and
/// how long it may still be shown where a switch waited already (its
/// time kept: stepping through files quickly holds none past `HOLD`).
struct Switching {
    left: Box<Showing>,
    until: Option<std::time::Instant>,
    /// The file left's key, as it was before the next file was asked for.
    key: Option<PreviewKey>,
    /// What a step back to the file left finds again (`Back`): its preview
    /// was whole.
    back: Option<Back>,
}

/// What asked for the file left, kept while a switch waits, its preview
/// being whole: a step back to it within the hold (A, B, then A again) is
/// no switch (ADR-163, 3), the file left shown on as it is drawn, its
/// scroll, page, zoom and player's place, nothing read again
/// (`Shell::sync_preview`). Once the switch is made, it is kept with what
/// was drawn (`Kept`, ADR-163, 5).
#[derive(Clone)]
struct Back {
    version: Option<Version>,
    named: Option<Named>,
    /// Its film or track played, and the switch paused it.
    played: bool,
    /// What was asked to stand for it, a folder (`Shell::stand_ins_wanted`),
    /// and the size a book of it was laid out at: the next file's request
    /// asks its own.
    stand_in_asked: Option<StandIns>,
    laid_out_at: Option<f32>,
}

impl Back {
    /// Whether `key` at `version` is the file `held`, as it was: a step
    /// back to it. Changed meanwhile, it is read again; an entry not
    /// stat-ed (`hydrated` false) says nothing of its version.
    fn finds(
        &self,
        held: &PreviewKey,
        key: &PreviewKey,
        version: &Version,
        hydrated: bool,
    ) -> bool {
        held == key && (self.version.as_ref() == Some(version) || !hydrated)
    }

    /// Whether what was kept of the file (`Kept`) is the file as it stands
    /// at `version` (an entry not stat-ed, `hydrated` false, says nothing
    /// of it), and, a folder, shown as it would be now: what stands for it
    /// asked as it is wanted (`stand_ins`), its way of looking the same
    /// (`same_way`). Else it is read again.
    fn current(
        &self,
        version: &Version,
        hydrated: bool,
        folder: Option<(&Option<StandIns>, bool)>,
    ) -> bool {
        (self.version.as_ref() == Some(version) || !hydrated)
            && folder
                .is_none_or(|(stand_ins, same_way)| self.stand_in_asked == *stand_ins && same_way)
    }
}

/// A switch waiting: what the next file shows, as its sync makes it, while
/// what the file left showed stays drawn, until the window changes as one
/// (`Shell::settle`, ADR-163): once the next is whole and every other part
/// of the window is ready, or at `until` at the latest (the window's hold).
struct Pending {
    next: Box<Showing>,
    until: std::time::Instant,
    /// The key of the file held, which what is drawn is of
    /// (`PreviewState::drawn_key`): its elements are known by it, so its
    /// scroll and places stay as they were.
    key: Option<PreviewKey>,
    /// The next file's preview is whole: it waits for the rest of the
    /// window alone.
    whole: bool,
    /// What a step back to the file held finds again (`Back`).
    back: Option<Back>,
}

/// What the preview is to show, as the pane stands (`Shell::sync_preview_now`).
#[allow(
    clippy::large_enum_variant,
    reason = "made once a sync and taken apart at once, never kept"
)]
enum Target {
    /// This entry: what `seen` counts of it moving, its key and version.
    Shown(u64, PreviewKey, Version, skwir_core::entry::Entry),
    /// This entry, which is no file and has no path (a game): what its row
    /// says is all there is to show.
    Row(Box<ShownRow>),
    /// Nothing: the panel shows the location (a search, the shelf), or the
    /// volume is let go of.
    Nothing,
    /// Not known yet: the pane is moving (its listing filling, the folder
    /// gone to not read yet, a link's file about to be selected). What is
    /// drawn stays as it is until the hold's time: a pane on its way is no
    /// state of its own to draw (the user's rule, 2026-12-06).
    NotYet,
}

/// An entry without a path the panel shows by what its row says.
#[derive(Clone, PartialEq)]
struct ShownRow {
    pane: PaneId,
    entry: skwir_core::Entry,
    /// Where it leads: a game's folder.
    leads: Option<skwir_core::Location>,
    /// The words it was said in (`words::revision`).
    said: u64,
}

/// The pane moved and what it will show is not known yet: until when what
/// is drawn stays (the window's hold, whose wake lets it go then), for the
/// listing the pane moved to. Past it, it stays as said for that listing,
/// what the pane has shown meanwhile: a folder that fills for long with
/// nothing selected, or a plan's files waited for, holds once, not again
/// at each sync. Only a file known since, shown, ends it.
#[derive(Clone, Copy)]
struct Unsure {
    until: std::time::Instant,
    listing: Option<u64>,
}

impl Unsure {
    fn holds(&self) -> bool {
        std::time::Instant::now() < self.until
    }
}

/// What a sync does about a switch, once it ran on the next file's state
/// (`Shell::sync_preview`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterSync {
    /// Another switch while one waited: the file shown before both stays
    /// held, its time counting; the next asked before goes.
    Chain,
    /// Nothing to show any more (the panel closed, nothing selected): the
    /// file held goes.
    LetGo,
    /// The next file whole: it waits for the rest of the window
    /// (`Shell::settle`).
    Whole,
    /// The switch waits on.
    Wait,
    /// A switch began: held or done (`holds`).
    Begin,
    Nothing,
}

/// [`AfterSync`] for a sync that ran while a switch was `waiting` or not,
/// `began` one, `cancelled` what was shown, and found the next file whole
/// (asked only where it matters: it reads the icon's pixels).
fn after_sync(
    waiting: bool,
    began: bool,
    cancelled: bool,
    whole: impl FnOnce() -> bool,
) -> AfterSync {
    match (waiting, began) {
        (true, true) => AfterSync::Chain,
        (true, false) if cancelled => AfterSync::LetGo,
        (true, false) if whole() => AfterSync::Whole,
        (true, false) => AfterSync::Wait,
        (false, true) => AfterSync::Begin,
        (false, false) => AfterSync::Nothing,
    }
}

/// Whether command `name`, of `topic` (none: not registered), makes a
/// switch waiting first (`Shell::run`): what acts on the preview, or on
/// what it plays, acts on the file selected, never on the file held. What
/// moves to another file leaves the hold to the next sync, which holds the
/// first file on through quick steps: the selection, going elsewhere, and
/// the preview's own steps, a viewer's and the whole screen's through
/// pictures (`walks_pictures`, else it turns a page of what is shown).
/// What acts on the files themselves names them by the selection, not by
/// what is drawn.
pub(crate) fn switches_first(
    name: &str,
    topic: Option<skwir_core::command::Topic>,
    walks_pictures: bool,
) -> bool {
    use skwir_core::command::Topic;
    let steps = name == "ui.viewer_step" || name == "ui.fullscreen_step" && walks_pictures;
    !steps && topic.is_none_or(|topic| matches!(topic, Topic::Preview | Topic::Player))
}

/// Whether a switch begun keeps the file left drawn until the window
/// changes as one (`Shell::settle`): it shows something, and the next file
/// is whole already (a picture kept: it changes with the rest of the
/// window) or `coming` (its request out, or a content shown at once whose
/// type or icon is still read). Else the switch is made at once: nothing
/// drawn to keep, or nothing coming to wait for.
fn holds(left_shows: bool, next_whole: bool, coming: bool) -> bool {
    left_shows && (next_whole || coming)
}

/// A preview shown before, kept as it was shown once a switch left it
/// (ADR-163, 5; ADR-146, 7 for pictures; `kept_preview`): what was drawn of
/// it (`Showing`), resting (`Shell::rest_shown`), and what asked for it
/// (`Back`), so that coming back to it (Back, Forward, the file selected
/// again, a step of the whole screen) shows it at once, in the frame the
/// files change in, nothing read again (`Shell::take_kept`). Four at most,
/// of any kind, each let go a minute unseen (`kept_preview::Recent`).
struct Kept {
    showing: Box<Showing>,
    back: Back,
    /// The way of looking at folders it was shown with (a history).
    folder_way: Option<String>,
    /// Where its film or track stood, its player let go: one is opened
    /// again from there as it is shown again (`Shell::show_media`).
    play_from: Option<f64>,
}

/// A picture read ahead for the next step (`read_ahead`), the whole
/// screen's or a walk's: what it is for, as the step's preview will be
/// keyed, and where its worker stands.
pub(crate) struct Ahead {
    key: PreviewKey,
    version: Version,
    cancel: CancelToken,
    slot: Arc<parking_lot::Mutex<AheadSlot>>,
    /// What its worker read of the file: the preview's once the step takes
    /// it (`PreviewState::hold`), so the picture decoded again where it is
    /// (settled, zoomed, its region) never reads the file twice (ADR-101).
    held: HeldSlot,
    /// Where the content's area was shown as it was asked (`Area::place`):
    /// the panel, peek or the whole screen. Read for one, it is not taken in
    /// another, where its room is another's.
    place: u64,
}

impl Ahead {
    /// Whether it is read for `room`, the room the step would show it in
    /// as the content's area was last laid out in `place`, where it is
    /// shown now: asked there, and still asking (it waits for the room laid
    /// out for the preview it was asked from, `Area::room_for`), claimed by
    /// a provider, or fitted in a room that holds it.
    fn fits(&self, room: Option<Room>, place: u64) -> bool {
        if self.place != place {
            return false;
        }
        match &*self.slot.lock() {
            AheadSlot::Asking | AheadSlot::Claimed => true,
            AheadSlot::Decoding { room: read, .. } | AheadSlot::Read { room: read, .. } => {
                match (read, room) {
                    (Some(read), Some(asked)) => read.holds(&asked),
                    (read, asked) => *read == asked,
                }
            }
            AheadSlot::Adopted { .. } | AheadSlot::Done => false,
        }
    }
}

/// Where the worker reading ahead stands, and where its picture goes.
enum AheadSlot {
    /// Asking whether a provider shows the file, then the room it is
    /// fitted in.
    Asking,
    /// One does: nothing is read ahead.
    Claimed,
    /// Decoding, fitted in `room` (none known: as a request would decode
    /// it), with what stands for it once there is one (a progressive JPEG's
    /// eighth), for a step that takes it meanwhile.
    Decoding {
        stand: Option<PreviewContent>,
        room: Option<Room>,
    },
    /// Decoded, fitted in `room`, waiting for the step.
    Read {
        content: PreviewContent,
        room: Option<Room>,
    },
    /// The step came while it decoded: it is the preview's request now,
    /// and its picture goes the request's way.
    Adopted {
        generation: u64,
        tx: flume::Sender<PreviewResult>,
    },
    /// Taken or let go.
    Done,
}

/// The steps the preview takes through its pane's order as the cursor
/// moves, in places of that order (`ListState::sorted`): the entry the next
/// step reaches, the way the last went (Down; in a grid, a row down), or
/// the next one before any step, is read ahead in the panel and in peek
/// (`Shell::read_ahead_next`, ADR-146, 7), as image viewers preload it.
#[derive(Default)]
struct Walk {
    /// The entry shown last, its pane and its place in the order.
    at: Option<(PaneId, EntryId, usize)>,
    /// The last step; 0 before one.
    step: isize,
}

impl Walk {
    /// The preview went to `to`, an entry of a pane listed in `sorted`, or
    /// to no entry. The last one still at its place in the order (an order
    /// sorted again with nothing moved before it) measures the step; else
    /// the walk starts again. Asked once per step, never while painting.
    fn moved(&mut self, to: Option<(PaneId, EntryId)>, sorted: &[EntryId]) {
        let Some((pane, id)) = to else {
            *self = Self::default();
            return;
        };
        let expected = self
            .at
            .and_then(|(_, _, index)| index.checked_add_signed(self.step))
            .filter(|index| sorted.get(*index) == Some(&id));
        let Some(index) = expected.or_else(|| sorted.iter().position(|e| *e == id)) else {
            *self = Self::default();
            return;
        };
        let step = match self.at {
            Some((before, last, at)) if before == pane && sorted.get(at) == Some(&last) => {
                index.cast_signed() - at.cast_signed()
            }
            _ => 0,
        };
        self.step = step;
        self.at = Some((pane, id, index));
    }

    /// The entry shown last is now `to`, renamed: no step, the walk goes on
    /// from it.
    fn renamed(&mut self, from: EntryId, to: EntryId) {
        if let Some((_, id, _)) = &mut self.at
            && *id == from
        {
            *id = to;
        }
    }

    /// Where the walk goes next in `pane`, listed in `sorted`: the way the
    /// last step went, the next entry before any.
    fn next(&self, pane: PaneId, sorted: &[EntryId]) -> Option<EntryId> {
        let (walked, id, index) = self.at?;
        if walked != pane || sorted.get(index) != Some(&id) {
            return None;
        }
        let step = if self.step == 0 { 1 } else { self.step };
        sorted.get(index.checked_add_signed(step)?).copied()
    }
}

struct PreviewResult {
    generation: u64,
    content: PreviewContent,
    complete: bool,
    session: Option<Arc<dyn skwir_core::document::DocumentSession>>,
    media: Option<Media>,
    /// The type the worker read from the bytes when the name did not settle
    /// it (`mime::identify`): the header shows it and the next request of
    /// the same file carries it, so the bytes are asked once.
    sniffed: Option<String>,
    /// The desktop's thumbnail of the file, sent ahead of its preview: kept
    /// aside (`PreviewState::placeholder`), never shown as its content.
    placeholder: bool,
    /// Why the links of what is shown are not followed: a plugin from
    /// outside made it, and may not use the network (ADR-047).
    closed_links: Option<Words>,
    /// A picture written as text (an SVG drawing): the type its Source is
    /// kept by (`SourceTypes`), which the picture's bar offers.
    picture_source: Option<String>,
    /// The side a document's page was asked to be rendered at: the reader's
    /// for the page it shows (`ReaderState::shown_side`), and the side pages
    /// are rendered at if none was before.
    page_side: Option<u32>,
}

/// Facts shown in the header, read from the entry's metadata.
/// How far an entry's type is settled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Typing {
    /// Not yet: a name several types claim (`*.ogg`) gives the most
    /// general of them until the worker reads the file (`mime::identify`).
    #[default]
    Unsettled,
    /// The name alone decides it, or the bytes were read.
    Settled,
    /// The worker tried and could not (the file cannot be read, or its
    /// bytes say nothing): what waits for the type goes on without it.
    Unreadable,
}

#[derive(Clone, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "what the header says of the file, each a fact read once"
)]
pub struct Info {
    /// What the header names it by, as it is drawn: its name with its
    /// controls shown (`DrawnName`), or the location's title, said.
    pub name: String,
    /// Its name on disk, drawn as `name` is (ADR-139, 16: a folder the
    /// system names is shown by that name, and called by its own in
    /// Properties); the location's title where it has none (a search).
    pub on_disk: String,
    /// What the type is called until the database's name arrives
    /// (`typenames::fallback_of`).
    pub type_fallback: String,
    /// What it is, for one that is no file and says so (`keys::PLACE_KIND`).
    pub kind: Option<String>,
    pub mime: Option<String>,
    /// How far `mime` is settled.
    pub typing: Typing,
    pub size: Option<String>,
    /// When it last changed, said where it is drawn as the list says its
    /// dates (`dated`).
    pub modified: Option<SystemTime>,
    pub is_dir: bool,
    /// Whether it holds entries on disk, a package's included
    /// (`Entry::is_folder_on_disk`): what a count of it walks.
    pub holds_folders: bool,
    /// Whether `mime` is a picture's (`fullscreen::is_picture_type`), told
    /// with the type, never per frame: the arrows on the whole screen and
    /// the slideshow walk the pane's pictures.
    pub picture: bool,
    /// Its type's icon as the cache answers it (`icons::Found`): one the
    /// theme lacks is known too, drawn as nothing for good, never waited
    /// for (`next_whole`).
    pub icon: icons::Found,
    pub link: icons::Link,
    /// Named as where the pane is (nothing selected: the location's
    /// title), not as an entry selected: the same folder reached either
    /// way is one preview, its name said again as it is reached.
    pub here: bool,
}

/// How deep the panel follows containers: a file in an archive in an archive.
pub const NESTING: usize = 2;

/// A member of a container, extracted so that it is previewed as the file it
/// is. The directory is private to this preview and goes with it; it is only
/// ever dropped on a worker (`Shell::preview_ascend`), never while painting.
pub struct Nested {
    /// The member's own name, for the header's trail: a label, not a path.
    pub name: String,
    /// What the container calls it, as its rows said when it was opened.
    target: String,
    entry: EntryRef,
    mime: Option<String>,
    path: std::path::PathBuf,
    /// The private directory an extracted member lives in; none for a file of
    /// its own that the container only names (a playlist's track).
    directory: Option<tempfile::TempDir>,
    /// Set for the file that stands for the folder shown (its README, its
    /// cover, `StandIns`): what the folder holds, counted as it was found.
    /// The folder is still what the panel shows: its card, its count and
    /// its Properties are its own.
    stands_for: Option<Holds>,
    /// The watch of the folder that follows the file standing for it while
    /// it is shown (`follow_stand_in`): the folder's own version moves only
    /// for what it holds, never for a file of it written in place. Goes
    /// with the member.
    followed: std::sync::Mutex<Option<skwir_core::fs::Settled>>,
}

/// What a folder holds, counted as it was read: its items, and how many of
/// them are folders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Holds {
    pub items: usize,
    pub folders: usize,
}

/// What is wrong with the records a setting holds, as their names:
/// none empty (the field is required), none a path, none a pattern of
/// `*` alone, which would stand any file for every folder, and none
/// listed twice, letter case ignored.
///
/// # Errors
/// The first wrong name, in the words the dialog uses.
pub(crate) fn check_stand_ins(value: &toml::Value) -> anyhow::Result<()> {
    let mut seen = std::collections::HashSet::new();
    for record in value.as_array().into_iter().flatten() {
        let Some(name) = record.get("name").and_then(toml::Value::as_str) else {
            continue;
        };
        let name = name.trim();
        if name.chars().any(std::path::is_separator) {
            anyhow::bail!(words!(
                preview_stand_in_path = "{ $name } is a path: list a file's name",
                name = Name(name.to_owned()),
                note = "Refused in Settings' list of the files a folder's preview shows: a path where a file's name is asked."
            ));
        }
        if !name.chars().any(|c| c != '*') {
            anyhow::bail!(words!(
                preview_stand_in_every = "{ $name } would find every file: give some of its name",
                name = Name(name.to_owned()),
                note = "Refused in Settings' list of the files a folder's preview shows: a pattern of * alone."
            ));
        }
        if !seen.insert(skwir_core::stand_ins::lowered(name)) {
            anyhow::bail!(words!(
                preview_stand_in_twice = "{ $name } is listed twice",
                name = Name(name.to_owned()),
                note = "Refused in Settings' list of the files a folder's preview shows: the same name twice, letter case ignored."
            ));
        }
    }
    Ok(())
}

/// A folder as its preview reads it, in one pass of its names: what it
/// holds, and the files that may stand for it, if they were looked for.
struct Folder {
    holds: Holds,
    /// The files that may stand for it, in the names' order and, of one
    /// name's, in the order of theirs: its name and its path.
    stand_ins: Vec<(String, PathBuf)>,
}

/// How many of the files one name finds are kept to be tried, the lowest
/// names: a pattern's first file that nothing previews (a `cover.dng`)
/// gives way to the next (`cover.jpg`), and a pattern that finds a whole
/// folder (`*.jpg`) keeps a few, never the folder.
const FILES_A_NAME: usize = 4;

/// Read the folder at `path`: count what it holds and, with `names`, find
/// the files that may stand for it: for each name, the lowest few of the
/// files it finds (`FILES_A_NAME`; `cover.jpg` before `cover.png`), so the
/// same are always found; a file, or a link to one, never a folder nor a
/// special file. A file is found by the first name it takes, never again by
/// a later one. One read of its names, as counting alone makes, and what is
/// kept is a few files per name listed, whatever the folder holds; only a
/// link whose name is wanted, and would be kept, is followed.
fn read_folder(
    path: &Path,
    names: Option<&StandIns>,
    cancel: &CancelToken,
) -> std::io::Result<Folder> {
    let mut holds = Holds::default();
    let mut found: Vec<Vec<(String, PathBuf)>> = vec![Vec::new(); names.map_or(0, StandIns::len)];
    let mut lower = String::new();
    for entry in std::fs::read_dir(path)?.flatten() {
        if cancel.is_cancelled() {
            break;
        }
        holds.items += 1;
        let kind = entry.file_type().ok();
        holds.folders += usize::from(kind.is_some_and(|kind| kind.is_dir()));
        let Some(names) = names else {
            continue;
        };
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        lowered_into(name, &mut lower);
        let Some(rank) = names.rank(&lower) else {
            continue;
        };
        // Where it goes among the name's files kept, lowest first.
        let kept = &mut found[rank];
        let at = kept.partition_point(|(other, _)| other.as_str() < name);
        if at >= FILES_A_NAME {
            continue;
        }
        let file = entry.path();
        let regular = match kind {
            Some(kind) if kind.is_symlink() => std::fs::metadata(&file).is_ok_and(|m| m.is_file()),
            Some(kind) => kind.is_file(),
            None => false,
        };
        if regular {
            kept.insert(at, (name.to_owned(), file));
            kept.truncate(FILES_A_NAME);
        }
    }
    Ok(Folder {
        holds,
        stand_ins: found.into_iter().flatten().collect(),
    })
}

/// The file found to stand for a folder, as the panel goes into it: a file
/// of its own, typed here on the worker, by its name and, where that is not
/// enough (`README`), by its bytes.
fn stand_in_member(name: String, path: PathBuf, holds: Holds) -> anyhow::Result<Arc<Nested>> {
    let entry = EntryRef::from_path(&path).ok_or_else(|| {
        anyhow::Error::from(words!(
            preview_stand_in_gone = "The file that stands for the folder is gone",
            note =
                "Why a folder's preview shows nothing: the README or cover it showed was removed."
        ))
    })?;
    Ok(Arc::new(Nested {
        mime: skwir_platform::mime::identify(std::ffi::OsStr::new(&name), &path)
            .map(|mime| mime.to_string()),
        target: name.clone(),
        name,
        entry,
        path,
        directory: None,
        stands_for: Some(holds),
        followed: std::sync::Mutex::new(None),
    }))
}

/// Of the files found to stand for a folder, in the names' order (of one
/// name's, in theirs), the first a preview shows as what it is
/// (`shown_as_itself`), `request` asking about it from here on. A file
/// Skwir cannot preview (a type nothing shows, bytes only View as hex
/// shows, a file it cannot read) is passed over for the next found, the
/// same name's or the next name's: a file listed never leaves the folder
/// showing nothing. So is one `unasked` keeps unread (`reads_unasked`: a
/// remote's, as its thumbnails are). One try a file, what it read kept for
/// the preview that follows. `None`: the folder is counted.
fn first_shown(
    folder: Folder,
    previews: &skwir_core::preview::Previews,
    request: &mut PreviewRequest,
    unasked: &dyn Fn(&Path) -> bool,
    cancel: &CancelToken,
) -> Option<Arc<Nested>> {
    for (name, file) in folder.stand_ins {
        if cancel.is_cancelled() {
            return None;
        }
        // Read unasked: on a remote, as its thumbnails are (`reads_unasked`).
        if !unasked(&file) {
            continue;
        }
        // Gone since it was listed: the next.
        let Ok(member) = stand_in_member(name, file, folder.holds) else {
            continue;
        };
        request.retarget(member.entry.clone(), member.mime.clone());
        if shown_as_itself(previews, request) {
            return Some(member);
        }
    }
    None
}

/// Whether the file at `file`, to stand for its folder, may be read without
/// being asked for: anywhere on this machine; on a remote, as its
/// thumbnails are (`App::shows_thumbnail`, by the file's size: a README
/// where a remote's small files show theirs), as what a preview reads
/// ahead is (docs/invariants/remote.md). Its size is a stat: on the
/// preview's worker, in the folder's lane, the folders on the way named in
/// `met`.
fn reads_unasked(app: &skwir_core::App, file: &Path, met: &skwir_core::fs::reach::Met) -> bool {
    use skwir_core::fs::reach::{Reads, Thumbnails};
    match app.thumbnails_rule(&Reads::path(file), met) {
        Thumbnails::Always => true,
        Thumbnails::Never => false,
        rule @ Thumbnails::Small => rule.shows(std::fs::metadata(file).ok().map(|meta| meta.len())),
    }
}

/// Follow the file `member` that stands for its folder while it is shown:
/// a watch of the folder (`fs::Settled`: changes, never reads, let settle)
/// that tells `tx` the file's path once it is written, replaced or gone,
/// and wakes the window, which reads it again in place
/// (`Shell::stand_in_changed`). The folder's own version moves only for
/// what it holds, never for one of its files written in place. Set up
/// here, on the preview's worker in the folder's lane, never on the
/// window's thread; dropped with the member, and ends once the preview's
/// channel is gone. A folder that cannot be watched is not followed.
fn follow_stand_in(member: &Nested, tx: flume::Sender<PathBuf>, wake: skwir_core::location::Waker) {
    let Some(folder) = member.path.parent() else {
        return;
    };
    let (path, told) = (member.path.clone(), member.path.clone());
    let followed = skwir_core::fs::Settled::start(
        "stand-in",
        std::time::Duration::from_millis(200),
        move |changed| changed == path,
        move || {
            let sent = tx.send(told.clone()).is_ok();
            if sent {
                wake();
            }
            sent
        },
    );
    let Some(mut followed) = followed else {
        return;
    };
    if followed.watch(folder)
        && let Ok(mut slot) = member.followed.lock()
    {
        *slot = Some(followed);
    }
}

impl Nested {
    /// Whether the member was written out of its container for the panel:
    /// what is beside it on the disk is not what was beside it there.
    pub fn extracted(&self) -> bool {
        self.directory.is_some()
    }

    /// What the container calls it (`Row::target`).
    pub fn target(&self) -> &str {
        &self.target
    }

    /// Where it is read: the file written out, or a track's own.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// The tracks the player walks instead of the folder's: the rows of the
/// playlist the panel went into, in the order it showed them.
pub struct Queue {
    /// How deep the playlist itself is: 0 when it is the entry.
    pub depth: usize,
    pub targets: Vec<String>,
    pub index: usize,
}

/// A track the player stepped to while it was playing: it starts once the
/// panel shows it. It names the entry and, inside a playlist, the row, so it
/// is never taken by a preview of anything else.
pub struct Autoplay {
    pub pane: PaneId,
    pub id: EntryId,
    pub member: Option<String>,
    /// Whether the user asked for it (Play, a step from a track playing),
    /// not `media.autoplay` as it was selected (`MediaState::take_up`).
    pub asked: bool,
}

/// Marker type for dragging the panel's left edge (panel at the right).
#[derive(Clone)]
pub struct ResizeHandle;

/// Marker type for dragging the panel's top edge (panel at the bottom).
#[derive(Clone)]
pub struct ResizeHeightHandle;

/// Which preview the panel shows. A change is another preview: everything
/// about the last one (page, zoom, find, folds, its player) goes with it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PreviewKey {
    pane: PaneId,
    id: EntryId,
    path: PathBuf,
    /// What is read to show it (`Entry::content`): a link's target, so a
    /// link pointed elsewhere is another preview. `None`: nothing is read
    /// (a link that leads nowhere, a pipe, a socket, a device).
    content: Option<EntryRef>,
    providers: u64,
}

/// What the shown file is as the listing last said, and how it is drawn. A
/// change reads the same file again and keeps the reader where they were
/// (`Shell::preview_changed`): a log that grows, a PDF rebuilt, a song
/// whose tags were saved, the desktop turning dark or another code
/// theme chosen for its look.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Version {
    modified: Option<SystemTime>,
    size: Option<u64>,
    /// The colors its code is drawn in.
    code: crate::code_preview::CodeTheme,
    /// The colors its diagrams are drawn in (`Theme::diagrams`).
    diagrams: skwir_core::inspection::DiagramLook,
    /// The grammars code is colored with, as last picked
    /// (`grammars::generation`): a file shown before they were found, or
    /// with others, is colored again with those now used.
    grammars: u64,
}

/// What the panel shows of entry `id` of `pane`: its key, its version and
/// the entry; `None` once the pane does not list it.
fn shown_entry(
    pane: &skwir_core::workspace::Pane,
    pane_id: PaneId,
    id: EntryId,
    providers: u64,
    code: &crate::code_preview::CodeTheme,
    diagrams: &skwir_core::inspection::DiagramLook,
) -> Option<(PreviewKey, Version, skwir_core::Entry)> {
    let entry = pane.entry(id)?;
    let path = pane.path_of(id)?;
    Some((
        PreviewKey {
            pane: pane_id,
            id,
            content: entry.content(&path),
            path,
            providers,
        },
        Version {
            modified: entry
                .metadata
                .value(keys::MODIFIED)
                .and_then(skwir_core::Value::as_time),
            // A folder's as where the pane is makes it (`Shell::here`): its
            // size and the grammars are no part of what its preview shows,
            // and the same folder reached either way is one preview.
            size: entry
                .metadata
                .value(keys::SIZE)
                .and_then(skwir_core::Value::as_u64)
                .filter(|_| !entry.is_dir()),
            code: code.clone(),
            diagrams: diagrams.clone(),
            grammars: if entry.is_dir() {
                0
            } else {
                skwir_platform::grammars::generation()
            },
        },
        entry.clone(),
    ))
}

/// What a file's name decides of how it is shown: its type by name
/// (`mime::of_entry`) and what its text is colored as
/// (`highlight::language_of`: its extension, else its whole name; a folder
/// is never colored). A file renamed to a name that decides the same is
/// shown the same: its preview follows it (ADR-162).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Named {
    mime: Option<String>,
    colored_as: Option<std::ffi::OsString>,
}

impl Named {
    fn of(entry: &skwir_core::Entry) -> Named {
        let name = Path::new(entry.type_name());
        Named {
            mime: skwir_platform::mime::of_entry(entry).map(|mime| mime.0),
            colored_as: (!entry.is_dir())
                .then(|| name.extension().or_else(|| name.file_name()))
                .flatten()
                .map(std::ffi::OsStr::to_owned),
        }
    }
}

impl PreviewKey {
    /// Whether `now` is this entry's file at another name or in another
    /// folder: the same pane, the same file read through the same file,
    /// by the same providers.
    fn moved_to(&self, now: &PreviewKey) -> bool {
        self != now
            && self.pane == now.pane
            && self.providers == now.providers
            && self.id.file == now.id.file
            && self.content.as_ref().map(|c| c.id) == now.content.as_ref().map(|c| c.id)
    }
}

impl Version {
    /// Whether the file itself changed. A date or size learnt for the first
    /// time (the entry's metadata arriving after it was selected) is no
    /// change: the preview already read the file as it is.
    fn rewritten(&self, now: &Version) -> bool {
        fn differs<T: PartialEq>(before: Option<T>, after: Option<T>) -> bool {
            before.is_some() && before != after
        }
        differs(self.modified, now.modified) || differs(self.size, now.size)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreviewPhase {
    Idle,
    Queued,
    Loading,
}

/// What the fields worker reads of the entry Properties shows.
#[derive(Default)]
struct FieldRows {
    /// Fields read on demand (a picture's place).
    fields: Vec<crate::properties::Row>,
    /// Fields read on demand that join a group of Properties' own (where
    /// a download came from, on Windows).
    joined: Vec<crate::properties::SourceRow>,
    /// What the system adds to the mode, and the flags it keeps.
    access: Vec<crate::properties::Row>,
    /// What it takes on its drive, beside its size.
    general: Vec<crate::properties::Row>,
    /// The drive it is on (the folder shown has its own, `Here`).
    volume: Option<crate::properties::Group>,
    /// That drive is mounted read-only: nothing on it changes access.
    read_only: bool,
}

/// A count of what folders hold (`fs::count`), asked by Properties' Count
/// or by `ui.properties`, for what Properties showed then (`counted`): let
/// go of when it shows something else, kept while it shows the same
/// (a click on the row already selected changes nothing).
pub struct Counting {
    /// The pane it counts in.
    pane: PaneId,
    /// What it counts there.
    counted: Counted,
    /// The selection's revision when `counted` was last found unchanged:
    /// while it stays, several selected are not compared again.
    revision: u64,
    /// What it has counted so far, or in all once `now.done`.
    pub now: skwir_core::fs::count::Count,
    /// Still counting: neither done nor stopped.
    pub running: bool,
    cancel: CancelToken,
    generation: u64,
}

/// What a count counts: the entry Properties shows (the folder shown, with
/// nothing selected), or the entries selected, several of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Counted {
    Shown(skwir_core::EntryId),
    Selection {
        len: usize,
        /// The selected entries, in any order (`selection_stamp`).
        stamp: u64,
    },
}

/// The entries `ids` as a set: the same whatever their order, so a
/// selection made again of the same entries is the same.
fn selection_stamp(ids: impl Iterator<Item = skwir_core::EntryId>) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    ids.map(|id| {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        id.hash(&mut hasher);
        hasher.finish()
    })
    .fold(0, u64::wrapping_add)
}

/// What a count's worker sends: its generation, what it has counted, and
/// whether it ended (done, or stopped by its token).
type CountSent = (u64, skwir_core::fs::count::Count, bool);

/// Whether a count `ui.properties` asked still waits while nothing is
/// shown: only for the folder shown with nothing under the cursor, which
/// is on its way. In a place that shows no folder (a search, Recent, the
/// shelf), or with the cursor's entry gone, it is dropped, so selecting
/// something there later is not asking.
fn count_waits(
    cursor: Option<skwir_core::EntryId>,
    location: Option<&skwir_core::Location>,
) -> bool {
    cursor.is_none() && location.is_some_and(skwir_core::Location::is_path)
}

/// Whether nothing selected leaves what the preview is to show not known
/// yet: while a folder fills, what it will select may come (Back's, Up's
/// cursor, put back once listed). Where no folder is shown (a search, the
/// Trash, Nearby), nothing is to show whatever comes (`Shell::here`):
/// known at once, nothing waits for it.
fn unsure_unselected(complete: bool, location: Option<&skwir_core::Location>) -> bool {
    !complete && location.is_some_and(skwir_core::Location::is_path)
}

/// Whether a count of `counted` in its pane, found unchanged last at the
/// selection's revision it holds, still counts what is shown in `pane`
/// at `revision`; `now` says what would be counted now, asked unless the
/// revision held proves several selected unchanged.
fn still_counts(
    (counted_in, counted, at): (PaneId, Counted, u64),
    (pane, revision): (PaneId, u64),
    now: impl FnOnce() -> Option<Counted>,
) -> bool {
    if counted_in != pane {
        return false;
    }
    if revision == at && matches!(counted, Counted::Selection { .. }) {
        return true;
    }
    now() == Some(counted)
}

// Independent switches of one panel, not a state machine in disguise.
#[allow(clippy::struct_excessive_bools)]
pub struct PreviewState {
    pub reader: crate::reader::ReaderState,
    pub inspection: crate::inspector::State,
    pub media: crate::media::MediaState,
    pub menu: Option<crate::toolbar::Popup>,
    /// What More holds about the entry shown, asked as it opened
    /// (`Shell::preview_entry_items`), and how its sources are asked again
    /// once one learned more (`Shell::refill_menus`).
    pub(crate) menu_entry: Vec<skwir_core::registry::MenuItem>,
    pub(crate) menu_refill: crate::menu::Refill,
    /// The Preview switch (F11, the Preview button): the panel shows the
    /// preview of what is selected. With `properties_on`, one of the two
    /// switches the panel is made of (`panel_open`); part of the window's
    /// shape.
    pub preview_on: bool,
    /// Peek's overlay (Space): the preview for a moment, whatever the
    /// switches say.
    pub peek: bool,
    /// The panel's width at the right edge, and its height at the bottom:
    /// each remembered, so moving it back finds it as it was. The height is
    /// `None` until its edge is dragged: the default makes room for the
    /// pinned player's dock (`Shell::preview_panel_height`).
    pub width: f32,
    pub height: Option<f32>,
    pub info: Info,
    pub content: Option<PreviewContent>,
    pub(crate) phase: PreviewPhase,
    /// Whether the wait has gone on long enough to be shown (`sync_busy`):
    /// what the "Loading…" text, the caption and the bar under the toolbar
    /// all read, so a preview that comes at once never flickers through them.
    busy: bool,
    /// The grace of one request: its generation, and the timer.
    busy_timer: Option<(u64, gpui::Task<()>)>,
    cancel: Option<CancelToken>,
    pub(crate) generation: u64,
    key: Option<PreviewKey>,
    /// The entry shown in a file's place, one that is none.
    row: Option<ShownRow>,
    /// Its picture, as this frame draws it (`Shell::draw_row_picture`).
    pub(crate) row_picture: Option<crate::game_art::Drawn>,
    version: Option<Version>,
    /// What the name of the file shown decided when its preview began:
    /// renamed to a name that decides the same, it is the same preview
    /// (`Shell::preview_moved`).
    named: Option<Named>,
    /// What is read of the file shown, as it was at its time modified
    /// (ADR-101): every request about it shares the slot.
    held: Option<(EntryRef, Option<SystemTime>, HeldSlot)>,
    /// A switch to another file begun in this sync (`Shell::sync_preview`).
    switching: Option<Switching>,
    /// How many times what was shown was let go of (`cancel_preview`): a
    /// sync that did tells a switch waiting that nothing is to be shown.
    cancels: u64,
    /// The next file's preview waited for while the file left stays drawn
    /// (`Showing`).
    pending: Option<Pending>,
    /// Since the pane moved and what it will show is not known yet
    /// (`Target::NotYet`): what is drawn stays, untouched, until this
    /// says, then nothing is (`Shell::sync_preview_now`).
    unsure: Option<Unsure>,
    /// What changes in place of the file drawn (its name as reached, what
    /// Properties says, what arrives of it) waits while the files drawn
    /// beside it are the folder left (`ListState::holding`): it changes
    /// with them as the window settles (`Shell::settle`, ADR-163, 1).
    in_place: bool,
    /// Nothing to show, found while a switch waits and the files drawn
    /// beside the file held are still the folder left: the switch is to
    /// nothing, whole at once, made with them as the window settles
    /// (`Shell::sync_preview`), the file held drawn until then.
    to_nothing: bool,
    /// The request in flight reads the shown file again after it changed:
    /// what it brings keeps the folds, the selection and the place.
    pub(crate) refresh: bool,
    pub(crate) page: u32,
    /// The location it was last shown in: come to from another, a hit is
    /// opened at the page it matched on (`match_to_open`); in the same one,
    /// it stays where the reader left it.
    placed_in: Option<skwir_core::location::Location>,
    pub(crate) seconds: Option<f64>,
    pub(crate) zoom: Option<f32>,
    pub(crate) fit_width: bool,
    /// Where a picture zoomed past the panel is scrolled to (`picture`).
    pub(crate) picture_scroll: gpui::ScrollHandle,
    /// A press holding what is shown, a picture or a document's pages, to
    /// move it by dragging (`elements::pan`, ADR-143).
    pub(crate) grab: crate::elements::pan::Grab,
    /// The file's thumbnail while its preview is on its way, or the page a
    /// document opens on drawn small (`reader_scroll::draft_side`): shown
    /// only once the wait has lasted, as "Loading…" is (`body`).
    pub(crate) placeholder: Option<PreviewContent>,
    /// Whether the placeholder is a page drawn by the document's reader,
    /// which stands where the page will, whatever the file's type.
    pub(crate) placeholder_page: bool,
    /// The side an image was asked to be decoded at for a zoom
    /// (`sharpen_picture`); 0 for the display side.
    pub(crate) picture_side: u32,
    /// What shows of the picture past what is held of it whole (ADR-146,
    /// 5), what is asked of it, and the region and side last asked.
    pub(crate) detail: Option<Detail>,
    pub(crate) detail_asked: crate::latest::Latest<anyhow::Result<Detail>>,
    pub(crate) detail_wanted: Option<([u32; 4], u32)>,
    /// Whether the picture shown is asked at its side, not a tenth short:
    /// the walk stopped on it (`settle_picture`); and the wait for that.
    pub(crate) exact: bool,
    settle: Option<gpui::Task<()>>,
    /// The side the walk's rest asked the picture at (`settle_picture`),
    /// which `Sharpen` counts as asked; 0 before.
    pub(crate) settled: u32,
    /// Previews shown before, kept as they were shown (`Kept`), the last
    /// kept first, and the one timer that lets them go once unseen a
    /// minute (`Shell::arm_kept_expiry`), which draws nothing.
    kept: crate::kept_preview::Recent<PreviewKey, Kept>,
    kept_expiry: Option<gpui::Task<()>>,
    /// How the last files left were left, while the frames are traced:
    /// what they say of one come back to and read again (`frames::again`).
    leaving: crate::kept_preview::Leaving<PreviewKey>,
    /// Where a film or a track kept and shown again stood, its player let
    /// go while it was kept: its request opens a player alone, its picture
    /// drawn already (`Shell::take_kept`), sought there once it opens
    /// (`Shell::show_media`).
    play_from: Option<f64>,
    /// The side document pages are rendered at: the one they were last
    /// shown at (`Shell::document_shown`), kept from one document to the
    /// next, so a page opens at the size the panel shows it. `None` until a
    /// page was rendered: the first is rendered at the side the content's
    /// area says (`area`).
    pub(crate) page_side: Option<u32>,
    /// The side a page would be rendered at in the content's area, as it
    /// was last laid out (`watch_area`), shared with the preview's job.
    pub(crate) area: Arc<crate::reader_scroll::Area>,
    /// Whether the window is shown (`Shell::media_shown`): a film's player
    /// opened while it is not sends no frames until it is.
    pub(crate) window_shown: bool,
    /// The box a film's or a track's picture is asked to fit: the content's
    /// area, width by height in device pixels, each in `SHARPEN_STEP`s
    /// (`watch_area`), kept from one file to the next. Larger later, the
    /// picture shown asks again (`Sharpen`).
    pub(crate) media_box: (u32, u32),
    /// The size chosen for a book laid out by its engine (`MuPDF`'s books),
    /// a percentage of Reading's 100 % as an inspection's is
    /// (`inspector::State::percent`); `None` until the reader changes it,
    /// Reading's setting (`book_text_size`). A book in reading mode keeps
    /// its own (`inspector::State`), pictures and pages zoom instead.
    pub(crate) text_percent: Option<u32>,
    /// The text size, in pixels, the book shown (or on its way) was asked to
    /// be laid out at: what the size it should be at is compared with, as
    /// its session comes and as a size changes (`Shell::follow_book_size`).
    pub(crate) laid_out_at: Option<f32>,
    tx: flume::Sender<PreviewResult>,
    rx: flume::Receiver<PreviewResult>,
    /// Peek's keyboard, and the whole screen's where what it shows has none.
    pub peek_focus: Option<FocusHandle>,
    /// The key that opened peek, until it is let go (ADR-066).
    pub(crate) peek_press: Option<PeekPress>,
    /// The preview on the whole screen (`fullscreen.rs`): kept while the
    /// file shown changes, so a step or a slideshow stays there.
    pub fullscreen: Option<crate::fullscreen::Fullscreen>,
    /// The picture read ahead for the next step.
    ahead: Option<Ahead>,
    /// The steps the preview takes through its pane's order.
    walk: Walk,
    /// The files of the same kind (music, films, pictures) before and after
    /// this one in the pane's order; found when the listing, its order or
    /// the entry changes (`properties_at`), never while painting.
    pub neighbours: (Option<EntryId>, Option<EntryId>),
    /// The track to start once shown: the one before it ended, or the user
    /// stepped to it while listening.
    pub autoplay: Option<Autoplay>,
    /// Set while the panel plays a track of a playlist.
    pub queue: Option<Queue>,
    /// Why the links of what the panel shows are not followed
    /// (`PreviewResult::closed_links`): `Shell::follow_document_link`
    /// says it instead.
    pub closed_links: Option<Words>,
    /// The type a picture written as text offers its Source by
    /// (`PreviewResult::picture_source`).
    pub picture_source: Option<String>,
    /// How the request on its way asked to look at the file
    /// (`preview_request`): what the content it brings answers.
    pub(crate) asked: skwir_core::inspection::InspectRequest,
    /// How the panel's content was asked to be looked at: `asked` as it
    /// was when the content came (`replace_preview_content`). The bars
    /// light by it (Full preview), never by a request still on its way,
    /// so a bar changes once, with what it shows (an inspection's own is
    /// `inspector::Display::origin`).
    pub(crate) shown: skwir_core::inspection::InspectRequest,
    /// The members the panel went down into, outermost first.
    pub nested: Vec<Arc<Nested>>,
    /// A member asked for and not extracted yet: the worker's next job.
    pub descend: Option<String>,
    /// The user left the file that stood for the folder shown (its ×, its
    /// trail): the folder's count is shown until another entry is.
    pub(crate) stand_in_left: bool,
    /// What the folder shown was asked to be stood for by, as its request
    /// went (`Shell::stand_ins_wanted`): asked again when that changes (the
    /// Preview turned on, the names changed).
    stand_in_asked: Option<StandIns>,
    /// The other ways of looking at the entry shown (`PreviewProvider::way`:
    /// its history), each a button of the entry's bar: asked of the
    /// providers on a worker beside its preview, once an entry
    /// (`ways_for`), never before it.
    pub(crate) ways: Vec<(&'static str, skwir_core::preview::Way)>,
    ways_for: Option<PreviewKey>,
    /// The last ask's serial, which its answer carries: an answer to an
    /// ask for the file shown before it moved is its answer still.
    ways_asked: u64,
    ways_cancel: Option<CancelToken>,
    ways_tx: flume::Sender<(u64, Vec<(&'static str, skwir_core::preview::Way)>)>,
    ways_rx: flume::Receiver<(u64, Vec<(&'static str, skwir_core::preview::Way)>)>,
    /// The way of looking chosen for folders (ADR-133: History): every
    /// folder it looks at shows it, until it is turned off; part of the
    /// window's shape.
    pub folder_way: Option<String>,
    /// The view of the container each member was opened from, kept above
    /// it (`members.rs`): one per member of `nested`, `None` for a
    /// container whose view is not kept (a playlist).
    containers: Vec<Option<crate::members::Parked>>,
    /// The view the member of `descend` is asked from, until it arrives.
    pub(crate) container_asked: Option<crate::members::Parked>,
    /// Its share of the room beside the member, as their edge was dragged.
    pub members_share: crate::elements::edge::Share,
    /// What a press on the member's side under a container's view gives
    /// the keyboard to, when nothing inside takes it.
    pub member_focus: Option<FocusHandle>,
    /// Whether the open popup (`menu`) is of the container's bar rather
    /// than the bar of what is shown.
    pub(crate) menu_parked: bool,
    nested_tx: flume::Sender<(u64, Arc<Nested>)>,
    nested_rx: flume::Receiver<(u64, Arc<Nested>)>,
    /// The file standing for the folder shown, written in place, replaced
    /// or gone, by its path (`follow_stand_in`).
    stand_in_tx: flume::Sender<PathBuf>,
    stand_in_rx: flume::Receiver<PathBuf>,
    /// Fields read on demand that Properties shows (a picture's place,
    /// `skwir_core::fields`), for the entry of `properties_at`: read on a
    /// worker, arriving with the generation they were asked at.
    pub fields: Vec<crate::properties::Row>,
    /// Fields read with `fields` that join a group of Properties' own:
    /// where a download came from, as Windows' mark says (Source).
    pub fields_joined: Vec<crate::properties::SourceRow>,
    fields_generation: u64,
    /// What the system adds to the file's mode (ACLs, capabilities) and
    /// the flags it keeps, read with `fields`, shown under Permissions.
    pub access: Vec<crate::properties::Row>,
    /// What the file takes on its drive, read with `fields`, under General.
    pub general: Vec<crate::properties::Row>,
    /// The drive the entry is on, read with `fields`; the folder shown has
    /// its own (`Here::volume`).
    pub volume: Option<crate::properties::Group>,
    /// That drive is mounted read-only, read with `fields`: Properties
    /// offers no change of access there.
    pub read_only: bool,
    /// The volume last read for an entry (`VolumeFacts::kept`).
    volume_cache: VolumeCache,
    /// What plugins say of the entry shown (`Registry::property_sources`),
    /// each row with the group it joins; until they answer, the rows they
    /// said they answer, labelled and empty (`properties::places`).
    pub plugin_rows: Vec<crate::properties::SourceRow>,
    /// The file `plugin_rows` are of, as `fields_for` says it.
    sources_of: Option<(
        std::path::PathBuf,
        Option<std::time::SystemTime>,
        Option<u64>,
    )>,
    /// What the sources were last asked of: the file as `fields_for` says
    /// it, and their revisions.
    sources_asked: Option<(
        std::path::PathBuf,
        Option<std::time::SystemTime>,
        Option<u64>,
        u64,
    )>,
    sources_generation: u64,
    sources_cancel: Option<CancelToken>,
    sources_tx: flume::Sender<(u64, Vec<crate::properties::SourceRow>)>,
    sources_rx: flume::Receiver<(u64, Vec<crate::properties::SourceRow>)>,
    /// The type the preview's worker read of the bytes, said as soon as it
    /// is, with its request's generation (none, if it could not): what
    /// waits for the type (a source's rows) does not wait for the preview
    /// to be drawn, nor for good.
    typed_tx: flume::Sender<(u64, Option<String>)>,
    typed_rx: flume::Receiver<(u64, Option<String>)>,
    /// A count of what folders hold, asked for.
    pub count: Option<Counting>,
    count_generation: u64,
    /// `ui.properties` opened them: count once they show folders.
    count_wanted: bool,
    count_tx: flume::Sender<CountSent>,
    count_rx: flume::Receiver<CountSent>,
    fields_tx: flume::Sender<(u64, FieldRows)>,
    fields_rx: flume::Receiver<(u64, FieldRows)>,
    /// The file the fields were read of, as of its version (its path,
    /// modification time and size): read again only when it changes, not
    /// when a batch of metadata changes the listing, so they do not blink.
    fields_for: Option<(
        std::path::PathBuf,
        Option<std::time::SystemTime>,
        Option<u64>,
    )>,
    /// The words' revision the fields were read at (`words::revision`):
    /// their labels are said on the worker, so they are read again as it
    /// moves.
    fields_said: u64,
    /// The reading of the fields under way, cancelled by the next.
    fields_cancel: Option<CancelToken>,
    /// The entry Properties was collected for: collected again when it
    /// changes, whatever else the listing does.
    properties_entry: Option<skwir_core::entry::Entry>,
    /// The entry whose tags and rating the header says, as
    /// `properties_entry`: the file shown's, held with it (`Showing`).
    noted: Option<skwir_core::entry::Entry>,
    /// What the entry says about itself, collected when it or its listing
    /// changes (`properties_at`), never while painting.
    pub properties: Vec<crate::properties::Group>,
    properties_at: Option<u64>,
    /// Several entries selected: how many, what they weigh together, and
    /// who may use them; empty with one. Collected with Properties, and
    /// again as the listing's sizes move (`summary_at`): the files'
    /// sizes and modes arrive after the selection.
    pub selection_summary: Vec<crate::properties::Group>,
    /// What `selection_summary` was collected for: Properties' key, and
    /// the listing's `size_version`.
    summary_at: Option<(u64, u64)>,
    /// A drive the entries selected are on is mounted read-only: their
    /// shared permissions offer no change. Read on a worker, one look per
    /// drive, when several are selected.
    pub selection_read_only: bool,
    selection_drives: crate::latest::Latest<bool>,
    /// The devices `selection_drives` was asked of.
    selection_drives_of: Vec<u64>,
    /// The Properties switch (Alt+Enter, Ctrl+I, the Properties button):
    /// the panel shows Properties, over the preview while the Preview
    /// switch is on too, else alone; part of the window's shape.
    pub properties_on: bool,
    /// Its share of the room over a preview, above it and beside it, as
    /// their edge was dragged; part of the window's shape.
    pub properties_share: crate::elements::edge::Share,
    /// The groups the user folded or unfolded; part of the window's shape.
    pub properties_folds: crate::properties::Folds,
    /// The types whose files open on their source; part of the window's
    /// shape.
    pub source_types: SourceTypes,
    /// The types turned in 3D or shown by their picture (`TurnedTypes`).
    pub turned_types: TurnedTypes,
    pub properties_scroll: gpui::ScrollHandle,
    /// Focus of a picture, so the zoom keys reach it once it is clicked.
    pub image_focus: Option<FocusHandle>,
    /// Where a map preview is moved and zoomed to: the file's, kept when
    /// it is read again, dropped with it (`cancel_preview`).
    pub(crate) map: crate::map_preview::MapState,
    /// How a 3D model is turned, moved and zoomed: the file's, dropped
    /// with it (`cancel_preview`).
    pub(crate) model: crate::model_preview::ModelState,
    /// Whether the hexadecimal provider is registered, keyed by the preview
    /// registry revision it was read at (see `preview_toolbar::hex_available`).
    pub(crate) hex_provider: std::cell::Cell<Option<(u64, bool)>>,
    /// Where the pane is, shown while nothing is selected (`Shell::here`).
    here: Option<Here>,
}

/// The folder a pane shows, as the panel shows it while nothing in it is
/// selected: stat-ed, with the volume that holds it, on a worker (a sleeping
/// disk blocks both), again when the pane shows another location or its
/// listing completes a change.
struct Here {
    /// The pane, the location's text, the listing's version once
    /// complete (0 while it streams), and its `itself_version`.
    stamp: (PaneId, String, u64, u64),
    /// Answers taken from the worker: what is shown of the folder is built
    /// again from each, not only when the stamp moves (until the answer,
    /// the entry is the one kept from before).
    answers: u64,
    entry: Option<skwir_core::entry::Entry>,
    volume: Option<crate::properties::Group>,
}

/// What the worker learns of the volume holding a folder: the mount it is
/// under, its free and total bytes, and whether it is mounted read-only.
#[derive(Clone)]
struct VolumeFacts {
    mount: Option<skwir_platform::places::Mount>,
    space: Option<(u64, u64)>,
    read_only: bool,
}

/// The volume last read for an entry, by its device, and when: walking a
/// folder's files asks the same one over and over, and the mount table
/// costs a look at each drive's sysfs.
type VolumeCache = Arc<parking_lot::Mutex<Option<(u64, std::time::Instant, VolumeFacts)>>>;

/// How long a volume read for an entry is said again for its neighbours.
const VOLUME_KEPT: std::time::Duration = std::time::Duration::from_secs(5);

impl VolumeFacts {
    /// Read on a worker: the mount table and the filesystem's counts.
    fn of(path: &Path) -> Self {
        let mount = skwir_platform::places::mounts()
            .into_iter()
            .filter(|m| path.starts_with(&m.path))
            .max_by_key(|m| m.path.as_os_str().len());
        VolumeFacts {
            mount,
            space: skwir_platform::places::space(path),
            read_only: skwir_core::fs::volume::read_only(path).unwrap_or(false),
        }
    }

    /// [`VolumeFacts::of`] the entry at `path` on device `device`, from
    /// `cache` while it is fresh. On a worker.
    fn kept(cache: &VolumeCache, device: u64, path: &Path) -> Self {
        if let Some((kept, at, facts)) = cache.lock().as_ref()
            && *kept == device
            && at.elapsed() < VOLUME_KEPT
        {
            return facts.clone();
        }
        let facts = Self::of(path);
        *cache.lock() = Some((device, std::time::Instant::now(), facts.clone()));
        facts
    }

    /// Properties' Volume group, the volume named as the sidebar names it.
    fn group(self, app: &skwir_core::App) -> Option<crate::properties::Group> {
        use crate::properties::Row;
        // Folded as Properties ships, it says which drive and how full.
        let mut rows = Vec::new();
        if let Some(mount) = &self.mount {
            let name = app
                .location_title(&skwir_core::Location::from_path(&mount.path))
                .say();
            rows.push(
                Row::new(volume_label().say(), name)
                    .in_gist()
                    .led(crate::properties::Lead::On),
            );
            if !mount.source.is_empty() {
                rows.push(Row::new(
                    words!(
                        preview_volume_device = "Device",
                        note = "A row's label in Properties' Volume: the device a drive is (/dev/sda1), or where it is mounted from."
                    )
                    .say(),
                    mount.source.clone(),
                ));
            }
            rows.push(Row::new(
                words!(
                    preview_volume_filesystem = "Filesystem",
                    note =
                        "A row's label in Properties' Volume: the drive's filesystem (ext4, NTFS)."
                )
                .say(),
                mount.fstype.clone(),
            ));
        }
        if let Some((free, total)) = self.space {
            rows.push(
                Row::new(
                    words!(
                        preview_volume_free = "Free",
                        note = "A row's label in Properties' Volume: the room left on the drive."
                    )
                    .say(),
                    words!(
                        preview_volume_free_of = "{ $free } of { $total }",
                        free = words::Size(free),
                        total = words::Size(total),
                        note = "In Properties' Volume: the room left on the drive, of all its room (12 GB of 512 GB)."
                    )
                    .say(),
                )
                .gist(
                    words!(
                        preview_volume_free_gist = "{ $free } free",
                        free = words::Size(free),
                        note = "Properties' Volume, folded: the room left on the drive (12 GB free)."
                    )
                    .say(),
                ),
            );
        }
        if self.read_only {
            rows.push(Row::new(
                words!(
                    preview_volume_read_only = "Read-only",
                    note = "A row's label in Properties' Volume: the drive cannot be written to."
                )
                .say(),
                words!(
                    preview_volume_read_only_value = "Nothing on it can change",
                    note = "In Properties' Volume, after Read-only."
                )
                .say(),
            ));
        }
        if let Some(mount) = &self.mount {
            rows.push(Row::new(
                words!(
                    preview_volume_mounted_at = "Mounted at",
                    note =
                        "A row's label in Properties' Volume: the folder the drive is mounted at."
                )
                .say(),
                mount.path.to_string_lossy().into_owned(),
            ));
        }
        // Seldom looked at: it ships folded, its heading saying the gist.
        (!rows.is_empty()).then(|| crate::properties::Group {
            folded: true,
            ..crate::properties::Group::new(crate::properties::group_keys::VOLUME, rows)
        })
    }
}

impl Default for PreviewState {
    fn default() -> Self {
        let (tx, rx) = flume::unbounded();
        let (nested_tx, nested_rx) = flume::unbounded();
        let (stand_in_tx, stand_in_rx) = flume::unbounded();
        let (ways_tx, ways_rx) = flume::unbounded();
        let (fields_tx, fields_rx) = flume::unbounded();
        let (count_tx, count_rx) = flume::unbounded();
        let (sources_tx, sources_rx) = flume::unbounded();
        let (typed_tx, typed_rx) = flume::unbounded();
        PreviewState {
            // No file yet: each one shown gets a reader of its own, in the
            // mode the user chose (`Shell::let_reader_go`).
            reader: crate::reader::ReaderState::new(false, false),
            inspection: crate::inspector::State::default(),
            media: crate::media::MediaState::default(),
            menu: None,
            menu_entry: Vec::new(),
            menu_refill: crate::menu::Refill::default(),
            preview_on: false,
            peek: false,
            width: DEFAULT_WIDTH,
            height: None,
            info: Info::default(),
            content: None,
            phase: PreviewPhase::Idle,
            busy: false,
            busy_timer: None,
            cancel: None,
            generation: 0,
            row: None,
            row_picture: None,
            key: None,
            version: None,
            named: None,
            held: None,
            switching: None,
            cancels: 0,
            pending: None,
            unsure: None,
            in_place: false,
            to_nothing: false,
            refresh: false,
            page: 1,
            placed_in: None,
            seconds: None,
            zoom: None,
            fit_width: false,
            picture_scroll: gpui::ScrollHandle::new(),
            grab: crate::elements::pan::Grab::default(),
            placeholder: None,
            placeholder_page: false,
            picture_side: 0,
            detail: None,
            detail_asked: crate::latest::Latest::default(),
            detail_wanted: None,
            exact: false,
            settle: None,
            settled: 0,
            kept: crate::kept_preview::Recent::default(),
            kept_expiry: None,
            leaving: crate::kept_preview::Leaving::default(),
            play_from: None,
            page_side: None,
            area: Arc::default(),
            window_shown: true,
            media_box: (2 * SHARPEN_STEP, 2 * SHARPEN_STEP),
            text_percent: None,
            laid_out_at: None,
            tx,
            rx,
            peek_focus: None,
            peek_press: None,
            fullscreen: None,
            ahead: None,
            walk: Walk::default(),
            neighbours: (None, None),
            queue: None,
            closed_links: None,
            picture_source: None,
            asked: skwir_core::inspection::InspectRequest::default(),
            shown: skwir_core::inspection::InspectRequest::default(),
            autoplay: None,
            nested: Vec::new(),
            containers: Vec::new(),
            container_asked: None,
            members_share: crate::elements::edge::Share::even(crate::members::SHARE),
            member_focus: None,
            menu_parked: false,
            descend: None,
            stand_in_left: false,
            stand_in_asked: None,
            ways: Vec::new(),
            ways_for: None,
            ways_asked: 0,
            ways_cancel: None,
            ways_tx,
            ways_rx,
            folder_way: None,
            nested_tx,
            nested_rx,
            stand_in_tx,
            stand_in_rx,
            fields: Vec::new(),
            fields_joined: Vec::new(),
            fields_generation: 0,
            access: Vec::new(),
            general: Vec::new(),
            volume: None,
            read_only: false,
            volume_cache: VolumeCache::default(),
            plugin_rows: Vec::new(),
            sources_of: None,
            sources_asked: None,
            sources_generation: 0,
            sources_cancel: None,
            sources_tx,
            typed_tx,
            typed_rx,
            sources_rx,
            count: None,
            count_generation: 0,
            count_wanted: false,
            count_tx,
            count_rx,
            fields_tx,
            fields_rx,
            fields_for: None,
            fields_said: 0,
            fields_cancel: None,
            properties_entry: None,
            noted: None,
            properties: Vec::new(),
            properties_at: None,
            selection_summary: Vec::new(),
            summary_at: None,
            selection_read_only: false,
            selection_drives: crate::latest::Latest::default(),
            selection_drives_of: Vec::new(),
            properties_on: false,
            properties_share: crate::elements::edge::Share::even(crate::properties::SHARE),
            properties_folds: crate::properties::Folds::default(),
            source_types: SourceTypes::default(),
            turned_types: TurnedTypes::default(),
            properties_scroll: gpui::ScrollHandle::new(),
            image_focus: None,
            map: crate::map_preview::MapState::default(),
            model: crate::model_preview::ModelState::default(),
            hex_provider: std::cell::Cell::new(None),
            here: None,
        }
    }
}

impl PreviewState {
    /// Whether the switch waiting is due by its time: past it, the next
    /// file is shown as it stands. Before, its sync takes in what answers
    /// it, and the switch is made once it is whole (`next_whole`).
    fn switch_due(pending: &Pending) -> bool {
        std::time::Instant::now() >= pending.until
    }

    /// Whether the next file's preview is whole as far as the state says:
    /// its content come, its type read, its icon known (a picture, or none
    /// in the theme, for good). Asked of what the sync runs on
    /// (`Shell::sync_preview`); `Shell::next_whole` asks its icon's pixels
    /// too.
    fn next_whole(&self) -> bool {
        self.content.is_some()
            && self.info.typing != Typing::Unsettled
            && self.info.icon != icons::Found::NotYet
    }

    /// Whether what is drawn is the file left's, held while the next one's
    /// preview comes (`Showing`): seen, never pointed at.
    pub(crate) fn holds_left(&self) -> bool {
        self.pending.is_some()
    }

    /// Whether the preview waits for the window to change as one
    /// (`Shell::settle`): a switch waiting, the pane moved and what it
    /// will show not known yet, or what changes in place of the file drawn
    /// while the files beside it hold (`in_place`).
    pub(crate) fn waits(&self) -> bool {
        self.pending.is_some() || self.unsure.as_ref().is_some_and(Unsure::holds) || self.in_place
    }

    /// Whether what it waits for is ready: the next file's preview whole,
    /// and nothing still unknown.
    pub(crate) fn ready(&self) -> bool {
        !self.unsure.as_ref().is_some_and(Unsure::holds)
            && self.pending.as_ref().is_none_or(|pending| pending.whole)
    }

    /// The key of the file what is drawn is of: the file left's while it
    /// is held (`Showing`), else the file asked for. What draws reads this,
    /// never `key`, which is the next file's from the moment it is asked.
    fn drawn_key(&self) -> Option<&PreviewKey> {
        match &self.pending {
            Some(pending) => pending.key.as_ref(),
            None => self.key.as_ref(),
        }
    }

    /// What is read of `content`, the file to show, as it is at `modified`
    /// (ADR-101): the same file at the same version keeps what was read;
    /// the file shown before is kept a minute (`held_before`) and taken
    /// back if it is this one. Under Full preview (`whole`) the file is
    /// kept whole up to `WHOLE_FULL`, alone. A remote's file is copied for
    /// a program into `scratch`, the preview's own folder.
    fn held_for(
        &mut self,
        content: &EntryRef,
        modified: Option<SystemTime>,
        whole: bool,
        scratch: Scratch,
    ) -> HeldSlot {
        let keeps = if whole { WHOLE_FULL } else { WHOLE };
        if let Some((entry, at, slot)) = &self.held
            && entry == content
            && *at == modified
            && slot.keeps() == keeps
        {
            return slot.clone();
        }
        // The one asked for is taken back before the one left is kept in
        // its place: flipping between two keeps both.
        let back = crate::held_before::take(content, modified);
        let slot = match back {
            Some(held) if held.keeps() == keeps => HeldSlot::holding(content.clone(), held),
            _ => HeldSlot::copying(keeps, Some(scratch)),
        };
        self.hold(content, modified, slot.clone());
        if whole {
            crate::held_before::let_go();
        }
        slot
    }

    /// `slot` is what is read of `content`, the file shown, as it is at
    /// `modified` (a request's, or what a picture read ahead read): the file
    /// shown before is kept a minute (`held_before`).
    fn hold(&mut self, content: &EntryRef, modified: Option<SystemTime>, slot: HeldSlot) {
        if let Some((entry, at, before)) = self.held.take()
            && let Some(held) = before.get()
            && !(entry == *content && at == modified)
        {
            crate::held_before::keep(entry, at, held);
        }
        self.held = Some((content.clone(), modified, slot));
    }

    /// What asks for the file shown, whole, for a step back to it
    /// (`Back`): `played`, its film or track played until the step paused
    /// it.
    fn back(&self, played: bool) -> Back {
        Back {
            version: self.version.clone(),
            named: self.named.clone(),
            played,
            stand_in_asked: self.stand_in_asked.clone(),
            laid_out_at: self.laid_out_at,
        }
    }

    /// `key` left `how`, noted while the frames are traced: what they say
    /// of it if it is come back to and read again (`frames::again`).
    fn note_left(&mut self, key: &PreviewKey, how: Left) {
        if crate::frames::traced() {
            self.leaving.note(key.clone(), how);
        }
    }

    /// The file asked for (`key`) left `how` (`note_left`).
    fn note_shown_left(&mut self, how: Left) {
        if crate::frames::traced()
            && let Some(key) = &self.key
        {
            self.leaving.note(key.clone(), how);
        }
    }

    /// What the preview shown holds, roughly, in bytes, for the bound of
    /// what is kept (`kept_preview::BYTES`): the pixels of its picture, its
    /// pages and the pictures decoded for its text, its text and its mesh.
    /// Not counted: a document's helper and what the GPU holds, which are
    /// not the window's to measure, nor a text read where it is shown, a
    /// few chunks at a time.
    fn weight(&self) -> usize {
        fn pixels(image: &gpui::RenderImage) -> usize {
            if let Some(planes) = image.planes() {
                return planes.bytes.len();
            }
            (0..image.frame_count())
                .filter_map(|frame| image.as_bytes(frame))
                .map(<[u8]>::len)
                .sum()
        }
        let content = match &self.content {
            Some(PreviewContent::Image { image, .. }) if !self.reader.scroll.holds(image) => {
                pixels(image)
            }
            Some(PreviewContent::Inspection(display)) => {
                let data = &display.data;
                let text: usize = data.blocks.iter().map(|block| block.text.len()).sum();
                // A diagram kept as its SVG, and what it was written as.
                let vectors: usize = data
                    .blocks
                    .iter()
                    .filter_map(|block| match &block.picture {
                        Some(skwir_core::inspection::Picture::Vector(vector)) => {
                            Some(vector.svg.len() + vector.written.len())
                        }
                        _ => None,
                    })
                    .sum();
                // An archive's members, a table's rows, a history's commits:
                // as many as the file holds.
                let rows: usize = data
                    .rows
                    .iter()
                    .map(|row| {
                        std::mem::size_of_val(row)
                            + row.cells.iter().map(String::len).sum::<usize>()
                    })
                    .sum();
                let picture = data.image.as_ref().map_or(0, |image| image.rgba.len());
                let pictures: usize = display
                    .images
                    .iter()
                    .flatten()
                    .map(|picture| pixels(&picture.image))
                    .sum();
                let mesh = display.model.as_ref().map_or(0, |model| {
                    usize::try_from(model.mesh.size_in_bytes()).unwrap_or(usize::MAX)
                });
                text + vectors + rows + picture + pictures + mesh
            }
            _ => 0,
        };
        content + self.inspection.pictures.bytes() + self.reader.scroll.bytes()
    }

    /// Let go of what was read of the files shown (ADR-101): the panel
    /// shows nothing. Moving to another file keeps the one left
    /// (`held_for`). The previews kept stay for a step back to them
    /// (`Kept`), but where the panel closes (`Shell::let_all_kept_go`).
    fn let_go_of_held(&mut self) {
        if self.held.take().is_some() {
            crate::held_before::let_go();
        }
    }

    /// The slot of the file shown, for another request about `entry`
    /// (a picture asked for later, a sharper poster): shared when it is
    /// that file.
    pub(crate) fn held_of(&self, entry: &EntryRef) -> HeldSlot {
        self.held
            .as_ref()
            .filter(|(shown, ..)| shown == entry)
            .map(|(.., slot)| slot.clone())
            .unwrap_or_default()
    }

    /// The file the panel is showing, when it is a file on disk. Links inside
    /// a document are relative to it.
    pub fn path(&self) -> Option<&Path> {
        self.key.as_ref().map(|key| key.path.as_path())
    }

    /// What work reading the file shown reads (`fs::reach::Reads`,
    /// ADR-077): what is read to show it (`Entry::content`, a link's
    /// target), told from memory by its device; the entry itself where
    /// nothing is; nothing where nothing is shown. A member written out of
    /// a container is read in the container's lane.
    pub fn reads(&self) -> skwir_core::fs::reach::Reads {
        self.key
            .as_ref()
            .map_or(skwir_core::fs::reach::Reads::Nothing, |key| {
                match &key.content {
                    Some(content) => skwir_core::fs::reach::Reads::content(content),
                    None => skwir_core::fs::reach::Reads::file(&key.path, key.id.file),
                }
            })
    }

    /// The file that plays when the panel plays: the track of a playlist it
    /// went into, otherwise the entry itself.
    pub fn playing_path(&self) -> Option<PathBuf> {
        match self.nested.last() {
            Some(member) => Some(member.path.clone()),
            None => self.path().map(Path::to_owned),
        }
    }

    /// The pane whose entry the panel is showing.
    pub fn pane(&self) -> Option<skwir_core::workspace::PaneId> {
        self.key.as_ref().map(|key| key.pane)
    }

    /// The entry the panel is showing.
    pub fn entry_id(&self) -> Option<EntryId> {
        self.key.as_ref().map(|key| key.id)
    }

    /// What the panel's own elements are known by
    /// (`elements::known_by`): the file shown, through a link, and the
    /// members opened from it. Another file's are other elements, never
    /// given the tooltips, presses and places of the one before; the same
    /// file read again, or renamed, keeps them.
    pub(crate) fn shown(&self) -> u64 {
        let file = self.drawn_key().map(|key| {
            let file = key
                .content
                .as_ref()
                .map_or(key.id.file, |content| content.id);
            (key.pane, file)
        });
        let members: Vec<&str> = self
            .nested
            .iter()
            .map(|member| member.name.as_str())
            .collect();
        crate::elements::key_of((file, members))
    }

    /// What is read to show the entry (`PreviewKey::content`): `None` for
    /// a link that leads nowhere and a special file, which are never read.
    pub(crate) fn shown_content(&self) -> Option<&EntryRef> {
        self.key.as_ref()?.content.as_ref()
    }

    /// What the preview draws, for the frame's record (`frames`): the
    /// file left's while it is held, as all that draws reads it.
    pub(crate) fn drawn(&self) -> crate::frames::Preview {
        let body = match &self.content {
            Some(PreviewContent::Inspection(_)) => "inspection",
            Some(PreviewContent::Image { .. }) => "image",
            Some(PreviewContent::Dir { .. }) => "dir",
            Some(PreviewContent::Generic) => "generic",
            Some(PreviewContent::Error(_)) => "error",
            Some(PreviewContent::TooLarge(_)) => "too_large",
            None if self.placeholder.is_some() => "placeholder",
            None if self.busy => "loading",
            None => "empty",
        };
        crate::frames::Preview {
            open: self.panel_open() || self.peek,
            file: self.drawn_key().and_then(|key| {
                key.path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            }),
            header: self.info.name.clone(),
            body,
            held: self.holds_left(),
        }
    }

    /// Whether the panel is on screen: while either of its switches is on,
    /// the preview's or Properties'. There is no third state: each key
    /// flips its own switch, and the panel is where they show.
    pub fn panel_open(&self) -> bool {
        self.preview_on || self.properties_on
    }

    /// Whether a preview is read and drawn: the panel's Preview switch on,
    /// or peek showing it. With Properties alone nothing is read for a
    /// preview but a folder's, whose preview is what it holds, which
    /// Properties says (`Shell::sync_preview`).
    pub fn previews(&self) -> bool {
        self.preview_on || self.peek
    }

    /// Whether the entry shown is a file whose bytes are read: not a
    /// folder, which is counted, but the file standing for it, nor what is
    /// never read (`shown_content`). Only such a file is viewed as hex.
    pub(crate) fn shows_bytes(&self) -> bool {
        (!self.info.is_dir || !self.nested.is_empty()) && self.shown_content().is_some()
    }

    /// Whether what is shown is a film's picture (`ShownAs::Film`): its
    /// poster, its frames, a still of it.
    pub(crate) fn shows_film(&self) -> bool {
        self.content.as_ref().and_then(ShownAs::of) == Some(ShownAs::Film)
    }

    /// What the folder shown holds, as counted when the file standing for
    /// it was found (`Nested::stands_for`): `None` while none does.
    pub(crate) fn stands_for(&self) -> Option<Holds> {
        self.nested.first()?.stands_for
    }

    /// The file standing for the folder shown (its README, its cover), if
    /// one does.
    pub(crate) fn stand_in(&self) -> Option<&Nested> {
        self.nested
            .first()
            .map(AsRef::as_ref)
            .filter(|member| member.stands_for.is_some())
    }

    /// What the preview's More and the commands of what it shows act on,
    /// and its pane: the file standing for the folder shown, as its bar,
    /// its × and its trail are that file's, else the entry.
    pub(crate) fn about(&self) -> Option<(EntryRef, PaneId)> {
        let key = self.key.as_ref()?;
        let entry = match self.stand_in() {
            Some(file) => file.entry.clone(),
            None => EntryRef {
                id: key.id.file,
                path: key.path.clone(),
                only_name: false,
            },
        };
        Some((entry, key.pane))
    }

    /// A request for the file shown `depth` members deep (0 is the entry),
    /// as a provider would be asked about it.
    pub(crate) fn request_at(&self, depth: usize) -> Option<PreviewRequest> {
        let (entry, mime) = match depth.checked_sub(1) {
            None => {
                let key = self.key.as_ref()?;
                (key.content.clone()?, self.info.mime.clone())
            }
            Some(index) => {
                let member = self.nested.get(index)?;
                (member.entry.clone(), member.mime.clone())
            }
        };
        let held = self.held_of(&entry);
        Some(PreviewRequest {
            entry,
            mime,
            page: 1,
            seconds: None,
            max_side: 0,
            text_size: None,
            fit: None,
            held,
        })
    }

    /// The view of the container kept above the member shown or asked for,
    /// if any.
    pub fn parked(&self) -> Option<&crate::members::Parked> {
        self.kept_container().filter(|parked| !parked.aside)
    }

    /// The view of the container kept for the member shown or asked for,
    /// shown above it or set aside (`Parked::aside`).
    fn kept_container(&self) -> Option<&crate::members::Parked> {
        match &self.container_asked {
            Some(asked) => Some(asked),
            None => self.containers.last()?.as_ref(),
        }
    }

    /// Whether a document's page is set aside for one of its pictures
    /// (ADR-167).
    pub(crate) fn set_aside(&self) -> bool {
        self.kept_container().is_some_and(|parked| parked.aside)
    }

    /// Whether the panel shows something inside the entry: a member gone
    /// into, one asked for whether or not it could be extracted (too large,
    /// refused: its failure is shown in its place), or a target its
    /// provider shows itself.
    pub fn inside(&self) -> bool {
        !self.nested.is_empty()
            || self.descend.is_some()
            || self.inspection.request.target.is_some()
    }

    /// What the container calls the member `depth` deep: the one asked for
    /// while it is on its way, else the one shown.
    pub(crate) fn member_target(&self, depth: usize) -> Option<&str> {
        match &self.descend {
            Some(target) if depth == self.nested.len() => Some(target),
            _ => self.nested.get(depth).map(|member| member.target.as_str()),
        }
    }

    /// Take that view: to ask for another member from it, to give the
    /// panel back to it, or to act on it in the panel's place
    /// (`Shell::with_parked`), which puts it back with `put_parked`.
    pub(crate) fn take_parked(&mut self) -> Option<crate::members::Parked> {
        self.container_asked
            .take()
            .or_else(|| self.containers.last_mut()?.take())
    }

    /// Put back a view `take_parked` took, where it was.
    fn put_parked(&mut self, parked: crate::members::Parked) {
        let count = self.containers.len();
        match self.containers.last_mut() {
            Some(slot @ None) if parked.depth + 1 == count => *slot = Some(parked),
            _ => self.container_asked = Some(parked),
        }
    }

    /// The size, in pixels, a book laid out by its engine is asked at: the
    /// percentage chosen for it of Reading's 100 %, else Reading's setting,
    /// as an inspection is sized (`inspector::State::font_size`, ADR-117).
    /// So a desktop's size changed carries a book sized in the preview
    /// with it, and Reading's setting moves only a book not sized.
    pub(crate) fn book_text_size(&self, sizes: &crate::sizes::Sizes) -> f32 {
        let part = crate::sizes::Part::Reading;
        let percent = self.text_percent.unwrap_or_else(|| sizes.step(part));
        sizes.hundred(part) * percent as f32 / 100.
    }

    /// Every row is a different height now (a font changed): the
    /// inspection shown and every container's view kept above a member,
    /// drawn again later as they stand, measured again.
    pub(crate) fn remeasure(&self) {
        self.inspection.remeasure();
        for parked in self
            .containers
            .iter()
            .flatten()
            .chain(&self.container_asked)
        {
            parked.state.remeasure();
        }
    }

    /// Whether a preview result is for the track the player stepped to.
    fn autoplay_matches(&self) -> bool {
        let (Some(wanted), Some(key)) = (&self.autoplay, &self.key) else {
            return false;
        };
        wanted.pane == key.pane
            && wanted.id == key.id
            && wanted.member.as_ref() == self.nested.last().map(|member| &member.target)
    }
}

impl Drop for PreviewState {
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.cancel();
        }
    }
}

/// Whose turn a picture's decode waits for. A photo decodes at full size
/// before it is scaled down (a JPEG at a reduced scale where one fits),
/// tens of megabytes at a time, and a decode that has started cannot be
/// stopped: holding an arrow key through a folder of photos otherwise ran
/// one on every worker at once. The preview's own decode one at a time,
/// and a request that waited for its turn gives it up if the panel moved
/// on meanwhile, so passed-over files are never decoded. A picture read
/// ahead (`Shell::read_ahead`) has a turn of its own: a guess the next
/// step proves wrong never keeps the step waiting for its decode. So has
/// what a zoom asks (`Turn::Zoomed`): the picture again at the zoom's side
/// (`Cover::Side`), the region of one zoomed past its bound
/// (`decode_region`), either a whole picture at up to its full size; a
/// step taken meanwhile decodes the next picture beside it, and what the
/// zoom asked, let go, is dropped as it ends. At most three pictures
/// decode at once. A request waiting for its turn gives it up as soon as it
/// is cancelled, never once the turn is free: a region asked at each half
/// view scrolled past would otherwise hold a scheduler worker each, blocked
/// until the decode before them ended.
#[derive(Clone, Copy)]
enum Turn {
    Shown,
    Ahead,
    Zoomed,
}

/// Whether a turn is taken, and who waits for it: each a child of its
/// request's cancel, cancelled as the turn is let go, so one wait ends on
/// either (`Turn::take`).
struct Turns {
    taken: bool,
    waiting: Vec<CancelToken>,
}

impl Turns {
    const fn free() -> parking_lot::Mutex<Turns> {
        parking_lot::const_mutex(Turns {
            taken: false,
            waiting: Vec::new(),
        })
    }
}

/// A turn taken (`Turn::take`): let go when dropped, a decode that panicked
/// included.
struct Taken(&'static parking_lot::Mutex<Turns>);

impl Drop for Taken {
    fn drop(&mut self) {
        let mut turns = self.0.lock();
        turns.taken = false;
        for waiting in turns.waiting.drain(..) {
            waiting.cancel();
        }
    }
}

impl Turn {
    /// Whether this turn is taken, and who waits for it.
    fn turns(self) -> &'static parking_lot::Mutex<Turns> {
        static SHOWN: parking_lot::Mutex<Turns> = Turns::free();
        static AHEAD: parking_lot::Mutex<Turns> = Turns::free();
        static ZOOMED: parking_lot::Mutex<Turns> = Turns::free();
        match self {
            Self::Shown => &SHOWN,
            Self::Ahead => &AHEAD,
            Self::Zoomed => &ZOOMED,
        }
    }

    /// Wait for this turn, or for `cancel`: `None` once cancelled, whether
    /// before the wait or during it.
    fn take(self, cancel: &CancelToken) -> Option<Taken> {
        let turn = self.turns();
        loop {
            let woken = {
                let mut turns = turn.lock();
                if cancel.is_cancelled() {
                    return None;
                }
                if !turns.taken {
                    turns.taken = true;
                    return Some(Taken(turn));
                }
                let woken = cancel.child();
                turns.waiting.push(woken.clone());
                woken
            };
            // Received once the turn is let go or the request cancelled.
            let _ = woken.subscribe().receiver().recv();
        }
    }
}

/// A film's or a track's picture (`PreviewProvider::media`), asked at the
/// side it is shown at, laid out by its own size, which `Sharpen` asks
/// more of.
pub(crate) fn media_picture(
    previews: &skwir_core::preview::Previews,
    request: &PreviewRequest,
    cancel: &CancelToken,
) -> anyhow::Result<PreviewContent> {
    let preview = previews.render(request, cancel)?.ok_or_else(|| {
        anyhow::Error::from(words!(
            preview_nothing_shows = "Nothing shows this file",
            note = "Why a film's or a track's picture is not shown: nothing installed draws one."
        ))
    })?;
    let image = crate::thumbs::to_render_image(&preview.image)
        .ok_or_else(|| anyhow::Error::from(invalid_preview_image()))?;
    let (width, height) = match preview.info {
        PreviewInfo::Video {
            size: Some(size), ..
        } => size,
        _ => (preview.image.width, preview.image.height),
    };
    Ok(PreviewContent::Image {
        image,
        width,
        height,
        detail: Some(preview.info),
        document: None,
        // Where it was recorded, which Properties shows beside what the
        // player says.
        facts: request
            .held()
            .map(|held| skwir_platform::mp4::details(&held))
            .unwrap_or_default(),
        pixels: Pixels::Own,
        ink: crate::backdrop::ink(&preview.image.rgba),
    })
}

/// Whether the file shown opens in the document reader, as pages: its
/// thumbnail, while it loads, stands where the reader will put its first.
pub(crate) fn opens_as_pages(shell: &Shell) -> bool {
    let mime = shell.preview.info.mime.as_deref().unwrap_or_default();
    let extension = shell
        .preview
        .key
        .as_ref()
        .map(|key| skwir_platform::inspection::extension(&key.path))
        .unwrap_or_default();
    mime == "application/pdf"
        || mime.contains("comicbook")
        || matches!(extension.as_str(), "pdf" | "cbz" | "cbr" | "cb7" | "cbt")
}

/// An image's own size, from its header, turned as it is shown; a
/// drawing's, from its document.
fn image_size(held: &Arc<Held>, mime: &str, cancel: &CancelToken) -> Option<(u32, u32)> {
    use skwir_platform::inspection;
    if skwir_platform::thumb_providers::is_drawing(mime) {
        let bytes = inspection::read_drawing(held, Bounds::QUICK, cancel).ok()?;
        return inspection::drawing_size(&bytes).ok();
    }
    let _asking = skwir_platform::heif::asking(cancel, skwir_platform::heif::Asker::Shown);
    // A raw file's from its JPEG's header: the JPEG is read whole once, by
    // the decode that follows (ADR-148).
    skwir_platform::picture::typed_size(held, Some(mime)).ok()
}

/// An image decoded at the side `cover` asks (`IMAGE_MAX_SIDE` where it
/// is not known), at most its own and within `limits::PICTURE_HELD`, with
/// its own size, what 100% is, as its width and height, if its pixels are
/// within `bounds` (ADR-146). What the picture carries smaller than
/// itself (`picture::carried`: a progressive JPEG's eighth, a JPEG XL's,
/// a HEIF's thumbnail) is the picture where it covers that side, and
/// goes to `first` where it is smaller, to stand for it meanwhile.
fn decode_image(
    held: &Arc<Held>,
    mime: Option<&str>,
    cover: Option<Cover>,
    bounds: Bounds,
    turn: Turn,
    first: Option<&dyn Fn(PreviewContent)>,
    cancel: &CancelToken,
) -> anyhow::Result<PreviewContent> {
    // A HEIF's runs cancelled with the request, the one shown in a turn of
    // its own (ADR-148 amended).
    let _asking = skwir_platform::heif::asking(
        cancel,
        if matches!(turn, Turn::Ahead) {
            skwir_platform::heif::Asker::Background
        } else {
            skwir_platform::heif::Asker::Shown
        },
    );
    // A raw file as the JPEG it carries (ADR-148), read once for the
    // readers below.
    let typed = skwir_platform::picture::Typed::new(held, mime)?;
    let reader = || typed.reader();
    let (w, h) = skwir_platform::picture::size(reader()?)?;
    if u64::from(w) * u64::from(h) > bounds.picture_pixels() {
        return Err(bounds.refuse(words!(
            preview_too_many_pixels = "Too large to preview ({ $width }\u{a0}×\u{a0}{ $height } pixels, more than { $megapixels ->
                [one] { $megapixels } megapixel
               *[other] { $megapixels } megapixels
            })",
            width = w,
            height = h,
            megapixels = bounds.picture_pixels() / (1024 * 1024),
            note = "Why a picture is not previewed: it has more pixels than a preview draws. width, height: its size in pixels (8193 × 8193); megapixels: the most a preview draws."
        )));
    }
    // The side it covers, no more than what may be held of it: a tall
    // picture as many pixels as a square one.
    let side = cover_or_default(cover).side((w, h)).clamp(
        1,
        skwir_platform::picture::side_within(
            w,
            h,
            skwir_platform::inspection::limits::PICTURE_HELD,
        ),
    );
    let Some(_turn) = turn.take(cancel) else {
        anyhow::bail!("cancelled");
    };
    let started = std::time::Instant::now();
    let least = cover.map_or(side, |cover| cover.least(side));
    let covers = |longer: u32| longer >= least.min(side);
    // The picture shown, as `how` made it.
    let shown = |img: image::DynamicImage, how: &str| -> anyhow::Result<PreviewContent> {
        let kept = (img.width(), img.height());
        let (image, ink) = crate::thumbs::picture_image(img).ok_or_else(invalid_image)?;
        tracing::debug!(
            own = ?(w, h),
            ?kept,
            ms = started.elapsed().as_secs_f64() * 1000.,
            "picture {how}"
        );
        Ok(PreviewContent::Image {
            image,
            width: w,
            height: h,
            detail: None,
            document: None,
            facts: skwir_platform::exif::details(held),
            pixels: Pixels::Own,
            ink,
        })
    };
    // What the picture carries smaller than itself, decoded in a few
    // milliseconds where its whole takes hundreds or more (ADR-146, 6;
    // ADR-148 amended): the picture where it covers the side asked (a
    // HEIF's thumbnail of 320 in a preview as wide), else what stands for
    // it while the rest is decoded.
    if let Ok(Some(carried)) = skwir_platform::picture::carried(
        reader()?,
        |longer| covers(longer) || (first.is_some() && longer < side),
        skwir_platform::picture::Threads::Components,
    ) {
        if cancel.is_cancelled() {
            anyhow::bail!("cancelled");
        }
        if covers(carried.width().max(carried.height())) {
            return shown(skwir_platform::picture::shrink(carried, side), "carried");
        }
        if let Some(first) = first
            && let Some((image, ink)) = crate::thumbs::picture_image(carried)
        {
            tracing::debug!(
                ms = started.elapsed().as_secs_f64() * 1000.,
                "picture's stand-in first"
            );
            first(PreviewContent::Image {
                image,
                width: w,
                height: h,
                detail: None,
                document: None,
                facts: Vec::new(),
                pixels: Pixels::Own,
                ink,
            });
        }
    }
    // A JPEG at least twice the side is decoded at a reduced scale: a
    // 24-megapixel photo has a quarter of its pixels computed and held.
    // With a thread a component: the picture waited for, in its turn.
    let img = skwir_platform::picture::decode_fitted_within(
        reader()?,
        least,
        side,
        skwir_platform::picture::Threads::Components,
    )?;
    if cancel.is_cancelled() {
        anyhow::bail!("cancelled");
    }
    shown(img, "decoded")
}

/// The `region` of a picture of `own` pixels (as shown) at the scale where
/// its longer side is `side`, as GPUI draws it (ADR-146, 5). In a turn of
/// a zoom's (`Turn::Zoomed`): the whole may be decoded at its full size,
/// and the next step's picture does not wait for it.
fn decode_region(
    held: &Arc<Held>,
    mime: Option<&str>,
    own: (u32, u32),
    region: [u32; 4],
    side: u32,
    cancel: &CancelToken,
) -> anyhow::Result<Arc<RenderImage>> {
    let Some(_turn) = Turn::Zoomed.take(cancel) else {
        anyhow::bail!("cancelled");
    };
    let _asking = skwir_platform::heif::asking(cancel, skwir_platform::heif::Asker::Shown);
    let started = std::time::Instant::now();
    let img = skwir_platform::picture::decode_region(
        skwir_platform::picture::open_typed(held, mime)?,
        own,
        region,
        side,
        skwir_platform::picture::Threads::Components,
    )?;
    if cancel.is_cancelled() {
        anyhow::bail!("cancelled");
    }
    let kept = (img.width(), img.height());
    let (image, _) = crate::thumbs::picture_image(img).ok_or_else(invalid_image)?;
    tracing::debug!(
        ?region,
        side,
        ?kept,
        ms = started.elapsed().as_secs_f64() * 1000.,
        "picture region decoded"
    );
    Ok(image)
}

/// A drawing (SVG) rasterized at the side `cover` asks (ADR-146): fitted
/// in its room, never past its own size; at the side a zoom or a larger
/// room asked for; or, where the room is not known, at its own size. Its
/// own size is what 100% is. Its file is read within `bounds`.
fn decode_drawing(
    held: &Arc<Held>,
    cover: Option<Cover>,
    bounds: Bounds,
    cancel: &CancelToken,
) -> anyhow::Result<PreviewContent> {
    use skwir_platform::inspection;
    let bytes = inspection::read_drawing(held, bounds, cancel)?;
    let decoded = inspection::drawing_at(&bytes, |own| cover.map(|cover| cover.side(own)))?;
    if cancel.is_cancelled() {
        anyhow::bail!("cancelled");
    }
    let ink = crate::backdrop::ink(&decoded.rgba);
    let image = crate::thumbs::owned_render_image(decoded.width, decoded.height, decoded.rgba)
        .ok_or_else(invalid_image)?;
    Ok(PreviewContent::Image {
        image,
        width: decoded.own.0,
        height: decoded.own.1,
        detail: None,
        document: None,
        facts: Vec::new(),
        pixels: Pixels::Any,
        ink,
    })
}

/// The types whose files open on their source: Source turned on for one
/// file stays on for every other of its type, until it is turned off.
/// Part of the window's shape (`session.rs`), as Properties' folds are.
/// Types are kept by the database's name (`mime::unalias`), lowercase, so
/// a type's other names share its choice.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct SourceTypes(std::collections::BTreeSet<String>);

impl SourceTypes {
    /// What `mime` is kept as. No I/O once the database is loaded.
    pub fn key(mime: &str) -> String {
        skwir_platform::mime::unalias(&skwir_platform::mime::Mime(mime.to_owned()))
            .0
            .to_ascii_lowercase()
    }

    /// Whether files of the type kept as `key` open on their source.
    pub fn shown(&self, key: &str) -> bool {
        self.0.contains(key)
    }

    pub fn set(&mut self, key: &str, source: bool) {
        if source {
            self.0.insert(key.to_owned());
        } else {
            self.0.remove(key);
        }
    }
}

/// The types whose models are turned in 3D, or shown by their picture, as
/// the user last chose for a file of the type (ADR-067): a mesh is turned
/// unless chosen otherwise, a model that stores a picture shows it. Part
/// of the window's shape (`session.rs`), as `SourceTypes`, and kept by the
/// same names.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct TurnedTypes(std::collections::BTreeMap<String, bool>);

impl TurnedTypes {
    /// The choice made for the type kept as `key` (`SourceTypes::key`).
    pub fn choice(&self, key: &str) -> Option<bool> {
        self.0.get(key).copied()
    }

    pub fn set(&mut self, key: &str, turned: bool) {
        self.0.insert(key.to_owned(), turned);
    }
}

/// The inspection the panel shows of the file `request` names, if one
/// does: as `view` asks, and the file's own text (`inspection::source`)
/// where a provider leaves its source to that shared code view. A source
/// the file's type asked for (`remembered`, `SourceTypes`) is that text
/// only where the file is text, as for any file shown as text: otherwise
/// `view.source` is cleared and nothing is answered, for the file to be
/// asked again as it shows without its source. A provider that fails on a
/// file that is text leaves its source instead (`source_instead`). `own`
/// asks about the file's own, which its source is read from, though a
/// plugin from outside converted what `request` names.
pub fn inspect_shown(
    previews: &skwir_core::preview::Previews,
    request: &PreviewRequest,
    view: &mut skwir_core::inspection::InspectRequest,
    own: &PreviewRequest,
    remembered: bool,
    cancel: &CancelToken,
) -> anyhow::Result<Option<skwir_core::inspection::Inspection>> {
    let found = match previews.inspect(request, view, cancel) {
        Ok(found) => found,
        Err(error) => return source_instead(view, own, error, cancel).map(Some),
    };
    if found.is_some() || !view.source {
        return Ok(found);
    }
    if remembered && !is_text(own) {
        view.source = false;
        return Ok(None);
    }
    skwir_platform::inspection::source(&own.held()?, own.mime.as_deref(), cancel).map(Some)
}

/// Whether the file `request` asks about is text, by its first bytes,
/// whatever its name declared.
fn is_text(request: &PreviewRequest) -> bool {
    request
        .held()
        .is_ok_and(|held| skwir_platform::inspection::is_text(held.head()))
}

/// An inspection as the panel shows it, of the file `own` asks about,
/// answering `request` and `view`, its Source kept by `typed`.
fn inspected(
    data: skwir_core::inspection::Inspection,
    code: &crate::code_preview::CodeTheme,
    request: &PreviewRequest,
    view: &skwir_core::inspection::InspectRequest,
    typed: Option<String>,
    own: &PreviewRequest,
) -> PreviewContent {
    let mut display = crate::inspector::Display::new(data, code);
    // Its pictures for later are asked for as it was.
    display.origin = Some(Box::new((request.clone(), view.clone())));
    display.typed = typed;
    // Bytes are shown whole: as many rows as the file holds (`bytes_view`).
    if display.data.kind == skwir_core::inspection::InspectionKind::Hex {
        display.bytes = own.held().ok().map(|held| held.len());
    }
    PreviewContent::Inspection(display)
}

/// What a file whose presentation failed (`error`: a provider's, a
/// conversion's, a picture's, a reader's) shows instead: its own text, read
/// as its source is (`inspection::source`, as long as the file), when it
/// is text, with why it is not presented as the notice; the failure
/// otherwise. Not when another way of looking at it was chosen (bytes), nor
/// for a member the provider shows itself (`view.target`), which `path` is
/// not. There is nothing to switch back to: it offers no Source, but Full
/// preview when only the file's size kept it from being presented
/// (`inspection::TooLarge`).
pub fn source_instead(
    view: &skwir_core::inspection::InspectRequest,
    own: &PreviewRequest,
    error: anyhow::Error,
    cancel: &CancelToken,
) -> anyhow::Result<skwir_core::inspection::Inspection> {
    if view.provider.is_some() || view.target.is_some() || cancel.is_cancelled() || !is_text(own) {
        return Err(error);
    }
    let Ok(mut data) = own
        .held()
        .map_err(anyhow::Error::from)
        .and_then(|held| skwir_platform::inspection::source(&held, own.mime.as_deref(), cancel))
    else {
        return Err(error);
    };
    let whole = TooLarge::is(&error);
    data.notices.insert(
        0,
        words!(
            preview_shown_as_written = "Shown as written: { $error }",
            error = error,
            note = "Over a file shown as its own text where it could not be presented (an SVG not drawn). error: why."
        ),
    );
    data.source_available = false;
    data.whole_available = whole;
    Ok(data)
}

/// Where the file `metadata` is of is to be opened in the location `at`,
/// noted in `placed_in`: where its words were found (ADR-178), or its
/// pages' tags (ADR-186), where it was shown in another location before, or
/// in none (another search is another place). In the same one, `None`: it
/// stays where the reader left it, though the file was written since.
fn match_to_open(
    placed_in: &mut Option<skwir_core::location::Location>,
    at: Option<&skwir_core::location::Location>,
    metadata: &skwir_core::entry::Metadata,
) -> Option<skwir_core::fields::Matched> {
    if placed_in.as_ref() == at {
        return None;
    }
    *placed_in = at.cloned();
    skwir_core::fields::Matched::of(metadata)
}

/// What the panel shows of a preview that failed: why, and Full preview
/// when only the file's size kept it from being shown.
fn failure_content(error: anyhow::Error) -> PreviewContent {
    if TooLarge::is(&error) {
        PreviewContent::TooLarge(Words::of_error(error))
    } else {
        PreviewContent::Error(Words::of_error(error))
    }
}

/// What Properties is called: its button in peek, the panel without the
/// preview.
fn properties_name() -> Words {
    words!(
        preview_properties = "Properties",
        note = "What the facts of a file are called: the button of peek that shows them, the panel showing them alone."
    )
}

/// The row of Properties' Volume naming the drive.
fn volume_label() -> Words {
    words!(
        preview_volume_name = "Volume",
        note = "A row's label in Properties' Volume: the drive's name, as the sidebar names it."
    )
}

/// A preview's picture that cannot be drawn.
fn invalid_preview_image() -> Words {
    words!(
        preview_invalid_image = "Invalid preview image",
        note = "Why a preview shows nothing: the picture made of the file cannot be drawn."
    )
}

/// A picture decoded that cannot be drawn.
fn invalid_image() -> anyhow::Error {
    words!(
        preview_invalid_picture = "invalid image",
        note = "Why a picture is not shown: what was decoded of it cannot be drawn."
    )
    .into()
}

/// Whether a picture of type `mime` at `path` is written as text (an SVG
/// drawing), so that its source is another way of looking at it: its type
/// descends from text (`mime::Kind::Text`), and so do its bytes. Only such
/// a type's file is read.
fn picture_written(mime: &str, own: &PreviewRequest) -> bool {
    use skwir_platform::mime::{Kind, Mime, is_kind};
    is_kind(&Mime(mime.to_owned()), Kind::Text) && is_text(own)
}

/// Where this process keeps the members it extracted: in the one deletable
/// cache, or the session's runtime folder for a confidential volume's
/// (ADR-172, 5), under its own pid, so that what a killed process left
/// behind can be told from what a running one still shows.
pub(crate) fn members(app: &skwir_core::App) -> Scratch {
    app.cache.keeper().scratch(MEMBERS)
}

const MEMBERS: &str = "preview-members";

/// Remove what processes that no longer run left in their own directories,
/// in the cache and the session's runtime folder: extracted members, and the covers of what they played.
/// Filesystem work: call it from a worker.
pub fn sweep_members(cache: &Path) {
    for name in [MEMBERS, crate::player::COVERS] {
        for directory in skwir_core::sealed::left_behind(cache, name) {
            sweep(&directory);
        }
    }
}

fn sweep(directory: &Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let gone = entry
            .file_name()
            .to_str()
            .and_then(|pid| pid.parse::<u32>().ok())
            .is_none_or(|pid| skwir_platform::process::runs(pid) == Some(false));
        if gone {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Have the container write `target` out as a file of its own, in a private
/// directory that lives as long as the panel shows it.
fn extract_member(
    previews: &skwir_core::preview::Previews,
    request: &PreviewRequest,
    view: &skwir_core::inspection::InspectRequest,
    target: &str,
    members: &Scratch,
    cancel: &CancelToken,
) -> anyhow::Result<Option<Arc<Nested>>> {
    // A decrypted file's goes in memory, whatever holds the container
    // (ADR-172, 5).
    let within = if previews.members_private(request, view, cancel)? {
        members.private_of(&request.entry.path)?
    } else {
        members.of(&request.entry.path)?
    };
    let directory = tempfile::Builder::new()
        .prefix("member-")
        .tempdir_in(within)?;
    let Some(member) = previews.extract(request, view, target, directory.path(), cancel)? else {
        return Ok(None);
    };
    if !(member.own_file || member.path.starts_with(directory.path())) {
        anyhow::bail!(words!(
            preview_member_outside = "A member was written outside its directory",
            note = "Why a file inside an archive is not shown: what unpacked it wrote it elsewhere than asked."
        ));
    }
    let entry = EntryRef::from_path(&member.path).ok_or_else(|| {
        anyhow::Error::from(words!(
            preview_member_missing = "The extracted member is missing",
            note = "Why a file inside an archive is not shown: it was unpacked, then is gone."
        ))
    })?;
    Ok(Some(Arc::new(Nested {
        target: target.to_owned(),
        // Resolved once, here on the worker: by name, and by the bytes
        // where the name is not enough.
        mime: skwir_platform::mime::identify(std::ffi::OsStr::new(&member.name), &member.path)
            .map(|mime| mime.to_string()),
        name: member.name,
        entry,
        path: member.path,
        // Nothing was written for a file of its own: the empty directory goes
        // now, here on the worker.
        directory: (!member.own_file).then_some(directory),
        stands_for: None,
        followed: std::sync::Mutex::new(None),
    })))
}

fn compute(
    request: &PreviewRequest,
    path: &Path,
    is_dir: bool,
    mime: Option<&str>,
    code: &crate::code_preview::CodeTheme,
    cover: &dyn Fn() -> Option<Cover>,
    first: Option<&dyn Fn(PreviewContent)>,
    bounds: Bounds,
    cancel: &CancelToken,
) -> PreviewContent {
    if is_dir {
        return match read_folder(path, None, cancel) {
            Ok(Folder { holds, .. }) => PreviewContent::Dir {
                items: holds.items,
                folders: holds.folders,
            },
            Err(e) => PreviewContent::Error(Words::of_error(e.into())),
        };
    }
    let held = match request.held() {
        Ok(held) => held,
        Err(e) => return PreviewContent::Error(Words::of_error(e.into())),
    };
    match drawn_here(mime, held.head()) {
        Drawn::Drawing => {
            decode_drawing(&held, cover(), bounds, cancel).unwrap_or_else(failure_content)
        }
        Drawn::Picture => {
            let cover = cover();
            // Asked again at a zoom's side: not in the turn a step waits for.
            let turn = if matches!(cover, Some(Cover::Side(_))) {
                Turn::Zoomed
            } else {
                Turn::Shown
            };
            decode_image(&held, mime, cover, bounds, turn, first, cancel)
                .unwrap_or_else(failure_content)
        }
        // Every text file is read the way structured code is: a gutter,
        // selection, find and copy. There is no second, poorer text view.
        Drawn::Text => match skwir_platform::inspection::plain(&held, mime, cancel) {
            Ok(data) => PreviewContent::Inspection(crate::inspector::Display::new(data, code)),
            Err(error) => failure_content(error),
        },
        Drawn::Nothing => PreviewContent::Generic,
    }
}

/// What a provider's picture of `request`'s file is shown as.
fn provided(preview: skwir_core::preview::Preview, request: &PreviewRequest) -> PreviewContent {
    let Some(image) = crate::thumbs::to_render_image(&preview.image) else {
        return PreviewContent::Error(invalid_preview_image());
    };
    match preview.info {
        // Drawn by another program: its own size, not the one drawn, is
        // what 100% and Properties say.
        PreviewInfo::Picture { width, height } => PreviewContent::Image {
            image,
            width,
            height,
            detail: None,
            document: None,
            facts: request
                .held()
                .map(|held| skwir_platform::exif::details(&held))
                .unwrap_or_default(),
            pixels: Pixels::Drawn,
            ink: crate::backdrop::ink(&preview.image.rgba),
        },
        info => PreviewContent::Image {
            image,
            width: preview.image.width,
            height: preview.image.height,
            detail: Some(info),
            document: None,
            facts: Vec::new(),
            pixels: Pixels::Own,
            ink: crate::backdrop::ink(&preview.image.rgba),
        },
    }
}

/// Whether the panel decodes `request`'s file itself as a picture
/// (`drawn_here`): what it may fail to, a provider then asked to draw it
/// instead.
fn own_picture(request: &PreviewRequest) -> bool {
    request
        .held()
        .is_ok_and(|held| drawn_here(request.mime.as_deref(), held.head()) == Drawn::Picture)
}

/// What the panel draws itself of a file no provider showed (`compute`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drawn {
    /// A drawing, read and drawn by Skwir (`thumb_providers::is_drawing`).
    Drawing,
    /// A picture, decoded if Skwir reads its bytes.
    Picture,
    /// A text, by its bytes.
    Text,
    /// Nothing of its own: its card (a film or a PDF no provider took).
    Nothing,
}

/// What the panel draws of a file of type `mime` whose first bytes are
/// `head`, no provider having shown it: the one decision `compute` and
/// `shown_as_itself` share. Whatever the name declared, the bytes decide
/// what is text, by the same rule that names an unknown file's bytes
/// (`mime::by_content`): a `.txt` holding NULs is not text, and a PEM key
/// named like a Keynote file is, as is one written in a legacy code page
/// or UTF-16, which `inspection::plain` decodes.
fn drawn_here(mime: Option<&str>, head: &[u8]) -> Drawn {
    let top = mime.and_then(|m| m.split('/').next()).unwrap_or("");
    if mime.is_some_and(skwir_platform::thumb_providers::is_drawing) {
        Drawn::Drawing
    } else if top == "image" {
        Drawn::Picture
    } else if top == "video" || mime == Some("application/pdf") {
        Drawn::Nothing
    } else if skwir_platform::inspection::is_text(head) {
        Drawn::Text
    } else {
        Drawn::Nothing
    }
}

/// Whether the panel shows `request`'s file as what it is, as its preview
/// would: a provider takes it by its type (`Previews::shows`), or the panel
/// draws it (`drawn_here`): a drawing, a text, a picture of a type Skwir
/// decodes (one of another type may decode, but is not counted on). View
/// as hex, a film or a document no provider takes, a file that cannot be
/// read are not. What is read (the file's first bytes, each provider's
/// answer) is kept in the request for the preview that follows. On a
/// worker.
fn shown_as_itself(previews: &skwir_core::preview::Previews, request: &PreviewRequest) -> bool {
    if previews.shows(request) {
        return true;
    }
    let Ok(held) = request.held() else {
        return false;
    };
    let mime = request.mime.as_deref();
    match drawn_here(mime, held.head()) {
        Drawn::Drawing | Drawn::Text => true,
        // A raw file without a JPEG is no picture Skwir decodes (ADR-148).
        Drawn::Picture => mime
            .is_some_and(|mime| skwir_platform::thumb_providers::decodes_file(mime, held.head())),
        Drawn::Nothing => false,
    }
}

impl Shell {
    /// Whether the preview shows a structured preview (`inspector.rs`);
    /// a document is the reader's (`reader.rs`).
    fn preview_inspects(&self) -> bool {
        matches!(&self.preview.content, Some(PreviewContent::Inspection(_)))
    }

    /// `ui.preview_find`: find in what the preview shows, a document or
    /// a structured preview, each its way: one command, one key.
    pub fn preview_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview_inspects() {
            self.inspect_command(&serde_json::json!({"action":"search"}), window, cx);
        } else {
            self.reader_find(window, cx);
        }
    }

    /// `ui.preview_match { delta }`: the next match of what the find
    /// looks for, or the previous.
    pub fn preview_match(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview_inspects() {
            let action = if delta < 0 {
                "find_previous"
            } else {
                "find_next"
            };
            self.inspect_command(&serde_json::json!({ "action": action }), window, cx);
        } else {
            self.reader_match(delta, cx);
        }
    }

    /// `ui.preview_find_close`: close the find field.
    pub fn preview_find_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview_inspects() {
            self.inspect_command(&serde_json::json!({"action":"find_close"}), window, cx);
        } else {
            self.reader_find_close(window, cx);
        }
    }

    /// `ui.preview_copy`: the text selected, else what the preview has
    /// selected (a structured preview's block), else all it shows (the
    /// page, the section).
    pub fn preview_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview_inspects() {
            self.inspect_command(&serde_json::json!({"action":"copy"}), window, cx);
        } else {
            self.reader_copy(cx);
        }
    }

    /// A document's diagram copied as a picture, a PNG at twice its size
    /// on the ground it is shown on (ADR-167): made on a worker.
    pub(crate) fn copy_diagram(
        &mut self,
        vector: skwir_core::inspection::Vector,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.off_thread(
            skwir_core::fs::reach::Reads::Nothing,
            "diagram-copy",
            move || skwir_platform::diagram::as_png(&vector, 2.),
            |this, png, _, cx| match png {
                Ok(png) => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_image(&gpui::Image::from_bytes(
                        gpui::ImageFormat::Png,
                        png,
                    )));
                    this.set_status(
                        words!(
                            preview_copied_diagram = "Copied the diagram as a picture",
                            note = "Said as a document's diagram was copied to the clipboard as a picture."
                        ),
                        false,
                        cx,
                    );
                }
                Err(error) => this.set_status(skwir_core::words::Words::of_error(error), true, cx),
            },
            window,
            cx,
        );
    }

    /// A document's diagram saved beside it, as a PNG or an SVG named after
    /// its place among the page's diagrams (ADR-167): written into the
    /// cache on a worker, then copied into the document's folder by a plan,
    /// undone as any copy is.
    pub(crate) fn save_diagram(
        &mut self,
        vector: skwir_core::inspection::Vector,
        number: usize,
        svg: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(folder) = self
            .preview
            .about()
            .and_then(|(entry, _)| entry.path.parent().map(Path::to_path_buf))
        else {
            return;
        };
        let name = format!(
            "{}.{}",
            words!(
                preview_diagram_name = "Diagram { $number }",
                number = number,
                note = "The name a document's Mermaid diagram is saved under beside the document, before its extension. number: its place among the page's diagrams, from 1."
            )
            .say_plain(),
            if svg { "svg" } else { "png" }
        );
        let cache = self.app.cache.namespace("diagrams");
        let kept = cache.folder(&format!("{:016x}", vector.id));
        self.off_thread(
            skwir_core::fs::reach::Reads::path(&folder),
            "diagram-save",
            move || -> anyhow::Result<skwir_core::op::Plan> {
                let bytes = if svg {
                    skwir_platform::diagram::as_svg(&vector)?
                } else {
                    skwir_platform::diagram::as_png(&vector, 2.)?
                };
                std::fs::create_dir_all(&kept)?;
                let written = kept.join(&name);
                std::fs::write(&written, &bytes)?;
                // What was copied from is kept only as long as the cache
                // has room: Undo needs none of it, Redo after a trim fails.
                cache.trim_soon(bytes.len() as u64, DIAGRAMS_KEPT);
                let name = std::ffi::OsString::from(name);
                let free = if folder.join(&name).symlink_metadata().is_ok() {
                    skwir_core::op::clash::copy_name(&name, false, |name| {
                        folder.join(name).symlink_metadata().is_ok()
                    })
                } else {
                    name
                };
                let entry = skwir_core::op::EntryRef::from_path(&written)
                    .ok_or_else(|| anyhow::anyhow!("{} cannot be read", written.display()))?;
                let copy = skwir_core::op::Copy {
                    entry,
                    dest_dir: folder,
                    new_name: Some(free),
                    preserve_attributes: false,
                };
                Ok(skwir_core::op::Plan::with_steps(
                    words!(
                        preview_save_diagram = "Save the diagram",
                        note = "The title of the step saving a document's diagram as a picture beside it (Undo's, the activity's)."
                    ),
                    vec![Box::new(copy)],
                ))
            },
            |this, plan, window, cx| match plan {
                Ok(plan) => this.apply_user_plan(plan, window, cx),
                Err(error) => this.set_status(skwir_core::words::Words::of_error(error), true, cx),
            },
            window,
            cx,
        );
    }

    /// `ui.preview_select_all`: select all the text shown.
    pub fn preview_select_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview_inspects() {
            self.inspect_command(&serde_json::json!({"action":"select_all"}), window, cx);
        } else {
            self.reader_select_all(cx);
        }
    }

    /// `ui.preview_goto`: type the page to show, or a book's chapter.
    pub fn preview_goto(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview_inspects() {
            self.inspect_command(&serde_json::json!({"action":"section_edit"}), window, cx);
        } else {
            self.reader_page_edit(window, cx);
        }
    }

    /// `ui.preview_contents`: show or hide the contents, a document's or a
    /// structured preview's headings.
    pub fn preview_contents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview_inspects() {
            self.inspect_command(&serde_json::json!({"action":"outline"}), window, cx);
        } else {
            self.reader_outline(window, cx);
        }
    }

    pub fn preview_menu(
        &mut self,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Escape on More's rows closes its submenu first, as a context
        // menu's; a press outside closes both.
        let closing = args.get("close").and_then(serde_json::Value::as_bool) == Some(true);
        let pointer = args.get("pointer").and_then(serde_json::Value::as_bool) == Some(true);
        if closing
            && !pointer
            && let Some(popup) = self
                .preview
                .menu
                .as_mut()
                .filter(|popup| popup.sub.open.is_some())
        {
            popup.sub.hide();
            cx.notify();
            return;
        }
        let kind = match args.get("kind").and_then(serde_json::Value::as_str) {
            Some("zoom") => "zoom",
            Some("text") => "text",
            Some("unit") => "unit",
            Some(crate::map_preview::BACKGROUND_POPUP) => crate::map_preview::BACKGROUND_POPUP,
            Some(crate::media::CONTINUE_POPUP) => crate::media::CONTINUE_POPUP,
            Some(crate::media::VOLUME_POPUP) => crate::media::VOLUME_POPUP,
            Some(crate::fullscreen::SLIDESHOW_POPUP) => crate::fullscreen::SLIDESHOW_POPUP,
            _ => "preview",
        };
        if self.toggle_popup(&format!("preview {kind}"), args, window, cx) {
            // Whose bar it is: the side that has the keyboard, which the
            // press on its button gave it.
            self.preview.menu_parked = self.container_has_keyboard(window, cx);
            let mut popup = crate::toolbar::Popup::new(kind, window, cx);
            if kind == "preview" {
                // Its rows about the entry, asked as it opens (again once a
                // source learned more), and the focus of each of their
                // submenus' rows.
                let (items, refill) = self.preview_entry_items();
                self.preview.menu_entry = items;
                self.preview.menu_refill = refill;
                more_rows(&mut popup, &self.preview.menu_entry, window, cx);
            }
            self.preview.menu = Some(popup);
            if kind == crate::media::VOLUME_POPUP {
                self.focus_volume(window, cx);
            }
        }
        cx.notify();
    }

    /// The keys walking a popup while its submenu is open (More's, the
    /// View menu's): in the submenu, along its rows (Tab as the arrows); on
    /// the popup's own rows, the submenu closes and the keys go on
    /// (false), as a context menu's do.
    pub(crate) fn popup_sub_walk(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(popup) = self
            .submenu_popup()
            .filter(|popup| popup.sub.open.is_some())
        else {
            return false;
        };
        if popup.sub.focused(window).is_some() {
            let args = match name {
                "toolbar_next" => serde_json::json!({ "step": 1 }),
                "toolbar_prev" => serde_json::json!({ "step": -1 }),
                "toolbar_first" => serde_json::json!({ "end": false }),
                _ => serde_json::json!({ "end": true }),
            };
            self.toolbar_submenu(&args, window, cx);
            return true;
        }
        popup.sub.hide();
        cx.notify();
        false
    }

    /// The items of More's submenu `name`, in their order.
    pub(crate) fn preview_sub_items(&self, name: &str) -> Vec<&skwir_core::registry::MenuItem> {
        let mut items: Vec<_> = self
            .preview
            .menu_entry
            .iter()
            .filter(|item| item.submenu_id() == Some(name))
            .collect();
        items.sort_by_key(|item| item.order);
        items
    }

    /// `ui.toolbar_submenu`: the open popup's submenu beside its row
    /// (More's, the View menu's). `open` shows one, the keyboard on its
    /// first row (Right, Enter or Space on its row, or a press); `back`
    /// closes it, the keyboard back on its row (Left, Escape); `step` walks
    /// its rows, `end` reaches its last (`true`) or first; `value` chooses
    /// on a setting's row (`submenu_value`). A submenu's rows are walked
    /// here, not by gpui's tab order, which does not reach a panel drawn
    /// beside the popup.
    pub fn toolbar_submenu(
        &mut self,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(step) = args.get("value").and_then(serde_json::Value::as_i64) {
            self.submenu_value(step, window, cx);
            return;
        }
        let here = args.get("here").and_then(serde_json::Value::as_bool) == Some(true);
        let open = match args.get("open").and_then(serde_json::Value::as_str) {
            Some(name) => Some(name.to_owned()),
            // The submenu whose row has the keyboard (Right on it).
            None if here => self.submenu_popup().and_then(|popup| {
                popup
                    .sub
                    .parents
                    .iter()
                    .find(|(_, focus)| focus.is_focused(window))
                    .map(|(name, _)| name.to_string())
            }),
            None => None,
        };
        let rows = open.as_deref().map_or_else(Vec::new, |name| {
            crate::toolbar::row_keys(&self.submenu_rows(name))
        });
        let Some(popup) = self.submenu_popup() else {
            return;
        };
        let sub = &mut popup.sub;
        if let Some(name) = open {
            sub.show(name.into(), rows, cx);
            if let Some((_, first)) = sub.rows.first() {
                window.focus(first, cx);
            }
        } else if here {
            // Right on a row that opens nothing: nothing.
        } else if args.get("back").and_then(serde_json::Value::as_bool) == Some(true) {
            let parent = sub
                .open
                .as_deref()
                .and_then(|name| sub.parent(name))
                .cloned();
            sub.hide();
            if let Some(parent) = parent {
                window.focus(&parent, cx);
            }
        } else {
            let at = sub.focused(window);
            let last = sub.rows.len().saturating_sub(1);
            let to = match (
                args.get("end").and_then(serde_json::Value::as_bool),
                args.get("step").and_then(serde_json::Value::as_i64),
            ) {
                (Some(true), _) => Some(last),
                (Some(false), _) => Some(0),
                // At its ends the keyboard stays, as a context menu's.
                (None, Some(step)) => Some(at.map_or(0, |at| {
                    at.saturating_add_signed(isize::try_from(step).unwrap_or(0))
                        .min(last)
                })),
                (None, None) => None,
            };
            if let Some((_, row)) = to.and_then(|to| sub.rows.get(to)) {
                window.focus(row, cx);
            }
        }
        cx.notify();
    }

    /// On the open submenu's setting the keyboard is on
    /// (`toolbar::FlyRow::Choice`), choose the value before (`step` -1),
    /// after (1) or the next one round (0), as a press would; Left from
    /// the first goes back to the submenu's row, as from a context menu's
    /// setting. Anywhere else, nothing.
    fn submenu_value(&mut self, step: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some((name, at)) = self.submenu_popup().and_then(|popup| {
            let at = popup.sub.focused(window)?;
            Some((popup.sub.open.clone()?, at))
        }) else {
            return;
        };
        let Some(crate::toolbar::FlyRow::Choice(_, values)) =
            crate::toolbar::stop_at(self.submenu_rows(&name), at)
        else {
            return;
        };
        let chosen = values.iter().position(|value| value.active);
        let to = match (step.signum(), chosen) {
            (0, Some(at)) => Some((at + 1) % values.len()),
            (0 | 1, None) => Some(0),
            (1, Some(at)) => (at + 1 < values.len()).then_some(at + 1),
            (_, Some(at)) if at > 0 => Some(at - 1),
            _ => {
                self.toolbar_submenu(&serde_json::json!({ "back": true }), window, cx);
                return;
            }
        };
        if let Some(value) = to.and_then(|to| values.get(to)) {
            value.press(self, window, cx);
        }
        cx.notify();
    }

    /// The pointer rests on a row of the open popup (More, the View
    /// menu): once it has rested `menu::REST`, the submenu that row opens
    /// (`opens`) opens, or, on another row, the one open closes; the
    /// keyboard stays where it is. Asked by its name, it opens with the
    /// rows it has by then (a source of More's filling it in meanwhile,
    /// `Shell::refill_menus`); none, not at all.
    pub(crate) fn popup_sub_rest(
        &mut self,
        opens: Option<gpui::SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(popup) = self.submenu_popup() else {
            return;
        };
        if popup.sub.open == opens {
            popup.sub.rest = None;
            return;
        }
        // Each move starts the rest again, as a context menu's does.
        popup.sub.rest = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(crate::menu::REST).await;
            let _ = this.update(cx, |this, cx| {
                let rows = opens.as_deref().map_or_else(Vec::new, |name| {
                    crate::toolbar::row_keys(&this.submenu_rows(name))
                });
                let Some(popup) = this.submenu_popup() else {
                    return;
                };
                match opens {
                    Some(name) => popup.sub.show(name, rows, cx),
                    None => popup.sub.hide(),
                }
                cx.notify();
            });
        }));
    }

    /// Called on UI wake. Only a changed request schedules worker work. A
    /// switch to another file holds what the file left shows (`Showing`)
    /// until the next one's first answer, or `HOLD`: header, bars and
    /// content then change in one frame.
    pub fn sync_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // While a switch waits, what follows the selection follows the next
        // file: the sync runs on its state (its type, its ways, its icon,
        // what it asks), the file left drawn between syncs alone. Past its
        // time too: a step back to the file held, though the hold is due,
        // is still one (`step_back`), nothing of the next file drawn yet (a
        // slow machine draws the frame before for longer than the hold).
        let waiting = self.preview.pending.take().map(|mut pending| {
            pending.next.swap(&mut self.preview);
            pending
        });
        let cancels = self.preview.cancels;
        self.preview.in_place = false;
        let back = self.sync_preview_now(waiting.as_ref(), window, cx);
        let waiting = match waiting {
            Some(pending) if back => return self.step_back(pending, window, cx),
            waiting => waiting,
        };
        let switching = self.preview.switching.take();
        // A switch to nothing while the files beside it hold: whole at once,
        // made with them (`to_nothing`), not let go of now.
        let to_nothing = std::mem::take(&mut self.preview.to_nothing);
        let cancelled = self.preview.cancels != cancels && !to_nothing;
        let after = after_sync(waiting.is_some(), switching.is_some(), cancelled, || {
            to_nothing || self.next_whole(window, cx)
        });
        match (after, waiting, switching) {
            (AfterSync::Chain, Some(pending), Some(mut switching)) => {
                // The next file asked before goes as it was: never drawn.
                if let Some(key) = switching.key.as_ref() {
                    self.preview.note_left(key, Left::NeverDrawn);
                }
                let mut asked = std::mem::replace(&mut switching.left, pending.next);
                asked.swap(&mut self.preview);
                self.let_held_go(window, cx);
                asked.swap(&mut self.preview);
                switching.until = Some(pending.until);
                switching.key = pending.key;
                switching.back = pending.back;
                self.hold_or_switch(switching, window, cx);
            }
            (AfterSync::LetGo, Some(mut pending), _) => {
                pending.next.swap(&mut self.preview);
                // Whole, the file held is kept for a step back to it.
                let kept = pending
                    .key
                    .take()
                    .zip(pending.back.take())
                    .is_some_and(|(key, back)| self.keep_shown(key, back, window, cx));
                if !kept {
                    self.let_held_go(window, cx);
                }
                pending.next.swap(&mut self.preview);
                cx.notify();
            }
            (AfterSync::Whole, Some(mut pending), _) => {
                pending.next.swap(&mut self.preview);
                pending.whole = true;
                self.preview.pending = Some(pending);
            }
            (AfterSync::Wait, Some(mut pending), _) => {
                pending.next.swap(&mut self.preview);
                pending.whole = false;
                self.preview.pending = Some(pending);
            }
            (AfterSync::Begin, _, Some(switching)) => self.hold_or_switch(switching, window, cx),
            _ => {}
        }
        // Past its time, the switch is made as it stands, its wait said,
        // whatever else waits (`Shell::settle` makes it with the rest
        // where the window's hold is still there).
        if self
            .preview
            .pending
            .as_ref()
            .is_some_and(PreviewState::switch_due)
        {
            self.finish_switch(window, cx);
        }
    }

    /// A step back to the file held while a switch waits (A, B, then A
    /// again within the hold, `Back`): no switch (ADR-163, 3). The next
    /// file's state, asked for and drawn nowhere, goes as a switch lets the
    /// file left go, its request with it; the file held is the preview's
    /// own again, as it is drawn (its scroll, page, zoom, its player's
    /// place, played again where the switch paused it), asked for by its
    /// own key and version, nothing read again. What follows the selection
    /// (Properties, the fields) follows it again at once.
    fn step_back(&mut self, mut pending: Pending, window: &mut Window, cx: &mut Context<Self>) {
        let Some(back) = pending.back.take() else {
            return;
        };
        // The next file's state goes, never drawn.
        self.preview.note_shown_left(Left::NeverDrawn);
        self.cancel_pending_preview();
        self.let_held_go(window, cx);
        pending.next.swap(&mut self.preview);
        self.preview.key = pending.key;
        self.preview.version = back.version;
        self.preview.named = back.named;
        self.preview.stand_in_asked = back.stand_in_asked;
        self.preview.laid_out_at = back.laid_out_at;
        self.preview.phase = PreviewPhase::Idle;
        self.preview.busy = false;
        self.preview.autoplay = None;
        if let Some(key) = self.preview.key.as_ref() {
            let at = self.cursor_id().map(|_| (self.pane, key.id));
            let sorted = Arc::clone(&self.ui().list.sorted);
            self.preview.walk.moved(at, &sorted);
        }
        if back.played
            && let Some(session) = &self.preview.media.session
        {
            let _ = session.control(skwir_core::media::Control::Play(true));
        }
        self.sync_preview_now(None, window, cx);
        cx.notify();
    }

    /// A switch to another file begins: what is shown is set aside
    /// (`Switching`), and the preview as `cancel_preview` leaves it takes
    /// its place, for the next file to be asked for as ever. The contents
    /// pinned stay open for it (`contents_kept`). Whole, what is shown is
    /// kept once the switch is made, for a step back to it (`Kept`).
    fn begin_switch(&mut self) {
        let key = self.preview.key.clone();
        // A film or a track left is still while held, as it stopped at once
        // before; never a pinned one, which the preview shows but the
        // player plays on (Keep playing pins each track as it starts).
        let mut played = false;
        if let Some(session) = &self.preview.media.session
            && !self.preview_is_pinned()
        {
            played = self.preview.media.state.playing();
            let _ = session.control(skwir_core::media::Control::Play(false));
        }
        // Whole, the file left is found again by a step back to it.
        let back = (key.is_some() && self.preview.phase == PreviewPhase::Idle)
            .then(|| self.preview.back(played));
        if let Some(key) = key.as_ref()
            && back.is_none()
        {
            self.preview.note_left(key, Left::NotWhole);
        }
        let mut left = self.fresh_showing();
        left.swap(&mut self.preview);
        self.preview.switching = Some(Switching {
            left,
            // The pane moved before the file was known: the hold counts
            // from then. Past it (what the pane had shown meanwhile), the
            // step is one of its own, held as any.
            until: self
                .preview
                .unsure
                .take()
                .filter(Unsure::holds)
                .map(|unsure| unsure.until),
            key,
            back,
        });
    }

    /// The pane moved and what it will show is not known yet
    /// (`Target::NotYet`): whether what is drawn stays, untouched, the
    /// window's hold not due. It counts from the action that moved the pane
    /// (`Shell::hold_until`), whose wake settles it then, drawn or not.
    fn unsure_holds(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let listing = self
            .app
            .workspace
            .read()
            .pane(self.pane)
            .map(|pane| pane.listing.id());
        match &self.preview.unsure {
            Some(unsure) if unsure.listing == listing => unsure.holds(),
            _ => {
                let until = self.hold_until(window, cx);
                self.preview.unsure = Some(Unsure { until, listing });
                std::time::Instant::now() < until
            }
        }
    }

    /// The switch begun in this sync: the file left stays drawn while it
    /// shows something and the next is coming or whole, until the window
    /// changes as one (`Shell::settle`); else done at once (nothing drawn to
    /// keep, or nothing coming).
    fn hold_or_switch(
        &mut self,
        switching: Switching,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Switching {
            mut left,
            until,
            key,
            back,
        } = switching;
        let whole = self.next_whole(window, cx);
        let held = holds(
            left.content.is_some(),
            whole,
            self.preview.phase == PreviewPhase::Loading || self.preview.content.is_some(),
        );
        // What is shown, the file left's again; `left`, the next file's.
        left.swap(&mut self.preview);
        // The window's hold, whose wake settles it then, drawn or not (a
        // window not shown never draws): what the file left held goes then,
        // never at the next draw. A switch made at once holds nothing, and
        // begins no hold: from the wait said past one (the pane's file not
        // known by its end, known since), it goes on from that state, the
        // next file's wait said until it is whole (ADR-163, 4), never as a
        // step of its own drawn in a hold not past.
        let until = match until {
            Some(until) => until,
            None if held => self.hold_until(window, cx),
            None => std::time::Instant::now(),
        };
        self.preview.pending = Some(Pending {
            next: left,
            until,
            key,
            whole,
            back,
        });
        if !held {
            self.finish_switch(window, cx);
        }
    }

    /// The window changes as one (`Shell::settle`, ADR-163): the switch
    /// waiting is made, the next file shown whole, or as it stands once the
    /// hold is `due`; what was not known yet when the pane moved, still not
    /// known past it, shows nothing.
    pub(crate) fn settle_preview(
        &mut self,
        due: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preview.pending.is_some() {
            self.finish_switch(window, cx);
        }
        // What changes in place of the file drawn, with the files beside it.
        if std::mem::take(&mut self.preview.in_place) || due && self.preview.unsure.is_some() {
            self.sync_preview(window, cx);
        }
    }

    /// Whether the next file's preview can be shown whole now
    /// (`PreviewState::next_whole`), its icon's pixels read for the
    /// header's size: asked for where they are not, the window woken once
    /// they are.
    fn next_whole(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.preview.next_whole() {
            return false;
        }
        let ink = icons::Ink::of(cx.global::<Theme>(), cx.global::<Theme>().text_muted);
        self.preview
            .info
            .icon
            .pic()
            .cloned()
            .is_none_or(|icon| icons::ready(&icon, ICON, ink, window, cx))
    }

    /// The switch waiting done: what the file left showed goes as
    /// `cancel_preview` lets it go, and the next file's preview is shown.
    /// What acts on the preview (a key, a button, a command) does it first,
    /// so it never acts on what is only held.
    pub(crate) fn finish_switch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.preview.pending.take() else {
            return;
        };
        let mut next = pending.next;
        // Whole, the file left is kept for a step back to it; not where
        // the same file is read again (changed, or another file to stand
        // for a folder).
        let kept = match pending.key.zip(pending.back) {
            Some((key, back)) if self.preview.key.as_ref() != Some(&key) => {
                self.keep_shown(key, back, window, cx)
            }
            _ => false,
        };
        if !kept {
            self.let_held_go(window, cx);
        }
        next.swap(&mut self.preview);
        // Past the hold, the next file's wait is said at once: it lasted the
        // hold already, and an empty body between the file left and the
        // next would be a frame of neither (`BUSY_AFTER` is a wait's grace
        // where nothing was drawn before it).
        if self.preview.content.is_none() && self.preview.phase != PreviewPhase::Idle {
            self.preview.busy = true;
        }
        cx.notify();
    }

    /// What the file left showed, let go of as `cancel_preview` lets it go:
    /// the keyboard back to peek or the pane where it was in it, its
    /// pictures out of the atlas, its document's pages and helper, its
    /// player, what was written out of its containers. Nothing of what
    /// asks for the next file is touched (whether its request reads it
    /// again, `refresh`, which letting content go takes).
    fn let_held_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let refresh = self.preview.refresh;
        self.give_keys_back(window, cx);
        self.replace_preview_content(None, window, cx);
        self.preview.media = crate::media::MediaState::default();
        self.let_reader_go(window, cx);
        self.preview.inspection = crate::inspector::State::default();
        let nested = std::mem::take(&mut self.preview.nested);
        self.discard_nested(nested);
        for parked in std::mem::take(&mut self.preview.containers)
            .into_iter()
            .flatten()
        {
            discard_parked(parked, window, cx);
        }
        self.preview.refresh = refresh;
    }

    /// The keyboard, where what is shown holds it, back to peek or the
    /// pane where it was in it: what holds it goes, or rests (`Kept`).
    fn give_keys_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.preview.reader.holds_focus(window, cx)
            || self.preview.inspection.holds_focus(window, cx)
            || self.split_has_keyboard(window, cx)
            || [&self.preview.media.focus, &self.preview.image_focus]
                .into_iter()
                .flatten()
                .any(|focus| focus.contains_focused(window, cx));
        if held {
            match self
                .preview
                .peek_focus
                .as_ref()
                .filter(|_| self.preview.peek)
            {
                Some(peek) => window.focus(peek, cx),
                None => window.focus(&self.ui().focus, cx),
            }
        }
    }

    /// What the preview is to show, as the pane stands, shown or asked for.
    /// `waiting`: the switch waiting, whose file held a step back to it
    /// finds again; `true` when this sync is one (`step_back`), nothing
    /// else done.
    fn sync_preview_now(
        &mut self,
        waiting: Option<&Pending>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let previews = self.preview.previews();
        if !previews || !self.prefs.read_ahead {
            self.let_ahead_go(window, cx);
        }
        self.let_kept_go_due();
        if !(self.preview.panel_open() || self.preview.peek) {
            self.preview.walk = Walk::default();
            if self.preview.key.is_some() || self.preview.row.is_some() {
                self.cancel_preview(window, cx);
            }
            self.preview.let_go_of_held();
            self.let_all_kept_go();
            if let Some(count) = self.preview.count.take() {
                count.cancel.cancel();
            }
            self.preview.count_wanted = false;
            while self.preview.rx.try_recv().is_ok() {}
            return false;
        }
        // Properties alone: what a preview read goes, its player and the
        // keys it held with it, as when the panel closes. A folder's stays:
        // its preview is what it holds, which Properties says; not the file
        // standing for it, which is a preview.
        if !previews
            && (!self.preview.info.is_dir || !self.preview.nested.is_empty())
            && (self.preview.content.is_some() || self.preview.phase == PreviewPhase::Loading)
        {
            self.preview.walk = Walk::default();
            self.cancel_preview(window, cx);
            self.preview.let_go_of_held();
            self.let_all_kept_go();
        }
        // The colors code is drawn in; while Colors from's list shows a
        // palette before it is taken, those the preview was made in: a row
        // crossed colors nothing again, a palette taken does.
        let code = match &self.preview.version {
            Some(shown)
                if crate::settings::previewed(
                    &self.app.settings,
                    crate::settings::COLORS_FROM_KEY,
                )
                .is_some() =>
            {
                shown.code.clone()
            }
            _ => cx.global::<Theme>().code.clone(),
        };
        // Nothing selected: where the pane is (`here`). A link's or a
        // plan's file about to be selected, or an entry not listed yet, is
        // not known yet: what is drawn stays for the window's hold, and
        // past it the preview shows what the pane has (ADR-163, 2): the
        // cursor's entry where it is listed, else where the pane is.
        let cursor = self.cursor_id();
        let soon = self.selects_soon(self.pane);
        if soon && self.unsure_holds(window, cx) {
            return false;
        }
        let current = if let Some(id) = cursor {
            let ws = self.app.workspace.read();
            ws.pane(self.pane).map_or(Target::Nothing, |pane| {
                let Some((key, version, e)) = shown_entry(
                    pane,
                    self.pane,
                    id,
                    self.app.previews.revision(),
                    &code,
                    &cx.global::<Theme>().diagrams,
                ) else {
                    if let Some(entry) = pane.entry(id) {
                        return Target::Row(Box::new(ShownRow {
                            pane: self.pane,
                            entry: entry.clone(),
                            leads: pane.location_of(id),
                            said: skwir_core::words::revision(),
                        }));
                    }
                    // The listing fills: the entry may come (Back, its
                    // folder listed again).
                    return if pane.listing.is_complete() {
                        Target::Nothing
                    } else {
                        Target::NotYet
                    };
                };
                // What Properties and the neighbouring tracks were collected
                // for: the listing's names, in the order shown (a new sort
                // is a new order), and what is selected; the entry itself
                // is compared whole (`properties_entry`). Not the listing's
                // version, which every batch of metadata moves.
                let order = std::sync::Arc::as_ptr(&self.ui().list.sorted).cast::<()>() as u64;
                let seen = pane
                    .listing
                    .names_version()
                    .wrapping_mul(31)
                    .wrapping_add(pane.tree_version())
                    .wrapping_mul(31)
                    .wrapping_add(order)
                    .wrapping_mul(31)
                    .wrapping_add(pane.selection.revision())
                    .wrapping_mul(31)
                    .wrapping_add(skwir_platform::users::generation())
                    // What Properties says is said: collected again as
                    // the words move.
                    .wrapping_mul(31)
                    .wrapping_add(skwir_core::words::revision());
                Target::Shown(seen, key, version, e)
            })
        } else if self
            .app
            .workspace
            .read()
            .pane(self.pane)
            .is_some_and(|pane| unsure_unselected(pane.listing.is_complete(), pane.location()))
        {
            Target::NotYet
        } else {
            self.here(code.clone(), window, cx)
        };
        // On a volume about to be let go of: nothing of it is read
        // meanwhile, and what was read lets go (a document's helper, what
        // plays), as its file would keep the volume busy (ADR-149). Shown
        // again once that ends where the volume stays.
        // What is read counts, not only its name: a link here to a file
        // there is read there.
        let letting = matches!(&current, Target::Shown(_, key, ..) if {
            self.app.letting_go(&key.path)
                || key
                    .content
                    .as_ref()
                    .is_some_and(|content| self.app.letting_go(&content.path))
        });
        let current = if letting {
            self.let_ahead_go(window, cx);
            Target::Nothing
        } else {
            current
        };
        // Past the hold with nothing selected yet, the folder as it fills.
        let (current, past) = match current {
            Target::NotYet if cursor.is_none() && !self.unsure_holds(window, cx) => {
                (self.here(code, window, cx), true)
            }
            current => (current, soon),
        };
        let (seen, key, version, entry) = match current {
            Target::Shown(seen, key, version, entry) => (seen, key, version, entry),
            // What is drawn stays as it is while the pane moves.
            Target::NotYet if self.unsure_holds(window, cx) => return false,
            // Past the hold, what the pane goes to still not known (a slow
            // folder's own stat): its wait said at once, never an empty
            // body between two previews (ADR-163, 4).
            Target::NotYet => {
                self.show_nothing(cursor, true, window, cx);
                self.preview.phase = PreviewPhase::Queued;
                self.preview.busy = true;
                return false;
            }
            // Nothing, known at once, while the files drawn beside it are
            // still the folder left (a search gone to): it shows with them,
            // as the window settles: in place of the file drawn
            // (`in_place`), or, a switch waiting, as what it switches to
            // (`to_nothing`), the next file's request let go now. A volume
            // let go of lets go at once.
            Target::Nothing | Target::Row(_) if !letting && self.ui().list.holding() => {
                self.preview.unsure = None;
                if waiting.is_some() {
                    self.show_nothing(cursor, true, window, cx);
                    self.preview.to_nothing = true;
                } else {
                    self.preview.in_place = true;
                }
                return false;
            }
            Target::Nothing => {
                self.show_nothing(cursor, !letting, window, cx);
                return false;
            }
            Target::Row(row) => {
                self.show_row(*row, window, cx);
                return false;
            }
        };
        // Shown past the hold while the pane is as unsure as it was: the
        // hold it had stays had (`Unsure`), not begun again at each sync
        // until what it waits for comes.
        let unsure = if past { self.preview.unsure } else { None };
        let back = self.sync_shown(cursor, seen, key, version, entry, waiting, window, cx);
        if unsure.is_some() {
            self.preview.unsure = unsure;
        }
        back
    }

    /// The header's name for `entry`, as it is reached: where the pane is
    /// reads as the sidebar and the tabs name it; an entry selected, by its
    /// name as drawn.
    fn name_as_reached(&mut self, here: bool, entry: &skwir_core::entry::Entry, key: &PreviewKey) {
        self.preview.info.here = here;
        self.preview.info.name = if here {
            self.app
                .location_title(&skwir_core::Location::from_path(&key.path))
                .say()
        } else {
            crate::views::entry::DrawnName::of(entry.drawn_name()).to_string()
        };
        // Its name on disk, as Properties says it (ADR-139, 16), wherever
        // the header names it otherwise (a folder the system names, Home, a
        // bookmark's label); the title of what has none (the root).
        let on_disk = crate::views::entry::DrawnName::of(&entry.name).to_string();
        self.preview.info.on_disk = if on_disk.is_empty() {
            self.preview.info.name.clone()
        } else {
            on_disk
        };
    }

    /// Nothing to show (`Target::Nothing`, or not known past the hold): what
    /// was shown goes, the location named where nothing is selected. Whole,
    /// it is kept for a step back to it (`keep`; not on a volume let go of).
    fn show_nothing(
        &mut self,
        cursor: Option<EntryId>,
        keep: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.exit_fullscreen(window, cx);
        if keep {
            self.keep_whole(window, cx);
        }
        self.cancel_preview(window, cx);
        self.preview.let_go_of_held();
        // Nothing shown, nothing counted: a search, Recent or the shelf
        // shows no Properties, and a count of the folder left goes.
        if let Some(count) = self.preview.count.take() {
            count.cancel.cancel();
        }
        // A count asked waits for the folder shown to be read; where no
        // folder is shown, selecting something later is not asking.
        let waits = count_waits(
            cursor,
            self.app
                .workspace
                .read()
                .pane(self.pane)
                .and_then(skwir_core::workspace::Pane::location),
        );
        if !waits {
            self.preview.count_wanted = false;
        }
        if cursor.is_none() {
            self.name_location();
        }
    }

    /// An entry that is no file (`Target::Row`): the header names it, and
    /// Properties says what its row does. Nothing is read of it.
    fn show_row(&mut self, row: ShownRow, window: &mut Window, cx: &mut Context<Self>) {
        self.preview.unsure = None;
        if self.preview.row.as_ref() == Some(&row) {
            // Its icon, once read (`icons.request`).
            let shown = &mut self.preview.info.icon;
            self.icons.follow_entry_icon(shown, &row.entry, || None, 48);
            return;
        }
        // The same one, played or resized meanwhile, is not let go of.
        let same = self
            .preview
            .row
            .as_ref()
            .is_some_and(|shown| (shown.pane, shown.entry.id) == (row.pane, row.entry.id));
        if !same {
            self.show_nothing(Some(row.entry.id), true, window, cx);
        }
        let entry = &row.entry;
        let value = |key: &str| entry.metadata.value(key);
        self.preview.info = Info {
            name: crate::views::entry::DrawnName::of(entry.drawn_name()).to_string(),
            on_disk: crate::views::entry::DrawnName::of(&entry.name).to_string(),
            kind: value(keys::PLACE_KIND)
                .and_then(skwir_core::Value::as_str)
                .map(str::to_owned),
            size: value(keys::SIZE)
                .and_then(skwir_core::Value::as_u64)
                .map(format::size),
            icon: self.icons.entry_icon(entry, || None, 48),
            typing: Typing::Settled,
            ..Info::default()
        };
        self.preview.properties = crate::properties::row_groups(entry, row.leads.as_ref());
        self.preview.properties_at = None;
        self.preview.properties_entry = None;
        self.preview.noted = None;
        // What was read of the file shown before, and what of it is still
        // on its way.
        self.preview.fields_generation += 1;
        self.preview.fields_for = None;
        self.preview.fields.clear();
        self.preview.fields_joined.clear();
        self.preview.access.clear();
        self.preview.general.clear();
        self.preview.volume = None;
        self.preview.sources_generation += 1;
        self.preview.plugin_rows.clear();
        self.preview.selection_summary.clear();
        self.preview.summary_at = None;
        self.preview.ways.clear();
        self.preview.row = Some(row);
        cx.notify();
    }

    /// The picture the row shown names (a game's cover), as far as it is
    /// read, for this frame: where the preview is drawn.
    pub(crate) fn draw_row_picture(&mut self, window: &Window) {
        self.preview.row_picture = self
            .preview
            .row
            .as_ref()
            .filter(|_| self.preview.previews())
            .and_then(|row| {
                skwir_core::games::Art::of(&row.entry.metadata, skwir_core::games::COVER)
            })
            .map(|art| {
                self.game_art
                    .draw(&art, ROW_PICTURE * window.scale_factor())
            })
            .filter(|drawn| !matches!(drawn, crate::game_art::Drawn::Missing));
        if self.preview.row_picture.is_some() {
            let (app, wake) = (Arc::clone(&self.app), self.waker());
            self.game_art.request(&app, &wake);
        }
    }

    /// What the preview is to show is `entry` (`Target::Shown`), `seen`
    /// counting what moves of it: the same file stays as drawn, followed
    /// where it moved (ADR-162); another begins a switch (`Showing`). The
    /// file held while a switch is `waiting`, as it was, is a step back to
    /// it: `true`, nothing done (`step_back`).
    #[allow(
        clippy::too_many_arguments,
        reason = "the target found, taken apart once by its one caller"
    )]
    fn sync_shown(
        &mut self,
        cursor: Option<EntryId>,
        seen: u64,
        key: PreviewKey,
        version: Version,
        entry: skwir_core::entry::Entry,
        waiting: Option<&Pending>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // The same key is no switch (ADR-163, 3), the file held while one
        // waits included: what it shows stays as it is, nothing asked
        // again. Unless it changed meanwhile (an entry not stat-ed says
        // nothing of its version).
        if waiting.is_some_and(|pending| {
            pending
                .key
                .as_ref()
                .zip(pending.back.as_ref())
                .is_some_and(|(held, back)| {
                    back.finds(held, &key, &version, entry.metadata.is_hydrated())
                })
        }) {
            return true;
        }
        self.preview.row = None;
        let previews = self.preview.previews();
        let here = cursor.is_none();
        if here || entry.is_dir() {
            self.exit_fullscreen(window, cx);
        }
        let id = key.id;
        // Invalidate before draining results: an old result must never land on
        // a newly selected file, a changed file, or a different pane. Inside a
        // container, a changed container is another preview: what was
        // extracted from it is stale.
        // An entry not stat-ed yet (a folder's listing names it first) says
        // nothing of its version: unknown, not changed (the same folder
        // gone back up to from inside it is read once).
        let changed = self.preview.version.as_ref() != Some(&version)
            && (entry.metadata.is_hydrated() || self.preview.version.is_none());
        let rewritten = changed
            && self
                .preview
                .version
                .as_ref()
                .is_some_and(|before| before.rewritten(&version));
        // Not the file standing for a folder alone, which is no member
        // written out of it: the folder changed is read again, its file
        // found again, and the same one read again in place
        // (`preview_request`). What was written out of that file, or of any
        // member, is stale with it.
        let stale = rewritten
            && (self.preview.nested.len() > 1
                || self
                    .preview
                    .nested
                    .first()
                    .is_some_and(|member| member.stands_for.is_none()));
        // A folder is another preview when what is to stand for it changes
        // (the Preview turned on or off, the names): asked again.
        let restand = entry.is_dir()
            && self.preview.key.as_ref() == Some(&key)
            && self.preview.phase != PreviewPhase::Queued
            && self.preview.stand_in_asked != self.stand_ins_wanted();
        // The file shown, renamed or moved (by a plan, by another program):
        // the same preview, which follows it (ADR-162). What was read of it
        // stays, and so does where the reader is; what reads it again
        // reads it at its new name. A file playing plays on (ADR-136).
        if !here && !stale && self.preview_moved(&key, &entry) {
            self.follow_moved(&key, &entry, cx);
        }
        if self.preview.key.as_ref() != Some(&key) || stale || restand {
            if self
                .preview
                .autoplay
                .as_ref()
                .is_some_and(|wanted| wanted.pane != key.pane || wanted.id != key.id)
            {
                self.preview.autoplay = None;
            }
            self.begin_switch();
            self.cancel_preview(window, cx);
            self.preview.key = Some(key.clone());
            self.preview.phase = PreviewPhase::Queued;
            // Left for another entry: the next folder is stood for again.
            self.preview.stand_in_left = false;
            // The step taken in the pane's order: a walk's goes on, and
            // what was read ahead for a walk that broke goes.
            let sorted = Arc::clone(&self.ui().list.sorted);
            self.preview
                .walk
                .moved((!here).then_some((self.pane, id)), &sorted);
            if self.preview.fullscreen.is_none()
                && self.preview.walk.next(self.pane, &sorted).is_none()
                && self
                    .preview
                    .ahead
                    .as_ref()
                    .is_some_and(|ahead| ahead.key != key)
            {
                self.let_ahead_go(window, cx);
            }
            let mime = skwir_platform::mime::of_entry(&entry).map(|m| {
                // Ask for the type's name now; the header reads it later.
                self.type_names.get(&m);
                m.to_string()
            });
            self.preview.properties_at = None;
            let app = Arc::clone(&self.app);
            self.type_names.request(&app);
            // What its name does not type (a folder, a pipe, a package) is
            // settled: no bytes say more.
            let typing = if !matches!(entry.typed(), skwir_core::Typed::Name(_))
                || (mime.is_some() && !skwir_platform::mime::ambiguous(entry.type_name()))
            {
                Typing::Settled
            } else {
                Typing::Unsettled
            };
            let picture = mime
                .as_deref()
                .is_some_and(crate::fullscreen::is_picture_type);
            self.preview.info = Info {
                name: crate::views::entry::DrawnName::of(entry.drawn_name()).to_string(),
                on_disk: crate::views::entry::DrawnName::of(&entry.name).to_string(),
                kind: None,
                type_fallback: crate::typenames::fallback_of(&entry),
                mime,
                typing,
                size: None,
                modified: None,
                is_dir: entry.is_dir(),
                holds_folders: entry.is_folder_on_disk(),
                picture,
                icon: self.icons.entry_icon(&entry, || Some(key.path.clone()), 48),
                link: icons::Link::of(&entry),
                here: false,
            };
            self.name_as_reached(here, &entry, &key);
            // Play on selection is the wish a step makes, made by the
            // selection: the track plays once shown, and the dock of what
            // it replaces stays aside meanwhile (`dock_shown`). Not with
            // Properties alone, where no preview is read to play.
            if previews
                && self.prefs.player.autoplay
                && self.preview.autoplay.is_none()
                && self.media_kind().is_some()
            {
                self.preview.autoplay = Some(Autoplay {
                    pane: key.pane,
                    id: key.id,
                    member: None,
                    asked: false,
                });
            }
            self.preview.version = Some(version.clone());
            self.preview.named = Some(Named::of(&entry));
            self.describe_version(&version, entry.is_dir());
            if !here && !entry.metadata.is_filled() {
                self.request_hydrate(vec![id]);
            }
        } else if waiting.is_none() && self.ui().list.holding() {
            // The file drawn, while the files drawn beside it are still
            // the folder left (the same folder entered from where it was
            // selected, or its parent gone back up to): what changes of it
            // in place (its name as reached, Properties, what arrives of
            // it) changes with them, as the window settles, never a frame
            // before (ADR-163, 1). Known: nothing more to wait for.
            self.preview.unsure = None;
            self.preview.in_place = true;
            return false;
        } else if changed {
            let before = self.preview.version.replace(version.clone());
            self.describe_version(&version, entry.is_dir());
            self.preview_changed(before, &version, window, cx);
        }
        // Known now: the same file stays as drawn, nothing to wait for (a
        // switch begun took the time counted since the pane moved).
        self.preview.unsure = None;
        // The same folder reached the other way (entered from its parent,
        // where it was selected, or the parent gone back up to): one
        // preview, which stays as drawn, but for its name.
        if self.preview.info.here != here {
            self.name_as_reached(here, &entry, &key);
        }
        // Its icon as it is known now: the theme's and pictures are read on
        // a worker (`icons.request`), a folder standing for a picture
        // meanwhile; one the theme lacked, as the theme stands (another
        // chosen since may have it).
        let shown = &mut self.preview.info.icon;
        self.icons
            .follow_entry_icon(shown, &entry, || Some(key.path.clone()), 48);
        if self.preview.properties_at != Some(seen)
            || self.preview.properties_entry.as_ref() != Some(&entry)
        {
            self.preview.properties_at = Some(seen);
            self.preview.properties_entry = Some(entry.clone());
            self.preview.noted = Some(entry.clone());
            // Notes while a store keeps some (`NoteStores::held`).
            let held = self.app.notes.held();
            let notes = held.tags || held.rating || held.comment;
            let user = crate::properties::User::current();
            self.preview.properties = crate::properties::entry_groups(
                &entry,
                &key.path,
                notes.then_some(crate::properties::Noting {
                    fields: self.tag_fields.as_slice(),
                    stores: &self.app.notes,
                }),
                &user,
            );
            if here && let Some(volume) = self.preview.here.as_ref().and_then(|h| h.volume.clone())
            {
                self.preview.properties.push(volume);
            }
            // Fields read of the file: again when the file changed, never
            // for a batch of metadata, which would blank them meanwhile.
            let file = (key.path.clone(), version.modified, version.size);
            let said = skwir_core::words::revision();
            if self.preview.fields_for.as_ref() != Some(&file) || self.preview.fields_said != said {
                let another = self
                    .preview
                    .fields_for
                    .as_ref()
                    .is_none_or(|(before, ..)| *before != file.0);
                self.preview.fields_for = Some(file);
                self.preview.fields_said = said;
                self.read_fields(&entry, &key.path, here, another);
            }
            self.preview.neighbours = match self.media_kind() {
                Some(kind) => self.neighbours(id, |entry| crate::media::is_track(entry, kind)),
                None if self.walks_pictures() => self.neighbours(id, crate::fullscreen::is_picture),
                None => (None, None),
            };
            let selection = self.selection_ctx();
            let drives = if selection.count < 2 {
                std::collections::BTreeMap::new()
            } else {
                let ws = self.app.workspace.read();
                let pane = ws.pane(self.pane);
                // The drives they are on, one path each: what a change of
                // access acts on is what a link leads to.
                let mut drives = std::collections::BTreeMap::new();
                for entry in pane
                    .into_iter()
                    .flat_map(|p| p.selection.iter().filter_map(|id| p.entry(id)))
                {
                    let file = entry.target.as_ref().map_or(entry.file(), |t| t.id);
                    if !drives.contains_key(&file.dev)
                        && let Some(path) = pane.and_then(|p| p.path_of(entry.id))
                    {
                        drives.insert(file.dev, path);
                    }
                }
                drives
            };
            self.preview.summary_at = None;
            self.ask_selection_drives(drives);
        }
        let sizes = self
            .app
            .workspace
            .read()
            .pane(self.pane)
            .map_or(0, |p| p.listing.size_version());
        if self.preview.summary_at != Some((seen, sizes)) {
            self.preview.summary_at = Some((seen, sizes));
            let selection = self.selection_ctx();
            self.preview.selection_summary = if selection.count < 2 {
                Vec::new()
            } else {
                let ws = self.app.workspace.read();
                let entries: Vec<&skwir_core::entry::Entry> = ws
                    .pane(self.pane)
                    .map(|p| p.selection.iter().filter_map(|id| p.entry(id)).collect())
                    .unwrap_or_default();
                // The whole size once every file's is known, never a part.
                crate::properties::selection_groups(
                    &entries,
                    selection.count,
                    selection.bytes,
                    self.pane,
                    &crate::properties::User::current(),
                )
            };
        }
        // The type, as soon as the worker read it: the sources waiting
        // for it are asked now, not once the preview is drawn.
        while let Ok((generation, mime)) = self.preview.typed_rx.try_recv() {
            if generation == self.preview.generation {
                match mime {
                    Some(mime) => self.settle_type(mime),
                    None => self.preview.info.typing = Typing::Unreadable,
                }
            }
        }
        self.ask_sources(&entry, &key.path);
        while let Ok((generation, rows)) = self.preview.sources_rx.try_recv() {
            if generation == self.preview.sources_generation {
                self.preview.plugin_rows = rows;
                cx.notify();
            }
        }
        while let Ok((generation, read)) = self.preview.fields_rx.try_recv() {
            if generation == self.preview.fields_generation {
                self.preview.fields = read.fields;
                self.preview.fields_joined = read.joined;
                self.preview.access = read.access;
                self.preview.general = read.general;
                self.preview.volume = read.volume;
                self.preview.read_only = read.read_only;
                cx.notify();
            }
        }
        if let Some(read_only) = self.preview.selection_drives.take() {
            self.preview.selection_read_only = read_only;
            cx.notify();
        }
        self.sync_count(cx);
        // The other ways of looking at the entry, as they come.
        while let Ok((asked, ways)) = self.preview.ways_rx.try_recv() {
            if asked == self.preview.ways_asked {
                self.preview.ways = ways;
                cx.notify();
            }
        }
        while let Ok((generation, member)) = self.preview.nested_rx.try_recv() {
            // The file standing for the folder takes the first place, as
            // found again once the folder changed: another file there is
            // another preview, not the last one's read again in place.
            if generation == self.preview.generation && member.stands_for.is_some() {
                if self
                    .preview
                    .nested
                    .first()
                    .is_some_and(|shown| shown.path != member.path)
                {
                    self.preview.refresh = false;
                }
                let before = std::mem::replace(&mut self.preview.nested, vec![member]);
                self.discard_nested(before);
                self.preview.containers = vec![None];
                self.preview.descend = None;
                continue;
            }
            if generation == self.preview.generation && self.preview.nested.len() < NESTING {
                self.preview.nested.push(member);
                let container = self.preview.container_asked.take();
                self.preview.containers.push(container);
                self.preview.descend = None;
            } else {
                self.discard_nested(vec![member]);
            }
        }
        // The file standing for the folder shown, written in place: read
        // again, as a file shown that changed is (`follow_stand_in`).
        while let Ok(changed) = self.preview.stand_in_rx.try_recv() {
            if self
                .preview
                .nested
                .first()
                .is_some_and(|shown| shown.stands_for.is_some() && shown.path == changed)
            {
                self.stand_in_changed(window, cx);
            }
            // A folder kept whose file standing for it was written since is
            // read again when it is shown again.
            let gone = self.preview.kept.take_if(|_, kept| {
                kept.showing
                    .nested
                    .first()
                    .is_some_and(|shown| shown.stands_for.is_some() && shown.path == changed)
            });
            self.let_kept_go(gone);
        }
        while let Ok(result) = self.preview.rx.try_recv() {
            if result.generation == self.preview.generation {
                // The folder read again holds nothing to stand for it any
                // more: its count is shown.
                if matches!(result.content, PreviewContent::Dir { .. })
                    && self.preview.stands_for().is_some()
                {
                    let before = std::mem::take(&mut self.preview.nested);
                    self.discard_nested(before);
                    self.preview.containers.clear();
                    self.preview.refresh = false;
                }
                self.preview_arrived(result, window, cx);
            }
        }
        self.open_at_match(&entry, cx);
        if self.preview.phase != PreviewPhase::Queued {
            return false;
        }
        // With Properties alone, no preview is read but a folder's
        // (`PreviewState::previews`).
        if !previews && !entry.is_dir() {
            return false;
        }
        // A page turned to that the reader kept, or reads ahead, is not
        // rendered again (`turn_from_kept`).
        if self.turn_from_kept(window, cx) {
            return false;
        }
        if self.take_kept(&key, &version, &entry, window, cx) {
            self.name_as_reached(here, &entry, &key);
            // Kept from another place, at another page than the hit's: that
            // page is shown in its stead, before the window changes.
            self.open_at_match(&entry, cx);
            if self.preview.phase != PreviewPhase::Queued || self.turn_from_kept(window, cx) {
                return false;
            }
        }
        // A file come back to, read again: the frames say why (how it
        // was left, `kept_preview::Left`), for frames-check.
        let left = self.preview.leaving.take(&key);
        if !self.take_ahead(&key, &version, window, cx) {
            if let Some(left) = left
                && let Some(name) = key.path.file_name()
            {
                crate::frames::again(&name.to_string_lossy(), left.why());
            }
            let book = self.preview.book_text_size(&cx.global::<Theme>().sizes);
            self.preview_request(&key, &version, &entry, book);
        }
        false
    }

    /// A search's hit is opened where it matched (ADR-178): at its page, or
    /// its slide; an archive's list at the file in it that has the tags
    /// (ADR-186), its row highlighted; whatever of the file was shown or
    /// kept (`Kept`) before: once for each location it is come to in
    /// (`match_to_open`), before anything is asked for it.
    fn open_at_match(&mut self, entry: &skwir_core::entry::Entry, cx: &mut Context<Self>) {
        let matched = {
            let ws = self.app.workspace.read();
            let at = ws.pane(self.pane).and_then(|pane| pane.location());
            match_to_open(&mut self.preview.placed_in, at, &entry.metadata)
        };
        // A member gone into has pages of its own.
        let Some(matched) = matched.filter(|_| self.preview.nested.is_empty()) else {
            return;
        };
        if let Some(name) = matched.name {
            let shown = match &self.preview.content {
                Some(PreviewContent::Inspection(display)) => Some(Arc::clone(&display.data)),
                _ => None,
            };
            (self.preview.inspection).open_at_member(shown.as_deref(), name);
            cx.notify();
            return;
        }
        if !matched.kind.is_page() {
            return;
        }
        let page = matched.part;
        let paged = self.preview.reader.session.is_some()
            || matches!(
                &self.preview.content,
                Some(PreviewContent::Image {
                    detail: Some(PreviewInfo::Document { .. }),
                    ..
                })
            );
        if paged {
            self.preview_go_page(page, cx);
        } else if self.preview.phase != PreviewPhase::Idle && self.preview.page != page {
            // Not read yet: what is asked, or was, is asked at that page.
            self.cancel_pending_preview();
            self.preview.page = page;
            self.preview.phase = PreviewPhase::Queued;
        }
    }

    /// What the panel shows while nothing is selected in the active pane:
    /// the folder it shows, once read on a worker with its volume (`Here`)
    /// as a selected folder would be, its fields included (its tags, its
    /// rating), with a Volume group in Properties. It is read again when the
    /// listing completes changed, or when the folder itself changes
    /// (`Listing::itself_version`: its tags edited). `None` for a location that is not a folder (a search, the
    /// shelf), or until the worker answers.
    fn here(
        &mut self,
        code: crate::code_preview::CodeTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Target {
        let pane = self.pane;
        let read = || {
            let ws = self.app.workspace.read();
            let p = ws.pane(pane)?;
            let location = p.location()?;
            let listing = &p.listing;
            // What the folder's Properties read: what it holds (its names),
            // not each batch of its entries' metadata.
            Some((
                location.to_string(),
                location.path()?,
                if listing.is_complete() {
                    listing.names_version()
                } else {
                    0
                },
                listing.names_version(),
                listing.itself_version(),
            ))
        };
        // No folder (a search, the shelf): nothing, the location named.
        let Some((location, path, stamp_version, listing_version, itself)) = read() else {
            return Target::Nothing;
        };
        let stamp = (pane, location, stamp_version, itself);
        if self.preview.here.as_ref().map(|h| &h.stamp) != Some(&stamp) {
            // What was shown for the stamp before stays until the answer:
            // a folder that changed does not blink.
            let kept = self
                .preview
                .here
                .take()
                .filter(|h| h.stamp.0 == stamp.0 && h.stamp.1 == stamp.1);
            let (entry, volume, answers) =
                kept.map_or((None, None, 0), |h| (h.entry, h.volume, h.answers));
            self.preview.here = Some(Here {
                stamp: stamp.clone(),
                answers,
                entry,
                volume,
            });
            let asked = path.clone();
            let app = std::sync::Arc::clone(&self.app);
            self.off_thread(
                skwir_core::fs::reach::Reads::path(&path),
                "preview-here",
                move || {
                    (
                        skwir_core::fs::hydrate_path(&asked, &app.metadata),
                        VolumeFacts::of(&asked),
                    )
                },
                move |shell, (entry, facts), _, cx| {
                    let volume = facts.group(&shell.app);
                    if let Some(here) = shell.preview.here.as_mut().filter(|h| h.stamp == stamp) {
                        here.entry = entry;
                        here.volume = volume;
                        here.answers += 1;
                        cx.notify();
                    }
                },
                window,
                cx,
            );
        }
        let Some(here) = self.preview.here.as_ref() else {
            return Target::Nothing;
        };
        // Gone to and not read yet: not known. Read, and not there any more
        // (a drive let go of, a vault locked): nothing, never a wait that
        // nothing ends.
        let Some(entry) = here.entry.clone() else {
            return if here.answers == 0 {
                Target::NotYet
            } else {
                Target::Nothing
            };
        };
        let seen = listing_version
            .wrapping_mul(31)
            .wrapping_add(here.answers)
            .wrapping_mul(31)
            .wrapping_add(u64::from(here.volume.is_some()))
            .wrapping_mul(31)
            .wrapping_add(skwir_platform::users::generation());
        Target::Shown(
            seen,
            PreviewKey {
                pane,
                id: entry.id,
                content: entry.content(&path),
                path,
                providers: self.app.previews.revision(),
            },
            Version {
                modified: entry
                    .metadata
                    .value(keys::MODIFIED)
                    .and_then(skwir_core::Value::as_time),
                size: None,
                code,
                // Its README's.
                diagrams: cx.global::<Theme>().diagrams.clone(),
                // A folder's preview colors no code.
                grammars: 0,
            },
            entry,
        )
    }

    /// Nothing selected where there is no folder (a search, the shelf,
    /// Recent): the header names the location and what it holds, with no
    /// icon: none is to come (`icons::Found::Lacks`), never one not known
    /// yet for good, which whatever asks whether it is whole
    /// (`next_whole`) would wait for.
    fn name_location(&mut self) {
        self.preview.info.icon = icons::Found::Lacks;
        let Some(location) = self.app.pane_location(self.pane) else {
            return;
        };
        self.preview.info.name = self.app.location_title(&location).say();
        self.preview
            .info
            .on_disk
            .clone_from(&self.preview.info.name);
        let found = {
            let ws = self.app.workspace.read();
            ws.pane(self.pane)
                .and_then(skwir_core::workspace::Pane::found_count)
        };
        let count = found.unwrap_or(self.ui().list.sorted.len());
        self.preview.info.size = Some(if self.app.is_search(&location) {
            skwir_core::words!(
                preview_results = "{ $count ->
                    [one] { $count } result
                   *[other] { $count } results
                }",
                count = count,
                note = "What a search holds, under its name when nothing is selected."
            )
            .say()
        } else {
            format::items(count)
        });
        self.preview.properties.clear();
        self.preview.properties_at = None;
        self.preview.properties_entry = None;
        self.preview.noted = None;
    }

    /// The header's size and date, from the listing's metadata.
    fn describe_version(&mut self, version: &Version, is_dir: bool) {
        // A folder's own size says nothing about what it holds.
        self.preview.info.size = version.size.filter(|_| !is_dir).map(format::size);
        self.preview.info.modified = version.modified;
        self.preview.properties_at = None;
        self.preview.properties_entry = None;
        self.preview.noted = None;
    }

    /// The shown file changed, or the theme did: read it again without
    /// losing the reader's place. The page, the zoom, the find field, the
    /// folds and the place in the text stay (`refresh`); a document is
    /// opened again at the page it was on. A player that is live keeps
    /// playing: what it holds open is what it plays. Only text is drawn in
    /// the theme's colours, so a theme change re-reads nothing else.
    /// The names a folder shown is to be stood for by (its README, its
    /// cover): `ui.folder_preview_file`'s, while a preview is drawn and
    /// the user did not leave the file found (`stand_in_left`). `None`
    /// counts the folder.
    pub(crate) fn stand_ins_wanted(&self) -> Option<StandIns> {
        self.folder_stand_ins
            .clone()
            .filter(|_| self.preview.previews() && !self.preview.stand_in_left)
    }

    fn preview_changed(
        &mut self,
        before: Option<Version>,
        now: &Version,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preview.media.session.is_some() {
            return;
        }
        // A document's picture looked at alone, its colors changed: drawn
        // again from the page kept (ADR-167), which is read again once
        // given back (`restore_container`).
        if before
            .as_ref()
            .is_some_and(|before| before.diagrams != now.diagrams)
            && self.preview.set_aside()
            && self.preview.descend.is_none()
            && let Some(target) = self
                .preview
                .nested
                .last()
                .map(|shown| shown.target().to_owned())
        {
            // A photo looked at alone keeps its zoom: only a diagram
            // changes with the colors.
            if skwir_platform::diagram::numbered(&target).is_some() {
                self.inspect_command(
                    &serde_json::json!({"action": "sibling", "target": target, "again": true}),
                    window,
                    cx,
                );
            }
            return;
        }
        let content = before.is_some_and(|before| before.rewritten(now));
        let text = matches!(self.preview.content, Some(PreviewContent::Inspection(_)));
        if !content && !text {
            return;
        }
        if content {
            self.reader_reopen(window, cx);
        }
        self.cancel_pending_preview();
        self.preview.refresh = true;
        self.preview.phase = PreviewPhase::Queued;
        cx.notify();
    }

    /// Whether `key`, `entry` of the pane, is the file shown renamed or
    /// moved, to be followed rather than read again (ADR-162): the same
    /// file, read through the same file, its preview shown (not still
    /// asked of the name it had), its new name deciding the same type and
    /// colors (`Named`). A file playing plays on whatever its new name
    /// (ADR-136). Not the file standing for a folder, found by its path in
    /// it: the folder moved, it is found again.
    fn preview_moved(&self, key: &PreviewKey, entry: &skwir_core::Entry) -> bool {
        let Some(before) = self.preview.key.as_ref() else {
            return false;
        };
        if !before.moved_to(key) || self.preview.stand_in().is_some() {
            return false;
        }
        if self.preview.media.session.is_some() {
            return true;
        }
        self.preview.phase == PreviewPhase::Idle
            && self.preview.named.as_ref() == Some(&Named::of(entry))
    }

    /// The file shown is now `key`, `entry` of the pane (`preview_moved`):
    /// the preview stays, known by its new name. What is read of it reads
    /// it there, and with it what was made from it (a document's engine,
    /// an archive's helper, a map's tiles: `HeldSlot::moved_to`); what was
    /// kept by its entry (the walk, the wish to play it, its ways, the
    /// count of it, a picture's sharper part) is its new entry's.
    fn follow_moved(
        &mut self,
        key: &PreviewKey,
        entry: &skwir_core::Entry,
        cx: &mut Context<Self>,
    ) {
        let Some(before) = self.preview.key.replace(key.clone()) else {
            return;
        };
        if let Some(content) = &key.content
            && let Some((held, _, slot)) = self.preview.held.as_mut()
            && held.id == content.id
        {
            slot.moved_to(content);
            held.clone_from(content);
        }
        if let Some(autoplay) = &mut self.preview.autoplay
            && autoplay.pane == before.pane
            && autoplay.id == before.id
        {
            autoplay.id = key.id;
        }
        self.preview.walk.renamed(before.id, key.id);
        if self.preview.ways_for.as_ref() == Some(&before) {
            self.preview.ways_for = Some(key.clone());
        }
        if let Some(count) = &mut self.preview.count
            && count.counted == Counted::Shown(before.id)
        {
            count.counted = Counted::Shown(key.id);
        }
        if let Some(detail) = &mut self.preview.detail
            && detail.key == before
        {
            detail.key = key.clone();
        }
        // Playing on whatever its new name says (ADR-136): what it decides
        // is the new name's.
        self.preview.named = Some(Named::of(entry));
        self.preview.info.name = crate::views::entry::DrawnName::of(entry.drawn_name()).to_string();
        self.preview.info.on_disk = crate::views::entry::DrawnName::of(&entry.name).to_string();
        // A folder's icon may be its name's (one named for what it holds).
        self.preview.info.icon = self.icons.entry_icon(entry, || Some(key.path.clone()), 48);
        cx.notify();
    }

    /// The type the bytes said, for the file shown (`sniffed`): the header
    /// names it, and the file's next request (a page, a search) carries it
    /// instead of asking the bytes again. Said by the worker as soon as it
    /// read them (`typed_rx`), and with its first result. A member the panel
    /// went down into resolved its own type when it was extracted.
    fn settle_type(&mut self, sniffed: String) {
        if self.preview.info.typing == Typing::Settled || !self.preview.nested.is_empty() {
            return;
        }
        let mime = skwir_platform::mime::Mime(sniffed);
        self.type_names.get(&mime);
        self.type_names.request(&Arc::clone(&self.app));
        self.preview.info.picture = crate::fullscreen::is_picture_type(&mime.0);
        self.preview.info.mime = Some(mime.0);
        self.preview.info.typing = Typing::Settled;
    }

    /// A result for the current request.
    fn preview_arrived(
        &mut self,
        mut result: PreviewResult,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // What the bytes said: the header names it, and the file's next
        // request (a page, a search) carries it instead of asking the bytes
        // again. A member the panel went down into resolved its own type
        // when it was extracted.
        if let Some(sniffed) = result.sniffed {
            self.settle_type(sniffed);
        }
        // The thumbnail waits aside: it is shown only once the wait has
        // lasted (`BUSY_AFTER`), in place of "Loading…", so a preview that
        // comes at once never flashes it.
        if result.placeholder {
            // A page drawn small says the side it was asked at.
            self.preview.placeholder_page = result.page_side.is_some();
            if let Some(PreviewContent::Image { image, .. }) =
                self.preview.placeholder.replace(result.content)
            {
                cx.drop_image(image, Some(window));
            }
            cx.notify();
            return;
        }
        // A film's player has no poster to wait for: the frame it holds
        // aside, or its next, is the picture (`sync_media`). A track's
        // cover is the desktop's thumbnail meanwhile, as it was.
        if matches!(result.media, Some(Media::NoPoster)) {
            if !self.media_is_audio() {
                self.preview.media.without_poster();
                if self.preview.media.session.is_none() {
                    self.film_without_frame(window, cx);
                }
            }
            return;
        }
        // No player for the film or track whose picture came: a wish to
        // play the track stepped to ends here (`autoplay`).
        if matches!(result.media, Some(Media::NoPlayer)) {
            self.preview.media.settle();
            // A film or a track kept and shown again whose player did not
            // open again: its picture, drawn, is its preview.
            if self.preview.play_from.take().is_some() {
                self.preview.phase = PreviewPhase::Idle;
            }
            if self.preview.autoplay_matches() {
                self.preview.autoplay = None;
            }
            cx.notify();
            return;
        }
        // Whether what is shown may send its links to the desktop: not
        // what a plugin from outside made without the network.
        self.preview.closed_links = result.closed_links.take();
        self.preview.picture_source = result.picture_source.take();
        // A film's picture is a frame of its own, on its way when its player
        // opens first: its poster, else the player's first frame. Its
        // thumbnail, a frame the desktop's thumbnailer chose, stays aside,
        // the picture only if no frame comes (`film_without_frame`).
        let film = matches!(result.media, Some(Media::Opened(_)))
            && !self.media_is_audio()
            && self.preview.media.poster_awaited();
        // A file with no picture of its own (a type without a preview, a
        // track before its cover) keeps its thumbnail as its picture; any
        // other preview replaces it.
        if !film && let Some(placeholder) = self.preview.placeholder.take() {
            if matches!(result.content, PreviewContent::Generic) && result.complete {
                result.content = placeholder;
            } else if let PreviewContent::Image { image, .. } = placeholder {
                cx.drop_image(image, Some(window));
            }
        }
        // Whether a document's session came with it (`follow_book_size`).
        let mut opened = false;
        if result.complete {
            self.preview.reader.tried = true;
            // The track stepped to is shown now, playable or not: the wish
            // ends here either way, but not with a film's or a track's
            // picture, which may come before its player (`Media::NoPlayer`).
            let picture = result.media.is_none()
                && matches!(
                    &result.content,
                    PreviewContent::Image {
                        detail: Some(PreviewInfo::Video { .. }),
                        ..
                    }
                );
            let autoplay = !picture && self.preview.autoplay_matches();
            let asked = if autoplay {
                self.preview.autoplay.take().is_some_and(|wish| wish.asked)
            } else {
                false
            };
            if asked && matches!(result.media, Some(Media::Opened(_) | Media::Pinned)) {
                self.preview.media.take_up();
            }
            match result.media {
                Some(Media::Opened(session)) => {
                    let play = autoplay || self.prefs.player.autoplay;
                    self.show_media(session, play, window, cx);
                }
                Some(Media::Pinned) if !self.show_pinned(autoplay, window, cx) => {
                    // The pin moved on while this was on its way.
                    self.cancel_pending_preview();
                    self.preview.phase = PreviewPhase::Queued;
                    return;
                }
                Some(Media::Pinned | Media::NoPoster | Media::NoPlayer) | None => {}
            }
            // The side the page that came was asked at, which the next
            // pages keep if none was shown before.
            if let Some(side) = result.page_side {
                self.preview.reader.shown_side = side;
                self.preview.page_side.get_or_insert(side);
            }
            opened = result.session.is_some();
            // The page a document opened at is its worker's to say: the one
            // it was left at (`App::left_at`).
            if self.preview.reader.session.is_none()
                && let PreviewContent::Image {
                    detail: Some(PreviewInfo::Document { page, .. }),
                    ..
                } = &result.content
            {
                self.preview.page = *page;
            }
            if let Some(session) = result.session {
                self.reader_opened(session, cx);
            } else if self.preview.reader.session.is_none()
                && matches!(
                    result.content,
                    PreviewContent::Image {
                        detail: Some(PreviewInfo::Document { .. }),
                        ..
                    }
                )
            {
                // Pages drawn without a reader (`pdftoppm`, where no worker
                // is installed) are asked for one at a time: no column.
                self.preview.reader.scroll.continuous = false;
            }
            if matches!(result.content, PreviewContent::Image { .. }) {
                self.preview
                    .image_focus
                    .get_or_insert_with(|| cx.focus_handle());
            }
            self.preview.reader.selection = None;
            self.preview.reader.selection_page = None;
            self.preview.reader.down = None;
        }
        if let PreviewContent::Image {
            detail: Some(detail),
            ..
        } = &result.content
        {
            match detail {
                PreviewInfo::Document { page, .. } => {
                    self.preview.page = *page;
                    if std::mem::take(&mut self.preview.reader.scroll.bottom_on_load) {
                        self.preview.reader.scroll.single.scroll_to_bottom();
                    }
                }
                PreviewInfo::Video { seconds, .. } => self.preview.seconds = Some(*seconds),
                PreviewInfo::Picture { .. } => {}
            }
        }
        if let PreviewContent::Error(error) = &result.content
            && let Some(PreviewContent::Image {
                detail: Some(PreviewInfo::Document { page, .. }),
                ..
            }) = &self.preview.content
        {
            // Keep the last usable page and its controls on a failed turn.
            self.preview.page = *page;
            self.preview.phase = PreviewPhase::Idle;
            self.set_status(error.clone(), true, cx);
            return;
        }
        // Opening a player replaces nothing with a generic card while its
        // paused pipeline warms up; its poster stands for it until Play or
        // a seek.
        let poster = matches!(
            &result.content,
            PreviewContent::Image {
                detail: Some(PreviewInfo::Video { .. }),
                ..
            }
        ) && self.preview.media.accept_poster();
        // A track's thumbnail stands for its cover until the poster's.
        let thumbnail = self.preview.content.is_none()
            && matches!(result.content, PreviewContent::Image { detail: None, .. });
        // What another way of looking showed (the bytes, until the track
        // they were of comes back) is never the player's picture.
        let looked_otherwise = matches!(self.preview.content, Some(PreviewContent::Inspection(_)));
        if self.preview.media.session.is_none() || poster || thumbnail || looked_otherwise {
            self.replace_preview_content(Some(result.content), window, cx);
            // Read a page at a time, the page is kept and the next read
            // ahead (`keep_shown_page`).
            self.keep_shown_page(window, cx);
        }
        // The film's picture is still to come (`Shell::film_waited`).
        self.preview.phase = if result.complete && !film {
            PreviewPhase::Idle
        } else {
            PreviewPhase::Loading
        };
        self.fullscreen_arrived(window, cx);
        self.arm_settle(window, cx);
        self.read_ahead_next(window, cx);
        // A book laid out at a size changed since it was asked (ADR-117).
        if opened {
            self.follow_book_size(window, cx);
        }
    }

    /// Read ahead what the next step shows, once the entry shown has
    /// arrived (the two never wait for each other's decode): on the whole
    /// screen the next picture the way the last step went; in the panel and
    /// in peek the next entry of a walk (`Walk`). Either fitted in the room
    /// the content's area is laid out with for the preview shown, the
    /// screen's or the panel's (ADR-146), waited for on the worker
    /// (`Area::room_for`). Nothing to read ahead, or `reading.read_ahead`
    /// off, lets what was read go.
    pub(crate) fn read_ahead_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = if !self.prefs.read_ahead {
            None
        } else if self.preview.fullscreen.is_some() {
            self.fullscreen_ahead()
        } else if self.preview.pane() == Some(self.pane) {
            self.preview.walk.next(self.pane, &self.ui().list.sorted)
        } else {
            None
        };
        match next {
            None => self.let_ahead_go(window, cx),
            Some(id) if self.preview.phase == PreviewPhase::Idle => {
                self.read_ahead(id, window, cx);
            }
            Some(_) => {}
        }
    }

    /// A player opened for the shown file.
    fn show_media(
        &mut self,
        session: Arc<dyn skwir_core::media::MediaSession>,
        play: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Opened while the window is not shown: no frames until it is.
        if !self.preview.window_shown {
            let _ = session.control(skwir_core::media::Control::Frames(false));
        }
        self.preview.media.session = Some(session);
        self.preview.media.settle();
        // A film or a track kept and shown again: its player takes up
        // where it stood, its still standing for it until it plays
        // (`MediaState::rest`).
        if let Some(at) = self.preview.play_from.take().filter(|at| *at > 0.)
            && let Some(session) = &self.preview.media.session
            && session
                .control(skwir_core::media::Control::Seek(at))
                .is_ok()
        {
            self.preview.media.state.position = at;
        }
        let focus = cx.focus_handle();
        // Not from a container's list of members (an archive's), whose
        // arrows go on through them; but to pause what was asked to play.
        if self.preview.peek
            && (self.preview.media.is_taken_up() || !self.container_has_keyboard(window, cx))
            && self
                .preview
                .peek_focus
                .as_ref()
                .is_some_and(|f| f.contains_focused(window, cx))
        {
            window.focus(&focus, cx);
        }
        self.preview.media.focus = Some(focus);
        // Taken up where a plan took it (ADR-136), playing or paused.
        if self.panel_resume(play, cx) {
            self.media_send(skwir_core::media::Control::Play(true), cx);
        }
    }

    /// The pinned track selected again: the panel shows the session that is
    /// playing, not a second one beside it, with its state and its frames as
    /// they are and no poster to wait behind. Its picture comes from the pin
    /// (the cover, a film's last frame) until the session sends another.
    /// False when the pin is no longer this file.
    fn show_pinned(&mut self, play: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let playing = self.preview.playing_path();
        let Some(pinned) = self
            .player
            .pinned
            .as_ref()
            .filter(|pinned| Some(&pinned.path) == playing.as_ref())
        else {
            return false;
        };
        let session = Arc::clone(&pinned.session);
        // A film's frame, a film (`media::film_frame`); a track's cover as
        // the player keeps it, a picture.
        let picture =
            match (&pinned.frame, &pinned.cover) {
                (Some((image, width, height)), _) if pinned.video => Some(
                    crate::media::film_frame(Arc::clone(image), *width, *height, &pinned.state),
                ),
                (_, Some(cover)) if !pinned.video => {
                    let size = cover.size(0);
                    Some(PreviewContent::Image {
                        image: Arc::clone(cover),
                        width: u32::try_from(size.width.0).unwrap_or(0),
                        height: u32::try_from(size.height.0).unwrap_or(0),
                        detail: None,
                        document: None,
                        facts: Vec::new(),
                        pixels: Pixels::Own,
                        ink: None,
                    })
                }
                _ => None,
            };
        self.preview.media.state = pinned.state.clone();
        self.preview.media.show_live();
        if let Some(picture) = picture {
            self.replace_preview_content(Some(picture), window, cx);
        }
        self.show_media(session, play, window, cx);
        true
    }

    /// Ask a worker for the preview of what the panel shows now.
    /// `reading`: the size a book laid out into pages is at, unless one
    /// was chosen for it.
    fn preview_request(
        &mut self,
        key: &PreviewKey,
        version: &Version,
        entry: &skwir_core::Entry,
        book: f32,
    ) {
        let cancel = self.app.lifetime().child();
        self.preview.cancel = Some(cancel.clone());
        self.preview.phase = PreviewPhase::Loading;
        let generation = self.preview.generation;
        if let Some(name) = key.path.file_name() {
            crate::frames::asked(&name.to_string_lossy());
        }
        // What is read: a link's target, named by its own path.
        let Some(content) = key.content.clone() else {
            // Nothing is: a link that leads nowhere says so, not as the
            // error opening its missing target gives; a pipe, a socket or a
            // device is what the header and Properties say, and never opened
            // (a pipe waits for a writer, a device may act).
            let content = if entry.is_broken_link() {
                PreviewContent::Error(words!(
                    preview_broken_link = "Nothing is at the link's target",
                    note = "The preview of a link whose target is gone."
                ))
            } else {
                PreviewContent::Generic
            };
            let _ = self.preview.tx.send(PreviewResult {
                generation,
                content,
                complete: true,
                session: None,
                media: None,
                sniffed: None,
                placeholder: false,
                closed_links: None,
                picture_source: None,
                page_side: None,
            });
            (self.waker())();
            return;
        };
        // What is read of the file, shared by every step (ADR-101).
        let held = self.preview.held_for(
            &content,
            version.modified,
            self.preview.inspection.request.whole,
            members(&self.app),
        );
        // A book laid out into pages is at the size chosen for it, else at
        // Reading's (ADR-117); what a request that opens it asks is what it
        // is laid out at, a page turned keeping its session's.
        if self.preview.reader.session.is_none() {
            self.preview.laid_out_at = Some(book);
        }
        let request = PreviewRequest {
            entry: content,
            mime: self.preview.info.mime.clone(),
            page: self.preview.page,
            seconds: self.preview.seconds,
            max_side: IMAGE_MAX_SIDE,
            text_size: Some(book),
            fit: None,
            held,
        };
        // The other ways of looking at the entry, once an entry, beside its
        // preview: a repository looked for on a slow server never holds
        // its README back.
        if self.preview.ways_for.as_ref() != Some(key) {
            self.preview.ways_for = Some(key.clone());
            self.preview.ways.clear();
            if let Some(cancel) = self.preview.ways_cancel.take() {
                cancel.cancel();
            }
            let cancel = self.app.lifetime().child();
            self.preview.ways_cancel = Some(cancel.clone());
            self.preview.ways_asked += 1;
            let (previews, asked, folder) = (
                Arc::clone(&self.app.previews),
                request.clone(),
                entry.is_dir(),
            );
            let (tx, serial, wake) = (
                self.preview.ways_tx.clone(),
                self.preview.ways_asked,
                self.waker(),
            );
            self.app.scheduler.spawn_reading(
                skwir_core::fs::reach::Reads::content(&asked.entry),
                Priority::Visible,
                "preview-ways",
                cancel.clone(),
                move || {
                    let ways = previews.ways(&asked, folder, &cancel);
                    if !cancel.is_cancelled() && !ways.is_empty() && tx.send((serial, ways)).is_ok()
                    {
                        wake();
                    }
                },
            );
        }
        // The way of looking chosen for folders, which the worker asks
        // whether it looks at this one (`folder_way`).
        let folder_way = self
            .preview
            .folder_way
            .clone()
            .filter(|_| entry.is_dir() && self.preview.previews());
        // A member is written out by the provider that showed its container:
        // a way of looking is chosen by name, never by the file's type.
        let container_provider = self
            .preview
            .kept_container()
            .and_then(|parked| parked.display.origin.as_ref())
            .and_then(|origin| origin.1.provider.clone());
        let mut inspection = self.preview.inspection.request.clone();
        // A window that draws meshes turns a model (ADR-067).
        inspection.meshes = self.draws_meshes;
        inspection.diagrams = version.diagrams.clone();
        self.preview.asked.clone_from(&inspection);
        let source_types = self.preview.source_types.clone();
        let turned_types = self.preview.turned_types.clone();
        let tx = self.preview.tx.clone();
        let typed_tx = self.preview.typed_tx.clone();
        let nested = self.preview.nested.last().cloned();
        let descend = self.preview.descend.clone();
        let nested_tx = self.preview.nested_tx.clone();
        let stand_in_tx = self.preview.stand_in_tx.clone();
        let app = Arc::clone(&self.app);
        let members = members(&self.app);
        let previews = Arc::clone(&self.app.previews);
        let accepts = self.media_accepts;
        let wake = self.waker();
        let is_dir = entry.is_dir();
        // What is to stand for a folder (`stand_ins_wanted`), looked for as
        // the folder is first read, and again once it changed (a refresh,
        // the file shown standing for it): never for a page turned, a find,
        // another way of looking at the file, which read the one found.
        let wanted = self.stand_ins_wanted().filter(|_| is_dir);
        self.preview.stand_in_asked.clone_from(&wanted);
        let seek = wanted.filter(|_| {
            descend.is_none()
                && match self.preview.nested.as_slice() {
                    [] => true,
                    [shown] => shown.stands_for.is_some() && self.preview.refresh,
                    _ => false,
                }
        });
        // The file's own name, while its type is not settled: the worker
        // reads the bytes to settle it, once.
        let unsettled = (!is_dir && self.preview.info.typing != Typing::Settled)
            .then(|| entry.type_name().to_owned());
        let session = self.preview.reader.session.clone();
        let picture_side = self.preview.picture_side;
        // Decoded at its side: the walk stopped on it (`settle_picture`).
        let exact = self.preview.exact;
        // A film's picture is asked to fit the box it is shown in, or at
        // the side a zoom or the whole screen asked for (`sharpen_picture`).
        let media_box = self.preview.media_box;
        let media_side = media_box.0.max(media_box.1).max(picture_side);
        let media_fit = (picture_side == 0).then_some(media_box);
        // A document's page is rendered at the side pages are shown at, or
        // before any was, at the side the content's area says; whole, as
        // much as a page of its shape may hold (`whole_side`, ADR-147),
        // what shows past that drawn apart.
        let page_side = self.preview.page_side.map(|side| {
            self.preview
                .reader
                .scroll
                .whole_side(self.preview.page, side)
        });
        let area = Arc::clone(&self.preview.area);
        // A folder's is the file standing for it, known on the worker.
        let open_document = !self.preview.reader.tried;
        let lifetime = self.preview.reader.lifetime.clone();
        let media_lifetime = self.preview.media.lifetime();
        // A film or a track kept and shown again: its picture drawn, its
        // player alone is opened again (`Shell::take_kept`).
        let player_again = self.preview.play_from.is_some() && self.preview.content.is_some();
        // Never a second player for one file: the pinned track is shown
        // with the session that plays it.
        let pinned = self
            .player
            .pinned
            .as_ref()
            .map(|pinned| pinned.path.clone());
        // The pinned track is known by the path the pane shows (a link's);
        // everything else reads what the request names.
        let shown = key.path.clone();
        // The version read: what a kept thumbnail is checked against.
        let (mut path, modified, code) = (
            request.entry.path.clone(),
            version.modified,
            version.code.clone(),
        );
        // A desktop thumbnail represents the file, not the requested page or
        // timestamp. Only use it before this file has any preview content.
        let show_thumbnail = !is_dir && self.preview.content.is_none();
        // A document opens where it was left: asked of a file come to, at no
        // page of its own (a hit's, one turned to, a member's).
        let resumes = (open_document
            && !is_dir
            && request.page == 1
            && self.preview.nested.is_empty()
            && skwir_core::fields::Matched::of(&entry.metadata)
                .is_none_or(|matched| !matched.kind.is_page()))
        .then(|| (self.app.weak(), entry.clone()));
        // A remote's file is read in its lane (ADR-077).
        let reads = skwir_core::fs::reach::Reads::content(&request.entry);
        self.app.scheduler.spawn_reading(
            reads,
            Priority::Visible,
            "preview",
            cancel.clone(),
            move || {
                // What the bytes said, once they were asked.
                let sniffed = std::cell::RefCell::new(None::<String>);
                // Why the links of what is shown are closed, if they are.
                let closed_links = std::cell::RefCell::new(None::<Words>);
                // The type a picture written as text offers its Source by.
                let picture_source = std::cell::RefCell::new(None::<String>);
                // The side a document's page was asked at.
                let asked_side = std::cell::Cell::new(None::<u32>);
                // Every reply goes this one way: nothing after a cancel, and
                // the UI woken after each.
                let send = |content: PreviewContent,
                            complete: bool,
                            session: Option<Arc<dyn skwir_core::document::DocumentSession>>,
                            media: Option<Media>| {
                    if !cancel.is_cancelled() {
                        let _ = tx.send(PreviewResult {
                            generation,
                            content,
                            complete,
                            session,
                            media,
                            sniffed: sniffed.borrow().clone(),
                            placeholder: false,
                            closed_links: closed_links.borrow().clone(),
                            picture_source: picture_source.borrow().clone(),
                            page_side: asked_side.get(),
                        });
                        wake();
                    }
                };
                let fail = |error: anyhow::Error| send(failure_content(error), true, None, None);
                // What is previewed: the entry, or the member of it the panel
                // went down into. Everything below treats it as any file.
                let mut request = request;
                // Whether the entry itself is shown, not a member of it.
                let mut own = nested.is_none() && descend.is_none();
                let source = |member: &Nested, request: &mut PreviewRequest, path: &mut PathBuf| {
                    request.retarget(member.entry.clone(), member.mime.clone());
                    path.clone_from(&member.path);
                };
                // A way of looking chosen for folders that looks at this one
                // (its history) is shown in its README's or count's place.
                let mut is_dir = is_dir;
                if own
                    && let Some(way) = folder_way
                        .as_deref()
                        .filter(|way| is_dir && previews.offers(&request, way))
                {
                    inspection.provider = Some(way.to_owned());
                    return match previews.inspect(&request, &inspection, &cancel) {
                        Ok(Some(data)) => send(
                            inspected(data, &code, &request, &inspection, None, &request),
                            true,
                            None,
                            None,
                        ),
                        Ok(None) => send(PreviewContent::Generic, true, None, None),
                        Err(error) => fail(error),
                    };
                }
                // A folder is read for what it holds and, in the same pass,
                // the files that may stand for it: the first a preview shows,
                // in the names' order, is previewed from here on as the file
                // it is; one that holds none is counted.
                if let Some(names) = seek.as_ref().filter(|_| is_dir) {
                    let folder = match read_folder(&path, Some(names), &cancel) {
                        Ok(folder) => folder,
                        Err(error) => {
                            return send(
                                PreviewContent::Error(Words::of_error(error.into())),
                                true,
                                None,
                                None,
                            );
                        }
                    };
                    let counted = PreviewContent::Dir {
                        items: folder.holds.items,
                        folders: folder.holds.folders,
                    };
                    // The folder's files: the folders on the way named once.
                    let met = skwir_core::fs::reach::Met::default();
                    let unasked = |file: &Path| reads_unasked(&app, file, &met);
                    let Some(member) =
                        first_shown(folder, &previews, &mut request, &unasked, &cancel)
                    else {
                        return send(counted, true, None, None);
                    };
                    follow_stand_in(&member, stand_in_tx, wake.clone());
                    path.clone_from(&member.path);
                    let _ = nested_tx.send((generation, member));
                    (own, is_dir) = (false, false);
                } else if let Some(member) = &nested {
                    source(member, &mut request, &mut path);
                    // Only files are gone into: a folder's is what stands
                    // for it.
                    is_dir = false;
                }
                if let Some(target) = descend {
                    // By the provider that showed the container: one chosen
                    // by name (a history) is not the type's.
                    let mut view = inspection.clone();
                    if container_provider.is_some() {
                        view.provider.clone_from(&container_provider);
                    }
                    match extract_member(&previews, &request, &view, &target, &members, &cancel) {
                        Ok(Some(member)) => {
                            source(&member, &mut request, &mut path);
                            let _ = nested_tx.send((generation, member));
                            // A folder's member (a commit's patch) is a file.
                            is_dir = false;
                        }
                        // Not a file here: the provider shows the target itself.
                        Ok(None) => inspection.target = Some(target),
                        Err(error) => return fail(error),
                    }
                }
                // A name that says nothing (`settings.cfg`, `README`) is not
                // a binary file, and one several types claim (`*.ogg`) is not
                // yet any of them: the bytes are asked, here on the worker,
                // before any provider is. From here on an
                // `application/octet-stream` request means binary bytes. A
                // member went down into was identified when extracted.
                if !is_dir && (request.mime.is_none() || (own && unsettled.is_some())) {
                    // Said at once, not with the preview: what waits for
                    // the type (a source's rows) need not wait for it to
                    // be drawn. And said if it cannot be typed, or it would
                    // wait for good.
                    let say = |mime: Option<String>| {
                        if !cancel.is_cancelled() && typed_tx.send((generation, mime)).is_ok() {
                            wake();
                        }
                    };
                    let held = match request.held() {
                        Ok(held) => held,
                        Err(error) => {
                            say(None);
                            return fail(error.into());
                        }
                    };
                    request.mime = match unsettled.as_deref().filter(|_| own) {
                        Some(name) => skwir_platform::mime::identify(name, &held),
                        None => skwir_platform::mime::by_content(&held),
                    }
                    .map(|m| m.to_string());
                    sniffed.replace(request.mime.clone());
                    say(request.mime.clone());
                }
                // A film or a track kept and shown again: its picture is
                // drawn already, and only its player, let go while it was
                // kept, is opened again.
                if player_again && !is_dir && previews.media(&request) {
                    if pinned.as_ref() == Some(if own { &shown } else { &path }) {
                        return send(PreviewContent::Generic, true, None, Some(Media::Pinned));
                    }
                    let media = match previews.open_media(&request, accepts, &media_lifetime, wake.clone())
                    {
                        Ok(Some(media)) => Media::Opened(media),
                        Ok(None) => Media::NoPlayer,
                        Err(error) => {
                            tracing::debug!(%error, "opening a kept film's player again");
                            Media::NoPlayer
                        }
                    };
                    return send(PreviewContent::Generic, true, None, Some(media));
                }
                // A type shown as its source opens on it (`SourceTypes`):
                // the file's own type, settled now, before a plugin from
                // outside converts it. Another way of looking at it chosen
                // (bytes) stands.
                let typed = request
                    .mime
                    .as_deref()
                    .filter(|_| !is_dir && inspection.provider.is_none())
                    .map(SourceTypes::key);
                let mut remembered = typed
                    .as_deref()
                    .is_some_and(|typed| source_types.shown(typed));
                if typed.is_some() {
                    inspection.source = remembered;
                }
                // A model is turned or shown by its picture as its type was
                // last (`TurnedTypes`), unless chosen for this file.
                if inspection.turned.is_none() {
                    inspection.turned = typed
                        .as_deref()
                        .and_then(|typed| turned_types.choice(typed));
                }
                // The file's own: what its source and its bytes are read
                // from, whatever a plugin from outside converts it to.
                let own_request = request.clone();
                // Asked again, once, without the source its type asked for,
                // when this file has none.
                if !is_dir {
                    loop {
                        // A file a plugin from outside shows as another
                        // (ADR-047): that one, previewed from here on by
                        // whatever shows its type (the reader, the player, a
                        // picture, an inspection), once. Its bytes and its
                        // source stay the file's own.
                        let mut failed = None;
                        if inspection.provider.is_none() && !inspection.source {
                            match previews.converted(&request, &cancel) {
                                Ok(Some(made)) => {
                                    let Some(entry) = EntryRef::from_path(&made.path) else {
                                        return fail(anyhow::Error::from(words!(
                                            preview_converted_gone = "The converted file is gone",
                                            note = "Why a preview shows nothing: the file made of it to show it (a document converted) was removed."
                                        )));
                                    };
                                    request.retarget(entry, made.mime);
                                    path = made.path;
                                    closed_links.replace(made.closed_links);
                                }
                                Ok(None) => {}
                                // A conversion that failed is a presentation
                                // that failed.
                                Err(error) => {
                                    failed = Some(
                                        source_instead(&inspection, &own_request, error, &cancel)
                                            .map(Some),
                                    );
                                }
                            }
                        }
                        let shown = failed.unwrap_or_else(|| {
                            inspect_shown(
                                &previews,
                                &request,
                                &mut inspection,
                                &own_request,
                                remembered,
                                &cancel,
                            )
                        });
                        match shown {
                            Ok(Some(data)) => {
                                let display = inspected(
                                    data,
                                    &code,
                                    &request,
                                    &inspection,
                                    typed,
                                    &own_request,
                                );
                                return send(display, true, None, None);
                            }
                            Err(error) => return fail(error),
                            Ok(None) if remembered && !inspection.source => remembered = false,
                            Ok(None) => break,
                        }
                    }
                }
                // Reuse only a thumbnail kept already as initial feedback:
                // what the thumbnails' caches hold (the desktop's on Linux,
                // Skwir's own elsewhere), nothing made for it.
                // Where it was left: never its cover before that page.
                let left = resumes
                    .and_then(|(app, entry)| app.upgrade()?.left_at(&entry, &shown));
                if let Some(left) = left {
                    request.page = left.page;
                }
                if show_thumbnail && left.is_none() {
                    use skwir_core::thumbs::{ThumbRequest, ThumbSize};
                    let thumb = ThumbRequest {
                        entry: request.entry.clone(),
                        mime: request.mime.clone().map(Into::into),
                        mtime: modified,
                        size: ThumbSize::Large,
                    };
                    if let Some(image) = app.thumbnails.cached(&thumb, &cancel)
                        && let Some(render) = crate::thumbs::to_render_image(&image)
                    {
                        // An image's thumbnail stands at the image's own
                        // size, read from its header: when the preview comes,
                        // only its sharpness changes. Any other keeps only
                        // its proportions and stands as large as a preview
                        // may be, filling the panel as a film or a page will.
                        let own = request
                            .mime
                            .as_deref()
                            .filter(|mime| mime.starts_with("image/"))
                            .and_then(|mime| image_size(&request.held().ok()?, mime, &cancel))
                            .unwrap_or_else(|| {
                                let scale = f64::from(IMAGE_MAX_SIDE)
                                    / f64::from(image.width.max(image.height).max(1));
                                let side = |length: u32| {
                                    ((f64::from(length) * scale).round() as u32).max(1)
                                };
                                (side(image.width), side(image.height))
                            });
                        // A track's thumbnail is its cover: it stands in
                        // as the track's picture, in the figure its player
                        // draws (`Shell::shows_player`), not as a picture
                        // the figure then replaces.
                        let track = request
                            .mime
                            .as_deref()
                            .is_some_and(|mime| mime.starts_with("audio/"))
                            && previews.media(&request);
                        let content = PreviewContent::Image {
                            image: render,
                            width: own.0,
                            height: own.1,
                            detail: track.then_some(PreviewInfo::Video {
                                seconds: 0.,
                                duration: None,
                                size: None,
                            }),
                            document: None,
                            facts: Vec::new(),
                            pixels: Pixels::Own,
                            ink: crate::backdrop::ink(&image.rgba),
                        };
                        if !cancel.is_cancelled() {
                            let _ = tx.send(PreviewResult {
                                generation,
                                content,
                                complete: false,
                                session: None,
                                media: None,
                                sniffed: None,
                                placeholder: true,
                                closed_links: None,
                                picture_source: None,
                                page_side: None,
                            });
                            wake();
                        }
                    }
                }
                if !is_dir && pinned.as_ref() == Some(if own { &shown } else { &path }) {
                    return send(PreviewContent::Generic, true, None, Some(Media::Pinned));
                }
                // A presentation that fails from here on, of a file that is
                // text, leaves its source (`source_instead`).
                let instead = |error: anyhow::Error| {
                    source_instead(&inspection, &own_request, error, &cancel).map(|data| {
                        inspected(
                            data,
                            &code,
                            &request,
                            &inspection,
                            typed.clone(),
                            &own_request,
                        )
                    })
                };
                let failed = |error: anyhow::Error| match instead(error) {
                    Ok(content) => send(content, true, None, None),
                    Err(error) => fail(error),
                };
                // A film or a track (provider registration owns media
                // recognition, container types included): its picture is
                // read while its player opens, and each is shown as it
                // comes, so neither waits for the other. Without a player
                // (Still frames, no GStreamer) the picture is the preview.
                if previews.media(&request) {
                    let mut asked = request.clone();
                    asked.max_side = media_side;
                    asked.fit = media_fit;
                    // The picture goes with the request (Play, Seek, another
                    // file), and with a player that failed to open.
                    let picture_cancel = cancel.child();
                    let sniffed_now = sniffed.borrow().clone();
                    return std::thread::scope(|scope| {
                        let picture = scope.spawn(|| {
                            match media_picture(&previews, &asked, &picture_cancel) {
                                Ok(content) => {
                                    if !cancel.is_cancelled() {
                                        let _ = tx.send(PreviewResult {
                                            generation,
                                            content,
                                            complete: true,
                                            session: None,
                                            media: None,
                                            sniffed: sniffed_now,
                                            placeholder: false,
                                            closed_links: None,
                                            picture_source: None,
                                            page_side: None,
                                        });
                                        wake();
                                    }
                                    None
                                }
                                Err(error) => Some(error),
                            }
                        });
                        let opened =
                            match previews.open_media(&request, accepts, &media_lifetime, wake.clone()) {
                                Ok(Some(media)) => {
                                    send(
                                        PreviewContent::Generic,
                                        true,
                                        None,
                                        Some(Media::Opened(media)),
                                    );
                                    true
                                }
                                Ok(None) => false,
                                Err(error) => {
                                    picture_cancel.cancel();
                                    let _ = picture.join();
                                    return failed(error);
                                }
                            };
                        let unshown = picture.join().unwrap_or_else(|_| {
                            Some(anyhow::Error::from(words!(
                                preview_picture_reader_failed = "the picture's reader failed",
                                note = "Why a film's or a track's picture is not shown: what read it stopped unexpectedly."
                            )))
                        });
                        // What did not come is said after what did: a poster
                        // missing after its player, a player after its picture.
                        match (opened, unshown) {
                            (true, None) => {}
                            (true, Some(_)) => {
                                send(PreviewContent::Generic, true, None, Some(Media::NoPoster));
                            }
                            (false, None) => {
                                send(PreviewContent::Generic, true, None, Some(Media::NoPlayer));
                            }
                            (false, Some(error)) => send(failure_content(error), true, None, None),
                        }
                    });
                }
                let reused = session.is_some();
                let reader = if let Some(session) = session {
                    Ok(Some(session))
                } else if open_document && !is_dir {
                    previews.open_document(&request, &lifetime)
                } else {
                    Ok(None)
                };
                match reader {
                    Ok(Some(session)) => {
                        closed_links.replace(session.closed_links().cloned());
                        // As far into it as it was left, now that its pages
                        // are counted.
                        let page = left.map_or(request.page, |left| {
                            left.page_of(crate::reader::page_count(session.as_ref()))
                        });
                        // Before any page was shown, the side the content's
                        // area says, laid out for this preview meanwhile,
                        // as much as a page whole may hold there, its shape
                        // not known yet (`whole_side`, ADR-147).
                        let side = page_side.unwrap_or_else(|| {
                            skwir_core::document::held_side(
                                1.,
                                std::f32::consts::SQRT_2,
                                area.side(generation, &cancel),
                            )
                        });
                        // A document opening, before its page: the page
                        // drawn small, kept aside as the thumbnail is, to
                        // stand in for it once the wait has lasted. One
                        // quick to draw never shows it. Only where drawing
                        // small is much quicker: a comic's page decoded
                        // twice comes later, not sooner.
                        let small = crate::reader_scroll::draft_side(side)
                            .filter(|_| show_thumbnail && !reused && session.draws_small_quickly());
                        let draft = small
                            .and_then(|small| session.render(page, small, &cancel).ok())
                            .and_then(|draft| {
                                let (width, height) = (draft.width, draft.height);
                                let image = crate::thumbs::page_image(
                                    width,
                                    height,
                                    draft.pixels,
                                    draft.order,
                                )?;
                                Some(PreviewContent::Image {
                                    image,
                                    width,
                                    height,
                                    detail: None,
                                    document: None,
                                    facts: Vec::new(),
                                    pixels: Pixels::Own,
                                    ink: None,
                                })
                            });
                        if let Some(content) = draft
                            && !cancel.is_cancelled()
                        {
                            let _ = tx.send(PreviewResult {
                                generation,
                                content,
                                complete: false,
                                session: None,
                                media: None,
                                sniffed: None,
                                placeholder: true,
                                closed_links: None,
                                picture_source: None,
                                // A page, drawn where the page will be.
                                page_side: small,
                            });
                            wake();
                        }
                        asked_side.set(Some(side));
                        let rendered =
                            session
                                .render(page, side, &cancel)
                                .and_then(|page| {
                                    let image = crate::thumbs::page_image(
                                        page.width,
                                        page.height,
                                        page.pixels,
                                        page.order,
                                    )
                                    .ok_or_else(|| {
                                        anyhow::Error::from(words!(
                                            reader_invalid_bitmap = "invalid document bitmap",
                                            note = "Drawn in place of a document's page whose picture the reader gave cannot be shown."
                                        ))
                                    })?;
                                    Ok(PreviewContent::Image {
                                        image,
                                        width: page.width,
                                        height: page.height,
                                        detail: Some(PreviewInfo::Document {
                                            page: page.content.page,
                                            pages: crate::reader::page_count(session.as_ref()),
                                        }),
                                        document: Some(Arc::new(
                                            crate::elements::document::Page::new(page.content),
                                        )),
                                        facts: Vec::new(),
                                        pixels: Pixels::Own,
                                        ink: None,
                                    })
                                });
                        // A document opened that shows no page failed as a
                        // presentation; a page turned to that fails is said
                        // over the last one (`preview_arrived`).
                        let error = match rendered {
                            Ok(content) => return send(content, true, Some(session), None),
                            Err(error) if reused => error,
                            Err(error) => match instead(error) {
                                Ok(content) => return send(content, true, None, None),
                                Err(error) => error,
                            },
                        };
                        return send(failure_content(error), true, Some(session), None);
                    }
                    Err(error) => return failed(error),
                    Ok(None) => {}
                }
                let result = if is_dir {
                    Ok(None)
                } else {
                    previews.render(&request, &cancel)
                };
                let content = match result {
                    Ok(Some(preview)) => provided(preview, &request),
                    Ok(None) => compute(
                        &request,
                        &path,
                        is_dir,
                        request.mime.as_deref(),
                        &code,
                        // The side a zoom asked, else the room the area is
                        // laid out with for this preview (the frame after
                        // the step, never what the file before drew),
                        // asked only of a picture.
                        &|| {
                            if picture_side > 0 {
                                Some(Cover::Side(picture_side))
                            } else if exact {
                                area.room_for(generation, &cancel).map(Cover::Fit)
                            } else {
                                area.room_for(generation, &cancel).map(Cover::Quick)
                            }
                        },
                        // What stands for a picture while it is decoded,
                        // kept aside as the desktop's thumbnail is: only
                        // before anything of the file is shown, never for a
                        // picture decoded again where it is (settled,
                        // sharpened), which stands for itself.
                        show_thumbnail.then_some(&|content: PreviewContent| {
                            if !cancel.is_cancelled() {
                                let _ = tx.send(PreviewResult {
                                    generation,
                                    content,
                                    complete: false,
                                    session: None,
                                    media: None,
                                    sniffed: None,
                                    placeholder: true,
                                    closed_links: None,
                                    picture_source: None,
                                    page_side: None,
                                });
                                wake();
                            }
                        }),
                        Bounds::of(&inspection),
                        &cancel,
                    ),
                    Err(e) => failure_content(e),
                };
                let content = match content {
                    // A picture the panel failed to decode itself (a photo
                    // the system's decoder refused in the HEIF helper,
                    // which decoded a sample of its kind), drawn as one it
                    // does not decode is, where a provider draws it
                    // (ADR-174); else what the failure says.
                    PreviewContent::Error(error)
                        if !is_dir && !cancel.is_cancelled() && own_picture(&request) =>
                    {
                        match previews.instead_of_own(&request, &cancel) {
                            Ok(Some(preview)) => provided(preview, &request),
                            Ok(None) => PreviewContent::Error(error),
                            Err(drawn) => {
                                tracing::debug!("a picture not drawn instead: {drawn:#}");
                                PreviewContent::Error(error)
                            }
                        }
                    }
                    content => content,
                };
                let content = match content {
                    // A picture not drawn, written as text (an SVG): its
                    // source, as for any presentation, offering Full
                    // preview when its size alone kept it from being drawn.
                    PreviewContent::Error(error) if !is_dir => {
                        instead(anyhow::Error::from(error)).unwrap_or_else(failure_content)
                    }
                    PreviewContent::TooLarge(error) if !is_dir => {
                        instead(TooLarge(error).into()).unwrap_or_else(failure_content)
                    }
                    // A picture written as text offers its source.
                    PreviewContent::Image { detail: None, .. } => {
                        picture_source.replace(
                            typed
                                .as_deref()
                                .filter(|typed| picture_written(typed, &own_request))
                                .map(str::to_owned),
                        );
                        content
                    }
                    content => content,
                };
                send(content, true, None, None);
            },
        );
    }

    /// Read ahead picture `id` of the pane the panel previews, for the step
    /// taken next (`read_ahead_next`): decoded on a worker as the panel's
    /// request would decode it, fitted in the room the content's area is
    /// laid out with for the preview shown (`Area::room_for`), and shown at
    /// once when stepped to (`take_ahead`). Only a picture skwir decodes
    /// itself, whose type its name settles: a file a provider shows (by
    /// another program, as pages, as a film) is never opened before it is
    /// asked for. One at most; another lets the last go. It is the pane's:
    /// the pane showing another location stops it.
    pub(crate) fn read_ahead(&mut self, id: EntryId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.preview.pane() else {
            return;
        };
        let code = cx.global::<Theme>().code.clone();
        let diagrams = cx.global::<Theme>().diagrams.clone();
        let shown = {
            let ws = self.app.workspace.read();
            ws.pane(pane).and_then(|p| {
                shown_entry(p, pane, id, self.app.previews.revision(), &code, &diagrams)
                    .map(|shown| (shown, p.location_lifetime()))
            })
        };
        let Some(((key, version, entry), cancel)) = shown else {
            return self.let_ahead_go(window, cx);
        };
        // Its type as the panel would take it, settled by the name alone
        // (`sync_preview`): bytes to read first are the request's to read.
        let mime = skwir_platform::mime::of_entry(&entry);
        let (room, place) = (self.preview.area.last_room(), self.preview.area.place());
        if self.preview.ahead.as_ref().is_some_and(|ahead| {
            ahead.key == key && !ahead.version.rewritten(&version) && ahead.fits(room, place)
        }) {
            return;
        }
        self.let_ahead_go(window, cx);
        // Shown before and kept: shown from there (`take_kept`).
        if self.preview.kept.iter().any(|(kept_key, kept)| {
            *kept_key == key
                && kept
                    .back
                    .version
                    .as_ref()
                    .is_some_and(|before| !before.rewritten(&version))
        }) {
            return;
        }
        let settled = !matches!(entry.typed(), skwir_core::Typed::Name(_))
            || (mime.is_some() && !skwir_platform::mime::ambiguous(entry.type_name()));
        let (Some(mime), Some(content)) = (mime.filter(|_| settled), key.content.clone()) else {
            return;
        };
        // A picture written as text (an SVG) is asked for when stepped to:
        // it may open on its source (`SourceTypes`), and offers it.
        if entry.is_dir()
            || !(mime.top_level() == "image"
                || skwir_platform::thumb_providers::is_drawing(mime.as_str()))
            || skwir_platform::mime::is_kind(&mime, skwir_platform::mime::Kind::Text)
        {
            return;
        }
        // Read ahead on a remote only where its files show thumbnails
        // unasked, whatever their size (ADR-077): elsewhere a picture is
        // read across the network when it is stepped to.
        if !self.app.shows_thumbnail(
            &skwir_core::fs::reach::Reads::content(&content),
            Some(u64::MAX),
        ) {
            return;
        }
        let reads = skwir_core::fs::reach::Reads::content(&content);
        let mime = mime.to_string();
        // As a request's would, kept to be the preview's (`take_ahead`).
        let held = HeldSlot::default();
        let request = PreviewRequest {
            entry: content,
            mime: Some(mime.clone()),
            page: 1,
            seconds: None,
            max_side: IMAGE_MAX_SIDE,
            text_size: None,
            fit: None,
            held: held.clone(),
        };
        let slot = Arc::new(parking_lot::Mutex::new(AheadSlot::Asking));
        let previews = Arc::clone(&self.app.previews);
        let wake = self.waker();
        let job = Arc::clone(&slot);
        let token = cancel.clone();
        let (area, generation) = (Arc::clone(&self.preview.area), self.preview.generation);
        self.app.scheduler.spawn_reading(
            reads,
            Priority::Background,
            "preview-ahead",
            cancel.clone(),
            move || {
                // A provider that takes the file shows it its own way, when
                // asked: the request goes there then.
                let claimed = !previews.accepting(&request).is_empty();
                // Fitted in the room the step will show it in: as laid out
                // for the preview shown, there (the whole screen entered
                // just now is laid out first), never the panel's before.
                let room = (!claimed)
                    .then(|| area.room_for(generation, &token))
                    .flatten();
                {
                    let mut slot = job.lock();
                    if !matches!(*slot, AheadSlot::Asking) {
                        return;
                    }
                    *slot = if claimed {
                        AheadSlot::Claimed
                    } else {
                        AheadSlot::Decoding { stand: None, room }
                    };
                }
                if claimed {
                    return;
                }
                let cover = room.map(Cover::Quick);
                // What stands for it while it decodes, kept for a step
                // that takes it meanwhile, or sent to the one that took it.
                let stand_in = |content: PreviewContent| {
                    let mut slot = job.lock();
                    match &mut *slot {
                        AheadSlot::Decoding { stand, .. } => *stand = Some(content),
                        AheadSlot::Adopted { generation, tx } => {
                            let _ = tx.send(PreviewResult {
                                generation: *generation,
                                content,
                                complete: false,
                                session: None,
                                media: None,
                                sniffed: None,
                                placeholder: true,
                                closed_links: None,
                                picture_source: None,
                                page_side: None,
                            });
                            drop(slot);
                            wake();
                        }
                        _ => {}
                    }
                };
                // As `compute` decodes it, in the turn of what is read ahead.
                let content = request
                    .held()
                    .map_err(anyhow::Error::from)
                    .and_then(|held| {
                        if skwir_platform::thumb_providers::is_drawing(&mime) {
                            decode_drawing(&held, cover, Bounds::QUICK, &token)
                        } else {
                            decode_image(
                                &held,
                                Some(&mime),
                                cover,
                                Bounds::QUICK,
                                Turn::Ahead,
                                Some(&stand_in),
                                &token,
                            )
                        }
                    })
                    .unwrap_or_else(failure_content);
                if token.is_cancelled() {
                    return;
                }
                let mut slot = job.lock();
                match std::mem::replace(&mut *slot, AheadSlot::Done) {
                    AheadSlot::Decoding { room, .. } => *slot = AheadSlot::Read { content, room },
                    AheadSlot::Adopted { generation, tx } => {
                        drop(slot);
                        let _ = tx.send(PreviewResult {
                            generation,
                            content,
                            complete: true,
                            session: None,
                            media: None,
                            sniffed: None,
                            placeholder: false,
                            closed_links: None,
                            picture_source: None,
                            page_side: None,
                        });
                        wake();
                    }
                    _ => {}
                }
            },
        );
        tracing::debug!(path = %key.path.display(), "picture read ahead");
        self.preview.ahead = Some(Ahead {
            key,
            version,
            cancel,
            slot,
            held,
            place,
        });
    }

    /// What `cancel_preview` leaves, in place of what is shown set aside:
    /// the window's reader as its settings make it, the contents pinned
    /// open as they are (`contents_kept`).
    fn fresh_showing(&self) -> Box<Showing> {
        let mut fresh = Box::new(Showing::fresh(crate::reader::ReaderState::new(
            crate::settings::reader_mode(self),
            crate::settings::reader_drags(self),
        )));
        fresh.reader.outlines = self.preview.reader.outlines;
        fresh.inspection.outline = self.preview.inspection.outline;
        fresh
    }

    /// Whether what is shown, the file `key`, is kept once left (`Kept`):
    /// whole and shown as a file is (no member gone into but the file
    /// standing for a folder; no failure, which is tried again), in a panel
    /// that shows previews, and nothing of it going on elsewhere (the
    /// pinned track, which the player plays on) or let go of (a volume
    /// about to be, ADR-149).
    fn keeps(&self, key: &PreviewKey) -> bool {
        let preview = &self.preview;
        let shown = !matches!(preview.content, None | Some(PreviewContent::Error(_)));
        let as_a_file = match preview.nested.as_slice() {
            [] => true,
            [member] => member.stands_for.is_some(),
            _ => false,
        };
        let letting = |path: &Path| self.app.letting_go(path);
        shown
            && as_a_file
            && preview.containers.iter().all(Option::is_none)
            && (preview.panel_open() || preview.peek)
            && preview.previews()
            && !self.preview_is_pinned()
            && !letting(&key.path)
            && !key
                .content
                .as_ref()
                .is_some_and(|content| letting(&content.path))
    }

    /// Keep what is shown, the file `key` as `back` asked for it, as it is
    /// drawn (`Kept`), resting (`rest_shown`): the preview shows nothing in
    /// its place. What goes to make room, or a minute unseen, is let go of.
    /// False, nothing done, where it is not kept (`keeps`).
    fn keep_shown(
        &mut self,
        key: PreviewKey,
        back: Back,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.keeps(&key) {
            self.preview.note_left(&key, Left::NotKept);
            return false;
        }
        self.preview.note_left(&key, Left::Kept);
        let play_from = self.rest_shown(window, cx);
        let bytes = self.preview.weight();
        let mut showing = self.fresh_showing();
        showing.swap(&mut self.preview);
        tracing::debug!(bytes, "preview kept");
        let kept = Kept {
            showing,
            back,
            folder_way: self.preview.folder_way.clone(),
            play_from,
        };
        let gone = self
            .preview
            .kept
            .keep(key, bytes, kept, std::time::Instant::now());
        self.let_kept_go(gone);
        self.arm_kept_expiry(cx);
        true
    }

    /// What is shown, whole, kept for a step back to it as a switch keeps
    /// the file it leaves (`keep_shown`): nothing is to be shown in its
    /// place. A switch waiting is made first, which keeps the file it
    /// leaves.
    fn keep_whole(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_switch(window, cx);
        if self.preview.phase != PreviewPhase::Idle {
            return;
        }
        let Some(key) = self.preview.key.clone() else {
            return;
        };
        let back = self.preview.back(false);
        self.keep_shown(key, back, window, cx);
    }

    /// What is shown, kept (`Kept`): nothing of it goes on, and nothing of
    /// it stays on the GPU. The keyboard goes back to the files; its
    /// pictures, its pages and its drawings leave the atlas, their pixels
    /// kept (drawn again, they are put back); what is on its way is given
    /// up (a page, a picture, a chunk of text, its count, its colors, its
    /// parse, a search), what came of it kept; what stood aside for the
    /// wait and a zoom's sharper part go. A film or a track is paused where
    /// it stands and its player let go, its decoder and its sound with it
    /// (`MediaState::rest`): where it stood is said, to open one again
    /// from there. A document's helper stays, idle, its pages kept: opened
    /// again, it would read the document again.
    fn rest_shown(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<f64> {
        self.give_keys_back(window, cx);
        if let Some(PreviewContent::Image { image, .. }) = self.preview.placeholder.take() {
            cx.drop_image(image, Some(window));
        }
        self.let_detail_go(window, cx);
        match &self.preview.content {
            Some(PreviewContent::Image { image, .. })
                if !self.preview.reader.scroll.holds(image) =>
            {
                cx.drop_image(Arc::clone(image), Some(window));
            }
            Some(PreviewContent::Inspection(display)) => display.let_go(window, cx),
            _ => {}
        }
        let inspection = &mut self.preview.inspection;
        inspection.notes.close(window, cx);
        inspection.labels = None;
        inspection.colors.rest();
        if let Some(text) = inspection.text.as_mut() {
            text.rest();
        }
        if let Some(bytes) = inspection.bytes.as_mut() {
            bytes.rest();
        }
        for image in inspection.pictures.rest() {
            cx.drop_image(image, Some(window));
        }
        self.links.hover = None;
        for image in self.preview.reader.scroll.rest() {
            cx.drop_image(image, Some(window));
        }
        self.preview.reader.cancel_search();
        self.preview.settle = None;
        self.preview.media.rest()
    }

    /// The preview kept from when `key` was shown before (`Kept`), as the
    /// file stands (`Back::current`): shown again as it was drawn, in the
    /// frame the step is drawn in (whole at once, the switch is made with
    /// the rest of the window), nothing read again but a film's or a
    /// track's player, opened again where it stood. False where none is.
    fn take_kept(
        &mut self,
        key: &PreviewKey,
        version: &Version,
        entry: &skwir_core::entry::Entry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let (kept, gone) = self.preview.kept.take(key, std::time::Instant::now());
        self.let_kept_go(gone);
        let Some(kept) = kept else {
            return false;
        };
        self.preview.leaving.take(key);
        let wanted = self.stand_ins_wanted();
        let folder = entry
            .is_dir()
            .then(|| (&wanted, kept.folder_way == self.preview.folder_way));
        let current = kept
            .back
            .current(version, entry.metadata.is_hydrated(), folder)
            && self.preview.nested.is_empty()
            && self.preview.descend.is_none();
        if !current {
            self.preview.note_left(key, Left::Changed);
            self.let_kept_go(vec![kept]);
            self.arm_kept_expiry(cx);
            return false;
        }
        tracing::debug!("kept preview shown again");
        let Kept {
            mut showing,
            back,
            play_from,
            ..
        } = kept;
        showing.swap(&mut self.preview);
        // The header's tags and rating are the entry's as it stands: notes
        // change no version, so what was noted when it was left may be
        // out of date (`sync_shown` noted the entry before this).
        self.preview.noted = Some(entry.clone());
        self.arm_kept_expiry(cx);
        self.preview.version = back.version;
        self.preview.named = back.named;
        self.preview.stand_in_asked = back.stand_in_asked;
        self.preview.laid_out_at = back.laid_out_at;
        // Its ways of looking came with it: none asked again, and none
        // asked for the file left lands on it.
        if let Some(cancel) = self.preview.ways_cancel.take() {
            cancel.cancel();
        }
        self.preview.ways_asked += 1;
        self.preview.ways_for = Some(key.clone());
        self.preview.asked = self.preview.shown.clone();
        self.preview.busy = false;
        let app = Arc::clone(&self.app);
        if let Some(text) = self.preview.inspection.text.as_mut() {
            text.wake(&app);
        }
        self.preview.play_from = play_from;
        if play_from.is_some() {
            let book = self.preview.book_text_size(&cx.global::<Theme>().sizes);
            self.preview_request(key, version, entry, book);
        } else {
            self.preview.phase = PreviewPhase::Idle;
        }
        // A book laid out at a size changed since (ADR-117).
        if self.preview.reader.session.is_some() {
            self.follow_book_size(window, cx);
        }
        self.fullscreen_arrived(window, cx);
        self.arm_settle(window, cx);
        self.read_ahead_next(window, cx);
        // A link to a place in it shows it now it is here.
        self.show_waiting_mark(cx);
        cx.notify();
        true
    }

    /// Previews kept let go of (`Kept`): what was written out for them goes
    /// on a worker (`discard_nested`), the rest here, and what workers made
    /// of them (their pictures, their pages, their text) goes back to the
    /// workers' heaps (`release_on_workers`).
    fn let_kept_go(&mut self, gone: Vec<Kept>) {
        if gone.is_empty() {
            return;
        }
        for mut kept in gone {
            let nested = std::mem::take(&mut kept.showing.nested);
            self.discard_nested(nested);
        }
        skwir_core::scheduler::release_on_workers();
    }

    /// Every preview kept let go of: the panel closed, or shows no preview.
    fn let_all_kept_go(&mut self) {
        let gone = self.preview.kept.clear();
        self.preview.kept_expiry = None;
        self.let_kept_go(gone);
    }

    /// What was kept a minute unseen, let go of as the window syncs, and
    /// what is on a volume about to be let go of, at once (ADR-149): its
    /// file open (a text, a document's helper) would keep it busy.
    fn let_kept_go_due(&mut self) {
        if self.preview.kept.is_empty() {
            return;
        }
        let mut gone = self.preview.kept.expire(std::time::Instant::now());
        let app = Arc::clone(&self.app);
        gone.extend(self.preview.kept.take_if(|key, _| {
            app.letting_go(&key.path)
                || key
                    .content
                    .as_ref()
                    .is_some_and(|content| app.letting_go(&content.path))
        }));
        self.let_kept_go(gone);
    }

    /// The one timer of the previews kept, set for the next to go a minute
    /// unseen (`kept_preview::FOR`): it lets go of what is due then and is
    /// set again, and draws nothing (no frame is asked: what is kept is
    /// drawn nowhere). None kept, none set.
    fn arm_kept_expiry(&mut self, cx: &mut Context<Self>) {
        let Some(due) = self.preview.kept.due() else {
            self.preview.kept_expiry = None;
            return;
        };
        self.preview.kept_expiry = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(due.saturating_duration_since(std::time::Instant::now()))
                .await;
            let _ = this.update(cx, |shell, cx| {
                let gone = shell.preview.kept.expire(std::time::Instant::now());
                shell.let_kept_go(gone);
                shell.arm_kept_expiry(cx);
            });
        }));
    }

    /// The picture read ahead, when it is `key`'s as the file stands: shown
    /// now, in the frame the step is drawn in, or, still decoding, adopted
    /// as this request's, never decoded twice. False when there is none to
    /// take; one read for another entry stays for its step.
    fn take_ahead(
        &mut self,
        key: &PreviewKey,
        version: &Version,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(ahead) = self.preview.ahead.take_if(|ahead| ahead.key == *key) else {
            return false;
        };
        // Read for another place (the panel, peek or the whole screen,
        // entered or left since): fitted in another's room, it would be
        // shown too small, then decoded again as a zoom, or held larger than
        // it is shown.
        if ahead.version.rewritten(version)
            || ahead.place != self.preview.area.place()
            || !self.preview.nested.is_empty()
            || self.preview.descend.is_some()
        {
            self.preview.ahead = Some(ahead);
            self.let_ahead_go(window, cx);
            return false;
        }
        let generation = self.preview.generation;
        // Read ahead as a file is first looked at: quick, as it would show.
        self.preview.asked = skwir_core::inspection::InspectRequest::default();
        // What its worker read is the file shown's once taken: a picture
        // decoded again where it is reads it from there.
        let hold = |preview: &mut PreviewState| {
            if let Some(content) = &key.content {
                preview.hold(content, ahead.version.modified, ahead.held.clone());
            }
        };
        let mut slot = ahead.slot.lock();
        match std::mem::replace(&mut *slot, AheadSlot::Done) {
            AheadSlot::Read { content, .. } => {
                drop(slot);
                hold(&mut self.preview);
                tracing::debug!("picture read ahead shown");
                // Fitted in its room, as a file first looked at is.
                self.preview.picture_side = 0;
                let result = PreviewResult {
                    generation,
                    content,
                    complete: true,
                    session: None,
                    media: None,
                    sniffed: None,
                    placeholder: false,
                    closed_links: None,
                    picture_source: None,
                    page_side: None,
                };
                self.preview_arrived(result, window, cx);
                true
            }
            AheadSlot::Decoding { stand, .. } => {
                *slot = AheadSlot::Adopted {
                    generation,
                    tx: self.preview.tx.clone(),
                };
                drop(slot);
                hold(&mut self.preview);
                tracing::debug!(
                    stand_in = stand.is_some(),
                    "picture read ahead taken while decoding"
                );
                self.preview.picture_side = 0;
                self.preview.cancel = Some(ahead.cancel);
                self.preview.phase = PreviewPhase::Loading;
                // Its eighth, decoded already, stands for it: shown as any
                // stand-in is, once the wait has lasted (`placeholder`).
                if let Some(content) = stand {
                    let result = PreviewResult {
                        generation,
                        content,
                        complete: false,
                        session: None,
                        media: None,
                        sniffed: None,
                        placeholder: true,
                        closed_links: None,
                        picture_source: None,
                        page_side: None,
                    };
                    self.preview_arrived(result, window, cx);
                }
                true
            }
            _ => {
                drop(slot);
                ahead.cancel.cancel();
                false
            }
        }
    }

    /// Let the picture read ahead go: its worker stops, its pixels go.
    pub(crate) fn let_ahead_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ahead) = self.preview.ahead.take() else {
            return;
        };
        ahead.cancel.cancel();
        let read = std::mem::replace(&mut *ahead.slot.lock(), AheadSlot::Done);
        if let AheadSlot::Read {
            content: PreviewContent::Image { image, .. },
            ..
        } = read
        {
            cx.drop_image(image, Some(window));
        }
    }

    pub(crate) fn cancel_pending_preview(&mut self) {
        if let Some(cancel) = self.preview.cancel.take() {
            cancel.cancel();
        }
        // A film's poster goes with the request that reads it: its open
        // player's frames are its picture, never a wait for nothing.
        if self.preview.media.session.is_some() && !self.media_is_audio() {
            self.preview.media.without_poster();
        }
        self.preview.generation = self.preview.generation.wrapping_add(1);
        // Whatever asks next says for itself whether it is a refresh.
        self.preview.refresh = false;
    }

    /// How long a preview may take before the panel says it is waiting.
    const BUSY_AFTER: std::time::Duration = std::time::Duration::from_millis(200);

    /// The one delayed "still loading" signal of the panel, like the pane's
    /// (`loading.rs`): a wait is shown only once it has lasted `BUSY_AFTER`,
    /// and each request (generation) gets a grace of its own. Called once
    /// per wake, after the results were drained.
    pub(crate) fn sync_busy(&mut self, cx: &mut Context<Self>) {
        if self.preview.phase == PreviewPhase::Idle {
            if self.preview.busy {
                cx.notify();
            }
            self.preview.busy = false;
            self.preview.busy_timer = None;
            return;
        }
        // A request started while another's grace ran gets a grace of its
        // own: the old timer, which would find the generation changed and
        // do nothing, is replaced.
        let generation = self.preview.generation;
        if self.preview.busy
            || self
                .preview
                .busy_timer
                .as_ref()
                .is_some_and(|(timing, _)| *timing == generation)
        {
            return;
        }
        let timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Self::BUSY_AFTER).await;
            let _ = this.update(cx, |shell, cx| {
                if shell.preview.generation != generation {
                    return;
                }
                let waiting = shell.preview.phase != PreviewPhase::Idle;
                shell.preview.busy_timer = None;
                if waiting {
                    shell.preview.busy = true;
                    cx.notify();
                }
            });
        });
        self.preview.busy_timer = Some((generation, timer));
    }

    /// Whether the panel is visibly waiting for its preview.
    pub fn preview_busy(&self) -> bool {
        self.preview.busy
    }

    pub(crate) fn replace_preview_content(
        &mut self,
        content: Option<PreviewContent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // RenderImage's Arc does not own its uploaded atlas entry. Evict it
        // explicitly, just like the thumbnail LRU, on replacement and close.
        // A thumbnail kept aside for the wait goes with it, and what showed
        // of the picture past what was held whole.
        if let Some(PreviewContent::Image { image, .. }) = self.preview.placeholder.take() {
            cx.drop_image(image, Some(window));
        }
        self.let_detail_go(window, cx);
        match self.preview.content.take() {
            // A document's page the reader keeps stays in the atlas: the
            // cache drops it as the page goes (`DocumentScroll::holds`).
            Some(PreviewContent::Image { image, .. })
                if !self.preview.reader.scroll.holds(&image) =>
            {
                cx.drop_image(image, Some(window));
            }
            Some(PreviewContent::Inspection(display)) => display.let_go(window, cx),
            _ => {}
        }
        // A note belongs to the text it was opened from, as the link the
        // pointer rested on does.
        self.preview.inspection.notes.close(window, cx);
        self.links.hover = None;
        // Pictures decoded as they came into view belong to the page they
        // were of, whatever replaces it.
        for image in self.preview.inspection.pictures.clear() {
            cx.drop_image(image, Some(window));
        }
        let refresh = std::mem::take(&mut self.preview.refresh);
        let mut content = content;
        if let Some(PreviewContent::Inspection(display)) = &content {
            // Read a screen at a time or not, before its list is made.
            let paged = crate::inspector::pages_text(self, &display.data);
            self.preview.inspection.set_paged(paged);
            self.preview.inspection.arrived(display, refresh);
            self.preview
                .inspection
                .focus
                .get_or_insert_with(|| cx.focus_handle());
        }
        // A text read where it is shown: its view, from its first rows;
        // bytes, as many rows as the file holds.
        self.start_text(&mut content, refresh);
        self.start_bytes(content.as_ref(), refresh);
        self.preview.shown = if content.is_some() {
            self.preview.asked.clone()
        } else {
            skwir_core::inspection::InspectRequest::default()
        };
        self.preview.content = content;
        // A link to a place in this file shows it now it is here.
        self.show_waiting_mark(cx);
    }

    /// Whether a drive the selected entries are on is read-only (`drives`:
    /// one path on each, by device), read on a worker; asked again only
    /// when the drives change, and what was said stays until the answer.
    fn ask_selection_drives(
        &mut self,
        drives: std::collections::BTreeMap<u64, std::path::PathBuf>,
    ) {
        let devices: Vec<u64> = drives.keys().copied().collect();
        if devices == self.preview.selection_drives_of {
            return;
        }
        self.preview.selection_drives_of = devices;
        if drives.is_empty() {
            self.preview.selection_drives.forget();
            self.preview.selection_read_only = false;
            return;
        }
        self.preview.selection_drives.ask(
            &self.app,
            skwir_core::fs::reach::Reads::first(drives.values()),
            self.app.lifetime(),
            Priority::Visible,
            "properties-drives",
            move |cancel| {
                drives.values().any(|path| {
                    !cancel.is_cancelled()
                        && skwir_core::fs::volume::read_only(path).unwrap_or(false)
                })
            },
        );
    }

    /// The fields Properties shows for `entry` at `path` (a picture's place,
    /// `skwir_core::fields`), what the system adds to its mode
    /// (`skwir_platform::access`) and the flags it keeps, what it takes on
    /// its drive, and the drive (not for the folder shown, `here`, which
    /// has its own), read on a worker. What was shown for `another` entry
    /// goes at once; a file that changed keeps what it showed until the
    /// answer replaces it (ADR-058, 9), and a late answer for either is
    /// dropped.
    fn read_fields(
        &mut self,
        entry: &skwir_core::entry::Entry,
        path: &std::path::Path,
        here: bool,
        another: bool,
    ) {
        self.preview.fields_generation += 1;
        if another {
            self.preview.fields.clear();
            self.preview.fields_joined.clear();
            self.preview.access.clear();
            // What every reading answers keeps its place, labelled and empty,
            // until it does: the room a file takes, after its size, and the
            // drive it is on (the folder shown has its own, `Here`).
            self.preview.general = if entry.is_dir() {
                Vec::new()
            } else {
                vec![crate::properties::Row::reserved(
                    crate::properties::label::on_disk().say(),
                )]
            };
            self.preview.volume = (!here).then(|| crate::properties::Group {
                folded: true,
                ..crate::properties::Group::new(
                    crate::properties::group_keys::VOLUME,
                    vec![crate::properties::Row::reserved(volume_label().say())],
                )
            });
            self.preview.read_only = false;
        }
        // A folder, a pipe, a device, a package: no file to read a field
        // of. Their access is read all the same: without opening anything.
        let shown = match entry.typed() {
            skwir_core::Typed::Name(name) => self.app.fields.shown_for(&name),
            skwir_core::Typed::Inode(_) | skwir_core::Typed::Package(_) => Vec::new(),
        };
        let generation = self.preview.fields_generation;
        let tx = self.preview.fields_tx.clone();
        let fields = Arc::clone(&self.app.fields);
        let path = path.to_path_buf();
        let name = entry.type_name().to_owned();
        let wake = self.waker();
        // The reading before is for another file, or another version.
        if let Some(before) = self.preview.fields_cancel.take() {
            before.cancel();
        }
        let cancel = self.app.lifetime().child();
        self.preview.fields_cancel = Some(cancel.clone());
        let is_dir = entry.is_dir();
        let device = entry.file().dev;
        let volumes = Arc::clone(&self.preview.volume_cache);
        let app = Arc::clone(&self.app);
        self.app.scheduler.spawn_reading(
            skwir_core::fs::reach::Reads::entry(entry, &path),
            skwir_core::scheduler::Priority::Visible,
            "detail-fields",
            cancel.clone(),
            move || {
                // Said on the worker: read again as the words move
                // (`PreviewState::fields_said`).
                let mut access: Vec<crate::properties::Row> =
                    skwir_platform::access::facts_words(&path)
                        .into_iter()
                        .map(|(label, value)| crate::properties::Row::new(label.say(), value))
                        .collect();
                access.extend(crate::properties::flag_rows(skwir_core::fs::stat::flags(
                    &path,
                )));
                // A folder's own blocks are not what it holds: its count says that.
                let general = std::fs::metadata(&path)
                    .ok()
                    .filter(|_| !is_dir)
                    .map(|meta| {
                        crate::properties::Row::new(
                            crate::properties::label::on_disk().say(),
                            format::size(skwir_core::fs::stat::allocated(&meta)),
                        )
                    })
                    .into_iter()
                    .collect();
                let volume = (!here)
                    .then(|| VolumeFacts::kept(&volumes, device, &path).group(&app))
                    .flatten();
                let mut rows = Vec::new();
                let mut joined = Vec::new();
                for (key, label) in shown {
                    let Some(value) = fields.get(key, &path, &cancel) else {
                        continue;
                    };
                    // Where a download came from: drawn as when the file's
                    // attributes say it, with the way back there.
                    if let Some(row) = value
                        .as_str()
                        .and_then(|url| crate::properties::download_row(key, url.to_owned()))
                    {
                        joined.push(crate::properties::SourceRow {
                            group: crate::properties::group_keys::SOURCE.into(),
                            heading: None,
                            folded: false,
                            row,
                        });
                        continue;
                    }
                    let Some(said) = fields.said(key, &name, &value) else {
                        continue;
                    };
                    rows.push(crate::properties::Row {
                        source: fields.credit(key, &name).map(Into::into),
                        ..crate::properties::Row::new(label.say(), said.say())
                    });
                }
                let read = FieldRows {
                    fields: rows,
                    joined,
                    access,
                    general,
                    volume,
                    read_only: skwir_core::fs::volume::read_only(&path).unwrap_or(false),
                };
                // Always: what it answers replaces what kept its place.
                if tx.send((generation, read)).is_ok() {
                    wake();
                }
            },
        );
    }

    /// Ask the plugins what they say of the entry shown, on a worker
    /// (their commands may read the file): again when the file changes or
    /// a source says its answers did. Rows of another file go at once, the
    /// rows the sources said they answer kept in place, empty, until they
    /// do; a file that changed keeps its rows meanwhile, a source's new
    /// answer replacing its old one when it comes.
    fn ask_sources(&mut self, entry: &skwir_core::entry::Entry, path: &std::path::Path) {
        let sources = self.app.registry.property_sources.all();
        let revision = sources.iter().fold(
            self.app.registry.property_sources.revision(),
            |sum, source| {
                sum.wrapping_add(source.revision.load(std::sync::atomic::Ordering::Acquire))
            },
        );
        let Some((at, modified, size)) = self.preview.fields_for.clone() else {
            return;
        };
        // Another file, or the file changed: what was asked goes (its
        // answer would land here). Another file's rows go too, each row a
        // source said it answers keeping its place, labelled and empty,
        // until it does (`properties::places`); a file that changed keeps
        // what it showed until the answer (ADR-058, 9).
        let file = (at.clone(), modified, size);
        if self.preview.sources_of.as_ref() != Some(&file) {
            let another = self
                .preview
                .sources_of
                .as_ref()
                .is_none_or(|(before, ..)| *before != file.0);
            self.preview.sources_of = Some(file);
            self.preview.sources_asked = None;
            self.preview.sources_generation += 1;
            if let Some(before) = self.preview.sources_cancel.take() {
                before.cancel();
            }
            if another {
                self.preview.plugin_rows = crate::properties::places(&sources, entry, path);
            }
        }
        // A source that takes the entry's type waits for the preview to
        // settle it from what it read (ADR-101), rather than read the file
        // again to type it: asked at the next sync once it is. With
        // Properties alone no preview reads it, and one that could not type
        // it (`Typing::Unreadable`) has nothing to wait for: the source is asked
        // at once without the type, and reads the head itself, once.
        let typing = self.preview.info.typing;
        let typed = (typing == Typing::Settled)
            .then(|| self.preview.info.mime.clone())
            .flatten();
        if typed.is_none()
            && typing != Typing::Unreadable
            && !entry.is_dir()
            && self.preview.previews()
            && sources.iter().any(|source| source.typed)
        {
            return;
        }
        let asked = (at, modified, size, revision);
        if self.preview.sources_asked.as_ref() == Some(&asked) {
            return;
        }
        self.preview.sources_asked = Some(asked);
        self.preview.sources_generation += 1;
        if let Some(before) = self.preview.sources_cancel.take() {
            before.cancel();
        }
        if sources.is_empty() {
            return;
        }
        let generation = self.preview.sources_generation;
        let cancel = self.app.lifetime().child();
        self.preview.sources_cancel = Some(cancel.clone());
        let tx = self.preview.sources_tx.clone();
        let wake = self.waker();
        let weak = self.app.weak();
        let target = skwir_core::op::EntryRef::new(entry.file(), path);
        self.app.scheduler.spawn_reading(
            skwir_core::fs::reach::Reads::entry(entry, path),
            skwir_core::scheduler::Priority::Visible,
            "properties-sources",
            cancel,
            move || {
                let Some(app) = weak.upgrade() else {
                    return;
                };
                let rows =
                    crate::properties::plugin_rows(&app, &sources, &target, typed.as_deref());
                if tx.send((generation, rows)).is_ok() {
                    wake();
                }
            },
        );
    }

    /// Whether the contents open now stay open for the next file shown:
    /// while pinned (`reading.contents_pinned`), until closed.
    fn contents_kept(&self) -> bool {
        self.prefs.contents_pinned
            && (self.preview.inspection.outline || self.preview.reader.outlines)
    }

    pub(crate) fn cancel_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A switch waiting is made first (`Showing`): what follows lets go
        // of the next file's state, under its own key, the file held let
        // go of as a switch lets it go.
        self.finish_switch(window, cx);
        self.preview.cancels = self.preview.cancels.wrapping_add(1);
        let contents = self.contents_kept();
        self.cancel_pending_preview();
        // Everything that can hold the keyboard goes with the preview: its
        // menu, its find fields, its content. Keys held there go back to
        // the peek overlay while it is open, else to the pane, so they are
        // never left with an element that no longer exists. An existing
        // address or pane focus is kept.
        let menu = self
            .preview
            .menu
            .take()
            .is_some_and(|menu| menu.focus.contains_focused(window, cx));
        let held = menu
            || self.preview.reader.holds_focus(window, cx)
            || self.preview.inspection.holds_focus(window, cx)
            || self.split_has_keyboard(window, cx)
            || [&self.preview.media.focus, &self.preview.image_focus]
                .into_iter()
                .flatten()
                .any(|focus| focus.contains_focused(window, cx));
        if held {
            match self
                .preview
                .peek_focus
                .as_ref()
                .filter(|_| self.preview.peek)
            {
                Some(peek) => window.focus(peek, cx),
                None => window.focus(&self.ui().focus, cx),
            }
        }
        self.preview.play_from = None;
        self.preview.key = None;
        self.preview.row = None;
        self.preview.version = None;
        self.preview.info = Info::default();
        while self.preview.rx.try_recv().is_ok() {}
        self.replace_preview_content(None, window, cx);
        self.preview.media = crate::media::MediaState::default();
        self.let_reader_go(window, cx);
        self.preview.inspection = crate::inspector::State::default();
        // Pinned, the contents are part of how files are read: the next
        // one's show where it has some (`outline_drawer`).
        self.preview.reader.outlines = contents;
        self.preview.inspection.outline = contents;
        self.preview_ascend(0, window, cx);
        self.preview.phase = PreviewPhase::Idle;

        self.preview.page = 1;
        self.preview.placed_in = None;
        self.preview.seconds = None;
        self.preview.zoom = None;
        self.preview.fit_width = false;
        self.preview.picture_scroll = gpui::ScrollHandle::new();
        self.preview.picture_side = 0;
        self.preview.exact = false;
        self.preview.settle = None;
        self.preview.settled = 0;
        self.preview.text_percent = None;
        self.preview.map = crate::map_preview::MapState::default();
        self.preview.model = crate::model_preview::ModelState::default();
    }

    pub fn preview_page(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        // A book counted by its printed pages turns them.
        if let Some(PreviewContent::Inspection(display)) = &self.preview.content
            && crate::inspector::counts_printed(self, &display.data)
        {
            let index = self
                .preview
                .inspection
                .printed_step(&display.data, delta < 0);
            if let Some(index) = index {
                let args = serde_json::json!({"action":"printed","index":index});
                self.run("ui.inspect", args, window, cx);
            }
            return;
        }
        // Bytes shown whole go a screen on or back, not to another page.
        if let Some(view) = self.preview.inspection.bytes.as_ref() {
            let to = if delta < 0 { "page_up" } else { "page_down" };
            crate::text_view::scroll(&view.scroll, &serde_json::json!({ "to": to }));
            return cx.notify();
        }
        if let Some(PreviewContent::Inspection(display)) = &self.preview.content {
            if let Some(offset) = if delta < 0 {
                display.data.previous
            } else {
                display.data.next
            } {
                self.preview.inspection.request.offset = offset;
                self.preview.inspection.request.target = None;
                self.preview.inspection.request.query = None;
                self.cancel_pending_preview();
                self.preview.phase = PreviewPhase::Queued;
                cx.notify();
            }
            return;
        }
        let Some(PreviewContent::Image {
            detail: Some(PreviewInfo::Document { pages, .. }),
            ..
        }) = &self.preview.content
        else {
            return;
        };
        let next = self
            .preview
            .page
            .saturating_add_signed(delta)
            .clamp(1, *pages);
        self.preview_go_page(next, cx);
    }

    /// `ui.preview_scroll { to }`: the arrows over what is shown, as a
    /// document reader's. Up and Down move it a step; read a page at a
    /// time, a page turns at its edge, as under the wheel. Left and Right
    /// move it sideways when it is wider than its box, and otherwise go to
    /// the page or section before or after, as on the whole screen
    /// (`fullscreen_step`), and there to the picture before or after. In
    /// the panel a picture's step would move the pane's selection, and the
    /// keys go back to the pane with the preview it replaces
    /// (`cancel_preview`): there the pane's own arrows walk the files.
    /// What has arrows of its own (an archive's files, a map, a player,
    /// rows of text) takes them where it has the keyboard.
    pub fn preview_scroll(&mut self, to: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (dx, dy) = match to {
            "up" => (0, -1),
            "down" => (0, 1),
            "left" => (-1, 0),
            "right" => (1, 0),
            _ => return,
        };
        let sideways = match &self.preview.content {
            Some(PreviewContent::Image {
                document: Some(_), ..
            }) => self.reader_arrow(dx, dy, window, cx),
            Some(PreviewContent::Image { .. }) => arrow(&self.preview.picture_scroll, dx, dy),
            Some(PreviewContent::Inspection(_)) => {
                let wide =
                    self.preview.inspection.wide() || self.container_has_keyboard(window, cx);
                // Read a screen at a time, Left and Right turn the page, as
                // a document's do.
                if dx != 0 && !wide && self.preview.inspection.paged() {
                    self.inspect_turn(dx, window, cx);
                    return cx.notify();
                }
                if dx == 0 || wide {
                    let args = serde_json::json!({"action":"scroll","to":to});
                    self.inspect_command(&args, window, cx);
                }
                wide
            }
            _ => return,
        };
        let steps = self.preview.fullscreen.is_some() || !self.walks_pictures();
        if dx != 0 && !sideways && steps {
            self.fullscreen_step(dx.into(), window, cx);
        }
        cx.notify();
    }

    pub(crate) fn reader_mode_changed(&mut self) {
        self.cancel_pending_preview();
        let loaded = matches!(&self.preview.content, Some(PreviewContent::Image { document: Some(page), .. }) if page.page == self.preview.page);
        self.preview.phase = if self.preview.reader.scroll.continuous || loaded {
            PreviewPhase::Idle
        } else {
            PreviewPhase::Queued
        };
    }

    pub fn preview_go_page(&mut self, next: u32, cx: &mut Context<Self>) {
        let pages = self
            .preview
            .reader
            .session
            .as_ref()
            .map(|s| crate::reader::page_count(s.as_ref()))
            .or(match &self.preview.content {
                Some(PreviewContent::Image {
                    detail: Some(PreviewInfo::Document { pages, .. }),
                    ..
                }) => Some(*pages),
                _ => None,
            });
        let Some(pages) = pages else {
            return;
        };
        let next = next.clamp(1, pages);
        if self.preview.reader.scroll.continuous {
            self.preview.reader.scroll.list.scroll_to(gpui::ListOffset {
                item_ix: next as usize - 1,
                offset_in_item: px(0.),
            });
            self.preview.page = next;
            self.preview.reader.page_input = None;
            // An explicit visit retries a page whose render failed earlier.
            self.reader_retry_page(next);
            cx.notify();
            return;
        }
        if next != self.preview.page {
            self.preview.reader.page_input = None;
            self.preview.reader.cancel_search();
            self.cancel_pending_preview();
            self.preview
                .reader
                .scroll
                .single
                .set_offset(gpui::point(px(0.), px(0.)));
            self.preview.page = next;
            self.preview.phase = PreviewPhase::Queued;
            self.note_read(next, pages);
            cx.notify();
        }
    }

    pub fn preview_seek(&mut self, delta: f64, cx: &mut Context<Self>) {
        // A player opening takes no seek yet; a still's steps are a still's.
        if self.shows_player() {
            if self.preview.media.session.is_none() {
                return;
            }
            // Same gate as the seek bar: a non-seekable stream ignores keys.
            if self.preview.media.state.seekable {
                self.preview.media.take_up();
                self.media_send(
                    skwir_core::media::Control::Seek(
                        (self.preview.media.state.position + delta).max(0.),
                    ),
                    cx,
                );
            }
            return;
        }
        let Some(PreviewContent::Image {
            detail: Some(PreviewInfo::Video { duration, .. }),
            ..
        }) = &self.preview.content
        else {
            return;
        };
        let next = (self.preview.seconds.unwrap_or(0.0) + delta)
            .max(0.0)
            .min(duration.map_or(f64::MAX, |d| (d - 0.1).max(0.0)));
        self.cancel_pending_preview();
        self.preview.seconds = Some(next);
        self.preview.phase = PreviewPhase::Queued;
        cx.notify();
    }

    pub fn preview_open_external(&mut self, _cx: &mut Context<Self>) {
        let Some((entry, _)) = self.preview.about() else {
            return;
        };
        let app = self.app.clone();
        self.app.scheduler.spawn_reading(
            skwir_core::fs::reach::Reads::path(&entry.path),
            Priority::Visible,
            "preview-open",
            self.app.lifetime().child(),
            move || {
                if let Err(error) = entry
                    .resolve()
                    .map_err(anyhow::Error::from)
                    .and_then(|p| skwir_platform::open::open_path(&p))
                {
                    app.notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error));
                }
            },
        );
    }

    /// The file standing for the folder shown was written in place,
    /// replaced or went (`follow_stand_in`): the folder is read again and its
    /// file found again, as when the folder changed (`preview_changed`):
    /// the same file read again in place, keeping its place. What was gone
    /// into from it is another preview. A player keeps playing.
    fn stand_in_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview.media.session.is_some() || self.preview.phase == PreviewPhase::Queued {
            return;
        }
        if self.preview.nested.len() > 1 {
            self.cancel_preview(window, cx);
        } else {
            self.reader_reopen(window, cx);
            self.cancel_pending_preview();
            self.preview.refresh = true;
            self.preview.phase = PreviewPhase::Queued;
        }
        cx.notify();
    }

    /// The user goes back up to `depth`: up to the folder itself (0) from
    /// the file standing for it, which is not looked for again while the
    /// folder is shown (`stand_in_left`).
    pub(crate) fn leave_stand_in(&mut self, depth: usize) {
        if depth == 0 && self.preview.stands_for().is_some() {
            self.preview.stand_in_left = true;
        }
    }

    /// Go back up to `depth` members deep; 0 is the entry itself. The views
    /// of the containers left go with their members; one to be shown again
    /// is taken first (`restore_container`).
    pub(crate) fn preview_ascend(
        &mut self,
        depth: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let depth = depth.min(self.preview.nested.len());
        if self
            .preview
            .queue
            .as_ref()
            .is_some_and(|queue| depth <= queue.depth)
        {
            self.preview.queue = None;
        }
        let left = self.preview.nested.split_off(depth);
        self.discard_nested(left);
        let views = self
            .preview
            .containers
            .split_off(depth.min(self.preview.containers.len()));
        let asked = self.preview.container_asked.take();
        for parked in views.into_iter().flatten().chain(asked) {
            discard_parked(parked, window, cx);
        }
        self.preview.descend = None;
    }

    /// Whether the keyboard is in the container's view kept above a member:
    /// its side, its find field, or a popup of its bar. Commands act on the
    /// side that has the keyboard (`inspector::Shell::inspect_command`).
    pub(crate) fn container_has_keyboard(&self, window: &Window, cx: &gpui::App) -> bool {
        let Some(parked) = self.preview.parked() else {
            return false;
        };
        parked.focus.contains_focused(window, cx)
            || parked.state.holds_focus(window, cx)
            || (self.preview.menu_parked
                && self
                    .preview
                    .menu
                    .as_ref()
                    .is_some_and(|menu| menu.focus.contains_focused(window, cx)))
    }

    /// Whether the keyboard is anywhere in the container's view or the
    /// member's side under it.
    fn split_has_keyboard(&self, window: &Window, cx: &gpui::App) -> bool {
        self.container_has_keyboard(window, cx)
            || (self.preview.parked().is_some()
                && self
                    .preview
                    .member_focus
                    .as_ref()
                    .is_some_and(|focus| focus.contains_focused(window, cx)))
    }

    /// Close the member shown under its container's view: the panel shows
    /// the container again as it was left, without reading it again. False
    /// when no container's view is kept above what is shown.
    pub(crate) fn close_member(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let keyboard = self.split_has_keyboard(window, cx);
        let Some(parked) = self.preview.take_parked() else {
            return false;
        };
        self.preview_ascend(parked.depth, window, cx);
        self.restore_container(parked, keyboard, window, cx);
        true
    }

    /// Go back up to `depth`, where a container's view is kept: shown again
    /// as it was left. False when none is kept there.
    pub(crate) fn ascend_to_container(
        &mut self,
        depth: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let kept = self.preview.container_asked.is_some() && depth == self.preview.nested.len()
            || self
                .preview
                .containers
                .get(depth)
                .is_some_and(Option::is_some);
        if !kept {
            return false;
        }
        let keyboard = self.split_has_keyboard(window, cx);
        let parked = if depth == self.preview.nested.len() {
            self.preview.container_asked.take()
        } else {
            self.preview.containers[depth].take()
        };
        let Some(parked) = parked else {
            return false;
        };
        self.preview_ascend(depth, window, cx);
        self.restore_container(parked, keyboard, window, cx);
        true
    }

    /// The container's view takes the panel back from the member: what the
    /// member was shown with goes, and the view is what it was, folds,
    /// place, row and find included. `keyboard`: the split had it, and the
    /// view keeps it.
    fn restore_container(
        &mut self,
        parked: crate::members::Parked,
        keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_pending_preview();
        self.preview.media = crate::media::MediaState::default();
        self.let_reader_go(window, cx);
        if let Some(popup) = self.preview.menu.take() {
            popup.restore(window, cx);
        }
        self.replace_preview_content(None, window, cx);
        self.preview.autoplay = None;
        let crate::members::Parked {
            display,
            state,
            diagrams,
            ..
        } = parked;
        self.preview.inspection = state;
        self.preview.content = Some(PreviewContent::Inspection(display));
        self.preview.phase = PreviewPhase::Idle;
        if keyboard && let Some(focus) = &self.preview.inspection.focus {
            window.focus(focus, cx);
        }
        // Its diagrams' colors changed while it was kept (ADR-167): read
        // again, its place kept, as a change of them reads a page shown.
        if diagrams.is_some_and(|drawn| drawn != cx.global::<crate::theme::Theme>().diagrams) {
            self.preview.refresh = true;
            self.preview.phase = PreviewPhase::Queued;
        }
        cx.notify();
    }

    /// Act on the container's view kept above the member as if it were what
    /// the panel shows: it takes the panel's place for `f`, and goes back
    /// above the member after. Only for what changes the view alone (a fold,
    /// a find, a row): nothing that reads or replaces what is shown, so `f`
    /// acts through `inspect_here`, never a command, which would take the
    /// view for what the panel shows.
    pub(crate) fn with_parked<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let crate::members::Parked {
            display,
            mut state,
            depth,
            focus,
            aside,
            diagrams,
        } = self.preview.take_parked()?;
        let member = self
            .preview
            .content
            .replace(PreviewContent::Inspection(display));
        std::mem::swap(&mut self.preview.inspection, &mut state);
        let result = f(self);
        std::mem::swap(&mut self.preview.inspection, &mut state);
        if let Some(PreviewContent::Inspection(display)) =
            std::mem::replace(&mut self.preview.content, member)
        {
            self.preview.put_parked(crate::members::Parked {
                display,
                state,
                depth,
                focus,
                aside,
                diagrams,
            });
        } else {
            tracing::error!("a container's view was replaced while acted on");
        }
        Some(result)
    }

    /// Removing an extracted member is filesystem work: hand it to a worker.
    fn discard_nested(&mut self, members: Vec<Arc<Nested>>) {
        if !members.is_empty() {
            self.app.scheduler.spawn(
                Priority::Background,
                "preview-cleanup",
                self.app.lifetime().child(),
                move || drop(members),
            );
        }
    }

    /// `ui.properties` (Alt+Enter, Ctrl+I, the Properties button, the
    /// context menu's last item): flip the Properties switch. On, the
    /// panel shows the properties of the selection, or of the folder
    /// shown: over the preview while Preview is on too, else alone. Off,
    /// they go, and the panel with them where Preview is off. Nothing else
    /// turns the switch: not the cursor, not what is shown, not the press
    /// before; so two presses always leave the window as it was.
    pub fn properties(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preview.properties_on = !self.preview.properties_on;
        // Shown, a folder's properties say what it holds in all: turning
        // them on is the asking.
        if self.preview.properties_on {
            self.preview.count_wanted = true;
        }
        self.panel_switched(window, cx);
    }

    /// Properties shown, if they are not: another program asked for a
    /// file's (`ShowItemProperties`, ADR-140).
    pub fn show_properties(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.preview.properties_on {
            self.properties(window, cx);
        }
    }

    /// The reader is at `page` of the `pages` of the file shown: where it
    /// opens next time, where a plugin remembers it (issue #90). Not of a
    /// file inside another (an archive's, an email's), written out anew
    /// each time.
    pub(crate) fn note_read(&self, page: u32, pages: u32) {
        if let (true, Some(key), Some(entry)) = (
            self.preview.nested.is_empty(),
            &self.preview.key,
            &self.preview.properties_entry,
        ) && entry.id == key.id
        {
            self.app.note_read(entry, &key.path, page, pages);
        }
    }

    /// One of the panel's switches flipped: the preview's menus go with
    /// the preview, the keyboard leaves a panel that went, and the
    /// window's shape is kept. What the preview read goes at the next
    /// sync (`sync_preview`).
    pub(crate) fn panel_switched(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.preview.previews() {
            self.preview.menu = None;
        }
        if !self.preview.panel_open() && !self.preview.peek {
            window.focus(&self.ui().focus, cx);
        }
        self.remember_session();
        cx.notify();
    }

    /// `ui.properties_count`: count what the folders Properties shows hold
    /// (the selection's, with several selected), or with `stop`, stop
    /// counting, keeping what was counted.
    pub fn properties_count(&mut self, args: &serde_json::Value, cx: &mut Context<Self>) {
        if let Some(count) = self.preview.count.as_mut() {
            count.cancel.cancel();
            count.running = false;
        }
        if !args
            .get("stop")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            self.start_count();
        }
        cx.notify();
    }

    /// What a count asked now counts, as `sync_count` compares it: the
    /// entry shown unless several are selected, else the selection (the
    /// cursor moves within a selection without changing what is counted).
    /// `None` with nothing shown. Walks a selection of several: when the
    /// selection's revision moved, not each wake.
    fn counted_now(&self) -> Option<Counted> {
        let ctx = self.selection_ctx();
        if ctx.count > 1 {
            let ws = self.app.workspace.read();
            let pane = ws.pane(self.pane)?;
            Some(Counted::Selection {
                len: pane.selection.len(),
                stamp: selection_stamp(pane.selection.iter()),
            })
        } else {
            self.preview.key.as_ref().map(|key| Counted::Shown(key.id))
        }
    }

    /// The selection's revision in the pane shown: 0 without one.
    fn selection_revision(&self) -> u64 {
        self.app
            .workspace
            .read()
            .pane(self.pane)
            .map_or(0, |p| p.selection.revision())
    }

    /// Whether the count under way, or done, is still of what Properties
    /// shows. A selection made again of the same entries is (a click on
    /// the row already selected, on the background with nothing
    /// selected): only another entry, another selection or another pane
    /// lets it go.
    fn count_still_shown(&mut self) -> bool {
        let Some(count) = self.preview.count.as_ref() else {
            return true;
        };
        let revision = self.selection_revision();
        let same = still_counts(
            (count.pane, count.counted, count.revision),
            (self.pane, revision),
            || self.counted_now(),
        );
        if same && let Some(count) = self.preview.count.as_mut() {
            count.revision = revision;
        }
        same
    }

    /// The paths a count asked now counts: the selection's with several
    /// selected, else the entry Properties shows (the folder shown, with
    /// nothing selected).
    fn count_subject(&self) -> Vec<std::path::PathBuf> {
        if self.selection_ctx().count > 1 {
            self.app
                .selected_refs(self.pane)
                .into_iter()
                .map(|r| r.path)
                .collect()
        } else {
            self.preview.key.iter().map(|k| k.path.clone()).collect()
        }
    }

    /// Whether what Properties shows holds a folder to count, a package
    /// included.
    fn count_has_folders(&self) -> bool {
        let ctx = self.selection_ctx();
        if ctx.count > 1 {
            ctx.holds_folders
        } else {
            self.preview.key.is_some() && self.preview.info.holds_folders
        }
    }

    /// Count what Properties shows, on a worker, reporting as it goes
    /// (`fs::count::REPORT_EVERY`); the count before is stopped. The count
    /// is the pane's location's work: going elsewhere stops it at once,
    /// before any frame (`Pane::location_lifetime`).
    fn start_count(&mut self) {
        let paths = self.count_subject();
        let Some(counted) = self.counted_now() else {
            return;
        };
        if paths.is_empty() {
            return;
        }
        if let Some(before) = self.preview.count.take() {
            before.cancel.cancel();
        }
        self.preview.count_generation += 1;
        let generation = self.preview.count_generation;
        let Some(cancel) = self
            .app
            .workspace
            .read()
            .pane(self.pane)
            .map(skwir_core::workspace::Pane::location_lifetime)
        else {
            return;
        };
        self.preview.count = Some(Counting {
            pane: self.pane,
            counted,
            revision: self.selection_revision(),
            now: skwir_core::fs::count::Count::default(),
            running: true,
            cancel: cancel.clone(),
            generation,
        });
        let tx = self.preview.count_tx.clone();
        let wake = self.waker();
        let reads = skwir_core::fs::reach::Reads::first(&paths);
        self.app.scheduler.spawn_reading(
            reads,
            skwir_core::scheduler::Priority::Normal,
            "properties-count",
            cancel.clone(),
            move || {
                let said = |now: &skwir_core::fs::count::Count, ended: bool| {
                    if tx.send((generation, *now, ended)).is_ok() {
                        wake();
                    }
                };
                let last = skwir_core::fs::count::count(
                    &paths,
                    &cancel,
                    skwir_core::fs::count::REPORT_EVERY,
                    |now| said(now, now.done),
                );
                // Stopped: what it had when it stopped, and that it ended.
                if !last.done {
                    said(&last, true);
                }
            },
        );
    }

    /// Let go of a count of what Properties no longer shows, take what a
    /// count sent, and count what `ui.properties` opened on once it shows.
    fn sync_count(&mut self, cx: &mut Context<Self>) {
        if !self.count_still_shown()
            && let Some(count) = self.preview.count.take()
        {
            count.cancel.cancel();
            cx.notify();
        }
        while let Ok((generation, now, ended)) = self.preview.count_rx.try_recv() {
            if let Some(count) = self
                .preview
                .count
                .as_mut()
                .filter(|count| count.generation == generation)
            {
                count.now = now;
                count.running &= !ended;
                cx.notify();
            }
        }
        if self.preview.count_wanted && self.preview.key.is_some() {
            self.preview.count_wanted = false;
            if self.preview.count.is_none() && self.count_has_folders() {
                self.start_count();
                cx.notify();
            }
        }
    }

    /// Whether `ui.properties` would hide Properties: its switch is on,
    /// whatever is shown. What the menu's item says.
    pub fn properties_hide(&self) -> bool {
        self.preview.properties_on
    }

    /// `ui.preview_copy_path`: the path of what is shown, as text.
    /// `ui.preview_invoke { command, args? }`: run `command` with what
    /// the preview shows added to its arguments: the file (`entries`, the
    /// entry shown, a link itself as the file menu names it: where things
    /// go beside it; a command follows it to what it reads), its pane, the
    /// page shown (`page`, from 1, for a document's pages) and how many it
    /// has (`count`), the way it says it reads (`reads`, where it says
    /// so), and what is selected (`selection`). What a plugin's
    /// items of the preview's menu run (`preview_items`), and its
    /// keys there: the shell names no plugin. The user's alone: an agent
    /// names what it means itself. Run as the window runs any command
    /// (`Shell::run`): a plan it answers applies as the user's action.
    pub fn preview_invoke(
        &mut self,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = args.get("command").and_then(serde_json::Value::as_str) else {
            return;
        };
        let Some((entry, pane)) = self.preview.about() else {
            self.set_status(
                words!(
                    preview_nothing_shown = "Nothing is shown",
                    note = "Said where a command about the file shown is run and the preview shows none."
                ),
                true,
                cx,
            );
            return;
        };
        let mut given = args
            .get("args")
            .filter(|args| args.is_object())
            .cloned()
            .unwrap_or_else(|| serde_json::json!({}));
        given["entries"] = serde_json::json!([skwir_core::op::EntryArg::from(entry)]);
        // What the preview knows goes only where the command takes it: an
        // argument a command does not take is refused (`CommandSpec::
        // accepts`), and Reduce Size takes no page.
        let spec = self.app.commands.get(name);
        let takes = |arg: &str| spec.as_ref().is_some_and(|spec| spec.accepts(arg));
        if takes("pane") {
            given["pane"] = serde_json::json!(pane);
        }
        if let Some(session) = &self.preview.reader.session {
            if takes("page") {
                given["page"] = serde_json::json!(self.preview.page);
            }
            if takes("count") {
                given["count"] = serde_json::json!(session.info().pages);
            }
        }
        // The way the document shown says it reads (a PDF's, a manga's, a
        // book's page progression, HTML's `dir`): its reader's, else its
        // inspection's. What says nothing is told by whoever makes it.
        let reads = match &self.preview.reader.session {
            Some(session) => session.info().direction,
            None => match &self.preview.content {
                Some(PreviewContent::Inspection(display)) => display.data.direction,
                _ => None,
            },
        };
        if let Some(reads) = reads.filter(|_| takes("reads")) {
            given["reads"] = serde_json::json!(reads);
        }
        if takes("selection")
            && let Some(text) = self.preview_selected_text()
        {
            given["selection"] = serde_json::json!(text);
        }
        let name = name.to_owned();
        self.run(&name, given, window, cx);
    }

    /// What is selected in the preview, as text: in a structured preview,
    /// or on a document's page.
    fn preview_selected_text(&self) -> Option<String> {
        let text = match &self.preview.content {
            Some(PreviewContent::Inspection(display)) => self
                .preview
                .inspection
                .selection
                .and_then(|selection| selection.text(&display.data.blocks)),
            _ => crate::reader::selected(self),
        };
        text.filter(|text| !text.is_empty())
    }

    /// What the preview holds, as the `when` of an item of its menu reads
    /// it: `pages` (a document's), `picture`, `text` (a structured
    /// preview), and `selection` when something is selected.
    fn preview_tokens(&self) -> Vec<&'static str> {
        let mut tokens = Vec::new();
        if self.preview.reader.session.is_some() {
            tokens.push("pages");
        }
        match &self.preview.content {
            Some(PreviewContent::Inspection(_)) => tokens.push("text"),
            Some(PreviewContent::Image { document: None, .. }) => tokens.push("picture"),
            _ => {}
        }
        if self.preview.inspection.selection.is_some() || self.preview.reader.selection.is_some() {
            tokens.push("selection");
        }
        tokens
    }

    /// What the entry the preview shows is, for a menu's `kind:` and
    /// `has:` ([`shown_types`]), its entry as its pane lists it.
    fn preview_types(&self) -> skwir_platform::mime::SelectionTypes {
        let Some(key) = self.preview.key.as_ref() else {
            return skwir_platform::mime::SelectionTypes::default();
        };
        // The file standing for the folder, by its name: what More is about.
        if let Some(file) = self.preview.stand_in() {
            return shown_types(None, Some(&file.entry));
        }
        let listed = {
            let ws = self.app.workspace.read();
            ws.pane(key.pane)
                .and_then(|pane| pane.entry(key.id))
                .map(skwir_core::Entry::typed)
        };
        shown_types(listed, key.content.as_ref())
    }

    /// The plugins' items of the preview's menu (`MenuItem::menu`
    /// `preview`) that hold for what it shows, in their order, each as it
    /// was registered: the window runs it with what it shows
    /// (`ui.preview_invoke`).
    pub(crate) fn preview_items(&self) -> Vec<skwir_core::registry::MenuItem> {
        self.preview_menu_parts().0
    }

    /// The plugins' items of the preview's menu and its sources
    /// (`MenuSource::menu` `preview`) whose `when` holds for what it shows,
    /// the items in their order.
    fn preview_menu_parts(
        &self,
    ) -> (
        Vec<skwir_core::registry::MenuItem>,
        Vec<skwir_core::registry::MenuSource>,
    ) {
        if self.preview.key.is_none() {
            return (Vec::new(), Vec::new());
        }
        let tokens = self.preview_tokens();
        let all = self.app.registry.menus.all();
        let sources: Vec<_> = self
            .app
            .registry
            .menu_sources
            .all()
            .into_iter()
            .filter(|source| source.menu == "preview")
            .collect();
        // `kind:` and `has:` read the type of the entry shown, worked out
        // only when an item asks.
        let asks = all
            .iter()
            .filter(|item| item.menu == "preview")
            .map(|item| item.when.as_deref())
            .chain(sources.iter().map(|source| source.when.as_deref()))
            .any(crate::menu::asks_types);
        let types = if asks {
            self.preview_types()
        } else {
            skwir_platform::mime::SelectionTypes::default()
        };
        let token = |token: &str| {
            types
                .token(token)
                .unwrap_or_else(|| tokens.contains(&token))
        };
        // Each word must hold; `a|b` when either does, `!a` when it does not.
        let holds = |when: Option<&str>| {
            when.is_none_or(|when| {
                when.split_whitespace()
                    .all(|word| match word.strip_prefix('!') {
                        Some(not) => !token(not),
                        None => word.split('|').any(&token),
                    })
            })
        };
        let mut items: Vec<_> = all
            .into_iter()
            .filter(|item| item.menu == "preview" && holds(item.when.as_deref()))
            .collect();
        items.sort_by_key(|item| item.order);
        let sources = sources
            .into_iter()
            .filter(|source| holds(source.when.as_deref()))
            .collect();
        (items, sources)
    }

    /// What More holds about the entry shown (`preview_bar::Bar::always`):
    /// opening it, copying its path, what plugins add to the preview's
    /// menu, run with what it shows (`ui.preview_invoke`), and what the
    /// menu's sources answer in place of what they replace (the default
    /// application in place of Open externally, the others in an Open With
    /// submenu), in their order. Asked as More opens, never while drawing,
    /// a source asked with what the menu gives: the file shown, as its
    /// pane lists it (`entries`), and its pane (`menu::context_items`).
    /// For a folder shown by its README or its cover, that file
    /// (`PreviewState::about`), as the bar is: Open With answers for it
    /// where the pane lists it (the folder the pane is in), Open externally
    /// and Copy path everywhere.
    pub(crate) fn preview_entry_items(
        &self,
    ) -> (Vec<skwir_core::registry::MenuItem>, crate::menu::Refill) {
        use skwir_core::command::Invocation;
        use skwir_core::registry::MenuItem;
        let Some((about, pane)) = self.preview.about() else {
            return (Vec::new(), crate::menu::Refill::default());
        };
        let mut items = own_entry_items(self.viewer.is_some());
        let (plugins, sources) = self.preview_menu_parts();
        items.extend(plugins.into_iter().map(|item| MenuItem {
            command: Invocation::with_args(
                "ui.preview_invoke",
                &serde_json::json!({ "command": item.command.name, "args": item.command.args }),
            ),
            ..item
        }));
        let shown = skwir_core::op::EntryArg::from(about);
        let asked = sources
            .into_iter()
            .map(|source| {
                let command = source
                    .command
                    .clone()
                    .with("entries", serde_json::json!([shown]))
                    .with("pane", pane);
                (source, command)
            })
            .collect();
        let (items, refill) = self.ask_menu_sources(items, asked);
        // What the window runs of them (ADR-144, 1; ADR-151, 5): an
        // application to open the file with, Print…, opening it elsewhere
        // are no rows of a dialog's window, and what changes the file
        // (Reduce Size…) none of a viewer's.
        (self.items_run_here(items), refill)
    }

    /// Whether More is open and a source it asked learned more since.
    pub(crate) fn preview_more_moved(&self) -> bool {
        self.preview
            .menu
            .as_ref()
            .is_some_and(|popup| popup.kind == "preview")
            && self.preview.menu_refill.moved()
    }

    /// More's rows about the entry made again, the sources that learned
    /// more asked again as they were (`menu::Refill::again`): each row,
    /// and each row of the submenu open, keeps its focus, so the keyboard
    /// stays on its row (`more_rows`, `Submenu::refill`).
    pub(crate) fn refill_preview_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut refill = std::mem::take(&mut self.preview.menu_refill);
        let (items, fresh) = refill.again(|command| self.source_answer(command));
        let mut items = self.items_run_here(items);
        crate::menu::keep_state(&mut items, &self.preview.menu_entry, &fresh);
        self.preview.menu_entry = items;
        self.preview.menu_refill = refill;
        self.key_popup_rows(window, cx);
    }

    pub fn preview_copy_path(&mut self, cx: &mut Context<Self>) {
        let Some((entry, _)) = self.preview.about() else {
            return;
        };
        // Written lossily, a path that is not text would name another file.
        let Some(path) = entry.path.to_str().map(str::to_owned) else {
            self.set_status(crate::properties::not_text(), true, cx);
            return;
        };
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(path));
        self.set_status(
            words!(
                preview_copied_path = "Copied the path",
                note = "Said as the path of the file shown was copied."
            ),
            false,
            cx,
        );
    }

    /// Zoom what is looked at; size what is read. A book its engine laid out
    /// into pages (`MuPDF`'s) is read, not looked at: its steps change the text
    /// size and lay it out again, while a chosen zoom or fit still zooms its
    /// pages.
    pub fn preview_zoom(&mut self, direction: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.map_zoom(direction, cx) || self.model_zoom(direction, cx) {
            return;
        }
        if matches!(direction, "in" | "out" | "reset") && self.reader_reflows() {
            // In the preview's steps, of Reading's 100 %, as an inspection's
            // (ADR-117); reset follows Reading's setting again (`None`).
            let sizes = cx.global::<Theme>().sizes;
            let now = self
                .preview
                .text_percent
                .unwrap_or_else(|| sizes.step(crate::sizes::Part::Reading));
            self.preview.text_percent = matches!(direction, "in" | "out")
                .then(|| crate::sizes::preview_stepped(now, direction == "in"));
            self.follow_book_size(window, cx);
            return;
        }
        // A film has no Fit width (`ShownAs::Film`): asked, it is fitted.
        let direction = if direction == "width" && self.preview.shows_film() {
            "reset"
        } else {
            direction
        };
        // A step from Fit or Fit width starts at the scale they show, so
        // Zoom out never makes a large picture larger.
        let shown = self.preview.zoom.or_else(|| self.picture_scale());
        self.preview.fit_width = direction == "width";
        self.preview.zoom = match direction {
            "in" => Some(shown.map_or(1.0, |z| (z * 1.25).clamp(MIN_ZOOM, MAX_ZOOM))),
            "out" => Some(shown.map_or(0.75, |z| (z / 1.25).clamp(MIN_ZOOM, MAX_ZOOM))),
            value => value
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(MIN_ZOOM, MAX_ZOOM)),
        };
        cx.notify();
    }

    /// Ctrl and the wheel over a picture or a page: zoom as the zoom keys
    /// do, keeping what is under the pointer (in the window) where it is,
    /// as image and document viewers do. A book laid out again, or a zoom
    /// at its limit, moves nothing.
    pub(crate) fn preview_zoom_toward(
        &mut self,
        direction: &str,
        pointer: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (zoom, fit_width) = (self.preview.zoom, self.preview.fit_width);
        self.preview_zoom(direction, window, cx);
        let Some(to) = self.preview.zoom.filter(|to| Some(*to) != zoom) else {
            return;
        };
        match &self.preview.content {
            Some(PreviewContent::Image {
                document: Some(page),
                ..
            }) => {
                let opened = (page.page, (page.width, page.height));
                self.reader_zoom_toward(opened, (zoom, fit_width), to, pointer);
            }
            Some(content @ PreviewContent::Image { width, height, .. }) => {
                let before = Lay {
                    own: (*width as f32, *height as f32),
                    zoom,
                    fit_width,
                    shown_as: ShownAs::of(content).unwrap_or(ShownAs::Picture),
                };
                zoom_toward(&self.preview.picture_scroll, before, to, pointer);
            }
            _ => {}
        }
    }

    /// The scale Fit or Fit width shows the picture or the film at, from the
    /// bounds its container had in the last prepaint (`Lay::scale`); a
    /// document's pages', as they reported it (`Shell::document_shown`).
    /// Read when a key asks, never to lay anything out. `None` before it
    /// was drawn.
    fn picture_scale(&self) -> Option<f32> {
        let (scroll, lay) = match &self.preview.content {
            Some(
                content @ PreviewContent::Image {
                    width,
                    height,
                    document: None,
                    ..
                },
            ) => (
                &self.preview.picture_scroll,
                Lay {
                    own: (*width as f32, *height as f32),
                    zoom: None,
                    fit_width: self.preview.fit_width,
                    shown_as: ShownAs::of(content)?,
                },
            ),
            // A document's pages report the scale they are shown at.
            Some(PreviewContent::Image {
                document: Some(_), ..
            }) => return self.preview.reader.shown_scale,
            _ => return None,
        };
        let bounds = scroll.bounds().size;
        let scale = lay.scale((f32::from(bounds.width), f32::from(bounds.height)));
        (scale.is_finite() && scale > 0.).then_some(scale)
    }

    /// A picture covers more device pixels than it has (a zoom, a high-density
    /// panel): read it again with `side` pixels on its longer side, where
    /// it is. The zoom, the scroll and the page stay; the pixels are
    /// replaced when they arrive, the old ones evicted like any content's.
    pub(crate) fn sharpen_picture(
        &mut self,
        side: u32,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match &self.preview.content {
            // A film's or a track's picture shown as its player's: read
            // again alone, never with a second player (`sharpen_poster`).
            Some(PreviewContent::Image {
                document: None,
                detail: Some(PreviewInfo::Video { seconds, .. }),
                ..
            }) if self.shows_player() => {
                let seconds = *seconds;
                if side > self.preview.picture_side && self.preview.media.poster_shown() {
                    self.preview.picture_side = side;
                    self.sharpen_poster(side, seconds);
                }
                return;
            }
            Some(PreviewContent::Image { document: None, .. }) => {
                if side <= self.preview.picture_side {
                    return;
                }
                self.preview.picture_side = side;
            }
            _ => return,
        }
        tracing::debug!(side, "draw the picture sharper");
        self.cancel_pending_preview();
        self.preview.refresh = true;
        self.preview.phase = PreviewPhase::Queued;
        cx.notify();
    }

    /// A picture fitted in its room, decoded while stepping (`Cover::Quick`):
    /// once the walk has rested on it `SETTLE`, it is asked at its side
    /// (`settle_picture`). Another step, or anything shown in its place,
    /// lets the wait go.
    fn arm_settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fitted = !self.preview.exact
            && self.preview.picture_side == 0
            && matches!(
                self.preview.content,
                Some(PreviewContent::Image {
                    document: None,
                    detail: None,
                    pixels: Pixels::Own,
                    ..
                })
            );
        if !fitted {
            self.preview.settle = None;
            return;
        }
        let key = self.preview.key.clone();
        self.preview.settle = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.preview.key == key {
                    this.settle_picture(window, cx);
                }
            });
        }));
    }

    /// The walk stopped on a picture decoded while stepping: from now on it
    /// is asked at its side, and decoded again at it where it was short
    /// (ADR-146, 6). In place: the zoom and the scroll stay.
    fn settle_picture(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.preview.settle = None;
        if self.preview.exact || self.preview.picture_side > 0 {
            return;
        }
        self.preview.exact = true;
        let Some(PreviewContent::Image {
            image,
            width,
            height,
            document: None,
            detail: None,
            pixels: Pixels::Own,
            ..
        }) = &self.preview.content
        else {
            return;
        };
        let Some(room) = self.preview.area.last_room() else {
            return;
        };
        let own = (*width, *height);
        let wanted =
            room.side(own)
                .min(own.0.max(own.1))
                .min(skwir_platform::picture::side_within(
                    own.0,
                    own.1,
                    skwir_platform::inspection::limits::PICTURE_HELD,
                ));
        let size = image.size(0);
        let raster = size.width.0.max(size.height.0) as f32;
        if raster * 1.02 >= wanted as f32 {
            return;
        }
        tracing::debug!(
            raster,
            wanted,
            "the walk stopped: draw the picture at its side"
        );
        self.preview.settled = wanted;
        self.cancel_pending_preview();
        self.preview.refresh = true;
        self.preview.phase = PreviewPhase::Queued;
        cx.notify();
    }

    /// A picture zoomed past what is held of it whole (ADR-146, 5): decode
    /// `region` of it (its own pixels, as shown) at the scale where its
    /// longer side is `side`, to draw over the whole (`picture`). What
    /// shows stays until it comes; asked again, the last ask wins.
    pub(crate) fn sharpen_region(&mut self, region: [u32; 4], side: u32) {
        if self.preview.detail_wanted == Some((region, side)) {
            return;
        }
        let Some(key) = self.preview.key.clone() else {
            return;
        };
        let Some(entry) = key.content.clone() else {
            return;
        };
        let Some(PreviewContent::Image {
            width,
            height,
            document: None,
            detail: None,
            pixels: Pixels::Own,
            ..
        }) = &self.preview.content
        else {
            return;
        };
        let own = (*width, *height);
        // What was read of the file shown, as its request has it.
        let request = skwir_core::preview::PreviewRequest {
            held: self.preview.held_of(&entry),
            entry,
            mime: self.preview.info.mime.clone(),
            page: 1,
            seconds: None,
            max_side: side,
            text_size: None,
            fit: None,
        };
        self.preview.detail_wanted = Some((region, side));
        tracing::debug!(?region, side, "draw a region sharper");
        let reads = skwir_core::fs::reach::Reads::content(&request.entry);
        let wake = self.waker();
        self.preview.detail_asked.ask_waking(
            &self.app,
            reads,
            self.app.lifetime(),
            Priority::Visible,
            "picture-region",
            wake,
            move |cancel| {
                let held = request.held()?;
                let image =
                    decode_region(&held, request.mime.as_deref(), own, region, side, cancel)?;
                Ok(Detail {
                    key,
                    region,
                    side,
                    image,
                })
            },
        );
    }

    /// A region drawn sharper, once decoded, in place of the one shown,
    /// if it is still of the file shown.
    pub fn sync_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.preview.detail_asked.take() {
            Some(Ok(detail)) if self.preview.key.as_ref() == Some(&detail.key) => {
                if let Some(old) = self.preview.detail.replace(detail) {
                    cx.drop_image(old.image, Some(window));
                }
                cx.notify();
            }
            Some(Ok(detail)) => cx.drop_image(detail.image, Some(window)),
            Some(Err(error)) => tracing::debug!("region not drawn sharper: {error:#}"),
            None => {}
        }
    }

    /// The picture is shown no larger than what is held of it whole (zoomed
    /// out again): what showed past it, and what was asked, goes, its
    /// pixels and their GPU copy with it.
    pub(crate) fn detail_unneeded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview.detail.is_some() || self.preview.detail_wanted.is_some() {
            self.let_detail_go(window, cx);
            cx.notify();
        }
    }

    /// Let go of what showed of the picture past what was held of it whole,
    /// and of what was asked.
    fn let_detail_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preview.detail_asked.forget();
        self.preview.detail_wanted = None;
        if let Some(detail) = self.preview.detail.take() {
            cx.drop_image(detail.image, Some(window));
        }
    }

    /// The poster shows more pixels than it has (a larger panel, the
    /// whole screen): read it again at `side` alone, the frame it shows
    /// (`seconds`), never with a second player. The one shown stays until
    /// the sharper comes (`sync_poster`): only its sharpness changes.
    pub(crate) fn sharpen_poster(&mut self, side: u32, seconds: f64) {
        let Some(entry) = self
            .preview
            .key
            .as_ref()
            .and_then(|key| key.content.clone())
        else {
            return;
        };
        let held = self.preview.held_of(&entry);
        let request = skwir_core::preview::PreviewRequest {
            entry,
            mime: self.preview.info.mime.clone(),
            page: 1,
            seconds: Some(seconds),
            max_side: side,
            text_size: None,
            fit: None,
            held,
        };
        tracing::debug!(side, "draw the poster sharper");
        let previews = Arc::clone(&self.app.previews);
        self.preview.media.sharper.ask(
            &self.app,
            skwir_core::fs::reach::Reads::content(&request.entry),
            self.app.lifetime(),
            skwir_core::scheduler::Priority::Visible,
            "poster",
            move |cancel| crate::preview::media_picture(&previews, &request, cancel),
        );
    }

    /// Whether the reader shows a book its engine laid out into pages.
    pub(crate) fn reader_reflows(&self) -> bool {
        self.preview
            .reader
            .session
            .as_ref()
            .is_some_and(|session| session.info().reflowable)
    }

    /// Reading's size changed (ADR-117): the book shown follows it
    /// (`follow_book_size`).
    pub(crate) fn reading_size_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_book_size(window, cx);
    }

    /// A book its engine laid out is laid out again, where the reader is,
    /// when it was asked at another size than it should be at now
    /// (`PreviewState::book_text_size`): a size chosen for it, or Reading's
    /// changed (ADR-117). Asked again as its session comes, so a size
    /// changed while it was being laid out is not lost.
    pub(crate) fn follow_book_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.preview.book_text_size(&cx.global::<Theme>().sizes);
        if self.reader_reflows() && book_size_moved(self.preview.laid_out_at, wanted) {
            self.relayout(window, cx);
        }
    }

    /// Lay the book out again at the size it should be at, where the reader
    /// is: its pages are others now, so the reader finds what it was
    /// reading in them (`reader_anchor`, `reader_land`).
    fn relayout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor = self.reader_anchor();
        self.reader_reopen(window, cx);
        self.preview.reader.relayout = Some(anchor);
        self.cancel_pending_preview();
        self.preview.phase = PreviewPhase::Queued;
        cx.notify();
    }

    /// `ui.toggle_preview` (F11, the Preview button): flip the Preview
    /// switch. The panel stays while Properties is on.
    pub fn toggle_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preview.preview_on = !self.preview.preview_on;
        self.panel_switched(window, cx);
    }

    /// The Preview switch on, for a press that asks to see something only
    /// the preview shows (the pinned track, `player_reveal`).
    pub(crate) fn preview_switch_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.preview.preview_on {
            self.preview.preview_on = true;
            self.panel_switched(window, cx);
        }
    }

    pub fn open_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preview.peek_press = None;
        if self.cursor_id().is_none() {
            self.set_status(
                words!(
                    preview_nothing_to_peek = "nothing to peek at",
                    note = "Said where peek (the preview over the window) is asked with no file under the cursor."
                ),
                false,
                cx,
            );
            return;
        }
        self.preview.menu = None;
        let focus = cx.focus_handle();
        window.focus(self.preview.media.focus.as_ref().unwrap_or(&focus), cx);
        self.preview.peek_focus = Some(focus);
        self.preview.peek = true;
        // Laid out in peek from now on: what is asked fits there, and what
        // was read ahead for the panel is read again for it.
        self.preview.area.moved();
        self.read_ahead_next(window, cx);
        cx.notify();
    }

    pub fn close_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A viewer's card is its window: whatever ends peek there (its ×,
        // `ui.peek_close`, `ui.preview_close`) closes it (ADR-151, 4).
        if self.viewer.is_some() {
            self.close_window(window, cx);
            window.remove_window();
            return;
        }
        self.exit_fullscreen(window, cx);
        if let Some(session) = &self.preview.media.session {
            let _ = session.control(skwir_core::media::Control::Play(false));
        }
        self.preview.menu = None;
        let left = self.preview.peek;
        if left {
            // Laid out in the panel again.
            self.preview.area.moved();
        }
        self.preview.peek = false;
        self.preview.peek_focus = None;
        self.preview.peek_press = None;
        // What was read ahead for peek is read again for the panel, where
        // it still shows.
        if left && self.preview.panel_open() {
            self.read_ahead_next(window, cx);
        }
        window.focus(&self.ui().focus, cx);
        cx.notify();
    }

    /// `ui.peek` run: peek opened by a key's press keeps the key, so that
    /// let go after it was held, the key closes peek again (ADR-066).
    pub fn peek_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_peek(window, cx);
        if self.preview.peek
            && let Some(key) = window.key_down_event().filter(|key| !key.is_held)
        {
            self.preview.peek_press = Some(PeekPress::new(&key.keystroke.key));
        }
    }

    /// A key let go: the one that opened peek closes it if it was held and
    /// peek was not put to use meanwhile.
    pub fn peek_key_released(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let closes = self
            .preview
            .peek_press
            .take_if(|press| press.key == key)
            .is_some_and(|press| press.closes());
        if closes && self.preview.peek {
            self.close_peek(window, cx);
        }
    }

    /// The desktop's thumbnail of the track playing: its cover, until the
    /// poster's.
    pub fn cover_thumbnail(&self) -> skwir_core::thumbs::ThumbState {
        use skwir_core::thumbs::{ThumbRequest, ThumbSize, ThumbState};
        let Some(content) = self
            .preview
            .key
            .as_ref()
            .and_then(|key| key.content.clone())
        else {
            return ThumbState::Unavailable;
        };
        self.app.thumbnails.get_for(
            self.thumb_asker(),
            ThumbRequest {
                entry: content,
                mime: self.preview.info.mime.clone().map(Into::into),
                mtime: self.preview.version.as_ref().and_then(|v| v.modified),
                size: ThumbSize::Large,
            },
            Priority::Visible,
        )
    }

    /// `ui.preview_close`: peek closed, else the Preview switch turned off
    /// (Properties, on, keep the panel).
    pub fn preview_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview.peek {
            self.close_peek(window, cx);
        } else {
            self.preview.preview_on = false;
            self.panel_switched(window, cx);
        }
    }

    pub fn toggle_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview.peek {
            self.close_peek(window, cx);
        } else {
            self.open_peek(window, cx);
        }
    }

    /// The widest the panel may be in this window: everything the panes and
    /// the sidebar do not need. The window's width is known before layout.
    pub fn preview_width_limit(&self, window: &Window) -> f32 {
        self.panels(window).preview_limit
    }

    /// The tallest the panel may be at the bottom: everything the stacked
    /// panes, their rows and footers, and the tab strip do not need.
    /// How tall the panel at the bottom wants to be: as dragged, else the
    /// default with the pinned player's dock added under it, so a pin does
    /// not take its room from the preview. `preview_height_limit` bounds it.
    pub fn preview_panel_height(&self) -> f32 {
        self.preview.height.unwrap_or_else(|| {
            DEFAULT_HEIGHT
                + if self.dock_shown() {
                    self.player.height
                } else {
                    0.
                }
        })
    }

    pub fn preview_height_limit(&self, window: &Window) -> f32 {
        let scale = crate::sizes::Scale::of(window);
        let window = f32::from(crate::title_bar::body(window).size.height);
        max_height(window, self.panes_down(), scale)
    }

    /// How many panes share the window's width, and its height.
    pub fn panes_across(&self) -> usize {
        if self.layout.stacked() {
            1
        } else {
            self.panes.len()
        }
    }

    pub fn panes_down(&self) -> usize {
        if self.layout.stacked() {
            self.panes.len()
        } else {
            1
        }
    }

    fn on_resize_drag(
        &mut self,
        ev: &DragMoveEvent<ResizeHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // As a card, its end edge is the frame's (the window's right, its
        // left mirrored), the pointer in the middle of the gutter at its
        // start.
        let theme = cx.global::<Theme>().clone();
        let inset = self.frame_inset(&theme, window);
        let mut room = crate::title_bar::body(window);
        room.origin.x += px(inset.left);
        room.size.width -= px(inset.left + inset.right);
        let width = f32::from(crate::sides::from_end_edge(room, ev.event.position.x))
            - crate::terminal::half_gutter(cx);
        self.preview.width = width.min(self.preview_width_limit(window)).max(MIN_WIDTH);
        cx.notify();
    }

    /// The top edge of the panel at the bottom follows the pointer; its
    /// bottom is the window's foot.
    fn on_resize_height_drag(
        &mut self,
        ev: &DragMoveEvent<ResizeHeightHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let theme = cx.global::<Theme>().clone();
        let bottom = f32::from(crate::title_bar::body(window).bottom())
            - self.frame_inset(&theme, window).bottom
            - self.preview_foot(&theme, window);
        let y = f32::from(ev.event.position.y) + crate::terminal::half_gutter(cx);
        self.preview.height =
            Some((bottom - y).clamp(MIN_HEIGHT, self.preview_height_limit(window)));
        cx.notify();
    }

    /// Root-level hook so edge drags are tracked anywhere in the window.
    pub fn resize_hook<E: InteractiveElement>(&self, el: E, cx: &mut Context<Self>) -> E {
        el.on_drag_move(cx.listener(Self::on_resize_drag))
            .on_drag_move(cx.listener(Self::on_resize_height_drag))
            .on_drag_move(cx.listener(Self::on_sidebar_drag))
            .on_drag_move(cx.listener(Self::on_dock_drag))
            .on_drag_move(cx.listener(Self::on_column_drag))
            .on_drag_move(cx.listener(Self::on_columns_drag))
            .on_drag_move(cx.listener(Self::on_table_column_drag))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    // An edge has no drag-end of its own; this is it.
                    this.columns_resizing = None;
                    this.remember_session();
                }),
            )
    }
}

/// What the entry the preview shows is, for a menu's `kind:` and `has:`,
/// as the file menu reads a selection's (`selection_types`): `listed`, how
/// the listed entry is typed (`Entry::typed`). An entry no longer listed
/// is typed by the name of what is read to show it (`content`,
/// `Entry::content`); when nothing is read (a pipe, a link that leads
/// nowhere, a package), it is no type a menu names.
fn shown_types(
    listed: Option<skwir_core::Typed>,
    content: Option<&EntryRef>,
) -> skwir_platform::mime::SelectionTypes {
    let typed = listed.or_else(|| {
        Some(skwir_core::Typed::Name(
            content?.path.file_name()?.to_owned(),
        ))
    });
    match typed {
        Some(typed) => skwir_platform::mime::SelectionTypes::of([&typed]),
        None => skwir_platform::mime::SelectionTypes::default(),
    }
}

/// Everything under the header's card: Properties, then the toolbar and the
/// content (`body`). This is the one place Properties is put, for every kind
/// of preview: right under the card that opens it, above the toolbar,
/// whether a preview follows or not, and above the container's view and
/// the member alike when a member is shown under its container's view
/// (`members::split`), since it is about what the card names: the
/// container. `body` never draws it, so nothing a kind or the split does
/// can come between the card and Properties. `wide` is whether the room is wider than tall.
fn under_card(
    shell: &Shell,
    theme: &Theme,
    under: Under,
    grounds: crate::theme::Grounds,
    cx: &mut Context<Shell>,
) -> AnyElement {
    use crate::properties::Room;
    let Under {
        previews,
        interactive,
        wide,
        headed,
    } = under;
    // A page set aside (ADR-167) keeps the member's side too: its keys.
    let kept = interactive && (shell.preview.parked().is_some() || shell.preview.set_aside());
    // Properties, while its switch is on: over the preview or above kept
    // rows; with nothing to preview (a folder, an unknown file, an error)
    // as tall as it says, the toolbar and what the content says (why the
    // preview failed) right under it; alone in the panel while `previews`
    // is off. While peek shows the preview, the panel behind it is only a
    // picture and keeps Properties only where nothing else is drawn.
    let room = crate::properties::room(shell, previews, wide);
    let details = Some(())
        .filter(|()| interactive || matches!(room, Room::Panel | Room::Whole))
        .and_then(|()| crate::properties::render(shell, theme, room, grounds, headed, cx));
    if !previews {
        // Properties fills the panel (`Room::Panel`) on its own ground;
        // with nothing to say, the room is painted instead. Once either
        // way: a see-through ground painted twice shows less of what is
        // behind (shell.md, "The window's grounds are painted once").
        let room = div().flex_1().min_h_0().min_w_0().flex().flex_col();
        return match details {
            Some(details) => room.child(details),
            None => room.bg(grounds.read),
        }
        .into_any_element();
    }
    let body = body(shell, theme, interactive, grounds, cx);
    let body = if kept {
        crate::members::split(body, wide, None, shell, grounds, cx)
    } else {
        body
    };
    // Over a preview, Properties takes its share of the room, at the
    // preview's left in a room wider than tall, and the edge between them
    // is dragged.
    let over = details.is_some() && matches!(room, Room::Above | Room::Beside);
    let beside = over && room == Room::Beside;
    div()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .flex()
        .when(!beside, gpui::Styled::flex_col)
        .when(over, |d| {
            d.on_drag_move(cx.listener(Shell::on_properties_drag))
        })
        .children(details)
        .child(if over {
            crate::properties::edged(body, room, cx)
        } else {
            body
        })
        .into_any_element()
}

/// What `under_card` draws under the header: whether the preview is drawn
/// beside Properties (the panel's Preview switch, or peek), whether it
/// takes the keyboard (the panel is only a picture while peek shows),
/// whether the room is wider than tall, and whether the header above it is
/// drawn (`ui.preview_header`, `ui.peek_header`): hidden, Properties says
/// what it said.
#[derive(Clone, Copy)]
// Independent facts of the room, not states of one thing.
#[allow(clippy::struct_excessive_bools)]
struct Under {
    previews: bool,
    interactive: bool,
    wide: bool,
    headed: bool,
}

/// What `under_card` holds, as cards on the frame (`Theme::cards`, ADR-123),
/// the header (`heading`, none while it is hidden) heading the first:
/// Properties' (the header with it), the preview's (its toolbar and
/// content), or a container's kept rows and its member's (`members::split`).
/// Each pair is apart by a gutter that is the edge between them; with
/// nothing to preview, Properties as tall as it says and the reason under
/// it, apart by a gutter alone.
#[allow(clippy::too_many_arguments)] // `under_card`'s, and the header
fn cards_under(
    shell: &Shell,
    theme: &Theme,
    previews: bool,
    interactive: bool,
    wide: bool,
    grounds: crate::theme::Grounds,
    heading: Option<AnyElement>,
    cx: &mut Context<Shell>,
) -> AnyElement {
    use crate::properties::Room;
    let kept = interactive && (shell.preview.parked().is_some() || shell.preview.set_aside());
    let room = crate::properties::room(shell, previews, wide);
    // Properties fills its card, which takes the room's size.
    let inner = match room {
        Room::Panel | Room::Beside => Room::Panel,
        Room::Whole | Room::Above => Room::Whole,
    };
    let headed = heading.is_some();
    let details = Some(())
        .filter(|()| interactive || matches!(room, Room::Panel | Room::Whole))
        .and_then(|()| crate::properties::render(shell, theme, inner, grounds, headed, cx));
    // A card's header or toolbar is a band of the chrome, what it holds at
    // the preview's opacity; Properties' card without the header is what it
    // holds from its top.
    let (chrome, read) = (theme.opacity.interface, theme.opacity.preview);
    let banded = gpui::Corners {
        top_left: chrome,
        top_right: chrome,
        bottom_right: read,
        bottom_left: read,
    };
    let properties_banded = if headed {
        banded
    } else {
        gpui::Corners::all(read)
    };
    let column = || div().min_h_0().min_w_0().flex().flex_col();
    if !previews {
        let card = column().flex_1().children(heading);
        let card = match details {
            Some(details) => card.child(details),
            None => card.child(div().flex_1().bg(grounds.read)),
        };
        return crate::elements::frame::card(&shell.frame_cards, properties_banded, card)
            .into_any_element();
    }
    let body = body(shell, theme, interactive, grounds, cx);
    let Some(details) = details else {
        return if kept {
            crate::members::split(body, wide, heading, shell, grounds, cx)
        } else {
            let card = column().flex_1().children(heading).child(body);
            crate::elements::frame::card(&shell.frame_cards, banded, card).into_any_element()
        };
    };
    let share = shell.preview.properties_share.get(room == Room::Beside);
    let top = column().children(heading).child(details);
    let top = match room {
        Room::Above => top.flex_initial().max_h(gpui::relative(share)),
        Room::Beside => top.flex_none().h_full().w(gpui::relative(share)),
        Room::Whole | Room::Panel => top.flex_initial(),
    };
    let rest = if kept {
        crate::members::split(body, wide, None, shell, grounds, cx)
    } else {
        let card = column().relative().flex_1().child(body);
        crate::elements::frame::card(&shell.frame_cards, banded, card).into_any_element()
    };
    let over = matches!(room, Room::Above | Room::Beside);
    let beside = room == Room::Beside;
    let between = if over {
        crate::properties::gutter(room, cx)
    } else {
        div()
            .flex_none()
            .h(px(crate::elements::frame::GUTTER))
            .into_any_element()
    };
    div()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .flex()
        .when(!beside, gpui::Styled::flex_col)
        .when(over, |d| {
            d.on_drag_move(cx.listener(Shell::on_properties_drag))
        })
        .child(crate::elements::frame::card(
            &shell.frame_cards,
            properties_banded,
            top,
        ))
        .child(between)
        .child(rest)
        .into_any_element()
}

/// What a container's view held goes with it: its pictures, uploaded to the
/// atlas, are evicted as a replaced preview's are.
fn discard_parked(parked: crate::members::Parked, window: &mut Window, cx: &mut Context<Shell>) {
    let crate::members::Parked {
        display, mut state, ..
    } = parked;
    display.let_go(window, cx);
    state.notes.close(window, cx);
    for image in state.pictures.clear() {
        cx.drop_image(image, Some(window));
    }
}

/// The toolbar and the content. Properties is not its to draw (`under_card`).
fn body(
    shell: &Shell,
    theme: &Theme,
    interactive: bool,
    grounds: crate::theme::Grounds,
    cx: &mut Context<Shell>,
) -> AnyElement {
    // With nothing to preview Properties gives way first: the toolbar and
    // what the content says (why the preview failed) keep their height.
    let alone = crate::properties::alone(shell);
    // The letterbox as it is where nothing lets the desktop through.
    let letterbox = gpui::Hsla {
        a: 1.,
        ..grounds.letterbox
    };
    let inner = content(shell, theme, interactive, letterbox, cx);
    frame(shell, interactive)
        .flex_1()
        .when(!alone, gpui::Styled::min_h_0)
        .children(
            interactive
                .then(|| controls(shell, theme, grounds, cx))
                .flatten(),
        )
        .child(content_area(shell, interactive, alone, grounds, inner, cx))
        .into_any_element()
}

/// What holds the keys of what is shown, the panel's and the whole
/// screen's alike: what can be found in and copied from takes the same
/// keys, one command each (`ui.preview_find`…), whichever shows it; a
/// player takes its own.
pub(crate) fn frame(shell: &Shell, interactive: bool) -> gpui::Stateful<gpui::Div> {
    let document = matches!(
        &shell.preview.content,
        Some(PreviewContent::Image {
            detail: Some(PreviewInfo::Document { .. }),
            ..
        })
    );
    let inspection = matches!(&shell.preview.content, Some(PreviewContent::Inspection(_)));
    let player = shell.preview.media.focus.is_some() && interactive;
    div()
        // Known by the file shown: its rows, lines and cells within it.
        .id(crate::elements::known_by(
            "preview-frame",
            shell.preview.shown(),
        ))
        // A player holds the keys here: a group named by what it plays.
        .when(player, |d| {
            d.role(gpui::Role::Group)
                .when_some(said(shell), |d, (name, _)| {
                    d.aria_label(
                        words!(
                            preview_player_said = "Player: { $name }",
                            name = name.to_string(),
                            note = "What a screen reader calls a preview that plays a sound or a film. name: its file's name."
                        )
                        .say(),
                    )
                })
        })
        .flex()
        .flex_col()
        .when(document && interactive, |d| {
            d.key_context(format!("{} {}", keymap::PREVIEW, keymap::READER).as_str())
        })
        .when(inspection && interactive, |d| {
            d.key_context(keymap::PREVIEW)
        })
        .when_some(
            shell.preview.media.focus.as_ref().filter(|_| interactive),
            |d, focus| d.track_focus(focus).key_context(shell.player_keys()),
        )
}

/// The bar of what is shown, its kind's, with the loading line under it.
/// A location named with nothing to preview (a search, the shelf, with
/// nothing selected) has no tools, nor has a folder: what it holds is
/// counted in Properties, and what is done to it is the pane's menu's. So
/// from the moment it is chosen, not once counted: a bar that said
/// "Loading…" would go as the count came. A member keeps its bar, whose ×
/// leads out of it.
pub(crate) fn controls(
    shell: &Shell,
    theme: &Theme,
    grounds: crate::theme::Grounds,
    cx: &mut Context<Shell>,
) -> Option<AnyElement> {
    if shell.preview.info.name.is_empty() || shell.preview.drawn_key().is_none() {
        return None;
    }
    // Unless another way of looking at it is offered (its history), or
    // shown.
    if shell.preview.info.is_dir
        && !shell.preview.inside()
        && shell.preview.ways.is_empty()
        && !matches!(shell.preview.content, Some(PreviewContent::Inspection(_)))
    {
        return None;
    }
    let bar = match &shell.preview.content {
        Some(PreviewContent::Inspection(_)) => crate::inspector::toolbar(shell, theme, cx),
        _ if shell.shows_player() => crate::media::toolbar(shell, theme, cx),
        Some(PreviewContent::Image {
            detail: Some(PreviewInfo::Document { .. }),
            ..
        }) => crate::reader::toolbar(shell, theme, cx),
        _ => crate::preview_toolbar::render(shell, theme, cx),
    };
    Some(
        div()
            .relative()
            .flex_none()
            .bg(grounds.chrome)
            .child(bar)
            .when(shell.preview_busy(), |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .w_full()
                        .h(px(2.))
                        .bg(theme.accent),
                )
            })
            .into_any_element(),
    )
}

/// What confirms, as a frame is drawn, the link whose leading the corner
/// says (`links::Under`): emptied before the texts and pages paint, which
/// write the link of theirs the pointer is over, and read after; a frame
/// that drew no such link there, or the pointer leaving the window, lets
/// it go (`Shell::link_not_drawn`), after the frame.
fn link_confirmed(
    link: (gpui::ElementId, String),
    under: crate::links::Under,
    shell: gpui::WeakEntity<Shell>,
) -> impl IntoElement {
    let emptied = std::rc::Rc::clone(&under);
    gpui::canvas(
        move |_, _, _| {
            emptied.replace(None);
        },
        move |_, (), window, cx| {
            let drawn = under.borrow().as_ref() == Some(&link);
            if !drawn {
                let (shell, link) = (shell.clone(), link.clone());
                window.defer(cx, move |_, cx| {
                    let _ = shell.update(cx, |shell, cx| shell.link_not_drawn(&link, cx));
                });
                return;
            }
            window.on_mouse_event(move |_: &gpui::MouseExitEvent, phase, _, cx| {
                if phase == gpui::DispatchPhase::Bubble {
                    let _ = shell.update(cx, |shell, cx| shell.link_not_drawn(&link, cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// Where `inner`, the content, is shown: on paper for what is read (a
/// code view's own, where its theme brings one: `own_paper`), on the
/// letterbox for what is looked at (`grounds`: the panel's, Peek's, the
/// whole screen's), with the content's own menu. One ground, painted once:
/// what is laid on it tints it (`Theme::on_bg`).
pub(crate) fn content_area(
    shell: &Shell,
    interactive: bool,
    alone: bool,
    grounds: crate::theme::Grounds,
    inner: AnyElement,
    cx: &mut Context<Shell>,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .when(!alone, gpui::Styled::min_h_0)
        // What is read is on paper; a picture, a page or a film is on the
        // letterbox.
        .bg(if on_paper(shell) {
            grounds.paper(own_paper(shell, cx.global::<Theme>()))
        } else {
            grounds.letterbox
        })
        .when(interactive, |d| {
            d.on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                    this.open_preview_menu(event.position, window, cx);
                }),
            )
        })
        .when_some(
            shell.preview.media.focus.as_ref().filter(|_| interactive),
            |d, focus| {
                let focus = focus.clone();
                d.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.preview.media.take_up();
                        window.focus(&focus, cx);
                    }),
                )
            },
        )
        .child(inner)
        // Held while the next file's preview comes (`Showing`): drawn, never
        // pointed at, a click or a wheel acting on nothing of the file left.
        .when(shell.preview.holds_left(), |d| {
            d.relative().child(div().absolute().inset_0().occlude())
        })
        // Where the link the pointer rests on leads (`Shell::point_link`),
        // in a corner as a browser says it, away from the pointer
        // (`elements::corner`), as wide as the area at most: an address's
        // scheme and host whole, cut at their start where they cannot be
        // (its domain is last), the rest cut in its middle (a file's name
        // kept).
        .when_some(
            shell.pointed_link().filter(|_| interactive),
            |d, (said, link, under)| {
                let theme = cx.global::<Theme>();
                let host = said.host.as_ref().map(|host| {
                    div()
                        .flex_none()
                        .max_w_full()
                        .overflow_hidden()
                        .text_overflow(gpui::TextOverflow::TruncateStart("…".into()))
                        .child(host.say())
                });
                let rest = div()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis_middle()
                    .child(said.rest.say());
                d.relative()
                    .child(crate::elements::corner::corner(
                        div()
                            .flex()
                            .max_w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .font_family(theme.font.clone())
                            .text_body()
                            .text_color(theme.text)
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.border)
                            .rounded_lg()
                            .shadow_md()
                            .px_2()
                            .py_0p5()
                            .children(host)
                            .child(rest),
                    ))
                    .child(link_confirmed(link, under, cx.entity().downgrade()))
            },
        )
        // Measured where it is used (the panel, peek or the whole screen,
        // not the copy drawn behind peek), as laid out for what a picture,
        // a page or a film is shown in: its own bounds, never what its
        // child takes (a line saying why a file is not shown), and not
        // while Properties says why nothing is shown, taking the room a
        // picture would have (`properties::alone`).
        .when(interactive && !alone, |d| {
            d.relative().child(
                gpui::canvas(watch_area(shell, cx), |_, (), _, _| {})
                    .absolute()
                    .size_full(),
            )
        })
        .into_any_element()
}

/// What the content's area hands the shell once laid out, measured over
/// the whole of it (`content_area`): the box a film's picture is asked to
/// fit there (`media_box`), when it crosses a step, the side a page shown
/// there is rendered at and the room a picture is fitted in (`area`), for
/// the preview it is laid out for.
fn watch_area(
    shell: &Shell,
    cx: &mut Context<Shell>,
) -> impl FnOnce(gpui::Bounds<gpui::Pixels>, &mut Window, &mut gpui::App) + 'static {
    let known = shell.preview.media_box;
    let (area, generation) = (Arc::clone(&shell.preview.area), shell.preview.generation);
    let shell = cx.entity().downgrade();
    move |bounds, window, cx| {
        // An area with no room says nothing of the room.
        if !(bounds.size.width > gpui::px(0.) && bounds.size.height > gpui::px(0.)) {
            return;
        }
        let device = |side: gpui::Pixels| f32::from(side) * window.scale_factor();
        let (width, height) = (device(bounds.size.width), device(bounds.size.height));
        area.measured(
            generation,
            crate::reader_scroll::area_side(width, height),
            Room {
                width,
                height,
                scale: window.scale_factor(),
            },
        );
        let area = (step_covering(width), step_covering(height));
        if area != known {
            let shell = shell.clone();
            window.defer(cx, move |_, cx| {
                if let Some(shell) = shell.upgrade() {
                    shell.update(cx, |shell, _| shell.preview.media_box = area);
                }
            });
        }
    }
}

/// The side a picture covering `covered` device pixels is asked at: the
/// next `SHARPEN_STEP`, within `limits::PICTURE_SIDE`.
fn step_covering(covered: f32) -> u32 {
    use skwir_platform::inspection::limits::PICTURE_SIDE;
    if !covered.is_finite() || covered <= 0. {
        return SHARPEN_STEP;
    }
    ((covered / SHARPEN_STEP as f32).ceil() as u32 * SHARPEN_STEP).clamp(SHARPEN_STEP, PICTURE_SIDE)
}

/// The popup of the preview's bar that is open: More, the zoom menu, or the
/// reader's find field, which is no menu but is anchored like one.
/// `parked`: of the bar of the container's view kept above a member
/// (`members.rs`), whose popups are its own.
pub fn active_popup(shell: &Shell, parked: bool) -> Option<&'static str> {
    let preview = &shell.preview;
    match &preview.menu {
        Some(popup) if preview.menu_parked == parked => Some(popup.kind),
        Some(_) => None,
        None if parked => preview
            .parked()
            .is_some_and(|parked| parked.state.finding())
            .then_some("find"),
        None => (preview.reader.finding() || preview.inspection.finding()).then_some("find"),
    }
}

/// One line under the toolbar for what a preview has to say about itself:
/// how the content is shown and what was left out. Why there is no preview
/// at all is the body's to say (`failure`).
pub(crate) fn notice_strip(text: String, theme: &Theme, paper: gpui::Hsla) -> gpui::Div {
    div()
        .flex_none()
        .px_2()
        .py_1()
        .text_body()
        .text_color(theme.text_muted)
        // A band on the paper `paper`: it tints it.
        .bg(crate::color::overlay(paper, theme.surface))
        .border_b_1()
        .border_color(theme.border)
        .child(text)
}

/// The paper what is shown is read on, opaque: a code view's own, where its
/// theme brings one (`inspector::paper`), else `bg`.
pub(crate) fn own_paper(shell: &Shell, theme: &Theme) -> gpui::Hsla {
    match &shell.preview.content {
        Some(PreviewContent::Inspection(display)) => crate::inspector::paper(display, theme),
        _ => theme.bg,
    }
}

/// Whether the content is something to read rather than something to look at.
pub(crate) fn on_paper(shell: &Shell) -> bool {
    let preview = &shell.preview;
    if shell.shows_player() {
        return shell.media_is_audio();
    }
    // A picture or a film on its way waits on its letterbox: stepping
    // through them, or a slideshow, never flashes paper in between.
    if preview.content.is_none() && (shell.walks_pictures() || shell.media_kind() == Some("video/"))
    {
        return false;
    }
    !matches!(preview.content, Some(PreviewContent::Image { .. })) && placeholder(shell).is_none()
}

/// The thumbnail standing in for the preview, or a document's page drawn
/// small, once the wait has lasted (`BUSY_AFTER`) and while nothing else
/// is shown. Never a film's: it is the frame its thumbnailer chose, not
/// the one the panel will show, so the wait ends on another picture. A
/// track's is its cover, drawn in its player's figure.
pub(crate) fn placeholder(shell: &Shell) -> Option<&PreviewContent> {
    let preview = &shell.preview;
    preview.placeholder.as_ref().filter(|_| {
        preview.content.is_none() && shell.preview_busy() && shell.media_kind() != Some("video/")
    })
}

/// What is shown, on the ground its area paints (`content_area`):
/// `letterbox` is the one a picture, a page or a film is on, opaque, which
/// a document's contents pinned beside its pages tint.
pub(crate) fn content(
    shell: &Shell,
    theme: &Theme,
    interactive: bool,
    letterbox: gpui::Hsla,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let p = &shell.preview;
    if shell.shows_player() && shell.media_is_audio() {
        return crate::media::audio_content(shell, theme, interactive, cx);
    }
    match &p.content {
        Some(PreviewContent::Inspection(display)) => {
            let view = crate::inspector::View {
                display,
                state: &p.inspection,
                parked: false,
            };
            let paper = crate::inspector::paper(display, theme);
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .children(
                    crate::inspector::notice(display).map(|text| notice_strip(text, theme, paper)),
                )
                // Under peek, which shows the same inspection, the panel's
                // copy leaves its list out: one list state drawn at two
                // widths measured its rows again twice a frame, and each
                // copy's pictures cancelled the other's.
                .when(interactive, |d| {
                    let content = crate::inspector::content(shell, view, theme, cx);
                    let contents = crate::inspector::outline_drawer(shell, view, theme, cx);
                    d.child(crate::outline::around(
                        content, contents, paper, shell, theme,
                    ))
                })
                .into_any_element()
        }
        // A wait that has lasted shows the file's thumbnail, where its
        // preview will stand; a shorter one shows nothing yet, so a preview
        // that comes at once never flickers through a stand-in.
        None if let Some(PreviewContent::Image {
            image,
            width,
            height,
            ink,
            ..
        }) = placeholder(shell) =>
        {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(if opens_as_pages(shell) || p.placeholder_page {
                    crate::reader::page_placeholder(
                        Arc::clone(image),
                        (*width as f32, *height as f32),
                        p.reader.scroll.continuous,
                    )
                } else {
                    picture(
                        image,
                        Lay {
                            own: (*width as f32, *height as f32),
                            zoom: None,
                            fit_width: false,
                            // A film's thumbnail never stands in for it.
                            shown_as: ShownAs::Picture,
                        },
                        &p.picture_scroll,
                        "preview-placeholder",
                        None,
                        crate::backdrop::behind(*ink, theme.surface, theme),
                        None,
                    )
                })
                .into_any_element()
        }
        None if shell.preview_busy() => div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme.text_muted)
            .child(
                words!(
                    preview_loading_content = "Loading…",
                    note = "In the preview's place while the file is read."
                )
                .say(),
            )
            .into_any_element(),
        // On its way, before the wait has lasted: the room it will show
        // in, empty, so the area is laid out for it (`watch_area`).
        None if shell.preview.phase != PreviewPhase::Idle => div().flex_1().into_any_element(),
        None if let Some(drawn) = &p.row_picture => div()
            .flex_1()
            .min_h_0()
            .p_4()
            .flex()
            .items_center()
            .justify_center()
            .children(match drawn {
                crate::game_art::Drawn::Ready(image) => Some(
                    gpui::img(Arc::clone(image))
                        .max_w_full()
                        .max_h_full()
                        .rounded_md()
                        .object_fit(gpui::ObjectFit::Contain),
                ),
                _ => None,
            })
            .into_any_element(),
        // Nothing to look at: the header says what it is, and Properties,
        // while on, the rest. While off, the type's icon stands for a
        // preview, so the panel is not left blank, and a folder's preview
        // says what it holds, as Properties would.
        None | Some(PreviewContent::Generic | PreviewContent::Dir { .. }) => {
            let holds = match &p.content {
                Some(PreviewContent::Dir { items, .. }) => Some(crate::format::items(*items)),
                _ => None,
            };
            match p.info.icon.pic().filter(|_| !p.properties_on) {
                Some(icon) => {
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .items_center()
                        .justify_center()
                        .child(icons::element(
                            icon,
                            STAND_IN,
                            icons::Ink::of(theme, theme.text_muted),
                        ))
                        .children(holds.map(|holds| {
                            div().text_body().text_color(theme.text_muted).child(holds)
                        }))
                        .into_any_element()
                }
                None => div().into_any_element(),
            }
        }
        Some(
            shown @ PreviewContent::Image {
                image,
                width,
                height,
                document,
                pixels,
                ink,
                ..
            },
        ) => {
            let picture = if let Some(document) = document.as_ref().filter(|_| interactive) {
                crate::reader::page_element(
                    shell,
                    Arc::clone(image),
                    Arc::clone(document),
                    p.zoom,
                    cx,
                )
            } else {
                picture(
                    image,
                    Lay {
                        own: (*width as f32, *height as f32),
                        zoom: p.zoom,
                        fit_width: p.fit_width,
                        // A page drawn here (the panel behind peek) is a
                        // picture of it.
                        shown_as: ShownAs::of(shown)
                            .filter(|shown_as| *shown_as == ShownAs::Film)
                            .unwrap_or(ShownAs::Picture),
                    },
                    &p.picture_scroll,
                    "preview-image-scroll",
                    // A picture shown smaller than its own size was decoded
                    // smaller; one given at its pixels has no more; none
                    // is held with more than `PICTURE_HELD` (ADR-146). Only
                    // the one shown asks: the panel behind peek and the
                    // whole screen draws it too, at another size.
                    // Nothing measured of a picture held (`Showing`): what
                    // it asks would be asked of the next file.
                    (interactive && !p.holds_left()).then(|| Sharpen {
                        shell: cx.entity().downgrade(),
                        asked: p.picture_side.max(p.settled),
                        region: p
                            .detail_wanted
                            .or_else(|| p.detail.as_ref().map(|d| (d.region, d.side))),
                        detail: p
                            .detail
                            .as_ref()
                            .filter(|detail| p.drawn_key() == Some(&detail.key))
                            .map(|detail| (Arc::clone(&detail.image), detail.region)),
                        // Only a raster is decoded short while stepping: a
                        // drawing is drawn at its room's side.
                        patient: !p.exact && p.picture_side == 0 && matches!(pixels, Pixels::Own),
                        see_through: ink.is_some(),
                        most: {
                            let held = skwir_platform::picture::side_within(
                                *width,
                                *height,
                                skwir_platform::inspection::limits::PICTURE_HELD,
                            );
                            match pixels {
                                Pixels::Own => (*width).max(*height).min(held),
                                Pixels::Any => held,
                                Pixels::Drawn => 0,
                            }
                        },
                    }),
                    crate::backdrop::behind(*ink, theme.surface, theme),
                    interactive.then_some(&p.grab),
                )
            };
            // A film answers a click like a player does.
            let picture = if shell.shows_player() && interactive {
                crate::media::surface(
                    "video-surface",
                    picture,
                    crate::media::Flash::Preview,
                    shell,
                    cx,
                )
            } else {
                picture
            };
            // A picture with its size, a film; a document's pages are its
            // reader's (`reader::said`).
            let role = match (document.is_some(), shell.shows_player()) {
                (true, _) => None,
                (false, true) => Some((gpui::Role::Video, None)),
                (false, false) => Some((gpui::Role::Image, Some((*width, *height)))),
            };
            shown_picture(
                shell,
                "preview-picture",
                role,
                p.image_focus
                    .as_ref()
                    .filter(|_| document.is_none() && interactive)
                    .map(|focus| (focus, keymap::IMAGE)),
            )
            .when(document.is_some() && interactive, |d| {
                d.key_context(keymap::READER)
            })
            // A double click on a picture goes to the whole screen and
            // back, as one on a film does (which answers it itself); the
            // release of a drag that moved it is none (ADR-143).
            .when(
                document.is_none() && interactive && !shell.shows_player(),
                |d| {
                    d.on_click(cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                        if crate::elements::pan::double_click(event, &this.preview.grab) {
                            this.preview_fullscreen(window, cx);
                        }
                    }))
                },
            )
            .child(crate::outline::around(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(picture)
                    // Ctrl and the wheel zoom a picture or a page, as the
                    // zoom keys do; a film has neither.
                    .when(interactive && !shell.shows_player(), |d| {
                        d.child(crate::elements::zoom_wheel::overlay(
                            crate::elements::zoom_wheel::Zoomed::Preview,
                            cx,
                        ))
                    })
                    .into_any_element(),
                if document.is_some() && interactive {
                    crate::reader::outline_drawer(shell, theme, cx)
                } else {
                    None
                },
                letterbox,
                shell,
                theme,
            ))
            .into_any_element()
        }
        Some(PreviewContent::Error(error)) => failure(&error.say(), theme.error),
        // Not a fault: the bar's Full preview reads it.
        Some(PreviewContent::TooLarge(why)) => failure(&why.say(), theme.text_muted),
    }
}

/// Why there is no preview, in the content's place, in `color`; the entry
/// itself is already in the header.
fn failure(error: &str, color: gpui::Hsla) -> AnyElement {
    div()
        .flex_none()
        .px_3()
        .py_4()
        .text_body()
        .text_center()
        .text_color(color)
        .child(error.to_owned())
        .into_any_element()
}

/// The name of what is shown. Inside a container it is a trail,
/// `bundle.zip › notes.md`, and every step before the last leads back to it.
/// While a container's view is kept above the member (`members.rs`), the
/// card names that container, the member's bar names the member, and the
/// trail is only words: the card is what opens Properties, and the member's ×
/// and the container's rows lead elsewhere, so a click meant for Properties
/// never leaves the member.
fn trail(shell: &Shell, theme: &Theme, cx: &mut Context<Shell>) -> gpui::Div {
    let preview = &shell.preview;
    let mut line = div().min_w_0().flex_1().flex().items_center().gap_1();
    let name = |name: String, depth: usize| {
        crate::elements::clip::clipped(
            div()
                .id(("preview-name", depth))
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle(),
            name,
        )
    };
    let parked = preview.parked().map(|parked| parked.depth);
    let last = parked.unwrap_or(preview.nested.len());
    if last == 0 {
        return line.child(name(preview.info.name.clone(), 0));
    }
    // A member's name drawn as the entry's is (`info.name`), its
    // controls shown.
    let names = std::iter::once(preview.info.name.clone())
        .chain(
            preview
                .nested
                .iter()
                .map(|member| crate::views::entry::DrawnName::of_str(&member.name).to_string()),
        )
        .take(last + 1);
    for (depth, name_at) in names.enumerate() {
        if depth > 0 {
            line = line.child(
                div()
                    .flex_none()
                    .text_color(theme.text_muted)
                    .child(crate::sides::onward()),
            );
        }
        line = line.child(if depth == last {
            name(name_at, depth).into_any_element()
        } else if parked.is_some() {
            name(name_at, depth)
                .flex_shrink_1()
                .text_color(theme.text_muted)
                .into_any_element()
        } else {
            let (text, clip) = crate::elements::clip::text(name_at);
            div()
                .id(("preview-trail", depth))
                .optional_tooltip(clip.tooltip(None))
                .min_w_0()
                .flex_shrink_1()
                .truncate()
                .text_color(theme.text_muted)
                .cursor_pointer()
                .hover(|d| d.text_color(theme.accent_text))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.run(
                        "ui.inspect",
                        serde_json::json!({"action":"ascend","depth":depth}),
                        window,
                        cx,
                    );
                }))
                .child(text)
                .into_any_element()
        });
    }
    line
}

/// What a preview's header heads, which says what stands beside the
/// file's facts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Heads {
    /// The panel, whose own bar holds its buttons.
    Panel,
    /// Peek's card over the window: Properties and its ×.
    Peek,
    /// A viewer's window (ADR-151, 3), whose top row it is: Properties,
    /// and the window's buttons at its ends while they are in the top row,
    /// its empty parts moving the window. No × of its own: its window's
    /// buttons are the main window's, where the setting puts them (ADR-138),
    /// and none where the system's frame has none.
    Viewer,
}

/// Everything the panel knows at a glance: the entry's icon, its name (a
/// trail inside a container), and one line of type, size and date. The card
/// is the one place that says what the panel shows; Properties, right under
/// it while its switch is on, holds the rest and repeats none of it. The
/// panel's switches are the Preview and Properties buttons beside Split,
/// not here. The peek overlay, which hides them, keeps Properties' and a
/// close button; a viewer's, its window's buttons (`Heads`).
fn header(
    shell: &Shell,
    theme: &Theme,
    heads: Heads,
    ground: Option<gpui::Hsla>,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let top_row =
        heads == Heads::Viewer && shell.title_bar.drawn == crate::title_bar::Drawn::TopRow;
    let closes = heads == Heads::Peek;
    let ends = top_row.then(|| {
        (
            crate::title_bar::top_row_buttons(shell, crate::title_bar::End::Start, cx),
            crate::title_bar::top_row_buttons(shell, crate::title_bar::End::End, cx),
        )
    });
    let (start, end) = ends.unwrap_or((None, None));
    let preview = &shell.preview;
    let info = &preview.info;
    // Its type's icon; none where the theme lacks it, or not known yet.
    let icon = info.icon.pic();
    // Each fact is one unbreakable segment of a wrapping line: a narrow
    // panel wraps between the facts, never inside the date. One alone on
    // its line and still too wide is cut, and says itself whole, before
    // the type it names when pointed at. The rating and the tags follow
    // on the same line (`notes_items`).
    // Pointed at, each says the type it names; the date its exact time.
    let mime = info.mime.clone().map(gpui::SharedString::from);
    let exact = info
        .modified
        .map(|t| gpui::SharedString::from(format::exact_time(t)));
    let facts = fact_segments(&header_facts(shell, info))
        .into_iter()
        .enumerate()
        .map(|(index, (fact, said))| {
            let also = match fact {
                Fact::Date => exact.clone(),
                Fact::Type | Fact::Size => mime.clone(),
            };
            crate::elements::clip::clipped_with(
                div().id(("preview-fact", index)).min_w_0().truncate(),
                said,
                also,
            )
        });
    // A right-click on it offers to hide it (issue #33): the panel's, or
    // peek's, each by its own setting, which shows it again. Not in a
    // viewer: there a listener would give the card a hitbox over the room
    // that moves the window in its top row, which would then neither
    // move, nor maximize on a double click, nor give the window's menu;
    // and a viewer, which offers no settings, could not show it again.
    // There the setting alone hides it (ADR-151, 3).
    let hides = if heads == Heads::Panel {
        "ui.preview_header"
    } else {
        "ui.peek_header"
    };
    let hide_menu = (heads != Heads::Viewer).then(|| {
        cx.listener(move |this: &mut Shell, event: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                // The menu takes the keyboard; nothing under it takes it back.
                window.prevent_default();
                let hide = skwir_core::registry::MenuItem::new(
                    "preview-header",
                    words!(
                        preview_hide_header = "Hide Header",
                        note = "The item of a right-click on the preview's header (the file's icon, name and facts): hide it. A setting shows it again."
                    ),
                    "eye-off",
                    0,
                    skwir_core::command::Invocation::with_args(
                        hides,
                        &serde_json::json!({ "on": false }),
                    ),
                );
                this.open_menu(event.position, vec![hide], window, cx);
        })
    });
    // While the file left is held (`Showing`), the next file's icon drawn
    // out of sight, so its pixels are read and the window woken once they
    // are: the switch shows it with the rest (`icons::ready`).
    let next_icon = preview
        .pending
        .as_ref()
        .and_then(|pending| pending.next.info.icon.pic())
        .map(|icon| {
            div()
                .absolute()
                .size_0()
                .overflow_hidden()
                .child(icons::element(
                    icon,
                    ICON,
                    icons::Ink::of(theme, theme.text_muted),
                ))
        });
    // Known by the file shown: its trail and facts within it.
    let card = div()
        .id(crate::elements::known_by(
            "preview-info",
            shell.preview.shown(),
        ))
        .when_some(hide_menu, |d, listener| {
            d.on_mouse_down(MouseButton::Right, listener)
        })
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap_2()
        .px_1()
        .py_1()
        .rounded_md()
        // The icon's place is kept while the theme's icon is read for an
        // entry shown (`icons.request`): the name and the facts beside it
        // wrap the same before it comes and after, and nothing under the
        // card moves.
        .when(icon.is_some() || preview.drawn_key().is_some(), |d| {
            d.child(
                div()
                    .flex_none()
                    .size(px(ICON))
                    .children(icon.map(|icon| {
                        icons::marked(
                            icons::element(icon, ICON, icons::Ink::of(theme, theme.text_muted)),
                            ICON,
                            icons::Mark::Link(info.link),
                            theme,
                        )
                    }))
                    .children(next_icon),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(trail(shell, theme, cx))
                .child(
                    div()
                        .id("preview-meta")
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x_1()
                        .text_body()
                        .text_color(theme.text_muted)
                        .children(facts)
                        .children(notes_items(shell, theme, cx)),
                ),
        );
    div()
        // In the top row, its empty parts move the window, a double click
        // maximizing it; the traffic lights in its middle on macOS.
        .when(top_row, |d| {
            d.relative()
                .children(crate::title_bar::top_row_drag(shell, true))
                .children(crate::title_bar::lights_over(shell))
        })
        .px_1()
        // At the window's edges, as the top row's.
        .when(top_row, |d| d.px(sized(6.)))
        .py(sized(2.))
        // The panel's own ground; in Peek, the dialog's under it (a
        // ground of its own would square its rounded corners).
        .when_some(ground, gpui::Styled::bg)
        .border_b_1()
        .border_color(theme.border)
        .flex()
        .items_center()
        .gap_1()
        .children(start)
        .children(
            (heads == Heads::Viewer)
                .then(|| viewer_history(shell, cx))
                .flatten(),
        )
        .child(card)
        .when(heads == Heads::Panel && shell.layout.bottom(), |d| {
            d.children(crate::address::panel_pin(shell, cx))
        })
        .when(heads != Heads::Panel, |d| {
            d.child(
                crate::toolbar::Button::new(
                    "properties",
                    "info",
                    properties_name(),
                    "ui.properties",
                )
                .active(preview.properties_on)
                .render(shell, cx),
            )
        })
        .when(closes, |d| {
            d.child(
                crate::toolbar::Button::new(
                    "preview-close",
                    "close",
                    words!(
                        preview_close = "Close preview",
                        note = "A button of peek, the preview over the window: close it."
                    ),
                    "ui.preview_close",
                )
                .render(shell, cx),
            )
        })
        .children(end)
        .into_any_element()
}

/// A viewer's Back and Forward (ADR-151, 3, issue #31), before the file's
/// icon, as the main window's stand at the start of its row: always there,
/// each enabled as its pane's history goes that way (a document's link
/// followed to another file, beside it or elsewhere, or a step to another
/// folder), saying the command's own name.
fn viewer_history(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let (back, forward) = {
        let ws = shell.app.workspace.read();
        let pane = ws.pane(shell.pane)?;
        (
            pane.history_pos > 0,
            pane.history_pos + 1 < pane.history.len(),
        )
    };
    let mut buttons = Vec::with_capacity(2);
    for (command, enabled) in [("back", back), ("forward", forward)] {
        let title = shell.app.commands.get(command)?.title;
        buttons.push(
            crate::toolbar::Button::new(command, command, title, command)
                .enabled(enabled)
                .render(shell, cx)
                .into_any_element(),
        );
    }
    Some(
        div()
            .flex_none()
            .flex()
            .items_center()
            .children(buttons)
            .into_any_element(),
    )
}

/// The header's icon: two lines of text tall.
const ICON: f32 = 36.;

/// The type's icon where there is nothing to preview and Properties is
/// off: a picture, at its own size whatever the text's.
const STAND_IN: f32 = 64.;
/// The longer side a row's picture is asked at (`Shell::draw_row_picture`):
/// drawn no larger than it is, whatever the panel's room.
const ROW_PICTURE: f32 = 450.;

/// The rating and the tags of the file shown, while a store keeps them:
/// items of the facts' wrapping line, after them where they fit, else on
/// a line of their own. Its stars, then its tags as every view draws them
/// (`tags::strip`), asking for the width that names them all
/// (`ChipStrip::natural`), a click on one opening the tag and a right
/// press its menu (`Shell::tag_act`), which edits the tags too. Like the
/// facts, they say what the file has: no control adds to them (the
/// context menu's Tags…, Ctrl+Shift+G, Properties' Tags row do).
fn notes_items(shell: &Shell, theme: &Theme, cx: &mut Context<Shell>) -> Vec<AnyElement> {
    let preview = &shell.preview;
    let Some(entry) = preview.noted.as_ref() else {
        return Vec::new();
    };
    let held = shell.app.notes.held();
    let tags = if held.tags {
        crate::tags::entry_tags(entry, &shell.tag_colors, &shell.tag_pins, &[])
    } else {
        Vec::new()
    };
    let rating = entry
        .metadata
        .value(skwir_core::entry::keys::RATING)
        .and_then(skwir_core::Value::as_u64)
        .filter(|stars| held.rating && *stars > 0);
    let pane = preview.drawn_key().map_or(shell.pane, |key| key.pane);
    let act = Shell::tag_act(pane, None, true, cx);
    let strip = (!tags.is_empty()).then(|| {
        crate::tags::strip_acting(
            &tags,
            crate::tags::StripOn::Row { selected: false },
            theme,
            Some(act),
        )
        .natural()
        .into_any_element()
    });
    // As tall as the chips beside them, the stars as large as the list's,
    // at the interface's size (ADR-117).
    let scale = theme.sizes.scale(crate::sizes::Part::Interface);
    rating
        .map(|stars| {
            div()
                .h(sized(crate::tags::CHIP_HEIGHT))
                .flex()
                .items_center()
                .child(crate::tags::stars(stars, scale.f(12.), theme))
                .into_any_element()
        })
        .into_iter()
        .chain(strip)
        .collect()
}

/// "PDF document" rather than `application/pdf`; the raw type is the tooltip.
/// What is previewed as assistive technology hears it: its name, and the
/// facts the header shows (type, size, date); `None` while no screen reader
/// listens, or with nothing previewed.
pub(crate) fn said(shell: &Shell) -> Option<(gpui::SharedString, String)> {
    let info = &shell.preview.info;
    if !shell.a11y || info.name.is_empty() {
        return None;
    }
    let facts = header_facts(shell, info);
    let said = facts_words(&facts, |_, said| said.clone().into())
        .map_or_else(|| facts.alone(), |words| words.say());
    Some((info.name.clone().into(), said))
}

/// A fact the header shows of the file previewed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fact {
    Type,
    Size,
    Date,
}

/// The header's facts, each where there is one, said.
struct Facts {
    of_type: Option<String>,
    size: Option<String>,
    date: Option<String>,
}

impl Facts {
    /// Those there are, in the order the message names them.
    fn there(&self) -> Vec<(Fact, &String)> {
        [
            (Fact::Type, self.of_type.as_ref()),
            (Fact::Size, self.size.as_ref()),
            (Fact::Date, self.date.as_ref()),
        ]
        .into_iter()
        .filter_map(|(fact, said)| Some((fact, said?)))
        .collect()
    }

    /// The one fact there is, alone (no message places it), or nothing.
    fn alone(&self) -> String {
        self.there()
            .first()
            .map(|(_, said)| (*said).clone())
            .unwrap_or_default()
    }
}

fn header_facts(shell: &Shell, info: &Info) -> Facts {
    Facts {
        of_type: type_label(shell, info),
        size: info.size.clone(),
        date: info.modified.map(|t| dated(shell, t)),
    }
}

/// The header's facts as one message placing them (ADR-139): its type,
/// its size, its date, each argument `arg` gives for a fact there is;
/// `None` where one fact or none is there, said alone.
fn facts_words(
    facts: &Facts,
    arg: impl Fn(Fact, &String) -> skwir_core::words::Arg,
) -> Option<Words> {
    let of = |fact: Fact, said: Option<&String>| said.map(|said| arg(fact, said));
    let (of_type, size, date) = (
        of(Fact::Type, facts.of_type.as_ref()),
        of(Fact::Size, facts.size.as_ref()),
        of(Fact::Date, facts.date.as_ref()),
    );
    Some(match (of_type, size, date) {
        (Some(of_type), Some(size), Some(date)) => words!(
            preview_facts = "{ $type_name } · { $size } · { $date }",
            type_name = of_type,
            size = size,
            date = date,
            note = "The facts on the preview's card under the file's name: its type, its size, when it last changed (PDF document · 1.2 MB · Today 14:02). Each fact is drawn apart, with what follows it up to the next, and the line wraps only between them."
        ),
        (Some(of_type), Some(size), None) => words!(
            preview_facts_type_size = "{ $type_name } · { $size }",
            type_name = of_type,
            size = size,
            note = "The facts on the preview's card under the file's name: its type and its size (PDF document · 1.2 MB). Each fact is drawn apart, the line wrapping only between them."
        ),
        (Some(of_type), None, Some(date)) => words!(
            preview_facts_type_date = "{ $type_name } · { $date }",
            type_name = of_type,
            date = date,
            note = "The facts on the preview's card under the file's name: its type and when it last changed (Folder · Today 14:02). Each fact is drawn apart, the line wrapping only between them."
        ),
        (None, Some(size), Some(date)) => words!(
            preview_facts_size_date = "{ $size } · { $date }",
            size = size,
            date = date,
            note = "The facts on the preview's card under the file's name: its size and when it last changed (1.2 MB · Today 14:02). Each fact is drawn apart, the line wrapping only between them."
        ),
        _ => return None,
    })
}

/// The header's facts as the segments of their line, each a fact with
/// what its language writes after it up to the next (" · "), in the order
/// the language places them: the line wraps between the facts, never
/// inside one (the date). The message is said cut around its facts
/// (`Words::say_apart`), each fact placed where its language places it.
fn fact_segments(facts: &Facts) -> Vec<(Fact, String)> {
    const ORDER: [Fact; 3] = [Fact::Type, Fact::Size, Fact::Date];
    let there = facts.there();
    let apart = facts_words(facts, |_, said| said.clone().into()).and_then(|words| {
        let names: Vec<&str> = ORDER
            .iter()
            .filter(|fact| there.iter().any(|(f, _)| f == *fact))
            .map(|fact| match fact {
                Fact::Type => "type_name",
                Fact::Size => "size",
                Fact::Date => "date",
            })
            .collect();
        let shown: Vec<Fact> = ORDER
            .iter()
            .copied()
            .filter(|fact| there.iter().any(|(f, _)| f == fact))
            .collect();
        words
            .say_apart(&names)
            .map(|(head, placed)| (head, placed, shown))
    });
    let Some((mut head, placed, shown)) = apart else {
        return there
            .into_iter()
            .map(|(fact, said)| (fact, said.clone()))
            .collect();
    };
    placed
        .into_iter()
        .filter_map(|(at, after)| {
            let fact = *shown.get(at)?;
            let said = there.iter().find(|(f, _)| *f == fact)?.1;
            Some((fact, std::mem::take(&mut head) + said.as_str() + &after))
        })
        .collect()
}

/// When the file shown last changed, as the list says its dates (the
/// dates setting): in the reader's words and dates (Today 14:02, 12 Mar),
/// or as ISO 8601 writes it in every language where that is chosen.
fn dated(shell: &Shell, t: SystemTime) -> String {
    if shell.prefs.friendly_dates {
        format::friendly_time(t, &skwir_core::locale::now())
    } else {
        format::time(t)
    }
}

pub(crate) fn type_label(shell: &Shell, info: &Info) -> Option<String> {
    if info.kind.is_some() {
        return info.kind.clone();
    }
    if info.is_dir {
        return Some(crate::typenames::folder().say());
    }
    let mime = info.mime.as_deref()?;
    // The type given to a link that leads nowhere (a link that resolves is
    // named as what it leads to).
    if mime == "inode/symlink" {
        return Some(crate::typenames::broken_link().say());
    }
    Some(
        shell
            .type_names
            .peek(mime)
            .map_or_else(|| info.type_fallback.clone(), |name| name.to_string()),
    )
}

/// The narrowest the panel gets, and the width a double click returns it to.
use crate::panel_layout::PREVIEW_MIN as MIN_WIDTH;
const DEFAULT_WIDTH: f32 = 320.;
/// The same at the bottom: the lowest it gets, and its height by default.
const MIN_HEIGHT: f32 = 140.;
const DEFAULT_HEIGHT: f32 = 280.;
/// What each pane keeps when the panel or the sidebar is dragged wide, or
/// its neighbour in a split is.
pub(crate) use crate::panel_layout::PANE_KEEP;
/// What each stacked pane keeps when the panel is dragged tall: its own
/// row and a few of its entries.
pub(crate) const PANE_KEEP_HEIGHT: f32 = 160.;
/// The tab strip above the panes, when it shows (`tabs::render`).
const TOOLBAR_HEIGHT: f32 = crate::tabs::STRIP_HEIGHT;

/// What a `Lay` lays out, which says what Fit makes of it and where a zoom
/// puts it: what is looked at keeps its pixels, what is watched or read
/// fills its view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShownAs {
    /// A picture, looked at: Fit shrinks it to its view and never enlarges
    /// it, as image viewers do (a small picture's pixels are what is seen).
    /// At a zoom, shorter than its view, it sits in the middle.
    Picture,
    /// A film, watched (its poster, its frames, a still of it): Fit makes it
    /// as large as its view, a small one enlarged, as players do, in the
    /// panel and on the whole screen alike. It has no Fit width, which would
    /// make it taller than its view. At a zoom, as a picture; 100% shows it
    /// at its own size.
    Film,
    /// A document's page, read: Fit makes it as large as its view. At a
    /// zoom it starts at the corner.
    Page,
}

impl ShownAs {
    /// What `content` is laid out as, if it is laid out (`PreviewContent::Image`).
    pub(crate) fn of(content: &PreviewContent) -> Option<Self> {
        match content {
            PreviewContent::Image {
                document: Some(_), ..
            } => Some(Self::Page),
            PreviewContent::Image {
                detail: Some(PreviewInfo::Video { .. }),
                ..
            } => Some(Self::Film),
            PreviewContent::Image { .. } => Some(Self::Picture),
            _ => None,
        }
    }
}

/// How a picture, a film or a page lies in the view that scrolls it
/// (`picture`, `reader::page_element`), for a zoom to keep what is under
/// the pointer where it is (`Shell::preview_zoom_toward`) and to start from
/// the scale Fit shows (`Shell::picture_scale`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lay {
    /// Its own size: what 100% shows.
    pub own: (f32, f32),
    pub zoom: Option<f32>,
    pub fit_width: bool,
    pub shown_as: ShownAs,
}

impl Lay {
    /// The scale it is shown at in `view`: its zoom's, else Fit width's or
    /// Fit's.
    fn scale(&self, view: (f32, f32)) -> f32 {
        let (width, height) = (self.own.0.max(1.), self.own.1.max(1.));
        if let Some(zoom) = self.zoom {
            return zoom;
        }
        if self.fit_width {
            return view.0 / width;
        }
        let whole = (view.0 / width).min(view.1 / height);
        if self.shown_as == ShownAs::Picture {
            whole.min(1.)
        } else {
            whole
        }
    }

    /// Where it starts and how long it is, across then down, from the
    /// view's corner, scrolled by `offset` (a `ScrollHandle`'s, 0 or less).
    fn placed(&self, view: (f32, f32), offset: (f32, f32)) -> [(f32, f32); 2] {
        let (width, height) = (self.own.0.max(1.), self.own.1.max(1.));
        let scale = self.scale(view);
        if self.zoom.is_some() {
            let axis = |own: f32, view: f32, offset: f32| {
                let long = own * scale;
                let middle = if self.shown_as == ShownAs::Page {
                    0.
                } else {
                    ((view - long) / 2.).max(0.)
                };
                (middle + offset, long)
            };
            return [
                axis(width, view.0, offset.0),
                axis(height, view.1, offset.1),
            ];
        }
        if self.fit_width {
            return [(0., view.0), (offset.1, height * scale)];
        }
        // Whole, in the middle.
        let (across, down) = (width * scale, height * scale);
        [
            ((view.0 - across) / 2., across),
            ((view.1 - down) / 2., down),
        ]
    }
}

/// The scroll offset that keeps what is under `pointer` (from the view's
/// corner) there once `before` is shown at `zoom`, within what it can
/// scroll: where it fits its view, it does not scroll.
pub(crate) fn zoomed_offset(
    before: Lay,
    zoom: f32,
    view: (f32, f32),
    offset: (f32, f32),
    pointer: (f32, f32),
) -> (f32, f32) {
    let after = Lay {
        zoom: Some(zoom),
        fit_width: false,
        ..before
    };
    let (was, now) = (before.placed(view, offset), after.placed(view, (0., 0.)));
    let axis = |i: usize, pointer: f32, view: f32| {
        let share = (pointer - was[i].0) / was[i].1.max(1.);
        let (start, long) = now[i];
        (pointer - start - share * long).clamp((view - long).min(0.), 0.)
    };
    (axis(0, pointer.0, view.0), axis(1, pointer.1, view.1))
}

/// Zoom what `handle` scrolls, laid as `before`, to `zoom`, keeping what is
/// under `pointer` (in the window) there. The view's bounds are the ones
/// its last prepaint found; a zoom does not change them.
pub(crate) fn zoom_toward(
    handle: &gpui::ScrollHandle,
    before: Lay,
    zoom: f32,
    pointer: gpui::Point<gpui::Pixels>,
) {
    let (bounds, offset) = (handle.bounds(), handle.offset());
    let at = pointer - bounds.origin;
    let (x, y) = zoomed_offset(
        before,
        zoom,
        (bounds.size.width.into(), bounds.size.height.into()),
        (offset.x.into(), offset.y.into()),
        (at.x.into(), at.y.into()),
    );
    handle.set_offset(gpui::point(px(x), px(y)));
}

/// How far an arrow moves what a preview shows: a tenth of the view along
/// its way, a document reader's step. Rows of text go a row instead.
pub(crate) fn arrow_step(view: f32) -> f32 {
    (view / 10.).max(1.)
}

/// Where an arrow toward `toward` (-1 or 1) takes an offset that runs from
/// 0 down to `-most` (a `ScrollHandle`'s) over a view `view` long: `None`
/// where what is shown fits it, and nothing scrolls.
fn arrowed(offset: f32, most: f32, view: f32, toward: i32) -> Option<f32> {
    (most > 0.).then(|| (offset - arrow_step(view) * toward as f32).clamp(-most, 0.))
}

/// Move what `handle` scrolls a step (`dx` or `dy`, -1 or 1) within its
/// bounds. Whether it scrolls that way at all: not where it fits.
pub(crate) fn arrow(handle: &gpui::ScrollHandle, dx: i32, dy: i32) -> bool {
    let (mut offset, most, view) = (handle.offset(), handle.max_offset(), handle.bounds().size);
    let moved = if dx == 0 {
        arrowed(offset.y.into(), most.y.into(), view.height.into(), dy).map(|y| offset.y = px(y))
    } else {
        arrowed(offset.x.into(), most.x.into(), view.width.into(), dx).map(|x| offset.x = px(x))
    };
    if moved.is_some() {
        handle.set_offset(offset);
    }
    moved.is_some()
}

/// What holds a picture shown in the panel, to assistive technology and
/// the keyboard: `role` (an image with its size in pixels, a film) named
/// by the file shown (`said`), and `keys`, the focus it holds and the key
/// context its keys are bound in, which a press on it gives the keyboard.
/// A picture file's (`ImagePreview`) and a structured preview that is a
/// picture alone (`inspector::lone_picture`, the inspection's own focus and
/// keys) are both this: never a picture drawn bare where a file is shown.
pub(crate) fn shown_picture(
    shell: &Shell,
    id: &'static str,
    role: Option<(gpui::Role, Option<(u32, u32)>)>,
    keys: Option<(&FocusHandle, &'static str)>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .when_some(role, |d, (role, size)| {
            d.role(role).when_some(said(shell), |d, (name, _)| {
                d.aria_label(name).when_some(size, |d, (width, height)| {
                    d.aria_description(
                        words!(
                            preview_pixels_said = "{ $width }\u{a0}×\u{a0}{ $height } pixels",
                            width = width,
                            height = height,
                            note = "What a screen reader hears of a picture shown: its size in pixels, width by height (4032 × 3024)."
                        )
                        .say(),
                    )
                })
            })
        })
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .when_some(keys, |d, (focus, context)| {
            let clicked = focus.clone();
            d.track_focus(focus).key_context(context).on_mouse_down(
                MouseButton::Left,
                move |_, window, cx| {
                    window.focus(&clicked, cx);
                },
            )
        })
}

/// A picture or a film as every preview shows one, as `lay` says: whole in
/// the panel (Fit: a picture never larger than its own size, a film as
/// large as the panel, `ShownAs`), as wide as the panel (Fit width, a
/// picture's), or at a share of its own size, scrolling in both directions
/// past the panel, with a scrollbar when it scrolls. Pages of a document
/// are the reader's (`elements::document`).
///
/// Its layout is its own size (`lay.own`, what 100% is), never its pixels': the
/// pixels may be fewer (shrunk for display) or more (drawn again for a
/// zoom), and only fill the box. After layout, `sharpen` compares the device
/// pixels the picture covers with the ones it has and asks for more when
/// they fall short (`Shell::sharpen_picture`).
///
/// `backdrop` is what it is drawn on when it lets its background through
/// (`backdrop::behind`, of the panel's `surface`, its letterbox): under
/// the pixels, not the box, which Fit can make wider or taller than they
/// are.
pub(crate) fn picture(
    image: &Arc<gpui::RenderImage>,
    lay: Lay,
    scroll: &gpui::ScrollHandle,
    id: &'static str,
    sharpen: Option<Sharpen>,
    backdrop: Option<gpui::Hsla>,
    grab: Option<&crate::elements::pan::Grab>,
) -> AnyElement {
    let (width, height) = (lay.own.0.max(1.), lay.own.1.max(1.));
    // A film's click is the player's: only the middle button drags it.
    let left = lay.shown_as != ShownAs::Film;
    let scrolling = |content: AnyElement| {
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            // Under it, a drag that moves it where it is larger than its
            // room (ADR-143); where it is drawn only as a picture of the
            // preview (behind peek), none.
            .children(grab.map(|grab| {
                crate::elements::pan::layer(
                    grab,
                    crate::elements::pan::Moves::Offset(scroll.clone()),
                    left,
                )
            }))
            .child(
                div()
                    .id(id)
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_scroll()
                    .track_scroll(scroll)
                    .flex()
                    .flex_col()
                    .child(content),
            )
            .child(crate::elements::scrollbar::vertical(
                (id, 1usize),
                crate::elements::scrollbar::Scrolls::Offset(scroll.clone()),
            ))
            .child(crate::elements::scrollbar::horizontal(
                (id, 2usize),
                scroll.clone(),
            ))
            .into_any_element()
    };
    // The pixels fill the box the layout gave the picture, as large as they
    // are or not; Fit's box can be taller or wider than the picture, which
    // stays whole in it.
    // What shows past what is held whole, where the picture lets what is
    // behind it through: the whole is not drawn under it, or the region
    // would be drawn twice over, more opaque than round it.
    let hole = sharpen
        .as_ref()
        .filter(|sharpen| sharpen.see_through)
        .and_then(|sharpen| sharpen.detail.as_ref())
        .map(|(_, region)| *region);
    let pixels = match hole {
        None => img(Arc::clone(image))
            .absolute()
            .size_full()
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        Some(region) => {
            let (image, size) = (Arc::clone(image), image.size(0));
            gpui::canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let picture = ObjectFit::Contain.get_bounds(bounds, size);
                    let hole = region_bounds(picture, region, (width, height));
                    for part in around(picture, hole) {
                        window.with_content_mask(Some(gpui::ContentMask::new(part)), |window| {
                            let _ = window.paint_image(
                                picture,
                                picture,
                                gpui::Corners::default(),
                                Arc::clone(&image),
                                0,
                                false,
                            );
                        });
                    }
                },
            )
            .absolute()
            .size_full()
            .into_any_element()
        }
    };
    let backdrop = backdrop.map(|color| {
        let size = image.size(0);
        gpui::canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                window.paint_quad(gpui::fill(
                    ObjectFit::Contain.get_bounds(bounds, size),
                    color,
                ));
            },
        )
        .absolute()
        .size_full()
    });
    let raster = {
        let size = image.size(0);
        u32::try_from(size.width.0.max(size.height.0)).unwrap_or(0)
    };
    // What shows past what is held whole (ADR-146, 5), over its place.
    let detail = sharpen
        .as_ref()
        .and_then(|sharpen| sharpen.detail.clone())
        .map(|(detail, region)| {
            let size = image.size(0);
            gpui::canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let picture = ObjectFit::Contain.get_bounds(bounds, size);
                    let at = region_bounds(picture, region, (width, height));
                    let _ = window.paint_image(
                        at,
                        at,
                        gpui::Corners::default(),
                        Arc::clone(&detail),
                        0,
                        false,
                    );
                },
            )
            .absolute()
            .size_full()
        });
    let watch = sharpen.map(|sharpen| sharpen.watch(raster, (width, height)));
    if let Some(zoom) = lay.zoom {
        // Smaller than the panel, it sits in the middle, as whole; larger,
        // the wrapper grows with it and it scrolls from its corner. Across
        // the column, a stretched wrapper would keep the panel's width and
        // the picture would spill out of it on both sides, out of reach: it
        // starts at the left instead, as wide as the picture or the panel.
        scrolling(
            div()
                .flex_grow_1()
                .flex_shrink_0()
                .min_w_full()
                .map(|mut d| {
                    d.style().align_self = Some(gpui::AlignSelf::FlexStart);
                    d
                })
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .w(px(width * zoom))
                        .h(px(height * zoom))
                        .children(backdrop)
                        .child(pixels)
                        .children(detail)
                        .children(watch),
                )
                .into_any_element(),
        )
    } else if lay.fit_width {
        // As wide as the panel, as tall as its proportions say.
        scrolling(
            div()
                .relative()
                .flex_shrink_0()
                .w_full()
                .map(|mut d| {
                    d.style().aspect_ratio = Some(width / height);
                    d
                })
                .children(backdrop)
                .child(pixels)
                .children(detail)
                .children(watch)
                .into_any_element(),
        )
    } else {
        // Whole: a picture never larger than its own size, a film as large
        // as the panel (`Lay::scale`). It never scrolls; it sits in the
        // same tracked container so the zoom steps know the scale it is
        // shown at (`picture_scale`).
        scrolling(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .relative()
                        .size_full()
                        .when(lay.shown_as == ShownAs::Picture, |d| {
                            d.max_w(px(width)).max_h(px(height))
                        })
                        .children(backdrop)
                        .child(pixels)
                        .children(detail)
                        .children(watch),
                )
                .into_any_element(),
        )
    }
}

/// Where `region` of a picture of `own` size (left, top, width, height, in
/// its own pixels) lies on the screen, the picture drawn over `picture`.
fn region_bounds(
    picture: gpui::Bounds<gpui::Pixels>,
    [x, y, w, h]: [u32; 4],
    (width, height): (f32, f32),
) -> gpui::Bounds<gpui::Pixels> {
    let across = f32::from(picture.size.width) / width;
    let down = f32::from(picture.size.height) / height;
    gpui::Bounds::new(
        gpui::point(
            picture.origin.x + px(x as f32 * across),
            picture.origin.y + px(y as f32 * down),
        ),
        gpui::size(px(w as f32 * across), px(h as f32 * down)),
    )
}

/// What of `whole` lies round `hole`, within it: above, below, then beside
/// it, each empty one left out; all of it where the hole is empty.
fn around(
    whole: gpui::Bounds<gpui::Pixels>,
    hole: gpui::Bounds<gpui::Pixels>,
) -> Vec<gpui::Bounds<gpui::Pixels>> {
    let filled =
        |part: &gpui::Bounds<gpui::Pixels>| part.size.width > px(0.) && part.size.height > px(0.);
    let hole = hole.intersect(&whole);
    if !filled(&hole) {
        return vec![whole];
    }
    let corners = |left, top, right, bottom| {
        gpui::Bounds::from_corners(gpui::point(left, top), gpui::point(right, bottom))
    };
    [
        corners(whole.left(), whole.top(), whole.right(), hole.top()),
        corners(whole.left(), hole.bottom(), whole.right(), whole.bottom()),
        corners(whole.left(), hole.top(), hole.left(), hole.bottom()),
        corners(hole.right(), hole.top(), whole.right(), hole.bottom()),
    ]
    .into_iter()
    .filter(filled)
    .collect()
}

/// Who a picture asks for more pixels (`picture`), the side it already
/// asked for, so it asks once per step, and the most it can have: its own
/// pixels, as many as `limits::PICTURE_HELD` holds (ADR-146).
pub(crate) struct Sharpen {
    pub(crate) shell: gpui::WeakEntity<Shell>,
    pub(crate) asked: u32,
    pub(crate) most: u32,
    /// Past what is held whole (ADR-146, 5): the region shown or asked and
    /// its side, which a region within it at no larger side is not asked
    /// again for, and what shows of it, drawn over the whole.
    pub(crate) region: Option<([u32; 4], u32)>,
    pub(crate) detail: Option<(Arc<RenderImage>, [u32; 4])>,
    /// Whether it may be a tenth short while the walk goes on (`PATIENT`).
    pub(crate) patient: bool,
    /// Whether it lets what is behind it through (its `ink`): the whole is
    /// then not drawn under `detail`.
    pub(crate) see_through: bool,
}

/// Steps a picture is drawn again at: a zoom step of 1.25 crosses at most
/// one, and a picture a little short of its pixels is left as it is.
const SHARPEN_STEP: u32 = 512;

/// How short of what it covers a picture is left as it is: a little; a
/// tenth while stepping (`Cover::Quick`), decoded at its side once the
/// walk stops (`Shell::settle_picture`).
const SLACK: f32 = 1.05;
const PATIENT: f32 = 1. / QUICK_SHORT + 0.01;

impl Sharpen {
    /// A canvas over the picture's box that, once laid out, measures the
    /// device pixels the picture covers (whole in the box, like `Contain`).
    pub(crate) fn watch(self, raster: u32, (width, height): (f32, f32)) -> gpui::Canvas<()> {
        gpui::canvas(
            move |bounds, window, cx| {
                let scale = (f32::from(bounds.size.width) / width)
                    .min(f32::from(bounds.size.height) / height);
                let covered = width.max(height) * scale * window.scale_factor();
                let shell = self.shell.clone();
                let slack = if self.patient { PATIENT } else { SLACK };
                if let Some(side) = sharper(covered, raster, self.asked, self.most, slack) {
                    window.defer(cx, move |window, cx| {
                        if let Some(shell) = shell.upgrade() {
                            shell.update(cx, |shell, cx| shell.sharpen_picture(side, window, cx));
                        }
                    });
                    return;
                }
                // Whole in the box, as `Contain` lays it, and what of it
                // shows.
                let (shown_width, shown_height) = (width * scale, height * scale);
                let picture = [
                    f32::from(bounds.origin.x) + (f32::from(bounds.size.width) - shown_width) / 2.,
                    f32::from(bounds.origin.y)
                        + (f32::from(bounds.size.height) - shown_height) / 2.,
                    shown_width,
                    shown_height,
                ];
                let mask = window.content_mask().bounds;
                let view = [
                    f32::from(mask.origin.x),
                    f32::from(mask.origin.y),
                    f32::from(mask.size.width),
                    f32::from(mask.size.height),
                ];
                let own = (width as u32, height as u32);
                // Shown no larger than what is held whole again (zoomed
                // out): what showed past it, or was asked, goes.
                if !past_held(covered, raster, self.most, own) {
                    if self.region.is_some() {
                        window.defer(cx, move |window, cx| {
                            if let Some(shell) = shell.upgrade() {
                                shell.update(cx, |shell, cx| shell.detail_unneeded(window, cx));
                            }
                        });
                    }
                    return;
                }
                if let Some((region, side)) =
                    region_past_held(covered, raster, self.most, own, picture, view, self.region)
                {
                    window.defer(cx, move |_, cx| {
                        if let Some(shell) = shell.upgrade() {
                            shell.update(cx, |shell, _| shell.sharpen_region(region, side));
                        }
                    });
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }
}

/// What of a picture to decode past what is held of it whole (ADR-146, 5),
/// and the side to decode it at: when it covers `covered` device pixels on
/// its longer side and holds `raster`, already as many as may be held
/// whole (`most`), fewer than its `own`. `picture` is its rectangle in the
/// window and `view` what shows there (left, top, width, height, in
/// pixels). The part in view, and a margin round it of half as much each
/// way, as many pixels as `PICTURE_HELD` allows, at the side it covers,
/// never past its own. `None` while what is held suffices, nothing shows,
/// or `held` (a region shown or asked, and its side) holds what shows at
/// that side.
pub(crate) fn region_past_held(
    covered: f32,
    raster: u32,
    most: u32,
    own: (u32, u32),
    picture: [f32; 4],
    view: [f32; 4],
    held: Option<([u32; 4], u32)>,
) -> Option<([u32; 4], u32)> {
    use skwir_platform::inspection::limits::PICTURE_HELD;
    let longer = own.0.max(own.1);
    if !past_held(covered, raster, most, own) {
        return None;
    }
    let [left, top, width, height] = picture;
    if !(width > 0. && height > 0.) {
        return None;
    }
    // What shows, in the picture's own pixels.
    let (across, down) = (
        f64::from(own.0) / f64::from(width),
        f64::from(own.1) / f64::from(height),
    );
    let from = |at: f32, start: f32, scale: f64, most: u32| {
        ((f64::from(at - start) * scale).floor().max(0.) as u32).min(most)
    };
    let to = |at: f32, start: f32, scale: f64, most: u32| {
        ((f64::from(at - start) * scale).ceil().max(0.) as u32).min(most)
    };
    let x0 = from(left.max(view[0]), left, across, own.0);
    let y0 = from(top.max(view[1]), top, down, own.1);
    let x1 = to((left + width).min(view[0] + view[2]), left, across, own.0);
    let y1 = to((top + height).min(view[1] + view[3]), top, down, own.1);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    // Its pixels at the side it covers: no more than may be held, the
    // margin included where there is room for it; where what shows alone
    // is more (a screen of more device pixels than the bound), a smaller
    // side and no margin.
    let mut side = (covered.ceil() as u32).min(longer);
    let ratio = f64::from(side) / f64::from(longer);
    let shown = f64::from(x1 - x0) * f64::from(y1 - y0) * ratio * ratio;
    let room = PICTURE_HELD as f64 / shown;
    if room < 1. {
        side = ((f64::from(side) * room.sqrt()).floor() as u32).max(1);
    }
    // Held already at that side, the side asked as the bound leaves it:
    // asked again, the same region would be decoded again.
    if let Some(([hx, hy, hw, hh], held_side)) = held
        && held_side as f32 * 1.05 >= side as f32
        && hx <= x0
        && hy <= y0
        && hx + hw >= x1
        && hy + hh >= y1
    {
        return None;
    }
    let margin = ((room.sqrt() - 1.) / 2.).clamp(0., 0.5);
    let grow = |length: u32| (f64::from(length) * margin).floor() as u32;
    let (grow_x, grow_y) = (grow(x1 - x0), grow(y1 - y0));
    let (x0, y0) = (x0.saturating_sub(grow_x), y0.saturating_sub(grow_y));
    let (x1, y1) = ((x1 + grow_x).min(own.0), (y1 + grow_y).min(own.1));
    Some(([x0, y0, x1 - x0, y1 - y0], side))
}

/// Whether a picture covering `covered` device pixels on its longer side,
/// holding `raster` of them, is shown past what is held of it whole: held
/// at as many as may be (`most`), fewer than its `own`, and covering more.
fn past_held(covered: f32, raster: u32, most: u32, own: (u32, u32)) -> bool {
    covered.is_finite()
        && raster >= most
        && most < own.0.max(own.1)
        && covered > raster as f32 * 1.05
        && own.0 > 0
        && own.1 > 0
}

/// The side to draw a picture again at, when `covered` device pixels show
/// one of `raster` pixels: the next step up, within `most` (what the
/// picture can have, as many pixels as may be held of it), and above what
/// was already `asked`. `None` while its pixels suffice (short by `slack`
/// at most: a little, `SLACK`; a tenth while stepping, `PATIENT`), what was
/// asked covers it, or it can be no more.
pub(crate) fn sharper(covered: f32, raster: u32, asked: u32, most: u32, slack: f32) -> Option<u32> {
    if !covered.is_finite()
        || covered <= raster as f32 * slack
        || raster >= most
        // Asked already at what it covers: on its way, or all it has.
        || covered <= asked as f32 * slack
    {
        return None;
    }
    let side = ((covered / SHARPEN_STEP as f32).ceil() as u32 * SHARPEN_STEP).min(most);
    (side > raster && side > asked).then_some(side)
}

/// The widest the panel may be: the window less what the panes keep and
/// the sidebar is drawn at (`sidebar`, 0 when it is not). Never a fixed
/// number: a wide window has room for a wide page.
pub use crate::panel_layout::preview_max as max_width;

/// The tallest the panel may be at the bottom, from the window's height the
/// same way, the bars at the interface's `scale` (ADR-117).
pub fn max_height(window: f32, panes: usize, scale: crate::sizes::Scale) -> f32 {
    // Each pane keeps its row, some entries and its footer.
    let kept =
        scale.f((PANE_KEEP_HEIGHT + crate::status::HEIGHT) * panes.max(1) as f32 + TOOLBAR_HEIGHT);
    (window - kept).max(MIN_HEIGHT)
}

/// The preview panel, or `None` when closed.
///
/// At the right edge (`bottom` false) it is as wide as `limit` allows
/// (`Shell::preview_width_limit`); at the bottom, as tall as `limit` allows
/// (`Shell::preview_height_limit`). Either way the pinned player's dock
/// stands at its foot, up to `dock_limit` (`Shell::dock_height_limit`), and
/// the remembered size is kept as the user left it and only drawn smaller
/// while the window is.
pub fn render_panel(
    shell: &Shell,
    bottom: bool,
    limit: f32,
    dock_limit: f32,
    cx: &mut Context<Shell>,
) -> Option<AnyElement> {
    if !shell.preview.panel_open() {
        return None;
    }
    let theme = cx.global::<Theme>().clone();
    // Its edge toward the panes; a double click gives it its own size back.
    // As a card (`Theme::cards`), the gutter beside it, which its rounded
    // corners would cut inside it.
    let (height, width) = (
        |this: &mut Shell| this.preview.height = None,
        |this: &mut Shell| this.preview.width = DEFAULT_WIDTH,
    );
    let handle = {
        use crate::elements::edge::{Side, edge, gutter};
        let id = "preview-resize";
        match (bottom, theme.cards) {
            (true, false) => edge(id, Side::Top, ResizeHeightHandle, height, cx),
            (true, true) => gutter(id, Side::Top, ResizeHeightHandle, height, cx),
            (false, false) => edge(id, Side::Start, ResizeHandle, width, cx),
            (false, true) => gutter(id, Side::Start, ResizeHandle, width, cx),
        }
    };
    // While peek shows the preview, the panel is only a picture of it: the
    // kept rows, which take the keyboard, are drawn in peek alone.
    let interactive = !shell.preview.peek;
    // Hidden (`ui.preview_header`, issue #33), Properties says what it
    // said (`properties::render`).
    let headed = shell.prefs.preview_header;
    let heading = headed.then(|| header(shell, &theme, Heads::Panel, Some(theme.window_bar()), cx));
    // As cards, what it holds is cards of their own, the header heading the
    // first (`cards_under`).
    let content = if theme.cards {
        cards_under(
            shell,
            &theme,
            shell.preview.preview_on,
            interactive,
            bottom,
            theme.preview_grounds(),
            heading,
            cx,
        )
    } else {
        let body = under_card(
            shell,
            &theme,
            Under {
                previews: shell.preview.preview_on,
                interactive,
                wide: bottom,
                headed,
            },
            theme.preview_grounds(),
            cx,
        );
        div()
            .flex()
            .flex_col()
            .children(heading)
            .child(body)
            .flex_1()
            .min_h_0()
            .w_full()
            .into_any_element()
    };
    // Outlined while what it shows holds the keyboard a key moved here
    // (issue #36): over the preview, not the pinned player under it.
    let content = match shell.keys_outline(crate::keys_shown::Part::Preview, &theme) {
        Some(outline) => div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(content)
            .child(outline)
            .into_any_element(),
        None => content,
    };
    // At the right, the panel's own bar mirrors the sidebar's header: as
    // tall as a pane's row, their edges meeting, with Split, Properties and
    // Preview at the window's edge (`Shell::toggles_at`), saying their
    // names while the panel is wide enough.
    let bar = (!bottom).then(|| {
        let variants = [true, false]
            .into_iter()
            .map(|labeled| {
                let [split, properties, preview] =
                    crate::address::panel_toggles(shell, labeled, cx);
                let buttons =
                    crate::title_bar::top_row_buttons(shell, crate::title_bar::End::End, cx);
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .gap(sized(2.))
                    .child(div().flex_1())
                    .children(crate::address::panel_pin(shell, cx))
                    .child(split)
                    .child(properties)
                    .child(preview)
                    .children(buttons)
                    .into_any_element()
            })
            .collect();
        div()
            .id("preview-header")
            .tab_group()
            // Its empty parts move the window while its buttons are in the
            // top row.
            .relative()
            .children(crate::title_bar::top_row_drag(shell, true))
            .flex_none()
            .w_full()
            // As tall as a pane's row at every text size (ADR-117).
            .h(sized(crate::address::PANE_ROW_HEIGHT))
            .px(sized(6.))
            // As a card, above it on the frame (`Theme::cards`): the
            // window's buttons, never a card's.
            .when_some(theme.chrome_ground(), gpui::Styled::bg)
            .when(theme.lines(), |d| d.border_b_1().border_color(theme.border))
            .child(crate::elements::adaptive::AdaptiveRow {
                variants,
                height: crate::address::PANE_ROW_HEIGHT - theme.line_width(),
                chosen: None,
            })
    });
    // A landmark beside the files, named and described by what it shows.
    let panel = div()
        .id("preview-panel")
        .role(gpui::Role::Complementary)
        // Over the files it takes the keyboard whatever it shows, for F6 to
        // reach it and Escape to close it.
        .when(shell.preview_floats(), |d| {
            d.track_focus(&shell.preview_panel_focus)
        })
        .aria_label(
            if shell.preview.preview_on {
                words!(
                    preview_panel = "Preview",
                    note = "What a screen reader calls the panel beside the files while it shows the file's preview."
                )
            } else {
                properties_name()
            }
            .say(),
        )
        .when_some(said(shell), |d, (name, facts)| {
            d.aria_description(
                words!(
                    preview_panel_said = "{ $name }, { $facts }",
                    name = name.to_string(),
                    facts = facts,
                    note = "What a screen reader hears of the preview panel: the name of the file shown, then its type, size and date."
                )
                .say(),
            )
        })
        .relative()
        .flex_none()
        .flex()
        // Its parts paint their own grounds: its bars, the content's paper
        // or letterbox, Properties, the dock.
        .border_color(theme.border);
    let panel = if bottom {
        panel
            .w_full()
            .h(px(shell.preview_panel_height().min(limit)))
            .when(theme.lines(), gpui::Styled::border_t_1)
    } else {
        panel
            .w(px(shell.preview.width.min(limit)))
            .h_full()
            .when(theme.lines(), gpui::Styled::border_l_1)
    };
    let (bar, above) = if theme.cards {
        (None, bar)
    } else {
        (bar, None)
    };
    let dock = crate::dock::render(shell, dock_limit, cx);
    let panel = panel.flex_col().children(bar).child(content);
    if !theme.cards {
        return Some(panel.children(dock).child(handle).into_any_element());
    }
    // The pinned player a card of its own, under a gutter that is its edge.
    let panel = match dock {
        Some(dock) => panel
            .child(shell.dock_gutter(cx))
            .child(crate::elements::frame::card(
                &shell.frame_cards,
                gpui::Corners::all(theme.opacity.interface),
                dock,
            )),
        None => panel,
    };
    // The gutter before it its edge, the window's buttons above it at the
    // right: its first card's top level with the files' under the panes'
    // rows.
    let card = panel;
    let card = match above {
        Some(above) => div()
            .h_full()
            .flex()
            .flex_col()
            .child(above)
            .child(div().flex_1().min_h_0().flex().child(card))
            .into_any_element(),
        None => card.into_any_element(),
    };
    Some(
        div()
            .flex()
            .flex_none()
            .when(bottom, |d| d.flex_col().w_full())
            .when(!bottom, gpui::Styled::h_full)
            .child(handle)
            .child(card)
            .into_any_element(),
    )
}

/// The key that opened peek, until it is let go: a tap leaves peek open,
/// as before; held until the system repeats it, by the user's own delay,
/// it shows peek only while it is held, unless peek was put to use
/// meanwhile (ADR-066).
#[derive(Debug, PartialEq)]
pub(crate) struct PeekPress {
    /// The key, as its release names it (`Keystroke::key`).
    key: String,
    /// The platform repeated it: it is held.
    held: bool,
    /// Something other than walking the files was done in peek while it
    /// was held (a command, a click): its release leaves peek open.
    used: bool,
}

impl PeekPress {
    pub fn new(key: &str) -> Self {
        PeekPress {
            key: key.to_owned(),
            held: false,
            used: false,
        }
    }

    /// The platform repeated `key`, a key held down.
    pub fn repeated(&mut self, key: &str) {
        if key == self.key {
            self.held = true;
        }
    }

    /// Peek was put to use: it stays when the key is let go.
    pub fn used(&mut self) {
        self.used = true;
    }

    /// Whether letting go of the key closes peek.
    pub fn closes(&self) -> bool {
        self.held && !self.used
    }
}

/// The centered peek overlay, or `None`.
pub fn render_peek(shell: &Shell, window: &Window, cx: &mut Context<Shell>) -> Option<AnyElement> {
    if !shell.preview.peek {
        return None;
    }
    if shell.preview.fullscreen.is_some() {
        return crate::fullscreen::render(shell, cx);
    }
    let theme = cx.global::<Theme>().clone();
    let focus = shell.preview.peek_focus.clone()?;
    // Beside a container's list, every arrow is the list's while it has the
    // keyboard, and the player's once that has it (`Shell::player_keys`).
    let listed = shell.members_play();
    let hint = if listed && !shell.container_has_keyboard(window, cx) {
        words!(
            preview_peek_player_keys =
                "Space play/pause · arrows seek · M mute · F fullscreen · Escape exit",
            note = "What a screen reader hears of peek playing a sound or a film of an archive: what its keys do. Space, M, F and Escape are keys."
        )
    } else if shell.shows_player() && shell.preview.media.is_taken_up() && !listed {
        words!(
            preview_peek_player_seek_keys = "Space play/pause · Left and Right seek · Up and Down to move · M mute · F fullscreen · Escape exit",
            note = "What a screen reader hears of peek playing a sound or a film: what its keys do; to move is to the next file. Space, Left, Right, Up, Down, M, F and Escape are keys."
        )
    } else if shell.shows_player() {
        words!(
            preview_peek_player_walk_keys =
                "Space play/pause · arrows to move · M mute · F fullscreen · Escape exit",
            note = "What a screen reader hears of peek showing a sound or a film not played yet: what its keys do; to move is to the next file. Space, M, F and Escape are keys."
        )
    } else if shell.fullscreen_shows().is_some() {
        words!(
            preview_peek_fullscreen_keys =
                "Space or Escape to close · arrows to move · F fullscreen",
            note = "What a screen reader hears of peek: what its keys do. Space, Escape and F are keys."
        )
    } else {
        words!(
            preview_peek_keys = "Space or Escape to close · arrows to move",
            note =
                "What a screen reader hears of peek: what its keys do. Space and Escape are keys."
        )
    };
    Some(
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.scrim)
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close_peek(window, cx)),
            )
            .child(
                // A dialog named by the file it shows: as the arrows move to
                // another, the name a screen reader says changes with it.
                div()
                    .id("preview-peek")
                    .role(gpui::Role::Dialog)
                    .aria_modal()
                    .when_some(said(shell), |d, (name, facts)| {
                        d.aria_label(name).aria_description(
                            words!(
                                preview_peek_said = "{ $facts }. { $hint }",
                                facts = facts,
                                hint = hint.clone(),
                                note = "What a screen reader hears of peek: the type, size and date of the file shown, then what its keys do."
                            )
                            .say(),
                        )
                    })
                    .track_focus(&focus)
                    .key_context(keymap::PEEK)
                    // A click while the key that opened it is held: peek is
                    // in use, and stays when the key is let go.
                    .capture_any_mouse_down(cx.listener(|this, _, _, _| {
                        if let Some(press) = &mut this.preview.peek_press {
                            press.used();
                        }
                    }))
                    .w(gpui::relative(0.8))
                    .h(gpui::relative(0.8))
                    .flex()
                    .flex_col()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.surface)
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Hidden (`ui.peek_header`, issue #33) with its
                    // Properties and ×: Escape and Space close peek.
                    .when(shell.prefs.peek_header, |d| {
                        d.child(header(shell, &theme, Heads::Peek, None, cx))
                    })
                    .child(under_card(
                        shell,
                        &theme,
                        Under {
                            previews: true,
                            interactive: true,
                            wide: true,
                            headed: shell.prefs.peek_header,
                        },
                        theme.grounds(),
                        cx,
                    ))
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .text_body()
                            .text_color(theme.text_muted)
                            .border_t_1()
                            .border_color(theme.border)
                            .child(hint.say()),
                    ),
            )
            .into_any_element(),
    )
}

/// The window's own rows of the preview's More, before the plugins' and
/// what the menu sources answer: Open externally, Copy path, and in a
/// viewer's window (`viewer`) Show in Skwir (ADR-151, 5).
pub(crate) fn own_entry_items(viewer: bool) -> Vec<skwir_core::registry::MenuItem> {
    use skwir_core::command::Invocation;
    use skwir_core::registry::MenuItem;
    let own = |order, title: Words, icon: &str, name: &str| {
        MenuItem::new("preview", title, icon, order, Invocation::new(name))
    };
    let mut items = vec![
        own(
            0,
            words!(
                preview_open_external = "Open externally",
                note = "A preview's menu row: open the file in the application the desktop opens it with."
            ),
            "open",
            "ui.preview_open_external",
        ),
        own(
            100,
            words!(
                preview_copy_path = "Copy path",
                note = "A preview's menu row: copy the file's path."
            ),
            "copy",
            "ui.preview_copy_path",
        ),
    ];
    if viewer {
        // Of what opens it (0xx, ADR-099), after Open With's.
        items.push(own(
            9,
            words!(
                preview_viewer_reveal = "Show in Skwir",
                note = "A row of the More menu of a window showing one file's preview alone (skwir view): open the file's folder in Skwir, the file selected."
            ),
            "folder",
            "ui.viewer_reveal",
        ));
    }
    items
}

/// A viewer's window (`skwir view`, ADR-151, 3): peek's card filling the
/// window, the file's bar and its preview, with the whole screen in its
/// place while it shows. Its keys are the viewer's (`keymap::VIEWER`), and
/// its header is the window's top row: where skwir draws the window's
/// buttons there (ADR-138), they stand at its ends (`Heads::Viewer`).
pub(crate) fn render_viewed(shell: &Shell, cx: &mut Context<Shell>) -> AnyElement {
    if shell.preview.fullscreen.is_some()
        && let Some(whole) = crate::fullscreen::render(shell, cx)
    {
        return whole;
    }
    let theme = cx.global::<Theme>().clone();
    // Its header is the window's top row (`Heads::Viewer`).
    div()
        .id("viewer")
        .role(gpui::Role::Main)
        .when_some(said(shell), |d, (name, facts)| {
            d.aria_label(name).aria_description(facts)
        })
        .when_some(shell.preview.peek_focus.as_ref(), |d, focus| {
            d.track_focus(focus)
        })
        .key_context(keymap::VIEWER)
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_col()
        .bg(theme.surface)
        // Hidden (`ui.peek_header`, issue #33) with what it holds: in the
        // top row, the window's buttons too; Escape closes the window.
        .when(shell.prefs.peek_header, |d| {
            d.child(header(shell, &theme, Heads::Viewer, None, cx))
        })
        .child(under_card(
            shell,
            &theme,
            Under {
                previews: true,
                interactive: true,
                wide: true,
                headed: shell.prefs.peek_header,
            },
            theme.grounds(),
            cx,
        ))
        .into_any_element()
}

/// The focus of each of More's rows about the entry (`items`, drawn by
/// `preview_bar::entry_rows_of`), in its tab order as the others are (gpui
/// keeps a tracked handle's own), those that open a submenu its parents
/// (`Submenu::parents`). As a source fills them in, each keeps its own,
/// found by what it runs, else that of the row gone from its place
/// (`toolbar::kept`): the keyboard stays on its row, or on what took its
/// place ("Open externally" now "Open With Preview"), and from one gone
/// with its place goes to the last. Asked at every frame
/// (`Shell::key_popup_rows`): rows that are what they were keep what they
/// have.
pub(crate) fn more_rows(
    popup: &mut crate::toolbar::Popup,
    items: &[skwir_core::registry::MenuItem],
    window: &mut Window,
    cx: &mut Context<Shell>,
) {
    let rows = crate::preview_bar::entry_rows_of(items);
    let keys: Vec<String> = rows
        .iter()
        .map(|row| crate::menu::row_key(items, row).unwrap_or_default())
        .collect();
    if popup.rows.iter().map(|(key, _)| key).eq(&keys) {
        return;
    }
    let focused = popup
        .rows
        .iter()
        .position(|(_, focus)| focus.is_focused(window));
    popup.rows = crate::toolbar::kept(std::mem::take(&mut popup.rows), keys, || {
        cx.focus_handle().tab_stop(true).tab_index(0)
    });
    popup.sub.parents = rows
        .iter()
        .zip(&popup.rows)
        .filter_map(|(row, (_, focus))| match row {
            crate::menu::Row::Parent(name) => Some((name.clone().into(), focus.clone())),
            crate::menu::Row::Item(_) | crate::menu::Row::Choice(_) => None,
        })
        .collect();
    if let Some(at) = focused
        && !popup.rows.iter().any(|(_, focus)| focus.is_focused(window))
    {
        let to = popup
            .rows
            .get(at)
            .or(popup.rows.last())
            .map(|(_, focus)| focus);
        window.focus(to.unwrap_or(&popup.focus), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Counted, Lay, PATIENT, PeekPress, SHARPEN_STEP, SLACK, ShownAs, SourceTypes, Version,
        arrowed, count_waits, max_width, picture_written, selection_stamp, sharper, still_counts,
        zoomed_offset,
    };
    use skwir_core::workspace::{PaneId, Selection};

    /// What a skwir cut short left written in the clear goes as the next
    /// one starts (ADR-172, 5), wherever the system has it written; what a
    /// running one shows stays.
    #[test]
    fn what_a_killed_skwir_wrote_out_is_removed_and_a_running_ones_kept() {
        let tmp = tempfile::tempdir().unwrap();
        #[allow(clippy::disallowed_methods)] // A test's own program, ended.
        let mut ended = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        ended.wait().unwrap();
        // The session's folder too: both are swept alike.
        let left = skwir_core::sealed::left_behind(tmp.path(), super::MEMBERS);
        assert_eq!(left.len(), 2, "the cache, and where it is in the clear");
        let of = |directory: &std::path::Path, pid: u32| {
            let folder = directory.join(pid.to_string());
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("a member"), b"clear").unwrap();
            folder
        };
        for directory in left {
            let killed = of(&directory, ended.id());
            let running = of(&directory, std::process::id());
            super::sweep(&directory);
            assert!(!killed.exists(), "{killed:?}");
            assert!(running.exists(), "{running:?}");
            std::fs::remove_dir_all(running).unwrap();
        }
    }

    /// A switch to another file holds what the file left shows
    /// (`Showing`): traded out of the state and back whole, drawn as the
    /// file left (its key, so its elements' scroll and places), the next
    /// file whole only once its content, its type and its icon are there
    /// (or known to be none), and the switch due by its time.
    #[test]
    fn a_file_left_is_held_whole_until_the_next_is() {
        use super::{Pending, PreviewContent, PreviewKey, Showing, Typing};
        let key = |name: &str| PreviewKey {
            pane: PaneId(1),
            id: skwir_core::EntryId::at_path(
                skwir_core::FileId::new(1, name.len() as u64),
                std::path::Path::new(name),
            ),
            path: name.into(),
            content: None,
            providers: 0,
        };
        let mut state = super::PreviewState::default();
        state.key = Some(key("a.md"));
        state.page = 7;
        state.text_percent = Some(150);
        state.content = Some(PreviewContent::Generic);
        let shown_left = state.shown();
        // What the file left shows set aside, the state as fresh as a
        // cancel leaves it, for the next file, now asked for...
        let mut left = Box::new(Showing::fresh(crate::reader::ReaderState::new(
            false, false,
        )));
        left.swap(&mut state);
        let held_key = state.key.replace(key("b.txt"));
        assert_eq!((state.page, state.text_percent), (1, None));
        assert!(state.content.is_none());
        // ...whole once all of it is there.
        assert!(!state.next_whole());
        state.content = Some(PreviewContent::Dir {
            items: 2,
            folders: 1,
        });
        assert!(!state.next_whole(), "its type not read yet");
        state.info.typing = Typing::Settled;
        assert!(!state.next_whole(), "its icon not known yet");
        // None in the theme is known too: its stand-in for good, nothing
        // to wait for (a machine with no icon theme, as GitHub's runner,
        // held every switch until the hold was due).
        state.info.icon = crate::icons::Found::Lacks;
        assert!(state.next_whole(), "no icon to come");
        state.info.icon = crate::icons::Found::Pic(crate::icons::Pic::Shape(
            std::path::Path::new("x.svg").into(),
        ));
        assert!(state.next_whole());
        let shown_next = state.shown();
        assert_ne!(shown_next, shown_left);
        // Held, the file left is drawn as itself, under its own key,
        // whatever is asked.
        left.swap(&mut state);
        assert_eq!((state.page, state.text_percent), (7, Some(150)));
        assert!(matches!(&state.content, Some(PreviewContent::Generic)));
        assert!(matches!(
            &left.content,
            Some(PreviewContent::Dir { items: 2, .. })
        ));
        state.pending = Some(Pending {
            next: left,
            until: std::time::Instant::now() + crate::tabs::HOLD,
            key: held_key,
            whole: false,
            back: None,
        });
        assert!(state.holds_left());
        assert_eq!(
            state.drawn_key().map(|key| key.path.as_path()),
            Some("a.md".as_ref())
        );
        assert_eq!(
            state.key.as_ref().map(|key| key.path.as_path()),
            Some("b.txt".as_ref())
        );
        assert_eq!(state.shown(), shown_left);
        let pending = state.pending.take().expect("waiting");
        assert!(
            !super::PreviewState::switch_due(&pending),
            "its time not up"
        );
        let late = Pending {
            until: std::time::Instant::now(),
            ..pending
        };
        assert!(super::PreviewState::switch_due(&late));
        // Nothing waiting, what is drawn is of the file asked for.
        assert_eq!(
            state.drawn_key().map(|key| key.path.as_path()),
            Some("b.txt".as_ref())
        );
    }

    /// A step back to the file held while a switch waits (A, B, A again
    /// within the hold) is no switch: the same key at the same version,
    /// or not stat-ed; another file, or the same one changed since, is.
    /// A preview kept weighs what its inspection's rows hold (an
    /// archive's members, a table's rows): four large archives kept would
    /// otherwise count as nothing against `kept_preview::BYTES`.
    #[test]
    fn an_inspection_s_rows_weigh_what_they_hold() {
        use skwir_core::inspection::{Inspection, InspectionKind, Row};
        let name = |n: usize| format!("folder/member-{n:05}.txt");
        let rows = (0..2000)
            .map(|n| Row {
                cells: vec![name(n), "12 KB".into()],
                ..Row::default()
            })
            .collect();
        let display = crate::inspector::Display::new(
            Inspection {
                kind: InspectionKind::Archive,
                rows,
                ..Inspection::default()
            },
            &crate::code_preview::CodeTheme::own(false),
        );
        let mut state = super::PreviewState::default();
        state.content = Some(super::PreviewContent::Inspection(display));
        assert!(
            state.weight() >= 2000 * (name(0).len() + "12 KB".len()),
            "{} bytes",
            state.weight()
        );
    }

    #[test]
    fn a_step_back_to_the_file_held_is_no_switch() {
        use super::{Back, PreviewKey, Version};
        let key = |name: &str| PreviewKey {
            pane: PaneId(1),
            id: skwir_core::EntryId::at_path(
                skwir_core::FileId::new(1, name.len() as u64),
                std::path::Path::new(name),
            ),
            path: name.into(),
            content: None,
            providers: 0,
        };
        let at = |modified: u64| Version {
            modified: Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(modified)),
            size: Some(9),
            code: crate::code_preview::CodeTheme::own(false),
            diagrams: skwir_core::inspection::DiagramLook::default(),
            grammars: 0,
        };
        let back = Back {
            version: Some(at(5)),
            named: None,
            played: false,
            stand_in_asked: None,
            laid_out_at: None,
        };
        let held = key("l'été.md");
        assert!(back.finds(&held, &key("l'été.md"), &at(5), true));
        assert!(!back.finds(&held, &key("two words.md"), &at(5), true));
        assert!(
            !back.finds(&held, &key("l'été.md"), &at(6), true),
            "written since: read again"
        );
        assert!(
            back.finds(&held, &key("l'été.md"), &at(6), false),
            "not stat-ed: says nothing of its version"
        );
    }

    /// A search's hit is opened at the page its words were found on, though
    /// its preview was kept from its folder or from another search; come
    /// back to in the same search, it stays where the reader left it.
    #[test]
    fn a_hit_is_opened_at_its_page_once_in_each_search() {
        use super::{Showing, match_to_open};
        use skwir_core::fields::{Matched, Part};
        use skwir_core::location::Location;
        let noted = |part, kind| {
            let mut metadata = skwir_core::entry::Metadata::default();
            let matched = Matched {
                part,
                parts: 1,
                kind,
                name: None,
            };
            metadata.set(
                skwir_core::entry::keys::MATCHED,
                matched.value(),
                skwir_core::entry::Provenance::Filesystem,
            );
            metadata
        };
        let folder = Location::new("file", "/x/l'été");
        let budget = Location::new("search", "content:budget");
        let audit = Location::new("search", "content:audit");
        let opened = |shown: &mut Option<Location>, at: &Location, hit: &_| {
            match_to_open(shown, Some(at), hit).map(|matched| matched.part)
        };
        let mut shown = None;
        let plain = skwir_core::entry::Metadata::default();
        assert_eq!(opened(&mut shown, &folder, &plain), None);
        let hit = noted(87, Part::Page);
        assert_eq!(opened(&mut shown, &budget, &hit), Some(87));
        assert_eq!(opened(&mut shown, &budget, &hit), None);
        // Written since, its words moved: the reader is not.
        let moved = noted(88, Part::Page);
        assert_eq!(opened(&mut shown, &budget, &moved), None);
        let other = noted(5, Part::Slide);
        assert_eq!(opened(&mut shown, &audit, &other), Some(5));
        // Through its folder and back: a hit come to again.
        assert_eq!(opened(&mut shown, &folder, &plain), None);
        assert_eq!(opened(&mut shown, &audit, &other), Some(5));

        // Kept, it knows where it was shown, whatever is shown meanwhile.
        let mut state = super::PreviewState::default();
        let mut kept = Showing::fresh(crate::reader::ReaderState::new(false, false));
        state.placed_in = Some(folder.clone());
        kept.swap(&mut state);
        assert_eq!(state.placed_in, None);
        state.placed_in = Some(budget.clone());
        kept.swap(&mut state);
        assert_eq!(state.placed_in, Some(folder));
        assert_eq!(kept.placed_in, Some(budget));
    }

    /// A preview kept is shown again only as the file stands: at the
    /// version it was kept at (its time, its size, the colors and grammars
    /// its code is drawn with), or for an entry not stat-ed yet, which
    /// says nothing of its version; a folder as it would be shown now, what
    /// stands for it and its way of looking alike. Else it is read again.
    #[test]
    fn a_kept_preview_is_shown_again_only_as_the_file_stands() {
        use super::{Back, StandIns, Version};
        let at = |modified: u64| Version {
            modified: Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(modified)),
            size: Some(9),
            code: crate::code_preview::CodeTheme::own(false),
            diagrams: skwir_core::inspection::DiagramLook::default(),
            grammars: 0,
        };
        let back = Back {
            version: Some(at(5)),
            named: None,
            played: false,
            stand_in_asked: None,
            laid_out_at: None,
        };
        assert!(back.current(&at(5), true, None));
        assert!(!back.current(&at(6), true, None), "written since");
        assert!(
            !back.current(
                &Version {
                    size: Some(10),
                    ..at(5)
                },
                true,
                None
            ),
            "grown"
        );
        assert!(
            !back.current(
                &Version {
                    code: crate::code_preview::CodeTheme::own(true),
                    ..at(5)
                },
                true,
                None
            ),
            "its code drawn in other colors"
        );
        assert!(
            !back.current(
                &Version {
                    diagrams: skwir_core::inspection::DiagramLook {
                        dark: true,
                        ..Default::default()
                    },
                    ..at(5)
                },
                true,
                None
            ),
            "its diagrams drawn in other colors"
        );
        assert!(
            !back.current(
                &Version {
                    grammars: 1,
                    ..at(5)
                },
                true,
                None
            ),
            "other grammars picked"
        );
        assert!(back.current(&at(6), false, None), "not stat-ed");
        // A folder: what stands for it, and its way of looking.
        assert!(back.current(&at(5), true, Some((&None, true))));
        assert!(
            !back.current(&at(5), true, Some((&None, false))),
            "another way of looking at folders"
        );
        let readme = StandIns::of_names(["README.md"]);
        assert!(
            !back.current(&at(5), true, Some((&readme, true))),
            "stood for by a file now"
        );
        let stood = Back {
            stand_in_asked: readme.clone(),
            ..back
        };
        assert!(stood.current(&at(5), true, Some((&readme, true))));
        assert!(
            !stood.current(&at(5), true, Some((&None, true))),
            "counted now"
        );
    }

    /// What a sync does about a switch, by what it found: a switch begun
    /// while one waited keeps the first file held; one waiting goes once
    /// nothing is to be shown, waits for the rest of the window once the
    /// next file is whole, and waits on otherwise, whether it is whole asked
    /// only then.
    #[test]
    fn a_sync_holds_on_lets_go_or_chains() {
        use super::{AfterSync, after_sync};
        let unasked = || -> bool { panic!("whole asked where it does not matter") };
        assert_eq!(after_sync(true, true, false, unasked), AfterSync::Chain);
        assert_eq!(after_sync(true, true, true, unasked), AfterSync::Chain);
        assert_eq!(after_sync(true, false, true, unasked), AfterSync::LetGo);
        assert_eq!(after_sync(true, false, false, || true), AfterSync::Whole);
        assert_eq!(after_sync(true, false, false, || false), AfterSync::Wait);
        assert_eq!(after_sync(false, true, false, unasked), AfterSync::Begin);
        assert_eq!(after_sync(false, false, true, unasked), AfterSync::Nothing);
    }

    /// A switch keeps the file left drawn where it shows something and the
    /// next file is coming, or whole at once (a picture kept), which changes
    /// with the rest of the window (ADR-163); a file left showing nothing (a
    /// quick step past the hold), or a next file with nothing coming, is
    /// switched to at once.
    #[test]
    fn a_switch_holds_only_what_shows_for_what_comes() {
        use super::holds;
        assert!(
            holds(true, false, true),
            "its request out, or its icon read"
        );
        assert!(!holds(false, false, true), "nothing to hold");
        assert!(holds(true, true, true), "whole at once, with the window");
        assert!(!holds(true, false, false), "nothing coming");
    }

    /// A command acting on the preview or its player switches first, so
    /// it acts on the file selected; a step through the files (the cursor,
    /// a selection, going elsewhere) leaves the hold on, so stepping by key
    /// holds the first file; one not registered switches first.
    #[test]
    fn a_step_by_key_leaves_the_hold_on() {
        use super::switches_first;
        use skwir_core::command::Topic;
        let preview = Some(Topic::Preview);
        assert!(switches_first("ui.preview_zoom", preview, false));
        assert!(switches_first(
            "ui.media_toggle",
            Some(Topic::Player),
            false
        ));
        assert!(switches_first("plugin.unknown", None, false));
        for topic in [
            Topic::Select,
            Topic::Go,
            Topic::Files,
            Topic::View,
            Topic::Tabs,
        ] {
            assert!(
                !switches_first("ui.cursor", Some(topic), false),
                "{topic:?}"
            );
        }
        // The preview's own steps to another file: a viewer's, the whole
        // screen's through pictures; through a document's pages, a step
        // acts on what is shown.
        assert!(!switches_first("ui.viewer_step", preview, false));
        assert!(!switches_first("ui.fullscreen_step", preview, true));
        assert!(switches_first("ui.fullscreen_step", preview, false));
    }

    /// A book laid out by its engine is sized as an inspection is: a
    /// percentage of Reading's 100 %, else Reading's setting (ADR-117).
    #[test]
    fn a_book_s_size_is_a_share_of_reading_s_100() {
        use crate::sizes::{Part, Sizes};
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let mut state = super::PreviewState::default();
        let sizes = Sizes::default().with_step(Part::Reading, 125);
        assert!(close(state.book_text_size(&sizes), 20.));
        // Sized in the preview, Reading's setting no longer moves it...
        state.text_percent = Some(150);
        assert!(close(state.book_text_size(&sizes), 24.));
        let stepped = sizes.with_step(Part::Reading, 80);
        assert!(close(state.book_text_size(&stepped), 24.));
        // ...nor its reset, which follows the setting again.
        state.text_percent = None;
        assert!(close(state.book_text_size(&stepped), 12.8));
    }

    /// A size changed while a book was being laid out, with no session to
    /// lay out again, is kept: the session that comes, laid out at the size
    /// asked before, is laid out again at the one wanted now (ADR-117).
    #[test]
    fn a_size_changed_while_a_book_is_laid_out_is_kept() {
        use super::book_size_moved;
        // Asked at 16 px, Reading at 125 % since: laid out again.
        assert!(book_size_moved(Some(16.), 20.));
        // Asked at the size wanted: kept.
        assert!(!book_size_moved(Some(20.), 20.));
        // Not known what it was asked at: laid out again.
        assert!(book_size_moved(None, 20.));
    }

    /// A request about the file at `path`, as the panel makes one.
    fn asked(path: &std::path::Path) -> super::PreviewRequest {
        super::PreviewRequest {
            entry: super::EntryRef::from_path(path).unwrap(),
            mime: None,
            page: 1,
            seconds: None,
            max_side: super::IMAGE_MAX_SIDE,
            text_size: None,
            fit: None,
            held: super::HeldSlot::default(),
        }
    }

    /// The preview's menu types what it shows as the file menu does: a
    /// link by its target's name, a pipe by what it is whatever its name;
    /// an entry no longer listed by what is read to show it, and nothing
    /// when nothing is.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_preview_s_menu_types_a_link_by_its_target_and_a_pipe_as_one() {
        use skwir_core::entry::{Entry, EntryId, EntryKind, FileId, LinkTarget};
        let id = EntryId::at_path(FileId::new(1, 2), std::path::Path::new("/docs/scan"));
        let mut link = Entry::new(id, "scan", EntryKind::Symlink);
        link.target = Some(LinkTarget {
            kind: EntryKind::File,
            id: FileId::new(1, 3),
            path: Some("/docs/scan-2026.pdf".into()),
        });
        let listed = |entry: &Entry| Some(entry.typed());
        let pdf = "kind:application/pdf";
        let holds = |types: &skwir_platform::mime::SelectionTypes| types.token(pdf) == Some(true);
        assert!(holds(&super::shown_types(listed(&link), None)));
        let pipe = Entry::new(id, "a.pdf", EntryKind::Fifo);
        assert!(!holds(&super::shown_types(listed(&pipe), None)));
        let gone = skwir_core::op::EntryRef::new(FileId::new(1, 4), "/docs/b.pdf");
        assert!(holds(&super::shown_types(None, Some(&gone))));
        assert!(!holds(&super::shown_types(None, None)));
    }

    /// What a preview holds of the file at `path` (ADR-101).
    fn held(path: &std::path::Path) -> std::sync::Arc<super::Held> {
        std::sync::Arc::new(super::Held::open(path, super::WHOLE).unwrap())
    }

    #[test]
    fn flipping_between_two_files_reads_neither_again() {
        let dir = tempfile::tempdir().unwrap();
        let scratch = super::Scratch::from(dir.path().join("scratch"));
        let (a, b) = (dir.path().join("l'été.txt"), dir.path().join("b c.txt"));
        std::fs::write(&a, "one").unwrap();
        std::fs::write(&b, "two").unwrap();
        let mut state = super::PreviewState::default();
        let mut shown = |path: &std::path::Path| {
            let mut request = asked(path);
            request.held = state.held_for(&request.entry, None, false, scratch.clone());
            request.held().unwrap()
        };
        let (first_a, first_b) = (shown(&a), shown(&b));
        // Each read again would be another `Held`: the one kept comes back.
        assert!(std::sync::Arc::ptr_eq(&shown(&a), &first_a));
        assert!(std::sync::Arc::ptr_eq(&shown(&b), &first_b));
        assert!(std::sync::Arc::ptr_eq(&shown(&b), &first_b), "shown again");
        assert!(std::sync::Arc::ptr_eq(&shown(&a), &first_a));
    }

    /// Space tapped leaves peek open; held until the system repeats it, its
    /// release closes peek, unless peek was put to use meanwhile; another
    /// key's repeats hold nothing (ADR-066).
    #[test]
    fn peek_closes_when_the_key_held_to_open_it_is_let_go() {
        let tapped = PeekPress::new("space");
        assert!(!tapped.closes());

        let mut held = PeekPress::new("space");
        held.repeated("right");
        assert!(!held.closes(), "another key repeated");
        held.repeated("space");
        assert!(held.closes());

        let mut used = PeekPress::new("space");
        used.repeated("space");
        used.used();
        assert!(!used.closes());
    }

    #[test]
    fn a_zoom_keeps_what_is_under_the_pointer_there() {
        let close = |(x, y): (f32, f32), (ex, ey): (f32, f32)| {
            assert!((x - ex).abs() < 1e-3 && (y - ey).abs() < 1e-3, "{x} {y}");
        };
        let view = (500., 400.);
        let picture = Lay {
            own: (1000., 800.),
            zoom: Some(1.),
            fit_width: false,
            shown_as: ShownAs::Picture,
        };
        // Its middle under the pointer in the middle of the view, its
        // corners at the view's corners, stay there twice as large.
        let middle = zoomed_offset(picture, 2., view, (-250., -200.), (250., 200.));
        close(middle, (-750., -600.));
        close(
            zoomed_offset(picture, 2., view, (0., 0.), (0., 0.)),
            (0., 0.),
        );
        let far = zoomed_offset(picture, 2., view, (-500., -400.), (500., 400.));
        close(far, (-1500., -1200.));
        // Smaller than the view, it sits in the middle: nothing scrolls.
        let small = zoomed_offset(picture, 0.25, view, (-250., -200.), (250., 200.));
        close(small, (0., 0.));
        // From Fit, whole at half its size: a fifth across, a quarter down.
        let fit = Lay {
            zoom: None,
            ..picture
        };
        close(
            zoomed_offset(fit, 0.625, view, (0., 0.), (100., 100.)),
            (-25., -25.),
        );
        // A page at a zoom starts at the view's corner.
        let page = Lay {
            own: (600., 800.),
            zoom: Some(0.5),
            fit_width: false,
            shown_as: ShownAs::Page,
        };
        let page_view = (400., 600.);
        let zoomed = zoomed_offset(page, 1., page_view, (0., 0.), (150., 200.));
        close(zoomed, (-150., -200.));
        // As wide as the view, scrolled down from its top.
        let width = Lay {
            zoom: None,
            fit_width: true,
            ..page
        };
        let from_width = zoomed_offset(width, 1., (300., 600.), (0., 0.), (150., 100.));
        close(from_width, (-150., -100.));
        // Only as far as it scrolls: its edge stops it.
        let edge = zoomed_offset(page, 1., (500., 600.), (0., 0.), (150., 200.));
        close(edge, (-100., -200.));
    }

    #[test]
    fn fit_enlarges_a_small_film_and_never_a_small_picture() {
        let view = (1200., 800.);
        let picture = Lay {
            own: (640., 480.),
            zoom: None,
            fit_width: false,
            shown_as: ShownAs::Picture,
        };
        // Looked at, a picture keeps its pixels: at its own size, in the
        // middle.
        assert_eq!(picture.scale(view), 1.);
        assert_eq!(picture.placed(view, (0., 0.)), [(280., 640.), (160., 480.)]);
        // Watched, a film fills its view: as tall as it, in the middle
        // across.
        let film = Lay {
            shown_as: ShownAs::Film,
            ..picture
        };
        let scale = 800. / 480.;
        assert!((film.scale(view) - scale).abs() < 1e-6);
        let [(left, across), (top, down)] = film.placed(view, (0., 0.));
        assert!((across - 640. * scale).abs() < 1e-3 && (down - 800.).abs() < 1e-3);
        assert!((left - (1200. - across) / 2.).abs() < 1e-3 && top.abs() < 1e-3);
        // Larger than its view, both are shrunk alike.
        let large = Lay {
            own: (3840., 2160.),
            ..film
        };
        let large_picture = Lay {
            shown_as: ShownAs::Picture,
            ..large
        };
        assert_eq!(large.scale(view), large_picture.scale(view));
        assert!((large.scale(view) - 1200. / 3840.).abs() < 1e-6);
        // At a zoom, 100% shows a film at its own size, in the middle as a
        // picture is.
        let actual = Lay {
            zoom: Some(1.),
            ..film
        };
        assert_eq!(
            actual.placed(view, (0., 0.)),
            picture.placed(view, (0., 0.))
        );
    }

    #[test]
    fn an_arrow_goes_a_tenth_of_the_view_and_stops_at_the_ends() {
        // Offsets run from 0 (the top, the left) down to -most.
        assert_eq!(arrowed(0., 1000., 600., 1), Some(-60.));
        assert_eq!(arrowed(-60., 1000., 600., -1), Some(0.));
        assert_eq!(arrowed(-980., 1000., 600., 1), Some(-1000.), "the end");
        assert_eq!(arrowed(-20., 1000., 600., -1), Some(0.), "the start");
        assert_eq!(arrowed(0., 1000., 600., -1), Some(0.), "held there");
        // What fits its box does not scroll: Left and Right then step.
        assert_eq!(arrowed(0., 0., 600., 1), None);
        // A view not laid out yet still moves.
        assert_eq!(arrowed(0., 1000., 0., 1), Some(-1.));
    }

    #[test]
    fn a_type_shown_as_its_source_is_kept_by_its_one_name() {
        let mut types = SourceTypes::default();
        let markdown = SourceTypes::key("text/markdown");
        assert_eq!(markdown, "text/markdown");
        // Another name of the type, in another case, is the same choice.
        assert_eq!(SourceTypes::key("Text/X-Markdown"), markdown);
        types.set(&markdown, true);
        assert!(types.shown(&SourceTypes::key("text/x-markdown")));
        assert!(!types.shown(&SourceTypes::key("text/csv")));
        // Kept as a list of names in the window's shape, and read back.
        let session = crate::session::Session {
            source_types: types.clone(),
            ..crate::session::Session::default()
        };
        let value = toml::Value::try_from(&session).unwrap();
        assert_eq!(
            value.get("source_types"),
            Some(&toml::Value::Array(vec!["text/markdown".into()]))
        );
        assert_eq!(
            value.try_into::<crate::session::Session>().unwrap(),
            session
        );
        // Turned off, it is forgotten.
        types.set(&markdown, false);
        assert_eq!(types, SourceTypes::default());
    }

    #[test]
    fn a_picture_offers_its_source_where_it_is_written_as_text() {
        let dir = tempfile::tempdir().unwrap();
        let drawing = dir.path().join("Synthetic drawing's copy.svg");
        std::fs::write(
            &drawing,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>"#,
        )
        .unwrap();
        assert!(picture_written("image/svg+xml", &asked(&drawing)));
        // A type that is not text is never read for it.
        assert!(!picture_written("image/png", &asked(&drawing)));
        // Bytes that are not text, whatever the name says.
        let packed = dir.path().join("Synthetic packed.svg");
        std::fs::write(&packed, b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03").unwrap();
        assert!(!picture_written("image/svg+xml", &asked(&packed)));
    }

    fn id(ino: u64) -> skwir_core::EntryId {
        skwir_core::EntryId {
            file: skwir_core::FileId::new(1, ino),
            at: ino * 7,
        }
    }

    /// The key of the file shown moves with it, renamed or moved: never to
    /// another file, another pane, other providers, nor a link pointed
    /// elsewhere (ADR-162).
    #[test]
    fn a_key_moves_only_with_its_file() {
        use super::PreviewKey;
        use skwir_core::FileId;
        use skwir_core::op::EntryRef;
        let at = |name: &str| std::path::Path::new("/files").join(name);
        let content = |file: FileId, name: &str| {
            Some(EntryRef {
                id: file,
                path: at(name),
                only_name: true,
            })
        };
        let key = |pane: u32, file: FileId, entry: u64, name: &str| PreviewKey {
            pane: PaneId(pane),
            id: skwir_core::EntryId { file, at: entry },
            path: at(name),
            content: content(file, name),
            providers: 3,
        };
        let file = FileId::new(1, 40);
        let shown = key(1, file, 1, "l'été.pdf");
        assert!(shown.moved_to(&key(1, file, 2, "Summer [v2].pdf")));
        assert!(!shown.moved_to(&shown), "where it was");
        assert!(!shown.moved_to(&key(1, FileId::new(1, 41), 2, "Summer.pdf")));
        assert!(
            !shown.moved_to(&key(2, file, 1, "l'été.pdf")),
            "another pane"
        );
        let other = PreviewKey {
            providers: 4,
            ..key(1, file, 2, "Summer.pdf")
        };
        assert!(!shown.moved_to(&other), "other providers");
        // A link renamed reads the same file; pointed elsewhere, another.
        let link = FileId::new(1, 50);
        let through = PreviewKey {
            content: shown.content.clone(),
            ..key(1, link, 3, "link.pdf")
        };
        let renamed = PreviewKey {
            content: shown.content.clone(),
            ..key(1, link, 4, "renamed link.pdf")
        };
        assert!(through.moved_to(&renamed));
        let elsewhere = PreviewKey {
            content: content(FileId::new(1, 41), "other.pdf"),
            ..renamed
        };
        assert!(!through.moved_to(&elsewhere));
    }

    /// A rename keeps a preview only where the new name decides what the
    /// old one did: the type by name, and what text is colored as (its
    /// extension, else its whole name); a folder is colored as nothing.
    #[test]
    fn a_name_decides_the_type_and_the_colors() {
        use super::Named;
        use skwir_core::{Entry, EntryKind};
        let named = |name: &str, kind: EntryKind| Named::of(&Entry::new(id(1), name, kind));
        let file = |name: &str| named(name, EntryKind::File);
        assert_eq!(file("l'été.pdf"), file("Summer [v2].pdf"));
        assert_eq!(file("notes.txt"), file("  todo .txt"));
        assert_ne!(file("notes.txt"), file("notes.md"), "another type");
        assert_ne!(file("main.c"), file("main.h"));
        assert_ne!(file("Makefile"), file("Makefile.old"));
        assert_ne!(file("README"), file("NOTES"), "colored by its whole name");
        let folder = |name: &str| named(name, EntryKind::Directory);
        assert_eq!(folder("Photos 2024"), folder("Pictures, l'été"));
    }

    /// The entry shown renamed is no step: the walk goes on from it.
    #[test]
    fn a_walk_goes_on_from_an_entry_renamed() {
        let pane = PaneId(1);
        let mut walk = super::Walk::default();
        let sorted = [id(1), id(2), id(3)];
        walk.moved(Some((pane, id(1))), &sorted);
        walk.moved(Some((pane, id(2))), &sorted);
        walk.renamed(id(2), id(9));
        assert_eq!(walk.next(pane, &[id(1), id(9), id(3)]), Some(id(3)));
        walk.renamed(id(5), id(6));
        assert_eq!(
            walk.next(pane, &[id(1), id(9), id(3)]),
            Some(id(3)),
            "another entry renamed"
        );
    }

    #[test]
    fn a_count_is_kept_by_what_it_counts_not_by_the_selection_s_revision() {
        let pane = PaneId(1);
        // The same entries selected again: another revision, the same set.
        let mut selection = Selection::default();
        selection.set([id(1), id(2)]);
        let first = selection.revision();
        let stamp = selection_stamp(selection.iter());
        selection.set([id(2), id(1)]);
        assert_ne!(selection.revision(), first, "selecting again moves it");
        assert_eq!(selection_stamp(selection.iter()), stamp, "in any order");
        assert_ne!(selection_stamp([id(1)].into_iter()), stamp);
        let several = Counted::Selection { len: 2, stamp };
        assert!(
            still_counts((pane, several, first), (pane, selection.revision()), || {
                Some(Counted::Selection { len: 2, stamp })
            }),
            "a selection made again of the same entries keeps its count"
        );
        assert!(still_counts(
            (pane, several, first),
            (pane, first),
            || panic!("an unmoved revision is not walked")
        ),);
        assert!(!still_counts(
            (pane, several, first),
            (pane, first + 1),
            || Some(Counted::Selection {
                len: 2,
                stamp: stamp ^ 1
            })
        ));
        // One entry shown (a folder clicked again, the folder shown with a
        // click on the background): kept while it is the one shown.
        let shown = Counted::Shown(id(5));
        assert!(still_counts((pane, shown, 0), (pane, 9), || Some(shown)));
        assert!(!still_counts((pane, shown, 0), (pane, 0), || Some(
            Counted::Shown(id(6))
        )));
        assert!(!still_counts((pane, shown, 0), (pane, 0), || None));
        assert!(
            !still_counts((pane, shown, 0), (PaneId(2), 0), || Some(shown)),
            "another pane"
        );
    }

    #[test]
    fn a_count_asked_waits_only_for_the_folder_shown() {
        let folder = skwir_core::Location::from_path("/data/it's a café");
        let search = skwir_core::Location::new("search", "kind:image");
        assert!(count_waits(None, Some(&folder)), "the folder on its way");
        assert!(
            !count_waits(None, Some(&search)),
            "a search shows no folder: selecting there later is not asking"
        );
        assert!(!count_waits(Some(id(3)), Some(&folder)), "its entry gone");
        assert!(!count_waits(None, None));
    }

    /// Nothing selected while a folder fills is not known yet (what Back
    /// puts back may come); where no folder is, nothing is known at once,
    /// whatever streams in (ADR-163, 2: only nothing lets go at once).
    #[test]
    fn nothing_selected_is_unsure_only_while_a_folder_fills() {
        use super::unsure_unselected;
        let folder = skwir_core::Location::from_path("/data/it's a café");
        assert!(unsure_unselected(false, Some(&folder)), "the folder fills");
        assert!(!unsure_unselected(true, Some(&folder)), "the folder listed");
        for nowhere in ["search", "trash", "network"] {
            let location = skwir_core::Location::new(nowhere, "/");
            assert!(
                !unsure_unselected(false, Some(&location)),
                "{nowhere} streams"
            );
        }
        assert!(!unsure_unselected(false, None), "nothing shown");
    }

    #[test]
    fn a_picture_is_drawn_sharper_in_steps_up_to_what_it_can_have() {
        use skwir_platform::inspection::limits::PICTURE_HELD;
        // Its pixels suffice, or nearly.
        assert_eq!(sharper(1500., 1600, 0, u32::MAX, SLACK), None);
        assert_eq!(sharper(1650., 1600, 0, u32::MAX, SLACK), None);
        // Short: the next step up, once.
        assert_eq!(
            sharper(2100., 1600, 0, u32::MAX, SLACK),
            Some(5 * SHARPEN_STEP)
        );
        assert_eq!(
            sharper(2100., 1600, 5 * SHARPEN_STEP, u32::MAX, SLACK),
            None
        );
        // Never past what the picture has, nor what may be held of it.
        assert_eq!(sharper(2100., 1600, 0, 1800, SLACK), Some(1800));
        assert_eq!(sharper(2100., 1800, 0, 1800, SLACK), None);
        assert_eq!(sharper(f32::NAN, 1600, 0, u32::MAX, SLACK), None);
        // While stepping, a picture a tenth short is left as it is.
        assert_eq!(sharper(1750., 1600, 0, u32::MAX, PATIENT), None);
        assert_eq!(
            sharper(1800., 1600, 0, u32::MAX, PATIENT),
            Some(4 * SHARPEN_STEP)
        );
        // A tall picture (2000 × 11 500) is held as many pixels as a square
        // one: past the side that bounded it (4096, 712 across), up to 85 %
        // of its own.
        let tall = skwir_platform::picture::side_within(2000, 11_500, PICTURE_HELD);
        assert_eq!(tall, 9821);
        assert_eq!(sharper(20_000., 4096, 0, tall, SLACK), Some(tall));
        assert_eq!(sharper(20_000., tall, 0, tall, SLACK), None);
    }

    /// Zoomed past what is held of it whole, a picture has what shows of it
    /// decoded at the side it covers, with a margin round it of half as
    /// much each way where the bound leaves room; asked once while what was
    /// asked holds it.
    #[test]
    fn a_picture_past_what_is_held_whole_has_what_shows_decoded() {
        use super::region_past_held as past;
        use skwir_platform::inspection::limits::PICTURE_HELD;
        // 45 megapixels, held whole at 5015 on its longer side.
        let own = (8192, 5464);
        let most = skwir_platform::picture::side_within(own.0, own.1, PICTURE_HELD);
        assert_eq!(most, 5015);
        // At 100 % on a screen of one pixel a pixel, scrolled 1000 across
        // and 500 down, in a view 1000 × 800.
        let picture = [-1000., -500., 8192., 5464.];
        let view = [0., 0., 1000., 800.];
        let asked = past(8192., most, most, own, picture, view, None);
        assert_eq!(asked, Some(([500, 100, 2000, 1600], 8192)));
        // What was asked holds it: not asked again; a step on, it is.
        assert_eq!(past(8192., most, most, own, picture, view, asked), None);
        let further = [-2600., -500., 8192., 5464.];
        assert!(past(8192., most, most, own, further, view, asked).is_some());
        // Held whole well enough, or not yet as much as may be: none.
        assert_eq!(past(5100., most, most, own, picture, view, None), None);
        assert_eq!(past(8192., 4000, most, own, picture, view, None), None);
        // A picture held whole at its own size has nothing past it.
        assert_eq!(
            past(8192., 4000, 4000, (4000, 3000), picture, view, None),
            None
        );
        // A view larger than may be held: no margin, a smaller side.
        let wall = [0., 0., 8192., 5464.];
        let (region, side) = past(8192., most, most, own, wall, wall, None).unwrap();
        assert_eq!(region, [0, 0, 8192, 5464]);
        assert_eq!(side, most);
        // Asked so, it holds that view at that side: not asked again.
        let held = Some((region, side));
        assert_eq!(past(8192., most, most, own, wall, wall, held), None);
        // Nothing in view: nothing asked.
        let away = [5000., 5000., 8192., 5464.];
        assert_eq!(past(8192., most, most, own, away, view, None), None);
    }

    /// A picture that lets what is behind it through is drawn round what
    /// shows past what is held of it, never under it: the parts round the
    /// region cover the whole once, the region not at all.
    #[test]
    fn a_see_through_picture_is_drawn_round_its_region() {
        use gpui::{Bounds, point, px, size};
        let whole = Bounds::new(point(px(10.), px(20.)), size(px(100.), px(50.)));
        let region = super::region_bounds(whole, [25, 10, 50, 20], (200., 100.));
        assert_eq!(
            region,
            Bounds::new(point(px(22.5), px(25.)), size(px(25.), px(10.)))
        );
        let parts = super::around(whole, region);
        assert_eq!(parts.len(), 4);
        let area = |b: &Bounds<gpui::Pixels>| f32::from(b.size.width) * f32::from(b.size.height);
        let covered: f32 = parts.iter().map(area).sum();
        assert!((covered + area(&region) - area(&whole)).abs() < 1e-3);
        for part in &parts {
            let overlap = part.intersect(&region);
            assert!(overlap.size.width <= px(0.) || overlap.size.height <= px(0.));
        }
        // At an edge, the parts that would be empty are left out.
        let corner = super::region_bounds(whole, [0, 0, 200, 50], (200., 100.));
        assert_eq!(super::around(whole, corner).len(), 1);
        // No region: the whole.
        let none = Bounds::new(point(px(0.), px(0.)), size(px(0.), px(0.)));
        assert_eq!(super::around(whole, none), vec![whole]);
    }

    /// Fitted in its room, a picture covers as much of it as its shape
    /// lets it, and never more than its own pixels at 100 %: on a screen of
    /// two device pixels a pixel, twice its own.
    #[test]
    fn a_picture_is_asked_at_the_side_its_room_gives_it() {
        let room = super::Room {
            width: 1000.,
            height: 800.,
            scale: 2.,
        };
        assert_eq!(room.side((6000, 4000)), 1000, "as wide as the room");
        assert_eq!(room.side((2000, 11_500)), 800, "as tall as the room");
        assert_eq!(room.side((300, 200)), 600, "its own, at two a pixel");
        assert_eq!(room.side((0, 0)), 2);
        let (fit, side) = (super::Cover::Fit(room), super::Cover::Side(4096));
        assert_eq!(fit.side((6000, 4000)), 1000);
        assert_eq!(side.side((6000, 4000)), 4096);
        // What was read ahead for a room holds a smaller one's step.
        let smaller = super::Room {
            width: 900.,
            ..room
        };
        assert!(room.holds(&smaller) && !smaller.holds(&room));
    }

    /// The worker's own step for text no provider presents: the type it
    /// settled says what the text is colored as.
    #[test]
    fn text_no_provider_presents_is_colored_by_its_settled_type() {
        use super::{PreviewContent, compute};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("l'été.ofx");
        std::fs::write(&path, "<?xml version=\"1.0\"?>\n<OFX/>\n").unwrap();
        let language = |mime: Option<&str>| match compute(
            &asked(&path),
            &path,
            false,
            mime,
            &crate::code_preview::CodeTheme::own(false),
            &|| Some(super::Cover::Side(1024)),
            None,
            skwir_platform::inspection::limits::Bounds::QUICK,
            &skwir_core::CancelToken::new(),
        ) {
            PreviewContent::Inspection(display) => {
                display.data.text.as_ref().unwrap().language.clone()
            }
            _ => panic!("a text file is the code view"),
        };
        assert_eq!(language(Some("application/xml")).as_deref(), Some("xml"));
        assert_eq!(language(Some("text/plain")).as_deref(), Some("ofx"));
    }

    #[test]
    fn a_drawing_is_shown_at_its_own_size_and_drawn_at_the_side_asked() {
        use super::{PreviewContent, compute};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a drawing’s name.svg");
        std::fs::write(
            &path,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20"/></svg>"#,
        )
        .unwrap();
        let cancel = skwir_core::CancelToken::new();
        for (side, drawn) in [(0, 40), (1024, 1024)] {
            let content = compute(
                &asked(&path),
                &path,
                false,
                Some("image/svg+xml"),
                &crate::code_preview::CodeTheme::own(false),
                &|| (side > 0).then_some(super::Cover::Side(side)),
                None,
                skwir_platform::inspection::limits::Bounds::QUICK,
                &cancel,
            );
            let PreviewContent::Image {
                image,
                width,
                height,
                pixels,
                ..
            } = content
            else {
                panic!("a drawing is a picture");
            };
            assert_eq!((width, height, pixels), (40, 20, super::Pixels::Any));
            assert_eq!(image.size(0).width.0, drawn);
        }
    }

    #[test]
    fn a_text_in_a_legacy_code_page_or_utf16_is_read_in_a_folder_and_in_an_archive() {
        use super::{PreviewContent, compute, extract_member};
        use skwir_core::CancelToken;
        use skwir_core::preview::{Member, PreviewProvider, PreviewRequest, Previews};
        use std::path::Path;
        fn bytes(which: &str) -> Vec<u8> {
            match which {
                "latin" => b"Questa mappa \xe8 pensata\r\nper l'uso\r\n".to_vec(),
                "utf16" => [0xFF, 0xFE]
                    .into_iter()
                    .chain("l\u{e9}gende\n".encode_utf16().flat_map(u16::to_le_bytes))
                    .collect(),
                _ => b"\xe8\x01\x02\x03\x04\x05\x06".to_vec(),
            }
        }
        // A container whose members are those bytes.
        struct Pack;
        impl PreviewProvider for Pack {
            fn id(&self) -> &'static str {
                "pack"
            }
            fn accepts(&self, _: &PreviewRequest) -> bool {
                true
            }
            fn extract(
                &self,
                _: &PreviewRequest,
                _: &skwir_core::inspection::InspectRequest,
                target: &str,
                into: &Path,
                _: &CancelToken,
            ) -> anyhow::Result<Option<Member>> {
                let path = into.join("member");
                std::fs::write(&path, bytes(target))?;
                Ok(Some(Member {
                    name: format!("l’{target} è.txt"),
                    path,
                    own_file: false,
                }))
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let previews = Previews::default();
        previews.register("pack", std::sync::Arc::new(Pack));
        let pack = dir.path().join("pack.zip");
        std::fs::write(&pack, b"").unwrap();
        let request = PreviewRequest {
            entry: skwir_core::op::EntryRef::from_path(&pack).unwrap(),
            mime: Some("application/zip".into()),
            page: 1,
            seconds: None,
            max_side: 1024,
            text_size: None,
            fit: None,
            held: super::HeldSlot::default(),
        };
        let notice = |path: &Path, mime: Option<&str>| match compute(
            &asked(path),
            path,
            false,
            mime,
            &crate::code_preview::CodeTheme::own(false),
            &|| Some(super::Cover::Side(1024)),
            None,
            skwir_platform::inspection::limits::Bounds::QUICK,
            &cancel,
        ) {
            PreviewContent::Inspection(display) => Some(
                display
                    .data
                    .notice()
                    .map_or_else(String::new, |n| n.english()),
            ),
            PreviewContent::Generic => None,
            _ => panic!("text or nothing"),
        };
        for (which, read_as) in [
            ("latin", Some("Read as Windows-1252")),
            ("utf16", Some("Read as UTF-16LE")),
            ("binary", None),
        ] {
            let alone = dir.path().join(format!("{which}.txt"));
            std::fs::write(&alone, bytes(which)).unwrap();
            assert_eq!(
                notice(&alone, Some("text/plain")).as_deref(),
                read_as,
                "{which} in a folder"
            );
            let members = super::Scratch::from(dir.path().join("members"));
            let member = extract_member(
                &previews,
                &request,
                &skwir_core::inspection::InspectRequest::default(),
                which,
                &members,
                &cancel,
            )
            .unwrap()
            .unwrap();
            assert_eq!(member.mime.as_deref(), Some("text/plain"));
            assert_eq!(
                notice(&member.path, member.mime.as_deref()).as_deref(),
                read_as,
                "{which} in an archive"
            );
        }
    }

    #[test]
    fn metadata_learnt_late_is_not_a_changed_file() {
        let at = |modified: Option<u64>, size: Option<u64>, dark: bool| Version {
            modified: modified.map(|s| std::time::UNIX_EPOCH + std::time::Duration::from_secs(s)),
            size,
            code: crate::code_preview::CodeTheme::own(dark),
            diagrams: skwir_core::inspection::DiagramLook::default(),
            grammars: 0,
        };
        assert!(!at(None, None, false).rewritten(&at(Some(5), Some(9), false)));
        assert!(at(Some(5), Some(9), false).rewritten(&at(Some(6), Some(9), false)));
        assert!(at(Some(5), Some(9), false).rewritten(&at(Some(5), Some(10), false)));
        assert!(!at(Some(5), Some(9), false).rewritten(&at(Some(5), Some(9), true)));
        // Grammars found since it was colored: shown again, the same file.
        let found = Version {
            grammars: 1,
            ..at(Some(5), Some(9), false)
        };
        assert_ne!(found, at(Some(5), Some(9), false));
        assert!(!at(Some(5), Some(9), false).rewritten(&found));
    }

    #[test]
    fn the_panel_may_take_what_the_panes_do_not_need() {
        // One pane and a 200 px sidebar keep 440 px of a wide window.
        assert!((max_width(2560., 1, 200.) - 2120.).abs() < 1e-3);
        // Two panes keep twice a pane; without the sidebar, only the panes.
        assert!((max_width(1600., 2, 200.) - 920.).abs() < 1e-3);
        assert!((max_width(1600., 2, 0.) - 1120.).abs() < 1e-3);
        // A sidebar dragged wider takes its width from the panel.
        assert!((max_width(1600., 2, 360.) - 760.).abs() < 1e-3);
        // A small window still leaves the panel its minimum.
        assert!((max_width(500., 2, 0.) - 200.).abs() < 1e-3);
    }

    /// A picture past the pixels a preview decodes unasked is refused for
    /// Full preview to show, never decoded: its headers say its size.
    #[test]
    fn a_picture_too_large_to_decode_unasked_is_offered_whole() {
        use skwir_platform::inspection::limits::Bounds;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a panorama’s name.bmp");
        // A bitmap's headers saying 8193 × 8193 pixels, and no pixels.
        let mut bmp = b"BM".to_vec();
        for word in [54u32, 0, 54, 40, 8193, 8193] {
            bmp.extend_from_slice(&word.to_le_bytes());
        }
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&24u16.to_le_bytes());
        bmp.extend_from_slice(&[0; 24]);
        std::fs::write(&path, &bmp).unwrap();
        let error = super::decode_image(
            &held(&path),
            None,
            None,
            Bounds::QUICK,
            super::Turn::Shown,
            None,
            &skwir_core::CancelToken::new(),
        )
        .err()
        .unwrap();
        assert!(skwir_core::inspection::TooLarge::is(&error), "{error}");
        assert!(matches!(
            super::failure_content(error),
            super::PreviewContent::TooLarge(why) if why.english().contains("8,193\u{a0}×\u{a0}8,193")
        ));
    }

    /// A photo twice the panel's side and more is decoded reduced, and
    /// shown as the whole decode shrunk would be: the side its room gives
    /// it (`IMAGE_MAX_SIDE` where none was laid out), its own size what
    /// 100% is.
    #[test]
    fn a_large_photo_is_shown_at_the_panel_side_with_its_own_size() {
        use skwir_platform::inspection::limits::Bounds;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a panorama’s strip.jpg");
        let strip = image::RgbImage::from_fn(4200, 60, |x, _| {
            image::Rgb([u8::try_from(x % 251).unwrap(), 90, 160])
        });
        strip.save(&path).unwrap();
        let content = super::decode_image(
            &held(&path),
            None,
            None,
            Bounds::QUICK,
            super::Turn::Ahead,
            None,
            &skwir_core::CancelToken::new(),
        )
        .unwrap();
        let super::PreviewContent::Image {
            image,
            width,
            height,
            ..
        } = content
        else {
            panic!("not a picture");
        };
        assert_eq!((width, height), (4200, 60));
        let size = image.size(0);
        assert_eq!((size.width.0, size.height.0), (2048, 29));
        // Fitted in a room it covers, at the room's side.
        let room = super::Room {
            width: 1000.,
            height: 800.,
            scale: 1.,
        };
        let content = super::decode_image(
            &held(&path),
            None,
            Some(super::Cover::Fit(room)),
            Bounds::QUICK,
            super::Turn::Ahead,
            None,
            &skwir_core::CancelToken::new(),
        )
        .unwrap();
        let super::PreviewContent::Image { image, width, .. } = content else {
            panic!("not a picture");
        };
        assert_eq!(width, 4200, "its own size is still what 100% is");
        let size = image.size(0);
        assert_eq!((size.width.0, size.height.0), (1000, 14));
    }

    /// Wait until `ready` holds, a few seconds at most: `what` fails the
    /// test then.
    fn within_seconds(ready: impl Fn() -> bool, what: &str) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !ready() {
            assert!(std::time::Instant::now() < deadline, "{what}");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// A request waiting for a decode's turn gives it up as soon as it is
    /// cancelled, while the decode before it still runs: it never holds its
    /// worker until the turn is free. The turn let go, the next takes it.
    #[test]
    fn a_turn_waited_for_is_given_up_once_cancelled() {
        use skwir_core::cancel::CancelToken;
        let running = CancelToken::new();
        let taken = super::Turn::Zoomed.take(&running).expect("a free turn");
        // A waiter is in the turn's list once it waits: told so, not slept
        // for.
        let waiters = || super::Turn::Zoomed.turns().lock().waiting.len();
        let waiting = |cancel: CancelToken| {
            let before = waiters();
            let thread = std::thread::spawn(move || super::Turn::Zoomed.take(&cancel).is_some());
            within_seconds(|| waiters() > before, "a waiter waits");
            thread
        };
        let given_up = CancelToken::new();
        let first = waiting(given_up.clone());
        given_up.cancel();
        assert!(!first.join().unwrap(), "cancelled while the turn is taken");
        let next = waiting(CancelToken::new());
        assert!(!next.is_finished(), "waits while the turn is taken");
        drop(taken);
        assert!(next.join().unwrap(), "takes the turn let go");
        let cancelled = CancelToken::new();
        cancelled.cancel();
        assert!(super::Turn::Zoomed.take(&cancelled).is_none());
    }

    /// What the next step reaches is read ahead: the way the last step went
    /// through the pane's order, the next entry before any step; another
    /// pane, or nothing shown, starts again (ADR-146, 7).
    #[test]
    fn a_walk_reads_ahead_the_way_it_goes() {
        use skwir_core::EntryId;
        // Identities only: nothing here is listed from a disk.
        let sorted: Vec<EntryId> = (0..10).map(EntryId::place).collect();
        let (pane, other) = (PaneId(1), PaneId(2));
        let mut walk = super::Walk::default();
        let to = |walk: &mut super::Walk, pane, index: usize| {
            walk.moved(Some((pane, sorted[index])), &sorted);
            walk.next(pane, &sorted)
        };
        assert_eq!(to(&mut walk, pane, 2), Some(sorted[3]), "shown: the next");
        assert_eq!(to(&mut walk, pane, 3), Some(sorted[4]), "a step on");
        assert_eq!(to(&mut walk, pane, 4), Some(sorted[5]));
        assert_eq!(to(&mut walk, pane, 3), Some(sorted[2]), "a step back");
        assert_eq!(to(&mut walk, pane, 0), None, "nothing before the first");
        // A grid's row down.
        assert_eq!(to(&mut walk, pane, 3), Some(sorted[6]));
        assert_eq!(to(&mut walk, pane, 6), Some(sorted[9]));
        assert_eq!(to(&mut walk, pane, 9), None, "nothing after the last");
        // Another pane, or nothing shown, starts again: the next.
        to(&mut walk, pane, 2);
        assert_eq!(to(&mut walk, other, 6), Some(sorted[7]));
        assert_eq!(to(&mut walk, other, 4), Some(sorted[2]));
        walk.moved(None, &sorted);
        assert_eq!(walk.next(other, &sorted), None, "nothing shown");
        assert_eq!(to(&mut walk, other, 7), Some(sorted[8]));
        // Sorted again with the last one moved: its place says nothing, the
        // walk starts again from where it is.
        to(&mut walk, pane, 1);
        to(&mut walk, pane, 4);
        let mut resorted = sorted.clone();
        resorted.swap(4, 8);
        walk.moved(Some((pane, resorted[3])), &resorted);
        assert_eq!(walk.next(pane, &resorted), Some(resorted[4]));
        walk.moved(Some((pane, resorted[5])), &resorted);
        assert_eq!(walk.next(pane, &resorted), Some(resorted[7]));
    }

    /// What the dialog refuses of the names: a path, a pattern of stars
    /// alone, a name listed twice whatever its letter case.
    #[test]
    fn a_name_listed_is_a_file_s_once() {
        use super::check_stand_ins;
        let check = |names: &[&str]| {
            let records: Vec<toml::Value> = names
                .iter()
                .map(|name| {
                    toml::Value::Table(toml::Table::from_iter([(
                        "name".to_owned(),
                        toml::Value::String((*name).to_owned()),
                    )]))
                })
                .collect();
            check_stand_ins(&toml::Value::Array(records)).map_err(|error| error.to_string())
        };
        check(&["README.md", "index.html", "cover.*", "It's *.md"]).unwrap();
        assert!(check(&["docs/README.md"]).unwrap_err().contains("path"));
        assert!(check(&["**"]).unwrap_err().contains("every file"));
        assert!(
            check(&["README.md", "readme.MD"])
                .unwrap_err()
                .contains("twice")
        );
    }

    /// The folder is read once for its count and its files: for each name
    /// it holds, the lowest of the files it finds, a file or a link to one,
    /// never a folder named so; a file found by the first name it takes.
    #[test]
    fn a_folder_is_read_once_for_its_count_and_its_file() {
        use super::{StandIns, read_folder};
        let cancel = skwir_core::CancelToken::new();
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        std::fs::create_dir(at("README.md")).unwrap();
        std::fs::write(at("cover.png"), b"png").unwrap();
        std::fs::write(at("cover.jpg"), b"jpg").unwrap();
        std::fs::write(at("notes.txt"), b"notes").unwrap();
        let names = StandIns::of_names(skwir_core::stand_ins::DEFAULT).unwrap();
        let folder = read_folder(dir.path(), Some(&names), &cancel).unwrap();
        assert_eq!((folder.holds.items, folder.holds.folders), (4, 1));
        assert_eq!(
            folder.stand_ins,
            [
                ("cover.jpg".to_owned(), at("cover.jpg")),
                ("cover.png".to_owned(), at("cover.png"))
            ],
            "a folder named README is no README; a name's files lowest first"
        );
        std::fs::write(at("readme"), b"what this is").unwrap();
        let folder = read_folder(dir.path(), Some(&names), &cancel).unwrap();
        let found: Vec<&str> = folder.stand_ins.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            found,
            ["readme", "cover.jpg", "cover.png"],
            "README before covers"
        );
        // A file the first name took is not the next's.
        let names = StandIns::of_names(["cover.*", "*.jpg", "*.txt"]).unwrap();
        let folder = read_folder(dir.path(), Some(&names), &cancel).unwrap();
        let found: Vec<&str> = folder.stand_ins.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(found, ["cover.jpg", "cover.png", "notes.txt"]);
        let counted = read_folder(dir.path(), None, &cancel).unwrap();
        assert_eq!(counted.holds.items, 5);
        // A name that finds many keeps its lowest few, whatever their order
        // on the disk: a photo folder is not kept whole.
        let many = tempfile::tempdir().unwrap();
        for n in (0..20).rev() {
            std::fs::write(many.path().join(format!("{n:02}.jpg")), b"jpg").unwrap();
        }
        let names = StandIns::of_names(["*.jpg"]).unwrap();
        let folder = read_folder(many.path(), Some(&names), &cancel).unwrap();
        let found: Vec<&str> = folder.stand_ins.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(found, ["00.jpg", "01.jpg", "02.jpg", "03.jpg"]);
        assert_eq!(found.len(), super::FILES_A_NAME);
        assert!(
            counted.stand_ins.is_empty(),
            "counted only when none is wanted"
        );
        #[cfg(unix)]
        {
            let names = StandIns::of_names(skwir_core::stand_ins::DEFAULT).unwrap();
            let other = tempfile::tempdir().unwrap();
            std::fs::write(other.path().join("target.md"), b"# Linked").unwrap();
            std::os::unix::fs::symlink(
                other.path().join("target.md"),
                other.path().join("README.md"),
            )
            .unwrap();
            std::os::unix::fs::symlink(
                other.path().join("missing"),
                other.path().join("README.org"),
            )
            .unwrap();
            let folder = read_folder(other.path(), Some(&names), &cancel).unwrap();
            let found: Vec<&str> = folder.stand_ins.iter().map(|(n, _)| n.as_str()).collect();
            assert_eq!(found, ["README.md"], "a link to a file stands");
            std::fs::remove_file(other.path().join("README.md")).unwrap();
            let folder = read_folder(other.path(), Some(&names), &cancel).unwrap();
            assert!(
                folder.stand_ins.is_empty(),
                "a link that leads nowhere does not"
            );
        }
    }

    /// The file standing for a folder is followed while shown: written in
    /// place, which leaves the folder's own version as it was, it is told
    /// by its path; another file of the folder written is not.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_file_standing_for_a_folder_is_followed() {
        use super::{Holds, follow_stand_in, stand_in_member};
        let dir = tempfile::tempdir().unwrap();
        let readme = dir.path().join("README.md");
        std::fs::write(&readme, b"# Before").unwrap();
        let member = stand_in_member("README.md".into(), readme.clone(), Holds::default()).unwrap();
        let (tx, rx) = flume::unbounded();
        let woken = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = std::sync::Arc::clone(&woken);
        follow_stand_in(
            &member,
            tx,
            std::sync::Arc::new(move || {
                count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }),
        );
        assert!(
            member.followed.lock().unwrap().is_some(),
            "the folder is watched"
        );
        std::fs::write(dir.path().join("notes.txt"), b"other").unwrap();
        std::fs::write(&readme, b"# After").unwrap();
        let told = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the file written in place is told");
        assert_eq!(told, readme);
        // The window is woken once what it is told is sent, just after.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while woken.load(std::sync::atomic::Ordering::SeqCst) == 0
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(
            woken.load(std::sync::atomic::Ordering::SeqCst) > 0,
            "and the window woken"
        );
    }

    /// Of the files found, the first a preview shows as what it is stands
    /// for the folder, by a provider or drawn by the panel itself: one only
    /// View as hex shows is passed over, and a folder none of whose files
    /// is shown is counted.
    #[test]
    fn a_file_without_a_preview_gives_way_to_the_next_found() {
        use super::{StandIns, first_shown, read_folder};
        use skwir_core::preview::{PreviewProvider, PreviewRequest, Previews};
        // Takes its files by their names' ending, as no type names them.
        struct Things;
        impl PreviewProvider for Things {
            fn id(&self) -> &'static str {
                "things"
            }
            fn accepts(&self, request: &PreviewRequest) -> bool {
                request
                    .entry
                    .path
                    .extension()
                    .is_some_and(|ext| ext == "thing")
            }
        }
        struct Bytes;
        impl PreviewProvider for Bytes {
            fn id(&self) -> &'static str {
                "bytes"
            }
            fn priority(&self) -> i32 {
                -100
            }
            fn shows_bytes(&self) -> bool {
                true
            }
            fn accepts(&self, _: &PreviewRequest) -> bool {
                true
            }
        }
        let previews = Previews::default();
        previews.register("test", std::sync::Arc::new(Bytes));
        let cancel = skwir_core::CancelToken::new();
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let binary = [0_u8, 1, 2, 0xff, 0, 7];
        std::fs::write(at("cover.xyz"), binary).unwrap();
        std::fs::write(at("folder.png"), b"a picture").unwrap();
        let mut request = PreviewRequest::holding(dir.path(), Vec::new(), None);
        let standing = |names: &[&str], request: &mut PreviewRequest| {
            let names = StandIns::of_names(names.iter().copied()).unwrap();
            let folder = read_folder(dir.path(), Some(&names), &cancel).unwrap();
            first_shown(folder, &previews, request, &|_| true, &cancel).map(|member| {
                assert!(member.stands_for.is_some());
                assert_eq!(request.entry.path, member.path, "asked about from here on");
                member.name.clone()
            })
        };
        let names = ["cover.*", "folder.*", "readme"];
        assert_eq!(
            standing(&names, &mut request).as_deref(),
            Some("folder.png"),
            "bytes alone give way to a picture the panel decodes"
        );
        // Of one name's files, the first that nothing shows gives way to
        // the next of that name, not to the next name's.
        std::fs::write(at("cover.yyy.png"), b"a picture").unwrap();
        assert_eq!(
            standing(&names, &mut request).as_deref(),
            Some("cover.yyy.png"),
            "cover.xyz, bytes alone, gives way to the cover after it"
        );
        std::fs::remove_file(at("cover.yyy.png")).unwrap();
        std::fs::remove_file(at("folder.png")).unwrap();
        std::fs::write(at("ReadMe"), b"What this folder is.").unwrap();
        assert_eq!(
            standing(&names, &mut request).as_deref(),
            Some("ReadMe"),
            "a text, by its bytes"
        );
        std::fs::remove_file(at("ReadMe")).unwrap();
        assert_eq!(
            standing(&names, &mut request),
            None,
            "only bytes: the folder is counted"
        );
        std::fs::write(at("scene.thing"), binary).unwrap();
        let names = ["*.thing", "cover.*"];
        assert_eq!(standing(&names, &mut request), None);
        previews.register("test", std::sync::Arc::new(Things));
        assert_eq!(
            standing(&names, &mut request).as_deref(),
            Some("scene.thing"),
            "what a provider takes, asked once it is there"
        );
    }
}
