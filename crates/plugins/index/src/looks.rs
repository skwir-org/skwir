//! A picture's looks as 64 bits (`index.phash`, ADR-091): a perceptual
//! hash, alike for a picture resized, saved again with a coarser JPEG,
//! slightly cropped or brightened, and unlike for another picture.
//! Similar pictures are told by it (`cleaners.similar_pictures`,
//! ADR-095, 7): two pictures whose hashes differ in a few of their 64
//! bits look alike.
//!
//! It is read from the picture's thumbnail, the smallest the thumbnail
//! service keeps (`ThumbSize::Normal`), never from the original: as cheap
//! as a thumbnail (often one the desktop's cache holds already), and every
//! type the service draws has one. A picture is taken by its type (the
//! desktop's database: an image, `mime::Kind::Image`), never by a list of
//! extensions; what is read is what a link leads to, never the link's own
//! entry; a special file and a private file are never read. A failed
//! read (no thumbnail made, a cancel) is an error, so nothing is kept and
//! it is asked again; a picture of one color says nothing (it has no looks
//! to compare: its hash would be the rounding of zeros).
//!
//! The hash (`phash`): the thumbnail laid on white, made grey (luma, as
//! Rec. 601 weighs sRGB values), averaged down to 32 × 32 by area; the
//! 2-D DCT-II of that, its 8 × 8 lowest frequencies after the first row
//! and column (1 to 8 each way: pHash's own, as Zauner's 2010 benchmark
//! of it has it); each bit says whether its coefficient is above their
//! median, so 32 bits are set and two hashes differ in an even number.
//! Measured against the `imagehash` library's variant (the 8 × 8 from
//! (0, 0), the DC term and the first row and column in), on 48 synthetic
//! pictures and 16 variants of each (`docs/STATUS-LOG.md`, 2026-12-08):
//! within 10 bits it finds 82 % of the copies (the other 87 %), and none
//! of 325,992 pairs of unrelated pictures, where the other takes 564 of
//! them for alike, 562 a page of text for another: the first row and
//! column are what lines of text share.
//! Brightness moves the DC term alone, which is left out, and contrast
//! scales every coefficient and their median alike: neither changes a
//! bit. A picture whose grey is nearly even (a smooth gradient) keeps its
//! energy in one or two coefficients, the others' signs are noise: its
//! copies may be missed, never taken for another's.

use std::ffi::OsStr;
use std::path::Path;
use std::sync::{Arc, Weak};
use std::time::{Duration, UNIX_EPOCH};

use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::entry::Value;
use skwir_core::entry::keys::PHASH;
use skwir_core::fields::FieldProvider;
use skwir_core::op::EntryRef;
use skwir_core::thumbs::{Image, ThumbRequest, ThumbSize, Thumbnails};
use skwir_platform::mime::{self, Kind};

/// The side of the grey square the hash is read from.
const SIDE: usize = 32;
/// The side of the square of low frequencies its bits come from.
const LOW: usize = 8;
/// The first of them each way: the DC term, the first row and the first
/// column left out.
const FIRST: usize = 1;
/// Under this spread of its grey (a standard deviation, in levels of
/// 255), a picture is of one color: it says nothing of its looks.
const PLAIN: f64 = 1.0;

/// The provider of `index.phash`: the thumbnail service it reads, the app
/// whose privacy it asks.
pub(crate) struct Looks {
    thumbnails: Arc<Thumbnails>,
    app: Weak<App>,
}

impl Looks {
    pub(crate) fn new(app: &App) -> Self {
        Looks {
            thumbnails: Arc::clone(&app.thumbnails),
            app: app.weak(),
        }
    }
}

/// Whether a file named `name` is a picture, by its type.
pub(crate) fn is_picture(name: &OsStr) -> bool {
    mime::by_name(name).is_some_and(|mime| mime::is_kind(&mime, Kind::Image))
}

impl FieldProvider for Looks {
    fn id(&self) -> &'static str {
        "index.looks"
    }

    /// 1: pHash's DCT hash of the Normal thumbnail's 32 × 32 grey.
    fn version(&self) -> u32 {
        1
    }

    fn keys(&self) -> &'static [&'static str] {
        &[PHASH]
    }

    fn accepts(&self, _key: &str, name: &OsStr) -> bool {
        is_picture(name)
    }

    fn read(&self, key: &str, path: &Path, cancel: &CancelToken) -> anyhow::Result<Option<Value>> {
        anyhow::ensure!(key == PHASH, "not a key of the looks");
        // What a link leads to, under its own name; nothing for a special
        // file, a folder or a link that leads nowhere.
        let Some(content) = skwir_core::fs::content_path(path) else {
            anyhow::bail!("no picture there to read");
        };
        let app = self
            .app
            .upgrade()
            .ok_or_else(|| anyhow::anyhow!("closing"))?;
        // Never read, and nothing kept: the folder may be made public.
        anyhow::ensure!(!app.privacy().holds(&content), "private: not read");
        drop(app);
        let Some((file, _, modified)) = skwir_core::fields::identity_of(&content) else {
            anyhow::bail!("no picture there to read");
        };
        // A file (`content_path` leads to nothing else), typed by its name
        // as the window's request for its picture is: one picture of it.
        let typed = mime::of_typed(&skwir_core::fs::typed_by_name(&content));
        let req = ThumbRequest {
            entry: EntryRef::new(file, content.to_path_buf()),
            mime: typed.map(|mime| Arc::from(mime.as_str())),
            mtime: Some(UNIX_EPOCH + Duration::from_nanos(modified)),
            size: ThumbSize::Normal,
        };
        // Made here, on the field's worker in the file's lane, not queued
        // for the service's workers (a remote's one would wait behind it).
        let Some(image) = self.thumbnails.made_now(&req, cancel)? else {
            anyhow::bail!("no thumbnail made of it");
        };
        anyhow::ensure!(image.is_whole(), "a thumbnail of the wrong size");
        Ok(phash(&image).map(Value::UInt))
    }
}

/// The looks of `image` (RGBA, straight alpha) as 64 bits; `None` for a
/// picture of one color.
pub(crate) fn phash(image: &Image) -> Option<u64> {
    let grey = grey(image)?;
    let low = lowest(&grey);
    Some(bits(&low))
}

/// `image` laid on white, as grey (0 to 255), averaged by area down (or
/// up) to [`SIDE`] × [`SIDE`]; `None` for one of a single color, or one of
/// no pixels.
pub(crate) fn grey(image: &Image) -> Option<[f64; SIDE * SIDE]> {
    let (width, height) = (image.width as usize, image.height as usize);
    if width == 0 || height == 0 || image.rgba.len() < width * height * 4 {
        return None;
    }
    let luma = |at: usize| {
        let px = &image.rgba[at * 4..at * 4 + 4];
        let alpha = f64::from(px[3]) / 255.0;
        let on_white = |c: u8| f64::from(c) * alpha + 255.0 * (1.0 - alpha);
        0.299 * on_white(px[0]) + 0.587 * on_white(px[1]) + 0.114 * on_white(px[2])
    };
    let across = spans(width);
    let down = spans(height);
    // Each row of the picture averaged into SIDE columns, then the rows
    // into SIDE rows: linear in the picture's pixels.
    let mut rows = vec![[0.0; SIDE]; height];
    for (y, row) in rows.iter_mut().enumerate() {
        for (column, span) in across.iter().enumerate() {
            row[column] = span.iter().map(|&(x, w)| w * luma(y * width + x)).sum();
        }
    }
    let mut grey = [0.0; SIDE * SIDE];
    for (row, span) in down.iter().enumerate() {
        for column in 0..SIDE {
            grey[row * SIDE + column] = span.iter().map(|&(y, w)| w * rows[y][column]).sum();
        }
    }
    #[allow(clippy::cast_precision_loss)] // 1024 cells.
    let cells = (SIDE * SIDE) as f64;
    let mean = grey.iter().sum::<f64>() / cells;
    let spread = (grey.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / cells).sqrt();
    (spread >= PLAIN).then_some(grey)
}

/// For each of [`SIDE`] cells across `len` pixels, the pixels it covers
/// and how much of each, its weights summing to one: each pixel shares
/// itself among the cells it falls in.
fn spans(len: usize) -> Vec<Vec<(usize, f64)>> {
    #[allow(clippy::cast_precision_loss)] // A picture's side.
    let scale = len as f64 / SIDE as f64;
    (0..SIDE)
        .map(|cell| {
            #[allow(clippy::cast_precision_loss)] // Under 32.
            let (start, end) = (cell as f64 * scale, (cell + 1) as f64 * scale);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            // Within the picture's side.
            let (first, last) = (start.floor() as usize, (end.ceil() as usize).min(len));
            (first..last.max(first + 1))
                .map(|pixel| {
                    #[allow(clippy::cast_precision_loss)] // A picture's side.
                    let (from, to) = (pixel as f64, (pixel + 1) as f64);
                    let covered = to.min(end) - from.max(start);
                    (pixel.min(len - 1), covered.max(0.0) / scale)
                })
                .filter(|&(_, weight)| weight > 0.0)
                .collect()
        })
        .collect()
}

/// The [`LOW`] × [`LOW`] low frequencies of `grey`'s 2-D DCT-II from
/// [`FIRST`] each way (row by row: `low[v * LOW + u]`, `u` across).
pub(crate) fn lowest(grey: &[f64; SIDE * SIDE]) -> [f64; LOW * LOW] {
    // cos(π (2x + 1) u / 2N), for the frequencies kept.
    let mut cos = [[0.0; SIDE]; LOW];
    for (u, row) in cos.iter_mut().enumerate() {
        let u = u + FIRST;
        for (x, c) in row.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)] // Under 64.
            let angle = std::f64::consts::PI * (2 * x + 1) as f64 * u as f64 / (2 * SIDE) as f64;
            *c = angle.cos();
        }
    }
    // Across first: each row's LOW frequencies, then down.
    let mut across = [[0.0; LOW]; SIDE];
    for (y, out) in across.iter_mut().enumerate() {
        let row = &grey[y * SIDE..(y + 1) * SIDE];
        for (u, value) in out.iter_mut().enumerate() {
            *value = row.iter().zip(&cos[u]).map(|(g, c)| g * c).sum();
        }
    }
    let mut low = [0.0; LOW * LOW];
    for v in 0..LOW {
        for u in 0..LOW {
            low[v * LOW + u] = (0..SIDE).map(|y| across[y][u] * cos[v][y]).sum();
        }
    }
    low
}

/// Each coefficient above the median of them all, as a bit: the first the
/// lowest.
pub(crate) fn bits(low: &[f64; LOW * LOW]) -> u64 {
    let mut sorted = *low;
    sorted.sort_unstable_by(f64::total_cmp);
    let median = f64::midpoint(sorted[LOW * LOW / 2 - 1], sorted[LOW * LOW / 2]);
    low.iter()
        .enumerate()
        .filter(|(_, c)| **c > median)
        .fold(0, |hash, (bit, _)| hash | 1 << bit)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use image::{ImageEncoder as _, RgbImage, imageops};
    use parking_lot::Mutex;
    use skwir_core::app::AppConfig;
    use skwir_core::thumbs::ThumbnailProvider;
    use skwir_platform::thumb_providers::ImageDecoder;

    use super::*;

    /// The distance under which the cleaners take two pictures for alike
    /// by default (`skwir_plugin_cleaners`'s `similar::DISTANCE`, the two
    /// plugins never meeting but at core's key): the number measured.
    const ALIKE: u32 = 10;

    fn distance(a: u64, b: u64) -> u32 {
        (a ^ b).count_ones()
    }

    /// A small generator of numbers, the same at every run.
    struct Dice(u64);

    impl Dice {
        fn next(&mut self) -> u64 {
            // xorshift64*
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }

        fn unit(&mut self) -> f64 {
            #[allow(clippy::cast_precision_loss)] // A fraction.
            let unit = (self.next() >> 11) as f64 / (1_u64 << 53) as f64;
            unit
        }

        fn color(&mut self) -> [f64; 3] {
            [
                self.unit() * 255.0,
                self.unit() * 255.0,
                self.unit() * 255.0,
            ]
        }
    }

    /// A scene of seed `seed` drawn `width` × `height`: a sky shading down
    /// to a horizon, ground under it, and boxes and discs on it, each where
    /// its seed says, as fractions of the picture (any size draws the same
    /// scene).
    fn scene(seed: u64, width: u32, height: u32) -> RgbImage {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let (top, bottom, ground) = (dice.color(), dice.color(), dice.color());
        let horizon = 0.3 + 0.4 * dice.unit();
        let shapes: Vec<(bool, [f64; 4], [f64; 3])> = (0..6)
            .map(|_| {
                let at = [
                    dice.unit(),
                    dice.unit(),
                    0.08 + 0.2 * dice.unit(),
                    0.08 + 0.2 * dice.unit(),
                ];
                (dice.unit() < 0.5, at, dice.color())
            })
            .collect();
        RgbImage::from_fn(width, height, |x, y| {
            let (fx, fy) = (
                (f64::from(x) + 0.5) / f64::from(width),
                (f64::from(y) + 0.5) / f64::from(height),
            );
            let mut rgb = if fy < horizon {
                let t = fy / horizon;
                [0, 1, 2].map(|c| top[c] * (1.0 - t) + bottom[c] * t)
            } else {
                ground
            };
            for (disc, [cx, cy, w, h], color) in &shapes {
                let inside = if *disc {
                    ((fx - cx) / w).powi(2) + ((fy - cy) / h).powi(2) < 1.0
                } else {
                    (fx - cx).abs() < *w && (fy - cy).abs() < *h
                };
                if inside {
                    rgb = *color;
                }
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0 to 255.
            image::Rgb(rgb.map(|c| c.round().clamp(0.0, 255.0) as u8))
        })
    }

    /// `picture` as the thumbnails hand a picture.
    fn image_of(picture: &RgbImage) -> Image {
        let rgba = image::DynamicImage::ImageRgb8(picture.clone()).into_rgba8();
        Image {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw().into(),
        }
    }

    fn looks(picture: &RgbImage) -> u64 {
        phash(&image_of(picture)).expect("a picture with looks")
    }

    fn jpeg(picture: &RgbImage, quality: u8) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality)
            .write_image(
                picture.as_raw(),
                picture.width(),
                picture.height(),
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        bytes
    }

    #[cfg(unix)] // Asked by the Unix test alone (a socket, links).
    fn png(picture: &RgbImage) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(
                picture.as_raw(),
                picture.width(),
                picture.height(),
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        bytes
    }

    /// A scene resized, saved again as a coarse JPEG, a little cropped or
    /// brightened looks like itself; another scene does not; a uniform
    /// brightening changes no bit.
    #[test]
    fn a_picture_resized_re_encoded_or_cropped_looks_like_itself_another_does_not() {
        let base = scene(1, 960, 720);
        let hash = looks(&base);
        let half = imageops::resize(&base, 480, 360, imageops::FilterType::Triangle);
        let half_jpeg = image::load_from_memory(&jpeg(&half, 60))
            .unwrap()
            .into_rgb8();
        let cropped = imageops::crop_imm(&base, 29, 22, 902, 676).to_image();
        let brighter = imageops::brighten(&base, 20);
        for (what, variant) in [
            ("resized", &half),
            ("re-encoded", &half_jpeg),
            ("cropped", &cropped),
            ("brighter", &brighter),
        ] {
            let apart = distance(hash, looks(variant));
            assert!(apart <= ALIKE, "{what}: {apart} bits apart");
        }
        for other in 2..8 {
            let apart = distance(hash, looks(&scene(other, 960, 720)));
            assert!(apart > ALIKE, "scene {other}: {apart} bits apart");
        }
    }

    /// A picture of one color has no looks; one whose grey barely varies
    /// neither.
    #[test]
    fn a_picture_of_one_color_says_nothing() {
        for color in [[0, 0, 0], [255, 255, 255], [200, 30, 90]] {
            let plain = RgbImage::from_pixel(300, 200, image::Rgb(color));
            assert_eq!(phash(&image_of(&plain)), None, "{color:?}");
        }
        // A transparent picture is laid on white.
        let clear = Image {
            width: 4,
            height: 4,
            rgba: vec![0; 64].into(),
        };
        assert_eq!(phash(&clear), None);
        let empty = Image {
            width: 0,
            height: 0,
            rgba: Vec::new().into(),
        };
        assert_eq!(phash(&empty), None);
    }

    /// The grey of a picture smaller than 32 pixels across is spread over
    /// the 32 cells, and every cell's weights sum to one.
    #[test]
    fn every_cell_takes_its_share_whatever_the_side() {
        for len in [1, 7, 31, 32, 33, 100, 128, 1001] {
            for (cell, span) in spans(len).iter().enumerate() {
                let sum: f64 = span.iter().map(|(_, w)| w).sum();
                assert!((sum - 1.0).abs() < 1e-9, "{len}: cell {cell} sums to {sum}");
                assert!(span.iter().all(|(pixel, _)| *pixel < len));
            }
        }
    }

    /// The tests' own folder, on the home filesystem.
    fn base() -> tempfile::TempDir {
        let base = std::env::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        tempfile::tempdir_in(base).unwrap()
    }

    /// The platform's decoder of pictures, counting the files it is asked
    /// for.
    #[derive(Default)]
    struct Counted(Mutex<Vec<PathBuf>>);

    impl ThumbnailProvider for Counted {
        fn id(&self) -> &'static str {
            "test-decoder"
        }

        fn accepts(&self, req: &ThumbRequest) -> bool {
            ImageDecoder.accepts(req)
        }

        fn thumbnail(
            &self,
            req: &ThumbRequest,
            cancel: &CancelToken,
        ) -> anyhow::Result<Option<Image>> {
            self.0.lock().push(req.entry.path.clone());
            ImageDecoder.thumbnail(req, cancel)
        }
    }

    /// An app whose thumbnails the platform's decoder makes, with the
    /// looks' provider.
    fn app(dir: &Path) -> (Arc<App>, Arc<Counted>) {
        let app = App::new(AppConfig::ephemeral(dir.join("app"))).unwrap();
        let decoder = Arc::new(Counted::default());
        app.thumbnails
            .register("test", Arc::clone(&decoder) as Arc<dyn ThumbnailProvider>);
        app.fields.register("index", Arc::new(Looks::new(&app)));
        (app, decoder)
    }

    #[cfg(unix)] // Asked by the Unix test alone (a socket, links).
    fn asked(app: &App, path: &Path) -> Option<u64> {
        app.fields
            .get(PHASH, path, &CancelToken::new())
            .and_then(|value| value.as_u64())
    }

    /// Asked of files, the looks come from each picture's thumbnail: a
    /// copy resized and saved as a JPEG looks like its PNG, another scene
    /// does not, a link is read as what it leads to; a text file, a socket
    /// and a picture in a private folder are never read.
    #[cfg(unix)]
    #[test]
    fn the_looks_are_read_from_the_thumbnail_of_a_picture_alone() {
        let tmp = base();
        let root = tmp.path().join("pictures ‘here’");
        std::fs::create_dir_all(root.join("private café")).unwrap();
        let scene_one = scene(11, 1200, 800);
        let half = imageops::resize(&scene_one, 600, 400, imageops::FilterType::Lanczos3);
        std::fs::write(root.join("it's a scene.png"), png(&scene_one)).unwrap();
        std::fs::write(root.join("copy “small”.jpg"), jpeg(&half, 55)).unwrap();
        std::fs::write(root.join("other.png"), png(&scene(12, 1200, 800))).unwrap();
        std::fs::write(root.join("notes.txt"), b"no picture").unwrap();
        std::fs::write(root.join("private café/.private"), b"").unwrap();
        std::fs::write(root.join("private café/kept.png"), png(&scene_one)).unwrap();
        std::os::unix::fs::symlink(root.join("it's a scene.png"), root.join("link.png")).unwrap();
        let _socket = std::os::unix::net::UnixListener::bind(root.join("socket.png")).unwrap();
        let (app, decoder) = app(tmp.path());

        let original = asked(&app, &root.join("it's a scene.png")).expect("its looks");
        let copy = asked(&app, &root.join("copy “small”.jpg")).expect("the copy's");
        let other = asked(&app, &root.join("other.png")).expect("the other's");
        assert!(
            distance(original, copy) <= ALIKE,
            "{}",
            distance(original, copy)
        );
        assert!(
            distance(original, other) > ALIKE,
            "{}",
            distance(original, other)
        );
        assert_eq!(asked(&app, &root.join("link.png")), Some(original));
        assert_eq!(asked(&app, &root.join("notes.txt")), None);
        assert_eq!(asked(&app, &root.join("socket.png")), None);
        assert_eq!(asked(&app, &root.join("private café/kept.png")), None);
        let mut read: Vec<String> = decoder
            .0
            .lock()
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        read.sort();
        // The link's own entry is never read: its target is, once, its
        // answer kept by the target's identity.
        assert_eq!(read, ["copy “small”.jpg", "it's a scene.png", "other.png"]);
    }

    /// A file of a picture's name that no thumbnail is made of is not
    /// read: an error, never kept, so it is asked again.
    #[test]
    fn a_picture_with_no_thumbnail_is_unread_and_asked_again() {
        let tmp = base();
        let broken = tmp.path().join("broken.png");
        std::fs::write(&broken, b"not a png at all").unwrap();
        let (app, decoder) = app(tmp.path());
        let answers = |app: &App| {
            app.fields
                .answer_all(&[PHASH], &broken, None, &CancelToken::new())
                .pop()
                .unwrap()
        };
        assert_eq!(answers(&app), None, "no answer: unread");
        // The service remembers the file has no picture; once its tools
        // change it tries again, and so does the field.
        app.thumbnails.providers_changed();
        assert_eq!(answers(&app), None);
        assert_eq!(decoder.0.lock().len(), 2, "asked again, nothing kept");
    }

    /// The DCT of `grey` at the 8 × 8 frequencies from `(start, start)`.
    fn lowest_from(grey: &[f64; SIDE * SIDE], start: usize) -> [f64; LOW * LOW] {
        let mut low = [0.0; LOW * LOW];
        for v in 0..LOW {
            for u in 0..LOW {
                let (u, v) = (u + start, v + start);
                let mut sum = 0.0;
                for y in 0..SIDE {
                    for x in 0..SIDE {
                        #[allow(clippy::cast_precision_loss)] // Under 64.
                        let (cx, cy) = (
                            (std::f64::consts::PI * (2 * x + 1) as f64 * u as f64 / 64.0).cos(),
                            (std::f64::consts::PI * (2 * y + 1) as f64 * v as f64 / 64.0).cos(),
                        );
                        sum += grey[y * SIDE + x] * cx * cy;
                    }
                }
                low[(v - start) * LOW + (u - start)] = sum;
            }
        }
        low
    }

    /// The DCT built, by rows then columns, is the DCT from (1, 1) taken
    /// whole.
    #[test]
    fn the_fast_dct_is_the_dct() {
        let image = image_of(&scene(5, 200, 150));
        let grey = grey(&image).unwrap();
        let (fast, slow) = (lowest(&grey), lowest_from(&grey, FIRST));
        for (a, b) in fast.iter().zip(&slow) {
            assert!((a - b).abs() < 1e-6, "{a} {b}");
        }
    }

    /// A measurement, not a test: each picture of the folder
    /// `SKWIR_LOOKS_SAMPLES` hashed as the field hashes it (the platform's
    /// decoder's Normal thumbnail), by the DCT from (0, 0) (`imagehash`'s)
    /// and from (1, 1) (pHash's own, built), written to `SKWIR_LOOKS_OUT`
    /// as `name`, the two hashes in hex, the thumbnail's side and the
    /// microseconds the hash built took (`-` for a picture of one color).
    #[test]
    #[ignore = "a measurement over pictures named by SKWIR_LOOKS_SAMPLES"]
    fn measure_looks() {
        let samples = PathBuf::from(std::env::var_os("SKWIR_LOOKS_SAMPLES").unwrap());
        let out = PathBuf::from(std::env::var_os("SKWIR_LOOKS_OUT").unwrap());
        let mut names: Vec<PathBuf> = std::fs::read_dir(&samples)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        names.sort();
        let hashed = |path: &PathBuf| {
            let (file, _, modified) = skwir_core::fields::identity_of(path).unwrap();
            let req = ThumbRequest {
                entry: EntryRef::new(file, path.clone()),
                mime: mime::by_name(path.file_name().unwrap()).map(|m| Arc::from(m.as_str())),
                mtime: Some(UNIX_EPOCH + Duration::from_nanos(modified)),
                size: ThumbSize::Normal,
            };
            let image = ImageDecoder
                .thumbnail(&req, &CancelToken::new())
                .unwrap()
                .unwrap();
            let started = std::time::Instant::now();
            let built = phash(&image);
            let took = started.elapsed().as_micros();
            let from_dc = grey(&image).map(|grey| bits(&lowest_from(&grey, 0)));
            let hex =
                |hash: Option<u64>| hash.map_or_else(|| "-".to_owned(), |h| format!("{h:016x}"));
            format!(
                "{}\t{}\t{}\t{}x{}\t{took}\n",
                path.file_name().unwrap().to_string_lossy(),
                hex(from_dc),
                hex(built),
                image.width,
                image.height
            )
        };
        // Eight at a time: a debug build decodes slowly.
        let chunk = names.len().div_ceil(8).max(1);
        let said: Vec<String> = std::thread::scope(|scope| {
            let running: Vec<_> = names
                .chunks(chunk)
                .map(|paths| scope.spawn(move || paths.iter().map(hashed).collect::<String>()))
                .collect();
            running.into_iter().map(|run| run.join().unwrap()).collect()
        });
        std::fs::write(out, said.concat()).unwrap();
    }
}
