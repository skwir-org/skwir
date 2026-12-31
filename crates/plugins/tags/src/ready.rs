//! The tags ready in the files' context menu (ADR-182): a row of dots, a
//! press each, over the Tags submenu. Those the user pinned, in their
//! order, then the seven a Mac has from the start; which of the two is one
//! setting, and there is no list of its own to keep.
//!
//! The seven are stored by the names a Mac gives them in English, with its
//! colors, whatever language Skwir speaks: one tag in every language, the
//! Finder's own in English, a word Dolphin shows. They are shown in the
//! reader's language as any tag with a label is (ADR-175,
//! `labels::Followed`).

use std::collections::hash_map::Entry::{Occupied, Vacant};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Form, Invocation};
use skwir_core::entry::EntryId;
use skwir_core::metadata::{same_tag, tag_leaf};
use skwir_core::op::{Change, Follow};
use skwir_core::registry::MenuItem;
use skwir_core::scheduler::{Priority, on_window_thread};
use skwir_core::settings::SettingSpec;
use skwir_core::tag_labels::Labels;
use skwir_core::words;
use skwir_core::words::{Tag, Words};
use skwir_core::workspace::PaneId;

use crate::browse::color_name;
use crate::vocabulary::Vocabulary;

/// Which tags are ready.
pub const SETTING: &str = "tags.ready";

/// A Mac's tags as it is first started, by their names in English, in its
/// order: what is written in files. Each is named after its color, which it
/// so wears (`skwir_core::metadata::tag_color`) and is written in on a Mac
/// (`finder::from_notes`).
const COLORS: [&str; 7] = ["Red", "Orange", "Yellow", "Green", "Blue", "Purple", "Gray"];

/// The most tags in the row: as many dots as a menu of short words is wide.
/// The others are in the submenu, or a word away in the tag editor.
const MOST: usize = 10;

/// The most selected files whose tags the menu asks: what their listing
/// knows, so a menu is no walk of a huge selection.
pub const READ: usize = 1000;

pub fn declare(app: &App) {
    app.settings.declare(
        SettingSpec::choice_words(
            SETTING,
            words!(
                tags_ready_title = "Tags ready in the menu",
                note = "A setting's title: which tags the files' menu offers as a row of dots, one press each."
            ),
            (
                words!(
                    tags_ready_description = "The tags the files' menu offers as a row of dots, one press each."
                ),
                words!(
                    tags_ready_description_more = "The pinned tags are those of the sidebar, in their order and their colors: pin a tag to have it here. At most { $most } are shown.",
                    most = MOST,
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            "both",
            vec![
                (
                    "both",
                    words!(
                        tags_ready_both = "Pinned tags and colors",
                        note = "A choice of the setting Tags ready in the menu: the pinned tags, then those named after colors."
                    ),
                ),
                (
                    "pinned",
                    words!(
                        tags_ready_pinned = "Pinned tags",
                        note = "A choice of the setting Tags ready in the menu."
                    ),
                ),
                (
                    "colors",
                    words!(
                        tags_ready_colors = "Colors",
                        note = "A choice of the setting Tags ready in the menu: the tags Red, Orange, Yellow, Green, Blue, Purple and Gray."
                    ),
                ),
                (
                    "none",
                    words!(
                        tags_ready_none = "None",
                        note = "A choice of the setting Tags ready in the menu: no row of tags."
                    ),
                ),
            ],
        )
        .page(skwir_core::settings::page::NOTES)
        .section(skwir_core::settings::section::TAGS),
    );
}

/// The tags ready, in their order, each once.
pub fn tags(app: &App) -> Vec<String> {
    let which = app.settings.get::<String>(SETTING).unwrap_or_default();
    let (pinned, colors) = match which.as_str() {
        "none" => return Vec::new(),
        "pinned" => (true, false),
        "colors" => (false, true),
        _ => (true, true),
    };
    let mut tags = if pinned {
        crate::sidebar::pinned(app)
    } else {
        Vec::new()
    };
    if colors {
        for color in COLORS {
            if !tags.iter().any(|tag| same_tag(tag, color)) {
                tags.push(color.to_owned());
            }
        }
    }
    tags.truncate(MOST);
    tags
}

/// A command for each tag pinned or ready, toggling it on the selection:
/// what the palette and the keyboard's lists offer to bind to a key, no key
/// given (`tags.toggle`'s forms, set again as either changes).
pub fn offer(app: &App) {
    let mut offered = crate::sidebar::pinned(app);
    for tag in tags(app) {
        if !offered.iter().any(|t| same_tag(t, &tag)) {
            offered.push(tag);
        }
    }
    let forms = offered
        .iter()
        .map(|tag| {
            Form::new(
                serde_json::json!({ "tag": tag }),
                words!(
                    tags_toggle_form = "Toggle tag { $tag }",
                    tag = Tag::quoted(tag.as_str()).in_full(),
                    note = "A way to run Toggle a tag, one per tag pinned or ready in the files' menu, in F1's list of actions."
                ),
            )
        })
        .collect();
    app.commands.set_forms(crate::ID, "tags.toggle", forms);
}

/// What the seven are called in the language the window speaks, where it is
/// not their own name.
pub fn said() -> Vec<(String, String)> {
    COLORS
        .iter()
        .map(|tag| (*tag, color_name(&tag.to_lowercase()).say_plain()))
        .filter(|(tag, said)| !same_tag(tag, said))
        .map(|(tag, said)| ((*tag).to_owned(), said))
        .collect()
}

/// [`said`], as the table that draws tags asks it.
pub fn labels(said: &[(String, String)]) -> Arc<Labels> {
    Arc::new(Labels::new(said.iter().cloned()))
}

/// Whether the files of a selection have a tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Has {
    All,
    Some,
    None,
    /// None of those whose tags are known, and some are not known.
    Unknown,
}

impl Has {
    /// `item` in the state this is, with what pressing it does: a tag they
    /// do not all have is given to them all.
    pub fn on(self, item: MenuItem) -> MenuItem {
        match self {
            Has::All => item.checked(true),
            Has::Some => item.partly(),
            Has::None => item.checked(false),
            Has::Unknown => item.unknown(),
        }
    }
}

/// The tags of the files selected in a pane, as far as they are known.
#[derive(Debug, Default)]
pub struct Counted {
    /// Each tag, with how many of the files known have it.
    pub tags: Vec<(String, usize)>,
    /// How many files are selected.
    pub files: usize,
    /// How many of them have their tags known.
    known: usize,
}

impl Counted {
    fn add(&mut self, tags: impl IntoIterator<Item = String>) {
        self.known += 1;
        for tag in tags {
            match self.tags.iter_mut().find(|(t, _)| same_tag(t, &tag)) {
                Some((_, count)) => *count += 1,
                None => self.tags.push((tag, 1)),
            }
        }
    }

    /// Whether `files` files of them have `tag`, `count` of those known.
    pub fn has(&self, count: usize) -> Has {
        match count {
            0 if self.known < self.files => Has::Unknown,
            0 => Has::None,
            _ if count == self.files => Has::All,
            _ => Has::Some,
        }
    }

    fn of(&self, tag: &str) -> Has {
        let count = self.tags.iter().find(|(t, _)| same_tag(t, tag));
        self.has(count.map_or(0, |(_, count)| *count))
    }
}

/// A selection: its listing and its revision.
type Selected = (u64, u64);

/// What the menu knows of a selected file's tags.
enum Known {
    /// What its listing says.
    Listed,
    /// Being read: its listing had not, or a plan changed it since.
    Reading,
    Tags(Vec<String>),
    /// Asked and not found: nothing is known of it.
    Unreadable,
}

/// A selected file, as its menu knows it.
struct File {
    path: PathBuf,
    known: Known,
    /// When what is known was asked, or changed (`Unread::clock`): an
    /// answer to what was asked before says what was so before.
    as_of: u64,
}

/// The files of a pane's selection, for its menu.
struct Held {
    of: Selected,
    files: HashMap<EntryId, File>,
    reading: CancelToken,
}

/// The tags of the selected files their listing does not know (rows never
/// drawn; what a plan changed, until the listing reads it again): read on
/// a worker, held for each pane while its selection is the same, the menu
/// then filled in place (`MenuSource::revision`).
#[derive(Clone, Default)]
pub struct Unread {
    held: Arc<Mutex<HashMap<PaneId, Held>>>,
    /// Counts what is asked and what changes, to order them.
    clock: Arc<AtomicU64>,
    revision: Arc<AtomicU64>,
}

/// Has the menus open ask again once every lane's share was read, so none
/// shows half of an answer on its way.
struct Asks {
    revision: Arc<AtomicU64>,
    app: std::sync::Weak<App>,
}

impl Drop for Asks {
    fn drop(&mut self) {
        self.revision.fetch_add(1, Ordering::AcqRel);
        if let Some(app) = self.app.upgrade() {
            app.wake();
        }
    }
}

impl Unread {
    /// What the menu's source is moved by.
    pub fn revision(&self) -> &Arc<AtomicU64> {
        &self.revision
    }

    /// The plugin is switched off: nothing is held, nothing read.
    pub fn forget(&self) {
        for (_, held) in self.held.lock().drain() {
            held.reading.cancel();
        }
    }

    /// The moment a read of files begins, or a change of them is told.
    pub fn now(&self) -> u64 {
        self.clock.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// The tags of the files selected in `pane`: what their listing knows
    /// of the first [`READ`], and what was read of the others among them,
    /// asked for now where it was not. A place selected (a tag's within the
    /// one shown) is no file; one that could not be read is not known, as
    /// it is to a lens. From memory.
    pub fn count(&self, app: &App, pane: PaneId, lifetime: &CancelToken) -> Counted {
        let mut counted = Counted::default();
        let mut missing = Vec::new();
        let began = self.now();
        let mut reading = None;
        {
            let ws = app.workspace.read();
            let Some(p) = ws.pane(pane) else {
                return counted;
            };
            let of = (p.listing.id(), p.selection.revision());
            let mut held = self.held.lock();
            held.retain(|pane, held| {
                let there = ws.pane(*pane).is_some();
                if !there {
                    held.reading.cancel();
                }
                there
            });
            // Another selection's files are let go, but for what a plan
            // changed of those in this one too: their listing may not have
            // read it yet.
            let mut before = HashMap::new();
            if on_window_thread() && held.get(&pane).is_none_or(|held| held.of != of) {
                let new = Held {
                    of,
                    files: HashMap::new(),
                    reading: lifetime.child(),
                };
                if let Some(old) = held.insert(pane, new) {
                    old.reading.cancel();
                    if old.of.0 == of.0 {
                        before = old.files;
                    }
                }
            }
            let mut held = held.get_mut(&pane).filter(|held| held.of == of);
            let mut places = 0;
            for id in p.selection.iter().take(READ) {
                if id.is_place() {
                    places += 1;
                    continue;
                }
                let listed = p.entry(id).map(|e| &e.metadata).filter(|m| m.is_filled());
                let file = match held.as_deref_mut() {
                    Some(held) => match held.files.entry(id) {
                        Occupied(file) => Some(file.into_mut()),
                        Vacant(room) => p.path_of(id).map(|path| {
                            let known = match before.remove(&id).map(|file| file.known) {
                                _ if listed.is_none() => Known::Reading,
                                Some(known) => known,
                                None => Known::Listed,
                            };
                            // One being read was so for the other selection.
                            if matches!(known, Known::Reading) {
                                missing.push((id, path.clone()));
                            }
                            room.insert(File {
                                path,
                                known,
                                as_of: began,
                            })
                        }),
                    },
                    None => None,
                };
                match file.map_or(&Known::Listed, |file| &file.known) {
                    Known::Tags(tags) => counted.add(tags.iter().cloned()),
                    Known::Reading | Known::Unreadable => {}
                    Known::Listed => {
                        if let Some(listed) = listed.filter(|m| !m.is_unread()) {
                            counted.add(crate::tags_of(listed).unwrap_or_default());
                        }
                    }
                }
            }
            if let Some(held) = held {
                reading = Some(held.reading.clone());
            }
            counted.files = p.selection.len() - places;
        }
        if let Some(reading) = reading.filter(|_| !missing.is_empty()) {
            self.read(app, pane, missing, began, reading);
        }
        counted
    }

    /// A plan changed files (`Executor::observe`): those held it reached
    /// are read again where they now are, whatever their listing says until
    /// it reads them too. The others, and what is being read, stay.
    pub fn changed(&self, app: &App, changes: &[Change]) {
        let began = self.now();
        let mut again = Vec::new();
        {
            let mut held = self.held.lock();
            if held.is_empty() {
                return;
            }
            let follow = Follow::new(changes);
            // What a plan put in a file's place.
            let put: HashSet<&Path> = changes
                .iter()
                .filter_map(|change| match change {
                    Change::Copy { to, .. } | Change::Create { path: to, .. } => Some(to.as_path()),
                    Change::Restore { path } => Some(path.as_path()),
                    _ => None,
                })
                .collect();
            for (pane, held) in held.iter_mut() {
                let mut files = Vec::new();
                for (id, file) in &mut held.files {
                    let through = follow.through(&file.path);
                    let Some(at) = through.at else {
                        file.known = Known::Unreadable;
                        file.as_of = began;
                        continue;
                    };
                    if through.moved || through.changed || put.contains(at.as_path()) {
                        files.push((*id, at.clone()));
                        file.path = at;
                        file.known = Known::Reading;
                        file.as_of = began;
                    }
                }
                if !files.is_empty() {
                    again.push((*pane, files, held.reading.clone()));
                }
            }
        }
        for (pane, files, reading) in again {
            self.read(app, pane, files, began, reading);
        }
    }

    /// The listing's provider read files, begun at `began`: what is held
    /// of them apart from their listing is what it found.
    pub fn learned<'a>(
        &self,
        began: u64,
        read: &(impl Iterator<Item = (EntryId, &'a [String])> + Clone),
    ) {
        for held in self.held.lock().values_mut() {
            for (id, tags) in read.clone() {
                if let Some(file) = held.files.get_mut(&id)
                    && !matches!(file.known, Known::Listed)
                    && file.as_of <= began
                {
                    file.known = Known::Tags(tags.to_vec());
                    file.as_of = began;
                }
            }
        }
    }

    /// Read the tags of `files` of `pane`'s selection in their lanes, asked
    /// at `began`, then have the menu ask again.
    fn read(
        &self,
        app: &App,
        pane: PaneId,
        files: Vec<(EntryId, PathBuf)>,
        began: u64,
        reading: CancelToken,
    ) {
        let asks = Arc::new(Asks {
            revision: Arc::clone(&self.revision),
            app: app.weak(),
        });
        let (this, weak, scheduler) = (self.clone(), app.weak(), app.scheduler.clone());
        app.scheduler.split_reading(
            files,
            |(_, path)| (path.as_path(), None),
            reading.clone(),
            move |lane, files| {
                let (this, weak, token) = (this.clone(), weak.clone(), reading.clone());
                let asks = Arc::clone(&asks);
                scheduler.spawn_in(
                    lane,
                    Priority::Visible,
                    "tags.ready",
                    reading.clone(),
                    move || {
                        let _asks = asks;
                        let mut read = Vec::with_capacity(files.len());
                        for (id, path) in files {
                            if token.is_cancelled() {
                                return;
                            }
                            let Some(app) = weak.upgrade() else { return };
                            // A file gone, or in a folder that may not be
                            // looked in, has no tags known: not none.
                            let known = match std::fs::symlink_metadata(&path) {
                                Ok(_) => Known::Tags(crate::notes_of(&app, &path).tag_names()),
                                Err(_) => Known::Unreadable,
                            };
                            read.push((id, known));
                        }
                        let mut held = this.held.lock();
                        // Another selection's.
                        if token.is_cancelled() {
                            return;
                        }
                        let Some(held) = held.get_mut(&pane) else {
                            return;
                        };
                        for (id, known) in read {
                            if let Some(file) = held.files.get_mut(&id)
                                && file.as_of <= began
                            {
                                file.known = known;
                                file.as_of = began;
                            }
                        }
                    },
                );
            },
        );
    }
}

/// The name an item says each of `tags` by, those of a row or a submenu,
/// `beside` the others the menu shows: its own, unless another's is the
/// same in another category; by its label (ADR-175), its own name beside
/// it where two would read the same (a `Rouge` of the files' own by the
/// `Red` ready, which French says so).
pub fn names(tags: &[&str], beside: &[&str]) -> Vec<Words> {
    let mut all = tags.to_vec();
    for tag in beside {
        if !all.iter().any(|t| same_tag(t, tag)) {
            all.push(tag);
        }
    }
    let drawn = skwir_core::tag_labels::drawn_among(&all);
    tags.iter()
        .zip(drawn)
        .map(|(tag, drawn)| {
            let leaf = tag_leaf(tag);
            let alike = all
                .iter()
                .any(|t| !same_tag(t, tag) && same_tag(tag_leaf(t), leaf));
            let name = if alike {
                Words::tag_in_full(*tag)
            } else {
                Words::tag(*tag)
            };
            if drawn.beside.is_some() {
                name.beside_its_tag()
            } else {
                name
            }
        })
        .collect()
}

/// The item that gives `tag` to the files selected in `pane`, or takes it
/// from them all where they all have it: a dot of the row, or a check of
/// the submenu, which run the same and so show the same.
pub fn item(name: Words, tag: &str, has: Has, order: i32, pane: PaneId, color: &str) -> MenuItem {
    let item = MenuItem::new(
        "context",
        name,
        "",
        order,
        Invocation::with_args(
            "tags.toggle",
            &serde_json::json!({ "tag": tag, "pane": pane, "on": has != Has::All }),
        ),
    )
    .colored(color);
    has.on(item)
}

/// The row: a dot for each of `tags`, those ready.
pub fn row(
    app: &App,
    vocabulary: &Vocabulary,
    tags: &[String],
    counted: &Counted,
    pane: PaneId,
) -> Vec<MenuItem> {
    let colors = crate::sidebar::Colors::of(app);
    let all: Vec<&str> = tags.iter().map(String::as_str).collect();
    let beside: Vec<&str> = counted.tags.iter().map(|(tag, _)| tag.as_str()).collect();
    let named = || {
        words!(
            tags_ready_row = "Tags",
            note = "What a screen reader calls the row of dots in the files' menu, each a tag given or taken with one press."
        )
    };
    names(&all, &beside)
        .into_iter()
        .zip(&all)
        .map(|(name, tag)| {
            item(
                name,
                tag,
                counted.of(tag),
                ORDER,
                pane,
                &colors.of_tag(vocabulary, tag),
            )
            .in_row("tags.ready", named())
        })
        .collect()
}

/// Over the Tags submenu, whose first item is ordered after it (501).
const ORDER: i32 = 500;
