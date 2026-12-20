//! The system's decoder behind the helper's protocol (ADR-174): `ImageIO`
//! on macOS, WIC on Windows, asked of a PNG, which every one decodes
//! (Wine's WIC too): its size and alpha, its pixels, a region, as Skwir
//! reads them. What HEIC and AVIF add (an Orientation, a thumbnail) is
//! `pictures.rs`'s, where the system decodes them.
#![cfg(any(target_os = "macos", windows))]
// Tests run from a console: no console window to keep away.
#![allow(clippy::disallowed_methods)]

use std::path::Path;
use std::process::Command;

/// What the helper says of `input`, asked `args`, its pixels written to
/// `output`.
fn said(input: &Path, output: &Path, args: &[&str]) -> String {
    let ran = Command::new(env!("CARGO_BIN_EXE_skwir-heif-worker"))
        .arg(input)
        .arg(output)
        .args(args)
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8(ran.stdout).unwrap().trim().to_owned()
}

/// A picture 60 × 40, red at the top to blue at the bottom, its alpha
/// clear on the left to opaque on the right where `alpha`.
fn picture(alpha: bool) -> image::RgbaImage {
    image::RgbaImage::from_fn(60, 40, |x, y| {
        let down = u8::try_from(y * 255 / 39).unwrap();
        let across = if alpha {
            u8::try_from(64 + x * 191 / 59).unwrap()
        } else {
            255
        };
        image::Rgba([255 - down, 40, down, across])
    })
}

/// Whether two pixels' channels are each within `by`.
fn near(a: &[u8], b: &[u8], by: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= by)
}

#[test]
fn the_system_decodes_a_picture_as_skwir_reads_it() {
    let dir = tempfile::tempdir().unwrap();
    for alpha in [false, true] {
        let source = picture(alpha);
        let input = dir.path().join(format!("a picture’s name {alpha}.png"));
        if alpha {
            source.save(&input).unwrap();
        } else {
            image::DynamicImage::ImageRgba8(source.clone())
                .to_rgb8()
                .save(&input)
                .unwrap();
        }
        let output = dir.path().join("pixels");
        let channels = if alpha { 4 } else { 3 };
        let flag = u8::from(alpha);
        assert_eq!(
            said(&input, &output, &["size", "1000000"]),
            format!("60 40 {flag} 0 0"),
            "its size, alpha, and no thumbnail"
        );
        assert_eq!(
            said(&input, &output, &["decode", "1000000"]),
            format!("60 40 {flag}")
        );
        let pixels = std::fs::read(&output).unwrap();
        assert_eq!(pixels.len(), 60 * 40 * channels);
        for (at, pixel) in pixels.chunks(channels).enumerate() {
            let (x, y) = (at as u32 % 60, at as u32 / 60);
            let want = source.get_pixel(x, y).0;
            // Premultiplied by the system and divided back: a channel of a
            // pixel mostly clear is a few levels off.
            assert!(
                near(pixel, &want[..channels], 3),
                "{alpha}: {x} {y}: {pixel:?}, not {want:?}"
            );
        }
        assert_eq!(
            said(
                &input,
                &output,
                &["region", "1000000", "50", "10", "10", "20"]
            ),
            format!("10 20 {flag} 0")
        );
        let part = std::fs::read(&output).unwrap();
        assert_eq!(part.len(), 10 * 20 * channels);
        for (at, pixel) in part.chunks(channels).enumerate() {
            let (x, y) = (50 + at as u32 % 10, 10 + at as u32 / 10);
            let want = source.get_pixel(x, y).0;
            assert!(
                near(pixel, &want[..channels], 3),
                "{alpha}: the region's {x} {y}: {pixel:?}, not {want:?}"
            );
        }
        assert_eq!(said(&input, &output, &["thumbnail", "1000000"]), "0 0 0");
        let refused = Command::new(env!("CARGO_BIN_EXE_skwir-heif-worker"))
            .arg(&input)
            .arg(&output)
            .args(["decode", "2399"])
            .output()
            .unwrap();
        assert!(!refused.status.success());
        assert!(
            String::from_utf8_lossy(&refused.stderr).contains("larger than asked"),
            "refused by its area before it is decoded"
        );
    }
}
