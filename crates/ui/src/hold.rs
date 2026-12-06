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

use gpui::{Context, Window};
use skwir_core::workspace::PaneId;

use crate::shell::Shell;

/// How many of the first rows of a folder gone to must have their icons
/// drawn before it is (`Shell::next_icons_ready`): more than a window
/// shows of a list or a grid at the sizes it opens with.
const FIRST_ROWS: usize = 96;

/// The hold the window is in: until when what it drew stays, and the wake
/// that settles it then, drawn or not (a window not shown never draws).
pub(crate) struct WindowHold {
    until: Instant,
    _wake: gpui::Task<()>,
}

impl Shell {
    /// Until when what the window drew stays: the hold it is in, begun now
    /// when none is.
    pub(crate) fn hold_until(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Instant {
        if let Some(hold) = &self.hold {
            return hold.until;
        }
        self.settled_due = false;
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
            .panes
            .iter()
            .chain(self.folders.iter())
            .filter(|ui| ui.list.holding())
            .map(|ui| (ui.id, ui.list.next_filled()))
            .collect();
        let preview = self.preview.waits();
        if !tab && lists.is_empty() && !preview {
            self.hold = None;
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
                this.ui_mut().next_icons.clear();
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

    /// Whether the first rows of the folder pane `id` goes to can be drawn
    /// with their icons as its view draws them (`PaneView::icon_sizes`):
    /// each icon known (the theme read on a worker) and its pixels read.
    /// Those not read yet are kept for the window to draw out of sight
    /// (`PaneUi::next_icons`), which reads them and wakes it.
    fn next_icons_ready(
        &mut self,
        id: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let sizes = self
            .with_pane(id, |this| {
                let ui = this.ui();
                ui.views
                    .get(ui.view_id)
                    .and_then(|view| view.icon_sizes(this))
            })
            .flatten();
        let Some((asked, drawn)) = sizes else {
            return true;
        };
        // What the first rows are, read under the lock, looked up after.
        let first: Vec<(skwir_core::Entry, Option<std::path::PathBuf>)> = {
            let ws = self.app.workspace.read();
            let Some(pane) = ws.pane(id) else {
                return true;
            };
            pane.order()
                .iter()
                .take(FIRST_ROWS)
                .filter_map(|row| Some((pane.entry(*row)?.clone(), pane.path_of(*row))))
                .collect()
        };
        let ink = crate::icons::Ink::beside(cx.global::<crate::theme::Theme>(), false);
        let mut known = true;
        let mut asked_for = std::collections::HashSet::new();
        let mut unread = Vec::new();
        for (entry, path) in first {
            match self.icons.for_entry(&entry, || path, asked) {
                None => known = false,
                // Each icon once, however many rows show it.
                Some(pic) if asked_for.insert(pic.clone()) => {
                    if !crate::icons::ready(&pic, drawn, ink, window, cx) {
                        unread.push((pic, drawn));
                    }
                }
                Some(_) => {}
            }
        }
        let ready = known && unread.is_empty();
        self.with_pane(id, |this| this.ui_mut().next_icons = unread);
        ready
    }
}
