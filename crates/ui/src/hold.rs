//! One hold for the window (ADR-163): what one action changes in a window
//! (the tab shown, a pane's files, the preview) changes in one frame, never
//! through a state between two. Each part keeps what it draws apart from
//! what it is getting ready to draw: the tab left (`Shell::presented`), the
//! files of the folder left (`ListState::holding`), the file left
//! (`preview::Showing`), or what is drawn while the pane moves and what it
//! will show is not known yet (`preview::Target::NotYet`). None of them
//! changes what it draws on its own: `settle`, once a sync has taken in
//! everything, changes them all together once each is ready, or once the
//! hold's time is up (`tabs::HOLD`, from the action that began it; actions
//! quicker than it keep it counting), whichever comes first. Past it, each
//! shows what it has, its wait said at once.

use std::time::Instant;

use gpui::{Context, Window, prelude::*};
use skwir_core::workspace::PaneId;

use crate::shell::{PaneUi, Shell};

/// How many of the first rows of a folder gone to must have their icons
/// drawn before it is (`Shell::next_icons_ready`), and what streams must
/// show before it is drawn, unless it ended (`list::filled_for_the_hold`):
/// more than a window shows of a list or a grid at the sizes it opens
/// with.
pub(crate) const FIRST_ROWS: usize = 96;

/// The hold the window is in: until when what it drew stays, and the wake
/// that settles it then, drawn or not (a window not shown never draws).
pub(crate) struct WindowHold {
    until: Instant,
    _wake: gpui::Task<()>,
}

impl Shell {
    /// The panes whose files the window draws, each of which may hold the
    /// files of a folder left: the tab's and the Folders pane (ADR-154).
    /// One set for all that waits on a hold, settles it or ends it.
    pub(crate) fn holders(&self) -> impl Iterator<Item = &PaneUi> {
        self.panes.iter().chain(self.folders.iter())
    }

    /// Each of `holders`, to end its hold.
    pub(crate) fn holders_mut(&mut self) -> impl Iterator<Item = &mut PaneUi> {
        self.panes.iter_mut().chain(self.folders.iter_mut())
    }

    /// Until when what the window drew stays: the hold it is in, begun now
    /// when none is.
    pub(crate) fn hold_until(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Instant {
        if let Some(hold) = &self.hold {
            return hold.until;
        }
        self.settled_due = false;
        self.holds += 1;
        let until = Instant::now() + crate::tabs::HOLD;
        let wake = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(crate::tabs::HOLD).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.sync(window, cx);
                cx.notify();
            });
        });
        self.hold = Some(WindowHold { until, _wake: wake });
        until
    }

    /// Whether the hold's time is up: what waits is shown as it stands.
    pub(crate) fn hold_due(&self) -> bool {
        self.hold
            .as_ref()
            .is_some_and(|hold| Instant::now() >= hold.until)
    }

    /// After a sync took everything in: the parts that wait change together
    /// once each is ready (the tab shown placed, each folder gone to
    /// filled, the next file's preview whole), or once the hold is due;
    /// with none waiting, the hold is over.
    pub(crate) fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.presented.is_some();
        let lists: Vec<_> = self
            .holders()
            .filter(|ui| ui.list.holding())
            .map(|ui| (ui.id, ui.list.next_filled()))
            .collect();
        let preview = self.preview.waits();
        if !tab && lists.is_empty() && !preview {
            // Each part let go by its own time (the files of the folder
            // left no longer drawable, the preview's file not known past
            // the hold, its wait said): past it, what they drew is so too.
            if self
                .hold
                .take()
                .is_some_and(|hold| Instant::now() >= hold.until)
            {
                self.settled_due = true;
            }
            return;
        }
        let mut ready = (!tab || self.tab_ready)
            && lists.iter().all(|(_, filled)| *filled)
            && self.preview.ready();
        // Its rows with their icons, not their stand-ins nor nothing.
        for (id, _) in &lists {
            ready &= self.next_icons_ready(*id, window, cx);
        }
        let due = self.hold_due();
        if !ready && !due {
            return;
        }
        tracing::debug!(tab, lists = lists.len(), preview, due, "the window changes");
        // Past the hold: what each part has is drawn, its wait said
        // (`frames` says so, for the check to tell a wait from a flash).
        self.settled_due = due;
        if tab {
            self.present(self.tab_ready, window, cx);
        }
        for (id, _) in lists {
            self.with_pane(id, |this| {
                this.ui_mut().list.end_hold();
                this.sync_list(id, window, cx);
            });
        }
        if preview {
            let drawn = self.drawn_pane();
            self.with_pane(drawn, |this| this.settle_preview(due, window, cx));
        }
        self.hold = None;
        cx.notify();
    }

    /// The rows of pane `id` a command reads are those of the listing it
    /// shows (ADR-163: what a command acts on is the folder gone to): where
    /// the window still draws the files of the folder left, or let them go
    /// with no sync since, its list adopts the folder gone to now. A row
    /// picked by its place among them (a key's move, the track the player
    /// follows) is then one of the folder gone to, never one of the folder
    /// left, which the pane no longer lists.
    pub(crate) fn rows_acted_on(
        &mut self,
        id: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app = std::sync::Arc::clone(&self.app);
        let adopt = {
            let ws = app.workspace.read();
            let Some(pane) = ws.pane(id) else {
                return;
            };
            self.holders_mut()
                .find(|ui| ui.id == id)
                .is_some_and(|ui| ui.list.adopt_next(pane))
        };
        if adopt {
            self.with_pane(id, |this| this.sync_list(id, window, cx));
        }
    }

    /// Whether the first rows of the folder pane `id` goes to can be drawn
    /// with their icons as its view draws them (`PaneView::icon_sizes`):
    /// each icon known (the theme read on a worker: one it has none for is
    /// known too, its stand-in drawn for good) and its pixels read, in
    /// the ink its row draws it in (a chosen row's, `Ink::beside`: an icon
    /// in KDE's color scheme, as Breeze's folders are, is read for each
    /// ink). Those not read yet are kept with the hold for the window to
    /// draw out of sight (`ListState::next_icons`), which reads them and
    /// wakes it.
    fn next_icons_ready(
        &mut self,
        id: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let sizes = self
            .with_pane(id, |this| {
                let ui = this.ui();
                let sizes = ui
                    .views
                    .get(ui.view_id)
                    .and_then(|view| view.icon_sizes(this));
                // Its rows chosen are drawn on the selection where the
                // files hold the keyboard (`Look::on_selection`).
                sizes.map(|sizes| (sizes, this.chosen_quietly(id)))
            })
            .flatten();
        let Some(((asked, drawn), quiet)) = sizes else {
            return true;
        };
        // What the first rows are, and whether each is chosen, read under
        // the lock, looked up after.
        let first: Vec<(skwir_core::Entry, Option<std::path::PathBuf>, bool)> = {
            let ws = self.app.workspace.read();
            let Some(pane) = ws.pane(id) else {
                return true;
            };
            pane.order()
                .iter()
                .take(FIRST_ROWS)
                .filter_map(|row| {
                    let chosen = !quiet && pane.selection.contains(*row);
                    Some((pane.entry(*row)?.clone(), pane.path_of(*row), chosen))
                })
                .collect()
        };
        let theme = cx.global::<crate::theme::Theme>();
        let inks = [false, true].map(|chosen| crate::icons::Ink::beside(theme, chosen));
        let mut known = true;
        let mut asked_for = std::collections::HashSet::new();
        let mut unread = Vec::new();
        for (entry, path, chosen) in first {
            match self.icons.entry_icon(&entry, || path, asked) {
                crate::icons::Found::NotYet => known = false,
                // None to come: its stand-in is what it is drawn as.
                crate::icons::Found::Lacks => {}
                // Each icon once in each ink, however many rows show it.
                crate::icons::Found::Pic(pic) => {
                    let ink = inks[usize::from(chosen)];
                    if asked_for.insert((pic.clone(), ink))
                        && !crate::icons::ready(&pic, drawn, ink, window, cx)
                    {
                        unread.push((pic, drawn, ink));
                    }
                }
            }
        }
        let ready = known && unread.is_empty();
        self.with_pane(id, |this| this.ui_mut().list.set_next_icons(unread));
        ready
    }

    /// The icons of the folders the panes go to whose pixels are not read
    /// yet (`ListState::next_icons`), drawn where nothing shows them, each
    /// in the ink its row draws it in: read, they wake the window, which
    /// then draws the folder whole.
    pub(crate) fn next_icons_out_of_sight(&self) -> Option<gpui::Div> {
        let unread: Vec<_> = self
            .holders()
            .flat_map(|ui| ui.list.next_icons())
            .map(|(pic, side, ink)| crate::icons::element(pic, *side, *ink))
            .collect();
        (!unread.is_empty()).then(|| {
            gpui::div()
                .absolute()
                .size_0()
                .overflow_hidden()
                .children(unread)
        })
    }
}
