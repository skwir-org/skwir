//! Automatic folder cover discovery for normal directories in the grid view.
//!
//! Populates [`keys::PLACE_PICTURES`] on visible directory entries during
//! an explicit background request so the grid view reuses Skwir's native
//! `Shell::thumb_of` + `Thumbnails` disk/LRU cache pipeline without adding a
//! second thumbnail database or decoder.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::SystemTime;

use skwir_core::fs::reach::{self, Met};
use skwir_core::lru::ByteLru;
use skwir_core::scheduler::{Lane, job_cancelled};

use skwir_core::app::App;
use skwir_core::entry::{Entry, FileId, Provenance, Value, keys};
use skwir_core::metadata::MetadataProvider;

/// Setting controlling whether folder covers are discovered for directories.
pub const SETTING: &str = "thumbnails.folder_covers";

/// Maximum number of entries inspected per directory so very large folders do
/// not stall metadata hydration.
const MAX_ENTRIES_PER_DIR: usize = 256;
/// Maximum subdirectory nesting depth when penetrating wrapper folders.
const MAX_DEPTH: usize = 4;
/// Maximum number of subdirectories visited per directory entry.
const MAX_DIRS_VISITED: usize = 8;

/// Explicit cover file stems (ASCII case-insensitive), prioritized over
/// ordinary natural-order images.
const EXPLICIT_COVER_STEMS: &[&str] = &["cover", "folder", "poster", "thumb", "front"];

/// Directory names that never represent media collections.
const IGNORED_DIR_NAMES: &[&str] = &[".git", "node_modules", "target", "__pycache__"];

/// Package bundle suffixes skipped on macOS and cross-platform trees.
const PACKAGE_SUFFIXES: &[&str] = &[
    ".app",
    ".bundle",
    ".framework",
    ".xcodeproj",
    ".xcworkspace",
    ".photoslibrary",
    ".pkg",
    ".kext",
    ".plugin",
];

/// Fast-path image extensions before consulting the MIME database.
const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "avif", "heic", "heif", "jxl", "gif", "bmp", "tif", "tiff",
    "svg", "ico", "qoi", "tga",
];

/// Fallback archive/document extensions when no image is found.
const FALLBACK_MEDIA_EXTENSIONS: &[&str] = &["cbz", "cbr", "zip", "rar", "7z", "pdf", "epub"];

/// Metadata provider that populates [`keys::PLACE_PICTURES`] with a single
/// representative cover file for each eligible visible directory.
pub struct Provider {
    app: Weak<App>,
    cache: ScanCache,
}

impl Provider {
    pub fn new(app: Weak<App>) -> Self {
        Self {
            app,
            cache: ScanCache::default(),
        }
    }
}

impl MetadataProvider for Provider {
    fn id(&self) -> &'static str {
        SETTING
    }

    fn visible_only(&self) -> bool {
        true
    }

    fn fill(&self, dir: &Path, entries: &mut [Entry]) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if job_cancelled() || !app.settings.get::<bool>(SETTING).unwrap_or(true) {
            return;
        }
        let met = skwir_core::fs::reach::Met::default();
        let probe = skwir_core::fs::reach::Reads::path(dir);
        if !app.shows_thumbnail_in(&probe, None, &met) {
            return;
        }
        let here = skwir_core::fs::reach::lane_named(dir, None, &met);
        let provenance = Provenance::Plugin {
            name: crate::ID.into(),
        };
        for e in entries.iter_mut() {
            if !e.is_dir() || e.is_place() || e.metadata.value(keys::PLACE_PICTURES).is_some() {
                continue;
            }
            if should_skip_dir_name(&e.name.to_string_lossy()) {
                continue;
            }
            let unresolved =
                e.is_link() && e.target.as_ref().and_then(|t| t.path.as_ref()).is_none();
            let Some(opens) = e.content(&dir.join(&e.name)).filter(|_| !unresolved) else {
                continue;
            };
            if skwir_core::fs::reach::lane_named(&opens.path, Some(opens.id), &met) != here {
                continue;
            }
            if let Some(cover) = self.cache.pick_cover(&opens.path, here, &met)
                && !job_cancelled()
                && reach::lane_named(&cover, None, &met) == here
                && let Some(val) = value_for(&cover)
            {
                e.metadata
                    .set(keys::PLACE_PICTURES, val, provenance.clone());
            }
        }
    }
}

/// Format a cover path as a 1-element [`keys::PLACE_PICTURES`] value matching
/// `grid.rs::mosaic_of`.
fn value_for(path: &Path) -> Option<Value> {
    let meta = std::fs::metadata(path).ok()?;
    let id = skwir_core::fs::stat::identity(path, &meta)?;
    let modified = meta.modified().ok()?;
    Some(Value::List(vec![Value::List(vec![
        Value::Text(path.to_string_lossy().as_ref().into()),
        Value::UInt(id.dev),
        Value::UInt(id.ino),
        Value::Time(modified),
    ])]))
}

/// Natural ordering: ASCII case-insensitive with numeric runs compared by
/// value (`2.jpg` before `10.jpg`), falling back to exact byte order for a
/// strict total order.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let (mut i, mut j) = (0, 0);
    while i < ab.len() && j < bb.len() {
        if ab[i].is_ascii_digit() && bb[j].is_ascii_digit() {
            let ai = i;
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            let bj = j;
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let a_digits = &ab[ai..i];
            let b_digits = &bb[bj..j];
            let a_trim = trim_leading_zeros(a_digits);
            let b_trim = trim_leading_zeros(b_digits);
            let ord = a_trim
                .len()
                .cmp(&b_trim.len())
                .then_with(|| a_trim.cmp(b_trim));
            if ord != Ordering::Equal {
                return ord;
            }
        } else {
            let ord = ab[i].to_ascii_lowercase().cmp(&bb[j].to_ascii_lowercase());
            if ord != Ordering::Equal {
                return ord;
            }
            i += 1;
            j += 1;
        }
    }
    ab.len().cmp(&bb.len()).then_with(|| a.cmp(b))
}

fn trim_leading_zeros(digits: &[u8]) -> &[u8] {
    let first_non_zero = digits
        .iter()
        .position(|&b| b != b'0')
        .unwrap_or(digits.len());
    &digits[first_non_zero..]
}

fn should_skip_dir_name(name: &str) -> bool {
    if name.is_empty() || name.starts_with('.') {
        return true;
    }
    if IGNORED_DIR_NAMES
        .iter()
        .any(|ignored| name.eq_ignore_ascii_case(ignored))
    {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    PACKAGE_SUFFIXES
        .iter()
        .any(|suffix| lower.ends_with(suffix))
}

fn has_extension(path: &Path, allowed: &[&str]) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| allowed.iter().any(|cand| ext.eq_ignore_ascii_case(cand)))
}

fn is_cover_image(path: &Path) -> bool {
    if has_extension(path, IMAGE_EXTENSIONS) {
        return true;
    }
    path.file_name()
        .and_then(skwir_platform::mime::by_name)
        .is_some_and(|mime| mime.as_str().starts_with("image/"))
}

fn is_fallback_media(path: &Path) -> bool {
    has_extension(path, FALLBACK_MEDIA_EXTENSIONS)
}

fn is_explicit_cover(path: &Path) -> bool {
    path.file_stem()
        .and_then(OsStr::to_str)
        .is_some_and(|stem| {
            EXPLICIT_COVER_STEMS
                .iter()
                .any(|cand| stem.eq_ignore_ascii_case(cand))
        })
}

fn update_best(slot: &mut Option<(String, PathBuf)>, name: &str, entry: &std::fs::DirEntry) {
    let replace = match slot {
        None => true,
        Some((cur, _)) => natural_cmp(name, cur) == Ordering::Less,
    };
    if replace {
        *slot = Some((name.to_owned(), entry.path()));
    }
}

struct DirScan {
    explicit: Option<PathBuf>,
    image: Option<PathBuf>,
    fallback: Option<PathBuf>,
    subdirs: Vec<(String, PathBuf)>,
    reusable: bool,
}

fn scan_dir(dir: &Path, here: Lane, met: &Met) -> Option<DirScan> {
    let read = std::fs::read_dir(dir).ok()?;
    let mut explicit: Option<(String, PathBuf)> = None;
    let mut image: Option<(String, PathBuf)> = None;
    let mut fallback: Option<(String, PathBuf)> = None;
    let mut subdirs: Vec<(String, PathBuf)> = Vec::new();

    let mut reusable = true;
    for item in read.take(MAX_ENTRIES_PER_DIR) {
        if job_cancelled() {
            return None;
        }
        let Ok(entry) = item else {
            reusable = false;
            continue;
        };
        let name_os = entry.file_name();
        let name = name_os.to_string_lossy();
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        let path = Path::new(&name_os);
        let Ok(ft) = entry.file_type() else {
            reusable = false;
            continue;
        };
        let (is_file, is_dir) = if ft.is_symlink() {
            // A target can change without touching this folder's mtime.
            reusable = false;
            let target = entry.path();
            if reach::lane_named(&target, None, met) != here {
                continue;
            }
            match std::fs::metadata(&target) {
                Ok(meta) => (meta.is_file(), meta.is_dir()),
                Err(_) => continue,
            }
        } else {
            (ft.is_file(), ft.is_dir())
        };

        if is_file {
            if is_cover_image(path) {
                if is_explicit_cover(path) {
                    update_best(&mut explicit, &name, &entry);
                } else {
                    update_best(&mut image, &name, &entry);
                }
            } else if is_fallback_media(path) {
                update_best(&mut fallback, &name, &entry);
            }
        } else if is_dir && !should_skip_dir_name(&name) {
            subdirs.push((name.into_owned(), entry.path()));
        }
    }

    if explicit.is_some() || image.is_some() {
        subdirs = Vec::new();
    } else {
        subdirs.sort_by(|a, b| natural_cmp(&a.0, &b.0));
    }
    Some(DirScan {
        explicit: explicit.map(|(_, p)| p),
        image: image.map(|(_, p)| p),
        fallback: fallback.map(|(_, p)| p),
        subdirs,
        reusable,
    })
}

// Cache one level at a time. Returning to a wrapper folder still checks
// each descendant visited, even when the wrapper itself did not change.
type Stamp = (FileId, SystemTime);
struct ScanCache(Mutex<ByteLru<PathBuf, (Stamp, Arc<DirScan>)>>);

impl Default for ScanCache {
    fn default() -> Self {
        Self(Mutex::new(ByteLru::new(4 * 1024 * 1024)))
    }
}

impl ScanCache {
    fn scan(
        &self,
        dir: &PathBuf,
        stamp: Option<Stamp>,
        here: Lane,
        met: &Met,
    ) -> Option<Arc<DirScan>> {
        if let Some(stamp) = stamp {
            let mut cache = self.0.lock().unwrap();
            if let Some((then, scan)) = cache.get(dir)
                && *then == stamp
            {
                return Some(Arc::clone(scan));
            }
        }
        // Never hold the cache lock across a filesystem operation.
        let scan = Arc::new(scan_dir(dir, here, met)?);
        if let Some(stamp) = stamp
            && scan.reusable
            && !job_cancelled()
        {
            let paths = [&scan.explicit, &scan.image, &scan.fallback]
                .into_iter()
                .flatten()
                .map(PathBuf::capacity)
                .sum::<usize>();
            let children = scan
                .subdirs
                .iter()
                .map(|(n, p)| n.capacity() + p.capacity())
                .sum::<usize>();
            let bytes = 512
                + 3 * dir.as_os_str().len()
                + paths
                + children
                + scan.subdirs.capacity() * std::mem::size_of::<(String, PathBuf)>();
            self.0
                .lock()
                .unwrap()
                .insert(dir.clone(), (stamp, Arc::clone(&scan)), bytes);
        }
        Some(scan)
    }

    // Direct explicit covers, direct images, natural-order DFS, then
    // the root's archive/document. Keep the existing traversal budgets.
    fn pick_cover(&self, dir: &Path, here: Lane, met: &Met) -> Option<PathBuf> {
        let mut visited = HashSet::new();
        let mut stack = vec![(dir.to_owned(), 0)];
        let mut remaining = MAX_DIRS_VISITED + 1;
        let mut fallback = None;
        while let Some((path, depth)) = stack.pop() {
            if job_cancelled() {
                return None;
            }
            if reach::lane_named(&path, None, met) != here {
                continue;
            }
            let stamp = std::fs::metadata(&path).ok().and_then(|m| {
                Some((
                    skwir_core::fs::stat::identity(&path, &m)?,
                    m.modified().ok()?,
                ))
            });
            if let Some((id, _)) = stamp
                && !visited.insert(id)
            {
                continue;
            }
            remaining -= 1;
            if let Some(scan) = self.scan(&path, stamp, here, met) {
                if let Some(cover) = scan.explicit.as_ref().or(scan.image.as_ref()) {
                    return Some(cover.clone());
                }
                if depth == 0 {
                    fallback.clone_from(&scan.fallback);
                }
                if depth < MAX_DEPTH {
                    for (_, child) in scan.subdirs.iter().rev() {
                        stack.push((child.clone(), depth + 1));
                    }
                }
            }
            if remaining == 0 {
                break;
            }
        }
        fallback
    }
}

#[cfg(test)]
fn pick_cover(dir: &Path) -> Option<PathBuf> {
    ScanCache::default().pick_cover(dir, Lane::SHARED, &Met::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;
    use skwir_core::entry::{EntryId, EntryKind};

    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, b"placeholder").unwrap();
    }

    #[test]
    fn explicit_cover_wins_over_earlier_alphabetical_image() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("manga");
        touch(&dir.join("001.jpg"));
        touch(&dir.join("a_first.png"));
        touch(&dir.join("Cover.webp"));
        assert_eq!(pick_cover(&dir), Some(dir.join("Cover.webp")));
    }

    #[test]
    fn natural_order_picks_page_2_before_page_10() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("chapter");
        touch(&dir.join("10.jpg"));
        touch(&dir.join("2.jpg"));
        touch(&dir.join("notes.txt"));
        assert_eq!(pick_cover(&dir), Some(dir.join("2.jpg")));
    }

    #[test]
    fn penetrates_nested_subdirectories_in_natural_order() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("series");
        touch(&dir.join("Vol 10/001.jpg"));
        touch(&dir.join("Vol 2/scans/001.avif"));
        assert_eq!(pick_cover(&dir), Some(dir.join("Vol 2/scans/001.avif")));
    }

    #[test]
    fn falls_back_to_archive_when_no_images_exist() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("archives");
        touch(&dir.join("vol_10.cbz"));
        touch(&dir.join("vol_2.cbz"));
        touch(&dir.join("readme.md"));
        assert_eq!(pick_cover(&dir), Some(dir.join("vol_2.cbz")));
    }

    #[test]
    fn skips_hidden_files_and_empty_or_non_media_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("docs");
        touch(&dir.join(".hidden.jpg"));
        touch(&dir.join("notes.txt"));
        assert_eq!(pick_cover(&dir), None);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_cycle_does_not_loop_infinitely() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("loop");
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::os::unix::fs::symlink(&dir, sub.join("back")).unwrap();
        assert_eq!(pick_cover(&dir), None);
    }

    #[test]
    fn provider_respects_setting_and_skips_packages_and_existing_places() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        app.plugins.add(
            std::sync::Arc::new(crate::ThumbnailsPlugin::default()),
            &app,
        );

        let root = tmp.path().join("library");
        let album = root.join("Album");
        let bundle = root.join("Demo.app");
        touch(&album.join("001.png"));
        touch(&bundle.join("icon.png"));

        let make_entry = |ino: u64, name: &str| {
            Entry::new(
                EntryId::at_path(FileId::new(1, ino), &root.join(name)),
                name,
                EntryKind::Directory,
            )
        };

        let mut entries = [make_entry(1, "Album"), make_entry(2, "Demo.app")];
        app.metadata.fill(&root, &mut entries);
        app.metadata.fill_listed(&root, &|_| true, &mut entries);
        assert!(entries[0].metadata.is_filled());
        assert!(entries[0].metadata.value(keys::PLACE_PICTURES).is_none());
        let provider = app.metadata.visible(SETTING).unwrap();
        provider.fill(&root, &mut entries);
        assert!(
            entries[0].metadata.value(keys::PLACE_PICTURES).is_some(),
            "normal folder gets a cover"
        );
        assert!(
            entries[1].metadata.value(keys::PLACE_PICTURES).is_none(),
            "app bundle is skipped"
        );

        let mut supplied = make_entry(4, "Album");
        let existing = Value::List(Vec::new());
        supplied
            .metadata
            .set(keys::PLACE_PICTURES, existing.clone(), Provenance::User);
        provider.fill(&root, std::slice::from_mut(&mut supplied));
        assert_eq!(
            supplied.metadata.value(keys::PLACE_PICTURES),
            Some(&existing)
        );

        // Turning the setting off prevents scanning.
        let off = app.settings.spec(SETTING).unwrap().parse("false").unwrap();
        app.settings.set(SETTING, off);
        let mut disabled = [make_entry(3, "Album")];
        provider.fill(&root, &mut disabled);
        assert!(
            disabled[0].metadata.value(keys::PLACE_PICTURES).is_none(),
            "setting off skips folder cover discovery"
        );
        assert!(app.plugins.set_enabled(crate::ID, false, &app));
        assert!(app.metadata.visible(SETTING).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn cache_reuses_empty_and_positive_scans_and_checks_nested_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("book");
        let pages = dir.join("pages");
        std::fs::create_dir_all(&pages).unwrap();
        let cache = ScanCache::default();
        let pick = || cache.pick_cover(&dir, Lane::SHARED, &Met::default());
        assert_eq!(pick(), None);
        let cached = |path: &PathBuf| cache.0.lock().unwrap().get(path).unwrap().1.clone();
        let wrapper = cached(&dir);
        let empty = cached(&pages);
        assert_eq!(pick(), None);
        assert!(Arc::ptr_eq(&empty, &cached(&pages)));

        // Force different stamps even on a coarse filesystem.
        let advance = |n| {
            std::fs::File::open(&pages)
                .unwrap()
                .set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(n))
                .unwrap();
        };
        touch(&pages.join("2.jpg"));
        advance(100_000);
        assert_eq!(pick(), Some(pages.join("2.jpg")));
        let with_image = cached(&pages);
        assert_eq!(pick(), Some(pages.join("2.jpg")));
        assert!(Arc::ptr_eq(&with_image, &cached(&pages)));
        touch(&pages.join("cover.jpg"));
        advance(200_000);
        assert_eq!(pick(), Some(pages.join("cover.jpg")));
        assert!(Arc::ptr_eq(&wrapper, &cached(&dir)));
        std::fs::remove_file(pages.join("cover.jpg")).unwrap();
        advance(300_000);
        assert_eq!(pick(), Some(pages.join("2.jpg")));
    }

    #[test]
    fn a_cached_path_still_reads_the_current_picture_version() {
        let tmp = tempfile::tempdir().unwrap();
        let cover = tmp.path().join("cover.jpg");
        touch(&cover);
        let cache = ScanCache::default();
        let picture = || {
            let path = cache
                .pick_cover(tmp.path(), Lane::SHARED, &Met::default())
                .unwrap();
            value_for(&path).unwrap()
        };
        let first = picture();
        std::fs::OpenOptions::new()
            .write(true)
            .open(&cover)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(100_000))
            .unwrap();
        assert_ne!(first, picture());
    }

    #[cfg(unix)]
    #[test]
    fn scans_depending_on_a_link_are_not_reused() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("album");
        std::fs::create_dir_all(&dir).unwrap();
        let target = tmp.path().join("target.jpg");
        std::os::unix::fs::symlink(&target, dir.join("cover.jpg")).unwrap();
        let cache = ScanCache::default();
        assert_eq!(cache.pick_cover(&dir, Lane::SHARED, &Met::default()), None);
        assert!(cache.0.lock().unwrap().is_empty());
        touch(&target);
        assert_eq!(
            cache.pick_cover(&dir, Lane::SHARED, &Met::default()),
            Some(dir.join("cover.jpg"))
        );
    }
}
