//! The shell entity: owns the window's UI state (per pane and global),
//! routes every command, and wakes only when the core signals new events.

use crate::sizes::TextSizes;
use std::collections::{HashMap, HashSet, VecDeque};

pub mod leaving;
mod panels;
pub(crate) mod planning;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    ClipboardItem, Context, Entity, FocusHandle, IntoElement, Subscription, Window, div,
    prelude::*, px,
};
use skwir_core::app::NotifyLevel;
use skwir_core::command::{InDialogs, Invocation, Outcome};
use skwir_core::fs::reach::Reads;
use skwir_core::os_path::PathArg;
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;
use skwir_core::{App, Location, Plan};

use crate::choose::ChooseState;
use crate::icons::IconCache;
use crate::input::{InputEvent, TextInput};
use crate::keymap::{self, RunCommand};
use crate::list::{ListState, Step};
use crate::menu::MenuState;
use crate::palette::PaletteState;
use crate::panel_layout::Placement;
use crate::preview::PreviewState;
use crate::prompts::{ConfirmState, Confirmed, PromptKind, PromptState};
use crate::renamebulk::BulkState;
use crate::theme::Theme;
use crate::thumbs::ThumbCache;
use crate::timeline::TimelineState;
use crate::usage::UsageState;
use crate::view::{self, PaneView};
use crate::views::grid::{DEFAULT_ZOOM, ZOOMS};
use crate::{
    address, menu, palette, preview, prompts, renamebulk, review, sidebar, status, timeline,
};

/// What the shell says when a command needs a selection and there is none.
pub fn nothing_selected() -> Words {
    words!(
        shell_nothing_selected = "Select a file or folder first",
        note = "Said when a command needs a selection and there is none."
    )
}

/// UI state of one pane: focus, address bar, cached order, views.
pub struct PaneUi {
    /// A file revealed while the files of the folder left were drawn
    /// (`take_reveal`): brought into view once its folder's show.
    pub(crate) scroll_once_shown: bool,
    pub id: PaneId,
    pub focus: FocusHandle,
    pub address: Entity<TextInput>,
    /// The location string the address bar currently mirrors.
    pub address_shown: String,
    pub list: ListState,
    /// Instantiated views by id; the active one is taken out during render.
    pub views: HashMap<&'static str, Box<dyn PaneView>>,
    view_registrations: HashMap<String, skwir_core::registry::Factory>,
    /// Registry revision the registrations above were reconciled against.
    views_revision: u64,
    pub view_id: &'static str,
    /// The pane's own view, set aside while the folder it shows is shown
    /// in the view that folder remembers (ADR-132, `Shell::sync_place_views`);
    /// none while it shows its own.
    pub(crate) own_view: Option<&'static str>,
    /// The place shown and the view it remembers or asks, when last looked
    /// at, so a sync acts only on a change.
    viewed: PlaceView,
    /// The pane's own view while a lens is shown over it (`set_view`): what
    /// a view a folder remembers sets aside when one is chosen from the
    /// lens, as it would from the pane's own (ADR-132).
    own_under_lens: Option<&'static str>,
    pub usage: UsageState,
    pub loading: crate::loading::State,
    /// The address field while it is typed in (`omnibox.rs`).
    pub omni: Option<crate::omnibox::Omni>,
    /// The list of the address card's rows, kept from one opening to the
    /// next: it knows the width it was drawn at, where gpui measures rows
    /// that wrap (an inferred list), so the card is as tall as they are
    /// from its first frame.
    pub card_rows: crate::omnibox::Listed,
    /// What the files it shows weigh, for its footer (`weight.rs`).
    pub weight: crate::weight::Weight,
    /// What Quick filters offer over what it shows.
    pub quick_filters: crate::quick_filters::QuickFilters,
    /// Quick filters asked for above its files (`ui.quick_filters`),
    /// wherever it goes: they show by themselves where the location offers
    /// them (a tag's place, a search with a tag) whatever this says.
    pub quick_filters_on: bool,
    /// Its timeline strip, under its files (`timeline.rs`).
    pub timeline: TimelineState,
    /// The chips of the search it shows (`search_bar`).
    pub chips: crate::search_bar::Chips,
    /// What narrows the folder it shows, as the same chips (`search_bar`).
    pub filters: crate::search_bar::Filters,
    /// The trail and verbs of the location it shows, when that is no
    /// folder (`trail.rs`).
    pub place: crate::trail::Shown,
    /// The first segment of its trail the last layout left in sight: a
    /// narrow pane wraps those before it out (`address::breadcrumbs`).
    /// The layout's answer, read when a chevron is pointed at or pressed.
    pub(crate) trail_shown: std::rc::Rc<std::cell::Cell<usize>>,
    /// The placeholder's button, kept so Tab can reach it.
    pub(crate) placeholder_focus: FocusHandle,
    /// Its pane came back (or is new) and has not been put in place yet
    /// (`Shell::place_pane`).
    pub(crate) returning: bool,
    /// Where it was scrolled when its tab was left.
    pub(crate) anchor: Option<LeftAt>,
    /// What it will show first, still waiting for metadata.
    pub(crate) warm: Vec<skwir_core::EntryId>,
    /// The address field's events, its hint taken, the start of its text,
    /// and its focus lost.
    _sub: (Subscription, Subscription, Subscription, Subscription),
}

/// A place and the view it remembers or asks (`Pane::place_view`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PlaceView {
    at: Option<skwir_core::Location>,
    view: Option<std::sync::Arc<str>>,
}

impl PlaceView {
    /// The place and the view now, where either is another: two places may
    /// want one view, and the pane may show another in the first by then.
    fn moved(
        &self,
        at: Option<&skwir_core::Location>,
        view: Option<&std::sync::Arc<str>>,
    ) -> Option<PlaceView> {
        (self.at.as_ref() != at || self.view.as_ref() != view).then(|| PlaceView {
            at: at.cloned(),
            view: view.cloned(),
        })
    }
}

/// The views a pane holds (ADR-132): the one `shown`, its `own` set aside
/// while a folder's is shown, and its own `under_lens` while a lens is
/// shown over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Views {
    shown: &'static str,
    own: Option<&'static str>,
    under_lens: Option<&'static str>,
}

impl Views {
    /// Once view `k` is chosen: a `lens` over the pane's own, which stays
    /// the pane's under it; a view a folder remembers there the folder's
    /// (`folder`), the pane's own set aside where that is one a folder may
    /// remember too (`remembered`), else this one the pane's own as well;
    /// any other the pane's own.
    fn choose(
        self,
        k: &'static str,
        lens: bool,
        folder: bool,
        remembered: impl Fn(&str) -> bool,
    ) -> Views {
        let own = self.under_lens.or(self.own).unwrap_or(self.shown);
        let (own, under_lens) = if lens {
            (None, Some(own))
        } else if folder {
            (remembered(own).then_some(own), None)
        } else {
            (None, None)
        };
        Views {
            shown: k,
            own,
            under_lens,
        }
    }
}

impl PaneUi {
    /// Its own view: what it shows wherever no folder's view is shown
    /// (ADR-132), and what a window, a tab or a pane made from it keeps.
    pub(crate) fn own_view(&self) -> &'static str {
        self.own_view.unwrap_or(self.view_id)
    }

    /// What it carries to the window its tab moves to.
    pub(crate) fn carried(&self) -> Carried {
        Carried {
            view_id: self.own_view(),
            quick_filters_on: self.quick_filters_on,
            timeline: self.timeline.like(),
        }
    }

    /// Show its files as `carried` from the window its tab came from.
    pub(crate) fn shows_as(&mut self, carried: Carried) {
        if self.views.contains_key(carried.view_id) {
            self.view_id = carried.view_id;
        }
        self.quick_filters_on = carried.quick_filters_on;
        self.timeline = carried.timeline;
    }

    /// Its pane went dormant with its tab (ADR-018): nothing it drew from is
    /// kept. The views start over when the listing comes back, as after a
    /// navigation.
    pub(crate) fn let_go(&mut self) {
        let view = self.views.get(self.view_id);
        self.anchor = if view.is_some_and(|view| view.at_very_top()) {
            Some(LeftAt::Top)
        } else {
            view.and_then(|view| view.scroll_anchor())
                .and_then(|(ix, within)| {
                    Some(LeftAt::Entry(*self.list.sorted.get(ix)?, ix, within))
                })
        };
        let (rows, items) = (self.list.visible_rows, self.list.visible_items);
        self.list = ListState::default();
        self.list.visible_rows = rows;
        self.list.visible_items = items;
        self.returning = true;
        self.warm.clear();
        for view in self.views.values_mut() {
            view.reset();
        }
        self.usage = UsageState::default();
        self.loading = crate::loading::State::default();
        // Its strip counts again when it is shown again, as it was asked.
        self.timeline = self.timeline.like();
    }
}

/// Where a pane's view was scrolled when its tab was left.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LeftAt {
    /// Its very top: it comes back there, what arrived meanwhile above
    /// the entry that was first shown (`kept::at_top`).
    Top,
    /// The entry at the top, its index then, and how many pixels into its
    /// row the view began.
    Entry(skwir_core::EntryId, usize, f32),
}

/// A pending "show me these": the pane they belong to, the names to look
/// for (the file a link leads to; what a plan put in the folder shown;
/// what it renamed there), and when to stop waiting for a listing that
/// never brings them: then it goes, never acting late.
struct Reveal {
    pane: PaneId,
    names: Vec<std::ffi::OsString>,
    until: Instant,
    /// The location the pane showed as it began (`Pane::shown_lifetime`):
    /// shown elsewhere since, or the pane gone, it goes (`Shell::wait_reveal`).
    lifetime: skwir_core::CancelToken,
    /// What was left of its wait while it cannot look (its tab not shown,
    /// its folder held back whole, ADR-120): that time does not count.
    paused: Option<std::time::Duration>,
    /// The listing and its names when last looked through: looked through
    /// again only once they change, not at every sync while it waits.
    looked: Option<(u64, u64)>,
    /// The selection as it chose it (`Selection::chosen`): of those listed
    /// so far, while the others are waited for (what a paste put, listed
    /// as the watcher tells it), or as a rename left it. A selection
    /// chosen since wins; one that only followed its entries does not.
    selected: Option<u64>,
    how: Revealing,
    /// The plan whose end it shows, and the toast that said its answer
    /// (`Shell::answered`), which what it says joins rather than replaces:
    /// its Undo stays.
    plan: Option<skwir_core::op::PlanId>,
    answer: Option<u64>,
}

/// What a pending reveal does now (`Reveal::due`).
enum Due {
    Looks,
    Waits,
    Goes,
}

/// What a pending reveal does with what it finds.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Revealing {
    /// Selects it: the file a link leads to, what a plan put.
    Select,
    /// Follows it: what a rename moved (`Shell::take_renamed`). Once the
    /// pane showed what it can of it (`Pane::show_renamed`), those it
    /// shows, brought into view once the order drawn has them.
    Follow(Option<Vec<skwir_core::EntryId>>),
}

impl Reveal {
    fn new(pane: PaneId, names: Vec<std::ffi::OsString>) -> Self {
        Self {
            pane,
            names,
            until: Instant::now() + std::time::Duration::from_secs(10),
            lifetime: skwir_core::CancelToken::new(),
            paused: None,
            looked: None,
            selected: None,
            how: Revealing::Select,
            plan: None,
            answer: None,
        }
    }

    /// Whether it looks now (`Due::Looks`), waits (`able` false: its tab
    /// not shown, its folder held back whole; the time it waits so does
    /// not count), or goes: its location left, its time over.
    fn due(&mut self, able: bool, now: Instant) -> Due {
        if self.lifetime.is_cancelled() {
            return Due::Goes;
        }
        if !able {
            self.paused
                .get_or_insert_with(|| self.until.saturating_duration_since(now));
            return Due::Waits;
        }
        if let Some(left) = self.paused.take() {
            self.until = now + left;
        }
        if self.until < now {
            return Due::Goes;
        }
        Due::Looks
    }

    /// Whether it is about to select a file in `pane` (`Shell::selects_soon`):
    /// a link's or a plan's, nothing of it selected yet.
    fn selects_soon(&self, pane: PaneId) -> bool {
        self.pane == pane && self.how == Revealing::Select && self.selected.is_none()
    }

    /// What plan `plan` put or renamed.
    fn of(mut self, plan: skwir_core::op::PlanId) -> Self {
        self.plan = Some(plan);
        self
    }

    /// What a rename moved in `pane`, renamed `names`, the selection as
    /// the rename left it chosen `chosen`.
    fn renamed(pane: PaneId, names: Vec<std::ffi::OsString>, chosen: Option<u64>) -> Self {
        Self {
            selected: chosen,
            how: Revealing::Follow(None),
            ..Self::new(pane, names)
        }
    }
}

/// The latest plan the user asked, and the folders the panes shown then
/// showed: what it puts in one of them (a new folder, what was pasted or
/// dropped, an archive made or extracted) is selected there once it is
/// done, as other file managers do (`Shell::made`).
struct Making {
    plan: skwir_core::op::PlanId,
    /// The pane it was asked from: chosen where several show the folder.
    asked: PaneId,
    shown: Vec<Shown>,
    /// What its steps put in those folders, as the executor told each
    /// (`Shell::made_step`): what it did where its steps are its items.
    placed: Vec<std::path::PathBuf>,
    /// The renames and swaps of names its steps made in those folders, in
    /// the order told: followed to the names they end at (`renamed_to`).
    renamed: Vec<skwir_core::op::Change>,
}

/// A pane as a plan found it: the folder it showed, and its selection as
/// chosen (`Selection::chosen`). Shown elsewhere by the plan's end, or
/// another selection chosen meanwhile, it is left as it is; a selection
/// that followed its entries renamed is still the one it found.
struct Shown {
    pane: PaneId,
    folder: std::path::PathBuf,
    location: Location,
    selection: u64,
}

/// The shell's switches read from the settings (`Shell::sync`, when their
/// revision changes), never per frame.
/// Where Split, Properties and Preview are (`Shell::toggles_at`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TogglesAt {
    Preview,
    Strip,
    Pane(PaneId),
}

/// Where the sidebar's toggle and More are (`Shell::corner_at`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CornerAt {
    Sidebar,
    Strip,
    Pane(PaneId),
}

// Independent switches, one per setting, each read from its own key: not
// states of one thing that an enum would name.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug)]
pub struct Preferences {
    /// `ui.date_format`: Today 14:02 rather than an ISO date.
    pub friendly_dates: bool,
    /// `ui.grid_pack_folders`: grouped by Folder, the grid puts groups
    /// that fit side by side on one line, each heading its own tiles
    /// (`uniform_grid`'s packing, #70); off, each group starts a line.
    pub grid_pack_folders: bool,
    /// `ui.grid_fill`: thumbnails cropped to their box.
    pub grid_fill: bool,
    /// `ui.hidden_look`: how hidden files are drawn while shown (issue
    /// #46).
    pub hidden_look: crate::views::entry::HiddenLook,
    /// `ui.single_tab`: the tab of a window that has only one is drawn.
    pub single_tab: bool,
    /// `ui.tabs_at`: the tabs are listed in the sidebar, not the strip.
    pub tabs_in_sidebar: bool,
    /// `ui.full_path`: a folder's trail starts at the root.
    pub full_path: bool,
    /// `ui.view_buttons_shown`: the views have buttons beside the
    /// address; off, one button, the view shown, opens the View menu.
    pub view_buttons_shown: bool,
    /// `ui.up_button`: Up stands after Back and Forward.
    pub up_button: bool,
    /// `ui.printed_pages`: a book's position counts its printed pages.
    pub printed_pages: bool,
    /// `ui.wrap_lines`: a text's long lines wrap to the panel, else go on
    /// sideways (`text_view`).
    pub wrap_lines: bool,
    /// `ui.text_continuous`: what is read scrolls as one column, else
    /// turns a screen at a time (`inspector_pages`).
    pub text_continuous: bool,
    /// `reading.read_ahead`: the picture the next step shows is decoded
    /// ahead (`Shell::read_ahead_next`).
    pub read_ahead: bool,
    /// `ui.drag_image`: how a drag of several files is drawn.
    pub drag_image: crate::dragicon::Layout,
    /// `ui.model_perspective` and `ui.model_smooth`: how a 3D model is
    /// drawn.
    pub model_look: crate::elements::model::Look,
    /// `reading.contents_pinned`: the contents stay open beside what is
    /// read (`outline.rs`).
    pub contents_pinned: bool,
    /// `core.close_split`: which pane closing the split takes away.
    pub close_split: crate::layout::CloseSplit,
    /// How audio and video play.
    pub player: crate::player::PlayerPrefs,
    /// `ui.notify_desktop`: a long action that ended unwatched is a
    /// notification (ADR-114).
    pub notify_desktop: bool,
    /// `ui.keep_awake`: the computer kept awake while an action runs.
    pub keep_awake: bool,
    /// `ui.title_bar`: where the window's title and buttons are (ADR-138).
    pub title_bar: crate::title_bar::TitleBar,
    /// `ui.folders`: where the folders unfold in the sidebar (ADR-155, 1).
    pub folders: crate::sidebar::FoldersWay,
    /// `ui.folders_follow`: under the places, the files followed under a
    /// folded place too (ADR-155, 7).
    pub folders_follow: bool,
    /// `ui.preview_header`: the preview panel's header is drawn.
    pub preview_header: bool,
    /// `ui.peek_header`: peek's and a viewer's header is drawn, with its
    /// buttons (ADR-151, 3).
    pub peek_header: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            friendly_dates: true,
            grid_pack_folders: false,
            grid_fill: false,
            hidden_look: crate::views::entry::HiddenLook::default(),
            single_tab: false,
            tabs_in_sidebar: false,
            full_path: false,
            view_buttons_shown: true,
            up_button: false,
            printed_pages: false,
            wrap_lines: true,
            text_continuous: true,
            read_ahead: true,
            drag_image: crate::dragicon::Layout::Fan,
            model_look: crate::elements::model::Look::default(),
            contents_pinned: false,
            close_split: crate::layout::CloseSplit::Active,
            player: crate::player::PlayerPrefs::default(),
            notify_desktop: true,
            keep_awake: true,
            title_bar: crate::title_bar::TitleBar::Automatic,
            folders: crate::sidebar::FoldersWay::Off,
            folders_follow: false,
            preview_header: true,
            peek_header: true,
        }
    }
}

/// The keymap GPUI has: `sync` installs it again when the registries or
/// the user's bindings change.
pub(crate) struct Installed {
    stamp: keymap::Stamp,
    /// Every binding, those hidden too: what the Keyboard page lists.
    bound: Arc<Vec<keymap::Bound>>,
    /// The settings revision the user's bindings were last read at.
    settings: u64,
    /// Whether letters typed in the file list jump to a name
    /// (`keymap::Keymap::typeahead`).
    pub typeahead: bool,
}

impl Installed {
    pub(crate) fn bound(&self) -> Arc<Vec<keymap::Bound>> {
        Arc::clone(&self.bound)
    }
}

// Flags of independent parts of the window (the first frame logged, a
// screen reader listening…), not the states of one machine.
#[allow(clippy::struct_excessive_bools)]
pub struct Shell {
    pub app: Arc<App>,
    /// The core's window this one draws (ADR-122): its tabs, its panes.
    pub(crate) window_id: skwir_core::workspace::WindowId,
    /// What the program took from the core for this window, taken in at
    /// the next sync (`finishing::deliver`).
    pub(crate) inbox: crate::finishing::Inbox,
    /// The pane commands act on: this window's active pane, or the pane
    /// being rendered while a pane renders.
    pub pane: PaneId,
    pub panes: Vec<PaneUi>,
    /// The panes of the tabs not shown, what they drew from let go
    /// (`Shell::sync_tabs`).
    pub(crate) hidden: HashMap<PaneId, PaneUi>,
    /// Workspace revision the panes above follow.
    pub(crate) tabs_revision: u64,
    /// The pane a caller chose for what it runs (`with_pane`), while it
    /// runs: what is asked of it is never carried out on another pane, if
    /// it is gone meanwhile (`follow_tabs`).
    pub(crate) chosen_pane: Option<PaneId>,
    pub(crate) shown_tab: Option<skwir_core::workspace::TabId>,
    /// How many tabs the workspace has, as of `tabs_revision`: read while
    /// drawing, under a workspace guard the caller may already hold.
    pub(crate) tab_count: usize,
    /// Whether this window holds tabs beside the one it shows
    /// (`WindowTabs::holds_tabs`: not a dialog's), as of `tabs_revision`.
    pub(crate) holds_tabs: bool,
    /// The splits of tabs not shown: their own arrangement and share.
    pub(crate) tab_splits: HashMap<skwir_core::workspace::TabId, crate::layout::TabSplit>,
    pub(crate) tab_labels: crate::tabs::Labels,
    /// The tab under the pointer, which shows its × (`tabs::closes`).
    pub(crate) tab_hovered: Option<skwir_core::workspace::TabId>,
    /// The panes of the tab left, still drawn while the tab shown gets
    /// ready (`Shell::present`), and which tab they are.
    pub(crate) presented: Option<Vec<PaneUi>>,
    pub(crate) presented_tab: Option<skwir_core::workspace::TabId>,
    /// When the tab shown started waiting to be drawn, and whether it is
    /// ready (placed: `place_pane`), as the last sync found it.
    pub(crate) held_since: Option<Instant>,
    pub(crate) tab_ready: bool,
    /// The hold the window is in while what one action changes gets ready:
    /// the tab shown, a pane's files, the preview, which change together
    /// (`Shell::settle`, ADR-163), and whether the last one ended past its
    /// time, each part drawn as it stood (until the next one begins: a
    /// step that begins none still says it, which the frames check reads
    /// with the hold the frame is in, `frames::Frame::hold`).
    pub(crate) hold: Option<crate::hold::WindowHold>,
    pub(crate) settled_due: bool,
    /// How many holds the window began: the one a frame is drawn in, for
    /// the frames check (`frames::Frame::hold`).
    pub(crate) holds: u64,
    /// The part of the window holding the keyboard, as this frame found it,
    /// and whether a key moved it there, which outlines it until a press of
    /// the pointer (`keys_shown`, issue #36).
    pub(crate) keys_at: crate::keys_shown::Part,
    pub(crate) keys_by_key: bool,
    /// The part a key asked the keyboard away from, until it holds it no
    /// more: where it went is outlined then, at once or once drawn
    /// (`Shell::key_ran`).
    pub(crate) keys_leaving: Option<crate::keys_shown::Part>,
    /// A part a key asked for that is not drawn yet, given the keyboard
    /// once it is (`keys_shown::Wanted`).
    pub(crate) keys_wanted: Option<crate::keys_shown::Wanted>,
    pub key_hints: keymap::Hints,
    /// What `key_hints` and GPUI's bindings were built from.
    pub(crate) keys: Installed,
    /// Icon size of the grid's tiles.
    pub zoom: u32,
    /// Icon size of the list's and the columns' rows; their height follows.
    pub row_zoom: u32,
    /// Levels of folders the Usage map draws inside each other.
    pub levels: u32,
    /// What the Usage map's blocks say: the room, the files, their age
    /// or their kinds.
    pub usage_mode: crate::usage::Mode,
    /// Whether each side panel is docked beside the files, or floats over
    /// them (`panel_layout`).
    pub(crate) pins: crate::panel_layout::Pins,
    /// The sidebar put away, or opened over the files.
    pub(crate) sidebar: crate::panel_layout::Sidebar,
    /// How wide the sidebar was dragged (`Shell::sidebar_drawn_width`).
    pub sidebar_width: f32,
    /// The window's Folders pane (ADR-154): its UI once a folder first
    /// unfolds, its rows drawn in the sidebar (ADR-155).
    pub folders: Option<PaneUi>,
    /// The places last given as the Folders pane's roots, under the places
    /// (ADR-155, 2), none in a section: given again only when they change,
    /// once given (`folders_gave`).
    pub(crate) folders_given: Option<Vec<String>>,
    pub(crate) folders_gave: bool,
    /// The Folders pane's cursor last brought into view in the sidebar
    /// (ADR-155, 4): once it moves, it is brought into view again.
    pub(crate) folders_revealed: Option<skwir_core::EntryId>,
    /// Whether the Folders pane is awake: folders shown, and the sidebar.
    pub(crate) folders_awake: bool,
    /// The way the folders were shown before F7 put them away (ADR-155, 1),
    /// under the places until they were shown another way: F7 shows them
    /// though they were never shown, as they are not by default.
    pub(crate) folders_last: crate::sidebar::FoldersWay,
    /// The folder last shown in the Folders pane, as the files showed it:
    /// followed again only once the files show another.
    pub(crate) folders_followed: Option<skwir_core::Location>,
    /// Whether the Folders pane is to follow the files at the next sync,
    /// whatever it followed before (it was just shown).
    pub(crate) folders_follow: bool,
    /// What of the Folders pane the window's shape last kept: the folders
    /// it had open (their version) and the roots chosen. Kept again once
    /// either changes, by whatever changed it (ADR-154, 10).
    pub(crate) folders_kept: Option<(u64, skwir_core::roots::Choice)>,
    /// Whether the last command asked from the Folders pane was a move of
    /// its cursor: moves following one another are one step of the files'
    /// history (ADR-154, 7).
    pub(crate) folders_walking: bool,
    /// What the Folders pane had open when the window was last closed,
    /// opened again once the first frame is drawn (ADR-154, 10): until
    /// then, the tree neither follows the files nor opens anything.
    pub(crate) folders_reopen: Option<skwir_core::roots::Unfolded>,
    /// `folders_reopen` waits for the folders to be shown: they were off
    /// at the first frame. Kept with the window's shape meanwhile, so a
    /// start with them off forgets nothing (ADR-155, 1).
    pub(crate) folders_reopen_waits: bool,
    /// The first pane's share of the shown tab's split, the second has the
    /// rest. Each tab keeps its own (`tab_splits`); a new split starts even.
    pub split_share: f32,
    pub thumbs: ThumbCache,
    pub icons: IconCache,
    /// The covers of the games it shows (ADR-184).
    pub(crate) game_art: crate::game_art::GameArt,
    /// The icons the menus open name (`MenuItem::icon`, `Submenu::icon`),
    /// as far as they are drawn this frame (`gather_named_icons`): menus
    /// draw while holding the window, and a theme's icon is asked of a
    /// worker the first time.
    pub named_icons: crate::icons::NamedIcons,
    pub type_names: crate::typenames::TypeNames,
    /// Switches of the settings, resolved when their revision changes.
    pub prefs: Preferences,
    /// The panes, any window's, whose listings the last sync's pump moved:
    /// their windows draw (`finishing::woken`).
    pumped: Vec<skwir_core::workspace::PaneId>,
    /// Preferences changed from the toolbars and not saved yet
    /// (`settings::remember`).
    pub(crate) unsaved: std::collections::BTreeMap<String, String>,
    /// The window's command asked from elsewhere (an agent, a script)
    /// being carried out, by its name, where an agent's call of it runs
    /// unasked (`permissions::for_agent_call`): it keeps no preference
    /// (`settings::keeps_here`).
    pub(crate) unasked_elsewhere: Option<String>,
    /// Whether what the window carries out now was asked from elsewhere
    /// (an agent, a script): no question of the user's is asked for it
    /// (`leaving.rs`).
    pub(crate) elsewhere: bool,
    /// How the user arranged the sidebar's groups (`ui.sidebar_section`).
    pub sidebar_sections: crate::sidebar::Sections,
    /// The places as the user arranged them, and the places' revision
    /// and arrangement they were arranged for (`Shell::arranged_places`).
    pub(crate) arranged_places: std::cell::RefCell<Option<crate::sidebar::ArrangedAt>>,
    /// The folders the sidebar shows, where trails start.
    pub roots: crate::sidebar::Roots,
    /// Which detail columns the list shows (`views::list::COLUMNS`), as
    /// chosen. Read through `shown_columns`.
    pub columns: crate::views::list::PerColumn<bool>,
    /// Which captions the grid's tiles say under their names
    /// (`views::grid::CAPTIONS`), as chosen. Read through `grid_captions`.
    pub captions: [bool; crate::views::grid::CAPTIONS.len()],
    /// `reading.width`: the reading column's widest, in ems, or `None`
    /// for the whole panel (`markdown::measure`).
    pub reading_measure: Option<f32>,
    /// `ui.folder_preview_file` and `ui.folder_preview_names`: the files
    /// that stand for a folder in its preview; `None` while it is off or
    /// names none.
    pub(crate) folder_stand_ins: Option<crate::preview::StandIns>,
    /// The reading width before Full width was switched on from a preview,
    /// to return to when it is switched off.
    reading_width_before: Option<String>,
    /// Ctrl and the wheel over what zooms: a trackpad must mean it.
    pub zoom_wheel: crate::reader_scroll::WheelTurn,
    /// A pinch over what zooms, counted in steps as the wheel is.
    pub zoom_pinch: crate::reader_scroll::PinchTurn,
    /// The wheel over the tab strip, counted in notches like the zoom's.
    pub tab_wheel: crate::reader_scroll::WheelTurn,
    pub column_widths: crate::views::list::PerColumn<f32>,
    /// The columns view's one width, at 100 % (ADR-160): a divider dragged
    /// sets it, remembered with the window's shape.
    pub columns_width: f32,
    /// The columns view's divider being dragged: its pane, and its column,
    /// counted back from the folder shown's, which holds its start
    /// (`strip::Strip::anchor`, ADR-160).
    pub columns_resizing: Option<(PaneId, usize)>,
    /// Where the pointer and the size were as an edge's drag began, for an
    /// edge whose area grows by the pointer's travel (a list column's, a
    /// table preview's): the pointer where it pressed the edge
    /// (`edge_pressed`), the size at the drag's first move. Every press on
    /// an edge clears it (`elements::edge`).
    pub edge_start: Option<(f32, f32)>,
    /// Where the pointer pressed an edge, across. A drag measures from
    /// there: gpui reports its moves from the one after the move that
    /// began it, which would leave the area behind the pointer.
    pub edge_pressed: f32,
    pub preview: PreviewState,
    /// A track kept playing while the selection moves (`player.rs`).
    pub player: crate::player::PlayerState,
    pub palette: Option<PaletteState>,
    /// `ui.choose`: a list to pick one from.
    pub choose: Option<ChooseState>,
    /// `ui.tags_prompt`: the tags of the selection, to change.
    pub tag_editor: Option<crate::tags::TagEditor>,
    /// The colors the user chose for tags, read when the settings change.
    pub tag_colors: crate::tags::TagColors,
    /// The tags pinned to the sidebar, which come first among an entry's.
    pub tag_pins: crate::tags::TagPins,
    /// The place of the sidebar pointed at that says tags of what it
    /// lists, and those tags: the files that have them are ringed
    /// (`Shell::ring_of`).
    pub ringed: Option<(skwir_core::Location, Vec<String>)>,
    /// The categories a file has one tag of at a time: fields
    /// (`metadata::TAG_EXCLUSIVE_SETTING`), read when the settings change.
    pub tag_fields: Vec<String>,
    /// The views given a button beside the address, or taken it from
    /// (`ui.view_button`), read when the settings change.
    pub view_buttons: crate::address::ViewButtons,
    pub bulk: Option<BulkState>,
    pub prompt: Option<PromptState>,
    /// The form a plugin asked shown, and those waiting their turn
    /// (`ask_forms`).
    pub form: Option<crate::form::FormState>,
    pub forms: std::collections::VecDeque<skwir_core::form::Asked>,
    pub confirm: Option<ConfirmState>,
    pub menu: Option<MenuState>,
    pub toolbar_menu: Option<crate::toolbar::Popup>,
    /// A pane row's menu of places: the history, or a folder's folders.
    pub nav_menu: Option<crate::nav_menu::NavMenu>,
    /// Counts the folder menus asked for: an answer for an older one is
    /// dropped.
    pub nav_asked: u64,
    /// How wide the sidebar is drawn this frame, from the window's size
    /// (`sidebar_drawn_width`; 0 when it is not): drawn, its header holds
    /// the window's toggle and More (`corner_at`).
    pub(crate) sidebar_drawn: f32,
    /// Whether it is docked this frame, not over the files.
    pub(crate) sidebar_docked: bool,
    /// What skwir draws of the window's title bar this frame (ADR-138),
    /// read before anything is built: the rows that hold the window's
    /// tools hold its buttons too while they are in the top row.
    pub(crate) title_bar: crate::title_bar::Frame,
    /// The press on the title bar's empty parts that moves the window once
    /// the pointer moves (`elements::window_drag`).
    pub(crate) window_press: crate::elements::window_drag::Press,
    /// Where macOS's traffic lights were last put (`title_bar::lights`,
    /// `title_bar::lights_over`): told again only when that moves.
    #[cfg(target_os = "macos")]
    pub(crate) lights_at: crate::title_bar::LightsAt,
    /// Where the window's cards are this frame (`Theme::cards`): written
    /// as they are laid out, the frame painted around them
    /// (`elements::frame`).
    pub(crate) frame_cards: crate::elements::frame::Cards,
    /// The parts of the tab strip and of the sidebar this frame (the tab
    /// shown), holes in their grounds apart by lines (`elements::ground`).
    pub(crate) strip_holes: crate::elements::ground::Holes,
    pub(crate) sidebar_holes: crate::elements::ground::Holes,
    /// While a pane is drawn as a card of a split (`render_pane`), whether
    /// it is the one commands act on (raised) or not (lowered).
    pub(crate) drawn_raised: Option<bool>,
    /// Where More hangs from this frame, wherever its button is.
    pub(crate) more_anchor: crate::elements::popover::PopoverAnchor,
    /// Counts the presses of a mouse button in the window, and which popup
    /// the last press closed from outside (`note_dismissed`).
    pub(crate) presses: u64,
    pub(crate) dismissed: Option<(u64, String)>,
    /// A press on a button that does something else when held
    /// (`toolbar::Button::on_hold`).
    pub(crate) held: Option<crate::toolbar::Held>,
    /// A search chip's open choices.
    pub search_menu: Option<crate::search_bar::ChipMenu>,
    pub settings: Option<Entity<crate::settings::SettingsView>>,
    pub(crate) settings_subscription: Option<Subscription>,
    /// Settings revision the theme was last resolved against.
    theme_revision: u64,
    /// Plans proposed by background work, oldest first; the front is shown.
    pub reviews: VecDeque<crate::review::Review>,
    pub review_focus: Option<crate::review::ReviewFocus>,
    /// The tiles maps are drawn on, while a map is shown (`map_tiles`).
    pub(crate) map_tiles: std::rc::Rc<std::cell::RefCell<crate::map_tiles::TileStore>>,
    pub(crate) map_notes: crate::map_preview::Notes,
    /// Panes that showed a Map view: their scan is let go when they stop.
    pub(crate) map_views: std::collections::HashSet<PaneId>,
    /// Panes whose Map view spreads the files at one place
    /// (`ui.map_view_spread`).
    pub(crate) map_spread: std::collections::HashSet<PaneId>,
    /// What each pane's Map view drew last (its map's handles): the area,
    /// for `ui.map_view_search_area`; the view, for the hints a map says.
    pub(crate) map_drawn: std::collections::HashMap<PaneId, crate::elements::map::Handles>,
    /// The terminal under the panes (F4).
    pub terminal: crate::terminal::TerminalState,
    /// Panes side by side or stacked, the preview at the right or the bottom.
    pub layout: crate::layout::Layout,
    pub toasts: crate::toast::ToastState,
    /// What runs, docked at the window's foot, and what ended (ADR-114).
    pub activity: crate::activity::ActivityState,
    /// The History, opened from the footer's Undo (ADR-079, 13).
    pub undo_history: crate::history::HistoryState,
    /// What runs and what was said of it, the desktop told (ADR-114): the
    /// program's for its life, shared with the window while it is up
    /// (ADR-115, `finishing.rs`). Never borrowed across a call that may
    /// reach the shell again.
    pub(crate) work: std::rc::Rc<std::cell::RefCell<crate::work::Work>>,
    /// The window left (`leave`): the shell takes nothing more of what the
    /// core sends or asks, which the program takes in without it.
    left: bool,
    /// Whether the window has the focus: what ends while it has not is
    /// told to the desktop.
    pub(crate) window_active: bool,
    /// This frame's snapshot of what waits for a paste; rows and cells test
    /// membership here instead of taking the lock each.
    pub pending: Arc<skwir_core::pending::Pending>,
    pub shortcuts: Option<crate::shortcuts::Overview>,
    pub about: Option<crate::about::About>,
    /// A rubber-band selection in progress.
    pub marquee: Option<crate::elements::marquee::Drag>,
    /// What plans' steps ask that only the user knows (an archive's
    /// password), waiting for the prompt to be free (`ask_secrets`).
    pub secrets: std::collections::VecDeque<skwir_core::app::SecretQuestion>,
    /// The question the secret prompt shows, handed on with it if its
    /// window closes (`take_held`).
    pub(crate) secret_shown: Option<skwir_core::app::SecretQuestion>,
    pub nudges: crate::shortcuts::Nudges,
    /// What `/` looked for last, and whether backward: `n` and `N` look
    /// for it again.
    pub last_find: Option<(String, bool)>,
    /// Keys typed that wait for the next, and what can follow.
    pub(crate) sequence: Option<crate::sequence::Sequence>,
    /// What plugins count for the footer (`App::tallies`), each by its
    /// name.
    pub tallies: Vec<(String, skwir_core::tally::Tally)>,
    /// The `App::tallies` revision they were read at.
    tallies_revision: Option<u64>,
    /// A plain press on a row of a multi-selection, waiting for its
    /// release to make the selection that row (unless a drag starts).
    pub press_collapse: Option<(PaneId, skwir_core::EntryId)>,
    /// The icon of the files dragged last (`dnd::FilesIcon`).
    pub files_icon: Option<crate::dnd::FilesIcon>,
    /// A file to select once the folder it lives in has listed it: a listing
    /// streams, so a link followed to another folder cannot select its target
    /// in the same frame it navigates.
    reveal: Option<Reveal>,
    /// Advances with each `reveal_path`, so only the latest one's answer
    /// from its worker is acted on.
    reveal_asked: u64,
    /// The latest plan the user asked, what it puts in a folder shown to
    /// select once it is done.
    making: Option<Making>,
    /// The plan being made off the window's thread, and what the window
    /// ran meanwhile, waiting its turn (`shell/planning.rs`).
    pub(crate) plans: planning::Plans,
    /// The undos and redos this window asked, by the id each run goes by
    /// (as the command answered it), with the pane each was asked from,
    /// until its run begins (`Shell::replays`): which plan it takes back is
    /// known only then. Another's undo (an agent's, a script's) is never
    /// among them.
    replaying: HashMap<skwir_core::op::PlanId, PaneId>,
    /// Those of them under way, each shown as a plan asked is (`made`),
    /// beside the latest plan asked (`making`).
    replayed: Vec<Making>,
    /// The window's commands asked from elsewhere (an agent, a script)
    /// that the dialog open would take instead (`Shell::takes_now`),
    /// oldest first: they run once it closes.
    front_waiting: VecDeque<Invocation>,
    /// Links as the pointer and Ctrl left them, and a line waiting for its
    /// file's preview (`links.rs`).
    pub(crate) links: crate::links::LinkState,
    /// The window's shape as last written to settings; `remember_session`
    /// compares against it so nothing is written on an ordinary frame.
    /// `None` until the last window's shape was read (`restore_session`):
    /// until then nothing is written.
    pub(crate) stored_session: Option<crate::session::Session>,
    /// Where the window is and how big (`Session::window`), followed as it
    /// moves and is resized, and remembered once it stays a moment
    /// (`window_moved`).
    pub(crate) placement: crate::session::Placement,
    placement_wait: Option<gpui::Task<()>>,
    /// A dialog's window, or a viewer's, was dragged to its size since the
    /// placement was last remembered (`window_moved`,
    /// `Placement::of_dialog`): the change that ends the drag, which says
    /// no drag any more, is the user's too.
    dialog_dragged: bool,
    /// Scroll position of the sidebar, so it can have a scrollbar.
    pub sidebar_scroll: gpui::ScrollHandle,
    /// The sidebar's keyboard (F6): its focus and its cursor.
    pub sidebar_keys: crate::sidebar::Keys,
    /// Focus stop for a floating preview/inspector panel without its own focus handle.
    pub(crate) preview_panel_focus: gpui::FocusHandle,
    /// What the window's first frame is timed from, until it is logged.
    first_frame: Option<FirstFrame>,
    /// Whether assistive technology listens this frame
    /// (`Window::is_a11y_active`): what only it reads (a row's label, its
    /// place in the list) is built only then
    /// (`docs/invariants/accessibility.md`).
    pub(crate) a11y: bool,
    /// Whether the window turns 3D models (ADR-067): it draws meshes
    /// (`Window::draws_meshes`) on a GPU, not a software rasterizer, whose
    /// frame grows with the mesh while the window's thread waits on it. A
    /// model's preview then asks for its mesh, else for its still. Read at
    /// each render: the renderer may come after the shell.
    pub(crate) draws_meshes: bool,
    /// What the window draws a film's frames from (ADR-180), given to the
    /// players it opens. Read at each render, as `draws_meshes` is.
    pub(crate) media_accepts: skwir_core::media::Accepts,
    /// The window's title as last set, said: its active pane's location's
    /// title, then skwir's name (`title_bar::window_title`).
    pub(crate) title: gpui::SharedString,
    /// Another program's Open or Save dialog this window answers (ADR-141).
    pub(crate) chooser: Option<crate::chooser::Chooser>,
    /// The files this window views, a viewer's (`skwir view`, ADR-151).
    pub(crate) viewer: Option<crate::viewer::Viewer>,
    /// Another application's cut this window pastes (ADR-062).
    pub(crate) pasting: crate::clipboard::Pasting,
    _subscriptions: Vec<Subscription>,
}

impl Shell {
    pub(crate) fn new(
        app: Arc<App>,
        window_id: skwir_core::workspace::WindowId,
        start: Start,
        keymap: keymap::Keymap,
        work: std::rc::Rc<std::cell::RefCell<crate::work::Work>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Start {
            shape,
            split,
            first_frame,
            placed,
        } = start;
        let theme = Theme::resolve(&app, crate::desktop_style::appearance(cx), cx.text_system());
        tracing::info!(
            ui = %theme.font,
            reading = %theme.reading_font,
            code = %theme.code_font,
            sizes = ?theme.sizes,
            "fonts"
        );
        // The window is written at the interface's size (ADR-117).
        window.set_rem_size(theme.sizes.rem(crate::sizes::Part::Interface));
        show_behind(&theme, window);
        cx.set_global(theme);
        show_resolved(&app, cx);
        let mut subs = Vec::new();
        subs.push(cx.observe_window_appearance(window, |this, window, cx| {
            // Where the system's colors are not followed (macOS), its
            // new look's are read again (ADR-071).
            crate::desktop_style::read_again(&this.app);
            this.resolve_theme(window, cx);
            cx.notify();
        }));
        subs.push(cx.observe_pending_input(window, Self::on_pending_input));
        subs.push(cx.observe_window_bounds(window, Self::window_moved));
        // What no watch tells is asked again as the window comes back: the
        // folders shown on a remote (a server does not say what changed on
        // it, ADR-077), how full each volume is (`App::set_window_focused`).
        subs.push(cx.observe_window_activation(window, |this, window, cx| {
            let active = window.is_window_active();
            this.app.set_window_focused(this.window_id, active);
            if active {
                // The window used last is where commands that name no pane
                // act (ADR-122), whose shape a new window takes.
                this.app.workspace.write().set_active_window(this.window_id);
                // A dialog's window follows the user to the window they
                // went to meanwhile, where they asked it to (ADR-157).
                this.chooser_looked_at(cx);
                crate::finishing::raised(cx, this.window_id);
                // The default for folders, as the system's lists say it.
                crate::finishing::looked_at(cx);
                this.work.borrow().shown_in(Some(window));
                this.remember_session();
                // An accent or a contrast changed while away (macOS).
                crate::desktop_style::read_again(&this.app);
            }
            // Looked at again: what the desktop was told is taken back.
            this.window_activated(active);
        }));
        // A film's frames are sent only while the window is shown: on
        // another workspace or minimized, nothing would draw them
        // (`Shell::media_shown`).
        subs.push(
            cx.observe_window_visibility(window, |this, visibility, _, _| {
                this.media_shown(visibility.is_visible());
            }),
        );
        // The keyboard is never left with nothing to act on. When what had
        // focus leaves the window (a tab or pane closed, a placeholder or a
        // toolbar variant replaced, a dialog giving focus back to something
        // gone), GPUI routes keys from above the shell's root, where no
        // binding and no action handler is: every key, Ctrl+W included,
        // would do nothing until a click. The pane drawn as active takes
        // it. Deferred: GPUI reports the loss while drawing, when moving
        // focus cannot ask for the frame that shows it.
        subs.push(cx.on_focus_lost(window, |_, window, cx| {
            cx.defer_in(window, |this, window, cx| {
                // The Settings dialog, or About, while it is open, over the
                // pane behind it: what it drew last went (a bar closed, a
                // line of news taken back), and the keys it walks stay its.
                let focus = match (&this.settings, &this.about) {
                    (Some(settings), _) => Some(gpui::Focusable::focus_handle(settings, cx)),
                    (None, Some(about)) => Some(about.focus().clone()),
                    (None, None) => this.drawn_focus(),
                };
                if let Some(focus) = focus {
                    window.focus(&focus, cx);
                    cx.notify();
                }
            });
        }));

        // The window's close button closes it: with other windows up, it
        // and its tabs go, Reopen closed tab bringing them back (ADR-122);
        // the last one, what runs goes on without it (ADR-115,
        // `finishing.rs`), once asked whether its tabs are kept, the first
        // time (`leaving.rs`).
        let shell = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            shell
                .update(cx, |shell, cx| shell.close_asking(window, cx))
                .unwrap_or(true)
        });

        // Friendly dates say "Today" and "Yesterday": repaint once when the
        // day changes. One timer per day, not a clock.
        cx.spawn(async move |this, cx| {
            loop {
                let now = skwir_core::locale::now();
                let wait = now
                    .date()
                    .tomorrow()
                    .ok()
                    .and_then(|date| date.to_zoned_datetime(now.time_zone().clone()).ok())
                    .and_then(|midnight| now.duration_until(&midnight).try_into().ok())
                    .unwrap_or(std::time::Duration::from_secs(3600));
                cx.background_executor()
                    .timer(wait + std::time::Duration::from_secs(1))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();

        let pane = app.workspace.read().window(window_id).map_or_else(
            || app.workspace.read().active_id(),
            skwir_core::workspace::WindowTabs::active_pane,
        );
        let map_tiles = std::rc::Rc::new(std::cell::RefCell::new(
            crate::map_tiles::TileStore::new(&app, app.window_waker(window_id)),
        ));
        let mut shell = Shell {
            app,
            window_id,
            inbox: crate::finishing::Inbox::default(),
            pane,
            panes: Vec::new(),
            hidden: HashMap::new(),
            tabs_revision: u64::MAX,
            chosen_pane: None,
            shown_tab: None,
            tab_count: 1,
            holds_tabs: true,
            tab_splits: HashMap::new(),
            tab_labels: crate::tabs::Labels::default(),
            tab_hovered: None,
            presented: None,
            presented_tab: None,
            held_since: None,
            tab_ready: false,
            hold: None,
            settled_due: false,
            holds: 0,
            keys_at: crate::keys_shown::Part::default(),
            keys_by_key: false,
            keys_leaving: None,
            keys_wanted: None,
            key_hints: keymap::Hints::new(keymap.hints),
            keys: Installed {
                stamp: keymap.stamp,
                bound: Arc::new(keymap.bound),
                settings: 0,
                typeahead: keymap.typeahead,
            },
            zoom: DEFAULT_ZOOM,
            row_zoom: crate::views::list::DEFAULT_ROW_ZOOM,
            levels: crate::usage::DEFAULT_LEVELS,
            usage_mode: crate::usage::Mode::default(),
            pins: crate::panel_layout::Pins::default(),
            sidebar: crate::panel_layout::Sidebar::default(),
            sidebar_width: sidebar::DEFAULT_WIDTH,
            folders: None,
            folders_given: None,
            folders_gave: false,
            folders_revealed: None,
            folders_awake: false,
            folders_last: crate::sidebar::FoldersWay::Places,
            folders_followed: None,
            folders_follow: false,
            folders_kept: None,
            folders_walking: false,
            folders_reopen: None,
            folders_reopen_waits: false,
            split_share: SPLIT_SHARE,
            thumbs: ThumbCache::default(),
            icons: IconCache::default(),
            game_art: crate::game_art::GameArt::default(),
            named_icons: crate::icons::NamedIcons::default(),
            type_names: crate::typenames::TypeNames::default(),
            prefs: Preferences::default(),
            unsaved: std::collections::BTreeMap::new(),
            unasked_elsewhere: None,
            elsewhere: false,
            pumped: Vec::new(),
            sidebar_sections: crate::sidebar::Sections::default(),
            arranged_places: std::cell::RefCell::default(),
            roots: crate::sidebar::Roots::default(),
            columns: crate::views::list::PerColumn(
                crate::views::list::COLUMNS
                    .each_ref()
                    .map(|column| column.shown),
            ),
            captions: [false; crate::views::grid::CAPTIONS.len()],
            reading_measure: crate::markdown::measure("comfortable"),
            folder_stand_ins: crate::preview::StandIns::of_names(
                crate::settings::FOLDER_PREVIEW_NAMES_DEFAULT,
            ),
            reading_width_before: None,
            zoom_wheel: crate::reader_scroll::WheelTurn::default(),
            zoom_pinch: crate::reader_scroll::PinchTurn::default(),
            tab_wheel: crate::reader_scroll::WheelTurn::default(),
            column_widths: crate::views::list::default_widths(),
            columns_width: crate::views::columns::COLUMN_W,
            columns_resizing: None,
            edge_start: None,
            edge_pressed: 0.,
            preview: PreviewState::default(),
            player: crate::player::PlayerState::default(),
            palette: None,
            choose: None,
            tag_editor: None,
            tag_colors: crate::tags::TagColors::default(),
            tag_pins: crate::tags::TagPins::default(),
            ringed: None,
            tag_fields: Vec::new(),
            view_buttons: crate::address::ViewButtons::default(),
            bulk: None,
            prompt: None,
            confirm: None,
            menu: None,
            toolbar_menu: None,
            nav_menu: None,
            nav_asked: 0,
            presses: 0,
            dismissed: None,
            held: None,
            sidebar_drawn: 0.,
            sidebar_docked: false,
            title_bar: crate::title_bar::Frame::default(),
            window_press: crate::elements::window_drag::Press::default(),
            #[cfg(target_os = "macos")]
            lights_at: crate::title_bar::LightsAt::default(),
            frame_cards: crate::elements::frame::Cards::default(),
            drawn_raised: None,
            strip_holes: crate::elements::ground::Holes::default(),
            sidebar_holes: crate::elements::ground::Holes::default(),
            more_anchor: crate::elements::popover::PopoverAnchor::default(),
            search_menu: None,
            settings: None,
            settings_subscription: None,
            theme_revision: 0,
            reviews: VecDeque::new(),
            review_focus: None,
            map_tiles,
            map_notes: crate::map_preview::Notes::default(),
            map_views: std::collections::HashSet::new(),
            map_spread: std::collections::HashSet::new(),
            map_drawn: std::collections::HashMap::new(),
            terminal: crate::terminal::TerminalState::new(cx.focus_handle()),
            layout: crate::layout::Layout::default(),
            toasts: crate::toast::ToastState::default(),
            activity: crate::activity::ActivityState::default(),
            undo_history: crate::history::HistoryState::default(),
            work,
            left: false,
            window_active: window.is_window_active(),
            pending: Arc::default(),
            shortcuts: None,
            about: None,
            marquee: None,
            secrets: std::collections::VecDeque::new(),
            secret_shown: None,
            form: None,
            forms: std::collections::VecDeque::new(),
            nudges: crate::shortcuts::Nudges::default(),
            last_find: None,
            sequence: None,
            tallies: Vec::new(),
            tallies_revision: None,
            press_collapse: None,
            files_icon: None,
            reveal: None,
            reveal_asked: 0,
            making: None,
            plans: planning::Plans::default(),
            replaying: HashMap::new(),
            replayed: Vec::new(),
            front_waiting: VecDeque::new(),
            links: crate::links::LinkState::default(),
            stored_session: None,
            placement: crate::session::Placement::of(window, Some(&placed), cx),
            placement_wait: None,
            dialog_dragged: false,
            sidebar_scroll: gpui::ScrollHandle::new(),
            sidebar_keys: crate::sidebar::Keys::new(cx.focus_handle()),
            preview_panel_focus: cx.focus_handle(),
            first_frame: Some(first_frame),
            a11y: false,
            draws_meshes: turns_models(window),
            media_accepts: crate::media::media_accepts(window),
            title: gpui::SharedString::default(),
            chooser: None,
            viewer: None,
            pasting: crate::clipboard::Pasting::default(),
            _subscriptions: subs,
        };
        shell.sync_tabs(window, cx);
        // Its window closed while it opened (a script's `window.close` just
        // after its `window.new`): a shell always has a pane to draw
        // (`ui`), no pane of the core's, and the next `follow_windows`
        // takes it down.
        if shell.panes.is_empty() {
            let none = PaneId(u32::MAX);
            shell.pane = none;
            let ui = shell.make_pane_ui(none, window, cx);
            shell.panes.push(ui);
        }
        shell.restore_session(shape, split, window, cx);
        // The tab it opened for shows its files as it did where it was: what
        // a pane carries stands over the shape this window took from there.
        let panes: Vec<PaneId> = shell.panes.iter().map(|ui| ui.id).collect();
        let mut carried = crate::finishing::take_carried(cx, &panes);
        for ui in &mut shell.panes {
            if let Some(carried) = carried.remove(&ui.id) {
                ui.shows_as(carried);
            }
        }
        // The taskbar's button shows the progress of the window used.
        shell.work.borrow().shown_in(Some(window));
        // A thumbnail this window asked for wakes it alone (`leave` forgets).
        shell
            .app
            .thumbnails
            .wake_asker_with(shell.thumb_asker(), Some(shell.waker()));
        // The plans' ends, followed for its player from the start (ADR-136).
        shell.observe_plans();
        shell
    }

    /// Whether the window has the focus.
    pub(crate) fn is_window_active(&self) -> bool {
        self.window_active
    }

    /// This window's active pane, the one with the keys while it has the
    /// focus (ADR-122).
    pub(crate) fn window_pane(&self) -> PaneId {
        self.window_pane_of(&self.app.workspace.read())
    }

    /// `window_pane`, of the workspace `ws` read.
    pub(crate) fn window_pane_of(&self, ws: &skwir_core::workspace::Workspace) -> PaneId {
        ws.window(self.window_id).map_or_else(
            || ws.active_id(),
            skwir_core::workspace::WindowTabs::active_pane,
        )
    }

    /// Who this window is to the thumbnails: its frames keep its own
    /// requests asked, never another window's (ADR-122).
    pub(crate) fn thumb_asker(&self) -> skwir_core::thumbs::Asker {
        skwir_core::thumbs::Asker(u64::from(self.window_id.0) + 1)
    }

    /// What wakes this window alone, for what it shows alone (its preview,
    /// its player, its terminal, its readers): the others do not draw
    /// (ADR-122, `finishing::woken`).
    pub(crate) fn waker(&self) -> skwir_core::location::Waker {
        self.app.window_waker(self.window_id)
    }

    /// Put the window back the way it was left: the same view, the same
    /// split (unless `split` is false: tabs that came back bring their own),
    /// the same panels. The view waits for `sync_views`, which is what
    /// decides which views this build and its plugins actually have.
    fn restore_session(
        &mut self,
        kept: Option<crate::session::Session>,
        split: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Quick filters turned on in Settings, before each pane had its own.
        let former = crate::session::former_quick_filters(&self.app);
        if former.is_some() {
            self.save_settings_later();
        }
        let Some(session) = kept else {
            for pane in &mut self.panes {
                pane.quick_filters_on = former == Some(true);
            }
            self.stored_session = Some(self.session());
            self.keep_shape();
            return;
        };
        if session.zoom > 0 {
            self.zoom = session.zoom;
        }
        if session.row_zoom > 0 {
            self.row_zoom = session.row_zoom;
        }
        if session.levels > 0 {
            self.levels = session.levels.min(crate::usage::MAX_LEVELS);
        }
        self.usage_mode = session.usage_mode;
        self.pins = session.pins;
        self.sidebar.hidden = session.sidebar_hidden;
        self.sidebar_sections = session.sidebar_sections;
        // The folders (ADR-155, 8): the roots chosen for a section; what
        // was open, opened again as a start allows, once the first frame is
        // drawn.
        self.app
            .choose_roots(self.window_id, session.folders_roots.clone());
        // The way F7 brings back: never Not shown, so F7 shows them.
        let last = crate::sidebar::FoldersWay::named(session.folders_last.as_deref());
        if last != crate::sidebar::FoldersWay::Off {
            self.folders_last = last;
        }
        let open = skwir_core::roots::Unfolded {
            folders: session
                .folders_under
                .iter()
                .map(|f| (f.folder.0.clone(), f.under.clone()))
                .collect(),
            roots: session.folders_roots_open.clone(),
        };
        if !open.folders.is_empty() || !open.roots.is_empty() {
            self.folders_reopen = Some(open);
        }
        if session.sidebar_width > 0. {
            self.sidebar_width = session.sidebar_width;
        }
        if session.split_share > 0. && session.split_share < 1. {
            self.split_share = session.split_share;
        }
        self.preview.preview_on = session.preview;
        self.preview.properties_on = session.properties_on;
        if session.preview_width > 0. {
            self.preview.width = session.preview_width;
        }
        if session.preview_height > 0. {
            self.preview.height = Some(session.preview_height);
        }
        self.layout.panes = session.panes;
        self.layout.preview = session.preview_at;
        self.layout.member = session.member_at;
        let dragged = |share: f32| (share > 0. && share < 1.).then_some(share);
        if let Some(share) = dragged(session.members_height_share) {
            self.preview.members_share.above = share;
        }
        if let Some(share) = dragged(session.members_width_share) {
            self.preview.members_share.beside = share;
        }
        if let Some(share) = dragged(session.properties_height_share) {
            self.preview.properties_share.above = share;
        }
        if let Some(share) = dragged(session.properties_width_share) {
            self.preview.properties_share.beside = share;
        }
        self.preview.properties_folds = session.properties_folds;
        self.preview.source_types = session.source_types;
        self.preview.turned_types = session.turned_types;
        self.preview.folder_way = session.folder_way;
        self.layout.split = session.split_panes;
        if session.player_height > 0. {
            self.player.height = session.player_height;
        }
        // What the panes show above and under their files, as the active
        // one showed it; a pane made later takes the active one's.
        let date = timeline::DATES
            .iter()
            .position(|word| *word == session.timeline_date)
            .unwrap_or(0);
        for pane in &mut self.panes {
            pane.quick_filters_on = session.quick_filters || former == Some(true);
            pane.timeline.open = session.timeline;
            if session.timeline_size {
                pane.timeline.measure = timeline::Measure::Size;
            }
            pane.timeline.date = date;
        }
        // Its shell starts on a worker at the first sync.
        self.terminal.open = session.terminal && self.app.terminals.provider().is_some();
        if session.terminal_height > 0. {
            self.terminal.height = Some(session.terminal_height);
        }
        for column in &crate::views::list::COLUMNS {
            if let Some(width) = session.column_widths.get(column.key) {
                self.column_widths[column.detail] = crate::views::list::clamp_width(*width);
            }
        }
        if session.columns_width > 0. {
            self.columns_width = crate::views::columns::clamp_width(session.columns_width);
        }
        // Restored tabs bring their own splits. One made here starts even:
        // the remembered share is put back after it.
        if split
            && session.split
            && !self.is_split()
            && self.app.workspace.read().window(self.window_id).is_some()
        {
            let (split, share) = (self.layout.split, self.split_share);
            self.open_split(window, cx);
            self.layout.split = split;
            self.split_share = share;
        }
        // The views this build and its plugins have were instantiated with
        // the panes; a remembered one that is gone leaves the first view.
        for pane in &mut self.panes {
            if let Some(known) = pane.views.keys().find(|k| ***k == *session.view).copied() {
                pane.view_id = known;
            }
        }
        self.stored_session = Some(self.session());
        self.keep_shape();
    }

    /// The window moved or was resized: where it is now, remembered once it
    /// stays half a second, not at each step of a drag; a dialog's, the size
    /// the user dragged it to, else the size it had while tiled
    /// (`Placement::of_dialog`, ADR-144, 4), and a viewer's alike, which
    /// floats where windows tile, its size kept apart (ADR-151, 3).
    fn window_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.placement = if self.chooser.is_some() || self.viewer.is_some() {
            self.dialog_dragged |= window.is_being_resized();
            crate::session::Placement::of_dialog(window, &self.placement, self.dialog_dragged, cx)
        } else {
            crate::session::Placement::of(window, Some(&self.placement), cx)
        };
        self.remember_placement_later(window, cx);
    }

    /// Remember where the window is once it stays half a second
    /// (`window_moved`). A dialog's drag held still goes on: its end, which
    /// may change no size and so tell nothing, is looked for every half
    /// second until it comes, and what comes after is the compositor's
    /// again (`dialog_dragged`).
    fn remember_placement_later(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.placement_wait = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(500))
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let dragging = this.dialog_dragged && window.is_being_resized();
                this.dialog_dragged = dragging;
                this.remember_session();
                // No wake records it: moving a window wakes nothing.
                crate::finishing::record_windows(cx);
                if dragging {
                    this.remember_placement_later(window, cx);
                }
            });
        }));
    }

    /// The shape this window starts with, kept with its tabs from the
    /// start (ADR-122): remembered even if it never changes.
    fn keep_shape(&self) {
        if let Some(session) = &self.stored_session
            && let Ok(value) = crate::session::shape_value(&self.app, session)
        {
            self.app
                .workspace
                .write()
                .set_shape(self.window_id, Some(value));
        }
    }

    pub(crate) fn make_pane_ui(
        &self,
        id: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PaneUi {
        let address = cx.new(|cx| {
            let mut input = TextInput::new(
                words!(
                    shell_address_placeholder = "Path, query:… or location",
                    note = "What the address field shows while it is empty; query: is a word of \
                            the search language, as typed."
                ),
                cx,
            );
            input.set_label(words!(
                shell_address = "Address",
                note = "What a screen reader calls the address field."
            ));
            input
        });
        let sub = cx.subscribe_in(
            &address,
            window,
            move |this, _, ev: &InputEvent, window, cx| match ev {
                // What the field does is the omnibox's (`omnibox.rs`).
                InputEvent::Submit => {
                    this.activate_pane(id, cx);
                    this.omnibox_submit(false, false, window, cx);
                }
                InputEvent::Cancel => {
                    this.activate_pane(id, cx);
                    this.omnibox_cancel(window, cx);
                }
                InputEvent::Changed => {
                    this.activate_pane(id, cx);
                    this.omnibox_changed(window, cx);
                }
            },
        );
        let hint = cx.subscribe(&address, move |this, _, _: &crate::input::HintTaken, cx| {
            this.activate_pane(id, cx);
            this.omnibox_take_rest(cx);
        });
        // Backspace or Left before the text: the scope's (`omnibox.rs`).
        let start = cx.subscribe_in(
            &address,
            window,
            move |this, _, at: &crate::input::AtStart, window, cx| {
                this.activate_pane(id, cx);
                this.omnibox_at_start(*at, window, cx);
            },
        );
        // The field let go of while typed in (a click elsewhere, Tab, F6):
        // what it shows stays, as Enter keeps it, and nothing waits to
        // show (`omnibox_left`). The window put behind another keeps it.
        let left =
            crate::input::TextInput::on_left(&address, window, cx, move |this, window, cx| {
                if window.is_window_active() {
                    this.omnibox_left(id, cx);
                }
            });
        // Read the revision before the descriptors: a registration landing
        // between the two reads is then picked up by the next sync_views.
        let views_revision = self.app.registry.views.revision();
        let mut views = HashMap::new();
        let mut view_registrations = HashMap::new();
        view::reconcile(
            &mut views,
            &mut view_registrations,
            &self.app.registry.views.all(),
        );
        PaneUi {
            scroll_once_shown: false,
            id,
            focus: cx.focus_handle(),
            address,
            address_shown: String::new(),
            list: ListState::default(),
            view_registrations,
            views_revision,
            views,
            view_id: view::FIRST,
            own_view: None,
            viewed: PlaceView::default(),
            own_under_lens: None,
            usage: UsageState::default(),
            loading: crate::loading::State::default(),
            omni: None,
            card_rows: crate::omnibox::Listed::default(),
            weight: crate::weight::Weight::default(),
            quick_filters: crate::quick_filters::QuickFilters::default(),
            quick_filters_on: false,
            timeline: TimelineState::default(),
            chips: crate::search_bar::Chips::default(),
            filters: crate::search_bar::Filters::default(),
            place: crate::trail::Shown::default(),
            trail_shown: std::rc::Rc::default(),
            placeholder_focus: cx.focus_handle(),
            returning: true,
            anchor: None,
            warm: Vec::new(),
            _sub: (sub, hint, start, left),
        }
    }

    // ------------------------------------------------------------ layout

    // ------------------------------------------------------------ panes

    /// The UI of the pane commands act on: one of the tab shown, or of the
    /// tab left while it is still drawn (its views lay out after `render`).
    pub fn ui(&self) -> &PaneUi {
        self.panes
            .iter()
            .chain(self.presented.iter().flatten())
            .chain(self.folders.iter())
            .find(|p| p.id == self.pane)
            .or_else(|| self.panes.first())
            .expect("at least one pane")
    }

    /// Where the sidebar toggle and More are this frame (`address::corner`),
    /// Split, Properties and Preview in mirror: the sidebar's header while it is
    /// drawn, else the start of the row beside it, the tab strip while it
    /// shows, else the first pane's (left, or top). Under a sidebar over the
    /// files the row keeps their room, and nothing in it moves as the
    /// sidebar comes and goes (`corner_covered`); a screen reader is told
    /// of each button once, so while one listens the row has none.
    pub fn corner_at(&self) -> CornerAt {
        if self.sidebar_drawn > 0. && (self.sidebar_docked || self.a11y) {
            return CornerAt::Sidebar;
        }
        if self.strip_shown() {
            return CornerAt::Strip;
        }
        self.panes
            .first()
            .map_or(CornerAt::Strip, |p| CornerAt::Pane(p.id))
    }

    /// Where Split, Properties and Preview are this frame, the sidebar's toggle and
    /// More in mirror (`corner_at`): the panel's own bar while it is open at the
    /// right, else the right end of the tab strip while it shows, else the
    /// end of the row of the pane at the window's right (the top one when
    /// the split is stacked). Under a panel over the files, as `corner_at`.
    pub fn toggles_at(&self) -> TogglesAt {
        if self.preview.panel_open()
            && !self.layout.bottom()
            && (self.a11y || !self.toggles_covered())
        {
            return TogglesAt::Preview;
        }
        if self.strip_shown() {
            return TogglesAt::Strip;
        }
        let pane = if self.layout.stacked() {
            self.panes.first()
        } else {
            self.panes.last()
        };
        pane.map_or(TogglesAt::Strip, |p| TogglesAt::Pane(p.id))
    }

    /// Whether the row `corner_at` names is under the sidebar, whose header
    /// has its buttons: it keeps their room, and draws none.
    pub(crate) fn corner_covered(&self) -> bool {
        self.sidebar_drawn > 0. && !self.sidebar_docked
    }

    /// The same of the row `toggles_at` names, and the panel at the right.
    pub(crate) fn toggles_covered(&self) -> bool {
        self.preview_floats() && !self.layout.bottom()
    }

    /// Whether the tabs are listed: two tabs or more, or one asked for
    /// (`ui.single_tab`). Read from what `sync_tabs` followed, never the
    /// workspace: a row asks this under the workspace's read guard, and a
    /// second read behind a waiting writer would never be granted
    /// (`parking_lot` locks are fair).
    pub fn tabs_listed(&self) -> bool {
        // A window of one tab (a dialog's) has none to list (ADR-144, 2).
        self.holds_tabs && (self.prefs.single_tab || self.tab_count > 1)
    }

    /// Whether the sidebar lists the tabs, as its first group, when it is
    /// drawn (`ui.tabs_at`).
    pub fn sidebar_lists_tabs(&self) -> bool {
        self.prefs.tabs_in_sidebar && self.tabs_listed()
    }

    /// Whether the tab strip shows: the tabs are listed, and not by the
    /// sidebar drawn this frame. A sidebar put away, or a window too narrow
    /// for it, gives them the strip back, so the tabs are always in sight;
    /// one over the files leaves them there.
    pub fn strip_shown(&self) -> bool {
        self.tabs_listed() && !(self.sidebar_lists_tabs() && self.sidebar_docked)
    }

    /// The UI of pane `id` where this window presents it: of the tab
    /// shown, or of the tab left while it is still drawn; `None` for one of
    /// a tab not shown (`hidden`), another window's, or one gone. Never
    /// another pane's, as `ui` falls back to for a stale active pane.
    pub fn presented_ui(&self, id: PaneId) -> Option<&PaneUi> {
        self.panes
            .iter()
            .chain(self.presented.iter().flatten())
            .chain(self.folders.iter())
            .find(|p| p.id == id)
    }

    /// Wake the Folders pane (ADR-155, 1), made the first time, and its UI
    /// with it: the Tree view of the window's roots, drawn in the sidebar.
    pub(crate) fn wake_folders(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        let pane = match self.app.show_folders(self.window_id, true) {
            Ok(pane) => pane,
            Err(error) => {
                tracing::warn!("cannot show the folders: {error:#}");
                return None;
            }
        };
        self.folders_awake = true;
        if self.folders.is_none() {
            let mut ui = self.make_pane_ui(pane, window, cx);
            ui.view_id = crate::view::TREE;
            self.folders = Some(ui);
            // What the files show, revealed once it shows.
            self.folders_follow = true;
        }
        Some(pane)
    }

    /// Unfold the place of `key` in the sidebar, or fold it (ADR-155, 2):
    /// the Folders pane made for it the first time.
    pub(crate) fn unfold_place(
        &mut self,
        key: &str,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = self.app.unfold_place(self.window_id, key, open) {
            tracing::warn!("cannot unfold {key}: {error:#}");
            return;
        }
        self.wake_folders(window, cx);
        // Unfolded, it shows the folder the files show, if it holds it.
        self.folders_follow |= open;
        cx.notify();
    }

    /// Open again what the Folders pane had open (ADR-154, 10): at once on
    /// the mounts holding Home and the folder the files show, on every one
    /// mounted with `ui.folders_reopen_everywhere`, the rest once the user
    /// opens a folder above it; each under the root it was under (ADR-155,
    /// 8).
    fn reopen_folders(
        &mut self,
        open: skwir_core::roots::Unfolded,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if open.folders.is_empty() && open.roots.is_empty() {
            return;
        }
        // Off, it waits for them to show (`sync_folders`), kept with the
        // window's shape meanwhile.
        if self.prefs.folders == crate::sidebar::FoldersWay::Off {
            self.folders_reopen = Some(open);
            self.folders_reopen_waits = true;
            return;
        }
        // The roots under the places, as the sidebar gives them, before
        // what was open under them is looked for.
        self.give_folders_roots();
        if self.wake_folders(window, cx).is_none() {
            return;
        }
        let home = skwir_core::os_path::home();
        let shown = {
            let ws = self.app.workspace.read();
            ws.pane(self.window_pane_of(&ws))
                .and_then(|p| p.shown().and_then(skwir_core::Location::path))
        };
        let everywhere = self
            .app
            .settings
            .get::<bool>(crate::settings::FOLDERS_EVERYWHERE_KEY)
            .unwrap_or(false);
        self.app.restore_folders(
            self.window_id,
            open,
            home.as_deref(),
            shown.as_deref(),
            everywhere,
        );
    }

    /// `ui.toggle_folders` (ADR-155, 1): with `way`, the folders shown that
    /// way; with `follow`, Expand to the Folder Shown; with neither (F7),
    /// put away, or shown again the way they were.
    pub fn toggle_folders(
        &mut self,
        way: Option<&str>,
        follow: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        use crate::sidebar::FoldersWay;
        let mut changes = Vec::new();
        if let Some(on) = follow {
            changes.push((
                crate::settings::FOLDERS_FOLLOW_KEY.to_owned(),
                on.to_string(),
            ));
        }
        let to = match (way, follow) {
            (Some(way), _) => Some(FoldersWay::named(Some(way))),
            (None, Some(_)) => None,
            (None, None) => Some(match self.prefs.folders {
                FoldersWay::Off => self.folders_last,
                _ => FoldersWay::Off,
            }),
        };
        if let Some(to) = to {
            if self.prefs.folders != FoldersWay::Off {
                self.folders_last = self.prefs.folders;
            }
            changes.push((
                crate::settings::FOLDERS_KEY.to_owned(),
                to.as_str().to_owned(),
            ));
            self.remember_session();
        }
        crate::settings::remember_all(self, changes, cx);
        cx.notify();
    }

    /// The places the sidebar draws that unfold (ADR-155, 2), given as the
    /// Folders pane's roots while the folders unfold under them; none while
    /// they are a section of their own. Given again only as they change.
    fn give_folders_roots(&mut self) {
        let given = (self.prefs.folders == crate::sidebar::FoldersWay::Places)
            .then(|| self.unfolding_places());
        if !self.folders_gave || self.folders_given != given {
            self.app.give_roots(self.window_id, given.clone());
            self.folders_given = given;
            self.folders_gave = true;
        }
    }

    /// What the folders in the sidebar need at each sync (ADR-155): the
    /// roots given, the pane awake while the folders and the sidebar show,
    /// the folder the files show revealed once they show another, the
    /// window's shape kept as what is open changes.
    fn sync_folders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::sidebar::FoldersWay;
        let way = self.prefs.folders;
        // Shown at last, what a start left while they were off opens.
        if way != FoldersWay::Off
            && self.folders_reopen_waits
            && let Some(open) = self.folders_reopen.take()
        {
            self.folders_reopen_waits = false;
            self.reopen_folders(open, window, cx);
        }
        self.give_folders_roots();
        let awake = way != FoldersWay::Off && self.sidebar_shown(window);
        // A section shows its roots at once; under the places, a pane is
        // made only once a place unfolds.
        if awake && (self.folders.is_some() || way == FoldersWay::Section) {
            if !self.folders_awake {
                self.wake_folders(window, cx);
            }
        } else if self.folders_awake {
            self.folders_awake = false;
            if let Err(error) = self.app.show_folders(self.window_id, false) {
                tracing::warn!("cannot put the folders away: {error:#}");
            }
            if self
                .folders
                .as_ref()
                .is_some_and(|f| f.focus.is_focused(window))
            {
                window.focus(&self.ui().focus, cx);
            }
        }
        // Not before the first frame is drawn (`folders_reopen`).
        if !self.folders_awake || self.folders_reopen.is_some() {
            return;
        }
        let Some(folders) = self.folders_id() else {
            return;
        };
        let (shown, hidden, hidden_here, kept) = {
            let ws = self.app.workspace.read();
            let files = ws.pane(self.window_pane_of(&ws));
            let here = ws.pane(folders);
            (
                files.and_then(|p| p.location().cloned()),
                files.is_some_and(|p| p.sort.show_hidden),
                here.is_some_and(|p| p.sort.show_hidden),
                here.map(skwir_core::workspace::Pane::expanded_version).zip(
                    ws.window(self.window_id)
                        .map(|w| w.folders_choice().clone()),
                ),
            )
        };
        // What it has open and the roots chosen, kept with the window's
        // shape as they change (a command's, the tree's, a walk's).
        if kept.is_some() && kept != self.folders_kept {
            self.folders_kept = kept;
            self.remember_session();
        }
        // Hidden folders show as the files show hidden files (ADR-154, 5).
        if hidden != hidden_here {
            self.app.set_hidden_shown(folders, hidden);
        }
        // The files went elsewhere by another way (a click in them, Back,
        // the address): the tree's next move is a step of their history of
        // its own, not one with the move before (ADR-154, 7).
        let elsewhere = match (&self.folders_followed, &shown) {
            (Some(followed), Some(shown)) => !followed.same_place(shown),
            _ => true,
        };
        if elsewhere {
            self.folders_walking = false;
        }
        if !self.folders_follow && self.folders_followed == shown {
            return;
        }
        self.folders_follow = false;
        self.folders_followed.clone_from(&shown);
        let folder = shown.and_then(|location| location.path());
        // Under the places, under a place unfolded alone, unless the user
        // asked otherwise (ADR-155, 7); in a section, wherever it is.
        let under = if way == FoldersWay::Places && !self.prefs.folders_follow {
            skwir_core::workspace::Under::Open
        } else {
            skwir_core::workspace::Under::Any
        };
        self.app
            .reveal_in_folders(self.window_id, folder.as_deref(), under);
    }

    /// Whether the folders show in the sidebar, their pane made and awake.
    pub fn folders_shown(&self) -> bool {
        self.folders_awake && self.folders.is_some()
    }

    /// The Folders pane (ADR-154), once it was shown.
    pub fn folders_id(&self) -> Option<PaneId> {
        self.folders.as_ref().map(|f| f.id)
    }

    /// Whether `pane` is the window's Folders pane (ADR-154).
    pub fn is_folders(&self, pane: PaneId) -> bool {
        self.folders_id() == Some(pane)
    }

    /// The Folders pane, while it has the keyboard: what is asked from it
    /// names it (ADR-154, 2).
    pub fn folders_keys(&self, window: &Window) -> Option<PaneId> {
        self.folders
            .as_ref()
            .filter(|f| self.folders_shown() && f.focus.is_focused(window))
            .map(|f| f.id)
    }

    /// The UI of pane `id`, wherever it is: drawn, held, or dormant.
    pub fn pane_ui_mut(&mut self, id: PaneId) -> Option<&mut PaneUi> {
        self.panes
            .iter_mut()
            .chain(self.presented.iter_mut().flatten())
            .chain(self.folders.iter_mut())
            .find(|p| p.id == id)
            .or_else(|| self.hidden.get_mut(&id))
    }

    pub fn ui_mut(&mut self) -> &mut PaneUi {
        let pane = self.pane;
        if !self.panes.iter().any(|p| p.id == pane)
            && let Some(ui) = self
                .presented
                .iter_mut()
                .flatten()
                .chain(self.folders.iter_mut())
                .find(|p| p.id == pane)
        {
            return ui;
        }
        let ix = self.panes.iter().position(|p| p.id == pane).unwrap_or(0);
        &mut self.panes[ix]
    }

    /// Run `f` with `pane` as the pane commands act on (processors run at
    /// layout time, after `render_pane` restored the active pane). `None`,
    /// nothing run, for a pane this window does not present
    /// (`presented_ui`): one of a tab not shown, another window's, one
    /// gone. What `f` reads as the pane's (`ui`, a view) is never another
    /// pane's.
    pub fn with_pane<R>(&mut self, pane: PaneId, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        self.presented_ui(pane)?;
        let saved = self.pane;
        let chose = self.chosen_pane.replace(pane);
        self.pane = pane;
        let r = f(self);
        self.pane = saved;
        self.chosen_pane = chose;
        Some(r)
    }

    /// Where the parts of the chrome around the panes (the strip's, the
    /// sidebar's) leave holes in its ground: in the frame as cards, which is
    /// their ground there, else in the area's own (`area`).
    pub(crate) fn chrome_holes(
        &self,
        theme: &Theme,
        area: &crate::elements::ground::Holes,
    ) -> crate::elements::ground::Holes {
        if theme.cards {
            self.frame_cards.holes().clone()
        } else {
            area.clone()
        }
    }

    /// Whether the pane drawn is lowered: as cards, a split's pane commands
    /// do not act on, its grounds a step down (`Theme::files_ground`).
    pub(crate) fn lowered(&self) -> bool {
        self.drawn_raised == Some(false)
    }

    pub fn is_split(&self) -> bool {
        self.panes.len() > 1
    }

    /// The other pane when split.
    pub fn other_pane(&self) -> Option<PaneId> {
        self.panes.iter().map(|p| p.id).find(|id| *id != self.pane)
    }

    /// Run `work` on a scheduler worker (it may block: a stat, a plugin
    /// reading files) and hand its result to `then` on the UI thread. The
    /// one way the shell waits for something without blocking a frame;
    /// `then` decides whether the answer is still wanted.
    ///
    /// The work says what it reads (`fs::reach::Reads`, ADR-077): the
    /// scheduler runs it in that remote's lane, a link on the way followed
    /// (`~/tablet/a.jpg`), so a server that stopped answering holds only
    /// its own. What a pane shows reads [`Shell::pane_reads`]; an entry,
    /// `Reads::entry` or its reference; a path alone (a drop's, the
    /// clipboard's, a name typed), `Reads::path`; `Reads::Nothing` is for
    /// work that reads nothing a remote holds. Every caller says, so none
    /// forgets.
    pub fn off_thread<T: Send + 'static>(
        &self,
        reads: impl Into<Reads>,
        label: &'static str,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut Shell, T, &mut Window, &mut Context<Shell>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cancel = self.app.lifetime().child();
        self.off_thread_until(reads, label, cancel, work, then, window, cx);
    }

    /// [`Shell::off_thread`], the job stopped by `cancel`: not begun once
    /// it is cancelled, and what it calls asks
    /// `scheduler::job_cancelled` to stop early. Work that ends cancelled
    /// hands `then` nothing: what it read stopping short (an empty folder)
    /// is no answer. Work for a pane is stopped with what it shows
    /// (`Shell::pane_lifetime`).
    #[allow(clippy::too_many_arguments)] // reason: the token beside off_thread's own
    pub fn off_thread_until<T: Send + 'static>(
        &self,
        reads: impl Into<Reads>,
        label: &'static str,
        cancel: skwir_core::CancelToken,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut Shell, T, &mut Window, &mut Context<Shell>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (tx, rx) = flume::bounded(1);
        let stopped = cancel.clone();
        self.app.scheduler.spawn_reading(
            reads.into(),
            skwir_core::scheduler::Priority::Visible,
            label,
            cancel,
            move || {
                let answer = work();
                if !stopped.is_cancelled() {
                    let _ = tx.send(answer);
                }
            },
        );
        Self::then_answered(rx, then, window, cx);
    }

    /// Hand what a job off the window's thread answers on `rx` to `then`,
    /// on the window's thread; nothing where it ends unanswered.
    fn then_answered<T: Send + 'static>(
        rx: flume::Receiver<T>,
        then: impl FnOnce(&mut Shell, T, &mut Window, &mut Context<Shell>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(result) = rx.recv_async().await {
                this.update_in(cx, |shell, window, cx| then(shell, result, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// What work asked for `pane` ends with: a token that its navigation,
    /// Back and closing cancel (`Pane::location_lifetime`), and the
    /// location it shows now, which an answer compares with what it shows
    /// by then. The app's lifetime for a pane gone.
    pub fn pane_lifetime(&self, pane: PaneId) -> (skwir_core::CancelToken, Option<Location>) {
        let ws = self.app.workspace.read();
        match ws.pane(pane) {
            Some(p) => (p.location_lifetime(), p.location().cloned()),
            None => (self.app.lifetime().child(), None),
        }
    }

    /// What work reading what `pane` shows reads (`App::pane_reads`): its
    /// folder's lane as its listing found it, a link on the way followed;
    /// else its folder, or the one holding its selection (a search, the
    /// shelf), named where the work is queued.
    pub fn pane_reads(&self, pane: PaneId) -> Reads {
        self.app.pane_reads(pane)
    }

    /// Show `path` in `pane`: navigate to the folder that holds it and select
    /// the file itself once the listing reaches it. A directory is simply
    /// opened. Whether it is a directory, or there at all, is asked on a
    /// worker (the disk may be asleep); a path that is gone is reported.
    /// Returns false only for a path that cannot name a file (no parent).
    pub fn reveal_path(
        &mut self,
        pane: PaneId,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.reveal_path_at(pane, path, crate::links::RevealAt::default(), window, cx)
    }

    /// `reveal_path`, in a tab of its own when `at` says so (the pane it
    /// opens from gives it its sort), and where its preview shows it.
    pub fn reveal_path_at(
        &mut self,
        pane: PaneId,
        path: &std::path::Path,
        at: crate::links::RevealAt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if path.parent().is_none() && !path.has_root() {
            return false;
        }
        self.reveal_asked += 1;
        let asked = self.reveal_asked;
        let target = path.to_path_buf();
        let from = at.from.clone();
        // Asked for the pane as it is: shown elsewhere since, it is left.
        let (cancel, shown) = self.pane_lifetime(pane);
        self.off_thread_until(
            Reads::path(&target),
            "reveal-stat",
            cancel,
            move || {
                let here = from
                    .as_deref()
                    .is_none_or(|from| skwir_core::fs::volume::Here::now().holds(&target, from));
                let is_dir = here.then(|| std::fs::metadata(&target).map(|m| m.is_dir()));
                (target, is_dir)
            },
            move |this, (path, is_dir), window, cx| {
                if this.reveal_asked != asked || this.app.pane_location(pane) != shown {
                    return;
                }
                let Some(is_dir) = is_dir else {
                    this.set_status(
                        words!(
                            shell_reveal_not_here = "Skwir follows no link to another machine or \
                                                     a drive not mounted yet"
                        ),
                        true,
                        cx,
                    );
                    return;
                };
                let found = match is_dir {
                    Ok(true) => Some((path.clone(), None)),
                    Ok(false) => path
                        .parent()
                        .zip(path.file_name())
                        .map(|(parent, name)| (parent.to_path_buf(), Some(name.to_owned()))),
                    Err(_) => None,
                };
                let Some((folder, name)) = found else {
                    this.set_status(
                        words!(
                            shell_reveal_gone = "{ $name } is not there",
                            name = Name::of(&path),
                            note = "Said where a link asked to show a file that is gone."
                        ),
                        true,
                        cx,
                    );
                    return;
                };
                // A viewer has no tabs (ADR-151, 5): a link asked for one
                // (Shift+click, a capital label) shows in the viewer itself.
                let pane = if at.tab && this.viewer.is_none() {
                    let location = skwir_core::Location::from_path(&folder);
                    match this.app.new_tab(Some(pane), Some(location), true) {
                        Ok((_, opened)) => opened,
                        Err(error) => {
                            this.set_status(Words::of_error(error), true, cx);
                            return;
                        }
                    }
                } else {
                    this.activate_pane(pane, cx);
                    // A file beside the one shown: selected where it is, the
                    // folder not listed again, a step for Back all the same.
                    let here = this.app.pane_location(pane)
                        == Some(skwir_core::Location::from_path(&folder));
                    if here {
                        if let Err(error) = this.app.step_here(pane) {
                            this.set_status(Words::of_error(error), true, cx);
                            return;
                        }
                    } else {
                        // The user's own click carried out, not a command the
                        // window offers its keys and scripts: a viewer offers
                        // no `navigate` (ADR-151, 5), and its links to another
                        // folder went nowhere (issue #31).
                        this.carry_out(
                            "navigate",
                            serde_json::json!({ "location": PathArg::from(folder), "pane": pane }),
                            window,
                            cx,
                        );
                    }
                    pane
                };
                if let (Some(mark), true) = (at.mark.clone(), name.is_some()) {
                    this.wait_for_mark(pane, path.clone(), mark, cx);
                }
                match name {
                    Some(name) => this.wait_reveal(Reveal::new(pane, vec![name])),
                    None => this.reveal = None,
                }
                cx.notify();
            },
            window,
            cx,
        );
        true
    }

    /// Whether a file is about to be selected in `pane`: a link's, a plan's
    /// (`reveal`), waiting for its folder to be listed. What `pane` shows
    /// until then is not what it is going to show (`preview::Target`).
    /// Once it selected those listed so far, the selection is what it shows,
    /// the others coming or not.
    pub(crate) fn selects_soon(&self, pane: PaneId) -> bool {
        self.reveal
            .as_ref()
            .is_some_and(|reveal| reveal.selects_soon(pane))
    }

    /// Select what `reveal_path` or a plan's end is waiting for, as the
    /// listing has it: those listed so far, then all once all are, unless
    /// something else was selected in between.
    fn take_reveal(&mut self, cx: &mut Context<Self>) {
        let Some(pane) = self.reveal.as_ref().map(|reveal| reveal.pane) else {
            return;
        };
        // Its tab not shown, or its folder held back whole (ADR-120): it
        // waits, that time not counted, and looks once its tab shows again.
        // Its pane in no tab of this window, its location left, its time
        // over: it goes, never acting late.
        let presented = self.presented_ui(pane).is_some();
        let kept = presented || self.hidden.contains_key(&pane);
        let held = self
            .app
            .workspace
            .read()
            .pane(pane)
            .is_none_or(|p| p.listing.is_held());
        let due = match self.reveal.as_mut() {
            Some(reveal) if kept => reveal.due(presented && !held, Instant::now()),
            _ => Due::Goes,
        };
        match due {
            Due::Looks => {}
            Due::Waits => return,
            Due::Goes => {
                self.reveal = None;
                return;
            }
        }
        let Some(reveal) = self.reveal.as_ref() else {
            return;
        };
        if reveal.how != Revealing::Select {
            return self.take_renamed(cx);
        }
        let (found, looked) = {
            let ws = self.app.workspace.read();
            let Some(pane) = ws.pane(reveal.pane) else {
                return;
            };
            if reveal
                .selected
                .is_some_and(|ours| ours != pane.selection.chosen())
            {
                self.reveal = None;
                return;
            }
            // A folder held back whole (ADR-120) shows nothing to scroll
            // to yet: looked at once it shows what it holds.
            if pane.listing.is_held() {
                return;
            }
            let names = (pane.listing.id(), pane.listing.names_version());
            let found = (reveal.looked != Some(names)).then(|| {
                // The listing walked once, however many are looked for.
                let wanted: std::collections::HashSet<&std::ffi::OsStr> = reveal
                    .names
                    .iter()
                    .map(std::ffi::OsString::as_os_str)
                    .collect();
                let listed: HashMap<&std::ffi::OsStr, (skwir_core::EntryId, bool)> = pane
                    .listing
                    .iter()
                    .filter(|entry| wanted.contains(entry.name.as_os_str()))
                    .map(|entry| (entry.name.as_os_str(), (entry.id, entry.is_hidden())))
                    .collect();
                let hidden = reveal
                    .names
                    .iter()
                    .find(|name| {
                        listed
                            .get(name.as_os_str())
                            .is_some_and(|(_, hidden)| *hidden)
                    })
                    .filter(|_| !pane.sort.show_hidden)
                    .map(|name| name.to_string_lossy().into_owned());
                let ids: Vec<skwir_core::EntryId> = reveal
                    .names
                    .iter()
                    .filter_map(|name| listed.get(name.as_os_str()).map(|(id, _)| *id))
                    .collect();
                (ids, hidden)
            });
            (found, names)
        };
        let Some((ids, hidden)) = found.filter(|(ids, _)| !ids.is_empty()) else {
            if reveal.until < Instant::now() {
                self.reveal = None;
            } else if let Some(reveal) = self.reveal.as_mut() {
                reveal.looked = Some(looked);
            }
            return;
        };
        let (pane, made) = (reveal.pane, reveal.plan.is_some());
        let whole = ids.len() >= reveal.names.len();
        let selected = {
            let mut ws = self.app.workspace.write();
            ws.pane_mut(pane).map(|pane| {
                // What a plan put is selected as no choice: the next plan's
                // end selects its own in turn. A link followed is chosen.
                if made {
                    pane.select_made(&ids);
                } else {
                    pane.select_revealed(&ids);
                }
                pane.selection.chosen()
            })
        };
        // The answer it joins, read before a reveal done lets go of it.
        let answer = self.reveal.as_ref().and_then(|reveal| reveal.answer);
        match self.reveal.as_mut() {
            Some(reveal) if !whole && reveal.until >= Instant::now() => {
                reveal.looked = Some(looked);
                reveal.selected = selected;
            }
            _ => self.reveal = None,
        }
        if let Some(name) = hidden {
            let joined = self.say_with(answer, hidden_shown(name), cx);
            if let Some(reveal) = self.reveal.as_mut() {
                reveal.answer = joined.or(reveal.answer);
            }
        }
        // Brought into view: now, or once the files of the folder left, drawn
        // until the window changes as one (ADR-163), give way to its own.
        self.with_pane(pane, |shell| {
            if shell.ui().list.holding() {
                shell.ui_mut().scroll_once_shown = true;
            } else if let Some(index) = shell.cursor_index() {
                shell.with_view(|view, _| view.scroll_to(index));
            }
        });
        cx.notify();
    }

    /// Wait for `reveal` in its pane, bound to the location the pane shows
    /// now (`Pane::shown_lifetime`, which its tab's sleep does not end):
    /// shown elsewhere since, it goes (`Reveal::due`).
    /// What another program wrote into `folder` at a drop on `pane`
    /// (issue #28: a promised file written), selected once listed where the
    /// pane still shows that folder.
    pub(crate) fn select_arrived(
        &mut self,
        pane: PaneId,
        folder: &std::path::Path,
        paths: &[std::path::PathBuf],
    ) {
        let shows = self
            .app
            .workspace
            .read()
            .pane(pane)
            .and_then(|p| p.location().and_then(skwir_core::Location::path))
            .is_some_and(|shown| shown == folder);
        let names: Vec<std::ffi::OsString> = paths
            .iter()
            .filter(|path| path.parent() == Some(folder))
            .filter_map(|path| path.file_name().map(ToOwned::to_owned))
            .collect();
        tracing::debug!(?paths, folder = %folder.display(), shows, "written where dropped");
        if shows && !names.is_empty() {
            self.wait_reveal(Reveal::new(pane, names));
        }
    }

    fn wait_reveal(&mut self, mut reveal: Reveal) {
        let lifetime = self
            .app
            .workspace
            .read()
            .pane(reveal.pane)
            .map(skwir_core::workspace::Pane::shown_lifetime);
        self.reveal = lifetime.map(|lifetime| {
            reveal.lifetime = lifetime;
            reveal
        });
    }

    /// `plan`, asked by the user with `args`, and the folders the panes
    /// shown show: what it puts in one is selected there once done. Its
    /// steps are not read here: where they put what they do is told by
    /// the executor, from its thread (`made_step`, `made`).
    fn making(&self, plan: skwir_core::op::PlanId, args: &serde_json::Value) -> Option<Making> {
        let asked = args
            .get("pane")
            .and_then(|pane| serde_json::from_value::<PaneId>(pane.clone()).ok());
        let asked = self.app.pane_or_active(asked);
        let shown = self.shown_now();
        (!shown.is_empty()).then_some(Making {
            plan,
            asked,
            shown,
            placed: Vec::new(),
            renamed: Vec::new(),
        })
    }

    /// The folders this window's panes show, and what they select, as a
    /// plan asked now finds them (`Making`).
    fn shown_now(&self) -> Vec<Shown> {
        let ws = self.app.workspace.read();
        self.panes
            .iter()
            .filter_map(|ui| {
                let pane = ws.pane(ui.id)?;
                let location = pane.location()?;
                Some(Shown {
                    pane: ui.id,
                    folder: location.path()?,
                    location: location.clone(),
                    selection: pane.selection.chosen(),
                })
            })
            .collect()
    }

    /// The undos or redos this window asked began, by the ids their runs
    /// go by (`value`, the command's answer), from the pane `args` names:
    /// followed as the user's plans once each begins (`replays`), told
    /// to this window (`finishing::ran`).
    fn asked_replays(
        &mut self,
        value: &serde_json::Value,
        args: &serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        let Some(runs) = value.get("runs").and_then(|runs| {
            serde_json::from_value::<Vec<skwir_core::op::PlanId>>(runs.clone()).ok()
        }) else {
            return;
        };
        let asked = args
            .get("pane")
            .and_then(|pane| serde_json::from_value::<PaneId>(pane.clone()).ok());
        let pane = self.app.pane_or_active(asked);
        for run in runs {
            self.replaying.insert(run, pane);
            crate::finishing::ran(cx, run, self.window_id);
        }
    }

    /// An undo or a redo began (`work::Taken::Replays`): one this window
    /// asked (`asked_replays`) is the user's plan, what it puts back or
    /// renames shown as what a plan makes (`made`); another's is not.
    pub(crate) fn replays(&mut self, plan: skwir_core::op::PlanId) {
        if let Some(pane) = self.replaying.remove(&plan)
            && let Some(making) = self.making(plan, &serde_json::json!({ "pane": pane }))
        {
            self.replayed.push(making);
        }
    }

    /// What the window keeps of plan `plan` it shows the end of: the
    /// latest asked, or an undo or a redo under way.
    fn making_of(&mut self, plan: skwir_core::op::PlanId) -> Option<&mut Making> {
        self.making
            .as_mut()
            .filter(|m| m.plan == plan)
            .or_else(|| self.replayed.iter_mut().find(|m| m.plan == plan))
    }

    /// A step of the plan asked last ended (`ExecEvent::Step`), as it was
    /// applied: where it put something, in a folder shown, is kept for its
    /// end (`Change::placed`, a name taken settled).
    pub(crate) fn made_step(&mut self, progress: &skwir_core::op::Progress) {
        let Some(making) = self.making_of(progress.plan) else {
            return;
        };
        if progress.error.is_some() {
            return;
        }
        let shown = |path: &std::path::Path| {
            making
                .shown
                .iter()
                .any(|shown| path.parent() == Some(shown.folder.as_path()))
        };
        if let Some(path) = progress.change.placed()
            && shown(path)
        {
            making.placed.push(path.to_path_buf());
        }
        // A rename leaves its entry where it was, under another name: what
        // it moved is followed (`take_renamed`).
        if let skwir_core::op::Change::Rename { to, .. }
        | skwir_core::op::Change::Swap { b: to, .. } = &progress.change
            && shown(to)
        {
            making.renamed.push(progress.change.clone());
        }
    }

    /// The plan `plan` ended, `done` when nothing stopped it, `items` what
    /// it says it did item by item where its steps are not its items (a
    /// folder merged into, a name taken settled): what it put in a folder
    /// a pane shows is selected there once the listing has it
    /// (`take_reveal`), in the pane it was asked from first, if that pane
    /// still shows the folder and nothing else was selected since. A
    /// folder of the name asked that was there already is selected too.
    pub(crate) fn made(
        &mut self,
        plan: skwir_core::op::PlanId,
        done: bool,
        items: Option<&skwir_core::op::Items>,
    ) {
        // An undo or a redo asked that never began (nothing to take back
        // at its turn) is told its end alone: let go of.
        self.replaying.remove(&plan);
        let taken = match self.making.take_if(|m| m.plan == plan) {
            Some(making) => Some(making),
            None => self
                .replayed
                .iter()
                .position(|m| m.plan == plan)
                .map(|at| self.replayed.swap_remove(at)),
        };
        let Some(making) = taken else {
            return;
        };
        if !done {
            return;
        }
        let placed = items.map_or(&making.placed, |items| &items.placed);
        let renamed = renamed_to(&making.renamed);
        let pane = {
            let ws = self.app.workspace.read();
            let still = |shown: &&Shown| {
                ws.pane(shown.pane).is_some_and(|p| {
                    p.location() == Some(&shown.location) && p.selection.chosen() == shown.selection
                })
            };
            let holds = |shown: &&Shown| {
                placed
                    .iter()
                    .chain(&renamed)
                    .any(|path| path.parent() == Some(shown.folder.as_path()))
            };
            let candidates: Vec<&Shown> = making.shown.iter().filter(still).filter(holds).collect();
            candidates
                .iter()
                .find(|shown| shown.pane == making.asked)
                .or(candidates.first())
                .copied()
        };
        let Some(shown) = pane else {
            return;
        };
        let in_folder = |paths: &[std::path::PathBuf]| -> Vec<std::ffi::OsString> {
            paths
                .iter()
                .filter(|path| path.parent() == Some(shown.folder.as_path()))
                .filter_map(|path| path.file_name().map(ToOwned::to_owned))
                .collect()
        };
        let names = in_folder(placed);
        if !names.is_empty() {
            // The selection as the plan found it, which a choice since wins
            // over from its first look.
            let reveal = Reveal {
                selected: Some(shown.selection),
                ..Reveal::new(shown.pane, names)
            };
            self.wait_reveal(reveal.of(plan));
            return;
        }
        // What it renamed is followed in the pane it was asked from alone:
        // another showing the folder keeps its place.
        let names = in_folder(&renamed);
        if shown.pane != making.asked || names.is_empty() {
            return;
        }
        let chosen = self
            .app
            .workspace
            .read()
            .pane(shown.pane)
            .map(|p| p.selection.chosen());
        self.wait_reveal(Reveal::renamed(shown.pane, names, chosen).of(plan));
    }

    /// The answer of plan `plan` was said, in the toast now shown: what its
    /// reveal says joins it (`say_with`).
    pub(crate) fn answered(&mut self, plan: skwir_core::op::PlanId) {
        let shown = self.toast_shown();
        if let Some(reveal) = self.reveal.as_mut().filter(|r| r.plan == Some(plan)) {
            reveal.answer = Some(shown);
        }
    }

    /// Follow what a rename the user asked moved (`made`), once the
    /// listing has its names: shown as `Pane::show_renamed` has it (a
    /// hidden name shows hidden files; one the filter leaves out is said),
    /// then, once the order drawn has those the pane still shows, the view
    /// brings the first into its middle unless one of them is wholly in
    /// view, the cursor going there (`PaneView::reveal_among`), placed in
    /// the order as the view draws it. A selection chosen meanwhile wins.
    fn take_renamed(&mut self, cx: &mut Context<Self>) {
        if self
            .reveal
            .as_ref()
            .is_some_and(|reveal| reveal.how == Revealing::Follow(None))
            && !self.show_renamed(cx)
        {
            return;
        }
        let Some(reveal) = self.reveal.as_ref() else {
            return;
        };
        let Revealing::Follow(Some(shown)) = &reveal.how else {
            return;
        };
        let (pane, chosen, lifetime) = (reveal.pane, reveal.selected, reveal.lifetime.clone());
        // Those the pane still shows (one gone since is not waited for),
        // unless another selection was chosen since.
        let ids: Vec<skwir_core::EntryId> = self
            .app
            .workspace
            .read()
            .pane(pane)
            .filter(|p| Some(p.selection.chosen()) == chosen)
            .map(|p| {
                let holds = p.shown_test();
                shown.iter().copied().filter(|id| holds(*id)).collect()
            })
            .unwrap_or_default();
        if ids.is_empty() {
            self.reveal = None;
            return;
        }
        // The order drawn, which a rename sorts again and hidden files
        // turned on fill with what they show, has them all only once it
        // is made again: until then it waits.
        let Some(ui) = self.presented_ui(pane) else {
            return;
        };
        if ids.iter().any(|id| ui.list.index_of(*id).is_none()) {
            return;
        }
        self.reveal = None;
        let shell = cx.weak_entity();
        let among = crate::view::Among::new(ids, move |first, _, cx| {
            let _ = shell.update(cx, |shell, cx| {
                shell.cursor_onto(pane, first, chosen, &lifetime, cx);
            });
        });
        self.with_pane(pane, |shell| {
            shell.with_view(|view, shell| view.reveal_among(among, &shell.ui().list));
        });
        cx.notify();
    }

    /// `take_renamed`'s first step: once the listing has the names, the
    /// pane shows what it can of them
    /// (`Pane::show_renamed`) and the window says what it turned on and
    /// what is still left out. Whether that is done.
    fn show_renamed(&mut self, cx: &mut Context<Self>) -> bool {
        enum Found {
            Waits,
            Gone,
            Listed(Vec<skwir_core::EntryId>),
        }
        let found = {
            let Some(reveal) = self.reveal.as_mut() else {
                return false;
            };
            let ws = self.app.workspace.read();
            match ws.pane(reveal.pane) {
                None => Found::Gone,
                Some(pane)
                    if reveal
                        .selected
                        .is_some_and(|ours| ours != pane.selection.chosen()) =>
                {
                    Found::Gone
                }
                // A folder held back whole (ADR-120) holds no names yet.
                Some(pane) if pane.listing.is_held() => Found::Waits,
                Some(pane) => {
                    let names = (pane.listing.id(), pane.listing.names_version());
                    if reveal.looked == Some(names) {
                        Found::Waits
                    } else {
                        reveal.looked = Some(names);
                        let ids: Vec<skwir_core::EntryId> = reveal
                            .names
                            .iter()
                            .filter_map(|name| pane.listing.find_by_name(name).map(|e| e.id))
                            .collect();
                        // All of them, or nothing: what is not listed by
                        // its time goes unfollowed, never late.
                        if ids.len() < reveal.names.len() {
                            Found::Waits
                        } else {
                            Found::Listed(ids)
                        }
                    }
                }
            }
        };
        let ids = match found {
            Found::Waits => return false,
            Found::Gone => {
                self.reveal = None;
                return false;
            }
            Found::Listed(ids) => ids,
        };
        let Some((pane, asked)) = self
            .reveal
            .as_ref()
            .map(|reveal| (reveal.pane, reveal.selected))
        else {
            return false;
        };
        let (shown, chosen, said) = {
            let mut ws = self.app.workspace.write();
            let Some(pane) = ws.pane_mut(pane) else {
                return false;
            };
            let shown = pane.show_renamed(&ids, asked);
            let name = |id: &skwir_core::EntryId| {
                pane.listing
                    .get(*id)
                    .map(|e| e.name_str().into_owned())
                    .unwrap_or_default()
            };
            let said = renamed_said(
                shown.unhid.as_ref().map(name),
                &shown.left_out.iter().map(name).collect::<Vec<_>>(),
                pane.is_filtered(),
            );
            (shown.shown, pane.selection.chosen(), said)
        };
        if let Some(said) = said {
            let answer = self.reveal.as_ref().and_then(|reveal| reveal.answer);
            let joined = self.say_with(answer, said, cx);
            if let Some(reveal) = self.reveal.as_mut() {
                reveal.answer = joined.or(reveal.answer);
            }
        }
        if let Some(reveal) = self.reveal.as_mut() {
            reveal.selected = Some(chosen);
            reveal.how = Revealing::Follow(Some(shown));
        }
        true
    }

    /// The cursor onto `id` in `pane`, what a rename brought into view,
    /// unless another selection was chosen since (`chosen`) or the pane
    /// shows another location (`lifetime`): the keys go on from what is
    /// shown.
    fn cursor_onto(
        &mut self,
        pane: PaneId,
        id: skwir_core::EntryId,
        chosen: Option<u64>,
        lifetime: &skwir_core::CancelToken,
        cx: &mut Context<Self>,
    ) {
        if lifetime.is_cancelled() {
            return;
        }
        {
            let mut ws = self.app.workspace.write();
            if let Some(p) = ws.pane_mut(pane)
                && Some(p.selection.chosen()) == chosen
                && p.is_shown(id)
            {
                p.selection.cursor = Some(id);
            }
        }
        cx.notify();
    }

    /// Make `id` the active pane (workspace and shell agree).
    pub fn activate_pane(&mut self, id: PaneId, cx: &mut Context<Self>) {
        // The Folders pane is no tab's: the files stay the active pane, and
        // what is asked from it names it (ADR-154, 2).
        if self.is_folders(id) {
            return;
        }
        if self.window_pane() == id && self.pane == id {
            return;
        }
        self.app.workspace.write().set_active(id);
        self.pane = id;
        cx.notify();
    }

    /// The mouse's Back or Forward button: `command` in the pane under the
    /// pointer, which becomes the active one, or in the active pane when the
    /// pointer is elsewhere in the window (the sidebar, the preview).
    fn navigate_history(
        &mut self,
        pane: Option<PaneId>,
        command: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        // A dialog or a menu is answered first: nothing moves behind it.
        if self.modal_open() || !self.reviews.is_empty() {
            return;
        }
        let pane = pane.unwrap_or_else(|| self.window_pane());
        if self.app.workspace.read().pane(pane).is_none() {
            return;
        }
        self.activate_pane(pane, cx);
        self.run(command, serde_json::json!({ "pane": pane }), window, cx);
    }

    /// Split the tab shown, or close its split, arranged as `layout` says.
    /// The workspace changes; `sync_tabs` makes and releases the panes' UI.
    pub(crate) fn toggle_split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The popup open closes, as a click on Split closes it: F3 or a
        // script would otherwise leave a pane's menu after its pane.
        self.close_popup(window, cx);
        if self.is_split() {
            // An arrangement made for this split ends with it.
            self.layout.split = None;
            // The pane the preferences name; the one left becomes active.
            if let Some(pane) = self.split_closes() {
                self.app.workspace.write().close_pane(pane);
            }
            self.sync_tabs(window, cx);
            window.focus(&self.ui().focus, cx);
            self.remember_session();
            cx.notify();
            return;
        }
        // The pane made is the one the keys and the commands then act on,
        // as in Dolphin: closing it again (Active, the default) puts the
        // window back as it was.
        let id = self.open_split(window, cx);
        self.activate_pane(id, cx);
        window.focus(&self.ui().focus, cx);
        self.remember_session();
        cx.notify();
    }

    /// The other pane of a split, made from the active one, which stays
    /// active: a split put back from the session keeps its pane.
    fn open_split(&mut self, window: &mut Window, cx: &mut Context<Self>) -> PaneId {
        // Put back at the start, before the first pane shows anything:
        // `finishing::show` takes both to the folder asked.
        let here = {
            let ws = self.app.workspace.read();
            ws.pane(self.pane).and_then(|p| p.location().cloned())
        };
        // A split shows the same folder, in the same view, through the
        // same lens (ADR-107): showing it otherwise would be a surprise.
        let id = self.app.workspace.write().add_pane_from(self.pane);
        self.sync_tabs(window, cx);
        if let Some(loc) = here
            && let Err(e) = self.app.navigate(id, &loc)
        {
            self.set_status(Words::of_error(e), true, cx);
        }
        id
    }

    fn focus_other_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(o) = self.other_pane() {
            self.activate_pane(o, cx);
            window.focus(&self.ui().focus, cx);
        }
    }

    /// `ui.focus_next_part` (F6): the keyboard goes round the parts of the
    /// window shown, as F6 does in other applications: the sidebar, the
    /// files, the timeline, the preview (what it shows takes the keys,
    /// `shown_focus`), the pinned player, Activity. A part not shown is
    /// passed; the files, the address field theirs, are
    /// always there. The terminal is not one of them: its programs have F6
    /// (Midnight Commander's Move), and F4 takes the keyboard in and out.
    fn focus_next_part(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The files: never the Folders pane, which is no tab's (ADR-154),
        // and is the sidebar's (ADR-155).
        const FILES: usize = 1;
        const ACTIVITY: usize = 5;
        let sidebar = self
            .sidebar_shown(window)
            .then(|| self.sidebar_keys.focus.clone());
        let files = self
            .panes
            .iter()
            .find(|p| p.id == self.window_pane())
            .unwrap_or_else(|| self.ui())
            .focus
            .clone();
        let preview = self
            .preview
            .preview_on
            .then(|| self.shown_focus())
            .flatten()
            .or_else(|| {
                self.preview_floats()
                    .then(|| self.preview_panel_focus.clone())
            });
        // The player pinned at the panel's foot, while it shows (issue #36).
        let player = self
            .dock_shown()
            .then(|| self.player.focus.clone())
            .flatten();
        // Activity, open over the files (ADR-114).
        let parts = [
            sidebar,
            Some(files),
            self.timeline_focus(),
            preview,
            player,
            self.activity_keys(),
        ];
        let here = parts
            .iter()
            .position(|part| {
                part.as_ref()
                    .is_some_and(|f| f.contains_focused(window, cx))
            })
            .unwrap_or(FILES);
        let next = (1..=parts.len())
            .map(|step| (here + step) % parts.len())
            .find(|at| parts[*at].is_some())
            .unwrap_or(FILES);
        if next == 0 {
            self.sidebar_keys.arrive();
        }
        if let Some(focus) = &parts[next] {
            window.focus(focus, cx);
            // Activity itself is no stop: its first button is, as
            // `ui.activity` gives it.
            if next == ACTIVITY {
                window.focus_next(cx);
            }
        }
        cx.notify();
    }

    /// `ui.focus_preview`: the keyboard to what the preview shows, the
    /// preview turned on first where it is off, given once what it shows
    /// is in place (`want_keys`); from it, back to the files (issue #36).
    /// A preview that takes no keys (a folder's) says so.
    fn focus_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .shown_focus()
            .is_some_and(|focus| focus.contains_focused(window, cx))
        {
            window.focus(&self.ui().focus, cx);
            return cx.notify();
        }
        self.preview_switch_on(window, cx);
        self.want_keys(crate::keys_shown::Part::Preview, window, cx);
    }

    /// `ui.focus_player`: the keyboard to the pinned player, else to what
    /// the preview plays; from there, back to the files (issue #36). The
    /// pin in the footer, the panel is opened first, its dock taking the
    /// keyboard once drawn (`want_keys`). With nothing to play, said.
    fn focus_player(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let holds = [&self.player.focus, &self.preview.media.focus]
            .into_iter()
            .flatten()
            .any(|focus| focus.contains_focused(window, cx));
        if holds {
            window.focus(&self.ui().focus, cx);
            return cx.notify();
        }
        if self.pin_place() == Some(crate::player::PinPlace::Strip) {
            self.preview_switch_on(window, cx);
        }
        self.want_keys(crate::keys_shown::Part::Player, window, cx);
    }

    /// `ui.focus_timeline`: the keyboard to the timeline, opened first where
    /// it is closed, given once it is drawn (`want_keys`); from it, back to
    /// the files (issue #36).
    fn focus_timeline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .timeline_focus()
            .is_some_and(|focus| focus.contains_focused(window, cx))
        {
            window.focus(&self.ui().focus, cx);
            return cx.notify();
        }
        if !self.timeline().open {
            self.toggle_timeline(cx);
        }
        self.want_keys(crate::keys_shown::Part::Timeline, window, cx);
    }

    /// Directory shown by the other pane, for Shift+F5/F6 and the shelf buttons.
    /// Shift+F5 and Shift+F6: the selection given to the other pane, as a
    /// drag onto it would be (`give_to_pane`), copied or moved as the key
    /// says.
    fn send_to_other_pane(&mut self, cmd: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(other) = self.other_pane() else {
            self.set_status(
                words!(
                    shell_no_other_pane = "There is no other pane: split the window first",
                    note = "Said where Shift+F5 or Shift+F6 gives the selection to the other \
                            pane and the window is not split."
                ),
                false,
                cx,
            );
            return;
        };
        let how = if cmd == "move" {
            crate::dnd::DropOp::Move
        } else {
            crate::dnd::DropOp::Copy
        };
        self.give_to_pane(self.pane, other, Some(how), window, cx);
    }

    // ------------------------------------------------------------ views

    pub fn take_view(&mut self) -> Option<Box<dyn PaneView>> {
        let id = self.ui().view_id;
        self.ui_mut().views.remove(id)
    }

    pub fn put_view(&mut self, v: Box<dyn PaneView>) {
        self.ui_mut().views.insert(v.id(), v);
    }

    pub fn with_view<R>(&mut self, f: impl FnOnce(&mut dyn PaneView, &mut Self) -> R) -> Option<R> {
        let mut v = self.take_view()?;
        let r = f(v.as_mut(), self);
        self.put_view(v);
        Some(r)
    }

    /// The registry controls availability; panes retain only live renderers.
    /// A view the window does not offer (a lens in a dialog's, ADR-144, 1,
    /// by its role: `ui.view`'s rule) is not among them.
    pub fn available_views(&self) -> Vec<skwir_core::registry::ViewSpec> {
        let mut specs: Vec<_> = self
            .app
            .registry
            .views
            .all()
            .into_iter()
            .filter(|s| self.ui().views.contains_key(&*s.id))
            // A place's own, where the location shown asks it.
            .filter(|s| s.role != skwir_core::registry::ViewRole::Place || self.asks_view(&s.id))
            // Asked only where the window chooses: a window of the user's
            // own offers every view, and the address row asks at each frame.
            .filter(|s| {
                self.chooser.is_none()
                    || self.offers("ui.view", &serde_json::json!({ "id": &*s.id }))
            })
            .collect();
        specs.sort_by_key(|s| s.order);
        specs
    }

    /// Whether the location shown asks view `id` of its own
    /// (`LocationProvider::view`), whatever view it is shown in.
    fn asks_view(&self, id: &str) -> bool {
        let ws = self.app.workspace.read();
        let asked = ws.pane(self.pane).and_then(|pane| pane.asked_view());
        asked.is_some_and(|asked| &**asked == id)
    }

    /// Whether view `id` is one kind of place's own (`ViewRole::Place`).
    fn of_place(&self, id: &str) -> bool {
        use skwir_core::registry::ViewRole;
        self.app
            .registry
            .views
            .find(|s| &*s.id == id)
            .is_some_and(|s| s.role == ViewRole::Place)
    }

    /// The keys bound to `command` with `args` in this window, as people
    /// read them.
    pub fn keys_for(&self, command: &str, args: &serde_json::Value) -> Option<String> {
        let hints = self.key_hints.of(command, self.chooser.is_some());
        keymap::keys_for(hints, command, args)
    }

    /// The keys' hints this window names (`keymap::Hints::named_in`): a
    /// dialog's window's own keys there alone.
    pub(crate) fn hints_here(&self) -> impl Iterator<Item = &keymap::KeyHint> + Clone {
        self.key_hints.named_in(self.chooser.is_some())
    }

    /// The keys that run `command` in the pane being rendered, as it is
    /// now: a binding whose condition does not hold there is not named.
    pub fn keys_here(&self, command: &str, args: &serde_json::Value) -> Option<String> {
        let ctx = self.selection_ctx();
        let hints = self.key_hints.of(command, self.chooser.is_some());
        keymap::keys_for_where(hints, command, args, |flag| {
            crate::menu::SELECTION_TOKENS
                .contains(&flag)
                .then(|| ctx.holds(flag))
        })
    }

    /// Install the key bindings again when a plugin added or withdrew some.
    fn sync_keymap(&mut self, cx: &mut Context<Self>) {
        let revisions = keymap::Stamp::revisions(&self.app);
        let settings = self.app.settings.revision();
        if revisions == self.keys.stamp.revisions && settings == self.keys.settings {
            return;
        }
        self.keys.settings = settings;
        let user = skwir_core::keymap::user_bindings(&self.app.settings);
        if revisions == self.keys.stamp.revisions && user == self.keys.stamp.user {
            return;
        }
        let keymap = keymap::install(&self.app, user, cx);
        self.key_hints = keymap::Hints::new(keymap.hints);
        self.keys.stamp = keymap.stamp;
        self.keys.bound = Arc::new(keymap.bound);
        self.keys.typeahead = keymap.typeahead;
        if let Some(settings) = &self.settings {
            let bound = Arc::clone(&self.keys.bound);
            settings.update(cx, |settings, cx| settings.set_bound(bound, cx));
        }
        cx.notify();
    }

    fn sync_views(&mut self) {
        // One atomic per frame: reconcile only when the registry changed since
        // a pane last looked, so descriptors are cloned per change, not per frame.
        let revision = self.app.registry.views.revision();
        if self
            .panes
            .iter()
            .all(|pane| pane.views_revision == revision)
        {
            return;
        }
        let specs = self.app.registry.views.all();
        for pane in &mut self.panes {
            if pane.views_revision == revision {
                continue;
            }
            pane.views_revision = revision;
            let replaced = view::reconcile(&mut pane.views, &mut pane.view_registrations, &specs);
            if replaced.iter().any(|id| id == view::USAGE) {
                pane.usage = UsageState::default();
            }
            if !pane.views.contains_key(pane.view_id) {
                pane.view_id = view::FIRST;
            }
            if pane
                .own_view
                .is_some_and(|own| !pane.views.contains_key(own))
            {
                pane.own_view = Some(view::FIRST);
            }
            if pane
                .own_under_lens
                .is_some_and(|own| !pane.views.contains_key(own))
            {
                pane.own_under_lens = Some(view::FIRST);
            }
        }
    }

    /// Show each pane's folder in the view it remembers (ADR-132), where
    /// the pane's own is a view a folder may remember too, the pane's own
    /// set aside; its own again once it shows a place that remembers none.
    /// A pane in the columns, the tree or a lens stays there, but for a
    /// place's own view (`ViewRole::Place`), which no other shows alike.
    fn sync_place_views(&mut self) {
        let moved: Vec<Option<PlaceView>> = {
            let ws = self.app.workspace.read();
            self.panes
                .iter()
                .map(|ui| {
                    let pane = ws.pane(ui.id);
                    ui.viewed.moved(
                        pane.and_then(|p| p.location()),
                        pane.and_then(|p| p.place_view()),
                    )
                })
                .collect()
        };
        if moved.iter().all(Option::is_none) {
            return;
        }
        let of_place: Vec<bool> = moved
            .iter()
            .map(|place| {
                let view = place.as_ref().and_then(|place| place.view.as_deref());
                view.is_some_and(|view| self.of_place(view))
            })
            .collect();
        let app = &self.app;
        for ((ui, moved), of_place) in self.panes.iter_mut().zip(moved).zip(of_place) {
            let Some(place) = moved else { continue };
            // Between the parts of one place, a view chosen there stays.
            if of_place && ui.viewed.view == place.view {
                ui.viewed = place;
                continue;
            }
            let own = ui.own_view();
            let shown = place
                .view
                .as_deref()
                .and_then(|view| ui.views.keys().find(|k| **k == view).copied())
                .filter(|_| of_place || app.remembered_view(own));
            match shown {
                Some(view) => {
                    ui.own_view = Some(own);
                    ui.view_id = view;
                }
                None => {
                    if let Some(own) = ui.own_view.take() {
                        ui.view_id = own;
                    }
                }
            }
            ui.viewed = place;
        }
    }

    pub(crate) fn set_view(&mut self, id: &str, cx: &mut Context<Self>) {
        self.sync_views();
        let known = self.ui().views.keys().find(|k| **k == id).copied();
        // A place's own view is its alone: over the pane's, set aside until
        // the pane goes elsewhere.
        let of_place = self.of_place(id);
        let known = known.filter(|_| !of_place || self.asks_view(id));
        match known {
            Some(k) => {
                // A lens (Usage, the map) is shown over the pane's own view,
                // never in its place: the list or grid left for it is still
                // the pane's when one comes back (ADR-132).
                let lens = self
                    .app
                    .registry
                    .views
                    .find(|s| &*s.id == k)
                    .is_some_and(|s| s.role == skwir_core::registry::ViewRole::Lens);
                // Where the folder shown remembers its order, a view a
                // folder may remember is that folder's (ADR-132); where the
                // location asks a view, it is shown there alone, written
                // nowhere; any other is the pane's own.
                let pane = self.pane;
                let (keeps, asked) = {
                    let ws = self.app.workspace.read();
                    ws.pane(pane).map_or((false, None), |p| {
                        (p.keeps_order(), p.asked_view().cloned())
                    })
                };
                let may = self.app.remembered_view(k);
                let its = of_place || (may && (keeps || asked.is_some()));
                // A place's own view covers whatever the pane's is.
                let covers = asked.is_some_and(|asked| self.of_place(&asked));
                let ui = self.ui();
                let views = Views {
                    shown: ui.view_id,
                    own: ui.own_view,
                    under_lens: ui.own_under_lens,
                };
                let chosen = views.choose(k, lens, its, |view| {
                    covers || self.app.remembered_view(view)
                });
                let ui = self.ui_mut();
                ui.view_id = chosen.shown;
                ui.own_view = chosen.own;
                ui.own_under_lens = chosen.under_lens;
                if may && keeps && !lens {
                    ui.viewed.view = Some(k.into());
                    self.app.remember_view(pane, k);
                }
                self.remember_session();
                let ix = self.cursor_index();
                self.with_view(|v, _| {
                    if let Some(ix) = ix {
                        v.scroll_to(ix);
                    }
                });
                cx.notify();
            }
            None => self.set_status(unknown_view(id), true, cx),
        }
    }

    /// `ui.view_button { id, on }`: give the view a button beside the
    /// address (`on`), take it away, or, without `on`, the other.
    fn set_view_button(&mut self, id: &str, on: Option<bool>, cx: &mut Context<Self>) {
        let Some(spec) = self.available_views().into_iter().find(|s| &*s.id == id) else {
            self.set_status(unknown_view(id), true, cx);
            return;
        };
        let on = on.unwrap_or(!self.view_buttons.pinned(&spec));
        let chosen = self.view_buttons.clone().with(&spec, on);
        self.save_view_buttons(chosen, cx);
    }

    /// What the user made, kept with their data (ADR-057) as pinned tags
    /// are, on a worker.
    fn save_view_buttons(&mut self, chosen: crate::address::ViewButtons, cx: &mut Context<Self>) {
        if chosen == self.view_buttons || !crate::settings::keeps_here(self) {
            return;
        }
        self.app
            .settings
            .set(crate::settings::VIEW_BUTTONS_KEY, chosen.value());
        self.view_buttons = chosen;
        self.save_settings_later();
        cx.notify();
    }

    /// `ui.grid_fill`: a preference, saved as the dialog's switch is
    /// (`settings::remember`: one save at a time, the next waiting).
    fn toggle_grid_fill(&mut self, cx: &mut Context<Self>) {
        self.prefs.grid_fill = !self.prefs.grid_fill;
        cx.notify();
        let on = self.prefs.grid_fill.to_string();
        crate::settings::remember(self, crate::settings::GRID_FILL_KEY, on, cx);
    }

    /// `ui.quick_filters`: Quick filters above the pane's files, or not,
    /// as it shows its view: the pane's own, remembered with the window's
    /// shape (`session.rs`).
    fn toggle_quick_filters(&mut self, cx: &mut Context<Self>) {
        let ui = self.ui_mut();
        ui.quick_filters_on = !ui.quick_filters_on;
        self.remember_session();
        cx.notify();
    }

    /// `ui.printed_pages`: count a book by chapters or by printed pages. A
    /// preference, saved as the dialog's switch is; the unit picker closes
    /// on its choice.
    fn set_printed_pages(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(popup) = self.preview.menu.take_if(|popup| popup.kind == "unit") {
            popup.restore(window, cx);
        }
        self.prefs.printed_pages = on;
        cx.notify();
        crate::settings::remember(self, crate::settings::PRINTED_PAGES_KEY, on.to_string(), cx);
    }

    /// `ui.wrap_lines`: a text's long lines wrap to the panel, or go on
    /// sideways. A preference, saved as the dialog's switch is.
    fn set_wrap_lines(&mut self, on: bool, cx: &mut Context<Self>) {
        self.prefs.wrap_lines = on;
        cx.notify();
        crate::settings::remember(self, crate::settings::WRAP_LINES_KEY, on.to_string(), cx);
    }

    /// `ui.text_continuous`: what is read scrolls as one column, or turns
    /// a screen at a time; what is shown changes at once, from the line at
    /// its top. A preference, saved as the dialog's switch is.
    fn set_text_continuous(&mut self, on: bool, cx: &mut Context<Self>) {
        self.prefs.text_continuous = on;
        self.page_text();
        cx.notify();
        crate::settings::remember(
            self,
            crate::settings::TEXT_CONTINUOUS_KEY,
            on.to_string(),
            cx,
        );
    }

    /// `ui.contents_pin`: the contents stay open beside what is read, or
    /// close once an entry is chosen. A preference, saved as the dialog's
    /// switch is.
    fn set_contents_pinned(&mut self, on: bool, cx: &mut Context<Self>) {
        self.prefs.contents_pinned = on;
        cx.notify();
        crate::settings::remember(
            self,
            crate::settings::CONTENTS_PINNED_KEY,
            on.to_string(),
            cx,
        );
    }

    /// `ui.model_perspective`, `ui.model_smooth`: how a 3D model is drawn.
    /// Preferences, saved together as the dialog's switches are.
    fn set_model_look(&mut self, look: crate::elements::model::Look, cx: &mut Context<Self>) {
        self.prefs.model_look = look;
        cx.notify();
        let changes = [
            (crate::settings::MODEL_PERSPECTIVE_KEY, look.perspective),
            (crate::settings::MODEL_SMOOTH_KEY, look.smooth),
        ];
        let changes = changes.map(|(key, on)| (key.to_owned(), on.to_string()));
        crate::settings::remember_all(self, changes, cx);
    }

    /// `ui.full_width`: the reading column takes the whole panel, or goes
    /// back to the width it had. The Reading width preference, saved as
    /// the choice in the dialog is.
    fn toggle_full_width(&mut self, cx: &mut Context<Self>) {
        let current = crate::settings::preference(self, crate::settings::READING_WIDTH_KEY)
            .unwrap_or_else(|| "comfortable".into());
        let next = if current == "full" {
            self.reading_width_before
                .take()
                .unwrap_or_else(|| "comfortable".into())
        } else {
            self.reading_width_before = Some(current);
            "full".into()
        };
        self.reading_measure = crate::markdown::measure(&next);
        cx.notify();
        crate::settings::remember(self, crate::settings::READING_WIDTH_KEY, next, cx);
    }

    /// Ctrl and the wheel over what zooms (`elements::zoom_wheel`): the step
    /// its zoom keys take. A view stays where it is (it keeps its first
    /// visible item); only the keys follow the cursor.
    pub fn zoom_wheel(
        &mut self,
        wheeled: crate::reader_scroll::Wheeled,
        zoomed: crate::elements::zoom_wheel::Zoomed,
        pointer: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.zoom_wheel.turn(wheeled, false) {
            0 => {}
            turn => self.zoom_toward(turn < 0, zoomed, pointer, window, cx),
        }
    }

    /// A pinch over what zooms (`elements::zoom_wheel`), as Ctrl and the
    /// wheel: a step each time the fingers spread or close by a quarter.
    pub fn zoom_pinch(
        &mut self,
        pinched: &gpui::PinchEvent,
        zoomed: crate::elements::zoom_wheel::Zoomed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.zoom_pinch.turn(pinched) {
            0 => {}
            turn => self.zoom_toward(turn < 0, zoomed, pinched.position, window, cx),
        }
    }

    /// One step larger or smaller of what `zoomed` names, toward `pointer`
    /// where it zooms around a point.
    fn zoom_toward(
        &mut self,
        larger: bool,
        zoomed: crate::elements::zoom_wheel::Zoomed,
        pointer: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::elements::zoom_wheel::Zoomed;
        let dir = if larger { "in" } else { "out" };
        match zoomed {
            Zoomed::View(pane) => {
                self.with_pane(pane, |shell| shell.zoom_to(dir, cx));
            }
            Zoomed::Preview => self.preview_zoom_toward(dir, pointer, window, cx),
            Zoomed::Text { parked } => self.inspect_text_step(larger, parked, window, cx),
        }
    }

    /// Zoom what the pane's view sizes (`PaneView::zooms`): the grid's
    /// tiles, the rows the list, the tree and the columns share, Usage's
    /// levels, or the view's own scale. Returns whether something changed.
    fn zoom_to(&mut self, dir: &str, cx: &mut Context<Self>) -> bool {
        fn step(levels: &[u32], current: u32, default: u32, dir: &str) -> u32 {
            let at = |zoom| levels.iter().position(|z| *z == zoom);
            let pos = at(current).or_else(|| at(default)).unwrap_or(0);
            match dir {
                "in" => levels[(pos + 1).min(levels.len() - 1)],
                "out" => levels[pos.saturating_sub(1)],
                _ => default,
            }
        }
        use crate::usage::DEFAULT_LEVELS;
        use crate::views::list::{DEFAULT_ROW_ZOOM, ROW_ZOOMS};
        match self.view_zooms() {
            view::Zooms::Tiles => self.zoom = step(&ZOOMS, self.zoom, DEFAULT_ZOOM, dir),
            view::Zooms::Rows => {
                self.row_zoom = step(&ROW_ZOOMS, self.row_zoom, DEFAULT_ROW_ZOOM, dir);
            }
            view::Zooms::Levels => {
                self.levels = step(&crate::usage::LEVELS, self.levels, DEFAULT_LEVELS, dir);
            }
            view::Zooms::Own => {
                self.with_view(|v, _| v.zoom(dir));
                cx.notify();
                return false;
            }
            view::Zooms::Nothing => return false,
        }
        self.remember_session();
        cx.notify();
        true
    }

    /// What the active pane's view knows its entries weigh, folders
    /// included (`PaneView::weighs`: Usage).
    pub fn view_weighs(&self) -> Option<view::Weighs> {
        let ui = self.ui();
        ui.views.get(ui.view_id).and_then(|v| v.weighs(self))
    }

    /// What the active pane's view zooms.
    pub fn view_zooms(&self) -> view::Zooms {
        let ui = self.ui();
        ui.views
            .get(ui.view_id)
            .map_or(view::Zooms::Nothing, |v| v.zooms())
    }

    /// `ui.text_size`: a part's text a step larger or smaller, or back at
    /// 100 % (ADR-117), saved as its setting is.
    fn text_size_step(&mut self, part: crate::sizes::Part, dir: &str, cx: &mut Context<Self>) {
        let now = crate::sizes::step_of(crate::settings::preference(self, part.key()).as_deref());
        let next = crate::sizes::stepped(now, dir);
        if next != now {
            crate::settings::remember(self, part.key(), next.to_string(), cx);
        }
        self.set_status(
            words!(
                shell_text_size = "{ $part }: { $size }",
                part = part.title_words(),
                size = crate::sizes::step_words(next),
                note = "Said as a part's text is made larger or smaller: the part (Files text), \
                        then its size (120%)."
            ),
            false,
            cx,
        );
        cx.notify();
    }

    fn zoom_step(&mut self, dir: &str, cx: &mut Context<Self>) {
        if !self.zoom_to(dir, cx) {
            return;
        }
        let ix = self.cursor_index();
        self.with_view(|v, _| {
            if let Some(ix) = ix {
                v.scroll_to(ix);
            }
        });
    }

    /// A key's command. One this window does not run (a dialog's,
    /// ADR-144, 1) is left to the key, which does what it would with
    /// nothing bound to it: a binding below it, a field's typing. One
    /// that is not the dialog's open over the files does nothing
    /// (`dialog_takes`). Only keys reach here: where one takes the
    /// keyboard to another part, that part is outlined (`key_ran`).
    fn on_run_command(&mut self, a: &RunCommand, window: &mut Window, cx: &mut Context<Self>) {
        if !self.runs_here(&a.name, &a.args) || self.sidebar_key_from_folders(a, window) {
            cx.propagate();
            return;
        }
        if !self.dialog_takes(&a.name) {
            tracing::debug!(name = %a.name, "not run: a dialog is open over the window");
            return;
        }
        // Another key drops what a key asked before (`keys_wanted`).
        self.keys_wanted = None;
        let from = self.keys_part(window, cx);
        self.run(&a.name, a.args.clone(), window, cx);
        self.key_ran(&a.name, from);
    }

    /// A key's command, before any part of the window takes it (ADR-066):
    /// a key held down runs again only what steps (`CommandSpec::repeats`),
    /// so a switch bound to a key is not flipped over and over; its repeats
    /// tell peek that the key which opened it is held. One this window does
    /// not run is not this key's here (`on_run_command`).
    fn capture_run_command(&mut self, a: &RunCommand, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = window.key_down_event() else {
            return;
        };
        if !self.runs_here(&a.name, &a.args) || self.sidebar_key_from_folders(a, window) {
            return;
        }
        if key.is_held {
            if let Some(press) = &mut self.preview.peek_press {
                press.repeated(&key.keystroke.key);
            }
            if !self.app.commands.repeats(&a.name, &a.args) {
                cx.stop_propagation();
            }
        } else if a.name != "ui.cursor"
            && let Some(press) = &mut self.preview.peek_press
        {
            // Peek used while its key is held, beyond walking the files.
            press.used();
        }
    }

    /// Whether `a` is a key of the sidebar's pressed on a folder unfolded
    /// in it (ADR-155, 6): the sidebar's context holds the stretch that has
    /// the Folders pane's keys, so a key the pane does not bind (Alt+Up,
    /// Alt+Down, Delete with nothing selected) is offered to the sidebar's
    /// binding first. It is not the sidebar's there, never moving, renaming
    /// or hiding the place under its cursor: it goes on to what binds the
    /// key further out (Alt+Up, the window's Up), as from the files.
    fn sidebar_key_from_folders(&self, a: &RunCommand, window: &Window) -> bool {
        a.name == "ui.sidebar_key" && self.folders_keys(window).is_some()
    }

    /// Whether `name`, which the user asked in this window (a key, a click,
    /// a menu), runs now (`admit_here`). The one gate for what the user
    /// does in a window: it acts in this window. A command that names no
    /// pane acts in the core's active window (ADR-122), which an agent's
    /// or a script's `window.select`, `tab.move` or `window.new` may have
    /// made another without the focus moving; so this window, the one with
    /// the keyboard, is made active first. What is asked from elsewhere
    /// (`sync`) is not, nor what runs here with no one at this window (a
    /// track that ended in one behind another): they leave the active
    /// window as it is.
    fn admit(
        &mut self,
        name: &str,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.follow_tabs(window, cx) {
            tracing::debug!(name, "not run: the pane it was asked of is gone");
            return false;
        }
        if !self.admit_here(name, args, true, window, cx) {
            return false;
        }
        if window.is_window_active() {
            self.app.workspace.write().set_active_window(self.window_id);
            crate::finishing::raised(cx, self.window_id);
        }
        true
    }

    /// Follow the workspace's tabs before the user's command acts, when
    /// they moved since the last sync: a command just before it (Ctrl+W,
    /// a script's `tab.close`) may have closed the pane this window last
    /// followed, or shown another tab, and a split, a view or a sort asked
    /// of a pane gone acts on nothing. The pane it was on stays while the
    /// tab shown holds it; else the command acts on the tab's active pane.
    /// One a caller chose (`with_pane`) stays while this window holds it,
    /// in another tab too, and gone, it takes the command with it: false,
    /// and nothing runs. What was asked of a pane is never carried out on
    /// another (AGENTS.md, "Pane ownership").
    fn follow_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.app.workspace.read().revision() == self.tabs_revision {
            return true;
        }
        let pane = self.pane;
        let chosen = self.chosen_pane == Some(pane);
        self.sync_tabs(window, cx);
        // The Folders pane is in no tab (ADR-154): the window keeps it
        // whatever its tabs do.
        if self.panes.iter().any(|ui| ui.id == pane)
            || (chosen && (self.hidden.contains_key(&pane) || self.is_folders(pane)))
        {
            self.pane = pane;
            return true;
        }
        !chosen
    }

    /// Whether `name` runs now in this window, `keyed` by the user (else
    /// asked from elsewhere, `Inbox::front`). When the dialog open takes
    /// it instead, Settings keeps what it is not asked, and the overview
    /// and About close. What the user does acts on the tab shown: it is
    /// drawn first. Moving between tabs keeps holding, so cycling through
    /// them draws only the one it stops on.
    fn admit_here(
        &mut self,
        name: &str,
        args: &serde_json::Value,
        keyed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // A dialog's window runs what it offers (ADR-144, 1): what else is
        // asked there, by a key, a list or a button, is not run.
        if !self.runs_here(name, args) {
            tracing::debug!(name, "not run: a dialog's window does not offer it");
            return false;
        }
        if !self.takes_now(name, keyed) {
            if self.settings.is_none() && self.shortcuts.is_some() {
                self.toggle_shortcuts(window, cx);
            } else if self.settings.is_none() && self.about.is_some() {
                self.toggle_about(window, cx);
            }
            return false;
        }
        if self.presented.is_some() && !name.starts_with("tab.") {
            self.present(false, window, cx);
        }
        // What a command acts on is the folder gone to: the files of the
        // one left, drawn while it is filled, go. The shell's own commands
        // read the window's rows (a key's move): its lists adopt the
        // folders gone to now (`rows_acted_on`). The core's read the panes,
        // and the next sync shows the folder each is in by then, never one
        // only passed through.
        if name.starts_with("ui.") {
            let ids: Vec<PaneId> = self.holders().map(|ui| ui.id).collect();
            for id in ids {
                self.rows_acted_on(id, window, cx);
            }
        } else {
            for ui in self.holders_mut() {
                ui.list.end_hold();
            }
        }
        true
    }

    /// How this window takes `name` run with `args` (ADR-144, 1): every
    /// command is offered in a window of the user's own; in one answering
    /// another program's dialog, as the core answers (`App::in_dialogs`:
    /// what finds and chooses, what its own parts ask of themselves, and a
    /// picker, a prompt or a preview's item only where what it runs is
    /// offered); in a viewer's, as the core answers there too
    /// (`App::in_viewer`, ADR-151, 5: what shows the file and acts on it
    /// without changing it, the window's own). The one answer every way to
    /// run a command in a window asks: keys and F1's list, the palette,
    /// menus, buttons and the address field's rows, pickers, Properties'
    /// links, toasts' buttons.
    pub(crate) fn in_window(&self, name: &str, args: &serde_json::Value) -> InDialogs {
        if self.viewer.is_some() {
            return self.app.in_viewer(name, args);
        }
        if self.chooser.is_none() {
            return InDialogs::Offered;
        }
        // `open` answers the dialog there, carried out by the window itself
        // (`chooser_open`, ADR-141, 5), whatever plugin registers it.
        if name == "open" {
            return InDialogs::Offered;
        }
        self.app.in_dialogs(name, args)
    }

    /// Whether this window runs `name` with `args` when asked (`in_window`):
    /// what draws a button, a row or a link, and what a key, a click or
    /// a press may run.
    pub(crate) fn runs_here(&self, name: &str, args: &serde_json::Value) -> bool {
        self.in_window(name, args).runs()
    }

    /// Whether this window lists `name` with `args` among what it offers
    /// (`in_window`): the palette, F1's list of keys, the address field's
    /// actions.
    pub(crate) fn offers(&self, name: &str, args: &serde_json::Value) -> bool {
        self.in_window(name, args).offered()
    }

    /// The menu items this window runs (`runs_here`), in their order: in a
    /// window of the user's own, all; in a dialog's or a viewer's, those
    /// whose command (and what it leads to) is offered there.
    pub(crate) fn items_run_here(
        &self,
        items: Vec<skwir_core::registry::MenuItem>,
    ) -> Vec<skwir_core::registry::MenuItem> {
        items
            .into_iter()
            .filter(|item| self.runs_here(&item.command.name, &item.command.args))
            .collect()
    }

    /// `run` for a core command the views send by the thousand, with its
    /// arguments typed (`App::dispatch_args`: a band's `select`), never
    /// made into JSON. Such a command answers `Done`; one refused says why,
    /// as `run` says it.
    pub fn run_args<A: serde::Serialize + Send + 'static>(
        &mut self,
        name: &str,
        args: A,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Taken by its name in a dialog's window: what the views send
        // typed is never a command that one offers by its arguments.
        if !self.admit(name, &serde_json::Value::Null, window, cx) {
            return;
        }
        tracing::debug!(name, "run");
        match self.app.dispatch_args(name, args) {
            Ok(Outcome::Done | Outcome::Value(_)) => {}
            Ok(_) => tracing::warn!(name, "an answer only `run` follows"),
            Err(e) => self.report_error(e, cx),
        }
        cx.notify();
    }

    /// Route a command: `ui.*` to the shell, everything else to the core.
    pub fn run(
        &mut self,
        name: &str,
        mut args: serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A preview held while the next file's comes (`preview::Showing`) is
        // switched first for what acts on the preview, so it acts on the
        // file selected; a step to another file leaves it held, for the
        // next sync to hold on through (`preview::switches_first`).
        if self.preview.holds_left()
            && crate::preview::switches_first(
                name,
                self.app.commands.get(name).map(|spec| spec.topic),
                self.walks_pictures(),
            )
        {
            self.finish_switch(window, cx);
        }
        if self.asked_from_folders(name, &mut args, window, cx) {
            return;
        }
        self.name_pane(name, &mut args);
        if !self.admit(name, &args, window, cx) {
            return;
        }
        self.carry_out(name, args, window, cx);
    }

    /// What is asked from a pane names it (ADR-154, 2): a core command
    /// that takes a pane and names none is given the pane commands act on
    /// here, as a toolbar button gives its own (`toolbar::invoke`).
    fn name_pane(&self, name: &str, args: &mut serde_json::Value) {
        if name.starts_with("ui.") || args.get("pane").is_some() {
            return;
        }
        if !self
            .app
            .commands
            .get(name)
            .is_some_and(|spec| spec.accepts("pane"))
        {
            return;
        }
        if args.is_null() {
            *args = serde_json::json!({});
        }
        if let Some(map) = args.as_object_mut() {
            map.insert("pane".into(), serde_json::json!(self.pane));
        }
    }

    /// What is asked while the Folders pane has the keyboard, or is the
    /// pane being drawn (ADR-154, 2 and 7), carried out where
    /// `from_folders` says. Whether it was carried out here.
    fn asked_from_folders(
        &mut self,
        name: &str,
        args: &mut serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if args.get("pane").is_some() {
            return false;
        }
        let Some(folders) = self
            .folders_keys(window)
            .or_else(|| Some(self.pane).filter(|pane| self.is_folders(*pane)))
        else {
            return false;
        };
        let spec = self.app.commands.get(name);
        let route = from_folders(name, spec.as_ref());
        if route != FromFolders::TreeUi || name != "ui.cursor" {
            self.folders_walking = false;
        }
        let named = |args: &mut serde_json::Value, pane: PaneId| {
            if spec.as_ref().is_some_and(|spec| spec.accepts("pane")) {
                if args.is_null() {
                    *args = serde_json::json!({});
                }
                if let Some(map) = args.as_object_mut() {
                    map.insert("pane".into(), serde_json::json!(pane));
                }
            }
        };
        match route {
            FromFolders::Shows => {
                self.show_from_folders(folders, false, window, cx);
                true
            }
            FromFolders::FilesUi | FromFolders::TreeUi => {
                let pane = if route == FromFolders::FilesUi {
                    self.window_pane()
                } else {
                    folders
                };
                let args = args.clone();
                self.with_pane(pane, |this| {
                    if this.admit(name, &args, window, cx) {
                        this.carry_out(name, args, window, cx);
                    }
                });
                if route == FromFolders::TreeUi && name == "ui.cursor" {
                    self.show_from_folders(folders, true, window, cx);
                }
                true
            }
            // Named here: none named would be the tree, by `name_pane`
            // inside a menu of the tree (`with_pane`).
            FromFolders::Files => {
                named(args, self.window_pane());
                false
            }
            FromFolders::Tree => {
                named(args, folders);
                false
            }
        }
    }

    /// Show in the files the one folder selected in the Folders pane
    /// (ADR-154, 7): a click or Enter its own step of their history, a
    /// move of the arrows following another one step with it
    /// (`navigate`'s `in_place`). Nothing when it is no single folder, or
    /// the files show it already.
    pub(crate) fn show_from_folders(
        &mut self,
        folders: PaneId,
        walking: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let files = self.window_pane();
        let (to, shown) = {
            let ws = self.app.workspace.read();
            let to = ws.pane(folders).and_then(|p| {
                let mut chosen = p.selection.iter();
                let one = chosen.next()?;
                if chosen.next().is_some() {
                    return None;
                }
                p.leads_to(one)
            });
            let shown = ws.pane(files).and_then(|p| p.location().cloned());
            (to, shown)
        };
        let in_place = walking && self.folders_walking;
        self.folders_walking = walking;
        let Some(to) = to else { return };
        if shown.as_ref().is_some_and(|shown| shown.same_place(&to)) {
            return;
        }
        // Followed already: the tree stays where it is.
        self.folders_followed = Some(to.clone());
        self.run(
            "navigate",
            serde_json::json!({ "location": to.arg(), "pane": files, "in_place": in_place }),
            window,
            cx,
        );
    }

    /// Carry out a command `admit` or `admit_here` let through: `ui.*` the
    /// shell's, everything else the core's.
    fn carry_out(
        &mut self,
        name: &str,
        args: serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A move of the keyboard asked anew, by any way, drops the part one
        // asked before was to take it once drawn (`keys_wanted`).
        if crate::keys_shown::MOVES.contains(&name) {
            self.keys_wanted = None;
        }
        self.carry_out_asked(name, args, None, window, cx);
    }

    /// `carry_out`, a plan command `asked` about what it was at its key
    /// (`shell/planning.rs`), else now. While a plan is made off the
    /// window's thread, anything waits its turn behind it.
    pub(crate) fn carry_out_asked(
        &mut self,
        name: &str,
        args: serde_json::Value,
        asked: Option<skwir_core::app::Asked>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // What it runs, and the work that starts, asks the user in this
        // window, another program's dialog's too (`app::asking_in`, ADR-144,
        // 1): its server's password, its paste's names taken.
        let _asking = skwir_core::app::asking_in(Some(self.pane));
        // Behind a plan being made, what acts waits its turn, what shows
        // runs at once, and what ends the window lets the plan go, as its
        // close button does, and goes at once (`planning::turn`).
        if self.plans.making() {
            match planning::turn(&self.app, self.window_id, name, &args) {
                planning::Turn::Waits => return self.wait_turn(name, args, asked),
                planning::Turn::EndsWindow => self.let_plans_go(cx),
                planning::Turn::Now => {}
            }
        }
        // Settings may contain private paths; never trace their values.
        if !name.starts_with("ui.settings") && !name.starts_with("settings.") {
            tracing::debug!(name, %args, "run");
        }
        // A setting the window changes (a menu's switch, a background
        // chosen) waits behind a save that runs, never refused by it
        // (`settings::remember`); the palette's too.
        if name == "settings.apply"
            && let Some(changes) = args["changes"].as_object()
            && !changes.is_empty()
            && changes.values().all(serde_json::Value::is_string)
        {
            let changes: Vec<(String, String)> = changes
                .iter()
                .map(|(key, value)| (key.clone(), value.as_str().unwrap_or_default().to_owned()))
                .collect();
            return crate::settings::remember_all(self, changes, cx);
        }
        if let Some(ui) = name.strip_prefix("ui.") {
            // Declared as every command is (`commands.rs`): a name or
            // arguments it does not know are refused, never guessed.
            let checked = self.app.commands.check(&Invocation {
                name: name.into(),
                args: args.clone(),
            });
            if let Err(error) = checked {
                self.set_status(error.words(), true, cx);
                return;
            }
            self.run_ui(ui, &args, window, cx);
            cx.notify();
            return;
        }
        // The last tab of the last window, closed from the window (Ctrl+W,
        // the palette, a script asking the window), closes the window, as
        // its close button does (ADR-122): the core keeps a last tab, which
        // only the window lets go of (ADR-115).
        if name == "tab.close" && self.closes_last_window(&args, cx) {
            if self.close_asking(window, cx) {
                window.remove_window();
            }
            return;
        }
        // Answering another program's dialog, `open` is its answer
        // (ADR-141, 5): Enter on a file and a double click choose it, what
        // it names is what is chosen, and nothing opens in another program.
        if name == "open" && self.chooser_open(&args, window, cx) {
            return;
        }
        if name == "open" && self.app.commands.get("open").is_none() {
            self.open_fallback(window, cx);
            return;
        }
        if name == "refresh" {
            self.with_view(|view, shell| view.refresh(shell, cx));
            self.reader_retry_pages();
        }
        let inv = Invocation {
            name: name.into(),
            args,
        };
        // A plan is made on a worker, as asked at the key.
        if planning::plans(&self.app, name) {
            let asked = asked.unwrap_or_else(|| self.asked_now(&inv.args));
            return self.plan_off(inv, asked, None, window, cx);
        }
        let outcome = self.app.dispatch(&inv);
        self.paste_ran(&inv.args, &outcome);
        match outcome {
            // An undo or a redo runs when its turn comes: what it puts back
            // is shown once its run begins (`replays`), known by the id the
            // command answered.
            Ok(Outcome::Value(value)) if matches!(name, "undo" | "redo") => {
                self.asked_replays(&value, &inv.args, cx);
            }
            Ok(Outcome::Done | Outcome::Value(_)) => {}
            Ok(Outcome::Clipboard { text, said }) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.set_status(said, false, cx);
            }
            Ok(Outcome::Files { paths, cut }) => self.put_files_on_clipboard(paths, cut, cx),
            Ok(Outcome::Plan(plan)) => {
                self.making = self.making(plan.id, &inv.args);
                crate::finishing::ran(cx, plan.id, self.window_id);
                self.apply_user_plan(plan, window, cx);
            }
            Err(e) if skwir_core::command::wants_clipboard(&e) => {
                self.run_with_clipboard(inv, asked, window, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
        cx.notify();
    }

    /// Quit and Close Window, which run whatever dialog is open, as the
    /// window's own close button does (`dialog_takes`, `takes_now`).
    fn ends_whatever_is_open(name: &str) -> bool {
        matches!(name, "ui.quit" | "ui.close_window")
    }

    /// Whether `name` runs now, rather than the dialog open taking it:
    /// Settings runs only its own and Up and Down in a list of its (a
    /// long list of choices: the one command every list one picks from
    /// shares); the F1 overview and About, something to read, close
    /// instead of acting unseen. One rule for keys and for what is asked
    /// from elsewhere, which waits for the dialog to close; what is asked
    /// above Settings (a list's record, a password, ADR-086) is walked and
    /// answered by the keys pressed in it (`keyed`), and by them alone.
    /// What is asked from elsewhere waits too while another dialog is open
    /// over the files, as a key pressed meanwhile does nothing
    /// (`dialog_takes`).
    pub(crate) fn takes_now(&self, name: &str, keyed: bool) -> bool {
        // A field's own edit, from its menu, is the field's, in whatever
        // dialog it is: it acts on the field that has the keyboard.
        if name == "ui.field_edit" || Self::ends_whatever_is_open(name) {
            return true;
        }
        if self.settings.is_some() {
            let asked_above = keyed
                && (self.form.is_some()
                    || self.prompt.is_some()
                    || self.confirm.is_some()
                    || self.choose.is_some());
            // A menu the dialog opened (a Exclusions page row's) is walked by
            // the menu's keys, above it.
            name.starts_with("ui.settings")
                || name == "ui.list_move"
                || (self.menu.is_some() && name.starts_with("ui.menu_"))
                || (asked_above && Self::walks_a_dialog(name))
        } else if self.shortcuts.is_some() {
            matches!(name, "ui.shortcuts" | "ui.settings")
        } else if self.about.is_some() {
            name == "ui.about"
        } else {
            keyed || self.dialog_takes(name)
        }
    }

    /// What a form, a prompt, a confirmation or a choice is walked and
    /// answered with (`keymap`'s rows of their places, and the window's
    /// Tab; a dropdown's popup in it): nothing else runs while one is
    /// asked above Settings.
    fn walks_a_dialog(name: &str) -> bool {
        matches!(
            name,
            "ui.toolbar_next"
                | "ui.toolbar_prev"
                | "ui.toolbar_first"
                | "ui.toolbar_last"
                | "ui.toolbar_submenu"
                | "ui.toolbar_activate"
                | "ui.toolbar_close"
                | "ui.accept"
                | "ui.dismiss"
                | "ui.choose_option"
        ) || name.starts_with("ui.form_")
            || name.starts_with("ui.field_")
    }

    /// Whether `name`, a key's or asked from elsewhere, is the dialog's
    /// open over the files (a question, a prompt, a form, a choice, the
    /// palette, the tag editor, the bulk rename, a plan to look over),
    /// true while none is: what walks a dialog, its own keys, F1's list of
    /// them, a menu it opened. Nothing of the window behind its scrim runs
    /// meanwhile (an Alt key, F6, Ctrl+L, a tab's Alt+digit): the keyboard
    /// would leave the dialog open, its Escape and Enter then the window's.
    /// What is pressed in it with the pointer (a tag's color in the tag
    /// editor) is its own and runs as ever. Quit and Close Window run
    /// whatever is open, as the window's own close button does. Settings,
    /// the F1 overview and About keep their own rule (`takes_now`).
    pub(crate) fn dialog_takes(&self, name: &str) -> bool {
        let open = self.palette.is_some()
            || self.choose.is_some()
            || self.tag_editor.is_some()
            || self.bulk.is_some()
            || self.prompt.is_some()
            || self.form.is_some()
            || self.confirm.is_some()
            || (self.review_focus.is_some() && !self.reviews.is_empty());
        !open
            || Self::walks_a_dialog(name)
            || Self::ends_whatever_is_open(name)
            || matches!(
                name,
                "ui.list_move"
                    | "ui.shortcuts"
                    | "ui.tag_editor_apply"
                    | "ui.rename_bulk_next"
                    | "ui.rename_bulk_prev"
                    | "ui.rename_bulk_case"
                    | "ui.review_apply"
                    | "ui.review_cancel"
                    | "ui.review_choose"
                    | "ui.review_name"
                    | "ui.review_toggle"
                    | "ui.review_unsure"
            )
            || (name == "ui.palette" && self.palette.is_some())
            || (self.menu.is_some() && name.starts_with("ui.menu_"))
    }

    /// A switch as it stands: the change waiting to be saved, else the
    /// stored one (`settings::preference`), else `default`.
    fn switch(&self, key: &str, default: bool) -> bool {
        crate::settings::preference(self, key)
            .and_then(|text| text.parse().ok())
            .unwrap_or(default)
    }

    /// A user-initiated plan applies immediately (it is undoable), as a
    /// whole: the executor checks every step first, on its lane, and a
    /// conflict applies nothing and comes back as the toast's error. One
    /// that Undo could not take back (deleting permanently, from anywhere:
    /// Shift+Delete, the trash's Delete, Empty Trash) asks first
    /// ([`asks_first`]).
    pub fn apply_user_plan(&mut self, plan: Plan, window: &mut Window, cx: &mut Context<Self>) {
        // What a plugin found to do over many files is looked over first.
        if plan.asks_review && !plan.is_empty() {
            self.app.propose(plan);
            cx.notify();
            return;
        }
        let asks = self
            .app
            .settings
            .get(skwir_core::settings::DELETE_ASKS)
            .unwrap_or(true);
        if asks_first(&plan, asks) {
            // What it deletes is listed under the question (`deleting.rs`).
            self.confirm_deleting(plan, window, cx);
            return;
        }
        // What it asks as it runs (names taken, room) is asked here.
        let _asking = skwir_core::app::asking_in(Some(self.pane));
        self.cut_applies(plan.id, cx);
        self.app.apply_whole(plan);
        cx.notify();
    }

    /// The panes whose listings the last sync's pump moved, taken.
    pub(crate) fn take_pumped(&mut self) -> Vec<skwir_core::workspace::PaneId> {
        std::mem::take(&mut self.pumped)
    }

    /// Quit (ADR-115). While something runs or waits its turn, ask: Skwir
    /// finishes it without its window (the answer Enter gives, and Quit
    /// again), or stops now. With nothing under way, quit at once: an
    /// action an error stopped, still shown in the strip, is let go.
    /// A window answering another program's dialog offers no Quit: its
    /// Ctrl+Q is the dialog's Cancel (`keymap`, ADR-144, 1).
    pub fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .confirm
            .as_ref()
            .is_some_and(|c| matches!(c.then, Confirmed::Quit))
        {
            self.confirm_accept(window, cx);
        } else if !self.ask_keep_tabs(leaving::Leaving::Quit, window, cx) {
            self.quit_asked(window, cx);
        }
    }

    /// Quit, its tabs' question answered or not to be asked: the edits
    /// going on in other applications asked of first (`leaving.rs`).
    pub(crate) fn quit_asked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ask_end_edits(leaving::Leaving::Quit, window, cx) {
            self.ask_of_what_runs(window, cx);
        }
    }

    /// Quit, once nothing is being edited: asked of what runs, else done.
    pub(crate) fn ask_of_what_runs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if crate::finishing::under_way(&self.app) {
            self.give_way_to_quit(window, cx);
            let question = self.quit_question();
            self.open_confirm(question, Confirmed::Quit, window, cx);
        } else {
            self.stop_and_quit(window, cx);
        }
    }

    /// What is open gives way to Quit's question, which stands alone with
    /// the keyboard, one dialog at a time, never under another that its
    /// Enter would seem to answer: what others asked of the user (a plan
    /// or a question to look over, a form, a password) is set aside
    /// unanswered, asked again if the window is kept, as the window
    /// closing hands it on (`take_held`); what the user opened closes as
    /// Escape closes it (a popup or menu, the F1 overview, About, the
    /// palette, a picker, the tag editor, the bulk rename, a name asked, a
    /// question of theirs). Settings stays, Quit's asked above it as what
    /// a plugin's work waits for is (`takes_now`).
    fn give_way_to_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_review_aside(window, cx);
        self.set_form_aside(window, cx);
        self.set_secret_aside(window, cx);
        self.close_prompt(window, cx);
        self.confirm_dismiss(window, cx);
        self.close_palette(window, cx);
        self.close_choose(window, cx);
        self.close_tag_editor(window, cx);
        self.close_bulk(window, cx);
        self.close_context_menu(window, cx);
        self.close_popups_for_dialog(window, cx);
        if self.shortcuts.is_some() {
            self.toggle_shortcuts(window, cx);
        }
        if self.about.is_some() {
            self.toggle_about(window, cx);
        }
    }

    /// What Quit asks, of what is under way: a plan first, else a task (a
    /// print being sent), else a plan that waits for its server to go on
    /// by itself (ADR-080, 9).
    fn quit_question(&self) -> Words {
        let work = self.work.borrow();
        let tasks = self.app.tasks.running();
        let running = work
            .running
            .first()
            .map(|running| {
                let paused = self.app.executor.is_paused(running.plan);
                (running.title.clone(), paused)
            })
            .or_else(|| tasks.first().map(|task| (task.title.clone(), false)));
        let waiting = self.app.executor.queued();
        if running.is_none() && waiting == 0 && work.waits_for_server() {
            // Nothing runs nor waits its turn: what keeps it waits for
            // its server, the one the strip says stopped when it is that.
            let stopped = work
                .stopped
                .as_ref()
                .filter(|stopped| self.app.executor.waits_for_server(stopped.plan));
            let question = match stopped {
                Some(stopped) => words!(
                    shell_quit_waits_for_server = "{ $action }: this operation waits for its \
                        server to answer again, to go on by itself. Skwir can wait for it \
                        without its window, then quit. Or stop now: it does not go on, and what \
                        it finished stays.",
                    action = stopped.title.heading(),
                    note = "What Quit asks while an operation waits for its server to go on. \
                            action: the operation, by its title, capitalised (Copy to stick), \
                            as a label before what is said of it, never the subject of a verb."
                ),
                None => words!(
                    shell_quit_one_waits_for_server = "An operation waits for its server to \
                        answer again, to go on by itself. Skwir can wait for it without its \
                        window, then quit. Or stop now: it does not go on, and what it \
                        finished stays.",
                    note = "What Quit asks while an operation waits for its server to go on."
                ),
            };
            return question;
        }
        let others = (work.running.len() + tasks.len()).saturating_sub(1);
        crate::toast::quit_question(
            running.as_ref().map(|(title, paused)| (title, *paused)),
            others,
            waiting,
        )
    }

    /// Stop what runs and quit: the window closes at once, and the program
    /// ends once its plans took back what they were in the middle of
    /// (`lib.rs`, `wind_down`). Viewers' windows stay (ADR-151, 4): what
    /// runs is stopped now, and the program ends with the last of them.
    pub(crate) fn stop_and_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.viewer.is_some() || crate::finishing::viewers_besides(cx, self.window_id) {
            self.app.executor.cancel_all();
            for task in self.app.tasks.running() {
                self.app.tasks.cancel(task.id);
            }
            self.close_every_window(window, cx);
            return;
        }
        crate::finishing::stopping(cx);
        self.close_every_window(window, cx);
    }

    /// A signal ended the program (`finishing::end`): what runs stops, and
    /// every window goes, viewers' too.
    pub(crate) fn stop_and_end(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        crate::finishing::stopping(cx);
        self.close_windows(true, window, cx);
    }

    /// The window is about to close (its close button, Quit): what it asks
    /// and was not answered goes to the next window up, or, none being up,
    /// is answered Cancel, as its own Close would (`take_held`,
    /// `finishing::hand_on`); from now on the shell takes nothing (`sync`),
    /// the program taking in what the core sends and asks, which finishes
    /// without the window (`finishing.rs`) or ends. The window goes later
    /// (gpui removes it in a task of its own), and what is asked meanwhile
    /// waits for the next window rather than going with this one: nothing
    /// here reads it (a viewer's size is the placement it keeps,
    /// `window_moved`).
    pub(crate) fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.left {
            return;
        }
        // What a form's grid of icons drew apart goes with the window:
        // GPUI's asset cache is the program's.
        crate::icons::let_go(self.icons.let_go_of_all_apart(), window, cx);
        // Another program's dialog is answered cancelled, unless it was
        // answered, and its window goes from the core, whichever way the
        // window goes (its close button, Ctrl+W, Quit and its answers,
        // ADR-141).
        self.chooser_let_go(skwir_platform::chooser::Answer::Cancelled, cx);
        // A viewer's window keeps its size and goes from the core (ADR-151).
        self.viewer_let_go(cx);
        let held = self.take_held();
        self.left = true;
        // A plan being made for it, and what waited, go with it.
        self.plans.cancel();
        // A window closed with the keyboard may not be told it lost it.
        self.app.set_window_focused(self.window_id, false);
        // What it played stops with it (ADR-122), and the desktop's
        // controls let go of it.
        self.let_go_of_player();
        self.app.thumbnails.forget_asker(self.thumb_asker());
        crate::finishing::left(cx, self.window_id);
        crate::finishing::hand_on(cx, held);
        if crate::finishing::window_count(cx) == 0 {
            self.work.borrow().shown_in(None);
        }
    }

    /// The window's close button, or Ctrl+Shift+W: with other windows of
    /// the user's own up, this one and its tabs go, Reopen closed tab
    /// bringing them back (ADR-122); the last of the user's own leaves as
    /// ADR-115 says, what runs going on without it, kept in the core
    /// (asleep while dialogs' windows are up). Windows answering other
    /// programs' dialogs count for neither: one closing is cancelled, and
    /// goes from the core as it leaves (ADR-141).
    pub(crate) fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.chooser.is_none()
            && self.viewer.is_none()
            && crate::finishing::own_window_count(cx) > 1
            && let Err(error) = self.app.close_window(self.window_id)
        {
            tracing::warn!("a window closes: {error:#}");
        }
        self.leave(window, cx);
    }

    /// Whether `tab.close` with `args` closes this window as its close
    /// button does: its last tab (the tab named, else the one shown), the
    /// window being the last of the user's own up, or one answering
    /// another program's dialog.
    fn closes_last_window(&self, args: &serde_json::Value, cx: &gpui::App) -> bool {
        closes_last_tab(&self.app, self.window_id, args)
            && (self.chooser.is_some()
                || self.viewer.is_some()
                || crate::finishing::own_window_count(cx) <= 1)
    }

    /// Quit's windows: every one goes, this one first, none forgotten by
    /// what is remembered for the next start (`finishing::closed`), but
    /// viewers' windows, which their launches wait on (ADR-151, 4).
    pub(crate) fn close_every_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The user leaves: what is edited in other applications ends as
        // tasks, a viewer's window staying or not (`leaving`).
        self.app.plugins.end_edits(&self.app);
        self.close_windows(false, window, cx);
    }

    /// Every window goes, this one first, viewers' too where `viewers`.
    fn close_windows(&mut self, viewers: bool, window: &mut Window, cx: &mut Context<Self>) {
        let others = if viewers {
            crate::finishing::others(cx, self.window_id)
        } else {
            crate::finishing::others_but_viewers(cx, self.window_id)
        };
        // A viewer's own Quit closes it alone (`run_ui`): one here was
        // asked from elsewhere, and stays unless all go, but in a viewer's
        // own program, whose window it is (Quit's question asked there, a
        // Mac's Dock or logging out: ADR-151, 4).
        if viewers || self.viewer.is_none() || self.views_alone() {
            self.leave(window, cx);
            window.remove_window();
        }
        for other in others {
            cx.defer(move |cx| {
                let _ = other.update(cx, |shell, window, cx| {
                    shell.leave(window, cx);
                    window.remove_window();
                });
            });
        }
    }

    /// All the window took to ask and was not answered, shown or waiting
    /// its turn, and all that waits to be taken in (`Inbox`): what the next
    /// window up takes over, or what is answered Cancel with no window left
    /// (`finishing::hand_on`). Asked again from the start.
    fn take_held(&mut self) -> crate::finishing::Inbox {
        let mut held = crate::finishing::Inbox::default();
        for review in self.reviews.drain(..) {
            match review {
                crate::review::Review::Plan { plan, .. } => held.proposals.push(plan),
                crate::review::Review::Question(question) => held.questions.push(question),
                crate::review::Review::Clashes(clashes) => held.clashes.push(clashes.question),
            }
        }
        let prompted = self.prompt.take().map(|prompt| prompt.kind);
        if let Some(crate::prompts::PromptKind::Secret { id }) = prompted {
            let shown = self
                .secret_shown
                .take()
                .filter(|question| question.id == id);
            match shown {
                Some(question) => held.secrets.push(question),
                None => {
                    self.app.answer_secret(id, None);
                }
            }
        }
        held.secrets.extend(self.secrets.drain(..));
        if let Some(form) = self.form.take() {
            held.forms.push(form.into_asked());
        }
        held.forms.extend(self.forms.drain(..));
        held.front.extend(self.front_waiting.drain(..));
        held.take_in(std::mem::take(&mut self.inbox));
        held
    }

    /// Dispatch and hand back a `Value` (for plugin queries the UI renders).
    pub fn query_value(
        &mut self,
        name: &str,
        args: serde_json::Value,
        cx: &mut Context<Self>,
    ) -> Option<serde_json::Value> {
        match self.app.dispatch(&Invocation {
            name: name.into(),
            args,
        }) {
            Ok(Outcome::Value(v)) => Some(v),
            Ok(_) => None,
            Err(e) => {
                self.set_status(Words::of_error(e), true, cx);
                None
            }
        }
    }

    fn run_ui(
        &mut self,
        name: &str,
        args: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let arg = |k: &str| args.get(k).and_then(|v| v.as_str()).map(str::to_owned);
        match name {
            "chooser_accept"
            | "chooser_cancel"
            | "chooser_last_window"
            | "chooser_filter"
            | "chooser_choice"
            | "chooser_forget_folders" => {
                self.run_chooser(name, args, window, cx);
            }
            "type_end" => self.end_typed(cx),
            // A row of a field's menu, the keyboard back in the field: its
            // keys' action, as they would run it.
            "field_edit" => {
                let edit = args
                    .get("edit")
                    .cloned()
                    .and_then(|edit| serde_json::from_value::<crate::input::Edit>(edit).ok());
                if let Some(edit) = edit {
                    window.dispatch_action(edit.action(), cx);
                }
            }
            "focus_address" => {
                self.omnibox_begin(crate::omnibox::Begin::Path, None, window, cx);
            }
            "focus_pane" => {
                self.close_panel_left(window, cx);
                window.focus(&self.ui().focus, cx);
            }
            "dismiss_floating_panel" => self.dismiss_floating_panel(window, cx),
            "plan_cancel" => self.plan_cancel(window, cx),
            "settings" => self.open_settings(args, window, cx),
            // A dialog's field answers what its keys run itself
            // (`reference::with_help`); the address says what it takes in
            // its card: F1 there, then its keys; its `?` turns it on and
            // off (ADR-137).
            "field_reference" if self.ui().address.read(cx).is_focused(window) => {
                if args.get("field").is_some() {
                    self.omnibox_reference_toggle(window, cx);
                } else {
                    self.omnibox_reference(window, cx);
                }
            }
            // The focused button and the open popup answer these, and a
            // dialog's field that says what it takes its own; one that
            // reaches here found none.
            "toolbar_activate" | "toolbar_close" | "field_reference" | "field_complete" => {}
            // A dialog keeps the keyboard: Tab walks its own controls; a
            // popup over it walks its rows.
            "toolbar_next" | "toolbar_prev"
                if !in_toolbar_popup(window)
                    && self.walk_dialog(name == "toolbar_next", window, cx) => {}
            "toolbar_next" | "toolbar_prev" | "toolbar_first" | "toolbar_last"
                if self.popup_sub_walk(name, window, cx) => {}
            "toolbar_next" => {
                window.focus_next(cx);
                self.reveal_focused_row(window, cx);
            }
            "toolbar_prev" => {
                window.focus_prev(cx);
                self.reveal_focused_row(window, cx);
            }
            "toolbar_first" => {
                self.toolbar_popup_end(false, window, cx);
                self.reveal_focused_row(window, cx);
            }
            "toolbar_last" => {
                self.toolbar_popup_end(true, window, cx);
                self.reveal_focused_row(window, cx);
            }
            "toolbar_menu" => self.toggle_toolbar_menu(args, window, cx),
            "activity" => match args.get("plan").and_then(serde_json::Value::as_u64) {
                Some(plan) => self.show_activity_of(skwir_core::op::PlanId(plan), window, cx),
                None => self.toggle_activity(args, window, cx),
            },
            "activity_earlier" => self.toggle_activity_earlier(cx),
            "activity_cancel_all" => {
                self.activity_cancel_all();
                cx.notify();
            }
            "activity_pause_all" => {
                self.activity_pause_all();
                cx.notify();
            }
            "undo_history" => self.toggle_undo_history(args, window, cx),
            "history_menu" => self.toggle_history_menu(args, window, cx),
            "subfolder_menu" => self.toggle_subfolder_menu(args, window, cx),
            "parents_menu" => self.toggle_parents_menu(args, window, cx),
            "search_chip" => self.toggle_search_chip(args, window, cx),
            name if name.starts_with("settings_") => self.settings_command(name, args, window, cx),
            "shortcuts" => self.toggle_shortcuts(window, cx),
            "about" => {
                let close = args.get("close").and_then(serde_json::Value::as_bool) == Some(true);
                if !close || self.about.is_some() {
                    self.toggle_about(window, cx);
                }
            }
            "ask" => self.open_ask(args, window, cx),
            "choose" => self.open_choose(args, window, cx),
            "choose_option" => self.choose_toggle_option(window, cx),
            name if name.starts_with("menu_") => self.menu_command(name, window, cx),
            "palette" => self.open_palette(window, cx),
            // Up and Down in whichever list has the keyboard: what a
            // question before deleting lists, the names a plan found taken,
            // a review's steps, the palette, a choice, Jump, the tag
            // editor, a long list of choices in Settings, the address's
            // suggestions.
            // Along a grid's row: a form's icons alone have one.
            "list_move" if args.get("across").is_some() => {
                let across = args
                    .get("across")
                    .and_then(serde_json::Value::as_i64)
                    .and_then(|d| isize::try_from(d).ok())
                    .unwrap_or(0);
                self.form_icons_across(across, cx);
            }
            "list_move" => {
                let mv = crate::modal::ListMove::of(args);
                if self.confirm_move(mv, window, cx)
                    || self.clashes_move(mv, cx)
                    || self.review_move(mv, window, cx)
                    || self.form_move(mv, window, cx)
                {
                } else if self.palette.is_some() {
                    self.palette_move(mv, cx);
                } else if self.choose.is_some() {
                    self.choose_move(mv, cx);
                } else if self.tag_editor.is_some() {
                    self.tag_editor_move(mv, cx);
                } else if self.settings.is_some() {
                    self.settings_command("settings_list_move", args, window, cx);
                } else {
                    self.omnibox_move(mv, window, cx);
                }
            }
            "rename_prompt" => {
                let (single, place) = {
                    let ws = self.app.workspace.read();
                    ws.pane(self.pane)
                        .and_then(|p| {
                            let mut it = p.selection.iter();
                            let id = it.next()?;
                            if it.next().is_some() {
                                return None;
                            }
                            let name = p.entry(id).map(|e| e.name_str().into_owned());
                            Some((name, p.location_of(id)))
                        })
                        .unwrap_or_default()
                };
                // A place (a tag's) is renamed as its location says; what is
                // no file (`Verbs::open`), never as the folder it leads to.
                let opens = self.app.opens_with(self.pane).is_some();
                if place.is_some() || opens {
                    let rename = place.filter(|_| !opens);
                    match rename.and_then(|place| self.app.verbs(&place).rename) {
                        Some(rename) => {
                            self.run(&rename.command.name, rename.command.args, window, cx);
                        }
                        None => self.set_status(
                            words!(
                                shell_cannot_rename = "This cannot be renamed",
                                note = "Said where F2 asks to rename a place that cannot be."
                            ),
                            true,
                            cx,
                        ),
                    }
                    return;
                }
                match single {
                    Some(name) => {
                        // The stem selected, so typing keeps the extension.
                        let stem = name.rfind('.').filter(|&i| i > 0).unwrap_or(name.len());
                        let pane = self.pane;
                        let ask = serde_json::json!({
                            "title": words!(
                                shell_rename_title = "Rename",
                                note = "The title of the dialog renaming a file."
                            )
                            .to_data(),
                            "accept": words!(
                                shell_rename_accept = "Rename",
                                note = "The button of the dialog renaming a file that renames it."
                            )
                            .to_data(),
                            "placeholder": words!(
                                shell_rename_placeholder = "New name",
                                note = "What the field of the dialog renaming a file shows while \
                                        empty."
                            )
                            .to_data(),
                            "text": name,
                            "select": [0, stem],
                            "command": "rename",
                            "args": { "pane": pane },
                            "field": "new_name",
                        });
                        self.open_ask(&ask, window, cx);
                    }
                    None => self.set_status(
                        words!(
                            shell_rename_one = "select exactly one entry to rename",
                            note = "Said where F2 asks to rename and not one entry is selected."
                        ),
                        true,
                        cx,
                    ),
                }
            }
            "new_file_prompt" => {
                let pane = self.pane;
                let ask = serde_json::json!({
                    "title": words!(
                        shell_new_file_title = "New file",
                        note = "The title of the dialog making a new file."
                    )
                    .to_data(),
                    "accept": words!(
                        shell_new_file_accept = "Create",
                        note = "The button of the dialog making a new file that makes it."
                    )
                    .to_data(),
                    "placeholder": words!(
                        shell_new_file_placeholder = "File name, or a folder name ending in /",
                        note = "What the field of the dialog making a new file shows while empty: \
                                a name ending in / makes a folder."
                    )
                    .to_data(),
                    "command": "new_file",
                    "args": { "pane": pane },
                    "field": "name",
                });
                self.open_ask(&ask, window, cx);
            }
            "find" => {
                let backward = args
                    .get("backward")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                let origin = self.cursor_id();
                let title = if backward {
                    words!(
                        shell_find_before = "Find before",
                        note = "The title of the prompt finding a name before the cursor."
                    )
                } else {
                    words!(
                        shell_find = "Find",
                        note = "The title of the prompt finding a name after the cursor."
                    )
                };
                self.open_prompt(
                    PromptKind::Find { origin, backward },
                    title,
                    "",
                    None,
                    window,
                    cx,
                );
            }
            "find_next" => {
                let delta = args
                    .get("delta")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(1);
                match self.last_find.clone() {
                    Some((pattern, _)) => match self.find_from(None, &pattern, delta < 0) {
                        Some(ix) => self.cursor_to_found(ix as isize, Step::Follow, window, cx),
                        None => self.set_status(
                            words!(
                                shell_find_none = "No name holds { $pattern }",
                                pattern = skwir_core::words::Name(pattern.clone()),
                                note = "Said where Find again finds no name holding what was \
                                        typed (pattern, as typed)."
                            ),
                            false,
                            cx,
                        ),
                    },
                    None => self.set_status(
                        words!(
                            shell_find_nothing = "Nothing to find again: press / first",
                            note = "Said where Find again is asked before anything was found."
                        ),
                        false,
                        cx,
                    ),
                }
            }
            "cursor" => self.cursor_command(args, window, cx),
            "cursor_pick" => {
                let advance = args
                    .get("advance")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(true);
                self.pick_cursor(advance, window, cx);
            }
            "mkdir_prompt" => {
                let pane = self.pane;
                let ask = serde_json::json!({
                    "title": words!(
                        shell_new_folder_title = "New folder",
                        note = "The title of the dialog making a new folder."
                    )
                    .to_data(),
                    "accept": words!(
                        shell_new_folder_accept = "Create",
                        note = "The button of the dialog making a new folder that makes it."
                    )
                    .to_data(),
                    "placeholder": words!(
                        shell_new_folder_placeholder = "Folder name",
                        note = "What the field of the dialog making a new folder shows while \
                                empty."
                    )
                    .to_data(),
                    "command": "mkdir",
                    "args": { "pane": pane },
                    "field": "name",
                });
                self.open_ask(&ask, window, cx);
            }
            // A new place where the location shown makes them (a tag in
            // the one shown), as it says (`Verbs::create`).
            "create_here" => match self.ui().place.verbs.create.clone() {
                Some(create) => self.run(&create.command.name, create.command.args, window, cx),
                None => self.set_status(
                    words!(
                        shell_nothing_new = "Nothing new can be made here",
                        note = "Said where a new place is asked for where the location shown \
                                makes none."
                    ),
                    true,
                    cx,
                ),
            },
            // The address field, in search: where it looks as a pill, and a
            // text to start from (`content:`) typed after.
            "search" => {
                self.omnibox_begin(crate::omnibox::Begin::Search, arg("text"), window, cx);
            }
            // The same, this folder only: its words filter it.
            "filter" => {
                self.omnibox_begin(crate::omnibox::Begin::Filter, arg("text"), window, cx);
            }
            "omnibox_submit" => {
                let flag =
                    |name: &str| args.get(name).and_then(serde_json::Value::as_bool) == Some(true);
                self.omnibox_submit(flag("everywhere"), flag("open"), window, cx);
            }
            // Tab in the address field: what is typed completed.
            "omnibox_complete" => self.omnibox_complete(cx),
            // Tab in a dialog's Save as: the folder typed completed.
            "form_complete" => self.form_complete(window, cx),
            // Alt+Up there: the folder above, as Alt+Up goes up in a pane.
            "form_up" => self.form_up(window, cx),
            // Alt+Down in the address field: where else words could search.
            "omnibox_scopes" => self.omnibox_scopes(cx),
            // Shift+Delete there: a recent search forgotten.
            "omnibox_forget" => self.omnibox_forget(window, cx),
            "tags_prompt" => {
                let entries = args
                    .get("entries")
                    .and_then(|e| serde_json::from_value(e.clone()).ok());
                let text = arg("text");
                self.open_tag_editor(entries, text, window, cx);
            }
            // A value to copy, from a link beside it (Properties).
            "copy_text" => {
                if let Some(text) = arg("text") {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    // What it is: words as their data (the window's own,
                    // said in its language), or text as its caller wrote it.
                    let said = match copied_what(args) {
                        Some(what) => words!(
                            shell_copied_what = "Copied { $what }",
                            what = what,
                            note = "Said once a value is copied; what: what it is, as the \
                                    link that copied it says it (the SHA-256)."
                        ),
                        None => words!(
                            shell_copied_text = "Copied text",
                            note = "Said once a text is copied from a link beside it."
                        ),
                    };
                    self.set_status(said, false, cx);
                }
            }
            "compare_copied" => {
                if let Some(text) = arg("text") {
                    let copied = cx
                        .read_from_clipboard()
                        .and_then(|item| item.text())
                        .unwrap_or_default();
                    let (said, wrong) = compared(&text, &copied, copied_what(args));
                    self.set_status(said, wrong, cx);
                }
            }
            "tag_editor_apply" => self.tag_editor_apply(window, cx),
            // An address followed (a document's link, one found in text,
            // where a file was downloaded from), opened by the desktop when
            // the user asks: skwir fetches nothing (ADR-020).
            "open_url" => self.open_address(&arg("url").unwrap_or_default(), cx),
            // A file shown in its folder, from a link.
            "reveal" => self.reveal_command(args, window, cx),
            // Jump is the address field, places first (ADR-098).
            "jump" => self.omnibox_begin(crate::omnibox::Begin::Jump, None, window, cx),
            "rename_bulk_prompt" => self.open_bulk(window, cx),
            "rename_bulk_next" => self.bulk_focus_next(1, window, cx),
            "rename_bulk_prev" => self.bulk_focus_next(-1, window, cx),
            "rename_bulk_case" => {
                let delta = args
                    .get("delta")
                    .and_then(serde_json::Value::as_i64)
                    .and_then(|d| isize::try_from(d).ok());
                self.bulk_case(delta, window, cx);
            }
            "review_apply" => self.clashes_apply(window, cx),
            "review_choose" => {
                let delta = args
                    .get("delta")
                    .and_then(serde_json::Value::as_i64)
                    .and_then(|d| isize::try_from(d).ok())
                    .unwrap_or(1);
                self.clashes_choose(delta, cx);
            }
            "review_cancel" => self.review_cancel(cx),
            "review_toggle" => self.review_toggle(cx),
            "review_name" => self.clashes_name(window, cx),
            "review_unsure" => self.review_unsure(cx),
            "usage_refresh" => self.refresh_usage(cx),
            "usage_mode" => {
                if let Some(mode) = args
                    .get("mode")
                    .and_then(|m| serde_json::from_value(m.clone()).ok())
                {
                    self.usage_mode = mode;
                    self.remember_session();
                    cx.notify();
                }
            }
            "timeline" => self.toggle_timeline(cx),
            "terminal" => self.toggle_terminal(window, cx),
            "terminal_copy" => self.terminal_copy(cx),
            "terminal_paste" => self.terminal_paste(args, window, cx),
            "terminal_select_all" => {
                self.terminal_input(skwir_core::terminal::Input::SelectAll);
            }
            "terminal_clear" => self.terminal_input(skwir_core::terminal::Input::ClearHistory),
            "terminal_menu" => self.open_terminal_menu(None, None, window, cx),
            "terminal_paths" => self.terminal_type_selection(window, cx),
            "terminal_page" => self.terminal_page(args),
            "terminal_links" => self.label_terminal_links(cx),
            "terminal_escape" => self.terminal_escape(cx),
            "timeline_bucket" => {
                let b = arg("bucket").unwrap_or_else(|| "month".into());
                self.timeline_set_bucket(&b, cx);
            }
            "timeline_subtree" => self.timeline_toggle_subtree(cx),
            "timeline_pan" => {
                if let Some(toward) = arg("toward") {
                    self.timeline_pan_toward(&toward, cx);
                }
            }
            "timeline_measure" => {
                if let Some(by) = arg("by") {
                    self.timeline_set_measure(&by, cx);
                }
            }
            "timeline_date" => {
                if let Some(date) = arg("date") {
                    self.timeline_set_date(&date, cx);
                }
            }
            "timeline_cursor" => {
                let by = args
                    .get("by")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(0);
                let extend = args
                    .get("extend")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                self.timeline_cursor(by, arg("to").as_deref(), extend, cx);
            }
            "timeline_list" => self.timeline_list(window, cx),
            "split" => self.split_command(args, window, cx),
            "layout" => self.layout_command(args, cx),
            "focus_other_pane" => self.focus_other_pane(window, cx),
            "copy_other" => self.send_to_other_pane("copy", window, cx),
            "move_other" => self.send_to_other_pane("move", window, cx),
            "give_other" => self.ask_other_pane(window, cx),
            "accept" => self.confirm_accept(window, cx),
            "dismiss" => self.confirm_dismiss(window, cx),
            "toggle_sidebar" => self.toggle_sidebar(window, cx),
            "toggle_folders" => {
                let way = arg("way");
                let follow = args.get("follow").and_then(serde_json::Value::as_bool);
                self.toggle_folders(way.as_deref(), follow, cx);
            }
            "sidebar_section" => self.sidebar_section(args, cx),
            "sidebar_place" => self.sidebar_place(args, cx),
            "focus_sidebar" => self.focus_sidebar(window, cx),
            "focus_preview" => self.focus_preview(window, cx),
            "focus_player" => self.focus_player(window, cx),
            "focus_timeline" => self.focus_timeline(window, cx),
            "focus_next_part" => self.focus_next_part(window, cx),
            "sidebar_key" => {
                if let Some(key) = arg("key") {
                    self.sidebar_key(&key, window, cx);
                }
            }
            "context_menu" => self.open_context_menu_here(window, cx),
            "view" => {
                // With a location, shown there (the sidebar's All Tags).
                if let Some(location) = args.get("location").filter(|l| !l.is_null()) {
                    self.run(
                        "navigate",
                        serde_json::json!({ "location": location }),
                        window,
                        cx,
                    );
                }
                let id = arg("id").unwrap_or_else(|| view::FIRST.into());
                self.set_view(&id, cx);
            }
            "columns" => {
                if let Some(key) = arg("key") {
                    self.toggle_column(&key, cx);
                }
            }
            "columns_reset" => self.reset_column_widths(cx),
            "select_group" => {
                let group = args
                    .get("group")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok());
                let add = args
                    .get("add")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                let pane = args
                    .get("pane")
                    .and_then(|p| serde_json::from_value(p.clone()).ok())
                    .unwrap_or(self.pane);
                self.with_pane(pane, |this| this.select_group(group, add, window, cx));
            }
            "grid_caption" => {
                if let Some(key) = arg("key") {
                    self.toggle_grid_caption(&key, cx);
                }
            }
            "view_button" => {
                if let Some(id) = arg("id") {
                    let on = args.get("on").and_then(serde_json::Value::as_bool);
                    self.set_view_button(&id, on, cx);
                }
            }
            "view_buttons_reset" => {
                self.save_view_buttons(crate::address::ViewButtons::default(), cx);
            }
            "view_buttons_shown" => {
                let on = args
                    .get("on")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(!self.prefs.view_buttons_shown);
                self.prefs.view_buttons_shown = on;
                cx.notify();
                let key = crate::settings::VIEW_BUTTONS_SHOWN_KEY;
                crate::settings::remember(self, key, on.to_string(), cx);
            }
            "up_button" => {
                let on = args
                    .get("on")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(!self.prefs.up_button);
                self.prefs.up_button = on;
                cx.notify();
                crate::settings::remember(self, crate::settings::UP_BUTTON_KEY, on.to_string(), cx);
            }
            "preview_header" | "peek_header" => {
                let panel = name == "preview_header";
                let shown = if panel {
                    self.prefs.preview_header
                } else {
                    self.prefs.peek_header
                };
                let on = args
                    .get("on")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(!shown);
                let key = if panel {
                    self.prefs.preview_header = on;
                    crate::settings::PREVIEW_HEADER_KEY
                } else {
                    self.prefs.peek_header = on;
                    crate::settings::PEEK_HEADER_KEY
                };
                cx.notify();
                crate::settings::remember(self, key, on.to_string(), cx);
            }
            "grid_pack_folders" => {
                self.prefs.grid_pack_folders = !self.prefs.grid_pack_folders;
                let on = self.prefs.grid_pack_folders.to_string();
                crate::settings::remember(self, crate::settings::GRID_PACK_FOLDERS_KEY, on, cx);
                cx.notify();
            }
            "grid_fill" => self.toggle_grid_fill(cx),
            "quick_filters" => self.toggle_quick_filters(cx),
            "full_width" => self.toggle_full_width(cx),
            "printed_pages" => {
                let on = args
                    .get("on")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(!self.prefs.printed_pages);
                self.set_printed_pages(on, window, cx);
            }
            "wrap_lines" => {
                let on = args
                    .get("on")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(!self.prefs.wrap_lines);
                self.set_wrap_lines(on, cx);
            }
            "text_continuous" => {
                let on = args
                    .get("on")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(!self.prefs.text_continuous);
                self.set_text_continuous(on, cx);
            }
            "contents_pin" => {
                let on = args
                    .get("on")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(!self.prefs.contents_pinned);
                self.set_contents_pinned(on, cx);
            }
            "model_perspective" | "model_smooth" => {
                let mut look = self.prefs.model_look;
                let switch = if name == "model_perspective" {
                    &mut look.perspective
                } else {
                    &mut look.smooth
                };
                *switch = args
                    .get("on")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(!*switch);
                self.set_model_look(look, cx);
            }
            "zoom" => {
                let dir = arg("dir").unwrap_or_else(|| "reset".into());
                self.zoom_step(&dir, cx);
            }
            "text_size" => {
                let part = arg("part").unwrap_or_else(|| "files".into());
                let dir = arg("dir").unwrap_or_else(|| "reset".into());
                match crate::sizes::Part::named(&part) {
                    Some(part) => self.text_size_step(part, &dir, cx),
                    None => {
                        self.set_status(
                            words!(
                                shell_no_such_part = "No part of the window is called { $part }",
                                part = part,
                                note = "Said where ui.text_size names a part that is none; part: \
                                        as given (files, reading)."
                            ),
                            true,
                            cx,
                        );
                    }
                }
            }
            "inspect" => self.inspect_command(args, window, cx),
            "media_control" => self.media_control(args, cx),
            "media_play" => self.media_play(window, cx),
            "media_pin" => self.media_pin(cx),
            "media_keep_playing" => {
                let on = args.get("on").and_then(serde_json::Value::as_bool);
                self.set_keep_playing(on.unwrap_or(!self.prefs.player.keep_playing), cx);
            }
            "media_autoplay" => {
                let on = args.get("on").and_then(serde_json::Value::as_bool);
                self.set_autoplay(on.unwrap_or(!self.prefs.player.autoplay), cx);
            }
            "media_continue" => {
                let mode = args
                    .get("mode")
                    .and_then(serde_json::Value::as_str)
                    .map_or_else(
                        || self.prefs.player.continue_with.next(),
                        crate::player::Continue::parse,
                    );
                self.set_continue(mode, window, cx);
            }
            "player_volume" => {
                let delta = args.get("delta").and_then(serde_json::Value::as_f64);
                self.player_volume_by(delta.unwrap_or(0.), cx);
            }
            "volume_step" => {
                let delta = args.get("delta").and_then(serde_json::Value::as_f64);
                self.volume_step(delta.unwrap_or(0.), window, cx);
            }
            "player" => {
                let request = args.get("request").cloned().unwrap_or_default();
                match serde_json::from_value(request) {
                    Ok(request) => self.player_request(request, window, cx),
                    Err(error) => self.set_status(Words::of_error(error.into()), true, cx),
                }
            }
            "media_step" => {
                let delta = args
                    .get("delta")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(1);
                self.media_step(delta, window, cx);
            }
            "media_scrub" => self.media_scrub(args, cx),
            // Back to the files, as from every part of the window (issue
            // #36): the whole screen left first; peek, a viewer and another
            // program's dialog close it as their Escape does.
            "media_escape" => {
                if self.preview.fullscreen.is_some() {
                    self.leave_fullscreen(window, cx);
                } else if self.preview.peek || self.viewer.is_some() || self.chooser.is_some() {
                    self.preview_close(window, cx);
                } else {
                    window.focus(&self.ui().focus, cx);
                }
            }
            "preview_fullscreen" => self.preview_fullscreen(window, cx),
            "fullscreen_controls" => self.fullscreen_controls(window, cx),
            "fullscreen_step" => self.fullscreen_step(
                args.get("delta")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(1),
                window,
                cx,
            ),
            "slideshow" => self.slideshow(window, cx),
            "slideshow_pace" => {
                if let Some(seconds) = args.get("seconds").and_then(serde_json::Value::as_u64) {
                    self.slideshow_pace(seconds, window, cx);
                }
            }
            "preview_page" => self.preview_page(
                args.get("delta")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(1)
                    .clamp(-1, 1) as i32,
                window,
                cx,
            ),
            "preview_scroll" => {
                if let Some(to) = arg("to") {
                    self.preview_scroll(&to, window, cx);
                }
            }
            "preview_seek" => self.preview_seek(
                args.get("delta")
                    .and_then(serde_json::Value::as_f64)
                    .filter(|v| v.is_finite())
                    .unwrap_or(5.0),
                cx,
            ),
            "preview_zoom" => {
                self.preview_zoom(arg("dir").as_deref().unwrap_or("reset"), window, cx);
            }
            "map_pan" => {
                let step = |key| {
                    args.get(key)
                        .and_then(serde_json::Value::as_f64)
                        .filter(|v| v.is_finite())
                        .map_or(0., |v| v.clamp(-10., 10.))
                };
                self.map_pan(step("dx"), step("dy"), cx);
            }
            "map_point" => {
                let delta = args.get("delta").and_then(serde_json::Value::as_i64);
                self.map_point(delta.map_or(1, |d| d.clamp(-1, 1) as isize), cx);
            }
            "model_turn" | "model_pan" => {
                let step = |key| {
                    args.get(key)
                        .and_then(serde_json::Value::as_f64)
                        .filter(|v| v.is_finite())
                        .map_or(0., |v| v.clamp(-10., 10.) as f32)
                };
                let (dx, dy) = (step("dx"), step("dy"));
                if name == "model_turn" {
                    self.model_turn(dx, dy, cx);
                } else {
                    self.model_pan(dx, dy, cx);
                }
            }
            "map_open" => self.map_open_external(cx),
            "map_view_fit" => self.map_view_fit(cx),
            "map_view_spread" => self.map_view_spread(cx),
            "map_view_search_area" => self.map_view_search_area(window, cx),
            "toggle_preview" => self.toggle_preview(window, cx),
            "preview_close" => self.preview_close(window, cx),
            "reader_continuous" => self.reader_continuous(window, cx),
            "reader_drag" => self.reader_drag(cx),
            "reader_pointer" => self.reader_pointer(
                args.get("phase")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("up"),
                args.get("page")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|p| u32::try_from(p).ok())
                    .unwrap_or(self.preview.page),
                args.get("x")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.) as f32,
                args.get("y")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.) as f32,
                window,
                cx,
            ),
            "reader_page" => self.preview_go_page(
                args.get("page")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(1),
                cx,
            ),
            "preview_menu" => self.preview_menu(args, window, cx),
            "toolbar_submenu" => self.toolbar_submenu(args, window, cx),
            "note" => self.note_command(args, window, cx),
            "preview_goto" => self.preview_goto(window, cx),
            "reader_page_submit" => self.reader_page_submit(window, cx),
            "reader_page_cancel" => self.reader_page_cancel(window, cx),
            "preview_open_external" => self.preview_open_external(cx),
            "preview_copy_path" => self.preview_copy_path(cx),
            "preview_invoke" => self.preview_invoke(args, window, cx),
            "properties" => self.properties(window, cx),
            "properties_count" => self.properties_count(args, cx),
            "properties_fold" => self.properties_fold(args, cx),
            "preview_copy" => self.preview_copy(window, cx),
            "preview_select_all" => self.preview_select_all(window, cx),
            "preview_contents" => self.preview_contents(window, cx),
            "preview_find" => self.preview_find(window, cx),
            "preview_find_close" => self.preview_find_close(window, cx),
            "reader_search" => self.reader_search(cx),
            "preview_match" => self.preview_match(
                args.get("delta")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(1)
                    .clamp(-1, 1) as i32,
                window,
                cx,
            ),
            "reader_link" => self.reader_link(
                args.get("index")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(usize::MAX),
                args.get("tab").and_then(serde_json::Value::as_bool) == Some(true),
                args.get("page")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|p| u32::try_from(p).ok()),
                window,
                cx,
            ),
            "cursor_toggle" => self.toggle_cursor(window, cx),
            "peek" => self.peek_command(window, cx),
            "peek_close" => self.close_peek(window, cx),
            "viewer_step" => {
                // Given one file, the steps go through its folder, as
                // peek's do (ADR-151, 4).
                let delta = args
                    .get("delta")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(1);
                if !self.viewer_step(delta, cx) {
                    let to = if delta < 0 { "previous" } else { "next" };
                    self.run_ui("cursor", &serde_json::json!({ "to": to }), window, cx);
                }
            }
            "viewer_reveal" => self.viewer_reveal(cx),
            // A viewer's Quit closes it, whichever program it is in: the
            // user's windows stay (ADR-151, 4).
            "quit" if self.viewer.is_some() => {
                self.close_window(window, cx);
                window.remove_window();
            }
            "quit" => self.quit(window, cx),
            "restart" => self.restart(window, cx),
            "close_window" => {
                if self.close_asking(window, cx) {
                    window.remove_window();
                }
            }
            "maximize_window" => window.zoom_window(),
            "minimize_window" => window.minimize_window(),
            // Declared (`commands.rs`) but carried out nowhere: a mistake
            // the test of the declarations catches.
            other => self.set_status(
                words!(
                    shell_not_carried_out = "ui.{ $command } is not carried out here",
                    command = other,
                    note = "Said where the window is asked a command it declares but does not \
                            carry out; ui.{ $command } is the command's id."
                ),
                true,
                cx,
            ),
        }
    }

    /// `open` through the open-with plugin, or the built-in fallback.
    pub fn open_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.app.commands.get("open").is_some() {
            self.run("open", serde_json::json!({}), window, cx);
        } else {
            self.open_fallback(window, cx);
        }
    }

    /// Without an `open` command: enter a single selected directory, ignore files.
    fn open_fallback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Where opening is not showing where it leads (`Verbs::open`).
        if let Some(opens) = self.ui().place.verbs.open.clone() {
            let ids: Vec<skwir_core::EntryId> = {
                let ws = self.app.workspace.read();
                ws.pane(self.pane)
                    .map(|p| p.selection.iter().collect())
                    .unwrap_or_default()
            };
            let opens = opens.with("pane", self.pane).with("ids", ids);
            self.run(&opens.name, opens.args.clone(), window, cx);
            return;
        }
        let target = {
            let ws = self.app.workspace.read();
            ws.pane(self.pane).and_then(|p| {
                let mut it = p.selection.iter();
                let id = it.next()?;
                if it.next().is_some() {
                    return None;
                }
                let e = p.entry(id)?;
                if !e.is_dir() {
                    return None;
                }
                // A place opens where it leads.
                match p.location_of(id) {
                    Some(place) => Some(serde_json::json!(place.to_string())),
                    None => p
                        .path_of(id)
                        .map(|path| serde_json::json!(PathArg::from(path))),
                }
            })
        };
        if let Some(location) = target {
            self.run(
                "navigate",
                serde_json::json!({ "location": location, "pane": self.pane }),
                window,
                cx,
            );
        }
    }

    /// Apply core events and refresh derived state. Called when the core
    /// wakes the shell (whether or not the window can draw) and first in
    /// `render`, for what the user did since; a second call finds nothing
    /// new to apply.
    /// The look again, from the settings and the desktop's style: what
    /// was measured in a font or at a text size that changed is measured
    /// again (the preview's rows, as its own text size change does,
    /// `inspector.rs`); the rest is laid out in the theme's fonts and
    /// sizes as it is drawn.
    fn resolve_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Taken in up to now: what the settings declared again here, to say
        // what the look came to, is taken in too, so that saying it starts
        // no second pass (`theme_inputs_of`).
        let current = self.theme_revision == theme_inputs_of(&self.app);
        let was = (cx.global::<Theme>().families(), cx.global::<Theme>().sizes);
        let theme = Theme::resolve(
            &self.app,
            crate::desktop_style::appearance(cx),
            cx.text_system(),
        );
        let now = (theme.families(), theme.sizes);
        // Icons in KDE's color scheme drawn in other colors go once no
        // palette is shown before it is taken.
        let previewing =
            crate::settings::previewed(&self.app.settings, crate::settings::COLORS_FROM_KEY)
                .is_some();
        crate::icons::colors_now(&theme, previewing, window, cx);
        // The window is written at the interface's size (ADR-117).
        window.set_rem_size(now.1.rem(crate::sizes::Part::Interface));
        show_behind(&theme, window);
        cx.set_global(theme);
        let declared = show_resolved(&self.app, cx);
        if current {
            self.theme_revision += declared;
        }
        if now.0 != was.0 {
            let fonts = &now.0;
            tracing::info!(ui = %fonts.ui, reading = %fonts.reading, code = %fonts.code, "fonts");
        }
        if now.1 != was.1 {
            tracing::info!(sizes = ?now.1, "text sizes");
        }
        if now != was {
            self.preview.remeasure();
            cx.refresh_windows();
        }
        let reading = |sizes: &crate::sizes::Sizes| sizes.of(crate::sizes::Part::Reading);
        if (reading(&now.1) - reading(&was.1)).abs() > f32::EPSILON {
            self.reading_size_changed(window, cx);
        }
    }

    pub(crate) fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Left: what the core sends and asks is the program's to take in.
        if self.left {
            return;
        }
        let report = self.app.pump_report();
        self.pumped.extend_from_slice(&report.panes_changed);
        self.sync_pumped(report.applied, window, cx);
    }

    /// Whether the program took something for this window, or its tabs
    /// moved: a sync to do though no wake named it (`finishing::woken`).
    pub(crate) fn has_to_sync(&self) -> bool {
        !self.inbox.is_empty() || self.app.workspace.read().revision() != self.tabs_revision
    }

    /// `sync`, the listings pumped already (`finishing::woken`, once for
    /// every window: never one window's turn each per wake).
    pub(crate) fn sync_pumped(
        &mut self,
        applied: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.left {
            return;
        }
        // Another program's dialog the program gave up goes, its window
        // with it; so does a viewer whose launch went (ADR-151, 1).
        self.chooser_sync(window, cx);
        if self.left || self.viewer_sync(window, cx) {
            return;
        }
        let t0 = Instant::now();
        self.sync_views();
        self.sync_place_views();
        // A folder that is a place is drawn as its place (`PlaceIcons`).
        self.icons.follow_places(&self.app.registry.places);
        self.sync_keymap(cx);
        // What the program took from the core for this window
        // (`finishing::deliver`).
        let inbox = std::mem::take(&mut self.inbox);
        // A save asked before the commands just taken may still run: while
        // a window is open, `settings.apply` answers once it has begun and
        // saves on a worker. Asked before the settings are read below, so
        // one not running now has been taken in by them.
        let saving = self.app.settings.save_status().1 == skwir_core::settings::SaveState::Saving;
        self.take_plans(inbox.taken, cx);
        // An open menu fills in, whose source learned more, or whose check
        // began a plan that ended.
        self.refill_menus(window, cx);
        for n in inbox.notifications {
            let error = matches!(n.level, NotifyLevel::Error | NotifyLevel::Warning);
            if let (Some(key), true) = (&n.setting, error) {
                self.set_status_about(n.text, key, cx);
                continue;
            }
            if n.actions.is_empty() {
                self.set_status(n.text, error, cx);
                continue;
            }
            // Something done outside the journal, with its own way back,
            // something to know, with what to do about it, or a question
            // that may wait, staying until answered or closed.
            let toast = crate::toast::Toast::new(
                n.text,
                match n.level {
                    NotifyLevel::Error | NotifyLevel::Warning => crate::toast::Tone::Error,
                    NotifyLevel::Done => crate::toast::Tone::Success,
                    NotifyLevel::Info => crate::toast::Tone::Info,
                },
                n.actions
                    .into_iter()
                    .map(|action| crate::toast::Action {
                        label: action.label,
                        command: action.command.name.to_string(),
                        args: action.command.args,
                        answers: action.answers,
                    })
                    .collect(),
            );
            if n.stays {
                let asked = n
                    .owner
                    .zip(n.question)
                    .map(|(owner, question)| crate::toast::Asked { owner, question });
                self.stand(toast, asked, cx);
            } else {
                self.toast(toast.said_by(n.owner), cx);
            }
        }
        self.follow_owners(cx);
        self.pending = self.app.pending.get();
        self.sync_clipboard_files(cx);
        // What the theme is made of (`theme_inputs_of`), counted up, never
        // down (ADR-071, ADR-118).
        let revision = theme_inputs_of(&self.app);
        if revision != self.theme_revision {
            self.theme_revision = revision;
            self.resolve_theme(window, cx);
            self.tag_colors = crate::tags::TagColors::read(&self.app);
            self.tag_pins = crate::tags::TagPins::read(&self.app);
            self.tag_fields = self
                .app
                .settings
                .get(skwir_core::metadata::TAG_EXCLUSIVE_SETTING)
                .unwrap_or_default();
            self.view_buttons = crate::address::ViewButtons::read(&self.app);
            self.prefs.friendly_dates = self
                .app
                .settings
                .get::<String>(crate::settings::DATES_KEY)
                .is_none_or(|format| format != "iso");
            // Every date said for the window follows it, the plugins' too.
            skwir_core::locale::set_iso_dates(!self.prefs.friendly_dates);
            // What the window saves itself is read as it stands, a change
            // still waiting its turn included (`settings::remember`).
            self.prefs.grid_pack_folders =
                self.switch(crate::settings::GRID_PACK_FOLDERS_KEY, false);
            self.prefs.grid_fill = self.switch(crate::settings::GRID_FILL_KEY, false);
            self.prefs.hidden_look = crate::views::entry::HiddenLook::named(
                self.app
                    .settings
                    .get::<String>(crate::settings::HIDDEN_LOOK_KEY)
                    .as_deref(),
            );
            self.prefs.view_buttons_shown =
                self.switch(crate::settings::VIEW_BUTTONS_SHOWN_KEY, true);
            self.prefs.up_button = self.switch(crate::settings::UP_BUTTON_KEY, false);
            self.prefs.single_tab = self
                .app
                .settings
                .get::<bool>(crate::settings::SINGLE_TAB_KEY)
                .unwrap_or(false);
            self.prefs.tabs_in_sidebar = self
                .app
                .settings
                .get::<String>(crate::settings::TABS_AT_KEY)
                .is_some_and(|at| at == crate::settings::TABS_IN_SIDEBAR);
            self.prefs.folders = crate::sidebar::FoldersWay::named(
                self.app
                    .settings
                    .get::<String>(crate::settings::FOLDERS_KEY)
                    .as_deref(),
            );
            // The way F7 brings back is the last shown, however it was
            // chosen: F7, the headings' menu, Settings, another window
            // (ADR-155, 1).
            if self.prefs.folders != crate::sidebar::FoldersWay::Off {
                self.folders_last = self.prefs.folders;
            }
            self.prefs.folders_follow = self.switch(crate::settings::FOLDERS_FOLLOW_KEY, false);
            self.prefs.full_path = self
                .app
                .settings
                .get::<bool>(crate::settings::FULL_PATH_KEY)
                .unwrap_or(false);
            self.prefs.notify_desktop = self
                .app
                .settings
                .get::<bool>(crate::settings::NOTIFY_DESKTOP_KEY)
                .unwrap_or(true);
            self.prefs.keep_awake = self
                .app
                .settings
                .get::<bool>(crate::settings::KEEP_AWAKE_KEY)
                .unwrap_or(true);
            // The system asked again for its title bar, or for none, as the
            // setting moves (the window opened asking, `finishing::open`).
            let title_bar = crate::title_bar::TitleBar::read(
                self.app
                    .settings
                    .get::<String>(crate::settings::TITLE_BAR_KEY)
                    .as_deref(),
            );
            if title_bar != self.prefs.title_bar {
                self.prefs.title_bar = title_bar;
                window.request_decorations(title_bar.asks());
            }
            self.prefs.drag_image = crate::dragicon::Layout::read(
                self.app
                    .settings
                    .get::<String>(crate::settings::DRAG_IMAGE_KEY)
                    .as_deref(),
            );
            self.prefs.close_split = crate::layout::CloseSplit::read(
                self.app
                    .settings
                    .get::<String>(skwir_core::settings::CLOSE_SPLIT)
                    .as_deref(),
            );
            let icon_theme = self
                .app
                .settings
                .get::<String>(crate::settings::ICON_THEME_KEY)
                .filter(|theme| theme != crate::settings::ICON_THEME_AUTO);
            // Another theme: what the menus name is found in it.
            if self.icons.set_theme(icon_theme) {
                self.named_icons.forget();
            }
            self.reading_measure = crate::markdown::measure(
                &crate::settings::preference(self, crate::settings::READING_WIDTH_KEY)
                    .unwrap_or_default(),
            );
            self.prefs.printed_pages = self.switch(crate::settings::PRINTED_PAGES_KEY, false);
            self.prefs.wrap_lines = self.switch(crate::settings::WRAP_LINES_KEY, true);
            self.prefs.text_continuous = self.switch(crate::settings::TEXT_CONTINUOUS_KEY, true);
            self.page_text();
            self.prefs.read_ahead = self
                .app
                .settings
                .get::<bool>(crate::settings::READ_AHEAD_KEY)
                .unwrap_or(true);
            self.prefs.model_look = crate::elements::model::Look {
                perspective: self.switch(crate::settings::MODEL_PERSPECTIVE_KEY, false),
                smooth: self.switch(crate::settings::MODEL_SMOOTH_KEY, false),
            };
            self.prefs.contents_pinned = self.switch(crate::settings::CONTENTS_PINNED_KEY, false);
            self.prefs.preview_header = self.switch(crate::settings::PREVIEW_HEADER_KEY, true);
            self.prefs.peek_header = self.switch(crate::settings::PEEK_HEADER_KEY, true);
            self.folder_stand_ins = self
                .switch(crate::settings::FOLDER_PREVIEW_FILE_KEY, true)
                .then(|| {
                    crate::settings::preference(self, crate::settings::FOLDER_PREVIEW_NAMES_KEY)
                        .map_or_else(
                            || {
                                crate::preview::StandIns::of_names(
                                    crate::settings::FOLDER_PREVIEW_NAMES_DEFAULT,
                                )
                            },
                            |records| crate::preview::StandIns::of_records(&records),
                        )
                })
                .flatten();
            self.read_player_prefs();
            self.columns = crate::views::list::PerColumn(
                crate::views::list::COLUMNS
                    .each_ref()
                    .map(|column| self.switch(column.setting, column.shown)),
            );
            self.captions = crate::views::grid::CAPTIONS
                .each_ref()
                .map(|caption| self.switch(caption.setting, false));
        }
        // An icon arrived: what the menus name is found again, one of
        // theirs maybe among them.
        let icons_arrived = self.icons.absorb();
        if icons_arrived {
            self.named_icons.forget();
        }
        if self.type_names.absorb() | self.game_art.absorb() | icons_arrived {
            cx.notify();
        }
        // The window's commands asked from elsewhere (an agent, a
        // script): run as if pressed, on the active pane, in the order
        // asked, once what changed in the settings is taken in (a command
        // asked after a setting changed acts with it): while a save runs
        // (`saving`), they wait for the sync its end wakes. One the dialog
        // open would take (Settings, the F1 overview, About) waits, with
        // those after it, until it closes: the caller was told it reached
        // the window.
        self.front_waiting.extend(inbox.front);
        while !saving
            && let Some(request) = self.front_waiting.front()
            && self.takes_now(&request.name, false)
        {
            let request = self.front_waiting.pop_front().expect("one waits");
            // On the active pane as the workspace has it now: one asked
            // before (a tab closed, another shown, a pane made active) may
            // have changed it, here or in the core, with no sync between.
            self.sync_tabs(window, cx);
            if self.admit_here(&request.name, &request.args, false, window, cx) {
                // One an agent runs unasked keeps no preference (ADR-044).
                self.unasked_elsewhere = self
                    .app
                    .commands
                    .get(&request.name)
                    .filter(|spec| {
                        skwir_core::permissions::for_agent_call(
                            &self.app.settings,
                            spec,
                            &request.args,
                        ) == skwir_core::permissions::AgentGate::Runs
                    })
                    .map(|_| request.name.to_string());
                self.elsewhere = true;
                self.carry_out(&request.name, request.args, window, cx);
                self.elsewhere = false;
                self.unasked_elsewhere = None;
            }
        }
        if let Some(settings) = self.settings.clone() {
            settings.update(cx, |settings, cx| settings.sync(window, cx));
        }
        if !inbox.proposals.is_empty() {
            self.add_reviews(inbox.proposals, window, cx);
        }
        if !inbox.questions.is_empty() {
            self.add_questions(inbox.questions, cx);
        }
        // A question whose asker stopped waiting (a connection cancelled
        // meanwhile) is no longer asked.
        let before = self.reviews.len();
        let app = Arc::clone(&self.app);
        self.reviews.retain(|review| match review {
            crate::review::Review::Question(q) => app.awaited(q.id),
            _ => true,
        });
        if self.reviews.len() != before {
            cx.notify();
        }
        if !inbox.clashes.is_empty() {
            self.add_clash_questions(inbox.clashes, cx);
        }
        self.secrets.extend(inbox.secrets);
        self.ask_secrets(window, cx);
        self.forms.extend(inbox.forms);
        self.ask_forms(window, cx);
        self.sync_review_focus(window, cx);
        self.sync_map_tiles(window, cx);
        // Follow the workspace's tabs and active pane (commands change them).
        self.sync_tabs(window, cx);
        self.sync_folders(window, cx);
        let saved = self.pane;
        // The Folders pane is synced as the tab's panes are (ADR-154).
        let ids: Vec<PaneId> = self
            .panes
            .iter()
            .map(|p| p.id)
            .chain(self.folders_id().filter(|_| self.folders_shown()))
            .collect();
        let mut resorted_any = false;
        let mut ready = true;
        for id in ids {
            self.pane = id;
            let app = Arc::clone(&self.app);
            // A new listing, not a new address, is what starts the pane's
            // state over: reopening the folder already shown (revealing the
            // playing track in it) replaces the listing under the same text.
            // What the view shows beside the location (the columns of the
            // folders above) stays open; the rest, the folder just left
            // included when it is not among them, is let go.
            // Only a view that draws folders opened in place (the tree)
            // keeps them: in any other, their entries would be selected
            // and acted on unseen.
            // What the location says of itself (its trail, its verbs),
            // read when it changed, outside the lock.
            crate::trail::sync(self);
            // What its view shows that is read on demand (a column of when
            // each picture was taken), read as its sort's is (ADR-131).
            let fields = self.fields_shown();
            let (wanted, close, found_as_tree, fields, folds) = {
                let ws = app.workspace.read();
                let Some(pane) = ws.pane(id) else { continue };
                let fields = (pane.fields_shown() != fields.as_slice()).then_some(fields);
                let view = self.ui().views.get(self.ui().view_id);
                let lays_out = view.is_some_and(|view| view.lays_found_out_as_tree());
                let found_as_tree = (pane.wants_found_tree() != lays_out).then_some(lays_out);
                // Folds take files out only where their headings are drawn
                // (ADR-131, 2): never under Usage, the map or the board.
                let draws = view.is_some_and(|view| view.draws_headings());
                let folds = (pane.folds_drawn() != draws).then_some(draws);
                let trail = self.ui().place.trail.as_ref();
                let wanted = view
                    .map(|view| view.kept_locations(pane.location(), trail))
                    .unwrap_or_default();
                let close =
                    !pane.expanded().is_empty() && !view.is_some_and(|view| view.opens_in_place());
                (
                    (!wanted.is_empty() || pane.keeps_any()).then_some(wanted),
                    close,
                    found_as_tree,
                    fields,
                    folds,
                )
            };
            if let Some(found_as_tree) = found_as_tree {
                app.set_found_as_tree(id, found_as_tree);
            }
            if let Some(drawn) = folds {
                app.set_folds_drawn(id, drawn);
            }
            if let Some(fields) = fields {
                app.show_fields(id, &fields);
            }
            if close {
                app.collapse_all(id);
            }
            if let Some(wanted) = wanted {
                app.keep_locations(id, &wanted);
            }
            // The entry its view lands on as the pane arrives at a folder
            // (`PaneView::lands`), selected before the files are taken in:
            // part of the step, the window's hold goes on, and the folder
            // and its preview change together (ADR-163).
            let lands = {
                let ws = app.workspace.read();
                let view = self.ui().view_id;
                ws.pane(id)
                    .and_then(|pane| self.ui_mut().views.get_mut(view)?.lands(pane))
            };
            if let Some(entry) = lands {
                let args = skwir_core::app::SelectArgs {
                    ids: vec![entry],
                    pane: Some(id),
                    at: Some(0),
                    ..skwir_core::app::SelectArgs::default()
                };
                if let Err(e) = app.dispatch_args("select", args) {
                    tracing::debug!(%e, "the entry landed on is not selected");
                }
            }
            let Some((location, resorted, placed)) = self.sync_list(id, window, cx) else {
                continue;
            };
            resorted_any |= resorted;
            ready &= placed;
            if location != self.ui().address_shown {
                self.ui_mut().address_shown.clone_from(&location);
                // The field typed in keeps what is typed: what the words
                // show as they are typed (a search, ADR-098) changes the
                // location under it.
                let address = self.ui().address.clone();
                let typed_in = self.ui().omni.is_some() && address.read(cx).is_focused(window);
                if !typed_in {
                    address.update(cx, |i, cx| i.set_text(location, cx));
                }
            }
        }
        self.pane = saved;
        // The tab shown drawn once it is ready with the rest of the window
        // (`settle`), or past the hold.
        self.tab_ready = ready;
        self.take_reveal(cx);
        self.sync_loading(cx);
        if applied > 0 || resorted_any {
            tracing::debug!(
                applied,
                resorted = resorted_any,
                rows = self.ui().list.sorted.len(),
                groups = self.ui().list.rows.spans().len(),
                took_us = t0.elapsed().as_micros() as u64,
                "sync"
            );
        }
        crate::settings::flush_remembered(self, cx);
        // What a question's text comes to, once said (ADR-137).
        self.sync_prompt_describe(window, cx);
        self.sync_form_described(cx);
        self.sync_form_icons(cx);
        // The preview follows what is drawn: the tab left, while it is.
        let drawn = self.drawn_pane();
        self.with_pane(drawn, |this| {
            this.sync_preview(window, cx);
            this.sync_busy(cx);
            this.sync_reader(cx);
            this.sync_document_scroll(window, cx);
            this.sync_pictures(window, cx);
            this.sync_text(cx);
            this.sync_bytes(cx);
            this.sync_notes(window, cx);
            this.sync_poster(window, cx);
            this.sync_detail(window, cx);
            this.sync_media(window, cx);
            this.sync_player(window, cx);
            this.sync_awake(window);
        });
        for id in self.panes.iter().map(|p| p.id).collect::<Vec<_>>() {
            self.with_pane(id, |shell| {
                shell.sync_usage(cx);
            });
        }
        self.sync_timelines(cx);
        self.sync_tallies(cx);
        self.sync_terminal(window, cx);
        // What waits for the window to change as one changes now, together,
        // once all of it is ready or the hold is due (ADR-163).
        self.settle(window, cx);
        // A part a key asked for, shown first, takes the keyboard once what
        // it shows is in place (`keys_wanted`, ADR-164).
        self.give_wanted_keys(window, cx);
    }

    /// The pane `id`'s files as its listing has them (`ListState::sync`),
    /// `self.pane` being `id`: the folder gone to adopted, unless the files
    /// of the folder left stay drawn until the window changes as one
    /// (`settle`). Its location, whether its order moved, and whether it is
    /// placed (`place_pane`); `None` where the workspace has no such pane.
    pub(crate) fn sync_list(
        &mut self,
        id: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(String, bool, bool)> {
        let app = Arc::clone(&self.app);
        let (location, resorted, replaced, due) = {
            let ws = app.workspace.read();
            let pane = ws.pane(id)?;
            let location = pane.location().map(ToString::to_string).unwrap_or_default();
            let list = &mut self.ui_mut().list;
            let before = list.listing();
            let resorted = list.sync(pane);
            // What plans bring into its folder, among its rows (ADR-135).
            let now = std::time::Instant::now();
            let (_, due) = list.sync_arriving(pane, &app.executor, now);
            let due = list.arrival_timer(due, now);
            (location, resorted, list.listing() != before, due)
        };
        // What arrives once it lasted, shown then, and what landed let
        // go of: one timer for the pane, waking its window alone.
        if let Some(due) = due {
            crate::work::wake_at(due, app.pane_waker(id), cx);
        }
        // The files of the folder left drawn while the one gone to gets
        // ready: in the window's hold, whose wake settles it, whatever wakes.
        if self.ui().list.holding() {
            self.hold_until(window, cx);
        }
        if replaced && let Some(listing) = self.ui().list.listing() {
            for v in self.ui_mut().views.values_mut() {
                v.reset();
            }
            // The folder gone to drawn: kept drawable whatever the pane
            // goes to next, until the window draws another; the files of
            // the one left go.
            app.drawn(id, listing);
        }
        // A file revealed while the folder left was drawn, brought into view
        // as its folder shows.
        if !self.ui().list.holding()
            && std::mem::take(&mut self.ui_mut().scroll_once_shown)
            && let Some(index) = self.cursor_index()
        {
            self.with_view(|view, _| view.scroll_to(index));
        }
        let placed = self.place_pane();
        // After the place a tab shown again restores: what was typed
        // is the cursor to show.
        if resorted {
            self.seek_typed_again(cx);
        }
        Some((location, resorted, placed))
    }

    /// The window says where it is, as a file manager's does: the
    /// system's list of windows and a screen reader name it by its active
    /// pane's location. Set when that changed, after the panes read it.
    fn sync_title(&mut self, window: &mut Window) {
        crate::a11y_language::apply(window);
        // What the window is for, said in the language chosen since too.
        crate::finishing::tag_again(window);
        // Said now, so that a language chosen since shows too; another
        // program's dialog by its own title (ADR-141, 4).
        let title: gpui::SharedString = match (&self.chooser, &self.viewer) {
            (Some(chooser), _) => crate::chooser::title(chooser.choosing.asked()).say().into(),
            // A viewer's by the file it shows (ADR-151, 3).
            (None, Some(_)) => crate::viewer::title(self).say().into(),
            (None, None) => crate::title_bar::window_title(&self.ui().place.title)
                .say()
                .into(),
        };
        if title == self.title {
            return;
        }
        window.set_window_title(&title);
        self.title = title;
    }

    /// What plugins count for the footer (`App::tallies`: the shelf's
    /// items); read when that moved, never by asking them each frame.
    fn sync_tallies(&mut self, cx: &mut Context<Self>) {
        let revision = self.app.tallies.revision();
        if self.tallies_revision == Some(revision) {
            return;
        }
        self.tallies_revision = Some(revision);
        let tallies = self.app.tallies.shown();
        if tallies != self.tallies {
            self.tallies = tallies;
            cx.notify();
        }
    }

    /// One pane column: its address bar and its view (or the usage panel).
    /// Pane `id`: all the room it is given, or `share` of a split's. The
    /// second pane of a split (`divider`) carries the edge between them.
    fn render_pane(
        &mut self,
        id: PaneId,
        share: Option<f32>,
        divider: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let saved = self.pane;
        self.pane = id;
        let theme = cx.global::<Theme>().clone();
        // The pane commands act on among those drawn.
        let active = saved == id;
        // As cards, a split's pane commands act on is raised, the other
        // lowered, while its parts are built (`Shell::lowered`).
        self.drawn_raised = (theme.cards && self.is_split()).then_some(active);
        self.sync_roots();
        crate::trail::sync(self);
        // After the trail's sync, which says whether it is a search.
        crate::search_bar::sync(self, window, cx);
        // What Quick filters counted, taken before anything says it: the
        // empty state and the footer read it in the same frame.
        self.sync_quick_filters(cx);
        let address_bar = address::render_address(self, window, cx);
        // A view that draws its own empty states (Usage) keeps them.
        let draws_empty = self
            .ui()
            .views
            .get(self.ui().view_id)
            .is_some_and(|view| view.draws_empty());
        let placeholder = (!draws_empty)
            .then(|| crate::placeholder::of(self, id))
            .flatten();
        // While the files of the folder left are drawn, what was drawn in
        // their place is too (ADR-163: an empty folder's placeholder).
        let placeholder = self.ui_mut().list.placeholder_drawn(placeholder);
        // What it says in place of the entries, said to assistive
        // technology as the pane's description.
        let said = placeholder.as_ref().filter(|_| self.a11y).map(|p| {
            if p.detail.is_empty() {
                p.title.clone()
            } else {
                words!(
                    shell_placeholder_said = "{ $title }. { $detail }",
                    title = p.title.clone(),
                    detail = p.detail.clone(),
                    note = "What a screen reader hears of what a pane shows in place of its \
                                files: what it says, then more of it (This folder is empty. \
                                Drop files here)."
                )
                .say()
            }
        });
        let body = if let Some(placeholder) = placeholder {
            let focus = self.ui().placeholder_focus.clone();
            crate::placeholder::render(placeholder, &focus, cx)
        } else {
            match self.take_view() {
                Some(mut v) => {
                    let el = v.render(self, window, cx);
                    self.put_view(v);
                    // The view's text at the files' size (ADR-117).
                    let rem = cx.global::<Theme>().sizes.rem(crate::sizes::Part::Files);
                    crate::elements::rem::rem(rem, el).into_any_element()
                }
                None => div()
                    .flex_1()
                    .child(
                        words!(
                            shell_no_view = "no view registered",
                            note = "What a pane shows where no view can draw it (none is \
                                    registered)."
                        )
                        .say(),
                    )
                    .into_any_element(),
            }
        };
        // Its buttons act on this pane: drawn while it is the one drawn.
        let banner = crate::loading::message(self, id)
            .map(|banner| crate::loading::render(banner, self, cx));
        self.sync_selection_hydration();
        self.sync_lent_hydration();
        let narrow = crate::quick_filters::render(self, cx);
        let file_area = self.pane_container(body, said, cx);
        let strip = timeline::render(self, active, window, cx);
        // Its footer; the last pane's ends with the window's own state.
        self.sync_weight(window, cx);
        let last = self.panes.last().map(|p| p.id) == Some(id);
        // What runs, read once a frame for the footer and Activity.
        let under = last.then(|| self.under_way());
        if let Some(under) = &under {
            self.sync_unfolded(under, window, cx);
        }
        // In what the preview over the files leaves in sight, at the right.
        let covered = px(self.preview_covers(window));
        let footer = div()
            .flex_none()
            .w_full()
            .when(last, |d| crate::sides::Sides::pad_end(d, covered))
            .child(status::render(self, under.as_ref(), cx));
        // The window's own, with its state: the last answer over the files
        // at their lower right, where the list shows sizes and dates rather
        // than names; above Activity while it is open there (its strip draws
        // both). On the whole screen the answer is said over the preview
        // instead: one place a frame (`Shell::answer_at`).
        let answer = last
            .then(|| crate::toast::render_answer(self, crate::toast::AnswerAt::Files, cx))
            .flatten();
        let file_area = if last {
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .child(file_area)
                .children(answer.map(|answer| {
                    div()
                        .absolute()
                        .left(px(8.))
                        .right(px(8.))
                        .bottom(px(8.))
                        .flex()
                        .justify_end()
                        .child(answer)
                }))
                .into_any_element()
        } else {
            file_area
        };
        self.pane = saved;
        self.drawn_raised = None;
        // Split panes are told apart by the edge they share: the left one
        // side by side, the top one stacked. The active pane's is the accent.
        // As cards (`Theme::cards`), by the gutter between them (`render`),
        // the other's grounds a step down and the active one's row
        // underlined in the accent.
        let stacked = self.layout.stacked();
        let edge = (divider && theme.lines()).then(|| split_edge(stacked, cx));
        let pane = div()
            .relative()
            .flex_1()
            // Shares of the room left once each pane is laid out from
            // nothing (`flex_1`'s basis is 0): exactly the dragged split.
            .when_some(share, |mut d, share| {
                d.style().flex_grow = Some(share);
                d
            })
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .on_mouse_down(
                gpui::MouseButton::Navigate(gpui::NavigationDirection::Back),
                cx.listener(move |this, _, window, cx| {
                    this.navigate_history(Some(id), "back", window, cx);
                }),
            )
            .on_mouse_down(
                gpui::MouseButton::Navigate(gpui::NavigationDirection::Forward),
                cx.listener(move |this, _, window, cx| {
                    this.navigate_history(Some(id), "forward", window, cx);
                }),
            )
            .when(self.is_split() && theme.lines(), |d| {
                d.when(stacked, gpui::Styled::border_t_1)
                    .when(!stacked, gpui::Styled::border_l_1)
                    .border_color(if active { theme.accent } else { theme.border })
            })
            .child(address_bar)
            .children(narrow)
            .children(banner)
            .child(file_area)
            .children(strip)
            .child(footer)
            .children(edge)
            .children(self.keys_outline(crate::keys_shown::Part::Files(id), &theme));
        if theme.cards {
            crate::elements::frame::card(
                &self.frame_cards,
                // Its row and its foot, bands of the chrome, at every corner.
                gpui::Corners::all(theme.opacity.interface),
                pane,
            )
            .into_any_element()
        } else {
            pane.into_any_element()
        }
    }

    /// The edge between split panes follows the pointer across the room
    /// they share: GPUI hands the drag the bounds of the element listening
    /// (the panes' container), so nothing is measured here. Each pane keeps
    /// what a pane needs, as against the preview and the sidebar.
    fn on_split_drag(
        &mut self,
        ev: &gpui::DragMoveEvent<SplitResize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let stacked = self.layout.stacked();
        let (along, size) = if stacked {
            (ev.event.position.y - ev.bounds.top(), ev.bounds.size.height)
        } else {
            (
                crate::sides::from_start_edge(ev.bounds, ev.event.position.x),
                ev.bounds.size.width,
            )
        };
        // As cards, the panes share the room the gutter between them
        // leaves, the pointer at the gutter's middle.
        let gutter = px(2. * crate::terminal::half_gutter(cx));
        let (along, size) = (along - gutter / 2., size - gutter);
        let keep = if stacked {
            crate::preview::PANE_KEEP_HEIGHT
        } else {
            crate::preview::PANE_KEEP
        };
        if let Some(share) =
            crate::elements::edge::share(f32::from(along), f32::from(size), keep, SPLIT_SHARE)
        {
            self.split_share = share;
            cx.notify();
        }
    }
}

/// A split's panes share the room evenly until their edge is dragged, and
/// again after a double click on it.
pub(crate) const SPLIT_SHARE: f32 = 0.5;

/// Marker type for dragging the edge between split panes.
#[derive(Clone)]
pub struct SplitResize;

/// Whether the user's `plan` asks before it applies: one Undo cannot take
/// back does, unless it was asked for good (Delete Permanently, Delete in
/// the trash, Empty Trash) and the user turned the question off (`asks`,
/// `core.delete_asks`). One that deletes for good in place of the trash
/// (a network folder's Delete) asks whatever the setting: its user asked
/// for the trash.
pub(crate) fn asks_first(plan: &Plan, asks: bool) -> bool {
    !plan.undoable() && !plan.is_empty() && (asks || !plan.asked_for_good)
}

/// How a window starts (`finishing::open_window`): the shape it takes, if
/// any (its own, the window it was made from, the one used last), whether
/// it is split as that was, and what its first frame is timed from.
pub(crate) struct Start {
    pub(crate) shape: Option<crate::session::Session>,
    pub(crate) split: bool,
    pub(crate) first_frame: FirstFrame,
    /// Where and how big it was asked to open: what it keeps while it opens
    /// maximized (`Placement::of`).
    pub(crate) placed: crate::session::Placement,
}

/// What a pane's window carries to the window its tab moves to (ADR-122):
/// what it shows its files as, and the bars above and under them. The rest
/// of its state is its window's (its views are made in it).
pub(crate) struct Carried {
    pub(crate) view_id: &'static str,
    pub(crate) quick_filters_on: bool,
    pub(crate) timeline: crate::timeline::TimelineState,
}

/// What a window's first frame is timed from: the process's start for the
/// program's first window (what `just idle-pss` reads), its opening for one
/// opened again (from the tray, by a later launch).
#[derive(Clone, Copy)]
pub(crate) struct FirstFrame {
    pub(crate) from: Instant,
    /// What the log says it is after: "start" or "opening".
    pub(crate) after: &'static str,
}

/// Whether `window` turns 3D models (`Shell::draws_meshes`).
fn turns_models(window: &Window) -> bool {
    window.draws_meshes()
        && !window
            .gpu_specs()
            .is_some_and(|specs| specs.is_software_emulated)
}

/// The draggable edge a split's second pane has at its start: its left edge
/// side by side, its top edge stacked, over the border that tells the panes
/// apart.
fn split_edge(stacked: bool, cx: &mut Context<Shell>) -> gpui::AnyElement {
    use crate::elements::edge::{Side, edge};
    let side = if stacked { Side::Top } else { Side::Start };
    edge(
        "split-resize",
        side,
        SplitResize,
        |this| this.split_share = SPLIT_SHARE,
        cx,
    )
    .into_any_element()
}

/// The same edge between split panes drawn as cards (`Theme::cards`): the
/// gutter between them.
fn split_gutter(stacked: bool, cx: &mut Context<Shell>) -> gpui::AnyElement {
    use crate::elements::edge::{Side, gutter};
    let side = if stacked { Side::Top } else { Side::Start };
    gutter(
        "split-resize",
        side,
        SplitResize,
        |this| this.split_share = SPLIT_SHARE,
        cx,
    )
    .into_any_element()
}

impl Shell {
    /// The icons the menus open and a form's icon fields name, for this
    /// frame (`named_icons`): the context menu's and the preview's More's,
    /// items and submenus. Found again only when what they name or the
    /// icon theme changed, or an icon arrived (`NamedIcons`): a frame that
    /// changes none (a scroll, a wake) clones nothing.
    fn gather_named_icons(&mut self) {
        let menu = self.menu.as_ref().map(|menu| menu.items.as_slice());
        let entry = &self.preview.menu_entry;
        let form = self.form.as_ref();
        let named = || {
            menu.unwrap_or_default()
                .iter()
                .chain(entry)
                .flat_map(|item| {
                    let submenu = item.submenu.as_ref().and_then(|s| s.icon.as_deref());
                    item.icon.as_deref().into_iter().chain(submenu)
                })
                // A form's icon fields' buttons.
                .chain(
                    form.into_iter()
                        .flat_map(crate::form::FormState::icon_values),
                )
        };
        self.named_icons.gather(&mut self.icons, 16, named);
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(first) = self.first_frame.take() {
            tracing::info!(
                "first frame {:.1} ms after {}",
                first.from.elapsed().as_secs_f64() * 1000.0,
                first.after
            );
            // What the Folders pane had open, once this frame is drawn.
            if self.folders_reopen.is_some() {
                let shell = cx.weak_entity();
                window.on_next_frame(move |window, cx| {
                    shell
                        .update(cx, |this, cx| {
                            if let Some(open) = this.folders_reopen.take() {
                                this.reopen_folders(open, window, cx);
                                cx.notify();
                            }
                        })
                        .ok();
                });
            }
        }
        self.a11y = window.is_a11y_active();
        self.draws_meshes = turns_models(window);
        self.media_accepts = crate::media::media_accepts(window);
        let recorded = crate::frames::traced();
        crate::frames::begin(recorded);
        self.sync(window, cx);
        // An open popup's rows keyed as this frame draws them, so the one
        // the keyboard is on is drawn with its focus.
        self.key_popup_rows(window, cx);
        // Where the keyboard is, for what this frame draws of it.
        self.keys_found(window, cx);
        // What of the title bar skwir draws, read before anything is
        // built: the rows that hold the window's tools hold its buttons
        // (ADR-138).
        // While the compositor has not answered what was asked, what depends
        // on the decorations stays the last answer's: the setting it answered
        // (`Window::decorations_pending`, `Frame::answered`); fullscreen,
        // tiling and the buttons are read anew.
        let pending = window.decorations_pending();
        let asked = if pending {
            self.title_bar.answered
        } else {
            self.prefs.title_bar
        };
        self.title_bar = crate::title_bar::Frame::of(asked, window, cx);
        if !pending {
            let decorations = window.window_decorations();
            crate::settings::show_title_bar(
                &self.app,
                crate::title_bar::automatic_now(asked, decorations),
                crate::title_bar::refused(asked, decorations, crate::title_bar::is_x11(cx)),
                window.client_decorations_supported(),
            );
        }
        // One frame of map tiles per window frame, whatever maps it draws:
        // what the last frame's maps asked for is kept, the rest cancelled
        // (`TileStore::end_frame`), and this frame's maps ask anew.
        {
            let mut tiles = self.map_tiles.borrow_mut();
            tiles.end_frame();
            tiles.begin_frame();
        }
        // Thumbnails count frames drawn, not wakes: a request not asked for
        // a few frames is let go, and a wake that draws nothing (a worker
        // done) would let go of what the next frame still wants.
        self.app.thumbnails.tick_for(self.thumb_asker());
        for image in self.thumbs.begin_frame(self.app.thumbnails.budget()) {
            cx.drop_image(image, Some(window));
        }
        // Files' own icons (an application's, a shortcut's) drawn no more.
        crate::icons::let_go(self.icons.begin_frame(), window, cx);
        for image in self.game_art.begin_frame() {
            cx.drop_image(image, Some(window));
        }
        self.draw_row_picture(window);
        self.gather_named_icons();
        // A viewer's window draws the file's preview alone (ADR-151, 3).
        if self.viewer.is_some() {
            return self.render_viewer(window, cx);
        }
        // While the tab shown gets ready, the whole window draws the tab left
        // as it was: its panes, toolbars, status and preview.
        let held = self.presented.take().map(|mut panes| {
            let drawn = self.drawn_active(&panes);
            // `panes` becomes the tab shown's, put back after the frame.
            std::mem::swap(&mut self.panes, &mut panes);
            (panes, std::mem::replace(&mut self.pane, drawn))
        });
        // Like the sidebar below, the arrangement follows the window's own
        // size, known before layout; decide it before anything is built:
        // within its margin while skwir draws its frame (`title_bar`).
        let viewport = crate::title_bar::body(window).size;
        self.layout
            .observe(f32::from(viewport.width), f32::from(viewport.height));
        let (stacked, bottom) = (self.layout.stacked(), self.layout.bottom());
        let theme = cx.global::<Theme>().clone();
        // macOS's traffic lights in the middle of skwir's first row, while
        // it draws the title bar (ADR-138).
        #[cfg(target_os = "macos")]
        if let Some(at) = crate::title_bar::lights(
            &self.title_bar,
            self.frame_inset(&theme, window).top,
            window,
        ) {
            crate::title_bar::put_lights(&self.lights_at, at, window);
        }
        // The window's own width is known before layout, unlike an element's.
        let panels = self.panels(window);
        let sidebar_width = panels.sidebar_width;
        // Where the window's own tools go this frame (`corner_at`), read by
        // the sidebar, the strip and the panes' rows built below.
        self.sidebar_drawn = sidebar_width;
        self.sidebar_docked = panels.sidebar == Placement::Docked;
        if self.sidebar_docked {
            self.sidebar.over = false;
        }
        self.more_anchor = crate::elements::popover::PopoverAnchor::default();
        let side = (sidebar_width > 0.).then(|| sidebar::render(self, sidebar_width, window, cx));
        let (docked_side, floating_side) = match (panels.sidebar, side) {
            (Placement::Floating, Some(el)) => (
                None,
                Some(self.floating_panel(el, panels::Edge::Start, &theme, window, cx)),
            ),
            (_, el) => (el, None),
        };
        let strip = crate::tabs::render(self, cx);
        let pane_ids: Vec<PaneId> = self.panes.iter().map(|p| p.id).collect();
        let split = pane_ids.len() == 2;
        let mut columns = Vec::new();
        for (index, id) in pane_ids.into_iter().enumerate() {
            // Split, the panes share the room as the edge between them was
            // dragged; the second draws that edge.
            let share = match (split, index) {
                (false, _) => None,
                (true, 0) => Some(self.split_share),
                (true, _) => Some(1. - self.split_share),
            };
            // As cards, the gutter between them is the edge (`render_pane`
            // draws it on the second pane's border otherwise).
            if index > 0 && theme.cards {
                columns.push(split_gutter(stacked, cx));
            }
            columns.push(self.render_pane(id, share, index > 0, window, cx));
        }
        self.sync_title(window);
        let limit = if bottom {
            self.preview_height_limit(window)
        } else {
            self.preview_width_limit(window)
        };
        let panel = preview::render_panel(self, bottom, limit, self.dock_height_limit(window), cx);
        let (docked_panel, floating_panel) = match (!self.pins.preview, panel) {
            (true, Some(el)) => {
                let edge = if bottom {
                    panels::Edge::Bottom
                } else {
                    panels::Edge::End
                };
                (
                    None,
                    Some(self.floating_panel(el, edge, &theme, window, cx)),
                )
            }
            (_, el) => (el, None),
        };
        let terminal = self.render_terminal(window, cx);
        // As cards, the terminal's edge is the gutter above it.
        let terminal_gutter = (theme.cards && terminal.is_some()).then(|| self.terminal_gutter(cx));
        // Not deferred: GPUI cannot nest deferred draws and the dialog's own
        // dropdowns are. It is the last overlay, so it paints above the rest.
        let settings = self
            .settings
            .clone()
            .map(gpui::IntoElement::into_any_element);
        // The preview covers the window, or some of the files: what answers
        // the user is said over it (else over the last pane's files, `render_pane`, or
        // above Activity: `Shell::answer_at`).
        let toast_over =
            crate::toast::render_answer(self, crate::toast::AnswerAt::Screen, cx).map(|answer| {
                div()
                    .absolute()
                    .bottom(crate::sizes::sized(38.))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(answer)
            });
        // Skwir's own title bar: above the window, or on its frame above its
        // areas (`framed`); in the top row, its buttons are the rows'.
        let title_bar = crate::title_bar::bar(self, cx);
        let (above, band) = match self.title_bar.drawn {
            crate::title_bar::Drawn::System => (title_bar, None),
            _ => (None, title_bar),
        };
        let sequence = crate::sequence::render(self, cx);
        let shortcuts = crate::shortcuts::render(self, window, cx);
        // Answering another program's dialog: its bar at the window's foot.
        let chooser_bar = crate::chooser::render(self, window, cx);
        let about = crate::about::render(self, cx);
        let overlays = [
            address::more_popup(self, cx),
            menu::render(self, window, cx),
            prompts::render_prompt(self, window, cx),
            crate::form::render(self, window, cx),
            prompts::render_confirm(self, cx),
            crate::choose::render(self, cx),
            crate::tags::render(self, cx),
            renamebulk::render(self, window, cx),
            palette::render(self, cx),
            preview::render_peek(self, window, cx),
            review::render(self, cx),
        ];

        let root = div()
            .key_context({
                // While a plan is made, Escape lets it go (`planning`).
                let mut context = gpui::KeyContext::default();
                context.add(keymap::ROOT);
                if self.plans.making() {
                    context.add("planning");
                }
                // A dialog's keys wherever the keyboard is in its window
                // (Ctrl+Q cancels it); the pane says it too, for Escape's.
                if self.chooser.is_some() {
                    context.add("choosing");
                }
                if self.floating_panel_closes() {
                    context.add("floats");
                }
                context
            })
            .capture_action(cx.listener(Self::capture_run_command))
            .on_action(cx.listener(Self::on_run_command))
            // A Mac's menu bar: its command where its key would run it.
            .on_action(keymap::run_from_the_menu)
            // A text field asks for its menu, wherever it is in the window.
            .on_action(cx.listener(Self::open_field_menu))
            .capture_key_up(cx.listener(|this, event: &gpui::KeyUpEvent, window, cx| {
                this.peek_key_released(&event.keystroke.key, window, cx);
            }))
            // Ctrl (Cmd) held over a link found in text makes it one.
            .on_modifiers_changed(cx.listener(Self::on_modifiers))
            // Before anything under the pointer: a popup closed by this
            // press notes it (`note_dismissed`).
            // A press is a sign of the user the harvest waits for (ADR-092).
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                this.presses += 1;
                // The pointer moves the keyboard as it likes: no outline.
                this.keys_pressed(cx);
                this.app.note_input();
            }))
            // The mouse's side buttons, where no pane under the pointer
            // took them first.
            .on_mouse_down(
                gpui::MouseButton::Navigate(gpui::NavigationDirection::Back),
                cx.listener(|this, _, window, cx| {
                    this.navigate_history(None, "back", window, cx);
                }),
            )
            .on_mouse_down(
                gpui::MouseButton::Navigate(gpui::NavigationDirection::Forward),
                cx.listener(|this, _, window, cx| {
                    this.navigate_history(None, "forward", window, cx);
                }),
            )
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .font_family(theme.font.clone())
            .text_body()
            // Laid out in the window's direction, its texts aligned at
            // their start: mirrored while it speaks a language written
            // right to left (`sides`, ADR-139, 12).
            .map(crate::sides::Sides::window_direction)
            // Nothing painted under the window's areas: each paints its own
            // ground once (`Theme::window_bg`, `window_bar`), so what is
            // behind the window shows through as much as they let it.
            .text_color(theme.text)
            .children(above)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        self.framed(
                            &theme,
                            window,
                            band,
                            div()
                                .flex()
                                .flex_row()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .children(docked_side)
                                // The panes and the preview: a row with the panel at the
                                // right edge, a column with it at the bottom; the panes
                                // among themselves, side by side or stacked.
                                .child(
                                    div()
                                        .flex()
                                        .flex_1()
                                        .min_w_0()
                                        .min_h_0()
                                        .when(bottom, gpui::Styled::flex_col)
                                        // The tabs over the panes they arrange, and the
                                        // terminal under them, whose top edge is dragged
                                        // within this column.
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .flex_1()
                                                .min_w_0()
                                                .min_h_0()
                                                .on_drag_move(
                                                    cx.listener(Self::on_terminal_height_drag),
                                                )
                                                .children(strip)
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .min_h_0()
                                                        .when(stacked, gpui::Styled::flex_col)
                                                        // The edge between split panes is
                                                        // dragged within these bounds.
                                                        .on_drag_move(
                                                            cx.listener(Self::on_split_drag),
                                                        )
                                                        .children(columns),
                                                )
                                                .children(terminal_gutter)
                                                .children(terminal),
                                        )
                                        .children(docked_panel),
                                ),
                        ),
                    )
                    // Over the window's areas alone: never over the title
                    // bar above them, nor the bar of a dialog's answer
                    // under them.
                    .children(floating_panel)
                    .children(floating_side),
            )
            .children(chooser_bar)
            .children(about)
            .children(sequence)
            .children(overlays.into_iter().flatten())
            .children(toast_over)
            .children(settings)
            .children(shortcuts)
            .child(div().h(px(0.)))
            // The icons of a folder gone to, read out of sight while the
            // folder left is drawn (`next_icons_ready`): woken once read.
            .children(self.next_icons_out_of_sight())
            // Said as it paints, last: what this frame draws (`frames`).
            .children(
                recorded.then(|| crate::frames::painted(self.frame_drawn(held.is_some(), cx))),
            );
        // Icons the panels and the sidebar missed while building this frame;
        // the views ask for theirs as their rows are built.
        let app = Arc::clone(&self.app);
        self.icons.request(&app);
        if let Some((current, pane)) = held {
            self.presented = Some(std::mem::replace(&mut self.panes, current));
            self.pane = pane;
        }
        let root = self.resize_hook(root, cx).into_any_element();
        crate::title_bar::framed(&self.title_bar, &theme, window, root)
    }
}

impl Shell {
    /// A viewer's window (ADR-151, 3): the file's bar and its preview
    /// filling it (`preview::render_viewed`), under skwir's own title bar
    /// where it draws one, with what answers and asks over it. No sidebar,
    /// tabs, panes, panels, terminal or Activity.
    fn render_viewer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        self.sync_title(window);
        let theme = cx.global::<Theme>().clone();
        // macOS's traffic lights in skwir's compact bar; in the top row,
        // the header holding them puts them as it is laid out
        // (`title_bar::lights_over`).
        #[cfg(target_os = "macos")]
        if self.title_bar.drawn != crate::title_bar::Drawn::TopRow
            && let Some(at) = crate::title_bar::lights(&self.title_bar, 0., window)
        {
            crate::title_bar::put_lights(&self.lights_at, at, window);
        }
        let title_bar = crate::title_bar::bar(self, cx);
        let (above, band) = match self.title_bar.drawn {
            crate::title_bar::Drawn::System => (title_bar, None),
            _ => (None, title_bar),
        };
        // What answers the user (ADR-151, 3), wherever the window would
        // draw it: a viewer has neither files nor Activity to draw it over,
        // so this is the one place it is drawn, its card under it.
        let at = self.answer_at();
        let toast_over = crate::toast::render_answer(self, at, cx).map(|answer| {
            div()
                .absolute()
                .bottom(crate::sizes::sized(38.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(answer)
        });
        let sequence = crate::sequence::render(self, cx);
        let shortcuts = crate::shortcuts::render(self, window, cx);
        let overlays = [
            menu::render(self, window, cx),
            prompts::render_prompt(self, window, cx),
            crate::form::render(self, window, cx),
            prompts::render_confirm(self, cx),
            crate::choose::render(self, cx),
            review::render(self, cx),
        ];
        let viewed = preview::render_viewed(self, cx);
        let root = div()
            .key_context(keymap::ROOT)
            .capture_action(cx.listener(Self::capture_run_command))
            .on_action(cx.listener(Self::on_run_command))
            // A Mac's menu bar: its command where its key would run it.
            .on_action(keymap::run_from_the_menu)
            // A text field asks for its menu, wherever it is in the window.
            .on_action(cx.listener(Self::open_field_menu))
            .on_modifiers_changed(cx.listener(Self::on_modifiers))
            // A press is a sign of the user the harvest waits for (ADR-092).
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                this.presses += 1;
                // The pointer moves the keyboard as it likes: no outline.
                this.keys_pressed(cx);
                this.app.note_input();
            }))
            // The mouse's side buttons go back to the file a link was
            // followed from, and forward again (ADR-151, 4, issue #31).
            .on_mouse_down(
                gpui::MouseButton::Navigate(gpui::NavigationDirection::Back),
                cx.listener(|this, _, window, cx| {
                    this.navigate_history(None, "back", window, cx);
                }),
            )
            .on_mouse_down(
                gpui::MouseButton::Navigate(gpui::NavigationDirection::Forward),
                cx.listener(|this, _, window, cx| {
                    this.navigate_history(None, "forward", window, cx);
                }),
            )
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .font_family(theme.font.clone())
            .text_body()
            .map(crate::sides::Sides::window_direction)
            .text_color(theme.text)
            .children(above)
            .child(
                self.framed(
                    &theme,
                    window,
                    band,
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(viewed),
                ),
            )
            .children(sequence)
            .children(overlays.into_iter().flatten())
            .children(toast_over)
            .children(shortcuts)
            .child(div().h(px(0.)));
        let app = Arc::clone(&self.app);
        self.icons.request(&app);
        let root = self.resize_hook(root, cx).into_any_element();
        crate::title_bar::framed(&self.title_bar, &theme, window, root)
    }
}

impl Shell {
    /// The gutter around the cards at each of the window's edges: at the
    /// top alone, where the frame's own row is (the tabs, the sidebar's
    /// header) and the cards hang below it, as a browser's page under its
    /// toolbar, unless the window meets another there (`Window::tiling`);
    /// elsewhere the cards run to the window's edge (`frame::card` squares
    /// their corners there). None apart by lines.
    pub(crate) fn frame_inset(&self, theme: &Theme, window: &Window) -> gpui::Edges<f32> {
        if !theme.cards {
            return gpui::Edges::default();
        }
        let tiling = window.tiling();
        gpui::Edges {
            top: if tiling.top {
                0.
            } else {
                crate::elements::frame::GUTTER
            },
            ..gpui::Edges::default()
        }
    }

    /// The window's areas as they are drawn: as cards (`Theme::cards`,
    /// ADR-123), on the frame, a gutter above them (`frame_inset`); else as
    /// they are. `band`: skwir's compact title bar, above them
    /// (ADR-138); while skwir draws the title bar, the gutter moves the
    /// window too.
    fn framed(
        &self,
        theme: &Theme,
        window: &Window,
        band: Option<gpui::AnyElement>,
        areas: gpui::Div,
    ) -> gpui::AnyElement {
        let with_band = |areas: gpui::Div| match band {
            Some(band) => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(band)
                .child(areas),
            None => areas,
        };
        if !theme.cards {
            return with_band(areas).into_any_element();
        }
        let inset = self.frame_inset(theme, window);
        let gutter = (self.title_bar.drawn != crate::title_bar::Drawn::None && inset.top > 0.)
            .then(|| {
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(inset.top))
                    .child(crate::elements::window_drag::area(&self.window_press, true))
            });
        let areas = areas
            .relative()
            .children(gutter)
            .pt(px(inset.top))
            .pr(px(inset.right))
            .pb(px(inset.bottom))
            .pl(px(inset.left));
        let areas = with_band(areas);
        crate::elements::frame::frame(
            &self.frame_cards,
            theme.window_frame(),
            theme.window_card_edge(),
            theme.opacity.see_through(),
            areas,
        )
        .into_any_element()
    }
}

/// Where a command asked from the Folders pane is carried out (ADR-154,
/// 2 and 7): `from_folders`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FromFolders {
    /// `open`: the one folder chosen there shown in the files.
    Shows,
    /// A `ui.*` command of the files, run as theirs (`with_pane`).
    FilesUi,
    /// A core command of the files, given their pane.
    Files,
    /// A `ui.*` command of the tree, run as its own.
    TreeUi,
    /// Anything else: given the tree as its pane.
    Tree,
}

/// Where `name` (its command `spec`), asked from the Folders pane, is
/// carried out. The files' are where to go, the tabs, windows and split
/// (`Topic::Go`, `Topic::Tabs`: a split or a tab made from the tree would
/// show its roots), hidden files (which the tree follows), how the files
/// are shown (the views, their columns, Usage) and the address field and
/// its bars (a search, a filter, their pills, the Quick filters), which
/// the tree does not draw. What takes the entries it acts on from the
/// pane's selection (`ids`, `entries`: Open in New Tab, Open in New
/// Window) takes the tree's, as the middle button's tab does; so does
/// `refresh` (F5, Ctrl+R: what is shown read again, which `Topic::Go` holds
/// beside where to go), that the tree's folders are read again, and every
/// other command, a `ui.*` one run as the tree's.
fn from_folders(name: &str, spec: Option<&skwir_core::command::CommandSpec>) -> FromFolders {
    use skwir_core::command::Topic;
    let ui = name.starts_with("ui.");
    if name == "open" {
        return FromFolders::Shows;
    }
    let files_shown = matches!(
        name,
        "toggle_hidden"
            | "show_companions"
            | "ui.view"
            | "ui.view_button"
            | "ui.columns"
            | "ui.columns_reset"
            | "ui.usage_mode"
            | "ui.search"
            | "ui.filter"
            | "ui.search_chip"
            | "ui.quick_filters"
    );
    let goes = name != "refresh"
        && spec.is_some_and(|spec| {
            matches!(spec.topic, Topic::Go | Topic::Tabs)
                && (ui || !(spec.accepts("ids") || spec.accepts("entries")))
        });
    match (files_shown || goes, ui) {
        (true, true) => FromFolders::FilesUi,
        (true, false) => FromFolders::Files,
        (false, true) => FromFolders::TreeUi,
        (false, false) => FromFolders::Tree,
    }
}

/// What `ui.copy_text` and `ui.compare_copied` say they copy or compare
/// (`what`): words as their data, or text as its caller wrote it.
fn copied_what(args: &serde_json::Value) -> Option<Words> {
    args.get("what")
        .filter(|what| !what.is_null())
        .and_then(|what| serde_json::from_value(what.clone()).ok())
}

/// Whether `copied` holds `text` (a checksum), ignoring case: the whole
/// clipboard or one of its words (`sha256sum` writes the name after it),
/// in words, and whether that is wrong. One word as long as it, but
/// another, differs; nothing of its length is nothing to compare.
/// `what` it is, as the link comparing it says it (`SHA-256`), else a
/// text.
fn compared(text: &str, copied: &str, what: Option<Words>) -> (Words, bool) {
    let same = |word: &str| word.eq_ignore_ascii_case(text);
    let words = || copied.split_whitespace();
    if same(copied.trim()) || words().any(same) {
        let said = match what {
            Some(what) => words!(
                shell_compared_same = "The { $what } is the one copied",
                what = what,
                note = "Said where a value is compared with the clipboard and it is the same; \
                        what: what it is, as the link says it (SHA-256)."
            ),
            None => words!(
                shell_compared_same_text = "The text is the one copied",
                note = "Said where a text is compared with the clipboard and it is the same."
            ),
        };
        (said, false)
    } else if words().any(|word| word.len() == text.len()) {
        let said = match what {
            Some(what) => words!(
                shell_compared_differs = "The { $what } differs from the one copied",
                what = what,
                note = "Said where a value is compared with the clipboard and differs; what: \
                        what it is, as the link says it (SHA-256)."
            ),
            None => words!(
                shell_compared_differs_text = "The text differs from the one copied",
                note = "Said where a text is compared with the clipboard and differs."
            ),
        };
        (said, true)
    } else {
        let said = match what {
            Some(what) => words!(
                shell_compared_nothing = "No { $what } is copied to compare with",
                what = what,
                note = "Said where a value is compared with the clipboard, which holds none \
                        like it; what: what it is, as the link says it (SHA-256)."
            ),
            None => words!(
                shell_compared_nothing_text = "No text is copied to compare with",
                note = "Said where a text is compared with the clipboard, which holds none \
                        like it."
            ),
        };
        (said, true)
    }
}

/// What `ui.view` and `ui.view_button` say of a view that is none.
fn unknown_view(id: &str) -> Words {
    words!(
        shell_unknown_view = "unknown view `{ $view }`",
        view = id.to_owned(),
        note = "Said to a command naming a view that is not registered; view: its id, as given."
    )
}

/// What the window says where hidden files were turned on to show a
/// renamed or revealed entry, `name`.
fn hidden_shown(name: String) -> Words {
    words!(
        shell_hidden_shown = "Hidden files are shown, { $name } among them",
        name = Name(name),
        note = "Said where a file renamed or revealed is hidden: hidden files were turned on \
                to show it."
    )
}

/// The window shows what is behind it where its grounds let it through
/// (`Theme::opacity`), blurred where the system blurs what is behind a
/// window that asks; whole otherwise, as the compositor need not draw
/// what is behind it.
fn show_behind(theme: &Theme, window: &Window) {
    window.set_background_appearance(if theme.opacity.see_through() {
        gpui::WindowBackgroundAppearance::Blurred
    } else {
        gpui::WindowBackgroundAppearance::Opaque
    });
}

/// What the theme is made of, counted up, never down: the settings, the
/// desktop's style, what a list previews and the fonts the window found
/// (ADR-071). The shell resolves the theme again when it moves.
fn theme_inputs_of(app: &App) -> u64 {
    app.settings.revision()
        + crate::desktop_style::revision()
        + crate::settings::preview_revision()
        + crate::fonts::revision()
}

/// Say beside the font and size settings what they come to as just
/// resolved (`settings::show_resolved`, ADR-117): how many settings were
/// declared again for it.
fn show_resolved(app: &Arc<App>, cx: &gpui::App) -> u64 {
    let theme = cx.global::<Theme>();
    let hundreds = crate::sizes::Part::ALL.map(|part| theme.sizes.hundred(part));
    let appearance = crate::desktop_style::appearance(cx);
    let shown = crate::settings::Shown {
        automatic: crate::fonts::automatic(app, cx.text_system()),
        hundreds,
        from: crate::desktop_style::sizes(&app.settings).from,
        fonts_automatic: crate::desktop_style::fonts_source(),
        dark: theme.is_dark,
        // What the theme's Automatic gives, whatever it says.
        automatic_dark: Theme::look(
            None,
            &crate::desktop_style::colors(&app.settings),
            appearance,
        ),
        colors_from: crate::desktop_style::colors_source(),
        system_dark: matches!(
            appearance,
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
        ),
        colors: crate::desktop_style::revision(),
    };
    crate::settings::show_resolved(app, shown)
}

/// Whether `tab.close` with `args`, asked in `window`, closes that
/// window's last tab (the tab named, else the one shown), which takes the
/// window with it.
fn closes_last_tab(
    app: &App,
    window: skwir_core::workspace::WindowId,
    args: &serde_json::Value,
) -> bool {
    let ws = app.workspace.read();
    let tab = match args.get("tab").filter(|tab| !tab.is_null()) {
        Some(tab) => serde_json::from_value::<skwir_core::workspace::TabId>(tab.clone()).ok(),
        None => ws.window(window).map(|w| w.shown().id),
    };
    tab.and_then(|tab| ws.window_of_tab(tab))
        .filter(|w| *w == window)
        .and_then(|w| ws.window(w))
        .is_some_and(|w| w.tabs().len() == 1)
}

/// Whether the keyboard is in a toolbar popup (its rows'), whose own keys
/// walk it.
fn in_toolbar_popup(window: &Window) -> bool {
    window
        .context_stack()
        .iter()
        .any(|context| context.contains("ToolbarPopup"))
}

/// The names the renames and swaps of `changes` (in the order told) end
/// at: each entry followed through the names it took on the way, as a
/// bulk rename's cycle passes through a temporary name; in the order they
/// were first given.
fn renamed_to(changes: &[skwir_core::op::Change]) -> Vec<std::path::PathBuf> {
    use skwir_core::op::Change;
    use std::path::{Path, PathBuf};
    let mut now: HashSet<&Path> = HashSet::new();
    let mut told: Vec<&Path> = Vec::new();
    for change in changes {
        match change {
            Change::Rename { from, to } => {
                now.remove(from.as_path());
                now.insert(to);
                told.push(to);
            }
            // Each entry stands where the other stood: both names are
            // renamed entries'.
            Change::Swap { a, b } => {
                now.insert(a);
                now.insert(b);
                told.extend([a.as_path(), b.as_path()]);
            }
            _ => {}
        }
    }
    let mut given: HashSet<&Path> = HashSet::new();
    told.into_iter()
        .filter(|path| now.contains(path) && given.insert(path))
        .map(PathBuf::from)
        .collect()
}

/// What the window says of renamed entries it shows otherwise than they
/// were: hidden files turned on for `unhid`, and those still `left_out`,
/// by the filter where the pane is `filtered`.
fn renamed_said(unhid: Option<String>, left_out: &[String], filtered: bool) -> Option<Words> {
    let unhid = unhid.map(hidden_shown);
    let left = match (left_out, filtered) {
        ([], _) => None,
        (left, true) => Some(words!(
            shell_renamed_filtered = "{ $count ->
                [1] { $name } is renamed, but the filter leaves it out
               *[other] { $count } renamed items are left out by the filter
            }",
            count = left.len(),
            name = Name(left[0].clone()),
            note = "Said where what was renamed is not shown, as the pane's filter leaves it \
                    out; name: the one renamed."
        )),
        (left, false) => Some(words!(
            shell_renamed_not_shown = "{ $count ->
                [1] { $name } is renamed, but not shown here
               *[other] { $count } renamed items are not shown here
            }",
            count = left.len(),
            name = Name(left[0].clone()),
            note = "Said where what was renamed is not shown in the pane; name: the one \
                    renamed."
        )),
    };
    match (unhid, left) {
        (Some(unhid), Some(left)) => Some(words!(
            shell_renamed_both = "{ $unhid }. { $left }",
            unhid = unhid,
            left = left,
            note = "Two sentences said of renamed entries: hidden files turned on to show one \
                    (Hidden files are shown, “.a” among them), then what is still not shown \
                    (2 renamed items are not shown here)."
        )),
        (said, None) | (None, said) => said,
    }
}

#[cfg(test)]
mod tests {
    use skwir_core::words::Words;

    /// Deleting for good asks first unless the user asked for it so and
    /// turned the question off (`core.delete_asks`). What deletes for good
    /// in place of the trash (a network folder's Delete, whose plan core's
    /// `trash` makes so) asks either way, and what Undo takes back never.
    #[test]
    fn deleting_for_good_asks_first_unless_turned_off() {
        use super::asks_first;
        use skwir_core::command::{Invocation, Outcome};
        use skwir_core::op::{Delete, EntryRef, Operation};
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("it's été.txt");
        std::fs::write(&file, "x").unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let plan = |name: &str| {
            let args = serde_json::json!({ "entries": [file.to_string_lossy()] });
            match app.dispatch(&Invocation::with_args(name, &args)) {
                Ok(Outcome::Plan(plan)) => plan,
                other => panic!("{name}: expected a plan, got {other:?}"),
            }
        };
        let deleted = plan("delete");
        assert!(asks_first(&deleted, true));
        assert!(!asks_first(&deleted, false), "asked for good, not asked");
        let trashed = plan("trash");
        assert!(!asks_first(&trashed, true), "Undo takes it back");
        let instead = skwir_core::Plan::with_steps(
            Words::as_written("delete"),
            vec![Box::new(Delete {
                entry: EntryRef::from_path(&file).unwrap(),
            }) as Box<dyn Operation>],
        );
        assert!(asks_first(&instead, false), "asked for the trash");
    }

    /// What is asked from the Folders pane is carried out where it means
    /// something (ADR-154, 2 and 7): Open in New Tab and in New Window on
    /// the tree's selection, as the middle button's tab; where to go, a new
    /// tab and hidden files in the files; a search or a filter in the
    /// files' address field, which the tree does not draw; the cursor's
    /// moves and the prompts in the tree.
    #[test]
    fn what_the_folders_pane_asks_is_carried_out_where_it_means_something() {
        use super::{FromFolders, from_folders};
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::commands::declare_all(&app);
        let route = |name: &str| from_folders(name, app.commands.get(name).as_ref());
        assert_eq!(route("open"), FromFolders::Shows);
        for name in ["tab.open", "window.open", "select_all", "expand", "refresh"] {
            assert_eq!(route(name), FromFolders::Tree, "{name}");
        }
        for name in ["up", "navigate", "tab.new", "window.new", "toggle_hidden"] {
            assert_eq!(route(name), FromFolders::Files, "{name}");
        }
        for name in ["ui.search", "ui.filter", "ui.view", "ui.split"] {
            assert_eq!(route(name), FromFolders::FilesUi, "{name}");
        }
        for name in ["ui.cursor", "ui.rename_prompt", "ui.mkdir_prompt"] {
            assert_eq!(route(name), FromFolders::TreeUi, "{name}");
        }
    }
    /// A reveal waits ten seconds at most, never acting after; the time
    /// it cannot look (its tab not shown, its folder held back whole) does
    /// not count; its location left, it goes.
    #[test]
    fn a_reveal_waits_its_time_but_not_while_it_cannot_look() {
        use super::{Due, Reveal};
        use skwir_core::workspace::PaneId;
        use std::time::{Duration, Instant};
        let secs = Duration::from_secs;
        let now = Instant::now();
        let mut reveal = Reveal::new(PaneId(1), vec!["l'été.txt".into()]);
        reveal.until = now + secs(10);
        assert!(matches!(reveal.due(true, now), Due::Looks));
        // Its tab hidden at 4 s, for a minute: six seconds are left.
        assert!(matches!(reveal.due(false, now + secs(4)), Due::Waits));
        assert!(matches!(reveal.due(false, now + secs(60)), Due::Waits));
        let back = now + secs(64);
        assert!(matches!(reveal.due(true, back), Due::Looks));
        assert!(matches!(reveal.due(true, back + secs(5)), Due::Looks));
        assert!(matches!(reveal.due(true, back + secs(7)), Due::Goes));
        let mut left = Reveal::new(PaneId(1), Vec::new());
        left.lifetime.cancel();
        assert!(matches!(left.due(true, Instant::now()), Due::Goes));
    }

    /// What a link or a plan is about to select makes its pane's preview
    /// not known yet (ADR-163, 2) until it selected some of it: from then
    /// on the selection is what the preview shows, the others coming or
    /// not. A rename followed selects nothing; another pane is not its.
    #[test]
    fn a_reveal_selects_soon_until_it_selected_some() {
        use super::Reveal;
        use skwir_core::workspace::PaneId;
        let names = || vec!["l'été.txt".into(), "two words.md".into()];
        let mut reveal = Reveal::new(PaneId(1), names());
        assert!(reveal.selects_soon(PaneId(1)));
        assert!(!reveal.selects_soon(PaneId(2)));
        // One of the two listed and selected; the other waited for.
        reveal.selected = Some(7);
        assert!(!reveal.selects_soon(PaneId(1)));
        let renamed = Reveal::renamed(PaneId(1), names(), None);
        assert!(!renamed.selects_soon(PaneId(1)));
    }

    /// A rename is followed to the name it ends at: a bulk rename's cycle
    /// through a temporary name ends at the names asked, never at the
    /// temporary one; a swap's two names are both renamed entries'.
    #[test]
    fn renames_are_followed_to_the_names_they_end_at() {
        use skwir_core::op::Change;
        use std::path::PathBuf;
        let at = |name: &str| PathBuf::from("/example").join(name);
        let rename = |from: &str, to: &str| Change::Rename {
            from: at(from),
            to: at(to),
        };
        // a and b swapped through a temporary name, then c renamed twice.
        let changes = [
            rename("a", ".skwir-rename-1"),
            rename("b", "a"),
            rename(".skwir-rename-1", "b"),
            rename("c's notes", "C's Notes"),
            rename("C's Notes", "c’s notes"),
        ];
        assert_eq!(
            super::renamed_to(&changes),
            [at("a"), at("b"), at("c’s notes")]
        );
        let swap = Change::Swap {
            a: at("Été"),
            b: at("winter"),
        };
        assert_eq!(super::renamed_to(&[swap]), [at("Été"), at("winter")]);
    }

    /// What a rename moved out of sight is said: hidden files turned on,
    /// and what the filter (or else something) still leaves out.
    #[test]
    fn what_a_rename_moved_out_of_sight_is_said() {
        let names = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        let said = |unhid: Option<&str>, left: &[&str], filtered: bool| {
            super::renamed_said(unhid.map(str::to_owned), &names(left), filtered)
                .map(|said| said.english())
        };
        assert_eq!(said(None, &[], true), None);
        assert_eq!(
            said(Some(".l'été"), &[], false).as_deref(),
            Some("Hidden files are shown, “.l'été” among them")
        );
        assert_eq!(
            said(None, &["draft"], true).as_deref(),
            Some("“draft” is renamed, but the filter leaves it out")
        );
        assert_eq!(
            said(Some(".a"), &["b", "c"], false).as_deref(),
            Some("Hidden files are shown, “.a” among them. 2 renamed items are not shown here")
        );
    }

    /// Two places that want one view are told apart, so the second is shown
    /// in it though another was chosen in the first.
    #[test]
    fn a_place_s_view_is_the_place_s() {
        use super::PlaceView;
        let at = |rest: &str| skwir_core::Location::new("test", rest);
        let grid: std::sync::Arc<str> = "grid".into();
        let first = PlaceView::default().moved(Some(&at("a")), Some(&grid));
        let first = first.expect("a place shown");
        assert_eq!(first.moved(Some(&at("a")), Some(&grid)), None);
        let second = first.moved(Some(&at("b")), Some(&grid));
        assert_eq!(second.and_then(|place| place.at), Some(at("b")));
        assert!(first.moved(Some(&at("a")), None).is_some());
    }

    /// A place's own view covers whatever the pane's is, the columns
    /// included, and so does another view chosen there: the pane's own is
    /// back once it goes elsewhere.
    #[test]
    fn a_view_chosen_in_a_place_leaves_the_pane_s_own() {
        let covered = super::Views {
            shown: "covers",
            own: Some("columns"),
            under_lens: None,
        };
        let chosen = covered.choose("list", false, true, |_| true);
        assert_eq!((chosen.shown, chosen.own), ("list", Some("columns")));
    }

    /// A lens is shown over the pane's own view (ADR-132): from a folder
    /// that remembers the list, a pane whose own is the grid goes to Usage
    /// and back to the list, and its own is still the grid; a view of the
    /// pane's own (the columns) chosen is the pane's.
    #[test]
    fn a_lens_never_takes_the_place_of_the_panes_own_view() {
        use super::Views;
        let remembered = |view: &str| view == "list" || view == "grid";
        // In the folder: its list shown, the pane's grid set aside.
        let in_folder = Views {
            shown: "list",
            own: Some("grid"),
            under_lens: None,
        };
        let lens = in_folder.choose("usage", true, false, remembered);
        assert_eq!(
            (lens.shown, lens.own, lens.under_lens),
            ("usage", None, Some("grid"))
        );
        let back = lens.choose("list", false, true, remembered);
        assert_eq!(back, in_folder, "the grid still the pane's own");
        // A lens from a lens keeps the own under it.
        let again = lens.choose("map", true, false, remembered);
        assert_eq!(again.under_lens, Some("grid"));
        // From the lens to the columns: the pane's own is the columns.
        let columns = lens.choose("columns", false, false, remembered);
        assert_eq!((columns.own, columns.under_lens), (None, None));
        // From the columns to a folder's view: that view the pane's too.
        let chosen = columns.choose("grid", false, true, remembered);
        assert_eq!((chosen.shown, chosen.own), ("grid", None));
    }

    #[test]
    fn a_checksum_is_compared_with_what_is_copied() {
        let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let said = |copied: &str| {
            let (said, wrong) = super::compared(sum, copied, Some(Words::as_written("SHA-256")));
            (said.english(), wrong)
        };
        assert_eq!(
            said(&sum.to_uppercase()),
            ("The SHA-256 is the one copied".into(), false)
        );
        assert_eq!(
            said(&format!("{sum}  it's a café.iso\n")),
            ("The SHA-256 is the one copied".into(), false),
            "as sha256sum writes it"
        );
        assert_eq!(
            said(&"0".repeat(64)),
            ("The SHA-256 differs from the one copied".into(), true)
        );
        assert_eq!(
            said("a sentence"),
            ("No SHA-256 is copied to compare with".into(), true)
        );
    }
}
