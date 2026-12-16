//! The view of the container a member was opened from, kept above the
//! member (or at its left): while a file of an archive, or a message's
//! attachment, is previewed, the archive or the message stays as it was
//! shown, its bar (Find, More), its folds, where it was scrolled, with the
//! member's row highlighted, and the member is previewed under it as a
//! supplement. The view is parked whole (`Parked`): its inspection and how
//! it was looked at, drawn by the inspector as before (`inspector::View`),
//! never read again; another member is opened from it like any member
//! (`ui.inspect` `target`, `preview::Nested`), and the member's × (or
//! Escape) gives the panel back to it as it was.
//!
//! Each side holds a focus handle of its own, so a press in one gives it
//! the keyboard, and a command acts on the side that has the keyboard
//! (`Shell::container_has_keyboard`).
//!
//! The member is previewed at the right of the container or under it, as
//! More's Layout says (`layout::Member`), and the edge between them is
//! dragged like a split's: it stores the container's share of the room,
//! part of the window's shape (`session.rs`), and the drag reads the bounds
//! GPUI hands it, so nothing is measured.
use crate::{inspector, keymap, shell::Shell, theme::Theme};
use gpui::{
    AnyElement, Context, DragMoveEvent, FocusHandle, Window, div, prelude::*, px, relative,
};

/// The container's share of the room until their edge is dragged, and again
/// after a double click on it: the member is what is looked at.
pub const SHARE: f32 = 0.4;
/// What each side keeps, whatever the drag: the container's bar, its strip,
/// its header and a few rows, or a column wide enough for a name, and as
/// much of the member's preview. At 100 %: drawn by `keep`.
const KEEP_ROWS: f32 = 5.;
const KEEP_WIDTH: f32 = 160.;

/// What each side keeps, in pixels, at the sizes they are drawn at
/// (ADR-117): the bar at the interface's, the container's rows and a
/// name's column at the files' (`archive_preview`).
fn keep(theme: &Theme, beside: bool) -> f32 {
    let files = crate::views::list::files_scale(theme);
    if beside {
        files.f(KEEP_WIDTH)
    } else {
        let bar = theme
            .sizes
            .scale(crate::sizes::Part::Interface)
            .f(crate::preview_bar::HEIGHT);
        let row = crate::views::list::row_height(crate::views::list::DEFAULT_ROW_ZOOM, files);
        bar + KEEP_ROWS * row
    }
}

/// Marker for dragging the edge between the container and the member; it
/// knows which way the edge runs.
#[derive(Clone)]
pub struct MembersResize {
    beside: bool,
}

/// A container's view set aside while a member of it is shown.
pub struct Parked {
    pub(crate) display: inspector::Display,
    pub(crate) state: inspector::State,
    /// How deep the member opened from it is: its index in
    /// `PreviewState::nested`.
    pub depth: usize,
    /// Held by the container's side, whatever inside it has the keyboard.
    pub focus: FocusHandle,
    /// Set aside rather than shown above the member: a document's page
    /// while one of its pictures is looked at (ADR-167), given back as it
    /// was on Escape, the ×, or the trail.
    pub aside: bool,
    /// The colors its diagrams were drawn in, where it holds one
    /// (`drawn_look`): given back after they changed, it is read again
    /// (ADR-167). An archive's listing holds none, and is not listed again
    /// for a color.
    pub diagrams: Option<skwir_core::inspection::DiagramLook>,
}

/// The colors `display` was read with, as its own request says (not the
/// one on its way, which a change of them already asks anew), where it
/// holds a diagram, drawn or left as its source.
pub fn drawn_look(
    display: &crate::inspector::Display,
) -> Option<skwir_core::inspection::DiagramLook> {
    let (_, asked) = display.origin.as_deref()?;
    display
        .data
        .blocks
        .iter()
        .any(|block| {
            matches!(
                block.picture,
                Some(skwir_core::inspection::Picture::Vector(_))
            ) || skwir_platform::diagram::is_diagram(block)
        })
        .then(|| asked.diagrams.clone())
}

/// The container's view drawn over the member shown, if any.
pub fn shown(shell: &Shell) -> Option<&Parked> {
    shell.preview.parked()
}

/// What the member's bar names it by: the name and size its container's
/// row gives the member shown (or on its way), the name as it is drawn
/// alone (`DrawnName`).
pub fn title(shell: &Shell) -> Option<(String, Option<String>)> {
    let parked = shown(shell)?;
    let target = shell.preview.member_target(parked.depth)?;
    let row = inspector::listed(&parked.display.data)
        .iter()
        .find(|row| row.target.as_deref() == Some(target))?;
    Some((
        crate::views::entry::DrawnName::of_str(row.cells.first()?).to_string(),
        row.bytes.map(crate::format::size),
    ))
}

/// The panel's content under its header: the member's preview, with the
/// view of the container it was opened from above it or at its left. `wide`
/// is whether the room is wider than tall (a panel at the bottom, peek),
/// which Automatic follows.
pub fn split(
    body: AnyElement,
    wide: bool,
    top: Option<AnyElement>,
    shell: &Shell,
    grounds: crate::theme::Grounds,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let Some(parked) = shown(shell) else {
        // A page set aside: the member alone, Escape giving the page back.
        if shell.preview.set_aside() {
            return div()
                .id("preview-member")
                .key_context(keymap::MEMBER)
                .when_some(shell.preview.member_focus.as_ref(), |d, focus| {
                    d.track_focus(focus)
                })
                .flex_1()
                .min_h_0()
                .min_w_0()
                .flex()
                .flex_col()
                .children(top)
                .child(body)
                .into_any_element();
        }
        return body;
    };
    let cards = cx.global::<Theme>().cards;
    let headed = top.is_some();
    let beside = shell.layout.member.beside(wide);
    let share = shell.preview.members_share.get(beside);
    let theme = cx.global::<Theme>().clone();
    let container = div()
        .id("preview-container")
        .track_focus(&parked.focus)
        .flex_none()
        .flex()
        .flex_col()
        .overflow_hidden()
        .border_color(theme.border)
        .when(beside, |d| {
            d.w(relative(share))
                .h_full()
                .min_w(px(keep(&theme, true)))
                .when(!cards, gpui::Styled::border_r_1)
        })
        .when(!beside, |d| {
            d.h(relative(share))
                .w_full()
                .min_h(px(keep(&theme, false)))
                .when(!cards, gpui::Styled::border_b_1)
        })
        // As cards, the header heads the container's card when it is the
        // panel's first (`preview::cards_under`).
        .children(top)
        .child(inspector::parked(shell, &theme, grounds, cx));
    // The body grew in the panel's column; it keeps a column of its own,
    // and room to be looked at however the panel narrows. Its focus handle
    // is what a press in it gives the keyboard to, when nothing inside
    // takes it.
    let member = div()
        .id("preview-member")
        .when_some(shell.preview.member_focus.as_ref(), |d, focus| {
            d.track_focus(focus)
        })
        .relative()
        .flex_1()
        .when(beside, |d| d.min_w(px(keep(&theme, true))).min_h_0())
        .when(!beside, |d| d.min_h(px(keep(&theme, false))).min_w_0())
        .flex()
        .flex_col()
        .child(body)
        .when(!cards, |d| d.child(edge(beside, cx)));
    let split = div()
        .key_context(keymap::MEMBER)
        .flex_1()
        .min_h_0()
        .min_w_0()
        .flex()
        .when(!beside, gpui::Styled::flex_col)
        .on_drag_move(cx.listener(Shell::on_members_drag));
    if !cards {
        return split.child(container).child(member).into_any_element();
    }
    // Two cards, the gutter between them the edge dragged: the kept rows
    // and the member's preview, each on its ground at the preview's
    // opacity, the member's bar a band of the chrome.
    let (chrome, read) = (theme.opacity.interface, theme.opacity.preview);
    let card = |under: gpui::Corners<f32>, child: gpui::Stateful<gpui::Div>| {
        crate::elements::frame::card(&shell.frame_cards, under, child)
    };
    let top_under = if headed { chrome } else { read };
    split
        .child(card(
            gpui::Corners {
                top_left: top_under,
                top_right: top_under,
                bottom_right: read,
                bottom_left: read,
            },
            container,
        ))
        .child(edge(beside, cx))
        .child(card(
            gpui::Corners {
                top_left: chrome,
                top_right: chrome,
                bottom_right: read,
                bottom_left: read,
            },
            member,
        ))
        .into_any_element()
}

/// The draggable edge at the start of the member's preview, over the
/// border that sets it apart from the container.
fn edge(beside: bool, cx: &mut Context<Shell>) -> AnyElement {
    use crate::elements::edge::{Side, edge, gutter};
    let side = if beside { Side::Start } else { Side::Top };
    let reset = move |this: &mut Shell| this.preview.members_share.set(beside, SHARE);
    // As cards, the gutter between the container's card and the member's.
    if cx.global::<Theme>().cards {
        gutter(
            "preview-members-resize",
            side,
            MembersResize { beside },
            reset,
            cx,
        )
        .into_any_element()
    } else {
        edge(
            "preview-members-resize",
            side,
            MembersResize { beside },
            reset,
            cx,
        )
        .into_any_element()
    }
}

impl Shell {
    /// The edge between the container and the member follows the pointer across
    /// the room they share: the bounds are those of their container. The
    /// root's mouse-up remembers where it was left (`resize_hook`).
    pub(crate) fn on_members_drag(
        &mut self,
        ev: &DragMoveEvent<MembersResize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let beside = ev.drag(cx).beside;
        let keep = keep(cx.global::<Theme>(), beside);
        let (along, size) = if beside {
            (
                crate::sides::from_start_edge(ev.bounds, ev.event.position.x),
                ev.bounds.size.width,
            )
        } else {
            (ev.event.position.y - ev.bounds.top(), ev.bounds.size.height)
        };
        // As cards, the pointer at the middle of the gutter between them.
        let half = gpui::px(crate::terminal::half_gutter(cx));
        let (along, size) = (along - half, size - half * 2.);
        if let Some(share) =
            crate::elements::edge::share(f32::from(along), f32::from(size), keep, SHARE)
        {
            self.preview.members_share.set(beside, share);
            cx.notify();
        }
    }
}
