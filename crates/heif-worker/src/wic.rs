//! The Windows Imaging Component's decoding (ADR-174), Windows': the
//! decoders the system has, HEIC with Microsoft's HEIF and HEVC extensions,
//! AVIF with its AV1 extension, so Windows' package carries no libheif,
//! libde265 or AV1 decoder. Where they are not installed, nothing decodes,
//! and Skwir asks the shell's thumbnail instead (`heif::probe` tries a
//! picture of each type). Behind the protocol libheif's helper speaks,
//! with these differences:
//!
//! - The picture's size as stored is its frame's, its Orientation its
//!   metadata's (`System.Photo.Orientation`), applied here
//!   (`Turn::of_orientation`): WIC's decoders hand pixels as stored.
//! - A region is copied alone from the frame (`CopyPixels` with its
//!   rectangle, as stored), which a decoder may decode alone; 0 tiles said.
//! - The thumbnail it carries is its frame's (`GetThumbnail`), turned as
//!   the picture is shown.
//! - Pixels are converted to 8-bit RGB or RGBA (straight) by WIC, their
//!   colours as stored, as libheif's are.
// The system's calls are COM's: each `unsafe` block says why its call is
// sound, and nothing unsafe leaves the module.
#![allow(unsafe_code)]

use std::path::Path;

use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat24bppRGB, GUID_WICPixelFormat32bppRGBA,
    IWICBitmapFrameDecode, IWICBitmapSource, IWICImagingFactory, IWICPixelFormatInfo2,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PropVariantClear, PropVariantToUInt32,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::{HSTRING, Interface as _, w};

use super::{
    Pixels, Turn, carried_fits, channels, inside, shown_size, stored_region, turned, within,
};

/// COM for this process, and WIC's factory asked for once, which says
/// WIC is there.
pub(crate) fn init() -> anyhow::Result<()> {
    // SAFETY: COM for this thread, the only one that calls WIC; S_FALSE
    // (already) is no failure.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
    factory()?;
    Ok(())
}

/// WIC's factory.
fn factory() -> anyhow::Result<IWICImagingFactory> {
    // SAFETY: a class WIC registers, made in this process.
    Ok(unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }?)
}

/// A file opened by WIC, its first frame's facts read.
pub(crate) struct Picture {
    factory: IWICImagingFactory,
    frame: IWICBitmapFrameDecode,
    /// Its size as stored, before it is turned.
    stored: (u32, u32),
    /// How it is shown.
    turns: Vec<Turn>,
    alpha: bool,
}

impl Picture {
    /// The first picture of `path`, refused past `most` pixels as it is
    /// stored, before anything of it is decoded.
    pub(crate) fn open(path: &Path, most: u64) -> anyhow::Result<Picture> {
        let factory = factory()?;
        let name = HSTRING::from(path.as_os_str());
        // SAFETY: a NUL-terminated path, no vendor preferred, read alone.
        let decoder = unsafe {
            factory.CreateDecoderFromFilename(
                &name,
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
        }?;
        // SAFETY: the decoder is valid; its first frame is the picture.
        let frame = unsafe { decoder.GetFrame(0) }?;
        let (mut width, mut height) = (0, 0);
        // SAFETY: two numbers the frame fills.
        unsafe { frame.GetSize(&raw mut width, &raw mut height) }?;
        anyhow::ensure!(width > 0 && height > 0, "the picture is empty");
        within(width, height, most)?;
        let alpha = has_alpha(&factory, &frame).unwrap_or(false);
        let turns = Turn::of_orientation(orientation(&frame).unwrap_or(1));
        Ok(Picture {
            factory,
            frame,
            stored: (width, height),
            turns,
            alpha,
        })
    }

    /// Its size as shown, and whether it has an alpha channel.
    pub(crate) fn size(&self) -> (u32, u32, bool) {
        let (width, height) = shown_size(&self.turns, self.stored);
        (width, height, self.alpha)
    }

    /// Its pixels, as shown.
    pub(crate) fn decode(&self) -> anyhow::Result<Pixels> {
        let (width, height) = self.stored;
        let pixels = copy(
            &self.factory,
            &self.frame.cast()?,
            [0, 0, width, height],
            self.alpha,
        )?;
        let (pixels, width, height) =
            turned(&self.turns, pixels, (width, height), channels(self.alpha));
        Ok((pixels, width, height, self.alpha))
    }

    /// The part `[x, y, width, height]` of it as shown, copied alone from
    /// the frame as stored; 0 tiles decoded.
    pub(crate) fn region(&self, region: [u32; 4]) -> anyhow::Result<(Pixels, u32)> {
        let (own_width, own_height, alpha) = self.size();
        anyhow::ensure!(
            inside(region, (own_width, own_height)),
            "the region is not within the picture"
        );
        let stored = stored_region(&self.turns, self.stored, region);
        let pixels = copy(&self.factory, &self.frame.cast()?, stored, alpha)?;
        let (pixels, width, height) =
            turned(&self.turns, pixels, (stored[2], stored[3]), channels(alpha));
        anyhow::ensure!(
            (width, height) == (region[2], region[3]),
            "the part turned is {width} × {height}"
        );
        Ok(((pixels, width, height, alpha), 0))
    }

    /// The thumbnail the frame carries, as stored, and its size as shown:
    /// none where it carries none, or one whose proportions are not the
    /// picture's (`carried_fits`).
    fn carried(&self) -> Option<(IWICBitmapSource, (u32, u32))> {
        // SAFETY: the frame is valid; a decoder without one says so.
        let thumbnail = unsafe { self.frame.GetThumbnail() }.ok()?;
        let (mut width, mut height) = (0, 0);
        // SAFETY: two numbers the thumbnail fills.
        unsafe { thumbnail.GetSize(&raw mut width, &raw mut height) }.ok()?;
        let shown = shown_size(&self.turns, (width, height));
        let (own_width, own_height, _) = self.size();
        carried_fits(shown, (own_width, own_height)).then_some((thumbnail, (width, height)))
    }

    /// The size of the thumbnail it carries as shown, `(0, 0)` for none.
    pub(crate) fn carried_size(&self) -> (u32, u32) {
        self.carried()
            .map_or((0, 0), |(_, stored)| shown_size(&self.turns, stored))
    }

    /// The thumbnail it carries, decoded, as shown.
    pub(crate) fn thumbnail(&self) -> anyhow::Result<Option<Pixels>> {
        let Some((thumbnail, (width, height))) = self.carried() else {
            return Ok(None);
        };
        let pixels = copy(&self.factory, &thumbnail, [0, 0, width, height], self.alpha)?;
        let (pixels, width, height) =
            turned(&self.turns, pixels, (width, height), channels(self.alpha));
        Ok(Some((pixels, width, height, self.alpha)))
    }
}

/// Whether the frame's pixels have alpha, as its pixel format says.
fn has_alpha(factory: &IWICImagingFactory, frame: &IWICBitmapFrameDecode) -> anyhow::Result<bool> {
    // SAFETY: the frame is valid; its format is a GUID WIC knows, whose
    // information WIC gives.
    unsafe {
        let format = frame.GetPixelFormat()?;
        let info = factory
            .CreateComponentInfo(&raw const format)?
            .cast::<IWICPixelFormatInfo2>()?;
        Ok(info.SupportsTransparency()?.as_bool())
    }
}

/// The EXIF Orientation its metadata says, where it says one.
fn orientation(frame: &IWICBitmapFrameDecode) -> Option<u32> {
    // SAFETY: the frame is valid; the value read is cleared once read.
    unsafe {
        let reader = frame.GetMetadataQueryReader().ok()?;
        let mut value = PROPVARIANT::default();
        let read = reader
            .GetMetadataByName(w!("System.Photo.Orientation"), &raw mut value)
            .ok()
            .and_then(|()| PropVariantToUInt32(&raw const value).ok());
        let _ = PropVariantClear(&raw mut value);
        read
    }
}

/// The part `[x, y, width, height]` of `source` as stored, converted to
/// 8-bit RGBA with straight alpha where `alpha`, else RGB: its rows packed.
fn copy(
    factory: &IWICImagingFactory,
    source: &IWICBitmapSource,
    [x, y, width, height]: [u32; 4],
    alpha: bool,
) -> anyhow::Result<Vec<u8>> {
    let format = if alpha {
        GUID_WICPixelFormat32bppRGBA
    } else {
        GUID_WICPixelFormat24bppRGB
    };
    let row = width as usize * channels(alpha);
    let mut pixels = vec![0u8; row * height as usize];
    let rect = WICRect {
        X: i32::try_from(x)?,
        Y: i32::try_from(y)?,
        Width: i32::try_from(width)?,
        Height: i32::try_from(height)?,
    };
    // SAFETY: a converter of the source to a format WIC has, no palette;
    // a rectangle within the source and a buffer of its rows.
    unsafe {
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            source,
            &raw const format,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        converter.CopyPixels(&raw const rect, u32::try_from(row)?, &mut pixels)?;
    }
    Ok(pixels)
}
