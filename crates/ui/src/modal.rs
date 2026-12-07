//! What every dialog and popup shares: where the keyboard goes back to when
//! it closes, the dimmed backdrop, panel and buttons of a modal dialog, how
//! its keys stay in it, the window of rows a long picker list shows, and
//! the box of rows a dialog lists.

use crate::sizes::TextSizes;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, FocusHandle, Focusable, KeyContext, MouseButton, ScrollHandle,
    SharedString, Stateful, UniformListScrollHandle, Window, deferred, div, point,
};
use gpui::{prelude::*, px};

use crate::elements::scrollbar::{self, Scrolls};
use crate::keymap::RunCommand;
use crate::shell::Shell;
use crate::theme::Theme;

/// The key context of a control the keys press ([`pressed`],
/// `keymap::PLACES`' `toolbar_button`): Enter and Space press the focused
/// one, before a dialog's own Enter answers it (`ui.accept`,
/// `ui.review_apply`).
pub(crate) const BUTTON: &str = "ToolbarButton";

/// The focus to give back when a popup or dialog closes: whatever had it
/// when it opened (a preview's reader, the address bar, a pane), not
/// always the pane. Taken before the popup focuses itself.
#[derive(Default)]
pub struct FocusReturn(Option<FocusHandle>);

impl FocusReturn {
    pub fn capture(window: &Window, cx: &App) -> Self {
        FocusReturn(window.focused(cx))
    }

    /// Nothing to give back: what had the keyboard kept it.
    pub fn none() -> Self {
        FocusReturn(None)
    }

    /// Focus what had it, if anything did.
    pub fn restore_if_any(self, window: &mut Window, cx: &mut gpui::App) {
        if let Some(previous) = self.0 {
            window.focus(&previous, cx);
        }
    }

    /// Focus what had it, or `fallback` when nothing did.
    pub fn restore(self, window: &mut Window, fallback: &FocusHandle, cx: &mut gpui::App) {
        window.focus(self.0.as_ref().unwrap_or(fallback), cx);
    }
}

/// Tab and Shift+Tab in a dialog: the next or the previous of its
/// `buttons` (its fields too), round their ends; from none of them, the
/// first or the last. A dialog one reads (About, F1's overview) takes them
/// in its panel, before the shell, which would close it for a key meant
/// for the window behind; one that asks, through `Shell::walk_dialog`.
pub fn tab_among(buttons: &[&FocusHandle], delta: isize, window: &mut Window, cx: &mut gpui::App) {
    let len = buttons.len().cast_signed();
    if len == 0 {
        return;
    }
    let next = match buttons.iter().position(|b| b.is_focused(window)) {
        Some(at) => (at.cast_signed() + delta).rem_euclid(len),
        None if delta > 0 => 0,
        None => len - 1,
    };
    window.focus(buttons[next.cast_unsigned()], cx);
}

/// What Tab walks in one dialog: its fields, then Cancel and its answer;
/// `home`, the panel's own focus (a confirmation's, a review's), holds the
/// keyboard before Tab first reaches them.
struct Walk {
    home: Option<FocusHandle>,
    stops: Vec<FocusHandle>,
}

impl Walk {
    fn holds(&self, window: &Window) -> bool {
        self.home
            .iter()
            .chain(&self.stops)
            .any(|h| h.is_focused(window))
    }
}

impl Shell {
    /// Tab (`forward`) or Shift+Tab while a dialog is open: the next or the
    /// previous of its controls, round their ends (`tab_among`), never the
    /// window behind it, whose toolbars' buttons `window.focus_next` would
    /// reach. The dialog is the one that has the keyboard, else the one on
    /// top. False, with no dialog open: Tab walks the window. A form's
    /// list left behind folds at once (`FormState::fold_left`), and the
    /// form scrolls to the field reached (`FormState::reveal_focused`).
    pub(crate) fn walk_dialog(&mut self, forward: bool, window: &mut Window, cx: &mut App) -> bool {
        let walks = self.dialog_walks(cx);
        let Some(walk) = walks
            .iter()
            .find(|walk| walk.holds(window))
            .or_else(|| walks.first())
        else {
            return false;
        };
        let stops: Vec<&FocusHandle> = walk.stops.iter().collect();
        tab_among(&stops, if forward { 1 } else { -1 }, window, cx);
        if let Some(form) = self.form.as_mut() {
            form.fold_left(window, cx);
            form.reveal_focused(window, cx);
        }
        true
    }

    /// The open dialogs' walks, the one drawn on top first: a review, a
    /// confirmation, a prompt, Rename several, the tag editor, then the
    /// lists one picks from (a choice, Jump, the palette), whose rows are
    /// the arrows': Tab stays in their field.
    fn dialog_walks(&self, cx: &App) -> Vec<Walk> {
        let field = |input: &gpui::Entity<crate::input::TextInput>| input.read(cx).focus_handle(cx);
        let mut walks = Vec::new();
        if let Some(review) = self
            .review_focus
            .as_ref()
            .filter(|_| !self.reviews.is_empty())
        {
            walks.push(Walk {
                home: Some(review.focus.clone()),
                stops: self.review_stops(),
            });
        }
        if let Some(confirm) = &self.confirm {
            let (home, stops) = confirm.walk();
            walks.push(Walk {
                home: Some(home),
                stops,
            });
        }
        if let Some(prompt) = &self.prompt {
            walks.push(Walk {
                home: None,
                stops: prompt.walk(cx),
            });
        }
        if let Some(form) = &self.form {
            walks.push(Walk {
                home: None,
                stops: form.walk(cx),
            });
        }
        if let Some(bulk) = &self.bulk {
            walks.push(Walk {
                home: None,
                stops: bulk.walk(cx),
            });
        }
        if let Some(editor) = &self.tag_editor {
            walks.push(Walk {
                home: None,
                stops: editor.walk(cx),
            });
        }
        let pickers = [
            self.choose.as_ref().map(|c| &c.input),
            self.palette.as_ref().map(|p| &p.input),
        ];
        for input in pickers.into_iter().flatten() {
            walks.push(Walk {
                home: None,
                stops: vec![field(input)],
            });
        }
        walks
    }

    /// Whether a dialog a question waits behind is open: any but
    /// Settings, above which what a plugin's work waits for (a form, a
    /// password, ADR-086) is asked, its Edit and Add having asked for it.
    pub fn modal_open_beside_settings(&self) -> bool {
        self.palette.is_some()
            || self.choose.is_some()
            || self.tag_editor.is_some()
            || self.bulk.is_some()
            || self.prompt.is_some()
            || self.form.is_some()
            || self.confirm.is_some()
            || self.menu.is_some()
            || self.shortcuts.is_some()
            || self.about.is_some()
    }

    /// Whether a dialog that owns the keyboard is open. A proposal waits
    /// for these to close before it takes the keyboard for its review.
    pub fn modal_open(&self) -> bool {
        self.modal_open_beside_settings() || self.settings.is_some()
    }
}

/// A modal dialog: `panel` on a scrim, `top` px from the top of the window.
/// A press outside the panel runs `dismiss`, and so does Escape that
/// nothing in the dialog answered (its field's, its context's): with one
/// of its buttons or switches focused, Escape still cancels. Escape is
/// bound there, the scrim's key context (`keymap::MODAL`, `ui.dismiss`),
/// so that the dialog takes it before what the window behind binds it to
/// (a plan's Cancel, another program's dialog's): gpui runs the deepest
/// binding before any key's listener. So what is open in the dialog (a
/// dropdown's list) binds Escape in its own key context (`lists`), never
/// in a listener, which this binding would run before. The panel keeps
/// its presses. The window's own keys do nothing while it is open (an Alt
/// key, F6, Ctrl+L): only what walks a dialog and its own run
/// (`Shell::dialog_takes`), as above Settings.
/// `priority` orders deferred overlays (menus above dialogs).
pub fn modal(
    panel: Stateful<Div>,
    top: f32,
    priority: usize,
    dismiss: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let dismiss = Rc::new(dismiss);
    let escape = Rc::clone(&dismiss);
    deferred(
        div()
            .key_context(crate::keymap::MODAL)
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(top))
            .bg(theme.scrim)
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| dismiss(this, window, cx)),
            )
            .on_action(cx.listener(move |this, action: &RunCommand, window, cx| {
                if action.name == "ui.dismiss" {
                    escape(this, window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .child(panel.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())),
    )
    .with_priority(priority)
    .into_any_element()
}

/// The frame of a modal panel, `width` px wide at 100 %, growing with the
/// text it holds and never wider than the window (ADR-117): a modal dialog
/// to assistive technology, which the caller names (`aria_label`); `id`
/// tells it from the other dialogs drawn in the same frame.
pub fn panel(id: &'static str, width: f32, theme: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::Dialog)
        .aria_modal()
        .w(crate::sizes::sized(width))
        .max_w(gpui::relative(0.94))
        .flex()
        .flex_col()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface)
        .shadow_lg()
}

/// The end of a dialog that waits for an answer: what its keys do, muted,
/// then its buttons, Cancel first and the answer last, named by its verb
/// (Rename, Unlock, Delete). Every answer the keys give, a click gives.
/// Each button is pressed by Enter or Space when Tab reached it
/// ([`pressed`]: a focused Cancel cancels, whatever Enter does elsewhere in
/// the dialog), and a press on one leaves the keyboard where it was, in
/// the field: one that clicks nothing (a dimmed button, a release outside)
/// strands nothing. The buttons stand beside the hint while it keeps
/// [`HINT_LEAST`], else under it, at the end: three answers in a narrow
/// dialog never squeeze the hint into a column of a word a line.
pub fn footer(
    hint: impl Into<gpui::SharedString>,
    buttons: impl IntoIterator<Item = Pressed>,
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_end()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w(crate::sizes::sized(HINT_LEAST))
                .text_body()
                .text_color(theme.text_muted)
                .child(hint.into()),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .children(buttons.into_iter().map(|button| {
                    button
                        .0
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                })),
        )
}

/// The least a dialog footer's hint keeps beside its buttons, at 100 %.
const HINT_LEAST: f32 = 180.;

/// A control the keys press as a click does, made by [`pressed`]: all a
/// dialog's footer holds.
pub struct Pressed(Stateful<Div>);

impl Pressed {
    /// The control, to place or dress further.
    pub fn control(self) -> Stateful<Div> {
        self.0
    }
}

impl IntoElement for Pressed {
    type Element = Stateful<Div>;

    fn into_element(self) -> Self::Element {
        self.0
    }
}

/// `control`, pressed by a click and, while it has the keyboard, by Enter
/// and Space: there they run `ui.toolbar_activate` (its key context,
/// `BUTTON`), which it answers with `press`, so no other binding of theirs
/// (a dialog's Enter, the player's Space) answers behind it. Never left to
/// gpui's own click on the key's release, which comes only where no
/// binding took the key's press.
pub fn pressed(
    control: Stateful<Div>,
    press: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
    cx: &mut Context<Shell>,
) -> Pressed {
    pressed_with(control, |_| {}, press, cx)
}

/// [`pressed`], its key context also saying what `keys` adds (which row of
/// a popup it is).
pub fn pressed_with(
    control: Stateful<Div>,
    keys: impl FnOnce(&mut KeyContext),
    press: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
    cx: &mut Context<Shell>,
) -> Pressed {
    let mut context = KeyContext::default();
    context.add(BUTTON);
    keys(&mut context);
    let press = Rc::new(press);
    let by_keys = Rc::clone(&press);
    Pressed(
        control
            .key_context(context)
            .on_click(cx.listener(move |this, _, window, cx| press(this, window, cx)))
            .on_action(cx.listener(move |this, action: &RunCommand, window, cx| {
                if action.name == "ui.toolbar_activate" {
                    by_keys(this, window, cx);
                } else {
                    cx.propagate();
                }
            })),
    )
}

/// What a dialog lists, rows of one `height` (what a deletion takes, a
/// plan's steps): every row there is, in a box that scrolls under a
/// scrollbar with at most `shown` in sight, by the wheel and by the keys
/// of `ui.list_move` (`Rows::scroll`). Only the rows on screen are built:
/// an emptied trash lists thousands, a plan ten thousand steps.
#[derive(Clone, Copy)]
pub struct Rows {
    /// A row's height at 100 %: laid out, it grows with the text.
    pub height: f32,
    pub shown: usize,
}

impl Rows {
    /// A row's height as it is laid out at `scale` (`sizes::sized`, in the
    /// rem of `scale`): not rounded, or a key's steps would drift off the
    /// rows' edges, a fraction of a pixel a row.
    fn row(self, scale: crate::sizes::Scale) -> f32 {
        self.height * scale.0
    }

    /// The box of `count` rows, `build` making those on screen.
    pub fn list(
        self,
        id: &'static str,
        count: usize,
        scroll: &UniformListScrollHandle,
        theme: &Theme,
        build: impl Fn(&mut Shell, Range<usize>, &mut Window, &mut Context<Shell>) -> Vec<AnyElement>
        + 'static,
        cx: &mut Context<Shell>,
    ) -> Stateful<Div> {
        let rows = gpui::uniform_list(
            SharedString::from(format!("{id}-rows")),
            count,
            cx.processor(build),
        )
        .track_scroll(scroll)
        .h(crate::sizes::sized(
            self.height * count.min(self.shown) as f32,
        ));
        let handle = scroll.0.borrow().base_handle.clone();
        Self::boxed(id, rows, handle, theme)
    }

    /// The same box holding `text`, which wraps: as tall as it is, up to
    /// `shown` rows, scrolled by the same keys.
    pub fn text(
        self,
        id: &'static str,
        text: impl IntoElement,
        scroll: &UniformListScrollHandle,
        theme: &Theme,
    ) -> Stateful<Div> {
        let handle = scroll.0.borrow().base_handle.clone();
        let text = div()
            .id(SharedString::from(format!("{id}-text")))
            .max_h(crate::sizes::sized(self.height * self.shown as f32))
            .overflow_y_scroll()
            .track_scroll(&handle)
            .px_2()
            .child(text);
        Self::boxed(id, text, handle, theme)
    }

    fn boxed(
        id: &'static str,
        content: impl IntoElement,
        handle: ScrollHandle,
        theme: &Theme,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .relative()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg)
            .child(content)
            .child(scrollbar::vertical(
                SharedString::from(format!("{id}-scrollbar")),
                Scrolls::Offset(handle),
            ))
    }

    /// Scroll the box as a key asks: a row, a page, an end; never past its
    /// ends, as it was last laid out, its rows at `scale`.
    pub fn scroll(
        self,
        scroll: &UniformListScrollHandle,
        mv: ListMove,
        scale: crate::sizes::Scale,
    ) {
        let handle = scroll.0.borrow().base_handle.clone();
        let offset = handle.offset();
        let end = f32::from(handle.max_offset().y).max(0.);
        let top = -f32::from(offset.y);
        let row = self.row(scale);
        let to = match mv {
            ListMove::By(rows) => top + row * rows as f32,
            ListMove::Page(pages) => top + row * (self.shown as isize * pages) as f32,
            ListMove::First => 0.,
            ListMove::Last => end,
        };
        handle.set_offset(point(offset.x, px(-to.clamp(0., end))));
    }
}

/// Rows a picker (the palette, Jump) shows at once.
pub const PICKER_ROWS: usize = 14;

/// A picker's list as assistive technology hears it: a list box named
/// `name`, of `count` options, beside the field that keeps the keyboard.
pub fn options(
    id: impl Into<gpui::ElementId>,
    name: impl Into<gpui::SharedString>,
    count: usize,
    a11y: bool,
) -> Stateful<Div> {
    let name = name.into();
    div()
        .id(id)
        .role(gpui::Role::ListBox)
        .when(a11y, |d| d.aria_label(name).aria_size_of_set(count))
}

/// Row `row` of a picker's list, an option named `named` (`None` while no
/// screen reader listens). The highlighted one is said as focused while
/// `field` has the keyboard: the combobox's active descendant.
pub fn option(
    el: Stateful<Div>,
    named: Option<gpui::SharedString>,
    row: usize,
    highlighted: bool,
    field: &FocusHandle,
) -> Stateful<Div> {
    el.role(gpui::Role::ListBoxOption)
        .when_some(named, |d, named| {
            d.aria_label(named)
                .aria_selected(highlighted)
                .aria_position_in_set(row)
                .when(highlighted, |d| d.aria_active_descendant_for(field))
        })
}

/// A picker's list: which rows are on screen and which one Enter runs. The
/// highlight never leaves the rows shown: moving past an edge scrolls, and
/// the rows scrolled (by the wheel, by the scrollbar, `scrolled`) bring it
/// along.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Picker {
    pub highlighted: usize,
    /// First row shown.
    pub top: usize,
    /// What the wheel turned of a row not moved yet: a touchpad's small
    /// steps add up.
    turned: f32,
}

/// A move along a list (`ui.list_move`): rows at a time, round its ends;
/// a page at a time, or to an end, stopping there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListMove {
    By(isize),
    Page(isize),
    First,
    Last,
}

impl ListMove {
    /// From `ui.list_move`'s arguments: `delta` rows, or `to` one of
    /// `page_up`, `page_down`, `first`, `last`.
    pub fn of(args: &serde_json::Value) -> ListMove {
        match args.get("to").and_then(serde_json::Value::as_str) {
            Some("page_up") => ListMove::Page(-1),
            Some("page_down") => ListMove::Page(1),
            Some("first") => ListMove::First,
            Some("last") => ListMove::Last,
            _ => ListMove::By(
                args.get("delta")
                    .and_then(serde_json::Value::as_i64)
                    .and_then(|d| isize::try_from(d).ok())
                    .unwrap_or(1),
            ),
        }
    }

    /// Where it leads from row `at` of `len` (more than none).
    pub fn from(self, at: usize, len: usize) -> usize {
        let (at, last) = (at.cast_signed(), len.cast_signed() - 1);
        match self {
            ListMove::By(delta) => (at + delta).rem_euclid(last + 1),
            ListMove::Page(pages) => (at + pages * PICKER_ROWS.cast_signed()).clamp(0, last),
            ListMove::First => 0,
            ListMove::Last => last,
        }
        .cast_unsigned()
    }
}

/// Indices of `items` matching `query` (fuzzy, case ignored), best first;
/// all of them in their order for an empty query. The palette's and
/// `ui.choose`'s filter.
pub fn fuzzy<T>(items: &[T], query: &str, hay: impl Fn(&T) -> String) -> Vec<usize> {
    use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
    use nucleo_matcher::{Config, Matcher, Utf32Str};
    if query.trim().is_empty() {
        return (0..items.len()).collect();
    }
    let mut matcher = Matcher::new(Config::DEFAULT);
    let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| {
            pattern
                .score(Utf32Str::new(&hay(item), &mut buf), &mut matcher)
                .map(|s| (s, i))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, i)| i).collect()
}

impl Picker {
    /// Move by `delta`, wrapping around the `len` rows.
    pub fn step(&mut self, delta: isize, len: usize) {
        self.go(ListMove::By(delta), len);
    }

    /// Move as `mv` says among `len` rows, the highlighted one kept in
    /// sight.
    pub fn go(&mut self, mv: ListMove, len: usize) {
        if len == 0 {
            return;
        }
        self.highlighted = mv.from(self.highlighted, len);
        if self.highlighted < self.top {
            self.top = self.highlighted;
        } else if self.highlighted >= self.top + PICKER_ROWS {
            self.top = self.highlighted + 1 - PICKER_ROWS;
        }
    }

    /// The rows on screen.
    pub fn shown(&self, len: usize) -> std::ops::Range<usize> {
        self.top.min(len)..(self.top + PICKER_ROWS).min(len)
    }

    /// The window of `rows` of the `len` starting at row `top`, as far as
    /// the last row lets it, the highlight brought into it: what Enter
    /// takes is always in sight.
    pub fn scroll(&mut self, top: usize, len: usize, rows: usize) {
        self.top = top.min(len.saturating_sub(rows));
        let last = (self.top + rows).min(len).saturating_sub(1).max(self.top);
        self.highlighted = self.highlighted.clamp(self.top, last);
    }

    /// The window moved by what the wheel turned, in rows (down when
    /// positive), whole rows at a time.
    pub fn wheel(&mut self, rows: f32, len: usize, shown: usize) {
        self.turned += rows;
        let whole = self.turned.trunc();
        if whole == 0. {
            return;
        }
        self.turned -= whole;
        let top = self.top.saturating_add_signed(whole as isize);
        self.scroll(top, len, shown);
    }
}

/// `list`, a picker's rows (`picker`'s window of `rows` of the `len`), with
/// a scrollbar over its right edge that moves the window, as the wheel
/// does a row a notch (a touchpad by its rows, each `row` px tall at 100 %),
/// the highlight brought along (`Picker::scroll`). `find` is where the
/// shell keeps the picker, for a move to change it.
pub fn scrolled(
    list: Stateful<Div>,
    id: &'static str,
    picker: &Picker,
    len: usize,
    rows: usize,
    row: f32,
    find: impl for<'a> Fn(&'a mut Shell) -> Option<&'a mut Picker> + 'static,
    cx: &mut Context<Shell>,
) -> Stateful<Div> {
    let find = Rc::new(find);
    let shell = cx.entity().downgrade();
    let moved = Rc::clone(&find);
    let steps = scrollbar::Steps {
        top: picker.top.min(len),
        shown: rows,
        len,
        to: Rc::new(move |top, _, cx| {
            shell
                .update(cx, |shell, cx| {
                    if let Some(picker) = moved(shell) {
                        picker.scroll(top, len, rows);
                        cx.notify();
                    }
                })
                .ok();
        }),
    };
    list.relative()
        .on_scroll(
            cx.listener(move |shell, event: &gpui::ScrollEvent, window, cx| {
                // Ctrl and the wheel size the text: someone else's.
                if crate::keymap::secondary(&event.modifiers) {
                    return;
                }
                let line = crate::sizes::Scale::of(window).px(row);
                let turned = match event.delta {
                    gpui::ScrollDelta::Lines(lines) => -lines.y,
                    gpui::ScrollDelta::Pixels(_) => {
                        -f32::from(event.delta.pixel_delta(line).y) / f32::from(line)
                    }
                };
                if let Some(picker) = find(shell) {
                    picker.wheel(turned, len, rows);
                    cx.stop_propagation();
                    cx.notify();
                }
            }),
        )
        .child(scrollbar::vertical(
            SharedString::from(format!("{id}-scrollbar")),
            Scrolls::Steps(steps),
        ))
}

#[cfg(test)]
mod tests {
    use super::{PICKER_ROWS, Picker, Rows};

    /// A key steps a dialog's list by its rows as laid out: in the rem of
    /// a desktop's 10 pt (13.3 px body text, a rem of 15.24 px), a 24 px
    /// row is 22.86 px, and a step of 23 would leave ten rows paged 1.4 px
    /// past their edge.
    #[test]
    fn a_row_steps_as_it_is_laid_out() {
        let rem = 10. * 96. / 72. / 0.875;
        let scale = crate::sizes::Scale(rem / crate::sizes::REM);
        let rows = Rows {
            height: 24.,
            shown: 10,
        };
        let laid = 24. / crate::sizes::REM * rem;
        assert!((rows.row(scale) - laid).abs() < 1e-4);
    }

    /// Scrolled by the wheel or the scrollbar, the window goes as far as
    /// the last row lets it, and the highlight comes along: what Enter takes
    /// is always in sight.
    #[test]
    fn a_window_scrolled_brings_the_highlight_along() {
        let mut picker = Picker::default();
        picker.scroll(10, 30, PICKER_ROWS);
        assert_eq!((picker.top, picker.highlighted), (10, 10));
        picker.scroll(100, 30, PICKER_ROWS);
        assert_eq!(picker.top, 30 - PICKER_ROWS, "no further than the last row");
        picker.highlighted = 29;
        picker.scroll(0, 30, PICKER_ROWS);
        assert_eq!(picker.highlighted, PICKER_ROWS - 1, "brought up into it");
        // A touchpad's small steps add up to a row.
        let mut picker = Picker::default();
        picker.wheel(0.4, 30, PICKER_ROWS);
        assert_eq!(picker.top, 0);
        picker.wheel(0.7, 30, PICKER_ROWS);
        assert_eq!(picker.top, 1);
        picker.wheel(-3., 30, PICKER_ROWS);
        assert_eq!(picker.top, 0, "never above the first");
        // Fewer rows than the window: nowhere to go.
        let mut short = Picker::default();
        short.scroll(5, 3, PICKER_ROWS);
        assert_eq!((short.top, short.highlighted), (0, 0));
    }

    #[test]
    fn the_highlight_stays_on_a_row_that_is_shown() {
        let mut picker = Picker::default();
        picker.step(-1, 30);
        assert_eq!(picker.highlighted, 29, "up from the top wraps to the end");
        assert!(picker.shown(30).contains(&29));
        picker.step(1, 30);
        assert_eq!((picker.highlighted, picker.top), (0, 0));
        for _ in 0..PICKER_ROWS {
            picker.step(1, 30);
        }
        assert_eq!(picker.highlighted, PICKER_ROWS);
        assert_eq!(picker.shown(30), 1..PICKER_ROWS + 1);
        let mut short = Picker::default();
        short.step(-1, 3);
        assert_eq!(short.shown(3), 0..3);
        assert_eq!(Picker::default().shown(0), 0..0);
    }
}
