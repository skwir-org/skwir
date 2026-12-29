//! Copies in another format (ADR-179) across plugins: `convert.to`'s
//! plan, applied, makes a copy beside each picture named with the
//! format's ending, says what it could not keep, and its undo takes it to
//! the trash; the location is left out where the setting or the agent
//! says so; Convert To's JPEG asks its quality first, every other format
//! converts at once; a file of the format asked, or no picture, is
//! refused. The print helper, which makes the copies, is a default member
//! built with the tests; without it the test says so and passes, unless
//! `SKWIR_REQUIRE_WORKERS` is set.
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::form::{Answer, Asked, Values};
use skwir_core::op::{EntryArg, EntryRef};
use skwir_core::plugin::Plugin;

/// A helper built beside the tests (a default member, built with them).
fn built(name: &str) -> Option<PathBuf> {
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.parent()?.join(&name)))
        .filter(|path| path.is_file())
}

fn app(root: &Path) -> Option<Arc<App>> {
    let Some(helper) = built("skwir-print-worker") else {
        assert!(
            std::env::var_os("SKWIR_REQUIRE_WORKERS").is_none(),
            "skwir-print-worker is not built"
        );
        eprintln!("skipped: skwir-print-worker is not built");
        return None;
    };
    // Tests in this binary run in processes of their own under nextest:
    // the variable cannot leak into another test.
    // SAFETY: no other thread of this test process reads the environment.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("SKWIR_PRINT_WORKER", &helper);
    }
    let app = App::new(AppConfig::ephemeral(root.join("state"))).unwrap();
    app.plugins.add(
        Arc::new(skwir_plugin_convert::ConvertPlugin::default()) as Arc<dyn Plugin>,
        &app,
    );
    Some(app)
}

fn named(paths: &[&Path]) -> Vec<EntryArg> {
    paths
        .iter()
        .map(|path| EntryArg::from(EntryRef::from_path(path).unwrap()))
        .collect()
}

/// `convert.to` of `paths` in `to`, with `more` arguments.
fn convert(
    app: &Arc<App>,
    paths: &[&Path],
    to: &str,
    more: &[(&str, serde_json::Value)],
) -> anyhow::Result<skwir_core::op::ExecResult> {
    let mut invocation = Invocation::new("convert.to")
        .with("entries", named(paths))
        .with("to", to);
    for (key, value) in more {
        invocation = invocation.with(key, value.clone());
    }
    let Outcome::Plan(plan) = app.dispatch(&invocation)? else {
        panic!("Convert To makes a plan");
    };
    Ok(app.executor.execute_blocking(&plan, app.lifetime()))
}

/// A picture with a transparent left half.
fn half_clear(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbaImage::from_fn(width, height, |x, y| {
        if x < width / 2 {
            image::Rgba([0, 0, 0, 0])
        } else {
            image::Rgba([(y % 256) as u8, 120, 30, 255])
        }
    });
    let mut out = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

/// A JPEG whose EXIF says where it was taken (a GPS latitude) and when.
fn located_jpeg() -> Vec<u8> {
    let image = image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([x as u8 * 3, y as u8 * 5, 90]));
    let mut jpeg = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
        .unwrap();
    // An EXIF block, little-endian: IFD0 with a date and a GPS IFD
    // pointer; the GPS IFD with a latitude of three rationals.
    let mut tiff = b"II*\0\x08\0\0\0".to_vec();
    let put16 = |v: &mut Vec<u8>, n: u16| v.extend_from_slice(&n.to_le_bytes());
    let put32 = |v: &mut Vec<u8>, n: u32| v.extend_from_slice(&n.to_le_bytes());
    // IFD0 at 8: two entries (DateTime 0x0132 ASCII 20 at 38, GPS 0x8825
    // LONG 1 = 58), next 0.
    put16(&mut tiff, 2);
    for (tag, kind, count, value) in [(0x0132u16, 2u16, 20u32, 38u32), (0x8825, 4, 1, 58)] {
        put16(&mut tiff, tag);
        put16(&mut tiff, kind);
        put32(&mut tiff, count);
        put32(&mut tiff, value);
    }
    put32(&mut tiff, 0);
    assert_eq!(tiff.len(), 38);
    tiff.extend_from_slice(b"2024:05:06 07:08:09\0");
    assert_eq!(tiff.len(), 58);
    // GPS IFD at 58: one entry (GPSLatitude 0x0002 RATIONAL 3 at 76).
    put16(&mut tiff, 1);
    put16(&mut tiff, 2);
    put16(&mut tiff, 5);
    put32(&mut tiff, 3);
    put32(&mut tiff, 76);
    put32(&mut tiff, 0);
    assert_eq!(tiff.len(), 76);
    for (num, den) in [(43u32, 1u32), (17, 1), (4242, 100)] {
        put32(&mut tiff, num);
        put32(&mut tiff, den);
    }
    let mut body = b"Exif\0\0".to_vec();
    body.extend_from_slice(&tiff);
    let mut out = jpeg[..2].to_vec();
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&u16::try_from(body.len() + 2).unwrap().to_be_bytes());
    out.extend_from_slice(&body);
    out.extend_from_slice(&jpeg[2..]);
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// 42.42 as the EXIF wrote it: 4242 over 100, little-endian.
const LATITUDE_SECONDS: [u8; 8] = [0x92, 0x10, 0, 0, 100, 0, 0, 0];

#[test]
fn a_picture_s_copy_is_beside_it_says_what_it_lost_and_is_undone_to_the_trash() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    let dir = tmp.path().join("files");
    std::fs::create_dir(&dir).unwrap();
    let picture = dir.join("logo l'été.png");
    std::fs::write(&picture, half_clear(40, 20)).unwrap();
    let Outcome::Plan(plan) = app
        .dispatch(
            &Invocation::new("convert.to")
                .with("entries", named(&[&picture]))
                .with("to", "jpeg"),
        )
        .unwrap()
    else {
        panic!("a plan");
    };
    let result = app.executor.execute_blocking(&plan, app.lifetime());
    assert!(result.error.is_none(), "{:?}", result.error);
    let copy = dir.join("logo l'été.jpg");
    let made = image::open(&copy).expect("a JPEG beside it").to_rgb8();
    assert_eq!(made.dimensions(), (40, 20));
    assert!(made.get_pixel(2, 10)[0] > 240, "put on white");
    // What it lost is said with what was made: the plan's end carries it,
    // for its toast and a script's answer.
    let said: Vec<String> = app
        .executor
        .events()
        .try_iter()
        .find_map(|event| match event {
            skwir_core::op::ExecEvent::Finished { plan: id, said, .. } if id == plan.id => {
                Some(said)
            }
            _ => None,
        })
        .expect("the plan's end was told")
        .iter()
        .map(skwir_core::words::Words::english)
        .collect();
    assert!(
        said.iter()
            .any(|note| note
                .starts_with("“logo l'été.png”: Its transparent parts were put on white")),
        "{said:?}"
    );
    // Windows' shell trashes it; Wine's trashes nothing.
    if skwir_core::system::under_wine("trashing through the shell") {
        return;
    }
    let undone = app.executor.undo_blocking(app.lifetime()).expect("an undo");
    assert!(undone.error.is_none(), "{:?}", undone.error);
    assert!(!copy.exists(), "taken to the trash");
    assert!(picture.is_file(), "the picture stays");
}

#[test]
fn the_location_stays_unless_the_setting_or_the_agent_leaves_it_out() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    let dir = tmp.path().join("files");
    std::fs::create_dir(&dir).unwrap();
    let photo = dir.join("walk.jpg");
    std::fs::write(&photo, located_jpeg()).unwrap();
    let copy = dir.join("walk.png");
    let made = |app: &Arc<App>, more: &[(&str, serde_json::Value)]| {
        let _ = std::fs::remove_file(&copy);
        let result = convert(app, &[&photo], "png", more).unwrap();
        assert!(result.error.is_none(), "{:?}", result.error);
        std::fs::read(&copy).unwrap()
    };
    let kept = made(&app, &[]);
    assert!(contains(&kept, &LATITUDE_SECONDS), "kept by default");
    assert!(contains(&kept, b"2024:05:06 07:08:09"));
    let left = made(&app, &[("location", false.into())]);
    assert!(!contains(&left, &LATITUDE_SECONDS), "the agent left it out");
    assert!(contains(&left, b"2024:05:06 07:08:09"), "its date stays");
    app.settings.set(
        skwir_plugin_convert::LEAVE_LOCATION_OUT,
        toml::Value::Boolean(true),
    );
    let left = made(&app, &[]);
    assert!(
        !contains(&left, &LATITUDE_SECONDS),
        "the setting left it out"
    );
    let kept = made(&app, &[("location", true.into())]);
    assert!(contains(&kept, &LATITUDE_SECONDS), "the agent kept it");
}

#[test]
fn a_file_already_of_the_format_or_no_picture_is_refused_by_name() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    let dir = tmp.path().join("files");
    std::fs::create_dir(&dir).unwrap();
    let png = dir.join("a.png");
    std::fs::write(&png, half_clear(4, 4)).unwrap();
    let text = dir.join("notes.txt");
    std::fs::write(&text, "words").unwrap();
    let refused = |paths: &[&Path], to: &str| {
        let error = convert(&app, paths, to, &[]).expect_err("refused");
        skwir_core::words::Words::of_error(error).english()
    };
    assert_eq!(refused(&[&png], "png"), "“a.png” is already a PNG file");
    assert_eq!(
        refused(&[&png, &text], "webp"),
        "“notes.txt” is not a picture Skwir converts"
    );
}

/// The next form the plugin asks, within 30 seconds.
fn form_asked(app: &App) -> Asked {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        app.pump();
        if let Some(asked) = app.take_forms().pop() {
            return asked;
        }
        assert!(Instant::now() < deadline, "no dialog was asked");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Waits for `path` to be made and the plan to end.
fn made(app: &App, path: &Path) {
    // A guard against a hang, not a time budget.
    let deadline = Instant::now() + Duration::from_secs(120);
    while !path.is_file() || app.executor.is_busy() {
        assert!(Instant::now() < deadline, "no copy was made");
        app.pump();
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Convert To's JPEG asks its quality first; WebP converts at once, with
/// no dialog.
#[test]
fn convert_to_asks_only_jpeg_s_quality() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    app.set_window_shown();
    let dir = tmp.path().join("files");
    std::fs::create_dir(&dir).unwrap();
    let picture = dir.join("sky.png");
    std::fs::write(&picture, half_clear(32, 32)).unwrap();
    let ask = |to: &str| {
        Invocation::new("convert.to_ask")
            .with("entries", named(&[&picture]))
            .with("to", to)
    };
    app.dispatch(&ask("webp")).unwrap();
    made(&app, &dir.join("sky.webp"));
    assert!(app.take_forms().is_empty(), "WebP asks nothing");
    app.dispatch(&ask("jpeg")).unwrap();
    let asked = form_asked(&app);
    assert_eq!(asked.form.title.english(), "Convert “sky.png” to JPEG");
    let mut values = Values::default();
    values.set("quality", "80");
    assert!(app.answer_form(asked.id, Some(Answer::Accepted(values))));
    made(&app, &dir.join("sky.jpg"));
}

/// A Photoshop document, which only `ImageMagick` reads, is converted
/// through it where it is installed and runs isolated (Linux): it writes a
/// PNG the engine then converts. Skipped, said, where it is not.
#[cfg(target_os = "linux")]
#[test]
fn a_picture_only_imagemagick_reads_is_converted_through_it() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    let Some(magick) = skwir_platform::process::required("magick").ok() else {
        eprintln!("skipped: no ImageMagick 7 here");
        return;
    };
    if skwir_platform::magick::Magick::find().is_none() {
        eprintln!("skipped: ImageMagick does not run isolated here");
        return;
    }
    let dir = tmp.path().join("files");
    std::fs::create_dir(&dir).unwrap();
    let psd = dir.join("poster l'été.psd");
    // The fixture made by the program itself, as a user's would be.
    #[allow(clippy::disallowed_methods, reason = "a test's fixture")]
    let made = std::process::Command::new(magick)
        .args(["-size", "48x32", "gradient:red-blue"])
        .arg(&psd)
        .status()
        .unwrap();
    assert!(made.success());
    let result = convert(&app, &[&psd], "png", &[]).unwrap();
    assert!(result.error.is_none(), "{:?}", result.error);
    let copy = image::open(dir.join("poster l'été.png")).expect("a PNG beside it");
    assert_eq!((copy.width(), copy.height()), (48, 32));
    let rgb = copy.to_rgb8();
    assert!(
        rgb.get_pixel(24, 0)[0] > 200 && rgb.get_pixel(24, 31)[2] > 200,
        "red to blue"
    );
}
