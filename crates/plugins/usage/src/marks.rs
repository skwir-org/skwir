//! What the map says of a block beside its size: the sorts of files that
//! fill it, by the bytes they take (`Kinds`), and whether it is room the
//! user can have back without losing anything kept (`Reclaim`).
//!
//! A file is typed by its name as the desktop's database types it, asked
//! once per extension (`Types`): asked per name, the database would add
//! about 13 µs to each file of a walk that takes 2 µs. A name without an
//! extension says nothing, and its file is counted with the others.
use std::collections::{BTreeMap, HashMap};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use skwir_platform::mime::{self, Kind};

/// Room the user can have back: a cache, which its program makes again
/// when it needs it, or what was put in the Trash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Reclaim {
    /// A folder holding a `CACHEDIR.TAG` (bford.net/cachedir), or the
    /// user's cache folder: `$XDG_CACHE_HOME` on Linux, `~/Library/Caches`
    /// (and the tools' `~/.cache`) on a Mac, the temporary folder on
    /// Windows.
    Cache,
    /// A trash (`skwir_platform::trash`): freed when it is emptied.
    Trash,
}

/// Distinct extensions asked of the database in a worker's life; the
/// files of the rest are counted with the others.
const ASKED: usize = 4096;

/// The kind of each extension, asked once.
#[derive(Default)]
pub(crate) struct Types(HashMap<OsString, Option<Kind>>);

impl Types {
    /// The kind of a file named `name`, by its extension.
    pub(crate) fn of(&mut self, name: &OsStr) -> Option<Kind> {
        let extension = Path::new(name).extension()?;
        if let Some(kind) = self.0.get(extension) {
            return *kind;
        }
        if self.0.len() >= ASKED {
            return None;
        }
        let mut question = OsString::from("file.");
        question.push(extension);
        let kind = mime::by_name(&question).and_then(|m| {
            // Of a type of several kinds, the one that is not text: a
            // Markdown file is a document, an SVG a picture.
            let kinds = mime::kinds(&m);
            kinds
                .iter()
                .copied()
                .find(|k| *k != Kind::Text)
                .or_else(|| kinds.first().copied())
        });
        self.0.insert(extension.to_owned(), kind);
        kind
    }
}

/// Where the files whose names say nothing are counted.
const OTHER: usize = Kind::ALL.len();

/// The bytes a folder's files take, by their kind (`Kind::ALL`'s order,
/// then those of no kind). Only a folder has them: a file has its kind.
/// Sent as the kinds' names (`other` for the rest), each with its bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "BTreeMap<String, u64>", into = "BTreeMap<String, u64>")]
pub struct Kinds(Option<Box<[u64; OTHER + 1]>>);

fn slot(kind: Option<Kind>) -> usize {
    kind.and_then(|kind| Kind::ALL.iter().position(|k| *k == kind))
        .unwrap_or(OTHER)
}

impl Kinds {
    fn slots(&mut self) -> &mut [u64; OTHER + 1] {
        self.0.get_or_insert_with(|| Box::new([0; OTHER + 1]))
    }

    /// `bytes` more of `kind`.
    pub(crate) fn add(&mut self, kind: Option<Kind>, bytes: u64) {
        if bytes > 0 {
            self.slots()[slot(kind)] += bytes;
        }
    }

    /// `bytes` fewer of `kind`: a file found twice.
    pub(crate) fn take(&mut self, kind: Option<Kind>, bytes: u64) {
        if let Some(slots) = &mut self.0 {
            let at = &mut slots[slot(kind)];
            *at = at.saturating_sub(bytes);
        }
    }

    /// What `other` holds too.
    pub(crate) fn merge(&mut self, other: &Kinds) {
        if let Some(theirs) = &other.0 {
            for (mine, theirs) in self.slots().iter_mut().zip(theirs.iter()) {
                *mine += theirs;
            }
        }
    }

    /// What it costs beside the node holding it.
    pub(crate) fn heap(&self) -> usize {
        self.0
            .as_ref()
            .map_or(0, |_| std::mem::size_of::<[u64; OTHER + 1]>())
    }

    /// Each kind with its bytes, the rest under `None`, none empty.
    pub fn iter(&self) -> impl Iterator<Item = (Option<Kind>, u64)> + '_ {
        self.0.iter().flat_map(|slots| {
            slots
                .iter()
                .enumerate()
                .filter(|(_, b)| **b > 0)
                .map(|(at, b)| (Kind::ALL.get(at).copied(), *b))
        })
    }
}

impl From<Kinds> for BTreeMap<String, u64> {
    fn from(kinds: Kinds) -> Self {
        kinds
            .iter()
            .map(|(kind, bytes)| (kind.map_or("other", Kind::name).to_owned(), bytes))
            .collect()
    }
}

impl From<BTreeMap<String, u64>> for Kinds {
    fn from(map: BTreeMap<String, u64>) -> Self {
        let mut kinds = Kinds::default();
        for (name, bytes) in map {
            kinds.add(Kind::from_name(&name), bytes);
        }
        kinds
    }
}

/// The folders whose room can be had back by what they are, not by
/// what they hold: the user's cache folder and trash, canonical as the
/// walk sees them, and the user's trash on a volume, known by its name at
/// the volume's top. A folder holding a `CACHEDIR.TAG` says so itself.
#[derive(Clone, Default)]
pub(crate) struct Places {
    caches: Vec<PathBuf>,
    trashes: Vec<PathBuf>,
}

impl Places {
    /// The user's: a few stats, never the volumes (`trash::trashes` reads
    /// each one's device). Each system's own: on Linux the XDG cache and
    /// freedesktop's home trash; on a Mac the user's `Library/Caches`, the
    /// XDG cache the tools there keep too (`~/.cache`), and the home
    /// `.Trash`; on Windows the temporary folder `%TMP%` or `%TEMP%`
    /// names ([`temporary_folder`]). A volume's trash is known by its name and place
    /// ([`Places::of`]).
    /// Canonical as the walk's paths are (`os_path::canonical`: on
    /// Windows without the `\\?\` the system puts before it).
    pub(crate) fn read() -> Self {
        let canonical = |path: PathBuf| skwir_core::os_path::canonical(&path).ok();
        #[cfg(target_os = "linux")]
        let (caches, trashes) = (
            vec![skwir_core::xdg::cache_home()],
            vec![skwir_platform::trash::home_trash()],
        );
        #[cfg(target_os = "macos")]
        let (caches, trashes) = (
            vec![
                skwir_core::os_path::home().map(|home| home.join("Library/Caches")),
                skwir_core::xdg::tools::cache_home(),
            ],
            vec![skwir_core::os_path::home().map(|home| home.join(".Trash"))],
        );
        #[cfg(windows)]
        let (caches, trashes): (Vec<Option<PathBuf>>, Vec<Option<PathBuf>>) =
            (vec![temporary_folder()], Vec::new());
        let mut seen = std::collections::HashSet::new();
        let mut read = |places: Vec<Option<PathBuf>>| -> Vec<PathBuf> {
            places
                .into_iter()
                .flatten()
                .filter_map(canonical)
                .filter(|place| seen.insert(place.clone()))
                .collect()
        };
        Places {
            caches: read(caches),
            trashes: read(trashes),
        }
    }

    /// The worker's tests, Unix's alone, name them.
    #[cfg(all(test, unix))]
    pub(crate) fn new(caches: Vec<PathBuf>, trashes: Vec<PathBuf>) -> Self {
        Places { caches, trashes }
    }

    /// The places known by their path, each with what it is.
    pub(crate) fn paths(&self) -> impl Iterator<Item = (&Path, Reclaim)> {
        self.caches
            .iter()
            .map(|p| (p.as_path(), Reclaim::Cache))
            .chain(self.trashes.iter().map(|p| (p.as_path(), Reclaim::Trash)))
    }

    /// What the folder at `path` is, of what can be had back: a trash
    /// named in [`Places::read`], or the user's on a volume
    /// ([`a_volumes_trash`]); else a cache named there.
    pub(crate) fn of(&self, path: &Path) -> Option<Reclaim> {
        if self.trashes.iter().any(|t| t == path) || a_volumes_trash(path) {
            Some(Reclaim::Trash)
        } else if self.caches.iter().any(|c| c == path) {
            Some(Reclaim::Cache)
        } else {
            None
        }
    }
}

/// The temporary folder the system names, where it is a folder of its
/// own. Std's `temp_dir` (`GetTempPath2W`) takes `%TMP%`, else `%TEMP%`,
/// else the user's folder, else the Windows folder, and checks none of
/// them: started with neither variable (an environment cleared by what
/// started Skwir), the whole home folder would be marked a cache. Taken
/// only where `%TMP%` or `%TEMP%` names it, and never the home folder, a
/// drive's top or the Windows folder (`%SystemRoot%`), whatever names it
/// ([`of_its_own`]). Canonical, as the walk's paths are.
#[cfg(windows)]
fn temporary_folder() -> Option<PathBuf> {
    let named = ["TMP", "TEMP"]
        .into_iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()));
    if !named {
        return None;
    }
    let canonical = |path: PathBuf| skwir_core::os_path::canonical(&path).ok();
    let temp = canonical(std::env::temp_dir())?;
    let never: Vec<PathBuf> = [
        skwir_core::os_path::home(),
        std::env::var_os("SystemRoot").map(PathBuf::from),
    ]
    .into_iter()
    .flatten()
    .filter_map(canonical)
    .collect();
    of_its_own(&temp, &never).then_some(temp)
}

/// Whether `folder` is a folder of its own: neither a volume's top, which
/// holds every folder there, nor one of `never`.
#[cfg(any(windows, test))]
fn of_its_own(folder: &Path, never: &[PathBuf]) -> bool {
    folder.parent().is_some() && !never.iter().any(|other| other == folder)
}

/// Whether the folder at `path` is the user's trash on a volume: named as
/// the system names it ([`top_named`]), at the top of its volume as the
/// mount table in memory says (`reach::volume_of`; on Windows, its
/// drive). A copy of a volume elsewhere (`robocopy D:\ E:\Backup\D`, a
/// stick copied whole) holds a folder of that name the system never
/// empties. Reads nothing; the table is asked only of a name that matched.
fn a_volumes_trash(path: &Path) -> bool {
    top_named(path)
        .is_some_and(|top| skwir_core::fs::reach::volume_of(path).as_deref() == Some(top))
}

/// Where `path` is named as the user's trash on a volume, the folder that
/// is the volume's top if it is one. Freedesktop's (Linux and the BSDs):
/// `<top>/.Trash-<uid>`, or `<uid>` in the top's shared `.Trash`
/// (`trash::named_as_trash`). A Mac's: `<uid>` in the top's `.Trashes`
/// ([`in_trashes`]), never `.Trashes` itself, which holds every user's.
/// Windows': the Recycle Bin (`$RECYCLE.BIN`, `$Recycle.Bin` on the
/// system's drive, `RECYCLER` before Vista), each user's folder in it
/// named by their security id, which the walk cannot read for another.
fn top_named(path: &Path) -> Option<&Path> {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if !skwir_platform::trash::named_as_trash(path) {
            return None;
        }
        let own = path
            .file_name()
            .is_some_and(|name| name.as_encoded_bytes().starts_with(b".Trash-"));
        if own {
            path.parent()
        } else {
            path.parent()?.parent()
        }
    }
    #[cfg(target_os = "macos")]
    {
        in_trashes(path, skwir_platform::users::me()?)
    }
    #[cfg(windows)]
    {
        if path.file_name().is_some_and(is_recycle_bin) {
            path.parent()
        } else {
            None
        }
    }
}

/// Where `path` is user `uid`'s folder in a `.Trashes` (a Mac's volume
/// trash), the folder holding that `.Trashes`. Where the user cannot list
/// `.Trashes` (on a volume that keeps permissions, as Finder makes it),
/// the walk never reaches the folder: PORTING says so.
#[cfg(any(target_os = "macos", test))]
fn in_trashes(path: &Path, uid: u64) -> Option<&Path> {
    let trashes = path.parent()?;
    (path.file_name()? == OsStr::new(&uid.to_string())
        && trashes.file_name()? == OsStr::new(".Trashes"))
    .then_some(trashes.parent()?)
}

/// Whether `name` is a Windows Recycle Bin's, in whatever case the volume
/// keeps it.
#[cfg(any(windows, test))]
fn is_recycle_bin(name: &OsStr) -> bool {
    let name = name.as_encoded_bytes();
    name.eq_ignore_ascii_case(b"$RECYCLE.BIN") || name.eq_ignore_ascii_case(b"RECYCLER")
}

/// The file that says its folder is a cache, and the test of its
/// signature: core's, which the walks that leave caches out ask too
/// (`skwir_core::walks`, ADR-125).
pub(crate) use skwir_core::walks::{CACHEDIR_TAG, tags_a_cache};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_sent_by_name_and_read_back() {
        let mut kinds = Kinds::default();
        assert_eq!(kinds.heap(), 0, "nothing kept for a folder of nothing");
        kinds.add(Some(Kind::Image), 300);
        kinds.add(None, 20);
        kinds.add(Some(Kind::Image), 100);
        let mut other = Kinds::default();
        other.add(Some(Kind::Video), 50);
        kinds.merge(&other);
        kinds.take(Some(Kind::Video), 80);
        let sent = serde_json::to_value(&kinds).unwrap();
        assert_eq!(sent, serde_json::json!({"image": 400, "other": 20}));
        let read: Kinds = serde_json::from_value(sent).unwrap();
        assert_eq!(read, kinds);
    }

    /// Windows' Recycle Bin is known by its name, in the case each volume
    /// keeps it.
    #[test]
    fn a_recycle_bin_is_known_by_its_name() {
        assert!(is_recycle_bin(OsStr::new("$RECYCLE.BIN")));
        assert!(is_recycle_bin(OsStr::new("$Recycle.Bin")));
        assert!(is_recycle_bin(OsStr::new("RECYCLER")));
        assert!(!is_recycle_bin(OsStr::new("Recycle Bin")));
        assert!(!is_recycle_bin(OsStr::new("$RECYCLE.BIN.old")));
    }

    /// A temporary folder is a cache only where it is one of its own:
    /// never a drive's top, the home folder or the Windows folder, the
    /// last two what Windows names where neither `%TMP%` nor `%TEMP%` is
    /// set.
    #[test]
    fn a_temporary_folder_is_a_cache_only_of_its_own() {
        let home = Path::new("/users/a user");
        let never = [home.to_path_buf(), PathBuf::from("/windows")];
        assert!(of_its_own(&home.join("temp"), &never));
        assert!(!of_its_own(home, &never));
        assert!(!of_its_own(Path::new("/windows"), &never));
        assert!(!of_its_own(Path::new("/"), &never));
    }

    /// On Windows the temporary folder is a cache, and each volume's
    /// Recycle Bin a trash, as the walk names them.
    #[cfg(windows)]
    #[test]
    fn windows_temporary_folder_and_recycle_bins_are_marked() {
        let places = Places::read();
        let temp = skwir_core::os_path::canonical(std::env::temp_dir()).unwrap();
        assert_eq!(places.of(&temp), Some(Reclaim::Cache));
        assert_eq!(
            places.of(Path::new(r"D:\$RECYCLE.BIN")),
            Some(Reclaim::Trash)
        );
        assert_eq!(
            places.of(Path::new(r"C:\$Recycle.Bin")),
            Some(Reclaim::Trash)
        );
        assert_eq!(places.of(Path::new(r"C:\Users")), None);
        assert_eq!(
            places.of(Path::new(r"E:\Backup\D\$RECYCLE.BIN")),
            None,
            "a drive copied elsewhere"
        );
    }

    /// Freedesktop's trash of the user's on a volume is one at the
    /// volume's top alone (`/` is one wherever the tests run): a copy of
    /// the volume elsewhere holds a folder of that name no one empties.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_volumes_trash_is_known_at_the_volumes_top_alone() {
        let places = Places::default();
        let uid = skwir_platform::users::me().unwrap().to_string();
        let own = format!(".Trash-{uid}");
        let top = Path::new("/");
        assert_eq!(places.of(&top.join(&own)), Some(Reclaim::Trash));
        assert_eq!(
            places.of(&top.join(".Trash").join(&uid)),
            Some(Reclaim::Trash)
        );
        let copied = Path::new("/backup/of a stick");
        assert_eq!(places.of(&copied.join(&own)), None);
        assert_eq!(places.of(&copied.join(".Trash").join(&uid)), None);
    }

    /// A Mac's trash of the user's on a volume is their folder in the
    /// volume's `.Trashes`, which holds every user's.
    #[test]
    fn a_macs_volume_trash_is_the_users_folder_in_trashes() {
        let top = Path::new("/Volumes/A Disk");
        let trashes = top.join(".Trashes");
        assert_eq!(in_trashes(&trashes.join("501"), 501), Some(top));
        assert_eq!(in_trashes(&trashes, 501), None, "every user's");
        assert_eq!(in_trashes(&trashes.join("502"), 501), None, "another's");
        assert_eq!(in_trashes(&top.join(".Trash/501"), 501), None);
    }

    /// On a Mac the user's folder in a `.Trashes` is a trash at a
    /// volume's top alone (`/` is one wherever the tests run).
    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_volumes_trash_is_marked_at_its_top_alone() {
        let places = Places::default();
        let uid = skwir_platform::users::me().unwrap();
        let trashes = Path::new("/.Trashes");
        assert_eq!(
            places.of(&trashes.join(uid.to_string())),
            Some(Reclaim::Trash)
        );
        assert_eq!(places.of(trashes), None, "every user's");
        assert_eq!(places.of(&trashes.join((uid + 1).to_string())), None);
        let copied = Path::new("/backup/of a disk/.Trashes");
        assert_eq!(places.of(&copied.join(uid.to_string())), None);
    }

    // Elsewhere the system's registry types a name first (ADR-037).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_is_typed_by_its_extension_once() {
        let mut types = Types::default();
        assert_eq!(types.of(OsStr::new("trip.MKV")), Some(Kind::Video));
        assert_eq!(types.of(OsStr::new("notes.md")), Some(Kind::Document));
        assert_eq!(types.of(OsStr::new("main.rs")), Some(Kind::Text));
        assert_eq!(types.of(OsStr::new("Makefile")), None);
        assert_eq!(types.of(OsStr::new(".bashrc")), None, "a hidden file's dot");
        assert_eq!(types.0.len(), 3);
        assert_eq!(types.of(OsStr::new("other.mkv")), Some(Kind::Video));
    }
}
