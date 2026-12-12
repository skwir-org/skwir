//! The names the system shows folders by (ADR-139, 16): Windows' known
//! folders as Explorer names them (a `desktop.ini`'s
//! `LocalizedResourceName`), a Mac's as Finder does (a `.localized`
//! folder), so `Desktop` is shown "Bureau" where the system speaks French.
//! Wherever a folder is shown as a name (its row and tile, the sidebar, the
//! trail, a title) it is shown so, and ordered so ([`Entry::shown_name`]).
//! Its name on disk stays what a path is written with, and what is edited,
//! copied or renamed, and what Properties says; a search and a filter by
//! name match both.
//!
//! What the system names is read once, as the window's program starts, and
//! installed before any plugin or listing asks ([`install`]), where
//! `core.folder_names` is on: a change takes effect at the next start. Where
//! none is installed (Linux, where `xdg-user-dirs` makes the user's folders
//! in the user's language on disk; a test; a tool), every folder is shown
//! by its name on disk.
//!
//! A folder is known by its identity ([`of`]: what a row, a tile and the
//! order ask, a stat at hand) and by its path ([`at`]: the trail, a title,
//! the sidebar, a search walking), never read again: the system's folders
//! are a few, made with the user's account.
//!
//! [`Entry::shown_name`]: crate::Entry::shown_name

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::entry::FileId;
use crate::hashing::{Map, Set};

/// A folder the system shows by a name of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    /// Where it is, as the system names it.
    pub path: PathBuf,
    /// Its identity, a stat of it.
    pub file: FileId,
    /// What the system shows it as.
    pub shown: String,
}

/// The folders the system names, by identity and by path.
#[derive(Debug, Default)]
pub struct Shown {
    by_file: Map<FileId, Box<str>>,
    by_path: Map<PathBuf, Box<str>>,
    /// Their names on disk: a path whose last name is none of them is
    /// answered without hashing it whole.
    names: Set<OsString>,
}

impl Shown {
    pub fn new(named: impl IntoIterator<Item = Named>) -> Self {
        let mut shown = Shown::default();
        for Named {
            path,
            file,
            shown: name,
        } in named
        {
            let name: Box<str> = name.into();
            if let Some(last) = path.file_name() {
                shown.names.insert(last.to_owned());
            }
            shown.by_file.insert(file, name.clone());
            shown.by_path.insert(path, name);
        }
        shown
    }

    /// What the folder `file` is shown as, where the system names it.
    pub fn of(&self, file: FileId) -> Option<&str> {
        self.by_file.get(&file).map(AsRef::as_ref)
    }

    /// What the folder at `path` is shown as, where the system names it.
    pub fn at(&self, path: &Path) -> Option<&str> {
        let last = path.file_name()?;
        if !self.names.contains(last) {
            return None;
        }
        self.by_path.get(path).map(AsRef::as_ref)
    }

    /// The folders it names below `root`, itself included.
    pub fn below(&self, root: &Path) -> Vec<&Path> {
        self.by_path
            .keys()
            .filter(|path| path.starts_with(root))
            .map(PathBuf::as_path)
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.by_file.is_empty()
    }
}

static SHOWN: OnceLock<Shown> = OnceLock::new();

/// Install what the system shows its folders as, once, before any plugin
/// or listing asks: by the window's program as it starts. A later install
/// is ignored, as what was shown and ordered by the first stays.
pub fn install(named: Vec<Named>) {
    if !named.is_empty() {
        let _ = SHOWN.set(Shown::new(named));
    }
}

/// What the folder `file` is shown as, where the system names it.
pub fn of(file: FileId) -> Option<&'static str> {
    SHOWN.get()?.of(file)
}

/// What the folder at `path` is shown as, where the system names it.
pub fn at(path: &Path) -> Option<&'static str> {
    SHOWN.get()?.at(path)
}

/// The folders the system names below `root` (itself included): what a
/// search considers whatever an index answers, no index naming them by
/// what they are shown as.
pub fn below(root: &Path) -> Vec<&'static Path> {
    SHOWN.get().map_or_else(Vec::new, |shown| shown.below(root))
}

/// `name`, the folder at `path`'s name on disk, as it is shown.
pub fn shown_at<'a>(path: &Path, name: &'a OsStr) -> &'a OsStr {
    match at(path) {
        Some(shown) => OsStr::new(shown),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(path: &str, ino: u64, shown: &str) -> Named {
        Named {
            path: PathBuf::from(path),
            file: FileId::new(7, ino),
            shown: shown.to_owned(),
        }
    }

    /// A folder the system names is found by its identity and by its path;
    /// another, of the same name elsewhere or of another identity, is not.
    #[test]
    fn a_named_folder_is_found_by_identity_and_by_path() {
        let shown = Shown::new([
            named("/home/someone/Desktop", 10, "Bureau"),
            named("/home/someone/Downloads", 11, "Téléchargements"),
        ]);
        assert_eq!(shown.of(FileId::new(7, 10)), Some("Bureau"));
        assert_eq!(shown.of(FileId::new(8, 10)), None);
        assert_eq!(
            shown.at(Path::new("/home/someone/Downloads")),
            Some("Téléchargements")
        );
        assert_eq!(shown.at(Path::new("/elsewhere/Desktop")), None);
        assert_eq!(shown.at(Path::new("/home/someone/Music")), None);
        assert_eq!(shown.at(Path::new("/")), None);
        let mut below = shown.below(Path::new("/home/someone"));
        below.sort();
        assert_eq!(
            below,
            [
                Path::new("/home/someone/Desktop"),
                Path::new("/home/someone/Downloads")
            ]
        );
        assert!(shown.below(Path::new("/home/someone/Desk")).is_empty());
        assert!(Shown::new([]).is_empty());
    }
}
