//! A form a plugin asks the user to fill (`App::ask_form`, ADR-086): a
//! server's address and name, a cloud's keys, what kind of storage to add.
//! The plugin describes its fields (`skwir_core::form`); this draws them
//! and answers what they hold to the plugin alone, never through a
//! command's arguments. One at a time, the oldest first, once no other
//! dialog holds the keyboard (`Shell::ask_forms`).
//!
//! Enter answers the form from its fields (or picks the choice a list
//! highlights), Escape and Cancel give no answer, Tab walks the fields and
//! buttons. A field folded under More Options is shown once unfolded (a
//! plugin that wants a field in sight leaves it unfolded: core's `Field`).
//! A list (a long choice, a pick) moves with the arrows, filtered by what
//! is typed: a choice unfolded, else the form's pick. A pick keeps its own
//! highlight, its value, whatever a choice's list does meanwhile. A file
//! to write is one line, folder and name, completed as the address field
//! completes a path (`save`). A text field that says what it takes (ADR-137,
//! `Field::reference`) has its `?`, F1 and the list under it
//! (`reference::with_help`), its Enter and Escape going there first. Names
//! and values (`Kind::Pairs`) are a line of two fields each, added and
//! removed one at a time. A row of a few choices is segments where they fit
//! the form's width, else a dropdown (`elements::adaptive::Fit`), whose list
//! folds once the row is drawn as segments again.

mod icons;
mod save;

use crate::sides::Sides;
use crate::sizes::TextSizes;
use crate::theme::Chosen;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, Context, Entity, EntityId, FocusHandle, SharedString, Subscription, Window, div,
    prelude::*, px, relative,
};
use skwir_core::form::{Answer, Asked, Choice, Field, Form, Kind, Mark, Picture, Values};
use skwir_core::words;
use skwir_core::words::Words;

use crate::controls::{self, ButtonStyle};
use crate::input::{InputEvent, TextInput};
use crate::keymap;
use crate::latest::Latest;
use crate::modal::{self, FocusReturn, ListMove, Picker};
use crate::reference::FieldHelp;
use crate::shell::Shell;
use crate::sizes::sized;
use crate::theme::Theme;

/// What a kept secret's field says once its Forget was pressed.
fn form_secret_not_set() -> Words {
    words!(
        form_secret_not_set = "Not set",
        note = "What the field of a password or a key says once its Forget was pressed: it is \
            kept no more once the form is answered."
    )
}

/// What a field is drawn with.
enum Control {
    /// Text, a number, a secret.
    Input(Entity<TextInput>),
    Toggle {
        on: bool,
        focus: FocusHandle,
    },
    /// A choice: the value chosen, and the field typed in where any text
    /// may be chosen (`open`), else the dropdown's focus.
    Choice {
        value: String,
        focus: FocusHandle,
        input: Option<Entity<TextInput>>,
        /// What the field shows for `value`, chosen or given, where its
        /// choice's words are not the value (Open With for `@open_with`):
        /// the field answers `value` while it holds that text, untouched.
        shows: Option<String>,
    },
    /// A pick from a long list: the filter, the choices it leaves, and
    /// the one highlighted, which is its value.
    Pick {
        input: Entity<TextInput>,
        shown: Vec<usize>,
        picker: Picker,
    },
    Link {
        focus: FocusHandle,
    },
    /// A few choices side by side: the value chosen, and the row's focus
    /// (Up and Down, Space and Enter change it).
    Row {
        value: String,
        focus: FocusHandle,
    },
    /// A file to write (`save`): its text, its list's button, the name
    /// put there (the one its `names` give, or one kept as a folder was
    /// chosen), which a folder chosen keeps and the form's fields change
    /// while it is untouched, and the text put there with it: edited
    /// since, its list completes what was typed.
    Save {
        input: Entity<TextInput>,
        focus: FocusHandle,
        settled: String,
        put: String,
    },
    /// Names and values (`Kind::Pairs`): each pair's line, then the
    /// button that adds another.
    Pairs {
        pairs: Vec<Pair>,
        add: FocusHandle,
    },
    /// An icon (`Kind::Icon`): what names it, and its button's focus,
    /// which opens the grid (`icons::Grid`).
    Icon {
        value: String,
        focus: FocusHandle,
    },
}

/// A name and its value (an HTTP request's header): its two fields and
/// the button that removes it, which hear what is typed there as long as
/// the pair is there.
struct Pair {
    name: Entity<TextInput>,
    value: Entity<TextInput>,
    remove: FocusHandle,
    _subs: [Subscription; 2],
}

impl Control {
    /// The text field of a control with a list of its own (a choice typed
    /// in, a file to write): among what holds its list, the one left only
    /// for something else than its own menu (`TextInput::on_left`).
    fn its_field(&self) -> Option<&Entity<TextInput>> {
        match self {
            Control::Choice {
                input: Some(input), ..
            }
            | Control::Save { input, .. } => Some(input),
            _ => None,
        }
    }

    /// What holds the keyboard while its list is unfolded: a choice's
    /// field and the button at its end that unfolds it (a file to write's
    /// too), a dropdown, a row drawn as one. None for a control with no
    /// list of its own.
    fn holding_its_list(&self, cx: &gpui::App) -> Vec<FocusHandle> {
        use gpui::Focusable as _;
        match self {
            Control::Choice {
                input: Some(input),
                focus,
                ..
            } => vec![input.read(cx).focus_handle(cx), focus.clone()],
            Control::Choice { focus, .. }
            | Control::Row { focus, .. }
            | Control::Icon { focus, .. } => vec![focus.clone()],
            Control::Save { input, focus, .. } => {
                vec![input.read(cx).focus_handle(cx), focus.clone()]
            }
            _ => Vec::new(),
        }
    }

    /// What Tab stops at in it, in order: a pair's name, value and Remove,
    /// pair after pair, then Add.
    fn stops(&self, cx: &gpui::App) -> Vec<FocusHandle> {
        use gpui::Focusable as _;
        match self {
            Control::Input(input)
            | Control::Pick { input, .. }
            | Control::Save { input, .. }
            | Control::Choice {
                input: Some(input), ..
            } => vec![input.read(cx).focus_handle(cx)],
            Control::Toggle { focus, .. }
            | Control::Choice { focus, .. }
            | Control::Row { focus, .. }
            | Control::Icon { focus, .. }
            | Control::Link { focus } => vec![focus.clone()],
            Control::Pairs { pairs, add } => pairs
                .iter()
                .flat_map(|pair| {
                    [
                        pair.name.read(cx).focus_handle(cx),
                        pair.value.read(cx).focus_handle(cx),
                        pair.remove.clone(),
                    ]
                })
                .chain([add.clone()])
                .collect(),
        }
    }
}

/// The pairs a `Kind::Pairs` field opens with: its value read as their
/// JSON, `[[name, value], …]`; nothing that reads so (empty, or anything
/// else), none.
fn pairs_of(value: &str) -> Vec<(String, String)> {
    serde_json::from_str(value).unwrap_or_default()
}

/// What pairs answer: their JSON, `[[name, value], …]`, each trimmed, a
/// pair with neither left out.
fn pairs_value<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let pairs: Vec<[&str; 2]> = pairs
        .into_iter()
        .map(|(name, value)| [name.trim(), value.trim()])
        .filter(|[name, value]| !(name.is_empty() && value.is_empty()))
        .collect();
    serde_json::to_string(&pairs).unwrap_or_default()
}

/// A row of a list as drawn: a choice's, a folder's; `id` known by its
/// element, whichever row it stands at.
/// What a field's text was said to come to (`Field::describe`): the text
/// and what it comes to, or why it cannot be.
type Said = (String, Result<String, String>);

/// A field saying what its text comes to as it is typed.
#[derive(Default)]
struct Described {
    asked: Latest<Said>,
    /// The latest said: drawn until a newer one comes.
    said: Option<Said>,
}

pub(crate) struct Item {
    id: usize,
    title: String,
    /// After the title, muted (`Choice::aside`).
    aside: String,
    detail: String,
    /// The heading it is listed under: rows meet under one by its words
    /// as data, never as said.
    section: Words,
}

/// The form shown.
pub struct FormState {
    pub id: u64,
    form: Form,
    controls: Vec<Control>,
    /// What each field says it takes, by field: a text field's whose
    /// `reference` says something (ADR-137).
    helps: Vec<Option<FieldHelp>>,
    /// The Forget of a kept secret that may be left empty, by field: the
    /// secret is let go of (`form::SECRET_FORGOTTEN`) once pressed.
    forget: Vec<Option<FocusHandle>>,
    /// The kept secrets forgotten, by field.
    forgotten: std::collections::BTreeSet<usize>,
    /// What a text field's text was said to come to (`Field::describe`),
    /// by field: asked at each key, the latest said drawn under it.
    described: Vec<Option<Described>>,
    /// The grid of icons unfolded under an icon field (`open` is it).
    icons: Option<icons::Grid>,
    /// More Options unfolded.
    more: bool,
    more_focus: FocusHandle,
    /// The choice whose list is unfolded under it, by field.
    open: Option<usize>,
    /// The highlight in the unfolded choice's list (a pick keeps its own).
    picker: Picker,
    /// The unfolded list is of what was typed in a choice that takes any
    /// text: no row is highlighted, Enter takes the text as typed, and the
    /// arrows go into the list. Typing `~/` in a field of folders saves
    /// there, never in the first folder offered that matches it.
    typed: bool,
    /// Why the answer was refused (a field needed is empty): the asker's
    /// words, or the form's own as the window said them.
    refusal: Option<Words>,
    /// What a Save field knows of the folders it read, and the read under
    /// way, one at a time.
    read: save::Reads,
    reading: Latest<save::Known>,
    /// Where a Save field's popover is scrolled (`save::popover`).
    list_scroll: gpui::ScrollHandle,
    /// The control whose list of choices is unfolded, which the list
    /// hangs under (`popup_under_as_wide`).
    list_anchor: crate::elements::popover::PopoverAnchor,
    /// A Save field's popover lists the asker's folders, asked for (its
    /// button, Down), rather than what completes its text.
    offered: bool,
    back_focus: FocusHandle,
    cancel_focus: FocusHandle,
    accept_focus: FocusHandle,
    scroll: gpui::ScrollHandle,
    give_back: FocusReturn,
    _subs: Vec<Subscription>,
}

/// Rows of an unfolded choice shown at once.
const CHOICE_ROWS: usize = 8;

/// Rows of a pick shown at once: two lines each, the form's buttons in
/// sight below them.
const PICK_ROWS: usize = 8;

impl FormState {
    /// The form as it was asked, to be asked again in another window: what
    /// was typed in this one goes with it.
    pub(crate) fn into_asked(self) -> Asked {
        Asked {
            id: self.id,
            form: self.form,
        }
    }

    /// What Tab walks: the fields shown, More Options, Back, Cancel, the
    /// answer (`Shell::walk_dialog`).
    pub(crate) fn walk(&self, cx: &gpui::App) -> Vec<FocusHandle> {
        let mut walk = Vec::new();
        if self.form.waiting.is_none() {
            let values = self.values(cx);
            for (at, (field, control)) in self.form.fields.iter().zip(&self.controls).enumerate() {
                if !self.shows(field, &values) {
                    continue;
                }
                walk.extend(control.stops(cx));
                // An icon's grid unfolded: its filter, which keeps the
                // keyboard, right after its button, so Tab from it goes on
                // to what follows and Shift+Tab goes back to the button.
                if let Some(grid) = self
                    .icons
                    .as_ref()
                    .filter(|grid| grid.at == at && self.open == Some(at))
                {
                    use gpui::Focusable as _;
                    walk.push(grid.filter.read(cx).focus_handle(cx));
                }
                if let Some(Some(forget)) = self.forget.get(at)
                    && !self.forgotten.contains(&at)
                {
                    walk.push(forget.clone());
                }
            }
            if self.folded() > 0 {
                walk.push(self.more_focus.clone());
            }
        } else {
            for (field, control) in self.form.fields.iter().zip(&self.controls) {
                if let (Kind::Link, Control::Link { focus }) = (&field.kind, control) {
                    walk.push(focus.clone());
                }
            }
        }
        if self.form.back && self.form.waiting.is_none() {
            walk.push(self.back_focus.clone());
        }
        walk.push(self.cancel_focus.clone());
        if self.form.waiting.is_none() {
            walk.push(self.accept_focus.clone());
        }
        walk
    }

    /// Whether `field` is drawn while the fields hold `values`: any not
    /// folded under More Options, and those once unfolded, while what it
    /// is shown with holds (`Field::when`).
    fn shows(&self, field: &Field, values: &Values) -> bool {
        (!field.advanced || self.more)
            && field.shown_with(values)
            && field
                .when_written
                .as_ref()
                .is_none_or(|key| self.written(key, values))
    }

    /// Whether the field `key` holds text as written (`Field::when_written`):
    /// something, and not a suggestion kept by an id, whose value its
    /// words stand for (a submenu the menu has, `@open_with`).
    fn written(&self, key: &str, values: &Values) -> bool {
        let answer = values.get(key);
        if answer.trim().is_empty() {
            return false;
        }
        let at = self.form.fields.iter().position(|field| field.key == key);
        !matches!(
            at.and_then(|at| self.controls.get(at)),
            Some(Control::Choice { value, shows: Some(said), .. })
                if answer == value && said != value
        )
    }

    /// How many fields More Options folds.
    fn folded(&self) -> usize {
        self.form.fields.iter().filter(|f| f.advanced).count()
    }

    /// What the fields hold now.
    fn values(&self, cx: &gpui::App) -> Values {
        let mut values = Values::default();
        for (at, (field, control)) in self.form.fields.iter().zip(&self.controls).enumerate() {
            let value = match control {
                Control::Input(input) => {
                    let text = input.read(cx).text();
                    // Spaces can be part of a secret.
                    if field.secret() && text.is_empty() && self.forgotten.contains(&at) {
                        skwir_core::form::SECRET_FORGOTTEN.to_owned()
                    } else if field.secret() {
                        text.to_owned()
                    } else {
                        text.trim().to_owned()
                    }
                }
                Control::Toggle { on, .. } => on.to_string(),
                Control::Choice {
                    input: Some(input),
                    value,
                    shows,
                    ..
                } => {
                    let text = input.read(cx).text().trim();
                    if shows.as_deref() == Some(text) {
                        value.clone()
                    } else {
                        // Typed as one of its choices is said, not chosen
                        // (the menu's Open With): that choice, as chosen.
                        choices(field)
                            .iter()
                            .find(|choice| choice.shown().say() == text)
                            .map_or_else(|| text.to_owned(), |choice| choice.value.clone())
                    }
                }
                Control::Choice { value, .. }
                | Control::Row { value, .. }
                | Control::Icon { value, .. } => value.clone(),
                Control::Save { input, settled, .. } => {
                    FormState::save_value(input.read(cx).text(), settled)
                }
                Control::Pick { shown, picker, .. } => shown
                    .get(picker.highlighted)
                    .and_then(|&at| choices(field).get(at))
                    .map(|choice| choice.value.clone())
                    .unwrap_or_default(),
                Control::Link { .. } => field.value.clone(),
                Control::Pairs { pairs, .. } => pairs_value(
                    pairs
                        .iter()
                        .map(|pair| (pair.name.read(cx).text(), pair.value.read(cx).text())),
                ),
            };
            values.set(field.key.clone(), value);
        }
        values
    }

    /// The help of its text field whose input is `field`, and the input
    /// (`reference::Helps`).
    pub(crate) fn help_of(
        &mut self,
        field: EntityId,
    ) -> Option<(&mut FieldHelp, Entity<TextInput>)> {
        let at = self.helped(field)?;
        let Some(Control::Input(input)) = self.controls.get(at) else {
            return None;
        };
        let input = input.clone();
        Some((self.helps.get_mut(at)?.as_mut()?, input))
    }

    /// Whether `field` is the input of one of its fields that says what it
    /// takes.
    pub(crate) fn helps(&self, field: EntityId) -> bool {
        self.helped(field).is_some()
    }

    /// The field whose input is `field`, where it says what it takes.
    fn helped(&self, field: EntityId) -> Option<usize> {
        self.controls
            .iter()
            .zip(&self.helps)
            .position(|(control, help)| {
                help.is_some()
                    && matches!(control, Control::Input(input) if input.entity_id() == field)
            })
    }

    /// The text field a recipe of `field`'s names by `key`: one of this
    /// form's, `field` being one of its fields that say what they take.
    pub(crate) fn field_named(&self, field: EntityId, key: &str) -> Option<Entity<TextInput>> {
        self.helped(field)?;
        self.form
            .fields
            .iter()
            .zip(&self.controls)
            .find_map(|(named, control)| match control {
                Control::Input(input) if named.key == key => Some(input.clone()),
                _ => None,
            })
    }

    /// What the icon fields name, for the window to find their pictures
    /// as a frame begins (`Shell::named_icons`): what each holds, and what
    /// none comes to where it is drawn (`Field::unset`).
    pub(crate) fn icon_values(&self) -> impl Iterator<Item = &str> {
        self.form
            .fields
            .iter()
            .zip(&self.controls)
            .filter_map(|(field, control)| match control {
                Control::Icon { value, .. } if !value.is_empty() => Some(value.as_str()),
                Control::Icon { .. } => field.unset.as_ref().map(|unset| unset.icon.as_str()),
                _ => None,
            })
            .filter(|named| !named.is_empty())
    }

    /// The fields drawn, in order: shown (`shows`), and while the form
    /// waits, its links alone. Each is a row of the form's scrolled body,
    /// after its intro and what it waits for (`render`).
    fn drawn(&self, values: &Values) -> Vec<usize> {
        let waiting = self.form.waiting.is_some();
        self.form
            .fields
            .iter()
            .enumerate()
            .filter(|(_, field)| !waiting || matches!(field.kind, Kind::Link))
            // An icon drawn inside the field it decorates is no row.
            .filter(|(_, field)| field.inside.is_none())
            .filter(|(_, field)| self.shows(field, values))
            .map(|(at, _)| at)
            .collect()
    }

    /// Scroll the form to the row of the field that has the keyboard (Tab
    /// reached it below or above what the form shows), or to More
    /// Options: the offset is settled in the rows' prepaint, where their
    /// bounds are real (`ScrollHandle::scroll_to_item`), the frame the
    /// keyboard's move asks for showing it.
    pub(crate) fn reveal_focused(&self, window: &Window, cx: &gpui::App) {
        let values = self.values(cx);
        let drawn = self.drawn(&values);
        // The body's rows before the fields: its intro, what it waits for.
        let first =
            usize::from(!self.form.intro.is_empty()) + usize::from(self.form.waiting.is_some());
        let holds = |at: usize| {
            let control = self.controls.get(at);
            control.is_some_and(|control| {
                control
                    .stops(cx)
                    .iter()
                    .chain(&control.holding_its_list(cx))
                    .any(|focus| focus.is_focused(window))
            }) || self
                .forget
                .get(at)
                .and_then(Option::as_ref)
                .is_some_and(|forget| forget.is_focused(window))
        };
        let row = drawn.iter().position(|&at| holds(at)).or_else(|| {
            (self.more_focus.is_focused(window) && self.folded() > 0).then_some(drawn.len())
        });
        if let Some(row) = row {
            self.scroll.scroll_to_item(first + row);
        }
    }

    /// Fold the list unfolded once the keyboard is in none of what holds
    /// it (its field, its button), and say so. Tab asks it at once, as it
    /// moves the keyboard (`Shell::walk_dialog`): heard only on blur, which
    /// comes once the frame showing where the keyboard went is drawn, the
    /// list stood a frame longer over what follows, and a press right
    /// after Tab (on the form's answer) chose a row of it instead.
    pub(crate) fn fold_left(&mut self, window: &Window, cx: &gpui::App) -> bool {
        let Some(at) = self.open else {
            return false;
        };
        let held = self.controls.get(at).is_some_and(|control| {
            control
                .holding_its_list(cx)
                .iter()
                .any(|focus| focus.is_focused(window))
        }) || self.icons.as_ref().is_some_and(|grid| {
            use gpui::Focusable as _;
            grid.at == at && grid.filter.read(cx).focus_handle(cx).is_focused(window)
        });
        if held {
            return false;
        }
        self.open = None;
        self.typed = false;
        self.offered = false;
        true
    }

    /// The field whose list the arrows and Enter act on: a choice
    /// unfolded, else the form's pick.
    fn listed(&self) -> Option<usize> {
        self.open.or_else(|| {
            self.controls
                .iter()
                .position(|c| matches!(c, Control::Pick { .. }))
        })
    }

    /// The choices field `at` lists, as indices of its choices: a pick's
    /// those its filter leaves, a choice's those that match what is typed
    /// in it. A choice that may take any text holds its value as text: as
    /// given or chosen, nothing typed since, it lists every choice, so
    /// that unfolding it offers the others.
    fn shown_of(&self, at: usize, cx: &gpui::App) -> Option<Vec<usize>> {
        let field = self.form.fields.get(at)?;
        match self.controls.get(at)? {
            Control::Pick { shown, .. } => Some(shown.clone()),
            Control::Choice {
                input,
                value,
                shows,
                ..
            } => {
                let typed = input
                    .as_ref()
                    .map(|input| input.read(cx).text().to_owned())
                    .filter(|typed| typed != value && Some(typed) != shows.as_ref())
                    .unwrap_or_default();
                Some(matching(choices(field), &typed))
            }
            // A row drawn as a dropdown lists all its choices, in order.
            Control::Row { .. } => Some((0..choices(field).len()).collect()),
            Control::Save { .. } => Some((0..self.save_rows(at, cx).len()).collect()),
            _ => None,
        }
    }

    /// The highlight in field `at`'s list: a pick's own, else the
    /// unfolded choice's.
    fn picker_of(&mut self, at: usize) -> &mut Picker {
        match self.controls.get_mut(at) {
            Some(Control::Pick { picker, .. }) => picker,
            _ => &mut self.picker,
        }
    }

    fn highlight_of(&self, at: usize) -> Picker {
        match self.controls.get(at) {
            Some(Control::Pick { picker, .. }) => *picker,
            _ => self.picker,
        }
    }

    /// The row of field `at`'s list Enter chooses: none while it lists
    /// what was typed in a choice that takes any text (`typed`).
    fn highlighted(&self, at: usize) -> Option<usize> {
        match self.controls.get(at) {
            Some(Control::Pick { picker, .. }) => Some(picker.highlighted),
            _ => (!self.typed).then_some(self.picker.highlighted),
        }
    }
}

/// The choices of a choice, a pick or a row.
fn choices(field: &Field) -> &[Choice] {
    field.choices()
}

/// Which of `choices` match `typed`, best first: all, in their order, for
/// nothing typed.
fn matching(choices: &[Choice], typed: &str) -> Vec<usize> {
    // Matched as the window says them.
    modal::fuzzy(choices, typed, |c| {
        format!(
            "{} {} {} {}",
            c.shown().say(),
            c.aside.say(),
            c.value,
            c.detail.say()
        )
    })
}

impl Shell {
    /// Show the forms plugins asked (`forms`) once no other dialog holds
    /// the keyboard, one at a time, the first first; let go of one whose
    /// asker stopped waiting (a sign-in done, a connection cancelled).
    pub fn ask_forms(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // What a Save field's worker read, its wake brought here.
        if self.form.as_mut().is_some_and(FormState::save_took) {
            cx.notify();
        }
        let app = std::sync::Arc::clone(&self.app);
        self.forms.retain(|asked| app.form_waits(asked.id));
        if let Some(id) = self.form.as_ref().map(|f| f.id)
            && !app.form_waits(id)
        {
            self.close_form(window, cx);
        }
        if self.form.is_some() || self.modal_open_beside_settings() || self.review_focus.is_some() {
            return;
        }
        if let Some(asked) = self.forms.pop_front() {
            self.open_form(asked, window, cx);
        }
    }

    fn open_form(&mut self, asked: Asked, window: &mut Window, cx: &mut Context<Self>) {
        let give_back = FocusReturn::capture(window, cx);
        let mut subs = Vec::new();
        let mut controls = Vec::new();
        let mut helps = Vec::new();
        let mut forget = Vec::new();
        let mut first: Option<FocusHandle> = None;
        let waiting = asked.form.waiting.is_some();
        for (at, field) in asked.form.fields.iter().enumerate() {
            // A text field that says what it takes (ADR-137): its `?`, F1
            // and the list under it.
            let help = match (&field.kind, &field.reference) {
                (Kind::Text, Some(said)) if !said.is_empty() => Some(FieldHelp::new(
                    field.key.clone(),
                    Some(Rc::new(said.clone())),
                )),
                _ => None,
            };
            let control = match &field.kind {
                Kind::Text | Kind::Integer { .. } | Kind::Secret { .. } => {
                    let placeholder = match field.kind {
                        Kind::Secret { kept: true } => words!(
                            form_secret_kept = "Kept: type another to replace it",
                            note = "In the empty field of a password or a key Skwir keeps \
                                    already: typing one replaces it."
                        ),
                        _ => field.placeholder.clone(),
                    };
                    let helped = help.is_some();
                    let input =
                        self.form_input(field, placeholder, at, helped, &mut subs, window, cx);
                    Control::Input(input)
                }
                Kind::Pairs => Control::Pairs {
                    pairs: pairs_of(&field.value)
                        .into_iter()
                        .map(|(name, value)| {
                            Shell::form_pair(&field.title, at, name, value, window, cx)
                        })
                        .collect(),
                    add: cx.focus_handle(),
                },
                Kind::Toggle => Control::Toggle {
                    on: field.value == "true",
                    focus: cx.focus_handle(),
                },
                Kind::Choice { open, .. } => {
                    // Shown by its choice's words, which may not be it.
                    let shows = choices(field)
                        .iter()
                        .find(|choice| choice.value == field.value)
                        .map(|choice| choice.shown().say());
                    Control::Choice {
                        value: field.value.clone(),
                        focus: cx.focus_handle(),
                        // Its example while empty, as a text field's.
                        input: open.then(|| {
                            let placeholder = field.placeholder.clone();
                            let mut as_shown = field.clone();
                            if let Some(said) = &shows {
                                as_shown.value.clone_from(said);
                            }
                            self.form_input(
                                &as_shown,
                                placeholder,
                                at,
                                false,
                                &mut subs,
                                window,
                                cx,
                            )
                        }),
                        shows: shows.filter(|_| *open),
                    }
                }
                Kind::Pick { choices } => {
                    let filter = words!(
                        form_type_to_filter = "Type to filter",
                        note = "In the empty field above a list of choices: what is typed \
                                narrows the list."
                    );
                    let input = self.form_input(field, filter, at, false, &mut subs, window, cx);
                    input.update(cx, |i, cx| i.set_text(String::new(), cx));
                    // A pick starts on the choice the asker gave.
                    let mut picker = Picker::default();
                    if let Some(at) = choices.iter().position(|c| c.value == field.value) {
                        picker.go(ListMove::First, choices.len());
                        for _ in 0..at {
                            picker.step(1, choices.len());
                        }
                    }
                    Control::Pick {
                        input,
                        shown: (0..choices.len()).collect(),
                        picker,
                    }
                }
                Kind::Link => Control::Link {
                    focus: cx.focus_handle(),
                },
                Kind::Icon => Control::Icon {
                    value: field.value.clone(),
                    focus: cx.focus_handle(),
                },
                Kind::Row { choices } => Control::Row {
                    // One is always chosen: the asker's, else the first.
                    value: if choices.iter().any(|c| c.value == field.value) {
                        field.value.clone()
                    } else {
                        choices.first().map(|c| c.value.clone()).unwrap_or_default()
                    },
                    focus: cx.focus_handle(),
                },
                // Its name put there once every field is (`save_open`).
                Kind::Save { .. } => {
                    let input = self.form_input(
                        field,
                        field.placeholder.clone(),
                        at,
                        false,
                        &mut subs,
                        window,
                        cx,
                    );
                    // Its popover folded, its name given back, once it is
                    // left.
                    subs.push(TextInput::on_left(
                        &input,
                        window,
                        cx,
                        move |this, window, cx| {
                            this.save_left(at, window, cx);
                        },
                    ));
                    Control::Save {
                        input,
                        focus: cx.focus_handle(),
                        settled: String::new(),
                        put: String::new(),
                    }
                }
            };
            // The keyboard starts in a field typed in, never on an icon's
            // button before it.
            if first.is_none() && !field.advanced && !waiting && !matches!(field.kind, Kind::Icon) {
                first = control.stops(cx).into_iter().next();
            }
            // Its list unfolded folds once the keyboard leaves it (Tab), as
            // a Save field's does (`save_left`).
            // Its field is left only for something else than its own menu.
            let its_field = control.its_field().cloned();
            let field_handle = its_field.as_ref().map(|input| {
                use gpui::Focusable as _;
                input.read(cx).focus_handle(cx)
            });
            for held in control.holding_its_list(cx) {
                if field_handle.as_ref() == Some(&held) {
                    continue;
                }
                subs.push(cx.on_blur(&held, window, move |this, window, cx| {
                    this.form_left(at, window, cx);
                }));
            }
            if let Some(input) = its_field {
                subs.push(TextInput::on_left(
                    &input,
                    window,
                    cx,
                    move |this, window, cx| {
                        this.form_left(at, window, cx);
                    },
                ));
            }
            controls.push(control);
            helps.push(help);
            forget.push(
                matches!(field.kind, Kind::Secret { kept: true } if !field.required)
                    .then(|| cx.focus_handle()),
            );
        }
        let described: Vec<Option<Described>> = asked
            .form
            .fields
            .iter()
            .map(|field| field.describe.is_some().then(Described::default))
            .collect();
        // A kept secret forgotten before the form was asked again.
        let forgotten: std::collections::BTreeSet<usize> = asked
            .form
            .fields
            .iter()
            .enumerate()
            .filter(|(at, field)| {
                field.value == skwir_core::form::SECRET_FORGOTTEN
                    && forget.get(*at).is_some_and(Option::is_some)
            })
            .map(|(at, _)| at)
            .collect();
        for &at in &forgotten {
            if let Some(Control::Input(input)) = controls.get(at) {
                let unset = form_secret_not_set();
                input.update(cx, |input, cx| input.set_placeholder(unset, cx));
            }
        }
        let state = FormState {
            id: asked.id,
            refusal: asked.form.error.clone(),
            form: asked.form,
            described,
            icons: None,
            controls,
            helps,
            forget,
            forgotten,
            more: false,
            more_focus: cx.focus_handle(),
            open: None,
            picker: Picker::default(),
            typed: false,
            read: save::Reads::default(),
            reading: Latest::default(),
            list_scroll: gpui::ScrollHandle::new(),
            list_anchor: crate::elements::popover::PopoverAnchor::default(),
            offered: false,
            back_focus: cx.focus_handle(),
            cancel_focus: cx.focus_handle(),
            accept_focus: cx.focus_handle(),
            scroll: gpui::ScrollHandle::new(),
            give_back,
            _subs: subs,
        };
        // A form with no field to fill (a question, a wait): its answer has
        // the keyboard, or its Cancel while it waits.
        let focus = first.unwrap_or_else(|| {
            if state.form.waiting.is_some() {
                state.cancel_focus.clone()
            } else {
                state.accept_focus.clone()
            }
        });
        self.form = Some(state);
        self.save_open(cx);
        // What the text given comes to, said before anything is typed.
        self.form_describe_all(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Ask again what every field that says so comes to (`Field::describe`):
    /// what it says may read any of the form's fields (a custom action's
    /// command line runs once for each item, or given the folder shown,
    /// as Shows for says), so it is asked again whenever one changes.
    fn form_describe_all(&mut self, cx: &mut Context<Self>) {
        let described: Vec<usize> = self
            .form
            .as_ref()
            .map(|form| {
                (0..form.described.len())
                    .filter(|&at| form.described[at].is_some())
                    .collect()
            })
            .unwrap_or_default();
        for at in described {
            self.form_describe(at, cx);
        }
    }

    /// What a field holds changed, other than by typing in it (a choice
    /// chosen, a switch turned, a pair taken out): a file to write's name
    /// follows (`save_follow`), and what fields come to is said again.
    fn form_changed(&mut self, cx: &mut Context<Self>) {
        self.save_follow(cx);
        self.form_describe_all(cx);
    }

    /// Ask what field `at`'s text comes to (`Field::describe`), on a
    /// worker: a data command alone, as it runs at each key before anyone
    /// answers (ADR-137, 5), given what the form's fields hold but its
    /// secrets, which no command is given as they are typed. Taken by
    /// `sync_form_described`.
    fn form_describe(&mut self, at: usize, cx: &mut Context<Self>) {
        let app = std::sync::Arc::clone(&self.app);
        // Said in this window alone.
        let wake = self.waker();
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let Some(field) = form.form.fields.get(at) else {
            return;
        };
        let Some(command) = field.describe.clone() else {
            return;
        };
        if field.secret() || !app.commands.get(&command).is_some_and(|spec| spec.data) {
            return;
        }
        let mut values = form.values(cx);
        let text = values.get(&field.key).trim().to_owned();
        let secrets: std::collections::BTreeSet<&str> = form
            .form
            .fields
            .iter()
            .filter(|field| field.secret())
            .map(|field| field.key.as_str())
            .collect();
        values.0.retain(|key, _| !secrets.contains(key.as_str()));
        let Some(described) = form.described.get_mut(at).and_then(Option::as_mut) else {
            return;
        };
        let worker = std::sync::Arc::clone(&app);
        described.asked.ask_waking(
            &app,
            skwir_core::scheduler::Lane::SHARED,
            app.lifetime(),
            skwir_core::scheduler::Priority::Visible,
            "form-describe",
            wake,
            move |_| {
                let invocation = skwir_core::command::Invocation::with_args(
                    command.as_str(),
                    &serde_json::json!({ "text": text, "values": values.0 }),
                );
                let said = match worker.dispatch(&invocation) {
                    // Words as their data (`Words::to_data`).
                    Ok(skwir_core::command::Outcome::Value(v)) => Ok(v
                        .get("says")
                        .and_then(|says| serde_json::from_value::<Words>(says.clone()).ok())
                        .as_ref()
                        .map(Words::say)
                        .unwrap_or_default()),
                    Ok(_) => Ok(String::new()),
                    Err(e) => Err(Words::of_error(e).say()),
                };
                (text, said)
            },
        );
    }

    /// Unfold the grid of icon field `at` under it: Skwir's icons at once,
    /// the theme's once a worker read their names; the keyboard in its
    /// filter, its icon highlighted.
    fn form_icon_unfold(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let app = std::sync::Arc::clone(&self.app);
        let wake = self.waker();
        let Some(form) = self.form.as_mut() else {
            return;
        };
        if form.open == Some(at) {
            form.open = None;
            cx.notify();
            return;
        }
        let Some(Control::Icon { value, .. }) = form.controls.get(at) else {
            return;
        };
        let value = value.clone();
        // What the asker has it open on (`Field::filtered`): a folder's
        // icons first, the filter the user's to change.
        let filtered = form
            .form
            .fields
            .get(at)
            .map(|field| field.filtered.clone())
            .unwrap_or_default();
        let filter = cx.new(|cx| {
            let mut input = TextInput::new(
                words!(
                    form_icons_filter = "Filter icons",
                    note = "The field above the grid of icons: what is typed narrows it."
                ),
                cx,
            );
            input.set_label(words!(
                form_icons_filter_label = "Filter the icons",
                note = "What a screen reader calls the field above the grid of icons."
            ));
            if !filtered.is_empty() {
                input.set_text(filtered.clone(), cx);
            }
            input
        });
        let sub = cx.subscribe_in(
            &filter,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Changed => this.form_icons_typed(cx),
                InputEvent::Submit => this.form_icon_choose(None, window, cx),
                InputEvent::Cancel => this.form_cancel(window, cx),
            },
        );
        let unset = form
            .form
            .fields
            .get(at)
            .and_then(|field| field.unset.clone());
        let mut grid = icons::Grid {
            at,
            filter,
            scroll: gpui::UniformListScrollHandle::new(),
            unset,
            reading: Latest::default(),
            cells: icons::Cells::default(),
            held: value.clone(),
            moved: false,
            _sub: sub,
        };
        // What the theme has, on a worker: its names read once a theme,
        // then from memory, and folded for the filter.
        grid.reading.ask_waking(
            &app,
            skwir_core::scheduler::Lane::SHARED,
            app.lifetime(),
            skwir_core::scheduler::Priority::Visible,
            "form-icon-names",
            wake,
            |_| std::sync::Arc::new(icons::ThemeNames::of(skwir_platform::icons::names())),
        );
        grid.refilter(&filtered);
        grid.cells.highlight_named(&value);
        grid.scroll.scroll_to_item(
            grid.cells.line_of(grid.cells.highlighted),
            gpui::ScrollStrategy::Center,
        );
        let focus = {
            use gpui::Focusable as _;
            grid.filter.read(cx).focus_handle(cx)
        };
        form.icons = Some(grid);
        form.open = Some(at);
        form.typed = false;
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The theme's icon names read: the grid shows them, and the icon its
    /// field holds highlighted in sight where it is one of them, unless
    /// the keys moved or typed since it unfolded.
    pub(crate) fn sync_form_icons(&mut self, cx: &mut Context<Self>) {
        // No grid unfolded (chosen, Escape, Tab away, the form gone): what
        // one drew of the theme's is given back as the next frame begins.
        let unfolded = self.form.as_ref().is_some_and(|form| {
            form.icons
                .as_ref()
                .is_some_and(|grid| form.open == Some(grid.at))
        });
        if !unfolded {
            self.icons.forget_apart();
        }
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let Some(grid) = form.icons.as_mut() else {
            return;
        };
        if let Some(names) = grid.reading.take() {
            let typed = grid.filter.read(cx).text().to_owned();
            let held = (!grid.moved).then_some(grid.held.as_str());
            if grid.cells.arrived(names, &typed, held) {
                grid.scroll.scroll_to_item(
                    grid.cells.line_of(grid.cells.highlighted),
                    gpui::ScrollStrategy::Center,
                );
            }
            cx.notify();
        }
    }

    /// What is typed in the grid's filter: the cells it leaves, the one
    /// highlighted in sight (what Enter chooses), the first line where it
    /// is on none.
    fn form_icons_typed(&mut self, cx: &mut Context<Self>) {
        let Some(grid) = self.form.as_mut().and_then(|form| form.icons.as_mut()) else {
            return;
        };
        let typed = grid.filter.read(cx).text().to_owned();
        grid.refilter(&typed);
        grid.moved = true;
        grid.scroll.scroll_to_item(
            grid.cells.line_of(grid.cells.highlighted),
            gpui::ScrollStrategy::Nearest,
        );
        cx.notify();
    }

    /// The grid open, if any: the form's unfolded list is its field.
    fn form_grid(&mut self) -> Option<&mut icons::Grid> {
        let form = self.form.as_mut()?;
        let open = form.open?;
        form.icons.as_mut().filter(|grid| grid.at == open)
    }

    /// Up, Down, the page keys and the ends in the grid open, the keyboard
    /// in its filter: from line to line, headings passed over, stopping at
    /// the first (none) and the last. Whether a grid took the move.
    fn form_icons_move(&mut self, mv: ListMove, cx: &mut Context<Self>) -> bool {
        let Some(grid) = self.form_grid() else {
            return false;
        };
        grid.moved = true;
        match mv {
            ListMove::By(delta) => {
                grid.cells.lines_by(delta);
            }
            ListMove::Page(delta) => {
                grid.cells.lines_by(delta * icons::LINES as isize);
            }
            ListMove::First => grid.cells.go_to_end(false),
            ListMove::Last => grid.cells.go_to_end(true),
        }
        let line = grid.cells.line_of(grid.cells.highlighted);
        grid.scroll
            .scroll_to_item(line, gpui::ScrollStrategy::Nearest);
        cx.notify();
        true
    }

    /// Left and Right in the grid open, from its filter: a cell before or
    /// after. Whether a grid took them (none open: the caret keeps them).
    pub(crate) fn form_icons_across(&mut self, across: isize, cx: &mut Context<Self>) -> bool {
        let Some(grid) = self.form_grid() else {
            return false;
        };
        grid.cells.across(across);
        grid.moved = true;
        let line = grid.cells.line_of(grid.cells.highlighted);
        grid.scroll
            .scroll_to_item(line, gpui::ScrollStrategy::Nearest);
        cx.notify();
        true
    }

    /// Choose cell `cell` of the grid open (clicked), else the one
    /// highlighted: its field names it, the grid folds, the keyboard back
    /// on its button.
    fn form_icon_choose(
        &mut self,
        cell: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let Some(open) = form.open else {
            return;
        };
        let Some(grid) = form.icons.as_ref().filter(|grid| grid.at == open) else {
            return;
        };
        let Some(chosen) = grid
            .cells
            .cell(cell.unwrap_or(grid.cells.highlighted))
            .map(|cell| cell.named())
        else {
            return;
        };
        if let Some(Control::Icon { value, focus }) = form.controls.get_mut(open) {
            *value = chosen;
            let focus = focus.clone();
            window.focus(&focus, cx);
        }
        // What an icon chosen is given in place of: a picture's path,
        // emptied (`Field::clears`).
        let cleared = form
            .form
            .fields
            .get(open)
            .and_then(|field| field.clears.as_deref());
        let cleared = cleared.and_then(|key| form.form.fields.iter().position(|f| f.key == key));
        if let Some(Control::Input(input)) = cleared.and_then(|at| form.controls.get(at)) {
            input.update(cx, |input, cx| input.set_text(String::new(), cx));
        }
        form.open = None;
        form.refusal = None;
        self.form_changed(cx);
        cx.notify();
    }

    /// Take what the form's fields' texts were said to come to, as the
    /// core wakes the window.
    pub(crate) fn sync_form_described(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let mut took = false;
        for described in form.described.iter_mut().flatten() {
            if let Some(said) = described.asked.take() {
                described.said = Some(said);
                took = true;
            }
        }
        if took {
            cx.notify();
        }
    }

    /// The text field of `field`, the `at`th, holding its value: Enter
    /// answers the form (or picks from its list), Escape cancels it; first,
    /// where it says what it takes (`helped`), its list takes them.
    #[allow(clippy::too_many_arguments)] // one field of the form being opened
    fn form_input(
        &self,
        field: &Field,
        placeholder: Words,
        at: usize,
        helped: bool,
        subs: &mut Vec<Subscription>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextInput> {
        let input = cx.new(|cx| {
            let mut input = TextInput::new(placeholder, cx);
            // Named by its label, as assistive technology reads it.
            input.set_label(field.title.clone());
            input.set_masked(field.secret());
            if !field.secret() {
                input.set_text(field.value.clone(), cx);
            }
            input
        });
        subs.push(Shell::form_input_events(&input, at, helped, window, cx));
        input
    }

    /// What a text field of field `at` hears: Enter answers the form (or
    /// picks from its list), Escape cancels it, a change filters its list;
    /// where it says what it takes (`helped`), what it lists takes Enter
    /// the arrows chose a row for, and Escape, first (ADR-137).
    fn form_input_events(
        input: &Entity<TextInput>,
        at: usize,
        helped: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe_in(
            input,
            window,
            move |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Submit => {
                    if !(helped && crate::reference::on_submit(this, input.entity_id(), window, cx))
                    {
                        this.form_enter(Some(at), window, cx);
                    }
                }
                InputEvent::Cancel => {
                    if !(helped && crate::reference::on_cancel(this, input.entity_id(), window, cx))
                    {
                        this.form_cancel(window, cx);
                    }
                }
                InputEvent::Changed => this.form_typed(at, cx),
            },
        )
    }

    /// A pair of field `at`, whose title is `title`: its name and its
    /// value, each a field Enter answers the form from, named to a screen
    /// reader by the field's title and what it holds.
    fn form_pair(
        title: &Words,
        at: usize,
        name: String,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Pair {
        let mut field = |text: String, placeholder: Words, label: Words| {
            let input = cx.new(|cx| {
                let mut input = TextInput::new(placeholder, cx);
                input.set_label(label);
                input.set_text(text, cx);
                input
            });
            let sub = Shell::form_input_events(&input, at, false, window, cx);
            (input, sub)
        };
        let (name, name_heard) = field(
            name,
            words!(
                form_pair_name = "Name",
                note = "The placeholder of the first field of a name and value pair in a form \
                        (an HTTP header's name)."
            ),
            words!(
                form_pair_name_of = "{ $field }: name",
                field = title.clone(),
                note = "What a screen reader calls the first field of a name and value pair in \
                        a form; field: the form's field the pairs are (Headers)."
            ),
        );
        let (value, value_heard) = field(
            value,
            words!(
                form_pair_value = "Value",
                note = "The placeholder of the second field of a name and value pair in a form \
                        (an HTTP header's value)."
            ),
            words!(
                form_pair_value_of = "{ $field }: value",
                field = title.clone(),
                note = "What a screen reader calls the second field of a name and value pair in \
                        a form; field: the form's field the pairs are (Headers)."
            ),
        );
        Pair {
            name,
            value,
            remove: cx.focus_handle(),
            _subs: [name_heard, value_heard],
        }
    }

    /// Another empty pair at the end of field `at`, its name taking the
    /// keyboard.
    /// Forget the kept secret of field `at` once the form is answered: its
    /// field says it is not set, and holds the keyboard.
    fn form_forget(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        use gpui::Focusable as _;
        let Some(state) = self.form.as_mut() else {
            return;
        };
        state.forgotten.insert(at);
        if let Some(Control::Input(input)) = state.controls.get(at) {
            let unset = form_secret_not_set();
            input.update(cx, |input, cx| {
                input.set_text(String::new(), cx);
                input.set_placeholder(unset, cx);
            });
            window.focus(&input.read(cx).focus_handle(cx), cx);
        }
        cx.notify();
    }

    fn form_pair_add(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        use gpui::Focusable as _;
        let Some(title) = self
            .form
            .as_ref()
            .and_then(|f| f.form.fields.get(at))
            .map(|field| field.title.clone())
        else {
            return;
        };
        let pair = Shell::form_pair(&title, at, String::new(), String::new(), window, cx);
        let focus = pair.name.read(cx).focus_handle(cx);
        if let Some(Control::Pairs { pairs, .. }) =
            self.form.as_mut().and_then(|f| f.controls.get_mut(at))
        {
            pairs.push(pair);
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// Take pair `index` out of field `at`. The keyboard it held stays in
    /// the form: on the Remove of the pair now in its place, else of the
    /// one before, else on Add.
    fn form_pair_remove(
        &mut self,
        at: usize,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let Some(Control::Pairs { pairs, add }) = form.controls.get_mut(at) else {
            return;
        };
        if index >= pairs.len() {
            return;
        }
        let gone = pairs.remove(index);
        let held = gone.remove.is_focused(window)
            || gone.name.read(cx).is_focused(window)
            || gone.value.read(cx).is_focused(window);
        if held {
            let next = pairs
                .get(index)
                .or_else(|| pairs.get(index.checked_sub(1)?))
                .map_or_else(|| add.clone(), |pair| pair.remove.clone());
            window.focus(&next, cx);
        }
        form.refusal = None;
        self.form_describe_all(cx);
        cx.notify();
    }

    /// The list of row `at`, drawn as a dropdown, folded: the row is drawn
    /// as segments again.
    fn form_fold_row(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(form) = self.form.as_mut()
            && form.open == Some(at)
        {
            form.open = None;
            form.typed = false;
            cx.notify();
        }
    }

    /// What was typed in field `at` changed: its list is filtered again
    /// (a file to write's folder read, to complete).
    fn form_typed(&mut self, at: usize, cx: &mut Context<Self>) {
        self.form_describe_all(cx);
        let Some(form) = self.form.as_mut() else {
            return;
        };
        form.refusal = None;
        let Some(field) = form.form.fields.get(at) else {
            return;
        };
        match form.controls.get_mut(at) {
            Some(Control::Pick {
                input,
                shown,
                picker,
            }) => {
                *shown = matching(choices(field), input.read(cx).text());
                *picker = Picker::default();
            }
            Some(Control::Choice { input: Some(_), .. }) => {
                form.open = Some(at);
                form.picker = Picker::default();
                form.typed = true;
            }
            // What the window put there itself (a folder chosen, the
            // folder above) is no typing; its folder is read all the same,
            // where the read before did not answer.
            Some(Control::Save { input, put, .. }) if input.read(cx).text() == put.as_str() => {
                self.save_read(at, cx);
            }
            Some(Control::Save { .. }) => {
                form.open = Some(at);
                form.picker = Picker::default();
                form.typed = true;
                form.offered = false;
                form.list_scroll.scroll_to_item(0);
                self.save_read(at, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    /// Enter: in a field whose list is shown, its highlighted choice;
    /// elsewhere, or with none highlighted (what was typed in a choice
    /// that takes any text), the form's answer.
    fn form_enter(&mut self, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        if form.form.waiting.is_some() {
            return;
        }
        if let (Some(at), Some(open)) = (at, form.open)
            && at == open
        {
            if form.highlighted(at).is_some() {
                self.form_choose(None, window, cx);
                return;
            }
            form.open = None;
            form.typed = false;
        }
        self.form_answer(false, window, cx);
    }

    /// Choose from a list: `clicked`, a row of what field's list shows,
    /// else the highlighted choice of the list the keys act on
    /// (`FormState::listed`). A pick answers the form with it.
    fn form_choose(
        &mut self,
        clicked: Option<(usize, usize)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let Some(at) = clicked.map(|(at, _)| at).or_else(|| form.listed()) else {
            return;
        };
        // A row of a list folded since the frame the press was aimed at
        // (Tab moved on, the next frame not drawn yet) chooses nothing.
        let shown =
            form.open == Some(at) || matches!(form.controls.get(at), Some(Control::Pick { .. }));
        if clicked.is_some() && !shown {
            return;
        }
        if let Some(Control::Save { .. }) = form.controls.get(at) {
            if let Some((_, row)) = clicked {
                form.picker.highlighted = row;
                form.typed = false;
            }
            let rows = form.save_rows(at, cx);
            if let Some(row) = form.highlighted(at).and_then(|row| rows.get(row)) {
                self.save_choose(at, row, cx);
            }
            return;
        }
        let Some(shown) = form.shown_of(at, cx) else {
            return;
        };
        if let Some((_, row)) = clicked {
            form.picker_of(at).highlighted = row;
            form.typed = false;
        }
        let Some(&chosen) = form.highlighted(at).and_then(|row| shown.get(row)) else {
            return;
        };
        let Some(field) = form.form.fields.get(at) else {
            return;
        };
        let Some(choice) = choices(field).get(chosen).cloned() else {
            return;
        };
        match form.controls.get_mut(at) {
            Some(Control::Pick { .. }) => {
                self.form_answer(false, window, cx);
                return;
            }
            // A row drawn as a dropdown: chosen as a click on its segment
            // chooses (a field it shows takes the keyboard), the keyboard
            // else back on the row.
            Some(Control::Row { focus, .. }) => {
                let focus = focus.clone();
                form.open = None;
                form.typed = false;
                window.focus(&focus, cx);
                self.form_row_click(at, &choice.value, window, cx);
                return;
            }
            Some(Control::Choice {
                value,
                input,
                focus,
                shows,
            }) => {
                value.clone_from(&choice.value);
                if let Some(input) = input {
                    // Its words, which may not be its value (Open With).
                    let said = choice.shown().say();
                    *shows = Some(said.clone());
                    input.update(cx, |i, cx| i.set_text(said, cx));
                } else {
                    window.focus(focus, cx);
                }
            }
            _ => {}
        }
        // What the choice brings along: the icon one of the user's
        // submenus has elsewhere, which its icon's button shows.
        for (key, set) in &choice.sets {
            let at = form.form.fields.iter().position(|f| f.key == *key);
            if let Some(Control::Icon { value, .. }) = at.and_then(|at| form.controls.get_mut(at)) {
                value.clone_from(set);
            }
        }
        form.open = None;
        form.typed = false;
        form.refusal = None;
        self.form_changed(cx);
        cx.notify();
    }

    /// Unfold or fold the list of choice `at`.
    fn form_unfold(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        form.typed = false;
        if form.open == Some(at) {
            form.open = None;
        } else {
            form.open = Some(at);
            // Highlighted on the value chosen, where the list shows it.
            let value = match form.controls.get(at) {
                Some(Control::Choice { value, .. } | Control::Row { value, .. }) => value.clone(),
                _ => String::new(),
            };
            form.picker = Picker::default();
            if let Some(field) = form.form.fields.get(at) {
                let all = choices(field);
                if let Some(row) = all.iter().position(|c| c.value == value) {
                    for _ in 0..row {
                        form.picker.step(1, all.len());
                    }
                }
            }
        }
        cx.notify();
    }

    /// `ui.list_move` while a form shows a list, or a row of choices has
    /// the keyboard (Up the one before, Down the one after): whether it
    /// took the move.
    pub(crate) fn form_move(
        &mut self,
        mv: ListMove,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.form_icons_move(mv, cx) {
            return true;
        }
        let Some(form) = self.form.as_mut() else {
            return false;
        };
        let row = form.open.is_none().then(|| {
            form.controls
                .iter()
                .position(|c| matches!(c, Control::Row { focus, .. } if focus.is_focused(window)))
        });
        if let Some(Some(at)) = row {
            let step = match mv {
                ListMove::By(delta) | ListMove::Page(delta) => delta,
                ListMove::First => isize::MIN,
                ListMove::Last => isize::MAX,
            };
            self.form_row_move(at, step, false, cx);
            return true;
        }
        // Down in a Save field whose popover is folded, or shows nothing
        // (nothing completes what was typed), unfolds its folders, as its
        // button does.
        if let Some(at) = form.save_focused(window, cx)
            && (form.listed().is_none() || form.save_rows(at, cx).is_empty())
        {
            form.open = Some(at);
            form.typed = false;
            form.offered = true;
            form.picker = Picker::default();
            form.list_scroll.scroll_to_item(0);
            cx.notify();
            return true;
        }
        let Some(at) = form.listed() else {
            return false;
        };
        let Some(shown) = form.shown_of(at, cx) else {
            return false;
        };
        if form.highlighted(at).is_none() {
            // From what was typed into the list: Down to its first row,
            // Up to its last; nothing to go to when nothing matches.
            if shown.is_empty() {
                return true;
            }
            form.typed = false;
            let into = match mv {
                ListMove::By(delta) | ListMove::Page(delta) if delta < 0 => ListMove::Last,
                _ => ListMove::First,
            };
            form.picker_of(at).go(into, shown.len());
        } else {
            form.picker_of(at).go(mv, shown.len());
        }
        // A Save field's popover scrolls: the row highlighted in view.
        if let (Some(Control::Save { .. }), Some(row)) =
            (form.controls.get(at), form.highlighted(at))
        {
            form.list_scroll.scroll_to_item(row);
        }
        cx.notify();
        true
    }

    /// Answer the form with what its fields hold, or Back: refused (a
    /// field needed is empty), it stays, saying why.
    fn form_answer(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let values = form.values(cx);
        // A path no file can be saved at is said under its field, and
        // holds the answer back.
        if !back && form.blocked(cx).is_some() {
            return;
        }
        if !back && let Some(refusal) = form.form.refusal_words(&values) {
            // What it names may be folded: shown.
            form.more = true;
            form.refusal = Some(refusal);
            cx.notify();
            return;
        }
        let id = form.id;
        let answer = if back {
            Answer::Back(values)
        } else {
            Answer::Accepted(values)
        };
        // Told before the form closes, which would tell it none.
        self.app.answer_form(id, Some(answer));
        self.close_form(window, cx);
    }

    /// Close the form unanswered: Escape, Cancel, a press outside.
    pub(crate) fn form_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.form.as_ref().and_then(|f| f.open);
        if let (Some(form), Some(at)) = (self.form.as_mut(), open) {
            // Escape folds a list first; an icon's grid gives the keyboard
            // back to its button.
            form.open = None;
            form.typed = false;
            if let Some(Control::Icon { focus, .. }) = form.controls.get(at) {
                window.focus(focus, cx);
            }
            cx.notify();
            return;
        }
        self.close_form(window, cx);
    }

    /// The keyboard left what held field `at`'s list unfolded (Tab, a
    /// field revealed): the list folded, but to the field's own button or
    /// back to its text. Never left hanging over the field that has the
    /// keyboard, whose arrows would move it.
    fn form_left(&mut self, at: usize, window: &Window, cx: &mut Context<Self>) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        if form.open == Some(at) && form.fold_left(window, cx) {
            // Heard as the frame that moved the keyboard ends, where a
            // notify alone is dropped: the frame after shows it folded.
            window.on_next_frame(|window, _| window.refresh());
            cx.notify();
        }
    }

    /// A press in the form outside the list unfolded: the list folded.
    fn form_fold(&mut self, cx: &mut Context<Self>) {
        if let Some(form) = self.form.as_mut()
            && form.open.is_some()
        {
            form.open = None;
            form.typed = false;
            form.offered = false;
            cx.notify();
        }
    }

    /// A choice of row `at` clicked: chosen, and a field to type in that it
    /// shows (Pages…'s pages, a PDF's Save as) takes the keyboard, as what
    /// the click asks for next. The arrows on the row move no keyboard.
    fn form_row_click(
        &mut self,
        at: usize,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = |form: &FormState, cx: &gpui::App| -> Vec<bool> {
            let values = form.values(cx);
            form.form
                .fields
                .iter()
                .map(|field| form.shows(field, &values))
                .collect()
        };
        let Some(before) = self.form.as_ref().map(|form| shown(form, cx)) else {
            return;
        };
        self.form_row_choose(at, value, cx);
        let Some(form) = self.form.as_ref() else {
            return;
        };
        let after = shown(form, cx);
        let revealed = (0..after.len()).find_map(|field| {
            if after[field] && !before.get(field).copied().unwrap_or(true) {
                match form.controls.get(field)? {
                    Control::Input(input) | Control::Save { input, .. } => Some(input.clone()),
                    _ => None,
                }
            } else {
                None
            }
        });
        if let Some(input) = revealed {
            use gpui::Focusable as _;
            let focus = input.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        }
    }

    /// Close the form and give the keyboard back to what had it. Its asker,
    /// if it still waits, hears no answer.
    pub fn close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = self.form.take() {
            self.app.answer_form(form.id, None);
            form.give_back.restore(window, &self.ui().focus, cx);
        }
        cx.notify();
        // The next one waiting, if any.
        self.ask_forms(window, cx);
    }

    /// Set the form open aside unanswered, first of those waiting, asked
    /// again from the start once no dialog holds the keyboard
    /// (`ask_forms`): Quit's question stands alone (`Shell::quit`).
    pub(crate) fn set_form_aside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mut form) = self.form.take() {
            let back = std::mem::replace(&mut form.give_back, FocusReturn::none());
            self.forms.push_front(form.into_asked());
            back.restore(window, &self.ui().focus, cx);
            cx.notify();
        }
    }

    fn form_toggle(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(Control::Toggle { on, .. }) =
            self.form.as_mut().and_then(|f| f.controls.get_mut(at))
        {
            *on = !*on;
            self.form_changed(cx);
            cx.notify();
        }
    }

    /// Choose `value` in row `at`.
    fn form_row_choose(&mut self, at: usize, value: &str, cx: &mut Context<Self>) {
        if let Some(form) = self.form.as_mut()
            && let Some(Control::Row { value: held, .. }) = form.controls.get_mut(at)
        {
            value.clone_into(held);
            form.refusal = None;
            self.form_changed(cx);
            cx.notify();
        }
    }

    /// Choose the choice `step` after the one row `at` holds (before it
    /// when negative), stopping at its ends; with `cycle`, the next one,
    /// past the last to the first (Space and Enter, as a segmented setting
    /// does).
    fn form_row_move(&mut self, at: usize, step: isize, cycle: bool, cx: &mut Context<Self>) {
        let Some(form) = self.form.as_ref() else {
            return;
        };
        let (Some(field), Some(Control::Row { value, .. })) =
            (form.form.fields.get(at), form.controls.get(at))
        else {
            return;
        };
        let all = choices(field);
        if all.is_empty() {
            return;
        }
        let last = all.len() - 1;
        let now = all.iter().position(|c| c.value == *value).unwrap_or(0);
        let next = if cycle {
            (now + 1) % all.len()
        } else if step < 0 {
            now.saturating_sub(step.unsigned_abs())
        } else {
            now.saturating_add(step.unsigned_abs()).min(last)
        };
        let chosen = all[next].value.clone();
        self.form_row_choose(at, &chosen, cx);
    }

    fn form_more(&mut self, cx: &mut Context<Self>) {
        if let Some(form) = self.form.as_mut() {
            form.more = !form.more;
            cx.notify();
        }
    }
}

pub fn render(shell: &Shell, window: &Window, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let state = shell.form.as_ref()?;
    let theme = cx.global::<Theme>().clone();
    let form = &state.form;
    let values = state.values(cx);
    let mut body = div()
        .id("form-fields")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&state.scroll)
        .flex()
        .flex_col()
        .gap_3()
        .pad_end(crate::sides::step(1.));
    if !form.intro.is_empty() {
        body = body.child(
            div()
                .text_body()
                .text_color(theme.text_muted)
                .child(form.intro.say()),
        );
    }
    if let Some(waiting) = &form.waiting {
        body = body.child(
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(controls::glyph("busy", theme.text_muted, 16.))
                // Wraps, beside its glyph.
                .child(div().flex_1().min_w_0().child(waiting.say())),
        );
    }
    for at in state.drawn(&values) {
        let (field, control) = (&form.fields[at], &state.controls[at]);
        body = body.child(field_row(
            shell, state, at, field, control, &values, &theme, window, cx,
        ));
    }
    let folded = state.folded();
    if folded > 0 && form.waiting.is_none() {
        let label: SharedString = if state.more {
            words!(
                form_fewer_options = "Fewer options",
                note = "A button at a form's end: fold its options again."
            )
        } else {
            words!(
                form_more_options = "More options ({ $count })",
                count = folded,
                note = "A button at a form's end: unfold its other options; count: how many."
            )
        }
        .say()
        .into();
        body = body.child(
            div().flex().child(modal::pressed(
                controls::button(
                    "form-more",
                    label,
                    Some(if state.more { "fold" } else { "unfold" }),
                    ButtonStyle::Plain,
                    &state.more_focus,
                    &theme,
                )
                .aria_expanded(state.more),
                |this, _, cx| this.form_more(cx),
                cx,
            )),
        );
    }
    let mut buttons = Vec::new();
    if form.back && form.waiting.is_none() {
        buttons.push(modal::pressed(
            controls::button(
                "form-back",
                words!(
                    form_back = "Back",
                    note = "A button of a form of several steps: go back to the step before."
                )
                .say(),
                None,
                ButtonStyle::Plain,
                &state.back_focus,
                &theme,
            ),
            |this, window, cx| this.form_answer(true, window, cx),
            cx,
        ));
    }
    buttons.push(modal::pressed(
        controls::button(
            "form-cancel",
            words!(
                form_cancel = "Cancel",
                note = "A button: close a form without answering it."
            )
            .say(),
            None,
            ButtonStyle::Plain,
            &state.cancel_focus,
            &theme,
        ),
        Shell::close_form,
        cx,
    ));
    if form.waiting.is_none() {
        let accept = form.accept_with(&values).say();
        // Held back while a path no file can be saved at is typed: said,
        // not offered, as the reason under its field says.
        if let Some(why) = state.blocked(cx) {
            buttons.push(modal::pressed(
                controls::inert_button("form-accept", accept, &state.accept_focus, &theme)
                    .when(shell.a11y, |d| d.aria_description(why.say())),
                |_, _, _| {},
                cx,
            ));
        } else {
            buttons.push(modal::pressed(
                controls::button(
                    "form-accept",
                    accept,
                    Some("check"),
                    ButtonStyle::Plain,
                    &state.accept_focus,
                    &theme,
                ),
                |this, window, cx| this.form_answer(false, window, cx),
                cx,
            ));
        }
    }
    let hint = if form.waiting.is_some() {
        words!(
            form_waiting_keys = "Escape to cancel",
            note = "The keys of a form while it waits (a sign-in in the browser)."
        )
    } else {
        words!(
            form_keys = "Enter to confirm, Escape to cancel",
            note = "The keys of a form."
        )
    }
    .say();
    // As tall as the room below its top allows but a tenth: a dialog of
    // pictures (Print…'s) fits a window 800 pixels high whole.
    // Tab completes a folder typed while there is one to complete.
    let mut context = gpui::KeyContext::default();
    context.add(keymap::FORM);
    if state.completes(window, cx) {
        context.add("completes");
    }
    // Left and Right step a grid's row while it shows (a field typed in
    // keeps them, deeper).
    if state.open.is_some() {
        context.add("lists");
    }
    // A press anywhere in it but in the field whose list is unfolded (and
    // that list) folds the list, as a press outside a menu closes it.
    let inside = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .p_3()
        .gap_3()
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, _, _, cx| this.form_fold(cx)),
        )
        .child(div().text_title().child(form.title.say()))
        .child(body)
        .children(state.refusal.as_ref().map(|refusal| {
            div()
                .id("form-refusal")
                .role(gpui::Role::Alert)
                .text_body()
                .text_color(theme.error)
                .child(refusal.say())
        }))
        .child(modal::footer(hint, buttons, &theme));
    let panel = modal::panel("form", 600., &theme)
        .when(shell.a11y, |d| d.aria_label(form.title.say()))
        .key_context(context)
        .max_h(relative(0.9))
        .child(inside);
    Some(modal::modal(panel, 80., 3, Shell::form_cancel, &theme, cx))
}

/// The button that unfolds a text field's list, inside the field at its
/// end, as a combobox draws it: down while the list is folded, up while
/// it is shown.
fn inner_chevron(
    id: SharedString,
    label: &Words,
    open: bool,
    focus: &FocusHandle,
    theme: &Theme,
) -> gpui::Stateful<gpui::Div> {
    controls::icon_button(
        id,
        if open { "chevron-up" } else { "chevron" },
        label.say(),
        focus,
        theme,
    )
    // Within the field's frame, as tall as its text allows.
    .size(crate::sizes::sized(controls::HEIGHT - 8.))
    .margin_end(gpui::px(-4.))
    .aria_expanded(open)
}

/// Field `at`: its label, its control, what it is.
#[allow(clippy::too_many_arguments)] // one field of one form, where it is drawn
fn field_row(
    shell: &Shell,
    state: &FormState,
    at: usize,
    field: &Field,
    control: &Control,
    values: &Values,
    theme: &Theme,
    window: &Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let label = div()
        .text_body()
        .font_weight(gpui::FontWeight::MEDIUM)
        .child(if field.required {
            words!(
                form_required = "{ $field } *",
                field = field.title.clone(),
                note = "A form's field that must be filled in, by its label (Name), marked."
            )
            .say()
        } else {
            field.title.say()
        });
    // A file to write says what its folder read tells, else its help.
    let note = matches!(control, Control::Save { .. })
        .then(|| state.save_note(at, field, cx))
        .flatten();
    // A path no file can be saved at marks its field, as its note says.
    let blocked = note.as_ref().is_some_and(|note| note.blocks);
    // What its text comes to (`Field::describe`), in place of its help
    // while it holds any: the latest said, until a newer one comes.
    let text = values.get(&field.key).trim();
    let said = state
        .described
        .get(at)
        .and_then(Option::as_ref)
        .and_then(|described| described.said.as_ref())
        .filter(|_| !text.is_empty());
    let help = match (note, said) {
        (Some(note), _) => Some(
            div()
                .text_small()
                // Red as the field's frame where it holds the answer back,
                // a warning's color where it only says something.
                .text_color(if note.blocks {
                    theme.error
                } else if note.warns {
                    theme.warning
                } else {
                    theme.text_muted
                })
                .child(note.text.say())
                .into_any_element(),
        ),
        (None, Some((of, said))) => {
            let (says, color) = match said {
                Ok(says) => (says.clone(), theme.text_muted),
                Err(why) => (why.clone(), theme.error),
            };
            // Heard as it is said of the text typed (a polite status).
            let heard = shell.a11y && of == text;
            Some(
                div()
                    .id(("form-said", at))
                    .role(gpui::Role::Status)
                    .aria_live(gpui::Live::Polite)
                    .when(heard, |d| d.aria_label(says.clone()))
                    .text_small()
                    .text_color(color)
                    .child(says)
                    .into_any_element(),
            )
        }
        (None, None) => (!field.help.is_empty()).then(|| {
            div()
                .text_small()
                .text_color(theme.text_muted)
                .child(field.help.say())
                .into_any_element()
        }),
    };
    let mut row = div().flex().flex_col().gap_1();
    match control {
        Control::Input(input) => {
            let focused = input.read(cx).is_focused(window);
            let start = start_of(shell, state, &field.key, values, theme, cx);
            let frame = controls::field_starting(input, None, focused, false, start, theme);
            // A field that says what it takes (ADR-137): its `?`, F1 and
            // the list under it.
            let frame = match state.helps.get(at).and_then(Option::as_ref) {
                Some(help) => crate::reference::with_help(
                    frame,
                    help,
                    input,
                    shell.keys_for("ui.field_reference", &serde_json::Value::Null),
                    window,
                    cx,
                ),
                None => frame,
            };
            // A kept secret that may be left empty: its Forget beside it.
            let forget = state
                .forget
                .get(at)
                .and_then(Option::as_ref)
                .filter(|_| !state.forgotten.contains(&at));
            row = row.child(label).child(match forget {
                Some(forget) => div()
                    .flex()
                    .items_center()
                    .gap(crate::sizes::sized(6.))
                    .child(div().flex_1().min_w_0().child(frame))
                    .child(modal::pressed(
                        controls::button(
                            SharedString::from(format!("form-forget-{at}")),
                            words!(
                                form_secret_forget = "Forget",
                                note = "A button beside a form's field holding a password or a \
                                    key Skwir keeps: once the form is answered, it is kept no \
                                    more."
                            )
                            .say(),
                            None,
                            ButtonStyle::Danger,
                            forget,
                            theme,
                        ),
                        move |this, window, cx| this.form_forget(at, window, cx),
                        cx,
                    ))
                    .into_any_element(),
                None => with_grid(
                    shell,
                    state,
                    &field.key,
                    values,
                    frame.into_any_element(),
                    window,
                    theme,
                    cx,
                ),
            });
        }
        Control::Icon { .. } => {
            let button = icon_button(shell, state, at, theme, cx);
            row = row.child(label).child(with_grid_of(
                shell,
                state,
                at,
                div().flex().child(button).into_any_element(),
                window,
                theme,
                cx,
            ));
        }
        Control::Pairs { pairs, add } => {
            row = row
                .child(label)
                .children(
                    pairs
                        .iter()
                        .enumerate()
                        .map(|(index, pair)| pair_line(at, index, pair, theme, window, cx)),
                )
                .child(
                    div().flex().child(modal::pressed(
                        controls::button(
                            SharedString::from(format!("form-pair-add-{at}")),
                            words!(
                                form_pair_add = "Add",
                                note = "A button under a form's name and value pairs (an HTTP \
                                    request's headers) that adds another."
                            )
                            .say(),
                            Some("plus"),
                            ButtonStyle::Plain,
                            add,
                            theme,
                        ),
                        move |this, window, cx| this.form_pair_add(at, window, cx),
                        cx,
                    )),
                );
        }
        Control::Toggle { on, focus } => {
            let title = SharedString::from(field.title.say());
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(modal::pressed(
                        controls::switch(
                            SharedString::from(format!("form-switch-{at}")),
                            *on,
                            focus,
                            theme,
                        )
                        .aria_label(title.clone()),
                        move |this, _, cx| this.form_toggle(at, cx),
                        cx,
                    ))
                    .child(
                        div()
                            .id(SharedString::from(format!("form-switch-label-{at}")))
                            .cursor_pointer()
                            .text_body()
                            .on_click(cx.listener(move |this, _, _, cx| this.form_toggle(at, cx)))
                            .child(title),
                    ),
            );
        }
        Control::Choice {
            value,
            focus,
            input,
            ..
        } => {
            let open = state.open == Some(at);
            let chosen = choices(field).iter().find(|c| c.value == *value);
            let shown = chosen.map_or_else(|| value.clone(), |c| c.shown().say());
            let aside = chosen.map(|c| c.aside.say()).unwrap_or_default();
            let picker = match input {
                Some(input) => {
                    let focused = input.read(cx).is_focused(window);
                    let start = start_of(shell, state, &field.key, values, theme, cx);
                    controls::field_starting(input, None, focused, false, start, theme)
                        .child(modal::pressed(
                            inner_chevron(
                                SharedString::from(format!("form-suggest-{at}")),
                                &words!(
                                    form_suggestions = "Suggestions",
                                    note = "The button at the end of a field that unfolds what \
                                            it suggests."
                                ),
                                open,
                                focus,
                                theme,
                            ),
                            move |this, _, cx| this.form_unfold(at, cx),
                            cx,
                        ))
                        .into_any_element()
                }
                None => modal::pressed(
                    controls::dropdown_aside(
                        SharedString::from(format!("form-choice-{at}")),
                        None,
                        if shown.is_empty() {
                            words!(
                                form_choose = "Choose…",
                                note = "A form's list of choices, while none is chosen."
                            )
                            .say()
                        } else {
                            shown
                        },
                        aside.into(),
                        focus,
                        theme,
                    )
                    .aria_label(field.title.say())
                    .aria_expanded(open),
                    move |this, window, cx| {
                        if this.form.as_ref().is_some_and(|f| f.open == Some(at)) {
                            this.form_choose(None, window, cx);
                        } else {
                            this.form_unfold(at, cx);
                        }
                    },
                    cx,
                )
                .into_any_element(),
            };
            row = row.child(label);
            row = if open {
                row.child(hung(shell, state, at, field, picker, theme, cx))
            } else {
                // The grid of the icon drawn inside it, while unfolded.
                row.child(with_grid(
                    shell, state, &field.key, values, picker, window, theme, cx,
                ))
            };
        }
        Control::Save { input, focus, .. } => {
            let open = state.open == Some(at);
            let focused = input.read(cx).is_focused(window);
            let rows = if open {
                state.save_rows(at, cx)
            } else {
                Rc::from([])
            };
            // The popover, under the line and over what follows; nothing
            // to offer, none, rather than one saying so.
            let popover =
                (!rows.is_empty()).then(|| save::popover(shell, state, at, &rows, theme, cx));
            row = row.child(label).child(
                div()
                    .relative()
                    .flex()
                    .child(
                        controls::field(input, None, focused, blocked, None, theme).child(
                            modal::pressed(
                                inner_chevron(
                                    SharedString::from(format!("form-folders-{at}")),
                                    &words!(
                                        form_unfold_folders = "Folders",
                                        note = "The button at the end of a field where a file \
                                                is saved that unfolds the folders it offers."
                                    ),
                                    open,
                                    focus,
                                    theme,
                                ),
                                move |this, window, cx| this.save_unfold(at, window, cx),
                                cx,
                            ),
                        ),
                    )
                    .children(popover),
            );
        }
        Control::Pick { input, .. } => {
            let focused = input.read(cx).is_focused(window);
            row = row
                .child(label)
                .child(controls::field(
                    input,
                    None,
                    focused,
                    false,
                    Some("search"),
                    theme,
                ))
                .child(choice_list(shell, state, at, field, PICK_ROWS, theme, cx));
        }
        Control::Row { value, focus } => {
            let open = state.open == Some(at);
            let control = choice_row(at, field, value, values, focus, open, theme, cx);
            row = row.child(label);
            // Its list, while it is drawn as a dropdown.
            row = if open {
                row.child(hung(shell, state, at, field, control, theme, cx))
            } else {
                row.child(control)
            };
        }
        Control::Link { focus } => {
            let url = field.value.clone();
            row = row.child(div().flex().child(modal::pressed(
                controls::button(
                    SharedString::from(format!("form-link-{at}")),
                    field.title.say(),
                    Some("link"),
                    ButtonStyle::Plain,
                    focus,
                    theme,
                ),
                move |this, _, cx| this.open_address(&url, cx),
                cx,
            )));
        }
    }
    // A press in the field whose list is unfolded, or in its list, leaves
    // the list as it is (`form_fold`).
    row.when(state.open == Some(at), |row| {
        row.on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
    })
    .children(help)
    .into_any_element()
}

/// Pair `index` of field `at`: its name, its value, wider, and the button
/// that removes it.
fn pair_line(
    at: usize,
    index: usize,
    pair: &Pair,
    theme: &Theme,
    window: &Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let field = |input: &Entity<TextInput>, share: f32| {
        let focused = input.read(cx).is_focused(window);
        // A name is shorter than its value: the two share the line two to
        // three, whatever is left to the button.
        controls::field(input, None, focused, false, None, theme).flex_basis(relative(share))
    };
    let (name, value) = (field(&pair.name, 0.4), field(&pair.value, 0.6));
    div()
        .flex()
        .items_center()
        .gap(sized(6.))
        .child(name)
        .child(value)
        .child(modal::pressed(
            controls::icon_button(
                // Known by its pair: one taken out, another stands at its
                // place.
                SharedString::from(format!(
                    "form-pair-remove-{at}-{}",
                    pair.name.entity_id().as_u64()
                )),
                "close",
                words!(
                    form_pair_remove = "Remove",
                    note = "The label of a button that takes a name and value pair (an HTTP \
                            header) out of a form's field."
                )
                .say(),
                &pair.remove,
                theme,
            ),
            move |this, window, cx| this.form_pair_remove(at, index, window, cx),
            cx,
        ))
        .into_any_element()
}

/// A row of choices, `value` chosen: cards when one has a picture (the
/// picture over its title and detail, drawn as the form's fields hold
/// `values`: `Choice::picture_with`), else segments where they fit the
/// form's width, a dropdown where they do not (`row_dropdown`). The row
/// has the keyboard as one: Up and Down choose the one before or after,
/// Space the next; Enter answers the form, as it does from a field; a
/// click chooses one. `open`: its list, drawn as a dropdown, is unfolded.
#[allow(clippy::too_many_arguments)] // one field of one form, where it is drawn
fn choice_row(
    at: usize,
    field: &Field,
    value: &str,
    values: &Values,
    focus: &FocusHandle,
    open: bool,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let all = choices(field);
    let id = SharedString::from(format!("form-row-{at}"));
    // Space and Enter reach the focused row as a keyboard click; the
    // pointer's clicks belong to its choices.
    let keyboard = cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
        if let gpui::ClickEvent::Keyboard(key) = event {
            match key.button {
                gpui::KeyboardButton::Space => this.form_row_move(at, 1, true, cx),
                gpui::KeyboardButton::Enter => this.form_enter(None, window, cx),
            }
        }
    });
    // Segments hold a title alone: a choice that says more, or shows it,
    // is a card.
    if all.iter().all(|c| !c.pictured() && c.detail.is_empty()) {
        let mut frame = controls::segmented(id, focus, theme)
            .aria_label(field.title.say())
            .on_click(keyboard);
        for (index, choice) in all.iter().enumerate() {
            let chosen = choice.value.clone();
            let focus = focus.clone();
            frame = frame.child(
                controls::segment(
                    format!("form-segment-{at}-{index}"),
                    choice.shown().say(),
                    choice.value == value,
                    theme,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&focus, cx);
                    this.form_row_click(at, &chosen, window, cx);
                })),
            );
        }
        // Drawn as segments while its dropdown's list is unfolded (the
        // form grew wide enough): the list folds, as a dropdown's list
        // closes once its row is segments again. Known only once drawn,
        // so folded for the next frame.
        let fold = open.then(|| {
            let shell = cx.weak_entity();
            gpui::canvas(
                move |_, window, _| {
                    window.on_next_frame(move |_, cx| {
                        shell.update(cx, |this, cx| this.form_fold_row(at, cx)).ok();
                    });
                },
                |_, (), _, _| {},
            )
            .absolute()
        });
        let segments = div().flex().child(frame).children(fold).into_any_element();
        // Segments where they fit, else the dropdown, against the start as
        // the segments stand under their label; both as tall.
        return crate::elements::adaptive::Fit {
            variants: vec![
                segments,
                row_dropdown(at, field, value, focus, open, theme, cx),
            ],
            cuts: false,
            start: true,
        }
        .into_any_element();
    }
    let accent = theme.accent;
    let mut frame = div()
        .id(id)
        .role(gpui::Role::RadioGroup)
        .aria_label(field.title.say())
        .track_focus(focus)
        .flex()
        .gap_2()
        .p(gpui::px(2.))
        .rounded_lg()
        .border_1()
        .border_color(gpui::transparent_black())
        .focus(move |s| s.border_color(accent))
        .on_click(keyboard);
    for (index, choice) in all.iter().enumerate() {
        let selected = choice.value == value;
        let chosen = choice.value.clone();
        let focus = focus.clone();
        let hover = theme.hover;
        let card = div()
            .id(crate::elements::known_by("form-card", (at, index)))
            .role(gpui::Role::RadioButton)
            .aria_label(SharedString::from(choice.shown().say()))
            .aria_toggled(if selected {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .px_2()
            .py_1p5()
            .rounded_md()
            .border_1()
            .cursor_pointer()
            .when(selected, |d| d.border_color(theme.accent).chosen(theme))
            .when(!selected, |d| {
                d.border_color(theme.control_edge)
                    .hover(move |s| s.bg(hover))
            })
            .children(
                choice
                    .picture_with(values)
                    .map(|picture| drawn(picture, theme)),
            )
            .child(div().text_body().text_center().child(choice.shown().say()))
            .when(!choice.detail.is_empty(), |d| {
                d.child(
                    div()
                        .text_small()
                        .text_center()
                        .when(!selected, |d| d.text_color(theme.text_muted))
                        .child(choice.detail.say()),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&focus, cx);
                this.form_row_click(at, &chosen, window, cx);
            }));
        frame = frame.child(card);
    }
    frame.into_any_element()
}

/// A row of choices drawn as a dropdown, where its segments do not fit
/// (`choice_row`): its focus the row's, so the keyboard stays as the
/// width changes. Closed, the arrows step the choice as on the row
/// (`Shell::form_move`), Space unfolds its list, Enter answers the form;
/// unfolded, the arrows move the highlight, Space and Enter take it and
/// Escape folds it. A click unfolds or folds it.
fn row_dropdown(
    at: usize,
    field: &Field,
    value: &str,
    focus: &FocusHandle,
    open: bool,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let shown = choices(field)
        .iter()
        .find(|c| c.value == value)
        .map(|c| c.shown().say())
        .unwrap_or_default();
    let focus = focus.clone();
    controls::dropdown(
        SharedString::from(format!("form-row-choice-{at}")),
        shown,
        &focus,
        theme,
    )
    .aria_label(field.title.say())
    .aria_expanded(open)
    .on_click(
        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
            let open = this.form.as_ref().is_some_and(|f| f.open == Some(at));
            let gpui::ClickEvent::Keyboard(key) = event else {
                // The pointer's, or a touch's.
                window.focus(&focus, cx);
                this.form_unfold(at, cx);
                return;
            };
            match key.button {
                gpui::KeyboardButton::Space | gpui::KeyboardButton::Enter if open => {
                    this.form_choose(None, window, cx);
                }
                gpui::KeyboardButton::Space => this.form_unfold(at, cx),
                gpui::KeyboardButton::Enter => this.form_enter(None, window, cx),
            }
        }),
    )
    .into_any_element()
}

/// A choice's picture, drawn as on paper whatever the card's color: its
/// boxes (pages) on `bg` outlined in `text_muted`, those shaded (ink:
/// lines, pictures, a spine) on `surface`, what is written in `text`. A
/// page's number is written on its page, a child of the box it lies in
/// (the last drawn before it that holds it): the page's paper is a ground
/// of its own, opaque, so the number keeps `text` there on a chosen card
/// too, whose ground draws in its own ink what is on it (`Chosen`), and
/// never shows white on the white page.
fn drawn(picture: &Picture, theme: &Theme) -> AnyElement {
    let px = gpui::px;
    let marks = &picture.marks;
    // What each page has written on it, by the page's place among the marks.
    let mut on: Vec<Vec<usize>> = vec![Vec::new(); marks.len()];
    let mut loose = vec![false; marks.len()];
    for (at, mark) in marks.iter().enumerate() {
        let Mark::Text {
            x,
            y,
            width,
            height,
            ..
        } = mark
        else {
            continue;
        };
        let page = marks[..at].iter().rposition(|page| {
            matches!(page, Mark::Box { x: bx, y: by, width: bw, height: bh, .. }
                if bx <= x && by <= y && x + width <= bx + bw && y + height <= by + bh)
        });
        match page {
            Some(page) => on[page].push(at),
            None => loose[at] = true,
        }
    }
    // Written at `x`, `y` (from the edge of what holds it), centred in its
    // box.
    let written = |x: f32, y: f32, width: u16, height: u16, text: &str| {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(f32::from(width)))
            .h(px(f32::from(height)))
            .flex()
            .items_center()
            .justify_center()
            .text_size(gpui::px(10.))
            .line_height(gpui::px(12.))
            .text_color(theme.text)
            .child(text.to_owned())
    };
    let mut drawing = div()
        .relative()
        .flex_none()
        .w(px(f32::from(picture.width)))
        .h(px(f32::from(picture.height)));
    for (at, mark) in marks.iter().enumerate() {
        match mark {
            Mark::Box {
                x,
                y,
                width,
                height,
                shaded,
            } => {
                let mut page = div()
                    .absolute()
                    .left(px(f32::from(*x)))
                    .top(px(f32::from(*y)))
                    .w(px(f32::from(*width)))
                    .h(px(f32::from(*height)))
                    .border_1()
                    .border_color(theme.text_muted)
                    .bg(if *shaded { theme.surface } else { theme.bg });
                // Placed from inside its border, where they were on the
                // picture.
                for &number in &on[at] {
                    if let Mark::Text {
                        x: tx,
                        y: ty,
                        width,
                        height,
                        text,
                    } = &marks[number]
                    {
                        page = page.child(written(
                            f32::from(*tx) - f32::from(*x) - 1.,
                            f32::from(*ty) - f32::from(*y) - 1.,
                            *width,
                            *height,
                            text,
                        ));
                    }
                }
                drawing = drawing.child(page);
            }
            Mark::Text {
                x,
                y,
                width,
                height,
                text,
            } if loose[at] => {
                drawing =
                    drawing.child(written(f32::from(*x), f32::from(*y), *width, *height, text));
            }
            Mark::Text { .. } => {}
        }
    }
    drawing.into_any_element()
}

/// The list of a choice unfolded, or of a pick: what matches what was
/// typed, `rows` at most in sight, the highlighted one marked; a click
/// chooses.
#[allow(clippy::too_many_arguments)] // a list of one field of one form
/// The icon field drawn inside field `host` (`Field::inside`), shown, if
/// any.
fn icon_inside(state: &FormState, host: &str, values: &Values) -> Option<usize> {
    state
        .form
        .fields
        .iter()
        .enumerate()
        .find_map(|(at, field)| {
            (field.inside.as_deref() == Some(host)
                && matches!(field.kind, Kind::Icon)
                && state.shows(field, values))
            .then_some(at)
        })
}

/// What a text field draws before its text: the button of the icon drawn
/// inside it, a line between them.
fn start_of(
    shell: &Shell,
    state: &FormState,
    host: &str,
    values: &Values,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> Option<AnyElement> {
    let at = icon_inside(state, host, values)?;
    Some(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sized(6.))
            .child(icon_button(shell, state, at, theme, cx))
            .child(div().w(px(1.)).h(px(16.)).bg(theme.border))
            .into_any_element(),
    )
}

/// The button of icon field `at`: its icon, or an empty box for none, and
/// a chevron; pressed, the grid unfolds.
fn icon_button(
    shell: &Shell,
    state: &FormState,
    at: usize,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let Some(Control::Icon { value, focus }) = state.controls.get(at) else {
        return div().into_any_element();
    };
    let field = &state.form.fields[at];
    let open = state.open == Some(at);
    let muted = theme.text_muted;
    let accent = theme.accent;
    let hover = theme.hover;
    // None chosen: what none comes to, where its field draws it.
    let unset = field.unset.as_ref();
    let named = match unset {
        Some(unset) if value.is_empty() => &unset.icon,
        _ => value,
    };
    let shown = shell
        .named_icons
        .get(named)
        .map(|named| named.element(16., muted, crate::icons::Ink::beside(theme, false)));
    let face = div()
        .id(SharedString::from(format!("form-icon-{at}")))
        .track_focus(focus)
        .role(gpui::Role::ComboBox)
        .when(shell.a11y, |d| {
            d.aria_label(field.title.say())
                .aria_value(icons::said_of(value, unset))
                .aria_expanded(open)
        })
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.))
        .px(px(3.))
        .py(px(2.))
        .rounded_sm()
        .border_1()
        .border_color(gpui::transparent_black())
        .focus(move |s| s.border_color(accent))
        .hover(move |s| s.bg(hover))
        .cursor_pointer()
        .child(shown.unwrap_or_else(|| {
            div()
                .size(px(16.))
                .flex_none()
                .rounded_sm()
                .border_1()
                .border_dashed()
                .border_color(theme.border)
                .into_any_element()
        }))
        .child(controls::glyph("chevron", muted, 10.));
    modal::pressed(
        face,
        move |this, window, cx| this.form_icon_unfold(at, window, cx),
        cx,
    )
    .into_any_element()
}

/// `frame`, field `host`'s, with the grid of the icon drawn inside it
/// unfolded under it while it is.
#[allow(clippy::too_many_arguments)] // a field's frame and where it is
fn with_grid(
    shell: &Shell,
    state: &FormState,
    host: &str,
    values: &Values,
    frame: AnyElement,
    window: &Window,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    match icon_inside(state, host, values) {
        Some(at) => with_grid_of(shell, state, at, frame, window, theme, cx),
        None => frame,
    }
}

/// `frame` with icon field `at`'s grid unfolded under it while it is: over
/// what follows, above it where the window's foot leaves too little room.
fn with_grid_of(
    shell: &Shell,
    state: &FormState,
    at: usize,
    frame: AnyElement,
    window: &Window,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let Some(grid) = state
        .icons
        .as_ref()
        .filter(|grid| grid.at == at && state.open == Some(at))
    else {
        return frame;
    };
    let width = px(icons::COLUMNS as f32 * icons::CELL + 18.);
    let panel = grid_panel(shell, grid, window, theme, cx);
    div()
        .relative()
        .child(frame)
        .child(state.list_anchor.marker())
        // Over the form's panel, a modal of priority 3.
        .child(state.list_anchor.popup_under(4, width, panel))
        .into_any_element()
}

/// `el` as tall as `lines` of the grid: a cell's side each (pictures keep
/// their size), or what a line's words need where that is more (a
/// heading's, none's), at a larger text size. Every line is one height: a
/// uniform list's.
fn lines_tall<E: Styled>(el: E, lines: usize) -> E {
    let tall = icons::CELL * lines as f32;
    el.h(sized(tall)).min_h(px(tall))
}

/// The grid's panel: its filter, then its lines.
fn grid_panel(
    shell: &Shell,
    grid: &icons::Grid,
    window: &Window,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let focused = grid.filter.read(cx).is_focused(window);
    let filter = controls::field(&grid.filter, None, focused, false, Some("search"), theme);
    // What is typed leaves no icon: said under the row of none.
    let nothing = grid.cells.nothing_matches().then(|| {
        lines_tall(div(), 1)
            .flex()
            .items_center()
            .px_2()
            .text_body()
            .text_color(theme.text_muted)
            .child(
                words!(
                    form_nothing_matches = "Nothing matches",
                    note = "In a form's list of choices, when none matches what is typed."
                )
                .say(),
            )
    });
    let body = {
        let lines = grid.cells.line_count();
        let list = gpui::uniform_list(
            "form-icon-lines",
            lines,
            cx.processor(
                |this: &mut Shell, range: std::ops::Range<usize>, window, cx| {
                    this.form_icon_lines(range, window, cx)
                },
            ),
        )
        .track_scroll(&grid.scroll);
        let list = lines_tall(list, lines.min(icons::LINES));
        modal::options(
            "form-icons",
            words!(
                form_icons = "Icons",
                note = "What a screen reader calls the grid of icons a form offers."
            )
            .say(),
            grid.cells.len(),
            shell.a11y,
        )
        .child(list)
        .into_any_element()
    };
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg)
        .shadow_md()
        .occlude()
        // A press in it is no press outside it (`form_fold`).
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        // The keyboard stays in the filter: Left and Right step the grid
        // along a row, Home and End reach its first cell (none) and its
        // last, taken before the field's caret would take them. Up, Down
        // and the page keys come as `ui.list_move` (`form_move`), Enter
        // and Escape as the field's own (`InputEvent`).
        .capture_action(cx.listener(|this, _: &crate::input::Left, _, cx| {
            if this.form_icons_across(-1, cx) {
                cx.stop_propagation();
            }
        }))
        .capture_action(cx.listener(|this, _: &crate::input::Right, _, cx| {
            if this.form_icons_across(1, cx) {
                cx.stop_propagation();
            }
        }))
        .capture_action(cx.listener(|this, _: &crate::input::Home, _, cx| {
            if this.form_icons_move(ListMove::First, cx) {
                cx.stop_propagation();
            }
        }))
        .capture_action(cx.listener(|this, _: &crate::input::End, _, cx| {
            if this.form_icons_move(ListMove::Last, cx) {
                cx.stop_propagation();
            }
        }))
        .child(filter)
        .child(body)
        .children(nothing)
        .into_any_element()
}

impl Shell {
    /// The grid's lines `range`: a section's heading, or its cells, the
    /// theme's pictures asked as they come into sight.
    fn form_icon_lines(
        &mut self,
        range: std::ops::Range<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = cx.global::<Theme>().clone();
        let a11y = self.a11y;
        let Some(grid) = self.form.as_ref().and_then(|form| form.icons.as_ref()) else {
            return Vec::new();
        };
        let lines: Vec<icons::Line> = range.filter_map(|at| grid.cells.line(at)).collect();
        // Said as the filter's active descendant: it keeps the keyboard.
        let (highlighted, focus) = (grid.cells.highlighted, {
            use gpui::Focusable as _;
            grid.filter.read(cx).focus_handle(cx)
        });
        let unset = grid.unset.clone();
        let cells: Vec<(usize, icons::Cell)> = lines
            .iter()
            .flat_map(icons::Line::cells)
            .filter_map(|at| Some((at, grid.cells.cell(at)?)))
            .collect();
        // What the theme draws, found from memory or asked of a worker;
        // for none, what its field says none comes to.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let size = icons::ICON as u16;
        let mut pictures: HashMap<usize, crate::icons::Named> = HashMap::new();
        // The theme's, drawn apart: rasterized for the grid alone, given
        // back past a page or two of them and once it folds, never a
        // view's picture of the same file.
        let mut apart: HashMap<usize, AnyElement> = HashMap::new();
        for (at, cell) in &cells {
            let named = match cell {
                icons::Cell::None => unset
                    .as_ref()
                    .filter(|unset| !unset.icon.is_empty())
                    .and_then(|unset| crate::icons::Named::of(&mut self.icons, &unset.icon, size)),
                icons::Cell::Own(name) => Some(crate::icons::Named::Own((*name).to_owned())),
                icons::Cell::Theme(name) => {
                    let ink = crate::icons::Ink::beside(&theme, *at == highlighted);
                    let scale = window.scale_factor();
                    if let Some(drawn) = self.icons.element_apart(name, size, ink, scale) {
                        apart.insert(*at, drawn);
                    }
                    None
                }
            };
            if let Some(named) = named {
                pictures.insert(*at, named);
            }
        }
        let apart = std::cell::RefCell::new(apart);
        let picture_of = |at: usize, lit: bool| {
            if let Some(drawn) = apart.borrow_mut().remove(&at) {
                return drawn;
            }
            pictures.get(&at).map_or_else(
                || div().size(px(icons::ICON)).flex_none().into_any_element(),
                |named| {
                    named.element(
                        icons::ICON,
                        theme.text,
                        crate::icons::Ink::beside(&theme, lit),
                    )
                },
            )
        };
        let hover = theme.hover;
        let cell_of = |at: usize, cell: &icons::Cell, cx: &mut Context<Self>| {
            let lit = at == highlighted;
            let said = cell.said(unset.as_ref());
            let tip: SharedString = said.clone().into();
            let el = div()
                .id(("form-icon-cell", at))
                .size(px(icons::CELL))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded_md()
                .cursor_pointer()
                .when(lit, |d| d.chosen(&theme))
                .when(!lit, |d| d.hover(move |s| s.bg(hover)))
                .tooltip(move |_, cx| crate::toolbar::tooltip(tip.clone(), cx))
                .child(picture_of(at, lit))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.form_icon_choose(Some(at), window, cx);
                }));
            modal::option(el, a11y.then(|| said.into()), at, lit, &focus).into_any_element()
        };
        let mut drawn = Vec::with_capacity(lines.len());
        let mut cells = cells.into_iter().peekable();
        for line in lines {
            match line {
                // None, a row of its own across the grid, in words: it is
                // no icon among the others, and no filter hides it.
                icons::Line::Unset => {
                    let Some((at, cell)) = cells.next_if(|(at, _)| *at == 0) else {
                        continue;
                    };
                    let lit = at == highlighted;
                    let said = cell.said(unset.as_ref());
                    let el = lines_tall(div().id(("form-icon-cell", at)), 1)
                        .w_full()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px(px((icons::CELL - icons::ICON) / 2.))
                        .rounded_md()
                        .cursor_pointer()
                        .whitespace_nowrap()
                        .text_body()
                        .when(lit, |d| d.chosen(&theme))
                        .when(!lit, |d| d.hover(move |s| s.bg(hover)))
                        .child(picture_of(at, lit))
                        .child(crate::elements::clip::clipped(
                            div().id("form-icon-unset").flex_1().min_w_0().truncate(),
                            said.clone(),
                        ))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.form_icon_choose(Some(at), window, cx);
                        }));
                    drawn.push(
                        modal::option(el, a11y.then(|| said.into()), at, lit, &focus)
                            .into_any_element(),
                    );
                }
                // A section's heading, as a list's groups are heard: a
                // heading among the options, never one of them.
                icons::Line::Heading(section) => {
                    let said: SharedString = section.said().say().into();
                    let id = usize::from(section == icons::Section::Theme);
                    drawn.push(
                        lines_tall(div().id(("form-icons-heading", id)), 1)
                            .role(gpui::Role::Heading)
                            .aria_level(2)
                            .aria_label(said.clone())
                            .flex()
                            .items_end()
                            .px_1()
                            .pb_1()
                            .text_small()
                            .text_color(theme.text_muted)
                            .child(said)
                            .into_any_element(),
                    );
                }
                icons::Line::Cells(range) => {
                    let mut row = lines_tall(div(), 1).flex().items_center();
                    while let Some((at, cell)) = cells.next_if(|(at, _)| range.contains(at)) {
                        row = row.child(cell_of(at, &cell, cx));
                    }
                    drawn.push(row.into_any_element());
                }
            }
        }
        // The pictures these lines missed, asked now: they are built after
        // the window asked for its own (`Shell::render`), as a view's rows.
        let app = std::sync::Arc::clone(&self.app);
        self.icons.request(&app);
        drawn
    }
}

/// `control` with its list of choices unfolded under it, over what
/// follows, and above it where the window's foot leaves too little room: a
/// field low in a form keeps its whole list in sight.
fn hung(
    shell: &Shell,
    state: &FormState,
    at: usize,
    field: &Field,
    control: impl IntoElement,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let list = div()
        .rounded_md()
        .shadow_md()
        .occlude()
        // A press in it is no press outside it (`form_fold`).
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(choice_list(shell, state, at, field, CHOICE_ROWS, theme, cx));
    div()
        .relative()
        .child(control)
        .child(state.list_anchor.marker())
        // Over the form's panel, a modal of priority 3.
        .child(
            state
                .list_anchor
                .popup_under_as_wide(4, list.into_any_element()),
        )
        .into_any_element()
}

fn choice_list(
    shell: &Shell,
    state: &FormState,
    at: usize,
    field: &Field,
    rows: usize,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let all = choices(field);
    let items: Vec<Item> = state
        .shown_of(at, cx)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|index| Some((index, all.get(index)?)))
        // Said as it is drawn.
        .map(|(id, choice)| Item {
            id,
            title: choice.shown().say(),
            aside: choice.aside.say(),
            detail: choice.detail.say(),
            section: choice.section.clone(),
        })
        .collect();
    list_of(shell, state, at, &items, rows, theme, cx)
}

/// The rows `items` of field `at`'s list, `rows` at most in sight, the
/// highlighted one marked; a click chooses.
fn list_of(
    shell: &Shell,
    state: &FormState,
    at: usize,
    items: &[Item],
    rows: usize,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let shown = items;
    let picker = state.highlight_of(at);
    let chosen_row = state.highlighted(at);
    let field_focus = match state.controls.get(at) {
        Some(
            Control::Pick { input, .. }
            | Control::Save { input, .. }
            | Control::Choice {
                input: Some(input), ..
            },
        ) => {
            use gpui::Focusable as _;
            input.read(cx).focus_handle(cx)
        }
        Some(Control::Choice { focus, .. } | Control::Row { focus, .. }) => focus.clone(),
        _ => state.cancel_focus.clone(),
    };
    let (start, end) = {
        let top = picker.top.min(shown.len());
        // The highlight kept in sight within these rows.
        let top = if picker.highlighted >= top + rows {
            picker.highlighted + 1 - rows
        } else {
            top.min(picker.highlighted)
        };
        (top, (top + rows).min(shown.len()))
    };
    let mut list = modal::options(
        "form-options",
        words!(
            form_choices = "Choices",
            note = "What a screen reader calls the list of a form's choices."
        )
        .say(),
        shown.len(),
        shell.a11y,
    )
    .flex()
    .flex_col()
    .py_1()
    .rounded_md()
    .border_1()
    .border_color(theme.border)
    .bg(theme.bg);
    if shown.is_empty() {
        list = list.child(
            div()
                .px_2()
                .py_1()
                .text_body()
                .text_color(theme.text_muted)
                .child(
                    words!(
                        form_nothing_matches = "Nothing matches",
                        note = "In a form's list of choices, when none matches what is typed."
                    )
                    .say(),
                ),
        );
    }
    // Transitional: rows meet under a heading by its words as data (the
    // same message and arguments), until a section is known by an id
    // (ADR-139).
    let mut section = None;
    for (row, choice) in shown.iter().enumerate().take(end).skip(start) {
        if !choice.section.is_empty() && section != Some(&choice.section) {
            section = Some(&choice.section);
            list = list.child(
                div()
                    .px_2()
                    .pt_1()
                    .text_small()
                    .text_color(theme.text_muted)
                    .child(choice.section.say()),
            );
        }
        let highlighted = chosen_row == Some(row);
        let named = shell.a11y.then(|| SharedString::from(choice.title.clone()));
        // What it says after its title, heard as it is described once
        // chosen in its dropdown (`controls::dropdown_aside`).
        let aside = SharedString::from(choice.aside.clone());
        let item = div()
            // Known by its choice: filtered, another stands at its row.
            .id(crate::elements::known_by("form-option", (at, choice.id)))
            .when(shell.a11y && !aside.is_empty(), |d| {
                d.aria_description(aside)
            })
            .px_2()
            .py_1()
            .mx_1()
            .rounded_sm()
            .flex()
            .flex_col()
            .cursor_pointer()
            .when(highlighted, |d| d.chosen(theme))
            .when(!highlighted, |d| d.hover(|s| s.bg(theme.hover)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x_1()
                    .text_body()
                    .child(choice.title.clone())
                    // Muted after its title; the chosen row's ground draws
                    // it in its ink.
                    .when(!choice.aside.is_empty(), |d| {
                        d.child(
                            div()
                                .text_color(theme.text_muted)
                                .child(choice.aside.clone()),
                        )
                    }),
            )
            .when(!choice.detail.is_empty(), |d| {
                d.child(
                    div()
                        .text_small()
                        .when(!highlighted, |d| d.text_color(theme.text_muted))
                        .truncate()
                        .child(choice.detail.clone()),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.form_choose(Some((at, row)), window, cx);
            }));
        list = list.child(modal::option(item, named, row, highlighted, &field_focus));
    }
    if end < shown.len() || start > 0 {
        list = list.child(
            div().px_2().text_body().text_color(theme.text_muted).child(
                words!(
                    form_rows_shown = "{ $first }–{ $last } of { $count }: the arrows move \
                                           further",
                    first = start + 1,
                    last = end,
                    count = shown.len(),
                    note = "Under a form's list of choices that shows some of them: which \
                                are in sight, of how many."
                )
                .say(),
            ),
        );
    }
    let mut window = picker;
    window.top = start;
    modal::scrolled(
        list,
        "form-options",
        &window,
        shown.len(),
        rows,
        28.,
        move |shell| Some(shell.form.as_mut()?.picker_of(at)),
        cx,
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{pairs_of, pairs_value};

    /// Pairs open from their JSON, `[[name, value], …]`, anything else
    /// none; they answer it, each trimmed, a pair with neither left out.
    #[test]
    fn pairs_read_and_answer_their_json() {
        assert_eq!(
            pairs_of(r#"[["Accept", "text/plain"], ["X-Name", "l'été"]]"#),
            vec![
                ("Accept".to_owned(), "text/plain".to_owned()),
                ("X-Name".to_owned(), "l'été".to_owned()),
            ]
        );
        assert!(pairs_of("").is_empty());
        assert!(pairs_of("not json").is_empty());
        assert!(pairs_of(r#"{"Accept": "text/plain"}"#).is_empty());
        assert!(pairs_of(r#"[["only a name"]]"#).is_empty());
        assert_eq!(
            pairs_value([
                (" Accept ", " text/plain "),
                ("  ", ""),
                ("X-Empty", ""),
                ("", "a value alone"),
            ]),
            r#"[["Accept","text/plain"],["X-Empty",""],["","a value alone"]]"#
        );
        assert_eq!(pairs_value([]), "[]");
        // What is answered opens as it was answered.
        let answered = pairs_value([("A \"quoted\" name", "a\\b")]);
        assert_eq!(
            pairs_of(&answered),
            vec![("A \"quoted\" name".to_owned(), "a\\b".to_owned())]
        );
    }
}
