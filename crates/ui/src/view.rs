//! Pane views: list, tree, grid, columns, board, and the plugins' (the
//! map, Usage). One trait, registered as `ViewSpec`s.
//!
//! Rule: never derive layout from a measured size in `render`; size-dependent
//! layout lives in an element's `prepaint`, where the bounds are real (see
//! `elements::uniform_grid` and `elements::treemap`). The only size a view may
//! read outside prepaint is what its own element recorded in its last
//! prepaint (column count, visible rows), and only for keyboard navigation.
//!
//! This trait is the future `ui-api` surface for out-of-crate views; it is
//! kept in-crate until a third-party view exists (see the plan).

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{AnyElement, Context, Window};
use skwir_core::Location;
use skwir_core::registry::{Factory, ViewSpec};

use crate::shell::Shell;

/// Keyboard navigation a view interprets in its own geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    /// Half a page, as vim's Ctrl+U and Ctrl+D move.
    HalfPageUp,
    HalfPageDown,
    Home,
    End,
}

impl Nav {
    /// The key as it goes along a line drawn in the reading's direction:
    /// in a window laid out right to left (`sides`), Left goes toward the
    /// line's end (the next tile, a folder opened, a group unfolded) and
    /// Right toward its start, as they are drawn there.
    #[must_use]
    pub fn along_line(self) -> Self {
        match self {
            Nav::Left if crate::sides::rtl() => Nav::Right,
            Nav::Right if crate::sides::rtl() => Nav::Left,
            other => other,
        }
    }
}

/// What a view's zoom sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zooms {
    /// The grid's tiles.
    Tiles,
    /// The rows of the list, the tree and the columns: one size the three
    /// share (`Shell::row_zoom`), the window's as the tiles' size is.
    Rows,
    /// Its own way (`PaneView::zoom`): the map's scale.
    Own,
    /// How many levels of folders it draws inside each other (Usage),
    /// the window's as the tiles' size is: the View menu says more or
    /// fewer levels.
    Levels,
    /// Nothing: a board, a lens.
    Nothing,
}

/// What a view that measures folders knows its entries weigh, for the
/// footer (`PaneView::weighs`); `None` while it does not know yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weighs {
    /// Everything the pane shows.
    pub shown: Option<u64>,
    /// What is selected.
    pub selected: Option<u64>,
}

/// What a rename of the user's moved, for a view to bring into view
/// (`PaneView::reveal_among`): the entries, placed in the order as the view
/// draws it (`Among::placed`), never as it was when asked.
pub struct Among {
    ids: Vec<skwir_core::EntryId>,
    /// What runs once the view brought the first into view, told which:
    /// the cursor goes there.
    then: Box<dyn FnOnce(skwir_core::EntryId, &mut Window, &mut gpui::App)>,
}

impl Among {
    pub fn new(
        ids: Vec<skwir_core::EntryId>,
        then: impl FnOnce(skwir_core::EntryId, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        Among {
            ids,
            then: Box::new(then),
        }
    }

    /// Its entries' places in `list`'s order, ascending (one it no longer
    /// holds left out), and what runs once the first is brought into view.
    /// `None` when the order holds none of them.
    pub fn placed(self, list: &crate::list::ListState) -> Option<(Vec<usize>, Then)> {
        let mut placed: Vec<(usize, skwir_core::EntryId)> = self
            .ids
            .iter()
            .filter_map(|id| list.index_of(*id).map(|ix| (ix, *id)))
            .collect();
        placed.sort_unstable_by_key(|(ix, _)| *ix);
        let &(_, first) = placed.first()?;
        let then = self.then;
        Some((
            placed.into_iter().map(|(ix, _)| ix).collect(),
            Then::new(move |window, cx| then(first, window, cx)),
        ))
    }
}

/// What runs once a view did as it was asked, which it learns in prepaint:
/// in the next frame (`Window::on_next_frame`), the frame being drawn
/// taking no change.
pub struct Then(Box<dyn FnOnce(&mut Window, &mut gpui::App)>);

impl Then {
    pub fn new(then: impl FnOnce(&mut Window, &mut gpui::App) + 'static) -> Self {
        Then(Box::new(then))
    }

    /// Run it in the next frame.
    pub fn next_frame(self, window: &mut Window) {
        window.on_next_frame(self.0);
    }
}

impl std::fmt::Debug for Then {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Then")
    }
}

/// The anchor of a view's very top, its first headings shown
/// (`PaneView::restore_anchor`): the first entry, as far above it as its
/// headings reach, which each view's anchor clamps it to.
pub const VERY_TOP: (usize, f32) = (0, f32::MIN);

/// A way to render the active pane's listing.
pub trait PaneView {
    fn id(&self) -> &'static str;
    /// The view itself, for a test reading what it laid out (the grid's
    /// lines); none for a view no test reads so.
    #[cfg(test)]
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }
    /// Render the pane. The view is taken out of the shell for the call, so
    /// it gets the whole shell mutably.
    fn render(
        &mut self,
        shell: &mut Shell,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> AnyElement;
    /// Bring index `ix` of the sorted order into view, scrolling the least
    /// (nothing when it is wholly in view): a key stepping past an edge
    /// moves the view by that step, not by a page. It may be asked before
    /// the view draws (the view just chosen): a view that finds `ix` among
    /// what it drew keeps the request until it draws again.
    fn scroll_to(&mut self, ix: usize);
    /// Bring index `ix` into the middle of the view, unless it is wholly
    /// in view already (then nothing moves): a jump, such as a name typed,
    /// so what is around it shows. Near an end of the order, as near the
    /// middle as that end lets it be. A view that cannot brings it into
    /// view.
    fn scroll_to_middle(&mut self, ix: usize) {
        self.scroll_to(ix);
    }
    /// Bring the first of `among` into the middle of the view unless one
    /// of them is wholly in view (then nothing moves), and run its `then`
    /// if it did: what a rename of the user's moved (`Shell::take_renamed`).
    /// Placed and decided as the view draws (`Among::placed` in `render`,
    /// the check in prepaint), with the rows of the order as it is then;
    /// `reset` lets it go. A view that cannot tell what it shows brings
    /// the first, in `list`'s order now, into the middle
    /// (`scroll_to_middle`) and runs nothing.
    fn reveal_among(&mut self, among: Among, list: &crate::list::ListState) {
        if let Some((ixs, _)) = among.placed(list) {
            self.scroll_to_middle(ixs[0]);
        }
    }
    /// Where the view is scrolled: the index of the item at the top (the
    /// first of its row) and how many pixels into it the view begins.
    /// `None` for a view that does not scroll by items.
    fn scroll_anchor(&self) -> Option<(usize, f32)> {
        None
    }
    /// Whether the view is scrolled to its very top: there it stays as
    /// what it shows changes, what arrived above shown (`kept::at_top`).
    fn at_very_top(&self) -> bool {
        false
    }
    /// Scroll back to an anchor `scroll_anchor` gave, as exactly as the
    /// rows as they are now allow: how a tab shown again looks the same.
    /// A `within` above its row's headings is taken at them:
    /// [`VERY_TOP`] is the very top.
    fn restore_anchor(&mut self, anchor: (usize, f32)) {
        self.scroll_to(anchor.0);
    }
    /// The index of the sorted order asked into view since last taken, by
    /// a view drawn by another part of the window (the Folders pane, its
    /// rows in the sidebar, ADR-155, 4), which scrolls for it: whether it
    /// goes into the middle. `None` for a view that draws itself.
    fn take_asked(&mut self) -> Option<(usize, bool)> {
        None
    }
    /// Index delta along the pane's order for a navigation key, which the
    /// shell moves the cursor by with the key's step (`None`: the view
    /// handles it in `nav` or ignores it, and Home and End go to the
    /// order's ends).
    fn nav_delta(&self, nav: Nav, shell: &Shell) -> Option<isize>;
    /// Whether the view draws its line in the reading's direction, mirrored
    /// where the window is (`sides`): its keys reach `nav` and
    /// `nav_delta` as they go along that line (`Nav::along_line`), Left
    /// and Right swapped right to left. A map or a treemap, drawn as the
    /// screen is, says no and is given the keys as pressed.
    fn drawn_as_read(&self) -> bool {
        true
    }
    /// A chance to handle navigation the view's own way, with the key's
    /// step (Shift extends, Ctrl moves the cursor alone). Returns true if
    /// handled.
    fn nav(
        &mut self,
        _nav: Nav,
        _step: crate::list::Step,
        _shell: &mut Shell,
        _window: &mut Window,
        _cx: &mut Context<Shell>,
    ) -> bool {
        false
    }
    /// The pane's location changed.
    fn reset(&mut self) {}
    /// F5 (`refresh`), besides listing the location again: a lens gathers
    /// its own data again (Usage measures).
    fn refresh(&mut self, _shell: &mut Shell, _cx: &mut Context<Shell>) {}
    /// The size its rows' icons are looked up at
    /// (`IconCache::entry_icon`) and the side they are drawn at: what the
    /// window waits for in the first rows of a folder gone to before it
    /// draws it (`Shell::settle`, ADR-163). None where it draws no entry's
    /// icon.
    fn icon_sizes(&self, _shell: &Shell) -> Option<(u16, f32)> {
        None
    }
    /// Whether it draws its own empty, failed and gathering states, so the
    /// pane's placeholder (`placeholder.rs`) stays out of its way.
    fn draws_empty(&self) -> bool {
        false
    }
    /// What assistive technology calls the pane's container, which holds
    /// the keyboard focus: a list box of the entries, a tree of them, or a
    /// group of parts of its own (the columns, each a list box).
    fn role(&self) -> gpui::Role {
        gpui::Role::Group
    }
    /// What the zoom keys, Ctrl and the wheel, and the View menu's Zoom
    /// group size here; a view that sizes nothing has none of them.
    fn zooms(&self) -> Zooms {
        Zooms::Nothing
    }
    /// The zoom keys (`ui.zoom`, `in`, `out` or `reset`) for a view that
    /// zooms its own way (`Zooms::Own`: the map).
    fn zoom(&mut self, _dir: &str) {}
    /// Locations the pane should keep open beside `shown`, listed and
    /// current, because this view shows them too (the columns view's
    /// ancestors; `trail` is `shown`'s, for one that is no folder). Asked
    /// on every sync; the pane lets go of the rest,
    /// the location it just left included (`App::keep_locations`).
    fn kept_locations(
        &self,
        _shown: Option<&Location>,
        _trail: Option<&skwir_core::location::Trail>,
    ) -> Vec<Location> {
        Vec::new()
    }
    /// The entry it selects as the pane arrives at a folder (the columns
    /// view, gone into the folder under the cursor: its first entry once
    /// listed, ADR-160). Asked on every sync, before the pane's files are
    /// taken in, so the window changes once, its preview with it (ADR-163),
    /// never a frame later from `render`.
    fn lands(&mut self, _pane: &skwir_core::workspace::Pane) -> Option<skwir_core::EntryId> {
        None
    }
    /// What the entries shown and those selected weigh, folders included,
    /// for a view that measures folders (Usage): the footer says this
    /// instead of its files' own sizes (`weight.rs`), which count a folder
    /// as nothing.
    fn weighs(&self, _shell: &Shell) -> Option<Weighs> {
        None
    }
    /// Whether the view draws folders opened in place (`Pane::expanded`,
    /// the core `expand` command): the tree does. The pane closes them
    /// under any other view.
    fn opens_in_place(&self) -> bool {
        false
    }
    /// Whether the view lays what a search found out as the tree of its
    /// folders: the tree does, the rest shows it as it comes.
    fn lays_found_out_as_tree(&self) -> bool {
        false
    }
    /// Whether the view draws the pane's groups' headings, a folded group
    /// as its heading, which opens it again (ADR-131, 2): the list, the
    /// tree, the grid and the columns do. Under any other, the core folds nothing away
    /// (`App::set_folds_drawn`): a file there would be hidden with no
    /// heading to bring it back.
    fn draws_headings(&self) -> bool {
        false
    }
}

/// What a view's `ViewSpec::factory` holds: a constructor.
pub type ViewFactory = Arc<dyn Fn() -> Box<dyn PaneView> + Send + Sync>;

/// `title` is said where the view is named (ADR-139).
pub fn spec(
    id: &'static str,
    title: impl Into<skwir_core::words::Words>,
    order: i32,
    f: impl Fn() -> Box<dyn PaneView> + Send + Sync + 'static,
) -> ViewSpec {
    let factory: ViewFactory = Arc::new(f);
    let factory: Factory = Arc::new(factory);
    ViewSpec {
        id: id.into(),
        title: title.into(),
        icon: id.into(),
        order,
        revision: Arc::default(),
        factory,
        role: skwir_core::registry::ViewRole::Listing,
        remembered: false,
    }
}

/// Instantiate a registered view, if its factory is one of ours.
pub fn instantiate(spec: &ViewSpec) -> Option<Box<dyn PaneView>> {
    if let Some(factory) = spec.factory.downcast_ref::<ViewFactory>() {
        return Some(factory());
    }
    let renderer = spec
        .factory
        .downcast_ref::<skwir_core::registry::ViewRenderer>()?;
    crate::views::named_renderer(renderer.0)
}

pub const LIST: &str = "list";
pub const GRID: &str = "grid";
/// What a pane shows where nothing says otherwise (a first start, a view
/// gone with its plugin): the grid, as most file managers start
/// (2026-11-12, the user's choice). A window comes back in the view it was
/// left in, and a pane made from another takes that one's.
pub const FIRST: &str = GRID;
pub const COLUMNS: &str = "columns";
pub const TREE: &str = "tree";
pub const BOARD: &str = "board";
pub const USAGE: &str = "usage";

/// Reconcile by registration identity, including disable/re-enable between two frames.
/// Returns removed/replaced ids so their associated pane state can be discarded.
pub(crate) fn reconcile(
    views: &mut HashMap<&'static str, Box<dyn PaneView>>,
    registrations: &mut HashMap<String, Factory>,
    specs: &[ViewSpec],
) -> Vec<String> {
    let mut replaced = Vec::new();
    registrations.retain(|id, factory| {
        let retained = specs
            .iter()
            .any(|s| &*s.id == id && Arc::ptr_eq(&s.factory, factory));
        if !retained {
            views.remove(id.as_str());
            replaced.push(id.clone());
        }
        retained
    });
    for spec in specs {
        if !registrations.contains_key(&*spec.id) {
            if let Some(view) = instantiate(spec) {
                views.insert(view.id(), view);
            }
            registrations.insert(spec.id.to_string(), spec.factory.clone());
        }
    }
    replaced
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::words::Words;

    /// Left and Right go along a line as it is drawn: swapped where the
    /// window is mirrored, the other keys as they are.
    #[test]
    fn an_arrow_goes_along_the_line_as_drawn() {
        assert_eq!(Nav::Left.along_line(), Nav::Left);
        skwir_core::locale::set_chosen(Some(skwir_core::direction::PSEUDO_RTL.into()));
        assert_eq!(Nav::Left.along_line(), Nav::Right);
        assert_eq!(Nav::Right.along_line(), Nav::Left);
        assert_eq!(Nav::Up.along_line(), Nav::Up);
        assert_eq!(Nav::Home.along_line(), Nav::Home);
        skwir_core::locale::set_chosen(None);
        assert_eq!(Nav::Right.along_line(), Nav::Right);
    }

    #[test]
    fn plugin_views_follow_registration_lifetime() {
        let mut views = HashMap::new();
        let mut registrations = HashMap::new();
        let usage =
            || ViewSpec::named("usage", Words::as_written("Usage"), "usage", Arc::default());
        let spec = usage();
        reconcile(&mut views, &mut registrations, std::slice::from_ref(&spec));
        assert!(views.contains_key("usage"));
        assert!(reconcile(&mut views, &mut registrations, &[spec]).is_empty());
        assert_eq!(
            reconcile(&mut views, &mut registrations, &[usage()]),
            ["usage"]
        );
        assert_eq!(reconcile(&mut views, &mut registrations, &[]), ["usage"]);
        assert!(views.is_empty());
        reconcile(&mut views, &mut registrations, &[usage()]);
        assert!(views.contains_key("usage"));
        let unknown = ViewSpec::named(
            "unavailable-renderer",
            Words::as_written("Unknown"),
            "grid",
            Arc::default(),
        );
        reconcile(&mut views, &mut registrations, &[unknown]);
        assert!(views.is_empty());
    }
}
