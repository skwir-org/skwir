//! How far each document was read in Skwir's own reader (issue #90): the
//! page it was left at, which the reader opens it at again and the views
//! say with a thin bar.
//!
//! Core holds what is known in memory ([`Reading`]), for a view to ask of
//! each file it draws without calling a plugin. What makes it last is a
//! plugin's (`reading-progress`): it contributes the [`Reading`]
//! (`Registry::reading`), puts in it what it kept from an earlier run, and
//! writes down what changes. Without one, nothing is noted nor shown.
//!
//! Nothing is noted of a file on an encrypted volume (ADR-172, 4), and no
//! command says any of it: an agent is never told what the user reads.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::entry::{Entry, FileId, keys};
use crate::location::Location;

/// Where a document was left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Read {
    /// The page, from 1.
    pub page: u32,
    /// How many pages it had.
    pub pages: u32,
    /// When, in seconds since 1970.
    pub at: u64,
}

impl Read {
    /// How much of it was read, from 0 to 1.
    pub fn share(self) -> f32 {
        (self.page as f32 / self.pages.max(1) as f32).clamp(0., 1.)
    }

    /// The page to open it at now that it has `pages`: the one it was left
    /// at, or as far into it where its pages are others (a book laid out
    /// at another size, a document written again).
    pub fn page_of(self, pages: u32) -> u32 {
        let page = if pages == self.pages {
            self.page
        } else {
            (f64::from(self.page) * f64::from(pages) / f64::from(self.pages.max(1))).round() as u32
        };
        page.clamp(1, pages.max(1))
    }
}

/// What a document is known by from one run to the next, whatever its name
/// becomes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Known {
    /// Its number on its volume and when it was made, in nanoseconds since
    /// 1970: the device's number may be another once the drive is plugged
    /// in again, and a file's goes to a new file once it is deleted.
    Made { ino: u64, made: i128 },
    /// Its device and number, where its volume does not say when a file
    /// was made.
    Numbered(FileId),
    /// Its path, where numbers last no longer than the mount
    /// (`FileId::lasts`): a server's folder.
    At(PathBuf),
}

impl Known {
    /// What `entry`, at `own`, is known by: the file a link leads to. None
    /// where it is no file to read, or was not stat-ed yet.
    fn of(entry: &Entry, own: impl FnOnce() -> Option<PathBuf>) -> Option<Known> {
        if entry.is_dir() || !entry.metadata.is_hydrated() {
            return None;
        }
        let file = entry.content_file()?;
        if !file.lasts() {
            return Some(Known::At(entry.content(&own()?)?.path));
        }
        let made = entry.metadata.value(keys::CREATED).and_then(|made| {
            let made = made.as_time()?;
            Some(match made.duration_since(UNIX_EPOCH) {
                Ok(after) => after.as_nanos().cast_signed(),
                Err(before) => -before.duration().as_nanos().cast_signed(),
            })
        });
        Some(match made {
            Some(made) => Known::Made {
                ino: file.ino,
                made,
            },
            None => Known::Numbered(file),
        })
    }

    /// As it is written down; none for a path that is no text, which is
    /// known for this run alone.
    pub fn to_kept(&self) -> Option<String> {
        match self {
            Known::Made { ino, made } => Some(format!("{ino}@{made}")),
            Known::Numbered(file) => Some(format!("{}:{}", file.dev, file.ino)),
            Known::At(path) => Some(format!("path:{}", path.to_str()?)),
        }
    }

    /// What [`Known::to_kept`] wrote; none for anything else.
    pub fn from_kept(kept: &str) -> Option<Known> {
        if let Some(path) = kept.strip_prefix("path:") {
            return Some(Known::At(path.into()));
        }
        if let Some((ino, made)) = kept.split_once('@') {
            return Some(Known::Made {
                ino: ino.parse().ok()?,
                made: made.parse().ok()?,
            });
        }
        let (dev, ino) = kept.split_once(':')?;
        Some(Known::Numbered(FileId::new(
            dev.parse().ok()?,
            ino.parse().ok()?,
        )))
    }
}

/// What is known of how far documents were read, and what of it is not
/// written down yet.
pub struct Reading {
    inner: RwLock<Inner>,
    /// Takes in what is written down, where it changed since: a worker's.
    load: Box<dyn Fn() + Send + Sync>,
    /// Called once something is to be written down, on the thread that
    /// noted it (the window's): brief.
    changed: Box<dyn Fn() + Send + Sync>,
}

#[derive(Default)]
struct Inner {
    read: HashMap<Known, Read>,
    /// What changed since it was last written down: none for a document
    /// read through, or gone back to the start of.
    unsaved: HashMap<Known, Option<Read>>,
}

impl Reading {
    pub fn new(
        load: impl Fn() + Send + Sync + 'static,
        changed: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Reading {
            inner: RwLock::default(),
            load: Box::new(load),
            changed: Box::new(changed),
        }
    }

    /// Where `entry`, at `own`, was left. From memory: asked of every file
    /// a view draws.
    pub fn of(&self, entry: &Entry, own: impl FnOnce() -> Option<PathBuf>) -> Option<Read> {
        let inner = self.inner.read();
        if inner.read.is_empty() {
            return None;
        }
        inner.read.get(&Known::of(entry, own)?).copied()
    }

    /// `known` was left there, or is no longer to be remembered.
    fn note(&self, known: Known, left: Option<Read>) {
        {
            let mut inner = self.inner.write();
            let had = inner.read.get(&known).map(|read| (read.page, read.pages));
            if had == left.map(|read| (read.page, read.pages)) {
                return;
            }
            match left {
                Some(read) => inner.read.insert(known.clone(), read),
                None => inner.read.remove(&known),
            };
            inner.unsaved.insert(known, left);
        }
        (self.changed)();
    }

    /// What changed since this was last asked, for it to be written down.
    pub fn take_unsaved(&self) -> HashMap<Known, Option<Read>> {
        std::mem::take(&mut self.inner.write().unsaved)
    }

    /// `unsaved` could not be written down: to be tried again with what
    /// changed meanwhile.
    pub fn put_back(&self, unsaved: HashMap<Known, Option<Read>>) {
        let inner = &mut *self.inner.write();
        for (known, left) in unsaved {
            inner.unsaved.entry(known).or_insert(left);
        }
    }

    /// What is written down is `read`: that is what is known, with what
    /// changed here since.
    pub fn replace(&self, read: HashMap<Known, Read>) {
        let inner = &mut *self.inner.write();
        inner.read = read;
        for (known, left) in &inner.unsaved {
            match left {
                Some(read) => inner.read.insert(known.clone(), *read),
                None => inner.read.remove(known),
            };
        }
    }
}

impl App {
    /// Where the document `entry`, at `own`, was left, while a plugin
    /// remembers it. From memory.
    pub fn read_to(&self, entry: &Entry, own: impl FnOnce() -> Option<PathBuf>) -> Option<Read> {
        self.registry.reading.first()?.of(entry, own)
    }

    /// Where the document `entry`, at `own`, was left, for the reader that
    /// opens it: what is written down is read first (Skwir just started,
    /// another of its programs reads too), and the file, where its entry
    /// was only named yet. A worker's.
    pub fn left_at(&self, entry: &Entry, own: &Path) -> Option<Read> {
        let reading = self.registry.reading.first()?;
        (reading.load)();
        let stated;
        let entry = if entry.metadata.is_hydrated() {
            entry
        } else {
            stated = crate::fs::stat::stat_path(own)?;
            &stated
        };
        reading.of(entry, || Some(own.to_path_buf()))
    }

    /// The reader shows `page` of the `pages` of the document `entry`, at
    /// `own`: where it opens next time. One read through opens at its
    /// start again, as one never begun.
    pub fn note_read(&self, entry: &Entry, own: &Path, page: u32, pages: u32) {
        let Some(reading) = self.registry.reading.first() else {
            return;
        };
        let private = |path: &Path| self.is_unrecorded(&Location::from_path(path));
        if private(own) || entry.content(own).is_none_or(|file| private(&file.path)) {
            return;
        }
        let Some(known) = Known::of(entry, || Some(own.to_path_buf())) else {
            return;
        };
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let left = (page > 1 && page < pages).then_some(Read { page, pages, at });
        reading.note(known, left);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::AppConfig;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn stat(path: &Path) -> Entry {
        crate::fs::stat::stat_path(path).unwrap()
    }

    fn page(app: &App, path: &Path) -> Option<u32> {
        let read = app.read_to(&stat(path), || Some(path.to_path_buf()))?;
        Some(read.page)
    }

    #[test]
    fn a_document_is_known_by_its_file_until_it_is_read_through() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        let (book, other) = (tmp.path().join("it's a book.pdf"), tmp.path().join("b.pdf"));
        std::fs::write(&book, "1").unwrap();
        std::fs::write(&other, "2").unwrap();
        // Nothing without a plugin that remembers it.
        app.note_read(&stat(&book), &book, 7, 20);
        assert_eq!(page(&app, &book), None);

        let told = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&told);
        let reading = Arc::new(Reading::new(
            || {},
            move || {
                counted.fetch_add(1, Ordering::Relaxed);
            },
        ));
        app.registry.reading.add("keeper", Arc::clone(&reading));
        app.note_read(&stat(&book), &book, 7, 20);
        app.note_read(&stat(&book), &book, 7, 20);
        assert_eq!(told.load(Ordering::Relaxed), 1, "told once a change");
        assert_eq!((page(&app, &book), page(&app, &other)), (Some(7), None));
        let renamed = tmp.path().join("renamed.pdf");
        std::fs::rename(&book, &renamed).unwrap();
        assert_eq!(page(&app, &renamed), Some(7));
        #[cfg(unix)]
        {
            let link = tmp.path().join("link");
            std::os::unix::fs::symlink(&renamed, &link).unwrap();
            assert_eq!(page(&app, &link), Some(7), "a link is what it opens");
        }

        for (at, pages) in [(20, 20), (1, 20), (1, 1)] {
            app.note_read(&stat(&renamed), &renamed, 9, 20);
            assert_eq!(page(&app, &renamed), Some(9));
            app.note_read(&stat(&renamed), &renamed, at, pages);
            assert_eq!(page(&app, &renamed), None, "{at} of {pages}");
        }
        app.note_read(&stat(&renamed), &renamed, 9, 20);
        app.registry.remove_owner("keeper");
        assert_eq!(page(&app, &renamed), None);
    }

    /// On an encrypted volume nothing is noted, through a link kept
    /// elsewhere either.
    #[test]
    fn nothing_is_noted_on_an_encrypted_volume() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let drive = root.join("it's a drive");
        std::fs::create_dir(&drive).unwrap();
        let app = App::new(AppConfig::ephemeral(root.join("state"))).unwrap();
        (app.cache.keeper()).stand_in_at([(drive.clone(), "0011-22".to_owned())]);
        let reading = Arc::new(Reading::new(|| {}, || {}));
        app.registry.reading.add("keeper", Arc::clone(&reading));
        let (diary, beside) = (drive.join("diary.pdf"), root.join("book.pdf"));
        std::fs::write(&diary, "1").unwrap();
        std::fs::write(&beside, "2").unwrap();
        app.note_read(&stat(&diary), &diary, 3, 9);
        #[cfg(unix)]
        {
            let link = root.join("link.pdf");
            std::os::unix::fs::symlink(&diary, &link).unwrap();
            app.note_read(&stat(&link), &link, 3, 9);
        }
        assert!(reading.take_unsaved().is_empty());
        app.note_read(&stat(&beside), &beside, 3, 9);
        assert_eq!(reading.take_unsaved().len(), 1);
    }

    #[test]
    fn what_is_written_down_takes_what_changed_since() {
        let reading = Reading::new(|| {}, || {});
        let known = |ino| Known::Numbered(FileId::new(1, ino));
        let read = |page| Read {
            page,
            pages: 10,
            at: 0,
        };
        reading.note(known(1), Some(read(3)));
        reading.note(known(2), Some(read(4)));
        let unsaved = reading.take_unsaved();
        assert_eq!(unsaved.len(), 2);
        // Read on meanwhile, and another read through.
        reading.note(known(1), Some(read(5)));
        reading.note(known(2), None);
        reading.put_back(unsaved);
        reading.replace([(known(2), read(4)), (known(3), read(6))].into());
        let inner = reading.inner.read();
        let pages = |ino| inner.read.get(&known(ino)).map(|read| read.page);
        assert_eq!((pages(1), pages(2), pages(3)), (Some(5), None, Some(6)));
    }

    #[test]
    fn what_a_document_is_known_by_is_read_back() {
        for known in [
            Known::Made {
                ino: u64::MAX,
                made: -1_000_000_001,
            },
            Known::Numbered(FileId::new(64_770, 12)),
            Known::At("/srv/it's @ 3:4/é.pdf".into()),
        ] {
            let kept = known.to_kept().unwrap();
            assert_eq!(Known::from_kept(&kept), Some(known), "{kept}");
        }
        for broken in ["", "12", "a:b", "1@", "@"] {
            assert_eq!(Known::from_kept(broken), None, "{broken}");
        }
    }

    #[test]
    fn a_document_of_other_pages_opens_as_far_into_it() {
        let read = Read {
            page: 30,
            pages: 120,
            at: 0,
        };
        assert_eq!(read.page_of(120), 30);
        assert_eq!(read.page_of(60), 15);
        assert_eq!((read.page_of(1), read.page_of(0)), (1, 1));
        assert!((read.share() - 0.25).abs() < 1e-6);
    }
}
