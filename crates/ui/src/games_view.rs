//! The Games view (ADR-184): the games of this computer by their covers,
//! as their launchers show them. On top a strip of the one played last,
//! with Play; under it a row of those played recently, then all of them,
//! a grid of covers in the pane's order. Offered only where a place asks
//! it (`LocationProvider::view`): the `games` plugin's, whose rows say
//! what a game is (`skwir_core::games`). The view knows no launcher: it
//! draws what a row says.
//!
//! It is a view like the others: a click selects, Enter and a double
//! click open, which plays there (`Verbs::open`), the menu is the pane's.
//! The recent row shows games the grid shows too. The cursor is one, and
//! is drawn where the keys are: in the row (`zone`), else in the grid.
//! Filtered, the view is what was found, nothing over it.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

use gpui::{
    AnyElement, Context, FocusHandle, ObjectFit, SharedString, Window, div, prelude::*, px,
};
use skwir_core::games::{Art, Game};
use skwir_core::words::Words;
use skwir_core::{EntryId, SortKey, words};

use crate::elements::clip::clipped;
use crate::elements::covers::{
    CoversHandle, covers,
    math::{Bring, Part, Plan, Rect, Spec},
};
use crate::elements::popover::PopoverAnchor;
use crate::elements::zoom_wheel::{self, Zoomed};
use crate::game_art::Drawn;
use crate::shell::Shell;
use crate::sides::Sides;
use crate::sizes::{TextSizes, sized};
use crate::theme::Theme;
use crate::toolbar::{self, Button};
use crate::view::{Nav, PaneView};
use crate::views::entry::{Look, Seat, behave, highlight};
use crate::views::list::files_scale;

/// The popup that chooses the sort (`ui.toolbar_menu`'s `kind`), from the
/// button in the view's row.
pub const SORTS: &str = "games_sort";

/// The least width of a cover at each step of the zoom
/// (`views::grid::ZOOMS`): a cover smaller than the grid's smallest
/// picture says nothing.
const COVERS: [f32; 5] = [88., 112., 144., 192., 256.];
/// Around the covers, between two, and between two rows.
const MARGIN: f32 = 10.;
const GAP: f32 = 6.;
const ROW_GAP: f32 = 12.;
/// Border and padding around a cover, where its highlight shows.
const FRAME: f32 = 6.;
/// Under a cover, at 100 %: its name's line, its details', what is over
/// them.
const NAME_LINE: f32 = 20.;
const DETAIL_LINE: f32 = 18.;
const LABEL_GAP: f32 = 6.;
/// A section's heading at 100 %.
const HEADING: f32 = 34.;
/// The strip of the game played last at 100 %, and where the view is too
/// narrow for its picture beside its words.
const HERO: f32 = 208.;
const HERO_NARROW: f32 = 264.;
const NARROW: f32 = 520.;
/// The most games the recent row holds, however wide the view.
const RECENT: usize = 12;

#[derive(Default)]
pub struct GamesView {
    handle: CoversHandle,
    /// The cursor is in the recent row.
    zone: Rc<Cell<bool>>,
    sort: PopoverAnchor,
    play: Option<FocusHandle>,
    /// The game played last, then those played before it, latest first.
    played: Rc<[EntryId]>,
    /// What `played` was told from.
    told: Option<Told>,
}

/// The listing, its version and the order drawn, unless filtered: while
/// they stand, so do the games played.
struct Told {
    listing: (u64, u64),
    order: Arc<[EntryId]>,
    whole: bool,
}

impl Told {
    fn stands(&self, listing: (u64, u64), order: &Arc<[EntryId]>, whole: bool) -> bool {
        self.listing == listing && self.whole == whole && Arc::ptr_eq(&self.order, order)
    }
}

/// The games of `order` that were played, latest first: the strip's, then
/// the recent row's.
fn played(order: &[EntryId], when: impl Fn(EntryId) -> Option<SystemTime>) -> Vec<EntryId> {
    let mut played: Vec<(SystemTime, EntryId)> = order
        .iter()
        .filter_map(|id| Some((when(*id)?, *id)))
        .collect();
    // Those of one moment stay in the order's.
    played.sort_by_key(|(when, _)| std::cmp::Reverse(*when));
    played.truncate(RECENT + 1);
    played.into_iter().map(|(_, id)| id).collect()
}

/// The least width of a cover at the zoom `zoom`.
fn cover_width(zoom: u32) -> f32 {
    let step = crate::views::grid::ZOOMS
        .iter()
        .position(|at| *at >= zoom)
        .unwrap_or(COVERS.len() - 1);
    COVERS[step]
}

/// What a cover says under its name: what the games are sorted by, when it
/// was last played where that is the name.
fn detail(game: &Game, by: SortKey, now: &jiff::ZonedDateTime) -> Words {
    let time = || {
        game.time
            .filter(|time| !time.is_zero())
            .map(crate::format::took_words)
    };
    match by {
        SortKey::Size => game.size.map(|size| {
            words!(
                games_view_size = "{ $size }",
                size = skwir_core::words::Size(size),
                note =
                    "Under a game's name, where games are sorted by size: the disk space it takes."
            )
        }),
        SortKey::Duration => time(),
        _ => game.played.map(|at| {
            words!(
                games_view_when = "{ $when }",
                when = crate::format::friendly_arg(at, now),
                note = "Under a game's name: when it was last played (Today 14:02, 12 Mar)."
            )
        }),
    }
    .unwrap_or_else(|| {
        if by == SortKey::Size {
            Words::as_written("—")
        } else {
            words!(
                games_view_not_played = "Not played yet",
                note = "Under a game's name, where its launcher noted no time it was played."
            )
        }
    })
}

/// When a game was last played and how long in all, as the strip and a
/// screen reader say them.
fn history(game: &Game, now: &jiff::ZonedDateTime) -> Option<Words> {
    let time = game
        .time
        .filter(|time| !time.is_zero())
        .map(crate::format::took_words);
    let when = game.played.map(|at| crate::format::friendly_arg(at, now));
    Some(match (when, time) {
        (Some(when), Some(time)) => words!(
            games_view_history = "Last played: { $when } · Play time: { $time }",
            when = when,
            time = time,
            note = "About a game. when: when it was last played (Today 14:02, 12 Mar); time: how long it was played in all (12 h 5 min)."
        ),
        (Some(when), None) => words!(
            games_view_history_when = "Last played: { $when }",
            when = when,
            note = "About a game. when: when it was last played (Today 14:02, 12 Mar)."
        ),
        (None, Some(time)) => words!(
            games_view_history_time = "Play time: { $time }",
            time = time,
            note = "About a game. time: how long it was played in all (12 h 5 min)."
        ),
        (None, None) => return None,
    })
}

/// Where a key goes from the game at `cursor` of `count`, `cols` a row:
/// down past the last row to the last game, up past the first to the
/// first.
fn delta(nav: Nav, cursor: Option<usize>, count: usize, cols: usize, page: usize) -> Option<isize> {
    let rows = match nav {
        Nav::Left => return Some(-1),
        Nav::Right => return Some(1),
        Nav::Home | Nav::End => return None,
        Nav::Up => -1,
        Nav::Down => 1,
        Nav::PageUp => -(page as isize),
        Nav::PageDown => page as isize,
        Nav::HalfPageUp => -((page / 2).max(1) as isize),
        Nav::HalfPageDown => (page / 2).max(1) as isize,
    };
    let Some(cursor) = cursor.filter(|at| *at < count) else {
        return Some(1);
    };
    let to = cursor as isize + rows * cols as isize;
    Some(to.clamp(0, count as isize - 1) - cursor as isize)
}

/// What the keys do in the recent row, `at` of `shown` games.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InRecent {
    /// To another game of the row.
    To(usize),
    /// Down to the grid, in this column.
    Grid(usize),
    /// Nowhere further: the strip comes into view.
    Top,
    /// The order's own keys.
    Leaves,
}

fn in_recent(nav: Nav, at: usize, shown: usize) -> InRecent {
    match nav {
        Nav::Left => InRecent::To(at.saturating_sub(1)),
        Nav::Right => InRecent::To((at + 1).min(shown.saturating_sub(1))),
        Nav::Down | Nav::HalfPageDown | Nav::PageDown => InRecent::Grid(at),
        Nav::Up | Nav::HalfPageUp | Nav::PageUp => InRecent::Top,
        Nav::Home | Nav::End => InRecent::Leaves,
    }
}

/// What a part of the view draws of a game.
struct Shown {
    look: Look,
    game: Game,
    index: usize,
}

impl GamesView {
    /// The games played, told anew once the listing or its order moved.
    fn tell_played(&mut self, shell: &mut Shell, order: &Arc<[EntryId]>) {
        let app = Arc::clone(&shell.app);
        let ws = app.workspace.read();
        let Some(p) = ws.pane(shell.pane) else { return };
        let whole = p.filter().is_none() && p.unfiltered_order().len() == order.len();
        let listing = (p.listing.id(), p.listing.version());
        if let Some(told) = &self.told {
            if told.stands(listing, order, whole) {
                return;
            }
            if told.listing.0 != listing.0 {
                shell.game_art.ask_again();
            }
        }
        self.played = if whole {
            played(order, |id| {
                p.entry(id)?
                    .metadata
                    .value(skwir_core::entry::keys::ACCESSED)?
                    .as_time()
            })
            .into()
        } else {
            Rc::default()
        };
        self.told = Some(Told {
            listing,
            order: Arc::clone(order),
            whole,
        });
    }

    /// The games the recent row draws, as it was last laid out.
    fn recent(&self) -> &[EntryId] {
        let shown = self.handle.plan().recent;
        let rest = self.played.get(1..).unwrap_or_default();
        &rest[..shown.min(rest.len())]
    }

    /// The view's row: the launchers, and what the games are sorted by.
    fn header(&mut self, shell: &Shell, theme: &Theme, cx: &mut Context<Shell>) -> AnyElement {
        let pane = shell.pane;
        let mut launchers = div()
            .id(("games-launchers", pane.0 as usize))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(sized(2.))
            .overflow_x_scroll();
        let trail = shell.ui().place.trail.as_ref();
        if let Some(trail) = trail.filter(|trail| !trail.toggles.is_empty()) {
            let all = trail.crumbs.first().map(|crumb| {
                (
                    words!(
                        games_view_all_launchers = "All",
                        note = "The first of the Games view's buttons that choose whose games are shown: every launcher's. The others are launchers' names (Steam)."
                    ),
                    crumb.location.clone(),
                    !trail.toggles.iter().any(|toggle| toggle.on),
                )
            });
            let one = |toggle: &skwir_core::location::Toggle| {
                (toggle.label.clone(), toggle.location.clone(), toggle.on)
            };
            for (n, (label, location, on)) in all
                .into_iter()
                .chain(trail.toggles.iter().map(one))
                .enumerate()
            {
                launchers = launchers.child(
                    Button::new(
                        format!("games-launcher-{}-{n}", pane.0),
                        "",
                        words!(
                            games_view_launcher_tip = "Choose whose games are shown",
                            note = "Pointing at one of the Games view's buttons: All, or a launcher's name."
                        ),
                        "navigate",
                    )
                    .args(serde_json::json!({
                        "location": serde_json::json!(location.arg()),
                        "pane": pane,
                    }))
                    .label(label)
                    .active(on)
                    .render(shell, cx),
                );
            }
        }
        let open = self.sorting(shell);
        toolbar::row(theme)
            .bg(theme.on_bg(theme.surface))
            .id(("games-tools", pane.0 as usize))
            .role(gpui::Role::Toolbar)
            .child(launchers)
            .child(
                Button::new(
                    format!("games-sort-{}", pane.0),
                    "sort",
                    words!(
                        games_view_sort = "Sort the games",
                        note = "Pointing at the Games view's button that chooses their order."
                    ),
                    "ui.toolbar_menu",
                )
                .args(serde_json::json!({ "kind": SORTS }))
                .label(shell.sort_title(shell.sort_spec().key))
                .anchor_if(&self.sort, true)
                .active(open)
                .dropdown()
                .render(shell, cx),
            )
            .into_any_element()
    }

    /// Whether the sort's popup is open on this pane.
    fn sorting(&self, shell: &Shell) -> bool {
        shell.window_pane() == shell.pane
            && shell
                .toolbar_menu
                .as_ref()
                .is_some_and(|menu| menu.kind == SORTS)
    }

    fn sort_popup(
        &self,
        shell: &Shell,
        theme: &Theme,
        cx: &mut Context<Shell>,
    ) -> Option<AnyElement> {
        let popup = shell
            .toolbar_menu
            .as_ref()
            .filter(|_| self.sorting(shell))?;
        let mut rows = div().flex().flex_col().gap_1();
        for button in crate::address::sort_rows(shell) {
            rows = rows.child(button.render(shell, cx));
        }
        rows = rows.child(crate::preview_bar::separator(theme));
        for button in crate::address::direction_rows(shell) {
            rows = rows.child(button.render(shell, cx));
        }
        let panel = toolbar::menu_panel(popup, "ui.toolbar_menu", theme, cx).child(rows);
        Some(self.sort.popup(panel))
    }
}

/// `text` as the heading of a section.
fn heading(text: Words, theme: &Theme) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .text_body()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(theme.text)
        .child(text.say())
        .into_any_element()
}

/// The launcher's mark on a cover: its icon in the desktop's theme, else
/// its name.
fn mark(shell: &mut Shell, game: &Game, theme: &Theme) -> AnyElement {
    let ink = theme.text;
    let mark = div()
        .absolute()
        .top(px(6.))
        .inset_start(px(6.))
        .max_w(gpui::relative(0.8))
        .h(sized(20.))
        .px(px(5.))
        .flex()
        .items_center()
        .rounded_md()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .text_small()
        .text_color(ink);
    match shell.icons.named(&game.launcher, 16) {
        Some(icon) => mark.px(px(2.)).child(crate::icons::themed(
            &icon,
            14.,
            crate::icons::Ink::of(theme, ink),
        )),
        None => mark.child(
            div()
                .truncate()
                .child(SharedString::from(&*game.launcher_name)),
        ),
    }
    .into_any_element()
}

/// A game's cover, `width` by `height`: its picture filling it, else its
/// icon over its name on a quiet card, as a launcher's own is.
fn cover(
    shell: &mut Shell,
    look: &Look,
    game: &Game,
    (width, height): (f32, f32),
    scale: f32,
    theme: &Theme,
) -> AnyElement {
    let drawn = game.cover.as_ref().map_or(Drawn::Missing, |art| {
        shell.game_art.draw(art, height * scale)
    });
    let frame = div()
        .relative()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .rounded_md()
        .overflow_hidden();
    match drawn {
        Drawn::Ready(image) => frame.child(
            gpui::img(image)
                .size_full()
                .rounded_md()
                .object_fit(ObjectFit::Cover),
        ),
        Drawn::Pending => frame.bg(theme.placeholder),
        Drawn::Missing => {
            let side = (width * 0.42).clamp(32., 96.);
            let icon = if game.icon.is_some() {
                look.picture(side, theme)
            } else {
                crate::controls::glyph("games", theme.text_muted, side * 0.8).into_any_element()
            };
            frame
                .bg(theme.surface)
                .border_1()
                .border_color(theme.border)
                .text_color(theme.text)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .px_2()
                .child(icon)
                .child(
                    div()
                        .w_full()
                        .text_center()
                        .text_body()
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(look.name.shared()),
                )
        }
    }
    .into_any_element()
}

/// The round button that plays the game pointed at.
fn play_over(
    id: EntryId,
    zone: &'static str,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let ground = theme.accent;
    let button = div()
        .id(crate::elements::known_by("games-play-over", (id, zone)))
        .absolute()
        .bottom(px(8.))
        .inset_end(px(8.))
        .size(sized(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(ground)
        .invisible()
        .group_hover(GROUP, gpui::Styled::visible)
        .cursor_pointer()
        .child(crate::controls::glyph("play", theme.on_accent, 16.))
        .tooltip(|_, cx| crate::toolbar::tooltip(play_said().say().into(), cx))
        // Neither selects nor drags the game under it.
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |shell, _, window, cx| play(shell, id, window, cx)));
    button.into_any_element()
}

/// A cover's hover, for what shows only under the pointer.
const GROUP: &str = "games-cover";

fn play_said() -> Words {
    words!(
        games_view_play = "Play",
        note = "A button of the Games view: starts the game."
    )
}

/// Play `id`: what opening it does there.
fn play(shell: &mut Shell, id: EntryId, window: &mut Window, cx: &mut Context<Shell>) {
    let pane = shell.pane;
    let Some(open) = shell.ui().place.verbs.open.clone() else {
        return;
    };
    let open = open.with("pane", pane).with("ids", vec![id]);
    shell.run(&open.name, open.args.clone(), window, cx);
}

/// A game's cover with its name and details under it.
#[allow(clippy::too_many_arguments)]
fn tile(
    shell: &mut Shell,
    shown: Shown,
    at: Rect,
    recent: bool,
    by: SortKey,
    now: &jiff::ZonedDateTime,
    zone: &Rc<Cell<bool>>,
    scale: f32,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let Shown {
        mut look,
        game,
        index,
    } = shown;
    // Files dropped on a game are not put in its folder.
    (look.place, look.path) = (None, None);
    let name = if recent { "recent" } else { "game" };
    let width = (at.width - 2. * FRAME).max(1.);
    let picture = cover(
        shell,
        &look,
        &game,
        (width, width * crate::elements::covers::math::TALL),
        scale,
        theme,
    );
    let mark = mark(shell, &game, theme);
    let details = detail(&game, if recent { SortKey::Accessed } else { by }, now).say();
    let said = shell.a11y.then(|| {
        let launcher = Words::as_written(game.launcher_name.to_string());
        match history(&game, now) {
            Some(history) => words!(
                games_view_said = "{ $launcher }. { $history }",
                launcher = launcher,
                history = history,
                note = "What a screen reader hears after a game's name. launcher: the program that installed it (Steam); history: when it was last played, and for how long in all."
            ),
            None => launcher,
        }
        .say()
    });
    let on_selection = look.on_selection();
    let el = highlight(
        div()
            .id(crate::elements::known_by(name, look.id))
            .group(GROUP)
            .relative()
            .size_full()
            .p(px(FRAME - 1.))
            .flex()
            .flex_col()
            .rounded_lg(),
        &look,
        theme,
    )
    .child(
        div()
            .relative()
            .flex_none()
            .child(picture)
            .child(mark)
            .child(play_over(look.id, name, theme, cx)),
    )
    .child(clipped(
        div()
            .id(("games-name", index))
            .mt(px(LABEL_GAP))
            .h(sized(NAME_LINE))
            .line_height(sized(NAME_LINE))
            .w_full()
            .text_body()
            .truncate(),
        look.name.shared(),
    ))
    .child(
        div()
            .h(sized(DETAIL_LINE))
            .line_height(sized(DETAIL_LINE))
            .w_full()
            .text_small()
            .when(!on_selection, |d| d.text_color(theme.text_muted))
            .truncate()
            .child(details),
    );
    let seat = Seat {
        index,
        tree: None,
        group: None,
    };
    let zone = Rc::clone(zone);
    behave(el, &look, seat, shell, cx)
        .when_some(said, StatefulInteractiveElement::aria_description)
        // The game pressed is the one lit, in the row or in the grid.
        .capture_any_mouse_down(move |_, _, _| zone.set(recent))
        .into_any_element()
}

/// The strip of the game played last.
#[allow(clippy::too_many_arguments)]
fn hero(
    shell: &mut Shell,
    shown: &Shown,
    at: Rect,
    narrow: bool,
    focus: &FocusHandle,
    now: &jiff::ZonedDateTime,
    scale: f32,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let (look, game) = (&shown.look, &shown.game);
    let id = look.id;
    let ground = theme.surface;
    let picture = |shell: &mut Shell, art: Option<&Art>, side: f32| {
        art.map_or(Drawn::Missing, |art| shell.game_art.draw(art, side * scale))
    };
    // Its wide picture on the far side, fading into the strip under the
    // words; narrow, over them.
    let (wide, tall) = if narrow {
        (at.width, at.height * 0.5)
    } else {
        (at.width * 0.66, at.height)
    };
    let drawn = picture(shell, game.hero.as_ref(), wide);
    let none = matches!(drawn, Drawn::Missing);
    let art = match drawn {
        Drawn::Ready(image) => {
            let clear = ground.opacity(0.);
            let angle = match (narrow, crate::sides::rtl()) {
                (true, _) => 180.,
                (false, true) => 270.,
                (false, false) => 90.,
            };
            let (from, to) = if narrow {
                (clear, ground)
            } else {
                (ground, clear)
            };
            Some(
                div()
                    .absolute()
                    .top_0()
                    .inset_end(px(0.))
                    .w(px(wide))
                    .h(px(tall))
                    .child(
                        gpui::img(image)
                            .size_full()
                            .rounded_lg()
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(div().absolute().inset_0().bg(gpui::linear_gradient(
                        angle,
                        gpui::linear_color_stop(from, if narrow { 0.3 } else { 0. }),
                        gpui::linear_color_stop(to, if narrow { 1. } else { 0.7 }),
                    ))),
            )
        }
        _ => None,
    };
    // Without one, its cover stands there whole; one on its way is waited
    // for, so that no other picture shows first.
    let beside = (none && !narrow).then(|| {
        let height = at.height - 24.;
        let size = (height / crate::elements::covers::math::TALL, height);
        div()
            .absolute()
            .top(px(11.))
            .inset_end(px(16.))
            .child(cover(shell, look, game, size, scale, theme))
    });
    let words = div()
        .absolute()
        .bottom_0()
        .inset_start(px(0.))
        .when(!narrow, |d| d.top_0().w(gpui::relative(0.56)))
        .when(narrow, gpui::Styled::w_full)
        .p_4()
        .flex()
        .flex_col()
        .justify_center()
        .gap_1()
        .child(
            div()
                .text_small()
                .text_color(theme.text_muted)
                .truncate()
                .child(SharedString::from(&*game.launcher_name)),
        )
        .child(
            div()
                .text_title()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .line_clamp(2)
                .text_ellipsis()
                .child(look.name.shared()),
        )
        .children(history(game, now).map(|history| {
            div()
                .text_body()
                .text_color(theme.text_muted)
                .line_clamp(2)
                .child(history.say())
        }))
        .child(
            div()
                .mt_2()
                .flex()
                .child(play_button(id, look, focus, theme, cx)),
        );
    let strip = div()
        .id("games-hero")
        .relative()
        .size_full()
        .rounded_lg()
        .overflow_hidden()
        .bg(ground)
        .border_1()
        .border_color(theme.border)
        .children(art)
        .children(beside)
        .child(words);
    crate::list::entry_mouse(strip, shell.pane, id, cx).into_any_element()
}

/// The strip's Play, filled: what the view is for. Reached with Tab, its
/// Enter and Space play the strip's game, as a click does, not the pane's
/// keys, which act on the game selected (`modal::Pressed`).
fn play_button(
    id: EntryId,
    look: &Look,
    focus: &FocusHandle,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> crate::modal::Pressed {
    let ring = theme.text;
    let said: SharedString = words!(
        games_view_play_name = "Play { $name }",
        name = skwir_core::words::Name(look.name.to_string()),
        note =
            "What a screen reader calls the Play button of the game played last. name: the game."
    )
    .say()
    .into();
    let button = div()
        .id(crate::elements::known_by("games-hero-play", id))
        .role(gpui::Role::Button)
        .aria_label(said)
        .track_focus(focus)
        .flex_none()
        .h(sized(crate::controls::HEIGHT))
        .px_4()
        .flex()
        .items_center()
        .gap(sized(6.))
        .rounded_md()
        .border_1()
        .border_color(theme.accent)
        .bg(theme.accent)
        .text_color(theme.on_accent)
        .text_body()
        .whitespace_nowrap()
        .cursor_pointer()
        .focus(move |s| s.border_color(ring))
        .child(crate::controls::glyph("play", theme.on_accent, 14.))
        .child(play_said().say())
        // Neither selects nor drags the strip under it.
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation());
    crate::modal::pressed(
        button,
        move |shell, window, cx| play(shell, id, window, cx),
        cx,
    )
}

impl PaneView for GamesView {
    fn id(&self) -> &'static str {
        skwir_core::games::VIEW
    }

    fn role(&self) -> gpui::Role {
        gpui::Role::ListBox
    }

    fn zooms(&self) -> crate::view::Zooms {
        crate::view::Zooms::Tiles
    }

    fn draws_empty(&self) -> bool {
        true
    }

    fn render(
        &mut self,
        shell: &mut Shell,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> AnyElement {
        let theme = cx.global::<Theme>().clone();
        let pane = shell.pane;
        let header = self.header(shell, &theme, cx);
        let popup = self.sort_popup(shell, &theme, cx);
        let column = div().size_full().flex().flex_col().child(header);
        if let Some(placeholder) = crate::placeholder::of(shell, pane) {
            let focus = shell.ui().placeholder_focus.clone();
            return column
                .child(div().flex_1().min_h_0().child(crate::placeholder::render(
                    placeholder,
                    &focus,
                    cx,
                )))
                .children(popup)
                .into_any_element();
        }
        let order = Arc::clone(&shell.ui().list.sorted);
        self.tell_played(shell, &order);
        let scale = files_scale(&theme);
        let spec = Spec {
            cover: cover_width(shell.zoom) + 2. * FRAME,
            // What the frame's own height takes of a cover's (`TALL` of its
            // width) is given back here.
            label: scale.f(NAME_LINE + DETAIL_LINE) + LABEL_GAP,
            margin: MARGIN,
            frame: FRAME,
            gap: GAP,
            row_gap: ROW_GAP,
            hero: if self.played.is_empty() {
                (0., 0.)
            } else {
                (scale.f(HERO), scale.f(HERO_NARROW))
            },
            narrow_below: scale.f(NARROW),
            heading: scale.f(HEADING),
            recent: self.played.len().saturating_sub(1),
            count: order.len(),
            mirrored: crate::sides::rtl(),
        };
        let by = shell.sort_spec().key;
        let focus = self
            .play
            .get_or_insert_with(|| cx.focus_handle().tab_stop(true).tab_index(0))
            .clone();
        let played = Rc::clone(&self.played);
        let zone = Rc::clone(&self.zone);
        let pixels = window.scale_factor();
        let render = cx.processor(
            move |shell: &mut Shell, (parts, plan): (Vec<(Part, Rect)>, Plan), _, cx| {
                shell
                    .with_pane(pane, |shell| {
                        parts_of(shell, &parts, plan, &played, &zone, &focus, by, pixels, cx)
                    })
                    .unwrap_or_default()
            },
        );
        let covers = covers(
            ("games", pane.0 as usize),
            spec,
            &self.handle,
            move |parts, plan, window, cx| render((parts, plan), window, cx),
        )
        .size_full();
        column
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(covers)
                    .child(zoom_wheel::overlay(Zoomed::View(pane), cx))
                    .child(crate::elements::scrollbar::vertical(
                        ("games-scrollbar", pane.0 as usize),
                        crate::elements::scrollbar::Scrolls::Offset(self.handle.base()),
                    )),
            )
            .children(popup)
            .into_any_element()
    }

    /// The covers that could not be read are asked for again too.
    fn refresh(&mut self, shell: &mut Shell, _cx: &mut Context<Shell>) {
        shell.game_art.ask_again();
    }

    fn scroll_to(&mut self, ix: usize) {
        self.zone.set(false);
        self.handle.bring(Part::Game(ix), Bring::Nearest);
    }

    fn scroll_to_middle(&mut self, ix: usize) {
        self.zone.set(false);
        self.handle.bring(Part::Game(ix), Bring::Middle);
    }

    /// While the strip or the recent row is in view, the first game, that
    /// far above it (`VERY_TOP` the very top).
    fn scroll_anchor(&self) -> Option<(usize, f32)> {
        let (plan, down) = (self.handle.plan(), self.handle.down());
        let ix = plan.anchor(down).map_or(0, |(ix, _)| ix);
        Some((ix, down - plan.rect(Part::Game(ix)).y))
    }

    fn restore_anchor(&mut self, (ix, within): (usize, f32)) {
        self.handle.restore(ix, within);
    }

    fn at_very_top(&self) -> bool {
        self.handle.down() < 1.
    }

    fn nav_delta(&self, nav: Nav, shell: &Shell) -> Option<isize> {
        delta(
            nav,
            shell.cursor_index(),
            shell.ui().list.sorted.len(),
            self.handle.plan().cols.max(1),
            self.handle.page(),
        )
    }

    /// The arrows go through the recent row as they go through the grid:
    /// up from its first row into it, down from it to the first row.
    fn nav(
        &mut self,
        nav: Nav,
        step: crate::list::Step,
        shell: &mut Shell,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> bool {
        if step != crate::list::Step::Select {
            self.zone.set(false);
            return false;
        }
        let recent = self.recent().to_vec();
        let cursor = shell.cursor_index();
        let count = shell.ui().list.sorted.len();
        let to_recent = |view: &mut Self,
                         shell: &mut Shell,
                         at: usize,
                         window: &mut Window,
                         cx: &mut Context<Shell>| {
            if let Some(ix) = shell.ui().list.index_of(recent[at]) {
                shell.cursor_to(ix as isize, step, window, cx);
                view.zone.set(true);
                view.handle.bring(Part::Recent(at), Bring::Nearest);
            }
            true
        };
        let at = cursor
            .and_then(|ix| shell.ui().list.sorted.get(ix).copied())
            .filter(|_| self.zone.get())
            .and_then(|id| recent.iter().position(|one| *one == id));
        if let Some(at) = at {
            return match in_recent(nav, at, recent.len()) {
                InRecent::To(at) => to_recent(self, shell, at, window, cx),
                InRecent::Grid(column) => {
                    let ix = column.min(count.saturating_sub(1));
                    shell.cursor_to(ix as isize, step, window, cx);
                    self.scroll_to(ix);
                    true
                }
                InRecent::Top => {
                    self.handle.go_to(0.);
                    cx.notify();
                    true
                }
                InRecent::Leaves => {
                    self.zone.set(false);
                    false
                }
            };
        }
        self.zone.set(false);
        let cols = self.handle.plan().cols.max(1);
        match (nav, cursor) {
            (Nav::Up, Some(ix)) if ix < cols && !recent.is_empty() => {
                to_recent(self, shell, ix.min(recent.len() - 1), window, cx)
            }
            _ => false,
        }
    }

    fn reset(&mut self) {
        self.zone.set(false);
        self.handle.go_to(0.);
    }
}

/// The parts of the view in sight, drawn.
#[allow(clippy::too_many_arguments)]
fn parts_of(
    shell: &mut Shell,
    parts: &[(Part, Rect)],
    plan: Plan,
    played: &[EntryId],
    zone: &Rc<Cell<bool>>,
    focus: &FocusHandle,
    by: SortKey,
    scale: f32,
    cx: &mut Context<Shell>,
) -> Vec<AnyElement> {
    let theme = cx.global::<Theme>().clone();
    let now = skwir_core::locale::now();
    let order = Arc::clone(&shell.ui().list.sorted);
    let grid = parts
        .iter()
        .filter(|(part, _)| matches!(part, Part::Game(_)))
        .count();
    let list = &mut shell.ui_mut().list;
    list.visible_items = grid.max(1);
    list.visible_rows = grid.div_ceil(plan.cols.max(1)).max(1);
    let app = Arc::clone(&shell.app);
    let ws = app.workspace.read();
    let Some(state) = ws.pane(shell.pane) else {
        return Vec::new();
    };
    // The cursor's game is lit once: in the row while the keys are there.
    let recent = played.get(1..).unwrap_or_default();
    let recent = &recent[..plan.recent.min(recent.len())];
    let in_row = state
        .selection
        .cursor
        .filter(|id| zone.get() && recent.contains(id));
    let mut shown: Vec<Option<Shown>> = parts
        .iter()
        .map(|(part, _)| {
            let (id, index) = match part {
                Part::Hero => (*played.first()?, None),
                Part::Recent(n) => (*recent.get(*n)?, None),
                Part::Game(ix) => (*order.get(*ix)?, Some(*ix)),
                Part::RecentHeading | Part::AllHeading => return None,
            };
            let game = Game::of(&state.entry(id)?.metadata)?;
            let mut look = shell.look(state, id, 96)?;
            let here = match part {
                Part::Recent(_) => in_row == Some(id),
                _ => in_row != Some(id),
            };
            if !here {
                (look.selected, look.cursor) = (false, false);
            }
            let index = index
                .or_else(|| shell.ui().list.index_of(id))
                .unwrap_or_default();
            Some(Shown { look, game, index })
        })
        .collect();
    drop(ws);
    let elements = parts
        .iter()
        .zip(&mut shown)
        .map(|((part, at), shown)| match (part, shown.take()) {
            (Part::RecentHeading, _) => heading(
                words!(
                    games_view_recent = "Recently played",
                    note = "A heading of the Games view, over a row of games."
                ),
                &theme,
            ),
            (Part::AllHeading, _) => heading(
                words!(
                    games_view_all = "All games",
                    note = "A heading of the Games view, over the grid of every game."
                ),
                &theme,
            ),
            (Part::Hero, Some(shown)) => hero(
                shell,
                &shown,
                *at,
                plan.narrow(),
                focus,
                &now,
                scale,
                &theme,
                cx,
            ),
            (Part::Recent(_), Some(shown)) => {
                tile(shell, shown, *at, true, by, &now, zone, scale, &theme, cx)
            }
            (Part::Game(_), Some(shown)) => {
                tile(shell, shown, *at, false, by, &now, zone, scale, &theme, cx)
            }
            // Gone between the order's reading and its own: a blank, so
            // that those after it keep their places.
            (_, None) => div().into_any_element(),
        })
        .collect();
    shell.icons.request(&app);
    let wake = shell.waker();
    shell.game_art.request(&app, &wake);
    elements
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn ids(count: u64) -> Vec<EntryId> {
        (0..count).map(EntryId::place).collect()
    }

    /// The strip and the recent row take the games played, latest first,
    /// whatever the order; one never played is in neither.
    #[test]
    fn the_games_played_last_come_first() {
        let order = ids(40);
        let when = |id: EntryId| {
            let at = order.iter().position(|one| *one == id)? as u64;
            at.is_multiple_of(2)
                .then(|| SystemTime::UNIX_EPOCH + Duration::from_secs(at * 60))
        };
        let played = played(&order, when);
        assert_eq!(played.len(), RECENT + 1);
        assert_eq!(played[0], order[38]);
        assert_eq!(played[1], order[36]);
        assert!(super::played(&order, |_| None).is_empty());
    }

    /// They are told anew once the listing, its order or the filter moved,
    /// never per frame.
    #[test]
    fn the_games_played_are_told_once_a_listing() {
        let order: Arc<[EntryId]> = ids(3).into();
        let told = Told {
            listing: (1, 7),
            order: Arc::clone(&order),
            whole: true,
        };
        assert!(told.stands((1, 7), &order, true));
        assert!(!told.stands((1, 8), &order, true));
        assert!(!told.stands((2, 7), &order, true));
        assert!(!told.stands((1, 7), &order, false));
        assert!(!told.stands((1, 7), &ids(3).into(), true));
    }

    /// Up and Down keep the column and end at the order's ends.
    #[test]
    fn keys_go_through_the_grid() {
        let to = |nav, from: usize| {
            let by = delta(nav, Some(from), 23, 5, 3).unwrap();
            (from as isize + by) as usize
        };
        assert_eq!(to(Nav::Down, 7), 12);
        assert_eq!(to(Nav::Up, 7), 2);
        assert_eq!(to(Nav::Down, 19), 22, "a shorter last row");
        assert_eq!(to(Nav::Up, 3), 0);
        assert_eq!(to(Nav::PageDown, 0), 15);
        assert_eq!(to(Nav::HalfPageDown, 0), 5);
        assert_eq!(delta(Nav::Down, None, 23, 5, 3), Some(1), "the first");
        assert_eq!(delta(Nav::Home, Some(3), 23, 5, 3), None);
    }

    /// In the recent row Left and Right stay in it, Down leaves it for
    /// the grid under it.
    #[test]
    fn keys_go_through_the_recent_row() {
        assert_eq!(in_recent(Nav::Left, 0, 4), InRecent::To(0));
        assert_eq!(in_recent(Nav::Right, 1, 4), InRecent::To(2));
        assert_eq!(in_recent(Nav::Right, 3, 4), InRecent::To(3));
        assert_eq!(in_recent(Nav::Down, 2, 4), InRecent::Grid(2));
        assert_eq!(in_recent(Nav::Up, 2, 4), InRecent::Top);
        assert_eq!(in_recent(Nav::End, 2, 4), InRecent::Leaves);
    }

    /// A cover says what the games are sorted by.
    #[test]
    fn a_cover_says_what_games_are_sorted_by() {
        let now = skwir_core::locale::now();
        let game = Game {
            played: Some(SystemTime::now()),
            time: Some(Duration::from_mins(725)),
            size: Some(1_500_000_000),
            ..Game::default()
        };
        assert_eq!(
            detail(&game, SortKey::Duration, &now).english(),
            "12\u{a0}h 5\u{a0}min"
        );
        assert_eq!(detail(&game, SortKey::Size, &now).english(), "1.5\u{a0}GB");
        assert!(
            detail(&game, SortKey::Name, &now)
                .english()
                .starts_with("Today ")
        );
        let new = Game::default();
        assert_eq!(
            detail(&new, SortKey::Name, &now).english(),
            "Not played yet"
        );
        assert_eq!(history(&new, &now), None);
        let history = history(&game, &now).unwrap().english();
        assert!(
            history.ends_with("Play time: 12\u{a0}h 5\u{a0}min"),
            "{history}"
        );
    }

    /// Every step of the zoom draws covers wider than the one before.
    #[test]
    fn the_zoom_sizes_the_covers() {
        let widths = crate::views::grid::ZOOMS.map(cover_width);
        assert!(widths.is_sorted_by(|a, b| a < b), "{widths:?}");
    }
}
