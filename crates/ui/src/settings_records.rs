//! A list of records in the Settings dialog (`SettingKind::Records`): tile
//! servers, remotes, the languages and their grammars. The list is drawn
//! inset in its setting's card, a list under the setting rather than more
//! settings, saying so when it is empty; a long one (`FOLD`) has a filter
//! and shows its first rows until unfolded, or until a record is added,
//! which shows where it went. Each record is a row with its
//! actions (the owner's own, such as Test; Edit; Remove; a choice of its
//! own); one at a time is edited in place, a draft kept apart from the
//! rows, which are rebuilt whenever a setting changes. A record kept
//! elsewhere whose detail says what to do (`wraps`) shows it whole.
//!
//! A secret field's value goes to the desktop's keyring and never to the
//! settings (`skwir_platform::secrets`): saving a draft that holds a new
//! one stores it on a worker first, and only then puts the record, by its
//! id, in the list as it stands by then (what was removed, moved or ticked
//! while the keyring answered stays so), which says the keyring has it;
//! one the keyring refuses is asked again saying why. What the keyring
//! held before for each field is noted as it changes, and given back where
//! the record is not kept after all (`Held`): the keyring and the list
//! change together (a field the keyring did not say it held is changed
//! all the same, and not given back). Removing a record
//! forgets its secrets, those kept for it while it was removed too. The
//! whole list is validated before anything is kept, so a record the owner
//! refuses leaves nothing in the keyring. A record's keyring work runs in
//! the order it was asked (`keyring_job`), so what is given back never
//! lands over what a later Save kept. What the keyring answers once the
//! dialog is closed is kept without it (`KeyringDones`): the record saved
//! in its list as the settings hold it, or the keyring left as the list
//! says and why said.
use crate::sizes::TextSizes;
use crate::sizes::sized;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{AnyElement, Context, Entity, Focusable, Window, div, prelude::*, px};
use skwir_core::settings::{FieldKind, RecordField, SECRET_STORED, SettingKind};
use skwir_core::words;
use skwir_core::words::Words;
use skwir_platform::secrets::SecretRef;

use crate::controls::{self, ButtonStyle};
use crate::input::{InputEvent, TextInput};
use crate::settings::SettingsView;
use crate::theme::Theme;

pub(crate) type Record = serde_json::Map<String, serde_json::Value>;

/// Rows a list shows until unfolded; a longer one has a filter.
pub(crate) const FOLD: usize = 8;

/// A record's own choice (`choice`: its `value`, `label`, `choices`, each
/// a `value`, `label`, `detail` and whether `disabled`, and the `command`
/// choosing runs, with `args` and the value in its `field`), as Left and
/// Right step through it: the values that may be chosen, in order, and
/// the one held, as its owner's answer listed at `listed` (its revision)
/// says.
#[derive(Clone)]
pub(crate) struct Pick {
    pub(crate) focus: gpui::FocusHandle,
    run: Run,
    values: Vec<String>,
    held: Option<usize>,
    /// Its setting and its record, what `SettingsView::picks_asked` knows
    /// it by.
    asked_as: (String, String),
    listed: u64,
}

/// The value `delta` from `held` among values up to `last`, staying at
/// the ends: from none held, the first going right, the last going left.
fn stepped(held: Option<usize>, delta: i64, last: usize) -> usize {
    match held {
        Some(held) => {
            let held = i64::try_from(held).unwrap_or(0);
            usize::try_from((held + delta).max(0))
                .unwrap_or(0)
                .min(last)
        }
        None if delta < 0 => last,
        None => 0,
    }
}

/// What choosing a record's value runs.
#[derive(Clone)]
struct Run {
    command: String,
    args: serde_json::Value,
    field: String,
}

impl Run {
    fn of(choice: &serde_json::Map<String, serde_json::Value>) -> Option<Run> {
        Some(Run {
            command: choice.get("command")?.as_str()?.to_owned(),
            args: choice
                .get("args")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({})),
            field: choice
                .get("field")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("value")
                .to_owned(),
        })
    }

    /// Run it with `value`; what refuses it is said. Whether it was
    /// asked: the owner answers then (`ChoiceSource`).
    fn with(&self, app: &skwir_core::App, value: &str) -> bool {
        let mut args = self.args.clone();
        if !args.is_object() {
            args = serde_json::json!({});
        }
        args[self.field.as_str()] = serde_json::json!(value);
        let invocation = skwir_core::command::Invocation::with_args(self.command.as_str(), &args);
        match app.dispatch(&invocation) {
            Ok(_) => true,
            Err(error) => {
                app.notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error));
                false
            }
        }
    }
}

impl Pick {
    /// Choose the value `delta` from the one held, staying at the ends;
    /// with none of the values held (not chosen), Right the first, Left
    /// the last. Asked of its owner and not answered yet (its owner's
    /// revision as when asked), it asks nothing more: a key held down
    /// would ask again for what its answer, not listed yet, holds already.
    pub(crate) fn step(&self, delta: i64, view: &mut SettingsView) {
        let Some(last) = self.values.len().checked_sub(1) else {
            return;
        };
        if view.picks_asked.get(&self.asked_as) == Some(&self.listed) {
            return;
        }
        let at = stepped(self.held, delta, last);
        if Some(at) != self.held {
            self.ask(&self.values[at], view);
        }
    }

    /// Run the choice of `value`, and wait for its owner's answer.
    fn ask(&self, value: &str, view: &mut SettingsView) {
        if self.run.with(&view.app, value) {
            view.picks_asked.insert(self.asked_as.clone(), self.listed);
        }
    }
}

/// The label of a record's Edit.
fn edit_words() -> Words {
    words!(
        records_edit = "Edit",
        note = "A button of a record in a list of the settings (a tile server): change it."
    )
}

/// The label of a record's Remove.
fn remove_words() -> Words {
    words!(
        records_remove = "Remove",
        note = "A button of a record in a list of the settings (a tile server): take it out."
    )
}

/// Whether a click on the Remove of the record `at` (its list's key and
/// its id) removes it: where it asks first (`asks_first`), a first click
/// only arms it (`armed`), and the second removes; any other Remove
/// clicked lets an armed one go.
pub(crate) fn remove_goes(
    armed: &mut Option<(String, String)>,
    asks_first: bool,
    at: &(String, String),
) -> bool {
    if asks_first && armed.as_ref() != Some(at) {
        *armed = Some(at.clone());
        return false;
    }
    *armed = None;
    true
}

/// Whether the record `id` among `records` (a list's records as listed,
/// JSON) still offers a Remove that asks first: there, not changed by
/// another program (`fixed`), saying what removing it does (`asks`).
pub(crate) fn still_asks(records: &str, id: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(records)
        .ok()
        .as_ref()
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|record| record.get("id").and_then(serde_json::Value::as_str) == Some(id))
        .any(|record| {
            record.get("fixed").and_then(serde_json::Value::as_bool) != Some(true)
                && record
                    .get("asks")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|asks| !asks.is_empty())
        })
}

/// The label of a record's Remove once clicked, where it asks first.
fn remove_again_words() -> Words {
    words!(
        records_remove_confirm = "Click again to remove",
        note = "A record's Remove, once clicked where removing asks first (a model, fetched again only from the network): click it again to remove the record. What removing does is said under the record meanwhile."
    )
}

/// A row of a list inset in its setting's card: a line between rows.
fn inset_row(theme: &Theme, first: bool) -> gpui::Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .when(!first, |d| d.border_t_1().border_color(theme.border))
}

/// The records a setting's editor text holds, for a list with no secret
/// (the keyboard's bindings); see [`records_of`].
pub(crate) fn records(text: &str) -> Vec<Record> {
    records_with(text, &[])
}

/// The records of list `spec` its editor text holds, a record copied by
/// hand with its id given one of its own (`own_ids`).
pub(crate) fn records_of(spec: &skwir_core::settings::SettingSpec, text: &str) -> Vec<Record> {
    let secrets: Vec<&str> = spec
        .constraints
        .fields
        .iter()
        .filter(|field| field.kind == FieldKind::Secret)
        .map(|field| field.key.as_str())
        .collect();
    records_with(text, &secrets)
}

fn records_with(text: &str, secrets: &[&str]) -> Vec<Record> {
    let mut list: Vec<Record> = serde_json::from_str(text).unwrap_or_default();
    own_ids(&mut list, secrets);
    list
}

/// A later record of an id another holds already (one copied by hand in
/// the settings file) given one of its own: Edit and Remove act on the
/// row they are pressed on, and the list's next change keeps it
/// (`settings.check` notes the repeat, `SettingSpec::repeated_ids`). Its
/// id is made from what the record holds, `id-` and eight hex digits,
/// never from its place: the same at every read of the record, whatever
/// comes and goes above it while its form or its keyring job is out. Its
/// `secrets` fields that said the keyring keeps them say nothing any
/// more: the keyring keeps the original's, under the id it holds, and none
/// under the new one, so its form asks for one.
fn own_ids(list: &mut [Record], secrets: &[&str]) {
    use std::hash::{Hash, Hasher};
    let id_of = |record: &Record| {
        record
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
    };
    let mut taken: std::collections::HashSet<String> = list.iter().filter_map(id_of).collect();
    if taken.len() == list.iter().filter_map(id_of).count() {
        return;
    }
    let mut seen = std::collections::HashSet::new();
    for record in list.iter_mut() {
        let Some(id) = id_of(record) else {
            continue;
        };
        if seen.insert(id.clone()) {
            continue;
        }
        // What it holds, but its id: the same for one record at every read.
        let mut held = record.clone();
        held.remove("id");
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&held)
            .unwrap_or_default()
            .hash(&mut hasher);
        let made = format!("{id}-{:08x}", hasher.finish() & 0xffff_ffff);
        // One of more candidates than ids taken is free (two copies alike).
        let own = std::iter::once(made.clone())
            .chain((1..=taken.len()).map(|n| format!("{made}-{n}")))
            .find(|own| !taken.contains(own))
            .unwrap_or_default();
        taken.insert(own.clone());
        seen.insert(own.clone());
        record.insert("id".into(), own.into());
        for field in secrets {
            if record.get(*field).and_then(|v| v.as_str()) == Some(SECRET_STORED) {
                record.remove(*field);
            }
        }
    }
}

/// What an owner keeping a list elsewhere says of it beside its records
/// (`RecordSource`, ADR-150, 6): its groups, in order, a note under it,
/// said for the window, and whether the whole list is dimmed (`dimmed`:
/// it does nothing where it is, as its note says; Kept live under skwird's
/// system service).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Shape {
    pub groups: Vec<Group>,
    pub note: Option<String>,
    pub dimmed: bool,
}

/// A group of a list: the records whose `group` is its `id`, headed by its
/// title and its switch.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Group {
    pub id: String,
    pub title: String,
    pub switch: Option<Toggle>,
}

/// A group's switch or a record's tick: whether it is on, and what turns
/// it the other way (its command, run with its `args` and `on`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Toggle {
    pub on: bool,
    pub command: String,
    pub args: serde_json::Value,
}

impl Toggle {
    pub(crate) fn of(value: Option<&serde_json::Value>) -> Option<Toggle> {
        let toggle = value?.as_object()?;
        Some(Toggle {
            on: toggle.get("on")?.as_bool()?,
            command: toggle.get("command")?.as_str()?.to_owned(),
            args: toggle
                .get("args")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({})),
        })
    }

    /// What turns it the other way.
    pub(crate) fn turned(&self) -> skwir_core::command::Invocation {
        let mut args = self.args.clone();
        match args.as_object_mut() {
            Some(args) => {
                args.insert("on".into(), serde_json::json!(!self.on));
            }
            None => args = serde_json::json!({ "on": !self.on }),
        }
        skwir_core::command::Invocation::with_args(self.command.as_str(), &args)
    }
}

impl Shape {
    /// What an owner's answer, said, says beside its records.
    pub(crate) fn of(answer: &serde_json::Value) -> Shape {
        let text = |value: Option<&serde_json::Value>| value?.as_str().map(str::to_owned);
        Shape {
            groups: answer
                .get("groups")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|group| {
                    Some(Group {
                        id: text(group.get("id"))?,
                        title: text(group.get("title")).unwrap_or_default(),
                        switch: Toggle::of(group.get("switch")),
                    })
                })
                .collect(),
            note: text(answer.get("note")).filter(|note| !note.is_empty()),
            dimmed: answer.get("dimmed").and_then(serde_json::Value::as_bool) == Some(true),
        }
    }
}

/// A line of a list as it is drawn: a group's heading, or a record (none
/// for the one being added), dimmed while its group's switch is off.
enum Line<'a> {
    Heading(&'a Group, usize),
    Record(usize, Option<&'a Record>, bool),
}

/// The lines of `shown`, under their groups' headings in `shape`'s order
/// (a group with nothing shown has none), what no group holds last; the
/// records alone where the owner groups none. Every record is dimmed where
/// the owner dims the list.
fn lines<'a>(shape: &'a Shape, shown: &[(usize, Option<&'a Record>)]) -> Vec<Line<'a>> {
    let all = shape.dimmed;
    if shape.groups.is_empty() {
        return shown
            .iter()
            .map(|(index, record)| Line::Record(*index, *record, all))
            .collect();
    }
    let group_of = |record: &Record| {
        record
            .get("group")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    let mut held: std::collections::HashMap<String, Vec<(usize, Option<&'a Record>)>> =
        std::collections::HashMap::new();
    let mut loose = Vec::new();
    let known: std::collections::HashSet<&str> =
        shape.groups.iter().map(|g| g.id.as_str()).collect();
    for (index, record) in shown {
        match record.and_then(group_of) {
            Some(group) if known.contains(group.as_str()) => {
                held.entry(group).or_default().push((*index, *record));
            }
            _ => loose.push((*index, *record)),
        }
    }
    let mut lines = Vec::new();
    for group in &shape.groups {
        let Some(records) = held.remove(&group.id) else {
            continue;
        };
        let off = all || group.switch.as_ref().is_some_and(|s| !s.on);
        lines.push(Line::Heading(group, records.len()));
        lines.extend(
            records
                .into_iter()
                .map(|(index, record)| Line::Record(index, record, off)),
        );
    }
    lines.extend(
        loose
            .into_iter()
            .map(|(index, record)| Line::Record(index, record, all)),
    );
    lines
}

/// What an owner keeping a setting elsewhere answers (`RecordSource`,
/// `ChoiceSource`), its words said for the window: each words' data in it
/// (`Words::to_data`, which an agent reads in English) said in the
/// window's language, text as written left as it is. What a choice or an
/// action runs with (`args`) is the owner's, sent back as it came.
pub(crate) fn said_answer(mut answer: serde_json::Value) -> serde_json::Value {
    fn say(value: &mut serde_json::Value) {
        // A record or a choice is no words' data, and reads as none.
        if value.is_object()
            && let Ok(words) = <Words as serde::Deserialize>::deserialize(&*value)
        {
            *value = serde_json::Value::String(words.say());
            return;
        }
        match value {
            serde_json::Value::Object(fields) => fields
                .iter_mut()
                .filter(|(name, _)| *name != "args")
                .for_each(|(_, field)| say(field)),
            serde_json::Value::Array(items) => items.iter_mut().for_each(say),
            _ => {}
        }
    }
    say(&mut answer);
    answer
}

impl SettingsView {
    /// The records of setting `key` whose editor text is `value`, parsed
    /// once for each text: a list is drawn every frame, and may hold
    /// hundreds (the Grammars' languages).
    pub(crate) fn parsed_records(&self, key: &str, value: &str) -> Rc<Vec<Record>> {
        let mut parsed = self.parsed_records.borrow_mut();
        if let Some((text, records)) = parsed.get(key)
            && text == value
        {
            return Rc::clone(records);
        }
        let list = Rc::new(match self.row(key) {
            Some(row) => records_of(&row.spec, value),
            None => records(value),
        });
        parsed.insert(key.to_owned(), (value.to_owned(), Rc::clone(&list)));
        list
    }
}

fn text_of(record: &Record, key: &str) -> String {
    match record.get(key) {
        Some(serde_json::Value::String(text)) => text.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// A record whose form is open over the dialog: its id, whether it is
/// not in the list yet, and the form's (`App::ask_form`).
pub(crate) struct Draft {
    id: String,
    form: u64,
}

/// What a record's form came back with, from the thread that waited for
/// it: its answer, `None` for Cancel, and the form, asked again with why
/// where the list refuses what it holds.
pub(crate) struct FormDone {
    key: String,
    id: String,
    new: bool,
    form: skwir_core::form::Form,
    answer: Option<skwir_core::form::Answer>,
}

/// What a keyring job came back with, for record `id` of `key`: the
/// record to keep, put in the list as it stands once the keyring answered
/// (what changed in it meanwhile stays), or why not, its form asked
/// again saying so.
pub(crate) struct KeyringDone {
    key: String,
    id: String,
    new: bool,
    record: Record,
    form: skwir_core::form::Form,
    /// What the form held, its secrets left out (`Form::again` never shows
    /// one again).
    values: skwir_core::form::Values,
    /// What the keyring's own window calls its secrets.
    label: String,
    /// The record's name as the user wrote it (else its id), for what is
    /// said of it once the dialog is closed.
    name: String,
    /// What the keyring held before for each field changed, given back if
    /// the record is not kept after all; or why it changed nothing.
    result: Result<Held, Words>,
}

/// Where keyring jobs leave what they came back with: for the dialog's
/// next sync while it is open; once it is closed, each is kept where it
/// ends (`kept_closed`), so a Save the keyring answered after the dialog
/// went is saved still, or the keyring left as its list says.
pub(crate) struct KeyringDones {
    slot: Arc<parking_lot::Mutex<Dones>>,
    app: std::sync::Weak<skwir_core::App>,
}

#[derive(Default)]
struct Dones {
    done: Vec<KeyringDone>,
    /// The dialog closed: no sync takes `done` any more.
    closed: bool,
}

impl KeyringDones {
    pub(crate) fn new(app: &Arc<skwir_core::App>) -> Self {
        Self {
            slot: Arc::default(),
            app: Arc::downgrade(app),
        }
    }

    /// What keyring jobs came back with since last taken.
    fn take(&self) -> Vec<KeyringDone> {
        std::mem::take(&mut self.slot.lock().done)
    }

    /// A keyring job's way back.
    fn back(&self) -> KeyringBack {
        KeyringBack(Arc::clone(&self.slot))
    }
}

impl Drop for KeyringDones {
    /// The dialog closed: what waited for its sync is kept without it, in
    /// its record's turn at the keyring, after what was asked of it before.
    fn drop(&mut self) {
        let waiting = {
            let mut slot = self.slot.lock();
            slot.closed = true;
            std::mem::take(&mut slot.done)
        };
        let Some(app) = self.app.upgrade() else {
            return;
        };
        for done in waiting {
            let (key, id, kept) = (done.key.clone(), done.id.clone(), Arc::clone(&app));
            keyring_job(
                &app.scheduler,
                skwir_core::scheduler::Priority::Normal,
                app.lifetime().child(),
                &key,
                &id,
                Box::new(move || kept_closed(&kept, done)),
            );
        }
    }
}

/// A keyring job's way back to its dialog (`KeyringDones`).
struct KeyringBack(Arc<parking_lot::Mutex<Dones>>);

impl KeyringBack {
    /// Hand `done` to the dialog's next sync, or, the dialog closed, keep
    /// it here (`kept_closed`): on the job's worker, in its record's turn.
    fn send(&self, app: &Arc<skwir_core::App>, done: KeyringDone) {
        let mut slot = self.0.lock();
        if slot.closed {
            drop(slot);
            kept_closed(app, done);
            return;
        }
        slot.done.push(done);
        drop(slot);
        app.wake();
    }
}

/// What became of a record kept once its dialog closed (`save_closed`).
enum KeptClosed {
    /// Put in its list, which is saved.
    Saved,
    /// Not saved: the keyring is left as the list says (`Undo`), and why is
    /// said, where there is something to say (a record its file no longer
    /// holds is gone, as it is while the dialog is open).
    NotKept(Undo, Option<Words>),
}

/// How long a record kept once its dialog closed waits for a save
/// already running to end (`SaveTurn::after_running`, woken as it ends):
/// `settings.apply` refuses one meanwhile, and no dialog's sync is left to
/// send it after. A save is a file written on a worker, ended in a moment.
const SAVE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Records kept once their dialog closed are saved one at a time, each
/// reading its list once the save before it ended: two of one list kept
/// at once would each save the list without the other.
static SAVED_CLOSED: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

/// Keep what a keyring job came back with once its dialog closed, on a
/// worker: the record saved in its list as the settings hold it, or the
/// keyring left as the list says and why said in a notice. No form is
/// asked again: no dialog shows it.
fn kept_closed(app: &Arc<skwir_core::App>, done: KeyringDone) {
    let KeyringDone {
        key,
        id,
        new,
        record,
        label,
        name,
        result,
        ..
    } = done;
    // Its setting gone meanwhile (its plugin turned off): not kept, as an
    // open dialog's sync does.
    let Some(spec) = app.settings.spec(&key) else {
        undo_secrets(app, &key, &id, label, not_kept(result, false));
        return;
    };
    if let KeptClosed::NotKept(undo, why) = save_closed(app, &spec, new, &record, result) {
        undo_secrets(app, &key, &id, label, undo);
        if let Some(why) = why {
            app.notify(
                skwir_core::app::NotifyLevel::Error,
                words!(
                    records_not_saved_closed = "{ $record } was not saved in { $setting }: { $error }",
                    record = skwir_core::words::Named(Words::name_alone(name)),
                    setting = spec.title.clone(),
                    error = why,
                    note = "Said once the Settings dialog was closed while the desktop's keyring kept a record's secret (a password): the record (its name, as the user wrote it) was not added to or changed in the setting's list (setting: Tile servers); error is why."
                ),
            );
        }
    }
}

/// Put `record` (`new`: at the end) in the list of `spec` as the settings
/// hold it once a save running ended, by its id, and save it there, as
/// `settings.apply` does, what its keyring job came back with being
/// `result`; or what the keyring is left to do, and why not: the save's
/// turn is claimed before the list is read, so that no save comes between
/// (`SaveTurn`), and the save runs here, so that one that fails is said.
fn save_closed(
    app: &Arc<skwir_core::App>,
    spec: &skwir_core::settings::SettingSpec,
    new: bool,
    record: &Record,
    result: Result<Held, Words>,
) -> KeptClosed {
    // Never on the window's thread: what waits here is a worker.
    debug_assert!(!skwir_core::scheduler::on_window_thread());
    let _one_at_a_time = SAVED_CLOSED.lock();
    // Still running past it, the record is not kept, and why is said.
    let turn = skwir_core::settings::SaveTurn::after_running(app, SAVE_WAIT);
    let id = text_of(record, "id");
    let text = app
        .settings
        .text(&spec.key)
        .unwrap_or_else(|| skwir_core::settings::SettingSpec::format_value(&spec.default));
    let listed = lists(spec, &text, &id);
    let not_saved = |turn: Option<skwir_core::settings::SaveTurn>, undo, why| {
        if let Some(turn) = turn {
            turn.give_back();
        }
        KeptClosed::NotKept(undo, why)
    };
    let held = match result {
        Ok(held) => held,
        // The keyring refused: what it took was given back.
        Err(why) => {
            return not_saved(turn.ok(), not_kept(Err(why.clone()), listed), Some(why));
        }
    };
    let turn = match turn {
        Ok(turn) => turn,
        Err(error) => {
            let why = Words::of_error(error);
            return KeptClosed::NotKept(not_kept(Ok(held), listed), Some(why));
        }
    };
    let stored = app.settings.get::<toml::Value>(&spec.key);
    let list = match placed_in(spec, &text, stored.as_ref(), record, new) {
        Ok(Some(list)) => list,
        Ok(None) => return not_saved(Some(turn), Undo::Forget, None),
        Err(why) => return not_saved(Some(turn), not_kept(Ok(held), listed), Some(why)),
    };
    let changes = std::collections::BTreeMap::from([(spec.key.clone(), list)]);
    match turn.save(&changes) {
        Ok(()) => KeptClosed::Saved,
        Err(error) => KeptClosed::NotKept(not_kept(Ok(held), listed), Some(Words::of_error(error))),
    }
}

/// The list `text` of `spec` with `record` in it, in its place (by its
/// id), or at the end when `new`, checked as a whole against `stored`:
/// `None` where an edited record is in the list no more (its file read
/// again without it).
fn placed_in(
    spec: &skwir_core::settings::SettingSpec,
    text: &str,
    stored: Option<&toml::Value>,
    record: &Record,
    new: bool,
) -> Result<Option<String>, Words> {
    let mut list = records_of(spec, text);
    if !put_in(&mut list, record, new) {
        return Ok(None);
    }
    let text = serde_json::to_string(&list).unwrap_or_default();
    spec.parse_over(&text, stored)
        .map(|_| Some(text))
        .map_err(Words::of_error)
}

/// Whether the list `text` of `spec` holds record `id`.
fn lists(spec: &skwir_core::settings::SettingSpec, text: &str, id: &str) -> bool {
    records_of(spec, text)
        .iter()
        .any(|r| r.get("id").and_then(|v| v.as_str()) == Some(id))
}

/// Leave the keyring as the list says for record `id` of `key`, whose
/// form's change is not kept (`not_kept`).
fn undo_secrets(app: &Arc<skwir_core::App>, key: &str, id: &str, label: String, undo: Undo) {
    match undo {
        Undo::Forget => forget_secrets_of(app, key, id),
        Undo::GiveBack(held) => give_back_secrets(app, key, id, label, held),
        Undo::Nothing => {}
    }
}

/// Give the keyring back what it held for record `id` of `key` before a
/// form changed it (`held`), on a worker: the record was not kept.
fn give_back_secrets(app: &Arc<skwir_core::App>, key: &str, id: &str, label: String, held: Held) {
    if held.is_empty() {
        return;
    }
    let (owner, weak) = (key.to_owned(), app.weak());
    let at = id.to_owned();
    keyring_job(
        &app.scheduler,
        skwir_core::scheduler::Priority::Normal,
        app.lifetime().child(),
        key,
        id,
        Box::new(move || {
            if let Err(error) = give_back(&Desktop, &owner, &at, &label, held)
                && let Some(app) = weak.upgrade()
            {
                app.notify(skwir_core::app::NotifyLevel::Error, not_given_back(error));
            }
        }),
    );
}

/// Forget every secret the keyring keeps for record `id` of `key`, on a
/// worker: it is in the list no more.
fn forget_secrets_of(app: &Arc<skwir_core::App>, key: &str, id: &str) {
    let (owner, at, weak) = (key.to_owned(), id.to_owned(), app.weak());
    keyring_job(
        &app.scheduler,
        skwir_core::scheduler::Priority::Normal,
        app.lifetime().child(),
        key,
        id,
        Box::new(move || {
            if let Err(error) = skwir_platform::secrets::delete_record(&owner, &at)
                && let Some(app) = weak.upgrade()
            {
                app.notify(
                    skwir_core::app::NotifyLevel::Error,
                    words!(
                        records_keyring_kept = "The keyring kept a secret of the record removed: { $error }",
                        error = error,
                        note = "A record holding a secret (a password) was removed, and the desktop's keyring did not forget the secret."
                    ),
                );
            }
        }),
    );
}

/// What the keyring held for each field of a record a form changed: a
/// secret kept, none, or not said (why), until the record is kept; given
/// back (`give_back`) if it is not, so the keyring and the list change
/// together. No `Debug`: it holds secrets.
type Held<S = skwir_platform::secrets::SecretText> = Vec<(String, anyhow::Result<Option<S>>)>;

/// The keyring a record's form changes: the desktop's (`Desktop`), or one
/// a test stands in with.
trait Keyring {
    /// A secret read from it.
    type Secret;
    fn lookup(&self, at: SecretRef<'_>) -> anyhow::Result<Option<Self::Secret>>;
    fn store(&self, at: SecretRef<'_>, label: &str, secret: &str) -> anyhow::Result<()>;
    fn delete(&self, at: SecretRef<'_>) -> anyhow::Result<()>;
    /// What `secret` says, to keep it again.
    fn exposed(secret: &Self::Secret) -> &str;
}

/// The desktop's keyring (`skwir_platform::secrets`).
struct Desktop;

impl Keyring for Desktop {
    type Secret = skwir_platform::secrets::SecretText;
    fn lookup(&self, at: SecretRef<'_>) -> anyhow::Result<Option<Self::Secret>> {
        skwir_platform::secrets::lookup(at)
    }
    fn store(&self, at: SecretRef<'_>, label: &str, secret: &str) -> anyhow::Result<()> {
        skwir_platform::secrets::store(at, label, secret)
    }
    fn delete(&self, at: SecretRef<'_>) -> anyhow::Result<()> {
        skwir_platform::secrets::delete(at)
    }
    fn exposed(secret: &Self::Secret) -> &str {
        secret.expose()
    }
}

/// Where field `field` of record `id` of `setting` keeps its secret.
fn secret_at<'a>(setting: &'a str, id: &'a str, field: &'a str) -> SecretRef<'a> {
    SecretRef {
        setting,
        record: id,
        field,
    }
}

/// Keep `secrets` (field, secret) and forget `forgotten` for record `id`
/// of `setting`, on a worker, noting in `held` what each field held
/// before: stopped at the first the keyring refuses, saying why. A
/// keyring that does not say what a field held changes it all the same,
/// the field noted unread: nothing gives it back then. A record just
/// added (`new`) is not read: its id is new and holds nothing, so each
/// field held none and its give-back is a Forget, and a keyring that
/// confirms each read asks nothing more for it (R3B-4).
#[allow(clippy::too_many_arguments)] // where, whether added, what changes, what it held
fn change_secrets<K: Keyring>(
    keyring: &K,
    setting: &str,
    id: &str,
    new: bool,
    label: &str,
    secrets: &[(String, String)],
    forgotten: &[String],
    held: &mut Held<K::Secret>,
) -> Result<(), Words> {
    let held_before = |at| if new { Ok(None) } else { keyring.lookup(at) };
    for (field, secret) in secrets {
        let at = secret_at(setting, id, field);
        let was = held_before(at);
        keyring.store(at, label, secret).map_err(|error| {
            words!(
                records_keyring_failed = "The keyring did not keep it: { $error }",
                error = error,
                note = "Why a record holding a secret (a password) was not saved: the desktop's keyring refused it."
            )
        })?;
        held.push((field.clone(), was));
    }
    for field in forgotten {
        let at = secret_at(setting, id, field);
        let was = held_before(at);
        keyring.delete(at).map_err(|error| {
            words!(
                records_keyring_not_forgotten = "The keyring did not forget the secret: { $error }",
                error = error,
                note = "Why a record whose secret (a password) was to be forgotten was not saved: the desktop's keyring did not let go of it."
            )
        })?;
        held.push((field.clone(), was));
    }
    Ok(())
}

/// Give back what the keyring held for record `id`'s fields before a form
/// changed them (`held`): kept again, or forgotten where it held none;
/// every field it can, the first failure said after. A field the keyring
/// did not say it held keeps what the form gave it, said by why it was
/// not read.
fn give_back<K: Keyring>(
    keyring: &K,
    setting: &str,
    id: &str,
    label: &str,
    held: Held<K::Secret>,
) -> anyhow::Result<()> {
    let mut failed = None;
    for (field, was) in held.into_iter().rev() {
        let at = secret_at(setting, id, &field);
        let given = match was {
            Ok(Some(secret)) => keyring.store(at, label, K::exposed(&secret)),
            Ok(None) => keyring.delete(at),
            Err(unread) => Err(unread),
        };
        if let Err(error) = given {
            failed.get_or_insert(error);
        }
    }
    failed.map_or(Ok(()), Err)
}

/// Why a secret a record not kept was given is still in the keyring.
fn not_given_back(error: anyhow::Error) -> Words {
    words!(
        records_keyring_not_given_back =
            "The keyring kept a secret of a record not saved: { $error }",
        error = error,
        note = "A record holding a secret (a password) was not saved, and the desktop's keyring did not take back the secret it was given for it: error is why, the keyring's refusal, or that it did not say what it held before."
    )
}

/// What the keyring is left holding for a record whose form's change is
/// not kept (`not_kept`).
enum Undo {
    /// Every secret of the record forgotten: no list holds it.
    Forget,
    /// What the change took given back (`give_back`).
    GiveBack(Held),
    /// Nothing more: the keyring job gave back what it took.
    Nothing,
}

/// What is done in the keyring for a record whose form's change is not
/// kept, by what its keyring job came back with (`result`) and whether the
/// list holds the record (`listed`): forgotten where it does not, whatever
/// the job gave back (a Remove's Forget may have run before it), else
/// given back what the job took, which a job refused halfway did itself.
fn not_kept(result: Result<Held, Words>, listed: bool) -> Undo {
    match result {
        _ if !listed => Undo::Forget,
        Ok(held) => Undo::GiveBack(held),
        Err(_) => Undo::Nothing,
    }
}

/// One record's keyring work, waiting its turn (`keyring_job`).
type KeyringJob = Box<dyn FnOnce() + Send + 'static>;

/// The keyring work asked for each record of a list (its setting and
/// id) behind its job running, process-wide as the keyring is: a dialog
/// closed and opened again meets what the last one left.
static KEYRING_JOBS: parking_lot::Mutex<
    std::collections::BTreeMap<(String, String), std::collections::VecDeque<KeyringJob>>,
> = parking_lot::Mutex::new(std::collections::BTreeMap::new());

/// Run `job`, keyring work for record `id` of `setting`, on a worker
/// once every job asked before it for that record has ended, at
/// `priority` where none is running: a give-back never lands over the
/// secret a later Save kept, a store never after the Forget a later
/// Remove asked. Records apart run apart. A record's jobs run in one
/// turn, `cancel` its first's: cancelled before it starts (the program
/// ending), what waited behind it is let go of too.
fn keyring_job(
    scheduler: &skwir_core::scheduler::Scheduler,
    priority: skwir_core::scheduler::Priority,
    cancel: skwir_core::CancelToken,
    setting: &str,
    id: &str,
    job: KeyringJob,
) {
    let record = (setting.to_owned(), id.to_owned());
    {
        let mut jobs = KEYRING_JOBS.lock();
        if let Some(waiting) = jobs.get_mut(&record) {
            // Its turn running takes it once what was asked before ends.
            waiting.push_back(job);
            return;
        }
        jobs.insert(record.clone(), std::collections::VecDeque::new());
    }
    let mut turn = Turn {
        record,
        ended: false,
    };
    scheduler.spawn(priority, "settings-keyring", cancel, move || {
        let mut next = Some(job);
        while let Some(job) = next {
            job();
            next = turn.next();
        }
    });
}

/// A record's turn at the keyring (`keyring_job`): it lasts while jobs of
/// the record wait, and ends with the last, or with its worker's job
/// dropped unrun.
struct Turn {
    record: (String, String),
    /// The record's place in `KEYRING_JOBS` let go of: a job asked since
    /// starts a turn of its own.
    ended: bool,
}

impl Turn {
    /// The record's next job, or none: the turn ends, under the lock a
    /// job asked joins it by.
    fn next(&mut self) -> Option<KeyringJob> {
        let mut jobs = KEYRING_JOBS.lock();
        let next = jobs
            .get_mut(&self.record)
            .and_then(std::collections::VecDeque::pop_front);
        if next.is_none() {
            jobs.remove(&self.record);
            self.ended = true;
        }
        next
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        if !self.ended {
            // Dropped unrun, or a job panicked: what waited is let go of,
            // outside the lock.
            let gone = KEYRING_JOBS.lock().remove(&self.record);
            drop(gone);
        }
    }
}

/// The context menu's submenus by id, as a list's rows name them
/// (`SettingsView::submenu_title`), for one revision of the menus and one
/// list's owner.
pub(crate) struct SubmenusNamed {
    revision: u64,
    owner: String,
    titles: std::collections::HashMap<String, Words>,
}

/// `record` put in `list` in its place, by its id, or at its end when
/// `new`: false, and `list` left as it is, where an edited record is in it
/// no more.
fn put_in(list: &mut Vec<Record>, record: &Record, new: bool) -> bool {
    let id = record.get("id").and_then(|v| v.as_str());
    match list
        .iter_mut()
        .find(|r| r.get("id").and_then(|v| v.as_str()) == id)
    {
        Some(existing) => existing.clone_from(record),
        None if new => list.push(record.clone()),
        None => return false,
    }
    true
}

/// A record being dragged to another place in its list.
#[derive(Clone)]
pub(crate) struct RecordDrag {
    key: String,
    /// Its place in the list when the drag started.
    index: usize,
}

/// `list` with the item at `from` moved into the gap before the item at
/// `gap` (`list.len()` for the end); `None` when that is where it is.
pub(crate) fn moved<T: Clone>(list: &[T], from: usize, gap: usize) -> Option<Vec<T>> {
    if from >= list.len() || gap > list.len() || gap == from || gap == from + 1 {
        return None;
    }
    let mut out = list.to_vec();
    let item = out.remove(from);
    out.insert(if gap > from { gap - 1 } else { gap }, item);
    Some(out)
}

/// `list` with a record for each of `paths` it has not, its path in `field`;
/// `None` where it has them all.
fn with_files(
    mut list: Vec<Record>,
    field: &str,
    paths: &[std::path::PathBuf],
) -> Result<Option<Vec<Record>>, Words> {
    let before = list.len();
    for path in paths {
        let Some(text) = path.to_str() else {
            return Err(words!(
                records_file_not_text =
                    "{ $file } was not added: the settings cannot keep its name, which is not text",
                file = path.as_path(),
                note = "Said under a list of files in the settings when one whose name holds bytes that are no text is added."
            ));
        };
        if list.iter().any(|record| text_of(record, field) == text) {
            continue;
        }
        let mut record = Record::new();
        record.insert("id".into(), new_id().into());
        record.insert(field.to_owned(), text.into());
        list.push(record);
    }
    Ok((list.len() > before).then_some(list))
}

/// A file as a list of files names it: its name, and the folder it is in.
fn file_said(path: &std::path::Path) -> Option<(String, String)> {
    let name = Words::name_alone(path.file_name()?.to_string_lossy().into_owned());
    let folder = skwir_core::os_path::from_home(path.parent()?);
    Some((name.say(), folder.alone().say()))
}

/// A fresh record id: unique among a list's, and saying nothing.
pub(crate) fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    format!("{:012x}", hasher.finish() & 0xffff_ffff_ffff)
}

impl SettingsView {
    /// Edit the record `id` of `key`, or a new one: in the form every list
    /// is edited in, over the dialog (`App::ask_form`).
    pub(crate) fn edit_record(
        &mut self,
        key: &str,
        id: Option<&str>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.ask_record(key, id, &serde_json::Map::new());
    }

    /// A new record of `key`, its fields filled as `prefill` says by their
    /// keys (Open With › Add Custom Action…: the selection's types); a
    /// form already open for the list is left as it is.
    pub(crate) fn add_record_with(
        &mut self,
        key: &str,
        prefill: &serde_json::Map<String, serde_json::Value>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.ask_record(key, None, prefill);
    }

    /// Ask the form of record `id` of `key` (a new one's for `None`, filled
    /// as `prefill` says).
    fn ask_record(
        &mut self,
        key: &str,
        id: Option<&str>,
        prefill: &serde_json::Map<String, serde_json::Value>,
    ) {
        if self.drafts.contains_key(key) {
            return;
        }
        let Some(row) = self.row(key) else {
            return;
        };
        let (spec, list) = (row.spec.clone(), records_of(&row.spec, &row.value));
        let mut record = id
            .and_then(|id| {
                list.iter()
                    .find(|r| r.get("id").and_then(|v| v.as_str()) == Some(id))
                    .cloned()
            })
            .unwrap_or_default();
        for (field, value) in prefill {
            record.insert(field.clone(), value.clone());
        }
        let new = id.is_none();
        // What the context menu has that the form names: its groups'
        // first rows, its submenus.
        let fields = &spec.constraints.fields;
        let (examples, submenus) = if fields.iter().any(|field| {
            field.submenus
                || matches!(&field.kind, FieldKind::Choice { choices, .. }
                    if choices.iter().any(|choice| choice.menu_group.is_some()))
        }) {
            let items = self.app.registry.menus.all();
            let owner = skwir_core::settings::owner_of(&spec.key);
            (
                crate::menu::group_examples(&items, owner),
                crate::menu::submenus(&items, owner),
            )
        } else {
            (std::collections::BTreeMap::new(), Vec::new())
        };
        let menus = Menus { examples, submenus };
        let form = record_form(&spec, &list, &record, new, &menus);
        let id = id.map_or_else(new_id, str::to_owned);
        self.ask_record_form(key, id, new, form);
    }

    /// Show `form` for record `id` of `key`, and wait for its answer on a
    /// thread of its own, which hands it to the dialog's next sync.
    fn ask_record_form(&mut self, key: &str, id: String, new: bool, form: skwir_core::form::Form) {
        let (asked, answer) = self.app.ask_form(form.clone());
        self.drafts.insert(
            key.to_owned(),
            Draft {
                id: id.clone(),
                form: asked,
            },
        );
        let (slot, weak, key) = (
            Arc::clone(&self.record_forms),
            self.app.weak(),
            key.to_owned(),
        );
        let waited = std::thread::Builder::new()
            .name("skwir-record-form".into())
            .spawn(move || {
                // Ends unanswered once the window closes or takes it back.
                let answer = answer.recv().ok().flatten();
                if let Ok(mut done) = slot.lock() {
                    done.push(FormDone {
                        key,
                        id,
                        new,
                        form,
                        answer,
                    });
                }
                if let Some(app) = weak.upgrade() {
                    app.wake();
                }
            });
        if waited.is_err() {
            self.app.withdraw_form(asked);
        }
    }

    /// Take what records' forms came back with: keep the record, ask again
    /// saying why not, or let it go.
    pub(crate) fn drain_record_forms(&mut self, cx: &mut Context<Self>) -> bool {
        let done: Vec<FormDone> = self
            .record_forms
            .lock()
            .map(|mut done| std::mem::take(&mut *done))
            .unwrap_or_default();
        let any = !done.is_empty();
        for FormDone {
            key,
            id,
            new,
            form,
            answer,
        } in done
        {
            // One taken back (its record removed) answers nothing.
            if self.drafts.get(&key).is_none_or(|draft| draft.id != id) {
                continue;
            }
            match answer {
                Some(skwir_core::form::Answer::Accepted(values)) => {
                    self.record_answered(&key, id, new, form, &values, cx);
                }
                _ => {
                    self.drafts.remove(&key);
                }
            }
        }
        any
    }

    /// Turn record `id`'s tick (the toggle `field` ticks its row with) on
    /// or off, and keep the list: as Save would, refused whole when it
    /// does not hold.
    pub(crate) fn flip_tick(&mut self, key: &str, id: &str, field: &str, cx: &mut Context<Self>) {
        let Some(row) = self.row(key) else {
            return;
        };
        let (spec, mut list) = (row.spec.clone(), records_of(&row.spec, &row.value));
        let default = spec.constraints.fields.iter().find_map(|f| match f.kind {
            FieldKind::Toggle { default, .. } if f.key == field => Some(default),
            _ => None,
        });
        let Some(record) = list
            .iter_mut()
            .find(|r| r.get("id").and_then(|v| v.as_str()) == Some(id))
        else {
            return;
        };
        let on = record
            .get(field)
            .and_then(serde_json::Value::as_bool)
            .or(default)
            .unwrap_or(false);
        record.insert(field.to_owned(), serde_json::Value::Bool(!on));
        let text = serde_json::to_string(&list).unwrap_or_default();
        let stored = self.app.settings.get::<toml::Value>(key);
        match spec.parse_over(&text, stored.as_ref()) {
            Ok(_) => self.change(key, text, cx),
            Err(error) => self
                .app
                .notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error)),
        }
    }

    /// Keep what the form of record `id` of `key` holds: its secrets to the
    /// keyring first, when it has new ones, then the list; refused as a
    /// whole, the form is asked again saying why.
    fn record_answered(
        &mut self,
        key: &str,
        id: String,
        new: bool,
        form: skwir_core::form::Form,
        values: &skwir_core::form::Values,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.row(key) else {
            self.drafts.remove(key);
            return;
        };
        let (spec, list) = (row.spec.clone(), records_of(&row.spec, &row.value));
        let old = list
            .iter()
            .find(|r| r.get("id").and_then(|v| v.as_str()) == Some(id.as_str()))
            .cloned()
            .unwrap_or_default();
        let mut record = Record::new();
        record.insert("id".into(), id.clone().into());
        // (field, new secret) for the keyring; a stored one forgotten.
        let mut secrets: Vec<(String, String)> = Vec::new();
        let mut forgotten: Vec<String> = Vec::new();
        for field in &spec.constraints.fields {
            let typed = values.get(&field.key);
            let value = match &field.kind {
                // The row's tick is the row's: the form leaves it as it is.
                FieldKind::Toggle {
                    ticks_row: true,
                    default,
                } => old
                    .get(&field.key)
                    .cloned()
                    .unwrap_or(serde_json::Value::Bool(*default)),
                FieldKind::Toggle { .. } => serde_json::Value::Bool(values.on(&field.key)),
                FieldKind::Pairs => serde_json::from_str(typed)
                    .unwrap_or_else(|_| serde_json::Value::Array(Vec::new())),
                FieldKind::Secret => {
                    if typed == skwir_core::form::SECRET_FORGOTTEN {
                        forgotten.push(field.key.clone());
                        serde_json::Value::String(String::new())
                    } else if !typed.is_empty() {
                        secrets.push((field.key.clone(), typed.to_owned()));
                        SECRET_STORED.into()
                    } else if text_of(&old, &field.key) == SECRET_STORED {
                        SECRET_STORED.into()
                    } else {
                        serde_json::Value::String(String::new())
                    }
                }
                // A submenu's name typed, not chosen from the menu's: kept so
                // that no name of the user's reads as one of the menu's.
                FieldKind::Text { .. } if field.submenus => {
                    let typed = typed.trim();
                    let offered = form
                        .fields
                        .iter()
                        .find(|f| f.key == field.key)
                        .is_some_and(|f| f.choices().iter().any(|c| c.value == typed));
                    serde_json::Value::String(if offered || typed.is_empty() {
                        typed.to_owned()
                    } else {
                        skwir_core::settings::submenu_typed(typed)
                    })
                }
                FieldKind::Text { .. }
                | FieldKind::Integer { .. }
                | FieldKind::Choice { .. }
                | FieldKind::Icon => serde_json::Value::String(typed.trim().to_owned()),
            };
            record.insert(field.key.clone(), value);
        }
        let name = spec
            .constraints
            .fields
            .iter()
            .find(|f| matches!(f.kind, FieldKind::Text { .. }))
            .map(|f| text_of(&record, &f.key))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| id.clone());
        // Refused as a whole before anything reaches the keyring.
        let text = match self.placed(key, &record, new) {
            Ok(Some(text)) => text,
            // Gone from the list meanwhile (the file read again).
            Ok(None) => {
                self.drafts.remove(key);
                return;
            }
            Err(error) => {
                self.drafts.remove(key);
                self.ask_record_form(key, id, new, form.again(values, error));
                return;
            }
        };
        // A record just added is shown where it went, at the end of a list
        // it may have made long enough to fold.
        if new {
            self.records_unfolded.insert(key.to_owned());
        }
        if secrets.is_empty() && forgotten.is_empty() {
            self.drafts.remove(key);
            self.change(key, text, cx);
            return;
        }
        // What the form is asked again with, should the keyring refuse: no
        // secret typed, a Forget pressed kept.
        let mut kept_values = values.clone();
        for (field, _) in &secrets {
            kept_values.set(field.clone(), String::new());
        }
        let (back, weak, owner) = (self.keyring.back(), self.app.weak(), key.to_owned());
        // What the keyring's own window shows the user: said as Skwir's.
        let label = words!(
            records_keyring_label = "skwir: { $record } ({ $setting })",
            record = name.clone(),
            setting = spec.title.clone(),
            note = "What the desktop's keyring calls a secret skwir keeps there: record is the record's name or id, as the user wrote it; setting is the setting it belongs to (Tile servers)."
        )
        .say();
        // After what was asked of the record's secrets before (a give-back
        // of the Save the list refused): this one stands.
        let at = id.clone();
        keyring_job(
            &self.app.scheduler,
            skwir_core::scheduler::Priority::Visible,
            self.app.lifetime().child(),
            key,
            &at,
            Box::new(move || {
                let mut held = Held::new();
                let changed = change_secrets(
                    &Desktop, &owner, &id, new, &label, &secrets, &forgotten, &mut held,
                );
                // Refused halfway, what it changed is given back: the
                // keyring changes with the record, all or nothing.
                let result = match changed {
                    Ok(()) => Ok(held),
                    Err(error) => {
                        if let Err(kept) = give_back(&Desktop, &owner, &id, &label, held)
                            && let Some(app) = weak.upgrade()
                        {
                            app.notify(skwir_core::app::NotifyLevel::Error, not_given_back(kept));
                        }
                        Err(error)
                    }
                };
                // To the dialog, or kept here once it is closed.
                if let Some(app) = weak.upgrade() {
                    back.send(
                        &app,
                        KeyringDone {
                            key: owner,
                            id,
                            new,
                            record,
                            form,
                            values: kept_values,
                            label,
                            name,
                            result,
                        },
                    );
                }
            }),
        );
        cx.notify();
    }

    /// Remove record `id` of `key`, and its secrets from the keyring.
    pub(crate) fn remove_record(&mut self, key: &str, id: &str, cx: &mut Context<Self>) {
        let Some(row) = self.row(key) else {
            return;
        };
        let mut list = records_of(&row.spec, &row.value);
        let secret_fields: Vec<String> = row
            .spec
            .constraints
            .fields
            .iter()
            .filter(|f| f.kind == FieldKind::Secret)
            .map(|f| f.key.clone())
            .collect();
        let had_secret = list
            .iter()
            .filter(|r| r.get("id").and_then(|v| v.as_str()) == Some(id))
            .any(|r| secret_fields.iter().any(|f| text_of(r, f) == SECRET_STORED));
        list.retain(|r| r.get("id").and_then(|v| v.as_str()) != Some(id));
        self.change(key, serde_json::to_string(&list).unwrap_or_default(), cx);
        // Not changed (refused, said under the list): the record stays, and
        // so do its form and its secrets.
        if self.holds(key, id) {
            return;
        }
        // Its form, open, is taken back: it answers nothing.
        if let Some(draft) = self.drafts.get(key).filter(|d| d.id == id) {
            self.app.withdraw_form(draft.form);
            self.drafts.remove(key);
        }
        if had_secret {
            forget_secrets_of(&self.app, key, id);
        }
    }

    /// The list of `key` as it stands now with `record` in it, in its place
    /// (by its id), or at the end when `new`, checked as a whole: `None`
    /// where an edited record is in the list no more (its file read again
    /// without it).
    fn placed(&self, key: &str, record: &Record, new: bool) -> Result<Option<String>, Words> {
        let Some(row) = self.row(key) else {
            return Ok(None);
        };
        let stored = self.app.settings.get::<toml::Value>(key);
        placed_in(&row.spec, &row.value, stored.as_ref(), record, new)
    }

    /// Whether the list of `key` holds record `id`.
    fn holds(&self, key: &str, id: &str) -> bool {
        self.row(key)
            .is_some_and(|row| lists(&row.spec, &row.value, id))
    }

    /// Move record `from` of `key` into the gap before record `gap`.
    pub(crate) fn move_record(
        &mut self,
        key: &str,
        from: usize,
        gap: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.row(key) else {
            return;
        };
        // What its owner keeps elsewhere keeps the owner's order.
        if row.spec.constraints.record_source.is_some() {
            return;
        }
        if let Some(list) = moved(&records_of(&row.spec, &row.value), from, gap) {
            self.change(key, serde_json::to_string(&list).unwrap_or_default(), cx);
        }
    }

    /// `paths` as records at the end of the list `key`, each its path in
    /// `field`, those it has already left out. One the settings cannot keep
    /// as text is said, and none is added.
    pub(crate) fn append_files(
        &mut self,
        key: &str,
        field: &str,
        paths: &[std::path::PathBuf],
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.row(key) else {
            return;
        };
        let list = records_of(&row.spec, &row.value);
        match with_files(list, field, paths) {
            Ok(Some(list)) => {
                self.change(key, serde_json::to_string(&list).unwrap_or_default(), cx);
            }
            Ok(None) => {}
            Err(why) => {
                self.errors.insert(key.to_owned(), why);
                cx.notify();
            }
        }
    }

    /// `ui.settings_move { delta }`: the record whose button has the
    /// keyboard, one place up (-1) or down (1).
    pub(crate) fn move_focused_record(
        &mut self,
        delta: i64,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some((key, id)) = self
            .record_stops
            .iter()
            .find(|(focus, _, _)| focus.contains_focused(window, cx))
            .map(|(_, key, id)| (key.clone(), id.clone()))
        else {
            return;
        };
        let Some(index) = self.row(&key).and_then(|row| {
            records_of(&row.spec, &row.value)
                .iter()
                .position(|r| r.get("id").and_then(|v| v.as_str()) == Some(id.as_str()))
        }) else {
            return;
        };
        let gap = if delta < 0 {
            index.checked_sub(1)
        } else {
            Some(index + 2)
        };
        if let Some(gap) = gap {
            self.move_record(&key, index, gap, cx);
        }
    }

    /// Take what keyring jobs came back with: save the list, or say why not.
    pub(crate) fn drain_keyring(&mut self, cx: &mut Context<Self>) -> bool {
        let done = self.keyring.take();
        let any = !done.is_empty();
        for KeyringDone {
            key,
            id,
            new,
            record,
            form,
            values,
            label,
            result,
            ..
        } in done
        {
            // Taken back meanwhile (its record removed): what the keyring
            // was just given for it is let go of, as a removal does, also
            // where the job gave back what it took after the removal's
            // Forget ran. Still listed, its file read again with it since,
            // the record is as it was: what the job took is given back.
            if self.drafts.get(&key).is_none_or(|draft| draft.id != id) {
                let undo = not_kept(result, self.holds(&key, &id));
                undo_secrets(&self.app, &key, &id, label, undo);
                continue;
            }
            self.drafts.remove(&key);
            let held = match result {
                Ok(held) => held,
                // Asked again saying why, nothing typed lost but its
                // secret; what the keyring was given, given back already.
                Err(error) => {
                    self.ask_record_form(&key, id, new, form.again(&values, error));
                    continue;
                }
            };
            // Put in the list as it stands now: what was removed, moved or
            // ticked while the keyring answered stays so.
            match self.placed(&key, &record, new) {
                Ok(Some(text)) => self.change(&key, text, cx),
                // Gone from the list meanwhile: its secrets go with it.
                Ok(None) => forget_secrets_of(&self.app, &key, &id),
                // Not kept: the keyring is left as the list says (a new
                // record's secrets forgotten, an edited one's given back),
                // and the form asked again saying why: saved again, its
                // secrets wait for that (`keyring_job`).
                Err(error) => {
                    let undo = not_kept(Ok(held), self.holds(&key, &id));
                    undo_secrets(&self.app, &key, &id, label, undo);
                    self.ask_record_form(&key, id, new, form.again(&values, error));
                }
            }
        }
        any
    }

    /// The list under a records setting's own row, inset in its card:
    /// each record, or the form of the one edited; what an empty list or
    /// a filter finds nothing says; a long one's filter and fold. `last`
    /// rounds the card's bottom.
    pub(crate) fn record_rows(
        &mut self,
        key: &str,
        value: &str,
        last: bool,
        item: usize,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(spec) = self.row(key).map(|row| row.spec.clone()) else {
            return;
        };
        debug_assert_eq!(spec.kind, SettingKind::Records);
        // The languages shown: their combined grammars are checked.
        if key == crate::settings::LANGUAGES_KEY {
            crate::settings::check_grammars(&self.app);
        }
        let all = self.parsed_records(key, value);
        // A long list: its filter, and its first rows until unfolded.
        let long = all.len() > FOLD;
        let filter = long.then(|| self.record_filter(key, cx));
        let query = filter
            .as_ref()
            .map(|input| input.read(cx).text().trim().to_owned())
            .unwrap_or_default();
        // Found as the dialog finds everything (`collate::Words`).
        let words = skwir_core::collate::Words::new(&query);
        let text_fields: Vec<String> = spec
            .constraints
            .fields
            .iter()
            .filter(|f| matches!(f.kind, FieldKind::Text { .. }))
            .map(|f| f.key.clone())
            .collect();
        let matches = |record: &Record| {
            words.is_empty() || {
                let texts: Vec<String> = text_fields
                    .iter()
                    .map(|field| text_of(record, field))
                    .collect();
                words.found_in(&texts.iter().map(String::as_str).collect::<Vec<_>>())
            }
        };
        let mut shown: Vec<(usize, Option<&Record>)> = all
            .iter()
            .enumerate()
            .filter(|(_, record)| matches(record))
            .map(|(index, record)| (index, Some(record)))
            .collect();
        let found = shown.len();
        let unfolded = self.records_unfolded.contains(key);
        let folded = long && query.is_empty() && !unfolded;
        if folded {
            shown.truncate(FOLD);
        }
        let mut rows = div()
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg);
        // Under their owner's groups, where it says some.
        let shape = self.sourced_shapes.get(key).cloned().unwrap_or_default();
        let lines = lines(&shape, &shown);
        for (n, line) in lines.iter().enumerate() {
            let edge = crate::settings_view::Edge {
                first: n == 0,
                last: n + 1 == lines.len(),
            };
            let (index, record, dimmed) = match line {
                Line::Heading(group, count) => {
                    rows =
                        rows.child(self.group_heading(key, group, *count, edge, item, theme, cx));
                    continue;
                }
                Line::Record(index, record, dimmed) => (index, record, *dimmed),
            };
            let id = record
                .as_ref()
                .and_then(|r| r.get("id").and_then(|v| v.as_str()).map(str::to_owned));
            let element = if let (Some(record), Some(id)) = (record, id) {
                let place = (&id[..], *index, all.len());
                self.record_row(key, &spec, record, place, edge, item, theme, cx)
            } else {
                continue;
            };
            // A group switched off, or a list its owner dims: its records
            // said, dimmed.
            rows = rows.child(if dimmed {
                div().opacity(0.5).child(element).into_any_element()
            } else {
                element
            });
        }
        if shown.is_empty() {
            let said = if !query.is_empty() {
                words!(
                    records_none_match = "Nothing matches { $filter }",
                    filter = skwir_core::words::Name(query.clone()),
                    note = "A list of records in the settings, filtered: filter is what the user typed."
                )
            } else if spec
                .constraints
                .record_source
                .as_ref()
                .is_some_and(|source| source.add.is_empty())
            {
                words!(
                    records_none_found = "None found",
                    note = "A list of records in the settings that skwir fills (the languages found) is empty."
                )
            } else {
                words!(
                    records_none_yet = "None yet",
                    note = "A list of records in the settings that the user fills (tile servers) is empty."
                )
            }
            .say();
            rows = rows.child(
                inset_row(theme, true)
                    .text_body()
                    .text_color(theme.text_muted)
                    .child(said),
            );
        }
        let mut block = crate::settings_view::card_row(
            theme,
            crate::settings_view::Edge { first: false, last },
        )
        .flex_col()
        .items_start()
        .gap_2()
        .pt_2();
        if let Some(input) = &filter {
            let focused = input.read(cx).is_focused(window);
            self.stop(&input.focus_handle(cx), Some(item), None);
            block = block.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().child(controls::field(
                        input,
                        None,
                        focused,
                        false,
                        Some("search"),
                        theme,
                    )))
                    .child(
                        div()
                            .flex_none()
                            .text_small()
                            .text_color(theme.text_muted)
                            .child(
                                if query.is_empty() {
                                    words!(
                                        records_count = "{ $count }",
                                        count = found,
                                        note = "How many records a long list in the settings holds, beside its filter."
                                    )
                                } else {
                                    words!(
                                        records_found_of = "{ $found } of { $count }",
                                        found = found,
                                        count = all.len(),
                                        note = "How many records a long list's filter in the settings kept (found), of all it holds (count)."
                                    )
                                }
                                .say(),
                            ),
                    ),
            );
        }
        block = block.child(div().w_full().child(rows));
        // What the owner says under its list (what it costs).
        if let Some(note) = shape.note {
            block = block.child(
                div()
                    .id(gpui::SharedString::from(format!("records-note-{key}")))
                    // A label a reader reaches, as it reads the screen.
                    .role(gpui::Role::Label)
                    .aria_label(note.clone())
                    .w_full()
                    .text_small()
                    .text_color(theme.text_muted)
                    .child(note),
            );
        }
        if long && query.is_empty() {
            let focus = self.handle(&format!("fold:{key}"), cx);
            self.stop(&focus, Some(item), None);
            let toggled = key.to_owned();
            let label = if unfolded {
                words!(
                    records_show_fewer = "Show fewer",
                    note = "Folds a long list of records in the settings to its first rows."
                )
            } else {
                words!(
                    records_show_all = "Show all { $count }",
                    count = found,
                    note = "Unfolds a long list of records in the settings: count is how many it holds."
                )
            }
            .say();
            block = block.child(
                controls::button(
                    format!("records-fold-{key}"),
                    label,
                    Some(if unfolded { "fold" } else { "unfold" }),
                    ButtonStyle::Plain,
                    &focus,
                    theme,
                )
                .aria_expanded(unfolded)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.records_unfolded.remove(&toggled) {
                        this.records_unfolded.insert(toggled.clone());
                    }
                    cx.notify();
                })),
            );
        }
        items.push(block.into_any_element());
    }

    /// The filter of the list `key`, made the first time it is long.
    fn record_filter(&mut self, key: &str, cx: &mut Context<Self>) -> Entity<TextInput> {
        if let Some(input) = self.record_filters.get(key) {
            return input.clone();
        }
        let input = cx.new(|cx| {
            let mut input = TextInput::new(
                words!(
                    records_filter = "Filter",
                    note = "The placeholder of a long list's filter in the settings."
                ),
                cx,
            );
            input.set_label(words!(
                records_filter_label = "Filter the list",
                note = "What a screen reader calls a long list's filter in the settings."
            ));
            input
        });
        let sub = cx.subscribe(&input, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Changed) {
                cx.notify();
            }
        });
        self.keep_subscription(sub);
        self.record_filters.insert(key.to_owned(), input.clone());
        input
    }

    /// The submenu `record` stands in, as its list's row says it before
    /// its name: one of the user's as written, one the context menu has by
    /// the menu's words (`@open_with`, Open With). None where it names
    /// none, or one no item of the menu names any more (its owner turned
    /// off): it then stands in the menu itself (`menu::merge`).
    fn submenu_said(
        &mut self,
        spec: &skwir_core::settings::SettingSpec,
        record: &Record,
    ) -> Option<String> {
        let field = spec.constraints.fields.iter().find(|f| f.submenus)?;
        let value = text_of(record, &field.key);
        let value = value.trim();
        if value.is_empty() {
            return None;
        }
        match skwir_core::settings::submenu_of(value) {
            Some(id) => self.submenu_title(&spec.key, id),
            None => skwir_core::settings::submenu_named(value).map(str::to_owned),
        }
    }

    /// What the context menu's submenu `id` is called, as the list `key`
    /// is offered it (`menu::submenus`, its owner's own left out): the
    /// menus read once for each of their revisions, never for each row
    /// drawn.
    fn submenu_title(&mut self, key: &str, id: &str) -> Option<String> {
        let menus = &self.app.registry.menus;
        // Read before the items: a change between is read at the next.
        let revision = menus.revision();
        let owner = skwir_core::settings::owner_of(key);
        let current = self
            .submenus_named
            .as_ref()
            .is_some_and(|named| named.revision == revision && named.owner == owner);
        if !current {
            self.submenus_named = Some(SubmenusNamed {
                revision,
                owner: owner.to_owned(),
                titles: crate::menu::submenus(&menus.all(), owner)
                    .into_iter()
                    .collect(),
            });
        }
        self.submenus_named.as_ref()?.titles.get(id).map(Words::say)
    }

    #[allow(clippy::too_many_arguments)] // a row of the list and its place in it
    fn record_row(
        &mut self,
        key: &str,
        spec: &skwir_core::settings::SettingSpec,
        record: &Record,
        (id, index, count): (&str, usize, usize),
        edge: crate::settings_view::Edge,
        item: usize,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text_fields: Vec<&RecordField> = spec
            .constraints
            .fields
            .iter()
            .filter(|f| matches!(f.kind, FieldKind::Text { .. }))
            .collect();
        let title = text_fields
            .first()
            .map(|f| text_of(record, &f.key))
            .unwrap_or_default();
        let detail = text_fields
            .get(1)
            .map(|f| text_of(record, &f.key))
            .unwrap_or_default();
        // A file of a list of files: its name, then its folder, as a row too
        // narrow for its path would cut its name.
        let (title, detail) = if spec.constraints.record_adds_files.is_some() {
            file_said(std::path::Path::new(&title)).unwrap_or((title, detail))
        } else {
            (title, detail)
        };
        // The submenu it stands in, before its name: where it lands.
        let trail = self.submenu_said(spec, record);
        let mut actions = div().flex().flex_none().items_center().gap(sized(6.));
        if let Some(action) = spec.constraints.record_action.clone() {
            let focus = self.handle(&format!("action:{key}:{id}"), cx);
            self.stop(&focus, Some(item), None);
            self.record_stops
                .push((focus.clone(), key.to_owned(), id.to_owned()));
            let args = serde_json::json!({ "id": id });
            actions = actions.child(
                controls::button(
                    format!("action-{key}-{id}"),
                    action.label.say(),
                    None,
                    ButtonStyle::Plain,
                    &focus,
                    theme,
                )
                .on_click(cx.listener(move |this, _, _, _| {
                    let invocation =
                        skwir_core::command::Invocation::with_args(action.command.as_str(), &args);
                    if let Err(error) = this.app.dispatch(&invocation) {
                        this.app
                            .notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error));
                    }
                })),
            );
        }
        // Kept by their owner elsewhere: its commands change them.
        if let Some(source) = spec.constraints.record_source.clone() {
            return self.sourced_row(
                key,
                &source,
                record,
                (title, detail),
                (id, edge, item),
                actions,
                theme,
                cx,
            );
        }
        let busy = self.drafts.contains_key(key);
        let (edit_focus, remove_focus) = (
            self.handle(&format!("edit:{key}:{id}"), cx),
            self.handle(&format!("remove:{key}:{id}"), cx),
        );
        self.stop(&edit_focus, Some(item), None);
        self.stop(&remove_focus, Some(item), None);
        for focus in [&edit_focus, &remove_focus] {
            self.record_stops
                .push((focus.clone(), key.to_owned(), id.to_owned()));
        }
        let (edit_key, edit_id, remove_key, remove_id) =
            (key.to_owned(), id.to_owned(), key.to_owned(), id.to_owned());
        actions = actions
            .child(
                controls::button(
                    format!("edit-{key}-{id}"),
                    edit_words().say(),
                    None,
                    ButtonStyle::Plain,
                    &edit_focus,
                    theme,
                )
                .when(busy, |b| b.opacity(0.5))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if !this.drafts.contains_key(&edit_key) {
                        this.edit_record(&edit_key, Some(&edit_id), window, cx);
                    }
                })),
            )
            .child(
                controls::button(
                    format!("remove-{key}-{id}"),
                    remove_words().say(),
                    None,
                    ButtonStyle::Danger,
                    &remove_focus,
                    theme,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.remove_record(&remove_key, &remove_id, cx);
                })),
            );
        let drag = RecordDrag {
            key: key.to_owned(),
            index,
        };
        // The record's tick, where a toggle of its fields is one: turned
        // on its row, the list kept at once.
        let tick = spec
            .constraints
            .fields
            .iter()
            .find_map(|field| match field.kind {
                FieldKind::Toggle {
                    default,
                    ticks_row: true,
                } => Some((
                    field.key.clone(),
                    record
                        .get(&field.key)
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(default),
                )),
                _ => None,
            });
        let tick = tick.map(|(field, on)| {
            let focus = self.handle(&format!("tick:{key}:{id}"), cx);
            self.stop(&focus, Some(item), None);
            self.record_stops
                .push((focus.clone(), key.to_owned(), id.to_owned()));
            let (tick_key, tick_id) = (key.to_owned(), id.to_owned());
            let accent = theme.accent;
            div()
                .id(gpui::SharedString::from(format!("record-tick-{key}-{id}")))
                .role(gpui::Role::CheckBox)
                .aria_label(title.clone())
                .when(!detail.is_empty(), |d| d.aria_description(detail.clone()))
                .aria_toggled(if on {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .track_focus(&focus)
                .flex_none()
                .p(px(2.))
                .rounded_sm()
                .border_1()
                .border_color(gpui::transparent_black())
                .focus(move |s| s.border_color(accent))
                .cursor_pointer()
                .child(controls::check_box(on, theme))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.flip_tick(&tick_key, &tick_id, &field, cx);
                }))
        });
        let label = title.clone();
        let handle = div()
            .id(gpui::SharedString::from(format!("record-grip-{key}-{id}")))
            .flex_none()
            .cursor_grab()
            .child(controls::glyph("grip", theme.text_muted, 16.))
            .on_drag(drag, move |_, position, _, cx| {
                cx.new(|_| crate::dnd::DragPreview::named(label.clone(), position))
            });
        inset_row(theme, edge.first)
            .relative()
            .key_context("SettingRecord")
            .child(handle)
            .children(tick)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(sized(2.))
                    .child(
                        div()
                            .flex()
                            .min_w_0()
                            .gap_1()
                            .text_body()
                            .whitespace_nowrap()
                            // Its submenu, muted, then the sign between two
                            // steps of a path: "Recorders › Record images".
                            .when_some(trail, |d, trail| {
                                d.child(crate::elements::clip::clipped(
                                    div()
                                        .id(gpui::SharedString::from(format!(
                                            "record-trail-{key}-{id}"
                                        )))
                                        .min_w_0()
                                        .max_w(gpui::relative(0.5))
                                        .text_color(theme.text_muted)
                                        .truncate(),
                                    trail,
                                ))
                                .child(
                                    div()
                                        .flex_none()
                                        .text_color(theme.text_muted)
                                        .child(crate::sides::onward()),
                                )
                            })
                            .child(crate::elements::clip::clipped(
                                div()
                                    .id(gpui::SharedString::from(format!(
                                        "record-title-{key}-{id}"
                                    )))
                                    .min_w_0()
                                    .truncate(),
                                title,
                            )),
                    )
                    // A line of its own only when it says something.
                    .when(!detail.is_empty(), |d| {
                        d.child(crate::elements::clip::clipped(
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "record-detail-{key}-{id}"
                                )))
                                .text_small()
                                .text_color(theme.text_muted)
                                .truncate(),
                            detail,
                        ))
                    }),
            )
            .child(actions)
            // The gaps above and below, where a dragged record lands.
            .child(self.record_gap(key, index, count, true, theme, cx))
            .child(self.record_gap(key, index + 1, count, false, theme, cx))
            .into_any_element()
    }

    /// A group's heading in a list its owner keeps elsewhere (ADR-150, 6),
    /// as the Exclusions page heads its categories: its title, how many it
    /// holds, and its switch, which runs the owner's command.
    #[allow(clippy::too_many_arguments)] // a heading of the list and its place in it
    fn group_heading(
        &mut self,
        key: &str,
        group: &Group,
        count: usize,
        edge: crate::settings_view::Edge,
        item: usize,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut heading = inset_row(theme, edge.first)
            .id(gpui::SharedString::from(format!("records-group-heading-{key}-{}", group.id)))
            .role(gpui::Role::Heading)
            // Named by its title, as a reader moves from heading to heading.
            .aria_label(group.title.clone())
            .child(
                div()
                    .flex_none()
                    .max_w(gpui::relative(0.6))
                    .truncate()
                    .text_body()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(group.title.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_small()
                    .text_color(theme.text_muted)
                    .child(
                        words!(
                            records_group_count = "{ $count }",
                            count = count,
                            note = "How many records a group of a list in the settings holds, beside its title."
                        )
                        .say(),
                    ),
            );
        if let Some(switch) = &group.switch {
            let focus = self.handle(&format!("group:{key}:{}", group.id), cx);
            self.stop(&focus, Some(item), None);
            let turned = switch.turned();
            heading = heading.child(
                controls::switch(
                    format!("records-group-{key}-{}", group.id),
                    switch.on,
                    &focus,
                    theme,
                )
                .aria_label(group.title.clone())
                .on_click(cx.listener(move |this, _, _, _| {
                    if let Err(error) = this.app.dispatch(&turned) {
                        this.app
                            .notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error));
                    }
                })),
            );
        }
        heading.into_any_element()
    }

    /// A row of records their owner keeps elsewhere (`RecordSource`): its
    /// Edit and Remove run the owner's commands, which ask what they need
    /// themselves; it is not moved. The record may say what else its line
    /// does (`actions`: each a `label`, a `command` and its `args`), drawn
    /// under its words, that another program changes it (`fixed`: no
    /// Edit, no Remove), and what removing it does where Remove asks first
    /// (`asks`: a model that must be fetched again). Such a Remove asks as
    /// Restore all does: a first click turns it into Click again to remove
    /// and says that under the line; a second removes it; another page
    /// reached, or another Remove clicked, lets it go.
    #[allow(clippy::too_many_arguments)] // a row of the list and its place in it
    fn sourced_row(
        &mut self,
        key: &str,
        source: &skwir_core::settings::RecordSource,
        record: &Record,
        (title, detail): (String, String),
        (id, edge, item): (&str, crate::settings_view::Edge, usize),
        mut actions: gpui::Div,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fixed = record.get("fixed").and_then(serde_json::Value::as_bool) == Some(true);
        let wraps = record.get("wraps").and_then(serde_json::Value::as_bool) == Some(true);
        // What removing it does, said before it is done.
        let asks: Option<String> = record
            .get("asks")
            .and_then(serde_json::Value::as_str)
            .filter(|asks| !asks.is_empty())
            .map(str::to_owned);
        let armed = asks.is_some()
            && self
                .remove_armed
                .as_ref()
                .is_some_and(|(at, which)| at == key && which == id);
        // Each by a name of its own, for its focus and its element, and its
        // words.
        let verbs = [
            (
                "Edit",
                edit_words(),
                source.edit.clone(),
                ButtonStyle::Plain,
            ),
            (
                "Remove",
                if source.forgets {
                    words!(
                        records_forget = "Forget",
                        note = "A button of a record in a list of the settings where removing it forgets it (a password Skwir keeps in the keyring)."
                    )
                } else {
                    remove_words()
                },
                source.remove.clone(),
                ButtonStyle::Danger,
            ),
        ];
        // A command left empty is no button (Kept live's own folders
        // are removed, never edited).
        for (verb, label, command, style) in verbs
            .into_iter()
            .filter(|(_, _, command, _)| !fixed && !command.is_empty())
        {
            let focus = self.handle(&format!("{verb}:{key}:{id}"), cx);
            self.stop(&focus, Some(item), None);
            self.record_stops
                .push((focus.clone(), key.to_owned(), id.to_owned()));
            let args = serde_json::json!({ "id": id });
            // A Remove that asks first: armed by a first click.
            let asks_first = verb == "Remove" && asks.is_some();
            let label = if asks_first && armed && source.forgets {
                words!(
                    records_forget_confirm = "Click again to forget",
                    note = "A record's Forget, once clicked (a password Skwir keeps in the keyring): click it again to forget it. What forgetting does is said under the record meanwhile."
                )
            } else if asks_first && armed {
                remove_again_words()
            } else {
                label
            };
            let armed_as = (key.to_owned(), id.to_owned());
            // What removing it does, heard with the button: a screen reader
            // hears its label alone, not the words under the line.
            let heard = asks
                .clone()
                .filter(|_| asks_first && self.a11y)
                .map(gpui::SharedString::from);
            actions = actions.child(
                controls::button(
                    format!("{verb}-{key}-{id}"),
                    label.say(),
                    None,
                    style,
                    &focus,
                    theme,
                )
                .when_some(heard, StatefulInteractiveElement::aria_description)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !remove_goes(&mut this.remove_armed, asks_first, &armed_as) {
                        cx.notify();
                        return;
                    }
                    let invocation =
                        skwir_core::command::Invocation::with_args(command.as_str(), &args);
                    if let Err(error) = this.app.dispatch(&invocation) {
                        this.app
                            .notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error));
                    }
                })),
            );
        }
        // A choice of its own (a language's grammar), last of its actions.
        if let Some(choice) = record.get("choice").and_then(serde_json::Value::as_object) {
            actions = actions.child(self.record_choice(key, id, choice, item, None, theme, cx));
        }
        // What else the line does, as the owner says, after Edit and
        // Remove for the keys: they stand above.
        let mut own = div().flex().flex_wrap().gap(sized(6.)).pt(sized(4.));
        let listed = record
            .get("actions")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten();
        let mut owns = false;
        for (n, action) in listed.enumerate() {
            let text = |field: &str| action.get(field).and_then(serde_json::Value::as_str);
            let (Some(label), Some(command)) = (text("label"), text("command")) else {
                continue;
            };
            let invocation = skwir_core::command::Invocation::with_args(
                command,
                &action
                    .get("args")
                    .cloned()
                    .unwrap_or_else(|| serde_json::json!({})),
            );
            let focus = self.handle(&format!("own:{n}:{key}:{id}"), cx);
            self.stop(&focus, Some(item), None);
            self.record_stops
                .push((focus.clone(), key.to_owned(), id.to_owned()));
            own = own.child(
                controls::button(
                    format!("own-{n}-{key}-{id}"),
                    label.to_owned(),
                    None,
                    ButtonStyle::Plain,
                    &focus,
                    theme,
                )
                .on_click(cx.listener(move |this, _, _, _| {
                    if let Err(error) = this.app.dispatch(&invocation) {
                        this.app
                            .notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error));
                    }
                })),
            );
            owns = true;
        }
        // A box before its words, as the owner says it (Kept live's
        // folders): pressing it runs the owner's command.
        let tick = Toggle::of(record.get("tick")).map(|tick| {
            let focus = self.handle(&format!("tick:{key}:{id}"), cx);
            self.stop(&focus, Some(item), None);
            self.record_stops
                .push((focus.clone(), key.to_owned(), id.to_owned()));
            let turned = tick.turned();
            let accent = theme.accent;
            div()
                .id(gpui::SharedString::from(format!("record-tick-{key}-{id}")))
                .role(gpui::Role::CheckBox)
                .aria_label(title.clone())
                // What its line says under its name, heard with it.
                .when(!detail.is_empty(), |d| d.aria_description(detail.clone()))
                .aria_toggled(if tick.on {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .track_focus(&focus)
                .flex_none()
                .p(px(2.))
                .rounded_sm()
                .border_1()
                .border_color(gpui::transparent_black())
                .focus(move |s| s.border_color(accent))
                .cursor_pointer()
                .child(controls::check_box(tick.on, theme))
                .on_click(cx.listener(move |this, _, _, _| {
                    if let Err(error) = this.app.dispatch(&turned) {
                        this.app
                            .notify(skwir_core::app::NotifyLevel::Error, Words::of_error(error));
                    }
                }))
        });
        inset_row(theme, edge.first)
            .key_context("SettingRecord")
            .children(tick)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(sized(2.))
                    .child(crate::elements::clip::clipped(
                        div()
                            .id(gpui::SharedString::from(format!("record-title-{key}-{id}")))
                            .text_body()
                            .truncate(),
                        title,
                    ))
                    .when(!detail.is_empty() && !wraps, |d| {
                        d.child(crate::elements::clip::clipped(
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "record-detail-{key}-{id}"
                                )))
                                .text_small()
                                .text_color(theme.text_muted)
                                .truncate(),
                            detail.clone(),
                        ))
                    })
                    // What to do (a folder too deep, a library with
                    // nothing to color with) is read whole.
                    .when(!detail.is_empty() && wraps, |d| {
                        d.child(
                            div()
                                .text_body()
                                .text_color(theme.text_muted)
                                .child(detail.clone()),
                        )
                    })
                    // Remove clicked once: what a second click does.
                    .when_some(asks.filter(|_| armed), |d, asks| {
                        d.child(
                            controls::noted("warning", theme.warning, 13., asks)
                                .text_body()
                                .text_color(theme.text_muted),
                        )
                    })
                    .when(owns, |d| d.child(own)),
            )
            .child(actions)
            .into_any_element()
    }

    /// A record's own choice: a dropdown saying the value held, its
    /// choices in a popup under it, one that cannot be chosen greyed with
    /// why; choosing runs the owner's command. Left and Right step through
    /// them while it has the keyboard (`Pick`).
    /// `named`: what a screen reader hears it called and described as,
    /// for a choice that is a setting's own (`SettingKind::KeptChoice`);
    /// a record's is the record line's.
    #[allow(clippy::too_many_arguments)] // a choice, its place and its name
    pub(crate) fn record_choice(
        &mut self,
        key: &str,
        id: &str,
        choice: &serde_json::Map<String, serde_json::Value>,
        item: usize,
        named: Option<(gpui::SharedString, String)>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(run) = Run::of(choice) else {
            return div().into_any_element();
        };
        let text = |value: &serde_json::Value, field: &str| {
            value
                .get(field)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let held = choice
            .get("value")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let offered: Vec<(String, String, String, bool)> = choice
            .get("choices")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .map(|one| {
                (
                    text(one, "value"),
                    text(one, "label"),
                    text(one, "detail"),
                    one.get("disabled").and_then(serde_json::Value::as_bool) == Some(true),
                )
            })
            .collect();
        let focus = self.handle(&format!("pick:{key}:{id}"), cx);
        self.stop(&focus, Some(item), None);
        self.record_stops
            .push((focus.clone(), key.to_owned(), id.to_owned()));
        let values: Vec<String> = offered
            .iter()
            .filter(|(_, _, _, disabled)| !disabled)
            .map(|(value, ..)| value.clone())
            .collect();
        let pick = Pick {
            focus: focus.clone(),
            run,
            held: values.iter().position(|value| *value == held),
            values,
            asked_as: (key.to_owned(), id.to_owned()),
            listed: self.sourced.get(key).map_or(0, |((owner, _), _)| *owner),
        };
        self.record_picks.push(pick.clone());
        let open = self
            .record_open
            .as_ref()
            .is_some_and(|(k, i)| k == key && i == id);
        let label = choice
            .get("label")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let anchor = crate::elements::popover::PopoverAnchor::default();
        let (opened_key, opened_id, focused) = (key.to_owned(), id.to_owned(), focus.clone());
        let mut control = div().child(
            controls::dropdown(format!("pick-{key}-{id}"), label, &focus, theme)
                .min_w(sized(180.))
                .aria_expanded(open)
                .when_some(named, |d, (label, description)| {
                    d.aria_label(label).aria_description(description)
                })
                // Left and Right step through it, as through a choice's.
                .key_context("SettingControl")
                .child(anchor.marker())
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&focused, cx);
                    let this_one = Some((opened_key.clone(), opened_id.clone()));
                    this.record_open = if this.record_open == this_one {
                        None
                    } else {
                        this_one
                    };
                    cx.notify();
                })),
        );
        if open {
            let hover = theme.hover;
            let mut panel = div()
                .id(gpui::SharedString::from(format!("picks-{key}-{id}")))
                .min_w(sized(220.))
                // A choice's detail (why a grammar cannot be used, a path)
                // wraps rather than widening the popup past the dialog.
                .max_w(sized(440.))
                .max_h(sized(360.))
                .overflow_y_scroll()
                .p_1()
                .flex()
                .flex_col()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.bg)
                .text_color(theme.text)
                .text_body()
                .font_family(theme.font.clone())
                .shadow_lg()
                .occlude()
                .on_mouse_down_out(anchor.outside(cx.listener(|this, _, _, cx| {
                    this.record_open = None;
                    cx.notify();
                })));
            for (n, (value, label, detail, disabled)) in offered.into_iter().enumerate() {
                let selected = value == held;
                let pick = pick.clone();
                panel = panel.child(
                    div()
                        .id(crate::elements::known_by("pick-choice", (key, id, n)))
                        .px_2()
                        .py_1()
                        .flex()
                        .items_start()
                        .gap_2()
                        .rounded_sm()
                        .when(!disabled, |d| {
                            d.cursor_pointer().hover(move |s| s.bg(hover))
                        })
                        .when(disabled, |d| d.text_color(theme.text_muted))
                        .child(div().w(px(14.)).flex_none().when(selected, |d| {
                            d.child(controls::glyph("check", theme.accent, 14.))
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(label)
                                .when(!detail.is_empty(), |d| {
                                    d.child(div().text_color(theme.text_muted).child(detail))
                                }),
                        )
                        .when(!disabled, |d| {
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                this.record_open = None;
                                if !selected {
                                    pick.ask(&value, this);
                                }
                                cx.notify();
                            }))
                        }),
                );
            }
            // Under the dropdown's right edge, reaching left: inside the
            // dialog, as the dropdown stands at the row's right.
            control = control.child(anchor.popup_right(panel));
        }
        control.into_any_element()
    }

    /// Half of a record's row: the drop zone of the gap before record
    /// `gap`, drawn as a line on the row's top or bottom edge while a record
    /// of the same list would move there. It does not block the row's
    /// clicks.
    fn record_gap(
        &self,
        key: &str,
        gap: usize,
        count: usize,
        top: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let edge = theme.accent;
        let (shown, dropped) = (key.to_owned(), key.to_owned());
        let zone = div().absolute().left_0().right_0().h(gpui::relative(0.5));
        let zone = if top { zone.top_0() } else { zone.bottom_0() };
        zone.drag_over::<RecordDrag>(move |s, drag, _, _| {
            let moves = drag.key == shown && moved(&vec![(); count], drag.index, gap).is_some();
            match (moves, top) {
                (false, _) => s,
                (true, true) => s.border_t_2().border_color(edge),
                (true, false) => s.border_b_2().border_color(edge),
            }
        })
        .on_drop(cx.listener(move |this, drag: &RecordDrag, _, cx| {
            if drag.key == dropped {
                this.move_record(&dropped, drag.index, gap, cx);
            }
        }))
    }
}

/// The form record `record` of a list of `spec` is edited in, over the
/// dialog, as every list is (and as Network's servers are): each field the
/// control the dialog gives its kind of value, a few choices as buttons
/// (a dropdown where they do not fit) and more as a dropdown, on and off
/// as a switch, a text field its `?` (ADR-137) or the values the list's
/// other records hold; the row's tick is the row's, not the form's. `new`:
/// a record to add.
/// What the context menu has that a list's form names.
#[derive(Default)]
struct Menus {
    /// The first rows of each group, by its hundreds
    /// (`menu::group_examples`), which a choice standing for a group says.
    examples: std::collections::BTreeMap<i32, Vec<Words>>,
    /// Its submenus, by id (`menu::submenus`), which a field naming a
    /// submenu suggests.
    submenus: Vec<(String, Words)>,
}

/// The form of `record` of the list `spec`, `new` or edited, with what the
/// context menu has (`menus`).
fn record_form(
    spec: &skwir_core::settings::SettingSpec,
    list: &[Record],
    record: &Record,
    new: bool,
    menus: &Menus,
) -> skwir_core::form::Form {
    use skwir_core::form::{Choice, Field, Form, Kind};
    let named = spec
        .constraints
        .fields
        .iter()
        .find(|f| matches!(f.kind, FieldKind::Text { .. }))
        .map(|f| text_of(record, &f.key))
        .unwrap_or_default();
    let mut form = if new {
        Form::new(
            spec.constraints.record_add.clone(),
            words!(
                records_add_accept = "Add",
                note = "The button of a form adding a record to a list in the settings."
            ),
        )
    } else {
        Form::new(
            words!(
                records_edit_title = "Edit { $record }",
                record = skwir_core::words::Named(Words::name_alone(named)),
                note = "The title of the form editing a record of a list in the settings: record is its name, as the user wrote it."
            ),
            words!(
                records_save = "Save",
                note =
                    "The button of the form editing a record of a list in the settings: keep it."
            ),
        )
    };
    for field in &spec.constraints.fields {
        let text = text_of(record, &field.key);
        let (kind, value) = match &field.kind {
            FieldKind::Toggle {
                ticks_row: true, ..
            } => continue,
            FieldKind::Toggle { default, .. } => (
                Kind::Toggle,
                record
                    .get(&field.key)
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(*default)
                    .to_string(),
            ),
            FieldKind::Text { .. } if field.suggests => {
                // What the list's other records hold, each once, in order,
                // with the first record holding it.
                let mut holders: std::collections::BTreeMap<String, &Record> =
                    std::collections::BTreeMap::new();
                for r in list {
                    let held = text_of(r, &field.key);
                    if !held.trim().is_empty() {
                        holders.entry(held).or_insert(r);
                    }
                }
                // An icon drawn inside the field (`inside`) follows what is
                // chosen: the one a record holding it has.
                let icons: Vec<&str> = spec
                    .constraints
                    .fields
                    .iter()
                    .filter(|f| f.inside.as_deref() == Some(field.key.as_str()))
                    .map(|f| f.key.as_str())
                    .collect();
                let mut choices: Vec<Choice> = holders
                    .into_iter()
                    .filter_map(|(held, holder)| {
                        // A submenu's name as the user wrote it (`@@Work` is
                        // `@Work`); the menu's own are offered below.
                        let said = if field.submenus {
                            skwir_core::settings::submenu_named(&held)?.to_owned()
                        } else {
                            held.clone()
                        };
                        let mut choice = Choice::new(held, Words::as_written(said));
                        for key in &icons {
                            // One a file holds that names no icon (a path)
                            // is its record's alone: none is set for it.
                            let icon = Some(text_of(holder, key))
                                .filter(|icon| skwir_core::registry::Icon::read(icon).is_some())
                                .unwrap_or_default();
                            choice = choice.sets(*key, icon);
                        }
                        Some(choice)
                    })
                    .collect();
                // The menu's, kept by their ids, said by its words.
                if field.submenus {
                    choices.extend(menus.submenus.iter().map(|(id, title)| {
                        Choice::new(skwir_core::settings::submenu_kept(id), title.clone())
                    }));
                }
                (
                    Kind::Choice {
                        choices,
                        open: true,
                    },
                    text,
                )
            }
            FieldKind::Text { .. } => (Kind::Text, text),
            FieldKind::Integer { min, max } => (
                Kind::Integer {
                    min: *min,
                    max: *max,
                },
                text,
            ),
            FieldKind::Icon => (Kind::Icon, text),
            FieldKind::Pairs => (
                Kind::Pairs,
                record
                    .get(&field.key)
                    .map(ToString::to_string)
                    .unwrap_or_default(),
            ),
            FieldKind::Secret => (
                Kind::Secret {
                    kept: text == SECRET_STORED,
                },
                String::new(),
            ),
            FieldKind::Choice { choices, default } => {
                let choices: Vec<Choice> = choices
                    .iter()
                    .map(|c| {
                        let shown = c
                            .menu_group
                            .and_then(|order| menus.examples.get(&order.div_euclid(100)));
                        Choice::new(c.value.clone(), c.label.clone()).aside(examples_said(shown))
                    })
                    .collect();
                let value = if text.is_empty() {
                    default.clone()
                } else {
                    text
                };
                // As the dialog's own choices: buttons for a few, a
                // dropdown for more, or for a value none of them is (a
                // file's from a newer Skwir), which a row of buttons would
                // put the first in place of: the dropdown shows it, kept
                // until another is chosen.
                let known = choices.iter().any(|c| c.value == value);
                if known && choices.len() <= crate::settings_view::SEGMENTED_MAX {
                    (Kind::Row { choices }, value)
                } else {
                    (
                        Kind::Choice {
                            choices,
                            open: false,
                        },
                        value,
                    )
                }
            }
        };
        let mut built = Field::new(field.key.clone(), field.title.clone(), kind)
            .help(field.description.clone())
            .value(value);
        if let FieldKind::Text { placeholder } = &field.kind {
            built = built.placeholder(placeholder.clone());
            if let Some(reference) = field
                .reference
                .as_ref()
                .and_then(skwir_core::settings::FieldReference::get)
            {
                built = built.reference(reference);
            }
        }
        if field.required {
            built = built.required();
        }
        if let Some(command) = &field.describe {
            built = built.described_by(command.clone());
        }
        if let Some(host) = &field.inside {
            built = built.inside(host.clone());
        }
        if let Some(key) = &field.when_written {
            built = built.when_written(key.clone());
        }
        for (key, values) in &field.when {
            let values: Vec<&str> = values.iter().map(String::as_str).collect();
            built = built.when(key.clone(), &values);
        }
        form = form.field(built);
    }
    form
}

/// What a choice standing for a group of the menu says after its name,
/// muted: the group's first rows, "(Open, Open With, …)". The ellipsis is
/// a row of its own, as a row's title may end with one (Edit as Text…).
fn examples_said(examples: Option<&Vec<Words>>) -> Words {
    match examples.map(Vec::as_slice) {
        Some([first]) => words!(
            records_choice_rows_one = "({ $first }, …)",
            first = first.clone(),
            note = "Said after a choice of a group of a file's menu (Opening), muted: the menu's first item in that group, so the reader knows which group it is. The ellipsis says more items are there."
        ),
        Some([first, second, ..]) => words!(
            records_choice_rows = "({ $first }, { $second }, …)",
            first = first.clone(),
            second = second.clone(),
            note = "Said after a choice of a group of a file's menu (Opening), muted: the menu's first two items in that group (Open, Open With), so the reader knows which group it is. The ellipsis says more items are there."
        ),
        _ => Words::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Desktop, Held, KeptClosed, Keyring, KeyringDone, KeyringDones, Line, Menus, Record,
        SecretRef, Shape, Undo, change_secrets, give_back, keyring_job, lines, moved, not_kept,
        put_in, record_form, records, remove_goes, said_answer, save_closed, stepped, still_asks,
        with_files,
    };
    use skwir_core::words::Words;
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};

    /// Files added are records after those there, each once, their paths as
    /// text; one whose name is none is refused, and nothing is added.
    #[test]
    fn files_added_are_records_after_those_there() {
        let list = records_of_paths(&["/d/a.csv"]);
        let paths = ["/d/a.csv", "/d/it's b.json", "/d/it's b.json"].map(Into::into);
        let added = with_files(list.clone(), "path", &paths).unwrap().unwrap();
        let held = |list: &[Record]| -> Vec<String> {
            list.iter().map(|r| super::text_of(r, "path")).collect()
        };
        assert_eq!(held(&added), ["/d/a.csv", "/d/it's b.json"]);
        assert!(!super::text_of(&added[1], "id").is_empty());
        assert_eq!(with_files(added, "path", &paths).unwrap(), None);
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt as _;
            let odd = std::ffi::OsStr::from_bytes(b"/d/\xff.csv").into();
            assert!(with_files(list, "path", &["/d/c.csv".into(), odd]).is_err());
        }
    }

    fn records_of_paths(paths: &[&str]) -> Vec<Record> {
        let record = |path: &&str| {
            let record = serde_json::json!({ "id": path, "path": path });
            record.as_object().unwrap().clone()
        };
        paths.iter().map(record).collect()
    }

    /// A Remove that asks first dispatches nothing at its first click,
    /// which arms it; the second removes. Another record's Remove clicked
    /// meanwhile is armed in its place; a Remove that does not ask goes at
    /// once, and lets an armed one go.
    #[test]
    fn a_remove_that_asks_removes_only_at_its_second_click() {
        let words = ("ui.models".to_owned(), "words".to_owned());
        let names = ("ui.models".to_owned(), "names".to_owned());
        let mut armed = None;
        assert!(!remove_goes(&mut armed, true, &words), "the first click");
        assert_eq!(armed.as_ref(), Some(&words));
        assert!(!remove_goes(&mut armed, true, &names), "another's first");
        assert_eq!(armed.as_ref(), Some(&names));
        assert!(remove_goes(&mut armed, true, &names), "its second click");
        assert_eq!(armed, None);
        assert!(!remove_goes(&mut armed, true, &words));
        assert!(
            remove_goes(&mut armed, false, &names),
            "one that asks nothing"
        );
        assert_eq!(armed, None);
    }

    /// An armed Remove stays armed only while its record, listed anew,
    /// still asks first: gone, changed by another program, or saying
    /// nothing, it is let go of, so that the line, back later, asks again.
    #[test]
    fn an_armed_remove_is_let_go_of_once_its_record_asks_no_more() {
        let asks = r#"[{"id": "words", "asks": "Removing frees 63 MB."}]"#;
        assert!(still_asks(asks, "words"));
        assert!(!still_asks(asks, "names"), "another record");
        assert!(!still_asks("[]", "words"), "removed");
        assert!(!still_asks(
            r#"[{"id": "words", "asks": "Removing frees 63 MB.", "fixed": true}]"#,
            "words"
        ));
        assert!(!still_asks(r#"[{"id": "words", "asks": null}]"#, "words"));
        assert!(!still_asks(r#"[{"id": "words"}]"#, "words"));
    }

    /// A field suggesting what the list's other records hold offers each
    /// value once, in order, none for a record holding none, and sets the
    /// icon inside it as the first record holding it has it, none where
    /// that names no icon (a path a file holds, C2-2).
    #[test]
    fn a_suggesting_field_offers_each_value_once_with_its_first_holder_s_icon() {
        use skwir_core::settings::{RecordField, SettingSpec};
        let spec = SettingSpec::records(
            "test.actions",
            Words::as_written("Actions"),
            "",
            Words::as_written("Add action"),
            vec![
                RecordField::text(
                    "submenu",
                    Words::as_written("Submenu"),
                    Words::as_written(""),
                    Words::as_written(""),
                )
                .suggesting(),
                RecordField::icon(
                    "submenu_icon",
                    Words::as_written("Icon"),
                    Words::as_written(""),
                )
                .inside("submenu"),
            ],
        );
        let record = |id: &str, submenu: &str, icon: &str| -> Record {
            serde_json::json!({"id": id, "submenu": submenu, "submenu_icon": icon})
                .as_object()
                .unwrap()
                .clone()
        };
        let list = [
            record("a", "Media", "music"),
            record("b", "Images", "image"),
            record("c", "Media", "video"),
            record("d", " ", "none"),
            record("e", "Tools", "/srv/icons/tools.png"),
        ];
        let menus = Menus {
            examples: BTreeMap::new(),
            submenus: Vec::new(),
        };
        let form = record_form(&spec, &list, &Record::new(), true, &menus);
        let field = form.fields.iter().find(|f| f.key == "submenu").unwrap();
        let offered: Vec<(&str, &[(String, String)])> = field
            .choices()
            .iter()
            .map(|c| (c.value.as_str(), c.sets.as_slice()))
            .collect();
        let sets = |icon: &str| vec![("submenu_icon".to_owned(), icon.to_owned())];
        assert_eq!(
            offered,
            [
                ("Images", sets("image").as_slice()),
                ("Media", sets("music").as_slice()),
                ("Tools", sets("").as_slice())
            ]
        );
    }

    /// What an owner says beside its records (ADR-150, 6): its groups in
    /// order, a group's switch and a record's tick, the note under it.
    #[test]
    fn an_owner_s_groups_ticks_and_note_are_read_and_drawn_in_order() {
        let answer = serde_json::json!({
            "records": [],
            "groups": [
                { "id": "own", "title": "Your folders",
                  "switch": { "on": false, "command": "x.follow", "args": { "source": "own" } } },
                { "id": "added", "title": "Added by you" },
                { "id": "empty", "title": "Nothing here" },
                { "title": "no id: none" },
            ],
            "note": "Watches used: 12 of 100",
        });
        let shape = Shape::of(&answer);
        assert_eq!(
            shape
                .groups
                .iter()
                .map(|g| g.id.as_str())
                .collect::<Vec<_>>(),
            ["own", "added", "empty"]
        );
        assert_eq!(shape.note.as_deref(), Some("Watches used: 12 of 100"));
        let switch = shape.groups[0].switch.clone().unwrap();
        assert!(!switch.on);
        let turned = switch.turned();
        assert_eq!(&*turned.name, "x.follow");
        assert_eq!(
            turned.args,
            serde_json::json!({ "source": "own", "on": true })
        );
        assert_eq!(
            Shape::of(&serde_json::json!({ "records": [] })),
            Shape::default()
        );

        let record = |id: &str, group: Option<&str>| -> Record {
            let mut r = Record::new();
            r.insert("id".into(), id.into());
            if let Some(group) = group {
                r.insert("group".into(), group.into());
            }
            r
        };
        let (a, b, c, d) = (
            record("a", Some("added")),
            record("b", Some("own")),
            record("c", None),
            record("d", Some("own")),
        );
        let shown = [(0, Some(&a)), (1, Some(&b)), (2, Some(&c)), (3, Some(&d))];
        let drawn: Vec<String> = lines(&shape, &shown)
            .iter()
            .map(|line| match line {
                Line::Heading(group, count) => format!("{} ({count})", group.id),
                Line::Record(index, _, dimmed) => {
                    format!("{index}{}", if *dimmed { " dim" } else { "" })
                }
            })
            .collect();
        assert_eq!(
            drawn,
            ["own (2)", "1 dim", "3 dim", "added (1)", "0", "2"],
            "in the groups' order, a group switched off dimmed, the empty one unheaded, the loose last"
        );
        let plain: Vec<usize> = lines(&Shape::default(), &shown)
            .iter()
            .filter_map(|line| match line {
                Line::Record(index, _, _) => Some(*index),
                Line::Heading(..) => None,
            })
            .collect();
        assert_eq!(plain, [0, 1, 2, 3], "no groups: the records alone");

        // The whole list dimmed, as its owner says (Kept live under
        // skwird's system service): every record, grouped or not.
        let dimmed = Shape::of(&serde_json::json!({
            "records": [],
            "groups": [{ "id": "own", "title": "Your folders" }],
            "dimmed": true,
        }));
        assert!(dimmed.dimmed);
        let all: Vec<bool> = lines(&dimmed, &shown)
            .iter()
            .filter_map(|line| match line {
                Line::Record(_, _, dimmed) => Some(*dimmed),
                Line::Heading(..) => None,
            })
            .collect();
        assert_eq!(all, [true; 4]);
        assert!(!shape.dimmed, "not unless said");
    }

    /// Left and Right through a choice: from the one held, staying at the
    /// ends; from none held (Not chosen), Right the first and Left the
    /// last, never skipping the first (UA-6).
    #[test]
    fn a_choice_steps_from_what_it_holds() {
        assert_eq!(stepped(Some(1), 1, 3), 2);
        assert_eq!(stepped(Some(3), 1, 3), 3);
        assert_eq!(stepped(Some(0), -1, 3), 0);
        assert_eq!(stepped(None, 1, 3), 0);
        assert_eq!(stepped(None, -1, 3), 3);
    }

    /// An owner's answer says its words' data in the window's language
    /// (here the pseudo-language), as the dialog lists it, where the
    /// command's JSON holds their English for agents; text as written,
    /// values and what a choice runs with are left as they came (UA-1).
    #[test]
    fn an_owners_words_are_said_where_the_dialog_lists_them() {
        use skwir_core::words::{PSEUDO, Words};
        let label = skwir_core::words!(test_records_label = "Automatic ({ $now })", now = "bat");
        let answer = serde_json::json!({
            "value": "auto",
            "label": label.to_data(),
            "choices": [
                { "value": "auto", "label": label.to_data(), "detail": "" },
                { "value": "plain", "label": "Plain text as written" },
            ],
            "command": "ui.grammar_choose",
            "args": { "language": "rust", "said": label.to_data() },
            "field": "grammar",
        });
        assert_eq!(answer["label"]["english"], "Automatic (bat)", "for agents");
        skwir_core::locale::set_chosen(Some(PSEUDO.into()));
        let said = said_answer(answer.clone());
        let pseudo = label.say();
        assert_ne!(pseudo, "Automatic (bat)");
        assert_eq!(said["label"], pseudo.as_str());
        assert_eq!(said["choices"][0]["label"], pseudo.as_str());
        assert_eq!(said["choices"][0]["detail"], "");
        assert_eq!(said["choices"][1]["label"], "Plain text as written");
        assert_eq!(said["value"], "auto");
        assert_eq!(said["args"], answer["args"], "sent back as it came");
        let _: Words = serde_json::from_value(said["args"]["said"].clone()).unwrap();
    }

    #[test]
    fn a_record_moves_into_the_gap_it_is_dropped_in() {
        let list = ["a", "b", "c", "d"];
        // Down: into the gap before "d".
        assert_eq!(moved(&list, 0, 3).unwrap(), ["b", "c", "a", "d"]);
        // To the end.
        assert_eq!(moved(&list, 1, 4).unwrap(), ["a", "c", "d", "b"]);
        // Up: into the gap before "a".
        assert_eq!(moved(&list, 2, 0).unwrap(), ["c", "a", "b", "d"]);
        // The gaps on either side of it leave it where it is.
        assert!(moved(&list, 2, 2).is_none());
        assert!(moved(&list, 2, 3).is_none());
        // Nothing beyond the list.
        assert!(moved(&list, 4, 0).is_none());
        assert!(moved(&list, 0, 5).is_none());
    }

    /// A record copied by hand in the file, its id with it, is given one
    /// of its own when read, made from what it holds: the same at every
    /// read and whatever comes above it, never one another holds; it no
    /// longer says the keyring keeps its secret, which is the original's.
    #[test]
    fn a_record_copied_with_its_id_is_given_its_own() {
        use super::records_with;
        let ids = |list: &[Record]| -> Vec<Option<String>> {
            list.iter()
                .map(|r| r.get("id").and_then(|v| v.as_str()).map(str::to_owned))
                .collect()
        };
        let text = r#"[{"id":"a","name":"A","key":"keyring"},{"id":"a","name":"copy","key":"keyring"},{"name":"none"}]"#;
        let read = records_with(text, &["key"]);
        let copy = ids(&read)[1].clone().unwrap();
        assert!(copy.starts_with("a-") && copy != "a", "{copy}");
        assert_eq!(ids(&read)[0].as_deref(), Some("a"));
        assert_eq!(ids(&read)[2], None);
        assert_eq!(read[1]["name"], "copy");
        // The original keeps its secret; the copy asks for one.
        assert_eq!(read[0]["key"], "keyring");
        assert!(read[1].get("key").is_none());
        assert_eq!(
            ids(&records_with(text, &["key"])),
            ids(&read),
            "the same at every read"
        );
        // A record come above it leaves its id as it was.
        let above = r#"[{"id":"x","name":"X"},{"id":"a","name":"A","key":"keyring"},{"id":"a","name":"copy","key":"keyring"}]"#;
        assert_eq!(
            ids(&records_with(above, &["key"]))[2].as_deref(),
            Some(copy.as_str())
        );
        // Never one another holds: two copies alike, and the id the first
        // would be given held by another record already.
        let made = ids(&records(r#"[{"id":"a"},{"id":"a","name":"copy"}]"#))[1]
            .clone()
            .unwrap();
        let taken = format!(
            r#"[{{"id":"a","name":"A"}},{{"id":"a","name":"copy"}},{{"id":"a","name":"copy"}},{{"id":"{made}","name":"B"}}]"#
        );
        let read = records(&taken);
        let all: std::collections::HashSet<_> = ids(&read).into_iter().flatten().collect();
        assert_eq!(all.len(), 4, "{:?}", ids(&read));
        let alone = r#"[{"id":"a"},{"id":"b"}]"#;
        assert_eq!(ids(&records(alone)), [Some("a".into()), Some("b".into())]);
    }

    /// What a record's form gave the keyring is given back where the
    /// record is not kept: the secret before put back, one that had none
    /// forgotten. Against a keyring of the test's own alone.
    #[test]
    #[ignore = "needs a private Secret Service (tools/test/private-keyring.sh)"]
    fn a_secret_given_for_a_record_not_kept_is_given_back() {
        use skwir_platform::secrets::{delete_record, lookup, store};
        assert!(
            std::env::var("SKWIR_PRIVATE_KEYRING").as_deref() == Ok("1")
                || (cfg!(windows) && std::env::var_os("SKWIR_TEST_UNDER_WINE").is_some()),
            "refusing to touch a keyring that is not the test's own"
        );
        let (setting, record) = ("test.records", "r1");
        let at = |field| SecretRef {
            setting,
            record,
            field,
        };
        store(at("key"), "skwir test", "before").unwrap();
        let mut held = Held::new();
        change_secrets(
            &Desktop,
            setting,
            record,
            false,
            "skwir test",
            &[
                ("key".to_owned(), "after".to_owned()),
                ("token".to_owned(), "new one".to_owned()),
            ],
            &[],
            &mut held,
        )
        .unwrap();
        assert_eq!(lookup(at("key")).unwrap().unwrap().expose(), "after");
        give_back(&Desktop, setting, record, "skwir test", held).unwrap();
        assert_eq!(lookup(at("key")).unwrap().unwrap().expose(), "before");
        assert!(lookup(at("token")).unwrap().is_none(), "it had none");
        // A Forget not kept: the secret comes back.
        let mut held = Held::new();
        change_secrets(
            &Desktop,
            setting,
            record,
            false,
            "skwir test",
            &[],
            &["key".to_owned()],
            &mut held,
        )
        .unwrap();
        assert!(lookup(at("key")).unwrap().is_none());
        give_back(&Desktop, setting, record, "skwir test", held).unwrap();
        assert_eq!(lookup(at("key")).unwrap().unwrap().expose(), "before");
        delete_record(setting, record).unwrap();
    }

    /// The give-back of a Save the list refused never lands over the
    /// secret the Save asked after it kept, though the give-back waits at
    /// a lower priority (R3B-3): one record's keyring work runs in the
    /// order it was asked. Against a keyring of the test's own alone.
    #[test]
    #[ignore = "needs a private Secret Service (tools/test/private-keyring.sh)"]
    fn a_secret_given_back_never_lands_over_one_kept_after() {
        use skwir_core::scheduler::{Priority, Scheduler};
        use skwir_platform::secrets::{delete_record, lookup, store};
        assert!(
            std::env::var("SKWIR_PRIVATE_KEYRING").as_deref() == Ok("1")
                || (cfg!(windows) && std::env::var_os("SKWIR_TEST_UNDER_WINE").is_some()),
            "refusing to touch a keyring that is not the test's own"
        );
        // Not the other keyring test's record: tests run at once.
        let (setting, record) = ("test.records", "r2");
        let at = |field| SecretRef {
            setting,
            record,
            field,
        };
        store(at("key"), "skwir test", "first").unwrap();
        // The Save the list refused: kept, to be given back.
        let mut held = Held::new();
        change_secrets(
            &Desktop,
            setting,
            record,
            false,
            "skwir test",
            &[("key".to_owned(), "refused".to_owned())],
            &[],
            &mut held,
        )
        .unwrap();
        let scheduler = Scheduler::without_stand_ins(1);
        let release = hold(&scheduler);
        let token = skwir_core::CancelToken::new;
        keyring_job(
            &scheduler,
            Priority::Normal,
            token(),
            setting,
            record,
            Box::new(move || give_back(&Desktop, setting, record, "skwir test", held).unwrap()),
        );
        // The form asked again, saved again.
        keyring_job(
            &scheduler,
            Priority::Visible,
            token(),
            setting,
            record,
            Box::new(move || {
                let mut held = Held::new();
                change_secrets(
                    &Desktop,
                    setting,
                    record,
                    false,
                    "skwir test",
                    &[("key".to_owned(), "saved again".to_owned())],
                    &[],
                    &mut held,
                )
                .unwrap();
            }),
        );
        release.send(()).unwrap();
        assert!(scheduler.wait_idle(std::time::Duration::from_secs(30)));
        assert_eq!(lookup(at("key")).unwrap().unwrap().expose(), "saved again");
        delete_record(setting, record).unwrap();
    }

    /// Hold `scheduler`'s one worker until the sender returned is sent to
    /// (or dropped), once it has begun: what is asked meanwhile waits
    /// together, taken by priority once let go.
    fn hold(scheduler: &skwir_core::scheduler::Scheduler) -> std::sync::mpsc::Sender<()> {
        let (release, held) = std::sync::mpsc::channel::<()>();
        let (running, started) = std::sync::mpsc::channel::<()>();
        scheduler.spawn(
            skwir_core::scheduler::Priority::Visible,
            "test-hold",
            skwir_core::CancelToken::new(),
            move || {
                let _ = running.send(());
                let _ = held.recv();
            },
        );
        started.recv().unwrap();
        release
    }

    /// One record's keyring work runs in the order it was asked, whatever
    /// its priority (R3B-3): a give-back waiting at Normal runs before the
    /// store asked after it at Visible, which the scheduler alone would
    /// run first. Another record's runs apart, and a job asked once a
    /// record's turn ended starts one of its own.
    #[test]
    fn keyring_jobs_of_one_record_run_in_the_order_asked() {
        use skwir_core::scheduler::{Priority, Scheduler};
        use std::sync::{Arc, Mutex};
        let scheduler = Scheduler::without_stand_ins(1);
        let ran: Arc<Mutex<Vec<&'static str>>> = Arc::default();
        let job = |name: &'static str| -> super::KeyringJob {
            let ran = Arc::clone(&ran);
            Box::new(move || ran.lock().unwrap().push(name))
        };
        let token = skwir_core::CancelToken::new;
        let release = hold(&scheduler);
        keyring_job(
            &scheduler,
            Priority::Normal,
            token(),
            "test.records",
            "r1",
            job("give back"),
        );
        keyring_job(
            &scheduler,
            Priority::Visible,
            token(),
            "test.records",
            "r1",
            job("store"),
        );
        keyring_job(
            &scheduler,
            Priority::Visible,
            token(),
            "test.records",
            "r2",
            job("other"),
        );
        release.send(()).unwrap();
        assert!(scheduler.wait_idle(std::time::Duration::from_secs(30)));
        let order = ran.lock().unwrap().clone();
        let of_r1: Vec<&str> = order.iter().copied().filter(|n| *n != "other").collect();
        assert_eq!(of_r1, ["give back", "store"]);
        assert_eq!(order.len(), 3, "{order:?}");
        // Its turn ended: a job asked now runs.
        keyring_job(
            &scheduler,
            Priority::Normal,
            token(),
            "test.records",
            "r1",
            job("forget"),
        );
        assert!(scheduler.wait_idle(std::time::Duration::from_secs(30)));
        assert_eq!(ran.lock().unwrap().last(), Some(&"forget"));
        // A turn dropped unrun (the program ending) leaves no record
        // waiting for good.
        let gone = skwir_core::CancelToken::new();
        gone.cancel();
        keyring_job(
            &scheduler,
            Priority::Normal,
            gone,
            "test.records",
            "r1",
            job("never"),
        );
        assert!(scheduler.wait_idle(std::time::Duration::from_secs(30)));
        keyring_job(
            &scheduler,
            Priority::Normal,
            token(),
            "test.records",
            "r1",
            job("after"),
        );
        assert!(scheduler.wait_idle(std::time::Duration::from_secs(30)));
        assert_eq!(ran.lock().unwrap().last(), Some(&"after"));
    }

    /// A keyring in memory: what it keeps by field, the fields it does
    /// not say it holds, those it refuses to keep, and how often it was
    /// read.
    #[derive(Default)]
    struct Memory {
        kept: RefCell<BTreeMap<String, String>>,
        unread: BTreeSet<&'static str>,
        refused: BTreeSet<&'static str>,
        read: std::cell::Cell<usize>,
    }

    impl Keyring for Memory {
        type Secret = String;
        fn lookup(&self, at: SecretRef<'_>) -> anyhow::Result<Option<String>> {
            self.read.set(self.read.get() + 1);
            if self.unread.contains(at.field) {
                anyhow::bail!("locked");
            }
            Ok(self.kept.borrow().get(at.field).cloned())
        }
        fn store(&self, at: SecretRef<'_>, _label: &str, secret: &str) -> anyhow::Result<()> {
            if self.refused.contains(at.field) {
                anyhow::bail!("refused");
            }
            self.kept
                .borrow_mut()
                .insert(at.field.to_owned(), secret.to_owned());
            Ok(())
        }
        fn delete(&self, at: SecretRef<'_>) -> anyhow::Result<()> {
            self.kept.borrow_mut().remove(at.field);
            Ok(())
        }
        fn exposed(secret: &String) -> &str {
            secret
        }
    }

    impl Memory {
        fn holding(&self) -> Vec<(String, String)> {
            self.kept.borrow().clone().into_iter().collect()
        }
    }

    fn pair(field: &str, secret: &str) -> (String, String) {
        (field.to_owned(), secret.to_owned())
    }

    /// A keyring that does not say what a field held does not refuse the
    /// Save (R3B-4): the secret is kept all the same. Given back, that
    /// field keeps it, said by why it was not read, and the others are
    /// given back.
    #[test]
    fn a_secret_unread_before_it_changes_is_kept_all_the_same() {
        let keyring = Memory {
            unread: BTreeSet::from(["key"]),
            ..Memory::default()
        };
        keyring
            .kept
            .borrow_mut()
            .insert("key".into(), "before".into());
        let mut held = Vec::new();
        let secrets = [pair("key", "after"), pair("token", "new one")];
        assert!(
            change_secrets(
                &keyring,
                "test.records",
                "r1",
                false,
                "skwir test",
                &secrets,
                &[],
                &mut held
            )
            .is_ok()
        );
        assert_eq!(keyring.holding(), secrets);
        let error = give_back(&keyring, "test.records", "r1", "skwir test", held).unwrap_err();
        assert_eq!(error.to_string(), "locked");
        assert_eq!(keyring.holding(), [pair("key", "after")], "token had none");
    }

    /// A keyring that keeps one secret of two and refuses the other is
    /// given back the first: the Save changes nothing.
    #[test]
    fn a_keyring_refusing_halfway_is_given_back_what_it_took() {
        let keyring = Memory {
            refused: BTreeSet::from(["token"]),
            ..Memory::default()
        };
        keyring
            .kept
            .borrow_mut()
            .insert("key".into(), "before".into());
        let mut held = Vec::new();
        let secrets = [pair("key", "after"), pair("token", "new one")];
        assert!(
            change_secrets(
                &keyring,
                "test.records",
                "r1",
                false,
                "skwir test",
                &secrets,
                &[],
                &mut held
            )
            .is_err()
        );
        assert_eq!(keyring.holding(), [pair("key", "after")]);
        give_back(&keyring, "test.records", "r1", "skwir test", held).unwrap();
        assert_eq!(keyring.holding(), [pair("key", "before")]);
    }

    /// A record just added is never read (R3B-4): its id is new, so a
    /// keyring that confirms each read asks nothing more, and what it gives
    /// back is a Forget of each field it was given, refused halfway or
    /// not kept; a record edited is read, field by field.
    #[test]
    fn a_record_added_is_never_read_and_given_back_as_forgotten() {
        let added = |keyring: &Memory, held: &mut Held<String>| {
            change_secrets(
                keyring,
                "test.records",
                "r1",
                true,
                "skwir test",
                &[pair("key", "typed"), pair("token", "typed too")],
                &[],
                held,
            )
        };
        // Kept, then the record not kept.
        let keyring = Memory::default();
        let mut held = Vec::new();
        assert!(added(&keyring, &mut held).is_ok());
        assert_eq!(keyring.read.get(), 0, "nothing read");
        assert_eq!(keyring.holding().len(), 2);
        give_back(&keyring, "test.records", "r1", "skwir test", held).unwrap();
        assert!(keyring.holding().is_empty(), "forgotten");
        // Refused halfway: what it took forgotten.
        let keyring = Memory {
            refused: BTreeSet::from(["token"]),
            ..Memory::default()
        };
        let mut held = Vec::new();
        assert!(added(&keyring, &mut held).is_err());
        assert_eq!(keyring.read.get(), 0);
        give_back(&keyring, "test.records", "r1", "skwir test", held).unwrap();
        assert!(keyring.holding().is_empty());
        // Edited: each field read before it changes.
        let keyring = Memory::default();
        let mut held = Vec::new();
        let secrets = [pair("key", "typed")];
        assert!(
            change_secrets(
                &keyring,
                "test.records",
                "r1",
                false,
                "skwir test",
                &secrets,
                &["token".to_owned()],
                &mut held
            )
            .is_ok()
        );
        assert_eq!(keyring.read.get(), 2);
    }

    /// A record whose change is not kept leaves the keyring as its list
    /// says (R3B-3): removed while its keyring job ran, all of it is
    /// forgotten, also where the job, refused halfway, gave back what it
    /// took after the Remove's Forget ran; still listed, what the job
    /// took is given back, by the job itself where it was refused.
    #[test]
    fn a_record_not_kept_leaves_the_keyring_as_its_list_says() {
        let refused = || {
            Err(skwir_core::words::Words::of_error(anyhow::anyhow!(
                "refused"
            )))
        };
        assert!(matches!(not_kept(refused(), false), Undo::Forget));
        assert!(matches!(not_kept(Ok(Held::new()), false), Undo::Forget));
        assert!(matches!(not_kept(Ok(Held::new()), true), Undo::GiveBack(_)));
        assert!(matches!(not_kept(refused(), true), Undo::Nothing));
    }

    /// A record kept once the keyring answered goes into the list as it
    /// stands by then, by its id: what was removed or moved meanwhile
    /// stays so, and an edited record gone from it is not brought back.
    #[test]
    fn a_record_kept_late_goes_into_the_list_as_it_stands() {
        let record = |id: &str, name: &str| -> Record {
            serde_json::from_value(serde_json::json!({ "id": id, "name": name })).unwrap()
        };
        let names = |list: &[Record]| -> Vec<String> {
            list.iter()
                .map(|r| r["name"].as_str().unwrap().to_owned())
                .collect()
        };
        // "b" removed and "c" moved first while "a" was being kept.
        let mut list = vec![record("c", "C"), record("a", "A")];
        assert!(put_in(&mut list, &record("a", "A edited"), false));
        assert_eq!(names(&list), ["C", "A edited"]);
        // A new one goes at the end.
        assert!(put_in(&mut list, &record("d", "D"), true));
        assert_eq!(names(&list), ["C", "A edited", "D"]);
        // An edited one gone meanwhile is not brought back.
        assert!(!put_in(&mut list, &record("b", "B edited"), false));
        assert_eq!(names(&list), ["C", "A edited", "D"]);
    }
    /// An App of the test's own, with a list of servers whose records hold
    /// a name, a secret and a port from 1 to 9.
    fn app_with_servers() -> (tempfile::TempDir, std::sync::Arc<skwir_core::App>) {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        declare_servers(&app);
        (tmp, app)
    }

    fn declare_servers(app: &skwir_core::App) {
        use skwir_core::settings::{RecordField, SettingSpec};
        let said = Words::as_written;
        app.settings.declare(SettingSpec::records(
            "test.servers",
            said("Servers"),
            "",
            said("Add server"),
            vec![
                RecordField::text("name", said("Name"), said(""), said("")),
                RecordField::secret("key", said("Key"), said("")),
                RecordField::integer("port", said("Port"), said(""), (1, 9)),
            ],
        ));
    }

    fn server(id: &str, name: &str, port: &str) -> Record {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": name, "key": "keyring", "port": port,
        }))
        .unwrap()
    }

    /// What a keyring job came back with for server `id`.
    fn kept(id: &str, name: &str, port: &str, new: bool) -> KeyringDone {
        KeyringDone {
            key: "test.servers".into(),
            id: id.into(),
            new,
            record: server(id, name, port),
            form: skwir_core::form::Form::default(),
            values: skwir_core::form::Values::default(),
            label: "skwir test".into(),
            name: name.into(),
            result: Ok(Held::new()),
        }
    }

    fn names(app: &skwir_core::App) -> Vec<String> {
        records(&app.settings.text("test.servers").unwrap_or_default())
            .iter()
            .map(|r| r["name"].as_str().unwrap_or_default().to_owned())
            .collect()
    }

    /// A Save the keyring answered once Settings was closed is saved still
    /// (R3B, s17): its record put in the list as the settings hold it, as
    /// an open dialog's sync would. So is one that answered before it
    /// closed and that no sync took.
    #[test]
    fn a_record_the_keyring_kept_after_settings_closed_is_saved() {
        let (_tmp, app) = app_with_servers();
        // Answered after the dialog went.
        let dones = KeyringDones::new(&app);
        let back = dones.back();
        drop(dones);
        back.send(&app, kept("n1", "One", "3", true));
        assert_eq!(names(&app), ["One"]);
        // Answered before it went, waiting for a sync that never came.
        let dones = KeyringDones::new(&app);
        dones.back().send(&app, kept("n2", "Two", "4", true));
        dones
            .back()
            .send(&app, kept("n1", "One edited", "5", false));
        drop(dones);
        assert!(app.scheduler.wait_idle(std::time::Duration::from_secs(30)));
        assert_eq!(names(&app), ["One edited", "Two"]);
        let list = records(&app.settings.text("test.servers").unwrap());
        assert_eq!(list[1]["key"], "keyring", "said kept: the keyring has it");
    }

    /// A Save that cannot be kept once Settings was closed leaves the
    /// keyring as the list says, and says why: a new record's secrets
    /// forgotten, an edited one's given back, one the keyring refused
    /// given back by its job already; a record its file holds no more is
    /// forgotten without a word. The list is left as it was.
    #[test]
    fn a_record_refused_after_settings_closed_leaves_the_keyring_as_its_list_says() {
        let (_tmp, app) = app_with_servers();
        let dones = KeyringDones::new(&app);
        let back = dones.back();
        drop(dones);
        back.send(&app, kept("n1", "One", "3", true));
        let spec = app.settings.spec("test.servers").unwrap();
        let refused = || Err(Words::of_error(anyhow::anyhow!("refused")));
        let ended = |new: bool, id: &str, port: &str, result| {
            save_closed(&app, &spec, new, &server(id, "Changed", port), result)
        };
        // Port 99 is out of its range: the list refuses it.
        assert!(matches!(
            ended(true, "n2", "99", Ok(Held::new())),
            KeptClosed::NotKept(Undo::Forget, Some(_))
        ));
        assert!(matches!(
            ended(false, "n1", "99", Ok(Held::new())),
            KeptClosed::NotKept(Undo::GiveBack(_), Some(_))
        ));
        assert!(matches!(
            ended(true, "n2", "4", refused()),
            KeptClosed::NotKept(Undo::Forget, Some(_))
        ));
        assert!(matches!(
            ended(false, "n1", "4", refused()),
            KeptClosed::NotKept(Undo::Nothing, Some(_))
        ));
        assert!(matches!(
            ended(false, "gone", "4", Ok(Held::new())),
            KeptClosed::NotKept(Undo::Forget, None)
        ));
        assert_eq!(names(&app), ["One"]);
    }

    /// A Save kept once Settings was closed whose save then fails (a
    /// folder the settings cannot be written in, CO-1) is not kept, and
    /// says why: an edited record's secrets given back, a new one's
    /// forgotten, the list as it was.
    #[cfg(unix)]
    #[test]
    fn a_record_whose_save_fails_after_settings_closed_is_not_kept() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("config");
        std::fs::create_dir(&folder).unwrap();
        let mut config = skwir_core::app::AppConfig::ephemeral(tmp.path().join("cache"));
        config.settings_path = Some(folder.join("settings.toml"));
        let app = skwir_core::App::new(config).unwrap();
        declare_servers(&app);
        let spec = app.settings.spec("test.servers").unwrap();
        let ended = |new: bool, id: &str, name: &str| {
            save_closed(&app, &spec, new, &server(id, name, "4"), Ok(Held::new()))
        };
        assert!(matches!(ended(true, "n1", "One"), KeptClosed::Saved));
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
        // Root (a container's CI) writes in a folder made read-only: the
        // save cannot be made to fail so there, and nothing is tested.
        let probe = folder.join("probe");
        if std::fs::write(&probe, b"").is_ok() {
            let _ = std::fs::remove_file(&probe);
            std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
            eprintln!("skipped: this user writes in a read-only folder");
            return;
        }
        let edited = ended(false, "n1", "One edited");
        let added = ended(true, "n2", "Two");
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(
            matches!(edited, KeptClosed::NotKept(Undo::GiveBack(_), Some(_))),
            "an edit's secrets given back, said why"
        );
        assert!(
            matches!(added, KeptClosed::NotKept(Undo::Forget, Some(_))),
            "a new one's forgotten, said why"
        );
        assert_eq!(names(&app), ["One"]);
        assert!(matches!(
            app.settings.save_status().1,
            skwir_core::settings::SaveState::Failed(_)
        ));
    }
}
