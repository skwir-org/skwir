//! Tabs (ADR-018): the strip above the panes, and the shell following the
//! workspace's tabs.
//!
//! The core owns the tabs (`skwir_core::tabs`): which panes each groups,
//! which is shown, which of its panes is active. The shell holds a `PaneUi`
//! per pane and reconciles them with the workspace whenever its revision
//! moves (`Shell::sync_tabs`): the panes of the tab shown are
//! `Shell::panes`, in the tab's order; those of other tabs wait in
//! `Shell::hidden` with what they drew from let go; those gone are
//! released. Whoever changed the tabs (a key, a click, an agent), this is
//! the one place the UI follows it.
//!
//! Showing another tab keeps the tab left drawn until the tab shown is
//! finished, for at most `HOLD` (`Shell::present`): the window goes from
//! one finished frame to the next, with no blank or half-listed one.
//!
//! The tabs are listed when there are two or more, or one and it is asked
//! for (`ui.single_tab`, drawn without a ×: the last tab stays): in the
//! strip over the panes, as they are what a tab changes, or, with
//! `ui.tabs_at` set so, as the sidebar's first group, back in the strip
//! while the sidebar is not drawn (`Shell::strip_shown`). Without the strip
//! a window has no row above its panes' own: New tab is then More's,
//! Ctrl+T's and the middle button's, and a second tab brings the strip,
//! which moves the panes down (`STRIP_HEIGHT`).
//!
//! In the strip a tab is a pill, the tab shown a card in the panes' ground.
//! A tab is named like the place it shows; split, like both its panes',
//! in the order they are laid out, the one without the keys subdued
//! (`title`). It is a drop target like a sidebar row, is dragged to
//! reorder, and closes with its × (on the tab shown and the one under the
//! pointer), a middle click or Ctrl+W.

use crate::sides::Sides;
use crate::sizes::TextSizes;
use crate::sizes::sized;
use std::collections::HashMap;

use gpui::{
    AnyElement, Context, IntoElement, MouseButton, SharedString, Window, div, prelude::*, px,
};
use skwir_core::Location;
use skwir_core::command::Invocation;
use skwir_core::words;
use skwir_core::words::Words;
use skwir_core::workspace::{PaneId, TabId};

use crate::shell::Shell;
use crate::theme::Theme;

/// How long the tab left stays drawn while the tab shown gets ready. Up to
/// 100 000 entries and a search of 10 000 results are ready within it
/// (ADR-018 addendum); past it the tab shown streams in as a navigation
/// does. The core's bound (`workspace::HOLD`), which the files of a
/// folder left are drawn for too.
pub const HOLD: std::time::Duration = skwir_core::workspace::HOLD;

/// A tab being dragged along the strip, to put it elsewhere.
#[derive(Clone, Copy, Debug)]
pub struct TabDrag {
    pub tab: TabId,
    pub index: usize,
}

/// What the strip draws for one tab, read when the tabs or what they show
/// change, not per frame.
#[derive(Clone, Debug)]
pub struct Label {
    pub tab: TabId,
    /// The place each of its panes shows, in the order they are laid out
    /// (left to right, top to bottom): one name, two when it is split.
    pub names: Vec<SharedString>,
    /// Each of `names` as words (`App::location_title`): what a sentence
    /// naming them is given.
    pub titles: Vec<Words>,
    /// Which of `names` is the pane with the keys.
    pub active: usize,
    /// Each pane's full location, a line each, for the tooltip.
    pub tip: SharedString,
    /// What the icon theme draws for it, as the sidebar and the views draw
    /// it: the place's icon where it shows one, else a folder's for a
    /// folder; `None` for what is no folder (a search, the shelf).
    pub themed: Option<Themed>,
    /// The bundled glyph: what is no folder's (`LocationProvider::icon`),
    /// and what stands in while the theme has no icon for it.
    pub glyph: &'static str,
    /// The folder a drop on the tab goes into: the active pane's.
    pub folder: Option<std::path::PathBuf>,
}

/// A tab's icon from the icon theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Themed {
    /// The place's (`user-home`, `folder-download`).
    Named(String),
    /// A folder's, as the views draw one (`IconCache::folder`).
    Folder,
}

/// What the theme draws for a tab showing a place whose icon is
/// `place_icon` (`None` when it shows no place, or one with no icon), of
/// a provider that names `not_folder`'s glyph for what is no folder: the
/// place's icon, else a folder's for a folder, whether or not the sidebar
/// names it.
fn themed(place_icon: Option<String>, not_folder: Option<&str>) -> Option<Themed> {
    place_icon
        .map(Themed::Named)
        .or_else(|| not_folder.is_none().then_some(Themed::Folder))
}

impl Label {
    /// Its panes' names said as one: what a screen reader hears and a drag
    /// of the tab shows.
    pub fn spoken(&self) -> String {
        spoken(&self.titles).say()
    }

    pub fn is_split(&self) -> bool {
        self.names.len() > 1
    }
}

/// A tab's places said as one, each given as its words.
fn spoken(titles: &[Words]) -> Words {
    match titles {
        [] => Words::default(),
        [one] => one.clone(),
        [first, second] => words!(
            tabs_split = "{ $first } and { $second }",
            first = first.clone(),
            second = second.clone(),
            note = "A split tab, as a screen reader hears it and a drag of it shows; first, second: the places its two panes show, as their tabs name them."
        ),
        // A tab splits once: should it split more, a list.
        titles => words!(
            tabs_split_many = "{ $places }",
            places = skwir_core::words::List::and(titles.iter().cloned()),
            note = "A tab split more than once, as a screen reader hears it: the places its panes show, as their tabs name them, joined (Docs, Maps and Field Guide)."
        ),
    }
}

/// What a tab's label is read from: its panes' locations, in the order
/// they are laid out, and which pane has the keys.
type Shows = Vec<(TabId, Vec<Option<Location>>, usize)>;

/// The strip's labels and what they were read from.
#[derive(Default)]
pub struct Labels {
    key: Option<(u64, u64, Shows)>,
    pub labels: Vec<Label>,
}

impl Shell {
    /// Follow the workspace's tabs: see the module comment. Cheap when
    /// nothing moved: one number compared.
    ///
    /// When another tab is shown, the one left stays drawn (`presented`)
    /// until the tab shown is ready or `HOLD` has passed (`present`): its
    /// panes list, get their selection back, scroll where they were and
    /// have the metadata of what they show first, out of sight, so the
    /// window goes from one finished frame to the next.
    pub(crate) fn sync_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (revision, shown, wanted, active, all) = {
            let ws = self.app.workspace.read();
            // Its window closed: the program takes this one down.
            let Some(mine) = ws.window(self.window_id) else {
                return;
            };
            if ws.revision() == self.tabs_revision {
                // Commands may still make another pane of this tab active.
                self.pane = mine.active_pane();
                return;
            }
            self.tab_count = mine.tabs().len();
            self.holds_tabs = mine.holds_tabs();
            let tab = mine.shown();
            (
                ws.revision(),
                tab.id,
                tab.panes.clone(),
                tab.active,
                // This window's panes: those of its other tabs wait in
                // `hidden`; those gone, or gone to another window, are let go.
                mine.tabs()
                    .iter()
                    .flat_map(|t| t.panes.iter().copied())
                    .collect::<std::collections::HashSet<_>>(),
            )
        };
        self.tabs_revision = revision;
        let current: Vec<PaneId> = self.panes.iter().map(|p| p.id).collect();
        // The tab shown was split or lost its split, by whatever route (F3,
        // a pane closed, a script): a new split starts even.
        if self.shown_tab == Some(shown) && current.len() != wanted.len() {
            self.split_share = crate::shell::SPLIT_SHARE;
        }
        // What is on screen: the tab left while it is held, else the panes.
        let on_screen: Vec<PaneId> = match &self.presented {
            Some(left) => left.iter().map(|p| p.id).collect(),
            None => current.clone(),
        };
        // A new pane opens in the view the active one shows, with its
        // Quick filters and its timeline shown or not.
        let (view, quick_filters, timeline) = if self.panes.is_empty() {
            (
                crate::view::FIRST,
                false,
                crate::timeline::TimelineState::default(),
            )
        } else {
            let ui = self.ui();
            (ui.own_view(), ui.quick_filters_on, ui.timeline.like())
        };
        let mut pool: HashMap<PaneId, crate::shell::PaneUi> = self
            .panes
            .drain(..)
            .chain(self.presented.take().into_iter().flatten())
            .chain(self.hidden.drain().map(|(_, ui)| ui))
            .map(|ui| (ui.id, ui))
            .collect();
        // A pane come from another window with its tab shows its files
        // as it did there (`give_away_moved`). Not taken in a shell being
        // built: its shape is laid down after this (`Shell::new`).
        let mut carried = if self.shown_tab.is_none() {
            std::collections::HashMap::new()
        } else {
            crate::finishing::take_carried(cx, &wanted)
        };
        let mut panes = Vec::with_capacity(wanted.len());
        for id in &wanted {
            let ui = pool.remove(id).unwrap_or_else(|| {
                let mut ui = self.make_pane_ui(*id, window, cx);
                ui.shows_as(match carried.remove(id) {
                    Some(carried) => carried,
                    None => crate::shell::Carried {
                        view_id: view,
                        quick_filters_on: quick_filters,
                        timeline: timeline.like(),
                    },
                });
                ui
            });
            panes.push(ui);
        }
        self.panes = panes;
        // Hold the tab left on screen when there is one to hold: it still
        // exists, and it is not the tab shown (shown again before it went).
        let hold = self.presented_tab.is_some()
            && self.presented_tab != Some(shown)
            && !on_screen.is_empty()
            && on_screen
                .iter()
                .all(|id| all.contains(id) && pool.contains_key(id));
        if hold {
            self.presented = Some(on_screen.iter().filter_map(|id| pool.remove(id)).collect());
            // In the window's hold, which ends by its deadline whatever
            // happens: the tab shown drawn with the rest of what changes
            // (`Shell::settle`, ADR-163).
            self.held_since = Some(std::time::Instant::now());
            self.hold_until(window, cx);
        }
        let dormant: std::collections::HashSet<PaneId> = {
            let ws = self.app.workspace.read();
            pool.keys()
                .copied()
                .filter(|id| {
                    ws.pane(*id)
                        .is_none_or(skwir_core::workspace::Pane::is_dormant)
                })
                .collect()
        };
        for (id, mut ui) in pool {
            if all.contains(&id) {
                if (current.contains(&id) || on_screen.contains(&id)) && dormant.contains(&id) {
                    ui.let_go();
                    self.release_usage(id);
                }
                self.hidden.insert(id, ui);
            } else {
                // Gone to another window with its tab, in a sync before the
                // program's (a click's own, `render`): what it shows its
                // files as goes with it all the same (`give_away_moved`).
                if self.app.workspace.read().window_of(id).is_some() {
                    crate::finishing::carry(cx, vec![(id, ui.carried())]);
                }
                // Closed: with the split, with its tab, or by a script.
                self.release_usage(id);
            }
        }
        self.pane = active;
        if self.shown_tab != Some(shown) {
            let first = self.shown_tab.is_none();
            self.shown_tab = Some(shown);
            // Whether the window is split is the shown tab's.
            if !first {
                self.remember_session();
            }
        }
        if !hold {
            self.present(true, window, cx);
        }
        {
            let ws = self.app.workspace.read();
            self.tab_splits.retain(|tab, _| ws.tab(*tab).is_some());
        }
    }

    /// Before any window follows the tabs (`finishing::woken`): what this
    /// window's panes now in another window (their tab moved there) show
    /// their files as, for that window to take (`sync_tabs`).
    pub(crate) fn give_away_moved(&self, cx: &mut Context<Self>) {
        let moved: Vec<(PaneId, crate::shell::Carried)> = {
            let ws = self.app.workspace.read();
            if ws.revision() == self.tabs_revision {
                return;
            }
            self.panes
                .iter()
                .chain(self.hidden.values())
                .chain(self.presented.iter().flatten())
                .filter(|ui| {
                    ws.window_of(ui.id)
                        .is_some_and(|window| window != self.window_id)
                })
                .map(|ui| (ui.id, ui.carried()))
                .collect()
        };
        crate::finishing::carry(cx, moved);
    }

    /// Draw the tab shown: the tab left, if it was still drawn, lets go of
    /// what it drew from and its panes are suspended; the tab's own split
    /// arrangement and the keyboard follow. `ready` says whether the tab
    /// got ready or the wait ended (deadline, or the user acting).
    pub(crate) fn present(&mut self, ready: bool, window: &mut Window, cx: &mut Context<Self>) {
        let left = self.presented.take();
        if let Some(since) = self.held_since.take() {
            tracing::debug!(
                ms = since.elapsed().as_secs_f64() * 1000.,
                ready,
                "tab drawn"
            );
        }
        let had_focus = left
            .iter()
            .flatten()
            .chain(self.panes.iter())
            .any(|p| p.focus.contains_focused(window, cx))
            || window.focused(cx).is_none();
        self.app.settle_window(self.window_id);
        if let Some(left) = left {
            let (all, dormant): (
                std::collections::HashSet<PaneId>,
                std::collections::HashSet<PaneId>,
            ) = {
                let ws = self.app.workspace.read();
                (
                    ws.panes().iter().map(|p| p.id).collect(),
                    ws.panes()
                        .iter()
                        .filter(|p| p.is_dormant())
                        .map(|p| p.id)
                        .collect(),
                )
            };
            for mut ui in left {
                if !all.contains(&ui.id) || dormant.contains(&ui.id) {
                    ui.let_go();
                    self.release_usage(ui.id);
                }
                if all.contains(&ui.id) {
                    self.hidden.insert(ui.id, ui);
                }
            }
        }
        if self.presented_tab != self.shown_tab {
            // A split's own arrangement and share belong to its tab.
            if let Some(left) = self.presented_tab {
                let split = crate::layout::TabSplit {
                    panes: self.layout.split.take(),
                    share: std::mem::replace(&mut self.split_share, crate::shell::SPLIT_SHARE),
                };
                if split == crate::layout::TabSplit::default() {
                    self.tab_splits.remove(&left);
                } else {
                    self.tab_splits.insert(left, split);
                }
            }
            if let Some(shown) = self.shown_tab {
                let split = self.tab_splits.remove(&shown).unwrap_or_default();
                self.layout.split = split.panes;
                self.split_share = split.share;
            }
            self.presented_tab = self.shown_tab;
            // The window's shape is now the tab shown's, split included.
            self.remember_session();
            if had_focus {
                window.focus(&self.ui().focus, cx);
            }
        }
        cx.notify();
    }

    /// The focus of the pane drawn as active: the one element sure to be
    /// in the window, whatever tab is held.
    pub(crate) fn drawn_focus(&self) -> Option<gpui::FocusHandle> {
        let id = self.drawn_pane();
        self.presented
            .iter()
            .flatten()
            .chain(&self.panes)
            .find(|p| p.id == id)
            .map(|p| p.focus.clone())
    }

    /// The pane drawn as active: the tab left's while it is held.
    pub(crate) fn drawn_pane(&self) -> PaneId {
        match &self.presented {
            Some(left) => self.drawn_active(left),
            None => self.pane,
        }
    }

    /// The active pane of `left`, the tab left, as it was.
    pub(crate) fn drawn_active(&self, left: &[crate::shell::PaneUi]) -> PaneId {
        let active = self
            .presented_tab
            .and_then(|tab| self.app.workspace.read().tab(tab).map(|t| t.active));
        active
            .filter(|id| left.iter().any(|p| p.id == *id))
            .or_else(|| left.first().map(|p| p.id))
            .unwrap_or(self.pane)
    }

    /// Put the pane `self.pane` where it was once its listing is complete
    /// and its selection is back (the first entry it showed at the top, or
    /// its cursor in view), and ask for the metadata of what it will show
    /// first. True once that has arrived: the pane can be drawn finished.
    pub(crate) fn place_pane(&mut self) -> bool {
        let app = std::sync::Arc::clone(&self.app);
        let settled = {
            let ws = app.workspace.read();
            let Some(p) = ws.pane(self.pane) else {
                return true;
            };
            // A pane that opened nothing has nothing to wait for.
            p.open.is_none()
                || ((p.listing.is_complete() || p.listing.error().is_some()) && !p.restoring())
        };
        if !settled {
            return false;
        }
        if std::mem::replace(&mut self.ui_mut().returning, false) {
            let ui = self.ui();
            // The entry that was at the top, where it is now; if it went,
            // the place it had.
            let len = ui.list.sorted.len();
            let anchor = ui.anchor.filter(|_| len > 0).map(|left| match left {
                // Its very top, headings and all: what arrived above shown.
                crate::shell::LeftAt::Top => crate::view::VERY_TOP,
                crate::shell::LeftAt::Entry(id, ix, within) => match ui.list.index_of(id) {
                    Some(now) => (now, within),
                    None => (ix.min(len - 1), 0.),
                },
            });
            let items = ui.list.visible_items.max(ui.list.visible_rows).max(1);
            let (lo, hi) = match (anchor, self.cursor_index()) {
                (Some((ix, within)), _) => {
                    self.with_view(|view, _| view.restore_anchor((ix, within)));
                    (ix, ix + items)
                }
                (None, Some(ix)) => {
                    self.with_view(|view, _| view.scroll_to(ix));
                    (ix.saturating_sub(items), ix + items)
                }
                (None, None) => (0, items),
            };
            let sorted = std::sync::Arc::clone(&self.ui().list.sorted);
            let first = &sorted[lo.min(sorted.len())..hi.min(sorted.len())];
            let warm: Vec<skwir_core::EntryId> = {
                let ws = app.workspace.read();
                ws.pane(self.pane).map_or_else(Vec::new, |p| {
                    first
                        .iter()
                        .copied()
                        .filter(|id| p.listing.get(*id).is_some_and(|e| !e.metadata.is_filled()))
                        .collect()
                })
            };
            self.request_hydrate(warm.iter().copied());
            self.ui_mut().warm = warm;
        }
        if self.ui().warm.is_empty() {
            return true;
        }
        let ws = app.workspace.read();
        let Some(p) = ws.pane(self.pane) else {
            return true;
        };
        let listing = &p.listing;
        self.ui_mut()
            .warm
            .retain(|id| listing.get(*id).is_some_and(|e| !e.metadata.is_filled()));
        self.ui().warm.is_empty()
    }

    /// The tab under the pointer, which shows its × (`closes`): one at a
    /// time, wherever the tabs are listed.
    fn hover_tab(&mut self, tab: TabId, hovered: bool, cx: &mut Context<Self>) {
        let now = if hovered {
            Some(tab)
        } else if self.tab_hovered == Some(tab) {
            None
        } else {
            return;
        };
        if self.tab_hovered != now {
            self.tab_hovered = now;
            cx.notify();
        }
    }

    /// Whether tab `tab`'s panes are one above the other: by its own
    /// arrangement, which the layout holds for the tab drawn (`present`).
    fn tab_stacked(&self, tab: TabId) -> bool {
        let split = if self.presented_tab == Some(tab) {
            self.layout.split
        } else {
            self.tab_splits.get(&tab).and_then(|split| split.panes)
        };
        self.layout.stacked_as(split)
    }

    fn release_usage(&self, pane: PaneId) {
        let _ = self.app.dispatch(&Invocation::with_args(
            "usage.release",
            &serde_json::json!({ "pane": pane }),
        ));
    }

    /// The tabs' labels, read again when the tabs, what their panes show,
    /// which pane has the keys, or the sidebar's places moved.
    pub(crate) fn sync_tab_labels(&mut self) {
        let shows: Shows = {
            let ws = self.app.workspace.read();
            ws.window(self.window_id)
                .map(skwir_core::workspace::WindowTabs::tabs)
                .unwrap_or_default()
                .iter()
                .map(|t| {
                    (
                        t.id,
                        t.panes
                            .iter()
                            .map(|id| ws.pane(*id).and_then(|p| p.shown()).cloned())
                            .collect(),
                        t.panes.iter().position(|id| *id == t.active).unwrap_or(0),
                    )
                })
                .collect()
        };
        self.sync_roots();
        let key = (
            self.app.registry.places.revision(),
            self.roots.generation,
            shows,
        );
        if self.tab_labels.key.as_ref() == Some(&key) {
            return;
        }
        let places = self.app.registry.places.all();
        let labels = key
            .2
            .iter()
            .map(|(tab, shows, active)| {
                let location = shows.get(*active).and_then(Option::as_ref);
                let place = location.and_then(|l| {
                    places
                        .iter()
                        .find(|p| p.is_its_location() && p.location.same_place(l))
                });
                let not_folder = location.and_then(|l| self.app.location_icon(l));
                let themed = themed(place.and_then(|p| p.icon.clone()), not_folder);
                let glyph = not_folder.unwrap_or("folder");
                let titles: Vec<Words> = shows
                    .iter()
                    .map(|l| {
                        l.as_ref()
                            .map(|l| self.app.location_title(l))
                            .unwrap_or_default()
                    })
                    .collect();
                Label {
                    tab: *tab,
                    // Said as the window says it: the key moves with what
                    // words say (`Roots::generation`).
                    names: titles.iter().map(|title| title.say().into()).collect(),
                    titles,
                    active: *active,
                    tip: shows
                        .iter()
                        .flatten()
                        .map(|l| match l.path() {
                            Some(path) => path.display().to_string(),
                            None => l.to_string(),
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                        .into(),
                    themed,
                    glyph,
                    folder: location.and_then(Location::path),
                }
            })
            .collect();
        self.tab_labels = Labels {
            key: Some(key),
            labels,
        };
    }
}

/// The strip's height, above the panes when it shows: a row's, so its
/// edge meets the sidebar header's; the tabs float in it.
pub const STRIP_HEIGHT: f32 = crate::address::PANE_ROW_HEIGHT;

/// The widest a tab grows.
const TAB_MAX: f32 = 220.;

/// The tab strip, when it shows (see the module comment), and the button
/// that opens another tab.
pub fn render(shell: &mut Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    shell.sync_tab_labels();
    let shown = shell.shown_tab;
    let labels = shell.tab_labels.labels.clone();
    if !shell.strip_shown() {
        return None;
    }
    // Split, Properties and Preview say their names only while every tab can be as
    // wide as a tab gets: the labeled row holds its tabs at `TAB_MAX`
    // (`AdaptiveRow` measures it so), so the labels never take a tab's room.
    if shell.toggles_at() != crate::shell::TogglesAt::Strip {
        return Some(row(shell, &labels, shown, None, cx));
    }
    let variants = [true, false]
        .into_iter()
        .map(|labeled| row(shell, &labels, shown, Some(labeled), cx))
        .collect();
    let theme = cx.global::<Theme>().clone();
    Some(grounded(
        shell,
        &theme,
        div()
            .flex_none()
            .h(sized(STRIP_HEIGHT))
            .w_full()
            .when(theme.lines(), |d| d.border_b_1().border_color(theme.border))
            .child(crate::elements::adaptive::AdaptiveRow {
                variants,
                height: STRIP_HEIGHT - theme.line_width(),
                chosen: None,
            }),
    ))
}

/// The tabs and the button that opens another, after the sidebar toggle
/// and More when the strip holds them (`Shell::corner_at`), then Split and
/// Preview when it holds them (`toggles`: whether they have their labels,
/// its tabs then held at their widest). Alone, the row draws its own border;
/// under `AdaptiveRow`, its parent's.
fn row(
    shell: &mut Shell,
    labels: &[Label],
    shown: Option<TabId>,
    toggles: Option<bool>,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let theme = cx.global::<Theme>().clone();
    let mut strip = div()
        .id("tab-strip")
        .role(gpui::Role::TabList)
        .aria_label(
            words!(
                tabs_strip = "Tabs",
                note = "What a screen reader calls the strip of the window's tabs."
            )
            .say(),
        )
        .when(shell.a11y, |d| d.aria_size_of_set(labels.len()))
        // Beside the tabs, the window moves while its buttons are in the
        // top row; a double click there opens a tab, as it does without.
        .relative()
        .children(crate::title_bar::top_row_drag(shell, false))
        .flex_1()
        .h_full()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .items_center()
        .gap(sized(4.))
        .px(sized(6.))
        // A double click beside the tabs opens one, as in a browser.
        .on_click(cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
            if event.click_count() == 2 {
                this.run("tab.new", serde_json::json!({}), window, cx);
            }
        }))
        // The wheel over the tabs goes through them, a notch a tab, as in
        // KDE and GTK's notebooks.
        .on_scroll(cx.listener(|this, event: &gpui::ScrollEvent, window, cx| {
            // A sideways swipe counts as much as a turn of the wheel.
            let along = crate::reader_scroll::Wheeled::along(event);
            match this.tab_wheel.turn(along, false) {
                0 => {}
                // Down (or right) is the next tab.
                turn => this.run(
                    "tab.select",
                    serde_json::json!({ "delta": turn }),
                    window,
                    cx,
                ),
            }
            cx.stop_propagation();
        }));
    let count = labels.len();
    for (index, label) in labels.iter().enumerate() {
        strip = strip.child(tab(
            shell,
            label,
            index,
            count,
            shown == Some(label.tab),
            toggles == Some(true),
            cx,
        ));
    }
    let new = crate::toolbar::Button::new("tab-strip-new", "plus", new_tab(), "tab.new")
        .render(shell, cx);
    strip = strip.child(div().flex_none().h_full().flex().items_center().child(new));
    // Split, Properties and Preview end the strip while the panel is not
    // open at the right (`Shell::toggles_at`): beside the tabs, not in them, so a
    // double click on one opens no tab.
    let toggles = toggles.map(|labeled| {
        let [split, properties, preview] = crate::address::panel_toggles(shell, labeled, cx);
        let buttons = crate::title_bar::top_row_buttons(shell, crate::title_bar::End::End, cx);
        div()
            .flex_none()
            .h_full()
            .flex()
            .items_center()
            .gap(sized(2.))
            .px(sized(6.))
            .child(split)
            .child(properties)
            .child(preview)
            .children(buttons)
    });
    // The sidebar's toggle and More start the strip while the sidebar is
    // not drawn, on the row its header would share; beside the tabs too.
    let corner = (shell.corner_at() == crate::shell::CornerAt::Strip).then(|| {
        let [toggle, more] = crate::address::corner(shell, cx);
        let buttons = crate::title_bar::top_row_buttons(shell, crate::title_bar::End::Start, cx);
        div()
            .flex_none()
            .h_full()
            .flex()
            .items_center()
            .gap(sized(2.))
            .px(sized(6.))
            .children(buttons)
            .child(toggle)
            .child(more)
    });
    // Around the window's tools there, the window moves too.
    let line = div()
        .relative()
        .flex()
        .children(crate::title_bar::top_row_drag(shell, true))
        .children(corner)
        .child(strip);
    match toggles {
        Some(toggles) => line.size_full().child(toggles).into_any_element(),
        None => grounded(
            shell,
            &theme,
            line.flex_none()
                .h(sized(STRIP_HEIGHT))
                .w_full()
                .when(theme.lines(), |d| d.border_b_1().border_color(theme.border)),
        ),
    }
}

/// The strip's ground, once, around the tab shown (`elements::ground`):
/// none on the frame as cards (`Theme::cards`), which paints it.
fn grounded(shell: &Shell, theme: &Theme, strip: gpui::Div) -> AnyElement {
    match theme.chrome_ground() {
        Some(color) => {
            crate::elements::ground::ground(&shell.strip_holes, color, strip).into_any_element()
        }
        None => strip.into_any_element(),
    }
}

/// A tab in the strip: a pill floating in it, the tab shown a card in the
/// panes' ground and the others their names alone until pointed at. Its ×
/// is on the tab shown and the one under the pointer, so a crowded strip
/// keeps its names.
fn tab(
    shell: &mut Shell,
    label: &Label,
    index: usize,
    count: usize,
    shown: bool,
    widest: bool,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let theme = cx.global::<Theme>().clone();
    let id = label.tab;
    let color = if shown { theme.text } else { theme.text_muted };
    let tip = label.tip.clone();
    let hover = theme.hover;
    let a11y = shell.a11y;
    let drag = TabDrag { tab: id, index };
    let spoken = label.spoken();
    let dragged = spoken.clone();
    // The tab shown is the selected one; its full location describes it.
    let mut el = div()
        .id(("tab", id.0 as usize))
        .role(gpui::Role::Tab)
        .when(a11y, |d| {
            d.aria_label(spoken)
                .aria_description(label.tip.clone())
                .aria_selected(shown)
                .aria_position_in_set(index)
        })
        .relative()
        .flex_1()
        .min_w(sized(if widest { TAB_MAX } else { 56. }))
        .max_w(sized(TAB_MAX))
        .h(sized(30.))
        .flex()
        .items_center()
        .gap(sized(6.))
        .pad_start(sized(10.))
        .pad_end(sized(4.))
        .rounded_md()
        .border_1()
        // A tab names a folder, as a place in the sidebar does (ADR-117).
        .text_body()
        .text_color(color)
        .cursor_pointer()
        // A part of the strip: its own ground at the strip's opacity, a
        // hole in the strip's (`elements::ground`).
        .when(shown, |d| {
            d.bg(theme.bg.opacity(theme.opacity.interface))
                .border_color(theme.border)
        })
        .when(!shown, |d| {
            d.border_color(gpui::transparent_black())
                .hover(move |s| s.bg(hover))
        })
        .tooltip(move |_, cx| crate::toolbar::tooltip(tip.clone(), cx))
        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            this.hover_tab(id, *hovered, cx);
        }))
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.run("tab.select", serde_json::json!({ "tab": id }), window, cx);
        }))
        .on_mouse_down(
            MouseButton::Middle,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.run("tab.close", serde_json::json!({ "tab": id }), window, cx);
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.open_tab_menu(id, event.position, window, cx);
            }),
        )
        .on_drag(drag, move |_, position, _, cx| {
            cx.new(|_| crate::dnd::DragPreview::named(dragged.clone(), position))
        })
        .child(icon(shell, label, 14., color, &theme))
        .child(title(label, (color, theme.text_muted), &theme))
        .when(closes(shell, id, shown, count), |d| {
            d.child(close(id, 18., cx))
        })
        .child(gap(index, count, true, gpui::Axis::Horizontal, cx))
        .child(gap(index + 1, count, false, gpui::Axis::Horizontal, cx));
    if let Some(folder) = label.folder.clone() {
        el = crate::dnd::droppable_dir(el, folder, cx);
    }
    if !shown {
        return el.into_any_element();
    }
    let holes = shell.chrome_holes(&theme, &shell.strip_holes);
    crate::elements::ground::hole(&holes, gpui::rems(0.375), theme.opacity.interface, el)
        .into_any_element()
}

/// Whether tab `id` shows its ×: the tab shown and the one under the
/// pointer, while there is another tab to show.
fn closes(shell: &Shell, id: TabId, shown: bool, count: usize) -> bool {
    count > 1 && (shown || shell.tab_hovered == Some(id))
}

/// A tab's ×. It goes with what it closes: no focus of its own, the keys
/// have Ctrl+W.
fn close(id: TabId, size: f32, cx: &mut Context<Shell>) -> gpui::Stateful<gpui::Div> {
    let theme = cx.global::<Theme>().clone();
    let hover = theme.hover;
    div()
        .id(("tab-close", id.0 as usize))
        .role(gpui::Role::Button)
        .aria_label(
            words!(
                tabs_close = "Close tab",
                note = "What a screen reader calls a tab's close button."
            )
            .say(),
        )
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .hover(move |s| s.bg(hover))
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.run("tab.close", serde_json::json!({ "tab": id }), window, cx);
        }))
        .child(crate::controls::glyph("close", theme.text_muted, 12.))
}

/// A tab's icon: split, the two panes as the Split button draws them; else
/// what it shows, the theme's icon (`Label::themed`) or the bundled one.
fn icon(
    shell: &mut Shell,
    label: &Label,
    size: f32,
    color: gpui::Hsla,
    theme: &Theme,
) -> AnyElement {
    let glyph = if !label.is_split() {
        label.glyph
    } else if shell.tab_stacked(label.tab) {
        "split-rows"
    } else {
        "split"
    };
    let themed = match &label.themed {
        _ if label.is_split() => None,
        Some(Themed::Named(name)) => shell.icons.named(name, 16),
        Some(Themed::Folder) => shell.icons.folder(16),
        None => None,
    };
    match themed {
        Some(path) => crate::icons::themed(&path, size, crate::icons::Ink::of(theme, color)),
        None => crate::sides::symbol(glyph)
            .size(px(size))
            .flex_none()
            .text_color(color)
            .into_any_element(),
    }
}

/// A tab's name: the place it shows, in `ink`. Split, each pane's, in the
/// order they are laid out, the pane with the keys in `ink` and the other
/// in `other`, a line between them: the names stay where their panes are
/// when the keys move from one to the other.
///
/// Short of room, the name with more letters gives way, the other keeping
/// its width up to half the room: shrunk together, a short name would be
/// cut to its first letter before a long one lost its end.
fn title(label: &Label, (ink, other): (gpui::Hsla, gpui::Hsla), theme: &Theme) -> AnyElement {
    let name = |name: &SharedString| {
        div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis_middle()
            .child(name.clone())
    };
    if let [one] = label.names.as_slice() {
        return name(one).flex_1().text_color(ink).into_any_element();
    }
    let gives = gives_way(&label.names);
    let mut row = div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .items_center()
        .gap(sized(6.));
    for (index, each) in label.names.iter().enumerate() {
        if index > 0 {
            row = row.child(div().flex_none().w(px(1.)).h(sized(12.)).bg(theme.border));
        }
        let each = name(each).text_color(if index == label.active { ink } else { other });
        row = row.child(if index == gives {
            each.flex_initial()
        } else {
            each.flex_none().max_w(gpui::relative(0.5))
        });
    }
    row.into_any_element()
}

/// Which of a split tab's names gives way when they share too little room:
/// the one with more letters, the later one of two as long.
fn gives_way(names: &[SharedString]) -> usize {
    names
        .iter()
        .enumerate()
        .max_by_key(|(_, name)| name.chars().count())
        .map_or(0, |(index, _)| index)
}

/// The tabs as the sidebar lists them (`ui.tabs_at`), first among its
/// groups: a row each, as a place's, `cursor` on the one the sidebar's keys
/// are on and `marked` on the one whose menu they opened. The tab shown is
/// a card in the panes' ground, as in the strip, never the selection's
/// color: that says which place the pane shows.
pub fn sidebar_rows(
    shell: &mut Shell,
    cursor: Option<TabId>,
    marked: Option<TabId>,
    cx: &mut Context<Shell>,
) -> Vec<(TabId, AnyElement)> {
    shell.sync_tab_labels();
    let labels = shell.tab_labels.labels.clone();
    let count = labels.len();
    labels
        .iter()
        .enumerate()
        .map(|(index, label)| {
            let row = sidebar_row(
                shell,
                label,
                index,
                count,
                (cursor == Some(label.tab), marked == Some(label.tab)),
                cx,
            );
            (label.tab, row)
        })
        .collect()
}

/// One tab's row in the sidebar; `(at_cursor, marked)` as in
/// `sidebar_rows`.
fn sidebar_row(
    shell: &mut Shell,
    label: &Label,
    index: usize,
    count: usize,
    (at_cursor, marked): (bool, bool),
    cx: &mut Context<Shell>,
) -> AnyElement {
    let theme = cx.global::<Theme>().clone();
    let id = label.tab;
    let shown = shell.shown_tab == Some(id);
    let tip = label.tip.clone();
    let hover = theme.hover;
    let a11y = shell.a11y;
    let spoken = label.spoken();
    let dragged = spoken.clone();
    let mut el = div()
        .id(("sidebar-tab", id.0 as usize))
        .role(gpui::Role::TreeItem)
        .when(a11y, |d| {
            d.aria_label(spoken)
                .aria_description(label.tip.clone())
                .aria_level(2)
                .aria_selected(shown)
        })
        .when(
            at_cursor,
            StatefulInteractiveElement::aria_active_descendant,
        )
        .relative()
        .flex_none()
        .min_h(sized(26.))
        .py(sized(3.))
        .mx_1()
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .rounded_md()
        .border_1()
        .border_color(if at_cursor {
            theme.accent
        } else if shown {
            theme.border
        } else {
            gpui::transparent_black()
        })
        .cursor_pointer()
        .when(shown, |d| d.bg(theme.bg.opacity(theme.opacity.interface)))
        .when(!shown, |d| d.hover(move |s| s.bg(hover)))
        .tooltip(move |_, cx| crate::toolbar::tooltip(tip.clone(), cx))
        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            this.hover_tab(id, *hovered, cx);
        }))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.sidebar_keys.cursor = Some(crate::sidebar::Item::Tab(id));
            this.run("tab.select", serde_json::json!({ "tab": id }), window, cx);
        }))
        .on_mouse_down(
            MouseButton::Middle,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.run("tab.close", serde_json::json!({ "tab": id }), window, cx);
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.open_tab_menu(id, event.position, window, cx);
            }),
        )
        .on_drag(TabDrag { tab: id, index }, move |_, position, _, cx| {
            cx.new(|_| crate::dnd::DragPreview::named(dragged.clone(), position))
        })
        .children(shell.host_marker(crate::menu::MenuHost::Sidebar, marked))
        .child(icon(shell, label, 16., theme.text_muted, &theme))
        .child(title(label, (theme.text, theme.text_muted), &theme))
        .when(closes(shell, id, shown, count), |d| {
            d.child(close(id, 20., cx))
        })
        .child(gap(index, count, true, gpui::Axis::Vertical, cx))
        .child(gap(index + 1, count, false, gpui::Axis::Vertical, cx));
    if let Some(folder) = label.folder.clone() {
        el = crate::dnd::droppable_dir(el, folder, cx);
    }
    if !shown {
        return el.into_any_element();
    }
    let holes = shell.chrome_holes(&theme, &shell.sidebar_holes);
    crate::elements::ground::hole(&holes, gpui::rems(0.375), theme.opacity.interface, el)
        .into_any_element()
}

/// The row after the sidebar's tabs that opens another, as the strip's +.
pub fn sidebar_new_tab(shell: &Shell, at_cursor: bool, cx: &mut Context<Shell>) -> AnyElement {
    let theme = cx.global::<Theme>().clone();
    let hover = theme.hover;
    div()
        .id("sidebar-new-tab")
        .role(gpui::Role::TreeItem)
        .when(shell.a11y, |d| d.aria_label(new_tab().say()).aria_level(2))
        .when(
            at_cursor,
            StatefulInteractiveElement::aria_active_descendant,
        )
        .flex_none()
        .min_h(sized(26.))
        .py(sized(3.))
        .mx_1()
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .rounded_md()
        .border_1()
        .border_color(if at_cursor {
            theme.accent
        } else {
            gpui::transparent_black()
        })
        .text_color(theme.text_muted)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(cx.listener(|this, _, window, cx| {
            this.sidebar_keys.cursor = Some(crate::sidebar::Item::NewTab);
            this.run("tab.new", serde_json::json!({}), window, cx);
        }))
        .child(crate::controls::glyph("plus", theme.text_muted, 16.))
        .child(new_tab().say())
        .into_any_element()
}

/// Half of a tab, over it: where a tab dragged along the tabs goes, before
/// the tab at `before`, drawn as a line on that edge: the tab's half at
/// the strip's start or end (`Axis::Horizontal`: its left or right, its
/// right or left mirrored), its upper or lower half in the sidebar.
fn gap(
    before: usize,
    count: usize,
    first: bool,
    axis: gpui::Axis,
    cx: &mut Context<Shell>,
) -> gpui::Div {
    let edge = cx.global::<Theme>().accent;
    let zone = div().absolute();
    let zone = match (axis, first) {
        (gpui::Axis::Horizontal, true) => zone
            .top_0()
            .bottom_0()
            .w(gpui::relative(0.5))
            .inset_start(px(0.)),
        (gpui::Axis::Horizontal, false) => zone
            .top_0()
            .bottom_0()
            .w(gpui::relative(0.5))
            .inset_end(px(0.)),
        (gpui::Axis::Vertical, true) => zone.left_0().right_0().h(gpui::relative(0.5)).top_0(),
        (gpui::Axis::Vertical, false) => zone.left_0().right_0().h(gpui::relative(0.5)).bottom_0(),
    };
    zone.drag_over::<TabDrag>(move |s, drag, _, _| {
        if drag.index == before || drag.index + 1 == before {
            return s;
        }
        match (axis, first) {
            (gpui::Axis::Horizontal, true) => s.border_start(px(2.)),
            (gpui::Axis::Horizontal, false) => s.border_end(px(2.)),
            (gpui::Axis::Vertical, true) => s.border_t_2(),
            (gpui::Axis::Vertical, false) => s.border_b_2(),
        }
        .border_color(edge)
    })
    .on_drop(cx.listener(move |this, drag: &TabDrag, window, cx| {
        cx.stop_propagation();
        if let Some(to) = move_target(drag.index, before, count) {
            this.run(
                "tab.move",
                serde_json::json!({ "tab": drag.tab, "to": to }),
                window,
                cx,
            );
        }
    }))
}

/// Where a tab at `from` goes when dropped in the gap before `before`
/// (`count` meaning after the last): its new index, or `None` when that
/// is where it is.
fn move_target(from: usize, before: usize, count: usize) -> Option<usize> {
    let before = before.min(count);
    if before == from || before == from + 1 {
        return None;
    }
    Some(if before > from { before - 1 } else { before })
}

/// The button that opens a tab, as it is called.
fn new_tab() -> Words {
    words!(tabs_new = "New tab")
}

#[cfg(test)]
mod tests {
    use super::{Themed, gives_way, move_target, spoken, themed};

    #[test]
    fn a_folder_tab_is_drawn_by_the_theme_whether_or_not_it_is_a_place() {
        // A folder no place names: the theme's folder, as the views draw it.
        assert_eq!(themed(None, None), Some(Themed::Folder));
        // A place: its own icon.
        assert_eq!(
            themed(Some("folder-download".into()), None),
            Some(Themed::Named("folder-download".into()))
        );
        // A place that is no folder (the trash): its icon still.
        assert_eq!(
            themed(Some("user-trash".into()), Some("trash")),
            Some(Themed::Named("user-trash".into()))
        );
        // What is no folder and no place (a search): the bundled glyph.
        assert_eq!(themed(None, Some("search")), None);
    }

    #[test]
    fn a_split_tab_is_said_by_both_its_panes_names() {
        let title = |name: &'static str| skwir_core::words::Words::as_written(name);
        assert_eq!(spoken(&[title("Field Guide")]).english(), "Field Guide");
        assert_eq!(
            spoken(&[title("Field Guide"), title("Maps")]).english(),
            "Field Guide and Maps"
        );
        assert_eq!(
            spoken(&[title("Docs"), title("Maps"), title("Field Guide")]).english(),
            "Docs, Maps, and Field Guide"
        );
    }

    #[test]
    fn the_longer_name_of_a_split_tab_gives_way() {
        assert_eq!(gives_way(&["Maps".into(), "Field Guide".into()]), 1);
        assert_eq!(gives_way(&["Field Guide".into(), "Maps".into()]), 0);
        assert_eq!(gives_way(&["Documents".into(), "Downloads".into()]), 1);
    }

    #[test]
    fn a_tab_dropped_in_a_gap_takes_that_place() {
        // Tabs a b c d; a dropped before d goes between c and d.
        assert_eq!(move_target(0, 3, 4), Some(2));
        // d dropped before a goes first.
        assert_eq!(move_target(3, 0, 4), Some(0));
        // After the last.
        assert_eq!(move_target(0, 4, 4), Some(3));
        // On either side of itself: nowhere.
        assert_eq!(move_target(1, 1, 4), None);
        assert_eq!(move_target(1, 2, 4), None);
    }
}
