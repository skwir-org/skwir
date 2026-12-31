//! The tags ready in the files' context menu (ADR-182): a row of dots, a
//! press each, over the Tags submenu. Those the user pinned, in their
//! order, then the seven a Mac has from the start; which of the two is one
//! setting, and there is no list of its own to keep.
//!
//! On a Mac the seven are written by the names the Finder shows them by
//! (`finder::names`), so they are its own tags, in its language. Anywhere
//! else they are written by the names a Mac gives them in English, with its
//! colors, whatever language Skwir speaks: one tag in every language, a
//! word Dolphin shows; and shown in the reader's language as any tag with a
//! label is (ADR-175, `labels::Followed`).
//!
//! A tag ready that the user already has is theirs: it is written as they
//! spell it ([`tags`], [`row`]).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::{Mutex, MutexGuard, RwLockReadGuard};
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Form, Invocation};
use skwir_core::entry::EntryId;
use skwir_core::metadata::{same_tag, tag_leaf};
use skwir_core::op::{Change, Follow};
use skwir_core::registry::{MenuItem, MenusOpen};
use skwir_core::scheduler::{Priority, on_window_thread};
use skwir_core::settings::SettingSpec;
use skwir_core::tag_labels::Labels;
use skwir_core::words;
use skwir_core::words::{Tag, Words};
use skwir_core::workspace::{Pane, PaneId, Selection};

use crate::browse::color_name;
use crate::folded;
use crate::vocabulary::Vocabulary;

/// Which tags are ready.
pub const SETTING: &str = "tags.ready";

/// A Mac's tags as it is first started, by their names in English, in its
/// order: what is written in files, but on a Mac ([`colors`]). Each is
/// named after its color, which it so wears
/// (`skwir_core::metadata::tag_color`) and is written in on a Mac
/// (`finder::from_notes`).
const COLORS: [&str; 7] = ["Red", "Orange", "Yellow", "Green", "Blue", "Purple", "Gray"];

/// The seven as they are written here: on a Mac, as its Finder shows them.
fn colors() -> [&'static str; 7] {
    match crate::finder::names() {
        Some(names) => COLORS.map(|color| {
            crate::finder::digit(&color.to_lowercase())
                .map_or(color, |digit| names[usize::from(digit) - 1].as_str())
        }),
        None => COLORS,
    }
}

/// The most tags in the row: as many dots as a menu of short words is wide.
/// The others are in the submenu, or a word away in the tag editor.
const MOST: usize = 10;

/// The most selected files a menu has read as it opens, of those their
/// listing does not know: a menu is no walk of a huge selection.
pub const READ: usize = 1000;

/// The most selected files counted as the menu asks, on the window's
/// thread: more (a selection of 100,000 is an ordinary one) are counted on
/// a worker, and the menu filled in.
pub const AT_HAND: usize = 5_000;

pub fn declare(app: &App) {
    app.settings.declare(
        SettingSpec::choice_words(
            SETTING,
            words!(
                tags_ready_title = "Tags in the files' menu",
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
                        note = "A choice of the setting Tags in the files' menu: the pinned tags, then those named after colors."
                    ),
                ),
                (
                    "pinned",
                    words!(
                        tags_ready_pinned = "Pinned tags",
                        note = "A choice of the setting Tags in the files' menu."
                    ),
                ),
                (
                    "colors",
                    words!(
                        tags_ready_colors = "Colors",
                        note = "A choice of the setting Tags in the files' menu: the tags Red, Orange, Yellow, Green, Blue, Purple and Gray."
                    ),
                ),
                (
                    "none",
                    words!(
                        tags_ready_none = "None",
                        note = "A choice of the setting Tags in the files' menu: no row of tags."
                    ),
                ),
            ],
        )
        .page(skwir_core::settings::page::NOTES)
        .section(skwir_core::settings::section::TAGS),
    );
}

/// The tags ready, in their order, each once, each as the user has it: a
/// color's by the spelling of the tag pinned, else of the one known, and by
/// its own name only where there is neither.
pub fn tags(app: &App, vocabulary: &Vocabulary) -> Vec<String> {
    let which = app.settings.get::<String>(SETTING).unwrap_or_default();
    let (pinned, named) = match which.as_str() {
        "none" => return Vec::new(),
        "pinned" => (true, false),
        "colors" => (false, true),
        _ => (true, true),
    };
    let pins = crate::sidebar::pinned(app);
    let mut tags = if pinned { pins.clone() } else { Vec::new() };
    if named {
        for color in colors() {
            if !tags.iter().any(|tag| same_tag(tag, color)) {
                let known = pins.iter().find(|pin| same_tag(pin, color)).cloned();
                tags.push(
                    known
                        .or_else(|| vocabulary.spelled(color))
                        .unwrap_or_else(|| color.to_owned()),
                );
            }
        }
    }
    tags.truncate(MOST);
    tags
}

/// A command for each tag pinned, and for each ready that a file has had,
/// toggling it on the selection: what the palette and the keyboard's lists
/// offer to bind to a key, no key given (`tags.toggle`'s forms, set again
/// as either changes). A color no file ever had is the menu's alone: seven
/// commands for tags the user may never want would crowd the list.
pub fn offer(app: &App, vocabulary: &Vocabulary) {
    let mut offered = crate::sidebar::pinned(app);
    for tag in tags(app, vocabulary) {
        if vocabulary.spelled(&tag).is_some() && !offered.iter().any(|t| same_tag(t, &tag)) {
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
                    note = "A way to run Toggle a tag, one per tag pinned, or ready in the files' menu and on a file, in F1's list of actions."
                ),
            )
        })
        .collect();
    app.commands.set_forms(crate::ID, "tags.toggle", forms);
}

/// What the seven are called in the language the window speaks, where it is
/// not their own name: none on a Mac, whose Finder says them by the names
/// they are written by.
pub fn said() -> Vec<(String, String)> {
    if crate::finder::names().is_some() {
        return Vec::new();
    }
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
#[derive(Clone, Debug, Default)]
pub struct Counted {
    /// Each tag, by the spelling of the first file selected that has it,
    /// with how many of the files known have it.
    pub tags: Vec<(String, usize)>,
    /// Where each is in `tags`: by every spelling met, and as tags are
    /// compared (`folded`). A selection of a whole library has thousands.
    spelled: HashMap<String, usize>,
    folded: HashMap<String, usize>,
    /// How many files are selected.
    pub files: usize,
    /// How many of them have their tags known.
    known: usize,
    /// Some are being read, or they are being counted: the menu is moved
    /// once they are.
    pub more: bool,
}

impl Counted {
    fn add<'a>(&mut self, tags: impl IntoIterator<Item = &'a str>) {
        self.known += 1;
        for tag in tags {
            let at = if let Some(at) = self.spelled.get(tag) {
                *at
            } else {
                let at = *self.folded.entry(folded(tag)).or_insert_with(|| {
                    self.tags.push((tag.to_owned(), 0));
                    self.tags.len() - 1
                });
                self.spelled.insert(tag.to_owned(), at);
                at
            };
            self.tags[at].1 += 1;
        }
    }

    /// Whether the files selected have a tag that `count` of those known
    /// have.
    pub fn has(&self, count: usize) -> Has {
        match count {
            0 if self.known < self.files => Has::Unknown,
            0 => Has::None,
            _ if count == self.files => Has::All,
            _ => Has::Some,
        }
    }

    /// `tag` as the files spell it, with how many of those known have it.
    fn of(&self, tag: &str) -> Option<(&str, usize)> {
        let (spelled, count) = &self.tags[*self.folded.get(&folded(tag))?];
        Some((spelled, *count))
    }
}

/// A selection: its listing and its revision.
type Selected = (u64, u64);

/// What the menu knows of a selected file's tags apart from its listing.
#[derive(Debug, PartialEq, Eq)]
enum Known {
    /// Being read: its listing had not, or a plan changed it since.
    Reading,
    Tags(Vec<String>),
    /// Asked and not found: nothing is known of it.
    Unreadable,
}

struct File {
    known: Known,
    /// When what is known was asked, or changed (`Unread::clock`): an
    /// answer to what was asked before says what was so before.
    as_of: u64,
}

/// What a menu open on a pane's selection knows of its files that their
/// listing does not say: any other is as its listing has it.
struct Held {
    of: Selected,
    selected: Arc<Selection>,
    files: HashMap<EntryId, File>,
    /// Those not known that the menu does not have read, being past the
    /// first [`READ`]: known once their listing reads them.
    unasked: HashSet<EntryId>,
    /// How many were asked for.
    asked: usize,
    reading: CancelToken,
    /// Counts what changes here of what is known.
    moves: u64,
    /// Of more than [`AT_HAND`], what a worker counted last, and of what.
    counted: Option<(Seen, Counted)>,
    /// A worker counts: one at a time, however much changes meanwhile (a
    /// listing reading its rows again).
    counting: bool,
}

/// What a count was made of: the listing's version, that of the folders
/// open in it, and what a menu knows besides ([`Held::moves`]).
type Seen = (u64, u64, u64);

impl Held {
    fn new(of: Selected, selected: Selection, reading: CancelToken) -> Self {
        Held {
            of,
            selected: Arc::new(selected),
            files: HashMap::new(),
            unasked: HashSet::new(),
            asked: 0,
            reading,
            moves: 0,
            counted: None,
            counting: false,
        }
    }

    /// The same listing's selection is `selected` now (a file renamed, one
    /// gone): what is known of those still selected stays.
    fn follow(&mut self, of: Selected, selected: Selection) {
        self.files.retain(|id, _| selected.contains(*id));
        self.unasked.clear();
        self.asked = 0;
        self.of = of;
        self.selected = Arc::new(selected);
        self.counted = None;
        self.counting = false;
    }
}

/// `ids`, files selected in `p`, added to `counted`: what their listing or
/// `held` knows of each. Of those neither knows, the first [`READ`] go to
/// `missing`, to be read, asked at `began`.
fn tally(
    p: &Pane,
    mut held: Option<&mut Held>,
    ids: impl Iterator<Item = EntryId>,
    began: u64,
    counted: &mut Counted,
    missing: &mut Vec<ToRead>,
) {
    for id in ids {
        if id.is_place() {
            continue;
        }
        counted.files += 1;
        if let Some(file) = held.as_ref().and_then(|held| held.files.get(&id)) {
            match &file.known {
                Known::Tags(tags) => counted.add(tags.iter().map(String::as_str)),
                Known::Reading => counted.more = true,
                Known::Unreadable => {}
            }
            continue;
        }
        let entry = p.entry(id);
        if let Some(listed) = entry.map(|e| &e.metadata).filter(|m| m.is_filled()) {
            if !listed.is_unread() {
                counted.add(crate::each_tag(listed));
            }
            continue;
        }
        let Some(held) = held.as_deref_mut() else {
            continue;
        };
        let asks = held.asked < READ;
        match asks.then(|| p.path_of(id)).flatten() {
            Some(path) => {
                held.asked += 1;
                let (known, as_of) = (Known::Reading, began);
                held.files.insert(id, File { known, as_of });
                missing.push((id, path, entry.is_some_and(skwir_core::Entry::is_dir)));
                counted.more = true;
            }
            None => {
                held.unasked.insert(id);
            }
        }
    }
}

/// A file to read: whose, where, and whether it is a folder.
type ToRead = (EntryId, PathBuf, bool);

/// The tags of the selected files their listing does not know (rows never
/// drawn; what a plan changed, until the listing reads it again): read on
/// workers and held while a menu that asked is open, which is then filled
/// in place (`MenuSource::revision`). Once none is, nothing is held and
/// nothing read.
#[derive(Clone)]
pub struct Unread {
    held: Arc<Mutex<HashMap<PaneId, Held>>>,
    /// Counts what is asked and what changes, to order them.
    clock: Arc<AtomicU64>,
    revision: Arc<AtomicU64>,
    menus: MenusOpen,
}

impl Default for Unread {
    fn default() -> Self {
        let held: Arc<Mutex<HashMap<PaneId, Held>>> = Arc::default();
        let menus = {
            let held = Arc::clone(&held);
            MenusOpen::new(move || let_go(&held))
        };
        Unread {
            held,
            clock: Arc::default(),
            revision: Arc::default(),
            menus,
        }
    }
}

fn let_go(held: &Mutex<HashMap<PaneId, Held>>) {
    for (_, held) in held.lock().drain() {
        held.reading.cancel();
    }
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

    /// The menus that ask for them.
    pub fn menus(&self) -> &MenusOpen {
        &self.menus
    }

    /// The plugin is switched off: nothing is held, nothing read.
    pub fn forget(&self) {
        let_go(&self.held);
    }

    /// The moment a read of files begins, or a change of them is told.
    pub fn now(&self) -> u64 {
        self.clock.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// The tags of the files selected in `pane`: what their listing knows
    /// of each, however many they are, and, for a menu open, what was read
    /// of the others, the first [`READ`] of them asked for now where they
    /// were not. A place selected (a tag's within the one shown) is no
    /// file; one that could not be read is not known, as it is to a lens.
    /// From memory, linear in the selection: of more than [`AT_HAND`], a
    /// menu is told what was counted last, and that more comes, while a
    /// worker counts them.
    pub fn count(&self, app: &App, pane: PaneId, lifetime: &CancelToken) -> Counted {
        let mut counted = Counted::default();
        let mut missing: Vec<ToRead> = Vec::new();
        let began = self.now();
        let mut reading = None;
        {
            let ws = app.workspace.read();
            let Some(p) = ws.pane(pane) else {
                return counted;
            };
            let of = (p.listing.id(), p.selection.revision());
            let mut all = self.held.lock();
            if on_window_thread() && self.menus.any() {
                match all.get_mut(&pane) {
                    Some(held) if held.of == of => {}
                    Some(held) if held.of.0 == of.0 => held.follow(of, p.selection.clone()),
                    _ => {
                        let new = Held::new(of, p.selection.clone(), lifetime.child());
                        if let Some(old) = all.insert(pane, new) {
                            old.reading.cancel();
                        }
                    }
                }
            }
            let mut held = all.get_mut(&pane).filter(|held| held.of == of);
            if on_window_thread()
                && p.selection.len() > AT_HAND
                && let Some(held) = held.as_deref_mut()
            {
                return self.counted_elsewhere(app, pane, p, held);
            }
            let ids = p.selection.iter();
            tally(
                p,
                held.as_deref_mut(),
                ids,
                began,
                &mut counted,
                &mut missing,
            );
            if let Some(held) = held {
                reading = Some(held.reading.clone());
            }
        }
        if let Some(reading) = reading.filter(|_| !missing.is_empty()) {
            self.read(app, pane, missing, began, reading);
        }
        counted
    }

    /// The count a worker made of `held`, `p`'s selection, where nothing
    /// changed since; else the last one, said to be on its way, and a
    /// worker counting anew.
    fn counted_elsewhere(&self, app: &App, pane: PaneId, p: &Pane, held: &mut Held) -> Counted {
        let seen = (p.listing.version(), p.tree_version(), held.moves);
        let last = match &held.counted {
            Some((of, counted)) if *of == seen => return counted.clone(),
            Some((_, counted)) => counted.clone(),
            None => Counted {
                files: p.selection.len(),
                ..Counted::default()
            },
        };
        if !held.counting {
            held.counting = true;
            let (this, weak, of) = (self.clone(), app.weak(), held.of);
            let (selected, token) = (Arc::clone(&held.selected), held.reading.clone());
            app.scheduler.spawn(
                Priority::Visible,
                "tags.ready.count",
                held.reading.clone(),
                move || this.count_in_slices(&weak, pane, of, seen, &selected, &token),
            );
        }
        Counted { more: true, ..last }
    }

    /// Count `selected`, the selection `of` of `pane`, a slice at a time,
    /// so the window waits for none of it, then have the menu ask again.
    fn count_in_slices(
        &self,
        app: &std::sync::Weak<App>,
        pane: PaneId,
        of: Selected,
        seen: Seen,
        selected: &Selection,
        token: &CancelToken,
    ) {
        let Some(app) = app.upgrade() else {
            return;
        };
        let _asks = Asks {
            revision: Arc::clone(&self.revision),
            app: app.weak(),
        };
        let began = self.now();
        let mut counted = Counted::default();
        let mut missing = Vec::new();
        let ids: Vec<EntryId> = selected.iter().collect();
        for ids in ids.chunks(AT_ONCE) {
            if token.is_cancelled() {
                return;
            }
            let ws = app.workspace.read();
            let mut held = self.held.lock();
            // Another selection's by now: the menu asks of that one, which
            // has those of these still in it as being read (`follow`).
            let (Some(p), Some(of_pane)) = (
                ws.pane(pane),
                held.get_mut(&pane).filter(|held| held.of == of),
            ) else {
                break;
            };
            let ids = ids.iter().copied();
            tally(p, Some(of_pane), ids, began, &mut counted, &mut missing);
            // Handed to the window where it waits, not taken again before
            // it: it waits for one slice.
            MutexGuard::unlock_fair(held);
            RwLockReadGuard::unlock_fair(ws);
        }
        if let Some(held) = self.held.lock().get_mut(&pane).filter(|held| held.of == of) {
            // The menu asks again now, and has it counted again where
            // something changed meanwhile (`seen`).
            held.counted = Some((seen, counted));
            held.counting = false;
        }
        if !missing.is_empty() {
            self.read(&app, pane, missing, began, token.clone());
        }
    }

    /// A plan changed files (`Executor::observe`): those of a menu open it
    /// reached are read again where they now are, whatever their listing
    /// says until it reads them too. The others, and what is being read,
    /// stay.
    pub fn changed(&self, app: &App, changes: &[Change]) {
        let menus: Vec<(PaneId, Arc<Selection>)> = {
            let held = self.held.lock();
            held.iter()
                .map(|(pane, held)| (*pane, Arc::clone(&held.selected)))
                .collect()
        };
        if menus.is_empty() {
            return;
        }
        let began = self.now();
        let follow = Follow::new(changes);
        // What a plan put in a file's place, or moved there, where its
        // listing may have followed it already.
        let put: HashSet<&Path> = changes
            .iter()
            .filter_map(|change| match change {
                Change::Copy { to, .. }
                | Change::Create { path: to, .. }
                | Change::Rename { to, .. }
                | Change::Move { to, .. } => Some(to.as_path()),
                Change::Restore { path } => Some(path.as_path()),
                _ => None,
            })
            .collect();
        for (pane, selected) in menus {
            let ids: Vec<EntryId> = selected.iter().filter(|id| !id.is_place()).collect();
            // Where each reached is now; `None`, nowhere.
            let mut reached: Vec<(EntryId, Option<PathBuf>, bool)> = Vec::new();
            for ids in ids.chunks(AT_ONCE) {
                // A slice at a time: the window waits for none of it.
                let there: Vec<ToRead> = {
                    let ws = app.workspace.read();
                    let Some(p) = ws.pane(pane) else { break };
                    ids.iter()
                        .filter_map(|id| Some((*id, p.path_of(*id)?, p.entry(*id)?.is_dir())))
                        .collect()
                };
                for (id, path, folder) in there {
                    let through = follow.through(&path);
                    match through.at {
                        Some(at)
                            if through.moved || through.changed || put.contains(at.as_path()) =>
                        {
                            reached.push((id, Some(at), folder));
                        }
                        Some(_) => {}
                        None => reached.push((id, None, folder)),
                    }
                }
            }
            let mut files = Vec::new();
            let reading = {
                let mut held = self.held.lock();
                let Some(held) = held.get_mut(&pane) else {
                    continue;
                };
                held.moves += 1;
                for (id, at, folder) in reached {
                    if !held.selected.contains(id) {
                        continue;
                    }
                    held.unasked.remove(&id);
                    let known = match at {
                        Some(at) => {
                            files.push((id, at, folder));
                            Known::Reading
                        }
                        None => Known::Unreadable,
                    };
                    let as_of = began;
                    held.files.insert(id, File { known, as_of });
                }
                held.reading.clone()
            };
            if !files.is_empty() {
                self.read(app, pane, files, began, reading);
            }
        }
    }

    /// The listing's provider read files, begun at `began`: of those a menu
    /// open is about, what it found is so, before their listing says it.
    /// The menu asks again once every file not known is, or where one
    /// known was read anew.
    pub fn learned<'a>(
        &self,
        began: u64,
        read: &(impl Iterator<Item = (EntryId, &'a [String])> + Clone),
    ) {
        let mut moved = false;
        for held in self.held.lock().values_mut() {
            for (id, tags) in read.clone() {
                if !held.selected.contains(id) {
                    continue;
                }
                let known = Known::Tags(tags.to_vec());
                if let Some(file) = held.files.get_mut(&id) {
                    if file.as_of > began {
                        continue;
                    }
                    // What it is being read for moves the menu.
                    moved |= file.known != Known::Reading && file.known != known;
                } else if held.unasked.remove(&id) {
                    moved |= held.unasked.is_empty();
                } else {
                    moved = true;
                }
                let as_of = began;
                held.files.insert(id, File { known, as_of });
                held.moves += 1;
            }
        }
        // The listing told of it wakes the window.
        if moved {
            self.revision.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// Read the tags of `files` of `pane`'s selection in their lanes, a
    /// folder's in batches as a listing reads them (`NoteStores::read`),
    /// asked at `began`, then have the menu ask again.
    fn read(&self, app: &App, pane: PaneId, files: Vec<ToRead>, began: u64, reading: CancelToken) {
        let asks = Arc::new(Asks {
            revision: Arc::clone(&self.revision),
            app: app.weak(),
        });
        let (this, weak, scheduler) = (self.clone(), app.weak(), app.scheduler.clone());
        app.scheduler.split_reading(
            files,
            |(_, path, _)| (path.as_path(), None),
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
                        let Some(read) = tags_in(&weak, files, &token) else {
                            return;
                        };
                        let mut held = this.held.lock();
                        // Another listing's by now, or no menu's.
                        if token.is_cancelled() {
                            return;
                        }
                        let Some(held) = held.get_mut(&pane) else {
                            return;
                        };
                        held.moves += 1;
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

/// The files read, or looked for among a selection, at a time.
const AT_ONCE: usize = 512;

/// The tags of `files`, those of a folder read together; `None` once
/// `token` is cancelled, looked at between batches.
fn tags_in(
    app: &std::sync::Weak<App>,
    files: Vec<ToRead>,
    token: &CancelToken,
) -> Option<Vec<(EntryId, Known)>> {
    let mut read = Vec::with_capacity(files.len());
    let mut folders: HashMap<PathBuf, Vec<ToRead>> = HashMap::new();
    for file in files {
        match file.1.parent() {
            Some(folder) => folders.entry(folder.to_owned()).or_default().push(file),
            None => read.push((file.0, Known::Unreadable)),
        }
    }
    for (folder, files) in folders {
        for files in files.chunks(AT_ONCE) {
            if token.is_cancelled() {
                return None;
            }
            let app = app.upgrade()?;
            let named: Vec<skwir_core::notes::Named<'_>> = files
                .iter()
                .map(|(id, path, dir)| (path.file_name().unwrap_or_default(), Some(*id), *dir))
                .collect();
            let notes = app.notes.read(&folder, &named, &app.notes.policy(), None);
            read.extend(files.iter().zip(notes).map(|((id, path, _), read)| {
                // A file gone, or in a folder that may not be looked in,
                // has no tags known: not none.
                let there = read.attributes == skwir_core::notes::Attributes::Listed
                    || std::fs::symlink_metadata(path).is_ok();
                let known = if there {
                    Known::Tags(read.notes.tag_names())
                } else {
                    Known::Unreadable
                };
                (*id, known)
            }));
        }
    }
    Some(read)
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
/// the submenu. The two are one check, however each is spelled when.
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
    .colored(color)
    .same_as(format!("tags.toggle {}", folded(tag)));
    has.on(item)
}

/// The row: a dot for each of `tags`, those ready, as the files selected
/// spell it where one has it. `beside`: the tags the submenu shows.
pub fn row(
    app: &App,
    vocabulary: &Vocabulary,
    tags: &[String],
    counted: &Counted,
    beside: &[&str],
    pane: PaneId,
) -> Vec<MenuItem> {
    let colors = crate::sidebar::Colors::of(app);
    let (all, counts): (Vec<&str>, Vec<usize>) = tags
        .iter()
        .map(|tag| counted.of(tag).unwrap_or((tag, 0)))
        .unzip();
    let named = || {
        words!(
            tags_ready_row = "Tags",
            note = "What a screen reader calls the row of dots in the files' menu, each a tag given or taken with one press."
        )
    };
    names(&all, beside)
        .into_iter()
        .zip(all.iter().zip(counts))
        .map(|(name, (tag, count))| {
            item(
                name,
                tag,
                counted.has(count),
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
