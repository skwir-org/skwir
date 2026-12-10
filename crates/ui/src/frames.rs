//! What each frame of a window draws, one line a frame, for the check that
//! no frame draws a state between two (`just frames-check`,
//! `tools/test/frames.py`): the look, whether the tab left is drawn, each
//! pane's files, the preview's file, its header and its body, and the
//! icons drawn with no picture yet. Read from what is drawn, never from
//! what is asked; said only while `skwir_ui::frames` is traced
//! (`RUST_LOG=skwir_ui::frames=trace`), which a frame asks once
//! (`Shell::render`): otherwise it costs a flag read per icon drawn.
//!
//! A frame's line is said as it paints, after everything else in it
//! (`painted`, the window's last child): the icons counted are those its
//! layout found without pixels.

use std::cell::{Cell, RefCell};

use gpui::Styled as _;

thread_local! {
    /// Whether the frame being built is recorded.
    static ON: Cell<bool> = const { Cell::new(false) };
    /// Entries drawn with no icon known yet (their stand-in), and icons
    /// whose pixels were not read yet (drawn as nothing), this frame.
    static UNKNOWN: Cell<u32> = const { Cell::new(0) };
    static WAITING: Cell<u32> = const { Cell::new(0) };
    /// Frames recorded so far.
    static FRAME: Cell<u64> = const { Cell::new(0) };
    /// The rows drawn selected this frame, by pane and name (`chosen`).
    static CHOSEN: RefCell<Vec<(u64, String)>> = const { RefCell::new(Vec::new()) };
    /// The panes whose rows of a folder left were drawn this frame
    /// (`drew_left`).
    static LEFT: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

/// Whether frames are recorded: asked once a frame.
pub(crate) fn traced() -> bool {
    tracing::enabled!(target: "skwir_ui::frames", tracing::Level::TRACE)
}

/// A frame begins: recorded or not, its counts from nothing.
pub(crate) fn begin(on: bool) {
    ON.set(on);
    UNKNOWN.set(0);
    WAITING.set(0);
    CHOSEN.with_borrow_mut(Vec::clear);
    LEFT.with_borrow_mut(Vec::clear);
}

/// A row of `pane` drawn selected (`Shell::look`): what the check reads to
/// tell the files of the folder left kept as they were drawn (ADR-163).
pub(crate) fn chosen(pane: skwir_core::workspace::PaneId, name: &std::ffi::OsStr) {
    if ON.get() {
        CHOSEN.with_borrow_mut(|chosen| {
            chosen.push((u64::from(pane.0), name.to_string_lossy().into_owned()));
        });
    }
}

/// A row of `pane` drawn of a folder it left (`Shell::look`): the pane is
/// said `held`, though the frame began otherwise where the pane went on
/// while it was drawn.
pub(crate) fn drew_left(pane: skwir_core::workspace::PaneId) {
    if ON.get() {
        LEFT.with_borrow_mut(|left| left.push(u64::from(pane.0)));
    }
}

/// How many entries this frame drew with no icon known yet.
#[cfg(test)]
pub(crate) fn unknown() -> u32 {
    UNKNOWN.get()
}

/// An entry drawn with its stand-in, its icon not known yet.
pub(crate) fn icon_unknown() {
    if ON.get() {
        UNKNOWN.set(UNKNOWN.get() + 1);
    }
}

/// An icon whose pixels are not read yet, drawn as nothing this frame.
pub(crate) fn icon_waiting() {
    if ON.get() {
        WAITING.set(WAITING.get() + 1);
    }
}

/// A preview asked for (a request sent for `name`): what the check reads
/// to tell a preview kept from one read again.
pub(crate) fn asked(name: &str) {
    if traced() {
        tracing::trace!(
            target: "skwir_ui::frames",
            "{}",
            serde_json::json!({ "asked": name })
        );
    }
}

/// A file come back to read again rather than shown as it was drawn, and
/// why (`kept_preview::Left::why`): said once, just before it is asked
/// for (`asked`), for the check to tell a step's precondition missed (the
/// file left never drawn, or not whole) from a preview kept and lost.
pub(crate) fn again(name: &str, why: &str) {
    if traced() {
        tracing::trace!(
            target: "skwir_ui::frames",
            "{}",
            serde_json::json!({ "again": name, "why": why })
        );
    }
}

/// What a pane draws.
#[derive(serde::Serialize)]
pub(crate) struct Pane {
    pub id: u64,
    /// The rows drawn, and the first one's name: whose files they are.
    pub rows: usize,
    pub first: Option<String>,
    /// The files of the folder left, drawn while the one gone to fills.
    pub held: bool,
    /// The trail's location.
    pub at: String,
    /// The view it is drawn in (`list`, `grid`, `columns`…).
    pub view: String,
}

/// What the preview draws.
#[derive(serde::Serialize)]
pub(crate) struct Preview {
    pub open: bool,
    /// The file what is drawn is of, by its name.
    pub file: Option<String>,
    pub header: String,
    /// `inspection`, `image`, `dir`, `generic`, `error`, `too_large`, or
    /// with no content: `placeholder`, `loading`, `empty`.
    pub body: &'static str,
    /// The file left, drawn while the next one's preview comes.
    pub held: bool,
}

/// What a frame draws, but for what its layout counts.
#[derive(serde::Serialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "a record said as JSON, each a fact of the frame"
)]
pub(crate) struct Frame {
    pub window: u64,
    pub dark: bool,
    /// The tab left, drawn while the tab shown gets ready.
    pub tab_held: bool,
    /// The window's hold this frame is drawn in, or the last one: how many
    /// it began (`Shell::holds`). What `past_hold` says is of that one.
    pub hold: u64,
    /// The window's last hold ended past its time: what each part had was
    /// drawn, its wait said (not a flash: a wait).
    pub past_hold: bool,
    /// The part holding the keyboard (`keys_shown::Part`), and whether it
    /// is outlined, a key having moved it there.
    pub keys: String,
    pub outlined: bool,
    pub panes: Vec<Pane>,
    pub preview: Preview,
}

/// The element that says `frame` as it paints, the window's last: by
/// then its layout has counted its icons.
pub(crate) fn painted(frame: Frame) -> impl gpui::IntoElement {
    let mut frame = Some(frame);
    gpui::canvas(
        |_, _, _| {},
        move |_, (), _, _| {
            let Some(frame) = frame.take() else { return };
            let number = FRAME.get() + 1;
            FRAME.set(number);
            let mut said = serde_json::to_value(&frame).unwrap_or_default();
            if let Some(said) = said.as_object_mut() {
                said.insert("frame".into(), number.into());
                said.insert(
                    "icons".into(),
                    serde_json::json!({ "unknown": UNKNOWN.get(), "waiting": WAITING.get() }),
                );
                // Each pane's rows drawn selected, by name.
                let mut chosen = CHOSEN.take();
                chosen.sort();
                chosen.dedup();
                let left = LEFT.take();
                for pane in said
                    .get_mut("panes")
                    .and_then(serde_json::Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    let id = pane.get("id").and_then(serde_json::Value::as_u64);
                    let names: Vec<&str> = chosen
                        .iter()
                        .filter(|(of, _)| Some(*of) == id)
                        .map(|(_, name)| name.as_str())
                        .collect();
                    if let Some(pane) = pane.as_object_mut() {
                        pane.insert("chosen".into(), names.into());
                        if id.is_some_and(|id| left.contains(&id)) {
                            pane.insert("held".into(), true.into());
                        }
                    }
                }
            }
            tracing::trace!(target: "skwir_ui::frames", "{said}");
        },
    )
    .absolute()
    .size_0()
}

impl crate::shell::Shell {
    /// What this frame draws (`Frame`), its panes as `render` holds them:
    /// the tab left's while it is drawn (`tab_held`).
    pub(crate) fn frame_drawn(&self, tab_held: bool, cx: &gpui::App) -> Frame {
        let panes = {
            let ws = self.app.workspace.read();
            self.panes
                .iter()
                .map(|ui| {
                    let first = ui.list.sorted.first().and_then(|id| {
                        let pane = ws.pane(ui.id)?;
                        Some(pane.drawn_entry(*id)?.name.to_string_lossy().into_owned())
                    });
                    Pane {
                        id: u64::from(ui.id.0),
                        rows: ui.list.sorted.len(),
                        first,
                        held: ui.list.holding(),
                        at: ui.address_shown.clone(),
                        view: ui.view_id.to_string(),
                    }
                })
                .collect()
        };
        Frame {
            window: u64::from(self.window_id.0),
            dark: cx.global::<crate::theme::Theme>().is_dark,
            tab_held,
            hold: self.holds,
            past_hold: self.settled_due,
            keys: match self.keys_at {
                crate::keys_shown::Part::Files(_) => "files".into(),
                part => format!("{part:?}").to_lowercase(),
            },
            outlined: self.keys_by_key,
            panes,
            preview: self.preview.drawn(),
        }
    }
}
