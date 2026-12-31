//! The folders unfolding in the sidebar (ADR-155): under the places, each
//! place that is a folder unfolds where it stands; in a section, a Folders
//! section of its own holds the roots chosen, each unfolding.
//!
//! The rows are the Folders pane's entries (ADR-154), drawn by the Tree
//! view's row at the sidebar's size (`views::list::sidebar_rows`), each
//! root's folders one child of the sidebar's scrolled column built only
//! where it shows (`elements::stretch`). The keys cross from a place to its
//! folders and back (`enter_folders`, `leave_folders`): the one stretch
//! that holds the pane's cursor carries its focus and keys.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};
use skwir_core::command::Invocation;
use skwir_core::entry::EntryId;
use skwir_core::registry::{ChoiceLook, MenuItem, Place, Submenu, groups};
use skwir_core::words;
use skwir_core::words::Words;
use skwir_core::workspace::PaneId;

use crate::list::Step;
use crate::shell::Shell;
use crate::sidebar::Item;
use crate::sizes::Part;
use crate::theme::Theme;

/// Where the folders unfold in the sidebar (`ui.folders`, ADR-155, 1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FoldersWay {
    /// Under each place that is a folder.
    Places,
    /// In a Folders section of their own.
    Section,
    /// Nowhere, by default: the sidebar is its places until asked.
    #[default]
    Off,
}

impl FoldersWay {
    /// Its value in `ui.folders`.
    pub fn as_str(self) -> &'static str {
        match self {
            FoldersWay::Places => "places",
            FoldersWay::Section => "section",
            FoldersWay::Off => "off",
        }
    }

    /// The way `ui.folders` names, not shown by default.
    pub fn named(name: Option<&str>) -> Self {
        match name {
            Some("places") => FoldersWay::Places,
            Some("section") => FoldersWay::Section,
            _ => FoldersWay::Off,
        }
    }
}

/// The group of the folders' own section (ADR-155, 3).
pub const SECTION: &str = groups::FOLDERS.id;

/// Whether `place`'s folders unfold under it (ADR-155, 2): a folder at a
/// path, its own location, nothing to do before it opens; not where a
/// dialog lists where its program was (Recent Folders, Skwir Tabs), which
/// change as it goes.
pub fn unfolds_here(place: &Place) -> bool {
    place.group != groups::RECENT_FOLDERS.id
        && place.group != groups::SKWIR_TABS.id
        && skwir_core::roots::unfolds(place).is_some()
}

/// The Folders pane's rows as the sidebar draws them this frame.
pub(crate) struct Tree {
    pub pane: PaneId,
    /// How many rows its order holds.
    pub count: usize,
    /// Each root's folders in its order, by the root's row: those after
    /// it, before the next root.
    slices: HashMap<EntryId, Range<usize>>,
    /// The roots open in place.
    open: HashSet<EntryId>,
    /// Whether it has the keyboard.
    pub focused: bool,
    /// Where its cursor is in its order.
    pub cursor: Option<usize>,
    /// Its cursor's entry.
    pub cursor_id: Option<EntryId>,
    /// A row its view was asked to bring into view, into the middle or not.
    reveal: Option<(usize, bool)>,
    /// How tall a row is: a place's of one line (ADR-155, 5).
    row_height: f32,
}

impl Tree {
    /// Whether the place of `key` is unfolded.
    pub fn is_open(&self, key: &str) -> bool {
        self.open.contains(&skwir_core::roots::row_id(key))
    }

    /// The folders unfolded under the place of `key`, if any.
    pub fn under(&self, key: &str) -> Option<Range<usize>> {
        let root = skwir_core::roots::row_id(key);
        if !self.open.contains(&root) {
            return None;
        }
        self.slices.get(&root).filter(|r| !r.is_empty()).cloned()
    }

    /// The whole tree, roots and folders, as a section draws it.
    pub fn all(&self) -> Option<Range<usize>> {
        (self.count > 0).then_some(0..self.count)
    }
}

impl Shell {
    /// The places the sidebar draws that unfold (ADR-155, 2), by key in its
    /// order: those shown, in sections not put away. The Folders pane's
    /// roots, under the places.
    pub(crate) fn unfolding_places(&self) -> Vec<String> {
        let sections = &self.sidebar_sections;
        self.arranged_places()
            .iter()
            .filter(|a| a.shown && !sections.hidden.contains(&a.place.group))
            .filter(|a| unfolds_here(&a.place))
            .map(|a| a.place.key())
            .collect()
    }

    /// The Folders pane's rows as the sidebar draws them (ADR-155), while
    /// the folders show and their pane is made.
    pub(crate) fn folders_tree(&mut self, window: &Window) -> Option<Tree> {
        if self.prefs.folders == FoldersWay::Off || !self.folders_shown() {
            return None;
        }
        let ui = self.folders.as_ref()?;
        let pane = ui.id;
        let focused = ui.focus.is_focused(window);
        let list = &ui.list;
        let count = list.sorted.len();
        let (roots, open, cursor) = {
            let ws = self.app.workspace.read();
            let p = ws.pane(pane)?;
            (
                p.listing.ids().collect::<Vec<EntryId>>(),
                p.roots_open().into_iter().collect::<HashSet<EntryId>>(),
                p.selection.cursor,
            )
        };
        // The roots are the rows at the top of the tree, each followed by
        // its folders: found by their places in the order, few as they are.
        let mut at: Vec<(usize, EntryId)> = roots
            .into_iter()
            .filter_map(|id| Some((list.index_of(id)?, id)))
            .collect();
        at.sort_unstable_by_key(|(ix, _)| *ix);
        let slices = at
            .iter()
            .enumerate()
            .map(|(i, (ix, id))| (*id, ix + 1..at.get(i + 1).map_or(count, |next| next.0)))
            .collect();
        let cursor_id = cursor;
        let cursor = cursor.and_then(|id| list.index_of(id));
        // A place's row of one line: its Body text's line, its padding, its
        // border, at least its least height (`sidebar::render`).
        let rem = window.rem_size();
        let mut body = window.text_style();
        body.font_size = gpui::rems(crate::sizes::Text::Body.rems()).into();
        let row_height = (f32::from(body.line_height_in_pixels(rem))
            + 2. * f32::from(crate::sizes::sized(3.).to_pixels(rem))
            + 2.)
            .max(f32::from(crate::sizes::sized(26.).to_pixels(rem)));
        // What is brought into view: the cursor once it moved (a key, a
        // click, the files followed), until a stretch draws it; what the
        // view was asked meanwhile only says whether into the middle.
        let asked = self
            .with_pane(pane, |this| this.with_view(|view, _| view.take_asked()))
            .flatten()
            .flatten();
        let reveal = if cursor_id == self.folders_revealed {
            asked
        } else {
            cursor.map(|ix| (ix, asked.is_some_and(|(_, middle)| middle)))
        };
        Some(Tree {
            pane,
            count,
            slices,
            open,
            focused,
            cursor,
            cursor_id,
            reveal,
            row_height,
        })
    }

    /// The Folders pane's rows `range`, a child of the sidebar's column
    /// under `label`'s place or the section's heading (ADR-155, 4), built
    /// where it shows; with the pane's keys when `keys`, the stretch that
    /// holds its cursor.
    pub(crate) fn folders_stretch(
        &mut self,
        tree: &Tree,
        range: Range<usize>,
        label: String,
        keys: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pane = tree.pane;
        let height = tree.row_height;
        let start = range.start;
        let focused = tree.focused;
        let reveal = tree
            .reveal
            .filter(|(ix, _)| range.contains(ix))
            .map(|(ix, middle)| crate::elements::stretch::Reveal {
                row: ix - start,
                middle,
                scroll: self.sidebar_scroll.clone(),
            });
        if reveal.is_some() {
            self.folders_revealed = tree.cursor_id;
        }
        let rows = crate::elements::stretch::stretch(
            range.len(),
            height,
            cx.processor(move |this: &mut Shell, shown: Range<usize>, window, cx| {
                this.with_pane(pane, |this| {
                    let theme = cx.global::<Theme>().clone();
                    let at = start + shown.start..start + shown.end;
                    // A page of the keys' paging: the rows the column
                    // shows, as tall as it is, said by the stretch with the
                    // keys alone (another's may peek in at an edge).
                    if keys {
                        let rows = f32::from(window.content_mask().bounds.size.height) / height;
                        #[allow(
                            clippy::cast_possible_truncation,
                            clippy::cast_sign_loss,
                            reason = "floored, at least one, a count of rows a window shows"
                        )]
                        let rows = rows.floor().max(1.) as usize;
                        let list = &mut this.ui_mut().list;
                        list.visible_rows = rows;
                        list.visible_items = shown.len();
                    }
                    let mut data = this.rows(at.clone(), SIDEBAR_ICON, true);
                    // The cursor's ring and what a screen reader hears as
                    // focused, while the folders have the keyboard alone:
                    // the sidebar's cursor is the one otherwise.
                    for r in &mut data {
                        r.look.cursor &= focused;
                    }
                    this.request_hydrate(data.iter().map(|r| r.look.id).collect::<Vec<_>>());
                    crate::views::list::sidebar_rows(this, &theme, (at, height), &data, cx)
                })
                .unwrap_or_default()
            }),
        )
        .reveal(reveal);
        // A place's margins. A right-click on a folder opened its menu as
        // it was pressed (`list::entry_mouse`): the sidebar's own, the
        // sections', is not opened over it.
        let el = div()
            .id(("folders", start))
            .role(gpui::Role::Group)
            .when(self.a11y, |d| d.aria_label(label))
            .w_full()
            .flex_none()
            .px_1()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|_, _: &gpui::MouseDownEvent, _, cx| cx.stop_propagation()),
            )
            .child(rows);
        if !keys {
            return el.into_any_element();
        }
        self.with_pane(pane, |this| this.pane_keys(el, cx).into_any_element())
            .unwrap_or_else(|| div().into_any_element())
    }

    /// The keys go from the sidebar onto row `ix` of the folders it draws
    /// (ADR-155, 6): the Folders pane has the keyboard, and the folder is
    /// shown in the files as an arrow's move shows it.
    pub(crate) fn enter_folders(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ui) = self.folders.as_ref() else {
            return;
        };
        let (folders, focus) = (ui.id, ui.focus.clone());
        window.focus(&focus, cx);
        self.with_pane(folders, |this| {
            this.cursor_onto_row(
                isize::try_from(ix).unwrap_or(isize::MAX),
                Step::Select,
                window,
                cx,
            );
        });
        self.show_from_folders(folders, true, window, cx);
        cx.notify();
    }

    /// A move of the Folders pane's cursor to `target` from the folders the
    /// sidebar draws it in (ADR-155, 6), `found` where the row was found
    /// (Find again) rather than reached by a move: where it goes among
    /// them, or `None` where it left them, the keys back to the sidebar,
    /// onto the place or heading above them or what follows it
    /// (`crossing`).
    pub(crate) fn leave_folders(
        &mut self,
        target: isize,
        found: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<isize> {
        let Some((item, range)) = self
            .cursor_index()
            .and_then(|cursor| self.sidebar_keys.tree_holding(cursor))
        else {
            return Some(target);
        };
        let after = self.sidebar_keys.after(&item);
        // A row found under another place (Find again) is gone to; a move
        // (an arrow, a page, an end) crosses by the sidebar's order, never
        // by the pane's, which has the roots by name.
        let drawn = found
            && usize::try_from(target)
                .ok()
                .and_then(|target| self.sidebar_keys.tree_holding(target))
                .is_some();
        let to = match crossing(&range, target, after.is_some(), drawn) {
            Crossing::Within(target) => return Some(target),
            Crossing::Above => item,
            Crossing::Below => after?,
        };
        window.focus(&self.sidebar_keys.focus, cx);
        self.sidebar_keys.cursor = Some(to);
        self.sidebar_keys.reveal = true;
        cx.notify();
        None
    }

    /// What a key of the sidebar does with the folders (ADR-155, 6), as
    /// `folders_step` says. Whether it was the folders' to answer.
    pub(crate) fn sidebar_folders_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(cursor) = self.sidebar_keys.cursor.clone() else {
            return false;
        };
        let before = self.sidebar_keys.before(&cursor);
        let unfolded = match &cursor {
            Item::Place { key, .. } => self.sidebar_keys.unfolding.get(key).copied(),
            _ => None,
        };
        let step = folders_step(
            key,
            &cursor,
            before.as_ref(),
            self.sidebar_keys.trees(),
            unfolded,
        );
        match (step, &cursor) {
            (Some(FoldersStep::Enter(ix)), _) => self.enter_folders(ix, window, cx),
            (Some(FoldersStep::Unfold(open)), Item::Place { key, .. }) => {
                self.unfold_place(key, open, window, cx);
            }
            _ => return false,
        }
        true
    }

    /// What the Folders section's heading's menu adds (ADR-155, 3): every
    /// root offered, checked while the tree shows it, then Fold All.
    pub(crate) fn folders_section_items(&self) -> Vec<MenuItem> {
        let item = |title: Words, command: Invocation, order: i32, icon: Option<&str>| MenuItem {
            menu: "sidebar".into(),
            title,
            command,
            when: None,
            order,
            icon: icon.map(str::to_owned),
            submenu: None,
            checked: None,
            choice: None,
            color: None,
            same: None,
        };
        let mut items = Vec::new();
        let roots = self.app.roots_offered(self.window_id);
        for (i, (place, shown)) in roots.into_iter().enumerate() {
            let title = self
                .app
                .registry
                .user_title(&place)
                .map_or_else(|| place.title.clone(), Words::name_alone);
            let command = Invocation::with_args(
                "folders.choose",
                &serde_json::json!({
                    "key": place.key(),
                    "shown": !shown,
                    "window": self.window_id,
                }),
            );
            // What the tree shows (4xx, ADR-099), in one group of the menu.
            let order = 400 + i32::try_from(i.min(99)).unwrap_or_default();
            items.push(item(title, command, order, place.icon.as_deref()).checked(shown));
        }
        if let Some(pane) = self.folders_id() {
            items.push(item(
                words!(
                    sidebar_folders_fold_all = "Fold All",
                    note = "An item of the Folders section's menu: close every folder opened in its tree (ADR-154)."
                ),
                Invocation::with_args(
                    "expand",
                    &serde_json::json!({ "pane": pane, "mode": "collapse_all" }),
                ),
                500,
                Some("fold"),
            ));
        }
        items
    }

    /// The Folder Tree submenu of the sidebar's headings (ADR-155, 1):
    /// where the folders unfold, and, under the places, whether the folder
    /// shown unfolds a folded place.
    pub(crate) fn folders_way_items(&self) -> Vec<MenuItem> {
        let submenu = Submenu::new(
            "sidebar.folders",
            words!(
                sidebar_show_folders = "Folder Tree",
                note = "A submenu of the sidebar's headings' menu: where the tree of folders unfolds (ADR-155)."
            ),
        );
        let way = self.prefs.folders;
        let value = |title: Words, to: FoldersWay, order: i32| {
            MenuItem::new(
                "sidebar",
                title,
                "",
                order,
                Invocation::with_args(
                    "ui.toggle_folders",
                    &serde_json::json!({ "way": to.as_str() }),
                ),
            )
            .submenu(submenu.clone())
            .value_of(
                "ui.folders",
                words!(
                    sidebar_folders_way = "Folder tree",
                    note = "The name of the choice of where the sidebar unfolds folders (ADR-155)."
                ),
                ChoiceLook::Icons,
                way == to,
            )
        };
        let mut items = vec![
            value(
                words!(
                    sidebar_folders_under_places = "Under Each Place",
                    note = "A value of the Folder Tree submenu: each place that is a folder (Home, a drive, a server, whatever section it is in) unfolds where it stands (ADR-155)."
                ),
                FoldersWay::Places,
                700,
            ),
            value(
                words!(
                    sidebar_folders_in_section = "In Its Own Section",
                    note = "A value of the Folder Tree submenu: the tree in a Folders section of its own (ADR-155)."
                ),
                FoldersWay::Section,
                701,
            ),
            value(
                words!(
                    sidebar_folders_not_shown = "Off",
                    note = "A value of the Folder Tree submenu: no folder tree in the sidebar (ADR-155)."
                ),
                FoldersWay::Off,
                702,
            ),
        ];
        // A switch of its own beside the three ways, not one of them: a
        // group of its own (800), so a line stands between them.
        if way == FoldersWay::Places {
            items.push(
                MenuItem::new(
                    "sidebar",
                    words!(
                        sidebar_folders_follow = "Expand to the Folder Shown",
                        note = "A switch of the Folder Tree submenu, after its values: unfold the place holding the folder the files show, down to it, even while folded (ADR-155)."
                    ),
                    "",
                    800,
                    Invocation::with_args(
                        "ui.toggle_folders",
                        &serde_json::json!({ "follow": !self.prefs.folders_follow }),
                    ),
                )
                .submenu(submenu)
                .checked(self.prefs.folders_follow),
            );
        }
        items
    }
}

/// Where a move of the Folders pane's cursor goes from the folders the
/// sidebar draws (ADR-155, 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Crossing {
    /// To this row of them.
    Within(isize),
    /// Out, to the place or heading above them.
    Above,
    /// Out, to what the sidebar draws after them.
    Below,
}

/// Where a move to row `target` of the pane's order goes from folders
/// drawn as its rows `range`, `below` saying whether the sidebar draws
/// anything after them, `drawn` whether `target` is a row found under
/// another place the sidebar draws (Find again): it goes there. Any other
/// row past their ends leaves them, by the sidebar's order: an arrow, a
/// page or an end key never jumps by the pane's, which has the roots by
/// name. Past their last with nothing after, it stays on their last.
fn crossing(range: &Range<usize>, target: isize, below: bool, drawn: bool) -> Crossing {
    let start = isize::try_from(range.start).unwrap_or(isize::MAX);
    let end = isize::try_from(range.end).unwrap_or(isize::MAX);
    if (start..end).contains(&target) || drawn {
        Crossing::Within(target)
    } else if target < start {
        Crossing::Above
    } else if below {
        Crossing::Below
    } else {
        Crossing::Within(end - 1)
    }
}

/// What a key of the sidebar does with the folders it draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FoldersStep {
    /// The keys onto this row of the Folders pane's order.
    Enter(usize),
    /// The place under the cursor unfolded, or folded.
    Unfold(bool),
}

/// What `key` on the sidebar's `cursor` does with the folders it draws
/// (ADR-155, 6), from what the last frame drew: `before` the cursor,
/// `trees` the folders under each item, `unfolded` whether the place
/// under the cursor is (`None`: it does not unfold). Down on a place or
/// heading with folders under it goes to the first, Up below them to the
/// last; Right on a place goes in, or unfolds it, Left folds it; Right on
/// the Folders section's heading goes in. `None`: the sidebar's own.
pub(crate) fn folders_step(
    key: &str,
    cursor: &Item,
    before: Option<&Item>,
    trees: &[(Item, Range<usize>)],
    unfolded: Option<bool>,
) -> Option<FoldersStep> {
    let under = |item: &Item| {
        trees
            .iter()
            .find(|(i, range)| i == item && !range.is_empty())
            .map(|(_, range)| range.clone())
    };
    match (key, cursor) {
        ("down", _) => under(cursor).map(|range| FoldersStep::Enter(range.start)),
        ("up", _) => before
            .and_then(under)
            .map(|range| FoldersStep::Enter(range.end - 1)),
        ("right", Item::Place { .. }) => under(cursor)
            .map(|range| FoldersStep::Enter(range.start))
            .or_else(|| (unfolded == Some(false)).then_some(FoldersStep::Unfold(true))),
        ("right", Item::Group(group)) if group == SECTION => {
            under(cursor).map(|range| FoldersStep::Enter(range.start))
        }
        ("left", Item::Place { .. }) => {
            (unfolded == Some(true)).then_some(FoldersStep::Unfold(false))
        }
        _ => None,
    }
}

/// The icon of a folder unfolded in the sidebar, in pixels: a place's.
const SIDEBAR_ICON: u16 = 16;

/// The chevron at the start of a place's row that unfolds it (ADR-155, 2),
/// `open` or not, a slot as wide where `unfolds` is `None` so every place
/// of the section stands aligned. Pressing it unfolds or folds the place,
/// and only that.
pub(crate) fn place_chevron(
    unfolds: Option<(u64, String, bool)>,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> Div {
    let scale = theme.sizes.scale(Part::Interface);
    let slot = div().w(scale.px(CHEVRON)).flex_none().flex().items_center();
    let Some((i, key, open)) = unfolds else {
        return slot;
    };
    slot.child(
        div()
            .id(crate::elements::known_by("unfold", i))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.unfold_place(&key, !open, window, cx);
                }),
            )
            .child(
                crate::sides::symbol(if open { "chevron" } else { "right" })
                    .size(scale.px(CHEVRON))
                    .text_color(theme.text_muted),
            ),
    )
}

/// The chevron's side: the Tree view's disclosure's, so a place's icon
/// stands where its folders' chevrons do.
const CHEVRON: f32 = 12.;

#[cfg(test)]
mod tests {
    use super::{Crossing, FoldersStep, FoldersWay, Item, SECTION, crossing, folders_step};

    /// The keys leave a place's folders past either end, to the place
    /// above or what follows it; past the last of what the sidebar draws
    /// last they stay on its last folder, never on a row drawn nowhere; a
    /// row drawn under another place is gone to (ADR-155, 6).
    #[test]
    fn the_keys_leave_the_folders_past_their_ends() {
        let range = 4..9;
        assert_eq!(crossing(&range, 5, true, true), Crossing::Within(5));
        assert_eq!(crossing(&range, 8, false, true), Crossing::Within(8));
        assert_eq!(crossing(&range, 3, true, false), Crossing::Above);
        assert_eq!(crossing(&range, -1, false, false), Crossing::Above);
        assert_eq!(crossing(&range, 9, true, false), Crossing::Below);
        // Nothing drawn after: Down, End and Page Down stay inside.
        assert_eq!(crossing(&range, 9, false, false), Crossing::Within(8));
        assert_eq!(crossing(&range, 40, false, false), Crossing::Within(8));
        // A row found under another place (Find again): there, before or
        // after, whatever follows.
        assert_eq!(crossing(&range, 1, true, true), Crossing::Within(1));
        assert_eq!(crossing(&range, 12, false, true), Crossing::Within(12));
        assert_eq!(crossing(&range, 12, true, true), Crossing::Within(12));
        // Page Down (a move, not a row found) ending in another place's
        // folders below: to what the sidebar draws after them, or, with
        // nothing after, their last; Page Up above them: to the place.
        assert_eq!(crossing(&range, 12, true, false), Crossing::Below);
        assert_eq!(crossing(&range, 12, false, false), Crossing::Within(8));
        assert_eq!(crossing(&range, 1, true, false), Crossing::Above);
    }

    /// The sidebar's keys go into the folders it draws and unfold or fold
    /// a place (ADR-155, 6); elsewhere they are the sidebar's own.
    #[test]
    fn the_keys_cross_from_a_place_into_its_folders() {
        let place = |key: &str| Item::Place {
            group: "places".into(),
            key: key.into(),
        };
        let (home, docs) = (place("home"), place("docs"));
        let trees = [(home.clone(), 1..4)];
        let step = |key, cursor: &Item, before: Option<&Item>, unfolded| {
            folders_step(key, cursor, before, &trees, unfolded)
        };
        // Down from Home unfolded, Up from the place after its folders.
        assert_eq!(
            step("down", &home, None, Some(true)),
            Some(FoldersStep::Enter(1))
        );
        assert_eq!(
            step("up", &docs, Some(&home), Some(false)),
            Some(FoldersStep::Enter(3))
        );
        assert_eq!(step("down", &docs, Some(&home), Some(false)), None);
        assert_eq!(step("up", &home, None, Some(true)), None);
        // Right goes in, or unfolds a folded place; Left folds.
        assert_eq!(
            step("right", &home, None, Some(true)),
            Some(FoldersStep::Enter(1))
        );
        assert_eq!(
            step("right", &docs, None, Some(false)),
            Some(FoldersStep::Unfold(true))
        );
        assert_eq!(
            step("left", &home, None, Some(true)),
            Some(FoldersStep::Unfold(false))
        );
        assert_eq!(step("left", &docs, None, Some(false)), None);
        // A place that does not unfold, and a heading, are the sidebar's.
        assert_eq!(step("right", &docs, None, None), None);
        let heading = Item::Group("places".into());
        assert_eq!(step("right", &heading, None, None), None);
        // The Folders section's heading goes into its tree.
        let section = Item::Group(SECTION.into());
        assert_eq!(
            folders_step("right", &section, None, &[(section.clone(), 0..5)], None),
            Some(FoldersStep::Enter(0))
        );
    }

    /// The sidebar is its places until the folders are asked for (ADR-155,
    /// 1): not shown by default, and a value no way has names none.
    #[test]
    fn the_folders_are_not_shown_until_asked_for() {
        assert_eq!(FoldersWay::default(), FoldersWay::Off);
        assert_eq!(FoldersWay::named(None), FoldersWay::Off);
        assert_eq!(FoldersWay::named(Some("tree")), FoldersWay::Off);
        for way in [FoldersWay::Places, FoldersWay::Section, FoldersWay::Off] {
            assert_eq!(FoldersWay::named(Some(way.as_str())), way);
        }
    }
}
