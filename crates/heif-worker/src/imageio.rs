//! `ImageIO`'s decoding (ADR-174), macOS's: the system's own decoder of
//! HEIC (since macOS 10.13) and AVIF (since macOS 13), with Apple's
//! codecs, so a Mac's package carries no libheif, libde265 or AV1 decoder.
//! Behind the protocol libheif's helper speaks, with these differences:
//!
//! - The picture's size as stored, its Orientation and its alpha are its
//!   properties (`CGImageSourceCopyPropertiesAtIndex`), read without
//!   decoding it; the Orientation, which `ImageIO` reads from a HEIF's
//!   `irot` and `imir`, is applied here (`Turn::of_orientation`), as
//!   libheif's helper turns a tiled region.
//! - A region is cut from the whole, decoded: 0 tiles said.
//! - The thumbnail it carries is `ImageIO`'s, never made from the picture
//!   (`kCGImageSourceCreateThumbnailFromImageIfAbsent` off), turned as
//!   the picture is shown; it is decoded to say its size.
//! - Pixels are drawn into 8-bit sRGB by Core Graphics: a photo in Display
//!   P3 or of 10 bits (an iPhone's) is converted as the system shows it.
//! - The bound (`most`) is asked of the size the file says before
//!   anything is decoded, of the picture as stored and as shown; what
//!   `ImageIO` reads besides is `ImageIO`'s.
// The system's calls take raw pointers and CF types: each `unsafe` block
// says why its call is sound, and nothing unsafe leaves the module.
#![allow(unsafe_code)]

use std::path::Path;

use objc2_core_foundation::{
    CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CFURL, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, kCGColorSpaceSRGB,
};
use objc2_image_io::{
    CGImageSource, kCGImagePropertyHasAlpha, kCGImagePropertyOrientation,
    kCGImagePropertyPixelHeight, kCGImagePropertyPixelWidth,
    kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailFromImageIfAbsent,
    kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceShouldCache,
};

use super::{
    Pixels, Turn, carried_fits, channels, inside, shown_size, stored_region, turned, within,
};

/// `ImageIO` is the system's: there is nothing to load. Asked whether it
/// names any type it reads, which every macOS does.
pub(crate) fn init() -> anyhow::Result<()> {
    // SAFETY: a call with no argument; the array it hands over is released
    // by its `CFRetained`.
    let types = unsafe { CGImageSource::type_identifiers() };
    anyhow::ensure!(types.count() > 0, "ImageIO reads no type");
    Ok(())
}

/// A file opened by `ImageIO`, its primary picture's facts read.
pub(crate) struct Picture {
    source: CFRetained<CGImageSource>,
    index: usize,
    /// Its size as stored, before it is turned.
    stored: (u32, u32),
    /// How it is shown.
    turns: Vec<Turn>,
    alpha: bool,
}

/// A dictionary of options, every key one of `ImageIO`'s, every value yes
/// or no.
fn options(pairs: &[(&CFString, bool)]) -> CFRetained<CFDictionary<CFString, CFType>> {
    let keys = pairs.iter().map(|(key, _)| *key).collect::<Vec<_>>();
    let values = pairs
        .iter()
        .map(|&(_, value)| -> &CFType { CFBoolean::new(value) })
        .collect::<Vec<_>>();
    CFDictionary::from_slices(&keys, &values)
}

/// Options that keep nothing decoded: one picture a run.
fn uncached() -> CFRetained<CFDictionary<CFString, CFType>> {
    // SAFETY: `ImageIO`'s constant key, alive for the program.
    let key = unsafe { kCGImageSourceShouldCache };
    options(&[(key, false)])
}

/// The number `properties` holds at `key`, where it holds one.
fn number(properties: &CFDictionary<CFString, CFType>, key: &CFString) -> Option<i64> {
    properties.get(key)?.downcast::<CFNumber>().ok()?.as_i64()
}

impl Picture {
    /// The primary picture of `path`, refused past `most` pixels as it is
    /// stored and as it is shown, before anything of it is decoded.
    pub(crate) fn open(path: &Path, most: u64) -> anyhow::Result<Picture> {
        let url = CFURL::from_file_path(path)
            .ok_or_else(|| anyhow::anyhow!("the picture's path is no URL"))?;
        let options = uncached();
        // SAFETY: a file URL and a dictionary of ImageIO's keys, both alive
        // for the call; the source is released by its `CFRetained`.
        let source = unsafe { CGImageSource::with_url(&url, Some(options.as_opaque())) }
            .ok_or_else(|| anyhow::anyhow!("ImageIO cannot open the picture"))?;
        // SAFETY: the source is valid; it says how many pictures it holds,
        // and which is the primary one (its first where it says none).
        let (count, index) = unsafe { (source.count(), source.primary_image_index()) };
        anyhow::ensure!(count > 0, "ImageIO reads no picture in the file");
        let index = if index < count { index } else { 0 };
        // SAFETY: an index within the count; the dictionary is released by
        // its `CFRetained`, its keys ImageIO's strings, its values CF types.
        let properties = unsafe { source.properties_at_index(index, None) }
            .ok_or_else(|| anyhow::anyhow!("ImageIO says nothing of the picture"))?;
        // SAFETY: a properties dictionary is keyed by strings.
        let properties = unsafe { properties.cast_unchecked::<CFString, CFType>() };
        // SAFETY: ImageIO's constant keys, alive for the program.
        let (width, height, orientation, alpha) = unsafe {
            (
                number(properties, kCGImagePropertyPixelWidth),
                number(properties, kCGImagePropertyPixelHeight),
                number(properties, kCGImagePropertyOrientation),
                properties
                    .get(kCGImagePropertyHasAlpha)
                    .and_then(|value| value.downcast::<CFBoolean>().ok())
                    .is_some_and(|value| value.as_bool()),
            )
        };
        let (Some(width), Some(height)) = (width, height) else {
            anyhow::bail!("ImageIO says no size of the picture");
        };
        let stored = (u32::try_from(width)?, u32::try_from(height)?);
        anyhow::ensure!(stored.0 > 0 && stored.1 > 0, "the picture is empty");
        within(stored.0, stored.1, most)?;
        let turns =
            Turn::of_orientation(orientation.and_then(|o| u32::try_from(o).ok()).unwrap_or(1));
        Ok(Picture {
            source,
            index,
            stored,
            turns,
            alpha,
        })
    }

    /// Its size as shown, and whether it has an alpha channel.
    pub(crate) fn size(&self) -> (u32, u32, bool) {
        let (width, height) = shown_size(&self.turns, self.stored);
        (width, height, self.alpha)
    }

    /// The picture, decoded as stored.
    fn image(&self) -> anyhow::Result<CFRetained<CGImage>> {
        let options = uncached();
        // SAFETY: an index within the count, and ImageIO's keys; the
        // picture is released by its `CFRetained`.
        let image = unsafe {
            self.source
                .image_at_index(self.index, Some(options.as_opaque()))
        }
        .ok_or_else(|| anyhow::anyhow!("ImageIO cannot decode the picture"))?;
        let size = (
            u32::try_from(CGImage::width(Some(&image)))?,
            u32::try_from(CGImage::height(Some(&image)))?,
        );
        anyhow::ensure!(
            size == self.stored,
            "ImageIO decoded {size:?}, where it said {:?}",
            self.stored
        );
        Ok(image)
    }

    /// Its pixels, as shown.
    pub(crate) fn decode(&self) -> anyhow::Result<Pixels> {
        let image = self.image()?;
        let [width, height] = [self.stored.0, self.stored.1];
        let pixels = draw(&image, [0, 0, width, height], self.alpha)?;
        let (pixels, width, height) =
            turned(&self.turns, pixels, (width, height), channels(self.alpha));
        Ok((pixels, width, height, self.alpha))
    }

    /// The part `[x, y, width, height]` of it as shown, cut from the
    /// whole; 0 tiles decoded.
    pub(crate) fn region(&self, region: [u32; 4]) -> anyhow::Result<(Pixels, u32)> {
        let (own_width, own_height, alpha) = self.size();
        anyhow::ensure!(
            inside(region, (own_width, own_height)),
            "the region is not within the picture"
        );
        let stored = stored_region(&self.turns, self.stored, region);
        let image = self.image()?;
        let pixels = draw(&image, stored, alpha)?;
        let (pixels, width, height) =
            turned(&self.turns, pixels, (stored[2], stored[3]), channels(alpha));
        anyhow::ensure!(
            (width, height) == (region[2], region[3]),
            "the part turned is {width} × {height}"
        );
        Ok(((pixels, width, height, alpha), 0))
    }

    /// The thumbnail the file carries, turned as the picture is shown:
    /// none where it carries none, or one whose proportions are not the
    /// picture's (`carried_fits`). `ImageIO` answers a small picture that
    /// carries none with the picture itself (a PNG of 60 × 40, macOS 26),
    /// asked to make none or not: one as large as the picture is none.
    fn carried(&self) -> Option<CFRetained<CGImage>> {
        // SAFETY: `ImageIO`'s constant keys, alive for the program.
        let pairs = unsafe {
            [
                // The one it carries, never one made from the picture.
                (kCGImageSourceCreateThumbnailFromImageIfAbsent, false),
                (kCGImageSourceCreateThumbnailFromImageAlways, false),
                // Turned as the picture is shown.
                (kCGImageSourceCreateThumbnailWithTransform, true),
                (kCGImageSourceShouldCache, false),
            ]
        };
        let options = options(&pairs);
        // SAFETY: an index within the count, and ImageIO's keys; the
        // thumbnail is released by its `CFRetained`.
        let thumbnail = unsafe {
            self.source
                .thumbnail_at_index(self.index, Some(options.as_opaque()))
        }?;
        let size = (
            u32::try_from(CGImage::width(Some(&thumbnail))).ok()?,
            u32::try_from(CGImage::height(Some(&thumbnail))).ok()?,
        );
        let (own_width, own_height, _) = self.size();
        let own = (own_width, own_height);
        (size != own && carried_fits(size, own)).then_some(thumbnail)
    }

    /// The size of the thumbnail it carries as shown, `(0, 0)` for none.
    pub(crate) fn carried_size(&self) -> (u32, u32) {
        self.carried().map_or((0, 0), |thumbnail| {
            (
                u32::try_from(CGImage::width(Some(&thumbnail))).unwrap_or(0),
                u32::try_from(CGImage::height(Some(&thumbnail))).unwrap_or(0),
            )
        })
    }

    /// The thumbnail it carries, decoded, as shown.
    pub(crate) fn thumbnail(&self) -> anyhow::Result<Option<Pixels>> {
        let Some(thumbnail) = self.carried() else {
            return Ok(None);
        };
        let (width, height) = (
            u32::try_from(CGImage::width(Some(&thumbnail)))?,
            u32::try_from(CGImage::height(Some(&thumbnail)))?,
        );
        let pixels = draw(&thumbnail, [0, 0, width, height], self.alpha)?;
        Ok(Some((pixels, width, height, self.alpha)))
    }
}

/// The part `[x, y, width, height]` (from its top left) of `image`, drawn
/// into 8-bit sRGB: its rows packed, RGBA with straight alpha where
/// `alpha`, else RGB.
fn draw(image: &CGImage, [x, y, width, height]: [u32; 4], alpha: bool) -> anyhow::Result<Vec<u8>> {
    let (w, h) = (width as usize, height as usize);
    let mut rgba = vec![0u8; w * h * 4];
    // SAFETY: Apple's constant name of a colour space it has.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
        .ok_or_else(|| anyhow::anyhow!("no sRGB colour space"))?;
    let kept = if alpha {
        CGImageAlphaInfo::PremultipliedLast
    } else {
        CGImageAlphaInfo::NoneSkipLast
    };
    let layout = kept.0 | CGImageByteOrderInfo::Order32Big.0;
    // SAFETY: a buffer of `w × h` RGBA pixels, rows of `w × 4` bytes,
    // alive while the context draws into it.
    let context = unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            w,
            h,
            8,
            w * 4,
            Some(&space),
            layout,
        )
    }
    .ok_or_else(|| anyhow::anyhow!("no bitmap of {width} × {height}"))?;
    // The context's origin is its bottom left, its buffer's first row its
    // top: the whole picture is drawn shifted so that the part's top left
    // lands at the buffer's start.
    let (whole_width, whole_height) = (
        CGImage::width(Some(image)) as f64,
        CGImage::height(Some(image)) as f64,
    );
    let at = CGRect {
        origin: CGPoint {
            x: -f64::from(x),
            y: f64::from(height) + f64::from(y) - whole_height,
        },
        size: CGSize {
            width: whole_width,
            height: whole_height,
        },
    };
    CGContext::draw_image(Some(&context), at, Some(image));
    drop(context);
    if !alpha {
        return Ok(rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect());
    }
    // Straight alpha from premultiplied, a colour over a partly
    // transparent pixel divided back out.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        if alpha != 0 && alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel =
                    u8::try_from((u16::from(*channel) * 255 + alpha / 2) / alpha).unwrap_or(255);
            }
        }
    }
    Ok(rgba)
}
