//! UI side of thumbnails: builds requests for visible entries, converts the
//! core's RGBA images into GPUI `RenderImage`s once, with their ink
//! (`backdrop::Picture`), and keeps a byte-capped LRU that releases atlas
//! textures on eviction.

use std::sync::Arc;
use std::time::SystemTime;

use gpui::RenderImage;
use skwir_core::entry::keys;
use skwir_core::lru::ByteLru;
use skwir_core::scheduler::Priority;
use skwir_core::thumbs::{Image, ThumbRequest, ThumbSize, ThumbState};
use skwir_core::{Entry, EntryId};
use smallvec::SmallVec;

use crate::backdrop::Picture;
use crate::shell::Shell;

/// What a view draws for an entry.
#[derive(Clone)]
pub enum ThumbView {
    Ready(Picture),
    Pending,
    Unavailable,
}

/// An entry's picture at one size, as of one modification time: a file
/// edited in place gets a new key, so its old picture is never shown again
/// (it ages out of the cache).
/// A picture is of a file as a type (`thumbs::key`, ADR-049): every name
/// of it that says that type, and every link to it, shows the same one.
type Key = skwir_core::thumbs::Key;

/// A key without its time: one file, as one type, at one size.
type Slot = (skwir_core::FileId, u64, ThumbSize);

fn slot(k: &Key) -> Slot {
    (k.0, k.1, k.2)
}

/// Converted pictures, bounded by bytes: the memory the thumbnails setting
/// gives (`Thumbnails::budget`). What this frame and the one before drew is
/// never evicted, the budget held again once it no longer is: evicted
/// while the frame draws it, an image left the atlas and came back at the
/// next frame. What is evicted is given back to the atlas when the next
/// frame begins (`begin_frame`), in render, never while a map or a view
/// lays out.
pub struct ThumbCache {
    lru: ByteLru<Key, Picture>,
    /// The newest picture made of each file as a type at a size (`slot`),
    /// whatever its time: what is drawn while a newer one is made, or
    /// while the file is still being written (ADR-163: the old is kept
    /// drawn while the new gets ready).
    latest: std::collections::HashMap<Slot, Key>,
    retired: Vec<Picture>,
    /// The recency clock when this frame and the one before began.
    frame: u64,
    before: u64,
}

impl Default for ThumbCache {
    fn default() -> Self {
        ThumbCache {
            lru: ByteLru::new(64 << 20),
            latest: std::collections::HashMap::new(),
            retired: Vec::new(),
            frame: 0,
            before: 0,
        }
    }
}

impl ThumbCache {
    fn get(&mut self, k: &Key) -> Option<Picture> {
        self.lru.get(k).cloned()
    }

    /// Insert a converted image; what it evicts, and the one it replaced,
    /// go back to the atlas when the next frame begins.
    fn insert(&mut self, k: Key, img: Picture, bytes: usize) {
        self.latest.insert(slot(&k), k);
        let evicted = self.lru.insert_keeping(k, img, bytes, self.before.max(1));
        self.retired.extend(evicted);
    }

    /// The picture made last of `k`'s file at its size, of another time
    /// than `k`'s: what stays drawn until `k`'s is ready.
    fn earlier(&mut self, k: &Key) -> Option<Picture> {
        let made = *self.latest.get(&slot(k)).filter(|made| *made != k)?;
        self.get(&made)
    }

    /// A frame begins: the images to give back to the atlas, and from now
    /// on what this frame draws is kept too. `budget` is the setting's.
    pub fn begin_frame(&mut self, budget: usize) -> Vec<Arc<RenderImage>> {
        if self.lru.budget() != budget {
            self.retired.extend(self.lru.set_budget(budget));
        }
        self.before = self.frame;
        self.frame = self.lru.now() + 1;
        // Forget what no picture is kept of any more, once there is much
        // of it: a key's slot is a few words, its picture long gone.
        if self.latest.len() > 2 * self.lru.len() + 1024 {
            let lru = &self.lru;
            self.latest.retain(|_, made| lru.contains(made));
        }
        self.retired
            .drain(..)
            .map(|picture| picture.image)
            .collect()
    }

    pub fn bytes(&self) -> usize {
        self.lru.bytes()
    }
}

/// Convert the core's RGBA8 image into GPUI's BGRA8 `RenderImage`.
pub fn to_render_image(img: &Image) -> Option<Arc<RenderImage>> {
    owned_render_image(img.width, img.height, img.rgba.to_vec())
}

/// A decoded picture as GPUI draws it, in BGRA, and its ink
/// (`backdrop::ink`). An RGB one (a JPEG, most photos) is written in one
/// pass and is opaque, with no ink to read; any other is made RGBA first,
/// its ink read before its channels are swapped in place.
pub fn picture_image(image: image::DynamicImage) -> Option<(Arc<RenderImage>, Option<f32>)> {
    if let image::DynamicImage::ImageRgb8(rgb) = &image {
        let (width, height) = rgb.dimensions();
        let mut buf = vec![0; rgb.as_raw().len() / 3 * 4];
        for (to, from) in buf
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(rgb.as_raw().as_chunks::<3>().0)
        {
            *to = [from[2], from[1], from[0], 255];
        }
        return Some((bgra_render_image(width, height, buf)?, None));
    }
    let rgba = image.into_rgba8();
    let ink = crate::backdrop::ink(&rgba);
    let (width, height) = rgba.dimensions();
    Some((owned_render_image(width, height, rgba.into_raw())?, ink))
}

/// Document pages have one consumer: swizzle the transferred buffer in place.
pub fn owned_render_image(width: u32, height: u32, mut buf: Vec<u8>) -> Option<Arc<RenderImage>> {
    for p in buf.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    bgra_render_image(width, height, buf)
}

/// A document's page as GPUI draws it: one an engine drew in BGRA, the
/// window's order, as it came.
pub fn page_image(
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    order: skwir_core::document::PixelOrder,
) -> Option<Arc<RenderImage>> {
    match order {
        skwir_core::document::PixelOrder::Bgra => bgra_render_image(width, height, pixels),
        skwir_core::document::PixelOrder::Rgba => owned_render_image(width, height, pixels),
    }
}

/// `buf`, BGRA already, as GPUI's image (whose frames say RGBA and hold
/// BGRA).
fn bgra_render_image(width: u32, height: u32, buf: Vec<u8>) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(width, height, buf)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_buf([
        image::Frame::new(buffer),
    ]))))
}

/// The key of `e`'s picture at `size`, of what is shown (a link's target,
/// the entry's own file else) as the type its name says (`typed`), with
/// the modification time it is of.
fn shown_key(e: &Entry, typed: Option<&str>, size: ThumbSize) -> (Key, Option<SystemTime>) {
    let mtime = e
        .metadata
        .value(keys::MODIFIED)
        .and_then(skwir_core::Value::as_time);
    let shown = e.target.as_ref().map_or(e.file(), |t| t.id);
    (skwir_core::thumbs::key(shown, typed, size, mtime), mtime)
}

impl ThumbCache {
    /// The picture of `e` this window keeps, at the first of `sizes` it
    /// has one: what a view drew of it. Nothing is asked for.
    pub fn kept(&mut self, e: &Entry, sizes: &[ThumbSize]) -> Option<Picture> {
        if e.is_dir() {
            return None;
        }
        let typed = skwir_platform::mime::of_entry(e);
        let typed = typed.as_ref().map(skwir_platform::mime::Mime::as_str);
        sizes
            .iter()
            .find_map(|&size| self.get(&shown_key(e, typed, size).0))
    }
}

impl Shell {
    /// The thumbnail for `id`, requesting it at visible priority if needed.
    /// Entries without metadata are asked for once they have it (mtime is
    /// needed for cache freshness): meanwhile `Pending`, or `Unavailable`
    /// for one no thumbnailer makes, drawn as its icon.
    pub fn thumb(&mut self, id: EntryId, size: ThumbSize) -> ThumbView {
        self.picture_of(id, size, false)
    }

    /// [`Shell::thumb`], a folder's cover included (ADR-177): what the
    /// grid and the board draw, where a tile is large enough to tell a
    /// picture. A folder with an icon of its own keeps it, known once its
    /// metadata is filled; its cover is asked of a remote only where its
    /// pictures are always made, as a cover reads several files.
    pub fn thumb_or_cover(&mut self, id: EntryId, size: ThumbSize) -> ThumbView {
        self.picture_of(id, size, true)
    }

    fn picture_of(&mut self, id: EntryId, size: ThumbSize, covers: bool) -> ThumbView {
        let (key, req, hydrated) = {
            let ws = self.app.workspace.read();
            let Some(pane) = ws.pane(self.pane) else {
                return ThumbView::Unavailable;
            };
            // An entry of the pane, shown or of a folder opened in place
            // (the tree's, the board's cards), or of the folder left while
            // its files are still drawn (`Pane::drawn_entry`): its picture
            // made already is shown, none is asked for it, its path being
            // no location's now.
            let Some(e) = pane.drawn_entry(id) else {
                return ThumbView::Unavailable;
            };
            let folder = e.is_dir();
            if folder
                && (!covers || !e.metadata.is_filled() || e.metadata.value(keys::ICON).is_some())
            {
                return ThumbView::Unavailable;
            }
            let typed: Option<Arc<str>> = if folder {
                Some(self.app.thumbnails.folder_type())
            } else {
                skwir_platform::mime::of_entry(e).map(|m| Arc::from(m.as_str()))
            };
            let (key, mtime) = shown_key(e, typed.as_deref(), size);
            if let Some(img) = self.thumbs.get(&key) {
                return ThumbView::Ready(img);
            }
            // Written still (a download): each write moves its time, and a
            // picture of half a file is none. What was drawn of it stays,
            // else its icon, and one is asked for once it is written no
            // more (the watcher tells it again then, unmarked).
            if crate::views::entry::writing(e) {
                return self
                    .thumbs
                    .earlier(&key)
                    .map_or(ThumbView::Unavailable, ThumbView::Ready);
            }
            let Some(path) = pane.path_of(id) else {
                return ThumbView::Unavailable;
            };
            // A remote's files are read for a picture only as its rule
            // says (ADR-077): a picture made already is shown all the same.
            let bytes = e
                .metadata
                .value(keys::SIZE)
                .and_then(skwir_core::Value::as_u64)
                .filter(|_| !folder);
            // A link's picture is its target's; a pipe or a device has none.
            let Some(content) = e.content(&path) else {
                return ThumbView::Unavailable;
            };
            // Told by what is read, its identity saying a remote a link
            // leads to.
            if !self
                .app
                .shows_thumbnail(&skwir_core::fs::reach::Reads::content(&content), bytes)
            {
                return ThumbView::Unavailable;
            }
            let req = ThumbRequest {
                entry: content,
                mime: typed,
                mtime,
                size,
            };
            (key, req, e.metadata.is_hydrated())
        };
        // Asked once stat-ed, its time keying the cache. Meanwhile one no
        // thumbnailer makes is drawn as its icon, as while a cache alone is
        // looked in for it, not as a picture on its way.
        if !hydrated {
            return if self.app.thumbnails.makes(&req) {
                ThumbView::Pending
            } else {
                ThumbView::Unavailable
            };
        }
        match self.thumb_asked(key, req) {
            // Changed in place: its earlier picture until the new is made.
            ThumbView::Pending => self
                .thumbs
                .earlier(&key)
                .map_or(ThumbView::Pending, ThumbView::Ready),
            view => view,
        }
    }

    /// The thumbnail of a file no listing holds (a picture on a place's
    /// tile, `keys::PLACE_PICTURES`), by its identity and path, requested
    /// at visible priority if needed.
    pub fn thumb_of(
        &mut self,
        entry: skwir_core::op::EntryRef,
        mtime: Option<SystemTime>,
        size: ThumbSize,
    ) -> ThumbView {
        let type_named = entry
            .path
            .file_name()
            .and_then(skwir_platform::mime::by_name)
            .map(|m| Arc::from(m.as_str()));
        let req = ThumbRequest {
            entry,
            mime: type_named,
            mtime,
            size,
        };
        let key = req.key();
        if let Some(img) = self.thumbs.get(&key) {
            return ThumbView::Ready(img);
        }
        if !self
            .app
            .shows_thumbnail(&skwir_core::fs::reach::Reads::content(&req.entry), None)
        {
            return ThumbView::Unavailable;
        }
        self.thumb_asked(key, req)
    }

    /// `req` asked of the thumbnails, kept under `key` once ready: taken
    /// from the core's, which keeps it no longer. While only a cache is
    /// looked in for it (no thumbnailer makes its type), it is drawn as a
    /// file without a picture, its icon, not a placeholder: a picture
    /// seldom comes, and is shown if one does.
    fn thumb_asked(&mut self, key: Key, req: ThumbRequest) -> ThumbView {
        match self
            .app
            .thumbnails
            .take_for(self.thumb_asker(), req, Priority::Visible)
        {
            ThumbState::Ready(img) => {
                let Some(picture) = Picture::of(&img) else {
                    return ThumbView::Unavailable;
                };
                self.thumbs.insert(key, picture.clone(), img.bytes());
                ThumbView::Ready(picture)
            }
            ThumbState::Pending if self.app.thumbnails.only_in_cache(key) => ThumbView::Unavailable,
            ThumbState::Pending => ThumbView::Pending,
            ThumbState::Unavailable => ThumbView::Unavailable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::FileId;

    fn img(px: u32) -> Picture {
        Picture::of(&Image {
            width: px,
            height: px,
            rgba: Arc::from(vec![0u8; (px * px * 4) as usize]),
        })
        .unwrap()
    }

    #[test]
    fn owned_pixels_are_swizzled_without_copying_the_allocation() {
        let pixels = vec![10, 20, 30, 255];
        let address = pixels.as_ptr();
        let image = owned_render_image(1, 1, pixels).unwrap();
        let bytes = image.as_bytes(0).unwrap();
        assert_eq!(bytes, &[30, 20, 10, 255]);
        assert_eq!(
            bytes.as_ptr(),
            address,
            "page transfer must keep the owned buffer"
        );
    }

    /// A picture of a PNG file, as the tests keep them.
    fn key(file: FileId, mtime: Option<SystemTime>) -> Key {
        skwir_core::thumbs::key(file, Some("image/png"), ThumbSize::Normal, mtime)
    }

    #[test]
    fn an_edited_file_is_a_new_picture_and_the_cache_stays_in_budget() {
        let mut c = ThumbCache::default();
        assert!(c.begin_frame(3 * 64).is_empty());
        let id = FileId::new(1, 7);
        let then = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(10);
        let now = then + std::time::Duration::from_secs(5);
        c.insert(key(id, Some(then)), img(4), 64);
        assert!(c.get(&key(id, Some(then))).is_some());
        assert!(
            c.get(&key(id, Some(now))).is_none(),
            "edited since: not the old picture"
        );
        // Each in a frame of its own: once two frames old, a picture can go.
        let mut retired = 0;
        for n in 0..10 {
            retired += c.begin_frame(3 * 64).len();
            let k = key(FileId::new(1, n), None);
            c.insert(k, img(4), 64);
            for _ in 0..100 {
                c.get(&k);
            }
        }
        retired += c.begin_frame(3 * 64).len();
        assert_eq!(c.bytes(), 192);
        assert_eq!(retired, 8, "what was evicted goes back to the atlas");
    }

    /// A file changed in place keeps its picture drawn until the new one
    /// is made (ADR-163): the earlier is found by the new key, never by its
    /// own, and only while a picture of it is kept.
    #[test]
    fn a_file_changed_keeps_its_earlier_picture_until_the_new_is_made() {
        let mut c = ThumbCache::default();
        c.begin_frame(1 << 20);
        let id = FileId::new(1, 7);
        let then = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(10);
        let now = then + std::time::Duration::from_secs(5);
        assert!(c.earlier(&key(id, Some(now))).is_none(), "nothing made yet");
        c.insert(key(id, Some(then)), img(4), 64);
        assert!(c.earlier(&key(id, Some(now))).is_some());
        assert!(
            c.earlier(&key(id, Some(then))).is_none(),
            "it is the one asked"
        );
        assert!(
            c.earlier(&key(FileId::new(1, 8), Some(now))).is_none(),
            "another file's"
        );
        c.insert(key(id, Some(now)), img(8), 256);
        let later = now + std::time::Duration::from_secs(5);
        let newest = c.earlier(&key(id, Some(later))).unwrap();
        assert_eq!(newest.image.size(0).width.0, 8, "the newest made");
    }

    /// A drag shows what its view drew of a file, whatever size it drew.
    #[test]
    fn a_kept_picture_is_found_at_the_size_its_view_drew() {
        let mut c = ThumbCache::default();
        c.begin_frame(1 << 20);
        let id = skwir_core::EntryId {
            file: FileId::new(1, 3),
            at: 0,
        };
        let file = Entry::new(id, "Synthetic sky.png", skwir_core::EntryKind::File);
        let typed = skwir_platform::mime::of_entry(&file);
        let drawn = shown_key(
            &file,
            typed.as_ref().map(skwir_platform::mime::Mime::as_str),
            ThumbSize::Large,
        )
        .0;
        c.insert(drawn, img(4), 64);
        assert!(c.kept(&file, &[ThumbSize::Normal]).is_none());
        assert!(
            c.kept(&file, &[ThumbSize::Normal, ThumbSize::Large])
                .is_some()
        );
        let folder = Entry::new(id, "Synthetic sky.png", skwir_core::EntryKind::Directory);
        assert!(c.kept(&folder, &[ThumbSize::Large]).is_none());
    }

    /// What a frame draws is never evicted while it does, the budget held
    /// again once it no longer is.
    #[test]
    fn what_a_frame_draws_stays_over_the_budget() {
        let mut c = ThumbCache::default();
        c.begin_frame(2 * 64);
        c.begin_frame(2 * 64);
        for n in 0..5 {
            c.insert(key(FileId::new(1, n), None), img(4), 64);
        }
        assert_eq!(c.bytes(), 5 * 64, "all drawn this frame: kept");
        c.begin_frame(2 * 64);
        assert_eq!(c.bytes(), 5 * 64, "and the next");
        c.begin_frame(2 * 64);
        c.insert(key(FileId::new(1, 9), None), img(4), 64);
        assert_eq!(c.bytes(), 2 * 64, "drawn two frames ago: gone");
    }
}
