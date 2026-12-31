//! A folder's cover (ADR-177): its thumbnail, made of pictures from inside
//! it. The window asks a folder's picture as a file's, typed
//! [`thumbs::FOLDER`] with the version of what covers are made of
//! (`Thumbnails::folder_type`); this provider alone takes it, lists the
//! folder once and has the pictures it chose made by every provider
//! (`Thumbnails::made_now`), which keeps them as it keeps any file's.
//!
//! A cover is the pictures alone, as prints laid as [`Layout`] says, on a
//! clear ground of [`RATIO`]: the window draws them on the folder's front,
//! the folder's icon whole around them (amended 2026-12-31), so a folder
//! is never taken for a picture file.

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

/// The setting: how a cover lays out its pictures.
pub(crate) const LAYOUT_KEY: &str = "thumbnails.folder_cover_layout";
pub(crate) const PILE: &str = "pile";
pub(crate) const FAN: &str = "fan";
pub(crate) const ONE: &str = "one";

/// How a cover lays out its pictures, as prints on the folder's front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    /// The first in front of two more, each a step up and right.
    Pile,
    /// The first in front of two more leaning out to either side.
    Fan,
    /// The first alone.
    One,
}

impl Layout {
    pub(crate) fn of(value: Option<&str>) -> Self {
        match value {
            Some(FAN) => Layout::Fan,
            Some(ONE) => Layout::One,
            _ => Layout::Pile,
        }
    }
}

/// How many pictures a pile or a fan shows: fewer are shown as one.
const SEVERAL: usize = 3;

/// A cover's width over its height: the room on a folder's front.
pub(crate) const RATIO: f32 = 1.5;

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
    pub(crate) layout: Layout,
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
            layout: self.layout,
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
    layout: Layout,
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
        let wanted = match (self.mode, self.layout) {
            (Mode::Cover, _) | (_, Layout::One) => 1,
            _ => SEVERAL,
        };
        let mut made = Vec::with_capacity(wanted);
        // Its cover in front, the first of the names that is a picture one
        // makes.
        for (_, name) in &found.named {
            if let Some(picture) = self.picture(&dir, path, name, self.size) {
                made.push(picture);
                break;
            }
        }
        // Then its first pictures behind.
        if self.mode == Mode::Inside {
            for name in &found.pictures {
                if made.len() == wanted || self.cancel.is_cancelled() {
                    break;
                }
                made.extend(self.picture(&dir, path, name, self.size));
            }
        }
        // Left while its pictures were made (its tile scrolled away): no
        // cover, rather than one of fewer pictures, which would be kept.
        if self.cancel.is_cancelled() {
            return None;
        }
        if !made.is_empty() {
            let layout = if made.len() < SEVERAL {
                Layout::One
            } else {
                self.layout
            };
            return laid_out(&made, layout, self.size.pixels());
        }
        if self.mode == Mode::Cover {
            return None;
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

/// `pictures` as prints laid as `layout` says, the first in front, on a
/// clear ground `width` pixels wide and [`RATIO`] as high: each cut to the
/// print's shape from its middle, in a thin white border, a soft shadow
/// under it.
fn laid_out(pictures: &[Image], layout: Layout, width: u32) -> Option<Image> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // A few hundred pixels at most.
    let height = (width as f32 / RATIO).round() as u32;
    let (w, h) = (width as f32, height as f32);
    let mut ground = image::RgbaImage::new(width, height);
    // Where each print's middle lies and how it leans, the front first;
    // the room left at the edges takes the shadow.
    let edge = (w / 40.).max(2.);
    let (print, places): ((f32, f32), Vec<(f32, f32, f32)>) = match layout {
        Layout::One => (
            (w - 2. * edge, h - 2. * edge),
            vec![(w / 2., h / 2. - edge / 4., 0.)],
        ),
        Layout::Pile => {
            let print = (w * 0.8, h * 0.8);
            let step = w * 0.05;
            let left = (w - print.0) / 2. - step;
            let bottom = h - edge;
            let places = (0..SEVERAL)
                .map(|at| {
                    let at = at as f32;
                    (
                        left + at * step + print.0 / 2.,
                        bottom - at * step - print.1 / 2.,
                        0.,
                    )
                })
                .collect();
            (print, places)
        }
        Layout::Fan => {
            let print = (w * 0.8, h * 0.8);
            let (lean, aside) = (6_f32, w * 0.13);
            let middle = h - edge - h * 0.46;
            (
                print,
                vec![
                    (w / 2., middle, 0.),
                    (w / 2. + aside, middle + 1., lean),
                    (w / 2. - aside, middle + 1., -lean),
                ],
            )
        }
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let size = (print.0.round() as u32, print.1.round() as u32);
    let prints: Vec<image::RgbaImage> = pictures
        .iter()
        .take(places.len())
        .map(|picture| printed(picture, size))
        .collect::<Option<_>>()?;
    // The last behind first.
    for (print, &(x, y, lean)) in prints.iter().zip(&places).rev() {
        let mut shadow = image::RgbaImage::new(width, height);
        lay(&mut shadow, print, (x, y + edge / 3.), lean);
        for pixel in shadow.pixels_mut() {
            *pixel = image::Rgba([0, 0, 0, pixel[3] / 4]);
        }
        let shadow = image::imageops::blur(&shadow, edge / 2.);
        over(&mut ground, &shadow);
        let mut card = image::RgbaImage::new(width, height);
        lay(&mut card, print, (x, y), lean);
        over(&mut ground, &card);
    }
    Some(Image {
        width,
        height,
        rgba: Arc::from(ground.into_raw()),
    })
}

/// `picture` as a print of `size`: cut to its shape from its middle, in a
/// thin white border.
fn printed(picture: &Image, size: (u32, u32)) -> Option<image::RgbaImage> {
    let border = (size.0 / 48).max(1);
    let inner = (
        size.0.saturating_sub(2 * border).max(1),
        size.1.saturating_sub(2 * border).max(1),
    );
    let source = image::RgbaImage::from_raw(picture.width, picture.height, picture.rgba.to_vec())?;
    let filled = image::DynamicImage::ImageRgba8(source)
        .resize_to_fill(inner.0, inner.1, image::imageops::FilterType::Triangle)
        .into_rgba8();
    let mut print = image::RgbaImage::from_pixel(size.0, size.1, image::Rgba([255; 4]));
    image::imageops::overlay(&mut print, &filled, i64::from(border), i64::from(border));
    Some(print)
}

/// Draw `print` on the clear `layer`, its middle at `middle`, turned by
/// `lean` degrees: each pixel sampled between the print's four nearest,
/// weighed by their coverage, so its edges are smooth.
fn lay(layer: &mut image::RgbaImage, print: &image::RgbaImage, middle: (f32, f32), lean: f32) {
    let (sin, cos) = lean.to_radians().sin_cos();
    let (pw, ph) = (print.width() as f32, print.height() as f32);
    let sample = |x: i64, y: i64| -> [f32; 4] {
        match (u32::try_from(x), u32::try_from(y)) {
            (Ok(x), Ok(y)) if x < print.width() && y < print.height() => {
                let p = print.get_pixel(x, y).0;
                let a = f32::from(p[3]) / 255.;
                [
                    f32::from(p[0]) * a,
                    f32::from(p[1]) * a,
                    f32::from(p[2]) * a,
                    a,
                ]
            }
            _ => [0.; 4],
        }
    };
    // Only the pixels the turned print can reach.
    let reach = f32::midpoint(pw * cos.abs(), ph * sin.abs()) + 2.;
    let down = f32::midpoint(pw * sin.abs(), ph * cos.abs()) + 2.;
    for (x, y, out) in layer.enumerate_pixels_mut() {
        if (x as f32 - middle.0).abs() > reach || (y as f32 - middle.1).abs() > down {
            continue;
        }
        // Where this pixel's middle falls on the print, turned back.
        let (dx, dy) = (x as f32 + 0.5 - middle.0, y as f32 + 0.5 - middle.1);
        let u = cos * dx + sin * dy + pw / 2. - 0.5;
        let v = -sin * dx + cos * dy + ph / 2. - 0.5;
        if u < -1. || v < -1. || u > pw || v > ph {
            continue;
        }
        let (u0, v0) = (u.floor(), v.floor());
        let (fu, fv) = (u - u0, v - v0);
        #[allow(clippy::cast_possible_truncation)]
        let (u0, v0) = (u0 as i64, v0 as i64);
        let mut sum = [0_f32; 4];
        for (ox, oy, weight) in [
            (0, 0, (1. - fu) * (1. - fv)),
            (1, 0, fu * (1. - fv)),
            (0, 1, (1. - fu) * fv),
            (1, 1, fu * fv),
        ] {
            let s = sample(u0 + ox, v0 + oy);
            for (total, part) in sum.iter_mut().zip(s) {
                *total += part * weight;
            }
        }
        if sum[3] <= 0. {
            continue;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let channel = |c: f32| (c / sum[3]).round().clamp(0., 255.) as u8;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let alpha = (sum[3] * 255.).round().clamp(0., 255.) as u8;
        *out = image::Rgba([channel(sum[0]), channel(sum[1]), channel(sum[2]), alpha]);
    }
}

/// `top` over `ground`, both of straight alpha and of one size.
fn over(ground: &mut image::RgbaImage, top: &image::RgbaImage) {
    for (below, above) in ground.pixels_mut().zip(top.pixels()) {
        let ta = f32::from(above[3]) / 255.;
        if ta <= 0. {
            continue;
        }
        let ba = f32::from(below[3]) / 255.;
        let alpha = ta + ba * (1. - ta);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mix = |t: u8, b: u8| {
            ((f32::from(t) * ta + f32::from(b) * ba * (1. - ta)) / alpha)
                .round()
                .clamp(0., 255.) as u8
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let alpha_byte = (alpha * 255.).round().clamp(0., 255.) as u8;
        *below = image::Rgba([
            mix(above[0], below[0]),
            mix(above[1], below[1]),
            mix(above[2], below[2]),
            alpha_byte,
        ]);
    }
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
        laid(mode, Layout::Pile)
    }

    fn laid(mode: Mode, layout: Layout) -> Arc<Thumbnails> {
        let thumbnails = Thumbnails::new(Scheduler::new(2));
        thumbnails.register("test", Arc::new(Painter));
        thumbnails.register(
            "test",
            Arc::new(Covers {
                mode,
                layout,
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

    /// The color of the print in front: every layout lays it over the
    /// cover's middle.
    fn front(image: &Image) -> [u8; 4] {
        at(image, image.width / 2, image.height / 2)
    }

    /// Whether `color` shows anywhere among the columns `columns` of the
    /// cover.
    fn shows(image: &Image, color: [u8; 4], columns: std::ops::Range<u32>) -> bool {
        columns
            .flat_map(|x| (0..image.height).map(move |y| (x, y)))
            .any(|(x, y)| at(image, x, y) == color)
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
            assert_eq!(front(&made), BLUE, "{size:?}");
            // In front of the first pictures.
            assert!(shows(&made, RED, 0..made.width), "{size:?}");
        }
        // Its cover alone: one print, the cover.
        let made = cover(&service(Mode::Cover), dir.path(), ThumbSize::Normal).unwrap();
        assert_eq!(front(&made), BLUE);
        assert!(!shows(&made, RED, 0..made.width));
        // A hidden name the list gives is a cover too, as the folder's
        // preview takes it; other hidden files are passed over.
        let hidden = folder(&[("a.png", RED), (".folder.png", GREEN)]);
        let made = cover(&thumbnails, hidden.path(), ThumbSize::Normal).unwrap();
        assert_eq!(front(&made), GREEN);
    }

    /// A folder left while its pictures are made has no cover yet: never
    /// one of the pictures made until then, which the service would keep.
    #[test]
    fn a_folder_left_halfway_has_no_cover_yet() {
        /// Draws one picture, and the folder is left.
        struct Leaves(CancelToken);
        impl ThumbnailProvider for Leaves {
            fn id(&self) -> &'static str {
                "leaves"
            }
            fn accepts(&self, req: &ThumbRequest) -> bool {
                Painter.accepts(req)
            }
            fn thumbnail(
                &self,
                req: &ThumbRequest,
                cancel: &CancelToken,
            ) -> anyhow::Result<Option<Image>> {
                let drawn = Painter.thumbnail(req, cancel);
                self.0.cancel();
                drawn
            }
        }
        let dir = folder(&[("a.png", RED), ("b.png", GREEN), ("c.png", BLUE)]);
        let left = CancelToken::new();
        let thumbnails = Thumbnails::new(Scheduler::new(2));
        thumbnails.register("test", Arc::new(Leaves(left.clone())));
        let covers = Covers {
            mode: Mode::Inside,
            layout: Layout::Pile,
            names: None,
            thumbnails: Arc::downgrade(&thumbnails),
        };
        let req = ThumbRequest {
            entry: EntryRef::new(FileId::new(77, 1 << 40), dir.path()),
            mime: Some(thumbnails.folder_type()),
            mtime: None,
            size: ThumbSize::Normal,
        };
        assert!(covers.thumbnail(&req, &left).unwrap().is_none());
        assert!(left.is_cancelled());
    }

    /// Without one, its first three pictures by name, piled, the first in
    /// front; hidden files, what is no picture and links are passed over.
    /// Fewer than three are one print.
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
        for (size, shape) in [
            (ThumbSize::Normal, (128, 85)),
            (ThumbSize::Large, (256, 171)),
        ] {
            let pile = cover(&thumbnails, dir.path(), size).unwrap();
            assert_eq!(
                (pile.width, pile.height),
                shape,
                "the room on a folder's front"
            );
            assert_eq!(front(&pile), RED, "{size:?}");
            // Behind it, each a step up and right: the last at the top
            // right, the fourth not at all.
            assert!(shows(&pile, BLUE, pile.width * 3 / 4..pile.width));
            assert!(shows(&pile, GREEN, 0..pile.width));
            assert!(!shows(&pile, GREY, 0..pile.width));
            // On a clear ground.
            assert!(at(&pile, 0, pile.height - 1)[3] < 128);
        }
        let one = cover(
            &laid(Mode::Inside, Layout::One),
            dir.path(),
            ThumbSize::Normal,
        )
        .unwrap();
        assert_eq!(front(&one), RED);
        assert!(!shows(&one, GREEN, 0..one.width));
        // Two: one print, not a pile of two.
        let two = folder(&[("a.png", RED), ("b.png", GREEN)]);
        let made = cover(&thumbnails, two.path(), ThumbSize::Large).unwrap();
        assert_eq!(front(&made), RED);
        assert!(!shows(&made, GREEN, 0..made.width));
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
        assert_eq!(front(&made), GREEN);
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
            layout: Layout::Pile,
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

    /// A fan leans the second print out to the right and the third to
    /// the left, behind the first.
    #[test]
    fn a_fan_leans_out_to_either_side() {
        let dir = folder(&[("a.png", RED), ("b.png", GREEN), ("c.png", BLUE)]);
        let fan = cover(
            &laid(Mode::Inside, Layout::Fan),
            dir.path(),
            ThumbSize::Large,
        )
        .unwrap();
        assert_eq!(front(&fan), RED);
        let third = fan.width / 3;
        assert!(shows(&fan, GREEN, fan.width - third..fan.width));
        assert!(!shows(&fan, GREEN, 0..third));
        assert!(shows(&fan, BLUE, 0..third));
        assert!(!shows(&fan, BLUE, fan.width - third..fan.width));
        // Its edges smoothed where it leans: some pixel neither clear nor
        // whole.
        assert!(fan.rgba.chunks(4).any(|p| p[3] > 0 && p[3] < 255));
    }
}
