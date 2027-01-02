//! The orders places remember (ADR-132): a folder, or any place but a
//! search, the user asked to remember how it is sorted and grouped is
//! shown so wherever it is shown, the pane's own order set aside while it
//! is, and in the view it was shown in where that is one a folder may
//! remember (the list, the grid). What the user makes in skwir, kept in
//! the data file (ADR-057) under [`ORDERS`], one record a place.

use std::collections::BTreeMap;
use std::ops::Bound;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::app::{App, NotifyLevel};
use crate::grouping::{FoldedGroups, GroupBy};
use crate::location::{HiddenPlace, Location, SortKey, SortSpec};
use crate::op::Change;
use crate::scheduler::Priority;
use crate::settings::SettingSpec;

/// The data setting of the orders places remember: a list of records,
/// each a place (`at`) and its order.
pub const ORDERS: &str = "core.orders";

/// The orders places remember in the windows answering other programs'
/// dialogs, apart from the user's (ADR-145): records as `ORDERS` holds.
pub const DIALOG_ORDERS: &str = "core.chooser_orders";

/// The order a dialog's pane starts with, the one the last was left in
/// (ADR-145): the sort, the groups, hidden files and folders first.
pub const DIALOG_ORDER: &str = "core.chooser_order";

/// The order a window Skwir opens itself starts with (the first at the
/// start, one for a folder another program opens, one taking the place of
/// the last dialog or viewer, `App::close_window_apart`), the one the user
/// last chose (ADR-130, 11, amended 2026-12-10): the sort, the groups and
/// hidden files of the pane last changed in one of their windows. A window
/// opened from a pane takes that pane's.
pub const WINDOW_ORDER: &str = "core.window_order";

/// The user's choice that a window Skwir opens itself starts in the order
/// they last chose (`WINDOW_ORDER`): on by default; off, it starts as a new
/// pane does, by name, without groups, hidden files hidden. It rules no
/// window opened from a pane (`App::new_window`), which takes that pane's.
pub const NEW_WINDOWS_KEEP: &str = "core.new_windows_keep_order";

/// The data setting of the orders the user's windows remember, or the
/// dialogs' (`dialogs`).
pub fn key(dialogs: bool) -> &'static str {
    if dialogs { DIALOG_ORDERS } else { ORDERS }
}

/// What a place remembers of how it is shown: the sort and the groups,
/// each with its direction, and how its entries are arranged beside them,
/// folders first and where hidden entries stand (ADR-132, amended
/// 2026-12-16: the View menu's order, all of it). Hidden files shown stay
/// the pane's. A record written before says nothing of the arrangement
/// (`None`): the user's settings arrange it, in their windows, and the
/// dialogs' own in theirs (ADR-145).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub key: SortKey,
    pub ascending: bool,
    #[serde(default)]
    pub group: GroupBy,
    #[serde(default = "going_up")]
    pub group_ascending: bool,
    #[serde(default)]
    pub folders_first: Option<bool>,
    #[serde(default)]
    pub hidden_place: Option<HiddenPlace>,
}

fn going_up() -> bool {
    true
}

impl Order {
    /// The order `sort` shows, its arrangement included: what a place
    /// remembers.
    pub fn of(sort: SortSpec) -> Self {
        Self {
            folders_first: Some(sort.folders_first),
            hidden_place: Some(sort.hidden_place),
            ..Self::sorted(sort)
        }
    }

    /// The sort and the groups of `sort` alone, its arrangement left to
    /// whatever `applied` is given: a pane's own, set aside while a place
    /// shows its order, which takes the arrangement the pane is given when
    /// it comes back.
    pub fn sorted(sort: SortSpec) -> Self {
        Self {
            key: sort.key,
            ascending: sort.ascending,
            group: sort.group,
            group_ascending: sort.group_ascending,
            folders_first: None,
            hidden_place: None,
        }
    }

    /// `sort` in this order, what is not of it (hidden files, and the
    /// arrangement it does not say) left as it was.
    #[must_use]
    pub fn applied(self, sort: SortSpec) -> SortSpec {
        SortSpec {
            key: self.key,
            ascending: self.ascending,
            group: self.group,
            group_ascending: self.group_ascending,
            folders_first: self.folders_first.unwrap_or(sort.folders_first),
            hidden_place: self.hidden_place.unwrap_or(sort.hidden_place),
            ..sort
        }
    }
}

/// What a place remembers: its order, and the view it is shown in, a
/// view's id the shell knows (a view a folder may remember,
/// `ViewSpec::remembered`); none while it was remembered in a view that
/// is the pane's (the columns, the tree).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remembered {
    pub order: Order,
    pub view: Option<Arc<str>>,
    /// The groups folded there, of those `order` groups by (ADR-131, 2).
    pub folded: Option<FoldedGroups>,
    /// Skwir put the folder in the trash (or one holding it): what it
    /// remembers waits for the restore that brings it back, and goes once
    /// no item of the trash came from there and no folder is there
    /// (`forget_emptied`).
    pub trashed: bool,
}

/// One record as the data file keeps it.
#[derive(Serialize, Deserialize)]
struct Record {
    at: Location,
    key: SortKey,
    ascending: bool,
    #[serde(default)]
    group: GroupBy,
    #[serde(default = "going_up")]
    group_ascending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folders_first: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hidden_place: Option<HiddenPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    view: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::grouping::folded_as_read"
    )]
    folded: Option<FoldedGroups>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    trashed: bool,
}

/// The orders places remember, as the data file holds them: found by
/// place at once, and the folders at or below one in the time of what is
/// there, since a folder moves with what it holds.
#[derive(Clone, Debug, Default)]
pub struct Orders {
    /// By place, in the order they were remembered.
    by_place: IndexMap<Location, Remembered>,
    /// The folders among them by path, each with its place as kept. Path
    /// order compares components, so the folders at or below one are one
    /// run of it, found from it.
    paths: BTreeMap<PathBuf, Location>,
    /// Records that do not read (a later skwir's criterion, a hand edit),
    /// as written: kept when the list is written again.
    unread: Vec<toml::Value>,
    /// The setting holds no list: nothing is written over it.
    unreadable: bool,
}

impl Orders {
    /// The orders `value` (the data setting's) holds, read one record at a
    /// time: one that does not read is left out and kept as written.
    pub fn read(value: Option<toml::Value>) -> Self {
        let mut orders = Self::default();
        let records = match value {
            None => return orders,
            Some(toml::Value::Array(records)) => records,
            Some(_) => {
                tracing::warn!("{ORDERS} is not a list: no place's order is shown");
                orders.unreadable = true;
                return orders;
            }
        };
        for (at, record) in records.into_iter().enumerate() {
            match record.clone().try_into::<Record>() {
                Ok(read) => {
                    let order = Order {
                        key: read.key,
                        ascending: read.ascending,
                        group: read.group,
                        group_ascending: read.group_ascending,
                        folders_first: read.folders_first,
                        hidden_place: read.hidden_place,
                    };
                    let view = read.view.filter(|view| !view.is_empty()).map(Arc::from);
                    orders.put(
                        read.at,
                        Remembered {
                            order,
                            view,
                            folded: read.folded.filter(|f| {
                                !f.groups.is_empty() && Some(f.by) == order.group.key(order.key)
                            }),
                            trashed: read.trashed,
                        },
                    );
                }
                Err(error) => {
                    tracing::warn!(
                        record = at,
                        %error,
                        "a place's order does not read: left out, kept as written"
                    );
                    orders.unread.push(record);
                }
            }
        }
        orders
    }

    /// The list to write, those that did not read after the others; none
    /// where the setting held no list, which is not written over. The
    /// groups folded in a place on an encrypted volume (`private`) are left
    /// out, as a tab leaves them: named after what its files say (a tag, a
    /// letter, a folder), they are kept in memory alone (ADR-172, 4).
    pub fn to_value(&self, private: impl Fn(&Location) -> bool) -> Option<toml::Value> {
        if self.unreadable {
            return None;
        }
        let records = self
            .by_place
            .iter()
            .filter_map(|(at, kept)| {
                let order = kept.order;
                toml::Value::try_from(Record {
                    at: at.clone(),
                    key: order.key,
                    ascending: order.ascending,
                    group: order.group,
                    group_ascending: order.group_ascending,
                    folders_first: order.folders_first,
                    hidden_place: order.hidden_place,
                    view: kept.view.as_deref().map(str::to_owned),
                    folded: kept.folded.clone().filter(|_| !private(at)),
                    trashed: kept.trashed,
                })
                .map_err(|error| tracing::warn!(%at, %error, "a place's order is not written"))
                .ok()
            })
            .chain(self.unread.iter().cloned())
            .collect();
        Some(toml::Value::Array(records))
    }

    /// Whether the setting holds no list, so nothing is remembered.
    pub fn is_unreadable(&self) -> bool {
        self.unreadable
    }

    pub fn is_empty(&self) -> bool {
        self.by_place.is_empty()
    }

    pub fn len(&self) -> usize {
        self.by_place.len()
    }

    /// The order `at` remembers, if it remembers one.
    pub fn of(&self, at: &Location) -> Option<Order> {
        self.by_place.get(at).map(|kept| kept.order)
    }

    /// The view `at` remembers, if it remembers one.
    pub fn view_of(&self, at: &Location) -> Option<Arc<str>> {
        self.by_place.get(at).and_then(|kept| kept.view.clone())
    }

    /// The folded groups `at` remembers, if it remembers any.
    pub fn folded_of(&self, at: &Location) -> Option<FoldedGroups> {
        self.by_place.get(at).and_then(|kept| kept.folded.clone())
    }

    /// Remember `order` for `at`, the view it remembers kept, or forget
    /// all it remembers: whether that changed anything.
    pub fn set(&mut self, at: &Location, order: Option<Order>) -> bool {
        match (order, self.by_place.get_mut(at)) {
            (Some(order), Some(kept)) if kept.order == order => false,
            (Some(order), Some(kept)) => {
                if kept
                    .folded
                    .as_ref()
                    .is_some_and(|f| Some(f.by) != order.group.key(order.key))
                {
                    kept.folded = None;
                }
                kept.order = order;
                true
            }
            (Some(order), None) => {
                self.put(
                    at.clone(),
                    Remembered {
                        order,
                        view: None,
                        folded: None,
                        trashed: false,
                    },
                );
                true
            }
            (None, _) => self.take(at).is_some(),
        }
    }

    /// Remember `folded` for `at` where it remembers its order: whether that
    /// changed anything.
    pub fn set_folded(&mut self, at: &Location, folded: Option<FoldedGroups>) -> bool {
        let Some(kept) = self.by_place.get_mut(at) else {
            return false;
        };
        let folded = folded
            .filter(|f| !f.groups.is_empty() && Some(f.by) == kept.order.group.key(kept.order.key));
        if kept.folded == folded {
            return false;
        }
        kept.folded = folded;
        true
    }

    /// Remember `view` as the one `at` is shown in, or none, where `at`
    /// remembers its order: whether that changed anything.
    pub fn set_view(&mut self, at: &Location, view: Option<Arc<str>>) -> bool {
        match self.by_place.get_mut(at) {
            Some(kept) if kept.view != view => {
                kept.view = view;
                true
            }
            _ => false,
        }
    }

    /// Follow what a plan changed, an undo's or a redo's too: a folder
    /// renamed or moved takes along what it and the folders it holds
    /// remember, two names swapped exchange theirs, and what is deleted
    /// for good forgets them. A folder trashed keeps them, said trashed,
    /// for the restore that brings it back where it was, which says them
    /// shown again; once the trash no longer holds it, they go
    /// (`forget_emptied`). Whether any changed.
    pub fn follow(&mut self, changes: &[Change]) -> bool {
        if self.paths.is_empty() {
            return false;
        }
        let mut any = false;
        for change in changes {
            any |= match change {
                Change::Rename { from, to } | Change::Move { from, to } => self.moved(from, to),
                Change::Swap { a, b } => self.swapped(a, b),
                Change::Delete { path } | Change::Remove { path } => {
                    !self.taken_below(path).is_empty()
                }
                Change::Trash { path } => self.said_trashed(path, true),
                Change::Restore { path } => self.said_trashed(path, false),
                _ => false,
            };
        }
        any
    }

    /// Say what `folder` and the folders below it remember trashed, or
    /// not: whether any changed.
    fn said_trashed(&mut self, folder: &Path, trashed: bool) -> bool {
        let mut any = false;
        for at in self.below(folder) {
            if let Some(kept) = self.by_place.get_mut(&at)
                && kept.trashed != trashed
            {
                kept.trashed = trashed;
                any = true;
            }
        }
        any
    }

    /// The folders remembered as trashed (`Remembered::trashed`).
    pub fn trashed(&self) -> Vec<PathBuf> {
        self.paths
            .iter()
            .filter(|(_, at)| self.by_place.get(*at).is_some_and(|kept| kept.trashed))
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// Take in what a look at the trash found (`emptied`, on a worker): of
    /// the folders remembered trashed, those back where they were are no
    /// longer trashed, and those that are nowhere, neither there nor in
    /// the trash, forget what they remember. Whether any changed.
    pub fn forget_emptied(&mut self, found: &Emptied) -> bool {
        let mut any = false;
        for path in &found.back {
            any |= self.said_trashed(path, false);
        }
        for path in &found.gone {
            if let Some(at) = self.paths.get(path).cloned()
                && self.by_place.get(&at).is_some_and(|kept| kept.trashed)
            {
                self.take(&at);
                any = true;
            }
        }
        any
    }

    /// The folder at `from` is now at `to`: it, and every folder it holds,
    /// remembers its order there. Whether any did.
    pub fn moved(&mut self, from: &Path, to: &Path) -> bool {
        let taken = self.taken_below(from);
        let any = !taken.is_empty();
        for (path, kept) in taken {
            if let Some(path) = moved_path(&path, from, to) {
                self.put(Location::from_path(path), kept);
            }
        }
        any
    }

    /// The folders at `a` and `b` exchanged names: each, with what it
    /// holds, remembers its order at the other's. Whether any did.
    fn swapped(&mut self, a: &Path, b: &Path) -> bool {
        let at_a = self.taken_below(a);
        let at_b = self.taken_below(b);
        let any = !at_a.is_empty() || !at_b.is_empty();
        for (path, kept) in at_a {
            if let Some(path) = moved_path(&path, a, b) {
                self.put(Location::from_path(path), kept);
            }
        }
        for (path, kept) in at_b {
            if let Some(path) = moved_path(&path, b, a) {
                self.put(Location::from_path(path), kept);
            }
        }
        any
    }

    /// The places of `folder` and of the folders below it that remember:
    /// in the time of what is there, found from it.
    fn below(&self, folder: &Path) -> Vec<Location> {
        self.paths
            .range::<Path, _>((Bound::Included(folder), Bound::Unbounded))
            .take_while(|(path, _)| path.starts_with(folder))
            .map(|(_, at)| at.clone())
            .collect()
    }

    /// Take out what `folder` and the folders below it remember, each
    /// with its path: in the time of what is there, found from it.
    fn taken_below(&mut self, folder: &Path) -> Vec<(PathBuf, Remembered)> {
        self.below(folder)
            .into_iter()
            .filter_map(|at| {
                let path = at.path()?;
                self.paths.remove(&path)?;
                let kept = self.by_place.shift_remove(&at)?;
                Some((path, kept))
            })
            .collect()
    }

    /// Remember `kept` at `at`, in place of what it remembered.
    fn put(&mut self, at: Location, kept: Remembered) {
        if let Some(path) = at.path() {
            self.paths.insert(path, at.clone());
        }
        self.by_place.insert(at, kept);
    }

    fn take(&mut self, at: &Location) -> Option<Remembered> {
        if let Some(path) = at.path() {
            self.paths.remove(&path);
        }
        self.by_place.shift_remove(at)
    }
}

/// Declare what places remember and take it in; from now on a plan that
/// renames, moves, swaps or deletes a folder (an undo's and a redo's too)
/// takes along, or forgets, what it and the folders it holds remember.
pub(crate) fn register(app: &App) {
    app.settings.declare(SettingSpec::data(
        ORDERS,
        crate::words!(
            orders_kept = "The orders places remember (ADR-132), each { $fields }: shown so in every pane",
            fields = "{ at, key, ascending, group, group_ascending, folders_first, hidden_place }",
            note = "What a setting holds, read in the settings file and by agents: the fields of each record, as written."
        ),
        toml::Value::Array(Vec::new()),
    ));
    app.settings.declare(SettingSpec::data(
        DIALOG_ORDERS,
        crate::words!(
            orders_kept_dialogs = "The orders places remember in the windows answering other programs' dialogs (ADR-145), each { $fields }: apart from those the user's windows remember",
            fields = "{ at, key, ascending, group, group_ascending, folders_first, hidden_place }",
            note = "What a setting holds, read in the settings file and by agents: the fields of each record, as written."
        ),
        toml::Value::Array(Vec::new()),
    ));
    app.settings.declare(SettingSpec::state(
        DIALOG_ORDER,
        crate::words!(
            orders_dialog_order_state = "The order the windows answering other programs' dialogs list files in, the last left (ADR-145): { $fields }",
            fields = "{ key, ascending, show_hidden, folders_first, hidden_place, group, group_ascending }",
            note = "What the window keeps, for agents and scripts: the fields, as written."
        ),
        toml::Value::Table(toml::Table::new()),
    ));
    app.settings.declare(SettingSpec::state(
        WINDOW_ORDER,
        crate::words!(
            orders_window_order_state = "The order the windows Skwir opens itself list files in, the last the user chose in one of theirs (ADR-130): { $fields }",
            fields = "{ key, ascending, show_hidden, folders_first, hidden_place, group, group_ascending }",
            note = "What the window keeps, for agents and scripts: the fields, as written."
        ),
        toml::Value::Table(toml::Table::new()),
    ));
    apply(app);
    // The window the workspace starts with is one Skwir opens itself: in
    // the order the user last chose, before anything is listed there.
    let keep = app.settings.get::<bool>(NEW_WINDOWS_KEEP).unwrap_or(true);
    {
        let mut ws = app.workspace.write();
        let sort = ws.window_order(keep);
        ws.start_in(sort);
    }
    look_at_trash(app);
    let weak = app.weak();
    app.executor.observe(
        "core",
        Arc::new(move |changes| {
            let Some(app) = weak.upgrade() else { return };
            let followed = app.workspace.write().follow_orders(changes);
            if followed {
                save(&app);
            }
            // Something deleted for good, the trash emptied among others:
            // what the folders trashed remember may be for none now.
            if changes
                .iter()
                .any(|c| matches!(c, Change::Delete { .. } | Change::Remove { .. }))
            {
                look_at_trash(&app);
            }
        }),
    );
}

/// What a look at the trash found of the folders remembered trashed
/// (`emptied`).
#[derive(Debug, Default)]
pub struct Emptied {
    /// Back where they were, and no item of the trash from there.
    pub back: Vec<PathBuf>,
    /// Neither there nor in the trash.
    pub gone: Vec<PathBuf>,
}

/// Look, on a worker, at whether the trash still holds the folders
/// remembered trashed (`Remembered::trashed`), and forget those it no
/// longer holds and that are not back (`Orders::forget_emptied`). Asked at
/// the start (the trash may have been emptied since) and once a plan
/// deleted something for good.
fn look_at_trash(app: &App) {
    let trashed = app.workspace.read().trashed_orders();
    if trashed.is_empty() {
        return;
    }
    let weak = app.weak();
    app.scheduler.spawn(
        Priority::Background,
        "orders.trash",
        app.lifetime().child(),
        move || {
            let found = emptied(trashed);
            if found.back.is_empty() && found.gone.is_empty() {
                return;
            }
            let Some(app) = weak.upgrade() else { return };
            if app.workspace.write().forget_emptied(&found) {
                save(&app);
            }
        },
    );
}

/// Of `trashed`, the folders back where they were and those gone, neither
/// there nor in the trash: on this machine's own volumes, whose trashes
/// are read (`op::trash_items_here`); a folder of a remote's, whose trash
/// is not, is never said gone. Reads every record of the trash: on a
/// worker.
#[cfg(target_os = "linux")]
pub fn emptied(trashed: Vec<PathBuf>) -> Emptied {
    let from: std::collections::HashSet<PathBuf> = crate::op::trash_items_here()
        .iter()
        .map(trash::TrashItem::original_path)
        .collect();
    let mut found = Emptied::default();
    for path in trashed {
        if crate::fs::reach::of(&path).is_some()
            || path.ancestors().any(|above| from.contains(above))
        {
            continue;
        }
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() => found.back.push(path),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => found.gone.push(path),
            _ => {}
        }
    }
    found
}

/// Elsewhere the trash is not read here: a folder remembered trashed
/// keeps what it remembers until it is deleted for good.
#[cfg(not(target_os = "linux"))]
pub fn emptied(_trashed: Vec<PathBuf>) -> Emptied {
    Emptied::default()
}

/// Take in what the data file says places remember: at the start, and
/// when another skwir (or a hand edit) changed it. Each pane shows its
/// place's order.
pub(crate) fn apply(app: &App) {
    let orders = Orders::read(app.settings.get::<toml::Value>(ORDERS));
    let dialogs = Orders::read(app.settings.get::<toml::Value>(DIALOG_ORDERS));
    let order = app.settings.get::<SortSpec>(DIALOG_ORDER);
    let windows = app.settings.get::<SortSpec>(WINDOW_ORDER);
    let mut ws = app.workspace.write();
    ws.set_orders(false, orders);
    ws.set_orders(true, dialogs);
    ws.take_dialog_order(order);
    ws.take_window_order(windows);
}

/// Write down what places remember, in the data file: on a worker where a
/// window draws, here otherwise (a headless caller may end once answered).
/// A file that cannot take it is said.
pub(crate) fn save(app: &App) {
    {
        let ws = app.workspace.read();
        // Set under the workspace's lock, so changes made at once are
        // set in the order they were made; a list that does not read is
        // never written over.
        for dialogs in [false, true] {
            if let Some(value) = ws.orders(dialogs).to_value(|at| app.is_unrecorded(at))
                && app.settings.get::<toml::Value>(key(dialogs)).as_ref() != Some(&value)
            {
                app.settings.set(key(dialogs), value);
            }
        }
    }
    write_down(app);
}

/// Write down the orders the next windows start with, as `save` writes
/// what places remember: the next dialog's (ADR-145) and the user's next
/// window's (ADR-130, 11, amended), each once one was left.
pub(crate) fn save_start_orders(app: &App) {
    {
        let ws = app.workspace.read();
        for (key, sort) in [
            (DIALOG_ORDER, ws.dialog_order_kept()),
            (WINDOW_ORDER, ws.window_order_kept()),
        ] {
            if let Some(value) = sort.and_then(|sort| toml::Value::try_from(sort).ok())
                && app.settings.get::<toml::Value>(key).as_ref() != Some(&value)
            {
                app.settings.set(key, value);
            }
        }
    }
    write_down(app);
}

/// The settings saved, on a worker where a window draws: what `save` and
/// `save_start_orders` set.
fn write_down(app: &App) {
    let weak = app.weak();
    let write = move || {
        let Some(app) = weak.upgrade() else { return };
        if let Err(error) = app.settings.save() {
            app.notify(
                NotifyLevel::Error,
                crate::words!(
                    orders_not_saved = "The order was not remembered: { $error }",
                    error = error,
                    note = "A folder's order was chosen to be remembered, but the settings could not be written: why follows."
                ),
            );
        }
    };
    if crate::scheduler::has_window() {
        app.scheduler.spawn(
            Priority::Normal,
            "orders.save",
            app.lifetime().child(),
            write,
        );
    } else {
        write();
    }
}

/// Where `path` is once the folder at `from` is at `to`: none when it is
/// not at or below `from`.
fn moved_path(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;
    Some(if rest.as_os_str().is_empty() {
        to.to_path_buf()
    } else {
        to.join(rest)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_date() -> Order {
        Order {
            key: SortKey::Modified,
            ascending: false,
            group: GroupBy::Key(SortKey::Kind),
            group_ascending: true,
            folders_first: Some(false),
            hidden_place: Some(HiddenPlace::Last),
        }
    }

    /// `text`, a path written `/a/b`, as this system writes one: what a
    /// folder moved is joined with is its separator.
    fn native(text: &str) -> PathBuf {
        PathBuf::from(text.replace('/', std::path::MAIN_SEPARATOR_STR))
    }

    fn at(path: &str) -> Location {
        Location::from_path(native(path))
    }

    #[test]
    fn an_order_is_the_sort_the_groups_and_the_arrangement_hidden_files_left_as_they_are() {
        let pane = SortSpec {
            show_hidden: true,
            ..SortSpec::default()
        };
        let shown = by_date().applied(pane);
        assert_eq!(Order::of(shown), by_date());
        assert!(shown.show_hidden);
        assert!(!shown.folders_first);
        assert_eq!(shown.hidden_place, HiddenPlace::Last);
    }

    #[test]
    fn an_order_remembered_before_arrangements_were_takes_the_one_given() {
        let earlier = Order {
            folders_first: None,
            hidden_place: None,
            ..by_date()
        };
        let given = SortSpec {
            folders_first: false,
            hidden_place: HiddenPlace::First,
            ..SortSpec::default()
        };
        let shown = earlier.applied(given);
        assert!(!shown.folders_first);
        assert_eq!(shown.hidden_place, HiddenPlace::First);
        // A pane's own, set aside, says nothing of it either.
        assert_eq!(Order::sorted(shown), earlier);
        // As the data file holds it: read back as written, without them.
        let mut orders = Orders::default();
        orders.set(&at("/files/older"), Some(earlier));
        let written = orders.to_value(|_| false).unwrap();
        let record = &written.as_array().unwrap()[0];
        assert!(record.get("folders_first").is_none());
        assert!(record.get("hidden_place").is_none());
        assert_eq!(
            Orders::read(Some(written)).of(&at("/files/older")),
            Some(earlier)
        );
    }

    #[test]
    fn folded_groups_persist_with_order_and_clear_on_regroup() {
        let mut orders = Orders::default();
        let dir = at("/files/grouped");
        let grouped = Order {
            group: GroupBy::Key(SortKey::Kind),
            ..by_date()
        };
        let folds = FoldedGroups {
            by: SortKey::Kind,
            groups: ["kind:image".to_owned()].into(),
        };
        assert!(orders.set(&dir, Some(grouped)));
        assert!(orders.set_folded(&dir, Some(folds.clone())));
        let written = orders.to_value(|_| false);
        assert_eq!(Orders::read(written).folded_of(&dir), Some(folds));
        // Nothing of them for a place on an encrypted volume, its order
        // still written.
        let private = Orders::read(orders.to_value(|at| *at == dir));
        assert_eq!(private.folded_of(&dir), None);
        assert_eq!(private.of(&dir), Some(grouped));
        // Switching to a different grouping clears stale folds.
        let ungrouped = Order {
            group: GroupBy::None,
            ..by_date()
        };
        assert!(orders.set(&dir, Some(ungrouped)));
        assert_eq!(orders.folded_of(&dir), None);
    }

    #[test]
    fn what_places_remember_is_written_and_read_again_those_that_do_not_read_kept() {
        let mut orders = Orders::default();
        assert!(orders.set(&at("/files/downloads"), Some(by_date())));
        assert!(
            !orders.set(&at("/files/downloads"), Some(by_date())),
            "the same again changes nothing"
        );
        assert!(orders.set(&Location::new("trash", ""), Some(by_date())));
        let mut written = orders.to_value(|_| false).unwrap();
        // A later skwir's criterion, which this one cannot read.
        let later: toml::Value = toml::from_str::<toml::Table>(
            "at = { scheme = \"path\", rest = \"/later\" }\nkey = \"loudness\"\nascending = true",
        )
        .unwrap()
        .into();
        written.as_array_mut().unwrap().push(later.clone());
        let read = Orders::read(Some(written));
        assert_eq!(read.len(), 2);
        assert_eq!(read.of(&at("/files/downloads")), Some(by_date()));
        assert_eq!(read.of(&Location::new("trash", "")), Some(by_date()));
        assert_eq!(read.of(&at("/files")), None);
        let again = read.to_value(|_| false).unwrap();
        assert_eq!(
            again.as_array().unwrap().last(),
            Some(&later),
            "kept as written"
        );
    }

    #[test]
    fn a_place_remembers_a_view_with_its_order_and_takes_it_along() {
        let mut orders = Orders::default();
        assert!(
            !orders.set_view(&at("/files/a"), Some("grid".into())),
            "no view without an order"
        );
        orders.set(&at("/files/a"), Some(by_date()));
        assert!(orders.set_view(&at("/files/a"), Some("grid".into())));
        assert!(!orders.set_view(&at("/files/a"), Some("grid".into())));
        // A new order keeps the view.
        let by_name = Order {
            key: SortKey::Name,
            ..by_date()
        };
        assert!(orders.set(&at("/files/a"), Some(by_name)));
        assert_eq!(orders.view_of(&at("/files/a")).as_deref(), Some("grid"));
        let read = Orders::read(orders.to_value(|_| false));
        assert_eq!(read.view_of(&at("/files/a")).as_deref(), Some("grid"));
        assert_eq!(read.of(&at("/files/a")), Some(by_name));
        let mut read = read;
        read.moved(&native("/files/a"), &native("/files/b"));
        assert_eq!(read.view_of(&at("/files/b")).as_deref(), Some("grid"));
        assert!(read.set(&at("/files/b"), None));
        assert_eq!(read.view_of(&at("/files/b")), None);
    }

    /// A folder trashed keeps what it and the folders it holds remember,
    /// said trashed, written so, until a restore brings it back or the
    /// trash no longer holds it: then forgotten, but never a folder that
    /// was not trashed, nor one back where it was.
    #[test]
    fn a_folder_trashed_forgets_once_the_trash_no_longer_holds_it() {
        let mut orders = Orders::default();
        for path in ["/files/a", "/files/a/b", "/files/c", "/files/d"] {
            orders.set(&at(path), Some(by_date()));
        }
        assert!(orders.follow(&[
            Change::Trash {
                path: native("/files/a")
            },
            Change::Trash {
                path: native("/files/d")
            },
        ]));
        assert_eq!(
            orders.trashed(),
            [native("/files/a"), native("/files/a/b"), native("/files/d")]
        );
        let read = Orders::read(orders.to_value(|_| false));
        assert_eq!(read.trashed(), orders.trashed(), "written trashed");
        assert!(orders.follow(&[Change::Restore {
            path: native("/files/d")
        }]));
        assert_eq!(orders.trashed().len(), 2, "restored: shown again");
        // The trash emptied: the trashed folder is nowhere; one that was
        // never trashed is not forgotten for being gone.
        let found = Emptied {
            back: Vec::new(),
            gone: vec![native("/files/a"), native("/files/a/b"), native("/files/c")],
        };
        assert!(orders.forget_emptied(&found));
        assert_eq!(orders.of(&at("/files/a")), None);
        assert_eq!(orders.of(&at("/files/a/b")), None);
        assert_eq!(orders.of(&at("/files/c")), Some(by_date()));
        assert_eq!(orders.of(&at("/files/d")), Some(by_date()));
        assert!(!orders.forget_emptied(&found), "once");
    }

    /// The trash looked at: a folder remembered trashed that is back is
    /// no longer trashed, one neither there nor in the trash is gone.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_look_at_the_trash_tells_back_from_gone() {
        let dir = tempfile::tempdir().unwrap();
        let back = dir.path().join("back");
        std::fs::create_dir(&back).unwrap();
        let gone = dir.path().join("gone");
        let found = emptied(vec![back.clone(), gone.clone()]);
        assert_eq!(found.back, [back]);
        assert_eq!(found.gone, [gone]);
    }

    #[test]
    fn a_setting_that_holds_no_list_is_never_written_over() {
        let orders = Orders::read(Some(toml::Value::String("by date".into())));
        assert!(orders.is_unreadable());
        assert!(orders.is_empty());
        assert_eq!(orders.to_value(|_| false), None);
    }

    #[test]
    fn a_folder_moved_takes_along_what_it_and_the_folders_it_holds_remember() {
        let mut orders = Orders::default();
        for path in [
            "/files/a",
            "/files/a/b",
            "/files/a b",
            "/files/ab",
            "/other",
        ] {
            orders.set(&at(path), Some(by_date()));
        }
        assert!(orders.follow(&[Change::Rename {
            from: native("/files/a"),
            to: native("/files/c"),
        }]));
        for path in [
            "/files/c",
            "/files/c/b",
            "/files/a b",
            "/files/ab",
            "/other",
        ] {
            assert_eq!(orders.of(&at(path)), Some(by_date()), "{path}");
        }
        assert_eq!(orders.of(&at("/files/a")), None);
        assert_eq!(orders.of(&at("/files/a/b")), None);
        assert!(!orders.follow(&[Change::Move {
            from: native("/files/nothing"),
            to: native("/files/c/nothing"),
        }]));
        // Undone, it goes back.
        assert!(orders.follow(&[Change::Move {
            from: native("/files/c"),
            to: native("/files/a"),
        }]));
        assert_eq!(orders.of(&at("/files/a/b")), Some(by_date()));
        assert_eq!(orders.len(), 5);
    }

    #[test]
    fn names_swapped_exchange_what_they_remember_and_what_is_deleted_forgets() {
        let by_name = Order {
            key: SortKey::Name,
            ascending: true,
            group: GroupBy::None,
            group_ascending: true,
            folders_first: None,
            hidden_place: None,
        };
        let mut orders = Orders::default();
        orders.set(&at("/files/a"), Some(by_date()));
        orders.set(&at("/files/b/c"), Some(by_name));
        assert!(orders.follow(&[Change::Swap {
            a: native("/files/a"),
            b: native("/files/b"),
        }]));
        assert_eq!(orders.of(&at("/files/b")), Some(by_date()));
        assert_eq!(orders.of(&at("/files/a/c")), Some(by_name));
        assert!(
            orders.follow(&[Change::Trash {
                path: native("/files/b")
            }]),
            "said trashed"
        );
        assert_eq!(
            orders.of(&at("/files/b")),
            Some(by_date()),
            "kept for the restore"
        );
        assert!(orders.follow(&[Change::Delete {
            path: native("/files/a")
        }]));
        assert_eq!(orders.of(&at("/files/a/c")), None);
        assert!(orders.set(&at("/files/b"), None));
        assert!(orders.is_empty());
    }
}
