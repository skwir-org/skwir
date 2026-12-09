//! Similar pictures found end to end (ADR-091, ADR-095, 7): the index
//! plugin reads each picture's looks from the thumbnail the thumbnails
//! plugin makes of it, and the cleaners group them into a plan to review.
//! Unix's alone, as its tests were written: not yet tried under Wine.
#![cfg(unix)]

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

/// Below `root`: a picture, a copy of it resized and saved again as a
/// coarse JPEG with a hard link to it, a copy slightly cropped, another
/// scene, a picture of one color and a text file.
fn pictures(root: &std::path::Path) {
    std::fs::create_dir_all(root).unwrap();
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
}

/// An app of its own below `dir`, its state there, with the plugins that
/// make thumbnails, read looks from them and find what is alike.
fn app_in(dir: &std::path::Path) -> Arc<App> {
    let app = App::new(AppConfig::ephemeral(dir.join("state"))).unwrap();
    for plugin in [
        Arc::new(skwir_plugin_thumbnails::ThumbnailsPlugin::default())
            as Arc<dyn skwir_core::plugin::Plugin>,
        Arc::new(skwir_plugin_index::IndexPlugin::default()),
        Arc::new(skwir_plugin_cleaners::CleanersPlugin::default()),
    ] {
        app.plugins.add(plugin, &app);
    }
    app
}

/// A picture resized and saved again as a coarse JPEG, one slightly
/// cropped and a hard link to the copy are found alike to the original,
/// which is kept (the most pixels), each starting left out in the review;
/// another scene, a picture of one color and a text file are not, and
/// the note says the one of one color was left out.
#[test]
fn copies_of_a_picture_are_found_through_their_thumbnails() {
    let tmp = common::home_tempdir();
    let root = tmp.path().join("pictures ‘alike’ café");
    pictures(&root);
    let app = app_in(tmp.path());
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

/// A provider of thumbnails with a decoder's bug: it panics on a file
/// named `broken…`, before any other makes one (a cache, asked first).
struct Broken;

impl skwir_core::thumbs::ThumbnailProvider for Broken {
    fn id(&self) -> &'static str {
        "test.broken"
    }

    fn stage(&self) -> skwir_core::thumbs::Stage {
        skwir_core::thumbs::Stage::Cache
    }

    fn accepts(&self, req: &skwir_core::thumbs::ThumbRequest) -> bool {
        req.entry
            .path
            .file_name()
            .is_some_and(|name| name.as_encoded_bytes().starts_with(b"broken"))
    }

    fn thumbnail(
        &self,
        _: &skwir_core::thumbs::ThumbRequest,
        _: &skwir_core::cancel::CancelToken,
    ) -> anyhow::Result<Option<skwir_core::thumbs::Image>> {
        panic!("a decoder's bug")
    }
}

/// A picture whose thumbnail's decoder panics is a picture not read: the
/// others are still grouped, and the note says one could not be read
/// (the panic never ends the walk).
#[test]
fn a_picture_whose_decoder_panics_is_left_out_unread() {
    let tmp = common::home_tempdir();
    let root = tmp.path().join("pictures ‘alike’ café");
    pictures(&root);
    std::fs::copy(
        root.join("it's the original.png"),
        root.join("broken copy.png"),
    )
    .unwrap();
    let app = app_in(tmp.path());
    app.thumbnails.register("test", Arc::new(Broken));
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
    let note = plan
        .note
        .as_ref()
        .map(skwir_core::words::Words::english)
        .unwrap_or_default();
    assert!(
        note.contains("1 picture could not be read, and is left out."),
        "{note}"
    );
}

/// Whether a schema, anywhere in it, declares a property `name`.
fn declares(schema: &serde_json::Value, name: &str) -> bool {
    match schema {
        serde_json::Value::Object(object) => {
            object
                .get("properties")
                .and_then(serde_json::Value::as_object)
                .is_some_and(|properties| properties.contains_key(name))
                || object.values().any(|value| declares(value, name))
        }
        serde_json::Value::Array(values) => values.iter().any(|value| declares(value, name)),
        _ => false,
    }
}

/// What a script or an agent is shown of the plan (`skwir cmd` prints it,
/// an agent's MCP call can ask it printed): each step's mark beside its
/// line, how sure and why, the threshold under which a step is unsure,
/// and that its review starts the unsure left out. The plan as data says
/// them too, and given back (`apply_plan`, `plan_diff`) keeps them; the
/// schema agents read declares them. `--apply` still waits for the
/// review, which no window here can show: nothing is applied.
#[test]
fn a_script_is_shown_how_sure_each_step_of_similar_pictures_is() {
    use serde_json::{Value, json};
    use skwir_plugin_control::PlanMode;

    let tmp = common::home_tempdir();
    let root = tmp.path().join("pictures ‘alike’ café");
    pictures(&root);
    let app = app_in(tmp.path());
    let run = |name: &str, args: Value, mode: PlanMode| {
        let answer =
            skwir_plugin_control::run(&app, &Invocation::with_args(name, &args), mode, &|| false)
                .unwrap_or_else(|error| panic!("{name}: {error:#}"));
        (answer.value, answer.failed)
    };
    let args = json!({ "root": PathArg::from(root.as_path()) });

    // Printed, as `skwir cmd cleaners.similar_pictures` prints it.
    let (shown, failed) = run("cleaners.similar_pictures", args.clone(), PlanMode::Print);
    assert!(!failed, "{shown:#}");
    let lines = shown["steps"].as_array().expect("its lines");
    let marks = shown["marks"].as_array().expect("a mark for each line");
    assert_eq!(lines.len(), 3, "{shown:#}");
    assert_eq!(marks.len(), 3, "{shown:#}");
    assert_eq!(shown["threshold"], json!(1.0));
    assert_eq!(shown["unsure_left_out"], json!(true));
    let mut said: Vec<(String, String)> = lines
        .iter()
        .zip(marks)
        .map(|(line, mark)| {
            assert_eq!(line[0]["change"], "trash", "{line}");
            let confidence = mark["confidence"].as_f64().expect("how sure");
            assert!(confidence > 0.0 && confidence < 1.0, "unsure: {mark}");
            let path = line[0]["path"].as_str().expect("its path").to_owned();
            let reason = mark["reason"].as_str().expect("why").to_owned();
            (path, reason)
        })
        .collect();
    said.sort();
    let at = |name: &str| root.join(name).to_string_lossy().into_owned();
    let because = "Looks like it's the original.png, which is kept: it has more pixels";
    assert_eq!(
        said,
        [
            (at("copy “small”.jpg"), because.to_owned()),
            (at("cropped.png"), because.to_owned()),
            (at("same copy.jpg"), because.to_owned()),
        ]
    );

    // As data: each step marked, the threshold and the flag said; given
    // back, the plan printed is the same.
    let plan = match app.dispatch(&Invocation::with_args("cleaners.similar_pictures", &args)) {
        Ok(Outcome::Plan(plan)) => plan,
        other => panic!("no plan: {other:?}"),
    };
    let data = serde_json::to_value(plan.to_data()).unwrap();
    assert_eq!(data["threshold"], json!(1.0));
    assert_eq!(data["unsure_left_out"], json!(true));
    let steps = data["steps"].as_array().expect("its steps");
    assert_eq!(steps.len(), 3);
    assert!(
        steps.iter().all(
            |step| step["mark"]["confidence"].as_f64().is_some_and(|c| c < 1.0)
                && step["mark"]["reason"]
                    .as_str()
                    .is_some_and(|r| r.starts_with("Looks like "))
        ),
        "{data:#}"
    );
    for command in ["apply_plan", "plan_diff"] {
        let (again, failed) = run(command, json!({ "plan": data }), PlanMode::Print);
        assert!(!failed, "{again:#}");
        assert_eq!(again["marks"], shown["marks"], "{command}");
        assert_eq!(again["threshold"], json!(1.0), "{command}");
        assert_eq!(again["unsure_left_out"], json!(true), "{command}");
    }
    let schema = app
        .commands
        .get("apply_plan")
        .expect("apply_plan")
        .args_schema
        .get()
        .as_value()
        .clone();
    for name in [
        "mark",
        "confidence",
        "reason",
        "threshold",
        "unsure_left_out",
    ] {
        assert!(declares(&schema, name), "{name}: {schema:#}");
    }

    // `--apply` proposes it for review and waits, as before: with no
    // window to show it, it is refused and nothing goes.
    let (verdict, failed) = run("cleaners.similar_pictures", args, PlanMode::Apply);
    assert!(failed, "{verdict:#}");
    assert_eq!(verdict["verdict"], "unanswered", "{verdict:#}");
    for name in ["copy “small”.jpg", "cropped.png", "same copy.jpg"] {
        assert!(root.join(name).exists(), "{name} kept");
    }
}

/// Similar pictures given back as data ask for review as the cleaner's
/// own plan does: a script's `--apply` of them (`apply_plan`) waits for
/// the review, refused with no window to show it, nothing put in the
/// trash. Built back, they are held to what the cleaner saw: with the
/// picture kept gone since, every step is left out in the review, never
/// every copy of the group trashed.
#[test]
fn similar_pictures_given_back_as_data_ask_for_review_and_hold_to_the_one_kept() {
    use serde_json::json;
    use skwir_core::op::StepStatus;
    use skwir_plugin_control::PlanMode;

    let tmp = common::home_tempdir();
    let root = tmp.path().join("pictures ‘alike’ café");
    pictures(&root);
    let app = app_in(tmp.path());
    let args = json!({ "root": PathArg::from(root.as_path()) });
    let plan = match app.dispatch(&Invocation::with_args("cleaners.similar_pictures", &args)) {
        Ok(Outcome::Plan(plan)) => plan,
        other => panic!("no plan: {other:?}"),
    };
    let data = serde_json::to_value(plan.to_data()).unwrap();
    assert_eq!(data["asks_review"], json!(true), "{data:#}");

    let invocation = Invocation::with_args("apply_plan", &json!({ "plan": data }));
    let answer = skwir_plugin_control::run(&app, &invocation, PlanMode::Apply, &|| false)
        .unwrap_or_else(|error| panic!("apply_plan: {error:#}"));
    assert!(answer.failed, "{:#}", answer.value);
    assert_eq!(answer.value["verdict"], "unanswered", "{:#}", answer.value);
    for name in ["copy “small”.jpg", "cropped.png", "same copy.jpg"] {
        assert!(root.join(name).exists(), "{name} kept");
    }

    let given: skwir_core::op::PlanData = serde_json::from_value(data).unwrap();
    let back = Plan::from_data(&given, &app.ops).unwrap();
    let left = |plan: &Plan| -> Vec<bool> {
        plan.reviewed(&app.companions)
            .diff
            .steps
            .iter()
            .map(|(_, status)| matches!(status, StepStatus::LeftOut { .. }))
            .collect()
    };
    assert_eq!(left(&back), [false, false, false]);
    std::fs::rename(
        root.join("it's the original.png"),
        tmp.path().join("moved away.png"),
    )
    .unwrap();
    assert_eq!(left(&back), [true, true, true]);
}
