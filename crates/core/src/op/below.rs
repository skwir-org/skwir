//! What is below a folder a reviewed plan deletes for good (ADR-095,
//! amended 2026-12-05). A plan proposed for review keeps what was seen of
//! the folder it deletes (`op::seen`), its own entry, whose time moves only
//! as its own names come and go; and, of everything deeper, a fingerprint
//! one walk takes as the plan is seen ([`Below`]). As the step applies,
//! it walks the folder once more, and that walk is its deletion's own
//! listing ([`Tree`]): a fingerprint not the one seen leaves the step out,
//! nothing deleted; the same, exactly what the walk listed is removed,
//! deepest first ([`Tree::remove`]), each file only as it was listed and
//! each folder by a plain `rmdir`, so that a file saved meanwhile stays,
//! and its folders with it.
//!
//! A walk follows no link (a link is its own entry), opens each folder
//! from the one holding it, never through a link, checked to be the
//! folder its listing stat-ed where file numbers last, and goes into no
//! mount ([`is_mount`]: what the system says of the folder, else its
//! device against the one holding it): a mount below is folded as one
//! and never entered ([`Tree::crossing`]: the deletion is refused), the
//! folder itself a mount is not walked ([`Walked::Mount`]), nor one the
//! mount table says holds one (`builtin::mounted_there`). Two fingerprints are compared, never a
//! time with the clock. They are compared within the process that took
//! them: what they hash with is the process's own.
//!
//! The end of a move another application made by copying (ADR-062, 8)
//! keeps to what the cut held as it was made ([`CutHeld`]), which a walk
//! read then: each entry by its path below the entry cut, its file, its
//! kind and, but for a folder, its size and times. Its walk
//! ([`Tree::walk_held`]) lists to stay each entry not held as it is now:
//! made or moved there since, another file under its name, written, any of
//! its times set or changed, or unread; and it never enters a folder not
//! held. A folder held is entered whatever its times, which move as its
//! names come and go, the folder cut too; it stays with what stays in it
//! ([`Tree::stays`]). No time is compared with a clock: a volume that
//! keeps no change time (FAT, exFAT), a server's clock or this machine's,
//! wherever they stand, never make what the cut did not hold look held.

use std::ffi::{OsStr, OsString};
use std::hash::{BuildHasher, Hash, Hasher};
use std::io;
use std::path::Path;
use std::time::SystemTime;

use crate::entry::{EntryKind, FileId};
use crate::fs::Dir;
use crate::fs::stat::{Own, own};

/// What one walk saw below a folder, folded: how many entries it holds at
/// every depth, and an order-independent sum of a hash of each (its path
/// below the folder, its file where its number lasts, its kind, size,
/// times modified and changed, as its own stat says them), the folder's
/// own file among them. Equal for two walks of a tree nothing changed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Below {
    entries: u64,
    sum: u64,
}

impl Below {
    /// What no walk gives: a folder with a drive or a remote mounted below
    /// it is not walked as its plan is seen (its deletion is refused while
    /// it is). Should it be let go of before the plan applies, what the
    /// apply's walk finds is not this, and its step is left out.
    pub(crate) const UNWALKED: Below = Below {
        entries: u64::MAX,
        sum: 0,
    };

    /// What is below the folder `path` now, the entry `name` of `parent`
    /// (the folder holding it, open), as one walk sees it. `None` once
    /// `stop` says so.
    pub(crate) fn of(
        parent: &Dir,
        path: &Path,
        name: &OsStr,
        stop: &dyn Fn() -> bool,
    ) -> Option<Below> {
        // Itself a mount (reached through a link above it, where the
        // mount table's paths cannot tell): never walked.
        if own(parent, name)
            .is_some_and(|own| is_mount(&own, parent.identity().ok().map(|id| id.dev)))
        {
            return Some(Below::UNWALKED);
        }
        let Ok(root) = parent.open_folder(name) else {
            return Some(Walk::new(false, true, true).unopened());
        };
        walk(root, path, false, Held::No, stop)
            .ok()
            .map(|(below, _)| below)
    }
}

/// What hashes an entry for the fingerprint, what hashes it for the look
/// its deletion takes, and what hashes a path below the root: three fixed
/// seeds, so the three never meet.
const SEEN: foldhash::quality::FixedState = foldhash::quality::FixedState::with_seed(0x5eed_0001);
const AS_LISTED: foldhash::quality::FixedState =
    foldhash::quality::FixedState::with_seed(0x5eed_0002);
const PATH: foldhash::quality::FixedState = foldhash::quality::FixedState::with_seed(0x5eed_0003);
/// What keys an entry listed by its path below the folder and its look
/// ([`keyed`]).
const KEYED: foldhash::quality::FixedState = foldhash::quality::FixedState::with_seed(0x5eed_0004);
/// What keys an entry in what a cut held ([`CutHeld`]).
const HELD: foldhash::quality::FixedState = foldhash::quality::FixedState::with_seed(0x5eed_0005);

/// What a hash of something that could not be read folds in, by what it
/// was: a mark of its own, so a tree read in part is not the tree whole.
#[derive(Clone, Copy, Hash)]
enum Mark {
    /// The folder walked, its own file.
    Root,
    /// An entry that could not be stat-ed.
    Unread,
    /// A folder that could not be opened.
    Unopened,
    /// A folder whose listing failed, in whole or in part.
    Unlisted,
    /// Another folder than the one its listing stat-ed.
    Another,
    /// A mount ([`is_mount`]), never entered.
    Elsewhere,
}

/// A time as a hash takes it: before the epoch, after it, or none.
fn time(hasher: &mut impl Hasher, at: Option<SystemTime>) {
    match at.map(|at| at.duration_since(SystemTime::UNIX_EPOCH)) {
        None => hasher.write_u8(2),
        Some(Ok(since)) => {
            hasher.write_u8(1);
            hasher.write_u128(since.as_nanos());
        }
        Some(Err(before)) => {
            hasher.write_u8(0);
            hasher.write_u128(before.duration().as_nanos());
        }
    }
}

/// A name as a hash takes it: its length, then its bytes.
fn name(hasher: &mut impl Hasher, name: &OsStr) {
    let bytes = name.as_encoded_bytes();
    hasher.write_usize(bytes.len());
    hasher.write(bytes);
}

/// What tells an entry its deletion finds under a listed name from the
/// one listed: its file where its number lasts, kind, size and time
/// modified. Not its change time: removing another name of a file of
/// several names changes it.
fn as_listed(lasts: bool, own: &Own) -> u64 {
    let mut hasher = AS_LISTED.build_hasher();
    if lasts {
        own.id.hash(&mut hasher);
    }
    own.kind.hash(&mut hasher);
    hasher.write_u64(own.size);
    time(&mut hasher, own.modified);
    hasher.finish()
}

/// What a folder listed is told by, as it is emptied (its time moves):
/// its file where its number lasts.
fn folder_look(lasts: bool, own: &Own) -> u64 {
    let mut hasher = AS_LISTED.build_hasher();
    if lasts {
        own.id.hash(&mut hasher);
    }
    EntryKind::Directory.hash(&mut hasher);
    hasher.finish()
}

/// An entry listed, by its path below the folder walked (the hash of the
/// folder holding it, `folder`, and its name) and its `look`
/// ([`as_listed`], [`folder_look`]): what a retry of a removal begun
/// removes only of ([`Tree::keys`]).
fn keyed(folder: u64, entry: &OsStr, look: u64) -> u64 {
    let mut hasher = KEYED.build_hasher();
    hasher.write_u64(folder);
    name(&mut hasher, entry);
    hasher.write_u64(look);
    hasher.finish()
}

/// What no stat hashes to but by chance: an entry its walk could not stat,
/// which its deletion leaves where it is.
const UNREAD: u64 = 0;

/// What no stat hashes to but by chance either: an entry the cut did not
/// hold as it is now ([`Tree::walk_held`]), which its removal leaves where
/// it is, and the folders holding it.
const KEPT: u64 = 1;

/// Whether the change times below `path`, the folder `id` (where it was
/// opened), are the files' own: not where a remote's mount makes them up
/// (`Remote::makes_up_change_times`), its remote known by its path, else
/// by the device of the folder opened (one reached through a link into a
/// remote, `reach::of_device`).
fn changes_kept(path: &Path, id: Option<FileId>) -> bool {
    crate::fs::reach::of(path)
        .or_else(|| id.and_then(|id| crate::fs::reach::of_device(id.dev)))
        .is_none_or(|remote| !remote.makes_up_change_times())
}

/// What a cut held as it was made (ADR-062, 8): each entry cut, and each
/// at every depth below a folder cut, as a walk read it then, by its path
/// below the entry cut, its file, its kind and, but for a folder, its size
/// and times modified, changed (where the volume keeps change times) and
/// made. One 64-bit key an entry, sorted: 8 bytes an entry, 800 kB for
/// 100,000. The end of the move removes only what it holds, as it was
/// (`EndMove`, [`Tree::walk_held`]). Its keys are the process's own: never
/// written anywhere, nor read back.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct CutHeld {
    keys: Vec<u64>,
}

impl std::fmt::Debug for CutHeld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CutHeld")
            .field("entries", &self.keys.len())
            .finish()
    }
}

impl CutHeld {
    /// Read what the entries at `paths` hold now, each at every depth, as
    /// a cut is made: blocking, on a worker in their lane. `None` once
    /// `stop` says so. What cannot be read is not held, and its end leaves
    /// it; a mount below a folder is not entered (its end refuses it).
    pub fn read<'p>(
        paths: impl IntoIterator<Item = &'p Path>,
        stop: &dyn Fn() -> bool,
    ) -> Option<CutHeld> {
        let mut keys = Vec::new();
        for path in paths {
            if stop() {
                return None;
            }
            let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
                continue;
            };
            let Ok(holding) = Dir::open(parent) else {
                continue;
            };
            let Some(now) = own(&holding, name) else {
                continue;
            };
            keys.push(cut_key(path, &now));
            if now.kind != EntryKind::Directory
                || is_mount(&now, holding.identity().ok().map(|id| id.dev))
            {
                continue;
            }
            let Ok(root) = holding.open_folder(name) else {
                continue;
            };
            let read = Held::Read { keys: &mut keys };
            if let Err(Stopped::Asked) = walk(root, path, false, read, stop) {
                return None;
            }
        }
        keys.sort_unstable();
        keys.dedup();
        keys.shrink_to_fit();
        Some(CutHeld { keys })
    }

    /// How many entries it holds.
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    fn holds(&self, key: u64) -> bool {
        self.keys.binary_search(&key).is_ok()
    }

    /// Whether the entry cut at `path` is, as `now` says it, as the cut
    /// held it: the same file, and but for a folder the same size and
    /// times.
    pub(crate) fn holds_cut(&self, path: &Path, now: &Own) -> bool {
        self.holds(cut_key(path, now))
    }
}

/// What tells an entry from what a cut held as it is now ([`CutHeld`]):
/// its file and kind, and for what is not a folder its size and times
/// modified, changed (where `changes`: the volume keeps them) and made. A
/// folder's own times move as its names come and go, which its walk sees
/// name by name: its file alone. Its file whether or not its number lasts:
/// numbered anew, it is not held, and stays.
fn held_look(own: &Own, changes: bool) -> u64 {
    let mut hasher = HELD.build_hasher();
    own.id.hash(&mut hasher);
    own.kind.hash(&mut hasher);
    if own.kind != EntryKind::Directory {
        hasher.write_u64(own.size);
        time(&mut hasher, own.modified);
        time(&mut hasher, own.changed.filter(|_| changes));
        time(&mut hasher, own.created);
    }
    hasher.finish()
}

/// The key of the entry `entry` held, in the folder whose path below the
/// entry cut hashes to `path`, the entry cut its file `salt` says
/// ([`salt`]), looking as `look` ([`held_look`]).
fn held_key(salt: u64, path: u64, entry: &OsStr, look: u64) -> u64 {
    let mut hasher = HELD.build_hasher();
    hasher.write_u64(salt);
    hasher.write_u64(path);
    name(&mut hasher, entry);
    hasher.write_u64(look);
    hasher.finish()
}

/// What tells the entries below one entry cut from those below another:
/// its file.
fn salt(cut: FileId) -> u64 {
    let mut hasher = HELD.build_hasher();
    hasher.write_u8(0xc7);
    cut.hash(&mut hasher);
    hasher.finish()
}

/// The key of the entry cut itself, at `path`, as `now` says it: no name
/// below it is empty.
fn cut_key(path: &Path, now: &Own) -> u64 {
    let look = held_look(now, changes_kept(path, Some(now.id)));
    held_key(salt(now.id), u64::MAX, OsStr::new(""), look)
}

/// What a walk reads of what a cut holds, or keeps to of what it held
/// (ADR-062, 8).
enum Held<'h> {
    /// Nothing: a deletion's walk, or a fingerprint's.
    No,
    /// What the cut holds, read: each entry's key added to `keys`.
    Read { keys: &'h mut Vec<u64> },
    /// What the cut held, kept to: an entry not held as it is now, or not
    /// read, is listed to stay, a folder never entered.
    Kept { held: &'h CutHeld },
}

/// A walk under way: what it folded, and what it keeps when it is the
/// deletion's own listing.
struct Walk<'h> {
    /// Whether the volume's file numbers last (`FileId::lasts`): not a
    /// FUSE program's, which makes them up.
    lasts: bool,
    /// The first such folder met, by its path below the one walked.
    crossing: Option<std::path::PathBuf>,
    /// Whether its change times are the files' own (not a mount's that
    /// makes them up: `Remote::makes_up_change_times`).
    changes: bool,
    below: Below,
    kept: Option<Kept>,
    /// What it reads of what a cut holds, or keeps to of what it held
    /// ([`CutHeld`]), below the entry cut its root's file says ([`salt`]).
    held: Held<'h>,
    salt: u64,
}

/// What a walk keeps of each entry: its name, how it looked, and for a
/// folder its own entries.
#[derive(Default)]
struct Kept {
    /// Every name, one after another.
    names: Vec<u8>,
    items: Vec<Item>,
    /// The root first.
    folders: Vec<Folder>,
}

/// An entry listed: where its name ends among the names, how it looked
/// ([`as_listed`]), and the folder it is, if one.
#[derive(Clone, Copy)]
struct Item {
    look: u64,
    name_end: u32,
    folder: u32,
}

/// What no folder is numbered.
const NOT_FOLDER: u32 = u32::MAX;

/// A folder listed: its file, and its entries (`items[first..end]`).
#[derive(Clone, Copy)]
struct Folder {
    id: FileId,
    first: u32,
    end: u32,
}

/// A folder the walk opens next, as the one holding it listed it.
struct Sub {
    name: OsString,
    id: FileId,
    folder: u32,
    /// A mount ([`is_mount`]), never entered.
    elsewhere: bool,
}

/// Why a walk stopped before its end.
#[derive(Debug)]
pub(crate) enum Stopped {
    /// Asked to stop (its plan cancelled).
    Asked,
    /// More names than a listing keeps (4 Gi of them, or of their bytes).
    TooMany,
}

/// How many entries a walk lists between two asks whether to stop.
const ASK_EVERY: u32 = 4096;

impl<'h> Walk<'h> {
    fn new(keep: bool, lasts: bool, changes: bool) -> Walk<'h> {
        Walk {
            lasts,
            crossing: None,
            changes,
            below: Below { entries: 0, sum: 0 },
            kept: keep.then(Kept::default),
            held: Held::No,
            salt: 0,
        }
    }

    /// The entry `entry` of the folder at the path `path` hashes to, as
    /// `stated` says it, read into what the cut holds, or kept to what it
    /// held: whether it stays, not held as it is now (unread too).
    fn held(&mut self, path: u64, entry: &OsStr, stated: Option<&Own>) -> bool {
        let (salt, changes) = (self.salt, self.changes);
        let key = |own: &Own| held_key(salt, path, entry, held_look(own, changes));
        match &mut self.held {
            Held::No => false,
            Held::Read { keys } => {
                if let Some(own) = stated {
                    keys.push(key(own));
                }
                false
            }
            Held::Kept { held } => stated.is_none_or(|own| !held.holds(key(own))),
        }
    }

    /// The fingerprint of a root that could not be opened.
    fn unopened(mut self) -> Below {
        self.mark(0, Mark::Unopened);
        self.below
    }

    /// Fold `mark`, at the path `path` hashes to.
    fn mark(&mut self, path: u64, mark: Mark) {
        let mut hasher = SEEN.build_hasher();
        hasher.write_u64(path);
        mark.hash(&mut hasher);
        self.below.sum = self.below.sum.wrapping_add(hasher.finish());
    }

    /// Fold the root's own file.
    fn root(&mut self, id: Option<FileId>) {
        let mut hasher = SEEN.build_hasher();
        Mark::Root.hash(&mut hasher);
        if self.lasts {
            id.hash(&mut hasher);
        }
        self.below.sum = self.below.sum.wrapping_add(hasher.finish());
    }

    /// Fold the entry `entry` of the folder at the path `path` hashes to,
    /// as `stated` says it (`None`: it could not be stat-ed).
    fn entry(&mut self, path: u64, entry: &OsStr, stated: Option<&Own>) {
        let mut hasher = SEEN.build_hasher();
        hasher.write_u64(path);
        name(&mut hasher, entry);
        match stated {
            None => Mark::Unread.hash(&mut hasher),
            Some(own) => {
                if self.lasts {
                    own.id.hash(&mut hasher);
                }
                own.kind.hash(&mut hasher);
                hasher.write_u64(own.size);
                time(&mut hasher, own.modified);
                time(&mut hasher, own.changed.filter(|_| self.changes));
            }
        }
        self.below.entries += 1;
        self.below.sum = self.below.sum.wrapping_add(hasher.finish());
    }

    /// List the folder `dir`, at the path `path` hashes to, numbered
    /// `folder` among those kept: each entry stat-ed, folded and kept, and
    /// the folders among them, to be walked next.
    fn list(
        &mut self,
        dir: &Dir,
        path: u64,
        folder: u32,
        stop: &dyn Fn() -> bool,
    ) -> Result<Vec<Sub>, Stopped> {
        let mut subs = Vec::new();
        let first = self.kept.as_ref().map_or(0, |kept| kept.items.len());
        // The device of the folder listed: a folder in it on another is a
        // mount where the system does not say.
        let holding = dir.identity().ok().map(|id| id.dev);
        let Ok(listing) = dir.read() else {
            self.mark(path, Mark::Unlisted);
            self.listed(folder, first)?;
            return Ok(subs);
        };
        let mut asked = 0u32;
        for listed in listing {
            asked += 1;
            if asked.is_multiple_of(ASK_EVERY) && stop() {
                return Err(Stopped::Asked);
            }
            let Ok(listed) = listed else {
                self.mark(path, Mark::Unlisted);
                break;
            };
            let stated = own(dir, &listed.name);
            self.entry(path, &listed.name, stated.as_ref());
            // Not what the cut held: listed to stay, a folder never entered.
            let stays = self.held(path, &listed.name, stated.as_ref());
            let mut look = stated.as_ref().map_or(UNREAD, |own| {
                let look = if own.kind == EntryKind::Directory {
                    folder_look(self.lasts, own)
                } else {
                    as_listed(self.lasts, own)
                };
                keyed(path, &listed.name, look)
            });
            if stays {
                look = KEPT;
            }
            let folder = match &stated {
                Some(own) if own.kind == EntryKind::Directory && !stays => {
                    let elsewhere = is_mount(own, holding);
                    let at = if elsewhere {
                        // Never touched.
                        look = UNREAD;
                        NOT_FOLDER
                    } else {
                        self.keep_folder(own.id)?
                    };
                    subs.push(Sub {
                        name: listed.name.clone(),
                        id: own.id,
                        folder: at,
                        elsewhere,
                    });
                    at
                }
                _ => NOT_FOLDER,
            };
            if let Some(kept) = &mut self.kept {
                kept.names.extend_from_slice(listed.name.as_encoded_bytes());
                kept.items.push(Item {
                    look,
                    name_end: index(kept.names.len())?,
                    folder,
                });
            }
        }
        self.listed(folder, first)?;
        Ok(subs)
    }

    /// Keep a folder `id` found, its entries said once it is listed: its
    /// number among those kept ([`NOT_FOLDER`] where none are).
    fn keep_folder(&mut self, id: FileId) -> Result<u32, Stopped> {
        let Some(kept) = &mut self.kept else {
            return Ok(NOT_FOLDER);
        };
        let at = index(kept.folders.len())?;
        kept.folders.push(Folder {
            id,
            first: 0,
            end: 0,
        });
        Ok(at)
    }

    /// The folder numbered `folder` holds the items listed since `first`.
    fn listed(&mut self, folder: u32, first: usize) -> Result<(), Stopped> {
        let Some(kept) = &mut self.kept else {
            return Ok(());
        };
        let (first, end) = (index(first)?, index(kept.items.len())?);
        if let Some(listed) = kept.folders.get_mut(folder as usize) {
            listed.first = first;
            listed.end = end;
        }
        Ok(())
    }
}

/// `at` as a listing keeps it.
fn index(at: usize) -> Result<u32, Stopped> {
    u32::try_from(at)
        .ok()
        .filter(|&at| at != NOT_FOLDER)
        .ok_or(Stopped::TooMany)
}

/// The path below the root of `name`, in the folder whose path hashes to
/// `parent`, as its entries' hashes take it.
fn path_of(parent: u64, entry: &OsStr) -> u64 {
    let mut hasher = PATH.build_hasher();
    hasher.write_u64(parent);
    name(&mut hasher, entry);
    hasher.finish()
}

/// A folder the walk is in: its handle, its name, the path it hashes to,
/// and the folders it holds still to walk.
struct Frame {
    dir: Dir,
    name: OsString,
    path: u64,
    subs: Vec<Sub>,
}

/// Whether the folder `own` stat-ed, in a folder on the device
/// `holding`, is a mount (a drive's, a remote's, a bind mount's root):
/// where the system says it of a file (Linux, `STATX_ATTR_MOUNT_ROOT`: a
/// bind mount of the same filesystem too, a btrfs subvolume not), else
/// where it is on another device than the folder holding it (macOS, a
/// Linux before 5.8; a subvolume there too). Windows' mounts in folders
/// are reparse points: links, never folders entered.
fn is_mount(own: &Own, holding: Option<u64>) -> bool {
    own.mount_root
        .unwrap_or_else(|| holding.is_some_and(|device| device != own.id.dev))
}

/// The mount points at the folder `path` or below it, as the mount table
/// has them, and the path they are below: asked of `path` as given, and,
/// where a link above it leads elsewhere (a link to a drive's folder,
/// macOS's `/tmp`), of its real path, as the table names mounts by their
/// real paths. Its parent is resolved (a stat a folder above it): never on
/// the window's thread. `None` where none is.
pub(crate) fn mounts_within(path: &Path) -> Option<(std::path::PathBuf, Vec<std::path::PathBuf>)> {
    let points = crate::fs::volume::mounted_within(path);
    if !points.is_empty() {
        return Some((path.to_path_buf(), points));
    }
    // Windows keeps no table here: its mounts in folders are links.
    if cfg!(windows) {
        return None;
    }
    let real = std::fs::canonicalize(path.parent()?)
        .ok()?
        .join(path.file_name()?);
    if real == path {
        return None;
    }
    let points = crate::fs::volume::mounted_within(&real);
    (!points.is_empty()).then_some((real, points))
}

/// Whether the folder `name` of the folder at `parent` is itself a mount
/// ([`is_mount`]), whatever path leads there. A stat of each.
pub(crate) fn is_mount_at(parent: &Path, name: &OsStr) -> bool {
    let Ok(holding) = Dir::open(parent) else {
        return false;
    };
    own(&holding, name).is_some_and(|own| {
        own.kind == EntryKind::Directory && is_mount(&own, holding.identity().ok().map(|id| id.dev))
    })
}

/// The folder `name` of `dir`, as its listing stat-ed it (`id`): opened
/// never through a link and, where file numbers last, checked to be that
/// folder (`sys::access::open_folder`); a FUSE program that makes them up
/// may number it anew.
fn open_listed(dir: &Dir, name: &OsStr, id: FileId, lasts: bool) -> io::Result<Dir> {
    if lasts {
        super::sys::access::open_folder(dir, name, id)
    } else {
        dir.open_folder(name)
    }
}

/// Walk what `root`, the folder at `path`, holds, at every depth, folding
/// it; keeping each entry when `keep`. The root's handle comes back once walked. Folders are held
/// open from the root down to the one walked: as deep as the tree.
fn walk(
    root: Dir,
    path: &Path,
    keep: bool,
    held: Held<'_>,
    stop: &dyn Fn() -> bool,
) -> Result<(Below, Option<Tree>), Stopped> {
    let id = root.identity().ok();
    let lasts = id.is_some_and(FileId::lasts);
    let mut walk = Walk::new(keep, lasts, changes_kept(path, id));
    walk.held = held;
    walk.salt = id.map_or(0, salt);
    walk.root(id);
    if let Some(id) = id {
        walk.keep_folder(id)?;
    }
    let subs = walk.list(&root, 0, 0, stop)?;
    let mut stack = vec![Frame {
        dir: root,
        name: OsString::new(),
        path: 0,
        subs,
    }];
    let mut walked_root = None;
    while let Some(frame) = stack.last_mut() {
        let Some(sub) = frame.subs.pop() else {
            let done = stack.pop().map(|frame| frame.dir);
            if stack.is_empty() {
                walked_root = done;
            }
            continue;
        };
        if stop() {
            return Err(Stopped::Asked);
        }
        let path = path_of(frame.path, &sub.name);
        if sub.elsewhere {
            walk.mark(path, Mark::Elsewhere);
            if walk.crossing.is_none() {
                let mut at: std::path::PathBuf = stack.iter().skip(1).map(|f| &f.name).collect();
                at.push(&sub.name);
                walk.crossing = Some(at);
            }
            continue;
        }
        match open_listed(&frame.dir, &sub.name, sub.id, lasts) {
            Ok(dir) => {
                let subs = walk.list(&dir, path, sub.folder, stop)?;
                stack.push(Frame {
                    dir,
                    name: sub.name,
                    path,
                    subs,
                });
            }
            Err(error) if super::sys::access::is_gone(&error) => walk.mark(path, Mark::Another),
            Err(_) => walk.mark(path, Mark::Unopened),
        }
    }
    let tree = match (walk.kept, walked_root, id) {
        (Some(kept), Some(root), Some(_)) => Some(Tree {
            root,
            lasts,
            kept,
            crossing: walk.crossing,
        }),
        _ => None,
    };
    Ok((walk.below, tree))
}

/// What a walk of a folder to delete found ([`Tree::walk`]).
pub(crate) enum Walked {
    /// What is below it, and its listing.
    Listed(Below, Tree),
    /// No folder is there now: a file or a link in its place.
    NoFolder,
    /// The folder is itself where a drive or a remote is mounted, reached
    /// through a link above it, where the mount table's paths cannot tell:
    /// never walked, its deletion refused.
    Mount,
    /// It stopped before its end.
    Stopped(Stopped),
}

/// Everything below a folder, as the one walk of its deletion listed it:
/// what [`Tree::remove`] removes, and nothing else. Kept compact: per
/// entry its name's bytes and 16 bytes, per folder 24 more (2.8 MB for
/// 100,000 entries, 4.1 MiB as its vectors grow; about 300 MB for ten
/// million, where `remove_dir_all` holds the depth alone), at most 4 Gi
/// entries and 4 GiB of names ([`Stopped::TooMany`]: nothing removed).
pub(crate) struct Tree {
    root: Dir,
    lasts: bool,
    kept: Kept,
    /// The first mount below, by its path below the one walked
    /// ([`Tree::crossing`]).
    crossing: Option<std::path::PathBuf>,
}

impl Tree {
    /// What its walk listed, each entry by its path below the folder and
    /// how it was listed ([`keyed`]): what a retry of the removal it began
    /// removes only of ([`Tree::remove`]'s `only`), so that what came
    /// since, or was kept, stays. 8 bytes an entry, and the set's own.
    pub(crate) fn keys(&self) -> std::collections::HashSet<u64> {
        self.kept
            .items
            .iter()
            .map(|item| item.look)
            .filter(|&look| look != UNREAD && look != KEPT)
            .collect()
    }

    /// How many entries below the folder its walk listed to stay, not what
    /// the cut held as they are now ([`Tree::walk_held`]): its removal
    /// leaves them, and the folders holding them.
    pub(crate) fn stays(&self) -> u64 {
        self.kept
            .items
            .iter()
            .filter(|item| item.look == KEPT)
            .count() as u64
    }

    /// The first folder below the one walked that is a mount (a drive, a
    /// remote or a bind mount there, reached where the mount table could
    /// not tell: through a link above it; [`is_mount`]), by its path below
    /// the one walked: never entered, and the folder not to be deleted.
    pub(crate) fn crossing(&self) -> Option<&Path> {
        self.crossing.as_deref()
    }

    /// Walk the folder `path` once, the entry `name` of `parent` (the
    /// folder holding it, open), opened from it never through a link:
    /// what is below it ([`Below`]) and its listing ([`Walked`]).
    ///
    /// # Errors
    /// Where it could not be opened, and is no file nor link either.
    pub(crate) fn walk(
        parent: &Dir,
        path: &Path,
        name: &OsStr,
        stop: &dyn Fn() -> bool,
    ) -> io::Result<Walked> {
        Tree::walk_folder(parent, path, name, Held::No, stop)
    }

    /// [`Tree::walk`], keeping to what a cut held as it was made (the end
    /// of a move another application made by copying, ADR-062, 8): each
    /// entry below the folder not `held` as it is now, or unread, is listed
    /// to stay, a folder never entered ([`Tree::stays`]). A folder held is
    /// entered whatever its times.
    ///
    /// # Errors
    /// As [`Tree::walk`].
    pub(crate) fn walk_held(
        parent: &Dir,
        path: &Path,
        name: &OsStr,
        held: &CutHeld,
        stop: &dyn Fn() -> bool,
    ) -> io::Result<Walked> {
        Tree::walk_folder(parent, path, name, Held::Kept { held }, stop)
    }

    fn walk_folder(
        parent: &Dir,
        path: &Path,
        name: &OsStr,
        held: Held<'_>,
        stop: &dyn Fn() -> bool,
    ) -> io::Result<Walked> {
        // Itself a mount (reached through a link above it): never walked.
        if own(parent, name).is_some_and(|own| {
            own.kind == EntryKind::Directory
                && is_mount(&own, parent.identity().ok().map(|id| id.dev))
        }) {
            return Ok(Walked::Mount);
        }
        let root = match parent.open_folder(name) {
            Ok(root) => root,
            Err(error) => {
                // A file or a link where the folder was is another entry.
                return match own(parent, name) {
                    Some(stated) if stated.kind != EntryKind::Directory => Ok(Walked::NoFolder),
                    _ => Err(error),
                };
            }
        };
        root.identity()?;
        Ok(match walk(root, path, true, held, stop) {
            Ok((below, Some(tree))) => Walked::Listed(below, tree),
            Ok((_, None)) => Walked::Stopped(Stopped::TooMany),
            Err(stopped) => Walked::Stopped(stopped),
        })
    }

    /// Remove what the walk listed, deepest first, and then the folder
    /// itself, the entry `name` of `parent`: each entry not a folder only
    /// as it was listed (its file where numbers last, kind, size and time
    /// modified, looked at once more just before: on Windows through the
    /// handle that deletes it, `sys::remove_listed`), each folder only the
    /// one listed, emptied first and then removed by a plain `rmdir`. What
    /// is not as it was listed stays (a file saved under a listed name),
    /// what was not listed too (a file saved since), and the folders that
    /// hold either, which then refuse their removal. Not stopped once
    /// begun: nothing removed comes back. The first error met, if any:
    /// an entry gone already is none, a folder below too, the folder
    /// itself emptied and then not found to be removed (renamed or moved
    /// meanwhile) is (`NotFound`). Where `unlock` says (an item of a Mac's
    /// trash deleted for good), a listed entry a lock keeps is unlocked
    /// through the descriptor of the folder holding it, and that folder
    /// too where it is listed, then removed (`sys::Unlock`): no walk of
    /// its own, and nothing unlisted touched. What its walk listed to stay
    /// ([`Tree::walk_held`]) is not touched, and each folder holding it,
    /// the folder itself too, is left as it is: no error.
    pub(crate) fn remove(
        self,
        parent: &Dir,
        name: &OsStr,
        only: Option<&std::collections::HashSet<u64>>,
        unlock: bool,
    ) -> Option<io::Error> {
        struct Open {
            dir: Dir,
            /// The folder's own item in the one holding it (the root: none).
            item: Option<usize>,
            /// The path below the root it hashes to ([`path_of`]).
            path: u64,
            next: usize,
            end: usize,
            /// It holds what its walk listed to stay ([`KEPT`]).
            kept: bool,
        }
        // Where a removal begun is retried: only what its first walk
        // listed ([`Tree::keys`]).
        let kept_by = |item: &Item| only.is_some_and(|only| !only.contains(&item.look));
        let Tree {
            root, lasts, kept, ..
        } = self;
        let Kept {
            names,
            items,
            folders,
        } = kept;
        // The name of the item `at`, as its listing read it.
        let name_of = |at: usize| {
            let start = at
                .checked_sub(1)
                .and_then(|before| items.get(before))
                .map_or(0, |before| before.name_end as usize);
            let end = items.get(at).map_or(start, |item| item.name_end as usize);
            crate::os_path::from_bytes_ref(names.get(start..end).unwrap_or_default())
        };
        let mut failed: Option<io::Error> = None;
        let mut fail = |error: io::Error| {
            failed.get_or_insert(error);
        };
        // A lock refusing a removal, where `unlock` lets it: the entry
        // unlocked, and the folder holding it where that is listed too.
        let (both, entry_alone) = if unlock {
            (super::sys::Unlock::Both, super::sys::Unlock::Entry)
        } else {
            (super::sys::Unlock::No, super::sys::Unlock::No)
        };
        let root_folder = folders.first().copied();
        let mut stack = vec![Open {
            dir: root,
            item: None,
            path: 0,
            next: root_folder.map_or(0, |f| f.first as usize),
            end: root_folder.map_or(0, |f| f.end as usize),
            kept: false,
        }];
        while let Some(open) = stack.last_mut() {
            if open.next >= open.end {
                // Emptied: let go of it, then remove it from the one
                // holding it (Windows removes no folder held open).
                let Some(done) = stack.pop() else { break };
                let Open {
                    dir, item, kept, ..
                } = done;
                drop(dir);
                // It holds what stays: it stays too, and the one holding it.
                if kept {
                    if let Some(holding) = stack.last_mut() {
                        holding.kept = true;
                    }
                    continue;
                }
                // The folder listed, where file numbers last.
                let id = item
                    .and_then(|item| items.get(item))
                    .map_or(root_folder, |item| {
                        folders.get(item.folder as usize).copied()
                    })
                    .map(|folder| folder.id);
                let listed = |now: &Own| !lasts || Some(now.id) == id;
                let removed = match (stack.last(), item) {
                    // A folder below another program removed meanwhile is
                    // gone, as asked; the folder itself not found is not.
                    (Some(holding), Some(item)) => {
                        super::sys::remove_listed(&holding.dir, &name_of(item), true, listed, both)
                            .or_else(|error| match error.kind() {
                                io::ErrorKind::NotFound => Ok(false),
                                _ => Err(error),
                            })
                    }
                    // The folder holding it is none of what it removes.
                    _ => super::sys::remove_listed(parent, name, true, listed, entry_alone),
                };
                if let Err(error) = removed {
                    fail(error);
                }
                continue;
            }
            let at = open.next;
            open.next += 1;
            let Some(item) = items.get(at).copied() else {
                continue;
            };
            // Not what the cut held: never touched.
            if item.look == KEPT {
                open.kept = true;
                continue;
            }
            let entry = name_of(at);
            if item.folder == NOT_FOLDER {
                // Only as it was listed: under its name now, another file
                // (saved since) or the same written since stays; one gone
                // already is none.
                let path = open.path;
                let listed = |now: &Own| {
                    item.look != UNREAD
                        && !kept_by(&item)
                        && keyed(path, &entry, as_listed(lasts, now)) == item.look
                };
                if let Err(error) =
                    super::sys::remove_listed(&open.dir, &entry, false, listed, both)
                {
                    fail(error);
                }
                continue;
            }
            let Some(folder) = folders.get(item.folder as usize).copied() else {
                continue;
            };
            // A folder its first walk did not list stays, whole.
            if kept_by(&item) {
                continue;
            }
            let path = path_of(open.path, &entry);
            match open_listed(&open.dir, &entry, folder.id, lasts) {
                Ok(dir) => stack.push(Open {
                    dir,
                    item: Some(at),
                    path,
                    next: folder.first as usize,
                    end: folder.end as usize,
                    kept: false,
                }),
                // Gone already, or another folder under its name, a file
                // or a link: what is there stays, and the folder holding
                // it, which says so.
                Err(error) if super::sys::access::is_gone(&error) => {}
                Err(error) => fail(error),
            }
        }
        failed
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    use super::{Below, Dir, Tree, Walked};

    /// A tree of every kind of name: nested, an apostrophe, spaces,
    /// Unicode in both forms, a file of no bytes.
    fn tree(root: &Path) -> Vec<PathBuf> {
        let files = [
            "it's here.txt",
            "a/b/deep  file",
            "a/b/c/Ünïcödé.md",
            "a/b/c/Ünïcödé.md.bak",
            "a/empty file",
            "z/x/y/last",
        ];
        for folder in ["a/b/c", "a/nothing in it", "z/x/y"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        files
            .iter()
            .map(|name| {
                let path = root.join(name);
                std::fs::write(&path, name.as_bytes()).unwrap();
                path
            })
            .collect()
    }

    fn never() -> bool {
        false
    }

    /// What is below `root` now, as a plan is seen.
    fn below(root: &Path) -> Below {
        let parent = Dir::open(root.parent().unwrap()).unwrap();
        Below::of(&parent, root, root.file_name().unwrap(), &never).unwrap()
    }

    /// `root` walked as its deletion walks it, held to `seen`.
    fn listed(root: &Path, seen: Below) -> (Dir, Tree) {
        let parent = Dir::open(root.parent().unwrap()).unwrap();
        match Tree::walk(&parent, root, root.file_name().unwrap(), &never).unwrap() {
            Walked::Listed(now, tree) => {
                assert_eq!(now, seen, "the walk of its deletion folds the same");
                (parent, tree)
            }
            Walked::NoFolder => panic!("no folder"),
            Walked::Mount => panic!("a mount"),
            Walked::Stopped(stopped) => panic!("{stopped:?}"),
        }
    }

    /// Two walks of a tree nothing changed in fold alike; a file added,
    /// written, given another time, renamed or removed deep in it, or a
    /// folder made there, changes what is below it.
    #[test]
    fn what_is_below_changes_with_anything_deeper() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("to ‘delete’");
        let files = tree(&root);
        let seen = below(&root);
        assert_eq!(below(&root), seen, "nothing changed");
        assert_eq!(seen.entries, 13, "every entry, at every depth");
        listed(&root, seen);

        let changes: [&dyn Fn(); 6] = [
            &|| std::fs::write(root.join("a/b/c/new"), b"").unwrap(),
            &|| std::fs::write(&files[1], b"a/b/deep  FILE").unwrap(),
            &|| {
                let at = SystemTime::now() - Duration::from_hours(24);
                std::fs::File::options()
                    .write(true)
                    .open(&files[2])
                    .unwrap()
                    .set_times(std::fs::FileTimes::new().set_accessed(at).set_modified(at))
                    .unwrap();
            },
            &|| std::fs::rename(&files[3], root.join("a/b/c/renamed.bak")).unwrap(),
            &|| std::fs::remove_file(&files[5]).unwrap(),
            &|| std::fs::create_dir(root.join("a/nothing in it/now something")).unwrap(),
        ];
        let mut before = seen;
        for (at, change) in changes.iter().enumerate() {
            change();
            let now = below(&root);
            assert_ne!(now, before, "change {at} is seen");
            before = now;
        }
    }

    /// What the walk listed goes, deepest first, the folder last; links
    /// inside are removed as links, what they lead to stays.
    #[test]
    fn what_was_listed_is_removed_whole() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("whole");
        tree(&root);
        let outside = tmp.path().join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(outside.join("kept.txt"), b"kept").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, root.join("a/to outside")).unwrap();
            std::os::unix::fs::symlink(outside.join("kept.txt"), root.join("a/b/to kept")).unwrap();
            // Two names of one file: removing the first changes the file's
            // change time, not how the second was listed.
            std::fs::hard_link(root.join("it's here.txt"), root.join("z/second name")).unwrap();
        }
        let seen = below(&root);
        let (parent, tree) = listed(&root, seen);
        assert!(
            tree.remove(&parent, root.file_name().unwrap(), None, false)
                .is_none()
        );
        assert!(!root.exists());
        assert_eq!(std::fs::read(outside.join("kept.txt")).unwrap(), b"kept");
    }

    /// A file saved after the walk, in a folder deep in it, stays, and the
    /// folders holding it, which refuse their removal: the rest goes. A
    /// file put under a listed name stays too.
    #[test]
    fn what_comes_after_the_walk_stays() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("saved meanwhile");
        let files = tree(&root);
        let (parent, tree) = listed(&root, below(&root));
        let saved = root.join("a/b/c/saved since.txt");
        std::fs::write(&saved, b"new").unwrap();
        // Saved as editors save: written beside, renamed over the name.
        let beside = root.join("z/x/y/.last.swp");
        std::fs::write(&beside, b"edited").unwrap();
        std::fs::rename(&beside, &files[5]).unwrap();
        let error = tree
            .remove(&parent, root.file_name().unwrap(), None, false)
            .expect("not all removed");
        assert_eq!(
            error.kind(),
            std::io::ErrorKind::DirectoryNotEmpty,
            "{error}"
        );
        assert_eq!(std::fs::read(&saved).unwrap(), b"new");
        assert_eq!(std::fs::read(&files[5]).unwrap(), b"edited");
        let mut left: Vec<_> = walkdir(&root);
        left.sort();
        assert_eq!(
            left,
            [
                "a",
                "a/b",
                "a/b/c",
                "a/b/c/saved since.txt",
                "z",
                "z/x",
                "z/x/y",
                "z/x/y/last"
            ]
        );
    }

    /// Every path below `root`, from it.
    fn walkdir(root: &Path) -> Vec<String> {
        let mut found = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(folder) = stack.pop() {
            for entry in std::fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                found.push(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
                if path.symlink_metadata().unwrap().is_dir() {
                    stack.push(path);
                }
            }
        }
        found
    }

    /// A file marked read-only goes as `remove_dir_all` takes it (Windows
    /// refuses to remove one unmarked first), and a folder so marked.
    #[test]
    fn what_is_read_only_is_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("read-only");
        tree(&root);
        let file = root.join("a/b/deep  file");
        let mut permissions = std::fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&file, permissions).unwrap();
        #[cfg(windows)]
        {
            let folder = root.join("a/nothing in it");
            let mut permissions = std::fs::metadata(&folder).unwrap().permissions();
            permissions.set_readonly(true);
            std::fs::set_permissions(&folder, permissions).unwrap();
        }
        let (parent, tree) = listed(&root, below(&root));
        assert!(
            tree.remove(&parent, root.file_name().unwrap(), None, false)
                .is_none()
        );
        assert!(!root.exists());
    }

    /// A file or a link in the folder's place is no folder to walk.
    #[test]
    fn a_file_in_its_place_is_no_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("now a file");
        std::fs::write(&root, b"").unwrap();
        let parent = Dir::open(tmp.path()).unwrap();
        assert!(matches!(
            Tree::walk(&parent, &root, root.file_name().unwrap(), &never).unwrap(),
            Walked::NoFolder
        ));
        #[cfg(unix)]
        {
            let link = tmp.path().join("now a link");
            std::fs::create_dir(tmp.path().join("a folder")).unwrap();
            std::os::unix::fs::symlink(tmp.path().join("a folder"), &link).unwrap();
            assert!(matches!(
                Tree::walk(&parent, &link, link.file_name().unwrap(), &never).unwrap(),
                Walked::NoFolder
            ));
        }
    }

    /// What is a mount point is not walked as its plan is seen, and its
    /// deletion is refused as it applies, as an unreviewed one's is
    /// (`/proc`, this machine's own).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_mount_point_is_not_walked_and_its_deletion_refused() {
        use crate::op::{Delete, EntryRef, Plan, StepContext};
        let mut plan = Plan::new(crate::words::Words::as_written("delete /proc"));
        plan.push(Delete {
            entry: EntryRef::from_path("/proc").unwrap(),
        });
        let plan = crate::op::seen::see(plan, &crate::cancel::CancelToken::new());
        let seen = plan.steps[0].seen().expect("seen");
        assert_eq!(seen.below(), Some(&Below::UNWALKED));
        let error = plan.steps[0]
            .apply(&StepContext::detached())
            .expect_err("refused");
        assert!(format!("{error:#}").contains("eject"), "{error:#}");
    }

    /// Whether a folder is a mount: what the system says of it first (a
    /// bind mount of the same filesystem is one, a btrfs subvolume on a
    /// device of its own is not), else its device against the folder
    /// holding it. Stand-ins: no mount can be made here without root.
    #[test]
    fn a_mount_is_what_the_system_says_else_another_device() {
        let at = |dev, mount_root| super::Own {
            id: crate::entry::FileId::new(dev, 7),
            kind: crate::entry::EntryKind::Directory,
            mode: None,
            size: 0,
            names: 1,
            modified: None,
            changed: None,
            created: None,
            mount_root,
            link: None,
        };
        assert!(
            !super::is_mount(&at(2, Some(false)), Some(1)),
            "a subvolume"
        );
        assert!(super::is_mount(&at(1, Some(true)), Some(1)), "a bind mount");
        assert!(super::is_mount(&at(2, None), Some(1)), "another device");
        assert!(!super::is_mount(&at(1, None), Some(1)), "the same device");
    }

    /// The folder itself where a pseudo-filesystem is mounted, reached
    /// through a link above it, where the mount table's paths cannot
    /// tell: never walked as its plan is seen, and its deletion refused
    /// (`/sys`'s, which no one may delete from anyway).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_mount_reached_through_a_link_is_never_walked() {
        use crate::op::{Delete, EntryRef, Plan, StepContext};
        let points: Vec<PathBuf> =
            crate::fs::volume::mountinfo(&std::fs::read("/proc/self/mountinfo").unwrap())
                .into_iter()
                .map(|m| m.point)
                .collect();
        let Some(point) = [
            "/sys/fs/bpf",
            "/sys/fs/pstore",
            "/sys/kernel/security",
            "/sys/kernel/config",
        ]
        .into_iter()
        .map(Path::new)
        .find(|point| points.iter().any(|p| p == point)) else {
            eprintln!("no such mount here: nothing to try");
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let via = tmp.path().join("via ‘a link’");
        std::os::unix::fs::symlink(point.parent().unwrap(), &via).unwrap();
        let folder = via.join(point.file_name().unwrap());
        assert!(crate::fs::volume::mounted_within(&folder).is_empty());
        let parent = Dir::open(&via).unwrap();
        let name = folder.file_name().unwrap();
        assert_eq!(
            Below::of(&parent, &folder, name, &never),
            Some(Below::UNWALKED)
        );
        assert!(matches!(
            Tree::walk(&parent, &folder, name, &never).unwrap(),
            Walked::Mount
        ));
        let mut plan = Plan::new(crate::words::Words::as_written("delete it"));
        plan.push(Delete {
            entry: EntryRef::from_path(&folder).unwrap(),
        });
        let plan = crate::op::seen::see(plan, &crate::cancel::CancelToken::new());
        let error = plan.steps[0]
            .apply(&StepContext::detached())
            .expect_err("refused");
        let error = format!("{error:#}");
        assert!(error.contains("is where a drive"), "{error}");
    }

    /// A drive mounted below the folder, reached where the mount table
    /// cannot tell (through a link above the folder): the walk folds it
    /// and never enters it, and the deletion is refused before anything
    /// is removed, saying where. A pseudo-filesystem's mount below `/sys`
    /// (`/sys/fs/cgroup`), which no one may delete from anyway.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_mount_below_reached_through_a_link_is_never_entered() {
        use crate::op::{Delete, EntryRef, Plan, StepContext};
        let points: Vec<PathBuf> =
            crate::fs::volume::mountinfo(&std::fs::read("/proc/self/mountinfo").unwrap())
                .into_iter()
                .map(|m| m.point)
                .collect();
        let held = |holder: &Path| {
            holder.starts_with("/sys")
                && !points.iter().any(|p| p == holder)
                && points.iter().any(|p| p.parent() == Some(holder))
        };
        let Some(holder) = [Path::new("/sys/fs"), Path::new("/sys/kernel")]
            .into_iter()
            .find(|holder| held(holder))
        else {
            eprintln!("no mount below /sys/fs or /sys/kernel here: nothing to try");
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let via = tmp.path().join("via ‘a link’");
        std::os::unix::fs::symlink(holder.parent().unwrap(), &via).unwrap();
        let folder = via.join(holder.file_name().unwrap());
        assert!(
            crate::fs::volume::mounted_within(&folder).is_empty(),
            "the mount table does not tell it by the path"
        );
        let parent = Dir::open(&via).unwrap();
        let name = folder.file_name().unwrap();
        // `/sys` changes as it is read (a FUSE mount another test makes adds
        // a connection below `/sys/fs`): the two walks are asked again until
        // they agree, three times at most.
        let tree = (0..3)
            .find_map(|_| {
                let seen = Below::of(&parent, &folder, name, &never).unwrap();
                let Walked::Listed(now, tree) = Tree::walk(&parent, &folder, name, &never).unwrap()
                else {
                    panic!("a folder");
                };
                (now == seen).then_some(tree)
            })
            .expect("the two walks agree");
        let crossing = tree.crossing().expect("a mount below").to_path_buf();
        assert!(points.contains(&holder.join(&crossing)), "{crossing:?}");

        let mut plan = Plan::new(crate::words::Words::as_written("delete it"));
        plan.push(Delete {
            entry: EntryRef::from_path(&folder).unwrap(),
        });
        let plan = crate::op::seen::see(plan, &crate::cancel::CancelToken::new());
        assert!(plan.steps[0].seen().and_then(|s| s.below()).is_some());
        let error = plan.steps[0]
            .apply(&StepContext::detached())
            .expect_err("refused");
        let error = format!("{error:#}");
        assert!(
            error.contains("holds") && error.contains("eject"),
            "{error}"
        );
        assert!(holder.join(&crossing).exists());
    }

    /// A folder renamed while its files are removed is not said deleted:
    /// what its walk listed goes through the handles held, and its own
    /// removal, not found under its name, says so.
    #[cfg(unix)]
    #[test]
    fn a_folder_renamed_meanwhile_is_not_said_deleted() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("renamed meanwhile");
        tree(&root);
        let (parent, tree) = listed(&root, below(&root));
        let elsewhere = tmp.path().join("now here");
        std::fs::rename(&root, &elsewhere).unwrap();
        let error = tree
            .remove(&parent, root.file_name().unwrap(), None, false)
            .expect("not said removed");
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{error}");
        assert!(elsewhere.exists());
    }

    /// On Windows a file is looked at and deleted through a handle of its
    /// own: one not as asked stays; a read-only one goes, its mark no
    /// refusal. Wine may refuse a deletion so, which `sys::remove_listed`
    /// then makes by the file's path: said, and passed.
    #[cfg(windows)]
    #[test]
    fn a_file_is_deleted_through_its_own_handle() {
        use crate::fs::win::{Held, delete_held};
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("read-only ‘held’.txt");
        std::fs::write(&file, b"x").unwrap();
        let mut permissions = std::fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&file, permissions).unwrap();
        assert!(matches!(
            delete_held(&file, |_| false).unwrap(),
            Held::Other
        ));
        assert!(file.exists(), "not as asked: it stays");
        match delete_held(&file, |info| info.size == 1).unwrap() {
            Held::Deleted => {
                eprintln!("deleted through its own handle");
                assert!(!file.exists());
            }
            Held::Refused if crate::system::under_wine("a deletion through a handle") => {}
            Held::Refused => panic!("Windows refused a deletion through its handle"),
            Held::Other => panic!("as asked, yet not deleted"),
        }
    }

    /// Asked to stop, a walk stops.
    #[test]
    fn a_walk_stops_when_asked() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("stopped");
        tree(&root);
        let parent = Dir::open(tmp.path()).unwrap();
        assert!(Below::of(&parent, &root, root.file_name().unwrap(), &|| true).is_none());
        assert!(matches!(
            Tree::walk(&parent, &root, root.file_name().unwrap(), &|| true).unwrap(),
            Walked::Stopped(super::Stopped::Asked)
        ));
    }
}
