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
/// walk sees them, and a volume's trash, known by its name. A folder
/// holding a `CACHEDIR.TAG` says so itself.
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
    /// `.Trash`; on Windows the temporary folder the system names
    /// (`%TEMP%`). A volume's trash is known by its name ([`Places::of`]).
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
            (vec![Some(std::env::temp_dir())], Vec::new());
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
    /// named in [`Places::read`], or one of a volume known by its name
    /// (freedesktop's, `trash::named_as_trash`; [`names_a_volumes_trash`]);
    /// else a cache named there.
    pub(crate) fn of(&self, path: &Path) -> Option<Reclaim> {
        if self.trashes.iter().any(|t| t == path)
            || skwir_platform::trash::named_as_trash(path)
            || path.file_name().is_some_and(names_a_volumes_trash)
        {
            Some(Reclaim::Trash)
        } else if self.caches.iter().any(|c| c == path) {
            Some(Reclaim::Cache)
        } else {
            None
        }
    }
}

/// Whether a folder named `name` is a volume's trash as the system names
/// it, where freedesktop's are not (`trash::named_as_trash`): on Windows
/// the Recycle Bin at each volume's top (`$RECYCLE.BIN`, `$Recycle.Bin`
/// on the system's drive, `RECYCLER` before Vista), whose other users'
/// folders the walk cannot read; on a Mac a volume's `.Trashes`, each
/// user's trash there a folder of it.
fn names_a_volumes_trash(name: &OsStr) -> bool {
    #[cfg(windows)]
    {
        is_recycle_bin(name)
    }
    #[cfg(target_os = "macos")]
    {
        name == ".Trashes"
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = name;
        false
    }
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
    }

    /// On a Mac a volume's `.Trashes` is a trash, by its name.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_volumes_trashes_is_marked() {
        let places = Places::default();
        assert_eq!(
            places.of(Path::new("/Volumes/Disk/.Trashes")),
            Some(Reclaim::Trash)
        );
        assert_eq!(places.of(Path::new("/Volumes/Disk/Trashes")), None);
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
