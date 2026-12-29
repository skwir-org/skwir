//! Copies in another format (ADR-179): the formats a copy is made in,
//! what each holds, what the convert helper (`skwir-print-worker
//! --convert <job.json>`) is asked and answers, and what a copy could not
//! keep, said to the user. Pure: the engine is `skwir-shrink`'s
//! `convert`, the commands the `convert` plugin's.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::words::Words;

/// The types Skwir's engine converts (stage 1, ADR-179, 4), one name a
/// type, matched as the database knows them (a descendant too: PBM, PGM
/// and PPM are Netpbm's): what the platform's decoders read, and SVG.
pub const READS: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/bmp",
    "image/tiff",
    "image/vnd.microsoft.icon",
    "image/x-tga",
    "image/x-portable-anymap",
    "image/qoi",
    "image/svg+xml",
];

/// Types that descend from one the engine reads without being read as
/// it: a camera's raw file is a TIFF to the database, whose first image
/// is a small preview, not the photograph (`ImageMagick`'s, where it is
/// installed, ADR-179, 5).
pub const NOT_READS: &[&str] = &["image/x-dcraw"];

/// A format a copy is made in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Png,
    Jpeg,
    /// WebP without loss.
    Webp,
    Tiff,
    Bmp,
    /// A PDF: of one page a picture, or a document as `LibreOffice`
    /// prints it.
    Pdf,
    /// Word processing (`LibreOffice`'s, ADR-179, 5).
    Docx,
    Odt,
    /// Spreadsheets.
    Xlsx,
    Ods,
    /// Presentations.
    Pptx,
    Odp,
    /// A page, and its markup in Markdown (Pandoc's, ADR-179, 5).
    Html,
    Markdown,
    /// Sound (ffmpeg's, ADR-179, 5): MP3, Opus, FLAC, WAV, AAC in M4A.
    Mp3,
    Opus,
    Flac,
    Wav,
    M4a,
    /// Films: H.264 and AAC in MP4, VP9 and Opus in `WebM`.
    Mp4,
    Webm,
    /// Pictures `ImageMagick` writes where its build does, from the
    /// engine's PNG (ADR-179, 5).
    Avif,
    Heic,
    Jxl,
    /// Books: EPUB (calibre's, or Pandoc's of markup), and AZW3, a
    /// Kindle's (calibre's).
    Epub,
    Azw3,
}

/// What an office document is, as the database's kinds say: the formats
/// `LibreOffice` writes it in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Text,
    Sheets,
    Slides,
}

/// What a format holds of a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "what a format holds, each apart: no states of one thing"
)]
pub struct Holds {
    /// Transparent pixels.
    pub transparency: bool,
    /// 16 bits a sample.
    pub deep: bool,
    /// A colour profile.
    pub profile: bool,
    /// EXIF (a picture's date, camera, location).
    pub exif: bool,
    /// XMP.
    pub xmp: bool,
}

impl Format {
    pub const ALL: [Format; 26] = [
        Format::Png,
        Format::Jpeg,
        Format::Webp,
        Format::Tiff,
        Format::Bmp,
        Format::Pdf,
        Format::Docx,
        Format::Odt,
        Format::Xlsx,
        Format::Ods,
        Format::Pptx,
        Format::Odp,
        Format::Html,
        Format::Markdown,
        Format::Mp3,
        Format::Opus,
        Format::Flac,
        Format::Wav,
        Format::M4a,
        Format::Mp4,
        Format::Webm,
        Format::Avif,
        Format::Heic,
        Format::Jxl,
        Format::Epub,
        Format::Azw3,
    ];

    /// The formats calibre writes a book in.
    pub fn is_book_target(self) -> bool {
        matches!(
            self,
            Format::Epub | Format::Azw3 | Format::Pdf | Format::Docx
        )
    }

    /// Its name to `ImageMagick`, for a picture's format it writes from
    /// the engine's PNG.
    pub fn magick_name(self) -> Option<&'static str> {
        match self {
            Format::Avif => Some("AVIF"),
            Format::Heic => Some("HEIC"),
            Format::Jxl => Some("JXL"),
            _ => None,
        }
    }

    /// The formats sound is converted to, a film's included.
    pub fn is_sound_target(self) -> bool {
        matches!(
            self,
            Format::Mp3 | Format::Opus | Format::Flac | Format::Wav | Format::M4a
        )
    }

    /// The formats a film is converted to.
    pub fn is_film_target(self) -> bool {
        matches!(self, Format::Mp4 | Format::Webm)
    }

    /// The formats a picture is converted to: what Skwir's engine writes.
    pub fn is_picture_target(self) -> bool {
        matches!(
            self,
            Format::Png | Format::Jpeg | Format::Webp | Format::Tiff | Format::Bmp | Format::Pdf
        )
    }

    /// The formats markup is converted to, and a word processor's
    /// document: Pandoc's (a PDF of markup is `LibreOffice`'s, of what
    /// Pandoc wrote).
    pub fn is_text_target(self) -> bool {
        matches!(
            self,
            Format::Docx | Format::Odt | Format::Html | Format::Markdown | Format::Epub
        )
    }

    /// The office documents converted to it: a PDF is any office
    /// document's, the others their family's.
    pub fn reached_by(self, family: Family) -> bool {
        match self {
            Format::Pdf => true,
            Format::Docx | Format::Odt => family == Family::Text,
            Format::Xlsx | Format::Ods => family == Family::Sheets,
            Format::Pptx | Format::Odp => family == Family::Slides,
            _ => false,
        }
    }

    /// As a script and the menu name it.
    pub fn key(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpeg => "jpeg",
            Format::Webp => "webp",
            Format::Tiff => "tiff",
            Format::Bmp => "bmp",
            Format::Pdf => "pdf",
            Format::Docx => "docx",
            Format::Odt => "odt",
            Format::Xlsx => "xlsx",
            Format::Ods => "ods",
            Format::Pptx => "pptx",
            Format::Odp => "odp",
            Format::Html => "html",
            Format::Markdown => "markdown",
            Format::Mp3 => "mp3",
            Format::Opus => "opus",
            Format::Flac => "flac",
            Format::Wav => "wav",
            Format::M4a => "m4a",
            Format::Mp4 => "mp4",
            Format::Webm => "webm",
            Format::Avif => "avif",
            Format::Heic => "heic",
            Format::Jxl => "jxl",
            Format::Epub => "epub",
            Format::Azw3 => "azw3",
        }
    }

    pub fn of_key(key: &str) -> Option<Format> {
        Format::ALL.into_iter().find(|format| format.key() == key)
    }

    /// The ending a copy's name takes.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpeg => "jpg",
            Format::Webp => "webp",
            Format::Tiff => "tiff",
            Format::Bmp => "bmp",
            Format::Pdf => "pdf",
            Format::Docx => "docx",
            Format::Odt => "odt",
            Format::Xlsx => "xlsx",
            Format::Ods => "ods",
            Format::Pptx => "pptx",
            Format::Odp => "odp",
            Format::Html => "html",
            Format::Markdown => "md",
            Format::Mp3 => "mp3",
            Format::Opus => "opus",
            Format::Flac => "flac",
            Format::Wav => "wav",
            Format::M4a => "m4a",
            Format::Mp4 => "mp4",
            Format::Webm => "webm",
            Format::Avif => "avif",
            Format::Heic => "heic",
            Format::Jxl => "jxl",
            Format::Epub => "epub",
            Format::Azw3 => "azw3",
        }
    }

    /// Its type: a file already of it is not converted to it.
    pub fn mime(self) -> &'static str {
        match self {
            Format::Png => "image/png",
            Format::Jpeg => "image/jpeg",
            Format::Webp => "image/webp",
            Format::Tiff => "image/tiff",
            Format::Bmp => "image/bmp",
            Format::Pdf => "application/pdf",
            Format::Docx => {
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            }
            Format::Odt => "application/vnd.oasis.opendocument.text",
            Format::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Format::Ods => "application/vnd.oasis.opendocument.spreadsheet",
            Format::Pptx => {
                "application/vnd.openxmlformats-officedocument.presentationml.presentation"
            }
            Format::Odp => "application/vnd.oasis.opendocument.presentation",
            Format::Html => "text/html",
            Format::Markdown => "text/markdown",
            Format::Mp3 => "audio/mpeg",
            Format::Opus => "audio/x-opus+ogg",
            Format::Flac => "audio/flac",
            Format::Wav => "audio/x-wav",
            Format::M4a => "audio/mp4",
            Format::Mp4 => "video/mp4",
            Format::Webm => "video/webm",
            Format::Avif => "image/avif",
            Format::Heic => "image/heif",
            Format::Jxl => "image/jxl",
            Format::Epub => "application/epub+zip",
            Format::Azw3 => "application/vnd.amazon.mobi8-ebook",
        }
    }

    /// What it holds of a picture. A document's format is never a
    /// picture's copy: all, as nothing of a picture is said lost there.
    pub fn holds(self) -> Holds {
        match self {
            Format::Png
            | Format::Docx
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
            | Format::Azw3 => Holds {
                transparency: true,
                deep: true,
                profile: true,
                exif: true,
                xmp: true,
            },
            Format::Jpeg => Holds {
                transparency: false,
                deep: false,
                profile: true,
                exif: true,
                xmp: true,
            },
            // Its writer keeps a profile and EXIF, not XMP.
            Format::Webp => Holds {
                transparency: true,
                deep: false,
                profile: true,
                exif: true,
                xmp: false,
            },
            // TIFF's writer keeps a profile alone; a PDF's page is pixels
            // in a colour space.
            Format::Tiff | Format::Pdf => Holds {
                transparency: true,
                deep: true,
                profile: true,
                exif: false,
                xmp: false,
            },
            Format::Bmp => Holds {
                transparency: true,
                deep: false,
                profile: false,
                exif: false,
                xmp: false,
            },
        }
    }

    /// Its name, as the menu says it: a format's name, written alike in
    /// every language.
    pub fn name(self) -> &'static str {
        match self {
            Format::Png => "PNG",
            Format::Jpeg => "JPEG",
            Format::Webp => "WebP",
            Format::Tiff => "TIFF",
            Format::Bmp => "BMP",
            Format::Pdf => "PDF",
            Format::Docx => "DOCX",
            Format::Odt => "ODT",
            Format::Xlsx => "XLSX",
            Format::Ods => "ODS",
            Format::Pptx => "PPTX",
            Format::Odp => "ODP",
            Format::Html => "HTML",
            Format::Markdown => "Markdown",
            Format::Mp3 => "MP3",
            Format::Opus => "Opus",
            Format::Flac => "FLAC",
            Format::Wav => "WAV",
            Format::M4a => "M4A",
            Format::Mp4 => "MP4",
            Format::Webm => "WebM",
            Format::Avif => "AVIF",
            Format::Heic => "HEIC",
            Format::Jxl => "JPEG XL",
            Format::Epub => "EPUB",
            Format::Azw3 => "AZW3",
        }
    }

    /// [`Format::name`], as words.
    pub fn words(self) -> Words {
        Words::as_written(self.name().to_owned())
    }
}

/// How a JPEG copy is written: the qualities the dialog offers.
pub const JPEG_QUALITIES: [u8; 3] = [95, 90, 80];

/// The quality a JPEG copy is written at unless asked.
pub const JPEG_QUALITY: u8 = 90;

/// What the convert helper is asked: a copy of `input`, of type `from`,
/// at `output` in `to`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    pub input: PathBuf,
    /// The input's type, as the database names it: an SVG is drawn, any
    /// other picture decoded.
    pub from: String,
    pub output: PathBuf,
    pub to: Format,
    /// A JPEG copy's quality, 1 to 100.
    #[serde(default = "jpeg_quality")]
    pub quality: u8,
    /// Its location left out: the EXIF's GPS fields emptied, an XMP packet
    /// that holds a location left out.
    #[serde(default)]
    pub leave_location_out: bool,
    /// Its pixels already upright (`ImageMagick` turned them, ADR-179, 5):
    /// what its EXIF says of its orientation is not applied again, only
    /// set to 1.
    #[serde(default)]
    pub upright: bool,
}

fn jpeg_quality() -> u8 {
    JPEG_QUALITY
}

/// The helper's answer, a line on its standard output: the copy at the
/// job's output, and what it could not keep.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    /// The copy's size, in bytes.
    pub bytes: u64,
    /// What it could not keep, each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub losses: Vec<Loss>,
}

/// What a copy in another format could not keep: what the helper answers
/// ([`Made::losses`]), said where the user is told, after the file's
/// name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Loss {
    /// Transparent pixels put on white.
    Transparency,
    /// Only the first frame of an animation.
    Frames,
    /// 16 bits a sample made 8.
    Depth,
    /// Its colour profile left out: the format keeps none.
    Profile,
    /// Its colour profile left out: it was not for the colours it is read
    /// in (a CMYK JPEG's, read as RGB).
    ProfileUnfit,
    /// Its EXIF (date, camera, location) left out: the format keeps none.
    Exif,
    /// Its XMP left out: the format keeps none.
    Xmp,
    /// Its XMP, which held a location, left out with it.
    XmpWithLocation,
    /// Sound's cover picture left out: the format keeps none.
    Cover,
    /// A sound track alone of several kept: the format keeps one.
    Tracks,
    /// Its subtitles left out.
    Subtitles,
}

impl Loss {
    /// What `to` loses of a picture that has what it cannot hold: said
    /// before, in the dialog, of the format.
    pub fn of_format(to: Format) -> Vec<Loss> {
        let holds = to.holds();
        let mut losses = Vec::new();
        if !holds.transparency {
            losses.push(Loss::Transparency);
        }
        losses.push(Loss::Frames);
        if !holds.deep {
            losses.push(Loss::Depth);
        }
        if !holds.profile {
            losses.push(Loss::Profile);
        }
        if !holds.exif {
            losses.push(Loss::Exif);
        }
        if !holds.xmp {
            losses.push(Loss::Xmp);
        }
        losses
    }

    /// In words: a sentence of its own, after the file's name.
    pub fn words(self) -> Words {
        use crate::words;
        match self {
            Loss::Transparency => words!(
                convert_loss_transparency =
                    "Its transparent parts were put on white: the format keeps no transparency.",
                note = "Said of a picture converted, after its name: JPEG has no transparency."
            ),
            Loss::Frames => words!(
                convert_loss_frames = "Only its first frame was kept: the copy is not animated.",
                note = "Said of an animated picture (GIF, WebP, PNG) converted, after its name."
            ),
            Loss::Depth => words!(
                convert_loss_depth =
                    "Its colours were made 8 bits a sample: the format keeps no more.",
                note = "Said of a picture of 16 bits a sample converted, after its name."
            ),
            Loss::Profile => words!(
                convert_loss_profile = "Its colour profile was left out: the format keeps none.",
                note = "Said of a picture converted, after its name."
            ),
            Loss::ProfileUnfit => words!(
                convert_loss_profile_unfit = "Its colour profile was left out: it was not for the colours the copy is written in.",
                note = "Said of a picture converted, after its name: a CMYK picture's profile, its copy written in RGB."
            ),
            Loss::Exif => words!(
                convert_loss_exif =
                    "Its date, camera and other details were left out: the format keeps none.",
                note = "Said of a picture converted, after its name: its EXIF metadata."
            ),
            Loss::Xmp => words!(
                convert_loss_xmp = "Its XMP details were left out: the format keeps none.",
                note = "Said of a picture converted, after its name: XMP is a kind of metadata, as written."
            ),
            Loss::XmpWithLocation => words!(
                convert_loss_xmp_location =
                    "Its XMP details were left out with its location, which they also held.",
                note = "Said of a picture converted with its location left out, after its name: XMP is a kind of metadata, as written."
            ),
            Loss::Cover => words!(
                convert_loss_cover = "Its cover picture was left out: the format keeps none.",
                note = "Said of a song converted, after its name."
            ),
            Loss::Tracks => words!(
                convert_loss_tracks = "Only its first sound track was kept: the format keeps one.",
                note = "Said of a film or a sound file converted to sound alone, after its name: it had several sound tracks (languages, commentary)."
            ),
            Loss::Subtitles => words!(
                convert_loss_subtitles = "Its subtitles were left out.",
                note = "Said of a film converted, after its name."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_says_what_it_loses() {
        assert!(Loss::of_format(Format::Jpeg).contains(&Loss::Transparency));
        assert!(!Loss::of_format(Format::Png).contains(&Loss::Transparency));
        assert!(Loss::of_format(Format::Bmp).contains(&Loss::Exif));
        assert!(Loss::of_format(Format::Tiff).contains(&Loss::Xmp));
        for format in Format::ALL {
            assert_eq!(Format::of_key(format.key()), Some(format));
            assert!(Loss::of_format(format).contains(&Loss::Frames));
        }
        let job: Job =
            serde_json::from_str(r#"{"input":"/a","from":"image/png","output":"/b","to":"jpeg"}"#)
                .unwrap();
        assert_eq!(job.quality, JPEG_QUALITY);
        assert!(!job.leave_location_out);
    }
}
