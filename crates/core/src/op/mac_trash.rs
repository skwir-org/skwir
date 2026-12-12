//! A Mac's trash (ADR-165). Its items lie in it as they are, in a folder
//! of each volume (`~/.Trash` for the startup volume's, `.Trashes/<uid>`
//! at another's top), and nothing beside them says where one came from:
//! `trashItemAtURL`, which puts a file there, records nothing. Two things
//! may say it:
//!
//! - Skwir's mark, an attribute it writes on what it puts there: where it
//!   came from and when. It holds while the item's arrival in the trash
//!   (the date the folder added it) is the mark's: an item taken out by
//!   hand and put there again by Finder keeps a mark that no longer
//!   speaks of it.
//! - Finder's records of what it put there itself, in the trash's
//!   `.DS_Store`: for each item's name, the folder it came from (`ptbL`)
//!   and the name it had (`ptbN`), what Put Back reads. Its format is
//!   Finder's own, never documented: read here, never written, and a file
//!   that does not read as expected says nothing.
//!
//! Read from bytes and paths, so tried on every system; the folders are
//! looked for on a Mac alone ([`folder`]). The Trash place reads items
//! through [`read_item`] (`skwir_platform::trash`), and a plan restoring
//! by path alone lists them through [`Listed`].

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

use unicode_normalization::UnicodeNormalization;

/// The attribute Skwir's mark is written in.
pub const MARK: &str = "org.skwir.trashed-from";

/// The file Finder keeps its records in, in each trash.
pub const FINDER_RECORDS: &str = ".DS_Store";

/// How far apart a mark's time and its item's arrival in the trash may
/// be: the mark is written as `trashItemAtURL` returns.
pub const MARK_WITHIN: Duration = Duration::from_secs(30);

/// What Skwir writes on an item it put in a Mac's trash: when, then where
/// it came from, its path's bytes as they are.
pub fn mark(original: &Path, at: SystemTime) -> Vec<u8> {
    let secs = at
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let mut value = format!("{secs}\n").into_bytes();
    value.extend_from_slice(original.as_os_str().as_encoded_bytes());
    value
}

/// What a mark says: where its item came from and when it was put in the
/// trash. `None` for bytes that are no mark of Skwir's.
pub fn read_mark(value: &[u8]) -> Option<(PathBuf, SystemTime)> {
    let newline = value.iter().position(|&b| b == b'\n')?;
    let secs: u64 = std::str::from_utf8(&value[..newline]).ok()?.parse().ok()?;
    let path = PathBuf::from(crate::os_path::from_bytes(value[newline + 1..].to_vec()));
    path.is_absolute()
        .then(|| (path, SystemTime::UNIX_EPOCH + Duration::from_secs(secs)))
}

/// Skwir's mark on `item`, just put in a Mac's trash from `original`:
/// nothing elsewhere, and nothing where the volume keeps no attributes
/// (the item is then listed without where it came from).
pub fn mark_item(item: &Path, original: &Path) {
    #[cfg(target_os = "macos")]
    {
        let _ = crate::fs::xattr::set(item, OsStr::new(MARK), &mark(original, SystemTime::now()));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (item, original);
    }
}

/// Skwir's mark gone from `restored`, out of a Mac's trash: it speaks of
/// no trash now. Nothing elsewhere.
pub fn unmark(restored: &Path) {
    #[cfg(target_os = "macos")]
    {
        let _ = crate::fs::xattr::remove(restored, OsStr::new(MARK));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = restored;
    }
}

/// The name `item`, of a Mac's trash, had where it came from, as its
/// trash says ([`said_name`]); `None` where it says nothing but the
/// item's own name. Reads its mark, its date added, and Finder's records
/// of its trash once for all its items ([`finders_renamed`]).
pub fn trashed_name(item: &Path) -> Option<OsString> {
    let mark = crate::fs::xattr::get(item, OsStr::new(MARK)).ok().flatten();
    said_name(mark.as_deref(), || added(item), || finders_renamed(item))
}

/// The name an item had where it came from, as [`said`] tells which
/// speaks of it: its `mark`'s while it holds (it came when the mark says,
/// `added`, or no date added is kept and Finder did not rename it), else
/// the name Finder's records give it where it is not its own
/// (`renamed`). Each asked only when needed.
fn said_name(
    mark: Option<&[u8]>,
    added: impl FnOnce() -> Option<SystemTime>,
    renamed: impl FnOnce() -> Option<OsString>,
) -> Option<OsString> {
    let Some((original, at)) = mark.and_then(read_mark) else {
        return renamed();
    };
    match added() {
        Some(added) if apart(at, added) <= MARK_WITHIN => {
            original.file_name().map(OsStr::to_os_string)
        }
        Some(_) => renamed(),
        None => renamed().or_else(|| original.file_name().map(OsStr::to_os_string)),
    }
}

/// What Finder's records of a trash say, as [`finders_renamed`] read them:
/// that trash, its records' file as it was read (its length and time),
/// and the names they give its items otherwise than the trash.
struct Renamed {
    trash: PathBuf,
    as_read: (u64, Option<SystemTime>),
    names: std::sync::Arc<HashMap<String, String>>,
}

/// The trashes whose records' names are kept: a Mac has its home's,
/// iCloud Drive's and one a volume mounted, a few at once, and the Trash
/// place shows them as one (a selection of all of it alternates between
/// them).
const RENAMED_KEPT: usize = 8;

/// What Finder's records of the trashes last asked say, each trash's
/// read once while its file is as read, the trash asked longest ago let
/// go once [`RENAMED_KEPT`] are kept.
struct Kept(Vec<Renamed>);

impl Kept {
    /// The names `trash`'s records give its items otherwise than the
    /// trash, kept while its records' file is `as_read`; `None` where they
    /// must be read.
    fn find(
        &mut self,
        trash: &Path,
        as_read: (u64, Option<SystemTime>),
    ) -> Option<std::sync::Arc<HashMap<String, String>>> {
        let at = self.0.iter().position(|kept| kept.trash == trash)?;
        let kept = self.0.remove(at);
        if kept.as_read != as_read {
            return None;
        }
        let names = std::sync::Arc::clone(&kept.names);
        self.0.push(kept);
        Some(names)
    }

    /// Keep `names`, read of `trash`'s records as `as_read`.
    fn keep(
        &mut self,
        trash: &Path,
        as_read: (u64, Option<SystemTime>),
        names: HashMap<String, String>,
    ) -> std::sync::Arc<HashMap<String, String>> {
        let names = std::sync::Arc::new(names);
        self.0.retain(|kept| kept.trash != trash);
        if self.0.len() >= RENAMED_KEPT {
            self.0.remove(0);
        }
        self.0.push(Renamed {
            trash: trash.to_path_buf(),
            as_read,
            names: std::sync::Arc::clone(&names),
        });
        names
    }
}

static RENAMED: parking_lot::Mutex<Kept> = parking_lot::Mutex::new(Kept(Vec::new()));

/// The name Finder's records of its trash give `item` where it is not
/// the item's own (Finder renamed it as it came, its name taken there):
/// what a file dragged out of the trash is named. A plan asks it of each
/// of its items, several times: each trash's records are read once while
/// their file is as read ([`Kept`]), and of them only the few names that
/// differ are kept. Read outside the lock: another trash's answer waits
/// for none.
fn finders_renamed(item: &Path) -> Option<OsString> {
    let trash = item.parent()?;
    let folder = folder(trash)?;
    let meta = std::fs::metadata(trash.join(FINDER_RECORDS)).ok()?;
    let as_read = (meta.len(), meta.modified().ok());
    let kept = RENAMED.lock().find(trash, as_read);
    let names = if let Some(names) = kept {
        names
    } else {
        let read = Records::of_folder(trash, &folder).renamed();
        RENAMED.lock().keep(trash, as_read, read)
    };
    let name: String = item.file_name()?.to_str()?.nfc().collect();
    names.get(&name).map(OsString::from)
}

/// Where Skwir's mark on `item`, of a Mac's trash, says it came from,
/// while it holds by the date the folder added it; `None` without one,
/// or where no date added is kept (whether it holds is not known). Reads
/// the item's attribute and date added.
pub fn marked_origin(item: &Path) -> Option<PathBuf> {
    let value = crate::fs::xattr::get(item, OsStr::new(MARK)).ok()??;
    let (original, at) = read_mark(&value)?;
    (apart(at, added(item)?) <= MARK_WITHIN).then_some(original)
}

/// What stands in the way of deleting an item of a Mac's trash for good,
/// as Finder asks of it when emptying.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holding {
    /// Nothing: it goes.
    Nothing,
    /// It is locked (`uchg`, Finder's Locked): the flag is cleared as it
    /// is deleted ([`unlock`]), once asked.
    Locked,
    /// It is another user's: only Finder, asking for an administrator's
    /// password, removes it.
    Others,
}

/// What stands in the way of deleting `item` for good (one stat); nothing
/// off a Mac.
pub fn holding(item: &Path) -> Holding {
    match super::sys::held(item) {
        Some((true, _)) => Holding::Others,
        Some((false, true)) => Holding::Locked,
        _ => Holding::Nothing,
    }
}

/// Unlock the entry `name` of `parent` and what it holds, of a Mac's trash
/// deleted for good once a lock refused it: the flags that keep their
/// owner from removing them cleared ([`Holding::Locked`]), each through a
/// descriptor of the folder holding it, opened from the one above, never
/// through a link (`sys::unlock_at`); the folders held open are one a
/// depth. What cannot be read is left as it is: its removal says why.
/// Stops once `stop` says so. Whether it went through; never off a Mac.
pub fn unlock(parent: &crate::fs::Dir, name: &OsStr, stop: &dyn Fn() -> bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        use crate::entry::EntryKind;
        use std::rc::Rc;
        super::sys::unlock_at(parent, name);
        let Ok(top) = parent.open_folder(name) else {
            // A file, or a link: unlocked already.
            return true;
        };
        // Each folder still to list, by the one holding it, open, and its
        // name there.
        let mut stack: Vec<(Rc<crate::fs::Dir>, OsString)> = Vec::new();
        let list = |dir: Rc<crate::fs::Dir>, stack: &mut Vec<_>| -> bool {
            let Ok(names) = dir.read() else {
                return true;
            };
            for listed in names.flatten() {
                if stop() {
                    return false;
                }
                super::sys::unlock_at(&dir, &listed.name);
                if listed.kind == EntryKind::Directory {
                    stack.push((Rc::clone(&dir), listed.name));
                }
            }
            true
        };
        if !list(Rc::new(top), &mut stack) {
            return false;
        }
        while let Some((holding, name)) = stack.pop() {
            let Ok(dir) = holding.open_folder(&name) else {
                continue;
            };
            drop(holding);
            if !list(Rc::new(dir), &mut stack) {
                return false;
            }
        }
        true
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (parent, name, stop);
        false
    }
}

/// A trash of the user's on a Mac, by its folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// The top of the volume Finder's records there are read from;
    /// `None` where they are not read (iCloud Drive's trash, whose
    /// records' start is not known).
    pub top: Option<PathBuf>,
}

/// Whether `dir` is a trash of the user's whose home is `home` and whose
/// number is `uid`: `<home>/.Trash` (the startup volume's, its records
/// read from `/`), `<top>/.Trashes/<uid>` (another volume's, from its
/// top), or iCloud Drive's `.Trash`. Reads nothing.
pub fn folder_in(dir: &Path, home: &Path, uid: u32) -> Option<Folder> {
    if dir == home.join(".Trash") {
        return Some(Folder {
            top: Some(PathBuf::from("/")),
        });
    }
    if dir == home.join("Library/Mobile Documents/com~apple~CloudDocs/.Trash") {
        return Some(Folder { top: None });
    }
    let parent = dir.parent()?;
    (dir.file_name()? == OsStr::new(&uid.to_string())
        && parent.file_name()? == OsStr::new(".Trashes"))
    .then(|| Folder {
        top: parent.parent().map(Path::to_path_buf),
    })
}

/// The user's trash `dir` is on a Mac ([`folder_in`]); `None` elsewhere,
/// and for any other folder. Reads nothing.
pub fn folder(dir: &Path) -> Option<Folder> {
    #[cfg(target_os = "macos")]
    {
        let home = dirs::home_dir()?;
        folder_in(dir, &home, rustix::process::getuid().as_raw())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = dir;
        None
    }
}

/// Whether `item` is an item of a Mac's trash: in it, and neither Finder's
/// records nor an attribute file of the volume's (`._name`, where it
/// keeps attributes beside files).
pub fn is_item(item: &Path) -> bool {
    item.parent().and_then(folder).is_some() && item.file_name().is_some_and(is_item_name)
}

/// Whether a name in a Mac's trash is an item's: neither Finder's records
/// nor a volume's attribute file beside an item (`._name`).
pub fn is_item_name(name: &OsStr) -> bool {
    let bytes = name.as_encoded_bytes();
    name != FINDER_RECORDS && !bytes.starts_with(b"._")
}

/// What Finder says an item came from: the folder, from its volume's
/// top, and the name it had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PutBack {
    pub folder: String,
    pub name: String,
}

/// Finder's records of a trash, by each item's name there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Records(HashMap<String, PutBack>);

/// The most of Finder's records of a trash read: about a hundred bytes an
/// item, so a million items.
const FINDERS_RECORDS_LIMIT: u64 = 128 << 20;

impl Records {
    /// What Finder's `.DS_Store` of a trash says, read from its `bytes`;
    /// nothing from bytes that do not read as its format does.
    pub fn read(bytes: &[u8]) -> Self {
        Records(ds_store::put_back(bytes).unwrap_or_default())
    }

    /// Finder's records of the Mac's trash `trash`, where they are read
    /// (`Folder::top`); none where there are none, or they are not as
    /// expected. Reads the file: a worker's.
    pub fn of_folder(trash: &Path, folder: &Folder) -> Self {
        if folder.top.is_none() {
            return Records::default();
        }
        crate::fs::file::read_regular(&trash.join(FINDER_RECORDS), FINDERS_RECORDS_LIMIT)
            .map(|bytes| Records::read(&bytes))
            .unwrap_or_default()
    }

    /// What they say of the item named `name`, whichever form its accents
    /// are written in.
    pub fn of(&self, name: &OsStr) -> Option<&PutBack> {
        let name: String = name.to_str()?.nfc().collect();
        self.0.get(&name)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The names they give items otherwise than the trash does, by the
    /// items' names there: one name each, never a path.
    fn renamed(&self) -> HashMap<String, String> {
        self.0
            .iter()
            .filter(|(name, put)| {
                one_name(&put.name) && put.name.nfc().collect::<String>() != **name
            })
            .map(|(name, put)| (name.clone(), put.name.clone()))
            .collect()
    }
}

/// Whether `name` is one name, as a folder holds it (no `..`, no `/`).
fn one_name(name: &str) -> bool {
    matches!(
        Path::new(name).components().collect::<Vec<_>>()[..],
        [Component::Normal(_)]
    )
}

impl PutBack {
    /// Where it came from, from the volume's `top`: `None` where the record
    /// would lead elsewhere (a name that is no one name, a folder that
    /// climbs out).
    pub fn original(&self, top: &Path) -> Option<PathBuf> {
        if !one_name(&self.name) {
            return None;
        }
        let name = Path::new(&self.name);
        // The startup volume's records name its data volume's folders as
        // the system mounts them (`System/Volumes/Data/Users/…`), which its
        // firm links show at the top.
        let folder = self.folder.trim_start_matches('/');
        let folder = if top == Path::new("/") {
            folder
                .strip_prefix("System/Volumes/Data/")
                .unwrap_or(folder)
        } else {
            folder
        };
        let folder = Path::new(folder);
        if !folder
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        {
            return None;
        }
        Some(top.join(folder).join(name))
    }
}

/// What a Mac's trash says of its item named `name`: where it came from,
/// Skwir's `mark` where it holds (the item came when it says, `added`),
/// else Finder's `records` where `folder` reads them; and when it came,
/// as its mark says, else as the folder took it (`added`).
pub fn said(
    name: &OsStr,
    mark: Option<&[u8]>,
    added: Option<SystemTime>,
    folder: &Folder,
    records: &Records,
) -> (Option<PathBuf>, Option<SystemTime>) {
    let finders = || {
        folder
            .top
            .as_deref()
            .and_then(|top| records.of(name)?.original(top))
    };
    if let Some((original, at)) = mark.and_then(read_mark) {
        let holds = match added {
            Some(added) => apart(at, added) <= MARK_WITHIN,
            // No date added kept (a volume keeping attributes in `._`
            // files): Finder writes its record as it trashes an item, so
            // one there speaks of the item since it came by Finder, a mark
            // of Skwir's then left from before.
            None => finders().is_none(),
        };
        if holds {
            return (Some(original), Some(at));
        }
    }
    (finders(), added)
}

/// What a Mac's trash says of its item `file`, in a trash read as
/// `folder` whose Finder's records are `records` (read once for all its
/// items): where it came from, if anything says, and when it came
/// ([`said`]). `None` for Finder's records themselves, a volume's
/// attribute file, or what is gone. Reads the item (its mark, its date
/// added): a worker's.
pub fn read_item(
    file: &Path,
    folder: &Folder,
    records: &Records,
) -> Option<(Option<PathBuf>, Option<SystemTime>)> {
    let name = file.file_name()?;
    if !is_item_name(name) {
        return None;
    }
    std::fs::symlink_metadata(file).ok()?;
    let mark = crate::fs::xattr::get(file, OsStr::new(MARK)).ok().flatten();
    Some(said(name, mark.as_deref(), added(file), folder, records))
}

/// The items of a Mac's trash a plan reads (`StepContext::with_trash_near`,
/// ADR-165): the home trash and iCloud Drive's at first, a volume's once a
/// step names a path on it, so no volume is asked that the plan does not
/// reach. Only what something says the origin of: a restore by path finds
/// it by where it came from. An item's id is the item itself, which a
/// Mac's trash keeps no record beside.
// Tried on Unix, as its tests are.
#[cfg(any(target_os = "macos", all(test, unix)))]
pub(super) struct Listed {
    uid: u32,
    home: Option<PathBuf>,
    /// Where the volumes are mounted (`/Volumes`).
    volumes: PathBuf,
    /// The trashes in the listing.
    read: std::collections::HashSet<PathBuf>,
}

#[cfg(any(target_os = "macos", all(test, unix)))]
impl Listed {
    /// The items of the user's home trash and iCloud Drive's.
    #[cfg(target_os = "macos")]
    pub(super) fn here() -> (Listed, Vec<trash::TrashItem>) {
        Listed::in_home(
            dirs::home_dir().as_deref(),
            rustix::process::getuid().as_raw(),
            Path::new("/Volumes"),
        )
    }

    /// The items of the trashes of the user `uid` whose home is `home`,
    /// its volumes mounted in `volumes`.
    fn in_home(home: Option<&Path>, uid: u32, volumes: &Path) -> (Listed, Vec<trash::TrashItem>) {
        let mut listed = Listed {
            uid,
            home: home.map(Path::to_path_buf),
            volumes: volumes.to_path_buf(),
            read: std::collections::HashSet::new(),
        };
        let mut items = Vec::new();
        if let Some(home) = home {
            for trash in [
                home.join(".Trash"),
                home.join("Library/Mobile Documents/com~apple~CloudDocs/.Trash"),
            ] {
                items.extend(listed.read(&trash));
            }
        }
        (listed, items)
    }

    /// The items of the trash `path` is in (an item of it, named by a
    /// step: a volume's mounted anywhere), else of the trash of the volume
    /// in `/Volumes` holding `path`, when not read yet.
    pub(super) fn near(&mut self, path: &Path) -> Vec<trash::TrashItem> {
        // A trash is a `.Trash`, or a folder in a `.Trashes`: no other
        // folder asked.
        let named = |dir: &Path, name: &str| dir.file_name() == Some(OsStr::new(name));
        if let Some(trash) = path.ancestors().find(|dir| {
            (named(dir, ".Trash") || dir.parent().is_some_and(|up| named(up, ".Trashes")))
                && self.folder(dir).is_some()
        }) {
            return self.read(trash);
        }
        let Some(name) = path
            .strip_prefix(&self.volumes)
            .ok()
            .and_then(|below| below.components().next())
        else {
            return Vec::new();
        };
        let trash = self.volumes.join(name).join(".Trashes");
        self.read(&trash.join(self.uid.to_string()))
    }

    /// The user's trash `dir` is ([`folder_in`]); with no home, only a
    /// volume's (a step's paths are whole: none is `.Trash` alone).
    fn folder(&self, dir: &Path) -> Option<Folder> {
        folder_in(dir, self.home.as_deref().unwrap_or(Path::new("")), self.uid)
    }

    /// The items of the trash `trash`, once.
    fn read(&mut self, trash: &Path) -> Vec<trash::TrashItem> {
        let Some(folder) = self.folder(trash) else {
            return Vec::new();
        };
        if !self.read.insert(trash.to_path_buf()) {
            return Vec::new();
        }
        listed_items(trash, &folder)
    }
}

/// What the Mac's trash `trash`, read as `folder`, holds that something
/// says the origin of, as the `trash` crate's items: the id the item
/// itself, the time it came in seconds (0 where nothing says). Nothing
/// where it cannot be listed.
#[cfg(any(target_os = "macos", all(test, unix)))]
fn listed_items(trash: &Path, folder: &Folder) -> Vec<trash::TrashItem> {
    let Ok(names) = std::fs::read_dir(trash) else {
        return Vec::new();
    };
    let records = Records::of_folder(trash, folder);
    names
        .flatten()
        .filter_map(|entry| {
            let file = entry.path();
            let (original, at) = read_item(&file, folder, &records)?;
            let original = original?;
            Some(trash::TrashItem {
                id: file.into_os_string(),
                name: original.file_name()?.to_os_string(),
                original_parent: original.parent()?.to_path_buf(),
                time_deleted: at
                    .and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok())
                    .and_then(|since| i64::try_from(since.as_secs()).ok())
                    .unwrap_or(0),
            })
        })
        .collect()
}

/// Whether the system refuses Skwir a listing of the trash that would
/// hold what was put there from `path` (a Mac's, without Full Disk
/// Access, ADR-165): the trash of its volume in `/Volumes`, else the
/// home's. Reads that folder: asked only once a restore found nothing.
pub fn refused_near(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        dirs::home_dir().is_some_and(|home| {
            let uid = rustix::process::getuid().as_raw();
            refused(&trash_near(path, &home, uid, Path::new("/Volumes")))
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        false
    }
}

/// The trash of the user `uid`, whose home is `home`, that what was put
/// there from `path` is in: its volume's, mounted in `volumes`, else the
/// home's.
#[cfg(any(target_os = "macos", all(test, unix)))]
fn trash_near(path: &Path, home: &Path, uid: u32, volumes: &Path) -> PathBuf {
    match path
        .strip_prefix(volumes)
        .ok()
        .and_then(|below| below.components().next())
    {
        Some(name) => volumes.join(name).join(".Trashes").join(uid.to_string()),
        None => home.join(".Trash"),
    }
}

/// Whether the system refuses to list `trash` (one not there is no
/// refusal).
#[cfg(any(target_os = "macos", all(test, unix)))]
fn refused(trash: &Path) -> bool {
    let denied = |error: &std::io::Error| error.kind() == std::io::ErrorKind::PermissionDenied;
    match crate::fs::Dir::open(trash) {
        Ok(dir) => dir.read().is_err_and(|error| denied(&error)),
        Err(error) => denied(&error),
    }
}

fn apart(a: SystemTime, b: SystemTime) -> Duration {
    a.duration_since(b)
        .or_else(|_| b.duration_since(a))
        .unwrap_or_default()
}

/// When `item` was put in the folder it is in: the date the system says
/// the folder added it, which a Mac keeps (Finder's Date Added); none
/// elsewhere, where no folder keeps it. Reads the item: a worker's.
#[cfg(not(target_os = "macos"))]
pub fn added(item: &Path) -> Option<SystemTime> {
    let _ = item;
    None
}

/// When `item` was put in the folder it is in: the date the system says
/// the folder added it, which a Mac keeps (Finder's Date Added). Reads the
/// item: a worker's.
#[cfg(target_os = "macos")]
pub fn added(item: &Path) -> Option<SystemTime> {
    use objc2::rc::Retained;
    use objc2_foundation::{NSDate, NSString, NSURL, NSURLAddedToDirectoryDateKey};
    let url = NSURL::fileURLWithPath(&NSString::from_str(item.to_str()?));
    let mut value = None;
    // SAFETY: a key of the system's, whose value is an `NSDate` or none.
    #[allow(unsafe_code)]
    unsafe { url.getResourceValue_forKey_error(&mut value, NSURLAddedToDirectoryDateKey) }.ok()?;
    let date: Retained<NSDate> = value?.downcast().ok()?;
    let secs = date.timeIntervalSince1970();
    (secs.is_finite() && secs >= 0.0)
        .then(|| SystemTime::UNIX_EPOCH + Duration::from_secs_f64(secs))
}

/// Finder's `.DS_Store`: a buddy allocator's blocks ("Bud1"), its table
/// naming the records' B-tree (`DSDB`), each record an item's name, a
/// code and a typed value. As described by those who read it (Mark
/// Mentovai, Wim Lewis); every offset and count checked, and every byte
/// of a block read once: two block numbers naming the same bytes, or
/// bytes that overlap, read as nothing (the allocator's blocks never do,
/// and read again and again, a few megabytes made so on a stick would
/// cost hours).
mod ds_store {
    use super::{HashMap, PutBack};

    /// A tree deeper than this, or more records than this, is no record
    /// of a trash.
    const DEPTH: u32 = 16;
    const RECORDS: usize = 1 << 20;

    fn be32(bytes: &[u8], at: usize) -> Option<u32> {
        Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    }

    fn at(n: u32) -> Option<usize> {
        usize::try_from(n).ok()
    }

    struct File<'a> {
        /// The bytes after the first four, which offsets count from.
        data: &'a [u8],
        addresses: Vec<u32>,
    }

    impl File<'_> {
        /// Where block `n` is in `data`: its offset in the address's high
        /// bits, its size a power of two in its low five.
        fn span(&self, n: u32) -> Option<std::ops::Range<usize>> {
            let address = *self.addresses.get(at(n)?)?;
            let offset = at(address & !0x1f)?;
            let size = 1usize.checked_shl(address & 0x1f)?;
            let span = offset..offset.checked_add(size)?;
            (span.end <= self.data.len()).then_some(span)
        }
    }

    pub(super) fn put_back(bytes: &[u8]) -> Option<HashMap<String, PutBack>> {
        if be32(bytes, 0)? != 1 || bytes.get(4..8)? != b"Bud1" {
            return None;
        }
        let data = bytes.get(4..)?;
        let (offset, size) = (at(be32(bytes, 8)?)?, at(be32(bytes, 12)?)?);
        if be32(bytes, 16)? != u32::try_from(offset).ok()? {
            return None;
        }
        let info = data.get(offset..offset.checked_add(size)?)?;
        let count = at(be32(info, 0)?)?;
        let addresses = (0..count)
            .map(|n| be32(info, 8 + 4 * n))
            .collect::<Option<Vec<u32>>>()?;
        // The addresses take room for a multiple of 256, then the table.
        let mut cursor = 8 + 4 * count.div_ceil(256).max(1) * 256;
        let entries = be32(info, cursor)?;
        cursor += 4;
        let mut tree = None;
        for _ in 0..entries {
            let len = usize::from(*info.get(cursor)?);
            let name = info.get(cursor + 1..cursor + 1 + len)?;
            let value = be32(info, cursor + 1 + len)?;
            cursor += 1 + len + 4;
            if name == b"DSDB" {
                tree = Some(value);
            }
        }
        let file = File { data, addresses };
        let mut walk = Walk {
            file: &file,
            read: std::collections::BTreeMap::new(),
            found: HashMap::new(),
            records: 0,
        };
        let master = walk.block(tree?)?;
        // Its root, then how many levels of nodes are above its leaves.
        let (root, levels) = (be32(master, 0)?, be32(master, 4)?);
        walk.node(root, levels.min(DEPTH))?;
        Some(
            walk.found
                .into_iter()
                .filter_map(|(name, (folder, put_name))| {
                    Some((
                        name.clone(),
                        PutBack {
                            folder: folder?,
                            name: put_name.unwrap_or(name),
                        },
                    ))
                })
                .collect(),
        )
    }

    struct Walk<'a> {
        file: &'a File<'a>,
        /// The blocks read, where each ends by where it starts.
        read: std::collections::BTreeMap<usize, usize>,
        /// By item name (in one form, NFC): `ptbL`, `ptbN`.
        found: HashMap<String, (Option<String>, Option<String>)>,
        records: usize,
    }

    impl<'a> Walk<'a> {
        /// Block `n`, `None` where any of its bytes was read already.
        fn block(&mut self, n: u32) -> Option<&'a [u8]> {
            let span = self.file.span(n)?;
            // The blocks read are apart: the last to start before this
            // one ends is the one that may reach into it.
            if self
                .read
                .range(..span.end)
                .next_back()
                .is_some_and(|(_, &end)| end > span.start)
            {
                return None;
            }
            self.read.insert(span.start, span.end);
            self.file.data.get(span)
        }

        /// The records of node `n`, `depth` levels at most below it.
        fn node(&mut self, n: u32, depth: u32) -> Option<()> {
            let block = self.block(n)?;
            let (last, count) = (be32(block, 0)?, be32(block, 4)?);
            let mut cursor = 8;
            for _ in 0..count {
                if last != 0 {
                    let child = be32(block, cursor)?;
                    cursor += 4;
                    self.node(child, depth.checked_sub(1)?)?;
                }
                cursor = self.record(block, cursor)?;
            }
            if last != 0 {
                self.node(last, depth.checked_sub(1)?)?;
            }
            Some(())
        }

        /// The record at `cursor` in `block`; where the next starts.
        fn record(&mut self, block: &[u8], cursor: usize) -> Option<usize> {
            self.records += 1;
            if self.records > RECORDS {
                return None;
            }
            let (name, mut cursor) = utf16(block, cursor)?;
            let code = block.get(cursor..cursor + 4)?;
            let kind = block.get(cursor + 4..cursor + 8)?;
            cursor += 8;
            let text = match kind {
                b"long" | b"shor" | b"type" => {
                    cursor += 4;
                    None
                }
                b"bool" => {
                    cursor += 1;
                    None
                }
                b"comp" | b"dutc" => {
                    cursor += 8;
                    None
                }
                b"blob" => {
                    cursor += 4 + at(be32(block, cursor)?)?;
                    None
                }
                b"ustr" => {
                    let (text, next) = utf16(block, cursor)?;
                    cursor = next;
                    Some(text)
                }
                _ => return None,
            };
            if let Some(text) = text {
                use unicode_normalization::UnicodeNormalization;
                let key: String = name.nfc().collect();
                let entry = self.found.entry(key).or_default();
                match code {
                    b"ptbL" => entry.0 = Some(text),
                    b"ptbN" => entry.1 = Some(text),
                    _ => {}
                }
            }
            (cursor <= block.len()).then_some(cursor)
        }
    }

    /// A length in UTF-16 units, then the units, big-endian; where what
    /// follows starts.
    fn utf16(block: &[u8], cursor: usize) -> Option<(String, usize)> {
        let len = at(be32(block, cursor)?)?;
        let start = cursor + 4;
        let end = start.checked_add(len.checked_mul(2)?)?;
        let units: Vec<u16> = block
            .get(start..end)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes(*pair))
            .collect();
        Some((String::from_utf16(&units).ok()?, end))
    }
}

// Unix paths: what a Mac's trash holds.
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Finder's records of each trash asked are read once while their
    /// file is as read, whichever trash was asked between: the Trash
    /// place shows a few as one, and a selection of all of it alternates
    /// between them. The trash asked longest ago goes once eight are kept.
    #[test]
    fn each_trashs_records_are_read_once() {
        let mut kept = Kept(Vec::new());
        let reads = std::cell::Cell::new(0);
        let names = |kept: &mut Kept, trash: &str, as_read: (u64, Option<SystemTime>)| {
            let trash = Path::new(trash);
            if let Some(names) = kept.find(trash, as_read) {
                return names;
            }
            reads.set(reads.get() + 1);
            let read = HashMap::from([("a 2.txt".to_owned(), trash.display().to_string())]);
            kept.keep(trash, as_read, read)
        };
        let (home, stick) = ("/Users/me/.Trash", "/Volumes/stick/.Trashes/501");
        let as_read = (64, Some(SystemTime::UNIX_EPOCH));
        for _ in 0..1000 {
            assert_eq!(names(&mut kept, home, as_read)["a 2.txt"], home);
            assert_eq!(names(&mut kept, stick, as_read)["a 2.txt"], stick);
        }
        assert_eq!(reads.get(), 2, "each read once");
        // Its file changed: read again.
        names(&mut kept, home, (65, Some(SystemTime::UNIX_EPOCH)));
        assert_eq!(reads.get(), 3);
        // Eight more trashes asked: the stick's, asked longest ago, goes.
        for n in 0..RENAMED_KEPT {
            names(&mut kept, &format!("/Volumes/{n}/.Trashes/501"), as_read);
        }
        assert_eq!(kept.0.len(), RENAMED_KEPT);
        let before = reads.get();
        names(&mut kept, stick, as_read);
        assert_eq!(reads.get(), before + 1);
    }

    /// A `.DS_Store` as Finder lays one out, holding `records` (an item's
    /// name, a code, a `ustr` or a `long` value), in one leaf, or split
    /// between two leaves under a node.
    pub(super) fn ds_store(records: &[(&str, &[u8; 4], Value)], split: bool) -> Vec<u8> {
        fn utf16(text: &str, out: &mut Vec<u8>) {
            let units: Vec<u16> = text.encode_utf16().collect();
            out.extend_from_slice(&u32::try_from(units.len()).unwrap().to_be_bytes());
            for unit in units {
                out.extend_from_slice(&unit.to_be_bytes());
            }
        }
        let record = |(name, code, value): &(&str, &[u8; 4], Value), out: &mut Vec<u8>| {
            utf16(name, out);
            out.extend_from_slice(*code);
            match value {
                Value::Text(text) => {
                    out.extend_from_slice(b"ustr");
                    utf16(text, out);
                }
                Value::Long(n) => {
                    out.extend_from_slice(b"long");
                    out.extend_from_slice(&n.to_be_bytes());
                }
            }
        };
        let leaf = |records: &[(&str, &[u8; 4], Value)]| {
            let mut out = Vec::new();
            out.extend_from_slice(&0u32.to_be_bytes());
            out.extend_from_slice(&u32::try_from(records.len()).unwrap().to_be_bytes());
            for r in records {
                record(r, &mut out);
            }
            out
        };
        // Blocks: 1 the tree's master, 2 its root, 3 and 4 leaves.
        let mut nodes: Vec<Vec<u8>> = Vec::new();
        let root = if split && records.len() >= 3 {
            let (left, rest) = records.split_at(records.len() / 2);
            let (middle, right) = rest.split_first().unwrap();
            let mut node = Vec::new();
            node.extend_from_slice(&4u32.to_be_bytes());
            node.extend_from_slice(&1u32.to_be_bytes());
            node.extend_from_slice(&3u32.to_be_bytes());
            record(middle, &mut node);
            nodes.push(node);
            nodes.push(leaf(left));
            nodes.push(leaf(right));
            2
        } else {
            nodes.push(leaf(records));
            2
        };
        let mut master = Vec::new();
        for n in [root, u32::from(split), 0, 0, 0x1000] {
            master.extend_from_slice(&u32::to_be_bytes(n));
        }
        // Lay the blocks out from offset 0x100, each in 0x1000 bytes.
        let mut data = vec![0u8; 0x100];
        let mut addresses = Vec::new();
        for block in std::iter::once(&master).chain(&nodes) {
            let offset = u32::try_from(data.len()).unwrap();
            assert!(block.len() <= 0x1000);
            // 0x1000 bytes: two to the twelfth.
            addresses.push(offset | 0xc);
            let mut padded = block.clone();
            padded.resize(0x1000, 0);
            data.extend_from_slice(&padded);
        }
        // The allocator's own block: its addresses (block 0 itself), then
        // the table naming the tree.
        let mut info = Vec::new();
        let all: Vec<u32> = std::iter::once(0).chain(addresses).collect();
        info.extend_from_slice(&u32::try_from(all.len()).unwrap().to_be_bytes());
        info.extend_from_slice(&0u32.to_be_bytes());
        let mut table = all.clone();
        table.resize(256, 0);
        for address in table {
            info.extend_from_slice(&address.to_be_bytes());
        }
        info.extend_from_slice(&1u32.to_be_bytes());
        info.push(4);
        info.extend_from_slice(b"DSDB");
        info.extend_from_slice(&1u32.to_be_bytes());
        let info_offset = u32::try_from(data.len()).unwrap();
        data.extend_from_slice(&info);
        let mut file = Vec::new();
        file.extend_from_slice(&1u32.to_be_bytes());
        file.extend_from_slice(b"Bud1");
        file.extend_from_slice(&info_offset.to_be_bytes());
        file.extend_from_slice(&u32::try_from(info.len()).unwrap().to_be_bytes());
        file.extend_from_slice(&info_offset.to_be_bytes());
        file.extend_from_slice(&data[16..]);
        file
    }

    pub(super) enum Value {
        Text(&'static str),
        Long(u32),
    }

    fn finders() -> Vec<(&'static str, &'static [u8; 4], Value)> {
        vec![
            ("a b.txt", b"Iloc", Value::Long(7)),
            ("a b.txt", b"ptbL", Value::Text("Users/me/Documents/")),
            ("a b.txt", b"ptbN", Value::Text("a b.txt")),
            // Two of one name: Finder renamed the second as it came.
            (
                "l\u{2019}e\u{301}te\u{301} 10.42.13.txt",
                b"ptbL",
                Value::Text("System/Volumes/Data/Users/me/"),
            ),
            (
                "l\u{2019}e\u{301}te\u{301} 10.42.13.txt",
                b"ptbN",
                Value::Text("l\u{2019}été.txt"),
            ),
            // A name alone, its folder not said: no record to put back by.
            ("lone", b"ptbN", Value::Text("lone")),
            // A record that would lead out of its volume.
            ("out", b"ptbL", Value::Text("Users/../../etc/")),
            ("out", b"ptbN", Value::Text("out")),
        ]
    }

    #[test]
    fn finders_records_say_where_its_items_came_from() {
        for split in [false, true] {
            let records = Records::read(&ds_store(&finders(), split));
            let original = |name: &str| records.of(OsStr::new(name))?.original(Path::new("/"));
            assert_eq!(
                original("a b.txt"),
                Some(PathBuf::from("/Users/me/Documents/a b.txt")),
                "split: {split}"
            );
            // The name on the disk in the other form of its accents.
            assert_eq!(
                original("l\u{2019}été 10.42.13.txt"),
                Some(PathBuf::from("/Users/me/l\u{2019}été.txt"))
            );
            assert_eq!(original("lone"), None);
            assert_eq!(original("out"), None);
            assert_eq!(original("never trashed"), None);
            // Another volume's records start at its top.
            assert_eq!(
                records
                    .of(OsStr::new("a b.txt"))
                    .and_then(|r| r.original(Path::new("/Volumes/Stick"))),
                Some(PathBuf::from("/Volumes/Stick/Users/me/Documents/a b.txt"))
            );
        }
    }

    #[test]
    fn what_does_not_read_as_finders_records_says_nothing() {
        let whole = ds_store(&finders(), true);
        // Cut anywhere, it reads as nothing or as what it holds still,
        // never as anything else, and never panics.
        for len in 0..whole.len() {
            let records = Records::read(&whole[..len]);
            assert!(records.0.len() <= 3);
        }
        assert!(Records::read(b"").is_empty());
        assert!(Records::read(b"\0\0\0\x01Bud2").is_empty());
        // A node that leads to itself is no tree.
        let mut looping = whole.clone();
        let root = 0x100 + 0x1000 + 4;
        looping[root..root + 4].copy_from_slice(&2u32.to_be_bytes());
        assert!(Records::read(&looping).is_empty());
        // Changed anywhere, within the tree as in its table, it never
        // panics, nor finds more than it holds.
        for at in 0..whole.len() {
            for byte in [0, 0xff, whole[at] ^ 0x80] {
                let mut changed = whole.clone();
                changed[at] = byte;
                assert!(Records::read(&changed).0.len() <= 3, "at {at:#x}");
            }
        }
    }

    /// Two block numbers naming the same bytes, or bytes overlapping, are
    /// no tree: read again and again, a small file would cost hours.
    #[test]
    fn blocks_naming_the_same_bytes_read_as_nothing() {
        let whole = ds_store(&finders(), true);
        assert_eq!(Records::read(&whole).0.len(), 3);
        // The allocator's addresses, in its own block (offsets count from
        // the fourth byte): block 3 and 4 are the leaves.
        let table =
            4 + usize::try_from(u32::from_be_bytes(whole[8..12].try_into().unwrap())).unwrap() + 8;
        let address = |n: usize| table + 4 * n;
        let mut same = whole.clone();
        let leaf = same[address(3)..address(3) + 4].to_vec();
        same[address(4)..address(4) + 4].copy_from_slice(&leaf);
        assert!(Records::read(&same).is_empty());
        // A leaf in the root's bytes: the same, overlapping.
        let mut within = whole.clone();
        let root = u32::from_be_bytes(whole[address(2)..address(2) + 4].try_into().unwrap());
        within[address(4)..address(4) + 4].copy_from_slice(&((root & !0x1f) | 0x8).to_be_bytes());
        assert!(Records::read(&within).is_empty());
    }

    #[test]
    fn a_mark_says_where_its_item_came_from_while_it_is_the_items() {
        let at = SystemTime::UNIX_EPOCH + Duration::from_hours(500_000);
        let original = PathBuf::from(crate::os_path::from_bytes(
            b"/data/lat\xe9 it's.txt".to_vec(),
        ));
        let value = mark(&original, at);
        assert_eq!(read_mark(&value), Some((original.clone(), at)));
        assert_eq!(read_mark(b"no mark"), None);
        assert_eq!(read_mark(b"12\nrelative/path"), None);
        let home = Folder {
            top: Some(PathBuf::from("/")),
        };
        let records = Records::read(&ds_store(&finders(), false));
        let name = OsStr::new("a b.txt");
        // The mark holds where the item came when it says.
        assert_eq!(
            said(
                name,
                Some(&value[..]),
                Some(at + Duration::from_secs(1)),
                &home,
                &records
            ),
            (Some(original.clone()), Some(at))
        );
        // No date added kept (a volume keeping attributes in `._`
        // files): the mark holds unless Finder's record speaks of the item,
        // which it wrote as it trashed it, after the mark.
        assert_eq!(
            said(
                OsStr::new("unsaid"),
                Some(&value[..]),
                None,
                &home,
                &records
            )
            .0,
            Some(original.clone())
        );
        assert_eq!(
            said(name, Some(&value[..]), None, &home, &records).0,
            Some(PathBuf::from("/Users/me/Documents/a b.txt"))
        );
        // Put there again since, by Finder: its record says it.
        let later = at + Duration::from_secs(3600);
        assert_eq!(
            said(name, Some(&value[..]), Some(later), &home, &records),
            (
                Some(PathBuf::from("/Users/me/Documents/a b.txt")),
                Some(later)
            )
        );
        // iCloud Drive's trash: Finder's records are not read there.
        assert_eq!(
            said(name, None, Some(later), &Folder { top: None }, &records),
            (None, Some(later))
        );

        // The name it had: the mark's while it holds, else the one
        // Finder's records give it where it is not its own.
        let renamed = || Some(OsString::from("finder's.txt"));
        let none = || None;
        let marked = Some(&value[..]);
        let came = |when: SystemTime| move || Some(when);
        assert_eq!(
            said_name(marked, came(at), renamed),
            original.file_name().map(OsStr::to_os_string)
        );
        assert_eq!(said_name(marked, came(later), renamed), renamed());
        assert_eq!(said_name(marked, came(later), none), None);
        assert_eq!(said_name(marked, || None, renamed), renamed());
        assert_eq!(
            said_name(marked, || None, none),
            original.file_name().map(OsStr::to_os_string)
        );
        assert_eq!(said_name(None, || None, renamed), renamed());
        // Of Finder's records, only the names that differ, one name each.
        let renamed = records.renamed();
        assert_eq!(
            renamed.get(
                "l\u{2019}e\u{301}te\u{301} 10.42.13.txt"
                    .nfc()
                    .collect::<String>()
                    .as_str()
            ),
            Some(&"l\u{2019}été.txt".to_owned())
        );
        assert!(!renamed.contains_key("a b.txt"), "its own name");
        assert!(
            !Records::read(&ds_store(
                &[
                    ("a", b"ptbL", Value::Text("Users/")),
                    ("a", b"ptbN", Value::Text("../a"))
                ],
                false
            ))
            .renamed()
            .contains_key("a"),
            "a path is no name"
        );
    }

    /// A plan restoring by path alone finds an item of a Mac's trash by
    /// where Finder's record says it came from; a volume's trash is read
    /// once a step names a path there, and once only.
    #[test]
    fn a_plan_lists_a_macs_trash_by_where_its_items_came_from() {
        let tests = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&tests).unwrap();
        let tmp = tempfile::tempdir_in(tests).unwrap();
        let base = tmp.path();
        let home = base.join("home");
        let trash = home.join(".Trash");
        std::fs::create_dir_all(&trash).unwrap();
        for name in ["a b.txt", "lone", "unsaid", "._a b.txt"] {
            std::fs::write(trash.join(name), b"x").unwrap();
        }
        std::fs::write(trash.join(FINDER_RECORDS), ds_store(&finders(), false)).unwrap();
        let volumes = base.join("Volumes");
        let stick = volumes.join("Stick").join(".Trashes").join("501");
        std::fs::create_dir_all(&stick).unwrap();
        std::fs::write(stick.join("a b.txt"), b"x").unwrap();
        std::fs::write(stick.join(FINDER_RECORDS), ds_store(&finders(), true)).unwrap();

        let (mut listed, items) = Listed::in_home(Some(&home), 501, &volumes);
        // Only what a record says the origin of, by its file in the trash.
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, trash.join("a b.txt").into_os_string());
        assert_eq!(
            items[0].original_path(),
            Path::new("/Users/me/Documents/a b.txt")
        );
        assert!(listed.near(Path::new("/Users/me/x")).is_empty());
        let near = listed.near(&volumes.join("Stick/Users/me/Documents/a b.txt"));
        assert_eq!(near.len(), 1);
        assert_eq!(
            near[0].original_path(),
            volumes.join("Stick/Users/me/Documents/a b.txt")
        );
        assert!(listed.near(&volumes.join("Stick/other")).is_empty());
        // A step naming an item of a trash reads that trash, wherever its
        // volume is mounted, and once.
        assert!(listed.near(&trash.join("a b.txt")).is_empty(), "read");
        let elsewhere = base.join("mounted").join(".Trashes").join("501");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(elsewhere.join("a b.txt"), b"x").unwrap();
        std::fs::write(elsewhere.join(FINDER_RECORDS), ds_store(&finders(), false)).unwrap();
        let near = listed.near(&elsewhere.join("a b.txt"));
        assert_eq!(near.len(), 1);
        assert_eq!(
            near[0].original_path(),
            base.join("mounted/Users/me/Documents/a b.txt")
        );
        assert!(listed.near(&elsewhere.join("other")).is_empty());
    }

    /// A restore that finds nothing says the system refused the trash
    /// where it would be (a Mac's without Full Disk Access), never that
    /// the file is not there: its volume's trash, else the home's.
    #[test]
    fn a_trash_refused_is_told_apart_from_one_without_the_file() {
        use std::os::unix::fs::PermissionsExt as _;
        let (home, volumes) = (Path::new("/Users/me"), Path::new("/Volumes"));
        assert_eq!(
            trash_near(Path::new("/Volumes/Stick/docs/a.txt"), home, 501, volumes),
            Path::new("/Volumes/Stick/.Trashes/501")
        );
        assert_eq!(
            trash_near(Path::new("/Users/me/docs/a.txt"), home, 501, volumes),
            Path::new("/Users/me/.Trash")
        );
        let tests = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&tests).unwrap();
        let tmp = tempfile::tempdir_in(tests).unwrap();
        let trash = tmp.path().join(".Trash");
        assert!(!refused(&trash), "none there: no refusal");
        std::fs::create_dir(&trash).unwrap();
        assert!(!refused(&trash));
        std::fs::set_permissions(&trash, std::fs::Permissions::from_mode(0o000)).unwrap();
        // As the system refuses it to a program it did not allow (root
        // reads it whatever its mode).
        let denied = std::fs::read_dir(&trash).is_err();
        assert_eq!(refused(&trash), denied);
        std::fs::set_permissions(&trash, std::fs::Permissions::from_mode(0o700)).unwrap();
    }

    #[test]
    fn a_macs_trashes_are_known_by_their_folders() {
        let home = Path::new("/Users/me");
        let folder = |dir: &str| folder_in(Path::new(dir), home, 501);
        assert_eq!(
            folder("/Users/me/.Trash"),
            Some(Folder {
                top: Some(PathBuf::from("/"))
            })
        );
        assert_eq!(
            folder("/Volumes/Stick/.Trashes/501"),
            Some(Folder {
                top: Some(PathBuf::from("/Volumes/Stick"))
            })
        );
        assert_eq!(
            folder("/Users/me/Library/Mobile Documents/com~apple~CloudDocs/.Trash"),
            Some(Folder { top: None })
        );
        assert_eq!(folder("/Volumes/Stick/.Trashes/502"), None);
        assert_eq!(folder("/Volumes/Stick/photos/501"), None);
        assert_eq!(folder("/Users/other/.Trash"), None);
        assert!(is_item_name(OsStr::new("a b.txt")));
        assert!(!is_item_name(OsStr::new(".DS_Store")));
        assert!(!is_item_name(OsStr::new("._a b.txt")));
    }
}
