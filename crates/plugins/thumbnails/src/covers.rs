//! A folder's cover (ADR-177): its thumbnail, made of pictures from inside
//! it. The window asks a folder's picture as a file's, typed
//! [`thumbs::FOLDER`] with the version of what covers are made of
//! (`Thumbnails::folder_type`); this provider alone takes it, lists the
//! folder once and has the pictures it chose made by every provider
//! (`Thumbnails::made_now`), which keeps them as it keeps any file's.

use std::cmp::Ordering;
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::sync::{Arc, Weak};

use skwir_core::CancelToken;
use skwir_core::entry::{Entry, EntryId, EntryKind, keys};
use skwir_core::fs::{Dir, stat_entry};
use skwir_core::stand_ins::{StandIns, lowered_into};
use skwir_core::thumbs::{
    self, Image, Stage, ThumbRequest, ThumbSize, ThumbnailProvider, Thumbnails,
};
use skwir_platform::mime::{self, Kind};

/// The setting: what a folder in the grid is shown by.
pub(crate) const KEY: &str = "thumbnails.folder_covers";
/// Its choices, as kept.
pub(crate) const INSIDE: &str = "inside";
pub(crate) const COVER: &str = "cover";
pub(crate) const OFF: &str = "off";

/// What a folder is shown by, as the setting says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Its cover, else pictures from inside it, else from its first
    /// folder's.
    Inside,
    /// Its cover alone.
    Cover,
    /// Its icon: no folder is taken.
    Off,
}

impl Mode {
    pub(crate) fn of(value: Option<&str>) -> Self {
        match value {
            Some(COVER) => Mode::Cover,
            Some(OFF) => Mode::Off,
            _ => Mode::Inside,
        }
    }
}

/// How many pictures a cover tried may be: a file whose picture no
/// provider makes (a damaged one) gives way to the next.
const TRIED: usize = 8;

pub(crate) struct Covers {
    pub(crate) mode: Mode,
    /// The names of the files that stand for a folder (`stand_ins`).
    pub(crate) names: Option<StandIns>,
    /// What makes the pictures it is made of: the service it is a provider
    /// of, so never kept alive by it.
    pub(crate) thumbnails: Weak<Thumbnails>,
}

impl ThumbnailProvider for Covers {
    fn id(&self) -> &'static str {
        "folder-covers"
    }

    fn stage(&self) -> Stage {
        Stage::Generate
    }

    fn accepts(&self, req: &ThumbRequest) -> bool {
        self.mode != Mode::Off && thumbs::is_folder(req) && req.entry.path.is_absolute()
    }

    fn thumbnail(&self, req: &ThumbRequest, cancel: &CancelToken) -> anyhow::Result<Option<Image>> {
        let Some(thumbnails) = self.thumbnails.upgrade() else {
            return Ok(None);
        };
        let made = Making {
            thumbnails: &thumbnails,
            names: self.names.as_ref(),
            mode: self.mode,
            size: req.size,
            cancel,
        };
        Ok(made.cover(&req.entry.path, true))
    }
}

/// One cover being made.
struct Making<'a> {
    thumbnails: &'a Thumbnails,
    names: Option<&'a StandIns>,
    mode: Mode,
    size: ThumbSize,
    cancel: &'a CancelToken,
}

/// What one read of a folder found for its cover.
#[derive(Default)]
struct Found {
    /// The files of a name the list gives, by its place in the list.
    named: Vec<(usize, OsString)>,
    /// The first pictures by the collation, by their names: none of the
    /// above.
    pictures: Vec<OsString>,
    /// The first folder by the collation, a package aside.
    folder: Option<OsString>,
    /// Whether it holds anything but folders, hidden files aside.
    files: bool,
}

impl Making<'_> {
    /// The cover of the folder at `path`: from its folders too where
    /// `down` and it holds nothing else.
    fn cover(&self, path: &Path, down: bool) -> Option<Image> {
        let dir = Dir::open(path).ok()?;
        let found = self.read(&dir)?;
        if self.cancel.is_cancelled() {
            return None;
        }
        // Its cover, the first of the names that is a picture one makes.
        for (_, name) in &found.named {
            if let Some(picture) = self.picture(&dir, path, name, self.size) {
                return Some(picture);
            }
        }
        if self.mode == Mode::Cover {
            return None;
        }
        // One where the tile is small; four, as quarters, where it is not
        // and there are four.
        let wanted = match self.size {
            ThumbSize::Normal => 1,
            ThumbSize::Large => 4,
        };
        let mut made = Vec::with_capacity(wanted);
        // Four are drawn smaller: each asked at the size of the cover, so
        // a quarter is cut from a picture twice as large as it shows.
        for name in &found.pictures {
            if made.len() == wanted || self.cancel.is_cancelled() {
                break;
            }
            made.extend(self.picture(&dir, path, name, self.size));
        }
        match made.len() {
            0 => {}
            4 => return quarters(&made, self.size.pixels()),
            _ => return made.into_iter().next(),
        }
        // Folders alone: its first folder's, one level down, on the
        // folder's own volume: a mount there (a server, an automount) is
        // never read for the cover of the folder above it, whatever its
        // thumbnails' rule (`docs/invariants/remote.md`). A stat does not
        // mount an automount point.
        if down
            && !found.files
            && let Some(folder) = found.folder
            && on_its_volume(&dir, &folder)
        {
            return self.cover(&path.join(folder), false);
        }
        None
    }

    /// Read the folder's names once: the files of the names listed, the
    /// first pictures and the first folder by the collation, hidden ones
    /// left out. The pictures are typed by their names in the database
    /// (a hundred thousand cost a few hundred questions, `mime::by_names`);
    /// what is made of them is typed by what they are (`mime::of_entry`).
    fn read(&self, dir: &Dir) -> Option<Found> {
        let mut found = Found::default();
        let mut files = Vec::new();
        let mut lower = String::new();
        for (read, listed) in dir.read().ok()?.enumerate() {
            // A folder of a hundred thousand names is let go of as soon as
            // its tile is.
            if read % 512 == 511 && self.cancel.is_cancelled() {
                return None;
            }
            let Ok(listed) = listed else { continue };
            let hidden = listed.hidden || listed.name.as_encoded_bytes().starts_with(b".");
            // A name the list gives is a cover hidden or not (`.folder.png`,
            // as the folder's preview takes it); the pictures from inside
            // leave hidden ones out.
            if hidden && !matches!(listed.kind, EntryKind::File | EntryKind::Symlink) {
                continue;
            }
            match listed.kind {
                EntryKind::Directory => {
                    if found
                        .folder
                        .as_ref()
                        .is_none_or(|first| first_by_collation(&listed.name, first))
                        && !skwir_core::package::named(&listed.name)
                    {
                        found.folder = Some(listed.name);
                    }
                    continue;
                }
                EntryKind::File | EntryKind::Symlink => found.files |= !hidden,
                // A pipe or a device is never read (`EntryKind::is_special`).
                _ => {
                    found.files = true;
                    continue;
                }
            }
            if let (Some(names), Some(name)) = (self.names, listed.name.to_str()) {
                lowered_into(name, &mut lower);
                if let Some(at) = names.rank(&lower) {
                    found.named.push((at, listed.name));
                    continue;
                }
            }
            if hidden {
                continue;
            }
            // A link is a picture by what it leads to: only the names the
            // list gives are followed.
            if self.mode == Mode::Inside && listed.kind == EntryKind::File {
                files.push(listed.name);
            }
        }
        found.named.sort_by(|(a, a_name), (b, b_name)| {
            a.cmp(b)
                .then_with(|| skwir_core::collate::compare(a_name, b_name))
        });
        found.named.truncate(TRIED);
        let typed = mime::by_names(files.iter().map(OsString::as_os_str));
        let pictures = files
            .into_iter()
            .zip(typed)
            .filter(|(_, mime)| {
                mime.as_ref()
                    .is_some_and(|mime| mime::is_kind(mime, Kind::Image))
            })
            .map(|(name, _)| name);
        found.pictures = first(pictures, TRIED);
        Some(found)
    }

    /// The picture of the file `name` in `dir`, at `size`, if a provider
    /// makes one: stat-ed, typed by what it is (a link by what it leads
    /// to), never a folder, a package or a special file.
    fn picture(&self, dir: &Dir, path: &Path, name: &OsStr, size: ThumbSize) -> Option<Image> {
        let mut entry = Entry::new(EntryId::UNKNOWN, name, EntryKind::Unknown);
        if !stat_entry(dir, &mut entry) || entry.is_dir() {
            return None;
        }
        // A link that leads off the folder's volume is not read for its
        // cover, as a folder below is not (`on_its_volume`).
        if let Some(target) = &entry.target
            && dir.device().ok() != Some(target.id.dev)
        {
            return None;
        }
        let typed = mime::of_entry(&entry)?;
        if !mime::is_kind(&typed, Kind::Image) {
            return None;
        }
        let content = entry.content(&path.join(name))?;
        let req = ThumbRequest {
            entry: content,
            mime: Some(Arc::from(typed.as_str())),
            mtime: entry
                .metadata
                .value(keys::MODIFIED)
                .and_then(skwir_core::Value::as_time),
            size,
        };
        let made = self.thumbnails.made_now(&req, self.cancel).ok()??;
        made.is_whole().then(|| (*made).clone())
    }
}

/// Whether the folder `name` in `dir` is on `dir`'s volume: no mount point,
/// stat-ed without following it.
fn on_its_volume(dir: &Dir, name: &OsStr) -> bool {
    let mut entry = Entry::new(EntryId::UNKNOWN, name, EntryKind::Unknown);
    stat_entry(dir, &mut entry)
        && entry.kind == EntryKind::Directory
        && dir.device().is_ok_and(|device| device == entry.file().dev)
}

/// Whether `name` comes before `first` by the collation.
fn first_by_collation(name: &OsStr, first: &OsStr) -> bool {
    skwir_core::collate::compare(name, first) == Ordering::Less
}

/// The first `count` of `names` by the collation, in its order: kept as
/// they come, each compared with the last kept, so a folder of a hundred
/// thousand costs about as many comparisons, never a sort of them all.
fn first(names: impl Iterator<Item = OsString>, count: usize) -> Vec<OsString> {
    let mut kept: Vec<OsString> = Vec::with_capacity(count + 1);
    for name in names {
        if kept.len() == count
            && !kept
                .last()
                .is_some_and(|last| first_by_collation(&name, last))
        {
            continue;
        }
        let at = kept.partition_point(|kept| !first_by_collation(&name, kept));
        kept.insert(at, name);
        kept.truncate(count);
    }
    kept
}

/// Four pictures as the quarters of one square `side` pixels wide, each
/// cut to a square from its middle, a thin clear line between them.
fn quarters(pictures: &[Image], side: u32) -> Option<Image> {
    let gap = (side / 64).max(1);
    let cell = (side - gap) / 2;
    let mut out = image::RgbaImage::new(side, side);
    for (at, picture) in (0u32..).zip(pictures.iter().take(4)) {
        let source =
            image::RgbaImage::from_raw(picture.width, picture.height, picture.rgba.to_vec())?;
        let short = picture.width.min(picture.height);
        let square = image::imageops::crop_imm(
            &source,
            (picture.width - short) / 2,
            (picture.height - short) / 2,
            short,
            short,
        )
        .to_image();
        let small =
            image::imageops::resize(&square, cell, cell, image::imageops::FilterType::Triangle);
        let (x, y) = ((at % 2) * (side - cell), (at / 2) * (side - cell));
        image::imageops::replace(&mut out, &small, i64::from(x), i64::from(y));
    }
    Some(Image {
        width: side,
        height: side,
        rgba: Arc::from(out.into_raw()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::FileId;
    use skwir_core::op::EntryRef;
    use skwir_core::scheduler::Scheduler;

    /// Draws a picture file as the color its first four bytes say.
    struct Painter;

    impl ThumbnailProvider for Painter {
        fn id(&self) -> &'static str {
            "painter"
        }
        fn accepts(&self, req: &ThumbRequest) -> bool {
            req.mime
                .as_deref()
                .is_some_and(|mime| mime.starts_with("image/"))
        }
        fn thumbnail(&self, req: &ThumbRequest, _: &CancelToken) -> anyhow::Result<Option<Image>> {
            let bytes = std::fs::read(&req.entry.path)?;
            let side = req.size.pixels();
            Ok(Some(Image {
                width: side,
                height: side / 2,
                rgba: Arc::from(bytes[..4].repeat((side * side / 2) as usize)),
            }))
        }
    }

    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const GREY: [u8; 4] = [90, 90, 90, 255];
    const WHITE: [u8; 4] = [255, 255, 255, 255];

    /// A folder of the files named, each holding its color; a name with a
    /// slash is in a folder of its own.
    fn folder(files: &[(&str, [u8; 4])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, color) in files {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, color).unwrap();
        }
        dir
    }

    fn service(mode: Mode) -> Arc<Thumbnails> {
        let thumbnails = Thumbnails::new(Scheduler::new(2));
        thumbnails.register("test", Arc::new(Painter));
        thumbnails.register(
            "test",
            Arc::new(Covers {
                mode,
                names: StandIns::of_names(skwir_core::stand_ins::DEFAULT),
                thumbnails: Arc::downgrade(&thumbnails),
            }),
        );
        thumbnails
    }

    /// The cover of `dir` at `size`, as the window asks for it.
    fn cover(thumbnails: &Thumbnails, dir: &Path, size: ThumbSize) -> Option<Arc<Image>> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let ino = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let req = ThumbRequest {
            entry: EntryRef::new(FileId::new(77, ino), dir),
            mime: Some(thumbnails.folder_type()),
            mtime: None,
            size,
        };
        thumbnails.made_now(&req, &CancelToken::new()).unwrap()
    }

    fn at(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * image.width + x) * 4) as usize;
        <[u8; 4]>::try_from(&image.rgba[i..i + 4]).unwrap()
    }

    /// The corners of a cover of four: each its quarter's color.
    fn corners(image: &Image) -> [[u8; 4]; 4] {
        let far = image.width - 8;
        [
            at(image, 8, 8),
            at(image, far, 8),
            at(image, 8, far),
            at(image, far, far),
        ]
    }

    /// A folder's cover is a picture of a name the list gives, whatever
    /// its letter case and whatever pictures come before it; a README is
    /// no picture.
    #[test]
    fn a_folder_is_shown_by_its_cover_first() {
        let dir = folder(&[
            ("a.png", RED),
            ("b.png", GREEN),
            ("README.md", WHITE),
            ("COVER.png", BLUE),
        ]);
        let thumbnails = service(Mode::Inside);
        for size in [ThumbSize::Normal, ThumbSize::Large] {
            let made = cover(&thumbnails, dir.path(), size).unwrap();
            assert_eq!(at(&made, 1, 1), BLUE, "{size:?}");
        }
        // Its cover alone: the same.
        let made = cover(&service(Mode::Cover), dir.path(), ThumbSize::Normal).unwrap();
        assert_eq!(at(&made, 1, 1), BLUE);
        // A hidden name the list gives is a cover too, as the folder's
        // preview takes it; other hidden files are passed over.
        let hidden = folder(&[("a.png", RED), (".folder.png", GREEN)]);
        let made = cover(&thumbnails, hidden.path(), ThumbSize::Normal).unwrap();
        assert_eq!(at(&made, 1, 1), GREEN);
    }

    /// Without one, its first picture by name where the tile is small, its
    /// first four as quarters where it is large; hidden files, what is no
    /// picture and links are passed over.
    #[test]
    fn a_folder_is_shown_by_its_first_pictures() {
        let dir = folder(&[
            ("e.png", WHITE),
            ("c.png", BLUE),
            (".a.png", WHITE),
            ("a.png", RED),
            ("d.png", GREY),
            ("b.png", GREEN),
            ("a.txt", WHITE),
        ]);
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.path().join("e.png"), dir.path().join("0.png")).unwrap();
        let thumbnails = service(Mode::Inside);
        let one = cover(&thumbnails, dir.path(), ThumbSize::Normal).unwrap();
        assert_eq!(at(&one, 1, 1), RED);
        assert_eq!((one.width, one.height), (128, 64), "as the picture is");
        let four = cover(&thumbnails, dir.path(), ThumbSize::Large).unwrap();
        assert_eq!((four.width, four.height), (256, 256));
        assert_eq!(corners(&four), [RED, GREEN, BLUE, GREY]);
        // Three: one, not three quarters and a hole.
        let three = folder(&[("a.png", RED), ("b.png", GREEN), ("c.png", BLUE)]);
        let made = cover(&thumbnails, three.path(), ThumbSize::Large).unwrap();
        assert_eq!(at(&made, 1, 1), RED);
        assert_eq!(made.height, 128);
        // Its cover only: none.
        assert!(cover(&service(Mode::Cover), dir.path(), ThumbSize::Normal).is_none());
    }

    /// A folder of folders is shown by its first folder's pictures, one
    /// level down; one that holds a file too, or folders of folders, by
    /// its icon.
    #[test]
    fn a_folder_of_folders_is_shown_by_its_first() {
        let dir = folder(&[("b/x.png", RED), ("a/y.png", GREEN), ("c/z/deep.png", BLUE)]);
        let thumbnails = service(Mode::Inside);
        let made = cover(&thumbnails, dir.path(), ThumbSize::Normal).unwrap();
        assert_eq!(at(&made, 1, 1), GREEN);
        std::fs::write(dir.path().join("notes.txt"), "a file").unwrap();
        assert!(cover(&thumbnails, dir.path(), ThumbSize::Normal).is_none());
        let deeper = folder(&[("a/b/y.png", GREEN)]);
        assert!(cover(&thumbnails, deeper.path(), ThumbSize::Normal).is_none());
    }

    /// Off, no folder is taken; and a folder is never one of the desktop's
    /// cache, which keeps the pictures of files for every program.
    #[test]
    fn a_folder_s_cover_is_asked_of_covers_alone() {
        let thumbnails = service(Mode::Inside);
        let dir = folder(&[("a.png", RED)]);
        let req = ThumbRequest {
            entry: EntryRef::new(FileId::new(78, 1), dir.path()),
            mime: Some(thumbnails.folder_type()),
            mtime: None,
            size: ThumbSize::Normal,
        };
        let off = Covers {
            mode: Mode::Off,
            names: None,
            thumbnails: Arc::downgrade(&thumbnails),
        };
        assert!(!off.accepts(&req));
        assert!(!Painter.accepts(&req));
        let cache = tempfile::tempdir().unwrap();
        let desktop = skwir_platform::thumb_providers::FreedesktopCache::at(
            skwir_platform::thumbnails::ThumbCache::at(cache.path()),
            true,
        );
        assert!(!desktop.accepts(&req));
        assert!(!desktop.failed_before(&req));
        // What covers are made of changed: another key.
        let before = req.key();
        thumbnails.covers_changed();
        let again = ThumbRequest {
            mime: Some(thumbnails.folder_type()),
            ..req
        };
        assert!(skwir_core::thumbs::is_folder(&again));
        assert_ne!(again.key(), before);
    }

    /// The first names by the collation are kept in its order, whatever
    /// the order they come in.
    #[test]
    fn the_first_pictures_are_the_collation_s() {
        let names = ["d.jpg", "b.jpg", "e.jpg", "a.jpg", "f.jpg", "c.jpg"].map(OsString::from);
        let kept = first(names.into_iter(), 3);
        let expected: Vec<OsString> = ["a.jpg", "b.jpg", "c.jpg"].map(OsString::from).into();
        assert_eq!(kept, expected);
        assert!(first(std::iter::empty(), 4).is_empty());
    }

    /// Four pictures are four quarters of the side asked, each its own
    /// picture's middle.
    #[test]
    fn four_pictures_are_quarters() {
        let solid = |rgba: [u8; 4], width: u32, height: u32| Image {
            width,
            height,
            rgba: Arc::from(rgba.repeat((width * height) as usize)),
        };
        let pictures = [
            solid([255, 0, 0, 255], 40, 20),
            solid([0, 255, 0, 255], 20, 40),
            solid([0, 0, 255, 255], 30, 30),
            solid([9, 9, 9, 255], 64, 16),
        ];
        let cover = quarters(&pictures, 128).unwrap();
        assert!(cover.is_whole());
        assert_eq!((cover.width, cover.height), (128, 128));
        let at = |x: u32, y: u32| {
            let i = ((y * 128 + x) * 4) as usize;
            <[u8; 4]>::try_from(&cover.rgba[i..i + 4]).unwrap()
        };
        assert_eq!(at(10, 10), [255, 0, 0, 255]);
        assert_eq!(at(117, 10), [0, 255, 0, 255]);
        assert_eq!(at(10, 117), [0, 0, 255, 255]);
        assert_eq!(at(117, 117), [9, 9, 9, 255]);
        assert_eq!(at(64, 10)[3], 0, "a clear line between them");
    }
}
