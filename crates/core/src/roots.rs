//! A window's roots, as its Folders pane shows them (ADR-154, ADR-155): each
//! a row that opens in place as its folder.
//!
//! Under the sidebar's places (ADR-155, 2), the roots are the places the
//! sidebar draws that are folders (`unfolds`), as it gives them
//! (`Choice::given`). In a section of their own (ADR-154, 3), a root is a
//! place its owner marks so (`Place::root`: Home, the mounted volumes and
//! servers) that is a folder, chosen by the window (`Choice`, kept in the
//! workspace with the window); while the folder the window's files show is
//! in none of them, the deepest root holding it is added (`Choice::added`).
//! A folder is a path, its own location (no filter), with no `activate`
//! (nothing to mount or connect first): what is not mounted is no root, and
//! the tree never mounts or connects.
//!
//! A row is a place (`EntryId::place`): it has no path, so it is never
//! renamed, moved or trashed from the tree, and it opens where its folder
//! is (`OpenLocation::location_of`). Places coming and going, and a choice
//! changed, are told as rows added and removed (`App::roots_changed`), never
//! by opening the location again, so no folder opened under a root folds.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};

use crossbeam_channel::Receiver;
use parking_lot::Mutex;

use crate::App;
use crate::entry::{Entry, EntryId, EntryKind};
use crate::location::{
    EventSink, ListingEvent, Location, LocationProvider, OpenContext, OpenLocation,
};
use crate::registry::Place;
use crate::scheduler::Priority;
use crate::words::Words;
use crate::workspace::WindowId;

/// The scheme of a window's roots.
pub const SCHEME: &str = "roots";

/// The roots of `window`, as its Folders pane shows them.
pub fn location(window: WindowId) -> Location {
    Location::new(SCHEME, window.0.to_string())
}

/// The window whose roots `location` is.
pub fn window_of(location: &Location) -> Option<WindowId> {
    (&*location.scheme == SCHEME)
        .then(|| location.rest.parse().ok().map(WindowId))
        .flatten()
}

/// Which roots a window's Folders pane shows: by place key, shown or not
/// where the user said, every root not offered hidden otherwise; and the
/// root added while the folder shown is in none of them. Under the places,
/// the places the sidebar gives instead (`given`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub shown: BTreeMap<String, bool>,
    pub added: Option<String>,
    /// The places that are the roots, by key, in the sidebar's order, while
    /// the folders unfold under them (ADR-155, 2): `shown` and `added` do
    /// not apply. Given again by the sidebar, never kept.
    pub given: Option<Vec<String>>,
}

impl Choice {
    /// Whether the user's choice (or the default) shows `place`.
    pub fn shows(&self, place: &Place) -> bool {
        self.shown
            .get(&place.key())
            .copied()
            .unwrap_or(!place.hidden)
    }
}

/// The folder `place` is, if its folders unfold under it in the sidebar
/// (ADR-155, 2): a path, its own location, with nothing to do before it
/// opens. Read from the place alone, nothing read.
pub fn unfolds(place: &Place) -> Option<PathBuf> {
    if place.activate.is_some() || !place.is_its_location() {
        return None;
    }
    place.location.path()
}

/// The folder `place` is, if it is a root of a section's tree: marked so,
/// and a folder (`unfolds`).
pub fn folder_of(place: &Place) -> Option<PathBuf> {
    if !place.root {
        return None;
    }
    unfolds(place)
}

/// Every root offered, with its folder, in the registry's order.
pub fn offered(app: &App) -> Vec<(Place, PathBuf)> {
    app.registry
        .places
        .all()
        .into_iter()
        .filter_map(|place| {
            let folder = folder_of(&place)?;
            Some((place, folder))
        })
        .collect()
}

/// The deepest of `roots` whose folder holds `path`, by the paths' text
/// (nothing read).
pub fn holding<'a>(roots: &'a [(Place, PathBuf)], path: &Path) -> Option<&'a (Place, PathBuf)> {
    roots
        .iter()
        .filter(|(_, folder)| path.starts_with(folder))
        .max_by_key(|(_, folder)| folder.components().count())
}

/// The row of the root of `key`: the same each time it is listed.
pub fn row_id(key: &str) -> EntryId {
    // FNV-1a over the key, as `EntryId`'s own hashes are made.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    EntryId::place(hash)
}

/// A root as a window shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    pub id: EntryId,
    pub key: String,
    pub title: String,
    pub icon: Option<String>,
    pub folder: PathBuf,
    /// Shown because the folder the files show is in no chosen root.
    pub added: bool,
}

/// The roots `window` shows: the places given, in their order, under the
/// places; else those chosen, in the registry's order.
pub fn shown(app: &App, window: WindowId) -> Vec<Root> {
    let choice = app
        .workspace
        .read()
        .window(window)
        .map(|w| w.folders_choice().clone())
        .unwrap_or_default();
    let root = |place: &Place, key: String, folder: PathBuf, added: bool| {
        let title = app
            .registry
            .user_title(place)
            // A row's name is data the views draw as a name: no mark
            // isolating it (`say_plain`).
            .unwrap_or_else(|| place.title.say_plain());
        Root {
            id: row_id(&key),
            key,
            title,
            icon: place.icon.clone(),
            folder,
            added,
        }
    };
    if let Some(given) = &choice.given {
        let places: HashMap<String, Place> = app
            .registry
            .places
            .all()
            .into_iter()
            .map(|place| (place.key(), place))
            .collect();
        let mut seen = HashSet::new();
        return given
            .iter()
            .filter(|key| seen.insert(key.as_str()))
            .filter_map(|key| {
                let place = places.get(key)?;
                let folder = unfolds(place)?;
                Some(root(place, key.clone(), folder, false))
            })
            .collect();
    }
    offered(app)
        .into_iter()
        .filter_map(|(place, folder)| {
            let key = place.key();
            let chosen = choice.shows(&place);
            let added = !chosen && choice.added.as_deref() == Some(key.as_str());
            if !chosen && !added {
                return None;
            }
            Some(root(&place, key, folder, added))
        })
        .collect()
}

/// What a window's Folders pane has unfolded, as the window remembers it
/// (ADR-155, 8): the folders open in place, those waiting or on their
/// way, each with the root it was under, and the roots open, by place key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unfolded {
    pub folders: Vec<(PathBuf, String)>,
    pub roots: Vec<String>,
}

/// The roots locations open now, to be told when what they show changed.
#[derive(Default)]
pub struct Live {
    open: Mutex<Vec<Weak<Open>>>,
}

impl Live {
    /// Tell every roots location open what it shows now.
    pub(crate) fn changed(&self, app: &App) {
        let open: Vec<Arc<Open>> = {
            let mut open = self.open.lock();
            open.retain(|o| o.strong_count() > 0);
            open.iter().filter_map(Weak::upgrade).collect()
        };
        for o in open {
            o.show(app);
        }
    }
}

/// The provider of `roots:` locations.
pub struct Provider {
    app: Weak<App>,
    live: Arc<Live>,
}

impl Provider {
    pub fn new(app: Weak<App>, live: Arc<Live>) -> Self {
        Provider { app, live }
    }
}

impl LocationProvider for Provider {
    fn scheme(&self) -> &str {
        SCHEME
    }

    fn open(&self, location: &Location, ctx: OpenContext) -> anyhow::Result<Arc<dyn OpenLocation>> {
        let window = window_of(location).ok_or_else(|| anyhow::anyhow!("no window: {location}"))?;
        let app = self
            .app
            .upgrade()
            .ok_or_else(|| anyhow::anyhow!("the app is gone"))?;
        let (sink, events) = ctx.channel();
        let open = Arc::new(Open {
            location: location.clone(),
            window,
            sink,
            events,
            asked: AtomicU64::new(0),
            rows: Mutex::default(),
        });
        self.live.open.lock().push(Arc::downgrade(&open));
        open.show(&app);
        open.sink.send(ListingEvent::Complete);
        Ok(open)
    }

    fn title(&self, _location: &Location) -> Option<Words> {
        Some(crate::words!(
            roots_title = "Folders",
            noun,
            note = "The Folders pane's own place (ADR-154): Home, the drives and the servers, each a tree of its folders."
        ))
    }

    fn icon(&self, _location: &Location) -> Option<&'static str> {
        Some("folder")
    }
}

/// A window's roots, open.
pub struct Open {
    location: Location,
    window: WindowId,
    sink: EventSink,
    events: Receiver<ListingEvent>,
    /// How many times what it shows was asked (`show`): each asking's
    /// ticket, taken before it reads the places.
    asked: AtomicU64,
    /// The rows sent.
    rows: Mutex<Rows>,
}

/// The rows a roots location sent, and the ticket of the asking they are.
#[derive(Default)]
struct Rows {
    by_id: HashMap<EntryId, Root>,
    ticket: u64,
}

impl Open {
    /// Send what changed of the rows: those that came, went or changed.
    /// Of two askings at once (a pump's and an agent's choice), the one
    /// begun later stands: an older one read the places before it, and
    /// what changed after that later one read asks again.
    fn show(&self, app: &App) {
        let ticket = self.asked.fetch_add(1, Ordering::AcqRel) + 1;
        let now = shown(app, self.window);
        let mut rows = self.rows.lock();
        if ticket < rows.ticket {
            return;
        }
        rows.ticket = ticket;
        let shown_now: HashSet<EntryId> = now.iter().map(|r| r.id).collect();
        let gone: Vec<EntryId> = rows
            .by_id
            .keys()
            .filter(|id| !shown_now.contains(id))
            .copied()
            .collect();
        let came: Vec<Entry> = now
            .iter()
            .filter(|r| rows.by_id.get(&r.id) != Some(r))
            .map(entry_of)
            .collect();
        for id in &gone {
            rows.by_id.remove(id);
        }
        for root in now {
            rows.by_id.insert(root.id, root);
        }
        // Sent under the rows' lock, as they were applied: an older asking
        // sends nothing after a newer one (sending only queues and wakes).
        if !gone.is_empty() {
            self.sink.send(ListingEvent::Removed(gone));
        }
        if !came.is_empty() {
            self.sink.send(ListingEvent::Added(came));
        }
        drop(rows);
    }

    /// The root of row `id`.
    pub fn root(&self, id: EntryId) -> Option<Root> {
        self.rows.lock().by_id.get(&id).cloned()
    }
}

/// A root's row: a place shown as a folder, named and drawn as its place.
fn entry_of(root: &Root) -> Entry {
    let mut entry = Entry::new(root.id, root.title.clone(), EntryKind::Directory);
    if let Some(icon) = &root.icon {
        entry.metadata.set(
            crate::entry::keys::ICON,
            crate::entry::Value::Text(icon.as_str().into()),
            crate::entry::Provenance::Plugin {
                name: "core".into(),
            },
        );
    }
    entry
}

impl OpenLocation for Open {
    fn location(&self) -> &Location {
        &self.location
    }

    fn events(&self) -> &Receiver<ListingEvent> {
        &self.events
    }

    /// A root's row is a place: nothing of it to read.
    fn hydrate(&self, _ids: &[EntryId], _priority: Priority) {}

    /// A root is a place, which has no path: it is never renamed, moved or
    /// trashed from the tree. Where it leads is its folder.
    fn path_of(&self, _id: EntryId) -> Option<PathBuf> {
        None
    }

    fn location_of(&self, id: EntryId) -> Option<Location> {
        self.rows
            .lock()
            .by_id
            .get(&id)
            .map(|root| Location::from_path(&root.folder))
    }

    /// The roots follow the places as they are published: nothing to read
    /// again.
    fn refresh(&self) {}

    fn close(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deepest_root_holds_a_path() {
        let place = |key: &str, path: &str| {
            let mut p = Place::new(
                "devices",
                Words::name_alone(key),
                "folder",
                Location::from_path(path),
            );
            p.key = Some(key.to_owned());
            p.root = true;
            (p, PathBuf::from(path))
        };
        let roots = vec![
            place("root", "/"),
            place("home", "/home/someone"),
            place("data", "/home/someone/data"),
        ];
        let deepest = |path: &str| holding(&roots, Path::new(path)).map(|(p, _)| p.key());
        assert_eq!(deepest("/home/someone/data/a"), Some("data".to_owned()));
        assert_eq!(deepest("/home/someone/b"), Some("home".to_owned()));
        assert_eq!(deepest("/etc"), Some("root".to_owned()));
        // By whole components: a sibling named alike is not inside.
        assert_eq!(deepest("/home/someone/database"), Some("home".to_owned()));
    }

    #[test]
    fn a_root_is_a_marked_folder_with_nothing_to_do_first() {
        let mut p = Place::new(
            "devices",
            Words::name_alone("drive"),
            "drive-harddisk",
            Location::from_path("/mnt/d"),
        );
        assert_eq!(folder_of(&p), None, "not marked");
        p.root = true;
        assert_eq!(folder_of(&p), Some(PathBuf::from("/mnt/d")));
        p.activate = Some(crate::command::Invocation::new("places.mount"));
        assert_eq!(folder_of(&p), None, "to mount first");
        let address = Place {
            root: true,
            ..Place::new(
                "network",
                Words::name_alone("nas"),
                "folder-remote",
                Location::parse("sftp://nas/"),
            )
        };
        assert_eq!(folder_of(&address), None, "not mounted");
    }

    #[test]
    fn the_choice_shows_what_is_not_offered_hidden_by_default() {
        let mut p = Place::new(
            "devices",
            Words::name_alone("efi"),
            "drive-harddisk",
            Location::from_path("/boot"),
        );
        p.key = Some("efi".to_owned());
        let mut choice = Choice::default();
        assert!(choice.shows(&p));
        p.hidden = true;
        assert!(!choice.shows(&p));
        choice.shown.insert("efi".to_owned(), true);
        assert!(choice.shows(&p));
    }

    #[test]
    fn a_roots_location_names_its_window() {
        let at = location(WindowId(7));
        assert_eq!(window_of(&at), Some(WindowId(7)));
        assert_eq!(window_of(&Location::from_path("/7")), None);
    }
}
