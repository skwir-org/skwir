//! HEIC and AVIF pictures read by a helper of their own (ADR-148), as
//! Skwir's other decoders of untrusted files are: run isolated where the
//! system allows, one picture a run, nothing kept. Read by each system's
//! own decoder (ADR-174): libheif on Linux (`libheif`), `ImageIO` on macOS
//! (`imageio`), the Windows Imaging Component on Windows (`wic`), behind
//! one protocol, so what Skwir asks and how it is bounded is the same
//! everywhere; what follows says libheif's, and each module what differs.
//!
//! `skwir-heif-worker <input> <output> size <most>` prints the primary
//! picture's width, height and whether it has an alpha channel, as it is
//! shown (turned, mirrored and cropped as the file says), without decoding
//! it, then the size of the thumbnail it carries (`0 0` for none, or one
//! `thumbnail` would not give). Every mode refuses a picture of more than
//! `most` pixels as shown before decoding anything of it, and with
//! libheif of more as stored (before it is cropped) too, which `ImageIO`
//! and WIC do not say; libheif bounds the rest of what it reads, the
//! tiles included, by `most` too, a tile's sides no more than its
//! picture's where a libheif before 1.19 bounds sides rather than areas
//! (`Picture::open`).
//! `skwir-heif-worker <input> <output> decode <most>` decodes it, at most
//! `most` pixels, to `output`: its rows of 8-bit RGB or RGBA packed, and
//! prints the same line. `… region <most> <x> <y> <width> <height>`
//! decodes the part of it so placed as it is shown, from the tiles it
//! covers where the picture is stored in tiles (an iPhone's, of 512
//! pixels) and libheif decodes one alone (1.19 and later, looked up as it
//! runs), else from the whole; it prints the part's size and alpha, and
//! the tiles decoded (0 for the whole). The tiles are found and decoded
//! as stored, the part then turned and mirrored here as the file says:
//! libheif's tiling as shown places a turned picture's first tile by the
//! pixels of its last (`image % tile`, 1.19 to 1.23), not by what of it
//! lies past the picture, so a portrait photo's part came out shifted. `… thumbnail <most>` decodes the
//! thumbnail the file carries, turned as it is shown, and prints its size,
//! or `0 0 0` where it carries none, or one of other proportions. `--probe` and `--build` answer
//! Skwir's settings and its failures (ADR-040, ADR-041). It asks nothing
//! else of libheif newer than 1.13 (`heif_init`): Debian's, Ubuntu's and
//! Fedora's have it.

use std::io::Write;
use std::path::Path;

// Each system's decoder, behind the same calls: `init`, then a `Picture`
// opened, asked its size, the thumbnail it carries, its pixels, a region.
#[cfg(not(any(target_os = "macos", windows)))]
mod libheif;
#[cfg(not(any(target_os = "macos", windows)))]
use libheif as system;
#[cfg(target_os = "macos")]
mod imageio;
#[cfg(target_os = "macos")]
use imageio as system;
#[cfg(windows)]
mod wic;
#[cfg(windows)]
use wic as system;

/// What a picture is shown with, as stored: turned counter-clockwise by
/// 90, 180 or 270 degrees, or mirrored, left and right (`across`) or top
/// and bottom.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Turn {
    Rotate(u32),
    Mirror { across: bool },
}

impl Turn {
    /// The size of a picture of `size` once turned.
    pub(crate) fn size(self, (width, height): (u32, u32)) -> (u32, u32) {
        match self {
            Turn::Rotate(90 | 270) => (height, width),
            _ => (width, height),
        }
    }

    /// Where `[x, y, width, height]` of a picture once turned lies in it
    /// before, of `size` (before).
    pub(crate) fn before(self, [x, y, width, height]: [u32; 4], (w, h): (u32, u32)) -> [u32; 4] {
        match self {
            // Counter-clockwise a quarter: the right comes to the top.
            Turn::Rotate(90) => [w - y - height, x, height, width],
            Turn::Rotate(180) => [w - x - width, h - y - height, width, height],
            Turn::Rotate(270) => [y, h - x - width, height, width],
            Turn::Mirror { across: true } => [w - x - width, y, width, height],
            Turn::Mirror { across: false } => [x, h - y - height, width, height],
            Turn::Rotate(_) => [x, y, width, height],
        }
    }

    /// `pixels` (of `width` × `height`, `channels` a pixel) turned, and
    /// their size so.
    pub(crate) fn apply(
        self,
        pixels: &[u8],
        (w, h): (usize, usize),
        channels: usize,
    ) -> (Vec<u8>, (usize, usize)) {
        let (new_width, new_height) = match self {
            Turn::Rotate(90 | 270) => (h, w),
            _ => (w, h),
        };
        // Where each pixel of the new comes from, in the old.
        let from = |x: usize, y: usize| match self {
            Turn::Rotate(90) => (w - 1 - y, x),
            Turn::Rotate(180) => (w - 1 - x, h - 1 - y),
            Turn::Rotate(270) => (y, h - 1 - x),
            Turn::Mirror { across: true } => (w - 1 - x, y),
            Turn::Mirror { across: false } => (x, h - 1 - y),
            Turn::Rotate(_) => (x, y),
        };
        let mut turned = Vec::with_capacity(pixels.len());
        for y in 0..new_height {
            for x in 0..new_width {
                let (old_x, old_y) = from(x, y);
                let at = (old_y * w + old_x) * channels;
                turned.extend_from_slice(&pixels[at..at + channels]);
            }
        }
        (turned, (new_width, new_height))
    }
}

impl Turn {
    /// How a picture whose EXIF Orientation is `orientation` (1 to 8, as
    /// `ImageIO` and WIC say it) is shown, as turns applied in order: a
    /// mirror first, then a turn, as the codes say it. Anything else is
    /// shown as stored.
    #[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
    pub(crate) fn of_orientation(orientation: u32) -> Vec<Turn> {
        match orientation {
            2 => vec![Turn::Mirror { across: true }],
            3 => vec![Turn::Rotate(180)],
            4 => vec![Turn::Mirror { across: false }],
            // Transposed: its rows are the columns shown.
            5 => vec![Turn::Mirror { across: true }, Turn::Rotate(90)],
            // Turned clockwise a quarter to be shown.
            6 => vec![Turn::Rotate(270)],
            // Transversed.
            7 => vec![Turn::Mirror { across: true }, Turn::Rotate(270)],
            8 => vec![Turn::Rotate(90)],
            _ => Vec::new(),
        }
    }
}

/// The size of a picture of `stored` size once `turns` are applied.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub(crate) fn shown_size(turns: &[Turn], stored: (u32, u32)) -> (u32, u32) {
    turns.iter().fold(stored, |size, turn| turn.size(size))
}

/// Where the part `region` of a picture as shown lies in it as stored, of
/// `stored` size: back through each turn, the last first.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub(crate) fn stored_region(turns: &[Turn], stored: (u32, u32), region: [u32; 4]) -> [u32; 4] {
    let mut sizes = vec![stored];
    for turn in turns {
        sizes.push(turn.size(sizes[sizes.len() - 1]));
    }
    let mut back = region;
    for (turn, size) in turns.iter().zip(&sizes).rev() {
        back = turn.before(back, *size);
    }
    back
}

/// `pixels` of `size` as stored, `channels` a pixel, turned as shown, and
/// their size so.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub(crate) fn turned(
    turns: &[Turn],
    mut pixels: Vec<u8>,
    (width, height): (u32, u32),
    channels: usize,
) -> (Vec<u8>, u32, u32) {
    let mut size = (width as usize, height as usize);
    for turn in turns {
        (pixels, size) = turn.apply(&pixels, size, channels);
    }
    (
        pixels,
        u32::try_from(size.0).unwrap_or(u32::MAX),
        u32::try_from(size.1).unwrap_or(u32::MAX),
    )
}

/// Whether a thumbnail of `size`, as shown, stands for a picture of
/// `own` size: not empty, no larger, and of its proportions within a pixel
/// of rounding (none of another picture's, or of the picture's before it
/// was cropped).
pub(crate) fn carried_fits(
    (width, height): (u32, u32),
    (own_width, own_height): (u32, u32),
) -> bool {
    let (across, down) = (
        u64::from(width) * u64::from(own_height),
        u64::from(height) * u64::from(own_width),
    );
    width > 0
        && height > 0
        && across.abs_diff(down) <= u64::from(own_width) + u64::from(own_height)
        && u64::from(width) * u64::from(height) <= u64::from(own_width) * u64::from(own_height)
}

/// Whether `region` lies within a picture of `size` as shown, and holds
/// a pixel.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub(crate) fn inside([x, y, width, height]: [u32; 4], (own_width, own_height): (u32, u32)) -> bool {
    width > 0
        && height > 0
        && x.checked_add(width).is_some_and(|end| end <= own_width)
        && y.checked_add(height).is_some_and(|end| end <= own_height)
}

/// A picture's pixels, 8-bit RGB or RGBA rows packed, its width and height,
/// whether it has alpha.
pub(crate) type Pixels = (Vec<u8>, u32, u32, bool);

/// Refused where `width` × `height` is more than `most` pixels.
pub(crate) fn within(width: u32, height: u32, most: u64) -> anyhow::Result<()> {
    anyhow::ensure!(
        u64::from(width) * u64::from(height) <= most,
        "the picture is larger than asked"
    );
    Ok(())
}

pub(crate) fn channels(alpha: bool) -> usize {
    if alpha { 4 } else { 3 }
}

fn main() {
    let first = std::env::args_os().nth(1);
    // `--build`, skwir asking which build of it this helper is, when a
    // call of it failed (`platform::process::explain`).
    if first.as_deref().is_some_and(|arg| arg == "--build") {
        println!("{}", env!("SKWIR_BUILD"));
        return;
    }
    // `--probe`, skwir asking whether this helper works here: being
    // started at all says its library is there (libheif, linked), or the
    // system's decoder can be reached (`system::init`). Which types it
    // decodes is asked of a picture of each (`heif::probe`).
    if first.as_deref().is_some_and(|arg| arg == "--probe") {
        if let Err(error) = system::init() {
            eprintln!("{error:#}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(error) = run() {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}

fn run() -> anyhow::Result<()> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let [input, output, mode, rest @ ..] = args.as_slice() else {
        anyhow::bail!("expected the input, the output and a mode");
    };
    let numbers = rest
        .iter()
        .map(|arg| arg.to_str().and_then(|arg| arg.parse::<u64>().ok()))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| anyhow::anyhow!("expected numbers after the mode"))?;
    let most = numbers.first().copied().unwrap_or(1 << 28);
    system::init()?;
    let picture = system::Picture::open(Path::new(input), most)?;
    let mut out = std::io::stdout().lock();
    let written = |(pixels, width, height, alpha): Pixels| -> anyhow::Result<(u32, u32, bool)> {
        within(width, height, most)?;
        std::fs::write(output, pixels)?;
        Ok((width, height, alpha))
    };
    if mode == "size" {
        let (width, height, alpha) = picture.size();
        // The thumbnail it carries, which is asked only where it is wanted.
        let (across, down) = picture.carried_size();
        writeln!(out, "{width} {height} {} {across} {down}", u8::from(alpha))?;
    } else if mode == "decode" {
        let (width, height, alpha) = written(picture.decode()?)?;
        writeln!(out, "{width} {height} {}", u8::from(alpha))?;
    } else if mode == "region" {
        let [_, x, y, width, height] = numbers.as_slice() else {
            anyhow::bail!("expected the most pixels, then the region's x, y, width and height");
        };
        let region = [*x, *y, *width, *height].map(|n| u32::try_from(n).unwrap_or(u32::MAX));
        let (pixels, tiles) = picture.region(region)?;
        let (width, height, alpha) = written(pixels)?;
        writeln!(out, "{width} {height} {} {tiles}", u8::from(alpha))?;
    } else if mode == "thumbnail" {
        match picture.thumbnail()? {
            Some(pixels) => {
                let (width, height, alpha) = written(pixels)?;
                writeln!(out, "{width} {height} {}", u8::from(alpha))?;
            }
            None => writeln!(out, "0 0 0")?,
        }
    } else {
        anyhow::bail!("expected size, decode, region or thumbnail");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each EXIF Orientation turns a picture as the codes say: the
    /// stored pixel that lands top left, of a picture 3 wide and 2 tall
    /// numbered 0 to 5 row by row.
    #[test]
    fn an_orientation_is_turned_as_its_code_says() {
        let stored = (0u8..6).collect::<Vec<_>>();
        // What is shown, row by row, for each code.
        let shown: [(u32, &[u8], (u32, u32)); 8] = [
            (1, &[0, 1, 2, 3, 4, 5], (3, 2)),
            (2, &[2, 1, 0, 5, 4, 3], (3, 2)),
            (3, &[5, 4, 3, 2, 1, 0], (3, 2)),
            (4, &[3, 4, 5, 0, 1, 2], (3, 2)),
            (5, &[0, 3, 1, 4, 2, 5], (2, 3)),
            (6, &[3, 0, 4, 1, 5, 2], (2, 3)),
            (7, &[5, 2, 4, 1, 3, 0], (2, 3)),
            (8, &[2, 5, 1, 4, 0, 3], (2, 3)),
        ];
        for (code, want, size) in shown {
            let turns = Turn::of_orientation(code);
            let (pixels, width, height) = turned(&turns, stored.clone(), (3, 2), 1);
            assert_eq!((width, height), size, "orientation {code}");
            assert_eq!(shown_size(&turns, (3, 2)), size, "orientation {code}");
            assert_eq!(pixels, want, "orientation {code}");
            // Each pixel shown, cut alone, is found where it is stored.
            for y in 0..height {
                for x in 0..width {
                    let [sx, sy, w, h] = stored_region(&turns, (3, 2), [x, y, 1, 1]);
                    assert_eq!((w, h), (1, 1));
                    assert_eq!(
                        stored[(sy * 3 + sx) as usize],
                        pixels[(y * width + x) as usize],
                        "orientation {code} at {x} {y}"
                    );
                }
            }
        }
    }
}
