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

/// A confidential volume's picture is converted on its volume: nothing
/// of it is made in Skwir's cache, and the folder it was made in, beside
/// the copy, is gone once it is in place (ADR-172, 5).
#[test]
fn a_confidential_volume_s_picture_is_made_on_its_volume() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    let drive = tmp.path().join("it's a drive");
    std::fs::create_dir(&drive).unwrap();
    app.cache
        .keeper()
        .stand_in_at([(drive.clone(), "0011-22".to_owned())]);
    let picture = drive.join("logo l'été.png");
    std::fs::write(&picture, half_clear(40, 20)).unwrap();
    let result = convert(&app, &[&picture], "jpeg", &[]).unwrap();
    assert!(result.error.is_none(), "{:?}", result.error);
    assert!(
        image::open(drive.join("logo l'été.jpg")).is_ok(),
        "a JPEG beside it"
    );
    assert!(
        !app.cache.namespace("convert").folder("work").exists(),
        "nothing of it in the cache"
    );
    assert_eq!(names_in(&drive), ["logo l'été.jpg", "logo l'été.png"]);
}

/// What a run cut short left of a copy being made, in the clear, goes as
/// the next one is made, in Skwir's cache and on a confidential volume
/// alike; a folder of the user's so named does not. On Linux, where a
/// volume is known to be this machine's alone (`fs::volume::only_here`):
/// elsewhere what a crash left stays (`docs/PORTING.md`).
#[cfg(target_os = "linux")]
#[test]
fn what_a_copy_cut_short_left_is_removed() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    let (dir, drive) = (tmp.path().join("files"), tmp.path().join("it's a drive"));
    let work = app.cache.namespace("convert").folder("work");
    for folder in [&dir, &drive, &work] {
        std::fs::create_dir_all(folder).unwrap();
    }
    app.cache
        .keeper()
        .stand_in_at([(drive.clone(), "0011-22".to_owned())]);
    for (files, made_in) in [(&dir, &work), (&drive, &drive)] {
        let left = made_in.join(".skwir-copy-a1b2c3");
        std::fs::create_dir_all(left.join("copy")).unwrap();
        std::fs::write(left.join("lock"), "").unwrap();
        std::fs::write(left.join("copy/copy.png"), "half a picture").unwrap();
        let users = made_in.join(".skwir-copy-notes");
        std::fs::create_dir(&users).unwrap();
        let picture = files.join("logo l'été.png");
        std::fs::write(&picture, half_clear(8, 8)).unwrap();
        let result = convert(&app, &[&picture], "jpeg", &[]).unwrap();
        assert!(result.error.is_none(), "{:?}", result.error);
        assert!(!left.exists(), "left in {}", made_in.display());
        assert!(users.is_dir());
        let staged = names_in(made_in)
            .into_iter()
            .filter(|name| name.starts_with(".skwir-copy-"))
            .count();
        assert_eq!(staged, 1, "nothing of its own stays");
    }
}

/// The names in `dir`, sorted.
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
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
    // A camera's raw file descends from TIFF in the type database: it is
    // made one where ImageMagick reads it, never "already a TIFF file".
    let raw = dir.join("IMG_0001.CR2");
    std::fs::write(&raw, b"II*\0\x10\0\0\0CR\x02\0").unwrap();
    if let Err(error) = convert(&app, &[&raw], "tiff", &[]) {
        let said = skwir_core::words::Words::of_error(error).english();
        assert!(!said.contains("already"), "{said}");
    }
    assert_eq!(
        refused(&[&png, &text], "webp"),
        "Skwir does not convert “notes.txt”"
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

/// An office document is converted by `LibreOffice` where it is installed
/// and runs isolated (Linux): to its family's format and to a PDF, and
/// refused, named, to another family's. Skipped, said, where it is not.
#[cfg(target_os = "linux")]
#[test]
fn an_office_document_is_converted_by_libreoffice() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    if skwir_platform::preview::office().is_none() {
        eprintln!("skipped: no LibreOffice, or no sandbox to run it in");
        return;
    }
    let dir = tmp.path().join("files");
    std::fs::create_dir(&dir).unwrap();
    let letter = dir.join("letter d'été.fodt");
    std::fs::write(
        &letter,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.2" office:mimetype="application/vnd.oasis.opendocument.text"><office:body><office:text><text:p>Synthetic letter</text:p></office:text></office:body></office:document>"#,
    )
    .unwrap();
    for (to, ending, starts) in [("docx", "docx", &b"PK"[..]), ("pdf", "pdf", b"%PDF-")] {
        let result = convert(&app, &[&letter], to, &[]).unwrap();
        assert!(result.error.is_none(), "{to}: {:?}", result.error);
        let made = std::fs::read(dir.join(format!("letter d'été.{ending}"))).unwrap();
        assert!(made.starts_with(starts), "{to}");
    }
    let refused = convert(&app, &[&letter], "xlsx", &[]).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "“letter d'été.fodt” cannot be converted to XLSX"
    );
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().count(),
        3,
        "the letter, its DOCX and its PDF"
    );
}

/// Markup is converted by Pandoc where it is installed: to a word
/// processor's document and a page holding its pictures, and to a PDF
/// where `LibreOffice` is too. Skipped, said, where it is not.
#[cfg(target_os = "linux")]
#[test]
fn markup_is_converted_by_pandoc() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    if skwir_platform::pandoc::Pandoc::find().is_none() {
        eprintln!("skipped: no Pandoc here");
        return;
    }
    let dir = tmp.path().join("files");
    std::fs::create_dir(&dir).unwrap();
    let notes = dir.join("notes [draft] été.md");
    std::fs::write(&notes, "# Synthetic notes\n\nSome *words*.\n").unwrap();
    let mut made = vec![
        ("odt", "odt", &b"PK"[..]),
        ("html", "html", b"<!DOCTYPE html>"),
        ("epub", "epub", b"PK"),
    ];
    if skwir_platform::preview::office().is_some() {
        made.push(("pdf", "pdf", b"%PDF-"));
    } else {
        eprintln!("not tried: a PDF, without LibreOffice");
    }
    for (to, ending, starts) in made {
        let result = convert(&app, &[&notes], to, &[]).unwrap();
        assert!(result.error.is_none(), "{to}: {:?}", result.error);
        let copy = std::fs::read(dir.join(format!("notes [draft] été.{ending}"))).unwrap();
        assert!(
            copy.starts_with(starts),
            "{to}: {:?}",
            &copy[..copy.len().min(40)]
        );
    }
    let page = std::fs::read_to_string(dir.join("notes [draft] été.html")).unwrap();
    assert!(page.contains("<em>words</em>"), "{page}");
    let refused = convert(&app, &[&notes], "png", &[]).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "“notes [draft] été.md” cannot be converted to PNG"
    );
}

/// A PDF of `pages` blank pages of 72 by 144 points, written by hand.
#[cfg(target_os = "linux")]
fn blank_pdf(pages: usize) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {pages} >>",
            (0..pages)
                .map(|page| format!("{} 0 R", page + 3))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    ];
    for _ in 0..pages {
        objects.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 72 144] >>".to_owned());
    }
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(pdf.len());
        pdf.extend(format!("{number} 0 obj\n{object}\nendobj\n").bytes());
    }
    let xref = pdf.len();
    pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        pdf.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    pdf.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    pdf
}

/// A PDF's pages are drawn by Poppler into a folder beside it, a picture
/// a page, named in order; a `DjVu`'s by `DjVuLibre`, and into one PDF.
/// Skipped, said, where the programs are not installed.
#[cfg(target_os = "linux")]
#[test]
fn a_paged_document_s_pages_become_pictures_in_a_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    let dir = tmp.path().join("files");
    std::fs::create_dir(&dir).unwrap();
    if skwir_platform::process::required("pdftoppm").is_ok() {
        let report = dir.join("report [v2] été.pdf");
        std::fs::write(&report, blank_pdf(2)).unwrap();
        let result = convert(&app, &[&report], "png", &[]).unwrap();
        assert!(result.error.is_none(), "{:?}", result.error);
        let folder = dir.join("report [v2] été");
        let mut names: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["report [v2] été 1.png", "report [v2] été 2.png"]);
        let page = image::open(folder.join("report [v2] été 2.png")).unwrap();
        assert_eq!((page.width(), page.height()), (150, 300), "150 dpi");
        let refused = convert(&app, &[&report], "docx", &[]).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "“report [v2] été.pdf” cannot be converted to DOCX"
        );
    } else {
        eprintln!("skipped: a PDF's pages, without Poppler");
    }
    let (Ok(c44), Ok(_)) = (
        skwir_platform::process::required("c44"),
        skwir_platform::process::required("ddjvu"),
    ) else {
        eprintln!("skipped: a DjVu's pages, without DjVuLibre");
        return;
    };
    let ppm = tmp.path().join("scan.ppm");
    let mut bytes = b"P6\n40 30\n255\n".to_vec();
    bytes.extend(std::iter::repeat_n([200u8, 40, 40], 40 * 30).flatten());
    std::fs::write(&ppm, bytes).unwrap();
    let scan = dir.join("scan l'été.djvu");
    #[allow(clippy::disallowed_methods, reason = "a test's fixture")]
    let made = std::process::Command::new(c44)
        .arg(&ppm)
        .arg(&scan)
        .status()
        .unwrap();
    assert!(made.success());
    let result = convert(&app, &[&scan], "tiff", &[]).unwrap();
    assert!(result.error.is_none(), "{:?}", result.error);
    let page = image::open(dir.join("scan l'été/scan l'été 1.tiff")).unwrap();
    assert_eq!((page.width(), page.height()), (40, 30));
    let result = convert(&app, &[&scan], "pdf", &[]).unwrap();
    assert!(result.error.is_none(), "{:?}", result.error);
    assert!(
        std::fs::read(dir.join("scan l'été.pdf"))
            .unwrap()
            .starts_with(b"%PDF-")
    );
    let refused = convert(&app, &[&scan], "png", &[]).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "“scan l'été.djvu” cannot be converted to PNG"
    );
}

/// Sound and films are converted by ffmpeg where it is installed: a film's
/// streams copied where the format holds them, its sound alone to a
/// sound format, what is lost said (a second sound track). Skipped, said,
/// where it is not.
#[cfg(target_os = "linux")]
#[test]
fn sound_and_films_are_converted_by_ffmpeg() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    let Ok(ffmpeg) = skwir_platform::process::required("ffmpeg") else {
        eprintln!("skipped: no ffmpeg here");
        return;
    };
    let dir = tmp.path().join("files");
    std::fs::create_dir(&dir).unwrap();
    // A second of a film, H.264 with two sound tracks in Matroska.
    let film = dir.join("holiday [cut] été.mkv");
    #[allow(clippy::disallowed_methods, reason = "a test's fixture")]
    let made = std::process::Command::new(&ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=d=1:s=96x64:r=10",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=d=1:f=440",
            "-f",
            "lavfi",
            "-i",
            "sine=d=1:f=660",
        ])
        .args([
            "-map", "0", "-map", "1", "-map", "2", "-c:v", "libx264", "-c:a", "aac",
        ])
        .arg(&film)
        .status()
        .unwrap();
    assert!(made.success());
    let plan_of = |to: &str| {
        let Outcome::Plan(plan) = app
            .dispatch(
                &Invocation::new("convert.to")
                    .with("entries", named(&[&film]))
                    .with("to", to),
            )
            .unwrap()
        else {
            panic!("a plan");
        };
        let result = app.executor.execute_blocking(&plan, app.lifetime());
        assert!(result.error.is_none(), "{to}: {:?}", result.error);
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
        said
    };
    assert!(plan_of("mp4").is_empty());
    let mp4 = std::fs::read(dir.join("holiday [cut] été.mp4")).unwrap();
    assert_eq!(&mp4[4..8], b"ftyp", "an MP4");
    let said = plan_of("mp3");
    assert_eq!(
        said,
        ["“holiday [cut] été.mkv”: Only its first sound track was kept: the format keeps one."]
    );
    let mp3 = std::fs::read(dir.join("holiday [cut] été.mp3")).unwrap();
    assert!(mp3.starts_with(b"ID3") || mp3[0] == 0xff, "an MP3");
    // A film of odd sides, not H.264: encoded, its sides made even.
    let odd = dir.join("screen, odd.mkv");
    #[allow(clippy::disallowed_methods, reason = "a test's fixture")]
    let made = std::process::Command::new(&ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=d=1:s=97x65:r=10",
        ])
        .args(["-c:v", "ffv1"])
        .arg(&odd)
        .status()
        .unwrap();
    assert!(made.success());
    let done = convert(&app, &[&odd], "mp4", &[]).unwrap();
    assert!(done.error.is_none(), "{:?}", done.error);
    let mp4 = std::fs::read(dir.join("screen, odd.mp4")).unwrap();
    assert_eq!(&mp4[4..8], b"ftyp", "an MP4");
    let refused = convert(&app, &[&dir.join("holiday [cut] été.mp3")], "webm", &[]).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "“holiday [cut] été.mp3” cannot be converted to WebM"
    );
    let playlist = dir.join("list.m3u");
    std::fs::write(&playlist, "#EXTM3U\nholiday [cut] été.mp3\n").unwrap();
    assert!(
        convert(&app, &[&playlist], "mp3", &[]).is_err(),
        "no sound of its own"
    );
}

/// A fixture made by the ffmpeg at `ffmpeg` with `args`.
#[cfg(target_os = "linux")]
fn made_by(ffmpeg: &Path, args: &[&str], at: &Path) {
    #[allow(clippy::disallowed_methods, reason = "a test's fixture")]
    let made = std::process::Command::new(ffmpeg)
        .args(["-v", "error", "-nostdin", "-f", "lavfi", "-i"])
        .args(args)
        .arg(at)
        .status()
        .unwrap();
    assert!(made.success());
}

/// A film's and a sound's copy keep where they were taken, or leave it
/// out as asked, whatever their format calls it, keeping the rest.
#[cfg(target_os = "linux")]
#[test]
fn where_a_film_was_taken_is_left_out_as_asked() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    let (Ok(ffmpeg), Ok(ffprobe)) = (
        skwir_platform::process::required("ffmpeg"),
        skwir_platform::process::required("ffprobe"),
    ) else {
        eprintln!("skipped: no ffmpeg here");
        return;
    };
    let dir = tmp.path().join("files");
    std::fs::create_dir(&dir).unwrap();
    let film = dir.join("a walk, l'été.mov");
    let place = "+48.8500+002.3500/";
    let (apple, phone) = (
        format!("com.apple.quicktime.location.ISO6709={place}"),
        format!("location={place}"),
    );
    made_by(
        &ffmpeg,
        &[
            "testsrc=d=1:s=96x64:r=10",
            "-f",
            "lavfi",
            "-i",
            "sine=d=1",
            "-c:v",
            "libx264",
            "-c:a",
            "aac",
            "-movflags",
            "use_metadata_tags",
            "-metadata",
            &apple,
            "-metadata",
            &phone,
            "-metadata",
            "title=A walk",
        ],
        &film,
    );
    // All its tags say, read back.
    let tags = |path: &Path| {
        #[allow(clippy::disallowed_methods, reason = "a test reading its result")]
        let said = std::process::Command::new(&ffprobe)
            .args(["-v", "error", "-of", "json"])
            .args(["-show_entries", "format_tags:stream_tags"])
            .arg(path)
            .output()
            .unwrap();
        String::from_utf8(said.stdout).unwrap()
    };
    assert!(tags(&film).contains(place), "{}", tags(&film));
    for to in ["mp4", "webm", "mp3", "m4a", "opus", "flac"] {
        let copy = dir.join(format!("a walk, l'été.{to}"));
        for keeps in [true, false] {
            let result = convert(&app, &[&film], to, &[("location", keeps.into())]).unwrap();
            assert!(result.error.is_none(), "{to}: {:?}", result.error);
            let said = tags(&copy);
            assert_eq!(said.contains("48.85"), keeps, "{to}: {said}");
            assert!(said.contains("A walk"), "{to} keeps its title: {said}");
            std::fs::remove_file(&copy).unwrap();
        }
    }
}

/// A film's conversion cancelled leaves nothing of it where it was made,
/// the program making it stopped before its folder goes.
#[cfg(target_os = "linux")]
#[test]
fn a_film_s_conversion_cancelled_leaves_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    let Ok(ffmpeg) = skwir_platform::process::required("ffmpeg") else {
        eprintln!("skipped: no ffmpeg here");
        return;
    };
    let drive = tmp.path().join("it's a drive");
    std::fs::create_dir(&drive).unwrap();
    app.cache
        .keeper()
        .stand_in_at([(drive.clone(), "0011-22".to_owned())]);
    let film = drive.join("long.mkv");
    // Half a minute that takes far longer to encode in VP9.
    made_by(
        &ffmpeg,
        &["testsrc2=d=30:s=1280x720:r=30", "-c:v", "mpeg4"],
        &film,
    );
    let Outcome::Plan(plan) = app
        .dispatch(
            &Invocation::new("convert.to")
                .with("entries", named(&[&film]))
                .with("to", "webm"),
        )
        .unwrap()
    else {
        panic!("a plan");
    };
    let until = |what: &str, done: &dyn Fn() -> bool| {
        let end = Instant::now() + Duration::from_secs(30);
        while !done() {
            assert!(Instant::now() < end, "{what}: {:?}", names_in(&drive));
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let cancel = app.lifetime().child();
    app.executor.execute(plan, cancel.clone());
    until("it is being made there", &|| {
        names_in(&drive).iter().any(|name| {
            name.starts_with(".skwir-copy-") && drive.join(name).join("copy/copy.webm").exists()
        })
    });
    cancel.cancel();
    until("nothing of it stays", &|| names_in(&drive) == ["long.mkv"]);
    // Nor comes back from a program running still.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(names_in(&drive), ["long.mkv"]);
}

/// A picture becomes AVIF or JPEG XL through `ImageMagick` where its build
/// writes them, from Skwir's own PNG, its size kept. Skipped, said, where
/// it does not.
#[cfg(target_os = "linux")]
#[test]
fn a_picture_is_written_as_avif_and_jpeg_xl_through_imagemagick() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(app) = app(tmp.path()) else { return };
    let (Some(magick), Ok(identify)) = (
        skwir_platform::magick::Magick::find(),
        skwir_platform::process::required("magick"),
    ) else {
        eprintln!("skipped: ImageMagick does not run isolated here");
        return;
    };
    let dir = tmp.path().join("files");
    std::fs::create_dir(&dir).unwrap();
    let picture = dir.join("sky l'été.png");
    std::fs::write(&picture, half_clear(48, 32)).unwrap();
    for (to, name) in [("avif", "AVIF"), ("jxl", "JXL")] {
        if !magick.writes(name) {
            eprintln!("not tried: {name}, which this ImageMagick does not write");
            continue;
        }
        let result = convert(&app, &[&picture], to, &[]).unwrap();
        assert!(result.error.is_none(), "{to}: {:?}", result.error);
        let copy = dir.join(format!("sky l'été.{to}"));
        #[allow(clippy::disallowed_methods, reason = "a test reading its result")]
        let said = std::process::Command::new(&identify)
            .args(["identify", "-format", "%m %w %h"])
            .arg(&copy)
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&said.stdout),
            format!("{name} 48 32")
        );
        // And back, by it too: the engine reads neither, though Skwir
        // shows both.
        if magick.format(&format!("image/{to}"), None).is_none() {
            eprintln!("not tried: {name}, which this ImageMagick does not read");
            continue;
        }
        let back = dir.join(format!("back {to}.{to}"));
        std::fs::rename(&copy, &back).unwrap();
        let result = convert(&app, &[&back], "png", &[]).unwrap();
        assert!(result.error.is_none(), "{to} read: {:?}", result.error);
        let png = image::open(dir.join(format!("back {to}.png"))).unwrap();
        assert_eq!((png.width(), png.height()), (48, 32));
    }
}
