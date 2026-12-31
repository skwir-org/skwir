//! What the user chose for tags, the same on every machine (ADR-181, 7):
//! their colors, those pinned and their order, the categories holding one
//! tag at a time, and the label files kept in the sync folder. Settings of
//! core's names, whichever plugin declares them; each machine writes one
//! file of them, `skwir-tags.<machine>.jsonl`, and the latest change of
//! each stands, as for a file's notes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use skwir_core::app::App;
use skwir_core::metadata::{
    TAG_COLOR_SETTING, TAG_EXCLUSIVE_SETTING, TAG_LABELS_SETTING, TAG_PINNED_SETTING,
};
use skwir_core::op::footprint::{Footprint, Volumes};
use skwir_core::op::{Change, Operation, StepContext, StepStatus, Tenses};
use skwir_core::words;

use crate::file::{self, Stamped};
use crate::place;
use crate::step::Held;
use crate::walk::now;

/// Whether they are synced with the notes.
pub(crate) const TAGS: &str = "notes-sync.tags";
/// The name of their files, which no folder synced may have.
pub(crate) const NAME: &str = "skwir-tags";
pub(crate) const STEP: &str = "share_tag_choices";
/// The field of a label file's record holding its path.
const PATH: &str = "path";

/// What the settings hold here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Local {
    /// By the tag as tags are compared.
    pub colors: BTreeMap<String, String>,
    pub pins: Vec<String>,
    pub single: Vec<String>,
    /// The label files below the sync folder, by their paths in it.
    pub labels: Vec<String>,
}

impl Local {
    /// How many choices it holds.
    fn held(&self) -> usize {
        self.colors.len() + self.pins.len() + self.single.len() + self.labels.len()
    }
}

/// What a machine's file says of one tag.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct One {
    pub name: String,
    pub color: Stamped<String>,
    pub pinned: Stamped<()>,
    pub single: Stamped<()>,
}

/// What a machine's file says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
#[allow(
    clippy::struct_field_names,
    reason = "the tags themselves, beside the lists of them"
)]
pub(crate) struct Tags {
    pub tags: BTreeMap<String, One>,
    /// The tags pinned, in their order.
    pub order: Stamped<Vec<String>>,
    pub labels: Stamped<Vec<String>>,
}

/// One line of the file: a tag's, or a list's.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Row {
    #[serde(rename = "skwir-tags", skip_serializing_if = "Option::is_none")]
    version: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<(Option<String>, u64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pinned: Option<(Option<bool>, u64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    single: Option<(Option<bool>, u64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    order: Option<(Option<Vec<String>>, u64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    labels: Option<(Option<Vec<String>>, u64)>,
}

fn written<T: Clone>(stamped: &Stamped<T>) -> Option<(Option<T>, u64)> {
    (stamped.at > 0).then(|| (stamped.value.clone(), stamped.at))
}

fn switch(stamped: &Stamped<()>) -> Option<(Option<bool>, u64)> {
    (stamped.at > 0).then(|| (stamped.value.map(|()| true), stamped.at))
}

fn read<T>(row: Option<(Option<T>, u64)>) -> Stamped<T> {
    row.map_or_else(Stamped::default, |(value, at)| {
        Stamped::changed(value.filter(|_| at > 0), at, 0)
    })
}

fn switched(row: Option<(Option<bool>, u64)>) -> Stamped<()> {
    let on = row.map(|(on, at)| (on.filter(|on| *on).map(|_| ()), at));
    read(on)
}

impl From<Tags> for String {
    fn from(tags: Tags) -> String {
        let mut rows = vec![Row {
            version: Some(file::VERSION),
            ..Row::default()
        }];
        rows.extend([
            Row {
                order: written(&tags.order),
                ..Row::default()
            },
            Row {
                labels: written(&tags.labels),
                ..Row::default()
            },
        ]);
        rows.retain(|row| row.version.is_some() || row.order.is_some() || row.labels.is_some());
        rows.extend(tags.tags.values().map(|one| Row {
            tag: Some(one.name.clone()),
            color: written(&one.color),
            pinned: switch(&one.pinned),
            single: switch(&one.single),
            ..Row::default()
        }));
        let mut text = String::new();
        for row in rows {
            text.push_str(&serde_json::to_string(&row).unwrap_or_default());
            text.push('\n');
        }
        text
    }
}

impl TryFrom<String> for Tags {
    type Error = String;
    fn try_from(text: String) -> Result<Tags, String> {
        Tags::parse(&text).ok_or_else(|| "no file of tags' choices of this version".to_owned())
    }
}

impl Tags {
    /// `None` for no such file, or a later version's. A line cut short is
    /// left out: another machine's file as it is being carried.
    fn parse(text: &str) -> Option<Tags> {
        let mut lines = text.lines();
        let first: Row = serde_json::from_str(lines.next()?).ok()?;
        first
            .version
            .filter(|version| (1..=file::VERSION).contains(version))?;
        let mut tags = Tags::default();
        for row in lines.filter_map(|line| serde_json::from_str::<Row>(line).ok()) {
            let mut one = Tags {
                order: read(row.order),
                labels: read(row.labels),
                ..Tags::default()
            };
            if let Some(name) = row.tag.filter(|name| !name.trim().is_empty()) {
                let said = One {
                    color: read(row.color),
                    pinned: switched(row.pinned),
                    single: switched(row.single),
                    name,
                };
                one.tags.insert(file::folded(&said.name), said);
            }
            tags.take(one);
        }
        Some(tags)
    }

    /// Take what `other` says, the later of each.
    fn take(&mut self, other: Tags) {
        for (key, other) in other.tags {
            let one = self.tags.entry(key).or_default();
            let at = |one: &One| one.color.at.max(one.pinned.at).max(one.single.at);
            if (at(&other), &other.name) > (at(one), &one.name) {
                one.name.clone_from(&other.name);
            }
            later(&mut one.color, other.color);
            later(&mut one.pinned, other.pinned);
            later(&mut one.single, other.single);
        }
        later(&mut self.order, other.order);
        later(&mut self.labels, other.labels);
    }

    /// What the settings hold, as it says.
    fn local(&self) -> Local {
        let on = |of: fn(&One) -> &Stamped<()>| {
            let tags = self
                .tags
                .iter()
                .filter(move |(_, one)| of(one).value.is_some());
            tags.map(|(key, one)| (key.clone(), one.name.clone()))
                .collect::<BTreeMap<String, String>>()
        };
        let mut pinned = on(|one| &one.pinned);
        let mut pins: Vec<String> = Vec::new();
        for name in self.order.value.iter().flatten() {
            pins.extend(pinned.remove(&file::folded(name)));
        }
        pins.extend(pinned.into_values());
        Local {
            colors: (self.tags.iter())
                .filter_map(|(key, one)| Some((key.clone(), one.color.value.clone()?)))
                .collect(),
            pins,
            single: on(|one| &one.single).into_values().collect(),
            labels: self.labels.value.clone().unwrap_or_default(),
        }
    }
}

fn later<T: Ord>(known: &mut Stamped<T>, said: Stamped<T>) {
    if said > *known {
        *known = said;
    }
}

/// What this machine last knew of them, kept with a folder's bases.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Known {
    pub tags: Tags,
    /// What was undone here: neither given again nor told, while both
    /// stay as they were.
    pub refused: Option<(Tags, Local)>,
}

/// The choices as the settings hold them. Those no plugin declares (the
/// tags' off) are none, and nothing is synced.
pub(crate) fn local(app: &App, place: &Path) -> Option<Local> {
    app.settings.spec(TAG_COLOR_SETTING)?;
    let list = |key| {
        let list: Vec<String> = app.settings.get(key).unwrap_or_default();
        let mut seen = BTreeSet::new();
        let list = list.into_iter().map(|tag| tag.trim().to_owned());
        list.filter(|tag| !tag.is_empty() && seen.insert(file::folded(tag)))
            .collect::<Vec<_>>()
    };
    let colors: BTreeMap<String, String> = app.settings.get(TAG_COLOR_SETTING).unwrap_or_default();
    let labels = records(app)
        .into_iter()
        .filter_map(|record| shared(&record, place));
    Some(Local {
        colors: (colors.into_iter())
            .map(|(tag, color)| (file::folded(&tag), color))
            .collect(),
        pins: list(TAG_PINNED_SETTING),
        single: list(TAG_EXCLUSIVE_SETTING),
        labels: labels.collect(),
    })
}

fn records(app: &App) -> Vec<toml::Table> {
    let list: Option<toml::Value> = app.settings.get(TAG_LABELS_SETTING);
    let list = list
        .and_then(|list| list.as_array().cloned())
        .unwrap_or_default();
    list.into_iter()
        .filter_map(|record| record.as_table().cloned())
        .collect()
}

/// The path in the sync folder of the label file `record` names, where it
/// is in it.
fn shared(record: &toml::Table, place: &Path) -> Option<String> {
    let path = crate::from_typed(record.get(PATH)?.as_str()?)?;
    crate::walk::relative(place, &path).filter(|path| !path.is_empty())
}

/// Give the settings what `want` says where they hold otherwise.
fn set(app: &App, place: &Path, want: &Local) -> anyhow::Result<()> {
    let Some(here) = local(app, place) else {
        return Ok(());
    };
    let mut keys: Vec<String> = Vec::new();
    let mut put = |key: &str, value: toml::Value| {
        if app.settings.spec(key).is_some() {
            app.settings.set(key, value);
            keys.push(key.to_owned());
        }
    };
    let texts = |list: &[String]| {
        let list = list.iter().map(|text| toml::Value::String(text.clone()));
        toml::Value::Array(list.collect())
    };
    if here.colors != want.colors {
        let colors = want.colors.iter();
        let colors = colors.map(|(tag, color)| (tag.clone(), toml::Value::String(color.clone())));
        put(TAG_COLOR_SETTING, toml::Value::Table(colors.collect()));
    }
    if here.pins != want.pins {
        put(TAG_PINNED_SETTING, texts(&want.pins));
    }
    if !alike(&here.single, &want.single) {
        put(TAG_EXCLUSIVE_SETTING, texts(&want.single));
    }
    if here.labels != want.labels {
        let list = relabelled(records(app), place, &want.labels);
        let list = list.into_iter().map(toml::Value::Table);
        put(TAG_LABELS_SETTING, toml::Value::Array(list.collect()));
    }
    if keys.is_empty() {
        return Ok(());
    }
    app.settings.save()?;
    app.plugins.settings_changed(&keys, app);
    app.wake();
    Ok(())
}

/// `records` with the label files below `place` made those of `want`, in
/// its order: where they were in the list, a new one after the last. The
/// others, which each machine keeps for itself, stay where they are.
fn relabelled(records: Vec<toml::Table>, place: &Path, want: &[String]) -> Vec<toml::Table> {
    let mut had: BTreeMap<String, toml::Table> = BTreeMap::new();
    for record in &records {
        if let Some(path) = shared(record, place) {
            had.insert(path, record.clone());
        }
    }
    let made = |path: &String| {
        had.get(path).cloned().unwrap_or_else(|| {
            let at: PathBuf = path
                .split('/')
                .fold(place.to_owned(), |at, name| at.join(name));
            let id = blake3::hash(path.as_bytes()).to_hex()[..16].to_owned();
            let at = at.to_string_lossy().into_owned();
            toml::Table::from_iter([
                ("id".to_owned(), toml::Value::String(id)),
                (PATH.to_owned(), toml::Value::String(at)),
            ])
        })
    };
    let mut left = want.iter().filter(|path| is_below(path)).map(made);
    let last = (records.iter()).rposition(|record| shared(record, place).is_some());
    let mut out = Vec::new();
    for (at, record) in records.into_iter().enumerate() {
        if shared(&record, place).is_none() {
            out.push(record);
        } else {
            out.extend(left.next());
        }
        if Some(at) == last {
            out.extend(left.by_ref());
        }
    }
    out.extend(left);
    out
}

/// Whether what another machine wrote names a file below the sync folder.
fn is_below(path: &str) -> bool {
    path.split('/').all(|name| {
        !matches!(name, "" | "." | "..") && !name.contains(['\\', ':']) && !name.contains('\0')
    })
}

/// Whether two lists hold the same tags, in any order.
fn alike(a: &[String], b: &[String]) -> bool {
    let set = |list: &[String]| {
        list.iter()
            .map(|t| file::folded(t))
            .collect::<BTreeSet<_>>()
    };
    set(a) == set(b)
}

/// `here` merged with what the machines say (`there`), against what was
/// last known (`base`): what every machine is told.
fn merge(base: &Tags, here: &Local, there: &Tags, at: u64, first: bool) -> Tags {
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    for name in here.pins.iter().chain(&here.single) {
        names.entry(file::folded(name)).or_insert(name.clone());
    }
    let holds = |list: &[String], key: &str| {
        list.iter()
            .any(|name| file::folded(name) == key)
            .then_some(())
    };
    let keys: BTreeSet<&String> = (here.colors.keys())
        .chain(names.keys())
        .chain(base.tags.keys())
        .chain(there.tags.keys())
        .collect();
    let mut told = Tags::default();
    let never = One::default();
    for key in keys {
        let (b, t) = (
            base.tags.get(key).unwrap_or(&never),
            there.tags.get(key).unwrap_or(&never),
        );
        let spelled = [&t.name, &b.name];
        let spelled = spelled.into_iter().find(|name| !name.is_empty());
        let one = One {
            name: spelled.or(names.get(key)).unwrap_or(key).clone(),
            color: settled(&b.color, here.colors.get(key).cloned(), &t.color, at, first),
            pinned: settled(&b.pinned, holds(&here.pins, key), &t.pinned, at, first),
            single: settled(&b.single, holds(&here.single, key), &t.single, at, first),
        };
        if one.color.at + one.pinned.at + one.single.at > 0 {
            told.tags.insert(key.clone(), one);
        }
    }
    let list = |list: &[String]| (!list.is_empty()).then(|| list.to_vec());
    told.order = settled(&base.order, list(&here.pins), &there.order, at, first);
    told.labels = settled(&base.labels, list(&here.labels), &there.labels, at, first);
    // The order of those pinned, those pinned elsewhere among them: said
    // so by every machine that knows as much.
    let pins = list(&told.local().pins);
    if pins != told.order.value {
        told.order = Stamped::changed(pins, 0, told.order.at);
    }
    told
}

/// One choice merged: the later of two changes, as a note's.
fn settled<T: Clone + Ord>(
    base: &Stamped<T>,
    here: Option<T>,
    there: &Stamped<T>,
    at: u64,
    first: bool,
) -> Stamped<T> {
    if here == base.value {
        return base.max(there).clone();
    }
    if there > base && (here == there.value || (first && there.value.is_some())) {
        return there.clone();
    }
    let mine = Stamped::changed(here, at, if first { there.at } else { base.at });
    mine.max(there.clone())
}

/// Sync the choices: the step that does it, `None` where all agree.
///
/// # Errors
/// The sync folder gone or not read.
pub(crate) fn one(
    app: &App,
    held: &Held,
    place: &Path,
    machine: &str,
    by_itself: bool,
) -> anyhow::Result<Option<Share>> {
    let on: bool = app.settings.get(TAGS).unwrap_or(true);
    let Some(here) = local(app, place).filter(|_| on) else {
        return Ok(None);
    };
    let (own, there) = said(place, machine)?;
    let known = held.bases.tags(place);
    let first = known.is_none();
    let mut known = known.unwrap_or_default();
    if first && let Some(own) = &own {
        // The cache was deleted: this machine's file says what it knew.
        known.tags.clone_from(own);
    }
    if by_itself && known.refused.as_ref() == Some(&(there.clone(), here.clone())) {
        return Ok(None);
    }
    let first = first && own.is_none();
    // Everything gone at once is a settings file lost or not read, no
    // choice made: given back, and told to nobody.
    if here.held() == 0 && known.tags.local().held() > 1 {
        known.tags = Tags::default();
    }
    let told = merge(&known.tags, &here, &there, now(), first);
    let want = told.local();
    // Nothing ever chosen here nor there makes no file.
    if told == known.tags && own.unwrap_or_default() == told && same(&want, &here) {
        return Ok(None);
    }
    Ok(Some(Share {
        place: place.to_owned(),
        machine: machine.to_owned(),
        known,
        there,
        told,
        was: here,
        want,
        held: Some(held.clone()),
    }))
}

/// `here` with what a sync gave (`given`, where `was` was) taken back:
/// what was chosen since stands.
fn undone(here: &Local, given: &Local, was: &Local) -> Local {
    let list = |here: &[String], given: &[String], was: &[String]| {
        if here == given {
            return was.to_vec();
        }
        let holds = |list: &[String], tag: &String| {
            let tag = file::folded(tag);
            list.iter().any(|one| file::folded(one) == tag)
        };
        let kept = (here.iter()).filter(|tag| holds(was, tag) || !holds(given, tag));
        let lost = (was.iter()).filter(|tag| !holds(given, tag) && !holds(here, tag));
        kept.chain(lost).cloned().collect()
    };
    let mut colors = here.colors.clone();
    for tag in given.colors.keys().chain(was.colors.keys()) {
        if here.colors.get(tag) == given.colors.get(tag) {
            match was.colors.get(tag) {
                Some(color) => colors.insert(tag.clone(), color.clone()),
                None => colors.remove(tag),
            };
        }
    }
    Local {
        colors,
        pins: list(&here.pins, &given.pins, &was.pins),
        single: list(&here.single, &given.single, &was.single),
        labels: list(&here.labels, &given.labels, &was.labels),
    }
}

fn same(a: &Local, b: &Local) -> bool {
    a.colors == b.colors && a.pins == b.pins && a.labels == b.labels && alike(&a.single, &b.single)
}

/// This machine's file, and the later of each choice over all of them.
fn said(place: &Path, machine: &str) -> anyhow::Result<(Option<Tags>, Tags)> {
    let own_name = own(place, machine);
    let (mut mine, mut all) = (None, Tags::default());
    let names = match std::fs::read_dir(place) {
        Ok(names) => names,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((None, all)),
        Err(error) => return Err(place::unread(place, &error)),
    };
    for path in names.flatten().map(|entry| entry.path()) {
        let is = path.file_name().and_then(|n| n.to_str());
        if !is.is_some_and(is_file) {
            continue;
        }
        // A link in this machine's file's place is none of Skwir's making.
        if path == own_name && place::is_link(&path) {
            continue;
        }
        let text = skwir_core::fs::file::read_regular(&path, 64 << 20)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok());
        anyhow::ensure!(
            path != own_name || !text.as_deref().is_some_and(is_later),
            place::later(&path)
        );
        // One not read, or a later version's, stops no other.
        let Some(tags) = text.and_then(|text| Tags::parse(&text)) else {
            continue;
        };
        if path == own_name {
            mine = Some(tags.clone());
        }
        all.take(tags);
    }
    Ok((mine, all))
}

/// Whether a file's `text` is a later version's: never written over.
fn is_later(text: &str) -> bool {
    let first = text.lines().next();
    first
        .and_then(|line| serde_json::from_str::<Row>(line).ok())
        .and_then(|row| row.version)
        .is_some_and(|version| version > file::VERSION)
}

/// Whether `name` is one of the machines' files of choices.
pub(crate) fn is_file(name: &str) -> bool {
    name.strip_prefix(NAME)
        .is_some_and(|rest| rest.starts_with('.') && rest.ends_with(place::EXTENSION))
}

/// This machine's file of them.
pub(crate) fn own(place: &Path, machine: &str) -> PathBuf {
    place.join(format!("{NAME}.{machine}{}", place::EXTENSION))
}

/// Give this machine what the others chose for tags, and tell them what
/// was chosen here.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Share {
    #[serde(with = "skwir_core::os_path")]
    pub place: PathBuf,
    pub machine: String,
    pub known: Known,
    pub there: Tags,
    pub told: Tags,
    pub was: Local,
    pub want: Local,
    #[serde(skip)]
    pub held: Option<Held>,
}

impl Share {
    /// Whether anything changes here.
    pub(crate) fn changes(&self) -> bool {
        !same(&self.want, &self.was)
    }

    /// Know and tell what was merged, the settings aside.
    pub(crate) fn tell(&self, held: &Held) -> anyhow::Result<()> {
        held.bases.know_tags(
            &self.place,
            &Known {
                tags: self.told.clone(),
                refused: None,
            },
        );
        let _turn = place::changing(&self.place);
        place::made(&self.place)?;
        let (own_said, mut all) = said(&self.place, &self.machine)?;
        all.take(self.told.clone());
        if own_said.as_ref() == Some(&all) {
            return Ok(());
        }
        let own = own(&self.place, &self.machine);
        place::replace(&own, &String::from(all)).map_err(|e| place::unwritten(&own, &e))
    }
}

impl skwir_core::op::Kind for Share {
    const KIND: &'static str = STEP;
}

impl skwir_core::op::Effect for Share {
    fn footprint(&self, _: &Volumes) -> Option<Footprint> {
        Some(crate::step::kept_in(&self.place))
    }
    fn describe(&self) -> Change {
        let words = if self.changes() {
            Tenses {
                will: words!(
                    notes_sync_tags_will = "give your tags the colors, pins and categories they have on your other machines",
                    note = "A step of a sync, in its review: settings of tags change here. Begins in lower case. Categories: those holding one tag at a time."
                ),
                did: words!(
                    notes_sync_tags_did = "gave your tags the colors, pins and categories they have on your other machines",
                    note =
                        "What a step of a sync did, said once its plan ran. Begins in lower case."
                ),
                already: None,
            }
        } else {
            Tenses {
                will: words!(
                    notes_sync_tags_tell_will =
                        "share your tags' colors, pins and categories with your other machines",
                    note = "A step of a sync, in its review: nothing changes here. Begins in lower case. Categories: those holding one tag at a time."
                ),
                did: words!(
                    notes_sync_tags_tell_did =
                        "shared your tags' colors, pins and categories with your other machines",
                    note =
                        "What a step of a sync did, said once its plan ran. Begins in lower case."
                ),
                already: None,
            }
        };
        Change::Metadata {
            path: own(&self.place, &self.machine),
            field: "notes-sync.tags".into(),
            words: Some(words),
        }
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        StepStatus::Pending { reversible: true }
    }
    fn apply(&self, _ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let held = crate::step::plugin(self.held.as_ref())?;
        let app = held.app()?;
        // Chosen otherwise since the review: merged again, nothing of it
        // lost.
        let mut share = self.clone();
        if let Some(here) = local(&app, &self.place).filter(|here| *here != self.was) {
            share = match one(&app, held, &self.place, &self.machine, false)? {
                Some(share) => share,
                // All agree by now, what this one was to say outdated.
                None => Share {
                    was: here.clone(),
                    want: here,
                    told: (held.bases.tags(&self.place)).map_or(share.told, |known| known.tags),
                    ..share
                },
            };
        }
        set(&app, &share.place, &share.want)?;
        share.tell(held)?;
        Ok(Some(Box::new(Unshare { again: share })))
    }
}

/// The inverse of [`Share`]: the settings here as they were, and kept so;
/// what the others were told stays told.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Unshare {
    pub again: Share,
}

pub(crate) const UNSHARE: &str = "unshare_tag_choices";

impl skwir_core::op::Kind for Unshare {
    const KIND: &'static str = UNSHARE;
}

impl skwir_core::op::Effect for Unshare {
    fn footprint(&self, _: &Volumes) -> Option<Footprint> {
        Some(crate::step::kept_in(&self.again.place))
    }
    fn describe(&self) -> Change {
        Change::Metadata {
            path: own(&self.again.place, &self.again.machine),
            field: "notes-sync.tags".into(),
            words: Some(Tenses {
                will: words!(
                    notes_sync_untags_will =
                        "give your tags back the colors, pins and categories they had here",
                    note = "A step undoing a sync. Begins in lower case."
                ),
                did: words!(
                    notes_sync_untags_did =
                        "gave your tags back the colors, pins and categories they had here",
                    note =
                        "What a step undoing a sync did, said once it ran. Begins in lower case."
                ),
                already: None,
            }),
        }
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        StepStatus::Pending { reversible: true }
    }
    fn apply(&self, _ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let share = &self.again;
        let held = crate::step::plugin(share.held.as_ref())?;
        let app = held.app()?;
        let back = match local(&app, &share.place) {
            Some(here) => undone(&here, &share.want, &share.was),
            None => share.was.clone(),
        };
        set(&app, &share.place, &back)?;
        if share.changes() {
            let mut there = share.there.clone();
            there.take(share.told.clone());
            let known = Known {
                tags: share.known.tags.clone(),
                refused: Some((there, back)),
            };
            held.bases.know_tags(&share.place, &known);
        }
        Ok(Some(Box::new(share.clone())))
    }
}
