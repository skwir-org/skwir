//! A form the window asks the user to fill (ADR-086): fields a plugin
//! describes (a server's address, a cloud's keys, a choice among kinds),
//! drawn by the window, which knows no plugin's. What it holds goes back
//! to the asker alone, never through a command's arguments: a form is how
//! a secret reaches a plugin from the user, as a step's password does
//! (`App::ask_secret`), and no agent or script can answer one.
//!
//! The asker waits on a worker (`App::fill`, or `App::ask_form` and its
//! receiver); the window takes the forms (`App::take_forms`), shows one at
//! a time, and answers (`App::answer_form`): `None` for Cancel, else what
//! the fields hold and whether Back or the answer's button was pressed.

pub mod path;

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::time::Duration;

use crate::app::App;
use crate::cancel::CancelToken;
use crate::words::Words;

/// What the window shows the user to fill. What it says (its title, its
/// fields' labels and help, its choices) is words, said where the window
/// draws them (ADR-139).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    /// What it asks, in a line: "Add Server", "Edit “photos”".
    pub title: Words,
    /// What it is for, under the title; empty for nothing.
    pub intro: Words,
    pub fields: Vec<Field>,
    /// The verb on its answer's button: "Add", "Save", "Connect".
    pub accept: Words,
    /// It offers Back, to the asker's step before.
    pub back: bool,
    /// Why the last answer was refused, shown above its buttons.
    pub error: Option<Words>,
    /// What it waits for, while the asker works (signing in in the
    /// browser): its fields and answer are set aside, Cancel alone
    /// answers, and the asker withdraws it once done.
    pub waiting: Option<Words>,
}

/// What a kept secret's field answers once its Forget was pressed: the
/// asker lets go of the secret kept. No text typed is it (a field takes no
/// NUL).
pub const SECRET_FORGOTTEN: &str = "\u{0}forgotten";

/// One field of a [`Form`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    /// What the answer names it by.
    pub key: String,
    /// Its label.
    pub title: Words,
    /// What it is, under it; empty for nothing.
    pub help: Words,
    /// What a text field shows while empty (an example); empty for
    /// nothing.
    pub placeholder: Words,
    pub kind: Kind,
    /// What it holds as the form opens: its text, `true` or `false` for a
    /// switch, a choice's value. Never a secret's: a secret kept says so
    /// (`Kind::Secret { kept }`).
    pub value: String,
    /// The answer's button waits until it holds something.
    pub required: bool,
    /// Folded under the form's More Options until the user unfolds them
    /// (what seldom needs changing): the asker leaves one it holds a value
    /// of the user's in unfolded.
    pub advanced: bool,
    /// Shown only while other fields hold one of some values, each (how a
    /// booklet folds, while Booklet is chosen): hidden, it is neither
    /// walked, nor refused, and the asker ignores what it holds.
    pub when: Vec<When>,
    /// What a text field takes (ADR-137): its `?` and F1 list it, and it
    /// offers to go on with what is typed where it says so.
    pub reference: Option<crate::reference::Reference>,
    /// The text field it is drawn inside, at its start, where it decorates
    /// what that field names (an action's icon in its name's field): it
    /// has no row of its own.
    pub inside: Option<String>,
    /// Shown only while the field named holds text as written (something
    /// typed, or a suggestion whose value is its words), and not a
    /// suggestion kept by an id (a submenu the menu has, kept as
    /// `@open_with`): an icon of the user's own submenu.
    pub when_written: Option<String>,
    /// What says what a text field's text comes to as it is typed
    /// (ADR-137, 5, in a form): a data command run on a worker as the
    /// form opens and at each change of any of its fields, given the text
    /// as `text` and what the form's fields hold as `values`, its secrets
    /// left out (a secret's own text is never described); its `says`
    /// drawn under the field in place of its help, an
    /// error there in the error's color. It holds no answer back: the
    /// asker checks what is answered as ever.
    pub describe: Option<String>,
    /// What an icon field's grid is filtered by as it opens (`folder`: a
    /// folder's icons first), the filter left to the user to change;
    /// empty for every icon.
    pub filtered: String,
    /// What an icon field's first choice, in a row of its own above its
    /// grid whatever is typed, comes to: none chosen. `None`: "No icon",
    /// drawn with none.
    pub unset: Option<Unset>,
    /// The field an icon chosen in its grid empties: a picture's path,
    /// given in its place.
    pub clears: Option<String>,
}

/// What an icon field left with none chosen comes to (see
/// [`Field::unset`]): a folder's, the theme's folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unset {
    /// What it is called: "The theme's folder".
    pub said: Words,
    /// The icon it comes to, as `registry::Icon` names it, drawn beside
    /// its words and on the field's button while none is chosen; empty for
    /// none.
    pub icon: String,
}

/// When a field is shown (see [`Field::when`]): while the field `key`
/// holds one of `values`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct When {
    pub key: String,
    pub values: Vec<String>,
}

/// What a field holds, which picks its control.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// A line of text.
    #[default]
    Text,
    /// A whole number between `min` and `max`.
    Integer { min: i64, max: i64 },
    /// A secret, masked and kept as typed. `kept`: one is stored already,
    /// and an empty field keeps it.
    Secret { kept: bool },
    /// On or off.
    Toggle,
    /// One of `choices`; with `open`, any text too, the choices being
    /// suggestions (a region's names).
    Choice { choices: Vec<Choice>, open: bool },
    /// One of many, chosen from a list the form shows filtered by what is
    /// typed (what kind of server): picking one answers the form.
    Pick { choices: Vec<Choice> },
    /// One of a few `choices`, all in sight side by side (a radio group):
    /// as cards when one has a picture or a detail (the picture above the
    /// title, the detail under it: what a choice says is never dropped),
    /// else as segments.
    Row { choices: Vec<Choice> },
    /// Where the user can go to do what the form waits for (a sign-in's
    /// page): `value` is the address, opened by the window's link.
    Link,
    /// Names and values (an HTTP request's headers), added and removed
    /// one pair at a time: `value` is their JSON, `[[name, value], …]`.
    Pairs,
    /// An icon, `value` naming it as `registry::Icon` reads it (empty:
    /// none): one of Skwir's own, or one of the desktop's icon theme,
    /// chosen in a grid filtered by what is typed. Drawn as a button, in
    /// the field it stands [`Field::inside`] where it says so.
    Icon,
    /// A file to write, or the folder files are written in: a whole path,
    /// written from `~` where it lies under the home folder
    /// (`os_path::from_home`, held as a field holds it:
    /// `SaidPath::into_field`). The window completes its folders a name at
    /// a time as the address field completes a path (ADR-070) and lists
    /// `folders` (values written so), each chosen in place of the folder
    /// typed, the name kept; it selects the name but its `ending` as it
    /// puts one there, and says when the folder is none, or holds that
    /// name already. Its name is the first of `names` whose `when` holds
    /// (it follows them until another is typed); none holding, it holds a
    /// folder alone, `alone` said under it. A name with no folder is in
    /// the asker's own place, `beside` said under it. `value`: a folder
    /// written so, ending with its separator, the name added by the
    /// window; or a whole path (asked again).
    Save {
        folders: Vec<Choice>,
        names: Vec<Named>,
        /// What a name typed without it is given: `.pdf`.
        ending: String,
        /// Said under it while it holds a folder alone; empty for nothing.
        alone: Words,
        /// Said under it while it holds a name with no folder; empty for
        /// nothing.
        beside: Words,
    },
}

/// A name a [`Kind::Save`] field holds while the form's fields hold what
/// its `when` asks, as [`Field::when`] does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    pub when: Vec<When>,
}

impl Named {
    pub fn new(name: impl Into<String>) -> Self {
        Named {
            name: name.into(),
            when: Vec::new(),
        }
    }

    /// Held only while the field `key` holds one of `values`.
    #[must_use]
    pub fn when(mut self, key: impl Into<String>, values: &[&str]) -> Self {
        self.when.push(When::of(key, values));
        self
    }
}

impl When {
    fn of(key: impl Into<String>, values: &[&str]) -> Self {
        When {
            key: key.into(),
            values: values.iter().map(|&value| value.to_owned()).collect(),
        }
    }

    /// Whether each of `when` holds while the form's fields hold `values`.
    fn all(when: &[When], values: &Values) -> bool {
        when.iter().all(|when| {
            let holds = values.get(&when.key);
            when.values.iter().any(|value| value == holds)
        })
    }
}

/// One choice of a [`Kind::Choice`], [`Kind::Pick`] or [`Kind::Row`]
/// field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    /// What the answer holds.
    pub value: String,
    /// What the user reads; the value where empty.
    pub title: Words,
    /// A line under it, muted; empty for none.
    pub detail: Words,
    /// Said after its title on the same line, muted, where it is listed
    /// and chosen in a dropdown (a menu group's first rows, "(Open, Open
    /// With, …)"); empty for none.
    pub aside: Words,
    /// The heading it is listed under, consecutive choices of one sharing
    /// it; empty for none.
    pub section: Words,
    /// What it looks like, drawn above its title in a row.
    pub picture: Option<Picture>,
    /// Pictures drawn in place of `picture` while the form's fields hold
    /// what each one's `when` asks, the first that holds
    /// ([`Choice::picture_with`]): what it does, drawn as another field
    /// chooses it (a booklet bound on the edge a switch says).
    pub pictures: Vec<Pictured>,
    /// The verb on the form's answer while it is chosen (Print…, Save);
    /// empty: the form's own.
    pub accept: Words,
    /// What other fields take as it is chosen, by key: the icon one of the
    /// user's submenus has elsewhere in the list, which its icon's field
    /// shows as the submenu is chosen.
    pub sets: Vec<(String, String)>,
}

/// A picture a [`Choice`] shows while the form's fields hold what its
/// `when` asks, as [`Field::when`] does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pictured {
    pub picture: Picture,
    pub when: Vec<When>,
}

/// A small drawing of what a choice does (how a booklet's sheets fold),
/// in pixels of its own box at the window's usual size: the window draws
/// it in its own colors, the plugin says only where.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    pub width: u16,
    pub height: u16,
    pub marks: Vec<Mark>,
}

/// One mark of a [`Picture`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A box outlined (a page, a sheet), shaded where `shaded` (ink, a
    /// sheet behind another).
    Box {
        x: u16,
        y: u16,
        width: u16,
        height: u16,
        shaded: bool,
    },
    /// `text` centred in a box (a page's number).
    Text {
        x: u16,
        y: u16,
        width: u16,
        height: u16,
        text: String,
    },
}

impl Choice {
    pub fn new(value: impl Into<String>, title: impl Into<Words>) -> Self {
        Choice {
            value: value.into(),
            title: title.into(),
            ..Choice::default()
        }
    }

    #[must_use]
    pub fn detail(mut self, detail: impl Into<Words>) -> Self {
        self.detail = detail.into();
        self
    }

    /// As it is chosen, the field `key` takes `value` (see
    /// [`Choice::sets`]).
    #[must_use]
    pub fn sets(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.sets.push((key.into(), value.into()));
        self
    }

    /// Said after its title, muted (see [`Choice::aside`]).
    #[must_use]
    pub fn aside(mut self, aside: impl Into<Words>) -> Self {
        self.aside = aside.into();
        self
    }

    #[must_use]
    pub fn section(mut self, section: impl Into<Words>) -> Self {
        self.section = section.into();
        self
    }

    #[must_use]
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    /// `picture` drawn in place of its own while the field `key` holds one
    /// of `values`.
    #[must_use]
    pub fn picture_when(
        mut self,
        key: impl Into<String>,
        values: &[&str],
        picture: Picture,
    ) -> Self {
        self.pictures.push(Pictured {
            picture,
            when: vec![When::of(key, values)],
        });
        self
    }

    /// What it looks like while the form's fields hold `values`: the first
    /// of its pictures whose `when` holds, else its own.
    pub fn picture_with(&self, values: &Values) -> Option<&Picture> {
        self.pictures
            .iter()
            .find(|pictured| When::all(&pictured.when, values))
            .map(|pictured| &pictured.picture)
            .or(self.picture.as_ref())
    }

    /// Whether it is drawn with a picture, whatever the fields hold.
    pub fn pictured(&self) -> bool {
        self.picture.is_some() || !self.pictures.is_empty()
    }

    #[must_use]
    pub fn accept(mut self, accept: impl Into<Words>) -> Self {
        self.accept = accept.into();
        self
    }

    /// What the user reads of it: its title, else its value as written.
    pub fn shown(&self) -> Words {
        if self.title.is_empty() {
            Words::as_written(self.value.clone())
        } else {
            self.title.clone()
        }
    }
}

impl Field {
    pub fn new(key: impl Into<String>, title: impl Into<Words>, kind: Kind) -> Self {
        Field {
            key: key.into(),
            title: title.into(),
            kind,
            ..Field::default()
        }
    }

    pub fn text(key: impl Into<String>, title: impl Into<Words>) -> Self {
        Field::new(key, title, Kind::Text)
    }

    #[must_use]
    pub fn help(mut self, help: impl Into<Words>) -> Self {
        self.help = help.into();
        self
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<Words>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Drawn inside the text field `key`, at its start (see
    /// [`Field::inside`]).
    #[must_use]
    pub fn inside(mut self, key: impl Into<String>) -> Self {
        self.inside = Some(key.into());
        self
    }

    /// Shown only while the field `key` holds text as written (see
    /// [`Field::when_written`]).
    #[must_use]
    pub fn when_written(mut self, key: impl Into<String>) -> Self {
        self.when_written = Some(key.into());
        self
    }

    /// An icon field whose grid opens filtered by `text` (see
    /// [`Field::filtered`]).
    #[must_use]
    pub fn filtered(mut self, text: impl Into<String>) -> Self {
        self.filtered = text.into();
        self
    }

    /// An icon field whose none comes to `said`, drawn with `icon` (see
    /// [`Field::unset`]).
    #[must_use]
    pub fn unset_as(mut self, said: impl Into<Words>, icon: impl Into<String>) -> Self {
        self.unset = Some(Unset {
            said: said.into(),
            icon: icon.into(),
        });
        self
    }

    /// An icon field whose choice empties the field `key` (see
    /// [`Field::clears`]).
    #[must_use]
    pub fn clears(mut self, key: impl Into<String>) -> Self {
        self.clears = Some(key.into());
        self
    }

    /// What its text comes to, said under it as it is typed by the data
    /// command `command` (see [`Field::describe`]).
    #[must_use]
    pub fn described_by(mut self, command: impl Into<String>) -> Self {
        self.describe = Some(command.into());
        self
    }

    /// What it takes, listed by its `?` and offered as it is typed (see
    /// [`Field::reference`]).
    #[must_use]
    pub fn reference(mut self, reference: crate::reference::Reference) -> Self {
        self.reference = Some(reference);
        self
    }

    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    #[must_use]
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    #[must_use]
    pub fn advanced(mut self) -> Self {
        self.advanced = true;
        self
    }

    /// Shown only while the field `key` holds one of `values` (and what
    /// any other `when` asks).
    #[must_use]
    pub fn when(mut self, key: impl Into<String>, values: &[&str]) -> Self {
        self.when.push(When::of(key, values));
        self
    }

    /// Whether it is shown while the form's fields hold `values`.
    pub fn shown_with(&self, values: &Values) -> bool {
        When::all(&self.when, values)
    }

    /// The name a [`Kind::Save`] field holds by itself while the form's
    /// fields hold `values`: empty for a folder alone, and for any other
    /// field.
    pub fn save_name(&self, values: &Values) -> &str {
        match &self.kind {
            Kind::Save { names, .. } => names
                .iter()
                .find(|named| When::all(&named.when, values))
                .map_or("", |named| named.name.as_str()),
            _ => "",
        }
    }

    /// Its choices: a choice's, a pick's or a row's; none for the others.
    pub fn choices(&self) -> &[Choice] {
        match &self.kind {
            Kind::Choice { choices, .. } | Kind::Pick { choices } | Kind::Row { choices } => {
                choices
            }
            _ => &[],
        }
    }

    /// Whether what it holds is a secret.
    pub fn secret(&self) -> bool {
        matches!(self.kind, Kind::Secret { .. })
    }

    /// Why `text`, typed in it, is no answer, as words; `None` when it is
    /// one. A choice's value none of its choices is passes where it is the
    /// asker's own, given back as it was given (a record's from a newer
    /// Skwir, kept until another is chosen).
    pub fn refusal_words(&self, text: &str) -> Option<Words> {
        if text.is_empty() {
            let kept = matches!(self.kind, Kind::Secret { kept: true });
            return (self.required && !kept).then(|| {
                crate::words!(
                    form_needed = "{ $field } is needed",
                    field = self.title.clone(),
                    note = "A field of a form left empty: its title."
                )
            });
        }
        match &self.kind {
            Kind::Integer { min, max } => match text.trim().parse::<i64>() {
                Ok(n) if (*min..=*max).contains(&n) => None,
                _ => Some(crate::words!(
                    form_whole_number = "{ $field } is a whole number from { $min } to { $max }",
                    field = self.title.clone(),
                    min = min.to_string(),
                    max = max.to_string(),
                    note = "A field of a form that takes a whole number: its title, then the least and the most it takes."
                )),
            },
            Kind::Choice {
                choices,
                open: false,
            }
            | Kind::Pick { choices }
            | Kind::Row { choices } => (text != self.value
                && !choices.iter().any(|c| c.value == text))
            .then(|| {
                crate::words!(
                    form_one_of_choices = "{ $field } is one of its choices",
                    field = self.title.clone(),
                    note = "A field of a form given a value none of its choices has: its title."
                )
            }),
            _ => None,
        }
    }
}

impl Form {
    pub fn new(title: impl Into<Words>, accept: impl Into<Words>) -> Self {
        Form {
            title: title.into(),
            accept: accept.into(),
            ..Form::default()
        }
    }

    #[must_use]
    pub fn intro(mut self, intro: impl Into<Words>) -> Self {
        self.intro = intro.into();
        self
    }

    #[must_use]
    pub fn field(mut self, field: Field) -> Self {
        self.fields.push(field);
        self
    }

    #[must_use]
    pub fn with_back(mut self) -> Self {
        self.back = true;
        self
    }

    #[must_use]
    pub fn error<W: Into<Words>>(mut self, error: Option<W>) -> Self {
        self.error = error.map(Into::into);
        self
    }

    /// The form as it waits for `what` (see [`Form::waiting`]).
    #[must_use]
    pub fn waiting(mut self, what: impl Into<Words>) -> Self {
        self.waiting = Some(what.into());
        self
    }

    /// Why `values` are no answer to it, as words, the first field's that
    /// is not among those shown; `None` when they are one.
    pub fn refusal_words(&self, values: &Values) -> Option<Words> {
        self.fields
            .iter()
            .filter(|field| field.shown_with(values))
            .find_map(|field| field.refusal_words(values.get(&field.key)))
    }

    /// The verb on its answer while its fields hold `values`: a shown
    /// choice's chosen, else its own.
    pub fn accept_with(&self, values: &Values) -> &Words {
        self.fields
            .iter()
            .filter(|field| field.shown_with(values))
            .find_map(|field| {
                let held = values.get(&field.key);
                field
                    .choices()
                    .iter()
                    .find(|choice| choice.value == held && !choice.accept.is_empty())
            })
            .map_or(&self.accept, |choice| &choice.accept)
    }

    /// The form again with what `values` hold in its fields, but its
    /// secrets (never written back where the user can read them), and
    /// `error` said: asked again after an answer was refused.
    #[must_use]
    pub fn again(mut self, values: &Values, error: impl Into<Words>) -> Self {
        for field in &mut self.fields {
            let Some(value) = values.0.get(&field.key) else {
                continue;
            };
            // A secret typed is never shown again; one forgotten stays so.
            if !field.secret() || value == SECRET_FORGOTTEN {
                field.value.clone_from(value);
            }
        }
        self.error = Some(error.into());
        self
    }
}

/// What a form's fields hold as answered, by their keys: a switch's
/// `true` or `false`, a secret as typed (empty: none typed). No `Debug`:
/// it may hold a secret.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Values(pub BTreeMap<String, String>);

impl Values {
    /// What the field `key` holds, empty where it holds nothing.
    pub fn get(&self, key: &str) -> &str {
        self.0.get(key).map_or("", String::as_str)
    }

    /// Whether the switch `key` is on.
    pub fn on(&self, key: &str) -> bool {
        self.get(key) == "true"
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        if let Some(mut before) = self.0.insert(key.into(), value.into()) {
            zeroize::Zeroize::zeroize(&mut before);
        }
    }
}

/// What it held wiped as it goes, a secret among it (ADR-176).
impl Drop for Values {
    fn drop(&mut self) {
        for value in self.0.values_mut() {
            zeroize::Zeroize::zeroize(value);
        }
    }
}

/// How the user answered a form: its answer's button, or Back; Cancel
/// is no answer (`None`).
#[derive(Clone, PartialEq, Eq)]
pub enum Answer {
    Accepted(Values),
    Back(Values),
}

/// A form asked, until the window takes it (`App::take_forms`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub id: u64,
    pub form: Form,
}

/// The forms waiting for the window, and who waits for each answer.
#[derive(Default)]
pub(crate) struct Forms {
    /// Each with the pane whose window asked it (`app::asking_pane`).
    asked: parking_lot::Mutex<crate::app::AskedIn<Asked>>,
    replies: parking_lot::Mutex<HashMap<u64, crossbeam_channel::Sender<Option<Answer>>>>,
}

impl Forms {
    /// Whether a form waits for the window, untaken.
    pub(crate) fn waiting(&self) -> bool {
        !self.asked.lock().is_empty()
    }
}

/// How often a filler looks whether its wait was cancelled.
const LOOK: Duration = Duration::from_millis(100);

impl App {
    /// Ask the window to have `form` filled: the receiver hears the
    /// answer, `None` for Cancel; it ends unanswered if the window
    /// closes, and whoever stops waiting `withdraw_form`s it.
    pub fn ask_form(&self, form: Form) -> (u64, crossbeam_channel::Receiver<Option<Answer>>) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (reply, answer) = crossbeam_channel::bounded(1);
        self.forms.replies.lock().insert(id, reply);
        self.forms
            .asked
            .lock()
            .push((crate::app::asking_pane(), Asked { id, form }));
        self.wake();
        (id, answer)
    }

    /// Have `form` filled and wait for the answer, on a worker: `None` for
    /// Cancel, with no window to ask, or once `cancel` fires (the form is
    /// then withdrawn).
    pub fn fill(&self, form: Form, cancel: &CancelToken) -> Option<Answer> {
        if !self.can_ask() {
            return None;
        }
        let (id, answer) = self.ask_form(form);
        loop {
            match answer.recv_timeout(LOOK) {
                Ok(answer) => return answer,
                Err(crossbeam_channel::RecvTimeoutError::Timeout) if cancel.is_cancelled() => {
                    self.withdraw_form(id);
                    return None;
                }
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    /// The forms asked since the last call, oldest first.
    pub fn take_forms(&self) -> Vec<Asked> {
        std::mem::take(&mut *self.forms.asked.lock())
            .into_iter()
            .map(|(_, asked)| asked)
            .collect()
    }

    /// The forms asked since the last call that `to` finds a window for,
    /// oldest first, each with it (see `App::take_questions_to`).
    pub fn take_forms_to<W>(
        &self,
        to: impl Fn(Option<crate::workspace::PaneId>) -> Option<W>,
    ) -> Vec<(W, Asked)> {
        crate::app::take_to(&self.forms.asked, to)
    }

    /// The user answered the form `id` (`None`: Cancel): whether its
    /// asker still waited.
    pub fn answer_form(&self, id: u64, answer: Option<Answer>) -> bool {
        let reply = self.forms.replies.lock().remove(&id);
        reply.is_some_and(|reply| reply.send(answer).is_ok())
    }

    /// Whether the asker of `id` still waits for its answer.
    pub fn form_waits(&self, id: u64) -> bool {
        self.forms.replies.lock().contains_key(&id)
    }

    /// The asker of `id` stopped waiting, or is done with a form that
    /// waited on it: an answer goes nowhere, and one the window has not
    /// taken yet is not shown.
    pub fn withdraw_form(&self, id: u64) {
        self.forms.replies.lock().remove(&id);
        self.forms.asked.lock().retain(|(_, asked)| asked.id != id);
        // The window closes one it shows already.
        self.wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::AppConfig;

    fn values(pairs: &[(&str, &str)]) -> Values {
        Values(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        )
    }

    #[test]
    fn a_form_refuses_what_its_fields_cannot_hold() {
        let form = Form::new(Words::as_written("Add Server"), Words::as_written("Add"))
            .field(Field::text("name", Words::as_written("Name")).required())
            .field(Field::new(
                "port",
                Words::as_written("Port"),
                Kind::Integer { min: 1, max: 65535 },
            ))
            .field(
                Field::new("key", Words::as_written("Key"), Kind::Secret { kept: true }).required(),
            )
            .field(Field::new(
                "kind",
                Words::as_written("Kind"),
                Kind::Choice {
                    choices: vec![Choice::new("s3", Words::as_written("Amazon S3"))],
                    open: false,
                },
            ));
        assert_eq!(
            refused(&form, &values(&[])).as_deref(),
            Some("Name is needed")
        );
        assert_eq!(
            refused(&form, &values(&[("name", "it's mine"), ("port", "70000")])).as_deref(),
            Some("Port is a whole number from 1 to 65535")
        );
        // A secret kept stays when nothing is typed.
        assert_eq!(
            refused(&form, &values(&[("name", "n"), ("port", "22")])),
            None
        );
        assert_eq!(
            refused(&form, &values(&[("name", "n"), ("kind", "b2")])).as_deref(),
            Some("Kind is one of its choices")
        );
        // The asker's own value, none of its choices (a newer Skwir's), is
        // given back as it was given; another is refused still.
        let mut kept = form.clone();
        kept.fields[3].value = "teleport".into();
        assert_eq!(
            refused(&kept, &values(&[("name", "n"), ("kind", "teleport")])),
            None
        );
        assert_eq!(
            refused(&kept, &values(&[("name", "n"), ("kind", "b2")])).as_deref(),
            Some("Kind is one of its choices")
        );
    }

    /// Why `values` are no answer to `form`, in English.
    fn refused(form: &Form, values: &Values) -> Option<String> {
        form.refusal_words(values).map(|refusal| refusal.english())
    }

    /// A field shown only with another's value is refused only while it
    /// is shown, and the choice held names the answer's button.
    #[test]
    fn a_hidden_field_is_not_refused_and_a_choice_names_the_answer() {
        let row = |choices: &[(&str, &str)]| Kind::Row {
            choices: choices
                .iter()
                .map(|(value, accept)| {
                    Choice::new(*value, Words::as_written((*value).to_owned()))
                        .accept(Words::as_written((*accept).to_owned()))
                })
                .collect(),
        };
        let form = Form::new(Words::as_written("Print"), Words::as_written("OK"))
            .field(Field::new(
                "to",
                Words::as_written("To"),
                row(&[("printer", "Print…"), ("pdf", "Save")]),
            ))
            .field(Field::new(
                "pages",
                Words::as_written("Pages"),
                row(&[("all", ""), ("ranges", "")]),
            ))
            .field(
                Field::text("ranges", Words::as_written("Pages to print"))
                    .required()
                    .when("pages", &["ranges"]),
            );
        let all = values(&[("to", "printer"), ("pages", "all"), ("ranges", "")]);
        assert!(!form.fields[2].shown_with(&all));
        assert_eq!(refused(&form, &all), None, "hidden: not needed");
        let ranges = values(&[("to", "pdf"), ("pages", "ranges"), ("ranges", "")]);
        assert!(form.fields[2].shown_with(&ranges));
        assert_eq!(
            refused(&form, &ranges).as_deref(),
            Some("Pages to print is needed")
        );
        assert_eq!(form.accept_with(&all).english(), "Print…");
        assert_eq!(form.accept_with(&ranges).english(), "Save");
        let neither = values(&[("to", "fax"), ("pages", "all")]);
        assert_eq!(form.accept_with(&neither).english(), "OK");
        assert_eq!(
            refused(&form, &neither).as_deref(),
            Some("To is one of its choices")
        );
    }

    /// Asked again after a refusal, a form keeps what was typed but its
    /// secrets, and says why.
    #[test]
    fn a_form_asked_again_keeps_what_was_typed_but_secrets() {
        let form = Form::new(Words::as_written("Add"), Words::as_written("Add"))
            .field(Field::text("name", Words::as_written("Name")))
            .field(Field::new(
                "pass",
                Words::as_written("Password"),
                Kind::Secret { kept: false },
            ));
        let again = form.again(
            &values(&[("name", "nas"), ("pass", "hunter2")]),
            Words::as_written("A remote is named so"),
        );
        assert_eq!(again.fields[0].value, "nas");
        assert_eq!(again.fields[1].value, "");
        assert_eq!(
            again.error.as_ref().map(Words::english).as_deref(),
            Some("A remote is named so")
        );
    }

    #[test]
    fn the_window_answers_a_form_to_its_asker_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        // No window: nobody can fill it.
        assert!(
            app.fill(
                Form::new(Words::as_written("t"), Words::as_written("OK")),
                &CancelToken::new()
            )
            .is_none()
        );
        app.set_window_shown();
        let (id, answer) = app.ask_form(Form::new(
            Words::as_written("Add"),
            Words::as_written("Add"),
        ));
        let asked = app.take_forms();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].id, id);
        assert!(app.form_waits(id));
        assert!(app.answer_form(id, Some(Answer::Accepted(values(&[("a", "b")])))));
        assert!(!app.form_waits(id));
        match answer.recv().unwrap() {
            Some(Answer::Accepted(values)) => assert_eq!(values.get("a"), "b"),
            _ => panic!("accepted"),
        }
        // Answered once: a second answer goes nowhere.
        assert!(!app.answer_form(id, None));

        // Withdrawn before the window took it: never shown.
        let (id, _answer) = app.ask_form(Form::new(
            Words::as_written("Gone"),
            Words::as_written("OK"),
        ));
        app.withdraw_form(id);
        assert!(app.take_forms().is_empty());
        assert!(!app.form_waits(id));
    }

    /// A filler cancelled stops waiting and withdraws its form.
    #[test]
    fn a_cancelled_filler_withdraws_its_form() {
        let tmp = tempfile::tempdir().unwrap();
        let app = std::sync::Arc::new(App::new(AppConfig::ephemeral(tmp.path())).unwrap());
        app.set_window_shown();
        let cancel = CancelToken::new();
        let filler = {
            let (app, cancel) = (std::sync::Arc::clone(&app), cancel.clone());
            std::thread::spawn(move || {
                app.fill(
                    Form::new(Words::as_written("Wait"), Words::as_written("OK")),
                    &cancel,
                )
                .is_none()
            })
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let id = loop {
            if let Some(asked) = app.take_forms().pop() {
                break asked.id;
            }
            assert!(std::time::Instant::now() < deadline, "never asked");
            std::thread::sleep(Duration::from_millis(10));
        };
        cancel.cancel();
        assert!(filler.join().unwrap());
        assert!(!app.form_waits(id));
    }

    /// A file to write holds the first name whose `when` holds, none
    /// holding a folder alone; it is no choice the answer must be one of.
    #[test]
    fn a_file_to_write_is_named_by_what_the_form_holds() {
        let field = Field::new(
            "save_as",
            Words::as_written("Save as"),
            Kind::Save {
                folders: vec![Choice::new("~/Documents", Words::as_written("Documents"))],
                names: vec![
                    Named::new("notes (booklet).pdf").when("layout", &["booklet"]),
                    Named::new("notes.pdf")
                        .when("layout", &["as_shown"])
                        .when("together", &["one"]),
                ],
                ending: ".pdf".to_owned(),
                alone: Words::as_written("Each named after its file"),
                beside: Words::as_written("Beside it"),
            },
        );
        let held = |pairs: &[(&str, &str)]| field.save_name(&values(pairs)).to_owned();
        assert_eq!(held(&[("layout", "booklet")]), "notes (booklet).pdf");
        assert_eq!(
            held(&[("layout", "as_shown"), ("together", "one")]),
            "notes.pdf"
        );
        assert_eq!(held(&[("layout", "as_shown"), ("together", "each")]), "");
        assert_eq!(field.refusal_words("/anywhere/x.pdf"), None);
        assert_eq!(
            Field::text("t", Words::as_written("T")).save_name(&values(&[])),
            ""
        );
    }
}
