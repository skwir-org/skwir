//! Similar pictures found end to end (ADR-091, ADR-095, 7): the index
//! plugin reads each picture's looks from the thumbnail the thumbnails
//! plugin makes of it, and the cleaners group them into a plan to review.

mod common;

use std::sync::Arc;

use image::{RgbImage, imageops};
use skwir_core::app::{App, AppConfig};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::op::Plan;
use skwir_core::os_path::PathArg;

/// A small generator of numbers, the same at every run (xorshift64*).
struct Dice(u64);

impl Dice {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        #[allow(clippy::cast_precision_loss)] // A fraction.
        let unit = (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1_u64 << 53) as f64;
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

/// A scene of seed `seed`, `width` × `height`: a sky shading down to a
/// horizon, ground under it, boxes and discs on it, each where its seed
/// says, as fractions of the picture (any size draws the same scene).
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

/// The files a plan puts in the trash, sorted.
fn trashed(plan: &Plan) -> Vec<std::path::PathBuf> {
    let mut paths: Vec<_> = plan
        .steps
        .iter()
        .flat_map(|step| {
            step.describe()
                .paths()
                .map(std::path::Path::to_path_buf)
                .collect::<Vec<_>>()
        })
        .collect();
    paths.sort();
    paths
}

/// A picture resized and saved again as a coarse JPEG, one slightly
/// cropped and a hard link to the copy are found alike to the original,
/// which is kept (the most pixels), each starting left out in the review;
/// another scene, a picture of one color and a text file are not, and
/// the note says the one of one color was left out.
#[cfg(unix)]
#[test]
fn copies_of_a_picture_are_found_through_their_thumbnails() {
    let tmp = common::home_tempdir();
    let root = tmp.path().join("pictures ‘alike’ café");
    std::fs::create_dir_all(&root).unwrap();
    let original = scene(7, 960, 720);
    original.save(root.join("it's the original.png")).unwrap();
    let half = imageops::resize(&original, 480, 360, imageops::FilterType::Triangle);
    let jpeg = image::codecs::jpeg::JpegEncoder::new_with_quality(
        std::fs::File::create(root.join("copy “small”.jpg")).unwrap(),
        60,
    );
    half.write_with_encoder(jpeg).unwrap();
    std::fs::hard_link(root.join("copy “small”.jpg"), root.join("same copy.jpg")).unwrap();
    imageops::crop_imm(&original, 10, 7, 940, 706)
        .to_image()
        .save(root.join("cropped.png"))
        .unwrap();
    scene(8, 960, 720).save(root.join("another.png")).unwrap();
    RgbImage::from_pixel(300, 200, image::Rgb([200, 30, 90]))
        .save(root.join("plain.png"))
        .unwrap();
    std::fs::write(root.join("notes.txt"), b"no picture").unwrap();

    let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
    for plugin in [
        Arc::new(skwir_plugin_thumbnails::ThumbnailsPlugin::default())
            as Arc<dyn skwir_core::plugin::Plugin>,
        Arc::new(skwir_plugin_index::IndexPlugin::default()),
        Arc::new(skwir_plugin_cleaners::CleanersPlugin::default()),
    ] {
        app.plugins.add(plugin, &app);
    }
    let args = serde_json::json!({ "root": PathArg::from(root.as_path()) });
    let plan = match app.dispatch(&Invocation::with_args("cleaners.similar_pictures", &args)) {
        Ok(Outcome::Plan(plan)) => plan,
        other => panic!("no plan: {other:?}"),
    };
    assert_eq!(
        trashed(&plan),
        [
            root.join("copy “small”.jpg"),
            root.join("cropped.png"),
            root.join("same copy.jpg"),
        ]
    );
    assert!(plan.asks_review && plan.unsure_left_out);
    assert!(plan.steps.iter().all(|step| {
        step.mark()
            .is_some_and(|mark| mark.is_unsure(plan.unsure_below()))
    }));
    let note = plan
        .note
        .as_ref()
        .map(skwir_core::words::Words::english)
        .unwrap_or_default();
    assert!(note.contains("it's the original.png"), "{note}");
    assert!(
        note.contains("1 picture of one color is left out"),
        "{note}"
    );
}
