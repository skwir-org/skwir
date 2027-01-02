//! UI-facing registries: views, panels, places, menu items and the sources
//! of those made when a menu opens, key bindings and key schemes, and what keeps a
//! location in the sidebar.
//! The core stores descriptors tagged by owner; the UI crate interprets them.
//! Every contribution can be withdrawn by owner when a plugin is disabled.

use std::any::Any;
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use crate::command::Invocation;
use crate::location::Location;
use crate::words::Words;

/// Owners whose contributions are refused: disabled plugins. Shared by
/// every list of a [`Registry`], so a plugin's worker that publishes after
/// the plugin was disabled cannot bring its items back.
#[derive(Default)]
pub struct OwnerGate {
    closed: RwLock<HashSet<Arc<str>>>,
}

impl OwnerGate {
    pub fn set_open(&self, owner: &str, open: bool) {
        let mut closed = self.closed.write();
        if open {
            closed.remove(owner);
        } else {
            closed.insert(owner.into());
        }
    }

    pub fn is_open(&self, owner: &str) -> bool {
        !self.closed.read().contains(owner)
    }
}

/// A list of contributions, each tagged with its owner (plugin id or `core`).
pub struct Contributions<T> {
    items: RwLock<Vec<(Arc<str>, T)>>,
    /// Bumped on every add or removal, so per-frame consumers compare one
    /// atomic instead of taking the read lock and walking the items.
    revision: AtomicU64,
    gate: Arc<OwnerGate>,
}

impl<T> Default for Contributions<T> {
    fn default() -> Self {
        Self::gated(Arc::default())
    }
}

impl<T> Contributions<T> {
    /// A list refusing what `gate` refuses: a store of the app's builds
    /// its own with the app's gate (`Registry::gate`), so a disabled
    /// plugin's worker cannot publish into it.
    pub fn gated(gate: Arc<OwnerGate>) -> Self {
        Contributions {
            items: RwLock::new(Vec::new()),
            revision: AtomicU64::new(0),
            gate,
        }
    }

    /// Changes whenever the set of contributions changes (including a
    /// remove followed by an add of the same id).
    pub fn revision(&self) -> u64 {
        self.revision.load(std::sync::atomic::Ordering::Acquire)
    }

    fn bump(&self) {
        self.revision
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }
}

/// Put `new` where what `owner` contributed stands in `items`, at the end
/// where it contributed nothing: contributing again moves no other owner's
/// (a drive's row in the sidebar, its Eject under the pointer).
fn put_in_place<T>(
    items: &mut Vec<(Arc<str>, T)>,
    owner: &Arc<str>,
    new: impl IntoIterator<Item = T>,
) {
    let at = items.iter().position(|(o, _)| o == owner);
    items.retain(|(o, _)| o != owner);
    let at = at.unwrap_or(items.len());
    items.splice(at..at, new.into_iter().map(|t| (Arc::clone(owner), t)));
}

impl<T: Clone> Contributions<T> {
    /// Add an item. Refused (returns false) while `owner` is disabled.
    pub fn add(&self, owner: &str, item: T) -> bool {
        let mut items = self.items.write();
        if !self.gate.is_open(owner) {
            return false;
        }
        items.push((owner.into(), item));
        drop(items);
        self.bump();
        true
    }

    /// Replace everything `owner` contributed with `items`, in one step:
    /// a reader sees the old list or the new one, never a partial one, and
    /// the revision moves once. It stands where it stood, whoever
    /// contributes again after another. Refused (returns false) while
    /// `owner` is disabled.
    pub fn replace_owner(&self, owner: &str, new: impl IntoIterator<Item = T>) -> bool {
        let owner: Arc<str> = owner.into();
        let mut items = self.items.write();
        if !self.gate.is_open(&owner) {
            return false;
        }
        put_in_place(&mut items, &owner, new);
        drop(items);
        self.bump();
        true
    }

    /// `replace_owner` where what `owner` contributed differs from `new`:
    /// the same list again moves nothing, so a consumer comparing the
    /// revision (each window, for what About and More say) does nothing for
    /// it. Whether it changed: false too while `owner` is disabled.
    pub fn replace_owner_if_changed(&self, owner: &str, new: Vec<T>) -> bool
    where
        T: PartialEq,
    {
        let owner: Arc<str> = owner.into();
        let mut items = self.items.write();
        if !self.gate.is_open(&owner) {
            return false;
        }
        let had = items.iter().filter(|(o, _)| *o == owner).map(|(_, t)| t);
        if had.eq(new.iter()) {
            return false;
        }
        put_in_place(&mut items, &owner, new);
        drop(items);
        self.bump();
        true
    }

    pub fn remove_owner(&self, owner: &str) {
        let mut items = self.items.write();
        let before = items.len();
        items.retain(|(o, _)| &**o != owner);
        if items.len() != before {
            drop(items);
            self.bump();
        }
    }

    pub fn all(&self) -> Vec<T> {
        self.items.read().iter().map(|(_, t)| t.clone()).collect()
    }

    /// The first item, where only one is expected: no list is made, so a
    /// view may ask it as it draws.
    pub fn first(&self) -> Option<T> {
        self.items.read().first().map(|(_, t)| t.clone())
    }

    /// Who contributed, each once, in order: what a test of plugins
    /// withdrawn compares where what they contribute follows the machine
    /// (the mounts a place shows).
    pub fn owners(&self) -> Vec<Arc<str>> {
        let owners: std::collections::BTreeSet<Arc<str>> = self
            .items
            .read()
            .iter()
            .map(|(o, _)| Arc::clone(o))
            .collect();
        owners.into_iter().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.items.read().is_empty()
    }

    /// Every contribution with its owner.
    pub fn all_owned(&self) -> Vec<(Arc<str>, T)> {
        self.items.read().clone()
    }

    /// The first answer `f` gives, asked of each in order under the read
    /// lock, nothing cloned: for what is asked per entry of a listing
    /// (whether a name is a companion). `f` must not reach this registry.
    pub fn find_map<R>(&self, f: impl FnMut(&T) -> Option<R>) -> Option<R> {
        self.items.read().iter().map(|(_, t)| t).find_map(f)
    }

    pub fn find(&self, pred: impl Fn(&T) -> bool) -> Option<T> {
        self.items
            .read()
            .iter()
            .map(|(_, t)| t)
            .find(|t| pred(t))
            .cloned()
    }
}

/// An opaque, toolkit-specific factory a plugin hands to the UI crate.
pub type Factory = Arc<dyn Any + Send + Sync>;

/// A way to render a listing (list, grid, columns, ...).
#[derive(Clone)]
pub struct ViewSpec {
    pub id: Arc<str>,
    /// What the view is called ("List"), said where it is drawn; in
    /// English to agents (ADR-139, 7).
    pub title: Words,
    /// Bundled symbolic toolbar icon; unknown icons use the generic view icon.
    pub icon: String,
    /// Display order in the view selector. Bundled base views precede plugin views.
    pub order: i32,
    pub factory: Factory,
    /// Producers increment this before waking the app, avoiding per-frame data queries.
    pub revision: Arc<AtomicU64>,
    pub role: ViewRole,
    /// A folder may remember it as the view it is shown in (ADR-132): a
    /// view of one folder's entries (the list, the grid). Not one the pane
    /// moves through folders in (the columns, the tree) nor a lens: while
    /// a pane shows one of those, no folder changes its view.
    pub remembered: bool,
}

/// What a view is for, which decides where it is offered. Every view but a
/// place's own is in the View menu, the palette and the keymap; the
/// toolbar's view buttons hold the [`ViewRole::Listing`] views, and any
/// other only while it is shown, so the pane says what it is in and one
/// click leads back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewRole {
    /// The folder's entries in a shape of their own (list, grid, columns):
    /// switched between all the time.
    #[default]
    Listing,
    /// The folder's entries in a shape chosen now and then (the tree):
    /// offered like a lens, so the toolbar keeps the shapes used all the
    /// time.
    Alternate,
    /// A question about the folder answered with data the view gathers
    /// itself (Usage's sizes): chosen now and then.
    Lens,
    /// One kind of place's own (`LocationProvider::view`): offered
    /// where a location names it, nowhere else, with a button there.
    Place,
}

/// A renderer supplied by the UI, selected without a toolkit dependency in the plugin.
#[derive(Clone)]
pub struct ViewRenderer(pub &'static str);

impl ViewSpec {
    pub fn named(
        id: &'static str,
        title: impl Into<Words>,
        icon: &str,
        revision: Arc<AtomicU64>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: icon.into(),
            order: 100,
            factory: Arc::new(ViewRenderer(id)),
            revision,
            role: ViewRole::Listing,
            remembered: false,
        }
    }

    /// A view a folder may remember (`remembered`).
    #[must_use]
    pub fn remembered(mut self) -> Self {
        self.remembered = true;
        self
    }

    /// A view offered as a [`ViewRole::Lens`].
    #[must_use]
    pub fn lens(mut self) -> Self {
        self.role = ViewRole::Lens;
        self
    }

    /// A view offered as a [`ViewRole::Place`].
    #[must_use]
    pub fn of_place(mut self) -> Self {
        self.role = ViewRole::Place;
        self
    }

    /// A view offered as a [`ViewRole::Alternate`].
    #[must_use]
    pub fn alternate(mut self) -> Self {
        self.role = ViewRole::Alternate;
        self
    }
}

/// A dockable panel (preview, shelf, properties, ...).
#[derive(Clone)]
pub struct PanelSpec {
    pub id: Arc<str>,
    pub title: String,
    pub factory: Factory,
}

/// A sidebar entry.
// Each flag is a fact of its own its owner sets (suggested, listed,
// offered hidden, a root of the Folders pane), not states of one thing.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, Serialize)]
pub struct Place {
    /// What the sidebar calls it, said where it is drawn; in English to
    /// agents and scripts (ADR-139, 7). What the user or the system named
    /// (a bookmark, a volume, a tag) is as written.
    pub title: Words,
    pub location: Location,
    pub icon: Option<String>,
    /// Sidebar section, e.g. `places`, `bookmarks`, `searches`, `tags`, `devices`.
    pub group: String,
    /// Free and total bytes, for volumes; filled in after a worker asked.
    pub space: Option<(u64, u64)>,
    /// A command that detaches the volume (the sidebar shows an eject button).
    pub eject: Option<Invocation>,
    /// Run this instead of opening `location`: a volume that must be mounted
    /// (or unlocked) first.
    pub activate: Option<Invocation>,
    /// Why the place cannot be opened as it is (a volume to mount, a
    /// bookmarked folder that is not there): the row is drawn as not
    /// available, with this as its tooltip, said where it is drawn.
    pub unavailable: Option<Words>,
    /// What its owner says of it beside its name (a tag's files counted,
    /// #68): a line of its tooltip, under where it leads, and what a
    /// screen reader says after its name. Said where it is drawn.
    pub tip: Option<Words>,
    /// What its owner is doing to it now ("Unlocking…", "Unmounting…"):
    /// the row says so in place of its details, and is not activated or
    /// ejected again until the owner publishes it without.
    pub busy: Option<Words>,
    /// The place's own items in its context menu (rename or remove a
    /// bookmark), with their arguments; the UI adds Open and Eject. `when`
    /// is not evaluated: the owner lists what applies to this place.
    pub menu: Vec<MenuItem>,
    /// The command that takes this place out of the sidebar (removes the
    /// bookmark, forgets the saved search), for a place the user kept: the
    /// pane's keep button runs it while the pane shows `location`.
    pub forget: Option<Invocation>,
    /// How the place is put in order among its group by dragging.
    pub reorder: Option<Reorder>,
    /// A color of the tags' palette ([`crate::metadata::TAG_COLORS`], by
    /// name): the place is a tag's, drawn as the tag's chip in that color,
    /// as the views draw tags, the chips of a group wrapping together.
    pub color: Option<String>,
    /// The tag it stands for, by its full name (`Places/France`): what its
    /// chip shows of it (the tag's own name, without its category) and
    /// what names it in a sentence, as data, never read back from its
    /// title (ADR-139).
    pub tag: Option<String>,
    /// Offered by its owner rather than kept by the user (a tag used
    /// often, while none is pinned): drawn fainter than the places kept.
    pub suggested: bool,
    /// Listed from what is in use now (what the tabs of the user's own
    /// windows show, in a dialog's window): nothing of it is arranged,
    /// hidden or taken out; it comes and goes with what lists it.
    pub listed: bool,
    /// What names the place among its group's for the user's arrangement
    /// of the sidebar (hidden, moved, renamed): a volume's filesystem, so
    /// that it is the same place mounted or not. Its location when `None`
    /// ([`Place::key`]).
    pub key: Option<String>,
    /// Offered but left out of the sidebar until the user shows it, from
    /// its group's menu: what udisks says not to show (an EFI partition).
    /// The user's choice wins either way.
    pub hidden: bool,
    /// How the user renames a place its owner keeps (a bookmark, a saved
    /// search, a tag): F2 in the sidebar runs it, as the place's menu item
    /// of the same command does.
    pub rename: Option<Invocation>,
    /// What a click with a modifier runs instead of opening it (a tag's
    /// pill: Shift narrows what is shown to its files too, Alt shows them
    /// in the folder shown), given the pane it acts on.
    pub clicks: Vec<Click>,
    /// How it is opened as to the pane's lens (ADR-109): with it, having
    /// none to say (a folder, a bookmark), or as it was kept (a saved
    /// search, a saved place and its filter).
    pub opens: Opens,
    /// A root of the Folders pane (ADR-154): Home, a mounted volume, a
    /// mounted server, which the tree shows as the top of its folders. Only
    /// one that is a folder at a path counts (`roots::folder_of`): the tree
    /// never mounts or connects.
    pub root: bool,
}

/// How a volume or a server not open now is opened again where it last
/// was, this run (`Registry::reopens`, ADR-149): what a pane whose folder
/// was there says, and the button it offers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Reopen {
    /// Where its folder was the last time it was open.
    pub at: std::path::PathBuf,
    /// What a pane whose folder is there says of it ("USB is not
    /// mounted"), said where it is drawn.
    pub title: Words,
    /// Its button ("Mount USB", "Connect to nas"), said where it is drawn.
    pub label: Words,
    /// What the button runs, given `pane` and `below`, the path below
    /// `at` the pane shows: its owner opens that folder in the pane once
    /// its own is back, in place of the step that could not show it.
    pub command: Invocation,
    /// What its owner does to it now ("Mounting…"): said in place of the
    /// button, which is not offered meanwhile.
    pub busy: Option<Words>,
}

impl Reopen {
    /// `below` as the command of a reopen takes it: names leading down
    /// from the folder brought back, refused otherwise (a root, `..`), so
    /// what it opens stays inside that folder.
    pub fn below(below: &std::path::Path) -> anyhow::Result<&std::path::Path> {
        use std::path::Component;
        anyhow::ensure!(
            below
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir)),
            crate::words!(
                registry_reopen_not_below = "{ $path } names no folder inside the one opened again",
                path = crate::words::Arg::Path(below.display().to_string()),
                note = "Said to an agent or a script: the folder asked to be opened again below a volume or server brought back (below) leads out of it."
            )
        );
        Ok(below)
    }
}

/// How a place is opened as to the pane's lens (ADR-109).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Opens {
    /// With the pane's lens: the place says no filter of its own.
    #[default]
    Lensed,
    /// As it was kept, the pane's lens left out: a search as its terms
    /// say, anything else filtered by this alone.
    AsKept(Option<String>),
}

/// A click on a place with modifiers held, and what it runs.
#[derive(Clone, Debug, Serialize)]
pub struct Click {
    /// `shift` or `alt`.
    pub modifier: String,
    pub command: Invocation,
}

impl Place {
    /// A place of `group` named `title`, with the theme icon `icon`
    /// (empty for none), leading to `location`: what every place says. One
    /// that says more sets it beside (`Place { eject, ..Place::new(…) }`).
    pub fn new(
        group: impl Into<String>,
        title: impl Into<Words>,
        icon: &str,
        location: Location,
    ) -> Self {
        Place {
            title: title.into(),
            location,
            icon: (!icon.is_empty()).then(|| icon.to_owned()),
            group: group.into(),
            space: None,
            eject: None,
            activate: None,
            unavailable: None,
            tip: None,
            busy: None,
            menu: Vec::new(),
            forget: None,
            reorder: None,
            color: None,
            tag: None,
            suggested: false,
            listed: false,
            key: None,
            hidden: false,
            rename: None,
            clicks: Vec::new(),
            opens: Opens::Lensed,
            root: false,
        }
    }

    /// What opening it runs in a pane: its own command (a volume to mount
    /// or unlock), or its location, as it opens (`opens`).
    pub fn open(&self) -> Invocation {
        if let Some(activate) = &self.activate {
            return activate.clone();
        }
        match &self.opens {
            Opens::Lensed => Invocation::navigate(&self.location),
            Opens::AsKept(filter) => Invocation::navigate(&self.location)
                .with("as_kept", true)
                .with("filter", filter.as_deref()),
        }
    }

    /// Whether it keeps `location` shown filtered by `filter` (the pane's,
    /// `None` for nothing): a place the user kept, of that place, filtered
    /// so (ADR-109). A bookmarked folder shown filtered is not it. A remote
    /// folder is kept by its address: ask `App::kept_place`, which compares
    /// through it.
    pub fn is_kept_as(&self, location: &Location, filter: Option<&str>) -> bool {
        self.forget.is_some() && location.same_place(&self.location) && self.filter() == filter
    }

    /// The filter a saved place is kept with (ADR-109); `None` for any
    /// other place.
    pub fn filter(&self) -> Option<&str> {
        match &self.opens {
            Opens::AsKept(Some(filter)) => Some(filter),
            Opens::AsKept(None) | Opens::Lensed => None,
        }
    }

    /// Whether it stands for its location itself: every place but a saved
    /// one, whose location is only where its filter applies (ADR-109). One
    /// that does not names no folder, starts no trail and is no scope.
    pub fn is_its_location(&self) -> bool {
        self.filter().is_none()
    }

    /// What names it in the user's arrangement of its group: its `key`,
    /// else its location.
    pub fn key(&self) -> String {
        self.key
            .clone()
            .unwrap_or_else(|| self.location.to_string())
    }
}

/// How a place moves among the places of its group that have one: `command`
/// moves this place (its arguments name it), with `"before"` set to the
/// `before` of the place it goes in front of, or left out for last.
#[derive(Clone, Debug, Serialize)]
pub struct Reorder {
    pub command: Invocation,
    /// This place as the `before` argument of the group's move command.
    pub before: serde_json::Value,
}

/// What keeps locations of one scheme in the sidebar: folders as
/// bookmarks, searches as saved searches; or any location shown with a
/// filter, as a saved place (`filtered`, ADR-109). The core `keep` command
/// runs `save` for what a pane shows, adding the pane's id, and `unkept`,
/// the filter it was shown with, when it keeps it plain for want of a
/// keeper of filters (`App::keeper_of`): its toast says so. Each place it
/// kept carries its own [`Place::forget`]. The words are the pane
/// button's.
#[derive(Clone, Debug, Serialize)]
pub struct Keeper {
    /// The [`Location::scheme`] it keeps (`path`, `query`), shown filtered
    /// by nothing.
    pub scheme: String,
    /// It keeps any location shown with a filter instead, whatever its
    /// scheme: a place kept with what filters it (ADR-109).
    pub filtered: bool,
    pub save: Invocation,
    /// "Bookmark this folder", said where it is drawn.
    pub save_title: Words,
    /// "Remove from bookmarks".
    pub forget_title: Words,
    /// Which of its scheme's locations it keeps (a tag folder of the home
    /// folder, not narrowed); all of them when `None`. The pane's button
    /// is offered, and `keep` runs, only where it does.
    #[serde(skip)]
    pub keeps: Option<fn(&Location) -> bool>,
}

impl Keeper {
    /// Whether it keeps `location` shown filtered by `filter` (the pane's,
    /// `None` for nothing).
    pub fn keeps(&self, location: &Location, filter: Option<&str>) -> bool {
        if self.filtered {
            return filter.is_some();
        }
        filter.is_none()
            && *self.scheme == *location.scheme
            && self.keeps.is_none_or(|keeps| keeps(location))
    }
}

/// Another way to see the folder a pane shows, a location of its own (a
/// folder's tags, ADR-032): a button at the end of the address, beside
/// the keep button, offered on a folder and on its own locations, lit on
/// these. It runs `command` either way.
#[derive(Clone, Debug, Serialize)]
pub struct Aspect {
    /// The [`Location::scheme`] of its locations (`tags`).
    pub scheme: String,
    /// A bundled symbolic icon, the button's.
    pub icon: String,
    /// Run with the pane: on a folder, shows it; on one of its locations,
    /// goes back to the folder that one is of (`tags.browse` with
    /// `toggle`), as the key bound to it does.
    pub command: Invocation,
    /// "Tags of this folder", said where it is drawn.
    pub open_title: Words,
    /// "Back to the folder".
    pub close_title: Words,
}

/// A menu contribution. `when` is a space-separated list of tokens that must
/// all hold (`selection`, `single`, `dir`, `file`, `empty` for the menu
/// opened on the background, and `folder` while the pane shows a folder
/// rather than a search or the shelf); `None` means always. An item about
/// the location rather than about files (Refresh, a view) says `empty`, so
/// the menu of a file stays about that file; one that needs the folder
/// itself (New Folder, Bookmark This Folder) says `empty folder`. A token
/// of alternatives, `selection|folder`, holds when either does.
///
/// Two tokens say what the selected entries are, as their names tell it
/// (no file is read): `kind:image` holds when every one is of that kind,
/// `has:image` when one at least is. The part after the colon is a kind
/// (`image`, `video`, `audio`, `document`, `archive`, `text`, … as the
/// desktop groups types, the query's `kind:`), a MIME type matched with
/// its parents and by any of its names (`text/plain` holds for source
/// code; `image/*`; a type's alias as well as its name), or an
/// extension (`.gpx`); several, after commas, when any of them will do
/// (`kind:application/pdf,image/jpeg`: every entry a PDF or a JPEG). A
/// file whose name says nothing is of no kind: it fails `kind:` and does
/// not count for `has:`. A third, `runs` (ADR-159), holds of one entry
/// the user may run by its mode (`Entry::may_run`) whose name types it as
/// what may be a program (`mime::may_be_a_program`: a program, a script,
/// an `AppImage`, or a name that says nothing). These are for menus: a key
/// binding's `when` is the pane's key context, which has no types. The
/// preview's menu (`preview`) reads the first two of the file it shows.
///
/// `submenu` moves a rarely used item under a row of that name, after the
/// other groups, which opens its items beside it. `icon` names a bundled
/// symbolic icon.
///
/// `order` sorts items and groups them: the hundreds digit is the group and
/// the UI draws a separator between groups. Every menu follows one
/// convention (ADR-099), by what is done to what the menu is about:
/// 0xx open it (open, open with, a new tab, a terminal there), 1xx copy
/// and keep it (cut, copy, its path, paste, the shelf, bookmarks), 2xx
/// change it (rename, move, the destructive at the group's end, 280 to
/// 299: remove, trash, delete, eject), 3xx make or find from it (a new
/// folder, file or tab, extract, compress, find similar), 4xx the views
/// and tools it opens (search here, usage, refresh, a server's settings),
/// 5xx describe it (tags, ratings, comments, a picture's position: what
/// is said of a file, kept apart from what is done to it), 9xx the menu's
/// end (the shell's Properties). A submenu's row stands where its first
/// item's order puts it.
///
/// `drop` is the menu a drop in a folder asks with (`core.drop_asks`):
/// after Move, Copy and Link Here (0xx) and before Cancel (9xx), so its
/// items are ordered 100 to 899. Its `when` reads what was dropped, not
/// the selection (the tokens about files and their types), and its
/// command runs with `entries`, what was dropped, and `dest`, the folder
/// it was dropped in: Extract Here, given an archive.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MenuItem {
    /// `context`, `main`, `drop`, `sidebar:<group>` (the menu of a sidebar
    /// group's heading: what its owners add there, Add Server… in
    /// `network`; first, ordered -999 to -1, a group of their own before
    /// Fold), or a plugin-defined menu id.
    pub menu: String,
    /// What its row says, said where it is drawn; in English to agents
    /// and scripts (ADR-139, 7).
    pub title: Words,
    pub command: Invocation,
    pub when: Option<String>,
    pub order: i32,
    /// The icon its row shows, named as [`Icon`] reads it: one of Skwir's
    /// own, or `theme:` and a name of the desktop's icon theme.
    pub icon: Option<String>,
    /// The submenu it is folded into, which opens beside its row.
    pub submenu: Option<Submenu>,
    /// Whether it is on: a check, or the value chosen among its
    /// `choice`'s. `None` for an item that is no state. Said by the menu,
    /// never written into the title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<Check>,
    /// The choice it is one value of: the items of one menu, or of one
    /// submenu, with the same choice are drawn together, as one row where
    /// their looks allow it (`Choice`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<Choice>,
    /// A color of the tags' palette ([`crate::metadata::TAG_COLORS`], by
    /// name), as [`Place::color`]: the item is a tag's, its title drawn as
    /// the tag's chip, as every view draws tags; a value of a choice drawn
    /// as colors (`ChoiceLook::Colors`) is a swatch of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// What it is, where what it runs does not say it: a check whose
    /// command may be written otherwise while the menu is open (a tag, by
    /// the spelling its files have once they are read), or two items that
    /// are one (its dot and its check in the submenu). Items of one menu
    /// with the same are pressed, turned and followed as one. `None`, what
    /// it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same: Option<String>,
}

/// A submenu: what the items folded into it meet by, its id, and the
/// words its row says. Items of several owners meet by the id, never by
/// the words (ADR-139, 8): a submenu several plugins fill is core's
/// ([`submenus`]); one a single owner fills is that owner's, its id
/// prefixed by the owner's (`remote.thumbnails`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Submenu {
    pub id: Cow<'static, str>,
    /// What its row says, said where it is drawn.
    pub title: Words,
    /// The icon its row shows, named as [`Icon`] reads it; without one,
    /// that of its first item that has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

impl Submenu {
    /// The submenu `id`, its row saying `title`.
    pub fn new(id: impl Into<Cow<'static, str>>, title: impl Into<Words>) -> Self {
        Submenu {
            id: id.into(),
            title: title.into(),
            icon: None,
        }
    }

    /// Its row shows `icon` (see [`Submenu::icon`]).
    #[must_use]
    pub fn with_icon(mut self, icon: &Icon) -> Self {
        self.icon = Some(icon.named());
        self
    }

    /// The submenu `id` others fill and name, joined by an item that has
    /// no words for it (an action of the user's put in Open With): the
    /// menu says it as an item naming it does, and where none of the
    /// menu's items does (its owner turned off), the item stands in the
    /// menu itself.
    pub fn joining(id: impl Into<Cow<'static, str>>) -> Self {
        Submenu {
            id: id.into(),
            title: Words::default(),
            icon: None,
        }
    }
}

/// An icon a menu's row or a submenu's shows, as its `icon` names it: one
/// of Skwir's own, bundled and symbolic, drawn in the menu's ink, by its
/// name (`archive`); or one of the desktop's icon theme, as a place's is
/// (`theme:` and its name, `theme:gimp`), drawn where the system has such
/// themes. A user's choice (a custom action's) is kept so too.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Own(String),
    Theme(String),
}

impl Icon {
    const THEME: &'static str = "theme:";

    /// The icon `named` names, if it names one: a theme's name is letters,
    /// digits and `.`, `_`, `-`, `+` (no path: a theme looks a path up as
    /// that file), as is one of Skwir's own.
    pub fn read(named: &str) -> Option<Icon> {
        let named = named.trim();
        let (name, theme) = match named.strip_prefix(Self::THEME) {
            Some(name) => (name, true),
            None => (named, false),
        };
        let valid = !name.is_empty()
            && !name.starts_with('.')
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b));
        valid.then(|| {
            if theme {
                Icon::Theme(name.to_owned())
            } else {
                Icon::Own(name.to_owned())
            }
        })
    }

    /// How it is named, as [`Icon::read`] reads it.
    pub fn named(&self) -> String {
        match self {
            Icon::Own(name) => name.clone(),
            Icon::Theme(name) => format!("{}{name}", Self::THEME),
        }
    }
}

/// A section of the sidebar ([`Place::group`]): what the places of several
/// owners meet by, its id; its heading's words are core's
/// ([`groups::words_of`], ADR-139, 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: &'static str,
}

/// The sidebar's sections: places come only from plugins built in, so
/// these are all there are.
pub mod groups {
    use super::Group;

    pub const PLACES: Group = Group { id: "places" };
    pub const BOOKMARKS: Group = Group { id: "bookmarks" };
    /// Saved searches and the places kept with their filters (ADR-109).
    pub const SEARCHES: Group = Group { id: "searches" };
    pub const TAGS: Group = Group { id: "tags" };
    pub const DEVICES: Group = Group { id: "devices" };
    pub const NETWORK: Group = Group { id: "network" };
    /// The window's open tabs, the shell's own.
    pub const TABS: Group = Group { id: "tabs" };
    /// The folders the program whose dialog a window answers last chose
    /// in (ADR-144, 8), the shell's own.
    pub const RECENT_FOLDERS: Group = Group {
        id: "recent_folders",
    };
    /// What the tabs of the user's own windows show, in a window answering
    /// another program's dialog (ADR-144, 8), the shell's own.
    pub const SKWIR_TABS: Group = Group { id: "skwir_tabs" };
    /// The tree of folders, while it is a section of its own (ADR-155,
    /// 3), the shell's own.
    pub const FOLDERS: Group = Group { id: "folders" };
    pub const ALL: [Group; 10] = [
        PLACES,
        BOOKMARKS,
        SEARCHES,
        TAGS,
        DEVICES,
        NETWORK,
        TABS,
        RECENT_FOLDERS,
        SKWIR_TABS,
        FOLDERS,
    ];

    /// The words the heading of the section `id` says: `None` for a
    /// section core does not own.
    pub fn words_of(id: &str) -> Option<crate::words::Words> {
        use crate::words;
        Some(match id {
            "places" => words!(
                registry_group_places = "Places",
                note = "A heading of the sidebar: the home folder, the desktop, the trash and other places."
            ),
            "bookmarks" => words!(
                registry_group_bookmarks = "Bookmarks",
                note = "A heading of the sidebar: folders the user keeps there."
            ),
            "searches" => words!(
                registry_group_saved = "Saved",
                note =
                    "A heading of the sidebar: saved searches and places kept with their filters."
            ),
            "tags" => words!(
                registry_group_tags = "Tags",
                note = "A heading of the sidebar: the tags given to files."
            ),
            "devices" => words!(
                registry_group_devices = "Devices",
                note = "A heading of the sidebar: drives, phones and other volumes."
            ),
            "network" => words!(
                registry_group_network = "Network",
                note = "A heading of the sidebar: servers and shares."
            ),
            "tabs" => words!(
                registry_group_tabs = "Tabs",
                note = "A heading of the sidebar: the window's open tabs."
            ),
            "skwir_tabs" => words!(
                registry_group_skwir_tabs = "Skwir Tabs",
                note = "A heading of the sidebar in a window answering another program's Open or Save dialog: what the tabs of Skwir's own windows show."
            ),
            "folders" => words!(
                registry_group_folders = "Folders",
                note = "A heading of the sidebar: the tree of folders, Home, the drives and the servers, each unfolding (ADR-155)."
            ),
            "recent_folders" => words!(
                registry_group_recent_folders = "Recent Folders",
                note = "A heading of the sidebar in a window answering another program's Open or Save dialog: the folders that program last chose in."
            ),
            _ => return None,
        })
    }
}

/// The submenus several plugins fill (ADR-099's groups, ADR-139, 8).
pub mod submenus {
    use super::Submenu;
    use crate::words;

    /// The ways to compress the selection: the archives' formats, a
    /// smaller copy.
    pub fn compress() -> Submenu {
        Submenu::new(
            "compress",
            words!(
                registry_compress = "Compress",
                note = "A submenu of a file's menu: the ways to compress it (archives' formats, a smaller copy)."
            ),
        )
    }

    /// The formats a copy of the selection is made in (ADR-179).
    pub fn convert_to() -> Submenu {
        Submenu::new(
            "convert_to",
            words!(
                registry_convert_to = "Convert To",
                note = "A submenu of a file's menu: the formats a copy of it can be made in (PNG, JPEG, PDF…)."
            ),
        )
    }

    /// What opens the selection: its applications, a command run on it.
    pub fn open_with() -> Submenu {
        Submenu::new(
            "open_with",
            words!(
                registry_open_with = "Open With",
                note = "A submenu of a file's menu: the applications that open it."
            ),
        )
    }

    /// The same, on a folder's background, for the folder.
    pub fn open_folder_with() -> Submenu {
        Submenu::new(
            "open_folder_with",
            words!(
                registry_open_folder_with = "Open Folder With",
                note = "A submenu of a folder's background menu: the applications that open the folder."
            ),
        )
    }

    /// Searches for files like the one selected: of the same kind, day,
    /// size or tags (the query plugin's), and by meaning (an index of
    /// meaning's, while one is on).
    pub fn find_similar() -> Submenu {
        Submenu::new(
            "find_similar",
            words!(
                registry_find_similar = "Find Similar",
                note = "A submenu of a file's menu: searches for files like the one selected (same kind, size, date, tags, meaning)."
            ),
        )
    }

    /// What finds below a folder what may go to the Trash, each a plan
    /// reviewed before anything moves (#58): duplicates, pictures that
    /// look alike, empty folders. On a folder's menu, and Usage's Clean Up
    /// (`MenuSource::fills`).
    pub fn clean_up() -> Submenu {
        Submenu::new(
            CLEAN_UP,
            words!(
                registry_clean_up = "Clean Up",
                note = "A submenu of a folder's menu and a button of Usage: what finds below the folder files that may go to the Trash (duplicates, similar pictures, empty folders), each reviewed before anything moves."
            ),
        )
    }

    /// [`clean_up`]'s id.
    pub const CLEAN_UP: &str = "clean_up";

    /// The selection's tags: the editor, each tag as a check, the tags
    /// written into names.
    pub fn tags() -> Submenu {
        Submenu::new(
            "tags",
            words!(
                registry_tags = "Tags",
                note = "A submenu of a file's menu: its tags, each a check, and the tags editor."
            ),
        )
    }
}

/// Whether a [`MenuItem`] is on.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    Off,
    On,
    /// On for some of what it is about and not the rest: a tag some of
    /// the selected files have. Drawn as a dash; pressing it turns it on.
    Partly,
    /// Not known: a tag of files whose tags are not read yet, which none of
    /// those read has. Never shown as off; pressing it turns it on.
    Unknown,
}

/// A setting among values, each one a [`MenuItem`] that sets it
/// (`MenuItem::choice`), the value set `checked`; or, by its look
/// ([`ChoiceLook::Tags`]), tags on one row, each `checked` by itself.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Choice {
    /// Which choice it is (`tags.rating`): its values meet by it, never by
    /// their words (ADR-139, 8).
    pub id: String,
    /// What it sets: the name its row says ("Color", "Rating"), said
    /// where it is drawn.
    pub name: Words,
    #[serde(default)]
    pub look: ChoiceLook,
}

/// How a choice's values are told apart, which decides how it is drawn.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChoiceLook {
    /// By their icons, their titles said by tooltips: a row of buttons
    /// after the choice's name, up to five. Values that need their words
    /// (one without an icon, or more of them) are rows, each checked or
    /// not; a submenu they fill says the one chosen on its own row.
    #[default]
    Icons,
    /// By their colors (`MenuItem::color`), none for a color found
    /// otherwise (from a tag's name): a row of swatches.
    Colors,
    /// By stars: the values from the most to none, a row of stars filled
    /// up to the value chosen. The last value is none: pressing the star
    /// chosen chooses it.
    Stars,
    /// By the tags they are (`MenuItem::color`, their title the tag): a
    /// row of dots, each on or off by itself (`MenuItem::checked`), not one
    /// of them at a time. Pressing one turns it over, its command told the
    /// state it sets (`on`), and the menu stays open; the row after it, a
    /// submenu's, says what pressing the one pointed at does.
    Tags,
}

impl MenuItem {
    /// An item of `menu` titled `title`, with the bundled `icon` (empty for
    /// none), at `order`, running `command`: shown wherever its menu is.
    pub fn new(
        menu: &str,
        title: impl Into<Words>,
        icon: &str,
        order: i32,
        command: Invocation,
    ) -> Self {
        MenuItem {
            menu: menu.to_owned(),
            title: title.into(),
            command,
            when: None,
            order,
            icon: (!icon.is_empty()).then(|| icon.to_owned()),
            submenu: None,
            checked: None,
            choice: None,
            color: None,
            same: None,
        }
    }

    /// The same as every item of its menu so named, whatever each runs
    /// ([`MenuItem::same`]).
    #[must_use]
    pub fn same_as(mut self, what: impl Into<String>) -> Self {
        self.same = Some(what.into());
        self
    }

    /// Shown only where `when` holds.
    #[must_use]
    pub fn when(mut self, when: &str) -> Self {
        self.when = Some(when.to_owned());
        self
    }

    /// Folded into `submenu`, which opens beside its row.
    #[must_use]
    pub fn submenu(mut self, submenu: Submenu) -> Self {
        self.submenu = Some(submenu);
        self
    }

    /// The id of the submenu it is folded into.
    pub fn submenu_id(&self) -> Option<&str> {
        self.submenu.as_ref().map(|submenu| &*submenu.id)
    }

    /// On or off: a check (`MenuItem::checked`).
    #[must_use]
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(if on { Check::On } else { Check::Off });
        self
    }

    /// A tag's, of the palette's `color` (`MenuItem::color`).
    #[must_use]
    pub fn colored(mut self, color: &str) -> Self {
        self.color = Some(color.to_owned());
        self
    }

    /// On for some of what it is about, not the rest (`Check::Partly`).
    #[must_use]
    pub fn partly(mut self) -> Self {
        self.checked = Some(Check::Partly);
        self
    }

    /// Not known to be on or off (`Check::Unknown`).
    #[must_use]
    pub fn unknown(mut self) -> Self {
        self.checked = Some(Check::Unknown);
        self
    }

    /// One of the tags of the row `id`, named `name`: a dot of its color
    /// (`MenuItem::color`), on or off by itself (`ChoiceLook::Tags`), its
    /// state set apart (`checked`, `partly`, `unknown`).
    #[must_use]
    pub fn in_row(mut self, id: &str, name: impl Into<Words>) -> Self {
        self.choice = Some(Choice {
            id: id.to_owned(),
            name: name.into(),
            look: ChoiceLook::Tags,
        });
        self
    }

    /// Whether it is on: checked, or the value chosen.
    pub fn is_on(&self) -> bool {
        self.checked == Some(Check::On)
    }

    /// One value of the choice `id`, its row saying `name`, drawn as
    /// `look` says, `chosen` or not.
    #[must_use]
    pub fn value_of(
        mut self,
        id: &str,
        name: impl Into<Words>,
        look: ChoiceLook,
        chosen: bool,
    ) -> Self {
        self.choice = Some(Choice {
            id: id.to_owned(),
            name: name.into(),
            look,
        });
        self.checked(chosen)
    }

    /// The item as the window sends it to itself (a menu source's answer,
    /// [`menu_answer`]): its words as their data (`Words::to_data`), read
    /// back as the words they are, where `Serialize` writes English for
    /// agents.
    pub fn to_data(&self) -> serde_json::Value {
        let mut value = serde_json::to_value(self).unwrap_or_default();
        value["title"] = self.title.to_data();
        if let Some(submenu) = &self.submenu {
            value["submenu"]["title"] = submenu.title.to_data();
        }
        if let Some(choice) = &self.choice {
            value["choice"]["name"] = choice.name.to_data();
        }
        value
    }
}

/// A menu source's answer (`{"items": […]}`, [`MenuSource`]), its items'
/// words as data (`MenuItem::to_data`): the menu says them in the window's
/// language.
pub fn menu_answer(items: &[MenuItem]) -> serde_json::Value {
    let items: Vec<serde_json::Value> = items.iter().map(MenuItem::to_data).collect();
    serde_json::json!({ "items": items })
}

/// [`menu_answer`] of a source still reading what it answers of: it says
/// so (`"more": true`), and moves its revision once it has read it. A
/// check pressed stands until then: what is answered meanwhile may be
/// what was so before the press.
pub fn menu_answer_so_far(items: &[MenuItem]) -> serde_json::Value {
    let mut answer = menu_answer(items);
    answer["more"] = true.into();
    answer
}

/// The menus open that asked a source ([`MenuSource::held_by`]): what its
/// owner holds or reads for them alone is let go of once there is none.
#[derive(Clone)]
pub struct MenusOpen(Arc<Open>);

struct Open {
    menus: AtomicUsize,
    closed: Box<dyn Fn() + Send + Sync>,
}

impl MenusOpen {
    /// None yet; `closed` is called as the last one closes.
    pub fn new(closed: impl Fn() + Send + Sync + 'static) -> Self {
        MenusOpen(Arc::new(Open {
            menus: AtomicUsize::new(0),
            closed: Box::new(closed),
        }))
    }

    /// Whether a menu that asked is open.
    pub fn any(&self) -> bool {
        self.0.menus.load(Ordering::Acquire) > 0
    }

    /// A menu that asks, open until what this returns is dropped.
    pub fn hold(&self) -> MenuOpen {
        self.0.menus.fetch_add(1, Ordering::AcqRel);
        MenuOpen(Arc::clone(&self.0))
    }
}

impl std::fmt::Debug for MenusOpen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("MenusOpen")
            .field(&self.0.menus.load(Ordering::Relaxed))
            .finish()
    }
}

/// A menu open that asked a source ([`MenusOpen::hold`]).
#[must_use = "the menu is open while this is held"]
pub struct MenuOpen(Arc<Open>);

impl Drop for MenuOpen {
    fn drop(&mut self) {
        if self.0.menus.fetch_sub(1, Ordering::AcqRel) == 1 {
            (self.0.closed)();
        }
    }
}

/// Items of a menu that depend on what the owner knows when it opens
/// ("Open With Image Viewer"): the UI dispatches `command` with the pane
/// (`{"pane": id}`) each time the menu opens where `when` holds (the same
/// tokens as [`MenuItem::when`]), and adds the [`MenuItem`]s it answers
/// (`{"items": [...]}`, written by [`menu_answer`] so their words come
/// back as words), whose own `when` is not evaluated.
///
/// The command runs on the UI thread while the menu opens: it answers from
/// what the owner keeps in memory, and refreshes that on a worker. An
/// answer of no items, or an error, leaves the menu as it would be without
/// the source; one with items takes the place of the static items whose
/// command is in `replaces`, which stay registered as the fallback and for
/// the palette.
///
/// What a worker learns after a menu opened (the system asked which
/// applications open a type, a Mac's Launch Services) fills the open menu
/// in: the owner moves `revision` once it knows more, and wakes the
/// window, which asks the menu's sources again with what they were asked
/// and shows their new answer in place (`menu::Refill` in the UI). Never
/// moved, the answer is the one the menu opened with, but for a check
/// pressed: once the plan it began ended, and what follows plans was told
/// (`Executor::observe`), its source is asked again, and says what is so,
/// or that it reads it (`menu_answer_so_far`).
#[derive(Clone, Debug, Serialize)]
pub struct MenuSource {
    /// Which menu: `context` (the files', like [`MenuItem::menu`]),
    /// `place` (a sidebar place's, asked with its `location`), `tag` (a
    /// tag's where it is shown outside a tag location, asked with `tags`).
    pub menu: String,
    pub when: Option<String>,
    pub command: Invocation,
    pub replaces: Vec<Invocation>,
    /// The submenu every item it answers is folded into, said ahead: a
    /// part of the window that offers that submenu alone (Usage's Clean
    /// Up) asks only the sources that fill it, with `pane` and, where it
    /// is about a folder of its own, `folder` (Usage's measured folder,
    /// for a selection that names none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fills: Option<String>,
    /// Moved by the owner when what it would answer changed.
    #[serde(skip)]
    pub revision: Arc<AtomicU64>,
    /// The menus open that asked it, for an owner that holds something for
    /// them ([`MenuSource::held_by`]).
    #[serde(skip)]
    pub open: Option<MenusOpen>,
}

impl MenuSource {
    /// A source of `menu`'s items, answered by `command` where `when`
    /// holds, in place of `replaces`, its revision its own.
    pub fn new(
        menu: &str,
        when: Option<&str>,
        command: Invocation,
        replaces: Vec<Invocation>,
    ) -> Self {
        MenuSource {
            menu: menu.into(),
            when: when.map(Into::into),
            command,
            replaces,
            fills: None,
            revision: Arc::default(),
            open: None,
        }
    }

    /// Every item it answers is folded into `submenu` ([`MenuSource::fills`]).
    #[must_use]
    pub fn fills(mut self, submenu: &Submenu) -> Self {
        self.fills = Some(submenu.id.to_string());
        self
    }

    /// Its revision, shared with the owner, who moves it.
    #[must_use]
    pub fn moved_by(mut self, revision: &Arc<AtomicU64>) -> Self {
        self.revision = Arc::clone(revision);
        self
    }

    /// The menus open that asked it are counted in `open`, shared with the
    /// owner: a menu holds it from just before it first asks until it
    /// closes.
    #[must_use]
    pub fn held_by(mut self, open: &MenusOpen) -> Self {
        self.open = Some(open.clone());
        self
    }
}

/// A plugin's rows in Properties (ADR-058). `command`, dispatched on a
/// worker with `entries` (the entry Properties shows, as an `EntryRef`),
/// answers `{ "rows": [Property] }`. Properties asks when it shows
/// another entry, and again when `revision` moves: the plugin moves it
/// when what it would answer changed (a checksum computed, a default
/// application chosen). An error, or an answer it cannot read, is no rows.
#[derive(Clone, Debug)]
pub struct PropertySource {
    pub command: Invocation,
    pub revision: Arc<AtomicU64>,
    /// Whether it is also given `mime`, the type the panel settled for the
    /// entry (from what the preview read of it, ADR-101): it is asked once
    /// the type is settled, and never reads the file again to type it.
    /// Where no preview is read to settle it (Properties alone), it is
    /// asked at once without `mime`, and reads the head itself.
    pub typed: bool,
    /// The rows it answers for every entry of a kind, said ahead: while it
    /// is asked, Properties shows them labelled and empty, so its answer
    /// fills them in and moves nothing (ADR-058).
    pub places: Vec<PropertyPlace>,
}

/// A row a [`PropertySource`] answers for every entry of a kind, as its
/// answer names it: its group by key ([`Property::group`]), the heading of
/// a source's own group, its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertyPlace {
    pub group: String,
    pub heading: Option<Words>,
    pub label: Words,
    /// Its group ships folded ([`Property::folded`]).
    pub folded: bool,
    pub of: PlaceOf,
}

/// Properties' own groups (ADR-058), by key: what the window's rows and a
/// source's meet by ([`Property::group`]), the same in every language, as
/// the window remembers what is folded (ADR-139, 8). Their headings are
/// core's ([`property_groups::words_of`]); a source's own group is its
/// key, headed by its rows' [`Property::heading`].
pub mod property_groups {
    use crate::words;
    use crate::words::Words;

    pub const GENERAL: &str = "General";
    pub const NOTES: &str = "Notes";
    pub const SOURCE: &str = "Source";
    pub const LOCATION: &str = "Location";
    pub const PERMISSIONS: &str = "Permissions";
    pub const TIMES: &str = "Times";
    pub const MORE: &str = "More";
    pub const SELECTION: &str = "Selection";
    /// The Permissions group of several entries: what they share, apart
    /// from the Permissions of the entry the cursor is on.
    pub const SHARED_PERMISSIONS: &str = "Shared permissions";
    pub const VOLUME: &str = "Volume";
    pub const CONTENT: &str = "Content";

    /// The heading of the group known by `key`; `None` for one Properties
    /// does not make (a source's own).
    pub fn words_of(key: &str) -> Option<Words> {
        Some(match key {
            GENERAL => words!(
                properties_general = "General",
                note = "A group's heading in Properties: the file's size and what it takes."
            ),
            NOTES => words!(
                properties_notes = "Notes",
                note = "A group's heading in Properties: the file's tags, rating and comment."
            ),
            SOURCE => words!(
                properties_source = "Source",
                note = "A group's heading in Properties: where a download came from."
            ),
            LOCATION => words!(
                properties_location = "Location",
                note = "A group's heading in Properties: the file's path and folder."
            ),
            PERMISSIONS => words!(
                properties_permissions = "Permissions",
                note = "A group's heading in Properties: who owns the file and who may use it."
            ),
            TIMES => words!(
                properties_times = "Times",
                note =
                    "A group's heading in Properties: when the file changed, was made, was read."
            ),
            MORE => words!(
                properties_more = "More",
                note = "A group's heading in Properties: what plugins or the user attached to the file beside the rest."
            ),
            SELECTION => words!(
                properties_selection = "Selection",
                note = "A group's heading in Properties, with several items selected: how many, what they weigh."
            ),
            SHARED_PERMISSIONS => words!(
                properties_shared_permissions = "Shared permissions",
                note = "A group's heading in Properties, with several items selected: the owner, group and access they share."
            ),
            VOLUME => words!(
                properties_volume = "Volume",
                note = "A group's heading in Properties: the drive the file is on."
            ),
            CONTENT => words!(
                properties_content = "Content",
                note = "A group's heading in Properties: what the file says of itself (a picture's camera, a document's author)."
            ),
            _ => return None,
        })
    }
}

/// What a [`PropertyPlace`] is answered for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceOf {
    /// A file whose bytes are read: not a folder, nor a pipe, a socket, a
    /// device or a link that leads nowhere (`Entry::content`).
    Files,
    /// A folder, or a link to one.
    Folders,
}

impl PropertySource {
    /// A source answered by `command`, with a revision of its own.
    pub fn new(command: Invocation) -> Self {
        PropertySource {
            command,
            revision: Arc::default(),
            typed: false,
            places: Vec::new(),
        }
    }

    /// Say that what it answers changed: Properties asks again.
    pub fn changed(&self) {
        self.revision
            .fetch_add(1, std::sync::atomic::Ordering::Release);
    }
}

/// A row a property source answers: the group it joins, by key (one of
/// Properties' own, [`property_groups`], or its own, headed by `heading`),
/// its label and value, and links after the value. The links show while
/// the pointer is on the row, unless `actions_shown` (they stop what runs)
/// or the value is empty (they are all it says). With `folded`, a group of
/// its own ships folded (what is seldom looked at: checksums), until the
/// user unfolds it; Properties names no plugin's group itself. With
/// `gist`, what the row says in short on its group's heading while the
/// group is folded.
///
/// What it says is words, said where Properties draws them: a source
/// answers its rows with [`Property::answer`], their words as data
/// (`words::data`), which read back as the words they are.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Property {
    pub group: String,
    /// The heading of the source's own group ("Checksums"); `None` for one
    /// of Properties' own, which core heads.
    #[serde(default, with = "crate::words::data::optional")]
    pub heading: Option<Words>,
    #[serde(with = "crate::words::data")]
    pub label: Words,
    /// What it says of the entry: Skwir's words ("Computing…"), or what
    /// the entry holds as written (a digest).
    #[serde(default, with = "crate::words::data")]
    pub value: Words,
    #[serde(default)]
    pub actions: Vec<PropertyAction>,
    #[serde(default)]
    pub actions_shown: bool,
    #[serde(default)]
    pub folded: bool,
    #[serde(default, with = "crate::words::data::optional")]
    pub gist: Option<Words>,
}

impl Property {
    /// A row of the group `group` (a key), saying `value` after `label`.
    pub fn new(group: impl Into<String>, label: impl Into<Words>, value: impl Into<Words>) -> Self {
        Property {
            group: group.into(),
            heading: None,
            label: label.into(),
            value: value.into(),
            actions: Vec::new(),
            actions_shown: false,
            folded: false,
            gist: None,
        }
    }

    /// A source's answer: `{ "rows": [Property] }`, each row's words as
    /// their data, so the window says them in its language; an agent
    /// reads each one's `english`.
    pub fn answer(rows: &[Property]) -> crate::command::Outcome {
        crate::command::Outcome::Value(serde_json::json!({ "rows": rows }))
    }
}

/// A link after a property's value: its words and what it runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PropertyAction {
    #[serde(with = "crate::words::data")]
    pub words: Words,
    pub command: Invocation,
}

/// A key binding. `keys` uses the `ctrl-shift-n` notation; chords are
/// space-separated. Plugins add their defaults to `Registry::keymap`, below
/// the shell's own keys; a key scheme adds its keys to `Registry::schemes`,
/// over the shell's (ADR-024, and `crate::keymap` for the user's).
#[derive(Clone, Debug, Serialize)]
pub struct KeyBinding {
    pub keys: String,
    pub command: Invocation,
    pub when: Option<String>,
}

/// What reads a filter's text into a test of what the listing knows
/// (`workspace::ReadFilter`); `None` when it cannot read it, and names
/// that hold the text are shown.
#[derive(Clone)]
pub struct FilterReader {
    pub read: Arc<dyn Fn(&str) -> Option<crate::workspace::ReadFilter> + Send + Sync>,
    /// What says whether a folder leads to what a lens keeps.
    pub leads: Option<LeadsBelow>,
}

/// What makes the keys a sort needs that core cannot read (ADR-130): for
/// a sort by a criterion and a group by another (or none), what a plugin
/// knows of the entries (a kind, a type's name, an owner's name, each
/// entry's group); `None` when it answers nothing of them.
#[derive(Clone)]
pub struct Sorter {
    pub keys: Arc<
        dyn Fn(
                crate::location::SortKey,
                Option<crate::location::SortKey>,
            ) -> Option<crate::grouping::Keys>
            + Send
            + Sync,
    >,
}

/// Whether the folder `dir`, or anything a search of it would find, is
/// what the lens `words` keep: `None` when it cannot tell (the work was
/// cancelled, the words no longer read, the folder cannot be read), and
/// the folder shows. Blocking: asked on a worker, the context's token
/// cancelling it, its `hidden_shown` the pane's.
pub type LeadsBelow = Arc<
    dyn Fn(&str, &std::path::Path, &crate::location::OpenContext) -> Option<bool> + Send + Sync,
>;

/// What a plugin keeps said about Skwir itself until it no longer holds
/// (ADR-142: a newer version is out): About says each under the version,
/// with its button, and More has a row for each beside About. The window
/// draws what it is given and names no plugin.
#[derive(Clone, Debug, PartialEq)]
pub struct News {
    /// What it says ("Skwir 0.6.2 is out").
    pub text: Words,
    /// Its button's label in About ("What's new").
    pub label: Words,
    /// What its button and its row run.
    pub command: Invocation,
}

/// All UI registries.
pub struct Registry {
    pub views: Contributions<ViewSpec>,
    pub panels: Contributions<PanelSpec>,
    pub places: Contributions<Place>,
    pub menus: Contributions<MenuItem>,
    pub menu_sources: Contributions<MenuSource>,
    /// Plugins' rows in Properties.
    pub property_sources: Contributions<PropertySource>,
    pub keymap: Contributions<KeyBinding>,
    /// A key scheme's bindings (the `vim` plugin's): over the shell's own
    /// and every plugin's defaults, whatever order plugins were enabled in.
    pub schemes: Contributions<KeyBinding>,
    pub keepers: Contributions<Keeper>,
    pub aspects: Contributions<Aspect>,
    /// What plugins know of the remotes mounted (ADR-077): each one's
    /// address, name and thumbnails, by its mount point.
    pub remotes: Contributions<crate::fs::reach::Known>,
    /// The volumes and servers not open now that were this run, each with
    /// how it is opened again where it was (ADR-149): what a pane whose
    /// folder was there offers in place of its files.
    pub reopens: Contributions<Reopen>,
    /// What the address field offers as it is typed in (ADR-098).
    pub suggesters: Contributions<crate::suggest::Suggester>,
    /// What reads the words typed over a folder into a test (ADR-098, the
    /// query plugin's); the first registered is asked.
    pub filter_readers: Contributions<FilterReader>,
    /// What makes the keys a pane's sort and groups need (ADR-130, the
    /// query plugin's); the first registered is asked. None, and nothing
    /// is grouped.
    pub sorters: Contributions<Sorter>,
    /// What a plugin keeps said about Skwir itself (ADR-142), for About
    /// and More.
    pub news: Contributions<News>,
    /// The passwords each plugin keeps in the keyring, as Settings ›
    /// Privacy lists and forgets them (`remembered`, ADR-172, 16).
    pub remembered: Contributions<crate::remembered::Remembered>,
    /// How far documents were read, while a plugin remembers it
    /// (`reading_progress`).
    pub reading: Contributions<Arc<crate::reading_progress::Reading>>,
    /// The names the user gave sidebar places (ADR-034), by group and
    /// `Place::key`: the sidebar publishes its arrangement's, so a tab, a
    /// toast and `tab.list` name a place as the sidebar does.
    titles: RwLock<std::collections::HashMap<(String, String), String>>,
    /// Counts the changes of `titles`: what names places keeps up with it.
    titles_revision: std::sync::atomic::AtomicU64,
    gate: Arc<OwnerGate>,
}

impl Default for Registry {
    fn default() -> Self {
        let gate = Arc::new(OwnerGate::default());
        Registry {
            views: Contributions::gated(Arc::clone(&gate)),
            panels: Contributions::gated(Arc::clone(&gate)),
            places: Contributions::gated(Arc::clone(&gate)),
            menus: Contributions::gated(Arc::clone(&gate)),
            menu_sources: Contributions::gated(Arc::clone(&gate)),
            property_sources: Contributions::gated(Arc::clone(&gate)),
            keymap: Contributions::gated(Arc::clone(&gate)),
            schemes: Contributions::gated(Arc::clone(&gate)),
            keepers: Contributions::gated(Arc::clone(&gate)),
            aspects: Contributions::gated(Arc::clone(&gate)),
            remotes: Contributions::gated(Arc::clone(&gate)),
            reopens: Contributions::gated(Arc::clone(&gate)),
            suggesters: Contributions::gated(Arc::clone(&gate)),
            filter_readers: Contributions::gated(Arc::clone(&gate)),
            sorters: Contributions::gated(Arc::clone(&gate)),
            news: Contributions::gated(Arc::clone(&gate)),
            remembered: Contributions::gated(Arc::clone(&gate)),
            reading: Contributions::gated(Arc::clone(&gate)),
            titles: RwLock::default(),
            titles_revision: std::sync::atomic::AtomicU64::new(0),
            gate,
        }
    }
}

impl Registry {
    /// Accept or refuse contributions from `owner`. The plugin host closes
    /// the gate before withdrawing a disabled plugin's items and opens it
    /// before registering an enabled one.
    pub fn set_owner_enabled(&self, owner: &str, enabled: bool) {
        self.gate.set_open(owner, enabled);
    }

    /// The gate every owner-tagged store of the app shares.
    pub fn gate(&self) -> Arc<OwnerGate> {
        Arc::clone(&self.gate)
    }

    /// The names the user gave sidebar places, by group and `Place::key`,
    /// in place of those published before.
    pub fn set_place_titles(&self, titles: std::collections::HashMap<(String, String), String>) {
        let mut kept = self.titles.write();
        if *kept != titles {
            *kept = titles;
            self.titles_revision
                .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        }
    }

    /// Changes whenever the names the user gave places do
    /// (`set_place_titles`): what reads `place_title` once per change keys
    /// on it.
    pub fn place_titles_revision(&self) -> u64 {
        self.titles_revision
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// What `location` is called as a sidebar place: the name the user
    /// gave it (as written), else its owner's (`Place::title`); `None` for
    /// a location the sidebar does not show.
    pub fn place_title(&self, location: &Location) -> Option<Words> {
        let place = self
            .places
            .find(|p| p.is_its_location() && p.location.same_place(location))?;
        Some(
            self.user_title(&place)
                .map_or(place.title, Words::as_written),
        )
    }

    /// The name the user gave `place` in the sidebar, if they renamed it.
    pub fn user_title(&self, place: &Place) -> Option<String> {
        self.titles
            .read()
            .get(&(place.group.clone(), place.key()))
            .cloned()
    }

    /// Whether the user named a place of `group`, mounted or not: what
    /// resetting the group takes back.
    pub fn names_in(&self, group: &str) -> bool {
        self.titles.read().keys().any(|(named, _)| named == group)
    }

    pub fn remove_owner(&self, owner: &str) {
        self.views.remove_owner(owner);
        self.panels.remove_owner(owner);
        self.places.remove_owner(owner);
        self.menus.remove_owner(owner);
        self.menu_sources.remove_owner(owner);
        self.property_sources.remove_owner(owner);
        self.keymap.remove_owner(owner);
        self.schemes.remove_owner(owner);
        self.keepers.remove_owner(owner);
        self.aspects.remove_owner(owner);
        self.remotes.remove_owner(owner);
        self.reopens.remove_owner(owner);
        self.suggesters.remove_owner(owner);
        self.filter_readers.remove_owner(owner);
        self.sorters.remove_owner(owner);
        self.news.remove_owner(owner);
        self.remembered.remove_owner(owner);
        self.reading.remove_owner(owner);
    }
}

#[cfg(test)]
mod tests {
    /// An owner contributing again stays where it stood among the others:
    /// a drive's row does not trade places with a vault's.
    #[test]
    fn contributing_again_moves_no_other_owner() {
        let list = super::Contributions::<u8>::default();
        list.replace_owner("places", [1, 2]);
        list.replace_owner("vaults", [10]);
        list.replace_owner("last", [20]);
        list.replace_owner("places", [1, 2, 3]);
        assert_eq!(list.all(), [1, 2, 3, 10, 20]);
        assert!(list.replace_owner_if_changed("vaults", vec![10, 11]));
        assert_eq!(list.all(), [1, 2, 3, 10, 11, 20]);
        list.replace_owner("vaults", []);
        assert_eq!(list.all(), [1, 2, 3, 20]);
    }

    /// An icon is one of Skwir's own or a theme's, by a name that is no
    /// path: a theme looks a path up as that file.
    #[test]
    fn an_icon_is_skwir_s_own_or_a_theme_s_and_never_a_path() {
        use super::Icon;
        assert_eq!(Icon::read("archive"), Some(Icon::Own("archive".into())));
        assert_eq!(
            Icon::read(" theme:org.gimp.GIMP "),
            Some(Icon::Theme("org.gimp.GIMP".into()))
        );
        assert_eq!(Icon::Theme("gimp".into()).named(), "theme:gimp");
        for refused in [
            "",
            "theme:",
            "theme:/etc/passwd",
            "../x",
            "a/b",
            "theme:.hidden",
            "a b",
        ] {
            assert_eq!(Icon::read(refused), None, "{refused}");
        }
    }

    use super::*;

    #[test]
    fn revision_changes_on_add_and_effective_removal_only() {
        let c = Contributions::<u32>::default();
        let r0 = c.revision();
        c.add("a", 1);
        let r1 = c.revision();
        assert_ne!(r0, r1);
        c.remove_owner("nobody");
        assert_eq!(c.revision(), r1);
        c.remove_owner("a");
        assert_ne!(c.revision(), r1);
    }

    /// What is said of Skwir told again unchanged moves nothing: no
    /// revision, so no window does anything for it; a change, or none
    /// after some, moves it.
    #[test]
    fn news_told_again_unchanged_moves_nothing() {
        let registry = Registry::default();
        let news = |text: &str| News {
            text: Words::as_written(text.to_owned()),
            label: Words::as_written("What's new".to_owned()),
            command: Invocation::new("ui.open_url"),
        };
        let c = &registry.news;
        assert!(c.replace_owner_if_changed("updates", vec![news("Skwir 0.6.2 is out")]));
        let r = c.revision();
        assert!(!c.replace_owner_if_changed("updates", vec![news("Skwir 0.6.2 is out")]));
        assert_eq!(c.revision(), r, "the same again");
        assert!(c.replace_owner_if_changed("updates", vec![news("Skwir 0.6.3 is out")]));
        assert!(c.replace_owner_if_changed("updates", Vec::new()));
        let r = c.revision();
        assert!(!c.replace_owner_if_changed("updates", Vec::new()));
        assert_eq!(c.revision(), r, "none, and none again");
        registry.set_owner_enabled("updates", false);
        assert!(!c.replace_owner_if_changed("updates", vec![news("late")]));
        assert!(c.all().is_empty());
    }

    #[test]
    fn replacing_is_one_step_and_a_closed_owner_is_refused() {
        let registry = Registry::default();
        let c = &registry.keymap;
        let binding = |keys: &str| KeyBinding {
            keys: keys.into(),
            command: Invocation::new("x"),
            when: None,
        };
        c.add("p", binding("a"));
        c.add("q", binding("b"));
        let r = c.revision();
        assert!(c.replace_owner("p", [binding("c"), binding("d")]));
        assert_eq!(c.revision(), r + 1);
        let keys: Vec<String> = c.all().into_iter().map(|b| b.keys).collect();
        assert_eq!(keys, ["c", "d", "b"], "where the first stood");

        registry.set_owner_enabled("p", false);
        registry.remove_owner("p");
        assert!(!c.add("p", binding("late")));
        assert!(!c.replace_owner("p", [binding("late")]));
        assert_eq!(c.all().len(), 1);
        registry.set_owner_enabled("p", true);
        assert!(c.add("p", binding("again")));
    }
}
