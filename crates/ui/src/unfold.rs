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
    cursor_id: Option<EntryId>,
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
            cx.processor(move |this: &mut Shell, shown: Range<usize>, _, cx| {
                this.with_pane(pane, |this| {
                    let theme = cx.global::<Theme>().clone();
                    let at = start + shown.start..start + shown.end;
                    let list = &mut this.ui_mut().list;
                    list.visible_rows = shown.len().max(1);
                    list.visible_items = shown.len();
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

    /// A move of the Folders pane's cursor to `target` that leaves the
    /// folders the sidebar draws it in (ADR-155, 6): the keys go back to
    /// the sidebar, onto the place or heading above them, or what follows
    /// it. Whether they went.
    pub(crate) fn leave_folders(
        &mut self,
        target: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(cursor) = self.cursor_index() else {
            return false;
        };
        let Some((item, range)) = self.sidebar_keys.tree_holding(cursor) else {
            return false;
        };
        let inside = isize::try_from(range.start).unwrap_or(isize::MAX)
            ..isize::try_from(range.end).unwrap_or(isize::MAX);
        if inside.contains(&target) {
            return false;
        }
        let to = if target < inside.start {
            Some(item)
        } else {
            self.sidebar_keys.after(&item)
        };
        let Some(to) = to else {
            return false;
        };
        window.focus(&self.sidebar_keys.focus, cx);
        self.sidebar_keys.cursor = Some(to);
        self.sidebar_keys.reveal = true;
        cx.notify();
        true
    }

    /// What a key of the sidebar does with the folders (ADR-155, 6): Down
    /// on a place or heading with folders under it goes to the first, Up
    /// below them to the last; Right unfolds a place and goes in, Left
    /// folds it. Whether it was the folders' to answer.
    pub(crate) fn sidebar_folders_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(cursor) = self.sidebar_keys.cursor.clone() else {
            return false;
        };
        let under = |item: &Item| self.sidebar_keys.tree_of(item);
        match (key, &cursor) {
            ("down", _) => {
                if let Some(range) = under(&cursor) {
                    self.enter_folders(range.start, window, cx);
                    return true;
                }
                false
            }
            ("up", _) => {
                let last = self
                    .sidebar_keys
                    .before(&cursor)
                    .and_then(|before| under(&before));
                if let Some(range) = last {
                    self.enter_folders(range.end - 1, window, cx);
                    return true;
                }
                false
            }
            ("right", Item::Place { key, .. }) => {
                if let Some(range) = under(&cursor) {
                    self.enter_folders(range.start, window, cx);
                    return true;
                }
                match self.sidebar_keys.unfolding.get(key) {
                    Some(false) => {
                        self.unfold_place(key, true, window, cx);
                        true
                    }
                    _ => false,
                }
            }
            ("right", Item::Group(group)) if group == SECTION => match under(&cursor) {
                Some(range) => {
                    self.enter_folders(range.start, window, cx);
                    true
                }
                None => false,
            },
            ("left", Item::Place { key, .. }) => {
                if self.sidebar_keys.unfolding.get(key) == Some(&true) {
                    self.unfold_place(key, false, window, cx);
                    return true;
                }
                false
            }
            _ => false,
        }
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
    use super::FoldersWay;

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
