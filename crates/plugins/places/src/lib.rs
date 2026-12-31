//! skwir plugin: places. Fills the sidebar from what the desktop already
//! knows: home, XDG user dirs, GTK bookmarks, mounted volumes.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, NoArgs, Outcome, Topic};
use skwir_core::location::Location;
use skwir_core::os_path::PathArg;
use skwir_core::plugin::Plugin;
use skwir_core::registry::{Keeper, MenuItem, Place, Reorder};
use skwir_core::remembered::Opens;
use skwir_core::scheduler::Priority;
use skwir_core::words;
use skwir_core::words::{Arg, Name, Words};
use skwir_core::workspace::PaneId;
use skwir_platform::places::{BookmarkEdit, Bookmarked, Kept, Marked, UserDir, address_name};

mod passphrases;

pub use passphrases::{Keyring, REMEMBERED};

const ID: &str = "places";
/// A disk brings several partitions: events this close together are one change.
const SETTLE: Duration = Duration::from_millis(400);
/// How long an unmount waits for what skwir let go of to close: its
/// listings close their directories on a worker, and a preview's reader or
/// player, and the terminal's shell after its `cd`, are processes of their
/// own. Past this, what still uses the volume is not ours.
const RELEASE: Duration = Duration::from_secs(3);
/// How often each volume is asked again how full it is while a window has
/// the keyboard (`Places::pace`): a test's at once. A disk's filesystem
/// answers from what it keeps in memory, so asking does not wake a drive
/// (btrfs on two USB drives and a vfat partition: no read or write in 200
/// askings).
const MEASURED_EVERY: Duration = if cfg!(test) {
    Duration::from_millis(20)
} else {
    Duration::from_secs(60)
};

/// The places plugin.
pub struct PlacesPlugin {
    places: Places,
    /// Watches for volumes being plugged, unplugged, mounted or unmounted,
    /// and for the bookmarks changing, whoever changes them.
    watcher: Watcher,
    /// Where the passphrases the user asked to be remembered are (ADR-088).
    keyring: Arc<dyn Keyring>,
}

impl Default for PlacesPlugin {
    fn default() -> Self {
        Self::with_keyring(Arc::new(passphrases::Desktop))
    }
}

impl PlacesPlugin {
    /// The plugin with `keyring` for volumes' passphrases: a test's.
    pub fn with_keyring(keyring: Arc<dyn Keyring>) -> Self {
        PlacesPlugin {
            places: Places::default(),
            watcher: Watcher::default(),
            keyring,
        }
    }
}

/// The plugin's watcher, shared with the bookmark commands: the first
/// bookmark can create the folder that is then to be watched. None while
/// the plugin is off.
#[derive(Clone, Default)]
struct Watcher(Arc<Mutex<Option<Following>>>);

/// A watcher at work and the folders it follows (`Watcher::follow`):
/// made anew each time the plugin turns on, so a watcher started again
/// watches every folder again, never told they were followed by the one
/// before. Its own lock orders the calls to notify, which resolve each
/// folder's path (a disk that sleeps is woken): the plugin's (`Watcher`)
/// is held only to take it, as the window's thread may take that one.
#[derive(Clone)]
struct Following {
    settled: Arc<Mutex<skwir_core::fs::Settled>>,
    followed: PlaceFolders,
}

/// The folders the sidebar lists whose own icon (ADR-156) is followed:
/// their `.directory` alone counts, never another file of theirs.
#[derive(Clone, Default)]
struct PlaceFolders(Arc<Mutex<std::collections::HashSet<PathBuf>>>);

impl PlaceFolders {
    fn holds(&self, folder: Option<&Path>) -> bool {
        folder.is_some_and(|folder| self.0.lock().contains(folder))
    }
}

/// The local folders a scan gives an icon of their own (`scan`'s `own`):
/// the home folder, the user's folders and the folders bookmarked. Reads
/// the bookmarks' file, and the folders on the way to each, which tells
/// one a link leads to a remote (ADR-077): on a worker.
fn own_icon_folders() -> Vec<PathBuf> {
    let met = skwir_core::fs::reach::Met::default();
    skwir_platform::places::home()
        .into_iter()
        .chain(
            skwir_platform::places::user_dirs()
                .into_iter()
                .map(|d| d.path),
        )
        .chain(
            skwir_platform::places::every_bookmark()
                .into_iter()
                .filter_map(|b| match b {
                    Bookmarked::Folder(b) => Some(b.path),
                    Bookmarked::Address(_) => None,
                }),
        )
        .filter(|path| skwir_core::fs::reach::remote_named(path, None, &met).is_none())
        .collect()
}

impl Watcher {
    /// Watch the bookmarks' folders that exist, and the folders whose own
    /// icon the sidebar shows (`follow`), while a plugin answers a folder's
    /// own icon (none: watching them would be for nothing, and on Windows
    /// a folder watched and deleted stays there, pending, until the watch
    /// lets go). Reads the bookmarks' files and adds watches, which resolve
    /// each folder's path (a disk that sleeps is woken): on a worker, or
    /// the watcher's own thread.
    fn watch_bookmarks(&self, app: &App) {
        let folders = if app.fields.knows(skwir_core::entry::keys::ICON) {
            own_icon_folders().into_iter().collect()
        } else {
            std::collections::HashSet::new()
        };
        let settings = skwir_platform::places::bookmarks_folders()
            .into_iter()
            .collect();
        self.follow(&folders, &settings);
    }

    /// Watch `settings` (the folders the bookmarks' files are in) and
    /// follow `folders`, those whose own icon the sidebar shows: watching
    /// one again is harmless, and one followed that is no longer listed (a
    /// bookmark taken away) is followed no more, unless the bookmarks'
    /// file is in it.
    ///
    /// The set of folders followed is what the watcher's events ask
    /// (`relevant`, on notify's own thread, as it hands them over), and
    /// notify's `watch` and `unwatch` wait for that thread: the set's lock
    /// is never held across them, or a folder being written to as the
    /// bookmarks change (a download) would hold both for good. It is read
    /// and then written, each briefly, under the watcher's own lock
    /// (`Following`), which orders one call after another.
    fn follow(
        &self,
        folders: &std::collections::HashSet<PathBuf>,
        settings: &std::collections::HashSet<PathBuf>,
    ) {
        let Some(Following { settled, followed }) = self.0.lock().clone() else {
            return;
        };
        let mut watcher = settled.lock();
        for folder in settings {
            watcher.watch(folder);
        }
        let (gone, new): (Vec<PathBuf>, Vec<PathBuf>) = {
            let followed = followed.0.lock();
            (
                followed
                    .iter()
                    .filter(|folder| !folders.contains(*folder))
                    .cloned()
                    .collect(),
                folders
                    .iter()
                    .filter(|folder| !followed.contains(*folder))
                    .cloned()
                    .collect(),
            )
        };
        for folder in gone.iter().filter(|folder| !settings.contains(*folder)) {
            watcher.unwatch(folder);
        }
        let added: Vec<PathBuf> = new
            .into_iter()
            .filter(|folder| watcher.watch(folder))
            .collect();
        let mut followed = followed.0.lock();
        for folder in &gone {
            followed.remove(folder);
        }
        followed.extend(added);
    }
}

/// What the plugin's workers share: which scan is the latest, and the
/// plugin's lifetime.
#[derive(Clone, Default)]
struct Places(Arc<Mutex<Publisher>>);

#[derive(Default)]
struct Publisher {
    /// Bumped by every scan; only the latest one may publish, so a slow
    /// scan from before a mount cannot overwrite the list from after it.
    generation: u64,
    /// Cancelled on disable: nothing the plugin started publishes after.
    lifetime: Option<CancelToken>,
    /// What the worker published last, measured: the quick scan borrows
    /// from it until the worker measures again.
    measured: Vec<Place>,
    /// What was published last, to publish again when `busy` changes.
    shown: Vec<Place>,
    /// The places being unlocked, mounted or unmounted, by location, with
    /// what the row says meanwhile.
    busy: Vec<Busy>,
    /// The volumes the last measured scan listed that are the cleartext of
    /// a container, with the container's place: once unlocked, a container
    /// is listed as that volume, which is still the same work.
    cleartext: Vec<Cleartext>,
    /// The volumes are being asked how full they are (`Places::measure`).
    measuring: bool,
    /// A thread asks them again every `MEASURED_EVERY` (`Places::pace`).
    pacing: bool,
    /// The user's folders the worker found are not there, which the quick
    /// scan leaves out (`scan`): it looks at no folder.
    missing: HashSet<PathBuf>,
    /// Where each volume was last seen mounted this run, by its key
    /// (`volume_key`): what its place offers to mount again once it is
    /// not (`Place::reopen`, ADR-149).
    mounted_at: std::collections::HashMap<String, PathBuf>,
}

/// An unlocked container's volume, as `lsblk` lists it in its stead.
#[derive(Clone)]
struct Cleartext {
    volume: Location,
    container: Location,
}

struct Busy {
    location: Location,
    /// The volume's device, which a rescan lists in its stead once the
    /// mount is gone: the kernel takes a mount out of the list when the
    /// unmount begins, before it has written what it still had to.
    device: Option<Location>,
    what: Words,
}

/// Whether the place at `place` is the one at `location`, or the volume
/// that container is listed as once unlocked.
fn is_place(place: &Location, location: &Location, cleartext: &[Cleartext]) -> bool {
    place == location
        || cleartext
            .iter()
            .any(|c| &c.volume == place && &c.container == location)
}

/// `places` as the work in progress leaves them. A container being
/// attached is unlocked before it is mounted, and listed meanwhile as its
/// cleartext volume: that volume says what the container's row said.
fn mark_busy(places: &mut [Place], busy: &[Busy], cleartext: &[Cleartext]) {
    for place in places {
        place.busy = busy
            .iter()
            .find(|b| {
                is_place(&place.location, &b.location, cleartext)
                    || b.device.as_ref() == Some(&place.location)
            })
            .map(|b| b.what.clone());
    }
}

/// Note where each volume of `places` is mounted (`mounted_at`, by its
/// key), and offer each one not mounted that was this run to be mounted
/// again there (`Registry::reopens`, ADR-149): a pane whose folder was on
/// it offers its button, which mounts it and opens that folder again;
/// what its place says while it is mounted (`busy`) in its stead.
fn offer_reopen(
    places: &[Place],
    mounted_at: &mut std::collections::HashMap<String, PathBuf>,
) -> Vec<skwir_core::registry::Reopen> {
    for place in places {
        if place.group != skwir_core::registry::groups::DEVICES.id || place.activate.is_some() {
            continue;
        }
        if let (Some(key), Some(path)) = (&place.key, place.location.path()) {
            mounted_at.insert(key.clone(), path);
        }
    }
    let mut reopens = Vec::new();
    for place in places {
        let (Some(activate), Some(at)) = (
            &place.activate,
            place.key.as_ref().and_then(|key| mounted_at.get(key)),
        ) else {
            continue;
        };
        let name = || words::Named(place.title.clone());
        let locked = activate.name.as_ref() != "places.mount";
        let (title, label) = if locked {
            (
                words!(
                    places_reopen_locked = "{ $name } is locked",
                    name = name(),
                    note = "Shown in place of a folder's files when the encrypted volume the folder is on was locked again. name: the volume's name, as the sidebar shows it."
                ),
                words!(
                    places_reopen_unlock = "Unlock { $name }",
                    name = name(),
                    note = "The button under \"… is locked\" in place of a folder's files: unlock and mount the volume, and show the folder again."
                ),
            )
        } else {
            (
                words!(
                    places_reopen_not_mounted = "{ $name } is not mounted",
                    name = name(),
                    note = "Shown in place of a folder's files when the volume the folder is on is plugged in but not mounted. name: the volume's name, as the sidebar shows it."
                ),
                words!(
                    places_reopen_mount = "Mount { $name }",
                    name = name(),
                    note = "The button under \"… is not mounted\" in place of a folder's files: mount the volume and show the folder again."
                ),
            )
        };
        reopens.push(skwir_core::registry::Reopen {
            at: at.clone(),
            title,
            label,
            command: activate.clone(),
            busy: place.busy.clone(),
        });
    }
    reopens
}

/// Forget Passphrase on the place of each volume whose passphrase Skwir
/// keeps (`remembered`, by UUID), locked or mounted, and on no other
/// (ADR-088).
fn offer_forget(places: &mut [Place], remembered: &[String]) {
    const FORGET: &str = "places.forget_passphrase";
    for place in places {
        place
            .menu
            .retain(|item| item.command.name.as_ref() != FORGET);
        let Some(uuid) = place.key.as_deref().and_then(|k| k.strip_prefix("volume:")) else {
            continue;
        };
        // `volume:<uuid>/@home`: a subvolume of it.
        let uuid = uuid.split('/').next().unwrap_or(uuid);
        if remembered.iter().any(|r| r == uuid) {
            place.menu.push(MenuItem::new(
                "place",
                words!(
                    places_forget_passphrase_menu = "Forget Passphrase",
                    note = "A menu item of an encrypted volume's place in the sidebar, and of a disk image's file: forget the passphrase Skwir keeps for it in the keyring."
                ),
                "",
                530,
                Invocation::new(FORGET).with("volume", uuid),
            ));
        }
    }
}

/// The place `volume_place` publishes for the volume at `device`.
fn device_location(device: &str) -> Location {
    Location::parse(&format!("device:{device}"))
}

/// The quick scan, with what the worker measured last (a volume's space, a
/// bookmark found missing, a folder's own icon, the volumes present but
/// not mounted) until it measures again: otherwise every rescan (a
/// bookmark renamed, a disk plugged) blanks them for as long as the worker
/// takes.
fn carry_over(fresh: &Scanned, measured: &[Place]) -> Vec<Place> {
    let mut out: Vec<Place> = fresh
        .places
        .iter()
        .cloned()
        .zip(&fresh.own)
        .map(|(mut place, own)| {
            if let Some(before) = measured
                .iter()
                .find(|m| m.group == place.group && m.location == place.location)
            {
                place.space = before.space;
                place.unavailable.clone_from(&before.unavailable);
                if *own {
                    place.icon.clone_from(&before.icon);
                }
            }
            place
        })
        .collect();
    // What only the worker lists (`lsblk`'s), not what both do (a drive
    // BitLocker locked, from the quick scan, which also activates).
    let listed: Vec<(String, Location)> = out
        .iter()
        .map(|p| (p.group.clone(), p.location.clone()))
        .collect();
    out.extend(
        measured
            .iter()
            .filter(|m| {
                m.activate.is_some()
                    && !listed
                        .iter()
                        .any(|(group, location)| *group == m.group && *location == m.location)
            })
            .cloned(),
    );
    out
}

/// `4 TB`, for a volume without a label: counted as sizes are
/// (`fs::size_units`, ADR-139, 9), as words said where they are drawn
/// (« 4 To » in French). Disks are sold in powers of ten, so in those a
/// whole number matches the one on the label; in powers of two
/// (`3.6 TiB`) it is said as any size is.
fn size_label(bytes: u64) -> Words {
    use skwir_core::fs::{SizeUnits, size_units, size_words_to};
    let units = size_units();
    let digits = match units {
        SizeUnits::Decimal => 0,
        SizeUnits::Binary => 1,
    };
    size_words_to(bytes, units, digits)
}

/// What names a volume in the user's arrangement of the sidebar
/// (`Place::key`): its filesystem, and what of it is mounted (`root`, a
/// subvolume: `/` and `/home` can be one filesystem's), so that it is one
/// place mounted or not, wherever it is mounted.
fn volume_key(identity: &skwir_platform::places::Identity, root: &Path) -> Option<String> {
    let uuid = identity.uuid.as_deref()?;
    Some(if root == Path::new("/") {
        format!("volume:{uuid}")
    } else {
        format!("volume:{uuid}{}", root.display())
    })
}

/// What the place of a locked volume says when pointed at.
fn locked() -> Words {
    words!(
        places_locked = "Locked. Click to unlock and open it.",
        note = "The tooltip of a locked volume's place in the sidebar."
    )
}

/// A present but unmounted volume as a sidebar entry: activating it mounts
/// it, unlocking it first when it is locked (`places.open_locked`). One
/// udisks says not to show (an EFI partition) is offered hidden, as is a
/// small FAT or NTFS partition where udev says nothing.
fn volume_place(volume: &skwir_platform::places::Volume) -> Place {
    use skwir_core::command::Invocation;
    let identity = match &volume.uuid {
        Some(uuid) => skwir_platform::places::Identity {
            uuid: Some(uuid.clone()),
            ignored: None,
        },
        None => skwir_platform::places::identity(&volume.device),
    };
    // Its label is as the system or the user wrote it; Skwir names a
    // volume without one.
    let title = match (volume.label.is_empty(), volume.locked) {
        (false, _) => Words::as_written(volume.label.clone()),
        (true, true) => words!(
            places_volume_encrypted = "{ $size } encrypted",
            size = size_label(volume.size),
            note = "A locked volume without a label, in the sidebar: its size (\"4 TB\")."
        ),
        (true, false) => words!(
            places_volume_unlabelled = "{ $size } volume",
            size = size_label(volume.size),
            note = "A volume without a label, in the sidebar: its size (\"4 TB\")."
        ),
    };
    let activate = if volume.locked {
        Invocation::with_args(
            "places.open_locked",
            &serde_json::json!({
                "device": volume.device,
                // As data: the passphrase question says Skwir's words in
                // the reader's language, a label as written (`Locked`).
                "title": title.to_data(),
                "uuid": identity.uuid,
            }),
        )
    } else {
        Invocation::with_args(
            "places.mount",
            &serde_json::json!({ "device": volume.device }),
        )
    };
    let unavailable = if volume.locked {
        locked()
    } else {
        words!(
            places_not_mounted = "Not mounted. Click to mount and open it.",
            note = "The tooltip of a volume's place in the sidebar that is not mounted."
        )
    };
    let icon = if volume.locked {
        "drive-harddisk-encrypted"
    } else if volume.hotplug {
        "drive-removable-media"
    } else {
        "drive-harddisk"
    };
    Place {
        activate: Some(activate),
        unavailable: Some(unavailable),
        key: volume_key(&identity, Path::new("/")),
        hidden: identity.ignored.unwrap_or(volume.system),
        ..Place::new(
            skwir_core::registry::groups::DEVICES.id,
            title,
            icon,
            device_location(&volume.device),
        )
    }
}

fn icon_for_user_dir(kind: &str) -> &'static str {
    match kind {
        "desktop" => "user-desktop",
        "download" => "folder-download",
        "documents" => "folder-documents",
        "pictures" => "folder-pictures",
        "music" => "folder-music",
        "videos" => "folder-videos",
        "templates" => "folder-templates",
        "publicshare" => "folder-publicshare",
        _ => "folder",
    }
}

/// An item of a place's own menu.
fn menu_item(title: Words, command: Invocation, order: i32, icon: &str) -> MenuItem {
    MenuItem::new("place", title, icon, order, command)
}

/// The menu of a folder that is not a bookmark: it can become one.
fn folder_menu(path: &Path) -> Vec<MenuItem> {
    vec![menu_item(
        words!(places_add_to_bookmarks = "Add to Bookmarks"),
        Invocation::with_args(
            "places.bookmark",
            &serde_json::json!({ "path": PathArg::from(path) }),
        ),
        160,
        "bookmark",
    )]
}

/// Asking for a bookmark's new name: its menu's Rename…, and F2. `which`
/// names it as the command takes it (`path` or `address`); `own` is what
/// an empty name gives it.
fn bookmark_rename(title: &str, which: &serde_json::Value, own: &Words) -> Invocation {
    let asked = words!(
        places_rename_bookmark_ask = "Rename bookmark",
        note = "The title of the question asking a bookmark's new name."
    );
    let accept = words!(
        places_rename_bookmark_accept = "Rename",
        note = "The button that renames a bookmark."
    );
    Invocation::with_args(
        "ui.ask",
        &serde_json::json!({
            "title": asked.to_data(),
            "accept": accept.to_data(),
            "placeholder": own.to_data(),
            "text": title,
            "command": "places.rename_bookmark",
            "args": which,
            "field": "title",
        }),
    )
}

/// What moves a bookmark: one command for folders and addresses, so they
/// move among each other (`sidebar::mover`).
fn bookmark_reorder(mark: &Marked) -> Reorder {
    let which = match mark {
        Marked::Folder(path) => serde_json::json!({ "path": PathArg::from(path.as_path()) }),
        Marked::Address(address) => serde_json::json!({ "address": address }),
    };
    Reorder {
        command: Invocation::with_args("places.move_bookmark", &which),
        before: mark_json(mark),
    }
}

/// What a scan found: every place, in sidebar order, and, beside each,
/// whether it is a folder of the user's (Home, the user's folders, a
/// folder bookmarked) whose own icon it may be drawn with
/// (`give_own_icons`).
struct Scanned {
    places: Vec<Place>,
    own: Vec<bool>,
}

/// Scan the environment and return every place, in sidebar order. Reads
/// the bookmarks' and the user folders' files, never the folders: the
/// user's `folders` as kept, but those the worker found `missing`; whether
/// each is there, and what a folder says of itself (its own icon), is
/// asked on the worker that measures the volumes (`populate`), as a
/// folder on a sleeping disk holds whoever reads it, and this runs where
/// the places are asked again, the window's thread or the program's start.
/// What asking a drive can hold the asker for (whether it is plugged in
/// by hand; a Windows drive's label, filesystem and lock) is asked there
/// too (`places::ask_drives`), and read here as last found.
fn scan(folders: &[UserDir], missing: &HashSet<PathBuf>) -> Scanned {
    let folder = |title: Words, path: PathBuf, icon: &str, group: &str| Place {
        menu: folder_menu(&path),
        ..Place::new(group, title, icon, Location::from_path(path))
    };
    let mut out = Vec::new();
    // Which of them are the user's folders (`Scanned::own`).
    let mut own_at = Vec::new();
    if let Some(home) = skwir_platform::places::home() {
        own_at.push(out.len());
        out.push(Place {
            // A root of the Folders pane (ADR-154).
            root: true,
            ..folder(
                words!(
                    places_home = "Home",
                    noun,
                    note = "The home folder's place in the sidebar."
                ),
                home,
                "user-home",
                skwir_core::registry::groups::PLACES.id,
            )
        });
    }
    for d in folders.iter().filter(|d| !missing.contains(&d.path)) {
        // The system's name of the folder, as it says it: a name drawn
        // alone, its bidirectional controls shown (ADR-139, 5).
        own_at.push(out.len());
        out.push(folder(
            Words::name_alone(d.name.clone()),
            d.path.clone(),
            icon_for_user_dir(&d.kind),
            skwir_core::registry::groups::PLACES.id,
        ));
    }
    // In the file's order, a remote folder's beside a folder's.
    for b in skwir_platform::places::every_bookmark() {
        match b {
            Bookmarked::Folder(b) => {
                let path = serde_json::json!(PathArg::from(b.path.as_path()));
                own_at.push(out.len());
                // What may be done to it is what its keeper allows: Skwir's
                // own, anything; Quick Access's, unpinned (Explorer names
                // and orders them); Finder's, nothing (Finder alone), but
                // taken out of the bookmarks file that holds it too.
                let kept_here = b.kept == Kept::Here;
                // Rename… and the item that removes it are the sidebar's,
                // from `rename` and `forget`.
                out.push(Place {
                    menu: Vec::new(),
                    rename: kept_here.then(|| {
                        bookmark_rename(
                            &b.title,
                            &serde_json::json!({ "path": path }),
                            &words!(
                                places_rename_empty_folder = "Name (empty: the folder's own)",
                                note = "The empty field asking a folder's bookmark's new name: left empty, the bookmark shows the folder's own name."
                            ),
                        )
                    }),
                    forget: (b.kept != Kept::Finder || b.in_file).then(|| {
                        Invocation::with_args(
                            "places.unbookmark",
                            &serde_json::json!({ "path": path }),
                        )
                    }),
                    reorder: kept_here.then(|| bookmark_reorder(&Marked::Folder(b.path.clone()))),
                    // Its label or its folder's name, drawn alone.
                    ..folder(
                        Words::name_alone(b.title),
                        b.path,
                        "folder",
                        skwir_core::registry::groups::BOOKMARKS.id,
                    )
                });
            }
            // A remote folder another file manager bookmarked opens by its
            // address (ADR-077), when a plugin opens its scheme.
            Bookmarked::Address(b) => {
                let which = serde_json::json!({ "address": b.address });
                out.push(Place {
                    rename: Some(bookmark_rename(
                        &b.title,
                        &which,
                        &words!(
                            places_rename_empty_address = "Name (empty: its address's last part)",
                            note = "The empty field asking a remote folder's bookmark's new name: left empty, the bookmark shows its address's last part."
                        ),
                    )),
                    forget: Some(Invocation::with_args("places.unbookmark_address", &which)),
                    reorder: Some(bookmark_reorder(&Marked::Address(b.address.clone()))),
                    ..Place::new(
                        skwir_core::registry::groups::BOOKMARKS.id,
                        Words::name_alone(b.title),
                        "folder-remote",
                        Location::parse(&b.address),
                    )
                });
            }
        }
    }
    for m in skwir_platform::places::mounts() {
        // A network's mount is the Network section's (the remote plugin).
        if skwir_core::fs::reach::network(&m.fstype, std::ffi::OsStr::new(&m.source)) {
            continue;
        }
        // A drive BitLocker keeps locked (Windows): opening it unlocks it
        // through Windows' own dialog (ADR-088).
        if m.locked {
            out.push(Place {
                // No title: Windows asks in its own dialog, which names
                // the drive (`places::SYSTEM_ASKS`).
                activate: Some(Invocation::with_args(
                    "places.open_locked",
                    &serde_json::json!({ "device": m.source }),
                )),
                unavailable: Some(locked()),
                ..Place::new(
                    skwir_core::registry::groups::DEVICES.id,
                    m.label,
                    "drive-harddisk-encrypted",
                    device_location(&m.source),
                )
            });
            continue;
        }
        let icon = if m.removable {
            "drive-removable-media"
        } else {
            "drive-harddisk"
        };
        // What udisks says of it: an EFI partition mounted at /boot is
        // offered hidden. Read from memory (sysfs, udev's database).
        let identity = skwir_platform::places::identity(&m.source);
        out.push(Place {
            key: volume_key(&identity, &m.root),
            hidden: identity.ignored == Some(true),
            // A root of the Folders pane (ADR-154): mounted, a folder.
            root: true,
            // Only what the user mounted: system volumes are not ours to detach.
            eject: m.udisks.then(|| {
                Invocation::with_args(
                    "places.unmount",
                    &serde_json::json!({ "path": PathArg::from(m.path.as_path()) }),
                )
            }),
            ..folder(
                m.label,
                m.path,
                icon,
                skwir_core::registry::groups::DEVICES.id,
            )
        });
    }
    let mut own = vec![false; out.len()];
    for at in own_at {
        own[at] = true;
    }
    Scanned { places: out, own }
}

/// Draw each folder of the user's in `places` (`own`: Home, the user's
/// folders, the folders bookmarked) with the icon its user gave it
/// (ADR-156), in its place's stead. Devices keep theirs: a drive's root
/// is the drive. Asked of its `.directory` through the fields
/// (`App::fields`), which a plugin answers (none with it off, and then
/// nothing is read). Asked where the disk answers at once alone: a folder
/// on a remote's mount (a bookmark of a server's) keeps its place's, as a
/// slow or gone server would hold the worker. Reads the folders: on a
/// worker.
/// Run each of `asks` on a job of its own, cancelled with `lifetime`, and
/// wait for them together for `within` at most: what has not answered by
/// then goes on without being waited for.
fn ask_within(
    app: &App,
    lifetime: &CancelToken,
    asks: Vec<impl FnOnce() + Send + 'static>,
    within: Duration,
) {
    let deadline = std::time::Instant::now() + within;
    let count = asks.len();
    let (answered, answers) = crossbeam_channel::bounded(count);
    for ask in asks {
        let answered = answered.clone();
        app.scheduler.spawn(
            Priority::Visible,
            "places-drive",
            lifetime.child(),
            move || {
                ask();
                let _ = answered.send(());
            },
        );
    }
    drop(answered);
    for _ in 0..count {
        // Each ask answered, the time up, or every ask ended unrun
        // (cancelled).
        if answers.recv_deadline(deadline).is_err() {
            return;
        }
    }
}

fn give_own_icons(app: &App, places: &mut [Place], own: &[bool], cancel: &CancelToken) {
    if !app.fields.knows(skwir_core::entry::keys::ICON) {
        return;
    }
    // A link on the way to one followed: the folders on the way named once.
    let met = skwir_core::fs::reach::Met::default();
    for (place, _) in places.iter_mut().zip(own).filter(|(_, own)| **own) {
        let Some(path) = place.location.path() else {
            continue;
        };
        if skwir_core::fs::reach::remote_named(&path, None, &met).is_some() {
            continue;
        }
        let given = app
            .fields
            .get(
                skwir_core::entry::keys::ICON,
                &path.join(skwir_core::folder_icon::FILE),
                cancel,
            )
            .and_then(|value| value.as_str().map(str::to_owned));
        if let Some(icon) = given {
            place.icon = Some(icon);
        }
    }
}

impl Places {
    /// Whether Skwir itself is unmounting the volume at `point` (Eject):
    /// what another program says of it then is its own unmount's. From
    /// memory, under the publisher's lock, which nothing holds across I/O:
    /// asked on the bus's thread as a notice comes (`follow_unmounts`).
    fn unmounting(&self, point: &Path) -> bool {
        let location = Location::from_path(point);
        self.0.lock().busy.iter().any(|b| b.location == location)
    }

    /// The plugin's lifetime, for the jobs it starts; `None` once disabled.
    fn lifetime(&self) -> Option<CancelToken> {
        self.0.lock().lifetime.as_ref().map(CancelToken::child)
    }

    /// Read the system's own list of bookmarks again (Quick Access,
    /// Finder's favorites), on a thread of its own, never waited for: its
    /// folders' menus ask the shell's extensions, a folder on a server its
    /// server. Shown again once read, if it changed, unless the plugin was
    /// turned off by then.
    fn read_system_bookmarks(&self, app: &App) {
        let Some(lifetime) = self.lifetime() else {
            return;
        };
        let (places, weak) = (self.clone(), app.weak());
        skwir_platform::places::read_system_bookmarks(ID, &lifetime, move || {
            if let Some(app) = weak.upgrade() {
                places.populate(&app);
            }
        });
    }

    /// Publish `places` if the scan numbered `generation` is still the latest
    /// and the plugin is enabled. Under the lock, so a newer scan cannot slip
    /// in between the check and the publication (the registry itself refuses
    /// a disabled owner).
    /// `measured` is what a measured scan found: the volumes that are an
    /// unlocked container's; `None` for the quick scan.
    fn publish(
        &self,
        app: &App,
        generation: u64,
        places: Vec<Place>,
        measured: Option<Vec<Cleartext>>,
    ) {
        let mut places = places;
        // Read before the lock: the settings have their own.
        offer_forget(&mut places, &passphrases::remembered(app));
        skwir_core::sealed_choice::offer(app, &mut places);
        let mut guard = self.0.lock();
        let publisher = &mut *guard;
        if publisher.generation != generation
            || publisher
                .lifetime
                .as_ref()
                .is_none_or(CancelToken::is_cancelled)
        {
            return;
        }
        if let Some(cleartext) = measured {
            publisher.measured.clone_from(&places);
            publisher.cleartext = cleartext;
        }
        mark_busy(&mut places, &publisher.busy, &publisher.cleartext);
        let reopens = offer_reopen(&places, &mut publisher.mounted_at);
        publisher.shown.clone_from(&places);
        app.registry.places.replace_owner(ID, places);
        app.registry.reopens.replace_owner_if_changed(ID, reopens);
        drop(guard);
        app.wake();
    }

    /// Say on the place at `location` what is being done to it, at once:
    /// the work runs on a worker and can take a while (udisks asks the
    /// kernel to open a container, a drive to spin up).
    fn start_busy(&self, app: &App, location: Location, what: Words) {
        self.start_busy_as(app, location, None, what);
    }

    /// [`Self::start_busy`], said also on the place of the volume's
    /// `device` while it is listed as one.
    fn start_busy_as(&self, app: &App, location: Location, device: Option<Location>, what: Words) {
        let mut publisher = self.0.lock();
        if publisher
            .lifetime
            .as_ref()
            .is_none_or(CancelToken::is_cancelled)
        {
            return;
        }
        publisher.busy.retain(|b| b.location != location);
        publisher.busy.push(Busy {
            location,
            device,
            what,
        });
        let mut places = std::mem::take(&mut publisher.shown);
        mark_busy(&mut places, &publisher.busy, &publisher.cleartext);
        // What its place says it does, said where a pane offers it too.
        let reopens = offer_reopen(&places, &mut publisher.mounted_at);
        publisher.shown.clone_from(&places);
        app.registry.places.replace_owner(ID, places);
        app.registry.reopens.replace_owner_if_changed(ID, reopens);
        drop(publisher);
        app.wake();
    }

    /// The work on the place at `location` ended; `gone` when it took the
    /// place away (a volume mounted is no longer one to mount). The quick
    /// scan borrows the volumes the last measured one saw (`carry_over`)
    /// until `lsblk` runs again, on a worker behind whatever the volume
    /// just opened is listing: without this, a volume just mounted would
    /// be offered for mounting again until then. Scans already running
    /// saw the place before the work ended, so they no longer publish.
    /// Call before `populate`.
    /// A container unlocked and mounted takes with it the volume it was
    /// listed as in between.
    fn end_busy(&self, location: &Location, gone: bool) {
        let mut publisher = self.0.lock();
        let publisher = &mut *publisher;
        publisher.busy.retain(|b| &b.location != location);
        if gone {
            let cleartext = &publisher.cleartext;
            publisher
                .measured
                .retain(|p| !is_place(&p.location, location, cleartext));
        }
        publisher.generation += 1;
    }

    /// Publish the places now; ask the user's folders for their own icons
    /// and each volume for its free space on a worker (a sleeping or
    /// unreachable volume can block either) and publish again with the
    /// answers.
    fn populate(&self, app: &App) {
        // A drive never asked is asked before the scan first shows it,
        // where the scan may wait (the program's start, before the window
        // is made; a worker), each drive on a job of its own and waited for
        // the window's hold at most (`workspace::HOLD`): the first sidebar
        // says each drive's name and kind, never its letter alone first and
        // its name a moment later (ADR-163), and a drive that sleeps or
        // fails holds it no longer. One that answers later shows through
        // the version (`drives_version`). The window's thread (a bookmark
        // edited) waits for no drive: it shows what was asked.
        if !skwir_core::scheduler::on_window_thread() {
            let lifetime = self.0.lock().lifetime.clone();
            if let Some(lifetime) = lifetime {
                let asks: Vec<_> = skwir_platform::places::new_drives()
                    .into_iter()
                    .map(|drive| move || drive.ask())
                    .collect();
                ask_within(app, &lifetime, asks, skwir_core::workspace::HOLD);
            }
        }
        let folders = skwir_platform::places::user_folders();
        let missing = self.0.lock().missing.clone();
        // What the scan finds of the drives, as last asked: asked again on
        // the worker (`ask_drives`).
        let drives = skwir_platform::places::drives_version();
        let scanned = scan(&folders, &missing);
        let (generation, lifetime, quick) = {
            let mut publisher = self.0.lock();
            publisher.generation += 1;
            (
                publisher.generation,
                publisher.lifetime.clone(),
                carry_over(&scanned, &publisher.measured),
            )
        };
        let Some(lifetime) = lifetime else { return };
        // The folders' own icons shown until asked again (`carry_over`),
        // place by place as the scan lists them.
        let carried: Vec<Option<String>> = quick
            .iter()
            .take(scanned.places.len())
            .map(|place| place.icon.clone())
            .collect();
        self.publish(app, generation, quick, None);
        let (this, weak) = (self.clone(), app.weak());
        let cancel = lifetime.child();
        app.scheduler.spawn(
            Priority::Background,
            "places-space",
            cancel.clone(),
            move || {
                // Which of the user's folders are there, those on a server
                // kept unasked: the scan shown again without those that
                // are not, with those that came back.
                let there: HashSet<PathBuf> = skwir_platform::places::user_dirs_there(&folders)
                    .into_iter()
                    .map(|d| d.path)
                    .collect();
                let now_missing: HashSet<PathBuf> = folders
                    .iter()
                    .filter(|d| !there.contains(&d.path))
                    .map(|d| d.path.clone())
                    .collect();
                // A Mac's disks and Windows' drives are asked here: their
                // daemon, driver or medium can hold the asker.
                let asked = skwir_platform::places::ask_drives() != drives;
                if now_missing != missing || asked {
                    let latest = {
                        let mut publisher = this.0.lock();
                        publisher.missing = now_missing;
                        publisher.generation == generation
                    };
                    if latest && let Some(app) = weak.upgrade() {
                        this.populate(&app);
                    }
                    return;
                }
                let Scanned { mut places, own } = scanned;
                // As the scan has them, asked again below: an own icon taken
                // off goes.
                let fresh: Vec<Option<String>> = places.iter().map(|p| p.icon.clone()).collect();
                for ((place, own), icon) in places.iter_mut().zip(&own).zip(carried) {
                    if *own {
                        place.icon = icon;
                    }
                }
                let mut measured: Vec<Place> = places
                    .into_iter()
                    .map(|mut place| {
                        if place.group == skwir_core::registry::groups::DEVICES.id {
                            place.space = place
                                .location
                                .path()
                                .and_then(|path| skwir_platform::places::space(&path));
                        }
                        // A bookmark outlives its folder: it may have moved,
                        // or live on a volume that is not mounted. A remote's
                        // is not asked: its server may not answer (ADR-077).
                        if place.group == skwir_core::registry::groups::BOOKMARKS.id
                            && place.location.path().is_some_and(|path| {
                                skwir_core::fs::reach::of(&path).is_none() && !path.is_dir()
                            })
                        {
                            place.unavailable = Some(words!(
                                places_bookmark_missing = "Not found. It may have moved, or be on a volume that is not mounted.",
                                note = "The tooltip of a bookmark whose folder is not there."
                            ));
                        }
                        place
                    })
                    .collect();
                // Volumes that are plugged in but not mounted: `lsblk` is a
                // process, so it belongs here and not in the synchronous scan.
                let volumes = skwir_platform::places::unmounted_volumes();
                measured.extend(volumes.iter().map(volume_place));
                let cleartext: Vec<Cleartext> = volumes
                    .iter()
                    .filter_map(|v| {
                        Some(Cleartext {
                            volume: device_location(&v.device),
                            container: device_location(v.container.as_deref()?),
                        })
                    })
                    .collect();
                let Some(app) = weak.upgrade() else { return };
                // What the sidebar must say right first (a bookmark gone, a
                // volume's space), then the folders' own icons: a slow
                // `.directory` read (a sleeping disk) delays neither.
                let asked = measured.len() - volumes.len();
                this.publish(&app, generation, measured.clone(), Some(cleartext.clone()));
                let before: Vec<Option<String>> =
                    measured[..asked].iter().map(|p| p.icon.clone()).collect();
                for ((place, own), icon) in measured[..asked].iter_mut().zip(&own).zip(fresh) {
                    if *own {
                        place.icon = icon;
                    }
                }
                give_own_icons(&app, &mut measured[..asked], &own, &cancel);
                if measured[..asked]
                    .iter()
                    .map(|p| &p.icon)
                    .ne(before.iter())
                {
                    this.publish(&app, generation, measured, Some(cleartext));
                }
            },
        );
    }

    /// Ask each volume shown how full it is, on a worker (asking can block
    /// on a volume that does not answer), and publish again if a number
    /// changed: when a window comes back, when a plan ends, and while a
    /// window has the keyboard (`pace`), which no rescan follows. Not while
    /// the last asking runs: a volume that hangs holds one worker, not one
    /// a minute.
    fn measure(&self, app: &App) {
        /// The asking under way, no longer once it ran or was dropped
        /// unrun.
        struct Measuring(Places);
        impl Drop for Measuring {
            fn drop(&mut self) {
                (self.0).0.lock().measuring = false;
            }
        }
        let (volumes, lifetime) = {
            let mut publisher = self.0.lock();
            let Some(lifetime) = publisher.lifetime.as_ref().map(CancelToken::child) else {
                return;
            };
            if publisher.measuring {
                return;
            }
            // What is being unmounted is not asked: it is going.
            let volumes: Vec<(Location, PathBuf)> = publisher
                .shown
                .iter()
                .filter(|place| {
                    place.group == skwir_core::registry::groups::DEVICES.id && place.busy.is_none()
                })
                .filter_map(|place| Some((place.location.clone(), place.location.path()?)))
                .collect();
            if volumes.is_empty() {
                return;
            }
            publisher.measuring = true;
            (volumes, lifetime)
        };
        let measuring = Measuring(self.clone());
        let (this, weak) = (self.clone(), app.weak());
        app.scheduler
            .spawn(Priority::Background, "places-space", lifetime, move || {
                let _measuring = measuring;
                let measured: skwir_core::hashing::Map<Location, Option<(u64, u64)>> = volumes
                    .into_iter()
                    .map(|(location, path)| (location, skwir_platform::places::space(&path)))
                    .collect();
                if let Some(app) = weak.upgrade() {
                    this.take_measured(&app, &measured);
                }
            });
    }

    /// Keep what `measure` found, in what the quick scan borrows from too
    /// (`measured`), and publish what is shown again if a number changed.
    fn take_measured(
        &self,
        app: &App,
        measured: &skwir_core::hashing::Map<Location, Option<(u64, u64)>>,
    ) {
        let mut guard = self.0.lock();
        let publisher = &mut *guard;
        if publisher
            .lifetime
            .as_ref()
            .is_none_or(CancelToken::is_cancelled)
        {
            return;
        }
        let mut changed = false;
        for (place, shown) in publisher
            .shown
            .iter_mut()
            .map(|place| (place, true))
            .chain(publisher.measured.iter_mut().map(|place| (place, false)))
        {
            if place.group != "devices" {
                continue;
            }
            if let Some(space) = measured.get(&place.location)
                && place.space != *space
            {
                place.space = *space;
                changed |= shown;
            }
        }
        if changed {
            app.registry
                .places
                .replace_owner(ID, publisher.shown.clone());
            drop(guard);
            app.wake();
        }
    }

    /// While a window has the keyboard, ask the volumes how full they are
    /// every `MEASURED_EVERY`, on a thread of its own that ends once nobody
    /// looks (`App::looked_at`) or the plugin is disabled: another program
    /// filling a disk shows within the minute while Skwir is looked at.
    fn pace(&self, app: &App) {
        let lifetime = {
            let mut publisher = self.0.lock();
            let Some(lifetime) = publisher.lifetime.clone() else {
                return;
            };
            if publisher.pacing {
                return;
            }
            publisher.pacing = true;
            lifetime
        };
        let (this, weak) = (self.clone(), app.weak());
        let started = std::thread::Builder::new()
            .name("skwir-places-pace".into())
            .spawn(move || {
                let cancelled = lifetime.subscribe();
                loop {
                    // Received: the plugin was disabled.
                    if cancelled.receiver().recv_timeout(MEASURED_EVERY).is_ok() {
                        return;
                    }
                    let Some(app) = weak.upgrade() else {
                        return;
                    };
                    {
                        let mut publisher = this.0.lock();
                        // `on_disable` let go of the pacing.
                        if lifetime.is_cancelled() {
                            return;
                        }
                        // Asked under the lock `pace` takes: a window that
                        // takes the keyboard after this starts it again.
                        if !app.looked_at() {
                            publisher.pacing = false;
                            return;
                        }
                    }
                    this.measure(&app);
                }
            });
        if started.is_err() {
            self.0.lock().pacing = false;
        }
    }

    /// Run `job` on a worker for as long as the plugin is enabled.
    fn spawn(&self, app: &App, label: &'static str, job: impl FnOnce(&App) + Send + 'static) {
        let Some(lifetime) = self.lifetime() else {
            return;
        };
        let weak = app.weak();
        app.scheduler
            .spawn(Priority::Normal, label, lifetime, move || {
                if let Some(app) = weak.upgrade() {
                    job(&app);
                }
            });
    }
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct MountArgs {
    /// Block device, as listed in the sidebar (`/dev/sdb1`).
    device: String,
    #[serde(default)]
    pane: Option<skwir_core::workspace::PaneId>,
    /// Open the volume in a tab behind the one shown, not in the pane.
    #[serde(default)]
    tab: bool,
    /// A folder inside the volume to open once it is mounted, by the
    /// names leading to it: the one a pane could not show (ADR-149),
    /// opened in place of that step.
    #[serde(default)]
    below: Option<PathArg>,
}

// No `Debug`: the passphrase must not reach a log through a formatter.
#[derive(serde::Deserialize, schemars::JsonSchema)]
struct UnlockArgs {
    device: String,
    /// Secret. Handed to the system, never on a command line; never kept or
    /// logged.
    passphrase: String,
    #[serde(default)]
    pane: Option<skwir_core::workspace::PaneId>,
    /// Open the volume in a tab behind the one shown, not in the pane.
    #[serde(default)]
    tab: bool,
    /// A folder inside the volume to open once it is mounted, as
    /// `places.mount` takes it.
    #[serde(default)]
    below: Option<PathArg>,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct OpenLockedArgs {
    /// The locked volume's device, as listed in the sidebar (`/dev/sdb2`).
    device: String,
    /// What the question for its passphrase calls it: its label, or
    /// Skwir's words for one without (as data, `Words::to_data`).
    #[serde(default)]
    title: Option<Words>,
    /// What its passphrase is kept by in the keyring: its container's UUID.
    #[serde(default)]
    uuid: Option<String>,
    #[serde(default)]
    pane: Option<skwir_core::workspace::PaneId>,
    /// Open the volume in a tab behind the one shown, not in the pane.
    #[serde(default)]
    tab: bool,
    /// A folder inside the volume to open once it is mounted, as
    /// `places.mount` takes it.
    #[serde(default)]
    below: Option<PathArg>,
}

/// `places.open_image`.
#[derive(Default, serde::Deserialize, schemars::JsonSchema)]
struct OpenImageArgs {
    /// The image file, by absolute path; the pane's selection when
    /// omitted.
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
    #[serde(default)]
    pane: Option<skwir_core::workspace::PaneId>,
    /// Whether nothing in it can be changed. Left out: only an encrypted
    /// image is opened to be written in, as opening another so changes it.
    #[serde(default)]
    read_only: Option<bool>,
}

/// The disk images there are, by type: a CD's or DVD's, a raw disk's (LUKS
/// in one too), a Mac's, Windows' virtual disks.
static IMAGES: skwir_platform::mime::Types = skwir_platform::mime::Types::new(&[
    "application/x-cd-image",
    "application/x-raw-disk-image",
    "application/x-apple-diskimage",
    "application/x-vhd-disk",
    "application/x-vhdx-disk",
]);

/// Those Open as Volume takes on this system (ADR-172, 13): a loop device
/// reads no Mac's image and no virtual disk, `hdiutil` no virtual disk,
/// Windows no Mac's image.
#[cfg(target_os = "macos")]
const OPENED: &[&str] = &[
    "application/x-cd-image",
    "application/x-raw-disk-image",
    "application/x-apple-diskimage",
];
#[cfg(windows)]
const OPENED: &[&str] = &[
    "application/x-cd-image",
    "application/x-raw-disk-image",
    "application/x-vhd-disk",
    "application/x-vhdx-disk",
];
#[cfg(not(any(target_os = "macos", windows)))]
const OPENED: &[&str] = &["application/x-cd-image", "application/x-raw-disk-image"];

/// What `when` says of an image file this system opens.
fn images_when() -> String {
    let kinds: Vec<String> = OPENED.iter().map(|t| format!("kind:{t}")).collect();
    kinds.join("|")
}

/// `places.open_image`: the image file named attached as a volume,
/// unlocked where it is encrypted (its passphrase asked, never kept: the
/// file may be copied anywhere), mounted and shown.
fn open_image(
    places: &Places,
    app: &App,
    keyring: Arc<dyn passphrases::Keyring>,
    args: OpenImageArgs,
) -> anyhow::Result<Outcome> {
    let (entry, typed) = app
        .targets_typed(args.pane, args.entries)?
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::Error::from(not_an_image()))?;
    let kinds: Vec<String> = typed
        .file()
        .map(|name| skwir_platform::mime::by_names([name]))
        .into_iter()
        .flatten()
        .flatten()
        .map(|m| m.as_str().to_owned())
        .collect();
    anyhow::ensure!(kinds.iter().any(|m| IMAGES.contains(m)), not_an_image());
    let opened_here = skwir_platform::mime::Types::new(OPENED);
    if !kinds.iter().any(|m| opened_here.contains(m)) {
        return Err(skwir_core::system::not_yet_words(words!(
            places_image_not_yet =
                "Opening this kind of disk image is not available on { $system } yet",
            system = skwir_core::system::named(),
            note = "A gap on a system: a .dmg on Linux or Windows, a .vhd on Linux or a Mac."
        ))
        .into());
    }
    let path = entry.path;
    let title = Words::name_alone(
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    let read_only = args.read_only;
    let opened = Opened::new(args.pane, false, None)?;
    attach_with(
        places,
        app,
        Location::from_path(&path),
        words!(
            places_opening_image = "Opening…",
            note = "A disk image's place while it is being attached and mounted."
        ),
        opened,
        move |app, cancel| {
            match skwir_platform::places::attach_image(&path, read_only)? {
                skwir_platform::places::Attached::Device {
                    device,
                    locked,
                    held,
                } => {
                    let unlock = if locked {
                        // Known by its container's UUID, as a drive is.
                        Unlock::Asking {
                            title: Some(title.clone()),
                            uuid: skwir_platform::places::identity(&device).uuid,
                            keyring,
                        }
                    } else {
                        Unlock::Not
                    };
                    let uuid = match &unlock {
                        Unlock::Asking { uuid, .. } => uuid.clone(),
                        _ => None,
                    };
                    let mounted = unlocked_and_mounted(app, &device, unlock, cancel)?;
                    // Its passphrase kept: the image's menu forgets it.
                    if let (Some(_), Some(uuid)) = (&mounted, &uuid) {
                        passphrases::note_image(app, &path, uuid);
                    }
                    // Let go of by the system once unmounted; not mounted
                    // (its passphrase not given), let go of now, as `held`
                    // drops.
                    if mounted.is_some() {
                        // The volume is there all the same: shown.
                        if let Err(error) = held.keep_while_used() {
                            tracing::warn!("an image's device may stay once unmounted: {error:#}");
                        }
                    }
                    Ok(mounted)
                }
                skwir_platform::places::Attached::Mounted(point) => Ok(Some(point)),
                skwir_platform::places::Attached::Asks(image) => {
                    let volume = passphrases::Locked {
                        title: Some(&title),
                        uuid: image.uuid.as_deref(),
                    };
                    let opened = passphrases::open_kept_or_asked(
                        app,
                        &keyring,
                        &volume,
                        cancel,
                        |passphrase| image.open(passphrase),
                    )?;
                    if let (Some(_), Some(uuid)) = (&opened, &image.uuid) {
                        passphrases::note_image(app, &path, uuid);
                    }
                    Ok(opened)
                }
                skwir_platform::places::Attached::BySystem => Ok(None),
            }
        },
    );
    Ok(Outcome::Done)
}

/// The sidebar's place of the volume whose container is `uuid`, where it
/// shows one (a drive plugged in, mounted or locked; an image open).
fn shown_volume(app: &App, uuid: &str) -> Option<Place> {
    let key = format!("volume:{uuid}");
    app.registry.places.find(|place| {
        place.key.as_deref().is_some_and(|k| {
            k == key
                || k.strip_prefix(key.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        })
    })
}

/// The volume whose container is `uuid` as a question names it: its
/// place's name where the sidebar shows it, else the image file it was
/// noted in where one is named (never a name the caller made up), else
/// words for one.
fn volume_named(app: &App, uuid: &str, image: Option<&Path>) -> Arg {
    if let Some(place) = shown_volume(app, uuid) {
        return passphrases::named(&place.title);
    }
    match image.filter(|image| passphrases::image_kept(app, image).as_deref() == Some(uuid)) {
        Some(image) => Arg::Name(
            image
                .file_name()
                .unwrap_or(image.as_os_str())
                .to_string_lossy()
                .into_owned(),
        ),
        None => Arg::Words(Box::new(skwir_core::remembered::a_volume())),
    }
}

fn not_an_image() -> Words {
    words!(
        places_not_an_image = "name a disk image: an ISO, a raw disk image (.img), a Mac's .dmg, or a virtual disk (.vhd, .vhdx)",
        note = "An error an agent or a script reads: what was named is no disk image."
    )
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct ForgetArgs {
    /// The volume, by its container's UUID.
    volume: String,
    /// The image file it is in, which the question names where Skwir
    /// noted the volume there (its menu's).
    #[serde(default)]
    image: Option<PathArg>,
}

/// Refused where Skwir keeps no passphrase for the volume `args` name: as
/// `places.forget_passphrase` runs, and before the user is asked of an
/// agent's call.
fn passphrase_kept(args: &ForgetArgs, app: &App) -> anyhow::Result<()> {
    anyhow::ensure!(
        passphrases::remembered(app).contains(&args.volume),
        words!(places_no_passphrase_kept = "Skwir keeps no passphrase for this volume")
    );
    Ok(())
}

/// The context menu's items for the disk image `pane` has selected:
/// Forget Passphrase where Skwir keeps its volume's. From memory.
fn image_menu(app: &App, pane: Option<PaneId>) -> serde_json::Value {
    let selected = app.selected_refs(app.pane_or_active(pane));
    let [one] = selected.as_slice() else {
        return skwir_core::registry::menu_answer(&[]);
    };
    let Some(uuid) = passphrases::image_kept(app, &one.path) else {
        return skwir_core::registry::menu_answer(&[]);
    };
    skwir_core::registry::menu_answer(&[MenuItem::new(
        "context",
        words!(
            places_forget_passphrase_menu = "Forget Passphrase",
            note = "A menu item of an encrypted volume's place in the sidebar, and of a disk image's file: forget the passphrase Skwir keeps for it in the keyring."
        ),
        "",
        // Beside Open as Volume (10), as the user chose.
        11,
        Invocation::with_args(
            "places.forget_passphrase",
            &serde_json::json!({ "volume": uuid, "image": one.path }),
        ),
    )])
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct MenuArgs {
    #[serde(default)]
    pane: Option<PaneId>,
}

/// What a volume is unlocked with before it is mounted.
enum Unlock {
    /// Nothing: it is not locked.
    Not,
    /// The passphrase given (`places.unlock`).
    With(String),
    /// The one the keyring keeps, else the user's answer, or the system's
    /// own dialog where it asks itself (`places.open_locked`, ADR-088).
    Asking {
        /// What the question calls it; `None` for "this volume".
        title: Option<Words>,
        uuid: Option<String>,
        keyring: Arc<dyn Keyring>,
    },
}

/// The volume at `device`, unlocked as `unlock` says and mounted: where
/// it is mounted, `None` when the user cancelled. Blocks: on a worker.
fn unlocked_and_mounted(
    app: &App,
    device: &str,
    unlock: Unlock,
    cancel: &CancelToken,
) -> anyhow::Result<Option<PathBuf>> {
    use skwir_platform::places;
    let cleartext = match unlock {
        Unlock::Not => device.to_owned(),
        Unlock::With(passphrase) => places::unlock(device, &passphrase)?,
        Unlock::Asking { .. } if places::SYSTEM_ASKS => {
            return places::unlock_by_system(device, cancel);
        }
        Unlock::Asking {
            title,
            uuid,
            keyring,
        } => {
            let volume = passphrases::Locked {
                title: title.as_ref(),
                uuid: uuid.as_deref(),
            };
            let unlock = |passphrase: &str| places::unlock(device, passphrase);
            match passphrases::open_kept_or_asked(app, &keyring, &volume, cancel, unlock)? {
                Some(cleartext) => cleartext,
                None => return Ok(None),
            }
        }
    };
    places::mount(&cleartext).map(Some)
}

/// Where a volume mounted is opened, as its command asked.
struct Opened {
    pane: Option<skwir_core::workspace::PaneId>,
    /// In a tab behind the one shown, not in the pane.
    tab: bool,
    /// A folder inside it, by the names leading to it, opened in place of
    /// the step that could not show it (ADR-149); its top when `None`.
    below: Option<PathBuf>,
}

impl Opened {
    fn new(
        pane: Option<skwir_core::workspace::PaneId>,
        tab: bool,
        below: Option<PathArg>,
    ) -> anyhow::Result<Self> {
        let below = below.map(PathArg::into_inner);
        if let Some(below) = &below {
            skwir_core::registry::Reopen::below(below)?;
        }
        Ok(Opened { pane, tab, below })
    }

    /// The folder to show in the volume mounted at `point`: `below` it,
    /// name by name, so the volume's top asked again (an empty `below`, a
    /// pane showing the top itself) is `point` as it is written, never
    /// `point/`, which a location tells apart from it.
    fn at(&self, point: &Path) -> PathBuf {
        let mut at = point.to_path_buf();
        for part in self.below.iter().flat_map(|below| below.components()) {
            if let std::path::Component::Normal(name) = part {
                at.push(name);
            }
        }
        at
    }
}

/// Unlock as `unlock` says, mount, republish the places and open the
/// volume in the pane that asked, or with `tab` in a tab behind the one
/// shown; with `below`, the folder there inside it, in place of the step
/// the pane could not show, read again where the pane shows it already.
/// Everything blocks, so it runs on a worker; the pane is resolved now,
/// not when the work ends.
fn attach(places: &Places, app: &App, device: String, unlock: Unlock, opened: Opened) {
    // The place `volume_place` published for it.
    let location = Location::parse(&format!("device:{device}"));
    let busy = if matches!(unlock, Unlock::Not) {
        words!(
            places_mounting = "Mounting…",
            note = "A volume's place in the sidebar while it is being mounted."
        )
    } else {
        words!(
            places_unlocking = "Unlocking…",
            note = "An encrypted volume's place in the sidebar while it is being unlocked."
        )
    };
    attach_with(places, app, location, busy, opened, move |app, cancel| {
        unlocked_and_mounted(app, &device, unlock, cancel)
    });
}

/// `attach`, the volume at `location` unlocked and mounted by `mount`
/// (where it is mounted, `None` when the user cancelled), its place
/// saying `busy` meanwhile. The mount goes on whatever the pane does: it
/// may wait for a passphrase. Its showing is the pane's, asked now
/// (`App::going_in`): a location shown there meanwhile, another volume
/// asked there, or the pane closed lets it go, and a notice offers it.
fn attach_with(
    places: &Places,
    app: &App,
    location: Location,
    busy: Words,
    opened: Opened,
    mount: impl FnOnce(&App, &CancelToken) -> anyhow::Result<Option<PathBuf>> + Send + 'static,
) {
    let (pane, tab) = (app.pane_or_active(opened.pane), opened.tab);
    let this = places.clone();
    places.start_busy(app, location.clone(), busy);
    let Some(cancel) = places.lifetime() else {
        return;
    };
    // A tab opened behind takes nothing from the pane.
    let going = (!tab).then(|| app.going_in(pane)).flatten();
    places.spawn(app, "places-attach", move |app| {
        use skwir_core::app::NotifyLevel;
        let mounted = mount(app, &cancel);
        // Whatever happened, the set of volumes may have changed (a
        // container can unlock and its filesystem still fail to mount).
        this.end_busy(&location, matches!(mounted, Ok(Some(_))));
        this.populate(app);
        match mounted {
            Ok(None) => {}
            Ok(Some(path)) => {
                let location = Location::from_path(opened.at(&path));
                // Whether in a tab, `None` where it was let go. A window of
                // one tab (a dialog's, ADR-144, 2) shows a tab in place.
                let shown = if tab {
                    app.new_tab(Some(pane), Some(location.clone()), false)
                        .map(|(_, opened)| Some(opened != pane))
                } else if opened.below.is_some() && app.shows(pane, &location) {
                    // Shown already, as it could not be: read again now,
                    // whether or not the mount was told yet.
                    app.refresh_showing(&location.path().into_iter().collect::<Vec<_>>());
                    Ok(Some(false))
                } else if let Some(going) = &going {
                    app.navigate_going(pane, &location, opened.below.is_some(), going)
                        .map(|shown| shown.then_some(false))
                } else {
                    Ok(None)
                };
                let said = words!(
                    places_mounted = "Mounted { $name }",
                    name = Name::of(&path),
                    note = "The volume's name: where it is mounted."
                );
                match shown {
                    Ok(Some(true)) => app.notify(
                        NotifyLevel::Info,
                        words!(
                            places_mounted_in_tab = "Mounted { $name }, opened in a new tab",
                            name = Name::of(&path),
                            note = "The volume's name: where it is mounted."
                        ),
                    ),
                    Ok(Some(false)) => app.notify(NotifyLevel::Info, said),
                    // The pane went elsewhere since: the volume is offered.
                    Ok(None) => app.notify_from(
                        ID,
                        NotifyLevel::Info,
                        said,
                        vec![skwir_core::app::NotifyAction {
                            label: words!(
                                places_mounted_open = "Open",
                                note = "The button of \"Mounted …\" when the pane that asked for the volume went elsewhere meanwhile: show the volume in the pane."
                            ),
                            command: Invocation::navigate(&location),
                            answers: true,
                        }],
                    ),
                    Err(error) => app.notify(NotifyLevel::Error, Words::of_error(error)),
                }
            }
            // The user cancelled the system's password dialog.
            Err(error) if skwir_platform::places::is_dismissed(&error) => {}
            Err(error) => app.notify(
                NotifyLevel::Error,
                words!(
                    places_not_mounted_error = "The volume was not mounted: { $error }",
                    error = error,
                    note = "The error: why, as the system said it."
                ),
            ),
        }
    });
}

impl PlacesPlugin {
    /// Republish when a volume appears or disappears (udev keeps
    /// `/dev/disk/by-uuid`), is mounted or let go of by anyone, wherever
    /// (the table of mounts followed, `reach::follow`: udisks's
    /// `/run/media/<user>` and `/media/<user>`, fstab's `/mnt`); and when the
    /// bookmarks change, from here or another file manager. Bursts
    /// collapse into one refresh (`fs::Settled`), and a change of the
    /// table that leaves the volumes as they were (a container's mounts, a
    /// remote's) none.
    fn watch(&self, app: &App) {
        if let Some(lifetime) = self.places.0.lock().lifetime.clone() {
            // Not where the table holds no volume (Windows: the folders
            // programs mount in, rclone's): its Devices are its drives.
            #[cfg(not(windows))]
            self.follow_mounts(app, &lifetime);
            // Windows' too: what it says of removing a drive (ADR-149, 16).
            follow_unmounts(&self.places, app, &lifetime);
        }
        // The bookmarks' folder holds other settings: only the file counts
        // (writers replace it, so its name is among the event's paths). A
        // place's folder holds the user's files: only its `.directory`.
        let settings = skwir_platform::places::bookmarks_folders();
        // This watcher's folders, none yet: the one before, if the plugin
        // was on before, is gone with what it watched.
        let followed = PlaceFolders::default();
        let place_folders = followed.clone();
        let relevant = move |path: &std::path::Path| {
            skwir_platform::places::is_bookmarks_file(path)
                || path
                    .file_name()
                    .is_some_and(|name| name == skwir_core::folder_icon::FILE)
                || !(settings.iter().any(|folder| path.parent() == Some(folder))
                    || place_folders.holds(path.parent()))
        };
        let (places, weak) = (self.places.clone(), app.weak());
        // The bookmarks changed, here or in another program: the folders
        // they name followed (`watch_bookmarks`), on this thread of the
        // watcher's own. Held weakly: the watcher holds this thread's work.
        let held = Arc::downgrade(&self.watcher.0);
        let Some(mut watcher) =
            skwir_core::fs::Settled::start("skwir-places", SETTLE, relevant, move || {
                let Some(app) = weak.upgrade() else {
                    return false;
                };
                if let Some(held) = held.upgrade() {
                    Watcher(held).watch_bookmarks(&app);
                }
                // The system's own list too (Quick Access, Finder's
                // favorites), read on a thread of its own.
                places.read_system_bookmarks(&app);
                places.populate(&app);
                true
            })
        else {
            return;
        };
        // A folder that does not exist yet is simply not watched.
        watcher.watch(std::path::Path::new("/dev/disk/by-uuid"));
        *self.watcher.0.lock() = Some(Following {
            settled: Arc::new(Mutex::new(watcher)),
            followed,
        });
        // The folders followed are watched on a worker, never where the
        // plugin turns on (the program's start among them): adding a watch
        // resolves the folder's path, and a bookmark on a disk that sleeps
        // would wake it there.
        let Some(lifetime) = self.places.0.lock().lifetime.clone() else {
            return;
        };
        let (following, places, weak) = (self.watcher.clone(), self.places.clone(), app.weak());
        app.scheduler.spawn(
            Priority::Background,
            "places-follow",
            lifetime.child(),
            move || {
                if let Some(app) = weak.upgrade() {
                    following.watch_bookmarks(&app);
                    places.read_system_bookmarks(&app);
                }
            },
        );
    }
}

#[cfg(not(windows))]
impl PlacesPlugin {
    /// Follow the table of mounts (`reach::follow`): each change told
    /// reads the volumes on a worker, never on the table's own thread,
    /// which tells every follower in turn, and publishes them where they
    /// changed. What they were is read on a worker too, never where the
    /// plugin is registered.
    fn follow_mounts(&self, app: &App, lifetime: &CancelToken) {
        type Seen = Arc<Mutex<Option<Vec<skwir_platform::places::Mount>>>>;
        let seen: Seen = Arc::default();
        let read = |places: Places, seen: Seen, weak: std::sync::Weak<App>, first: bool| {
            move || {
                let now = skwir_platform::places::mounts();
                let changed = {
                    let mut seen = seen.lock();
                    if first && seen.is_some() {
                        return;
                    }
                    let changed = !first && seen.as_ref() != Some(&now);
                    *seen = Some(now);
                    changed
                };
                if changed && let Some(app) = weak.upgrade() {
                    places.populate(&app);
                }
            }
        };
        app.scheduler.spawn(
            Priority::Background,
            "places-mounts",
            lifetime.child(),
            read(self.places.clone(), Arc::clone(&seen), app.weak(), true),
        );
        let (places, weak, jobs) = (self.places.clone(), app.weak(), lifetime.clone());
        skwir_core::fs::reach::follow(lifetime, move || {
            if let Some(app) = weak.upgrade() {
                app.scheduler.spawn(
                    Priority::Background,
                    "places-mounts",
                    jobs.child(),
                    read(places.clone(), Arc::clone(&seen), app.weak(), false),
                );
            }
        });
    }
}

/// Why the volume `name` was not unmounted: `error`, as the system or
/// Skwir said it.
fn not_unmounted(name: Name, error: anyhow::Error) -> Words {
    words!(
        places_unmount_failed = "{ $name } was not unmounted: { $error }",
        name = name,
        error = error,
        note = "The volume's label; the error: why, as the system said it."
    )
}

/// How long an unmount waits for Skwir's own actions there to stop, once
/// cancelled (`wait_cut`): a copy stops within the file it copies.
const CUT: Duration = Duration::from_secs(10);

/// Skwir's own actions under way on the volume at `point`, before Skwir
/// lets go of it to unmount it (ADR-149, decision 10): they hold files
/// open there, so the system would refuse the unmount as busy, and say
/// another program holds it. Named and refused; with `force` (an agent's,
/// a script's), cancelled as Cancel stops them, those running after the
/// file they are at; the unmount waits for them to stop (`wait_cut`).
fn cut_or_refuse(app: &App, point: &Path, force: bool) -> anyhow::Result<()> {
    if force {
        app.executor.cancel_under(point);
        return Ok(());
    }
    app.executor
        .refuse_under_way(point)
        .map_err(|error| anyhow::Error::from(not_unmounted(Name::of(point), error)))
}

/// Wait, on a worker, until no action of Skwir's runs at or below `point`
/// any more, cancelled or not (`Executor::runs_in`: one cancelled holds its
/// files until it stops), or [`CUT`] passed, or `lifetime` ended: what
/// `cut_or_refuse` cancelled lets go of its files, and so does what the
/// user cancelled a moment before (a copy's Cancel), which refuses
/// nothing. At once where nothing runs.
fn wait_cut(app: &App, point: &Path, lifetime: Option<&CancelToken>) {
    let deadline = std::time::Instant::now() + CUT;
    while app.executor.runs_in(point)
        && std::time::Instant::now() < deadline
        && !lifetime.is_some_and(CancelToken::is_cancelled)
    {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Follow what other programs say of unmounting a volume
/// (`places::follow_unmounts`: GIO's and Solid's notices, udisks's jobs;
/// Windows' asking to remove a drive) and let go of it first, on a worker
/// (`App::release`, ADR-149 amended): what shows it stays, reading it by
/// its path. Skwir's own actions there hold it still and are named, with
/// Cancel. An unmount udisks refused, that no desktop announced
/// (`udisksctl`, udiskie: Skwir let go of it only as it was refused), is
/// said to be worth asking again, where a pane shows a folder there.
/// Skwir's own unmount says what became of it itself.
fn follow_unmounts(places: &Places, app: &App, lifetime: &CancelToken) {
    use skwir_platform::places::UnmountNotice;
    /// How long an announced unmount is the desktop's to retry and say.
    const ANNOUNCED: Duration = Duration::from_secs(30);
    let (weak, jobs, places) = (app.weak(), lifetime.clone(), places.clone());
    let announced: Mutex<Vec<(PathBuf, std::time::Instant)>> = Mutex::default();
    skwir_platform::places::follow_unmounts(lifetime, move |notice| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        // Judged as it is told, on the bus's thread (from memory, under
        // short locks): udisks tells of its job before it answers the
        // call, so Skwir's own Eject still marks the volume then, which it
        // no longer may once the job is run on a worker.
        let now = std::time::Instant::now();
        let (points, refused) = {
            let mut announced = announced.lock();
            announced.retain(|(_, at)| now.duration_since(*at) < ANNOUNCED);
            let (mut points, refused) = match notice {
                UnmountNotice::Announced(points) => {
                    announced.extend(points.iter().map(|point| (point.clone(), now)));
                    (points, false)
                }
                UnmountNotice::Begun(points) => (points, false),
                UnmountNotice::Refused(points) => (points, true),
            };
            // Skwir's own Eject: it let go first, and says itself.
            points.retain(|point| !places.unmounting(point));
            // A refusal a desktop announced is the desktop's to say.
            let told: Vec<(PathBuf, bool)> = points
                .into_iter()
                .map(|point| {
                    let desktops = announced.iter().any(|(at, _)| *at == point);
                    (point, desktops)
                })
                .collect();
            (told, refused)
        };
        if points.is_empty() {
            return;
        }
        let weak = app.weak();
        let lifetime = jobs.child();
        app.scheduler.spawn(
            Priority::Visible,
            "places-unmount-told",
            lifetime.clone(),
            move || {
                if let Some(app) = weak.upgrade() {
                    let_go_told(&app, points, refused, &lifetime);
                }
            },
        );
    });
}

/// What another program said of an unmount, on a worker
/// ([`follow_unmounts`]): each of `points` (with whether a desktop
/// announced it) let go of as it is begun or announced, and Skwir's own
/// actions still under way there named; then what a names index holds
/// there, once Skwir let go of every point, each on a job of its own so
/// that none waits for another's engine (ADR-150, 18). A refusal said where
/// it is worth asking again.
fn let_go_told(app: &App, points: Vec<(PathBuf, bool)>, refused: bool, lifetime: &CancelToken) {
    let home = skwir_platform::places::home().unwrap_or_else(|| PathBuf::from("/"));
    let mut let_go = Vec::new();
    for (point, desktops) in points {
        let named: Vec<Words> = app
            .executor
            .under_way_in(&point)
            .into_iter()
            .map(|title| {
                words!(
                    places_under_way_title = "{ $title }",
                    title = skwir_core::words::Named(title),
                    note = "An action's title (copy 3 items to USB), quoted."
                )
            })
            .collect();
        if refused {
            if named.is_empty() && !desktops && shows_below(app, &point) {
                app.notify(
                    NotifyLevel::Warning,
                    words!(
                        places_unmount_retry = "{ $volume } was not unmounted. Skwir is no longer using it: if nothing else is, unmount it again.",
                        volume = Name::of(&point),
                        note = "Another program (udisksctl, udiskie) unmounted a drive Skwir was showing, which was refused as something used it; Skwir let go of it as it was asked, but another program may use it still. volume: the drive's name."
                    ),
                );
            }
            continue;
        }
        tracing::debug!(?point, "let go of before another program unmounts it");
        if let Err(error) = app.release(&point, &Location::from_path(&home)) {
            tracing::debug!(?point, "not let go of before its unmount: {error:#}");
        }
        let_go.push(point.clone());
        if named.is_empty() {
            continue;
        }
        app.notify_from(
            ID,
            NotifyLevel::Warning,
            words!(
                places_unmount_held = "{ $volume } is being unmounted, but { $count ->
                    [1] { $actions } is still under way on it
                   *[other] { $actions } are still under way on it
                }",
                volume = Name::of(&point),
                count = named.len(),
                actions = skwir_core::words::List::and(named),
                note = "Another program unmounts a drive while Skwir copies to it (or moves, deletes there): volume: the drive's name; actions: what Skwir does there. Its button cancels them."
            ),
            vec![skwir_core::app::NotifyAction {
                label: words!(
                    places_unmount_held_cancel = "Cancel",
                    note = "The button of \"… is being unmounted, but … is still under way on it\": cancel what Skwir does on the drive."
                ),
                command: Invocation::new("cancel_in")
                    .with("folder", PathArg::from(point.as_path())),
                answers: true,
            }],
        );
    }
    // A names index's engine lets go of them too, as it reads a volume it
    // was asked to keep: once Skwir let go of every one, which none of
    // these waits delays.
    for point in let_go {
        let (weak, lifetime) = (app.weak(), lifetime.clone());
        app.scheduler.spawn(
            Priority::Visible,
            "places-unmount-index",
            lifetime.clone(),
            move || {
                if let Some(app) = weak.upgrade() {
                    app.names.release(&point, &lifetime);
                }
            },
        );
    }
}

/// Whether a pane shows a folder at or below `point`.
fn shows_below(app: &App, point: &Path) -> bool {
    app.workspace.read().panes().iter().any(|pane| {
        pane.location()
            .and_then(Location::path)
            .is_some_and(|path| path.starts_with(point))
    })
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct PathArgs {
    /// A volume's mount point.
    #[serde(default)]
    path: Option<PathArg>,
    /// Unmount it even while Skwir's own actions are under way there
    /// (a copy to it), which are cancelled first, as Cancel stops them.
    #[serde(default)]
    force: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct TargetArgs {
    /// A folder. When omitted: the pane's single selected folder, or the
    /// folder it shows when nothing is selected.
    #[serde(default)]
    path: Option<PathArg>,
    /// The folder the pane shows, whatever is selected.
    #[serde(default)]
    shown: bool,
    #[serde(default)]
    pane: Option<PaneId>,
    /// Set by a toast's Undo: the result offers Redo instead.
    #[serde(default)]
    undo: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct BookmarkArgs {
    #[serde(flatten)]
    target: TargetArgs,
    /// Its label; the folder's own name when omitted.
    #[serde(default)]
    title: Option<String>,
    /// The bookmark it goes before; last when omitted.
    #[serde(default)]
    before: Option<MarkArg>,
    /// The filter the folder was shown with, which nothing keeps (the
    /// core `keep` with the query plugin off, ADR-109): its toast says the
    /// bookmark is the folder alone.
    #[serde(default)]
    unkept: Option<String>,
    /// Kept in the bookmarks file too where the system's own list keeps it
    /// (Quick Access pins it, Finder shows it): a removal undone, which
    /// puts back what the file held.
    #[serde(default)]
    in_file: bool,
    /// Pinned to Quick Access again (Windows): an unpin undone. With
    /// `in_file` alone, the file's record is put back and nothing pinned.
    #[serde(default)]
    pinned: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct AddressArgs {
    /// The address as the bookmarks file writes it
    /// (`sftp://me@example.com/home/me`).
    address: String,
    /// Its label; its last part when omitted.
    #[serde(default)]
    title: Option<String>,
    /// The bookmark it goes before; last when omitted.
    #[serde(default)]
    before: Option<MarkArg>,
    #[serde(default)]
    undo: bool,
}

/// A bookmark named in a command's arguments: a folder's path, or
/// `{"address": "sftp://…"}` for a remote folder's.
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
enum MarkArg {
    Address { address: String },
    Folder(PathArg),
}

impl MarkArg {
    fn into_marked(self) -> Marked {
        match self {
            Self::Address { address } => Marked::Address(address),
            Self::Folder(path) => Marked::Folder(path.into_inner()),
        }
    }
}

/// `mark` as a command's argument names it ([`MarkArg`]).
fn mark_json(mark: &Marked) -> serde_json::Value {
    match mark {
        Marked::Folder(path) => serde_json::json!(PathArg::from(path.as_path())),
        Marked::Address(address) => serde_json::json!({ "address": address }),
    }
}

/// The bookmark a rename or a move is about: `path`'s, else `address`'s.
fn named(path: Option<PathArg>, address: Option<String>) -> anyhow::Result<Marked> {
    match (path, address) {
        (Some(path), _) => Ok(Marked::Folder(path.into_inner())),
        (None, Some(address)) => Ok(Marked::Address(address)),
        (None, None) => anyhow::bail!(words!(
            places_which_bookmark = "which bookmark? pass its path or its address",
            note = "An error a script or an agent reads when it names no bookmark."
        )),
    }
}

/// `address` as the bookmarks file writes it: a URI, escaped.
fn address_uri(address: &Location) -> String {
    skwir_platform::uri::address_uri(
        &address.scheme,
        &skwir_core::location::unescape(&address.rest),
    )
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct RenameArgs {
    /// The bookmarked folder.
    #[serde(default)]
    path: Option<PathArg>,
    /// The bookmarked address, for a remote folder's bookmark.
    #[serde(default)]
    address: Option<String>,
    /// Its new label; empty for the folder's own name.
    title: String,
    #[serde(default)]
    undo: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct MoveArgs {
    /// The bookmarked folder.
    #[serde(default)]
    path: Option<PathArg>,
    /// The bookmarked address, for a remote folder's bookmark.
    #[serde(default)]
    address: Option<String>,
    /// The bookmark it goes before (a folder's path, or
    /// `{"address": …}`); last when omitted.
    #[serde(default)]
    before: Option<MarkArg>,
    #[serde(default)]
    undo: bool,
}

/// The folder a bookmark command is about: the one named, else the pane's
/// single selected folder, else the folder the pane shows.
fn target(app: &App, args: TargetArgs) -> anyhow::Result<PathBuf> {
    if let Some(path) = args.path {
        return Ok(path.into_inner());
    }
    let pane = app.pane_or_active(args.pane);
    if !args.shown {
        match app.selected_refs(pane).as_slice() {
            [] => {}
            [one] => {
                let path = one.resolve()?;
                anyhow::ensure!(
                    path.is_dir(),
                    words!(places_only_folders = "only folders can be bookmarked")
                );
                return Ok(path);
            }
            _ => anyhow::bail!(words!(
                places_select_one_folder = "select one folder",
                note =
                    "An error when several files are selected and one folder is to be bookmarked."
            )),
        }
    }
    app.pane_dir(pane)
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The command that applies `edit`, from a toast's button.
fn invocation(edit: &BookmarkEdit, undo: bool) -> Invocation {
    let arg = |path: &Path| PathArg::from(path);
    let before = |before: &Option<Marked>| before.as_ref().map(mark_json);
    // A rename's or a move's bookmark, as its command names it.
    let which = |mark: &Marked| match mark {
        Marked::Folder(path) => serde_json::json!({ "path": arg(path) }),
        Marked::Address(address) => serde_json::json!({ "address": address }),
    };
    let (name, args) = match edit {
        BookmarkEdit::Add {
            path,
            title,
            before: b,
            in_file,
            pinned,
        } => {
            let mut args =
                serde_json::json!({ "path": arg(path), "title": title, "before": before(b) });
            if *in_file {
                args["in_file"] = true.into();
            }
            if *pinned {
                args["pinned"] = true.into();
            }
            ("places.bookmark", args)
        }
        BookmarkEdit::Remove { path } => (
            "places.unbookmark",
            serde_json::json!({ "path": arg(path) }),
        ),
        BookmarkEdit::Rename { mark, title } => {
            let mut args = which(mark);
            args["title"] = serde_json::json!(title.clone().unwrap_or_default());
            ("places.rename_bookmark", args)
        }
        BookmarkEdit::Move { mark, before: b } => {
            let mut args = which(mark);
            args["before"] = serde_json::json!(before(b));
            ("places.move_bookmark", args)
        }
        BookmarkEdit::AddAddress {
            address,
            title,
            before: b,
        } => (
            "places.bookmark_address",
            serde_json::json!({ "address": address, "title": title, "before": before(b) }),
        ),
        BookmarkEdit::RemoveAddress { address } => (
            "places.unbookmark_address",
            serde_json::json!({ "address": address }),
        ),
    };
    let mut args = args;
    args["undo"] = serde_json::json!(undo);
    Invocation::with_args(name, &args)
}

/// A name as the bookmarks file keeps it: one line, none when empty.
fn one_line(title: Option<&str>) -> Option<String> {
    let title = title?.split(['\n', '\r']).collect::<Vec<_>>().join(" ");
    Some(title.trim().to_owned()).filter(|t| !t.is_empty())
}

/// What an edit did, in a sentence, or what it found when it did nothing.
/// `shown` is the bookmark's label before the edit, when it had one;
/// `finder_keeps`, that Finder's sidebar still keeps the folder after it
/// (a Mac's removal takes Skwir's bookmark alone, and the row stays).
fn describe(
    edit: &BookmarkEdit,
    shown: Option<&str>,
    done: bool,
    finder_keeps: bool,
) -> Option<Words> {
    let own = || {
        edit.path().map_or_else(
            || edit.address().map(address_name).unwrap_or_default(),
            name_of,
        )
    };
    let before = || Name(shown.map_or_else(own, str::to_owned));
    Some(match (edit, done) {
        // A Mac's bookmark is Skwir's alone, Finder's sidebar unchanged:
        // said, as its favorites are shown beside them.
        (BookmarkEdit::Add { title, .. }, true) if cfg!(target_os = "macos") => words!(
            places_bookmarked_in_skwir =
                "Bookmarked { $name } in Skwir; Finder's sidebar is left as it is",
            name = Name(one_line(title.as_deref()).unwrap_or_else(own)),
            note = "The bookmark's name, as the sidebar shows it. On a Mac, Skwir keeps its bookmarks itself, beside Finder's sidebar favorites, which it shows and never changes."
        ),
        (BookmarkEdit::Add { title, .. } | BookmarkEdit::AddAddress { title, .. }, true) => {
            words!(
                places_bookmarked = "Bookmarked { $name }",
                name = Name(one_line(title.as_deref()).unwrap_or_else(own)),
                note = "The bookmark's name, as the sidebar shows it."
            )
        }
        (BookmarkEdit::Add { .. } | BookmarkEdit::AddAddress { .. }, false) => words!(
            places_already_bookmarked = "{ $name } is already bookmarked",
            name = before(),
            note = "The bookmark's name, as the sidebar shows it."
        ),
        // Finder's favorite stays one: its row stays, said why.
        (BookmarkEdit::Remove { .. }, true) if finder_keeps => words!(
            places_unbookmarked_finder_keeps =
                "Removed { $name } from Skwir's bookmarks; Finder's sidebar keeps it",
            name = before(),
            note = "The bookmark's name, as the sidebar showed it. On a Mac, Skwir keeps its bookmarks itself, beside Finder's sidebar favorites, which it shows and never changes: this folder was both, and stays in the sidebar as Finder's."
        ),
        (BookmarkEdit::Remove { .. } | BookmarkEdit::RemoveAddress { .. }, true) => words!(
            places_unbookmarked = "Removed { $name } from bookmarks",
            name = before(),
            note = "The bookmark's name, as the sidebar showed it."
        ),
        (BookmarkEdit::Remove { .. } | BookmarkEdit::RemoveAddress { .. }, false) => words!(
            places_not_bookmarked = "{ $name } is not bookmarked",
            name = Name(own()),
            note = "The folder's name, or the last part of a remote folder's address."
        ),
        (BookmarkEdit::Rename { title, .. }, true) => words!(
            places_bookmark_renamed = "Renamed bookmark { $name } to { $to }",
            name = before(),
            to = Name(one_line(title.as_deref()).unwrap_or_else(own)),
            note = "The bookmark's name before, and the one it shows now."
        ),
        (BookmarkEdit::Move { .. }, true) => words!(
            places_bookmark_moved = "Moved bookmark { $name }",
            name = before(),
            note = "The bookmark's name, moved among the sidebar's bookmarks."
        ),
        // Renamed to its own name, dropped where it was: nothing to say.
        (BookmarkEdit::Rename { .. } | BookmarkEdit::Move { .. }, false) => return None,
    })
}

impl Places {
    /// Apply `edit` to the bookmarks, republish, and say what happened
    /// with the way back: Undo, or Redo when this was an undo. Asked on
    /// the window's thread, it runs on a worker and says its failure;
    /// anywhere else (an agent's call, a script's, another plugin's
    /// worker) it runs where it is, and its failure is the caller's, who
    /// then knows the bookmark was not kept.
    fn edit(
        &self,
        app: &App,
        edit: BookmarkEdit,
        undo: bool,
        watcher: Watcher,
    ) -> anyhow::Result<()> {
        self.edit_saying(app, edit, undo, watcher, None)
    }

    /// [`Places::edit`], its toast also saying that the filter the folder
    /// was shown with, `unkept`, is not kept with it (the core `keep`
    /// with nothing that keeps a filter, ADR-109).
    fn edit_saying(
        &self,
        app: &App,
        edit: BookmarkEdit,
        undo: bool,
        watcher: Watcher,
        unkept: Option<String>,
    ) -> anyhow::Result<()> {
        if !skwir_core::scheduler::on_window_thread() {
            return self.apply(app, &edit, undo, &watcher, unkept.as_deref());
        }
        let this = self.clone();
        self.spawn(app, "places-bookmarks", move |app| {
            if let Err(error) = this.apply(app, &edit, undo, &watcher, unkept.as_deref()) {
                app.notify(
                    NotifyLevel::Error,
                    words!(
                        places_bookmarks_not_changed = "The bookmarks were not changed: { $error }",
                        error = error,
                        note = "The error: why the bookmarks file was not written."
                    ),
                );
            }
        });
        Ok(())
    }

    fn apply(
        &self,
        app: &App,
        edit: &BookmarkEdit,
        undo: bool,
        watcher: &Watcher,
        unkept: Option<&str>,
    ) -> anyhow::Result<()> {
        // A new bookmark is a folder; one coming back (an undone removal)
        // may be missing, and was a bookmark all the same.
        if let BookmarkEdit::Add { path, .. } = edit
            && !undo
            && !path.is_dir()
        {
            anyhow::bail!(words!(
                places_not_a_folder = "{ $name } is not a folder: only folders can be bookmarked",
                name = Name::of(path)
            ));
        }
        let shown = match edit.address() {
            Some(address) => skwir_platform::places::remote_bookmarks()
                .into_iter()
                .find(|b| b.address == address)
                .map(|b| b.title),
            None => skwir_platform::places::bookmarks()
                .into_iter()
                .find(|b| Some(b.path.as_path()) == edit.path())
                .map(|b| b.title),
        };
        // The bookmark is the folder alone: its filter is said to be left.
        let said = |done: Words| match unkept {
            Some(filter) => words!(
                places_filter_not_kept = "{ $done }; its filter { $filter } is not kept with it",
                done = done,
                filter = skwir_core::words::Name(filter.to_owned()),
                note = "What was done to a bookmark (a sentence of its own: \"Bookmarked “Docs”\"), then that the filter the folder was shown with, as typed, is not kept with the bookmark."
            ),
            None => done,
        };
        if let Some(inverse) = skwir_platform::places::edit_bookmarks(edit)? {
            watcher.watch_bookmarks(app);
            self.populate(app);
            let finder_keeps = matches!(edit, BookmarkEdit::Remove { .. })
                && skwir_platform::places::bookmarks()
                    .iter()
                    .any(|b| b.kept == Kept::Finder && Some(b.path.as_path()) == edit.path());
            if let Some(text) = describe(edit, shown.as_deref(), true, finder_keeps) {
                app.notify_undoable(said(text), undo, invocation(&inverse, !undo));
            }
        } else if let Some(text) = describe(edit, shown.as_deref(), false, false) {
            app.notify(NotifyLevel::Info, said(text));
        }
        Ok(())
    }
}

impl Plugin for PlacesPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(places_plugin_title = "Places")
    }

    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            places_plugin_description = "Sidebar entries from your home, XDG user folders, GTK bookmarks, and mounted volumes"
        )
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Essentials)
    }

    fn requirements(&self) -> Vec<skwir_core::plugin::Requirement> {
        // udisks mounts on Linux alone: a Mac's `diskutil` and Windows are
        // the system's own.
        if !cfg!(target_os = "linux") {
            return Vec::new();
        }
        vec![skwir_core::plugin::Requirement::new(
            "udisks2",
            words!(
                places_needs_udisks = "Mounting, unlocking and unmounting volumes from the sidebar",
                note = "What stops working without udisks, the system's service that mounts volumes (a name)."
            ),
            skwir_platform::places::udisks_present,
        )]
    }

    fn follows_settings(&self) -> &'static [&'static str] {
        &[
            skwir_core::fs::SIZE_UNITS_KEY,
            skwir_core::settings::ENCRYPTED_PREVIEWS_OF,
        ]
    }

    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        // Another Skwir remembered or forgot a passphrase; or sizes are
        // counted otherwise, which a volume without a label is named by;
        // or an encrypted drive's previews are kept otherwise, as its menu
        // says.
        if keys
            .iter()
            .any(|k| k == passphrases::REMEMBERED || self.follows_settings().contains(&k.as_str()))
        {
            self.places.populate(app);
        }
    }

    fn on_looked_at(&self, app: &App) {
        self.places.measure(app);
        self.places.pace(app);
    }

    fn on_disable(&self, _app: &App) {
        *self.watcher.0.lock() = None;
        let mut publisher = self.places.0.lock();
        if let Some(lifetime) = publisher.lifetime.take() {
            lifetime.cancel();
        }
        // Its thread ends at the cancel, leaving this to say.
        publisher.pacing = false;
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Programs])
    }
    fn register(&self, app: &App) {
        // A headless test's app asks none of the machine's services: its
        // bookmarks are the file's alone, never Quick Access's nor
        // Finder's, and no edit of it pins there.
        skwir_platform::places::ask_the_systems_list(app.index_services());
        {
            let mut publisher = self.places.0.lock();
            if let Some(previous) = publisher.lifetime.replace(app.lifetime().child()) {
                previous.cancel();
            }
            // A thread pacing for the lifetime before ends with it.
            publisher.pacing = false;
        }
        app.settings
            .declare(skwir_core::settings::SettingSpec::data(
            passphrases::REMEMBERED,
            words!(
                places_remembered_setting =
                    "The encrypted volumes whose passphrase is kept in the keyring, by their UUID"
            ),
            toml::Value::Array(Vec::new()),
        ));
        app.settings
            .declare(skwir_core::settings::SettingSpec::data(
            passphrases::IMAGES,
            words!(
                places_remembered_images_setting =
                    "The disk images holding a volume whose passphrase is kept in the keyring, each by a hash of its path, with the volume's UUID"
            ),
            toml::Value::Table(toml::Table::new()),
        ));
        self.places.populate(app);
        // A folder's own icon answered otherwise (the plugin that answers
        // it turned on or off): its folders followed or no longer, and
        // scanned again, on a worker. The icon's providers alone: the
        // others that plugins register as the program starts change
        // nothing the scan asks.
        let (places, watcher, weak) = (self.places.clone(), self.watcher.clone(), app.weak());
        app.fields
            .follow(ID, skwir_core::entry::keys::ICON, move || {
                let Some(app) = weak.upgrade() else { return };
                let Some(lifetime) = places.0.lock().lifetime.clone() else {
                    return;
                };
                let (places, watcher, weak) = (places.clone(), watcher.clone(), app.weak());
                app.scheduler.spawn(
                    Priority::Background,
                    "places-icons",
                    lifetime.child(),
                    move || {
                        if let Some(app) = weak.upgrade() {
                            watcher.watch_bookmarks(&app);
                            places.populate(&app);
                        }
                    },
                );
            });
        // A plan that ended may have filled a volume or freed room on it:
        // asked at once, not at the next rescan.
        let (places, weak) = (self.places.clone(), app.weak());
        app.executor.observe(
            ID,
            Arc::new(move |changes| {
                if !changes.is_empty()
                    && let Some(app) = weak.upgrade()
                {
                    places.measure(&app);
                }
            }),
        );
        let places = self.places.clone();
        app.commands
            .register::<NoArgs, _>(
                ID,
                Topic::Places,
                "places.refresh",
                words!(places_refresh = "Refresh places"),
                words!(places_refresh_description = "Re-scan user folders, bookmarks, and mounts"),
                move |_, app| {
                    // On a worker: where the user's folders are is asked
                    // again (one Windows or a Mac moved is seen), and the
                    // window's thread reads nothing.
                    let again = places.clone();
                    places.spawn(app, "places-refresh", move |app| {
                        skwir_platform::places::read_user_folders_again();
                        again.populate(app);
                    });
                    Ok(Outcome::Done)
                },
            )
            .shows();
        let (places, watcher) = (self.places.clone(), self.watcher.clone());
        app.commands.register::<BookmarkArgs, _>(
            ID,
            Topic::Places,
            "places.bookmark",
            words!(places_bookmark = "Add to bookmarks"),
            words!(
                places_bookmark_description =
                    "Add a folder to the desktop's shared bookmarks (the GTK bookmarks file)"
            ),
            move |args, app| {
                let undo = args.target.undo;
                let unkept = args.unkept;
                let path = target(app, args.target)?;
                // A remote folder is kept by its address, which connects
                // again once its mount is gone (ADR-077).
                if let Some(address) = app.address_of(&Location::from_path(&path)) {
                    let edit = BookmarkEdit::AddAddress {
                        address: address_uri(&address),
                        title: args.title,
                        before: args.before.map(MarkArg::into_marked),
                    };
                    places.edit_saying(app, edit, undo, watcher.clone(), unkept)?;
                    return Ok(Outcome::Done);
                }
                // Restored or deleted, a folder of the trash leaves the
                // bookmark leading nowhere.
                if skwir_core::op::in_trash(&path).is_some() {
                    anyhow::bail!(words!(
                        places_in_trash = "{ $name } is in the trash: restore it first",
                        name = Name(
                            path.file_name()
                                .unwrap_or(path.as_os_str())
                                .display()
                                .to_string()
                        ),
                        note = "The folder asked to be bookmarked."
                    ));
                }
                let edit = BookmarkEdit::Add {
                    path,
                    title: args.title,
                    before: args.before.map(MarkArg::into_marked),
                    in_file: args.in_file,
                    pinned: args.pinned,
                };
                places.edit_saying(app, edit, undo, watcher.clone(), unkept)?;
                Ok(Outcome::Done)
            },
        );
        let (places, watcher) = (self.places.clone(), self.watcher.clone());
        app.commands.register::<TargetArgs, _>(
            ID,
            Topic::Places,
            "places.unbookmark",
            words!(places_unbookmark = "Remove from bookmarks"),
            words!(
                places_unbookmark_description = "Remove a folder from the desktop's shared bookmarks; the folder stays where it is"
            ),
            move |args, app| {
                let undo = args.undo;
                let path = target(app, args)?;
                places.edit(app, BookmarkEdit::Remove { path }, undo, watcher.clone())?;
                Ok(Outcome::Done)
            },
        );
        let (places, watcher) = (self.places.clone(), self.watcher.clone());
        app.commands.register::<AddressArgs, _>(
            ID,
            Topic::Places,
            "places.bookmark_address",
            words!(places_bookmark_address = "Bookmark an address"),
            words!(
                places_bookmark_address_description = "Add a remote folder's address (sftp://, smb://…) to the desktop's shared bookmarks"
            ),
            move |args, app| {
                let edit = BookmarkEdit::AddAddress {
                    address: args.address,
                    title: args.title,
                    before: args.before.map(MarkArg::into_marked),
                };
                places.edit(app, edit, args.undo, watcher.clone())?;
                Ok(Outcome::Done)
            },
        );
        let (places, watcher) = (self.places.clone(), self.watcher.clone());
        app.commands.register::<AddressArgs, _>(
            ID,
            Topic::Places,
            "places.unbookmark_address",
            words!(places_unbookmark_address = "Remove an address from bookmarks"),
            words!(
                places_unbookmark_address_description =
                    "Remove a remote folder's address from the desktop's shared bookmarks"
            ),
            move |args, app| {
                let edit = BookmarkEdit::RemoveAddress {
                    address: args.address,
                };
                places.edit(app, edit, args.undo, watcher.clone())?;
                Ok(Outcome::Done)
            },
        );
        let (places, watcher) = (self.places.clone(), self.watcher.clone());
        app.commands.register::<RenameArgs, _>(
            ID, Topic::Places,
            "places.rename_bookmark",
            words!(places_rename_bookmark = "Rename bookmark"),
            words!(
                places_rename_bookmark_description = "Change the name a bookmark shows in the sidebar (a folder's, or a remote folder's by its address); the folder keeps its own"
            ),
            move |args, app| {
                let edit = BookmarkEdit::Rename {
                    mark: named(args.path, args.address)?,
                    title: Some(args.title),
                };
                places.edit(app, edit, args.undo, watcher.clone())?;
                Ok(Outcome::Done)
            },
        );
        let (places, watcher) = (self.places.clone(), self.watcher.clone());
        app.commands.register::<MoveArgs, _>(
            ID, Topic::Places,
            "places.move_bookmark",
            words!(places_move_bookmark = "Move bookmark"),
            words!(
                places_move_bookmark_description = "Put a bookmark (a folder's, or a remote folder's by its address) before another in the sidebar, or last"
            ),
            move |args, app| {
                let edit = BookmarkEdit::Move {
                    mark: named(args.path, args.address)?,
                    before: args.before.map(MarkArg::into_marked),
                };
                places.edit(app, edit, args.undo, watcher.clone())?;
                Ok(Outcome::Done)
            },
        );
        let places = self.places.clone();
        app.commands.register::<PathArgs, _>(
            ID, Topic::Places,
            "places.unmount",
            words!(places_unmount = "Unmount volume"),
            words!(
                places_unmount_description = "Detach a removable volume through udisks so it can be unplugged"
            ),
            move |args, app| {
                let path = args
                    .path
                    .ok_or_else(|| {
                        anyhow::Error::from(words!(
                            places_which_volume = "which volume? pass its mount point",
                            note = "An error a script or an agent reads when it names no volume."
                        ))
                    })?;
                let mount = skwir_platform::places::mounts()
                    .into_iter()
                    .find(|mount| mount.path == *path && mount.udisks)
                    .ok_or_else(|| {
                        anyhow::Error::from(words!(
                            places_not_removable = "not a removable volume"
                        ))
                    })?;
                // Skwir's own work there is named, not cut, unless asked
                // (an agent's, a script's `force`): the system would refuse
                // the unmount as busy all the same.
                cut_or_refuse(app, &mount.path, args.force)?;
                let this = places.clone();
                let location = Location::from_path(&mount.path);
                places.start_busy_as(
                    app,
                    location.clone(),
                    Some(device_location(&mount.source)),
                    words!(
                        places_unmounting = "Unmounting…",
                        note = "A volume's place in the sidebar while it is being unmounted."
                    ),
                );
                // Nothing of skwir's may hold the volume: what shows it
                // stays, reading it by its path, and says so once it is
                // unmounted (ADR-149, amended).
                let home = Location::from_path(
                    skwir_platform::places::home().unwrap_or_else(|| PathBuf::from("/")),
                );
                app.release(&mount.path, &home)?;
                let lifetime = places.lifetime();
                places.spawn(app, "places-unmount", move |app| {
                    use skwir_core::app::NotifyLevel;
                    // A volume the user mounted is called by its folder's
                    // name, its label as written.
                    let named = || Name::of(&mount.path);
                    // What was cancelled there ends first, by `force` or
                    // by the user a moment before: it holds files there
                    // until then.
                    wait_cut(app, &mount.path, lifetime.as_ref());
                    // Written first, while still mounted: the row stays busy
                    // until the drive has it all, and a write that fails is
                    // reported instead of lost.
                    if let Err(error) = skwir_platform::places::flush(&mount.path) {
                        this.end_busy(&location, false);
                        this.populate(app);
                        app.notify(
                            NotifyLevel::Error,
                            words!(
                                places_unmount_unwritten = "{ $name } was not unmounted: not everything could be written to it ({ $error })",
                                name = named(),
                                error = error,
                                note = "The volume's label; the error: why the system could not write it."
                            ),
                        );
                        return;
                    }
                    // A names index's engine, reading a volume it was asked
                    // to keep, lets go of it too: answered once nothing of
                    // it is held, within its own bound (ADR-150, 18). Asked
                    // before Skwir's last let-go, which its wait would
                    // otherwise eat into.
                    if let Some(lifetime) = lifetime.as_ref() {
                        app.names.release(&mount.path, lifetime);
                    }
                    // The windows let go of what shows a file there for
                    // `LETTING_GO` from `release` on, which the wait, the
                    // flush and the indexes may outlast: let go of again as
                    // udisks is asked, so its tries meet nothing of Skwir's
                    // there. Nothing waits between this and the unmount.
                    if let Err(error) = app.release(&mount.path, &home) {
                        tracing::debug!("not let go of again before its unmount: {error:#}");
                    }
                    // Asked again while busy, for `RELEASE` from udisks's
                    // first answer: what Skwir let go of may take a moment
                    // to close.
                    let unmounted = skwir_platform::places::unmount(
                        &mount.source,
                        RELEASE,
                        &mut || !lifetime.as_ref().is_none_or(CancelToken::is_cancelled),
                    );
                    this.end_busy(&location, unmounted.is_ok());
                    this.populate(app);
                    match unmounted {
                        Ok(skwir_platform::places::Unmounted { locked: Ok(()) }) => app.notify(
                            NotifyLevel::Info,
                            words!(
                                places_unmounted = "{ $name } can be removed",
                                name = named(),
                                note = "The volume's label: it was unmounted and can be unplugged."
                            ),
                        ),
                        // Unmounted, and its container left unlocked: the
                        // user cancelled the system's password dialog for
                        // the lock, or the lock failed.
                        Ok(skwir_platform::places::Unmounted { locked: Err(error) })
                            if skwir_platform::places::is_dismissed(&error) =>
                        {
                            app.notify(
                                NotifyLevel::Info,
                                words!(
                                    places_unmounted_unlocked = "{ $name } was unmounted, and is still unlocked",
                                    name = named(),
                                    note = "The volume's label: it was unmounted, but its encrypted container was left unlocked, as the user cancelled the password the system asked to lock it."
                                ),
                            );
                        }
                        Ok(skwir_platform::places::Unmounted { locked: Err(error) }) => app.notify(
                            NotifyLevel::Error,
                            words!(
                                places_unmounted_not_locked = "{ $name } was unmounted, but could not be locked: { $error }",
                                name = named(),
                                error = error,
                                note = "The volume's label; the error: why the system did not lock its encrypted container again, as it said it."
                            ),
                        ),
                        // skwir let go of it: another program has it.
                        Err(error) if skwir_platform::places::is_busy(&error) => app.notify(
                            NotifyLevel::Error,
                            words!(
                                places_unmount_busy = "{ $name } was not unmounted: another program is using it",
                                name = named(),
                                note = "The volume's label."
                            ),
                        ),
                        // The user cancelled the system's password dialog.
                        Err(error) if skwir_platform::places::is_dismissed(&error) => {}
                        Err(error) => app.notify(NotifyLevel::Error, not_unmounted(named(), error)),
                    }
                });
                Ok(Outcome::Done)
            },
        );
        let places = self.places.clone();
        app.commands.register::<MountArgs, _>(
            ID,
            Topic::Places,
            "places.mount",
            words!(places_mount = "Mount volume"),
            words!(places_mount_description = "Mount a present volume through udisks and open it"),
            move |args, app| {
                let opened = Opened::new(args.pane, args.tab, args.below)?;
                attach(&places, app, args.device, Unlock::Not, opened);
                Ok(Outcome::Done)
            },
        );
        let places = self.places.clone();
        app.commands.register::<UnlockArgs, _>(
            ID, Topic::Places,
            "places.unlock",
            words!(places_unlock = "Unlock volume"),
            words!(
                places_unlock_secret_description = "Unlock an encrypted volume with the passphrase given, mount it and open it. The passphrase is a secret: it is handed to the system, never put on a command line, never logged, and never kept"
            ),
            move |args, app| {
                let opened = Opened::new(args.pane, args.tab, args.below)?;
                attach(
                    &places,
                    app,
                    args.device,
                    Unlock::With(args.passphrase),
                    opened,
                );
                Ok(Outcome::Done)
            },
        );
        // The user's alone (ADR-088): the passphrase the keyring keeps
        // opens the volume only when the user opens it.
        let (places, keyring) = (self.places.clone(), Arc::clone(&self.keyring));
        app.commands
            .register::<OpenLockedArgs, _>(
                ID, Topic::Places,
                "places.open_locked",
                words!(places_open_locked = "Unlock and open volume"),
                words!(
                    places_open_locked_description = "Unlock an encrypted volume with the passphrase the keyring keeps for it, else the one the user types (offering to remember it), or through the system's own dialog where it asks itself; then mount it and open it"
                ),
                move |args, app| {
                    let unlock = Unlock::Asking {
                        title: args.title,
                        uuid: args.uuid,
                        keyring: Arc::clone(&keyring),
                    };
                    let opened = Opened::new(args.pane, args.tab, args.below)?;
                    attach(&places, app, args.device, unlock, opened);
                    Ok(Outcome::Done)
                },
            )
            .user_only();
        app.commands
            .register::<OpenImageArgs, _>(
                ID, Topic::Places,
                "places.open_in_veracrypt",
                words!(places_open_in_veracrypt = "Open in VeraCrypt"),
                words!(
                    places_open_in_veracrypt_description = "Hand a VeraCrypt volume file to VeraCrypt, whose own window asks its password and mounts it",
                    note = "Read by agents and in F1's list of actions. VeraCrypt is a program's name."
                ),
                |args, app| {
                    let (entry, _) = app
                        .targets_typed(args.pane, args.entries)?
                        .into_iter()
                        .next()
                        .ok_or_else(|| anyhow::Error::from(not_an_image()))?;
                    let program = skwir_platform::process::required("veracrypt")
                        .or_else(|_| skwir_platform::process::required("VeraCrypt"))?;
                    let mut command = skwir_platform::process::command(program);
                    command.arg(&entry.path);
                    skwir_platform::process::spawn_detached(&mut command)?;
                    Ok(Outcome::Done)
                },
            )
            .user_only();
        app.registry.menus.add(
            ID,
            MenuItem::new(
                "context",
                words!(
                    places_open_in_veracrypt_menu = "Open in VeraCrypt",
                    note = "A menu item of a VeraCrypt volume file: VeraCrypt asks its password and mounts it. VeraCrypt is a program's name."
                ),
                "lock",
                11,
                Invocation::new("places.open_in_veracrypt"),
            )
            .when("selection single kind:application/x-veracrypt-volume !place"),
        );
        let (places, keyring) = (self.places.clone(), Arc::clone(&self.keyring));
        app.commands
            .register::<OpenImageArgs, _>(
                ID, Topic::Places,
                "places.open_image",
                words!(places_open_image = "Open disk image as a volume"),
                words!(
                    places_open_image_description = "Attach a disk image (ISO, raw disk image, a Mac's .dmg, a virtual disk) as a volume, unlock it where it is encrypted (LUKS, a Mac's encrypted image), mount it and show it; on Windows the system mounts it",
                    note = "Read by agents and in F1's list of actions."
                ),
                move |args, app| open_image(&places, app, Arc::clone(&keyring), args),
            )
            .user_only();
        app.registry.menus.add(
            ID,
            MenuItem::new(
                "context",
                words!(
                    places_open_as_volume = "Open as Volume",
                    note = "A menu item of a disk image (an ISO, a .img, a .dmg): its contents shown as a drive's."
                ),
                "open",
                10,
                Invocation::new("places.open_image"),
            )
            .when(&format!("selection single {} !place", images_when())),
        );
        let (places, keyring) = (self.places.clone(), Arc::clone(&self.keyring));
        let forget: Arc<dyn Fn(&App, &str) -> anyhow::Result<()> + Send + Sync> =
            Arc::new(move |app, uuid| {
                let forgotten = keyring.forget(uuid);
                if forgotten.is_ok() {
                    passphrases::note(app, uuid, false);
                }
                places.populate(app);
                forgotten
            });
        let (places, forgetting) = (self.places.clone(), Arc::clone(&forget));
        let forgets = app
            .commands
            .register::<ForgetArgs, _>(
                ID,
                Topic::Places,
                "places.forget_passphrase",
                words!(places_forget_passphrase = "Forget passphrase"),
                words!(
                    places_forget_passphrase_description = "Remove from the keyring the passphrase Skwir keeps for an encrypted volume (never one another program kept), asking the user first in the window"
                ),
                move |args, app| {
                    passphrase_kept(&args, app)?;
                    // The keyring may wait on its own window: asked from the
                    // window's thread, on a worker, which asks the user first
                    // and says the outcome; anywhere else (a script's call,
                    // an agent's, which the user allowed) where it is, its
                    // failure the caller's, who then knows it is kept.
                    if !skwir_core::scheduler::on_window_thread() {
                        forgetting(app, &args.volume).map_err(|error| {
                            error.context(words!(
                                places_passphrase_not_forgotten = "The passphrase was not forgotten"
                            ))
                        })?;
                        return Ok(Outcome::Done);
                    }
                    let asks = skwir_core::remembered::asks_first();
                    let question = skwir_core::remembered::question(
                        volume_named(app, &args.volume, args.image.as_deref()),
                        Opens::Volume,
                    );
                    let forgetting = Arc::clone(&forgetting);
                    places.spawn(app, "places-forget", move |app| {
                        if asks
                            && !skwir_core::remembered::ask_to_forget(
                                app,
                                question,
                                &app.lifetime().child(),
                            )
                        {
                            return;
                        }
                        match forgetting(app, &args.volume) {
                            Ok(()) => app.notify(
                                NotifyLevel::Info,
                                words!(places_passphrase_forgotten = "The passphrase is forgotten"),
                            ),
                            Err(error) => app.notify(
                                NotifyLevel::Error,
                                words!(
                                    places_passphrase_not_forgotten_error = "The passphrase was not forgotten: { $error }",
                                    error = error,
                                    note = "The error: why the keyring did not forget it."
                                ),
                            ),
                        }
                    });
                    Ok(Outcome::Done)
                },
            );
        forgets.refuses_first(|args, app| {
            passphrase_kept(&serde_json::from_value(args.clone())?, app)
        });
        forgets.asks_agents(|args, app| {
            let volume = args.get("volume")?.as_str()?;
            let image = args.get("image").and_then(|i| i.as_str()).map(Path::new);
            Some((
                skwir_core::remembered::agent_question(
                    volume_named(app, volume, image),
                    Opens::Volume,
                ),
                skwir_core::remembered::consequence(),
            ))
        });
        // An image's file offers to forget its volume's passphrase, where
        // Skwir keeps it and noted the image: asked as the menu opens.
        app.registry.menu_sources.add(
            ID,
            skwir_core::registry::MenuSource::new(
                "context",
                Some(&format!("selection single {} !place", images_when())),
                Invocation::new("places.image_menu"),
                Vec::new(),
            ),
        );
        app.commands
            .register::<MenuArgs, _>(
                ID,
                Topic::Places,
                "places.image_menu",
                words!(places_image_menu = "A disk image's menu"),
                words!(
                    places_image_menu_description = "The context menu's items for a disk image selected: Forget Passphrase where Skwir keeps its volume's. Answers from memory",
                    note = "Read by agents and in F1's list of actions."
                ),
                |args, app| Ok(Outcome::Value(image_menu(app, args.pane))),
            )
            .data();
        // Settings › Privacy lists them, by the keyring's names for them,
        // else the sidebar's.
        app.registry.remembered.add(
            ID,
            skwir_core::remembered::Remembered {
                group: words!(
                    places_remembered_group = "Drives and disk images",
                    note = "A heading of the list of passwords Skwir remembers, in Settings, Privacy: the passphrases of encrypted drives and disk images."
                ),
                order: 10,
                kept: Arc::new(|app| {
                    passphrases::remembered(app)
                        .into_iter()
                        .map(|uuid| skwir_core::remembered::Kept {
                            name: shown_volume(app, &uuid).map(|place| place.title),
                            setting: passphrases::SETTING.to_owned(),
                            record: uuid.clone(),
                            field: skwir_platform::passphrases::FIELD.to_owned(),
                            id: uuid,
                        })
                        .collect()
                }),
                forget,
            },
        );
        self.watch(app);
        let shown =
            || Invocation::with_args("places.bookmark", &serde_json::json!({ "shown": true }));
        for (title, command, when) in [
            // Not a folder of the trash, which `places.bookmark` refuses.
            (
                words!(places_add_to_bookmarks = "Add to Bookmarks"),
                Invocation::new("places.bookmark"),
                "single dir !place !restores",
            ),
            // The folder's own menu, on its background.
            (
                words!(
                    places_bookmark_this_folder_menu = "Bookmark This Folder",
                    note = "A menu item on a folder's background: bookmarks the folder shown."
                ),
                shown(),
                "empty folder",
            ),
        ] {
            app.registry.menus.add(
                ID,
                // Kept, beside the shelf (ADR-099).
                MenuItem::new("context", title, "bookmark", 160, command).when(when),
            );
        }
        // Ctrl+D and the pane's button (the core `keep` command) bookmark
        // the folder being looked at, as in Nautilus and browsers.
        app.registry.keepers.add(
            ID,
            Keeper {
                scheme: skwir_core::location::PATH_SCHEME.into(),
                filtered: false,
                save: shown(),
                save_title: words!(
                    places_bookmark_this_folder = "Bookmark this folder",
                    note = "The pane's button (and Ctrl+D) that bookmarks the folder shown."
                ),
                forget_title: words!(
                    places_unbookmark_this_folder = "Remove from bookmarks",
                    note = "The pane's button that removes the folder shown from the bookmarks."
                ),
                keeps: None,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;

    /// Drives asked before a scan shows them (`ask_within`): asks that
    /// answer are waited for as long as they take, and one that does not
    /// answer holds the scan no longer than the time given.
    #[test]
    fn a_drive_that_does_not_answer_holds_the_scan_no_longer_than_asked() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let lifetime = app.lifetime().child();
        let answered = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let quick = |answered: &Arc<std::sync::atomic::AtomicUsize>| {
            let answered = Arc::clone(answered);
            Box::new(move || {
                std::thread::sleep(Duration::from_millis(20));
                answered.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }) as Box<dyn FnOnce() + Send>
        };
        let started = std::time::Instant::now();
        ask_within(
            &app,
            &lifetime,
            vec![quick(&answered), quick(&answered)],
            WAIT,
        );
        assert_eq!(answered.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert!(started.elapsed() < WAIT, "not waited for longer");
        let (release, stuck) = crossbeam_channel::bounded::<()>(0);
        let within = Duration::from_millis(100);
        let started = std::time::Instant::now();
        ask_within(
            &app,
            &lifetime,
            vec![Box::new(move || {
                let _ = stuck.recv();
            }) as Box<dyn FnOnce() + Send>],
            within,
        );
        let waited = started.elapsed();
        assert!(waited >= within && waited < WAIT, "{waited:?}");
        drop(release);
    }

    /// How long a test waits for a worker or the pacing thread: a bound on
    /// a hang, not a measure.
    const WAIT: Duration = Duration::from_secs(10);

    /// A volume's place at `path`, said to be `space` full.
    fn volume(path: &Path, space: Option<(u64, u64)>) -> Place {
        Place {
            space,
            ..Place::new(
                "devices",
                Words::as_written("Disk"),
                "",
                Location::from_path(path),
            )
        }
    }

    /// The volume at `path` as the sidebar is told of it, if it is.
    fn listed(app: &App, path: &Path) -> Option<Place> {
        app.registry
            .places
            .all()
            .into_iter()
            .find(|place| place.location == Location::from_path(path))
    }

    /// udisks stood in for: the volume at `point` is mounted once `go`
    /// is sent, as one unlocked and mounted only after a while.
    fn mounted_when_told(
        point: &Path,
    ) -> (
        std::sync::mpsc::Sender<()>,
        impl FnOnce(&App, &CancelToken) -> anyhow::Result<Option<PathBuf>> + Send + 'static,
    ) {
        let (go, told) = std::sync::mpsc::channel();
        let point = point.to_path_buf();
        (go, move |_: &App, _: &CancelToken| {
            told.recv()?;
            Ok(Some(point))
        })
    }

    /// A removal that leaves the folder Finder's favorite says so: the row
    /// stays, as Finder's, and Skwir's bookmark alone went.
    #[test]
    fn a_removal_finder_still_keeps_says_the_row_stays() {
        let remove = BookmarkEdit::Remove {
            path: PathBuf::from("/example/Work"),
        };
        let said = |finder_keeps| {
            describe(&remove, Some("Work"), true, finder_keeps)
                .unwrap()
                .english()
        };
        assert_eq!(said(false), "Removed “Work” from bookmarks");
        assert_eq!(
            said(true),
            "Removed “Work” from Skwir's bookmarks; Finder's sidebar keeps it"
        );
    }

    /// A volume that takes long to mount is shown in the pane that asked
    /// only while the pane was asked nothing since: a folder gone to
    /// meanwhile stays, as does the later of two volumes, whichever is
    /// mounted first; the mount goes on, and a notice offers what was let
    /// go, its Open showing it.
    #[test]
    fn a_volume_mounted_late_never_takes_the_pane_from_where_it_went() {
        let tmp = tempfile::tempdir().unwrap();
        let [here, elsewhere, first, second] =
            ["it's here", "elsewhere", "Ünïcode volume", "second"].map(|name| {
                let dir = tmp.path().join(name);
                std::fs::create_dir(&dir).unwrap();
                dir
            });
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let places = Places::default();
        places.0.lock().lifetime = Some(CancelToken::new());
        let pane = app.workspace.read().active_id();
        let shown = || app.pane_location(pane).and_then(|at| at.path());
        let attach = |device: &str, point: &Path| {
            let (go, mount) = mounted_when_told(point);
            let opened = Opened::new(None, false, None).unwrap();
            let busy = Words::as_written("Unlocking…");
            attach_with(&places, &app, device_location(device), busy, opened, mount);
            go
        };
        app.navigate(pane, &Location::from_path(&here)).unwrap();
        attach("/dev/sdz1", &first).send(()).unwrap();
        assert!(app.scheduler.wait_idle(WAIT));
        assert_eq!(shown(), Some(first.clone()));
        assert!(next_notice(&app).actions.is_empty());

        app.navigate(pane, &Location::from_path(&here)).unwrap();
        let go = attach("/dev/sdz1", &first);
        app.navigate(pane, &Location::from_path(&elsewhere))
            .unwrap();
        go.send(()).unwrap();
        assert!(app.scheduler.wait_idle(WAIT));
        assert_eq!(shown(), Some(elsewhere.clone()));
        let notice = next_notice(&app);
        assert!(notice.text.english().contains("Ünïcode volume"));
        let [open] = notice.actions.as_slice() else {
            panic!("one button: {:?}", notice.actions)
        };
        assert_eq!(open.label.english(), "Open");
        app.dispatch(&open.command).unwrap();
        assert_eq!(shown(), Some(first.clone()));

        app.navigate(pane, &Location::from_path(&here)).unwrap();
        let (go_first, go_second) = (attach("/dev/sdz1", &first), attach("/dev/sdy1", &second));
        // The second still mounting: its notice says the first is done.
        go_first.send(()).unwrap();
        assert_eq!(next_notice(&app).actions.len(), 1);
        assert_eq!(shown(), Some(here.clone()));
        go_second.send(()).unwrap();
        assert!(app.scheduler.wait_idle(WAIT));
        assert_eq!(shown(), Some(second));
    }

    /// Each volume shown is asked again how full it is, on a worker, and
    /// what is shown is published again only when a number changed; one
    /// being unmounted is not asked.
    #[test]
    fn volumes_are_asked_again_and_published_when_a_number_changed() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let here = tmp.path().to_path_buf();
        let (gone, going) = (here.join("gone"), here.join("going"));
        let places = Places::default();
        {
            let mut publisher = places.0.lock();
            publisher.lifetime = Some(CancelToken::new());
            let mut unmounting = volume(&going, Some((1, 2)));
            unmounting.busy = Some(Words::as_written("Unmounting…"));
            publisher.shown = vec![
                volume(&here, Some((1, 2))),
                volume(&gone, Some((1, 2))),
                unmounting,
            ];
            publisher.measured = vec![volume(&gone, Some((1, 2)))];
        }
        places.measure(&app);
        assert!(app.scheduler.wait_idle(WAIT));
        assert!(
            matches!(listed(&app, &here).map(|place| place.space), Some(Some((_, total))) if total > 2),
            "{:?}",
            listed(&app, &here).map(|place| place.space)
        );
        assert_eq!(
            listed(&app, &gone).map(|place| place.space),
            Some(None),
            "nothing is there"
        );
        assert_eq!(
            listed(&app, &going).map(|place| place.space),
            Some(Some((1, 2))),
            "not asked"
        );
        assert_eq!(
            places.0.lock().measured[0].space,
            None,
            "what the quick scan borrows is measured too"
        );
        assert!(!places.0.lock().measuring);

        // Asked again, the same: nothing published.
        places.0.lock().shown = vec![volume(&gone, None)];
        app.registry.places.replace_owner(ID, Vec::new());
        places.measure(&app);
        assert!(app.scheduler.wait_idle(WAIT));
        assert!(app.registry.places.all().is_empty());
    }

    /// A plan that ends, a window coming to the front and, while one has
    /// the keyboard, every `MEASURED_EVERY` ask the volumes again; the
    /// pacing ends once nobody looks, and with the plugin.
    #[test]
    fn volumes_are_asked_again_after_a_plan_and_while_looked_at() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let plugin = Arc::new(PlacesPlugin::default());
        let places = plugin.places.clone();
        app.plugins.add(plugin, &app);
        assert!(app.scheduler.wait_idle(WAIT), "the first scan measured");
        let gone = tmp.path().join("gone");
        // Said full until asked: nothing is there, which says nothing.
        let said_full = || {
            let mut publisher = places.0.lock();
            let location = Location::from_path(&gone);
            publisher.shown.retain(|place| place.location != location);
            publisher.shown.push(volume(&gone, Some((1, 2))));
            app.registry.places.replace_owner(ID, Vec::new());
        };
        let asked = || {
            let deadline = std::time::Instant::now() + WAIT;
            while listed(&app, &gone).map(|place| place.space) != Some(None) {
                assert!(std::time::Instant::now() < deadline, "never asked");
                std::thread::sleep(Duration::from_millis(5));
            }
        };

        said_full();
        let plan = skwir_core::op::Plan::with_steps(
            Words::as_written("mkdir"),
            vec![Box::new(skwir_core::op::Mkdir {
                path: tmp.path().join("new"),
            })],
        );
        let applied = app.executor.execute_blocking(&plan, app.lifetime());
        assert!(applied.error.is_none(), "{:?}", applied.error);
        asked();

        let window = app.workspace.read().active_window_id();
        said_full();
        app.set_window_focused(window, true);
        asked();
        // Again within `MEASURED_EVERY`, nobody asking.
        said_full();
        asked();
        assert!(places.0.lock().pacing);

        app.set_window_focused(window, false);
        let deadline = std::time::Instant::now() + WAIT;
        while places.0.lock().pacing {
            assert!(std::time::Instant::now() < deadline, "still pacing");
            std::thread::sleep(Duration::from_millis(5));
        }

        said_full();
        app.set_window_focused(window, true);
        asked();
        assert!(app.scheduler.wait_idle(WAIT), "the plugin was told");
        assert!(places.0.lock().pacing, "paced again");
        app.plugins.set_enabled(ID, false, &app);
        assert!(!places.0.lock().pacing, "its thread ends with the plugin");
    }

    /// The kernel takes a mount out of the list as its unmount begins and
    /// only then writes what it had to: the volume, listed by its device in
    /// the meantime, still says it is being unmounted.
    #[test]
    fn a_volume_being_unmounted_stays_busy_once_its_mount_is_gone() {
        let busy = [Busy {
            location: Location::from_path(Path::new("/run/media/example/STICK")),
            device: Some(device_location("/dev/sdz1")),
            what: Words::as_written("Unmounting…"),
        }];
        let volume = skwir_platform::places::Volume {
            device: "/dev/sdz1".into(),
            label: "STICK".into(),
            size: 16 << 20,
            locked: false,
            hotplug: true,
            container: None,
            system: false,
            uuid: None,
        };
        let mut places = vec![volume_place(&volume)];
        mark_busy(&mut places, &busy, &[]);
        assert_eq!(
            places[0].busy.as_ref().map(Words::english).as_deref(),
            Some("Unmounting…")
        );
        let mut other = vec![volume_place(&skwir_platform::places::Volume {
            device: "/dev/sdy1".into(),
            ..volume
        })];
        mark_busy(&mut other, &busy, &[]);
        assert_eq!(other[0].busy, None);
    }

    /// A volume without a label is named by Skwir's words, its size said
    /// where they are drawn (whole units joined to their number), and they
    /// reach the passphrase question as words, never said into a name
    /// first; a label is a name, quoted (PA-3).
    #[test]
    fn an_unlabelled_volume_is_named_by_words_its_question_says() {
        let volume = skwir_platform::places::Volume {
            device: "/dev/sdz2".into(),
            label: String::new(),
            size: 4_000_787_030_016,
            locked: true,
            hotplug: true,
            container: None,
            system: false,
            uuid: None,
        };
        let place = volume_place(&volume);
        assert_eq!(place.title.english(), "4\u{a0}TB encrypted");
        let activate = place.activate.unwrap();
        assert_eq!(&*activate.name, "places.open_locked");
        let title: Words = serde_json::from_value(activate.args["title"].clone()).unwrap();
        assert!(title.is_message(), "its words, as data");
        let unlock = |title: &Words| {
            words!(
                test_unlock = "Unlock { $volume }",
                volume = passphrases::named(title)
            )
            .english()
        };
        assert_eq!(unlock(&title), "Unlock 4\u{a0}TB encrypted");
        let labelled = volume_place(&skwir_platform::places::Volume {
            label: "Backup".into(),
            ..volume
        });
        assert_eq!(unlock(&labelled.title), "Unlock “Backup”");
    }

    #[test]
    fn registers_places_and_withdraws_them() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(PlacesPlugin::default()), &app);
        let places = app.registry.places.all();
        assert!(
            places
                .iter()
                .any(|p| p.title.english() == "Home" && p.group == "places")
        );
        // Home is a root of the Folders pane (ADR-154), its user folders
        // not: they are below it.
        assert!(places.iter().any(|p| p.title.english() == "Home" && p.root));
        assert!(
            places
                .iter()
                .filter(|p| p.group == "places" && p.title.english() != "Home")
                .all(|p| !p.root)
        );
        assert!(app.commands.get("places.refresh").is_some());
        app.plugins.set_enabled(ID, false, &app);
        assert!(app.registry.places.all().is_empty());
        assert!(app.commands.get("places.refresh").is_none());
    }

    #[test]
    fn only_the_latest_scan_publishes_and_nothing_after_disable() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let places = Places::default();
        let place = |title: &str| {
            Place::new(
                "places",
                Words::as_written(title.to_owned()),
                "",
                Location::from_path("/"),
            )
        };
        places.0.lock().lifetime = Some(CancelToken::new());
        places.0.lock().generation = 2;
        places.publish(&app, 2, vec![place("new")], Some(Vec::new()));
        // A scan started before the latest one finishes last: ignored.
        places.publish(&app, 1, vec![place("old")], Some(Vec::new()));
        let titles: Vec<String> = app
            .registry
            .places
            .all()
            .into_iter()
            .map(|p| p.title.english())
            .collect();
        assert_eq!(titles, ["new"]);
        places.0.lock().lifetime.take().unwrap().cancel();
        places.publish(&app, 2, vec![place("late")], Some(Vec::new()));
        assert_eq!(app.registry.places.all()[0].title.english(), "new");
    }

    #[test]
    fn a_rescan_keeps_what_was_measured_until_it_is_measured_again() {
        let place = |group: &str, path: &str| {
            Place::new(
                group,
                Words::as_written(path.to_owned()),
                "",
                Location::from_path(path),
            )
        };
        let mut disk = place("devices", "/run/media/example/disk");
        disk.space = Some((1, 2));
        disk.icon = Some("drive-removable-media".into());
        let mut gone = place("bookmarks", "/example/gone");
        gone.unavailable = Some(Words::as_written("Not found."));
        gone.icon = Some("folder-red".into());
        let mut unmounted = place("devices", "/dev/sdz1");
        unmounted.activate = Some(Invocation::new("places.mount"));
        // A drive BitLocker locked: the quick scan lists it too.
        let mut locked = place("devices", "device:E:");
        locked.activate = Some(Invocation::new("places.open_locked"));
        let measured = [
            disk,
            gone,
            unmounted,
            place("bookmarks", "/example/renamed"),
            locked.clone(),
        ];
        let fresh = Scanned {
            places: vec![
                place("devices", "/run/media/example/disk"),
                place("bookmarks", "/example/gone"),
                place("bookmarks", "/example/new"),
                locked,
            ],
            own: vec![false, true, true, false],
        };
        let quick = carry_over(&fresh, &measured);
        assert_eq!(quick[0].space, Some((1, 2)));
        assert!(quick[1].unavailable.is_some());
        // A folder's own icon, given last time, until asked again; a
        // device's icon is the scan's.
        assert_eq!(quick[1].icon.as_deref(), Some("folder-red"));
        assert_eq!(quick[0].icon, fresh.places[0].icon);
        assert!(quick[2].unavailable.is_none() && quick[2].space.is_none());
        assert!(quick[4].activate.is_some(), "volumes not mounted stay");
        assert_eq!(
            quick.len(),
            5,
            "what the scan no longer finds goes, what both list is there once"
        );
    }

    /// What is followed is never held across notify's calls: a folder
    /// written to all the while (a download) as the bookmarks change, again
    /// and again, holds neither the change nor notify's thread, which asks
    /// the set as it hands each event over (`relevant`). The interleaving
    /// that held both for good (an event's handler waiting for the set
    /// while a change holding it waited for notify) cannot be forced from
    /// here: a stream of events over two hundred changes makes it all but
    /// certain where the lock is held. A folder no longer listed is then
    /// followed no more, and watched no more: its events stop.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_folders_followed_change_while_one_is_written_to() {
        use std::collections::HashSet;
        use std::sync::atomic::{AtomicBool, Ordering};
        let tmp = tempfile::tempdir().unwrap();
        let (kept, left) = (tmp.path().join("kept"), tmp.path().join("left"));
        std::fs::create_dir(&kept).unwrap();
        std::fs::create_dir(&left).unwrap();
        let watcher = Watcher::default();
        let seen: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let recording = Arc::new(AtomicBool::new(false));
        // A watcher started as the plugin starts one, its events' folders
        // told once recording; and what it follows.
        let start = || {
            let followed = PlaceFolders::default();
            let asked = followed.clone();
            let (told, record) = (Arc::clone(&seen), Arc::clone(&recording));
            let settled = skwir_core::fs::Settled::start(
                "test-places",
                Duration::from_millis(10),
                move |path| {
                    asked.holds(path.parent());
                    if record.load(Ordering::Relaxed) {
                        told.lock().extend(path.parent().map(Path::to_path_buf));
                    }
                    false
                },
                || true,
            )
            .unwrap();
            *watcher.0.lock() = Some(Following {
                settled: Arc::new(Mutex::new(settled)),
                followed,
            });
        };
        let followed = || {
            watcher
                .0
                .lock()
                .as_ref()
                .map(|following| following.followed.0.lock().clone())
                .unwrap_or_default()
        };
        start();
        let both: HashSet<PathBuf> = [kept.clone(), left.clone()].into();
        let one: HashSet<PathBuf> = [kept.clone()].into();
        let none = HashSet::new();
        watcher.follow(&both, &none);
        assert_eq!(followed(), both);

        let stop = Arc::new(AtomicBool::new(false));
        let writing = {
            let (stop, kept, left) = (Arc::clone(&stop), kept.clone(), left.clone());
            std::thread::spawn(move || {
                let mut n = 0u64;
                while !stop.load(Ordering::Relaxed) {
                    for folder in [&kept, &left] {
                        let _ = std::fs::write(folder.join("download.part"), n.to_le_bytes());
                    }
                    n += 1;
                }
            })
        };
        let (done, changed) = std::sync::mpsc::channel();
        let changing = {
            let (watcher, both, one) = (watcher.clone(), both.clone(), one.clone());
            std::thread::spawn(move || {
                for round in 0..200 {
                    let folders = if round % 2 == 0 { &one } else { &both };
                    watcher.follow(folders, &HashSet::new());
                }
                let _ = done.send(());
            })
        };
        let finished = changed.recv_timeout(Duration::from_secs(60)).is_ok();
        stop.store(true, Ordering::Relaxed);
        writing.join().unwrap();
        assert!(
            finished,
            "the folders followed and notify's thread held each other"
        );
        changing.join().unwrap();

        watcher.follow(&one, &none);
        assert_eq!(followed(), one, "followed no more");
        // Events come in order: once the kept folder's is told, one of the
        // folder left would have been told before it.
        let told = |folder: &Path| {
            let deadline = std::time::Instant::now() + WAIT;
            while !seen.lock().iter().any(|seen| seen == folder) {
                assert!(
                    std::time::Instant::now() < deadline,
                    "{}'s event",
                    folder.display()
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        recording.store(true, Ordering::Relaxed);
        std::fs::write(left.join("after"), "x").unwrap();
        std::fs::write(kept.join("after"), "x").unwrap();
        told(&kept);
        assert!(!seen.lock().contains(&left), "watched no more");

        // Turned off and on: a watcher anew, which watches every folder
        // again, the one before having followed them told nothing.
        *watcher.0.lock() = None;
        start();
        assert!(followed().is_empty());
        watcher.follow(&one, &none);
        assert_eq!(followed(), one);
        seen.lock().clear();
        std::fs::write(kept.join("again"), "x").unwrap();
        told(&kept);
    }

    /// Answers `keys::ICON` of a `.directory` as its whole text, trimmed,
    /// and counts what it read.
    struct GivenIcon(Arc<std::sync::atomic::AtomicUsize>);

    impl skwir_core::fields::FieldProvider for GivenIcon {
        fn id(&self) -> &'static str {
            "test-icons"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[skwir_core::entry::keys::ICON]
        }
        fn accepts(&self, key: &str, name: &std::ffi::OsStr) -> bool {
            key == skwir_core::entry::keys::ICON && name == skwir_core::folder_icon::FILE
        }
        fn read(
            &self,
            _key: &str,
            path: &Path,
            _cancel: &CancelToken,
        ) -> anyhow::Result<Option<skwir_core::Value>> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let text = std::fs::read_to_string(path)?;
            Ok(Some(skwir_core::Value::Text(Arc::from(text.trim()))))
        }
    }

    /// The quick scan, which runs where the places are asked (the window's
    /// thread), looks at no folder: the user's folders as kept, none of
    /// them there, but those the worker found missing.
    #[test]
    fn the_scan_lists_the_users_folders_as_kept_but_those_missing() {
        let folder = |path: &str| UserDir {
            name: "Documents".into(),
            path: PathBuf::from(path),
            kind: "documents".into(),
        };
        let folders = [
            folder("/example/not there/Documents d'été"),
            folder("/example/not there/Music"),
        ];
        let missing: HashSet<PathBuf> = [PathBuf::from("/example/not there/Music")].into();
        let scanned = scan(&folders, &missing);
        let listed = |path: &str| {
            scanned
                .places
                .iter()
                .any(|p| p.location == Location::from_path(path))
        };
        assert!(
            listed("/example/not there/Documents d'été"),
            "not looked at"
        );
        assert!(!listed("/example/not there/Music"));
    }

    /// The user's folders are drawn with the icon they were given, asked
    /// on the worker (`give_own_icons`), never where the places are
    /// scanned; a device keeps its own, a folder without one its place's,
    /// and with nothing answering the icon, no folder is read.
    #[test]
    fn the_users_folders_are_drawn_with_the_icons_they_were_given() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        let (given, plain, drive) = (
            tmp.path().join("given"),
            tmp.path().join("plain"),
            tmp.path().join("drive"),
        );
        for folder in [&given, &plain, &drive] {
            std::fs::create_dir(folder).unwrap();
        }
        for folder in [&given, &drive] {
            std::fs::write(folder.join(skwir_core::folder_icon::FILE), "folder-music").unwrap();
        }
        let place = |group: &str, path: &Path, icon: &str| {
            Place::new(
                group,
                Words::as_written("a place"),
                icon,
                Location::from_path(path),
            )
        };
        let places = || {
            vec![
                place("places", &given, "folder"),
                place("bookmarks", &plain, "folder"),
                place("devices", &drive, "drive-harddisk"),
            ]
        };
        let own = [true, true, false];
        let icons = |places: &[Place]| -> Vec<Option<String>> {
            places.iter().map(|place| place.icon.clone()).collect()
        };
        let mut unanswered = places();
        give_own_icons(&app, &mut unanswered, &own, &CancelToken::new());
        assert_eq!(icons(&unanswered), icons(&places()), "none answers");

        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        app.fields
            .register("test-icons", Arc::new(GivenIcon(Arc::clone(&reads))));
        let mut answered = places();
        give_own_icons(&app, &mut answered, &own, &CancelToken::new());
        assert_eq!(
            icons(&answered),
            [
                Some("folder-music".to_owned()),
                Some("folder".to_owned()),
                Some("drive-harddisk".to_owned()),
            ]
        );
        assert_eq!(
            reads.load(std::sync::atomic::Ordering::Relaxed),
            1,
            "the device's file is not read"
        );
    }

    /// The next message the plugin sends, within a deadline.
    /// A locked volume says it is being unlocked from the moment the
    /// passphrase is given until the attempt ends, and the sidebar is right
    /// at once when it does: a refused passphrase leaves it locked, an
    /// accepted one takes it away, without waiting for `lsblk` to run
    /// again. Between the unlock and the mount, a rescan (udev announces
    /// the new device) lists the container as its cleartext volume, which
    /// is still being attached. `lsblk` is a fake first on PATH, and udisks
    /// one on a system bus of the test's own, never a real drive; udisks
    /// holds the unlock and the mount until the test lets them answer. Asked for a tab (a middle click),
    /// the volume opens in one behind the tab shown, the pane left where
    /// it was.
    #[cfg(target_os = "linux")]
    #[test]
    #[allow(unsafe_code)]
    fn a_volume_says_it_is_unlocking_and_is_right_as_soon_as_it_ends() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        let mnt = tmp.path().join("mnt");
        std::fs::create_dir(&bin).unwrap();
        std::fs::create_dir(&mnt).unwrap();
        let (gate, refuse, unlocked, mount_gate, mounted) = (
            tmp.path().join("gate"),
            tmp.path().join("refuse"),
            tmp.path().join("unlocked"),
            tmp.path().join("mount gate"),
            tmp.path().join("mounted"),
        );
        let script = |name: &str, body: String| {
            let path = bin.join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        let container = r#"{"path":"/dev/sdz","label":null,"size":2000000000000,"fstype":"crypto_LUKS","mountpoint":null,"hotplug":true,"pkname":null}"#;
        let cleartext = |mountpoint: &str| {
            format!(
                r#"{{"path":"/dev/dm-9","label":"Backup","size":1999000000000,"fstype":"ext4","mountpoint":{mountpoint},"hotplug":false,"pkname":"sdz"}}"#
            )
        };
        let (unmounted, mounted_at) = (
            cleartext("null"),
            cleartext(&format!("\"{}\"", mnt.display())),
        );
        script(
            "lsblk",
            format!(
                "if [ -e '{mounted}' ]; then echo '{{\"blockdevices\": [{container},{mounted_at}]}}'\n\
                 elif [ -e '{unlocked}' ]; then echo '{{\"blockdevices\": [{container},{unmounted}]}}'\n\
                 else echo '{{\"blockdevices\": [{container}]}}'; fi\n",
                mounted = mounted.display(),
                unlocked = unlocked.display(),
            ),
        );
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![bin.clone()];
        paths.extend(std::env::split_paths(&path));
        // SAFETY: one test per process under nextest, set before the app
        // starts any thread.
        unsafe { std::env::set_var("PATH", std::env::join_paths(paths).unwrap()) };
        let udisks = {
            let (gate, refuse, unlocked) = (gate.clone(), refuse.clone(), unlocked.clone());
            let (mount_gate, mounted, mnt) = (mount_gate.clone(), mounted.clone(), mnt.clone());
            fake_udisks::start(
                tmp.path(),
                move |_| {
                    fake_udisks::until(&gate);
                    if refuse.exists() {
                        return Err(fake_udisks::wrong_key());
                    }
                    std::fs::write(&unlocked, b"").unwrap();
                    Ok(())
                },
                move || {
                    fake_udisks::until(&mount_gate);
                    std::fs::write(&mounted, b"").unwrap();
                    mnt.display().to_string()
                },
            )
        };
        let Some(_udisks) = udisks else {
            eprintln!("skipped: dbus-daemon is not installed");
            return;
        };
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(PlacesPlugin::default()), &app);
        let place = |location: &str| {
            app.registry
                .places
                .all()
                .into_iter()
                .find(|p| p.location.to_string() == location)
        };
        let volume = || place("device:/dev/sdz");
        let opened = || place("device:/dev/dm-9");
        let wait = |done: &dyn Fn() -> bool| {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            while !done() {
                assert!(std::time::Instant::now() < deadline, "timed out");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let unlock = |tab: bool| {
            app.dispatch(&Invocation::with_args(
                "places.unlock",
                &serde_json::json!({
                    "device": "/dev/sdz",
                    "passphrase": "example words",
                    "tab": tab,
                }),
            ))
            .unwrap();
        };
        let pane = app.workspace.read().active_id();
        let before = app.workspace.read().pane(pane).unwrap().shown().cloned();
        wait(&|| volume().is_some());
        assert_eq!(volume().unwrap().busy, None);

        // Refused.
        std::fs::write(&refuse, b"").unwrap();
        unlock(false);
        let busy = |place: Place| place.busy.as_ref().map(Words::english);
        // At once, before the worker has asked udisks anything.
        assert_eq!(busy(volume().unwrap()).as_deref(), Some("Unlocking…"));
        // A rescan meanwhile (a disk plugged) keeps saying so.
        app.dispatch(&Invocation::new("places.refresh")).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(busy(volume().unwrap()).as_deref(), Some("Unlocking…"));
        std::fs::write(&gate, b"").unwrap();
        let notice = next_notice(&app);
        assert!(
            notice
                .text
                .english()
                .contains("passphrase was not accepted"),
            "{}",
            notice.text
        );
        assert_eq!(volume().expect("still locked").busy, None, "at once");

        // Accepted. Unlocked and not yet mounted, a rescan lists the
        // container as its cleartext volume: still being attached.
        std::fs::remove_file(&refuse).unwrap();
        unlock(true);
        wait(&|| unlocked.exists());
        app.dispatch(&Invocation::new("places.refresh")).unwrap();
        wait(&|| opened().is_some());
        assert!(volume().is_none(), "listed as its cleartext volume");
        assert_eq!(
            busy(opened().unwrap()).as_deref(),
            Some("Unlocking…"),
            "not offered for mounting while it is being mounted"
        );
        // Mounted: neither is one to mount, at once and after `lsblk`
        // has run again.
        std::fs::write(&mount_gate, b"").unwrap();
        let notice = next_notice(&app);
        assert!(
            notice.text.english().starts_with("Mounted"),
            "{}",
            notice.text
        );
        {
            let ws = app.workspace.read();
            assert_eq!(ws.active_id(), pane, "the tab shown stays shown");
            assert_eq!(ws.pane(pane).unwrap().shown().cloned(), before);
            let behind = ws.tabs().iter().find(|t| !t.panes.contains(&pane));
            let shown = behind.and_then(|t| ws.pane(t.panes[0])?.shown().cloned());
            assert_eq!(shown, Some(Location::from_path(&mnt)), "in a tab behind");
        }
        assert!(
            volume().is_none() && opened().is_none(),
            "not offered again while lsblk runs"
        );
        std::thread::sleep(Duration::from_millis(300));
        assert!(volume().is_none() && opened().is_none());
    }

    /// A udisks of the tests' own on a system bus of their own, never the
    /// machine's: it shows `/dev/sdz`, an encrypted container, and
    /// `/dev/dm-9`, its cleartext, and answers an unlock and a mount as
    /// the test says.
    #[cfg(target_os = "linux")]
    mod fake_udisks {
        use std::collections::HashMap;
        use std::io::BufRead;
        use std::path::Path;
        use std::sync::Arc;

        use zbus::zvariant::{OwnedObjectPath, OwnedValue};

        type Unlock = Arc<dyn Fn(&str) -> Result<(), Refusal> + Send + Sync>;
        type Mount = Arc<dyn Fn() -> String + Send + Sync>;

        const CONTAINER: &str = "/org/freedesktop/UDisks2/block_devices/sdz";
        const CLEARTEXT: &str = "/org/freedesktop/UDisks2/block_devices/dm_2d9";

        /// What the test's udisks refuses an unlock with.
        #[derive(zbus::DBusError, Debug)]
        #[zbus(prefix = "org.freedesktop.UDisks2.Error")]
        pub(super) enum Refusal {
            #[zbus(error)]
            ZBus(zbus::Error),
            Failed(String),
            NotAuthorizedDismissed(String),
        }

        /// A passphrase cryptsetup refused, in udisks's words.
        pub(super) fn wrong_key() -> Refusal {
            Refusal::Failed(
                "Error unlocking /dev/sdz: Failed to activate device: Operation not permitted"
                    .into(),
            )
        }

        struct Manager;

        #[zbus::interface(name = "org.freedesktop.UDisks2.Manager")]
        #[allow(clippy::needless_pass_by_value)] // zbus hands its arguments by value.
        impl Manager {
            #[allow(clippy::unused_self)] // zbus serves a method of an object.
            fn resolve_device(
                &self,
                devspec: HashMap<String, OwnedValue>,
                options: HashMap<String, OwnedValue>,
            ) -> Vec<OwnedObjectPath> {
                let _ = options;
                let object = match devspec
                    .get("path")
                    .and_then(|path| <&str>::try_from(path).ok())
                {
                    Some("/dev/sdz") => CONTAINER,
                    Some("/dev/dm-9") => CLEARTEXT,
                    _ => return Vec::new(),
                };
                vec![OwnedObjectPath::try_from(object).unwrap()]
            }
        }

        struct Encrypted(Unlock);

        #[zbus::interface(name = "org.freedesktop.UDisks2.Encrypted")]
        #[allow(clippy::needless_pass_by_value)] // zbus hands its arguments by value.
        impl Encrypted {
            fn unlock(
                &self,
                passphrase: String,
                options: HashMap<String, OwnedValue>,
            ) -> Result<OwnedObjectPath, Refusal> {
                let _ = options;
                (self.0)(&passphrase)?;
                Ok(OwnedObjectPath::try_from(CLEARTEXT).unwrap())
            }
        }

        struct Block;

        #[zbus::interface(name = "org.freedesktop.UDisks2.Block")]
        impl Block {
            #[zbus(property)]
            #[allow(clippy::unused_self)] // zbus serves a property of an object.
            fn device(&self) -> Vec<u8> {
                b"/dev/dm-9\0".to_vec()
            }
        }

        struct Filesystem(Mount);

        #[zbus::interface(name = "org.freedesktop.UDisks2.Filesystem")]
        #[allow(clippy::needless_pass_by_value)] // zbus hands its arguments by value.
        impl Filesystem {
            fn mount(&self, options: HashMap<String, OwnedValue>) -> String {
                let _ = options;
                (self.0)()
            }
        }

        /// The bus and its udisks, for as long as the test holds it.
        pub(super) struct Udisks {
            daemon: std::process::Child,
            _served: zbus::blocking::Connection,
        }

        impl Drop for Udisks {
            fn drop(&mut self) {
                let _ = self.daemon.kill();
                let _ = self.daemon.wait();
            }
        }

        /// Wait for the test to make `gate`.
        pub(super) fn until(gate: &Path) {
            while !gate.exists() {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }

        /// Start the bus in `runtime` and make it this process's system bus,
        /// before the test starts any thread. `None` without `dbus-daemon`.
        #[allow(unsafe_code)]
        #[allow(clippy::disallowed_methods)] // A test's own bus daemon.
        pub(super) fn start(
            runtime: &Path,
            unlock: impl Fn(&str) -> Result<(), Refusal> + Send + Sync + 'static,
            mount: impl Fn() -> String + Send + Sync + 'static,
        ) -> Option<Udisks> {
            let config = runtime.join("bus.conf");
            std::fs::write(
                &config,
                format!(
                    r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:dir={}</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
"#,
                    runtime.display()
                ),
            )
            .unwrap();
            let mut daemon = std::process::Command::new("dbus-daemon")
                .arg(format!("--config-file={}", config.display()))
                .args(["--nofork", "--print-address=1"])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn()
                .ok()?;
            let mut address = String::new();
            std::io::BufReader::new(daemon.stdout.take().unwrap())
                .read_line(&mut address)
                .unwrap();
            let address = address.trim();
            assert!(
                !address.is_empty(),
                "dbus-daemon exited without saying its address: {:?}",
                daemon.try_wait()
            );
            // SAFETY: one test per process under nextest, set before the
            // connection below starts the first thread.
            unsafe { std::env::set_var("DBUS_SYSTEM_BUS_ADDRESS", address) };
            let served = zbus::blocking::connection::Builder::address(address)
                .unwrap()
                .name("org.freedesktop.UDisks2")
                .unwrap()
                .serve_at("/org/freedesktop/UDisks2/Manager", Manager)
                .unwrap()
                .serve_at(CONTAINER, Encrypted(Arc::new(unlock)))
                .unwrap()
                .serve_at(CLEARTEXT, Block)
                .unwrap()
                .serve_at(CLEARTEXT, Filesystem(Arc::new(mount)))
                .unwrap()
                .build()
                .unwrap();
            Some(Udisks {
                daemon,
                _served: served,
            })
        }
    }

    /// A keyring in memory: Skwir's own passphrases, and the desktop's
    /// (GVfs's) the test puts there.
    #[cfg(target_os = "linux")]
    #[derive(Default)]
    struct Memory {
        own: Mutex<std::collections::HashMap<String, String>>,
        desktop: Mutex<std::collections::HashMap<String, String>>,
    }

    #[cfg(target_os = "linux")]
    impl Keyring for Memory {
        fn own(&self, uuid: &str) -> Option<String> {
            self.own.lock().get(uuid).cloned()
        }
        fn desktop(&self, uuid: &str) -> Option<String> {
            self.desktop.lock().get(uuid).cloned()
        }
        fn keep(&self, uuid: &str, _label: &str, passphrase: &str) -> anyhow::Result<()> {
            self.own
                .lock()
                .insert(uuid.to_owned(), passphrase.to_owned());
            Ok(())
        }
        fn forget(&self, uuid: &str) -> anyhow::Result<()> {
            self.own.lock().remove(uuid);
            Ok(())
        }
    }

    /// Opening a locked volume (ADR-088): the passphrase typed and asked
    /// to be remembered is kept once it unlocked the volume, and opens it
    /// next time without a question; once refused (changed since) the
    /// question says so, and the one that served without Remember makes
    /// Skwir forget its own. GVfs's opens it, read only. Cancel leaves it
    /// locked, unsaid; three refusals leave it locked, said. lsblk is a
    /// script, and udisks one of the test's own that takes one passphrase.
    #[cfg(target_os = "linux")]
    #[test]
    #[allow(unsafe_code)]
    fn a_remembered_passphrase_opens_the_volume_until_it_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        let mnt = tmp.path().join("mnt");
        std::fs::create_dir(&bin).unwrap();
        std::fs::create_dir(&mnt).unwrap();
        let (right, unlocked, mounted) = (
            tmp.path().join("right"),
            tmp.path().join("unlocked"),
            tmp.path().join("mounted"),
        );
        std::fs::write(&right, "example words").unwrap();
        let script = |name: &str, body: String| {
            let path = bin.join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        let container = r#"{"path":"/dev/sdz","label":null,"size":2000000000000,"fstype":"crypto_LUKS","mountpoint":null,"hotplug":true,"pkname":null}"#;
        let opened = format!(
            r#"{{"path":"/dev/dm-9","label":"Backup","size":1999000000000,"fstype":"ext4","mountpoint":"{}","hotplug":false,"pkname":"sdz"}}"#,
            mnt.display()
        );
        script(
            "lsblk",
            format!(
                "if [ -e '{mounted}' ]; then echo '{{\"blockdevices\": [{container},{opened}]}}'\n\
                 else echo '{{\"blockdevices\": [{container}]}}'; fi\n",
                mounted = mounted.display(),
            ),
        );
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![bin.clone()];
        paths.extend(std::env::split_paths(&path));
        // SAFETY: one test per process under nextest, set before the app
        // starts any thread.
        unsafe { std::env::set_var("PATH", std::env::join_paths(paths).unwrap()) };
        let udisks = {
            let (right, unlocked) = (right.clone(), unlocked.clone());
            let (mounted, mnt) = (mounted.clone(), mnt.clone());
            fake_udisks::start(
                tmp.path(),
                move |given| {
                    if given == "dismissed words" {
                        return Err(fake_udisks::Refusal::NotAuthorizedDismissed(
                            "The authentication dialog was dismissed".into(),
                        ));
                    }
                    if given != std::fs::read_to_string(&right).unwrap() {
                        return Err(fake_udisks::wrong_key());
                    }
                    std::fs::write(&unlocked, b"").unwrap();
                    Ok(())
                },
                move || {
                    std::fs::write(&mounted, b"").unwrap();
                    mnt.display().to_string()
                },
            )
        };
        let Some(_udisks) = udisks else {
            eprintln!("skipped: dbus-daemon is not installed");
            return;
        };
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.set_window_shown();
        let keyring = Arc::new(Memory::default());
        app.plugins
            .add(Arc::new(PlacesPlugin::with_keyring(keyring.clone())), &app);
        let uuid = "1111-luks";
        let wait = |done: &dyn Fn() -> bool| {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            while !done() {
                assert!(std::time::Instant::now() < deadline, "timed out");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let volume = || {
            app.registry
                .places
                .all()
                .into_iter()
                .find(|p| p.location.to_string() == "device:/dev/sdz")
        };
        let open = || {
            app.dispatch(&Invocation::with_args(
                "places.open_locked",
                &serde_json::json!({ "device": "/dev/sdz", "title": "Backup", "uuid": uuid }),
            ))
            .unwrap();
        };
        let asked = || {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            loop {
                if let Some(question) = app.take_secret_questions().into_iter().next() {
                    return question;
                }
                assert!(std::time::Instant::now() < deadline, "nothing asked");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let answer = |id: u64, text: &str, remember: bool| {
            let text = text.into();
            app.answer_secret(id, Some(skwir_core::app::SecretAnswer { text, remember }));
        };
        // Locked again: unmounted, its container closed.
        let lock = || {
            for marker in [&unlocked, &mounted] {
                if marker.exists() {
                    std::fs::remove_file(marker).unwrap();
                }
            }
            app.dispatch(&Invocation::new("places.refresh")).unwrap();
            wait(&|| volume().is_some_and(|v| v.busy.is_none()));
        };
        let remembered = || passphrases::remembered(&app);
        assert_eq!(
            app.commands
                .get("places.open_locked")
                .map(|spec| spec.effect),
            Some(skwir_core::command::Effect::UserOnly),
            "a kept passphrase opens a volume only for the user, never an agent"
        );
        wait(&|| volume().is_some());

        // Typed, Remember on: kept once it served.
        open();
        let question = asked();
        assert_eq!(question.title.english(), "Unlock “Backup”");
        assert_eq!(question.placeholder.english(), "Passphrase");
        assert!(
            question.remember && question.keeping.is_some(),
            "offered, with what it means"
        );
        answer(question.id, "example words", true);
        assert!(next_notice(&app).text.english().starts_with("Mounted"));
        assert_eq!(keyring.own(uuid).as_deref(), Some("example words"));
        assert_eq!(remembered(), [uuid], "its UUID noted, never the passphrase");

        // Kept: opened without a question.
        lock();
        open();
        assert!(next_notice(&app).text.english().starts_with("Mounted"));
        assert!(app.take_secret_questions().is_empty(), "nothing asked");

        // Changed since: refused, asked saying so; the one typed without
        // Remember served, so Skwir's own is forgotten.
        lock();
        std::fs::write(&right, "other words").unwrap();
        open();
        let question = asked();
        assert!(
            question.title.english().contains("not accepted"),
            "{}",
            question.title
        );
        answer(question.id, "other words", false);
        assert!(next_notice(&app).text.english().starts_with("Mounted"));
        assert_eq!(keyring.own(uuid), None, "the refused one forgotten");
        assert!(remembered().is_empty());

        // GVfs's: opened without a question, never copied or changed.
        lock();
        keyring
            .desktop
            .lock()
            .insert(uuid.into(), "other words".into());
        open();
        assert!(next_notice(&app).text.english().starts_with("Mounted"));
        assert!(app.take_secret_questions().is_empty(), "nothing asked");
        assert_eq!(keyring.own(uuid), None);
        assert_eq!(
            keyring.desktop.lock().get(uuid).map(String::as_str),
            Some("other words")
        );

        // Cancel: left locked, nothing said.
        lock();
        keyring.desktop.lock().clear();
        open();
        let question = asked();
        app.answer_secret(question.id, None);
        wait(&|| volume().is_some_and(|v| v.busy.is_none()));
        assert!(!unlocked.exists());
        std::thread::sleep(Duration::from_millis(100));
        assert!(app.take_notifications().is_empty(), "nothing to say");

        // The system's password dialog dismissed (issue #32): the user's
        // cancel too, left locked, nothing said, nothing kept.
        open();
        let question = asked();
        answer(question.id, "dismissed words", true);
        wait(&|| volume().is_some_and(|v| v.busy.is_none()));
        assert!(!unlocked.exists());
        std::thread::sleep(Duration::from_millis(100));
        assert!(app.take_notifications().is_empty(), "nothing to say");
        assert!(app.take_secret_questions().is_empty(), "not asked again");
        assert!(keyring.own(uuid).is_none(), "nothing kept");

        // Refused three times: left locked, said.
        open();
        for _ in 0..3 {
            let question = asked();
            answer(question.id, "wrong words", true);
        }
        let notice = next_notice(&app);
        assert!(
            notice
                .text
                .english()
                .contains("passphrase was not accepted"),
            "{}",
            notice.text
        );
        assert!(
            app.take_secret_questions().is_empty(),
            "not asked a fourth time"
        );
        assert!(keyring.own(uuid).is_none(), "a refused one never kept");
    }

    /// Forget Passphrase is on the place of a volume whose passphrase
    /// Skwir keeps, mounted or locked, a subvolume's included, and on no
    /// other; it comes off once forgotten.
    #[test]
    fn forget_passphrase_is_offered_where_one_is_kept() {
        let place = |key: &str| Place {
            key: Some(key.to_owned()),
            ..Place::new(
                "devices",
                Words::as_written("Backup"),
                "",
                Location::parse("device:/dev/sdz"),
            )
        };
        let mut places = vec![
            place("volume:1111-luks"),
            place("volume:1111-luks/@home"),
            place("volume:2222"),
        ];
        let forgets = |places: &[Place]| {
            places
                .iter()
                .map(|p| {
                    p.menu
                        .iter()
                        .filter(|m| m.command.name.as_ref() == "places.forget_passphrase")
                        .count()
                })
                .collect::<Vec<_>>()
        };
        let kept = vec!["1111-luks".to_owned()];
        offer_forget(&mut places, &kept);
        offer_forget(&mut places, &kept);
        assert_eq!(forgets(&places), [1, 1, 0], "once each");
        assert_eq!(
            places[1].menu[0].command.args,
            serde_json::json!({ "volume": "1111-luks" })
        );
        offer_forget(&mut places, &[]);
        assert_eq!(forgets(&places), [0, 0, 0]);
    }

    /// A volume not mounted that was this run offers to be mounted again
    /// where it was (ADR-149), unlocked first when it is locked; one never
    /// seen mounted offers nothing, and a folder asked below it stays
    /// inside it.
    #[test]
    fn a_volume_seen_mounted_offers_to_be_mounted_again_there() {
        let devices = skwir_core::registry::groups::DEVICES.id;
        let mounted = |key: &str, at: &str| Place {
            key: Some(key.to_owned()),
            ..Place::new(
                devices,
                Words::as_written("USB"),
                "",
                Location::from_path(Path::new(at)),
            )
        };
        let unmounted = |key: &str, command: &str| Place {
            key: Some(key.to_owned()),
            activate: Some(Invocation::new(command).with("device", "/dev/sdz1")),
            ..Place::new(
                devices,
                Words::as_written("USB"),
                "",
                device_location("/dev/sdz1"),
            )
        };
        let mut at = std::collections::HashMap::new();
        let places = vec![mounted("volume:1111", "/run/media/me/it's USB")];
        assert!(
            offer_reopen(&places, &mut at).is_empty(),
            "mounted: nothing to offer"
        );
        let places = vec![
            unmounted("volume:1111", "places.mount"),
            unmounted("volume:2222", "places.mount"),
        ];
        let reopens = offer_reopen(&places, &mut at);
        assert_eq!(reopens.len(), 1, "never seen mounted: none");
        let reopen = &reopens[0];
        assert_eq!(reopen.at, Path::new("/run/media/me/it's USB"));
        assert_eq!(&*reopen.command.name, "places.mount");
        assert_eq!(reopen.command.args["device"], "/dev/sdz1");
        assert!(
            reopen.label.english().starts_with("Mount "),
            "{}",
            reopen.label.english()
        );
        assert!(reopen.title.english().ends_with(" is not mounted"));
        let mut locked = vec![unmounted("volume:1111", "places.open_locked")];
        locked[0].busy = Some(Words::as_written("Unlocking…"));
        let reopens = offer_reopen(&locked, &mut at);
        assert!(reopens[0].label.english().starts_with("Unlock "));
        // What its place says it does, said in its stead.
        assert_eq!(
            reopens[0].busy.as_ref().map(Words::english).as_deref(),
            Some("Unlocking…")
        );
        // What it opens is inside it.
        for out in ["../elsewhere", "/etc", "a/../../b"] {
            assert!(
                Opened::new(None, false, Some(PathArg::from(Path::new(out)))).is_err(),
                "{out}"
            );
        }
        let inside =
            Opened::new(None, false, Some(PathArg::from(Path::new("photos/été")))).unwrap();
        assert_eq!(inside.below.as_deref(), Some(Path::new("photos/été")));
        let point = Path::new("/run/media/me/it's USB");
        assert_eq!(inside.at(point), point.join("photos/été"));
        // The top asked again (a pane showing it): the point as written, no
        // separator after it, which a location would tell apart.
        for top in ["", ".", "./"] {
            let top = Opened::new(None, false, Some(PathArg::from(Path::new(top)))).unwrap();
            assert_eq!(top.at(point).as_os_str(), point.as_os_str());
        }
        let nested = Opened::new(None, false, Some(PathArg::from(Path::new("./a//b/")))).unwrap();
        // Joined as this system joins a path, `\` between them on Windows.
        assert_eq!(
            nested.at(point).as_os_str(),
            point.join("a").join("b").as_os_str()
        );
        assert_eq!(Opened::new(None, false, None).unwrap().at(point), point);
    }

    /// A copy under way to a drive holds it: Eject names it and is
    /// refused; forced (an agent's, a script's), it cancels the copy,
    /// which ends before the unmount is asked (ADR-149, decision 10).
    #[test]
    fn a_forced_unmount_cancels_what_skwir_does_there_and_a_plain_one_names_it() {
        let base = skwir_core::os_path::home()
            .expect("home")
            .join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("t-")
            .tempdir_in(base)
            .unwrap();
        let from = tmp.path().join("many, été");
        std::fs::create_dir_all(&from).unwrap();
        let names: Vec<PathBuf> = (0..3000)
            .map(|i| {
                let path = from.join(format!("it's {i}.txt"));
                std::fs::write(&path, [b'x'; 64]).unwrap();
                path
            })
            .collect();
        let drive = tmp.path().join("a drive");
        std::fs::create_dir_all(&drive).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        let Outcome::Plan(plan) = app
            .dispatch(&Invocation::with_args(
                "copy",
                &serde_json::json!({ "entries": names, "dest": drive }),
            ))
            .unwrap()
        else {
            panic!("a copy is a plan");
        };
        app.executor.execute(plan, CancelToken::new());
        let deadline = std::time::Instant::now() + WAIT;
        while app.executor.under_way_in(&drive).is_empty() {
            assert!(std::time::Instant::now() < deadline, "never under way");
            std::thread::sleep(Duration::from_millis(2));
        }
        // Named, and left to go on.
        let refused = cut_or_refuse(&app, &drive, false).unwrap_err();
        assert!(
            refused.to_string().contains("was not unmounted"),
            "{refused}"
        );
        assert!(!app.executor.under_way_in(&drive).is_empty());
        // Forced: cancelled, no longer named at once, and over once waited
        // for, holding nothing there: the plan has ended.
        cut_or_refuse(&app, &drive, true).unwrap();
        assert!(app.executor.under_way_in(&drive).is_empty(), "named still");
        let lifetime = CancelToken::new();
        wait_cut(&app, &drive, Some(&lifetime));
        assert!(!app.executor.runs_in(&drive), "runs still");
        let deadline = std::time::Instant::now() + WAIT;
        while app.executor.is_busy() {
            assert!(std::time::Instant::now() < deadline, "never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
        let copied = std::fs::read_dir(&drive).unwrap().count();
        assert!(copied < names.len(), "stopped before the end: {copied}");
        // Nothing under way: nothing to refuse or cut, nothing to wait for.
        cut_or_refuse(&app, &drive, false).unwrap();
        let waited = std::time::Instant::now();
        wait_cut(&app, &drive, Some(&lifetime));
        assert!(
            waited.elapsed() < Duration::from_secs(1),
            "waited for nothing"
        );
    }

    /// Asked from anywhere but the window (a script, an agent), Forget
    /// Passphrase is done once it answers: nothing is left to a worker
    /// that may never run.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_passphrase_forgotten_from_a_script_is_gone_when_it_answers() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let keyring = Arc::new(Memory::default());
        app.plugins
            .add(Arc::new(PlacesPlugin::with_keyring(keyring.clone())), &app);
        let uuid = "1111-luks";
        keyring.keep(uuid, "Backup", "example words").unwrap();
        passphrases::note(&app, uuid, true);
        let answer = app
            .dispatch(&Invocation::with_args(
                "places.forget_passphrase",
                &serde_json::json!({ "volume": uuid }),
            ))
            .unwrap();
        assert!(matches!(answer, Outcome::Done));
        assert!(keyring.own(uuid).is_none(), "gone from the keyring");
        assert!(!passphrases::remembered(&app).contains(&uuid.to_owned()));
    }

    /// Asked by the user's hand in the window, Forget Passphrase asks
    /// first, naming the image the passphrase was noted in, and forgets
    /// only on yes; the image's note goes with it.
    #[cfg(target_os = "linux")]
    #[test]
    fn forgetting_by_hand_asks_first() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.set_window_shown();
        let keyring = Arc::new(Memory::default());
        app.plugins
            .add(Arc::new(PlacesPlugin::with_keyring(keyring.clone())), &app);
        let uuid = "1111-luks";
        let image = tmp.path().join("l'été.img");
        keyring.keep(uuid, "Backup", "example words").unwrap();
        passphrases::note(&app, uuid, true);
        passphrases::note_image(&app, &image, uuid);
        assert_eq!(passphrases::image_kept(&app, &image).as_deref(), Some(uuid));
        // Another volume written over the image, whose passphrase is not
        // kept: the image's menu no longer offers to forget the first's.
        passphrases::note_image(&app, &image, "3333-luks");
        assert_eq!(passphrases::image_kept(&app, &image), None);
        passphrases::note_image(&app, &image, uuid);
        skwir_core::scheduler::mark_window_thread(&app.scheduler);
        let forget = || {
            app.dispatch(&Invocation::with_args(
                "places.forget_passphrase",
                &serde_json::json!({ "volume": uuid, "image": image }),
            ))
            .unwrap();
        };
        let question = || {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            loop {
                if let Some(asked) = app.take_questions().into_iter().next() {
                    return asked;
                }
                assert!(std::time::Instant::now() < deadline, "never asked");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        forget();
        let asked = question();
        assert_eq!(asked.asker, skwir_core::app::Asker::Forget);
        assert_eq!(
            asked.title.english(),
            "Forget the passphrase Skwir keeps for “l'été.img”?"
        );
        app.answer(asked.id, false);
        std::thread::sleep(Duration::from_millis(200));
        assert!(keyring.own(uuid).is_some(), "kept on Cancel");
        forget();
        let asked = question();
        app.answer(asked.id, true);
        assert_eq!(
            next_notice(&app).text.english(),
            "The passphrase is forgotten"
        );
        assert!(keyring.own(uuid).is_none(), "gone from the keyring");
        assert!(
            passphrases::image_kept(&app, &image).is_none(),
            "nor offered on the image"
        );
    }

    /// What Settings › Privacy lists of the places' passphrases, and how
    /// it forgets one; an agent's question names the volume, never a name
    /// it gives (an image Skwir did not note).
    #[cfg(target_os = "linux")]
    #[test]
    fn the_passphrases_kept_are_listed_and_forgotten() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let keyring = Arc::new(Memory::default());
        app.plugins
            .add(Arc::new(PlacesPlugin::with_keyring(keyring.clone())), &app);
        let uuid = "2222-luks";
        keyring
            .keep(uuid, "Skwir: Backup (encrypted volume)", "example words")
            .unwrap();
        passphrases::note(&app, uuid, true);
        let image = tmp.path().join("noted.img");
        passphrases::note_image(&app, &image, uuid);
        let [remembered] = app.registry.remembered.all().try_into().ok().unwrap();
        assert_eq!(remembered.group.english(), "Drives and disk images");
        let kept = (remembered.kept)(&app);
        assert_eq!(kept.len(), 1);
        assert_eq!(
            (
                kept[0].id.as_str(),
                kept[0].setting.as_str(),
                kept[0].record.as_str()
            ),
            (uuid, "places.passphrases", uuid)
        );
        assert_eq!(kept[0].field, skwir_platform::passphrases::FIELD);
        let asks = app
            .commands
            .get("places.forget_passphrase")
            .unwrap()
            .asks_agents
            .unwrap();
        let asked = |image: &Path| {
            asks(&serde_json::json!({ "volume": uuid, "image": image }), &app)
                .unwrap()
                .0
                .english()
        };
        assert_eq!(
            asked(&image),
            "An agent asks to forget the passphrase Skwir keeps for “noted.img”"
        );
        assert_eq!(
            asked(&tmp.path().join("made-up name.img")),
            "An agent asks to forget the passphrase Skwir keeps for an encrypted drive or disk image"
        );
        (remembered.forget)(&app, uuid).unwrap();
        assert!(keyring.own(uuid).is_none());
        assert!((remembered.kept)(&app).is_empty());
        assert!(passphrases::image_kept(&app, &image).is_none());
        app.plugins.set_enabled(ID, false, &app);
        assert!(
            app.registry.remembered.is_empty(),
            "withdrawn with the plugin"
        );
    }

    fn next_notice(app: &App) -> skwir_core::app::Notification {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(notice) = app.take_notifications().into_iter().next() {
                return notice;
            }
            assert!(std::time::Instant::now() < deadline, "no message");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn bookmarks(app: &App) -> Vec<Place> {
        app.registry
            .places
            .all()
            .into_iter()
            .filter(|p| p.group == "bookmarks")
            .collect()
    }

    fn titles(app: &App) -> Vec<String> {
        bookmarks(app)
            .into_iter()
            .map(|p| p.title.english())
            .collect()
    }

    /// The bookmark commands, through dispatch as the sidebar, the toasts
    /// and agents use them: every edit says what it did and its Undo
    /// (then Redo) takes it back.
    #[test]
    fn bookmarks_are_edited_through_commands_and_undone() {
        let tmp = tempfile::tempdir().unwrap();
        // This test's own bookmarks file: no variable moves Windows', kept
        // with Skwir's settings.
        skwir_platform::places::keep_bookmarks_in(tmp.path().join("config/gtk-3.0/bookmarks"));
        let a = tmp.path().join("it's 100% a folder");
        let b = tmp.path().join("Ünïcode b");
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(PlacesPlugin::default()), &app);
        let run = |name: &str, args: serde_json::Value| {
            app.dispatch(&Invocation::with_args(name, &args)).unwrap();
            next_notice(&app)
        };
        let undo = |notice: &skwir_core::app::Notification, label: &str| {
            let action = notice.actions.first().expect("a way back");
            assert_eq!(action.label.english(), label);
            app.dispatch(&action.command).unwrap();
            next_notice(&app)
        };
        let path = |p: &Path| serde_json::json!(PathArg::from(p));

        // The folder the pane shows, as Ctrl+D and the pane's button do.
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&a)).unwrap();
        let added = run("keep", serde_json::json!({}));
        // A Mac's says Finder's sidebar is left as it is (`describe`).
        let bookmarked = if cfg!(target_os = "macos") {
            "Bookmarked “it's 100% a folder” in Skwir; Finder's sidebar is left as it is"
        } else {
            "Bookmarked “it's 100% a folder”"
        };
        assert_eq!(added.text.english(), bookmarked);
        let again = run("places.bookmark", serde_json::json!({ "path": path(&a) }));
        assert_eq!(
            again.text.english(),
            "“it's 100% a folder” is already bookmarked"
        );
        assert!(again.actions.is_empty());
        // A folder of the trash is not bookmarked: restored or deleted,
        // the bookmark would lead nowhere.
        let trashed = tmp.path().join(".Trash-1000/files/old project");
        std::fs::create_dir_all(&trashed).unwrap();
        let refused = app.dispatch(&Invocation::with_args(
            "places.bookmark",
            &serde_json::json!({ "path": path(&trashed) }),
        ));
        assert!(format!("{:#}", refused.unwrap_err()).contains("is in the trash"));
        run(
            "places.bookmark",
            serde_json::json!({ "path": path(&b), "title": "Bee" }),
        );
        assert_eq!(titles(&app), ["it's 100% a folder", "Bee"]);
        // The sidebar removes and renames it through `forget` and
        // `rename`, which its own menu does not repeat.
        let first = &bookmarks(&app)[0];
        assert_eq!(
            first.forget.as_ref().map(|f| f.name.to_string()).as_deref(),
            Some("places.unbookmark")
        );
        assert!(first.rename.is_some() && first.menu.is_empty());

        // Dragged before the first, as the sidebar does: the dragged
        // place's move command, with the other's `before`.
        let (first, second) = (bookmarks(&app)[0].clone(), bookmarks(&app)[1].clone());
        let mut drag = second.reorder.unwrap().command;
        drag.args["before"] = first.reorder.unwrap().before;
        let moved = run(&drag.name, drag.args);
        assert_eq!(moved.text.english(), "Moved bookmark “Bee”");
        assert_eq!(titles(&app), ["Bee", "it's 100% a folder"]);

        let renamed = run(
            "places.rename_bookmark",
            serde_json::json!({ "path": path(&a), "title": "Reports" }),
        );
        assert_eq!(
            renamed.text.english(),
            "Renamed bookmark “it's 100% a folder” to “Reports”"
        );
        assert_eq!(titles(&app), ["Bee", "Reports"]);
        let undone = undo(&renamed, "Undo");
        assert_eq!(titles(&app), ["Bee", "it's 100% a folder"]);
        undo(&undone, "Redo");
        assert_eq!(titles(&app), ["Bee", "Reports"]);

        // The pane's button, filled while the pane shows a bookmark.
        let forget = bookmarks(&app)[0].forget.clone().unwrap();
        assert_eq!(forget.args["path"], path(&b));
        let removed = run(&forget.name, forget.args);
        assert_eq!(removed.text.english(), "Removed “Bee” from bookmarks");
        assert_eq!(titles(&app), ["Reports"]);
        undo(&removed, "Undo");
        assert_eq!(titles(&app), ["Bee", "Reports"], "back in its place, named");
        let file = std::fs::read_to_string(tmp.path().join("config/gtk-3.0/bookmarks")).unwrap();
        assert_eq!(
            file,
            format!(
                "{} Bee\n{} Reports\n",
                skwir_platform::uri::file_uri(&b),
                skwir_platform::uri::file_uri(&a)
            )
        );

        // Only folders; and a bookmark whose folder went is shown as such.
        let note = tmp.path().join("note.txt");
        std::fs::write(&note, b"x").unwrap();
        // Asked from no window's thread, refused to its caller.
        let refused = app
            .dispatch(&Invocation::with_args(
                "places.bookmark",
                &serde_json::json!({ "path": path(&note) }),
            ))
            .unwrap_err();
        assert!(
            format!("{refused:#}").contains("only folders can be bookmarked"),
            "{refused:#}"
        );
        std::fs::remove_dir(&b).unwrap();
        app.dispatch(&Invocation::new("places.refresh")).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while bookmarks(&app)[0].unavailable.is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "missing folder flagged"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(bookmarks(&app)[1].unavailable.is_none());
    }

    /// A remote folder's bookmark is renamed, moved among the folders'
    /// and taken out as theirs are, by its address, each edit undone: the
    /// sidebar shows the file's order, and the file keeps it.
    #[test]
    fn a_remote_bookmark_is_renamed_and_moved_among_folders() {
        let tmp = tempfile::tempdir().unwrap();
        // This test's own bookmarks file: no variable moves Windows', kept
        // with Skwir's settings.
        skwir_platform::places::keep_bookmarks_in(tmp.path().join("config/gtk-3.0/bookmarks"));
        let a = tmp.path().join("a");
        std::fs::create_dir(&a).unwrap();
        let address = "sftp://me@example.com/home/me/Two%20Words";
        let file = tmp.path().join("config/gtk-3.0/bookmarks");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let first = format!("{}\n{address}\n", skwir_platform::uri::file_uri(&a));
        std::fs::write(&file, &first).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(PlacesPlugin::default()), &app);
        let run = |name: &str, args: serde_json::Value| {
            app.dispatch(&Invocation::with_args(name, &args)).unwrap();
            next_notice(&app)
        };
        let undo = |notice: &skwir_core::app::Notification| {
            let action = notice.actions.first().expect("a way back");
            app.dispatch(&action.command).unwrap();
            next_notice(&app)
        };
        assert_eq!(titles(&app), ["a", "Two Words"]);
        let remote = bookmarks(&app)[1].clone();
        assert_eq!(remote.location, Location::parse(address));

        // F2: the question asks the rename command with the address.
        let ask = remote.rename.clone().expect("renamed in the sidebar");
        assert_eq!(ask.args["command"], "places.rename_bookmark");
        let mut args = ask.args["args"].clone();
        args["title"] = serde_json::json!("Work\nfiles");
        let renamed = run("places.rename_bookmark", args);
        assert_eq!(
            renamed.text.english(),
            "Renamed bookmark “Two Words” to “Work files”"
        );
        assert_eq!(titles(&app), ["a", "Work files"]);
        undo(&renamed);
        assert_eq!(titles(&app), ["a", "Two Words"]);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), first);

        // Dragged before the folder's, as the sidebar does; then back.
        let folder = bookmarks(&app)[0].clone();
        let mut drag = remote
            .reorder
            .clone()
            .expect("moved in the sidebar")
            .command;
        assert_eq!(drag.name, folder.reorder.clone().unwrap().command.name);
        drag.args["before"] = folder.reorder.unwrap().before;
        let moved = run(&drag.name, drag.args);
        assert_eq!(moved.text.english(), "Moved bookmark “Two Words”");
        assert_eq!(titles(&app), ["Two Words", "a"]);
        undo(&moved);
        assert_eq!(titles(&app), ["a", "Two Words"]);

        // Taken out and put back where it stood, before a later folder.
        let b = tmp.path().join("b");
        std::fs::create_dir(&b).unwrap();
        run(
            "places.bookmark",
            serde_json::json!({ "path": PathArg::from(b.as_path()) }),
        );
        assert_eq!(titles(&app), ["a", "Two Words", "b"]);
        let forget = bookmarks(&app)[1].forget.clone().unwrap();
        let removed = run(&forget.name, forget.args);
        assert_eq!(titles(&app), ["a", "b"]);
        undo(&removed);
        assert_eq!(titles(&app), ["a", "Two Words", "b"], "back in its place");
    }

    /// A kind of image this system does not open says so, rather than
    /// failing as it is attached; what is no image is told from it.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_image_of_another_system_says_it_is_not_opened_yet() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(PlacesPlugin::default()), &app);
        let asked = |name: &str| {
            let file = tmp.path().join(name);
            std::fs::write(&file, "x").unwrap();
            let args = serde_json::json!({ "entries": [file] });
            let command = Invocation::with_args("places.open_image", &args);
            app.dispatch(&command).unwrap_err().to_string()
        };
        assert!(asked("l'été.dmg").contains("not available on Linux yet"));
        assert!(asked("disk.vhdx").contains("not available on Linux yet"));
        assert!(asked("notes.txt").contains("name a disk image"));
    }

    #[cfg(unix)]
    #[test]
    fn unmount_takes_a_path_that_is_not_utf8() {
        use std::os::unix::ffi::OsStrExt;
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(PlacesPlugin::default()), &app);
        let path = std::path::Path::new(std::ffi::OsStr::from_bytes(b"/run/media/x/caf\xe9"));
        let invocation = skwir_core::command::Invocation::try_with_args(
            "places.unmount",
            &serde_json::json!({ "path": PathArg::from(path) }),
        )
        .unwrap();
        let error = app.dispatch(&invocation).unwrap_err().to_string();
        assert!(error.contains("not a removable volume"), "{error}");
    }

    /// A bookmark asked anywhere but on the window's thread (another
    /// plugin's worker, an agent's call) is written before the command
    /// returns, and a refusal is the caller's: Add Server says nothing it
    /// has not seen done. From the window's thread, it is written on a
    /// worker, and a refusal is said.
    #[test]
    fn a_bookmark_is_kept_when_its_command_returns_off_the_window() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("config");
        // This test's own bookmarks file: no variable moves Windows', kept
        // with Skwir's settings.
        skwir_platform::places::keep_bookmarks_in(config.join("gtk-3.0/bookmarks"));
        let file = tmp.path().join("notes, not a folder.txt");
        std::fs::write(&file, "x").unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(PlacesPlugin::default()), &app);
        let kept = || std::fs::read_to_string(config.join("gtk-3.0/bookmarks")).unwrap_or_default();

        let address = "sftp://nas.example/srv/it's shared";
        let asked = std::thread::spawn({
            let app = app.clone();
            move || {
                app.dispatch(&Invocation::with_args(
                    "places.bookmark_address",
                    &serde_json::json!({ "address": address, "title": "Shared" }),
                ))
            }
        });
        asked.join().unwrap().unwrap();
        assert!(
            kept().contains(" Shared"),
            "written once it returned: {}",
            kept()
        );
        assert_eq!(next_notice(&app).text.english(), "Bookmarked “Shared”");
        let refused = app
            .dispatch(&Invocation::with_args(
                "places.bookmark",
                &serde_json::json!({ "path": PathArg::from(file.as_path()) }),
            ))
            .unwrap_err();
        assert!(
            format!("{refused:#}").contains("is not a folder"),
            "{refused:#}"
        );
        assert!(app.take_notifications().is_empty(), "the caller's to say");

        skwir_core::scheduler::mark_window_thread(&app.scheduler);
        app.dispatch(&Invocation::with_args(
            "places.bookmark",
            &serde_json::json!({ "path": PathArg::from(file.as_path()) }),
        ))
        .unwrap();
        let said = next_notice(&app);
        assert_eq!(said.level, NotifyLevel::Error);
        assert!(
            said.text.english().contains("is not a folder"),
            "{}",
            said.text
        );
    }

    /// Every rescan reads the bookmarks file. notify reports a file opened
    /// too: a watcher counting it rescanned for as long as the file
    /// existed, waking the window at every pass. Once the first scans have
    /// published, the plugin is quiet; another program's edit still counts.
    // GTK's bookmarks (step F, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    #[allow(unsafe_code)]
    fn reading_the_bookmarks_rescans_nothing() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("config");
        // SAFETY: one test per process under nextest, set before the app
        // starts any thread; the bookmarks file is then this test's own.
        unsafe { std::env::set_var("XDG_CONFIG_HOME", &config) };
        // Names a `file://` URI holds as they are.
        let (a, b) = (tmp.path().join("alpha"), tmp.path().join("beta"));
        let uri = |path: &Path| format!("file://{}", path.display());
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        let file = config.join("gtk-3.0/bookmarks");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, format!("{}\n", uri(&a))).unwrap();

        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let wakes = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&wakes);
        app.set_waker(Some(Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        })));
        app.plugins.add(Arc::new(PlacesPlugin::default()), &app);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while titles(&app) != ["alpha"] {
            assert!(std::time::Instant::now() < deadline, "{:?}", titles(&app));
            std::thread::sleep(Duration::from_millis(10));
        }
        // Quiet: no wake for three settling times, after the first scans
        // (the quick one and the worker's measured one) end.
        let quiet = SETTLE * 3;
        let mut last = (wakes.load(Ordering::SeqCst), std::time::Instant::now());
        while last.1.elapsed() < quiet {
            assert!(std::time::Instant::now() < deadline, "never quiet");
            std::thread::sleep(Duration::from_millis(20));
            let now = wakes.load(Ordering::SeqCst);
            if now != last.0 {
                last = (now, std::time::Instant::now());
            }
        }
        std::fs::read_to_string(&file).unwrap();
        std::thread::sleep(quiet);
        assert_eq!(wakes.load(Ordering::SeqCst), last.0, "a read rescanned");

        // Another file manager adds a bookmark: it appears.
        std::fs::write(&file, format!("{}\n{}\n", uri(&a), uri(&b))).unwrap();
        while titles(&app) != ["alpha", "beta"] {
            assert!(std::time::Instant::now() < deadline, "{:?}", titles(&app));
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// An unmount another program announced or began lets go of each
    /// volume in Skwir first, then asks every names index to let go of it
    /// too (ADR-150, 18) while Skwir still lets go of it, each point asked;
    /// one refused asks none.
    #[test]
    fn an_unmount_told_asks_the_indexes_once_skwir_let_go() {
        use skwir_core::names::{NameIndex, Opened};
        /// An index that notes each point it is asked to let go of, and
        /// whether Skwir let go of it then.
        struct Noting(std::sync::Weak<App>, Arc<Mutex<Vec<(PathBuf, bool)>>>);
        impl NameIndex for Noting {
            fn id(&self) -> &'static str {
                "noting"
            }
            fn by(&self) -> Words {
                Words::as_written("noting")
            }
            fn syncs(&self) -> bool {
                true
            }
            fn open(&self, _: &Path, _: &CancelToken) -> Option<Opened> {
                None
            }
            fn release(&self, point: &Path, _: &CancelToken) {
                let let_go = self.0.upgrade().is_some_and(|app| app.letting_go(point));
                self.1.lock().push((point.to_path_buf(), let_go));
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        app.names
            .register("noting", Arc::new(Noting(app.weak(), Arc::clone(&asked))));
        let stick = PathBuf::from("/media/someone/it's a stick, \u{e9}t\u{e9}");
        let card = PathBuf::from("/media/someone/CARD");
        let lifetime = CancelToken::new();

        let_go_told(&app, vec![(stick.clone(), false)], true, &lifetime);
        assert!(app.scheduler.wait_idle(WAIT));
        assert!(asked.lock().is_empty(), "refused: none asked");

        let_go_told(
            &app,
            vec![(stick.clone(), true), (card.clone(), false)],
            false,
            &lifetime,
        );
        assert!(app.scheduler.wait_idle(WAIT));
        let mut asked = asked.lock().clone();
        asked.sort();
        assert_eq!(
            asked,
            [(card, true), (stick, true)],
            "each asked, once Skwir let go of it"
        );
    }
}
