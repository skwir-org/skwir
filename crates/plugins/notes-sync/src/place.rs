//! The folder the machines share (ADR-181, 2): in it, for each folder
//! synced, one notes file a machine, which that machine alone writes. So
//! no sync tool ever has two versions of a file to settle, and what
//! carries the folder is the user's to choose. What the machines know of a
//! file is the later of each note over all of them, this machine's own
//! file among them; each writes all it knows, so the file of a machine
//! gone for good may be deleted once the others met it.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use skwir_core::words;
use skwir_core::words::Name;

use crate::file::{self, Line, NotesFile};
use crate::turn::Turn;

pub(crate) const EXTENSION: &str = ".jsonl";

/// The largest notes file read: a line a file, a million files.
const LIMIT: u64 = 512 << 20;

/// Files by name, each its size and when it was written.
pub(crate) type Stamps = BTreeMap<OsString, (u64, Option<SystemTime>)>;

/// Where one folder's notes files are.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place<'a> {
    /// The folder the machines share.
    pub dir: &'a Path,
    /// The name every machine gives the folder synced.
    pub name: &'a str,
    /// This machine, as its files are named.
    pub machine: &'a str,
}

/// What the notes files say.
#[derive(Debug, Default)]
pub(crate) struct There {
    /// The later of each note over every file, this machine's included.
    pub lines: BTreeMap<String, Line>,
    /// This machine's file, as it stands.
    pub own: Option<NotesFile>,
    /// The other machines whose files were read.
    pub others: Vec<String>,
    /// Why some files could not be: they stop no other.
    pub wrong: Vec<anyhow::Error>,
}

/// Whether two names are one folder's: a Mac's spelling and another
/// system's, whatever the case, as a disk that ignores it names them.
pub(crate) fn same_name(a: &str, b: &str) -> bool {
    named(a) == named(b)
}

pub(crate) fn named(name: &str) -> String {
    file::key(name).to_lowercase()
}

impl Place<'_> {
    /// This machine's file.
    pub(crate) fn own(&self) -> PathBuf {
        let (name, machine) = (file::key(self.name), self.machine);
        self.dir.join(format!("{name}.{machine}{EXTENSION}"))
    }

    /// Whether a file named `name` may be one of the folder's: its first
    /// line then says whose it is.
    fn maybe(&self, name: &str) -> bool {
        named(name)
            .strip_prefix(&named(self.name))
            .is_some_and(|rest| rest.starts_with('.') && rest.ends_with(EXTENSION))
    }

    /// Read every machine's file. On a worker, in the folder's lane.
    ///
    /// # Errors
    /// When the folder is there and cannot be listed, or this machine's
    /// own file is a later version's.
    pub(crate) fn read(&self) -> anyhow::Result<There> {
        let mut there = There::default();
        let own = self.own();
        let names = match std::fs::read_dir(self.dir) {
            Ok(names) => names,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(there),
            Err(error) => return Err(unread(self.dir, &error)),
        };
        let mut paths: Vec<PathBuf> = names
            .flatten()
            .filter(|entry| entry.file_name().to_str().is_some_and(|n| self.maybe(n)))
            .map(|entry| entry.path())
            .collect();
        // A disk may give this machine's file back spelled otherwise (NFD).
        paths.retain(|path| !same_path(path, &own));
        paths.sort_unstable();
        // A link in its place is none of Skwir's making ([`replace`]).
        if !is_link(&own)
            && let Some(file) = read(&own, true)?
        {
            anyhow::ensure!(file.version <= file::VERSION, later(&own));
            there.take(file.lines.clone());
            there.own = Some(file);
        }
        for path in paths {
            match read(&path, false) {
                Ok(Some(file)) if !same_name(&file.folder, self.name) => {}
                Ok(Some(file)) if file.version > file::VERSION => {
                    there.wrong.push(later(&path));
                }
                Ok(Some(file)) => {
                    there.take(file.lines);
                    there.others.push(file.machine);
                }
                Ok(None) => {}
                Err(error) => there.wrong.push(error),
            }
        }
        Ok(there)
    }

    /// The other machines' files as they stand, none of them read: what
    /// tells whether one was written since. `None` where the folder is not
    /// there or cannot be listed.
    pub(crate) fn stamps(&self) -> Option<Stamps> {
        let own = self.own();
        let mut stamps = Stamps::new();
        for entry in std::fs::read_dir(self.dir).ok()?.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let tags = crate::tags::own(self.dir, self.machine);
            let ours = |name| self.maybe(name) || crate::tags::is_file(name);
            if !name.to_str().is_some_and(ours) || same_path(&path, &own) || path == tags {
                continue;
            }
            // A link's file, which is what is read.
            if let Ok(meta) = std::fs::metadata(&path) {
                stamps.insert(name, (meta.len(), meta.modified().ok()));
            }
        }
        Some(stamps)
    }

    /// This machine's files as they stand, the tags' too: what tells
    /// whether a pass wrote one.
    pub(crate) fn own_stamps(&self) -> Stamps {
        let own = [self.own(), crate::tags::own(self.dir, self.machine)];
        let stamp = |path: PathBuf| {
            let meta = std::fs::metadata(&path).ok()?;
            Some((path.into_os_string(), (meta.len(), meta.modified().ok())))
        };
        own.into_iter().filter_map(stamp).collect()
    }

    /// Write this machine's file: what it and every other say, and
    /// `known`, the later of each note. Left as it is where it says so
    /// already: a sync tool would take it for changed.
    ///
    /// # Errors
    /// When the shared folder is not there (nor the one it is made in), or
    /// the file cannot be written.
    pub(crate) fn write(&self, known: &BTreeMap<String, Line>) -> anyhow::Result<()> {
        let _turn = changing(self.dir);
        made(self.dir)?;
        let there = self.read()?;
        let own = self.own();
        let mut all = NotesFile {
            folder: file::key(self.name),
            machine: self.machine.to_owned(),
            header: there
                .own
                .as_ref()
                .map(|f| f.header.clone())
                .unwrap_or_default(),
            lines: there.lines,
            ..NotesFile::default()
        };
        all.take(known.clone());
        all.lines.retain(|_, line| !line.is_empty());
        if there.own.as_ref() == Some(&all) {
            return Ok(());
        }
        replace(&own, &file::write(&all)).map_err(|e| unwritten(&own, &e))
    }
}

/// Held while a file of the sync folder `dir` is written: the user's
/// command does not run then, nor another writes one.
pub(crate) fn changing(dir: &Path) -> Turn {
    let longest = crate::carry::LONGEST + Duration::from_secs(10);
    Turn::wait(&crate::turn::place(dir), longest, None)
}

/// Make the shared folder where it is not there: once, by the first
/// machine; never the folders above it, as a server's not mounted would be
/// made on this disk.
///
/// # Errors
/// When the folder above it is not there, or it cannot be made.
pub(crate) fn made(dir: &Path) -> anyhow::Result<()> {
    if !dir.is_dir() {
        anyhow::ensure!(dir.parent().is_some_and(Path::is_dir), gone(dir));
        std::fs::create_dir(dir).map_err(|e| unwritten(dir, &e))?;
    }
    Ok(())
}

impl There {
    fn take(&mut self, lines: BTreeMap<String, Line>) {
        for (key, line) in lines {
            self.lines.entry(key).or_default().take(line);
        }
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    let name = |p: &Path| p.file_name().and_then(|n| n.to_str()).map(named);
    name(a) == name(b)
}

/// The notes file `path`, `None` for no file. `own`: this machine's, cut
/// short or not a notes file any more, is none: what it said is known, and
/// it is written again whole.
fn read(path: &Path, own: bool) -> anyhow::Result<Option<NotesFile>> {
    let bytes = match skwir_core::fs::file::read_regular(path, LIMIT) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unread(path, &error)),
    };
    match file::parse(&bytes) {
        Ok(file) => Ok(Some(file)),
        Err(_) if own => Ok(None),
        Err(reason) => Err(words!(
            notes_sync_file_wrong = "{ $file }: { $reason }",
            file = path,
            reason = reason,
            note = "An error: a machine's notes file in the sync folder could not be read. file: its path; reason: what is wrong with it."
        )
        .into()),
    }
}

/// Write `text` as `file`, this machine's. A link found there, which
/// whoever writes in the sync folder may have made, is replaced, never
/// followed: it would have Skwir write over any file of the user's.
pub(crate) fn replace(file: &Path, text: &str) -> std::io::Result<()> {
    if is_link(file) {
        std::fs::remove_file(file)?;
    }
    skwir_core::notes::raw::replace(file, text.as_bytes())
}

pub(crate) fn is_link(file: &Path) -> bool {
    std::fs::symlink_metadata(file).is_ok_and(|meta| meta.is_symlink())
}

pub(crate) fn later(file: &Path) -> anyhow::Error {
    words!(
        notes_sync_later =
            "{ $file } was written by a later version of Skwir: update Skwir to sync it",
        file = file,
        note = "An error: a machine's notes file of a later format. file: its path."
    )
    .into()
}

pub(crate) fn unread(path: &Path, error: &std::io::Error) -> anyhow::Error {
    words!(
        notes_sync_file_unread = "{ $file } could not be read: { $error }",
        file = path,
        error = error.to_string(),
        note = "An error: the sync folder, or a machine's notes file in it, could not be read. file: its path; error: what the system said."
    )
    .into()
}

pub(crate) fn unwritten(path: &Path, error: &std::io::Error) -> anyhow::Error {
    words!(
        notes_sync_file_unwritten = "{ $file } could not be written: { $error }",
        file = path,
        error = error.to_string(),
        note = "An error: this machine's notes file in the sync folder could not be written, or the sync folder made. file: its path; error: what the system said."
    )
    .into()
}

/// Why nothing is written where the shared folder is not: a server's not
/// mounted, a drive not plugged in.
pub(crate) fn gone(dir: &Path) -> anyhow::Error {
    words!(
        notes_sync_place_gone = "the sync folder { $folder } is not there: connect its server or plug in its drive, then sync again",
        folder = Name::of(dir),
        note = "Why a folder's notes cannot be synced. folder: the sync folder's name. Begins in lower case."
    )
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at<'a>(dir: &'a Path, name: &'a str, machine: &'a str) -> Place<'a> {
        Place { dir, name, machine }
    }

    fn rated(key: &str, rating: u64, at: u64) -> BTreeMap<String, Line> {
        let line = Line {
            rating: file::Stamped::changed(Some(rating), at, 0),
            ..Line::default()
        };
        BTreeMap::from([(key.to_owned(), line)])
    }

    /// Each machine writes its own file and reads them all, the later of
    /// each note; one of another folder whose name begins alike is not
    /// read, and a sync tool's copy of one is, which says nothing new.
    #[test]
    fn machines_read_each_other_s_files_and_write_their_own() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("it's shared");
        let (a, b) = (at(&dir, "Été", "a-1"), at(&dir, "E\u{301}TE\u{301}", "b-2"));
        a.write(&rated("x", 4, 10)).unwrap();
        b.write(&rated("x", 8, 20)).unwrap();
        at(&dir, "Été.old", "a-1").write(&rated("y", 2, 5)).unwrap();
        let there = a.read().unwrap();
        assert_eq!(there.lines["x"].rating.value, Some(8));
        assert_eq!(there.lines.len(), 1);
        assert_eq!(there.others, ["b-2"]);
        assert_eq!(there.own.unwrap().lines["x"].rating.value, Some(4));
        // It writes all it knows: the other's file may go.
        a.write(&BTreeMap::new()).unwrap();
        std::fs::remove_file(b.own()).unwrap();
        assert_eq!(a.read().unwrap().lines["x"].rating.value, Some(8));
        let copy = dir.join("Été.b-2.sync-conflict-20261231-101010-ABCDEFG.jsonl");
        std::fs::copy(a.own(), copy).unwrap();
        assert_eq!(a.read().unwrap().lines["x"].rating.value, Some(8));
    }

    /// Written again only where it says something new.
    #[test]
    fn a_file_that_says_it_all_is_not_written_again() {
        let tmp = tempfile::tempdir().unwrap();
        let a = at(tmp.path(), "p", "a-1");
        a.write(&rated("x", 4, 10)).unwrap();
        let was = std::fs::metadata(a.own()).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        a.write(&rated("x", 2, 9)).unwrap();
        let now = std::fs::metadata(a.own()).unwrap().modified().unwrap();
        assert_eq!(was, now);
    }

    /// Another machine's file cut short, or a later version's, is said and
    /// stops no other; this machine's own is written again.
    #[test]
    fn a_file_not_read_stops_no_other() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (at(tmp.path(), "p", "a-1"), at(tmp.path(), "p", "b-2"));
        b.write(&rated("x", 4, 10)).unwrap();
        std::fs::write(tmp.path().join("p.c-3.jsonl"), "{\"skwir-no").unwrap();
        let later = "{\"skwir-notes\":9,\"folder\":\"p\",\"machine\":\"d-4\"}\nnew\n";
        std::fs::write(tmp.path().join("p.d-4.jsonl"), later).unwrap();
        std::fs::write(a.own(), "{\"skw").unwrap();
        let there = a.read().unwrap();
        assert_eq!(there.wrong.len(), 2);
        assert!(there.own.is_none());
        assert_eq!(there.lines["x"].rating.value, Some(4));
        a.write(&BTreeMap::new()).unwrap();
        assert_eq!(a.read().unwrap().own.unwrap().lines.len(), 1);
        // Its own of a later version is never written over.
        std::fs::write(a.own(), later).unwrap();
        assert!(a.read().is_err() && a.write(&BTreeMap::new()).is_err());
    }

    /// A link planted in this machine's file's place is neither read nor
    /// followed: what it leads to stays as it is.
    #[cfg(unix)]
    #[test]
    fn a_link_in_the_place_of_its_file_is_not_followed() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("shared");
        std::fs::create_dir(&dir).unwrap();
        let mine = tmp.path().join("a file of the user's");
        std::fs::write(&mine, "kept").unwrap();
        let a = at(&dir, "p", "a-1");
        std::os::unix::fs::symlink(&mine, a.own()).unwrap();
        assert!(a.read().unwrap().own.is_none());
        a.write(&rated("x", 4, 10)).unwrap();
        assert_eq!(std::fs::read_to_string(&mine).unwrap(), "kept");
        assert!(!is_link(&a.own()));
        assert_eq!(a.read().unwrap().own.unwrap().lines.len(), 1);
    }

    /// The folders above the shared one are never made: a server's not
    /// mounted would be made on this disk.
    #[test]
    fn the_shared_folder_is_made_in_one_that_is_there() {
        let tmp = tempfile::tempdir().unwrap();
        let far = tmp.path().join("server/Skwir");
        assert!(at(&far, "p", "a-1").write(&rated("x", 4, 1)).is_err());
        assert!(!far.exists());
    }
}
