//! Copies in another format (ADR-179), for the print helper's
//! `--convert` mode: a picture decoded whole (its depth, transparency,
//! colour profile, EXIF and XMP read), turned upright as it is shown,
//! and written as PNG, JPEG, lossless WebP, TIFF, BMP or a PDF of one
//! page, keeping all the format holds; an SVG drawn first. What the
//! format cannot hold is answered (`Loss`), never silently dropped.
use std::io::{Cursor, Read as _};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use image::codecs::bmp::BmpEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::tiff::TiffEncoder;
use image::codecs::webp::WebPEncoder;
use image::metadata::Orientation;
use image::{
    ColorType, DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat,
    ImageReader, Limits,
};
use skwir_core::convert::{Format, Job, Loss, Made};
use skwir_core::print::Picture;

use crate::picture::{
    APP1, EXIF_HEADER, MOST_BYTES, XMP_HEADER, chunk, told, upright_xmp, with_segments,
    without_location,
};
use crate::samples::{self, JpegExtras, Samples};

const UNREADABLE: &str = "The picture could not be read.";

/// The resolution a picture that says none is placed in a PDF at: the
/// one a screen shows it at.
const DPI: f64 = 96.0;

/// The fewest pixels an SVG is drawn at on its longer side.
const SVG_LONGEST: f64 = 1024.0;

/// The copy `job` asks, at `job.output`. `progress` is told how far it
/// went, as done of a total.
pub fn run(job: &Job, progress: &mut dyn FnMut(u64, u64)) -> Result<Made> {
    ensure!(
        job.to.is_picture_target(),
        "A picture is not converted to {}.",
        job.to.name()
    );
    progress(0, 1);
    let bytes = read(&job.input)?;
    let mut read = if job.from == "image/svg+xml" {
        drawn(&bytes)?
    } else {
        Read::of(&bytes, ImageFormat::from_mime_type(&job.from))?
    };
    if job.upright {
        // Turned already: its EXIF told it is, whatever it says.
        read.turned = read.turned || read.orientation != Orientation::NoTransforms;
        read.orientation = Orientation::NoTransforms;
    }
    let mut losses = Vec::new();
    let out = written(&read, &bytes, job, &mut losses)?;
    std::fs::write(&job.output, &out)
        .with_context(|| format!("{} could not be written", job.output.display()))?;
    progress(1, 1);
    let mut seen = std::collections::HashSet::new();
    losses.retain(|loss| seen.insert(*loss));
    Ok(Made {
        bytes: out.len() as u64,
        losses,
    })
}

/// The file at `path`, whole, refused past [`MOST_BYTES`].
fn read(path: &Path) -> Result<Vec<u8>> {
    let file = std::fs::File::open(path)
        .with_context(|| format!("{} could not be read", path.display()))?;
    let mut bytes = Vec::new();
    file.take(MOST_BYTES + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MOST_BYTES,
        "A picture of more than {} GiB is not converted.",
        MOST_BYTES >> 30
    );
    Ok(bytes)
}

/// A picture read: its pixels as stored, how it is turned, and what
/// describes it.
struct Read {
    image: DynamicImage,
    /// How it is decoded: a JPEG of gray or RGB samples may be placed in
    /// a PDF as it is.
    format: Option<ImageFormat>,
    /// Stored as CMYK (a JPEG), read as RGB.
    cmyk: bool,
    orientation: Orientation,
    /// Its pixels were turned upright before it was read (`ImageMagick`'s):
    /// its EXIF is told so.
    turned: bool,
    animated: bool,
    icc: Option<Vec<u8>>,
    /// Its EXIF, as a TIFF block (after a JPEG's `Exif\0\0`).
    exif: Option<Vec<u8>>,
    xmp: Option<Vec<u8>>,
}

impl Read {
    /// `bytes` decoded whole, typed by their content; by `named` (their
    /// type as Skwir has it) where they hold no signature (TGA).
    fn of(bytes: &[u8], named: Option<ImageFormat>) -> Result<Read> {
        let mut reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .context(UNREADABLE)?;
        if reader.format().is_none()
            && let Some(named) = named
        {
            reader.set_format(named);
        }
        let format = reader.format();
        let animated = format.is_some_and(|format| animated(format, bytes));
        reader.limits(limits());
        let mut decoder = reader.into_decoder().context(UNREADABLE)?;
        let (width, height) = decoder.dimensions();
        ensure!(
            u64::from(width) * u64::from(height) <= Picture::MOST_PIXELS,
            "A picture of more than {} megapixels is not converted.",
            Picture::MOST_PIXELS / 1_000_000
        );
        let cmyk = matches!(
            decoder.original_color_type(),
            ExtendedColorType::Cmyk8 | ExtendedColorType::Cmyk16
        );
        let icc = decoder.icc_profile().ok().flatten();
        // A PNG's eXIf holds the TIFF block alone; some writers put the
        // JPEG's header before it.
        let exif = decoder.exif_metadata().ok().flatten().map(|block| {
            match block.strip_prefix(EXIF_HEADER) {
                Some(tiff) => tiff.to_vec(),
                None => block,
            }
        });
        let xmp = decoder.xmp_metadata().ok().flatten();
        let orientation = exif
            .as_deref()
            .and_then(Orientation::from_exif_chunk)
            .unwrap_or(Orientation::NoTransforms);
        let image = DynamicImage::from_decoder(decoder).context(UNREADABLE)?;
        Ok(Read {
            image,
            format,
            cmyk,
            orientation,
            turned: false,
            animated,
            icc,
            exif,
            xmp,
        })
    }
}

/// How the decoder is bounded: room for the largest picture, at 16 bits a
/// sample with alpha.
fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_alloc = Some(Picture::MOST_PIXELS * 8);
    limits
}

/// Whether `bytes`, of `format`, hold more than one frame: an animated
/// GIF, WebP or PNG, of which only the first is converted.
fn animated(format: ImageFormat, bytes: &[u8]) -> bool {
    use image::AnimationDecoder as _;
    match format {
        ImageFormat::Gif => image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
            .is_ok_and(|decoder| decoder.into_frames().take(2).count() > 1),
        ImageFormat::WebP => image::codecs::webp::WebPDecoder::new(Cursor::new(bytes))
            .is_ok_and(|decoder| decoder.has_animation()),
        ImageFormat::Png => image::codecs::png::PngDecoder::new(Cursor::new(bytes))
            .is_ok_and(|decoder| decoder.is_apng().unwrap_or(false)),
        _ => false,
    }
}

/// An SVG drawn at its own size, at least [`SVG_LONGEST`] pixels on its
/// longer side, at most [`Picture::MOST_PIXELS`], in the system's fonts.
fn drawn(bytes: &[u8]) -> Result<Read> {
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_data(bytes, &options).context("The SVG could not be read.")?;
    let size = tree.size();
    let (width, height) = (f64::from(size.width()), f64::from(size.height()));
    ensure!(width > 0.0 && height > 0.0, "The SVG has no size.");
    let mut scale = (SVG_LONGEST / width.max(height)).max(1.0);
    let most = Picture::MOST_PIXELS as f64;
    if width * height * scale * scale > most {
        scale = (most / (width * height)).sqrt();
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "sizes bounded above, at least one pixel"
    )]
    let (columns, rows) = (
        ((width * scale).round() as u32).max(1),
        ((height * scale).round() as u32).max(1),
    );
    let mut pixmap =
        resvg::tiny_skia::Pixmap::new(columns, rows).context("The SVG is too large to draw.")?;
    #[allow(clippy::cast_possible_truncation, reason = "a scale near 1")]
    let transform = resvg::tiny_skia::Transform::from_scale(scale as f32, scale as f32);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let data = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let colour = pixel.demultiply();
            [colour.red(), colour.green(), colour.blue(), colour.alpha()]
        })
        .collect();
    let image = image::RgbaImage::from_raw(columns, rows, data).context("The SVG drawn")?;
    Ok(Read {
        image: DynamicImage::ImageRgba8(image),
        format: None,
        cmyk: false,
        orientation: Orientation::NoTransforms,
        turned: false,
        animated: false,
        icc: None,
        exif: None,
        xmp: None,
    })
}

/// The copy of `read` in `job.to`, what it loses noted in `losses`.
fn written(read: &Read, bytes: &[u8], job: &Job, losses: &mut Vec<Loss>) -> Result<Vec<u8>> {
    let holds = job.to.holds();
    if read.animated {
        losses.push(Loss::Frames);
    }
    // A JPEG of gray or RGB samples goes in a PDF as it is: no generation
    // lost, turned by where it is drawn.
    if job.to == Format::Pdf && read.format == Some(ImageFormat::Jpeg) && !read.cmyk {
        let icc = fitting(
            read.icc.as_deref(),
            read.image.color().has_color(),
            read.cmyk,
            losses,
        );
        // A PDF keeps no EXIF or XMP: the JPEG goes in without them, so
        // no place it was taken goes with it whatever is asked.
        if read.exif.is_some() {
            losses.push(Loss::Exif);
        }
        if read.xmp.is_some() {
            losses.push(Loss::Xmp);
        }
        return pdf_of_jpeg(read, bytes, icc);
    }
    let mut image = read.image.clone();
    image.apply_orientation(read.orientation);
    let image = fitted(image, job.to, losses);
    let colour = image.color().has_color();
    let icc = if holds.profile {
        fitting(read.icc.as_deref(), colour, read.cmyk, losses)
    } else {
        if read.icc.is_some() {
            losses.push(Loss::Profile);
        }
        None
    };
    let size = (image.width(), image.height());
    let exif = read.exif.as_deref().and_then(|block| {
        if !holds.exif {
            losses.push(Loss::Exif);
            return None;
        }
        let turned = read.turned || read.orientation != Orientation::NoTransforms;
        let block = told(block, turned, size);
        Some(if job.leave_location_out {
            without_location(&block)
        } else {
            block
        })
    });
    let xmp = read.xmp.as_deref().and_then(|packet| {
        if job.leave_location_out && holds_location(packet) {
            losses.push(Loss::XmpWithLocation);
            return None;
        }
        if !holds.xmp {
            losses.push(Loss::Xmp);
            return None;
        }
        let mut packet = packet.to_vec();
        upright_xmp(&mut packet);
        Some(packet)
    });
    let metadata = Metadata {
        icc,
        exif: exif.as_deref(),
        xmp: xmp.as_deref(),
    };
    match job.to {
        Format::Png => png(&image, &metadata),
        Format::Jpeg => jpeg(&image, job.quality, &metadata),
        Format::Webp => {
            let mut out = Vec::new();
            encoded(&image, &metadata, WebPEncoder::new_lossless(&mut out))?;
            Ok(out)
        }
        Format::Tiff => {
            let mut out = Cursor::new(Vec::new());
            let mut encoder = TiffEncoder::new(&mut out);
            if let Some(icc) = metadata.icc {
                let _ = encoder.set_icc_profile(icc.to_vec());
            }
            let (data, colour) = samples_of(&image);
            encoder.write_image(&data, image.width(), image.height(), colour)?;
            Ok(out.into_inner())
        }
        Format::Bmp => {
            let mut out = Vec::new();
            let (data, colour) = samples_of(&image);
            BmpEncoder::new(&mut out).write_image(&data, image.width(), image.height(), colour)?;
            Ok(out)
        }
        Format::Pdf => {
            let dpi = resolution(bytes, read.exif.as_deref());
            pdf_of_pixels(&image, metadata.icc, dpi, size)
        }
        // `LibreOffice`'s formats: never a picture's (`run` refuses them).
        Format::Docx
        | Format::Odt
        | Format::Xlsx
        | Format::Ods
        | Format::Pptx
        | Format::Odp
        | Format::Html
        | Format::Markdown
        | Format::Mp3
        | Format::Opus
        | Format::Flac
        | Format::Wav
        | Format::M4a
        | Format::Mp4
        | Format::Webm
        | Format::Avif
        | Format::Heic
        | Format::Jxl
        | Format::Epub
        | Format::Azw3 => {
            bail!("A picture is not converted to {}.", job.to.name())
        }
    }
}

/// What a copy is written with besides its pixels.
struct Metadata<'a> {
    icc: Option<&'a [u8]>,
    exif: Option<&'a [u8]>,
    xmp: Option<&'a [u8]>,
}

/// Its colour profile where it is for the copy's colours (`colour`, or
/// gray): a CMYK picture's is not for the RGB it is read as.
fn fitting<'a>(
    icc: Option<&'a [u8]>,
    colour: bool,
    cmyk: bool,
    losses: &mut Vec<Loss>,
) -> Option<&'a [u8]> {
    let icc = icc?;
    let space: &[u8] = if colour { b"RGB " } else { b"GRAY" };
    if !cmyk && icc.get(16..20) == Some(space) {
        Some(icc)
    } else {
        losses.push(Loss::ProfileUnfit);
        None
    }
}

/// Whether an XMP packet says where the picture was taken: its position,
/// or the place's name (IPTC's, and the older fields Photoshop and
/// Lightroom write a city, a region, a country and a spot in).
fn holds_location(packet: &[u8]) -> bool {
    [
        &b"GPSLatitude"[..],
        b"GPSLongitude",
        b"LocationShown",
        b"LocationCreated",
        b"GPSDestL",
        b"Iptc4xmpCore:Location",
        b"photoshop:City",
        b"photoshop:State",
        b"photoshop:Country",
    ]
    .iter()
    .any(|name| packet.windows(name.len()).any(|window| window == *name))
}

/// `image` as `to` holds it: 16 bits a sample kept where it holds them,
/// else 8; transparency kept where it holds it and some pixel is not
/// opaque, else put on white.
fn fitted(image: DynamicImage, to: Format, losses: &mut Vec<Loss>) -> DynamicImage {
    let holds = to.holds();
    let colour = image.color().has_color();
    let deep = matches!(
        image.color(),
        ColorType::L16 | ColorType::La16 | ColorType::Rgb16 | ColorType::Rgba16
    ) || matches!(image.color(), ColorType::Rgb32F | ColorType::Rgba32F);
    let alpha = image.color().has_alpha() && !opaque(&image);
    if deep && !holds.deep {
        losses.push(Loss::Depth);
    }
    if alpha && !holds.transparency {
        losses.push(Loss::Transparency);
        let rgba = image.into_rgba8();
        let on_white = |colour: u8, alpha: u8| {
            let (colour, alpha) = (u32::from(colour), u32::from(alpha));
            #[allow(clippy::cast_possible_truncation, reason = "at most 255")]
            let mixed = ((colour * alpha + 255 * (255 - alpha) + 127) / 255) as u8;
            mixed
        };
        let (width, height) = rgba.dimensions();
        if colour {
            let data = rgba
                .pixels()
                .flat_map(|p| {
                    [
                        on_white(p[0], p[3]),
                        on_white(p[1], p[3]),
                        on_white(p[2], p[3]),
                    ]
                })
                .collect();
            return image::RgbImage::from_raw(width, height, data).map_or_else(
                || DynamicImage::new_rgb8(width, height),
                DynamicImage::ImageRgb8,
            );
        }
        let data = rgba.pixels().map(|p| on_white(p[0], p[3])).collect();
        return image::GrayImage::from_raw(width, height, data).map_or_else(
            || DynamicImage::new_luma8(width, height),
            DynamicImage::ImageLuma8,
        );
    }
    let keep_deep = deep && holds.deep;
    match (colour, alpha, keep_deep) {
        (false, false, false) => DynamicImage::ImageLuma8(image.into_luma8()),
        (false, true, false) => DynamicImage::ImageLumaA8(image.into_luma_alpha8()),
        (true, false, false) => DynamicImage::ImageRgb8(image.into_rgb8()),
        (true, true, false) => DynamicImage::ImageRgba8(image.into_rgba8()),
        (false, false, true) => DynamicImage::ImageLuma16(image.into_luma16()),
        (false, true, true) => DynamicImage::ImageLumaA16(image.into_luma_alpha16()),
        (true, false, true) => DynamicImage::ImageRgb16(image.into_rgb16()),
        (true, true, true) => DynamicImage::ImageRgba16(image.into_rgba16()),
    }
}

/// Whether every pixel of `image` is opaque.
fn opaque(image: &DynamicImage) -> bool {
    match image {
        DynamicImage::ImageLumaA8(buffer) => buffer.pixels().all(|p| p[1] == u8::MAX),
        DynamicImage::ImageRgba8(buffer) => buffer.pixels().all(|p| p[3] == u8::MAX),
        DynamicImage::ImageLumaA16(buffer) => buffer.pixels().all(|p| p[1] == u16::MAX),
        DynamicImage::ImageRgba16(buffer) => buffer.pixels().all(|p| p[3] == u16::MAX),
        DynamicImage::ImageRgba32F(buffer) => buffer.pixels().all(|p| p[3] >= 1.0),
        _ => true,
    }
}

/// `image`'s samples as stored, and how: 16-bit samples in the machine's
/// order, as the encoders take them.
fn samples_of(image: &DynamicImage) -> (Vec<u8>, ExtendedColorType) {
    (image.as_bytes().to_vec(), image.color().into())
}

/// `image` written by `encoder`, with the profile and EXIF it keeps.
fn encoded(
    image: &DynamicImage,
    metadata: &Metadata<'_>,
    mut encoder: impl ImageEncoder,
) -> Result<()> {
    if let Some(icc) = metadata.icc {
        let _ = encoder.set_icc_profile(icc.to_vec());
    }
    if let Some(exif) = metadata.exif {
        let _ = encoder.set_exif_metadata(exif.to_vec());
    }
    let (data, colour) = samples_of(image);
    encoder.write_image(&data, image.width(), image.height(), colour)?;
    Ok(())
}

/// A PNG of `image`, its XMP an `iTXt` chunk before its end.
fn png(image: &DynamicImage, metadata: &Metadata<'_>) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    encoded(image, metadata, PngEncoder::new(&mut out))?;
    if let Some(xmp) = metadata.xmp {
        // The last chunk is IEND, twelve bytes.
        ensure!(out.len() >= 12, "the PNG written is cut short");
        let end = out.split_off(out.len() - 12);
        let mut data = b"XML:com.adobe.xmp\0\0\0\0\0".to_vec();
        data.extend_from_slice(xmp);
        chunk(&mut out, *b"iTXt", &data);
        out.extend_from_slice(&end);
    }
    Ok(out)
}

/// A JPEG of `image` at `quality`, as Reduce Size writes it, with its
/// profile, EXIF and XMP.
fn jpeg(image: &DynamicImage, quality: u8, metadata: &Metadata<'_>) -> Result<Vec<u8>> {
    let (components, data) = if image.color().has_color() {
        (3, image.to_rgb8().into_raw())
    } else {
        (1, image.to_luma8().into_raw())
    };
    let samples = Samples::new(image.width(), image.height(), components, data)?;
    let extras = JpegExtras {
        icc: metadata.icc,
        exif: metadata.exif,
    };
    let written = samples::jpeg(&samples, quality.clamp(1, 100), &extras)?;
    match metadata.xmp {
        Some(xmp) => with_segments(written, APP1, &[[XMP_HEADER, xmp].concat()]),
        None => Ok(written),
    }
}

/// The resolution a picture says it is at, in dots per inch: its EXIF's,
/// a JPEG's JFIF's or a PNG's `pHYs`; [`DPI`] where it says none that
/// reads as one.
fn resolution(bytes: &[u8], exif: Option<&[u8]>) -> f64 {
    let said = exif
        .and_then(exif_resolution)
        .or_else(|| jfif_resolution(bytes))
        .or_else(|| png_resolution(bytes));
    said.filter(|dpi| (36.0..=4800.0).contains(dpi))
        .unwrap_or(DPI)
}

fn exif_resolution(block: &[u8]) -> Option<f64> {
    let exif = exif::Reader::new().read_raw(block.to_vec()).ok()?;
    let field = exif.get_field(exif::Tag::XResolution, exif::In::PRIMARY)?;
    let exif::Value::Rational(values) = &field.value else {
        return None;
    };
    let dots = values.first()?.to_f64();
    let unit = exif
        .get_field(exif::Tag::ResolutionUnit, exif::In::PRIMARY)
        .and_then(|field| field.value.get_uint(0))
        .unwrap_or(2);
    match unit {
        2 => Some(dots),
        3 => Some(dots * 2.54),
        _ => None,
    }
}

fn jfif_resolution(bytes: &[u8]) -> Option<f64> {
    // The APP0 right after the start: FF D8 FF E0, its length, "JFIF\0",
    // the version, the units, the densities.
    let app0 = bytes.get(..20)?;
    if app0[..4] != [0xFF, 0xD8, 0xFF, 0xE0] || &app0[6..11] != b"JFIF\0" {
        return None;
    }
    let density = f64::from(u16::from_be_bytes([app0[14], app0[15]]));
    match app0[13] {
        1 => Some(density),
        2 => Some(density * 2.54),
        _ => None,
    }
}

fn png_resolution(bytes: &[u8]) -> Option<f64> {
    let mut at = 8;
    while at + 8 <= bytes.len() {
        let length = u32::from_be_bytes(bytes[at..at + 4].try_into().ok()?) as usize;
        let kind = &bytes[at + 4..at + 8];
        if kind == b"pHYs" {
            let data = bytes.get(at + 8..at + 17)?;
            let per_metre = u32::from_be_bytes(data[..4].try_into().ok()?);
            return (data[8] == 1).then(|| f64::from(per_metre) * 0.0254);
        }
        if kind == b"IDAT" {
            return None;
        }
        at = at.checked_add(12)?.checked_add(length)?;
    }
    None
}

/// The page of a picture `width` × `height` pixels as shown, at `dpi`:
/// its size in points.
fn page_size((width, height): (u32, u32), dpi: f64) -> (f64, f64) {
    (
        f64::from(width) * 72.0 / dpi,
        f64::from(height) * 72.0 / dpi,
    )
}

/// The colour space of samples of `colour`, its profile where it has one.
fn colour_space(doc: &mut lopdf::Document, colour: bool, icc: Option<&[u8]>) -> lopdf::Object {
    use lopdf::{Object, Stream, dictionary};
    let device = if colour { "DeviceRGB" } else { "DeviceGray" };
    match icc {
        Some(icc) => {
            let stream = Stream::new(
                dictionary! {
                    "N" => if colour { 3 } else { 1 },
                    "Alternate" => Object::Name(device.as_bytes().to_vec()),
                    "Filter" => "FlateDecode",
                },
                samples::deflate(icc),
            );
            let id = doc.add_object(stream);
            Object::Array(vec![
                Object::Name(b"ICCBased".to_vec()),
                Object::Reference(id),
            ])
        }
        None => Object::Name(device.as_bytes().to_vec()),
    }
}

/// A PDF of one page holding the image `image_id` drawn as `matrix` says,
/// `size` points.
fn pdf_page(
    mut doc: lopdf::Document,
    image_id: lopdf::ObjectId,
    size: (f64, f64),
    matrix: [f64; 6],
) -> Result<Vec<u8>> {
    use lopdf::{Object, Stream, dictionary};
    let numbers = matrix.map(|n| format!("{n:.4}")).join(" ");
    let content = format!("q {numbers} cm /Im0 Do Q");
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
    let tree = doc.new_object_id();
    #[allow(clippy::cast_possible_truncation, reason = "a page's size in points")]
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => tree,
        "MediaBox" => vec![0.into(), 0.into(), Object::Real(size.0 as f32), Object::Real(size.1 as f32)],
        "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => image_id } },
        "Contents" => content_id,
    });
    doc.objects.insert(
        tree,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    doc.trailer.set("Root", catalog);
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .context("The PDF could not be written.")?;
    Ok(out)
}

/// A PDF of a JPEG stored as it is, turned upright where it is drawn.
fn pdf_of_jpeg(read: &Read, bytes: &[u8], icc: Option<&[u8]>) -> Result<Vec<u8>> {
    use lopdf::{Object, Stream, dictionary};
    let (width, height) = (read.image.width(), read.image.height());
    let colour = read.image.color().has_color();
    let mut doc = lopdf::Document::with_version("1.7");
    let space = colour_space(&mut doc, colour, icc);
    let mut stream = Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => i64::from(width),
            "Height" => i64::from(height),
            "ColorSpace" => space,
            "BitsPerComponent" => 8,
            "Filter" => "DCTDecode",
        },
        crate::picture::jpeg_pixels_alone(bytes)?,
    );
    stream.allows_compression = false;
    let image_id = doc.add_object(Object::Stream(stream));
    let exif = read.orientation.to_exif();
    let shown = if exif >= 5 {
        (height, width)
    } else {
        (width, height)
    };
    let dpi = resolution(bytes, read.exif.as_deref());
    let size = page_size(shown, dpi);
    pdf_page(doc, image_id, size, turned(exif, size))
}

/// Where a picture stored as it is is drawn so it shows as its EXIF
/// `orientation` says on a page of `(w, h)` points: the matrix taking the
/// image's unit square there.
fn turned(orientation: u8, (w, h): (f64, f64)) -> [f64; 6] {
    match orientation {
        2 => [-w, 0.0, 0.0, h, w, 0.0],
        3 => [-w, 0.0, 0.0, -h, w, h],
        4 => [w, 0.0, 0.0, -h, 0.0, h],
        5 => [0.0, -h, -w, 0.0, w, h],
        6 => [0.0, -h, w, 0.0, 0.0, h],
        7 => [0.0, h, w, 0.0, 0.0, 0.0],
        8 => [0.0, h, -w, 0.0, w, 0.0],
        _ => [w, 0.0, 0.0, h, 0.0, 0.0],
    }
}

/// A PDF of `image`, upright, compressed without loss, its transparency
/// a soft mask, at `dpi`.
fn pdf_of_pixels(
    image: &DynamicImage,
    icc: Option<&[u8]>,
    dpi: f64,
    shown: (u32, u32),
) -> Result<Vec<u8>> {
    use lopdf::{Object, Stream, dictionary};
    let (width, height) = (image.width(), image.height());
    let colour = image.color().has_color();
    let deep = image.color().bytes_per_pixel() / image.color().channel_count() == 2;
    let channels = usize::from(image.color().channel_count());
    let alpha = image.color().has_alpha();
    let size = if deep { 2 } else { 1 };
    // PDF's samples are big-endian.
    let raw = image.as_bytes();
    let sample = |pixel: &[u8], at: usize| -> [u8; 2] {
        if deep {
            let value = u16::from_ne_bytes([pixel[at * 2], pixel[at * 2 + 1]]);
            value.to_be_bytes()
        } else {
            [pixel[at], 0]
        }
    };
    let colours = if alpha { channels - 1 } else { channels };
    let mut samples_out = Vec::with_capacity(raw.len());
    let mut mask = Vec::new();
    for pixel in raw.chunks_exact(channels * size) {
        for at in 0..colours {
            samples_out.extend_from_slice(&sample(pixel, at)[..size]);
        }
        if alpha {
            mask.extend_from_slice(&sample(pixel, colours)[..size]);
        }
    }
    let bits = if deep { 16 } else { 8 };
    let mut doc = lopdf::Document::with_version("1.7");
    let space = colour_space(&mut doc, colour, icc);
    let mut dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => i64::from(width),
        "Height" => i64::from(height),
        "ColorSpace" => space,
        "BitsPerComponent" => bits,
        "Filter" => "FlateDecode",
    };
    if alpha {
        let mut stream = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => i64::from(width),
                "Height" => i64::from(height),
                "ColorSpace" => "DeviceGray",
                "BitsPerComponent" => bits,
                "Filter" => "FlateDecode",
            },
            samples::deflate(&mask),
        );
        stream.allows_compression = false;
        let mask_id = doc.add_object(Object::Stream(stream));
        dict.set("SMask", Object::Reference(mask_id));
    }
    let mut stream = Stream::new(dict, samples::deflate(&samples_out));
    stream.allows_compression = false;
    let image_id = doc.add_object(Object::Stream(stream));
    let size = page_size(shown, dpi);
    pdf_page(doc, image_id, size, turned(1, size))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::tests::{contains, exif_block, exif_of, icc_of, jpeg_of, photo, profile};
    use exif::{In, Tag};
    use image::GenericImageView as _;

    /// `input` converted to `to`, its copy and what it lost.
    fn converted(
        input: &[u8],
        from: &str,
        to: Format,
        leave_location_out: bool,
    ) -> (Vec<u8>, Made) {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("l'été source");
        std::fs::write(&source, input).unwrap();
        let job = Job {
            input: source,
            from: from.to_owned(),
            output: tmp.path().join("copy"),
            to,
            quality: 90,
            leave_location_out,
            upright: false,
        };
        let made = run(&job, &mut |_, _| {}).unwrap();
        let copy = std::fs::read(&job.output).unwrap();
        assert_eq!(made.bytes, copy.len() as u64);
        (copy, made)
    }

    fn png_of(image: &DynamicImage) -> Vec<u8> {
        let mut out = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    fn decoded(copy: &[u8]) -> DynamicImage {
        image::load_from_memory(copy).unwrap()
    }

    #[test]
    fn a_turned_jpeg_becomes_an_upright_png_with_its_details() {
        let (width, height) = (96, 64);
        let exif = exif_block(true, 6, (width, height));
        let icc = profile(*b"RGB ");
        let jpeg = jpeg_of(
            (width, height),
            photo(width, height),
            90,
            Some(&exif),
            Some(&icc),
            true,
        );
        let (copy, made) = converted(&jpeg, "image/jpeg", Format::Png, false);
        assert!(made.losses.is_empty(), "{:?}", made.losses);
        let image = decoded(&copy);
        assert_eq!(image.dimensions(), (height, width), "turned upright");
        let exif = exif_of(&copy).expect("its EXIF");
        assert_eq!(
            exif.get_field(Tag::Orientation, In::PRIMARY)
                .and_then(|field| field.value.get_uint(0)),
            Some(1)
        );
        assert!(exif.get_field(Tag::GPSLatitude, In::PRIMARY).is_some());
        assert_eq!(icc_of(&copy), Some(icc));
        assert!(contains(&copy, b"iTXt"), "its XMP");
        assert!(contains(&copy, b"tiff:Orientation=\"1\""), "said upright");
    }

    #[test]
    fn a_picture_turned_before_it_is_read_is_not_turned_again() {
        // What ImageMagick writes of a turned picture: pixels upright, its
        // EXIF still saying 6 where the program does not set it back.
        let (width, height) = (64, 48);
        let exif = exif_block(true, 6, (width, height));
        let jpeg = jpeg_of(
            (width, height),
            photo(width, height),
            90,
            Some(&exif),
            None,
            false,
        );
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("upright.jpg");
        std::fs::write(&source, &jpeg).unwrap();
        let job = Job {
            input: source,
            from: "image/jpeg".to_owned(),
            output: tmp.path().join("copy.png"),
            to: Format::Png,
            quality: 90,
            leave_location_out: false,
            upright: true,
        };
        run(&job, &mut |_, _| {}).unwrap();
        let copy = std::fs::read(&job.output).unwrap();
        assert_eq!(decoded(&copy).dimensions(), (width, height), "as it was");
        let exif = exif_of(&copy).expect("its EXIF");
        assert_eq!(
            exif.get_field(Tag::Orientation, In::PRIMARY)
                .and_then(|field| field.value.get_uint(0)),
            Some(1),
            "told it is upright"
        );
    }

    #[test]
    fn its_location_left_out_leaves_no_coordinate() {
        let (width, height) = (64, 48);
        let exif = exif_block(false, 1, (width, height));
        let jpeg = jpeg_of(
            (width, height),
            photo(width, height),
            90,
            Some(&exif),
            None,
            true,
        );
        for to in [Format::Png, Format::Jpeg, Format::Webp] {
            let (copy, made) = converted(&jpeg, "image/jpeg", to, true);
            let exif = exif_of(&copy).unwrap_or_else(|| panic!("{to:?}: its EXIF"));
            assert!(
                exif.get_field(Tag::GPSLatitude, In::PRIMARY).is_none(),
                "{to:?}"
            );
            assert!(
                exif.get_field(Tag::DateTimeOriginal, In::PRIMARY).is_some(),
                "{to:?}"
            );
            assert!(exif.get_field(Tag::Model, In::PRIMARY).is_some(), "{to:?}");
            // 12° 34′ 56″ as the camera wrote them, nowhere.
            assert!(!contains(&copy, &[0, 0, 0, 12, 0, 0, 0, 1]), "{to:?}");
            assert!(!contains(&copy, b"GPSLatitude"), "{to:?}: its XMP left out");
            assert!(made.losses.contains(&Loss::XmpWithLocation), "{to:?}");
        }
        // A PDF keeps the JPEG as it is, without its EXIF and XMP, asked
        // or not: the coordinates are nowhere in it.
        for leave_out in [true, false] {
            let (copy, made) = converted(&jpeg, "image/jpeg", Format::Pdf, leave_out);
            assert!(!contains(&copy, &[0, 0, 0, 12, 0, 0, 0, 1]), "{leave_out}");
            assert!(!contains(&copy, b"GPSLatitude"), "{leave_out}");
            assert!(!contains(&copy, b"Exif\0\0"), "{leave_out}");
            assert!(made.losses.contains(&Loss::Exif), "{leave_out}");
        }
    }

    #[test]
    fn an_xmp_packet_naming_the_place_says_where_too() {
        for says in [
            r#"exif:GPSLatitude="12,34.9N""#,
            r#"photoshop:City="Townville""#,
            "<photoshop:Country>Example</photoshop:Country>",
            "<Iptc4xmpCore:Location>The old mill</Iptc4xmpCore:Location>",
        ] {
            assert!(holds_location(says.as_bytes()), "{says}");
        }
        assert!(!holds_location(
            br#"photoshop:DateCreated="2026-05-01" tiff:Model="Example""#
        ));
    }

    #[test]
    fn transparency_goes_on_white_where_the_format_has_none() {
        let mut image = image::RgbaImage::new(8, 8);
        for (x, _, pixel) in image.enumerate_pixels_mut() {
            *pixel = if x < 4 {
                image::Rgba([0, 0, 0, 0])
            } else {
                image::Rgba([200, 10, 10, 255])
            };
        }
        let png = png_of(&DynamicImage::ImageRgba8(image));
        let (copy, made) = converted(&png, "image/png", Format::Jpeg, false);
        assert_eq!(made.losses, [Loss::Transparency]);
        let shown = decoded(&copy).to_rgb8();
        assert!(shown.get_pixel(1, 4)[0] > 240, "white where it was clear");
        assert!(shown.get_pixel(6, 4)[1] < 60, "red where it was red");
        for to in [Format::Png, Format::Webp, Format::Tiff, Format::Bmp] {
            let (copy, made) = converted(&png, "image/png", to, false);
            assert!(made.losses.is_empty(), "{to:?}: {:?}", made.losses);
            assert_eq!(decoded(&copy).to_rgba8().get_pixel(1, 4)[3], 0, "{to:?}");
        }
    }

    #[test]
    fn deep_colours_stay_where_the_format_holds_them() {
        let image = image::ImageBuffer::<image::Rgb<u16>, _>::from_fn(16, 16, |x, y| {
            image::Rgb([x as u16 * 4000 + 1, y as u16 * 4000 + 3, 12_345])
        });
        let png = png_of(&DynamicImage::ImageRgb16(image));
        let (copy, made) = converted(&png, "image/png", Format::Tiff, false);
        assert!(made.losses.is_empty(), "{:?}", made.losses);
        assert_eq!(decoded(&copy).color(), ColorType::Rgb16);
        let (copy, made) = converted(&png, "image/png", Format::Webp, false);
        assert_eq!(made.losses, [Loss::Depth]);
        assert_eq!(decoded(&copy).color(), ColorType::Rgb8);
    }

    #[test]
    fn what_a_format_cannot_keep_is_said() {
        let (width, height) = (32, 32);
        let exif = exif_block(true, 1, (width, height));
        let icc = profile(*b"RGB ");
        let jpeg = jpeg_of(
            (width, height),
            photo(width, height),
            90,
            Some(&exif),
            Some(&icc),
            true,
        );
        let (_, made) = converted(&jpeg, "image/jpeg", Format::Bmp, false);
        assert_eq!(made.losses, [Loss::Profile, Loss::Exif, Loss::Xmp]);
        let (_, made) = converted(&jpeg, "image/jpeg", Format::Webp, false);
        assert_eq!(made.losses, [Loss::Xmp]);
    }

    #[test]
    fn an_animation_keeps_its_first_frame() {
        use image::codecs::gif::GifEncoder;
        let mut out = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut out);
            for shade in [10u8, 200] {
                let frame = image::Frame::new(image::RgbaImage::from_pixel(
                    4,
                    4,
                    image::Rgba([shade, shade, shade, 255]),
                ));
                encoder.encode_frame(frame).unwrap();
            }
        }
        let (copy, made) = converted(&out, "image/gif", Format::Png, false);
        assert_eq!(made.losses, [Loss::Frames]);
        assert!(
            decoded(&copy).to_rgb8().get_pixel(0, 0)[0] < 40,
            "the first"
        );
    }

    #[test]
    fn an_svg_is_drawn_at_a_size_worth_keeping() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="20" height="20" fill="blue"/></svg>"#;
        let (copy, made) = converted(svg, "image/svg+xml", Format::Png, false);
        assert!(made.losses.is_empty());
        let image = decoded(&copy);
        assert_eq!(image.dimensions(), (1024, 512));
        let pixels = image.to_rgba8();
        assert_eq!(pixels.get_pixel(10, 10).0, [0, 0, 255, 255]);
        assert_eq!(
            pixels.get_pixel(1000, 10)[3],
            0,
            "clear where nothing is drawn"
        );
    }

    #[test]
    fn a_jpeg_goes_in_a_pdf_as_it_is_turned_where_it_is_drawn() {
        let (width, height) = (96, 64);
        let exif = exif_block(true, 6, (width, height));
        let jpeg = jpeg_of(
            (width, height),
            photo(width, height),
            90,
            Some(&exif),
            None,
            false,
        );
        let (copy, made) = converted(&jpeg, "image/jpeg", Format::Pdf, false);
        assert_eq!(made.losses, [Loss::Exif]);
        let pixels = crate::picture::jpeg_pixels_alone(&jpeg).unwrap();
        assert!(pixels.len() < jpeg.len(), "its EXIF left out");
        assert!(contains(&copy, &pixels), "its pixels stored byte for byte");
        let doc = lopdf::Document::load_mem(&copy).unwrap();
        let page = doc.get_pages()[&1];
        let media = doc
            .get_dictionary(page)
            .unwrap()
            .get(b"MediaBox")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_float().unwrap())
            .collect::<Vec<_>>();
        // Upright, 64 × 96 pixels at 96 dpi.
        assert_eq!(media, [0.0, 0.0, 48.0, 72.0]);
    }

    #[test]
    fn a_picture_with_transparency_is_a_pdf_with_a_soft_mask() {
        let image =
            image::RgbaImage::from_fn(10, 5, |x, _| image::Rgba([9, 99, 199, (x * 25) as u8]));
        let png = png_of(&DynamicImage::ImageRgba8(image));
        let (copy, made) = converted(&png, "image/png", Format::Pdf, false);
        assert!(made.losses.is_empty(), "{:?}", made.losses);
        let doc = lopdf::Document::load_mem(&copy).unwrap();
        let masks = doc
            .objects
            .values()
            .filter_map(|object| object.as_stream().ok())
            .filter(|stream| stream.dict.get(b"SMask").is_ok())
            .count();
        assert_eq!(masks, 1);
    }

    #[test]
    fn the_matrices_put_every_turn_on_its_page() {
        // The unit square's corners land within the page, its four corners
        // all reached, for each of the eight orientations.
        let (w, h) = (30.0, 50.0);
        for orientation in 1..=8 {
            let m = turned(orientation, (w, h));
            let mut corners: Vec<(i64, i64)> = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
                .iter()
                .map(|&(x, y)| {
                    (
                        (m[0] * x + m[2] * y + m[4]).round() as i64,
                        (m[1] * x + m[3] * y + m[5]).round() as i64,
                    )
                })
                .collect();
            corners.sort_unstable();
            assert_eq!(
                corners,
                [(0, 0), (0, 50), (30, 0), (30, 50)],
                "{orientation}"
            );
        }
    }

    #[test]
    fn a_resolution_is_read_where_the_picture_says_it() {
        let image = DynamicImage::new_rgb8(4, 4);
        let mut png = png_of(&image);
        assert_eq!(resolution(&png, None), DPI);
        // 300 dpi: 11811 pixels a metre.
        let mut phys = 11_811u32.to_be_bytes().to_vec();
        phys.extend_from_slice(&11_811u32.to_be_bytes());
        phys.push(1);
        let mut with = png[..33].to_vec();
        chunk(&mut with, *b"pHYs", &phys);
        with.extend_from_slice(&png.split_off(33));
        assert!((resolution(&with, None) - 300.0).abs() < 0.1);
    }
}
