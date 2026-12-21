//! Tags in the window: the colors they wear, their chips, and the tag
//! editor (`ui.tags_prompt`, Ctrl+Shift+G).
//!
//! A tag wears the color the user chose for it (`tags.colors`, the tags
//! plugin's, read when the settings change), else the one its file gives
//! it (a Mac's Finder tags carry one: `keys::TAG_COLORS`), else the one
//! its name gives it (`skwir_core::metadata::tag_color`), so every view
//! agrees without storing anything of ours per file.
//!
//! The editor acts on the entries selected when it opened, whatever the
//! selection is by the time it applies. It reads their tags from the files
//! on a worker (`tags.selected`) and lists each tag with whether it is on
//! all of them, on some, or on none, then the tags the user has used,
//! most recent first. A click or Enter on a row turns a tag on for all,
//! off for all, and back to as it was on some; typed text filters the
//! rows and Enter on it gives the new tag. What applies is the difference
//! (`tags.edit`): each entry keeps the tags nobody touched, so a selection
//! of files tagged differently never gains the others' tags.

use crate::sides::Sides;
use crate::sizes::TextSizes;
use crate::sizes::sized;
use crate::theme::Chosen;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{
    AnyElement, Context, Div, Entity, FocusHandle, Subscription, Window, div, prelude::*, px,
};
use skwir_core::command::Outcome;
use skwir_core::metadata::{
    TAG_COLOR_SETTING, TAG_COLORS, TAG_PINNED_SETTING, same_tag, tag_color, tag_leaf, tag_lineage,
    tag_parent,
};
use skwir_core::op::EntryRef;
use skwir_core::tag_labels::{self, Drawn};
use skwir_core::words;
use skwir_core::words::{Name, Tag, Words};
use skwir_core::workspace::PaneId;

use crate::controls::{self, ButtonStyle};
use crate::elements::chips::{ChipStrip, Metrics};
use crate::elements::clip::clipped;
use crate::input::{InputEvent, TextInput};
use crate::keymap;
use crate::modal::{self, FocusReturn, Picker};
use crate::shell::Shell;
use crate::theme::Theme;

/// The colors the user chose, by tag in lowercase.
#[derive(Clone, Debug, Default)]
pub struct TagColors(HashMap<String, usize>);

impl TagColors {
    pub fn read(app: &skwir_core::App) -> Self {
        let table: toml::Table = app.settings.get(TAG_COLOR_SETTING).unwrap_or_default();
        TagColors(
            table
                .into_iter()
                .filter_map(|(tag, color)| {
                    let index = TAG_COLORS.iter().position(|c| Some(*c) == color.as_str())?;
                    Some((tag, index))
                })
                .collect(),
        )
    }

    /// The color `tag` wears, as an index into `Theme::tags`.
    pub fn of(&self, tag: &str) -> usize {
        self.of_or(tag, None)
    }

    /// The color `tag` wears where its file gives it `given`: the user's
    /// choice, else the file's, else the one the user chose for its
    /// nearest category, else its name's.
    pub fn of_or(&self, tag: &str, given: Option<usize>) -> usize {
        let chosen = |t: &str| self.0.get(&t.to_lowercase()).copied();
        chosen(tag)
            .or(given)
            .or_else(|| tag_lineage(tag).skip(1).find_map(chosen))
            .unwrap_or_else(|| tag_color(tag))
    }

    /// The color `tag` wears on a file that gives its tags `given`.
    pub fn of_given(&self, tag: &str, given: &[(String, usize)]) -> usize {
        let given = given
            .iter()
            .find(|(t, _)| same_tag(t, tag))
            .map(|(_, c)| *c);
        self.of_or(tag, given)
    }

    /// Whether the user chose `tag`'s color.
    fn chosen(&self, tag: &str) -> bool {
        self.0.contains_key(&tag.to_lowercase())
    }
}

/// The colors an entry's file gives its tags (`keys::TAG_COLORS`), as
/// indices into `Theme::tags`.
pub fn given_colors(e: &skwir_core::Entry) -> Vec<(String, usize)> {
    use skwir_core::Value;
    let Some(Value::List(pairs)) = e.metadata.value(skwir_core::entry::keys::TAG_COLORS) else {
        return Vec::new();
    };
    pairs
        .iter()
        .filter_map(|pair| {
            let Value::List(pair) = pair else { return None };
            let tag = pair.first()?.as_str()?;
            let color = pair.get(1)?.as_str()?;
            let index = TAG_COLORS.iter().position(|c| *c == color)?;
            Some((tag.to_owned(), index))
        })
        .collect()
}

/// Tags from the entry's `tags` metadata field (a list of text values).
pub fn tags_of(e: &skwir_core::Entry) -> Vec<String> {
    match e.metadata.value(skwir_core::entry::keys::TAGS) {
        Some(skwir_core::Value::List(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        Some(skwir_core::Value::Text(t)) => vec![t.to_string()],
        _ => Vec::new(),
    }
}

/// The tags the user pinned to the sidebar (`metadata::TAG_PINNED_SETTING`,
/// the tags plugin's), in its order, read when the settings change: they
/// come first wherever an entry's tags are drawn.
#[derive(Clone, Debug, Default)]
pub struct TagPins(Vec<String>);

impl TagPins {
    pub fn read(app: &skwir_core::App) -> Self {
        TagPins(
            app.settings
                .get::<Vec<String>>(TAG_PINNED_SETTING)
                .unwrap_or_default(),
        )
    }

    /// Where `tag` stands among the pins.
    fn rank(&self, tag: &str) -> Option<usize> {
        self.0.iter().position(|pin| same_tag(pin, tag))
    }
}

/// An entry's tags, each with the color it wears, in the order every view
/// draws them: those pinned first, as the sidebar has them, then by name,
/// so a tag stands in the same place on every row and tile. Those the
/// place shown says of every entry it lists (`left_out`: a tag's own,
/// `LocationProvider::tags_shown`) are left out: the place says them.
pub fn entry_tags(
    e: &skwir_core::Entry,
    colors: &TagColors,
    pins: &TagPins,
    left_out: &[String],
) -> Vec<(String, usize)> {
    let tags = tags_of(e)
        .into_iter()
        .filter(|t| !left_out.iter().any(|out| same_tag(out, t)))
        .collect();
    ordered(tags, &given_colors(e), colors, pins)
}

/// `tags`, each with the color it wears (`given` by its file, else
/// `colors`), in the order every view draws them (`entry_tags`).
pub fn ordered(
    tags: Vec<String>,
    given: &[(String, usize)],
    colors: &TagColors,
    pins: &TagPins,
) -> Vec<(String, usize)> {
    let mut tags: Vec<(String, usize)> = tags
        .into_iter()
        .map(|t| {
            let color = colors.of_given(&t, given);
            (t, color)
        })
        .collect();
    tags.sort_by_cached_key(|(t, _)| {
        (
            pins.rank(t).unwrap_or(usize::MAX),
            skwir_core::collate::sort_key(std::ffi::OsStr::new(t)),
        )
    });
    tags
}

/// Whether `tag` is named after the color it wears (`Red` in red, as a
/// Mac's first tags are): its dot says all a chip would, so it is drawn as
/// a dot, never as a chip saying "Red".
pub fn named_after_its_color(tag: &str, color: usize) -> bool {
    TAG_COLORS
        .get(color)
        .is_some_and(|name| same_tag(name, tag_leaf(tag)))
}

/// A chip's height: rows of chips are one chip tall (the list's wrap).
/// Its name is the body text, as the sidebar's places are (ADR-117: a
/// chip is clicked, read and acted on).
pub const CHIP_HEIGHT: f32 = 20.;

/// A tag as a chip, in its color: its dot, then its own name (`Paris`
/// for `Places/France/Paris`) or its label, as `name` says
/// (`tag_labels::drawn_among`), as a row has room for.
pub fn chip(name: &Drawn, color: usize, theme: &Theme) -> Div {
    named(chip_frame(color, theme), name)
}

/// `el` with a tag's name after what it holds: its label and, dimmed after
/// it, the tag, where both are shown (ADR-175).
fn named(el: Div, name: &Drawn) -> Div {
    el.child(name.name.clone())
        .when_some(name.beside.clone(), |d, tag| {
            d.child(div().margin_start(px(5.)).opacity(0.6).child(tag))
        })
}

/// A tag's whole name, as pointing at it says it: after its label, where
/// it has one.
pub fn whole(tag: &str) -> String {
    match tag_labels::label(tag) {
        Some(label) => format!("{label} · {tag}"),
        None => tag.to_owned(),
    }
}

/// A tag as a chip with its categories before its name, dimmed, where
/// there is room for them (Properties); one with a label, with both.
pub fn chip_in_full(tag: &str, color: usize, theme: &Theme) -> Div {
    let frame = chip_frame(color, theme);
    if let Some(label) = tag_labels::label(tag) {
        // The one shown everywhere first.
        let (name, beside) = match tag_labels::in_full(tag) {
            shown if shown == tag => (shown, label),
            shown => (shown, tag.to_owned()),
        };
        return named(
            frame,
            &Drawn {
                name,
                beside: Some(beside),
            },
        );
    }
    match tag_parent(tag) {
        Some(categories) => frame
            .child(
                div()
                    .opacity(0.6)
                    .child(format!("{}/", tag_labels::in_full(categories))),
            )
            .child(tag_leaf(tag).to_owned()),
        None => frame.child(tag.to_owned()),
    }
}

/// A chip's tint and its dot: what it is when there is no room for its
/// name (`strip`).
fn chip_frame(color: usize, theme: &Theme) -> Div {
    div()
        .flex_none()
        .h(sized(CHIP_HEIGHT))
        .flex()
        .items_center()
        .whitespace_nowrap()
        .pad_start(sized(6.))
        .pad_end(sized(7.))
        .rounded_sm()
        .text_body()
        .bg(theme.tag_fill(color))
        .child(dot(color, theme).size(px(8.)).margin_end(px(5.)))
}

/// A tag's place in the sidebar: the views' chip (its dot, its tint, its
/// corners) at the sidebar's text size, a target for the pointer. One its
/// owner suggests rather than one kept (`Place::suggested`) has its dot
/// without the tint: an outline is a narrowing to the files without a
/// tag (`toolbar::Tint`), never a fainter tag.
pub fn place_chip(color: usize, kept: bool, theme: &Theme) -> Div {
    div()
        .flex_none()
        .h(sized(PLACE_CHIP_HEIGHT))
        .flex()
        .items_center()
        .whitespace_nowrap()
        .pad_start(sized(7.))
        .pad_end(sized(8.))
        .rounded_sm()
        .text_body()
        .when(kept, |d| d.bg(theme.tag_fill(color)))
        .child(dot(color, theme).size(px(8.)).margin_end(px(6.)))
}

/// A tag's place's height in the sidebar.
pub const PLACE_CHIP_HEIGHT: f32 = 22.;

/// How many tags a line left out, as a chip without a color.
pub fn more_chip(n: usize, color: gpui::Hsla) -> Div {
    div()
        .flex_none()
        .h(sized(CHIP_HEIGHT))
        .flex()
        .items_center()
        .whitespace_nowrap()
        .px(sized(3.))
        .text_body()
        .text_color(color)
        .child(more_said(n))
}

/// How many tags a line left out, as its chip says it: `+3`.
fn more_said(n: usize) -> String {
    words!(
        tag_editor_more = "+{ $count }",
        count = n,
        note = "A chip at the end of a row's tags: how many more tags it has than the row has room for."
    )
    .say()
}

/// Where a strip of tags is drawn (`strip`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StripOn {
    /// On a row of text (a list row, a card, a column, a header), in the
    /// selection's colors when `selected`: chips tinted with their colors
    /// and plain dots.
    Row { selected: bool },
    /// Over the top edge of a picture `zoom` px (a tile's): opaque chips
    /// and dots ringed with the background, which read on any picture;
    /// names from `NAMED_FROM` up, which leaves a small tile's picture
    /// to itself.
    Picture { zoom: f32 },
}

/// The smallest tile whose tags say their names: below it, dots.
pub const NAMED_FROM: f32 = 128.;

/// What a tag's chip or dot answers where it is drawn, given it and its
/// tag (`Shell::tag_act`): pressed, its menu; in the preview, a click
/// opens the tag.
pub type TagAct = std::rc::Rc<dyn Fn(gpui::Stateful<Div>, &str) -> gpui::Stateful<Div>>;

/// An entry's tags as a strip that gives way in steps
/// (`elements::chips`): every tag a chip, then the first ones chips and
/// the rest dots, dots only, then fewer dots and "+N". A tag named after
/// its color is a dot at every step. Each says its whole name, its
/// categories included, when pointed at: a dot, and a chip whose name is
/// a category's.
pub fn strip(tags: &[(String, usize)], on: StripOn, theme: &Theme) -> ChipStrip {
    strip_acting(tags, on, theme, None)
}

/// `strip`, each chip and dot answering as `act` says.
pub fn strip_acting(
    tags: &[(String, usize)],
    on: StripOn,
    theme: &Theme,
    act: Option<TagAct>,
) -> ChipStrip {
    let (text, muted) = match on {
        StripOn::Row { selected: true } => (theme.selection_text, theme.selection_text),
        _ => (theme.text, theme.text_muted),
    };
    let metrics = match on {
        StripOn::Row { .. } => Metrics {
            height: CHIP_HEIGHT,
            gap: 4.,
            dot: 8.,
            dot_step: 11.,
            max_dots: 5,
            whole: true,
            center: false,
        },
        StripOn::Picture { zoom } => {
            // Dots growing slower than the picture, like the link's badge.
            let side = (zoom * 0.04 + 7.).round().clamp(10., 16.);
            Metrics {
                height: picture_chip_height(zoom),
                gap: 3.,
                dot: side,
                // Each overlaps the one before it by a third.
                dot_step: (side * 2. / 3.).round(),
                max_dots: 3,
                whole: zoom >= NAMED_FROM,
                center: false,
            }
        }
    };
    // Built when the strip asks: only what its width may draw.
    let items: std::rc::Rc<[(String, usize)]> = tags.into();
    let raw: Vec<&str> = tags.iter().map(|(tag, _)| tag.as_str()).collect();
    let count = items.len();
    let named_as = |names: Vec<Drawn>| {
        let (items, theme, act) = (std::rc::Rc::clone(&items), theme.clone(), act.clone());
        let item: crate::elements::chips::Item = Box::new(move |i: usize| {
            let (tag, color) = &items[i];
            let el = if named_after_its_color(tag, *color) {
                strip_dot(i, tag, *color, on, metrics.dot, &theme)
            } else {
                let chip = match on {
                    StripOn::Row { .. } => chip(&names[i], *color, &theme).text_color(text),
                    StripOn::Picture { zoom } => picture_chip(&names[i], *color, zoom, &theme),
                };
                let el = chip.id(("tag-chip", i));
                // What it does not say of its tag.
                if names[i].name == *tag {
                    el
                } else {
                    let tip: gpui::SharedString = whole(tag).into();
                    el.tooltip(move |_, cx| crate::toolbar::tooltip(tip.clone(), cx))
                }
            };
            match &act {
                Some(act) => act(el, tag).into_any_element(),
                None => el.into_any_element(),
            }
        });
        item
    };
    let whole = named_as(tag_labels::drawn_among(&raw));
    // The tag beside a label gives way before the label does.
    let shorter = tag_labels::drawn_shorter(&raw).map(named_as);
    let dot = {
        let (items, theme) = (std::rc::Rc::clone(&items), theme.clone());
        Box::new(move |i: usize| {
            let (tag, color) = &items[i];
            let el = strip_dot(i, tag, *color, on, metrics.dot, &theme);
            match &act {
                Some(act) => act(el, tag).into_any_element(),
                None => el.into_any_element(),
            }
        })
    };
    let theme_more = theme.clone();
    let more = Box::new(move |left: std::ops::Range<usize>| {
        // Joined as the reader's language joins a list, each named as its
        // chip names it.
        let tip: gpui::SharedString = words!(
            tags_strip_more_named = "{ $tags }",
            tags = words::List::and(items[left.clone()].iter().map(|(t, _)| self::whole(t))),
            note = "The tooltip of the chip that counts the tags a strip has no room for: their names, joined (print, Paris and work)."
        )
        .say()
        .into();
        let n = left.len();
        match on {
            StripOn::Row { .. } => more_chip(n, muted),
            // As its chips are written; beside dots, at least as tall.
            StripOn::Picture { zoom } => picture_text(
                div()
                    .flex_none()
                    .min_h(px(metrics.dot))
                    .flex()
                    .items_center()
                    .px(sized(3.))
                    .rounded_sm()
                    .bg(theme_more.bg)
                    .text_color(theme_more.text_muted)
                    .line_height(gpui::relative(1.2))
                    .whitespace_nowrap(),
                zoom,
            )
            .child(more_said(n)),
        }
        .id("tag-more")
        .tooltip(move |_, cx| crate::toolbar::tooltip(tip.clone(), cx))
        .into_any_element()
    });
    ChipStrip::new(count, whole, dot, more, metrics).or_shorter(shorter)
}

/// A chip's height over a picture `zoom` px: smaller than a row's on the
/// default tile, its name Small; a row's on the large ones.
fn picture_chip_height(zoom: f32) -> f32 {
    if large_picture(zoom) {
        CHIP_HEIGHT
    } else {
        18.
    }
}

/// Whether a picture of `zoom` is large enough for its tags to be written
/// as a row's, at the body size, rather than at Small.
fn large_picture(zoom: f32) -> bool {
    zoom >= 192.
}

/// `el` written as the tags over a picture of `zoom` are: Small, the
/// body size on the large ones.
fn picture_text(el: Div, zoom: f32) -> Div {
    if large_picture(zoom) {
        el.text_body()
    } else {
        el.text_small()
    }
}

/// A tag's chip over a picture: opaque (`Theme::tag_solid`), ringed with
/// the background, so it reads on any picture.
fn picture_chip(name: &Drawn, color: usize, zoom: f32, theme: &Theme) -> Div {
    let frame = div()
        .flex_none()
        // As tall as its text needs, which grows with it.
        .h(sized(picture_chip_height(zoom)))
        .flex()
        .items_center()
        .whitespace_nowrap()
        .pad_start(sized(4.))
        .pad_end(sized(5.))
        .rounded_sm()
        .border_1()
        .border_color(theme.bg)
        .bg(theme.tag_solid(color))
        .text_color(theme.text)
        .map(|d| picture_text(d, zoom))
        .child(dot(color, theme).size(px(6.)).margin_end(px(3.)));
    named(frame, name)
}

/// Tag `i` of a strip as a dot of `side` px, saying its whole name when
/// pointed at; over a picture, ringed so dots part on any picture.
fn strip_dot(
    i: usize,
    tag: &str,
    color: usize,
    on: StripOn,
    side: f32,
    theme: &Theme,
) -> gpui::Stateful<Div> {
    let tip: gpui::SharedString = whole(tag).into();
    dot(color, theme)
        .id(("tag-dot", i))
        .size(px(side))
        .when(matches!(on, StripOn::Picture { .. }), |d| {
            d.border_2().border_color(theme.bg)
        })
        .tooltip(move |_, cx| crate::toolbar::tooltip(tip.clone(), cx))
}

impl Shell {
    /// What a tag's chip or dot answers on an entry of `pane` (`at`, when
    /// it is one of the pane's: a row, a tile, a card) or on the file the
    /// preview shows: a right press opens the tag's menu, the entry
    /// selected first as a row's right press does; with `opens`, a click
    /// opens the tag (`tags.open`).
    pub fn tag_act(
        pane: PaneId,
        at: Option<skwir_core::EntryId>,
        opens: bool,
        cx: &mut Context<Shell>,
    ) -> TagAct {
        let shell = cx.weak_entity();
        std::rc::Rc::new(move |el, tag| {
            let pressed = (shell.clone(), tag.to_owned());
            let el = el.on_mouse_down(
                gpui::MouseButton::Right,
                move |ev: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let (shell, tag) = &pressed;
                    let _ = shell.update(cx, |this, cx| {
                        this.open_chip_menu(pane, at, tag, ev.position, window, cx);
                    });
                },
            );
            if !opens {
                return el;
            }
            let (shell, tag) = (shell.clone(), tag.to_owned());
            el.cursor_pointer().on_click(move |_, window, cx| {
                cx.stop_propagation();
                let _ = shell.update(cx, |this, cx| {
                    this.run(
                        "tags.open",
                        serde_json::json!({ "tag": tag, "pane": pane }),
                        window,
                        cx,
                    );
                });
            })
        })
    }

    /// The menu of `tag`, pressed on an entry of `pane` (`at`) or on the
    /// file the preview shows: the entry is selected first unless it is
    /// (its row's right press does the same), and the menu acts on the
    /// selection.
    pub fn open_chip_menu(
        &mut self,
        pane: PaneId,
        at: Option<skwir_core::EntryId>,
        tag: &str,
        position: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_pane(pane, cx);
        if let Some(id) = at {
            window.focus(&self.ui().focus, cx);
            // Gone since it was drawn: the press is on nothing.
            if self.ui().list.index_of(id).is_none() {
                return;
            }
            let selected = {
                let ws = self.app.workspace.read();
                ws.pane(pane).is_some_and(|p| p.selection.contains(id))
            };
            if !selected {
                self.select_ids(vec![id], "replace", window, cx);
            }
        }
        self.open_tag_menu(tag, true, position, window, cx);
        cx.notify();
    }
}

/// A tag's dot, in its color.
pub(crate) fn dot(color: usize, theme: &Theme) -> Div {
    div()
        .flex_none()
        .size(px(10.))
        .rounded_full()
        .bg(theme.tag(color))
}

/// Star `n` of five for a rating in half stars: filled, half, or empty.
pub fn star(n: u64, rating: u64, size: f32, theme: &Theme) -> gpui::Svg {
    let (icon, color) = if rating >= n * 2 {
        ("star-filled", theme.rating)
    } else if rating + 1 == n * 2 {
        ("star-half", theme.rating)
    } else {
        ("star", theme.border)
    };
    controls::glyph(icon, color, size)
}

/// A rating as five stars.
pub fn stars(rating: u64, size: f32, theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(1.))
        .children((1..=5).map(|n| star(n, rating, size, theme)))
}

/// A rating in half stars, in words: "4 stars", "3½ stars".
pub fn stars_said(rating: u64) -> Words {
    words!(
        tag_editor_stars = "{ $halves ->
            [1] ½ star
            [3] 1½ stars
            [5] 2½ stars
            [7] 3½ stars
            [9] 4½ stars
           *[other] { $stars ->
                [one] { $stars } star
               *[other] { $stars } stars
            }
        }",
        halves = rating,
        stars = rating / 2,
        note = "A file's rating, of five stars: halves is the rating in half stars (0 to 10), stars the whole stars (halves / 2), which choose their words where the rating is whole (0 stars, 1 star, 4 stars)."
    )
}

impl Shell {
    /// The place `location` of the sidebar pointed at (`hovered`) or left:
    /// the files that have the tags it says of what it lists are ringed
    /// while it is (`ring_of`). Left, it lets go only of its own ring: the
    /// next place may be pointed at first.
    pub fn ring_tags_of(
        &mut self,
        location: &skwir_core::Location,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        let ringed = if hovered {
            let tags = self.app.tags_shown(location);
            (!tags.is_empty()).then(|| (location.clone(), tags))
        } else if self.ringed.as_ref().is_some_and(|(at, _)| at == location) {
            None
        } else {
            return;
        };
        if self.ringed != ringed {
            self.ringed = ringed;
            cx.notify();
        }
    }

    /// The color of the ring around entry `e` while a place of the sidebar
    /// is pointed at whose tags it has, or a tag within them; `None`
    /// otherwise, and while the sidebar is not drawn (the window too
    /// narrow for it).
    pub fn ring_of(&self, e: &skwir_core::Entry) -> Option<usize> {
        if self.sidebar_drawn <= 0. {
            return None;
        }
        let (_, tags) = self.ringed.as_ref()?;
        let have = tags_of(e);
        let ring = tags.iter().find(|tag| {
            have.iter()
                .any(|t| skwir_core::metadata::tag_within(t, tag))
        })?;
        Some(self.tag_colors.of(ring))
    }
}

/// What a screen reader hears of an entry besides its name: its tags, as
/// their chips name them, and its stars ("Tagged print and Paris; 4
/// stars"), where they begin what it hears. `None` with neither.
pub fn said(tags: &[(String, usize)], rating: Option<u64>) -> Option<String> {
    said_words(tags, rating).map(|said| said.heading().say())
}

/// What `said` says, as words said inside a sentence or a list ("cut and
/// tagged print"): its tags joined as the reader's language joins a list.
pub fn said_words(tags: &[(String, usize)], rating: Option<u64>) -> Option<Words> {
    let names: Option<words::Arg> = (!tags.is_empty())
        .then(|| words::List::and(tags.iter().map(|(tag, _)| Tag::bare(tag.as_str()))).into());
    let stars = rating.filter(|stars| *stars > 0).map(stars_said);
    Some(match (names, stars) {
        (Some(tags), None) => words!(
            tag_editor_said_tagged = "tagged { $tags }",
            tags = tags,
            note = "What a screen reader hears of a file after its name, among what marks it (cut and tagged print): its tags, by their own names (print and Paris). Begun in lower case: what begins what is heard is cased in code."
        ),
        (None, Some(stars)) => stars,
        (Some(tags), Some(stars)) => words!(
            tag_editor_said_tagged_rated = "tagged { $tags }; { $stars }",
            tags = tags,
            stars = stars,
            note = "What a screen reader hears of a file after its name, among what marks it: its tags, by their own names (print and Paris), then its rating (4 stars). Begun in lower case: what begins what is heard is cased in code."
        ),
        (None, None) => return None,
    })
}

/// Where a tag is, or will be, among the entries edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    All,
    Some,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagRow {
    pub name: String,
    /// On how many entries it was when the editor opened.
    pub count: usize,
    pub mark: Mark,
    /// The color a file gives it (a Finder tag's).
    pub given: Option<usize>,
    /// What the user's dictionaries call it (ADR-175): what it is found by
    /// as well, and never what is given.
    pub label: Option<String>,
}

impl TagRow {
    fn was(&self, items: usize) -> Mark {
        match self.count {
            0 => Mark::None,
            n if n >= items => Mark::All,
            _ => Mark::Some,
        }
    }

    /// A click: on for all, off for all, then back to some if it was.
    fn toggle(&mut self, items: usize) {
        self.mark = match (self.mark, self.was(items)) {
            (Mark::All, _) => Mark::None,
            (Mark::None, Mark::Some) => Mark::Some,
            (Mark::None | Mark::Some, _) => Mark::All,
        };
    }
}

/// A row of the list shown: a tag, or giving the tags typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    Row(usize),
    New(Vec<String>),
}

/// The rows matching `query` (every row when it is empty), a tag spelled
/// as typed first, then those whose label is what was typed; before them,
/// giving what was typed when some of it is no row yet; after them when a
/// label is what was typed, so that Enter takes the tag it is of, never a
/// new one named as its label (ADR-175).
pub fn shown(rows: &[TagRow], query: &str) -> Vec<Shown> {
    // `Places/` asks what is in the category: nothing to add yet.
    let typed = if query
        .trim_end()
        .ends_with(skwir_core::metadata::TAG_SEPARATOR)
    {
        Vec::new()
    } else {
        split(query)
    };
    let needle = query.trim().to_lowercase();
    let mut out = Vec::new();
    let new: Vec<String> = typed
        .iter()
        .filter(|t| !rows.iter().any(|r| same_tag(&r.name, t)))
        .cloned()
        .collect();
    let labels = |i: usize, by: fn(&str, &str) -> bool| {
        rows[i]
            .label
            .as_ref()
            .is_some_and(|label| by(&label.to_lowercase(), &needle))
    };
    let called = !needle.is_empty() && (0..rows.len()).any(|i| labels(i, |l, n| l == n));
    let new = (!new.is_empty()).then_some(Shown::New(new));
    if !called {
        out.extend(new.clone());
    }
    let mut matching: Vec<usize> = (0..rows.len())
        .filter(|&i| {
            needle.is_empty()
                || rows[i].name.to_lowercase().contains(&needle)
                || labels(i, |l, n| l.contains(n))
        })
        .collect();
    if called {
        // In their order otherwise.
        matching.sort_by_key(|&i| !labels(i, |l, n| l == n));
    }
    // The tag typed exactly comes first, for Enter.
    if let Some(at) = matching
        .iter()
        .position(|&i| same_tag(&rows[i].name, query.trim()))
    {
        let exact = matching.remove(at);
        matching.insert(0, exact);
    }
    out.extend(matching.into_iter().map(Shown::Row));
    if called {
        out.extend(new);
    }
    out
}

/// Tags typed, separated by commas, each made one (`Places / France` is
/// `Places/France`).
fn split(text: &str) -> Vec<String> {
    skwir_core::notes::parse_tags(text)
}

/// A tag of a field (a category holding one tag at a time, `fields`)
/// given: the field's other values are taken, as the edit will.
fn choose_one(rows: &mut [TagRow], picked: usize, fields: &[String]) {
    use skwir_core::metadata::exclusive_category;
    let Some(row) = rows.get(picked).filter(|r| r.mark == Mark::All) else {
        return;
    };
    let Some(field) = exclusive_category(&row.name, fields).map(str::to_owned) else {
        return;
    };
    for (i, other) in rows.iter_mut().enumerate() {
        if i != picked
            && exclusive_category(&other.name, fields).is_some_and(|f| same_tag(f, &field))
        {
            other.mark = Mark::None;
        }
    }
}

/// What to give every entry and what to take from every entry: the rows
/// whose mark moved.
pub fn changes(rows: &[TagRow], items: usize) -> (Vec<String>, Vec<String>) {
    let mut add = Vec::new();
    let mut remove = Vec::new();
    for row in rows.iter().filter(|r| r.mark != r.was(items)) {
        match row.mark {
            Mark::All => add.push(row.name.clone()),
            Mark::None => remove.push(row.name.clone()),
            Mark::Some => {}
        }
    }
    (add, remove)
}

/// What `tags.selected` answers.
#[derive(Debug, Default, serde::Deserialize)]
struct Selected {
    items: usize,
    tags: Vec<Counted>,
    known: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
struct Counted {
    name: String,
    count: usize,
    #[serde(default)]
    color: Option<String>,
}

/// A tag as `same_tag` compares it: its case folded.
fn folded(tag: &str) -> String {
    tag.chars().flat_map(char::to_lowercase).collect()
}

/// The rows the editor opens with: the entries' tags, then the ones the
/// user has used, each once, whatever its case: told by a set, not by
/// comparing each with every row before it (thousands of tags known).
fn rows_of(selected: Selected) -> Vec<TagRow> {
    let items = selected.items;
    let mut rows: Vec<TagRow> = selected
        .tags
        .into_iter()
        .map(|t| TagRow {
            mark: if t.count >= items {
                Mark::All
            } else {
                Mark::Some
            },
            given: t
                .color
                .as_deref()
                .and_then(|c| TAG_COLORS.iter().position(|x| *x == c)),
            label: tag_labels::label(&t.name),
            name: t.name,
            count: t.count,
        })
        .collect();
    let mut listed: std::collections::HashSet<String> =
        rows.iter().map(|r| folded(&r.name)).collect();
    for name in selected.known {
        if listed.insert(folded(&name)) {
            rows.push(TagRow {
                label: tag_labels::label(&name),
                name,
                count: 0,
                mark: Mark::None,
                given: None,
            });
        }
    }
    rows
}

pub struct TagEditor {
    pub input: Entity<TextInput>,
    /// The entries edited, as they were selected when it opened.
    entries: Vec<EntryRef>,
    pane: PaneId,
    title: Words,
    items: usize,
    rows: Vec<TagRow>,
    /// The tags arrived from the files.
    loaded: bool,
    shown: Vec<Shown>,
    /// The query `shown` was computed for.
    query: Option<String>,
    picker: Picker,
    /// The row whose colors are open.
    colors_of: Option<usize>,
    request: u64,
    apply_focus: FocusHandle,
    cancel_focus: FocusHandle,
    back: FocusReturn,
    _sub: Subscription,
}

impl TagEditor {
    /// What Tab walks: the field, Cancel, Apply (`Shell::walk_dialog`).
    pub(crate) fn walk(&self, cx: &gpui::App) -> Vec<FocusHandle> {
        use gpui::Focusable as _;
        vec![
            self.input.read(cx).focus_handle(cx),
            self.cancel_focus.clone(),
            self.apply_focus.clone(),
        ]
    }
}

impl Shell {
    /// `ui.tags_prompt { entries?, text? }`: edit the tags of `entries`
    /// (Properties names the entry it shows), or of what is selected, `text`
    /// typed already (`Status/`: a field's values).
    pub fn open_tag_editor(
        &mut self,
        entries: Option<Vec<EntryRef>>,
        text: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        static REQUESTS: AtomicU64 = AtomicU64::new(0);
        if self.app.commands.get("tags.selected").is_none() {
            self.set_status(
                words!(
                    tag_editor_tags_off = "tags are off: turn the Tags plugin on in Settings",
                    note = "Said when the tag editor is asked for while the Tags plugin is off."
                ),
                true,
                cx,
            );
            return;
        }
        let pane = self.pane;
        let entries = entries.unwrap_or_else(|| self.app.selected_refs(pane));
        if entries.is_empty() {
            return;
        }
        let title = words!(
            tag_editor_title = "{ $count ->
                [1] Tags of { $name }
               *[other] Tags of { $count } items
            }",
            count = entries.len(),
            name = Name::of(&entries[0].path),
            note = "The tag editor's title: the file whose tags it edits, or how many."
        );
        let back = FocusReturn::capture(window, cx);
        let placeholder = words!(
            tag_editor_placeholder = "Filter, or type a new tag",
            note =
                "The tag editor's empty field: typing filters the tags listed, or names a new one."
        );
        let input = cx.new(|cx| TextInput::new(placeholder, cx));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Submit => this.tag_editor_enter(window, cx),
                InputEvent::Cancel => this.close_tag_editor(window, cx),
                InputEvent::Changed => {
                    if let Some(e) = &mut this.tag_editor {
                        e.colors_of = None;
                    }
                    cx.notify();
                }
            },
        );
        input.update(cx, |i, cx| {
            // A command's (`ui.tags_prompt`'s), held as a paste would be.
            if let Some(text) = text {
                i.set_text(crate::input::held(text), cx);
            }
            i.focus(window, cx);
        });
        let request = REQUESTS.fetch_add(1, Ordering::Relaxed);
        let items = entries.len();
        self.tag_editor = Some(TagEditor {
            input,
            entries: entries.clone(),
            pane,
            title,
            items,
            rows: Vec::new(),
            loaded: false,
            shown: Vec::new(),
            query: None,
            picker: Picker::default(),
            colors_of: None,
            request,
            apply_focus: cx.focus_handle(),
            cancel_focus: cx.focus_handle(),
            back,
            _sub: sub,
        });
        let app = std::sync::Arc::clone(&self.app);
        // The files' notes are read where they are (ADR-077), at the
        // first one's path, a link followed (a reference names a link as
        // itself).
        let reads = skwir_core::fs::reach::Reads::first(entries.iter().map(|e| &e.path));
        self.off_thread(
            reads,
            "tags-selected",
            move || {
                app.dispatch(&skwir_core::command::Invocation::with_args(
                    "tags.selected",
                    &serde_json::json!({ "entries": entries }),
                ))
            },
            move |this, result, window, cx| {
                if this
                    .tag_editor
                    .as_ref()
                    .is_none_or(|e| e.request != request)
                {
                    return;
                }
                let selected = match result {
                    Ok(Outcome::Value(value)) => {
                        serde_json::from_value::<Selected>(value).map_err(|e| {
                            anyhow::Error::from(e).context(words!(
                                tag_editor_unreadable = "unreadable tags",
                                note = "Why the tag editor closed: the tags read from the files came in a form it could not read. Followed by why."
                            ))
                        })
                    }
                    Ok(_) => Err(words!(
                        tag_editor_no_tags = "no tags",
                        note = "Why the tag editor closed: reading the files' tags gave no answer."
                    )
                    .into()),
                    Err(e) => Err(e),
                };
                match selected {
                    Ok(selected) => {
                        if let Some(e) = &mut this.tag_editor {
                            e.items = selected.items.max(1);
                            e.rows = rows_of(selected);
                            e.loaded = true;
                            e.query = None;
                        }
                    }
                    Err(error) => {
                        this.close_tag_editor(window, cx);
                        this.report_error(error, cx);
                    }
                }
                cx.notify();
            },
            window,
            cx,
        );
        cx.notify();
    }

    pub fn close_tag_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.tag_editor.take() {
            editor.back.restore(window, &self.ui().focus, cx);
        }
        cx.notify();
    }

    /// `ui.tag_editor_move`.
    pub fn tag_editor_move(&mut self, mv: crate::modal::ListMove, cx: &mut Context<Self>) {
        self.tag_editor_refilter(cx);
        if let Some(e) = &mut self.tag_editor {
            e.picker.go(mv, e.shown.len());
            cx.notify();
        }
    }

    /// Enter in the field: with text, give or toggle what is highlighted;
    /// without, apply.
    fn tag_editor_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tag_editor_refilter(cx);
        let typed = self
            .tag_editor
            .as_ref()
            .is_some_and(|e| !e.input.read(cx).text().trim().is_empty());
        if typed {
            let highlighted = self
                .tag_editor
                .as_ref()
                .and_then(|e| e.shown.get(e.picker.highlighted).cloned());
            if let Some(shown) = highlighted {
                self.tag_editor_pick(&shown, cx);
            }
            if let Some(e) = &self.tag_editor {
                e.input.update(cx, |i, cx| i.set_text("", cx));
            }
        } else {
            self.tag_editor_apply(window, cx);
        }
    }

    /// A row chosen: toggle a tag, or give the new ones on every entry.
    fn tag_editor_pick(&mut self, shown: &Shown, cx: &mut Context<Self>) {
        let Some(e) = &mut self.tag_editor else {
            return;
        };
        if !e.loaded {
            return;
        }
        let fields = self.tag_fields.clone();
        match shown {
            Shown::Row(i) => {
                let items = e.items;
                if let Some(row) = e.rows.get_mut(*i) {
                    row.toggle(items);
                }
                choose_one(&mut e.rows, *i, &fields);
            }
            Shown::New(tags) => {
                // After the entries' own tags, before those only used.
                let at = e
                    .rows
                    .iter()
                    .position(|r| r.count == 0 && r.mark == Mark::None);
                let at = at.unwrap_or(e.rows.len());
                for (n, tag) in tags.iter().enumerate() {
                    e.rows.insert(
                        at + n,
                        TagRow {
                            label: tag_labels::label(tag),
                            name: tag.clone(),
                            count: 0,
                            mark: Mark::All,
                            given: None,
                        },
                    );
                    choose_one(&mut e.rows, at + n, &fields);
                }
            }
        }
        e.query = None;
        cx.notify();
    }

    /// `ui.tag_editor_apply`: give what was turned on, take what was
    /// turned off, as one plan; the text still in the field is given too.
    pub fn tag_editor_apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tag_editor_refilter(cx);
        let pending = self.tag_editor.as_ref().and_then(|e| {
            let text = e.input.read(cx).text().to_owned();
            (!text.trim().is_empty()).then(|| e.shown.first().cloned())?
        });
        if let Some(Shown::New(tags)) = pending {
            self.tag_editor_pick(&Shown::New(tags), cx);
        }
        let Some(editor) = self.tag_editor.as_ref().filter(|e| e.loaded) else {
            return;
        };
        let (add, remove) = changes(&editor.rows, editor.items);
        let (entries, pane) = (editor.entries.clone(), editor.pane);
        self.close_tag_editor(window, cx);
        if add.is_empty() && remove.is_empty() {
            return;
        }
        self.run(
            "tags.edit",
            serde_json::json!({ "add": add, "remove": remove, "entries": entries, "pane": pane }),
            window,
            cx,
        );
    }

    fn tag_editor_refilter(&mut self, cx: &mut Context<Self>) {
        let Some(e) = &mut self.tag_editor else {
            return;
        };
        let q = e.input.read(cx).text().to_owned();
        if e.query.as_deref() == Some(q.as_str()) {
            return;
        }
        e.shown = shown(&e.rows, &q);
        e.picker = Picker::default();
        e.query = Some(q);
    }
}

/// The check box of a mark: ticked, a dash for some, empty. On a row
/// that is chosen (`chosen`) it is drawn in the selection's own colors,
/// its fill `selection_text` and its tick the selection's ground: the
/// accent may be the selection's color (a desktop's), where a box of it
/// would not show.
fn mark_box(mark: Mark, chosen: bool, theme: &Theme) -> Div {
    let filled = mark != Mark::None;
    let (fill, on_fill, empty) = if chosen {
        (
            theme.selection_text,
            theme.selection_bg,
            theme.selection_text,
        )
    } else {
        (theme.accent, theme.on_accent, theme.text_muted)
    };
    div()
        .flex_none()
        .size(px(16.))
        .rounded_sm()
        .border_1()
        .border_color(if filled { fill } else { empty })
        .when(filled, |d| d.bg(fill))
        .flex()
        .items_center()
        .justify_center()
        .child(match mark {
            Mark::All => controls::glyph("check", on_fill, 12.).into_any_element(),
            Mark::Some => div().w(px(8.)).h(px(2.)).bg(on_fill).into_any_element(),
            Mark::None => div().into_any_element(),
        })
}

pub fn render(shell: &mut Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    shell.tag_editor_refilter(cx);
    let theme = cx.global::<Theme>().clone();
    let colors = shell.tag_colors.clone();
    let apply_keys = shell.keys_for("ui.tag_editor_apply", &serde_json::json!({}));
    let e = shell.tag_editor.as_ref()?;
    let a11y = shell.a11y;
    let typing = gpui::Focusable::focus_handle(e.input.read(cx), cx);
    let mut list = modal::options(
        "tag-rows",
        words!(
            tag_editor_list = "Tags",
            note = "What a screen reader calls the list of tags in the tag editor."
        )
        .say(),
        e.shown.len(),
        a11y,
    )
    .flex()
    .flex_col()
    .py_1()
    .overflow_hidden();
    for row in e.picker.shown(e.shown.len()) {
        let hl = row == e.picker.highlighted;
        let shown = e.shown[row].clone();
        // A tag says whether the files have it: all, some, none.
        let (named, marked) = match &shown {
            Shown::New(tags) => (
                a11y.then(|| {
                    words!(
                        tag_editor_add_named = "Add { $tags }",
                        tags = words::List::and(tags.iter().map(String::as_str)),
                        note = "What a screen reader calls the tag editor's row adding the tags typed (print, Paris)."
                    )
                    .say()
                    .into()
                }),
                None,
            ),
            Shown::Row(i) => (
                a11y.then(|| whole(&e.rows[*i].name).into()),
                Some(match e.rows[*i].mark {
                    Mark::All => gpui::Toggled::True,
                    Mark::Some => gpui::Toggled::Mixed,
                    Mark::None => gpui::Toggled::False,
                }),
            ),
        };
        // Known by the tag it shows, or the tags it adds.
        let known = match &shown {
            Shown::New(tags) => crate::elements::known_by("tag-new", tags),
            Shown::Row(i) => crate::elements::known_by("tag-row", &e.rows[*i].name),
        };
        let line = modal::option(div().id(known), named, row, hl, &typing)
            .when_some(
                marked.filter(|_| a11y),
                StatefulInteractiveElement::aria_toggled,
            )
            .h(sized(28.))
            .px_3()
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .when(hl, |d| d.chosen(&theme))
            .when(!hl, |d| d.hover(|s| s.bg(theme.hover)))
            .on_click(cx.listener({
                let shown = shown.clone();
                move |this, _, window, cx| {
                    this.tag_editor_pick(&shown, cx);
                    if let Some(e) = &this.tag_editor {
                        e.input.update(cx, |i, cx| i.focus(window, cx));
                    }
                }
            }));
        // Drawn in the selection's ink where chosen (`Chosen`).
        let muted = theme.text_muted;
        let line = match &shown {
            Shown::New(tags) => line
                .child(controls::glyph("plus", muted, 14.))
                .child(clipped(
                    div().id("tag-new").flex_1().min_w_0().truncate(),
                    match tags.as_slice() {
                        [tag] => words!(
                            tag_editor_add = "Add { $tag }",
                            tag = Name(tag.clone()),
                            note = "The tag editor's row adding the tag typed, which no file has yet."
                        ),
                        tags => words!(
                            tag_editor_add_several = "Add { $tags }",
                            tags = words::List::and(tags.iter().map(|t| Name(t.clone()))),
                            note = "The tag editor's row adding the tags typed, each quoted, joined (“print” and “Paris”)."
                        ),
                    }
                    .say(),
                )),
            Shown::Row(i) => {
                let tag = &e.rows[*i];
                let color = colors.of_or(&tag.name, tag.given);
                let index = *i;
                let shown_name = tag_labels::drawn(&tag.name).name;
                let other_name = tag.label.clone().map(|label| {
                    if label == shown_name {
                        tag_leaf(&tag.name).to_owned()
                    } else {
                        label
                    }
                });
                let detail = match (tag.mark, tag.was(e.items)) {
                    (Mark::Some, _) => words!(
                        tag_editor_on_some = "{ $count ->
                            [one] on { $count } of { $items }
                           *[other] on { $count } of { $items }
                        }",
                        count = tag.count,
                        items = e.items,
                        note = "After a tag in the tag editor: how many of the files edited have it, of all (on 2 of 5)."
                    )
                    .say(),
                    (Mark::All, Mark::All) | (Mark::None, Mark::None) => String::new(),
                    (Mark::All, _) => words!(
                        tag_editor_added = "added",
                        note = "After a tag in the tag editor: Apply gives it to every file edited, which did not all have it."
                    )
                    .say(),
                    (Mark::None, _) => words!(
                        tag_editor_removed = "removed",
                        note = "After a tag in the tag editor: Apply takes it from the files edited that have it."
                    )
                    .say(),
                };
                line.child(mark_box(tag.mark, hl, &theme))
                    .child(
                        // The dot opens the tag's colors; the row stays
                        // as it is.
                        div()
                            .id(("tag-dot", row))
                            .p_1()
                            .rounded_full()
                            .hover(|s| s.bg(theme.hover))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                if let Some(e) = &mut this.tag_editor {
                                    e.colors_of = (e.colors_of != Some(index)).then_some(index);
                                    e.input.update(cx, |i, cx| i.focus(window, cx));
                                }
                                cx.notify();
                            }))
                            .child(dot(color, &theme)),
                    )
                    // Its own name, the other one it goes by, then the
                    // category it is in.
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_baseline()
                            .gap_2()
                            .child(clipped(
                                div().id("tag-name").flex_none().max_w_full().truncate(),
                                shown_name.clone(),
                            ))
                            .when_some(other_name, |d, other| {
                                d.child(clipped(
                                    div()
                                        .id("tag-other-name")
                                        .min_w_0()
                                        .truncate()
                                        .text_small()
                                        .text_color(muted),
                                    other,
                                ))
                            })
                            .when_some(tag_parent(&tag.name), |d, category| {
                                d.child(clipped(
                                    div()
                                        .id("tag-category")
                                        .min_w_0()
                                        .truncate()
                                        .text_small()
                                        .text_color(muted),
                                    tag_labels::in_full(category),
                                ))
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_small()
                            .text_color(muted)
                            .child(detail),
                    )
            }
        };
        list = list.child(line);
        if let Shown::Row(i) = shown
            && e.colors_of == Some(i)
        {
            let row = &e.rows[i];
            list = list.child(color_strip(&row.name, row.given, &colors, &theme, cx));
        }
    }
    if e.loaded && e.shown.is_empty() {
        list = list.child(
            div().px_3().py_2().text_color(theme.text_muted).child(
                words!(
                    tag_editor_none_yet = "No tags yet: type one and press Enter",
                    note = "The tag editor's list while no file has a tag."
                )
                .say(),
            ),
        );
    }
    let list = modal::scrolled(
        list,
        "tag-rows",
        &e.picker,
        e.shown.len(),
        modal::PICKER_ROWS,
        28.,
        |shell| shell.tag_editor.as_mut().map(|e| &mut e.picker),
        cx,
    );
    let footer = modal::footer(
        words!(
            tag_editor_enter_applies = "Enter on an empty field applies",
            note = "The tag editor's footer: Enter with nothing typed applies what was changed."
        )
        .say(),
        [
            modal::pressed(
                controls::button(
                    "tags-cancel",
                    words!(
                        tag_editor_cancel = "Cancel",
                        note = "The tag editor's button closing it, nothing changed."
                    )
                    .say(),
                    None,
                    ButtonStyle::Plain,
                    &e.cancel_focus,
                    &theme,
                ),
                Shell::close_tag_editor,
                cx,
            ),
            modal::pressed(
                controls::button(
                    "tags-apply",
                    words!(
                        tag_editor_apply = "Apply",
                        note = "The tag editor's button giving the files their tags as changed."
                    )
                    .say(),
                    Some("check"),
                    ButtonStyle::Plain,
                    &e.apply_focus,
                    &theme,
                )
                .when_some(apply_keys, |d, keys| {
                    d.tooltip(move |_, cx| {
                        crate::toolbar::tooltip(
                            words!(
                                tag_editor_apply_tip = "Apply ({ $keys })",
                                keys = skwir_core::words::Keys(keys.clone()),
                                note = "The tooltip of the tag editor's Apply button: its shortcut (Ctrl+Enter)."
                            )
                            .say()
                            .into(),
                            cx,
                        )
                    })
                }),
                Shell::tag_editor_apply,
                cx,
            ),
        ],
        &theme,
    )
    .px_3()
    .py_2()
    .border_t_1()
    .border_color(theme.border);
    let panel = modal::panel("tag-editor", 440., &theme)
        .aria_label(
            words!(
                tag_editor_name = "Tag editor",
                note = "What a screen reader calls the dialog editing the selected files' tags."
            )
            .say(),
        )
        .key_context(keymap::TAG_EDITOR)
        .child(
            div()
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .border_b_1()
                .border_color(theme.border)
                .child(clipped(
                    div()
                        .id("tags-title")
                        .px_1()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis_middle()
                        .text_body()
                        .text_color(theme.text_muted),
                    e.title.say(),
                ))
                .child(e.input.clone()),
        )
        .child(list)
        .child(footer);
    Some(modal::modal(
        panel,
        80.,
        4,
        Shell::close_tag_editor,
        &theme,
        cx,
    ))
}

/// The colors `tag` can wear, under its row: a click chooses one for it
/// everywhere (`tags.color`), Automatic gives back its name's.
fn color_strip(
    tag: &str,
    given: Option<usize>,
    colors: &TagColors,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> Div {
    let current = colors.of_or(tag, given);
    let chosen = colors.chosen(tag);
    let mut strip = div()
        .pad_start(sized(52.))
        .pad_end(crate::sides::step(3.))
        .pb_1()
        .flex()
        .items_center()
        .gap_1();
    for (index, name) in TAG_COLORS.iter().enumerate() {
        let tag = tag.to_owned();
        strip = strip.child(
            div()
                .id(("tag-color", index))
                .p(sized(3.))
                .rounded_full()
                .border_1()
                .border_color(if chosen && index == current {
                    theme.text
                } else {
                    gpui::transparent_black()
                })
                .cursor_pointer()
                .hover(|s| s.bg(theme.hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run(
                        "tags.color",
                        serde_json::json!({ "tag": tag, "color": name }),
                        window,
                        cx,
                    );
                    if let Some(e) = &this.tag_editor {
                        e.input.update(cx, |i, cx| i.focus(window, cx));
                    }
                }))
                .child(dot(index, theme).size(px(14.))),
        );
    }
    let tag = tag.to_owned();
    strip.child(
        div()
            .id("tag-color-auto")
            .margin_start(crate::sides::step(2.))
            .px_2()
            .rounded_sm()
            .text_body()
            .text_color(if chosen {
                theme.accent
            } else {
                theme.text_muted
            })
            .cursor_pointer()
            .hover(|s| s.bg(theme.hover))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.run("tags.color", serde_json::json!({ "tag": tag }), window, cx);
                if let Some(e) = &this.tag_editor {
                    e.input.update(cx, |i, cx| i.focus(window, cx));
                }
            }))
            .child(
                words!(
                    tag_editor_color_automatic = "Automatic",
                    note = "Under a tag in the tag editor, after its colors: the color its name gives it, none chosen."
                )
                .say(),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, count: usize) -> TagRow {
        TagRow {
            name: name.into(),
            count,
            mark: match count {
                0 => Mark::None,
                3 => Mark::All,
                _ => Mark::Some,
            },
            given: None,
            label: None,
        }
    }

    #[test]
    fn a_click_cycles_through_what_the_tag_can_be() {
        let mut some = row("draft", 1);
        some.toggle(3);
        assert_eq!(some.mark, Mark::All);
        some.toggle(3);
        assert_eq!(some.mark, Mark::None);
        some.toggle(3);
        assert_eq!(some.mark, Mark::Some, "back to as it was");
        let mut all = row("work", 3);
        all.toggle(3);
        assert_eq!(all.mark, Mark::None);
        all.toggle(3);
        assert_eq!(all.mark, Mark::All, "never some: it was on every entry");
    }

    /// Nothing touched changes nothing; a tag on some entries is only
    /// spread when asked.
    #[test]
    fn only_what_moved_is_applied() {
        let mut rows = vec![row("work", 3), row("draft", 1), row("home", 0)];
        assert_eq!(changes(&rows, 3), (vec![], vec![]));
        rows[0].toggle(3);
        rows[2].toggle(3);
        assert_eq!(
            changes(&rows, 3),
            (vec!["home".to_owned()], vec!["work".to_owned()])
        );
        rows[1].toggle(3);
        assert_eq!(changes(&rows, 3).0, ["draft", "home"]);
    }

    #[test]
    fn a_field_takes_one_of_its_tags() {
        let mut rows = vec![
            row("Status/Draft", 1),
            row("Status/Final", 0),
            row("work", 1),
        ];
        rows[0].mark = Mark::All;
        rows[1].mark = Mark::All;
        choose_one(&mut rows, 1, &["status".to_owned()]);
        assert_eq!(
            rows.iter().map(|r| r.mark).collect::<Vec<_>>(),
            [Mark::None, Mark::All, Mark::Some]
        );
        // Not a field: several stay.
        rows[0].mark = Mark::All;
        choose_one(&mut rows, 0, &[]);
        assert_eq!(rows[1].mark, Mark::All);
    }

    #[test]
    fn typing_filters_and_offers_what_is_new() {
        let rows = vec![row("Work", 3), row("homework", 0), row("draft", 1)];
        assert_eq!(
            shown(&rows, ""),
            [Shown::Row(0), Shown::Row(1), Shown::Row(2)]
        );
        assert_eq!(
            shown(&rows, "work"),
            [Shown::Row(0), Shown::Row(1)],
            "the tag typed exactly first, nothing new"
        );
        assert_eq!(
            shown(&rows, "wor"),
            [Shown::New(vec!["wor".into()]), Shown::Row(0), Shown::Row(1)]
        );
        assert_eq!(
            shown(&rows, "draft, urgent, Urgent"),
            [Shown::New(vec!["urgent".into()])]
        );
        // A category typed lists what is in it; a tag in one is made one.
        let rows = vec![row("Places/France", 1), row("work", 0)];
        assert_eq!(shown(&rows, "Places/"), [Shown::Row(0)]);
        assert_eq!(
            shown(&rows, "places / Italy"),
            [Shown::New(vec!["places/Italy".into()])]
        );
        assert_eq!(
            shown(&rows, "fra"),
            [Shown::New(vec!["fra".into()]), Shown::Row(0)]
        );
    }

    /// A label typed finds its tag, which Enter gives; the word typed is
    /// offered as a tag of its own below. A tag so named comes first.
    #[test]
    fn a_label_typed_finds_its_tag() {
        let called = |name: &str, label: &str| TagRow {
            label: Some(label.into()),
            ..row(name, 0)
        };
        let mut rows = vec![
            row("work", 0),
            called("sky", "蓝天"),
            called("blue_hair", "蓝发"),
        ];
        let new = |tag: &str| Shown::New(vec![tag.into()]);
        assert_eq!(shown(&rows, "蓝发"), [Shown::Row(2), new("蓝发")]);
        assert_eq!(
            shown(&rows, "蓝"),
            [new("蓝"), Shown::Row(1), Shown::Row(2)]
        );
        assert_eq!(shown(&rows, "blue_hair"), [Shown::Row(2)]);
        rows.push(row("蓝发", 0));
        assert_eq!(shown(&rows, "蓝发"), [Shown::Row(3), Shown::Row(2)]);
        // What is given is the tag.
        rows[2].toggle(1);
        assert_eq!(changes(&rows, 1).0, ["blue_hair"]);
    }

    #[test]
    fn the_rows_start_with_the_entries_tags_then_the_known() {
        let rows = rows_of(Selected {
            items: 2,
            tags: vec![
                Counted {
                    name: "Work".into(),
                    count: 2,
                    color: None,
                },
                Counted {
                    name: "draft".into(),
                    count: 1,
                    color: Some("blue".into()),
                },
            ],
            known: vec!["home".into(), "work".into()],
        });
        assert_eq!(rows[1].given, TAG_COLORS.iter().position(|c| *c == "blue"));
        let marks: Vec<(&str, Mark)> = rows.iter().map(|r| (r.name.as_str(), r.mark)).collect();
        assert_eq!(
            marks,
            [
                ("Work", Mark::All),
                ("draft", Mark::Some),
                ("home", Mark::None)
            ]
        );
    }

    /// Thousands of tags known, the entries' among them in other cases:
    /// the rows are those comparing each with every row before gave, the
    /// entries' first, each tag once.
    #[test]
    fn many_known_tags_are_each_one_row() {
        let selected = || Selected {
            items: 3,
            tags: vec![
                Counted {
                    name: "Places/France".into(),
                    count: 3,
                    color: None,
                },
                Counted {
                    name: "Été".into(),
                    count: 1,
                    color: Some("red".into()),
                },
            ],
            known: (0..2000)
                .map(|n| format!("Tag {n}"))
                .chain([
                    "places/france".into(),
                    "ÉTÉ".into(),
                    "tag 7".into(),
                    "New".into(),
                ])
                .collect(),
        };
        let rows = rows_of(selected());
        // As comparing each known tag with every row before it made them:
        // the entries' tags, then each known tag not one of them in
        // another case, nor one known already.
        let known = |name: String| TagRow {
            name,
            count: 0,
            mark: Mark::None,
            given: None,
            label: None,
        };
        let mut expected: Vec<TagRow> = rows[..2].to_vec();
        expected.extend((0..2000).map(|n| known(format!("Tag {n}"))));
        expected.push(known("New".into()));
        assert_eq!(rows, expected);
        assert_eq!(
            (
                rows[0].name.as_str(),
                rows[0].mark,
                rows[1].name.as_str(),
                rows[1].mark
            ),
            ("Places/France", Mark::All, "Été", Mark::Some)
        );
    }

    #[test]
    fn a_tag_wears_the_color_chosen_or_its_names() {
        let mut colors = TagColors::default();
        assert_eq!(colors.of("Work"), tag_color("work"));
        colors.0.insert("work".into(), 4);
        assert_eq!(colors.of("WORK"), 4);
        assert!(colors.chosen("Work") && !colors.chosen("home"));
        // A file's color (a Finder tag's) comes before the name's, never
        // before the user's.
        let given = [("Home".to_owned(), 6), ("work".to_owned(), 1)];
        assert_eq!(colors.of_given("home", &given), 6);
        assert_eq!(colors.of_given("Work", &given), 4);
        assert_eq!(colors.of_given("other", &given), tag_color("other"));
    }

    fn tagged(tags: &[&str]) -> skwir_core::Entry {
        let mut entry = skwir_core::Entry::new(
            skwir_core::EntryId {
                file: skwir_core::FileId::new(1, 2),
                at: 0,
            },
            "pic.jpg",
            skwir_core::EntryKind::File,
        );
        entry.metadata.set(
            skwir_core::entry::keys::TAGS,
            skwir_core::Value::List(
                tags.iter()
                    .map(|t| skwir_core::Value::Text((*t).into()))
                    .collect(),
            ),
            skwir_core::Provenance::User,
        );
        entry
    }

    #[test]
    fn an_entrys_tags_stand_pinned_first_then_by_name() {
        let entry = tagged(&["zoo", "Print", "apple", "Places/Paris", "favorite"]);
        let pins = TagPins(vec!["favorite".into(), "print".into()]);
        let names = |left_out: &[String]| -> Vec<String> {
            entry_tags(&entry, &TagColors::default(), &pins, left_out)
                .into_iter()
                .map(|(tag, _)| tag)
                .collect()
        };
        assert_eq!(
            names(&[]),
            ["favorite", "Print", "apple", "Places/Paris", "zoo"],
            "the pins in their order, whatever the file's, then by name"
        );
        // What the place shown says of every entry is left out, its case
        // aside; a category's tag stays.
        assert_eq!(
            names(&["PRINT".into(), "Places".into()]),
            ["favorite", "apple", "Places/Paris", "zoo"]
        );
    }

    #[test]
    fn a_reader_hears_the_tags_and_the_stars() {
        let tags = [("Places/Paris".to_owned(), 0), ("print".to_owned(), 1)];
        assert_eq!(
            said(&tags, Some(7)).as_deref(),
            Some("Tagged \u{2068}Paris\u{2069} and \u{2068}print\u{2069}; 3½ stars")
        );
        assert_eq!(said(&[], Some(2)).as_deref(), Some("1 star"));
        assert_eq!(said(&[], Some(0)), None, "unrated");
        assert_eq!(said(&[], None), None);
    }

    #[test]
    fn a_tag_named_after_the_color_it_wears_is_a_dot() {
        let red = TAG_COLORS.iter().position(|c| *c == "red").unwrap();
        let blue = TAG_COLORS.iter().position(|c| *c == "blue").unwrap();
        assert!(named_after_its_color("Red", red));
        assert!(named_after_its_color("Colors/red", red));
        // Worn in another color, its name says something the dot does not.
        assert!(!named_after_its_color("Red", blue));
        assert!(!named_after_its_color("Redwood", red));
    }
}
