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
//!   Finder's own, never documented: read here, never written nor
//!   removed, and a file that does not read as expected says nothing.
//!   Finder writes a record as it trashes: none speaks of an item that
//!   came after the file was last written (`record_can_be`), nor of one
//!   Skwir read once with none that could (`Unrecorded`): a later
//!   write, for another item, keeps the record of a name whose item went,
//!   which would speak of it.
//!
//! Read from bytes and paths, so tried on every system; the folders are
//! looked for on a Mac alone ([`folder`]). The Trash place reads items
//! through [`read_item`] (`skwir_platform::trash`), and a plan restoring
//! by path alone lists them through [`Listed`].

use std::collections::{HashMap, HashSet};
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
/// trash says (`said_name`); `None` where it says nothing but the
/// item's own name. Reads its mark, its date added, and Finder's records
/// of its trash once for all its items (`finders_names`).
pub fn trashed_name(item: &Path) -> Option<OsString> {
    let mark = crate::fs::xattr::get(item, OsStr::new(MARK)).ok().flatten();
    // When the folder took it: read once, for both that ask.
    let took = std::cell::OnceCell::new();
    let came = || *took.get_or_init(|| added(item));
    said_name(mark.as_deref(), came, |recorded| {
        let finders = finders_names(item, recorded)?;
        // A record of its name speaks of it only where Skwir did not read
        // it before with none that could.
        let unrecorded = finders.named
            && std::fs::symlink_metadata(item).is_ok_and(|meta| {
                UNRECORDED.is_unrecorded(item, &meta, came(), finders.written, SystemTime::now())
            });
        (!unrecorded).then_some(finders)
    })
}

/// What Finder's records of an item's trash say of its name, as
/// [`said_name`] asks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct FindersName {
    /// When they were last written.
    written: Option<SystemTime>,
    /// The name they give it where it is not its own.
    renamed: Option<OsString>,
    /// Whether they say where it came from; asked only where it tells
    /// whether a mark holds, `false` otherwise.
    recorded: bool,
    /// Whether they hold a record of its name at all, which may speak of
    /// it ([`Unrecorded`]).
    named: bool,
}

/// The name an item had where it came from, as [`said`] tells which
/// speaks of it: its `mark`'s while it holds ([`mark_holds`]), else the
/// name Finder's records give it where it is not its own and they can
/// speak of it ([`record_can_be`]). Each asked only when needed: `added`,
/// and the `finders` records (told whether `recorded` is wanted).
fn said_name(
    mark: Option<&[u8]>,
    added: impl FnOnce() -> Option<SystemTime>,
    finders: impl FnOnce(bool) -> Option<FindersName>,
) -> Option<OsString> {
    let Some((original, at)) = mark.and_then(read_mark) else {
        let finders = finders(false)?;
        let renamed = finders.renamed?;
        return record_can_be(added(), finders.written).then_some(renamed);
    };
    let added = added();
    if added.is_some_and(|added| apart(at, added) <= MARK_WITHIN) {
        return original.file_name().map(OsStr::to_os_string);
    }
    let finders = finders(added.is_none()).unwrap_or_default();
    if mark_holds(at, added, finders.written, || finders.recorded) {
        return original.file_name().map(OsStr::to_os_string);
    }
    finders
        .renamed
        .filter(|_| record_can_be(added, finders.written))
}

/// What Finder's records of a trash say of its items' names, as kept.
#[derive(Debug, Default, PartialEq, Eq)]
struct Names {
    /// The names they give items otherwise than the trash, by the items'
    /// names there.
    renamed: HashMap<String, String>,
    /// The names of the items they say an origin of, once asked (an item
    /// of a volume keeping no date added, whose mark's holding it tells);
    /// `None` before: a trash's items are many, and seldom asked.
    recorded: Option<HashSet<String>>,
    /// The names they hold a record of.
    named: HashSet<String>,
}

/// What Finder's records of a trash say, as [`finders_names`] read them:
/// that trash, its records' file as it was read, and the names.
struct Renamed {
    trash: PathBuf,
    as_read: AsRead,
    names: std::sync::Arc<Names>,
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
    /// The names `trash`'s records give its items, kept while its records'
    /// file is `as_read` (and, asked `recorded`, the names they speak of
    /// were read); `None` where they must be read.
    fn find(
        &mut self,
        trash: &Path,
        as_read: AsRead,
        recorded: bool,
    ) -> Option<std::sync::Arc<Names>> {
        let at = self.0.iter().position(|kept| kept.trash == trash)?;
        let kept = self.0.remove(at);
        if kept.as_read != as_read || (recorded && kept.names.recorded.is_none()) {
            return None;
        }
        let names = std::sync::Arc::clone(&kept.names);
        self.0.push(kept);
        Some(names)
    }

    /// Keep `names`, read of `trash`'s records as `as_read`.
    fn keep(&mut self, trash: &Path, as_read: AsRead, names: Names) -> std::sync::Arc<Names> {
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

/// What Finder's records of its trash say of `item`'s name ([`FindersName`],
/// `recorded` asked or not): what a file dragged out of the trash is
/// named. A plan asks it of each of its items, several times: each
/// trash's records are read once while their file is as read ([`Kept`]),
/// and of them only the few names that differ are kept, and those they
/// speak of once asked. Read outside the lock: another trash's answer
/// waits for none. `None` for no Mac's trash, or one without records.
fn finders_names(item: &Path, recorded: bool) -> Option<FindersName> {
    let trash = item.parent()?;
    let folder = folder(trash)?;
    let top = folder.top.as_deref()?;
    let as_read = AsRead::now(trash);
    let kept = RENAMED.lock().find(trash, as_read, recorded);
    let (names, as_read) = if let Some(names) = kept {
        (names, as_read)
    } else {
        let read = Records::of_folder(trash, &folder);
        let names = Names {
            renamed: read.renamed(),
            recorded: recorded.then(|| read.recorded(top)),
            named: read.put.keys().cloned().collect(),
        };
        (
            RENAMED.lock().keep(trash, read.as_read, names),
            read.as_read,
        )
    };
    let name: String = item.file_name()?.to_str()?.nfc().collect();
    Some(FindersName {
        written: as_read.written,
        renamed: names.renamed.get(&name).map(OsString::from),
        recorded: names
            .recorded
            .as_ref()
            .is_some_and(|all| all.contains(&name)),
        named: names.named.contains(&name),
    })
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
    /// Nothing: it goes, another user's file included (the trash is the
    /// user's folder, which they may remove anything from).
    Nothing,
    /// It is the user's, locked (`uchg`, Finder's Locked; `uappnd`): the
    /// flags are cleared as it is deleted ([`unlock`]), once asked.
    Locked,
    /// Only an administrator may remove it: another user's folder, whose
    /// contents the user may not remove, or an item locked by flags the
    /// user may not clear (another user's lock, the system's `schg` or
    /// `sappnd`). Finder removes it, asking for an administrator's
    /// password.
    ForFinder,
}

impl Holding {
    /// What stands in the way of deleting an entry `held` so.
    fn of(held: super::sys::Held) -> Holding {
        use super::sys::Lock;
        match held.lock {
            Some(Lock::Systems) => Holding::ForFinder,
            Some(Lock::Owners) if held.others => Holding::ForFinder,
            Some(Lock::Owners) => Holding::Locked,
            None if held.others && held.folder => Holding::ForFinder,
            None => Holding::Nothing,
        }
    }
}

/// What stands in the way of deleting `item` for good (one stat); nothing
/// off a Mac.
pub fn holding(item: &Path) -> Holding {
    super::sys::held(item).map_or(Holding::Nothing, Holding::of)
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

/// Finder's records of a trash, by each item's name there, and their file
/// as it was read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Records {
    put: HashMap<String, PutBack>,
    as_read: AsRead,
}

/// Finder's records' file of a trash as it was read: its length and when
/// it was last written, which tell whether it changed since; none of
/// either where there is no file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AsRead {
    len: u64,
    written: Option<SystemTime>,
}

impl AsRead {
    fn of(meta: &std::fs::Metadata) -> Self {
        AsRead {
            len: meta.len(),
            written: meta.modified().ok(),
        }
    }

    /// Finder's records' file of the trash `trash` as it is now (one stat):
    /// what [`Records::as_read`] is compared with.
    pub fn now(trash: &Path) -> Self {
        std::fs::metadata(trash.join(FINDER_RECORDS))
            .map(|meta| AsRead::of(&meta))
            .unwrap_or_default()
    }
}

/// The most of Finder's records of a trash read: about a hundred bytes an
/// item, so a million items.
const FINDERS_RECORDS_LIMIT: u64 = 128 << 20;

impl Records {
    /// What Finder's `.DS_Store` of a trash says, read from its `bytes`;
    /// nothing from bytes that do not read as its format does.
    pub fn read(bytes: &[u8]) -> Self {
        Records {
            put: ds_store::put_back(bytes).unwrap_or_default(),
            as_read: AsRead::default(),
        }
    }

    /// Finder's records of the Mac's trash `trash`, where they are read
    /// (`Folder::top`); none where there are none, or they are not as
    /// expected. Their file is looked at as it is read (`as_read`). Reads
    /// the file: a worker's.
    pub fn of_folder(trash: &Path, folder: &Folder) -> Self {
        use std::io::Read;
        if folder.top.is_none() {
            return Records::default();
        }
        let Ok(file) = crate::fs::file::open_regular(&trash.join(FINDER_RECORDS)) else {
            return Records::default();
        };
        let Ok(meta) = file.metadata() else {
            return Records::default();
        };
        let mut bytes = Vec::new();
        // What it says it holds is a hint: a file can grow while it is read.
        let read = file
            .take(FINDERS_RECORDS_LIMIT.saturating_add(1))
            .read_to_end(&mut bytes);
        let as_read = AsRead::of(&meta);
        if read.is_err() || bytes.len() as u64 > FINDERS_RECORDS_LIMIT {
            return Records {
                put: HashMap::new(),
                as_read,
            };
        }
        Records {
            as_read,
            ..Records::read(&bytes)
        }
    }

    /// What they say of the item named `name`, whichever form its accents
    /// are written in.
    pub fn of(&self, name: &OsStr) -> Option<&PutBack> {
        let name: String = name.to_str()?.nfc().collect();
        self.put.get(&name)
    }

    pub fn is_empty(&self) -> bool {
        self.put.is_empty()
    }

    /// Their file as it was read: an item whose origin they said is read
    /// again once it is otherwise ([`AsRead::now`]).
    pub fn as_read(&self) -> AsRead {
        self.as_read
    }

    /// The names they give items otherwise than the trash does, by the
    /// items' names there: one name each, never a path.
    fn renamed(&self) -> HashMap<String, String> {
        self.put
            .iter()
            .filter(|(name, put)| {
                one_name(&put.name) && put.name.nfc().collect::<String>() != **name
            })
            .map(|(name, put)| (name.clone(), put.name.clone()))
            .collect()
    }

    /// The names of the items they say an origin of, on the volume whose
    /// top is `top` ([`PutBack::original`]).
    fn recorded(&self, top: &Path) -> HashSet<String> {
        self.put
            .iter()
            .filter(|(_, put)| put.original(top).is_some())
            .map(|(name, _)| name.clone())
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

/// What a Mac's trash says of one of its items ([`said`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    /// Where it came from; `None` where nothing says.
    pub original: Option<PathBuf>,
    /// When it came: as its mark says, else as the folder took it.
    pub at: Option<SystemTime>,
    /// Where `original` is what Finder's records say, their file as it was
    /// read: what they say of an item may change while it is there.
    pub by_records: Option<AsRead>,
}

/// What a Mac's trash says of its item named `name`: where it came from,
/// Skwir's `mark` where it holds (`mark_holds`), else Finder's `records`
/// where `folder` reads them and they can speak of it
/// (`record_can_be`); and when it came, as its mark says, else as the
/// folder took it (`added`). Never worse than Finder's Put Back, which
/// takes a record of the item's name whatever came since.
pub fn said(
    name: &OsStr,
    mark: Option<&[u8]>,
    added: Option<SystemTime>,
    folder: &Folder,
    records: &Records,
) -> Said {
    said_of(name, mark, added, folder, records, false)
}

/// [`said`], of an item Skwir read before with no record that could
/// speak of it where `unrecorded` ([`Unrecorded`]): none does since.
fn said_of(
    name: &OsStr,
    mark: Option<&[u8]>,
    added: Option<SystemTime>,
    folder: &Folder,
    records: &Records,
    unrecorded: bool,
) -> Said {
    let finders = || {
        if unrecorded || !record_can_be(added, records.as_read.written) {
            return None;
        }
        folder
            .top
            .as_deref()
            .and_then(|top| records.of(name)?.original(top))
    };
    if let Some((original, at)) = mark.and_then(read_mark)
        && mark_holds(at, added, records.as_read.written, || finders().is_some())
    {
        return Said {
            original: Some(original),
            at: Some(at),
            by_records: None,
        };
    }
    let original = finders();
    Said {
        by_records: original.is_some().then_some(records.as_read),
        original,
        at: added,
    }
}

/// How long before an item came to a trash Finder's records there may have
/// been written last and still speak of it: Finder writes its record as it
/// trashes, and a volume may keep either time to the second.
pub const RECORD_WITHIN: Duration = Duration::from_secs(2);

/// Whether Skwir's mark of time `at` speaks of its item rather than
/// Finder's records of its trash (ADR-165): where the folder keeps when it
/// added the item, by that (`added`: the mark is written as it came);
/// else by when the records were last written (`written`). A mark newer
/// than them holds; records written since may speak of the item put
/// there again by Finder, and do where they speak of its name
/// (`recorded`, asked only then). Where nothing tells, the records, as
/// Finder's Put Back takes them.
fn mark_holds(
    at: SystemTime,
    added: Option<SystemTime>,
    written: Option<SystemTime>,
    recorded: impl FnOnce() -> bool,
) -> bool {
    match (added, written) {
        (Some(added), _) => apart(at, added) <= MARK_WITHIN,
        (None, Some(written)) if written < at => true,
        (None, _) => !recorded(),
    }
}

/// Whether Finder's records of a trash, last written at `written`, can
/// speak of an item the folder added at `added`: Finder writes its record
/// as it trashes, so none speaks of an item that came after
/// ([`RECORD_WITHIN`] allowed). Where either is not known, they can, as
/// Finder's Put Back takes them.
fn record_can_be(added: Option<SystemTime>, written: Option<SystemTime>) -> bool {
    match (added, written) {
        (Some(added), Some(written)) => written
            .checked_add(RECORD_WITHIN)
            .is_none_or(|written| added <= written),
        _ => true,
    }
}

/// What a Mac's trash says of its item `file`, in a trash read as
/// `folder` whose Finder's records are `records` (read once for all its
/// items): where it came from, if anything says, and when it came
/// ([`said`]). `None` for Finder's records themselves, a volume's
/// attribute file, or what is gone. Reads the item (its mark, its date
/// added): a worker's.
pub fn read_item(file: &Path, folder: &Folder, records: &Records) -> Option<Said> {
    let name = file.file_name()?;
    if !is_item_name(name) {
        return None;
    }
    let meta = std::fs::symlink_metadata(file).ok()?;
    let mark = crate::fs::xattr::get(file, OsStr::new(MARK)).ok().flatten();
    let added = added(file);
    // A record of its name speaks of it only where Skwir did not read it
    // before with none that could.
    let unrecorded = records.of(name).is_some()
        && UNRECORDED.is_unrecorded(
            file,
            &meta,
            added,
            records.as_read.written,
            SystemTime::now(),
        );
    Some(said_of(
        name,
        mark.as_deref(),
        added,
        folder,
        records,
        unrecorded,
    ))
}

/// How long an item must have been in its trash before the silence of
/// Finder's records on it is taken as final (`Unrecorded`): Finder
/// may write its `.DS_Store` a while after it trashes, so an item younger
/// than this that no record can speak of yet may still get Finder's own
/// (30 s, the user's choice, 2026-12-14). Such an item read younger is
/// decided once this old, by whether Finder wrote its file since the item
/// came (`Unrecorded::decide`): never by the next read, which may follow
/// Finder's next write, for another item, that lets a record of a name
/// whose item went speak of it. An item Finder trashed and wrote of
/// later still is taken as unrecorded: its origin is then not known, as
/// for any item without a record; a write of Finder's within it, for
/// whatever item, is taken as its own.
pub const RECORD_LAG: Duration = Duration::from_secs(30);

/// Keep what Skwir reads of the Mac's trashes with no record that could
/// speak of it (`Unrecorded`) in `slot`, a namespace of the app's
/// cache, the items read too young to tell decided until `lifetime` is
/// cancelled: set as the app starts (`App::new`), each ephemeral app's in
/// its own; in memory alone before.
pub fn remember_in(slot: crate::cache::CacheSlot, lifetime: crate::cancel::CancelToken) {
    UNRECORDED.keep_in(slot, lifetime);
}

/// The items of each trash Skwir read with no record of Finder's that
/// could speak of them: none does since, whatever Finder writes later
/// (ADR-165, amended 2026-12-14, the user's choice). Finder's record of a
/// name stays once its item went (deleted for good, by Skwir or another
/// program; dragged out), and once Finder writes its file again, for
/// another item, it would speak by its time of an item of that name the
/// trash took before. An item is one only where a record of its name is
/// there: Finder records an item under a name no other item holds, so
/// none of an item's name comes while it is there.
///
/// Kept in the app's cache ([`remember_in`]), a line an item in a file a
/// trash, read once a run, which lets go then of what is no longer there;
/// in memory alone with no cache (a test, a tool). Deleting the cache
/// forgets them: a record of their names may then speak of them, as it
/// does for Finder's Put Back. Not told either: an item Skwir first reads
/// after Finder wrote its records again since it came, one read in the
/// 30 s before Skwir ended, and one on a volume that keeps no date added
/// (FAT, exFAT), which nothing tells apart from another of its name.
struct Unrecorded {
    slot: parking_lot::Mutex<Option<crate::cache::CacheSlot>>,
    trashes: parking_lot::Mutex<HashMap<PathBuf, HashSet<Seen>>>,
    /// The items read too young to tell ([`RECORD_LAG`]), decided once
    /// old enough ([`Unrecorded::decide`]).
    young: parking_lot::Mutex<HashSet<Seen>>,
    /// What decides them as each comes of age, on a thread of its own
    /// ([`decide_later`]): [`UNRECORDED`]'s; none for a test's own,
    /// decided by hand.
    decider: Option<fn()>,
    /// Whether that thread runs.
    deciding: std::sync::atomic::AtomicBool,
    /// When it decides next, and what wakes it sooner: an item read
    /// meanwhile that is due before then.
    waiting: parking_lot::Mutex<Option<(SystemTime, crate::cancel::CancelToken)>>,
    /// What ends that thread: the app's lifetime ([`remember_in`]).
    lifetime: parking_lot::Mutex<crate::cancel::CancelToken>,
}

static UNRECORDED: std::sync::LazyLock<Unrecorded> = std::sync::LazyLock::new(|| Unrecorded {
    decider: Some(|| decide_later(&UNRECORDED)),
    ..Unrecorded::new(None)
});

/// Decide `store`'s items read too young as each comes of age, on a
/// thread of its own while some wait (a shared worker would wait 30 s):
/// it waits through `scheduler::wait_releasing` until the next is due,
/// woken sooner by an item read meanwhile that is due before then, and
/// ends once none waits, or with the app. It waits by the time that
/// passes as the system counts it, which stops while a Mac sleeps: an
/// item due then is decided once it wakes, as late as what was left of
/// the wait.
fn decide_later(store: &'static Unrecorded) {
    use std::sync::atomic::Ordering;
    if store.deciding.swap(true, Ordering::AcqRel) {
        return;
    }
    let lifetime = store.lifetime.lock().clone();
    let started = std::thread::Builder::new()
        .name("skwir-mac-trash".to_owned())
        .spawn(move || {
            loop {
                while let Some((until, wake)) = store.next_wait(SystemTime::now(), &lifetime) {
                    let wait = until.duration_since(SystemTime::now()).unwrap_or_default();
                    if crate::scheduler::wait_releasing(&wake, wait) && lifetime.is_cancelled() {
                        *store.waiting.lock() = None;
                        store.deciding.store(false, Ordering::Release);
                        return;
                    }
                }
                store.deciding.store(false, Ordering::Release);
                // An item read too young as it ended started no other.
                if store.young.lock().is_empty() || store.deciding.swap(true, Ordering::AcqRel) {
                    return;
                }
            }
        });
    if started.is_err() {
        store.deciding.store(false, Ordering::Release);
    }
}

/// An item of a trash as Skwir read it: the trash, its name there (in one
/// form of its accents), its file and when the trash took it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
struct Seen {
    /// Its trash, whose file keeps it.
    #[serde(skip)]
    trash: PathBuf,
    name: String,
    /// `FileId::kept_as`.
    file: Vec<u8>,
    /// Since the epoch.
    added: Duration,
}

impl Seen {
    /// The item `item` of its trash, `meta` its own (not followed), that
    /// came `added`; `None` where that or its file is not known.
    fn of(item: &Path, meta: &std::fs::Metadata, added: Option<SystemTime>) -> Option<Seen> {
        Some(Seen {
            trash: item.parent()?.to_path_buf(),
            name: item.file_name()?.to_str()?.nfc().collect(),
            file: crate::fs::stat::identity(item, meta)?.kept_as(item),
            added: added?.duration_since(SystemTime::UNIX_EPOCH).ok()?,
        })
    }

    /// When its trash took it.
    fn came(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + self.added
    }

    /// When it is old enough to decide, read younger ([`RECORD_LAG`]).
    fn due(&self) -> SystemTime {
        self.came() + RECORD_LAG
    }

    /// Whether the item it is is still in its trash: of that name, the
    /// same file. Stats it.
    fn still_there(&self) -> bool {
        let item = self.trash.join(&self.name);
        std::fs::symlink_metadata(&item).is_ok_and(|meta| {
            crate::fs::stat::identity(&item, &meta).is_some_and(|id| id.kept_as(&item) == self.file)
        })
    }
}

impl Unrecorded {
    fn new(slot: Option<crate::cache::CacheSlot>) -> Self {
        Unrecorded {
            slot: parking_lot::Mutex::new(slot),
            trashes: parking_lot::Mutex::default(),
            young: parking_lot::Mutex::default(),
            decider: None,
            deciding: std::sync::atomic::AtomicBool::new(false),
            waiting: parking_lot::Mutex::default(),
            lifetime: parking_lot::Mutex::default(),
        }
    }

    /// Keep them in `slot`, the trashes' lists read from it again, and
    /// decide the young until `lifetime` is cancelled.
    fn keep_in(&self, slot: crate::cache::CacheSlot, lifetime: crate::cancel::CancelToken) {
        *self.slot.lock() = Some(slot);
        *self.lifetime.lock() = lifetime;
        self.trashes.lock().clear();
    }

    /// Whether no record of Finder's speaks of the item `item` of a trash
    /// (`meta` its own, not followed; `added` when the trash took it),
    /// read `now`, a record of whose name their file last written
    /// `written` holds: it was read so before, or is now, there
    /// [`RECORD_LAG`] at least, the file written before it came
    /// ([`record_can_be`]); remembered then. Younger, it is decided once
    /// old enough ([`Unrecorded::decide`]). Reads its trash's list once a
    /// run: a worker's.
    fn is_unrecorded(
        &self,
        item: &Path,
        meta: &std::fs::Metadata,
        added: Option<SystemTime>,
        written: Option<SystemTime>,
        now: SystemTime,
    ) -> bool {
        let Some(seen) = Seen::of(item, meta, added) else {
            return false;
        };
        self.load(&seen.trash);
        if self
            .trashes
            .lock()
            .get(&seen.trash)
            .is_some_and(|seen_there| seen_there.contains(&seen))
        {
            return true;
        }
        if record_can_be(added, written) {
            return false;
        }
        if now
            .duration_since(seen.came())
            .is_ok_and(|age| age >= RECORD_LAG)
        {
            self.remember(&seen);
            return true;
        }
        // Too young to tell: decided once old enough, whatever Finder
        // writes meanwhile or after; a wait past then is woken.
        let due = seen.due();
        self.young.lock().insert(seen);
        if let Some((until, wake)) = &*self.waiting.lock()
            && due < *until
        {
            wake.cancel();
        }
        if let Some(decide) = self.decider {
            decide();
        }
        false
    }

    /// Decide what is due by `now` ([`Unrecorded::decide`]), then when the
    /// next is due and what wakes the wait for it sooner (a child of
    /// `lifetime`), kept for an item read meanwhile that is due before
    /// then; `None` once none waits.
    fn next_wait(
        &self,
        now: SystemTime,
        lifetime: &crate::cancel::CancelToken,
    ) -> Option<(SystemTime, crate::cancel::CancelToken)> {
        self.decide(now);
        let mut waiting = self.waiting.lock();
        // Under the wait's lock: an item read from here on finds it, one
        // read before is among these.
        let next = self.young.lock().iter().map(Seen::due).min();
        *waiting = next.map(|until| (until, lifetime.child()));
        waiting.clone()
    }

    /// Decide the items read too young that are old enough by `now`
    /// ([`RECORD_LAG`]): one still there whose trash's records' file was
    /// not written since it came is remembered, as Finder, had it trashed
    /// it, would have written its record by then. When the next is due,
    /// if any. Stats each and its trash's records' file.
    fn decide(&self, now: SystemTime) -> Option<SystemTime> {
        let due: Vec<Seen> = self
            .young
            .lock()
            .extract_if(|seen| seen.due() <= now)
            .collect();
        for seen in due {
            if !record_can_be(Some(seen.came()), AsRead::now(&seen.trash).written)
                && seen.still_there()
            {
                self.remember(&seen);
            }
        }
        self.young.lock().iter().map(Seen::due).min()
    }

    /// Remember `seen`: a line added to its trash's file.
    fn remember(&self, seen: &Seen) {
        let new = self
            .trashes
            .lock()
            .entry(seen.trash.clone())
            .or_default()
            .insert(seen.clone());
        let slot = self.slot.lock().clone();
        if new
            && let Some(slot) = slot
            && let Err(error) = add_line(&slot, seen)
        {
            tracing::debug!(%error, "an item of a trash read with no record was not kept");
        }
    }

    /// Read the list of `trash` from the cache, once a run: outside the
    /// locks, as it stats each item kept.
    fn load(&self, trash: &Path) {
        if self.trashes.lock().contains_key(trash) {
            return;
        }
        let slot = self.slot.lock().clone();
        let kept = slot.map(|slot| read_kept(&slot, trash)).unwrap_or_default();
        self.trashes
            .lock()
            .entry(trash.to_path_buf())
            .or_default()
            .extend(kept);
    }
}

/// The file in `slot` that keeps `trash`'s list, named by its path.
fn kept_file(slot: &crate::cache::CacheSlot, trash: &Path) -> PathBuf {
    slot.folder(
        blake3::hash(trash.as_os_str().as_encoded_bytes())
            .to_hex()
            .as_str(),
    )
}

/// The items of `trash` still there that `slot` keeps ([`Unrecorded`]):
/// the file written again without the others where some went (or a line
/// does not read, cut short or written twice).
fn read_kept(slot: &crate::cache::CacheSlot, trash: &Path) -> HashSet<Seen> {
    let path = kept_file(slot, trash);
    let Ok(bytes) = std::fs::read(&path) else {
        return HashSet::new();
    };
    let lines: Vec<&[u8]> = bytes
        .split(|&byte| byte == b'\n')
        .filter(|line| !line.is_empty())
        .collect();
    let kept: HashSet<Seen> = lines
        .iter()
        .filter_map(|line| serde_json::from_slice::<Seen>(line).ok())
        .map(|seen| Seen {
            trash: trash.to_path_buf(),
            ..seen
        })
        .filter(Seen::still_there)
        .collect();
    if kept.len() < lines.len()
        && let Err(error) = write_kept(&path, &kept)
    {
        tracing::debug!(%error, "a trash's items read with no record were not written again");
    }
    kept
}

/// Write `kept`, a line an item, in place of `path`'s.
fn write_kept(path: &Path, kept: &HashSet<Seen>) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut file = tempfile::Builder::new()
        .prefix(".tmp-")
        .tempfile_in(path.parent().unwrap_or(Path::new(".")))?;
    for seen in kept {
        serde_json::to_writer(&mut file, seen)?;
        file.write_all(b"\n")?;
    }
    crate::fs::file::take_place(file, path)
}

/// Add `seen` to its trash's file in `slot`, a line written at once.
fn add_line(slot: &crate::cache::CacheSlot, seen: &Seen) -> std::io::Result<()> {
    use std::io::Write as _;
    let path = kept_file(slot, &seen.trash);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut line = serde_json::to_vec(seen)?;
    line.push(b'\n');
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?
        .write_all(&line)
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
    read: HashSet<PathBuf>,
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
            read: HashSet::new(),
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
            let Said { original, at, .. } = read_item(&file, folder, &records)?;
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
        let names = |kept: &mut Kept, trash: &str, as_read: AsRead, recorded: bool| {
            let trash = Path::new(trash);
            if let Some(names) = kept.find(trash, as_read, recorded) {
                return names;
            }
            reads.set(reads.get() + 1);
            let read = Names {
                renamed: HashMap::from([("a 2.txt".to_owned(), trash.display().to_string())]),
                recorded: recorded.then(|| HashSet::from(["a 2.txt".to_owned()])),
                named: HashSet::from(["a 2.txt".to_owned()]),
            };
            kept.keep(trash, as_read, read)
        };
        let (home, stick) = ("/Users/me/.Trash", "/Volumes/stick/.Trashes/501");
        let as_read = AsRead {
            len: 64,
            written: Some(SystemTime::UNIX_EPOCH),
        };
        for _ in 0..1000 {
            assert_eq!(
                names(&mut kept, home, as_read, false).renamed["a 2.txt"],
                home
            );
            assert_eq!(
                names(&mut kept, stick, as_read, false).renamed["a 2.txt"],
                stick
            );
        }
        assert_eq!(reads.get(), 2, "each read once");
        // The names they speak of asked (a volume keeping no date added):
        // read once more, then kept, and kept for what asks less.
        for _ in 0..1000 {
            assert!(names(&mut kept, stick, as_read, true).recorded.is_some());
            assert!(names(&mut kept, stick, as_read, false).recorded.is_some());
        }
        assert_eq!(reads.get(), 3);
        // Its file changed: read again.
        names(&mut kept, home, AsRead { len: 65, ..as_read }, false);
        assert_eq!(reads.get(), 4);
        // Eight more trashes asked: the stick's, asked longest ago, goes.
        for n in 0..RENAMED_KEPT {
            names(
                &mut kept,
                &format!("/Volumes/{n}/.Trashes/501"),
                as_read,
                false,
            );
        }
        assert_eq!(kept.0.len(), RENAMED_KEPT);
        let before = reads.get();
        names(&mut kept, stick, as_read, false);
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
            assert!(records.put.len() <= 3);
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
                assert!(Records::read(&changed).put.len() <= 3, "at {at:#x}");
            }
        }
    }

    /// Two block numbers naming the same bytes, or bytes overlapping, are
    /// no tree: read again and again, a small file would cost hours.
    #[test]
    fn blocks_naming_the_same_bytes_read_as_nothing() {
        let whole = ds_store(&finders(), true);
        assert_eq!(Records::read(&whole).put.len(), 3);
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
        // Records whose file's time is not known: they can speak of any.
        let records = Records::read(&ds_store(&finders(), false));
        let name = OsStr::new("a b.txt");
        let finders_says = Some(PathBuf::from("/Users/me/Documents/a b.txt"));
        let said = |name: &OsStr,
                    mark: Option<&[u8]>,
                    added: Option<SystemTime>,
                    folder: &Folder,
                    records: &Records| {
            let said = said(name, mark, added, folder, records);
            (said.original, said.at)
        };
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
        // files), and no time of the records': the mark holds unless
        // Finder's record speaks of the item, as Put Back takes it.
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
            finders_says
        );
        // Put there again since, by Finder: its record says it.
        let later = at + Duration::from_secs(3600);
        assert_eq!(
            said(name, Some(&value[..]), Some(later), &home, &records),
            (finders_says.clone(), Some(later))
        );
        // iCloud Drive's trash: Finder's records are not read there.
        assert_eq!(
            said(name, None, Some(later), &Folder { top: None }, &records),
            (None, Some(later))
        );

        // The name it had: the mark's while it holds, else the one
        // Finder's records give it where it is not its own.
        let renamed = |_| {
            Some(FindersName {
                renamed: Some(OsString::from("finder's.txt")),
                recorded: true,
                ..FindersName::default()
            })
        };
        let none = |_| None;
        let marked = Some(&value[..]);
        let came = |when: SystemTime| move || Some(when);
        let finders_name = Some(OsString::from("finder's.txt"));
        let marks_name = original.file_name().map(OsStr::to_os_string);
        assert_eq!(said_name(marked, came(at), renamed), marks_name);
        assert_eq!(said_name(marked, came(later), renamed), finders_name);
        assert_eq!(said_name(marked, came(later), none), None);
        assert_eq!(said_name(marked, || None, renamed), finders_name);
        assert_eq!(said_name(marked, || None, none), marks_name);
        assert_eq!(said_name(None, || None, renamed), finders_name);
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

    /// The deciding thread decides an item read too young once it comes of
    /// age, woken by one read later that is due before the item it waits
    /// for, and ends with the app.
    #[test]
    fn the_decider_wakes_for_an_item_due_sooner() {
        use std::sync::atomic::Ordering;
        static STORE: std::sync::LazyLock<Unrecorded> = std::sync::LazyLock::new(|| Unrecorded {
            decider: Some(|| decide_later(&STORE)),
            ..Unrecorded::new(None)
        });
        let secs = Duration::from_secs;
        let tests = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&tests).unwrap();
        let tmp = tempfile::tempdir_in(tests).unwrap();
        let trash = tmp.path().join(".Trash");
        std::fs::create_dir_all(&trash).unwrap();
        let [x, y] = ["x.txt", "y.txt"].map(|name| {
            let item = trash.join(name);
            std::fs::write(&item, "").unwrap();
            item
        });
        let now = SystemTime::now();
        let written = now - secs(3600);
        let finders = trash.join(FINDER_RECORDS);
        std::fs::write(&finders, "").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&finders)
            .unwrap()
            .set_modified(written)
            .unwrap();
        let lifetime = crate::cancel::CancelToken::new();
        let slot = crate::cache::Cache::new(tmp.path().join("cache")).namespace("mac-trash");
        STORE.keep_in(slot, lifetime.clone());
        let is = |item: &Path, added: SystemTime| {
            let meta = std::fs::symlink_metadata(item).unwrap();
            STORE.is_unrecorded(item, &meta, Some(added), Some(written), now)
        };
        let remembered = |name: &str| {
            STORE
                .trashes
                .lock()
                .get(&trash)
                .is_some_and(|seen| seen.iter().any(|seen| seen.name == name))
        };

        // Y came 5 s ago: due in 25 s, which the thread waits for.
        assert!(!is(&y, now - secs(5)));
        // X, read after, came 29 s ago: due in a second, it wakes the wait.
        assert!(!is(&x, now - RECORD_LAG + secs(1)));
        let deadline = std::time::Instant::now() + secs(10);
        while !remembered("x.txt") {
            assert!(std::time::Instant::now() < deadline, "x.txt decided late");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!remembered("y.txt"), "y.txt not of age yet");

        // The app ending ends it.
        lifetime.cancel();
        while STORE.deciding.load(Ordering::Acquire) {
            assert!(std::time::Instant::now() < deadline, "the thread ended");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// An item read too young to tell is decided once old enough
    /// ([`RECORD_LAG`]), by whether Finder wrote its records' file since it
    /// came, never by the next read: not written, it is remembered, and a
    /// later write of Finder's, for another item, gives it no record;
    /// written, the record is Finder's own. One gone meanwhile is let go.
    #[test]
    fn an_item_read_too_young_is_decided_once_old_enough() {
        let secs = Duration::from_secs;
        let tests = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&tests).unwrap();
        let tmp = tempfile::tempdir_in(tests).unwrap();
        let trash = tmp.path().join(".Trash");
        std::fs::create_dir_all(&trash).unwrap();
        let [a, b, c] = ["a b.txt", "b.txt", "c.txt"].map(|name| {
            let item = trash.join(name);
            std::fs::write(&item, "").unwrap();
            item
        });
        let finders = trash.join(FINDER_RECORDS);
        std::fs::write(&finders, "").unwrap();
        let wrote = |at: SystemTime| {
            std::fs::File::options()
                .write(true)
                .open(&finders)
                .unwrap()
                .set_modified(at)
                .unwrap();
        };
        let slot = crate::cache::Cache::new(tmp.path().join("cache")).namespace("mac-trash");
        let store = Unrecorded::new(Some(slot.clone()));
        let is = |item: &Path, added: SystemTime, written: SystemTime, now: SystemTime| {
            let meta = std::fs::symlink_metadata(item).unwrap();
            store.is_unrecorded(item, &meta, Some(added), Some(written), now)
        };
        let lines = || {
            std::fs::read(kept_file(&slot, &trash))
                .unwrap_or_default()
                .split(|&byte| byte == b'\n')
                .filter(|line| !line.is_empty())
                .count()
        };

        // Read a second after it came, Finder's file written before.
        let written = SystemTime::UNIX_EPOCH + Duration::from_hours(500_000);
        wrote(written);
        let came = written + secs(60);
        assert!(!is(&a, came, written, came + secs(1)), "too young to tell");
        assert_eq!(store.decide(came + secs(10)), Some(came + RECORD_LAG));
        assert_eq!(lines(), 0);
        // Of age, Finder having written nothing since: remembered.
        assert_eq!(store.decide(came + RECORD_LAG), None);
        assert_eq!(lines(), 1);
        // Finder writes later, for another item: the record of its name,
        // which by time alone could speak of it, does not.
        let later = came + secs(60);
        wrote(later);
        assert!(is(&a, came, later, later + secs(1)));

        // Read young, Finder writing within the 30 s: its own record.
        let b_came = later + secs(5);
        assert!(!is(&b, b_came, later, b_came + secs(1)));
        let finder_wrote = b_came + secs(10);
        wrote(finder_wrote);
        assert_eq!(store.decide(b_came + RECORD_LAG), None);
        assert!(!is(&b, b_came, finder_wrote, b_came + RECORD_LAG + secs(1)));
        // Gone before it came of age: let go of.
        let c_came = finder_wrote + secs(5);
        assert!(!is(&c, c_came, finder_wrote, c_came + secs(1)));
        std::fs::remove_file(&c).unwrap();
        assert_eq!(store.decide(c_came + RECORD_LAG), None);
        assert_eq!(lines(), 1);
    }

    /// An item Skwir read with no record that could speak of it (Finder's
    /// file written before it came), there [`RECORD_LAG`] at least, has
    /// none since, whatever Finder writes later: its record of the name
    /// then speaks of an item that went. Younger, it may yet get Finder's
    /// own, and is read again next time. Kept in the cache for the next
    /// run, by trash, name, file and arrival; let go of once gone.
    #[test]
    fn an_item_read_without_a_record_never_gains_one() {
        let secs = Duration::from_secs;
        let tests = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&tests).unwrap();
        let tmp = tempfile::tempdir_in(tests).unwrap();
        let trash = tmp.path().join(".Trash");
        std::fs::create_dir_all(&trash).unwrap();
        let item = trash.join("a b.txt");
        std::fs::write(&item, "").unwrap();
        let meta = std::fs::symlink_metadata(&item).unwrap();
        let slot = crate::cache::Cache::new(tmp.path().join("cache")).namespace("mac-trash");
        let store = Unrecorded::new(Some(slot.clone()));

        let written = SystemTime::UNIX_EPOCH + Duration::from_hours(500_000);
        let came = written + secs(60);
        let read = came + RECORD_LAG;
        let is = |store: &Unrecorded, added, written, now| {
            store.is_unrecorded(&item, &meta, added, written, now)
        };
        // Finder may still write its record; or wrote since it came; or
        // nothing tells.
        assert!(!is(&store, Some(came), Some(written), read - secs(1)));
        assert!(!is(&store, Some(came), Some(came), read));
        assert!(!is(&store, None, Some(written), read));
        assert!(!is(&store, Some(came), None, read));
        assert!(!is(
            &store,
            Some(came),
            Some(came + secs(600)),
            read + secs(600)
        ));
        // There long enough, the file written before it came: none
        // speaks of it, and once Finder writes again, for another item,
        // none still.
        assert!(is(&store, Some(came), Some(written), read));
        assert!(is(
            &store,
            Some(came),
            Some(came + secs(600)),
            read + secs(600)
        ));

        // So read, Finder's record of its name says nothing of it.
        let home = Folder {
            top: Some(PathBuf::from("/")),
        };
        let mut records = Records::read(&ds_store(&finders(), false));
        records.as_read = AsRead {
            len: 1,
            written: Some(came + secs(600)),
        };
        let name = OsStr::new("a b.txt");
        assert_eq!(
            said_of(name, None, Some(came), &home, &records, false).original,
            Some(PathBuf::from("/Users/me/Documents/a b.txt"))
        );
        assert_eq!(
            said_of(name, None, Some(came), &home, &records, true),
            Said {
                original: None,
                at: Some(came),
                by_records: None,
            }
        );

        // The next run reads it from the cache; another arrival of the
        // name is another item.
        let next = Unrecorded::new(Some(slot.clone()));
        assert!(is(
            &next,
            Some(came),
            Some(came + secs(600)),
            read + secs(600)
        ));
        assert!(!is(
            &next,
            Some(came + secs(1)),
            Some(came + secs(600)),
            read + secs(600)
        ));

        // Gone, it is let go of as the next run reads the list.
        let other = trash.join("other");
        std::fs::write(&other, "").unwrap();
        let other_meta = std::fs::symlink_metadata(&other).unwrap();
        assert!(next.is_unrecorded(&other, &other_meta, Some(came), Some(written), read));
        std::fs::remove_file(&item).unwrap();
        let lines = || {
            std::fs::read(kept_file(&slot, &trash))
                .unwrap()
                .split(|&byte| byte == b'\n')
                .filter(|line| !line.is_empty())
                .count()
        };
        assert_eq!(lines(), 2);
        let after = Unrecorded::new(Some(slot.clone()));
        assert!(after.is_unrecorded(
            &other,
            &other_meta,
            Some(came),
            Some(came + secs(600)),
            read + secs(600)
        ));
        assert_eq!(lines(), 1);
    }

    /// Finder writes its record of an item as it trashes it: its records
    /// speak of no item that came to the trash after they were last
    /// written (a moment allowed), whatever they say of its name. Where no
    /// date added is kept, a mark newer than them holds, and records
    /// written since speak of the item where they speak of its name (put
    /// there again by Finder). Nothing worse than Finder's Put Back, which
    /// takes the record whatever came since.
    #[test]
    fn finders_records_speak_only_of_what_came_before_they_were_written() {
        let written = SystemTime::UNIX_EPOCH + Duration::from_hours(500_000);
        let home = Folder {
            top: Some(PathBuf::from("/")),
        };
        let mut records = Records::read(&ds_store(&finders(), false));
        records.as_read = AsRead {
            len: 1,
            written: Some(written),
        };
        let name = OsStr::new("a b.txt");
        let finders_says = Some(PathBuf::from("/Users/me/Documents/a b.txt"));
        let original = PathBuf::from("/data/a b.txt");
        let secs = Duration::from_secs;

        // No mark: the record speaks of what came before it was written,
        // or a moment after, and is read again once its file changes.
        for came in [written - secs(3600), written, written + RECORD_WITHIN] {
            let said = said(name, None, Some(came), &home, &records);
            assert_eq!(said.original, finders_says);
            assert_eq!(said.by_records, Some(records.as_read));
        }
        let after = written + RECORD_WITHIN + secs(1);
        assert_eq!(
            said(name, None, Some(after), &home, &records),
            Said {
                original: None,
                at: Some(after),
                by_records: None,
            },
            "came after Finder last wrote: another item of the name"
        );
        // A mark that no longer holds (put there again since): the record
        // where it can speak of the item, else nothing.
        let stale_mark = mark(&original, written - secs(7200));
        let stale = Some(&stale_mark[..]);
        assert_eq!(
            said(name, stale, Some(written - secs(60)), &home, &records).original,
            finders_says
        );
        assert_eq!(
            said(name, stale, Some(after), &home, &records).original,
            None
        );

        // No date added: Skwir's mark newer than the records holds, whatever
        // they say of the name; records written since speak of it.
        let newer = mark(&original, written + secs(1));
        assert_eq!(
            said(name, Some(&newer[..]), None, &home, &records),
            Said {
                original: Some(original.clone()),
                at: Some(written + secs(1)),
                by_records: None,
            }
        );
        let older = mark(&original, written - secs(1));
        assert_eq!(
            said(name, Some(&older[..]), None, &home, &records).original,
            finders_says
        );
        assert_eq!(
            said(
                OsStr::new("unsaid"),
                Some(&older[..]),
                None,
                &home,
                &records
            )
            .original,
            Some(original.clone()),
            "they speak not of its name"
        );
        // Nothing tells: neither the date added nor a mark.
        assert_eq!(
            said(name, None, None, &home, &records).original,
            finders_says
        );

        // The name dragged out of the trash, alike.
        let finders = |recorded: bool| {
            move |asked: bool| {
                Some(FindersName {
                    written: Some(written),
                    renamed: recorded.then(|| OsString::from("finder's.txt")),
                    recorded: asked && recorded,
                    named: recorded,
                })
            }
        };
        let finders_name = Some(OsString::from("finder's.txt"));
        let marks_name = Some(OsString::from("a b.txt"));
        let came = |when: SystemTime| move || Some(when);
        assert_eq!(said_name(None, came(written), finders(true)), finders_name);
        assert_eq!(said_name(None, came(after), finders(true)), None);
        assert_eq!(said_name(None, || None, finders(true)), finders_name);
        assert_eq!(
            said_name(Some(&newer[..]), || None, finders(true)),
            marks_name
        );
        assert_eq!(
            said_name(Some(&older[..]), || None, finders(true)),
            finders_name
        );
        assert_eq!(
            said_name(Some(&older[..]), || None, finders(false)),
            marks_name
        );
        assert_eq!(
            said_name(stale, came(after), finders(true)),
            None,
            "its mark no longer holds, the record speaks not of it"
        );
        // Its own name in the records, newer than the mark: its own.
        let own = |asked: bool| {
            Some(FindersName {
                written: Some(written),
                renamed: None,
                recorded: asked,
                named: true,
            })
        };
        assert_eq!(said_name(Some(&older[..]), || None, own), None);
    }

    /// Emptying a Mac's trash leaves for Finder only what an administrator
    /// alone may remove: another user's folder, and what is locked by flags
    /// the user may not clear. Another user's file goes (the trash is the
    /// user's folder); the user's own locked item is unlocked as it goes.
    #[test]
    fn only_what_an_administrator_may_remove_is_left_for_finder() {
        use super::super::sys::{Held, Lock};
        let held = |others, folder, lock| {
            Holding::of(Held {
                others,
                folder,
                lock,
            })
        };
        for folder in [false, true] {
            assert_eq!(held(false, folder, None), Holding::Nothing);
            assert_eq!(held(false, folder, Some(Lock::Owners)), Holding::Locked);
            assert_eq!(held(false, folder, Some(Lock::Systems)), Holding::ForFinder);
            assert_eq!(held(true, folder, Some(Lock::Owners)), Holding::ForFinder);
            assert_eq!(held(true, folder, Some(Lock::Systems)), Holding::ForFinder);
        }
        assert_eq!(held(true, false, None), Holding::Nothing, "root's file");
        assert_eq!(held(true, true, None), Holding::ForFinder, "root's folder");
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
