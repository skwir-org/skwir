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

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Form, Invocation};
use skwir_core::entry::EntryId;
use skwir_core::metadata::{same_tag, tag_leaf};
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

/// A selection: its pane, its listing and its revision.
type Selected = (PaneId, u64, u64);

/// What was read of a selection for its menu.
#[derive(Default)]
struct Held {
    of: Option<Selected>,
    tags: HashMap<EntryId, Vec<String>>,
    reading: CancelToken,
}

/// The tags of the selected files their listing has not read (rows never
/// drawn): read on a worker as a menu asks, held for that selection alone,
/// the menu then filled in place (`MenuSource::revision`).
#[derive(Clone, Default)]
pub struct Unread {
    held: Arc<Mutex<Held>>,
    revision: Arc<AtomicU64>,
}

impl Unread {
    /// What the menu's source is moved by.
    pub fn revision(&self) -> &Arc<AtomicU64> {
        &self.revision
    }

    /// What was read is no longer so: a file's tags were edited, or the
    /// plugin is switched off.
    pub fn forget(&self) {
        let held = std::mem::take(&mut *self.held.lock());
        held.reading.cancel();
    }

    /// The tags of the files selected in `pane`: what their listing knows
    /// of the first [`READ`], and what was read of the others among them,
    /// asked for now where it was not. A place selected (a tag's within the
    /// one shown) is no file. From memory.
    pub fn count(&self, app: &App, pane: PaneId, lifetime: &CancelToken) -> Counted {
        let mut counted = Counted::default();
        let mut missing = Vec::new();
        let selected: Selected;
        {
            let ws = app.workspace.read();
            let Some(p) = ws.pane(pane) else {
                return counted;
            };
            selected = (pane, p.listing.id(), p.selection.revision());
            let held = self.held.lock();
            let mut places = 0;
            for id in p.selection.iter().take(READ) {
                if id.is_place() {
                    places += 1;
                    continue;
                }
                if let Some(e) = p.entry(id).filter(|e| e.metadata.is_filled()) {
                    counted.add(crate::tags_of(&e.metadata).unwrap_or_default());
                } else if let Some(tags) = held.tags.get(&id).filter(|_| held.of == Some(selected))
                {
                    counted.add(tags.iter().cloned());
                } else if let Some(path) = p.path_of(id) {
                    missing.push((id, path));
                }
            }
            counted.files = p.selection.len() - places;
        }
        if !missing.is_empty() && on_window_thread() {
            self.read(app, selected, missing, lifetime);
        }
        counted
    }

    /// Read the tags of `missing` in their lanes, then have the menu ask
    /// again; not twice for one selection.
    fn read(
        &self,
        app: &App,
        selected: Selected,
        missing: Vec<(EntryId, std::path::PathBuf)>,
        lifetime: &CancelToken,
    ) {
        let reading = lifetime.child();
        {
            let mut held = self.held.lock();
            if held.of == Some(selected) {
                return;
            }
            let before = std::mem::replace(
                &mut *held,
                Held {
                    of: Some(selected),
                    tags: HashMap::new(),
                    reading: reading.clone(),
                },
            );
            before.reading.cancel();
        }
        let (this, weak, scheduler) = (self.clone(), app.weak(), app.scheduler.clone());
        let token = reading.clone();
        app.scheduler.split_reading(
            missing,
            |(_, path)| (path.as_path(), None),
            token,
            move |lane, files| {
                let (this, weak, token) = (this.clone(), weak.clone(), reading.clone());
                scheduler.spawn_in(
                    lane,
                    Priority::Visible,
                    "tags.ready",
                    reading.clone(),
                    move || {
                        let mut read = Vec::with_capacity(files.len());
                        for (id, path) in files {
                            if token.is_cancelled() {
                                return;
                            }
                            let Some(app) = weak.upgrade() else { return };
                            read.push((id, crate::notes_of(&app, &path).tag_names()));
                        }
                        {
                            let mut held = this.held.lock();
                            // Another selection's, or edited since.
                            if token.is_cancelled() {
                                return;
                            }
                            held.tags.extend(read);
                        }
                        this.revision.fetch_add(1, Ordering::AcqRel);
                        if let Some(app) = weak.upgrade() {
                            app.wake();
                        }
                    },
                );
            },
        );
    }
}

/// The name an item says a tag by, among `all` of its row or its submenu:
/// its own, unless another's is the same in another category; by its label
/// (ADR-175), its own name beside it where two would read the same.
pub fn names<'a>(all: &'a [&'a str]) -> impl Iterator<Item = Words> + 'a {
    let drawn = skwir_core::tag_labels::drawn_among(all);
    all.iter().zip(drawn).map(move |(tag, drawn)| {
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

/// The row: a dot for each tag ready.
pub fn row(app: &App, vocabulary: &Vocabulary, counted: &Counted, pane: PaneId) -> Vec<MenuItem> {
    let tags = tags(app);
    let colors = crate::sidebar::Colors::of(app);
    let all: Vec<&str> = tags.iter().map(String::as_str).collect();
    let named = || {
        words!(
            tags_ready_row = "Tags",
            note = "What a screen reader calls the row of dots in the files' menu, each a tag given or taken with one press."
        )
    };
    names(&all)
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
