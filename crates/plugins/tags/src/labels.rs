//! The user's dictionaries of tags (ADR-175): the files that say what a tag
//! is called in their language, read into the one table everything that
//! draws a tag asks (`skwir_core::tag_labels`). Each is read whole on a
//! worker, in its server's lane where it is on one, and again when it
//! changes; those of this machine changed together are shown together. One
//! that cannot be read is said, and keeps the labels it had, as the others
//! keep theirs. With none listed, nothing is read, watched or kept.
//!
//! After them come the seven tags named after colors, which Skwir calls in
//! the window's language itself (`ready`, ADR-182).
//!
//! Two formats, told apart by what the file holds:
//! - JSON: one object of `"tag": "translation"`, or a list of records;
//! - CSV: a tag and its translation on each line, or, under a first line
//!   naming its columns, any others beside them.
//!
//! A record or a column names the tag `tag` or `name`, and what it is
//! called `translation`, `label` or `description`. Columns are never
//! guessed: a file with others and no such line is refused.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

use parking_lot::Mutex;
use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::fs::reach::{Met, Reads};
use skwir_core::scheduler::{Lane, Priority};
use skwir_core::settings::{RecordField, SettingSpec};
use skwir_core::tag_labels::{self, Dictionaries, Labels, Showing};
use skwir_core::words;
use skwir_core::words::Words;

use crate::location::Places;

/// The dictionaries, records of one path each, in the order they are asked;
/// empty for none.
pub const FILES_SETTING: &str = skwir_core::metadata::TAG_LABELS_SETTING;
const PATH_FIELD: &str = "path";
/// How a tag that has a label is shown.
pub const SHOWN_SETTING: &str = "tags.shown";

/// What changes how tags are shown: the two above, and the language, which
/// the tags named after colors are shown in (`ready::said`).
pub const SETTINGS: [&str; 3] = [
    FILES_SETTING,
    SHOWN_SETTING,
    skwir_core::locale::LANGUAGE_KEY,
];

/// The largest file read: twice the largest community dictionary met
/// (Danbooru's tags in Chinese, 16 MB of JSON).
const FILE_LIMIT: u64 = 32 * 1024 * 1024;
/// The most all of them are together.
const TOGETHER_LIMIT: u64 = 2 * FILE_LIMIT;
/// How long the file is left to settle once it changes.
const SETTLE: Duration = Duration::from_millis(300);

/// The columns, and a record's fields, a tag is under.
const TAG_COLUMNS: [&str; 2] = ["tag", "name"];
/// Those its translation is under, the first there taken.
const LABEL_COLUMNS: [&str; 3] = ["translation", "label", "description"];

pub fn declare(app: &App) {
    use skwir_core::settings::{page, section};
    app.settings.declare(
        SettingSpec::records(
            FILES_SETTING,
            words!(
                tags_labels_title = "Tag translations",
                note = "A setting's title: the files saying what tags are called in the user's language."
            ),
            (
                words!(
                    tags_labels_description = "Files that give tags a name in your language: “blue_hair” can be shown as “蓝发”."
                ),
                words!(
                    tags_labels_description_more = "Each is a CSV file with a tag and its translation on each line, or a JSON one. Of a tag several have, the first file in the list names it: drag them to change their order. Your files keep their tags as they are.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            words!(
                tags_labels_add = "Add File…",
                note = "The button adding a file of tag translations to the settings' list of them: it opens the system's file chooser."
            ),
            vec![
                RecordField::text(
                    PATH_FIELD,
                    words!(
                        tags_labels_file = "File",
                        note = "The field of the form editing a file of tag translations in the settings: its path."
                    ),
                    Words::default(),
                    Words::default(),
                )
                .required(),
            ],
        )
        .adding_files(PATH_FIELD)
        .page(page::NOTES)
        .section(section::TAGS),
    );
    app.settings.declare(
        SettingSpec::choice_words(
            SHOWN_SETTING,
            words!(
                tags_shown_title = "Translated tags",
                note = "A setting's title: how the tags that have a translation are shown."
            ),
            (
                words!(
                    tags_shown_description = "How the tags that have a translation are shown."
                ),
                words!(
                    tags_shown_description_more = "Where there is no room for both, the translation is shown alone. Typing either one finds the tag.",
                    note = "What a setting's description says after its first sentence, in its tooltip. Either one: the translation or the tag."
                ),
            ),
            "label",
            vec![
                (
                    "label",
                    words!(
                        tags_shown_label = "Translation",
                        note = "A choice of the setting Translated tags: the translation alone."
                    ),
                ),
                (
                    "both",
                    words!(
                        tags_shown_both = "Translation and tag",
                        note = "A choice of the setting Translated tags: the translation, then the tag as written in files."
                    ),
                ),
                (
                    "tag",
                    words!(
                        tags_shown_tag = "Tag",
                        note = "A choice of the setting Translated tags: the tag as written in files."
                    ),
                ),
            ],
        )
        .page(page::NOTES)
        .section(section::TAGS),
    );
}

/// How the setting asks for them to be shown.
fn showing(app: &App) -> Showing {
    match app
        .settings
        .get::<String>(SHOWN_SETTING)
        .unwrap_or_default()
        .as_str()
    {
        "both" => Showing::Both,
        "tag" => Showing::Tag,
        _ => Showing::Label,
    }
}

/// The files the setting lists, in its order, each once.
fn listed(app: &App) -> Vec<PathBuf> {
    let list = app.settings.get::<toml::Value>(FILES_SETTING);
    let mut paths: Vec<PathBuf> = Vec::new();
    for record in list.iter().filter_map(toml::Value::as_array).flatten() {
        let path = record
            .get(PATH_FIELD)
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(|path| from_home(Path::new(path)));
        // A handful of files.
        if let Some(path) = path.filter(|path| !paths.contains(path)) {
            paths.push(path);
        }
    }
    paths
}

/// `path` as a setting names it: `~`, and what names no place it starts
/// from, from the home folder.
fn from_home(path: &Path) -> PathBuf {
    match skwir_core::os_path::home() {
        Some(home) => home.join(path.strip_prefix("~").unwrap_or(path)),
        None => path.to_path_buf(),
    }
}

/// One dictionary of the list.
struct File {
    path: PathBuf,
    /// The read under way, cancelled by the next one: of two, the one begun
    /// later stands.
    reading: Option<CancelToken>,
    /// It is read in this machine's own lane, as the others so: what they
    /// come to is shown at once, when the last is read. One on a server is
    /// shown as it is read, so that a server that stopped answering holds
    /// no other's labels.
    together: bool,
    /// The last read that worked, and how many bytes the file was.
    labels: Option<(Arc<Labels>, u64)>,
    /// How many bytes it was when it was left out, those before it leaving
    /// it no room ([`TOGETHER_LIMIT`]): read again once they do.
    left_out: Option<u64>,
    /// Why it has none, or not the last ones, as it was said: said again
    /// only once it is another reason, or worked meanwhile.
    failed: Option<String>,
}

/// A folder holding some of them, followed.
struct Folder {
    path: PathBuf,
    /// Cancelled once no file of the list is in it.
    chosen: CancelToken,
    watcher: Option<skwir_core::fs::Settled>,
}

#[derive(Default)]
struct State {
    /// In the order of the list.
    files: Vec<File>,
    folders: Vec<Folder>,
    /// What was read is not shown yet.
    unshown: bool,
    /// What the tags named after colors are called (`ready::said`), as
    /// shown.
    colors: Vec<(String, String)>,
    /// The places that list tags, listed again as what tags are called
    /// changes: a tag's place carries its label.
    places: Option<Weak<Places>>,
}

/// A file and why it is not used, to say once the lock is let go of.
type Failure = (PathBuf, Words);

impl State {
    /// Show tags by what was read, as the setting asks. Of files that are
    /// too much together, those past the bound are left out, the first ones
    /// kept: which, to be said. And those left out before that there is
    /// room for now, to read again: one that grew meanwhile is left out by
    /// its new size, so none is read for ever.
    fn show(&mut self, app: &App) -> (Vec<Failure>, Vec<PathBuf>) {
        let mut left = TOGETHER_LIMIT;
        let mut used = Vec::new();
        let mut failures = Vec::new();
        let mut again = Vec::new();
        for file in &mut self.files {
            let Some(size) = file
                .labels
                .as_ref()
                .map(|(_, size)| *size)
                .or(file.left_out)
            else {
                continue;
            };
            if let Some(rest) = left.checked_sub(size) {
                left = rest;
                match &file.labels {
                    Some((labels, _)) => used.push(Arc::clone(labels)),
                    None if file.reading.is_none() => again.push(file.path.clone()),
                    None => {}
                }
            } else if file.labels.take().is_some() {
                file.left_out = Some(size);
                failures.extend(file.fail(words!(
                    tags_labels_too_much = "with those before it in the list, it is too large",
                    note = "Why a file of tag translations is not used, after a colon: all of them together are larger than what is read."
                )));
            }
        }
        self.unshown = false;
        let labels = Dictionaries::new(used).shipped(crate::ready::labels(&self.colors));
        tag_labels::install(labels, showing(app));
        (failures, again)
    }
}

impl File {
    /// Why it is not used, unless it was said already.
    fn fail(&mut self, why: Words) -> Option<Failure> {
        let said = why.english();
        if self.failed.as_ref() == Some(&said) {
            return None;
        }
        self.failed = Some(said);
        Some((self.path.clone(), why))
    }
}

/// What the plugin holds of the dictionaries, for its life.
#[derive(Clone, Default)]
pub struct Followed(Arc<Mutex<State>>);

impl Followed {
    /// The places to list again as the dictionaries change.
    pub fn lists(&self, places: &Arc<Places>) {
        self.0.lock().places = Some(Arc::downgrade(places));
    }

    /// Read the files the settings list, if any, and follow them, and show
    /// the tags named after colors in the window's language: as the plugin
    /// starts, and as a setting of [`SETTINGS`] changes. A file kept in the
    /// list keeps its labels, and is read again only where it has none.
    pub fn follow(&self, app: &App, lifetime: &CancelToken) {
        let paths = listed(app);
        let mut state = self.0.lock();
        let colors = crate::ready::said();
        let renamed = state.colors != colors;
        let none = paths.is_empty() && state.files.is_empty();
        if none && !renamed && colors.is_empty() {
            return;
        }
        state.colors = colors;
        let same = state.files.iter().map(|file| &file.path).eq(&paths);
        // Something is shown already, or is now.
        let had = none || renamed || state.files.iter().any(|file| file.labels.is_some());
        if !same {
            let mut before = std::mem::take(&mut state.files);
            state.files = paths
                .into_iter()
                .map(|path| match before.iter().position(|f| f.path == path) {
                    Some(at) => before.swap_remove(at),
                    None => File {
                        path,
                        reading: None,
                        together: false,
                        labels: None,
                        left_out: None,
                        failed: None,
                    },
                })
                .collect();
            for file in before {
                file.reading.inspect(CancelToken::cancel);
            }
        }
        // Dropped once the lock is let go of: their threads may ask for it.
        let gone = if same {
            Vec::new()
        } else {
            state.keep_folders(lifetime)
        };
        // Another order, one taken off, or another way to show them: at
        // once, of what was read. What there is room for again is read
        // below, with what was not read yet.
        let failures = if had { state.show(app).0 } else { Vec::new() };
        drop(state);
        drop(gone);
        if had {
            self.tell(app, failures);
        }
        if !same {
            // The lane of each asks the disk: off the window's thread.
            let (this, weak) = (self.clone(), app.weak());
            app.scheduler.spawn(
                Priority::Normal,
                "tags.labels",
                lifetime.child(),
                move || {
                    if let Some(app) = weak.upgrade() {
                        this.begin(&app);
                    }
                },
            );
        }
    }

    /// Follow the folders not followed yet, then read the files not read:
    /// in that order, so that a change between the two is told. Those of a
    /// lane in one job of it. On a worker.
    fn begin(&self, app: &App) {
        let folders: Vec<(PathBuf, CancelToken)> = self
            .0
            .lock()
            .folders
            .iter()
            .map(|folder| (folder.path.clone(), folder.chosen.clone()))
            .collect();
        let met = Met::default();
        let mut lanes: Vec<(Lane, Vec<(PathBuf, CancelToken)>)> = Vec::new();
        for folder in folders {
            let lane = Reads::path(&folder.0).lane_in(&met);
            match lanes.iter_mut().find(|(known, _)| *known == lane) {
                Some((_, of)) => of.push(folder),
                None => lanes.push((lane, vec![folder])),
            }
        }
        for (lane, folders) in lanes {
            let (this, weak) = (self.clone(), app.weak());
            app.scheduler.spawn_reading(
                Reads::Lane(lane),
                Priority::Normal,
                "tags.labels",
                CancelToken::default(),
                move || {
                    for (path, chosen) in &folders {
                        this.watch(&weak, path, chosen);
                    }
                    if let Some(app) = weak.upgrade() {
                        this.read(&app, |file| {
                            file.labels.is_none()
                                && file.reading.is_none()
                                && folders
                                    .iter()
                                    .any(|(path, _)| file.path.parent() == Some(path))
                        });
                    }
                },
            );
        }
    }

    /// Follow `folder`, unless it is already or no longer to be.
    fn watch(&self, app: &Weak<App>, folder: &Path, chosen: &CancelToken) {
        let followed = |state: &State| {
            state
                .folders
                .iter()
                .any(|f| f.path == folder && f.watcher.is_some())
        };
        if chosen.is_cancelled() || followed(&self.0.lock()) {
            return;
        }
        // Its folder is watched, as an editor puts another file in a file's
        // place. The names that changed: none where what did is not told.
        let changed: Arc<Mutex<HashSet<OsString>>> = Arc::default();
        let (state, app, token) = (Arc::downgrade(&self.0), app.clone(), chosen.clone());
        let (at, heard) = (folder.to_path_buf(), Arc::clone(&changed));
        let named = {
            let state = state.clone();
            move |path: &Path| {
                let (Some(name), Some(state)) = (path.file_name(), state.upgrade()) else {
                    return false;
                };
                let ours = state
                    .lock()
                    .files
                    .iter()
                    .any(|file| file.path.file_name() == Some(name));
                if ours {
                    heard.lock().insert(name.to_owned());
                }
                ours
            }
        };
        let watcher =
            skwir_core::fs::Settled::start("skwir-tag-labels", SETTLE, named, move || {
                let (Some(app), Some(state)) = (app.upgrade(), state.upgrade()) else {
                    return false;
                };
                if token.is_cancelled() {
                    return false;
                }
                let told = std::mem::take(&mut *changed.lock());
                Followed(state).read(&app, |file| {
                    file.path.parent() == Some(&at)
                        && (told.is_empty()
                            || file.path.file_name().is_some_and(|n| told.contains(n)))
                });
                true
            });
        // Where it cannot be followed (it is not there), the files are read
        // as they are now.
        let Some(mut watcher) = watcher else {
            return;
        };
        if !watcher.watch(folder) {
            return;
        }
        let mut state = self.0.lock();
        let ours = (!chosen.is_cancelled())
            .then(|| {
                state
                    .folders
                    .iter_mut()
                    .find(|f| f.path == folder && f.watcher.is_none())
            })
            .flatten();
        if let Some(ours) = ours {
            ours.watcher = Some(watcher);
        } else {
            // Its thread may be asking for the lock.
            drop(state);
            drop(watcher);
        }
    }

    /// Read those of the files that `wanted` says, each in its lane. Not on
    /// the window's thread.
    fn read(&self, app: &App, wanted: impl Fn(&File) -> bool) {
        let met = Met::default();
        // Asked of the disk without the lock.
        let paths: Vec<PathBuf> = {
            let state = self.0.lock();
            let wanted = state.files.iter().filter(|file| wanted(file));
            wanted.map(|file| file.path.clone()).collect()
        };
        let lanes: Vec<(PathBuf, Lane)> = paths
            .into_iter()
            .map(|path| {
                let lane = Reads::path(&path).lane_in(&met);
                (path, lane)
            })
            .collect();
        // All marked before any is read: the last one read shows them.
        let mut jobs = Vec::new();
        {
            let mut state = self.0.lock();
            for (path, lane) in lanes {
                let Some(file) = state.files.iter_mut().find(|file| file.path == path) else {
                    continue;
                };
                let reading = CancelToken::default();
                if let Some(before) = file.reading.replace(reading.clone()) {
                    before.cancel();
                }
                file.together = lane.is_shared();
                jobs.push((path, lane, reading));
            }
        }
        for (path, lane, reading) in jobs {
            let (this, weak, token) = (self.clone(), app.weak(), reading.clone());
            app.scheduler.spawn_reading(
                Reads::Lane(lane),
                Priority::Normal,
                "tags.labels",
                token,
                move || {
                    let read = read(&path);
                    if let Some(app) = weak.upgrade() {
                        this.take(&app, &path, &reading, read);
                    }
                },
            );
        }
    }

    /// What reading `path` gave: shown once no other of this machine is
    /// being read; or said, where it failed, what was read before kept.
    fn take(
        &self,
        app: &App,
        path: &Path,
        reading: &CancelToken,
        read: Result<(Labels, u64), Words>,
    ) {
        let mut state = self.0.lock();
        // Read again since, or taken off the list.
        if reading.is_cancelled() {
            return;
        }
        let Some(file) = state.files.iter_mut().find(|file| file.path == path) else {
            return;
        };
        file.reading = None;
        let together = file.together;
        let mut failures = Vec::new();
        match read {
            Ok((labels, size)) => {
                file.failed = None;
                file.left_out = None;
                file.labels = Some((Arc::new(labels), size));
                state.unshown = true;
            }
            Err(why) => {
                failures.extend(file.fail(why));
                // The room kept for it is the others' again.
                if file.left_out.take().is_some() {
                    state.unshown = true;
                }
            }
        }
        let others = together
            && state
                .files
                .iter()
                .any(|file| file.together && file.reading.is_some());
        let shown = state.unshown && !others;
        let mut again = Vec::new();
        if shown {
            let (left_out, fitting) = state.show(app);
            failures.extend(left_out);
            again = fitting;
        }
        drop(state);
        if !again.is_empty() {
            self.read(app, |file| again.contains(&file.path));
        }
        if shown || !failures.is_empty() {
            self.tell(app, failures);
        }
    }

    /// Tell every window that what tags are called changed, and say each
    /// file that is not used, and why.
    fn tell(&self, app: &App, failures: Vec<Failure>) {
        let places = self.0.lock().places.as_ref().and_then(Weak::upgrade);
        if let Some(places) = places {
            places.touch();
        }
        for (path, why) in failures {
            app.notify_about_setting(
                NotifyLevel::Error,
                words!(
                    tags_labels_not_read =
                        "The tag translations in { $path } were not read: { $why }",
                    path = path.as_path(),
                    why = why,
                    note = "why: the reason, a sentence's end in lower case."
                ),
                FILES_SETTING,
            );
        }
        app.wake();
    }

    /// Show every tag as it is again, and follow nothing.
    pub fn close(&self) {
        let held = {
            let mut state = self.0.lock();
            tag_labels::install(Dictionaries::default(), Showing::default());
            std::mem::take(&mut *state)
        };
        for file in &held.files {
            file.reading.as_ref().inspect(|token| token.cancel());
        }
        for folder in &held.folders {
            folder.chosen.cancel();
        }
        // Their threads may be asking for the lock, let go of above.
        drop(held);
    }
}

impl State {
    /// Keep the folders the files are in, adding those not there yet: those
    /// no file is in any more, to drop once the lock is let go of.
    fn keep_folders(&mut self, lifetime: &CancelToken) -> Vec<Folder> {
        let mut before = std::mem::take(&mut self.folders);
        for path in self.files.iter().filter_map(|file| file.path.parent()) {
            if self.folders.iter().any(|folder| folder.path == path) {
                continue;
            }
            let folder = match before.iter().position(|folder| folder.path == path) {
                Some(at) => before.swap_remove(at),
                None => Folder {
                    path: path.to_path_buf(),
                    chosen: lifetime.child(),
                    watcher: None,
                },
            };
            self.folders.push(folder);
        }
        for folder in &before {
            folder.chosen.cancel();
        }
        before
    }
}

/// The dictionary at `path`, or why there is none. Blocking.
fn read(path: &Path) -> Result<(Labels, u64), Words> {
    let bytes = skwir_core::fs::file::read_regular(path, FILE_LIMIT)
        .map_err(|error| Words::of_error(error.into()))?;
    Ok((parse(&bytes)?, bytes.len() as u64))
}

fn unnamed() -> Words {
    words!(
        tags_labels_no_columns = "it names no “tag” and “translation”",
        note = "Why a JSON file of tag translations was not read, after a colon: its records have no fields of these names. Keep tag and translation as they are: they are what the file must hold."
    )
}

/// What `bytes` say each tag is called.
fn parse(bytes: &[u8]) -> Result<Labels, Words> {
    let text = std::str::from_utf8(bytes).map_err(|_| {
        words!(
            tags_labels_not_utf8 = "its text is not in UTF-8",
            note = "Why a file of tag translations was not read, after a colon."
        )
    })?;
    // As a spreadsheet begins a file it saves.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let pairs = match text.trim_start().as_bytes().first() {
        Some(b'{') => object(text)?,
        Some(b'[') => records(text)?,
        _ => table(text)?,
    };
    Ok(Labels::new(pairs))
}

type Pairs = Vec<(String, String)>;

#[allow(clippy::needless_pass_by_value)] // `map_err` hands it over.
fn not_json(error: serde_json::Error) -> Words {
    words!(
        tags_labels_not_json = "its JSON cannot be read at line { $line }",
        line = error.line(),
        note = "Why a file of tag translations was not read, after a colon."
    )
}

/// `{"blue_hair": "蓝发"}`; a tag with no translation yet may be `null`.
fn object(text: &str) -> Result<Pairs, Words> {
    let read: std::collections::BTreeMap<String, Option<String>> =
        serde_json::from_str(text).map_err(not_json)?;
    Ok(read
        .into_iter()
        .filter_map(|(tag, label)| Some((tag, label?)))
        .collect())
}

/// `[{"name": "blue_hair", "description": "蓝发"}]`, whatever else each
/// record holds.
fn records(text: &str) -> Result<Pairs, Words> {
    #[derive(serde::Deserialize)]
    struct Record {
        #[serde(default)]
        tag: Option<String>,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        translation: Option<String>,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        description: Option<String>,
    }
    let read: Vec<Record> = serde_json::from_str(text).map_err(not_json)?;
    let any = !read.is_empty();
    let pairs: Pairs = read
        .into_iter()
        .filter_map(|r| {
            Some((
                r.tag.or(r.name)?,
                r.translation.or(r.label).or(r.description)?,
            ))
        })
        .collect();
    if any && pairs.is_empty() {
        return Err(unnamed());
    }
    Ok(pairs)
}

/// `blue_hair,蓝发` on each line, or the columns the first line names.
fn table(text: &str) -> Result<Pairs, Words> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let mut columns: Option<(usize, usize)> = None;
    let mut pairs = Vec::new();
    for (at, record) in reader.records().enumerate() {
        let record = record.map_err(|error| Words::of_error(error.into()))?;
        if at == 0 {
            let named = |names: &[&str]| {
                names
                    .iter()
                    .find_map(|name| record.iter().position(|c| c.eq_ignore_ascii_case(name)))
            };
            columns = named(&TAG_COLUMNS).zip(named(&LABEL_COLUMNS));
            if columns.is_some() {
                continue;
            }
        }
        let (tag, label) = match columns {
            // A line cut short has no translation.
            Some(columns) => columns,
            None if record.len() == 2 => (0, 1),
            None => {
                return Err(words!(
                    tags_labels_columns = "line { $line } has { $count ->
                            [one] { $count } column
                           *[other] { $count } columns
                        }, not a tag and its translation, and no first line names the columns “tag” and “translation”",
                    line = record.position().map_or(0, csv::Position::line),
                    count = record.len(),
                    note = "Why a CSV file of tag translations was not read, after a colon. Keep the quoted tag and translation as they are: they are what the file must hold."
                ));
            }
        };
        if let (Some(tag), Some(label)) = (record.get(tag), record.get(label)) {
            pairs.push((tag.to_owned(), label.to_owned()));
        }
    }
    Ok(pairs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn why(bytes: &[u8]) -> String {
        parse(bytes).unwrap_err().english()
    }

    /// Every form of a dictionary that names what it holds is read alike.
    #[test]
    fn a_dictionary_is_read_in_each_of_its_forms() {
        let forms: [&str; 7] = [
            "blue_hair,蓝发\nsmile,\"笑, 微笑\"\n",
            // As a spreadsheet saves one.
            "\u{feff}blue_hair,蓝发\r\nsmile,\"笑, 微笑\"\r\n",
            "Tag,Translation\nblue_hair,蓝发\nsmile,\"笑, 微笑\"\n",
            "name,category,count,description\nblue_hair,0,900,蓝发\nsmile,0,5,\"笑, 微笑\"\nshort\n",
            r#"{"blue_hair": "蓝发", "smile": "笑, 微笑", "later": null}"#,
            r#" [{"name": "blue_hair", "description": "蓝发", "count": 900},
                {"name": "smile", "description": "笑, 微笑"}, {"name": "later"}]"#,
            r#"[{"tag": "blue_hair", "translation": "蓝发", "description": "x"},
                {"tag": "smile", "label": "笑, 微笑"}]"#,
        ];
        for text in forms {
            let labels =
                parse(text.as_bytes()).unwrap_or_else(|e| panic!("{text}: {}", e.english()));
            assert_eq!(labels.get("blue hair"), Some("蓝发"), "{text}");
            assert_eq!(labels.get("smile"), Some("笑, 微笑"), "{text}");
            assert_eq!(labels.len(), 2, "{text}");
        }
        assert!(parse(b"").unwrap().is_empty(), "nothing yet is no fault");
    }

    /// Danbooru's own export (`tag,category,count,aliases`) names no
    /// column: read as pairs, it would call every tag "0". It is refused,
    /// its line said, as is a line that is no pair further down.
    #[test]
    fn columns_are_never_guessed() {
        assert!(
            why(b"1girl,0,4225150,\"sole_female,1girls\"\n").starts_with("line 1 has 4 columns")
        );
        assert!(why(b"a,b\nc,d\ne,f,g\n").starts_with("line 3 has 3 columns"));
        assert!(why(b"blue_hair\n").starts_with("line 1 has 1 column,"));
        assert_eq!(
            why(br#"[{"id": 1, "text": "x"}]"#),
            "it names no “tag” and “translation”"
        );
    }

    /// Files too large together: those past the bound are left out and said
    /// once, the first ones of the list kept.
    #[test]
    fn dictionaries_too_large_together_leave_the_last_out() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let file = |name: &str, size: u64| File {
            path: name.into(),
            reading: None,
            together: true,
            labels: Some((
                Arc::new(Labels::new([(name.to_owned(), "x".to_owned())])),
                size,
            )),
            left_out: None,
            failed: None,
        };
        let mut state = State {
            files: vec![file("a", FILE_LIMIT), file("b", FILE_LIMIT), file("c", 1)],
            ..State::default()
        };
        let (failures, again) = state.show(&app);
        assert_eq!((failures.len(), again.len()), (1, 0));
        assert_eq!(failures[0].0, Path::new("c"));
        assert!(tag_labels::label("b").is_some());
        assert!(tag_labels::label("c").is_none());
        assert_eq!(state.show(&app), (Vec::new(), Vec::new()), "said once");
    }

    /// One left out is read again once those before it leave it room, and
    /// no other; one that cannot be read any more gives its room back.
    #[test]
    fn a_dictionary_left_out_is_read_again_once_there_is_room() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let path = |name: &str| tmp.path().join(name);
        let labels = || Labels::new([("first".to_owned(), "x".to_owned())]);
        let file = |name: &str, held: Option<u64>, left_out: Option<u64>| File {
            path: path(name),
            reading: None,
            together: true,
            labels: held.map(|size| (Arc::new(labels()), size)),
            left_out,
            failed: None,
        };
        std::fs::write(path("c"), "third,trois").unwrap();
        // `b` is gone: its room is `c`'s once that is known.
        let followed = Followed::default();
        followed.0.lock().files = vec![
            file("a", Some(FILE_LIMIT), None),
            file("b", None, Some(FILE_LIMIT + 1)),
            file("c", None, Some(FILE_LIMIT + 1)),
            file("d", None, None),
        ];
        let begun = |name: &str| {
            let token = CancelToken::default();
            let mut state = followed.0.lock();
            let file = state.files.iter_mut().find(|f| f.path == path(name));
            file.unwrap().reading = Some(token.clone());
            token
        };
        // Still too large: nothing is read.
        followed.take(&app, &path("a"), &begun("a"), Ok((labels(), FILE_LIMIT)));
        assert!(followed.0.lock().files.iter().all(|f| f.reading.is_none()));
        followed.take(&app, &path("a"), &begun("a"), Ok((labels(), 1)));
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while tag_labels::label("third").is_none() {
            assert!(std::time::Instant::now() < end, "never read again");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let state = followed.0.lock();
        assert!(state.files[1].failed.is_some(), "it was read, and is gone");
        assert!(state.files[3].failed.is_none(), "one not left out is not");
        assert!(state.files.iter().all(|f| f.left_out.is_none()));
    }

    /// What is no text in UTF-8, or no JSON of these forms, says why.
    #[test]
    fn a_file_that_is_no_dictionary_says_why() {
        // 蓝发 in GB18030.
        assert_eq!(
            why(b"blue_hair,\xC0\xB6\xB7\xA2\n"),
            "its text is not in UTF-8"
        );
        assert_eq!(
            why(b"{\"a\": \"b\",\n\"c\": 3}"),
            "its JSON cannot be read at line 2"
        );
    }
}
