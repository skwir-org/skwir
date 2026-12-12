//! skwir plugin: trash. The desktop's trash as a place, `trash:`: what
//! every trash of the user's holds (`skwir_platform::trash`: the home
//! trash and the volumes'), each file under the name it had, with the
//! folder it came from and when it was put there. Its files are restored
//! (`trash.restore`: the core's `Restore` of that very item) or deleted for
//! good (Delete, Empty Trash: the core's `Delete`, which takes the
//! `.trashinfo` along, once the shell has asked); files dropped on it, or
//! on its place in the sidebar, are put there. The trashes are read on a
//! worker, and again when one changes (a watch on each `info` folder, a
//! Mac's trash itself, and the plans skwir applies), so the listings open
//! and the place's icon follow: what they hold by its files alone
//! (`read_held`), and only while a listing shows them each item's record,
//! those new since (the name it had, where from, when).
//!
//! A Mac's trash keeps no record (ADR-165): where an item came from is
//! Skwir's mark or Finder's record, and one with neither is listed but
//! not restored, which says why. The system lets a program list it only
//! with Full Disk Access: refused, the trash says so, its way out opening
//! that page of System Settings (`trash.allow`). Emptying it, the items
//! locked are asked of, and what only an administrator may remove
//! (another user's folders, locks the user may not clear) stays, for
//! Finder to remove.
//!
//! A trashed folder stays in the trash when opened (`trash:` and its
//! path, a trail of `Trash › old project › sub`): its files are restored
//! alone (the core's `RestorePart`, making its folders again) or deleted
//! for good, and files dropped or pasted there are put in the trash, as on
//! the Trash itself.

use skwir_core::words;
use skwir_core::words::Words;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

use crossbeam_channel::Receiver;
use parking_lot::Mutex;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, NoArgs, Outcome, Topic};
use skwir_core::entry::{Entry, EntryId, keys};
use skwir_core::fs::stat::stat_path;
use skwir_core::location::{
    Crumb, EmptyState, EventSink, ListingEvent, Location, LocationProvider, OpenContext,
    OpenLocation, PATH_SCHEME, Tool, ToolPane, Trail, Verbs, escape, unescape,
};
use skwir_core::op::{
    Change, Delete, EntryRef, Operation, Plan, Restore, RestorePart, Trash, in_trash, mac_trash,
};
use skwir_core::os_path::PathArg;
use skwir_core::plugin::Plugin;
use skwir_core::registry::{MenuItem, Place};
use skwir_core::scheduler::Priority;
use skwir_core::workspace::PaneId;
use skwir_core::{Provenance, Value};
use skwir_platform::calendar::Calendar;
use skwir_platform::trash::Trashed;

const ID: &str = "trash";
/// What emptying the trash is called, in its place's menu and on its
/// button: it asks first.
fn empty_trash() -> Words {
    words!(
        trash_empty_menu = "Empty Trash…",
        note = "A button and a menu item: it asks before it empties."
    )
}

/// What the trash is called: its place, its tab, the first of its trail.
fn trash_title() -> Words {
    words!(
        trash_title = "Trash",
        noun,
        note = "The place that holds what was moved to the trash."
    )
}
/// The location scheme of the trash.
pub const SCHEME: &str = "trash";
/// Changes this close together (a folder of files put in the trash at
/// once) are read once.
const SETTLE: Duration = Duration::from_millis(250);

/// A file in a trash, as its listing shows it.
#[derive(Clone, Debug)]
struct Item {
    /// Stat-ed (its own identity, size and times), under the name it had
    /// before, with where it came from and when (`mark`).
    entry: Entry,
    trashed: Trashed,
}

/// Where a folder of the trash leads, staying in the trash: `trash:` and
/// its path there.
fn folder_location(folder: &Path) -> Location {
    Location::new(SCHEME, escape(folder.as_os_str().as_encoded_bytes()))
}

/// The folder of the trash `location` shows; `None` for the trash itself.
fn folder_of(location: &Location) -> Option<PathBuf> {
    (!location.rest.is_empty())
        .then(|| PathBuf::from(skwir_core::os_path::from_bytes(unescape(&location.rest))))
}

/// Names a trashed file's entry as the file was named, and says when it was
/// put in the trash and where from.
/// Where nothing says where it came from (a Mac's), it keeps its name in
/// the trash, and says no folder.
fn mark(entry: &mut Entry, trashed: &Trashed) {
    if let Some(name) = trashed.original.as_deref().and_then(Path::file_name) {
        name.clone_into(&mut entry.name);
    }
    if let Some(when) = trashed.deleted {
        entry
            .metadata
            .set(keys::TRASHED, Value::Time(when), Provenance::Filesystem);
    }
    if let Some(from) = trashed.original.as_deref().and_then(Path::parent) {
        entry.metadata.set(
            keys::TRASHED_FROM,
            Value::Text(from.to_string_lossy().into()),
            Provenance::Filesystem,
        );
    }
}

/// Each item `trashes` hold, by its file there and its identity: each
/// trash's folders listed, no record opened and nothing stat-ed but on
/// Windows. What the place's icon and Empty Trash need, read again at
/// every change. I/O: a worker's.
///
/// An item is its record: two whose files are one (names of one file,
/// hard links, trashed apart) are two items, and only the same record
/// reached twice (one trash under two paths) is one.
///
/// A Mac's trash is its items themselves (`read_mac`), Finder's records
/// there looked at (`Held::records`). `Refused` where the system would not
/// list one.
fn read_held(trashes: &[PathBuf]) -> Result<Held, Refused> {
    let mut seen = HashSet::new();
    let mut held = Vec::new();
    let mut holdings = Holdings::new();
    let mut records = HashMap::new();
    for trash in trashes {
        if mac_trash::folder(trash).is_some() {
            for item in read_mac(trash, &mut holdings)? {
                if seen.insert((
                    item.id,
                    item.path.file_name().map(std::ffi::OsStr::to_os_string),
                )) {
                    held.push(item);
                }
            }
            records.insert(trash.clone(), mac_trash::AsRead::now(trash));
            continue;
        }
        let files = trash.join("files");
        let Ok(dir) = skwir_core::fs::Dir::open(&files) else {
            held.extend(read_bin(trash));
            continue;
        };
        let (Ok(dev), Ok(names)) = (dir.device(), dir.read()) else {
            continue;
        };
        // Only what a record speaks of, as the trash's listing shows.
        let records: HashSet<std::ffi::OsString> = std::fs::read_dir(trash.join("info"))
            .map(|infos| infos.flatten().map(|info| info.file_name()).collect())
            .unwrap_or_default();
        for listed in names.flatten() {
            let mut record = listed.name.clone();
            record.push(".trashinfo");
            let id = skwir_core::fs::stat::file(dev, listed.ino);
            if records.contains(&record) && seen.insert((id, Some(listed.name.clone()))) {
                held.push(EntryRef::new(id, files.join(&listed.name)));
            }
        }
    }
    Ok(Held {
        entries: held,
        holdings,
        records,
    })
}

/// What [`read_held`] found.
#[derive(Default)]
struct Held {
    /// Each item, by its file there and its identity.
    entries: Vec<EntryRef>,
    holdings: Holdings,
    /// Finder's records' file of each Mac's trash as it is: what an item
    /// whose origin they said was read with (`Trashed::by_records`) is
    /// compared with.
    records: HashMap<PathBuf, mac_trash::AsRead>,
}

/// What stands in the way of deleting items of a Mac's trash for good
/// (`mac_trash::holding`: locked, an administrator's to remove), by their
/// files there: read with what the trashes hold, on the worker that reads
/// them, so Empty Trash asks nothing of the disk on the window's thread.
/// Only the items held so: none elsewhere.
type Holdings = HashMap<PathBuf, mac_trash::Holding>;

/// The system refused to list a trash: on a Mac, Skwir was given no Full
/// Disk Access (ADR-165).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Refused;

/// A Mac's trash `trash`: its items, by their names in it (Finder's
/// records and a volume's attribute files left out), and into `holdings`
/// what stands in the way of deleting each for good (one stat an item).
/// Finder's records are Finder's: never written nor removed, an emptied
/// trash's included (ADR-165).
fn read_mac(trash: &Path, holdings: &mut Holdings) -> Result<Vec<EntryRef>, Refused> {
    let refused = |error: &std::io::Error| error.kind() == std::io::ErrorKind::PermissionDenied;
    let dir = match skwir_core::fs::Dir::open(trash) {
        Ok(dir) => dir,
        Err(error) if refused(&error) => return Err(Refused),
        Err(_) => return Ok(Vec::new()),
    };
    let names = match dir.read() {
        Ok(names) => names,
        Err(error) if refused(&error) => return Err(Refused),
        Err(_) => return Ok(Vec::new()),
    };
    let Ok(dev) = dir.device() else {
        return Ok(Vec::new());
    };
    let items: Vec<EntryRef> = names
        .flatten()
        .filter(|listed| mac_trash::is_item_name(&listed.name))
        .map(|listed| {
            EntryRef::new(
                skwir_core::fs::stat::file(dev, listed.ino),
                trash.join(&listed.name),
            )
        })
        .collect();
    for item in &items {
        let holding = mac_trash::holding(&item.path);
        if holding != mac_trash::Holding::Nothing {
            holdings.insert(item.path.clone(), holding);
        }
    }
    Ok(items)
}

/// A Recycle Bin's items, each beside its record: stat-ed, as Windows
/// lists no identity.
fn read_bin(bin: &Path) -> Vec<EntryRef> {
    std::fs::read_dir(bin)
        .map(|names| {
            names
                .flatten()
                .filter_map(|record| {
                    let item = skwir_core::op::records::recycle_item_of(&record.path())?;
                    EntryRef::from_path(&item)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The items `held`, whole: those of `before` still there kept as read
/// ([`kept_as_read`]), the others' records read and their files stat-ed.
/// I/O: a worker's.
fn read_items(
    held: &[EntryRef],
    before: &HashMap<PathBuf, Arc<Item>>,
    records: &HashMap<PathBuf, mac_trash::AsRead>,
    calendar: &Calendar,
) -> Vec<Arc<Item>> {
    let mut seen = HashSet::new();
    let mut reading = skwir_platform::trash::Reading::default();
    held.iter()
        .filter_map(|r| {
            let kept = before
                .get(&r.path)
                .filter(|item| kept_as_read(item, r, records));
            let item = if let Some(item) = kept {
                Arc::clone(item)
            } else {
                let trashed = reading.item(&r.path, calendar)?;
                let mut entry = stat_path(&trashed.file)?;
                mark(&mut entry, &trashed);
                Arc::new(Item { entry, trashed })
            };
            // As `read_held` tells items apart.
            seen.insert((
                item.entry.id,
                r.path.file_name().map(std::ffi::OsStr::to_os_string),
            ))
            .then_some(item)
        })
        .collect()
}

/// Whether `item`, read before, is kept as read now that its trash holds
/// `now` under its name, Finder's records of a Mac's trash being as
/// `records` are: while it is the same file (another put there under the
/// name of one gone is another item, from elsewhere), once something said
/// where it came from (Finder writes its record of an item after the item
/// came), and while what said so, Finder's records, are as they were read
/// (they may speak of it again, put there again by Finder).
fn kept_as_read(
    item: &Item,
    now: &EntryRef,
    records: &HashMap<PathBuf, mac_trash::AsRead>,
) -> bool {
    item.entry.file() == now.id
        && item.trashed.original.is_some()
        && item.trashed.by_records.is_none_or(|read| {
            now.path
                .parent()
                .is_some_and(|trash| records.get(trash) == Some(&read))
        })
}

#[derive(Default)]
struct State {
    /// What the trashes hold, by file and identity (`read_held`): `None`
    /// until first read.
    held: Option<Vec<EntryRef>>,
    /// What stands in the way of deleting some of them for good, read
    /// with them.
    holdings: Holdings,
    /// Whether the system refused to list a trash when last read
    /// (`Refused`): the listings say so in place of what they hold.
    refused: bool,
    /// The items, whole, while a listing of the trash or of one of its
    /// folders shows them (`holders`): what each was named, where it came
    /// from and when. Let go of when the last closes: a trash of ten
    /// thousand files held 10 MB for the whole session.
    items: Vec<Arc<Item>>,
    /// Where each of `items` is among them, by its entry's id and by its
    /// file in the trash.
    by_id: HashMap<EntryId, usize>,
    by_file: HashMap<PathBuf, usize>,
    /// Whether `items` were read since they were last let go of: a
    /// listing opened before waits in `waiting`.
    read: bool,
    /// The listings that hold the items.
    holders: usize,
    /// Open `trash:` listings.
    sinks: Vec<EventSink>,
    waiting: Vec<EventSink>,
    /// Bumped by every reading: only the latest one publishes, so a slow
    /// one from before a change cannot overwrite what came after.
    generation: u64,
    /// The plugin's lifetime; `None` once disabled.
    lifetime: Option<CancelToken>,
    /// Watches each trash's `info` (a Mac's trash itself); dropped on
    /// disable, which ends the thread that waits for it.
    watcher: Option<skwir_core::fs::Settled>,
    /// The folders watched.
    watched: Vec<PathBuf>,
    /// Whether the place said last that the trash holds something.
    full: Option<bool>,
}

impl State {
    fn broadcast(&mut self, event: &ListingEvent) {
        self.sinks.retain(|sink| sink.send(event.clone()));
    }

    /// Tell a listing of the trash what was read, `entries`, or that the
    /// system refused: whether it still listens.
    fn say_read(&self, sink: &EventSink, entries: &[Entry]) -> bool {
        if self.refused {
            return sink.send(ListingEvent::Error(refusal()));
        }
        (entries.is_empty() || sink.send(ListingEvent::Added(entries.to_vec())))
            && sink.send(ListingEvent::Complete)
    }

    fn entries(&self) -> Vec<Entry> {
        self.items.iter().map(|i| i.entry.clone()).collect()
    }

    fn item(&self, id: EntryId) -> Option<&Item> {
        self.by_id
            .get(&id)
            .and_then(|&n| self.items.get(n))
            .map(AsRef::as_ref)
    }

    /// The item whose file in the trash is `file`.
    fn item_at(&self, file: &Path) -> Option<&Item> {
        self.by_file
            .get(file)
            .and_then(|&n| self.items.get(n))
            .map(AsRef::as_ref)
    }

    fn set_items(&mut self, items: Vec<Arc<Item>>) {
        self.items = items;
        self.by_id = self
            .items
            .iter()
            .enumerate()
            .map(|(n, i)| (i.entry.id, n))
            .collect();
        self.by_file = self
            .items
            .iter()
            .enumerate()
            .map(|(n, i)| (i.trashed.file.clone(), n))
            .collect();
    }

    /// A listing that showed the items closed: the last lets go of them.
    fn release(&mut self) {
        self.holders = self.holders.saturating_sub(1);
        if self.holders == 0 {
            self.set_items(Vec::new());
            self.items.shrink_to_fit();
            self.read = false;
        }
    }
}

/// What a reading of the trashes found: what they hold, what stands in the
/// way of deleting some, and whether the system refused to list one.
struct Read {
    held: Vec<EntryRef>,
    holdings: Holdings,
    refused: bool,
}

/// What a listing of the trash says when the system refused to list one:
/// on a Mac, that Skwir needs Full Disk Access, and the way to give it.
fn refusal() -> skwir_core::location::ListingError {
    let error = skwir_core::location::ListingError::denied(words!(
        trash_needs_access = "Skwir needs Full Disk Access to show the trash. Turn it on for Skwir in System Settings, then open Skwir again.",
        note = "Under \"You don't have permission to open this folder\" in place of the trash's files, on a Mac: the system lets a program read the trash only once the user allows it Full Disk Access (Privacy & Security, in System Settings)."
    ));
    if cfg!(target_os = "macos") {
        error.with_way_out(
            words!(
                trash_open_privacy = "Open Privacy Settings",
                note = "A button under the words saying Skwir needs Full Disk Access to show the trash: it opens that page of the Mac's System Settings."
            ),
            Invocation::new("trash.allow"),
        )
    } else {
        error
    }
}

/// What the plugin's commands, listings and workers share.
#[derive(Clone, Default)]
struct Trashes {
    state: Arc<Mutex<State>>,
    /// The trashes read: the user's when `None`.
    only: Option<Arc<[PathBuf]>>,
}

impl Trashes {
    /// The trashes to read: asks every volume, so a worker's.
    fn trashes(&self) -> Vec<PathBuf> {
        match &self.only {
            Some(only) => only.to_vec(),
            None => skwir_platform::trash::trashes(),
        }
    }

    /// Read the trashes again, on a worker, and publish what changed:
    /// what they hold, and while a listing shows them their items whole,
    /// reading the records of those new since.
    fn refresh(&self, app: &App) {
        let (generation, lifetime) = {
            let mut s = self.state.lock();
            s.generation += 1;
            (s.generation, s.lifetime.clone())
        };
        let Some(lifetime) = lifetime else {
            return;
        };
        let (this, weak) = (self.clone(), app.weak());
        app.scheduler.spawn(
            Priority::Normal,
            "trash.read",
            lifetime.child(),
            move || {
                let trashes = this.trashes();
                let (held, refused) = match read_held(&trashes) {
                    Ok(held) => (held, false),
                    Err(Refused) => (Held::default(), true),
                };
                let before: Option<HashMap<PathBuf, Arc<Item>>> = {
                    let s = this.state.lock();
                    (s.holders > 0).then(|| {
                        s.items
                            .iter()
                            .map(|i| (i.trashed.file.clone(), Arc::clone(i)))
                            .collect()
                    })
                };
                let items = before.map(|before| {
                    read_items(&held.entries, &before, &held.records, &Calendar::system())
                });
                if let Some(app) = weak.upgrade() {
                    let read = Read {
                        held: held.entries,
                        holdings: held.holdings,
                        refused,
                    };
                    this.publish(&app, generation, read, items, &trashes);
                }
            },
        );
    }

    /// What was `read` (and `items`, when a listing showed them as it
    /// read), by the reading numbered `generation`, becomes what the trash
    /// holds: the listings open are told what changed, or that the system
    /// refused, the place says whether the trash is empty, and the trashes
    /// found are watched. On the worker that read them (watching is I/O).
    fn publish(
        &self,
        app: &App,
        generation: u64,
        read: Read,
        items: Option<Vec<Arc<Item>>>,
        trashes: &[PathBuf],
    ) {
        let Read {
            held,
            holdings,
            refused,
        } = read;
        let mut guard = self.state.lock();
        let s = &mut *guard;
        if s.generation != generation || s.lifetime.as_ref().is_none_or(CancelToken::is_cancelled) {
            return;
        }
        // Refused, what it holds is not known: the place stays as it was
        // rather than say it is empty.
        let full = (!refused).then_some(!held.is_empty());
        s.held = Some(held);
        s.holdings = holdings;
        let refusal_changed = s.refused != refused;
        s.refused = refused;
        // A listing opened as this read: read again, whole.
        let again = items.is_none() && s.holders > 0;
        if let Some(items) = items.filter(|_| s.holders > 0) {
            let before: HashMap<EntryId, &Entry> =
                s.items.iter().map(|i| (i.entry.id, &i.entry)).collect();
            let now: HashSet<EntryId> = items.iter().map(|i| i.entry.id).collect();
            let removed: Vec<EntryId> = before
                .keys()
                .copied()
                .filter(|id| !now.contains(id))
                .collect();
            let added: Vec<Entry> = items
                .iter()
                .filter(|i| before.get(&i.entry.id) != Some(&&i.entry))
                .map(|i| i.entry.clone())
                .collect();
            s.set_items(items);
            if !removed.is_empty() {
                s.broadcast(&ListingEvent::Removed(removed));
            }
            if !added.is_empty() {
                s.broadcast(&ListingEvent::Added(added));
            }
            if !s.read {
                s.read = true;
                let entries = s.entries();
                for sink in std::mem::take(&mut s.waiting) {
                    if s.say_read(&sink, &entries) {
                        s.sinks.push(sink);
                    }
                }
            } else if refusal_changed {
                // Refused now, or given access: `Complete` ends the refusal.
                s.broadcast(&if refused {
                    ListingEvent::Error(refusal())
                } else {
                    ListingEvent::Complete
                });
            }
        }
        if let Some(watcher) = s.watcher.as_mut() {
            // A Mac's trash itself: its items are all there is.
            let folders = trashes.iter().map(|t| {
                if mac_trash::folder(t).is_some() {
                    t.clone()
                } else {
                    t.join("info")
                }
            });
            for folder in folders {
                if !s.watched.contains(&folder) && folder.is_dir() && watcher.watch(&folder) {
                    s.watched.push(folder);
                }
            }
        }
        let changed = full.filter(|&full| s.full != Some(full));
        if full.is_some() {
            s.full = full;
        }
        drop(guard);
        if let Some(full) = changed {
            app.registry.places.replace_owner(ID, [place(full)]);
        }
        if again {
            self.refresh(app);
        }
        app.wake();
    }

    /// Watch the trashes: a change to one reads them again, once the
    /// changes settle, on a thread of the plugin's own that ends with the
    /// watcher (so no shared worker waits).
    fn watch(&self, app: &App) {
        let (this, weak) = (self.clone(), app.weak());
        let watcher = skwir_core::fs::Settled::start(
            "skwir-trash",
            SETTLE,
            |_| true,
            move || {
                let Some(app) = weak.upgrade() else {
                    return false;
                };
                this.refresh(&app);
                true
            },
        );
        if let Some(watcher) = watcher {
            let mut s = self.state.lock();
            s.watcher = Some(watcher);
            s.watched.clear();
        }
    }

    /// The trash's items that are `ids`.
    fn items(&self, ids: &[EntryId]) -> Vec<Arc<Item>> {
        let s = self.state.lock();
        ids.iter()
            .filter_map(|id| Some(Arc::clone(s.items.get(*s.by_id.get(id)?)?)))
            .collect()
    }

    /// A listing shows the items: they are read, and kept until the last
    /// such listing closes (`Holder`).
    fn hold(&self) -> Holder {
        self.state.lock().holders += 1;
        Holder {
            state: Arc::clone(&self.state),
            released: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

/// A listing's hold on the trash's items, let go of when it closes or
/// drops.
struct Holder {
    state: Arc<Mutex<State>>,
    released: std::sync::atomic::AtomicBool,
}

impl Holder {
    fn release(&self) {
        if !self
            .released
            .swap(true, std::sync::atomic::Ordering::AcqRel)
        {
            self.state.lock().release();
        }
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        self.release();
    }
}

/// The trash's place in the sidebar, among the places of the home folder:
/// files dropped on it are put in the trash, and its menu empties it.
fn place(full: bool) -> Place {
    let menu = if full {
        vec![MenuItem::new(
            "place",
            empty_trash(),
            "trash",
            290,
            Invocation::new("trash.empty"),
        )]
    } else {
        Vec::new()
    };
    let icon = if full {
        "user-trash-full"
    } else {
        "user-trash"
    };
    Place {
        menu,
        ..Place::new(
            skwir_core::registry::groups::PLACES.id,
            trash_title(),
            icon,
            Location::new(SCHEME, ""),
        )
    }
}

// ------------------------------------------------------------------ location

struct TrashProvider {
    trashes: Trashes,
    app: Weak<App>,
}

impl TrashProvider {
    /// What a folder of the trash is called: the item its own name had,
    /// a folder inside it its name.
    fn name_of(&self, folder: &Path) -> String {
        let item = in_trash(folder).filter(|t| t.inner.as_os_str().is_empty());
        item.and_then(|_| {
            let s = self.trashes.state.lock();
            s.item_at(folder).map(|i| i.entry.name_str().into_owned())
        })
        .or_else(|| folder.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default()
    }
}

impl LocationProvider for TrashProvider {
    fn scheme(&self) -> &'static str {
        SCHEME
    }

    /// Shown as it comes (ADR-120): it gathers the trash of every volume,
    /// and a disk asleep would hold back the others'.
    fn streams(&self, _location: &Location) -> bool {
        true
    }

    /// A trashed file is gone from where it was: never one to hand another
    /// program as chosen (ADR-144, 3).
    fn gives_files(&self, _location: &Location) -> bool {
        false
    }

    fn title(&self, location: &Location) -> Option<Words> {
        Some(match folder_of(location) {
            // A trashed folder's name is as it was.
            Some(folder) => Words::as_written(self.name_of(&folder)),
            None => trash_title(),
        })
    }

    /// The trash, then a trashed folder under its own name, then the
    /// folders inside it, each where it is in the trash. Each holds
    /// places, the trash's top its trashed folders: the chevron after the
    /// last lists them, as a folder's lists its folders.
    fn trail(&self, location: &Location) -> Option<Trail> {
        let Some(folder) = folder_of(location) else {
            return Some(Trail {
                crumbs: vec![Crumb::new(trash_title(), Location::new(SCHEME, ""))],
                holds_places: true,
                ..Trail::default()
            });
        };
        let inside = in_trash(&folder)?;
        // The folders by their names as they were, each an entry of the
        // place before it.
        let mut crumbs = vec![
            Crumb::new(trash_title(), Location::new(SCHEME, "")),
            Crumb::entry(self.name_of(&inside.item), folder_location(&inside.item)),
        ];
        let mut at = inside.item.clone();
        for part in inside.inner.components() {
            at.push(part);
            crumbs.push(Crumb::entry(
                part.as_os_str().to_string_lossy(),
                folder_location(&at),
            ));
        }
        Some(Trail {
            crumbs,
            holds_places: true,
            one_folder: true,
            ..Trail::default()
        })
    }

    /// The trashed folders at its top, the folders in a trashed folder:
    /// what the trail's chevrons list.
    fn places(&self, location: &Location) -> Vec<Crumb> {
        // Each folder by its name as it was, sorted by it.
        let mut places: Vec<(String, Location)> = match folder_of(location) {
            None => self
                .trashes
                .state
                .lock()
                .items
                .iter()
                // A package too: it is looked into here, not opened
                // (ADR-158).
                .filter(|i| i.entry.is_folder_on_disk())
                .map(|i| {
                    (
                        i.entry.name_str().into_owned(),
                        folder_location(&i.trashed.file),
                    )
                })
                .collect(),
            // As a folder's: hidden ones too, a trash holds what it was given.
            Some(folder) => skwir_core::fs::subfolders(&folder, true)
                .unwrap_or_default()
                .into_iter()
                .map(|dir| {
                    let name = dir
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    (name, folder_location(&dir))
                })
                .collect(),
        };
        places.sort_by_cached_key(|(name, _)| {
            skwir_core::collate::sort_key(std::ffi::OsStr::new(name))
        });
        places
            .into_iter()
            .map(|(name, location)| Crumb::entry(name, location))
            .collect()
    }

    fn icon(&self, _location: &Location) -> Option<&'static str> {
        Some("trash")
    }

    fn empty_state(&self, location: &Location) -> Option<EmptyState> {
        Some(match folder_of(location) {
            None => EmptyState::new(
                words!(trash_empty = "The trash is empty"),
                words!(
                    trash_empty_detail = "Files moved to the trash wait here until it is emptied: restore them from their menu."
                ),
            ),
            Some(_) => EmptyState::new(
                words!(trash_folder_empty = "This folder is empty"),
                words!(trash_folder_empty_detail = "Nothing it held is left in the trash."),
            ),
        })
    }

    /// Files dropped or pasted here are put in the trash, in one of its
    /// folders as on the trash itself (files copied are refused, as
    /// `Verbs::restore` says); its own are restored
    /// (`Verbs::restore`), and deleted for good by Delete, or all at once
    /// by the trash's button.
    fn verbs(&self, location: &Location) -> Verbs {
        Verbs {
            drop: Some(Invocation::new("trash.put")),
            restore: Some(Invocation::new("trash.restore")),
            tools: if folder_of(location).is_none() {
                vec![Tool::new(
                    "trash",
                    empty_trash(),
                    Invocation::new("trash.empty"),
                    ToolPane::Shown,
                )]
            } else {
                Vec::new()
            },
            ..Verbs::default()
        }
    }

    fn open(&self, location: &Location, ctx: OpenContext) -> anyhow::Result<Arc<dyn OpenLocation>> {
        if let Some(folder) = folder_of(location) {
            return self.open_folder(location, &folder, ctx);
        }
        let (sink, rx) = ctx.channel();
        let holder = self.trashes.hold();
        {
            let mut s = self.trashes.state.lock();
            if s.read {
                let entries = s.entries();
                s.say_read(&sink, &entries);
                s.sinks.push(sink.clone());
            } else {
                s.waiting.push(sink.clone());
            }
        }
        // Shown at once as last read, then read again: a volume mounted
        // since brings its trash.
        if let Some(app) = self.app.upgrade() {
            self.trashes.refresh(&app);
        }
        Ok(Arc::new(TrashLocation {
            location: location.clone(),
            rx,
            ctx,
            sink,
            trashes: self.trashes.clone(),
            app: self.app.clone(),
            holder,
        }))
    }
}

impl TrashProvider {
    /// A folder of the trash, listed as the folder it is (the core's own
    /// listing, watched), kept in the trash: its folders lead into it.
    fn open_folder(
        &self,
        location: &Location,
        folder: &Path,
        ctx: OpenContext,
    ) -> anyhow::Result<Arc<dyn OpenLocation>> {
        anyhow::ensure!(
            in_trash(folder).is_some(),
            "{} is no folder of the trash",
            folder.display()
        );
        let app = self
            .app
            .upgrade()
            .ok_or_else(|| anyhow::anyhow!("skwir is closing"))?;
        let folders = app
            .provider(PATH_SCHEME)
            .ok_or_else(|| anyhow::anyhow!("no provider for folders"))?;
        let holder = self.trashes.hold();
        if !self.trashes.state.lock().read {
            self.trashes.refresh(&app);
        }
        Ok(Arc::new(TrashFolder {
            location: location.clone(),
            inner: folders.open(&Location::from_path(folder), ctx)?,
            holder,
        }))
    }
}

/// A folder of the trash: the folder's own listing, under its location in
/// the trash.
struct TrashFolder {
    location: Location,
    inner: Arc<dyn OpenLocation>,
    /// Its trail names the trashed folder as it was named.
    holder: Holder,
}

impl OpenLocation for TrashFolder {
    fn location(&self) -> &Location {
        &self.location
    }

    fn events(&self) -> &Receiver<ListingEvent> {
        self.inner.events()
    }

    fn hydrate(&self, ids: &[EntryId], priority: Priority) {
        self.inner.hydrate(ids, priority);
    }

    fn path_of(&self, id: EntryId) -> Option<PathBuf> {
        self.inner.path_of(id)
    }

    /// A folder inside it stays in the trash too.
    fn location_of(&self, id: EntryId) -> Option<Location> {
        self.inner.path_of(id).map(|path| folder_location(&path))
    }

    fn holds(&self) -> Option<std::path::PathBuf> {
        self.inner.holds()
    }

    fn refresh(&self) {
        self.inner.refresh();
    }

    fn volume_gone(&self, error: skwir_core::location::ListingError) {
        self.inner.volume_gone(error);
    }

    fn reopen(&self) {
        self.inner.reopen();
    }

    fn hold_nothing(&self) -> bool {
        self.inner.hold_nothing()
    }

    fn close(&self) {
        self.inner.close();
        self.holder.release();
    }
}

struct TrashLocation {
    location: Location,
    rx: Receiver<ListingEvent>,
    ctx: OpenContext,
    sink: EventSink,
    trashes: Trashes,
    app: Weak<App>,
    holder: Holder,
}

impl OpenLocation for TrashLocation {
    fn location(&self) -> &Location {
        &self.location
    }

    fn events(&self) -> &Receiver<ListingEvent> {
        &self.rx
    }

    /// Stat-ed again and filled by the metadata providers (tags), each in
    /// the trash's `files` under the name it has there, then named as it
    /// was.
    fn hydrate(&self, ids: &[EntryId], priority: Priority) {
        let items = self.trashes.items(ids);
        if items.is_empty() {
            return;
        }
        let (sink, metadata, cancel) = (
            self.sink.clone(),
            Arc::clone(&self.ctx.metadata),
            self.ctx.cancel.child(),
        );
        self.ctx
            .scheduler
            .spawn(priority, "trash.stat", cancel.clone(), move || {
                let mut by_folder: HashMap<&Path, Vec<&Item>> = HashMap::new();
                for item in &items {
                    if let Some(folder) = item.trashed.file.parent() {
                        by_folder.entry(folder).or_default().push(item);
                    }
                }
                let mut updated = Vec::with_capacity(items.len());
                for (folder, items) in by_folder {
                    if cancel.is_cancelled() {
                        return;
                    }
                    // Each entry beside its own item: one gone since it was
                    // read is left out of both, so no row takes the name,
                    // date and folder of the item before it. Marked after
                    // the fill, which reads each by its name in the trash.
                    let (mut entries, trashed): (Vec<Entry>, Vec<&Trashed>) = items
                        .iter()
                        .filter_map(|item| {
                            let mut entry = stat_path(&item.trashed.file)?;
                            entry.id = item.entry.id;
                            Some((entry, &item.trashed))
                        })
                        .unzip();
                    metadata.fill(folder, &mut entries);
                    for (entry, trashed) in entries.iter_mut().zip(trashed) {
                        mark(entry, trashed);
                    }
                    updated.append(&mut entries);
                }
                if cancel.is_cancelled() {
                    return;
                }
                // What was not read is answered too: nothing waits for it.
                let read: HashSet<EntryId> = updated.iter().map(|e| e.id).collect();
                let unread: Vec<EntryId> = items
                    .iter()
                    .map(|item| item.entry.id)
                    .filter(|id| !read.contains(id))
                    .collect();
                if !updated.is_empty() {
                    sink.send(ListingEvent::Updated(updated));
                }
                if !unread.is_empty() {
                    sink.send(ListingEvent::Unreadable(unread));
                }
            });
    }

    fn path_of(&self, id: EntryId) -> Option<PathBuf> {
        self.trashes
            .state
            .lock()
            .item(id)
            .map(|i| i.trashed.file.clone())
    }

    /// A trashed folder stays in the trash when opened; a trashed package
    /// is looked into as one, never started or opened (ADR-158).
    fn location_of(&self, id: EntryId) -> Option<Location> {
        let s = self.trashes.state.lock();
        let item = s.item(id).filter(|i| i.entry.is_folder_on_disk())?;
        Some(folder_location(&item.trashed.file))
    }

    fn refresh(&self) {
        if let Some(app) = self.app.upgrade() {
            self.trashes.refresh(&app);
        }
    }

    fn close(&self) {
        self.holder.release();
    }
}

// ------------------------------------------------------------------ commands

#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct PutArgs {
    /// The pane whose selection goes in the trash: one dragged from.
    #[serde(default)]
    pane: Option<PaneId>,
    /// Files by where they are (another application's, dropped; a
    /// script's or an agent's, by absolute path), instead of a pane's
    /// selection.
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
}

#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct RestoreArgs {
    /// The pane showing the trash, or a folder of it, whose selection is
    /// restored.
    #[serde(default)]
    pane: Option<PaneId>,
    /// The entries of that pane to restore, instead of its selection.
    #[serde(default)]
    ids: Vec<EntryId>,
    /// Files of the trash to restore, by absolute path (in a trash's
    /// `files`, or inside a folder there), instead of a pane's.
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
}

/// What `trash.list` says of a file in the trash.
#[derive(serde::Serialize)]
struct Listed {
    #[serde(with = "skwir_core::os_path")]
    name: std::ffi::OsString,
    /// `null` where nothing says (a Mac's item neither Skwir nor Finder put
    /// there).
    #[serde(with = "skwir_core::os_path::opt")]
    original: Option<PathBuf>,
    #[serde(with = "skwir_core::os_path")]
    file: PathBuf,
    /// Seconds since 1970, when the trash says.
    deleted: Option<u64>,
}

/// The entries `ids` of `pane`, or its selection, where they are.
fn chosen(app: &App, pane: Option<PaneId>, ids: Vec<EntryId>) -> Vec<EntryRef> {
    let ws = app.workspace.read();
    let Some(p) = ws.pane(pane.unwrap_or_else(|| skwir_core::app::asked_or_active(&ws))) else {
        return Vec::new();
    };
    let ids = if ids.is_empty() {
        skwir_core::app::chosen(p).iter().collect()
    } else {
        ids
    };
    ids.into_iter()
        .filter_map(|id| Some(EntryRef::new(id.file, p.path_of(id)?)))
        .collect()
}

/// The step that puts `entry`, a file of the trash, back where it was: a
/// whole item by what the trash says of it, a file inside a trashed folder
/// alone, where that folder was.
/// `trashed` is what the trash says of the item `entry` is in: what the
/// plugin read (`State::item_at`), or for an entry named by path, what
/// its trash says now (`trash::Reading`). `None` for what is not in the
/// trash; `Unknown` for an item of a Mac's that nothing says the origin
/// of.
fn restore_step(
    entry: EntryRef,
    trashed: impl FnOnce(&Path) -> Option<Trashed>,
) -> Option<Result<Box<dyn Operation>, Unknown>> {
    let inside = in_trash(&entry.path)?;
    let trashed = trashed(&inside.item)?;
    let Some(original) = trashed.original else {
        return Some(Err(Unknown(entry.path)));
    };
    Some(Ok(if inside.inner.as_os_str().is_empty() {
        Box::new(Restore {
            path: original,
            // A Mac's item, which keeps no record, by the file the trash
            // listed: restored only while it is that file.
            id: trashed.info.is_none().then_some(entry.id),
            // Its record; a Mac's item itself, which it moves back.
            item: Some(PathArg(trashed.info.unwrap_or(trashed.file))),
            landed: Vec::new(),
        })
    } else {
        Box::new(RestorePart {
            path: original.join(&inside.inner),
            entry,
        })
    }))
}

/// A file of the trash nothing says the origin of (a Mac's item neither
/// Skwir nor Finder put there): it is not restored.
struct Unknown(PathBuf);

/// Why the files `unknown` of the trash, the first named as `name`, are
/// not restored: nothing says where they came from.
fn not_restored(unknown: usize, name: &str) -> Words {
    words!(
        trash_origin_unknown = "{ $count ->
            [one] Where { $name } came from is not known: drag it out of the trash to where you want it.
           *[other] Where { $count } of these files came from is not known: drag them out of the trash to where you want them.
        }",
        count = unknown,
        name = skwir_core::words::Name::of(Path::new(name)),
        note = "Why files of a Mac's trash are not restored: neither Skwir nor Finder put them there, so nothing says where they were. name: the first such file, as the trash shows it."
    )
}

/// What the review of emptying a Mac's trash says of its `locked` items,
/// deleted too, and of those `left`, which stay: only an administrator
/// may remove them (`mac_trash::Holding::ForFinder`).
fn mac_note(locked: usize, left: usize) -> Option<Words> {
    match (locked, left) {
        (0, 0) => None,
        (locked, 0) => Some(words!(
            trash_empty_locked = "{ $count ->
                [one] One item is locked: it is deleted too.
               *[other] { $count } items are locked: they are deleted too.
            }",
            count = locked,
            note = "Under the question before emptying a Mac's trash: items locked in Finder (Get Info, Locked) are unlocked and deleted with the rest."
        )),
        (0, left) => Some(words!(
            trash_empty_left = "{ $count ->
                [one] One item stays, as only an administrator may remove it: empty the trash in Finder to remove it.
               *[other] { $count } items stay, as only an administrator may remove them: empty the trash in Finder to remove them.
            }",
            count = left,
            note = "Under the question before emptying a Mac's trash: another user's folders, and items locked so that only an administrator may unlock them (by another user, or by the system), are left, for Finder to remove once given an administrator's password. Another user's files go with the rest."
        )),
        (_, left) => Some(words!(
            trash_empty_locked_left = "Locked items are deleted too. { $count ->
                [one] One item stays, as only an administrator may remove it: empty the trash in Finder to remove it.
               *[other] { $count } items stay, as only an administrator may remove them: empty the trash in Finder to remove them.
            }",
            count = left,
            note = "Under the question before emptying a Mac's trash: items locked in Finder are unlocked and deleted with the rest; another user's folders, and items locked so that only an administrator may unlock them, are left, for Finder to remove once given an administrator's password."
        )),
    }
}

fn register_commands(app: &App, trashes: &Trashes) {
    // A Mac's alone: elsewhere no system asks a program for access to it.
    #[cfg(target_os = "macos")]
    app.commands.register::<NoArgs, _>(
        ID,
        Topic::Skwir,
        "trash.allow",
        words!(
            trash_allow = "Allow Skwir to show the trash",
            note = "An action's name, on a Mac: it opens the page of System Settings where Skwir is given Full Disk Access, which the system asks before a program reads the trash."
        ),
        words!(
            trash_allow_description = "Open the Full Disk Access page of System Settings, where a Mac lets Skwir read the trash",
            note = "Read by agents and in F1's list of actions."
        ),
        |_, app| {
            // It starts a program: never on the window's thread, which the
            // button under the words saying why the trash is not shown
            // dispatches it on.
            if !skwir_core::scheduler::on_window_thread() {
                skwir_platform::trash::ask_for_access()?;
                return Ok(Outcome::Done);
            }
            let weak = app.weak();
            app.scheduler.spawn(
                Priority::Visible,
                "trash.allow",
                app.lifetime().child(),
                move || {
                    if let Err(error) = skwir_platform::trash::ask_for_access()
                        && let Some(app) = weak.upgrade()
                    {
                        app.notify(
                            skwir_core::app::NotifyLevel::Error,
                            words!(
                                trash_allow_failed = "Could not open System Settings: { $error }",
                                error = error,
                                note = "On a Mac, why the page of System Settings where Skwir is given Full Disk Access did not open. error: why."
                            ),
                        );
                    }
                },
            );
            Ok(Outcome::Done)
        },
    );
    app.commands.register::<PutArgs, _>(
        ID, Topic::Files,
        "trash.put",
        words!(trash_put = "Put in the trash"),
        words!(
            trash_put_description = "Move files to the trash (plan): a pane's selection, or the entries given (files dropped on the Trash)",
            note = "Read by agents and in F1's list of actions."
        ),
        |a, app| {
            let refs = app.targets(a.pane, a.entries)?;
            let steps: Vec<Box<dyn Operation>> = refs
                .into_iter()
                .filter(|r| in_trash(&r.path).is_none())
                .map(|entry| Box::new(Trash { entry }) as Box<dyn Operation>)
                .collect();
            anyhow::ensure!(!steps.is_empty(), "These are in the trash already");
            Ok(Outcome::Plan(Plan::with_steps(
                words!(
                    trash_move_title = "move to trash",
                    note = "An action's title: moving files to the trash. Begins in lower case: said inside other words too."
                ),
                steps,
            )))
        },
    )
        .plans();
    let t = trashes.clone();
    app.commands.register::<RestoreArgs, _>(
        ID, Topic::Files,
        "trash.restore",
        words!(trash_restore = "Restore from the trash"),
        words!(
            trash_restore_description = "Put files of the trash back where they came from (plan): the trash pane's selection, or the entries given"
        ),
        move |a, app| {
            let named = !a.entries.is_empty();
            let found: Vec<Result<Box<dyn Operation>, Unknown>> = if named {
                // Named by whoever asked, on their thread: the trash is
                // read, which the plugin may not have done yet (`skwir
                // cmd` runs a skwir just started), each trash's records
                // once for all its items.
                let (mut reading, calendar) =
                    (skwir_platform::trash::Reading::default(), Calendar::system());
                skwir_core::op::EntryArg::refs(a.entries)?
                    .into_iter()
                    .filter_map(|entry| {
                        restore_step(entry, |item| reading.item(item, &calendar))
                    })
                    .collect()
            } else {
                let refs = chosen(app, a.pane, a.ids);
                let s = t.state.lock();
                refs.into_iter()
                    .filter_map(|entry| {
                        restore_step(entry, |item| Some(s.item_at(item)?.trashed.clone()))
                    })
                    .collect()
            };
            let (steps, unknown): (Vec<_>, Vec<_>) = found.into_iter().partition(Result::is_ok);
            let steps: Vec<Box<dyn Operation>> = steps.into_iter().flatten().collect();
            // Those nothing says the origin of, by their names as shown.
            let unknown: Vec<String> = {
                let s = t.state.lock();
                unknown
                    .into_iter()
                    .filter_map(Result::err)
                    .map(|Unknown(file)| {
                        s.item_at(&file).map_or_else(
                            || file.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                            |item| item.entry.name_str().into_owned(),
                        )
                    })
                    .collect()
            };
            if steps.is_empty() {
                if let Some(first) = unknown.first() {
                    return Err(anyhow::Error::new(not_restored(unknown.len(), first)));
                }
                anyhow::ensure!(!named, "These are not in the trash");
                return Err(skwir_core::command::NothingSelected.into());
            }
            let plan = Plan::with_steps(
                words!(
                    trash_restore_title = "restore from the trash",
                    note = "An action's title: putting files of the trash back where they came from. Begins in lower case: said inside other words too."
                ),
                steps,
            );
            Ok(Outcome::Plan(match unknown.first() {
                Some(first) => plan.with_note(not_restored(unknown.len(), first)),
                None => plan,
            }))
        },
    )
        .plans();
    let t = trashes.clone();
    app.commands
        // Its location's tool runs it with the pane showing the trash
        // (`ToolPane::Shown`), which it takes; it empties every trash.
        .register::<skwir_core::app::PaneArg, _>(
            ID,
            Topic::Files,
            "trash.empty",
            words!(trash_empty_all = "Empty the trash"),
            words!(
                trash_empty_all_description =
                    "Delete every file in the trash for good (plan, irreversible)"
            ),
            move |_, _| {
                // Not read yet (`skwir cmd` runs a skwir just started):
                // read for whoever asks, never on the window's thread, as
                // `trash.list` and `trash.restore` do, and not under the
                // lock the plugin's own read publishes through.
                let unread = t.state.lock().held.is_none();
                let read_here = if unread {
                    anyhow::ensure!(
                        !skwir_core::scheduler::on_window_thread(),
                        "The trash is still being read: try again in a moment"
                    );
                    Some(read_held(&t.trashes()))
                } else {
                    None
                };
                let s = t.state.lock();
                let (held, holdings) = match &read_here {
                    Some(Ok(Held {
                        entries, holdings, ..
                    })) => (entries, holdings),
                    Some(Err(Refused)) => return Err(anyhow::Error::new(refusal().message)),
                    None if s.refused => return Err(anyhow::Error::new(refusal().message)),
                    None => (
                        s.held.as_ref().ok_or_else(|| {
                            anyhow::anyhow!("The trash is still being read: try again in a moment")
                        })?,
                        &s.holdings,
                    ),
                };
                anyhow::ensure!(!held.is_empty(), "The trash is empty");
                // A Mac's: what Finder would ask of, as the trash was read
                // (nothing asked of the disk here, on the window's thread).
                let (mut locked, mut left) = (0usize, 0usize);
                let steps: Vec<Box<dyn Operation>> = held
                    .iter()
                    .filter(|entry| match holdings.get(&entry.path) {
                        None | Some(mac_trash::Holding::Nothing) => true,
                        Some(mac_trash::Holding::Locked) => {
                            locked += 1;
                            true
                        }
                        Some(mac_trash::Holding::ForFinder) => {
                            left += 1;
                            false
                        }
                    })
                    .map(|entry| {
                        Box::new(Delete {
                            entry: entry.clone(),
                        }) as Box<dyn Operation>
                    })
                    .collect();
                if steps.is_empty() {
                    return Err(anyhow::Error::new(words!(
                        trash_only_left = "Only an administrator may remove what the trash holds: empty it in Finder to remove it.",
                        note = "Why Empty Trash does nothing on a Mac: the trash holds only another user's folders, or items locked so that only an administrator may unlock them (by another user, or by the system), which Finder removes once given an administrator's password."
                    )));
                }
                let plan = Plan::with_steps(
                    words!(
                        trash_empty_title = "empty the trash",
                        note = "An action's title: deleting for good what the trash holds. Begins in lower case: said inside other words too."
                    ),
                    steps,
                )
                // Asked for good: its question may be turned off
                // (`core.delete_asks`).
                .for_good();
                // What stays on the disk (names of its files elsewhere),
                // said where the items are read whole: while a listing of
                // the trash shows them, as when its button is pressed.
                let kept = (s.read && s.items.len() == held.len())
                    .then(|| {
                        skwir_core::entry::kept_by_other_names(s.items.iter().map(|i| &i.entry))
                    })
                    .flatten()
                    .and_then(|kept| kept.words());
                // What Finder asks, said first.
                let kept = mac_note(locked, left).or(kept);
                Ok(Outcome::Plan(match kept {
                    Some(note) => plan.with_note(note),
                    None => plan,
                }))
            },
        )
        .plans();
    let t = trashes.clone();
    app.commands.register::<NoArgs, _>(
        ID, Topic::Files,
        "trash.list",
        words!(trash_list = "List the trash"),
        words!(
            trash_list_description = "Return the files in the trash: each one's name, where it came from, where it is, and when it was put there"
        ),
        move |_, _| {
            let items: Vec<Arc<Item>> = {
                let s = t.state.lock();
                if s.read && s.refused {
                    return Err(anyhow::Error::new(refusal().message));
                }
                s.read.then(|| s.items.clone())
            }
            .map_or_else(
                || {
                    // Not shown, so not kept: read for whoever asks, never
                    // on the window's thread.
                    anyhow::ensure!(
                        !skwir_core::scheduler::on_window_thread(),
                        "Open the trash to see what it holds"
                    );
                    let held = read_held(&t.trashes())
                        .map_err(|Refused| anyhow::Error::new(refusal().message))?;
                    Ok(read_items(
                        &held.entries,
                        &HashMap::new(),
                        &held.records,
                        &Calendar::system(),
                    ))
                },
                Ok,
            )?;
            let listed: Vec<Listed> = items
                .iter()
                .map(|item| Listed {
                    name: item.entry.name.clone(),
                    original: item.trashed.original.clone(),
                    file: item.trashed.file.clone(),
                    deleted: item
                        .trashed
                        .deleted
                        .and_then(|d| d.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs()),
                })
                .collect();
            Ok(Outcome::Value(serde_json::to_value(listed)?))
        },
    )
        .data();
}

// ------------------------------------------------------------------ plugin

/// The trash plugin.
#[derive(Default)]
pub struct TrashPlugin {
    trashes: Trashes,
}

impl TrashPlugin {
    /// One that reads only `trashes`, never the user's: what a test that
    /// keeps a trash of its own needs.
    pub fn with_trashes(trashes: Vec<PathBuf>) -> Self {
        TrashPlugin {
            trashes: Trashes {
                state: Arc::default(),
                only: Some(trashes.into()),
            },
        }
    }
}

impl Plugin for TrashPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(trash_plugin_title = "Trash")
    }

    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            trash_plugin_description =
                "The trash as a place: restore its files, delete them for good, empty it"
        )
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Essentials)
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Write])
    }
    fn register(&self, app: &App) {
        {
            let mut s = self.trashes.state.lock();
            if let Some(previous) = s.lifetime.replace(app.lifetime().child()) {
                previous.cancel();
            }
        }
        app.registry.places.add(ID, place(false));
        app.register_provider(
            ID,
            Arc::new(TrashProvider {
                trashes: self.trashes.clone(),
                app: app.weak(),
            }),
        );
        register_commands(app, &self.trashes);
        // What skwir puts in the trash, restores or deletes reads it again,
        // even before there is a trash to watch.
        let (t, weak) = (self.trashes.clone(), app.weak());
        app.executor.observe(
            ID,
            Arc::new(move |changes| {
                let touched = changes.iter().any(|c| {
                    matches!(
                        c,
                        Change::Trash { .. } | Change::Restore { .. } | Change::Delete { .. }
                    )
                });
                if touched && let Some(app) = weak.upgrade() {
                    t.refresh(&app);
                }
            }),
        );
        self.trashes.watch(app);
        self.trashes.refresh(app);
    }

    fn on_disable(&self, _app: &App) {
        let mut s = self.trashes.state.lock();
        if let Some(lifetime) = s.lifetime.take() {
            lifetime.cancel();
        }
        *s = State::default();
    }
}

#[cfg(test)]
mod tests;
