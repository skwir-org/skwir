use super::*;
use skwir_core::app::AppConfig;
use skwir_core::op::{EntryRef, Plan, Rename};
use skwir_core::words::Words;

fn home_tempdir() -> tempfile::TempDir {
    let base = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    tempfile::Builder::new()
        .prefix("xmp-")
        .tempdir_in(base)
        .unwrap()
}

fn app(tmp: &Path) -> Arc<App> {
    let app = App::new(AppConfig::ephemeral(tmp.join("state"))).unwrap();
    app.plugins.add(Arc::new(XmpPlugin), &app);
    app
}

fn run(app: &App, op: Box<dyn skwir_core::op::Operation>) -> Option<String> {
    let mut plan = Plan::new(Words::as_written("op"));
    plan.steps.push(op);
    app.executor
        .execute_blocking(&plan, app.lifetime())
        .error
        .map(|e| e.english())
}

const SIDECAR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/"
    xmlns:dc="http://purl.org/dc/elements/1.1/" xmp:Rating="2">
   <dc:subject><rdf:Bag><rdf:li>trip</rdf:li></rdf:Bag></dc:subject>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#;

#[test]
fn a_sidecar_is_read_updated_and_undone_and_created_only_when_asked() {
    let tmp = home_tempdir();
    let dir = tmp.path().join("photos");
    std::fs::create_dir(&dir).unwrap();
    let (a, b) = (dir.join("it's a.jpg"), dir.join("b.jpg"));
    std::fs::write(&a, b"x").unwrap();
    std::fs::write(&b, b"x").unwrap();
    std::fs::write(dir.join("it's a.jpg.xmp"), SIDECAR).unwrap();
    let app = app(tmp.path());
    let read = |p: &Path| app.notes.read_path(p, &app.notes.policy());
    assert_eq!(read(&a).tag_names(), ["trip"]);
    assert_eq!(read(&a).rating, Some(4));

    let edit = app
        .notes
        .edit(EntryRef::from_path(&a).unwrap())
        .tags(vec!["trip".into(), "Alps".into()])
        .rating(Some(9));
    assert_eq!(run(&app, Box::new(edit)), None);
    let written = std::fs::read_to_string(dir.join("it's a.jpg.xmp")).unwrap();
    assert!(written.contains("<rdf:li>Alps</rdf:li>") && written.contains(r#"xmp:Rating="5""#));
    assert_eq!(read(&a).tag_names(), ["trip", "Alps"]);
    app.executor.undo_blocking(app.lifetime()).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("it's a.jpg.xmp")).unwrap(),
        SIDECAR
    );

    // Without a sidecar and with the store set to update only: nothing
    // to keep the notes in, and the edit says so.
    let edit = app
        .notes
        .edit(EntryRef::from_path(&b).unwrap())
        .tags(vec!["x".into()]);
    assert!(run(&app, Box::new(edit)).is_some());
    app.settings
        .set("notes.xmp.write", toml::Value::String("create".into()));
    app.apply_notes_settings();
    let edit = app
        .notes
        .edit(EntryRef::from_path(&b).unwrap())
        .tags(vec!["x".into()]);
    assert_eq!(run(&app, Box::new(edit)), None);
    assert_eq!(read(&b).tag_names(), ["x"]);
    assert!(dir.join("b.jpg.xmp").exists());
}

#[test]
fn a_sidecar_follows_its_file_adobes_only_while_its_stem_is_the_files_alone() {
    let tmp = home_tempdir();
    let dir = tmp.path().join("photos");
    std::fs::create_dir(&dir).unwrap();
    for name in [
        "a.jpg",
        "a.jpg.xmp",
        "b.CR3",
        "b.xmp",
        "c.CR3",
        "c.JPG",
        "c.xmp",
    ] {
        std::fs::write(dir.join(name), SIDECAR).unwrap();
    }
    let app = app(tmp.path());
    let rename = |from: &str, to: &str| {
        run(
            &app,
            Box::new(Rename {
                entry: EntryRef::from_path(dir.join(from)).unwrap(),
                new_name: to.into(),
            }),
        )
    };
    assert_eq!(rename("a.jpg", "it's a.jpg"), None);
    assert!(dir.join("it's a.jpg.xmp").exists() && !dir.join("a.jpg.xmp").exists());
    assert_eq!(rename("b.CR3", "d.CR3"), None);
    assert!(
        dir.join("d.xmp").exists(),
        "Adobe's name, its stem the raw's alone"
    );
    assert_eq!(rename("c.CR3", "e.CR3"), None);
    assert!(dir.join("c.xmp").exists(), "c.JPG still claims it");
    // The listing's rule: only `x.jpg.xmp` names its file.
    assert_eq!(
        XmpCompanion::default()
            .owner(OsStr::new("a.jpg.xmp"))
            .as_deref(),
        Some(OsStr::new("a.jpg"))
    );
    assert_eq!(XmpCompanion::default().owner(OsStr::new("a.xmp")), None);
    assert_eq!(XmpCompanion::default().owner(OsStr::new("a.jpg")), None);
}

#[test]
fn xmp_inside_a_file_is_read_for_details() {
    let tmp = home_tempdir();
    let f = tmp.path().join("it's in.jpg");
    let mut bytes = b"\xff\xd8\xff\xe1\x00\x10http://ns.adobe.com/xap/1.0/\0".to_vec();
    bytes.extend(SIDECAR.as_bytes());
    std::fs::write(&f, bytes).unwrap();
    assert!(Embedded.accepts("xmp.embedded", OsStr::new("it's in.JPG")));
    assert!(!Embedded.accepts("xmp.embedded", OsStr::new("notes.txt")));
    let value = Embedded
        .read("xmp.embedded", &f, &CancelToken::new())
        .unwrap()
        .unwrap();
    let said = Embedded
        .said("xmp.embedded", &value)
        .map(|said| said.english());
    assert_eq!(said.as_deref(), Some("Keywords trip · 2 stars"));
    let shown = Shown {
        keywords: vec!["a".into(), "b".into()],
        rating: None,
        comment: Some("the description".into()),
    };
    let kept = Shown::of(&shown.to_value());
    assert_eq!(kept.as_ref(), Some(&shown), "kept as data");
    assert_eq!(
        summary(&shown).map(|said| said.english()).as_deref(),
        Some("Keywords a and b · “the description”")
    );
}

/// A name whose fourth byte from the end falls inside a character: the
/// batch of a folder holding one read without a panic.
#[test]
fn names_with_accents_are_read_as_names() {
    let tmp = home_tempdir();
    let dir = tmp.path().join("Crème brûlée");
    std::fs::create_dir(&dir).unwrap();
    // `abcèdef`: 8 bytes, the fourth from the end inside `è`.
    let names = ["abcèdef", "Crème brûlée.jpg", "è.jpg.xmp", "Été.XMP", "ab"];
    for name in names {
        std::fs::write(dir.join(name), SIDECAR).unwrap();
    }
    std::fs::write(dir.join("è.jpg"), b"x").unwrap();
    let store = XmpStore::default();
    let paths: Vec<PathBuf> = names
        .iter()
        .chain(["è.jpg"].iter())
        .map(|n| dir.join(n))
        .collect();
    let probes: Vec<Probe<'_>> = paths
        .iter()
        .map(|p| Probe {
            path: p,
            name: p.file_name().unwrap(),
            attributes: &[],
            folder: false,
        })
        .collect();
    let read = store.read(&dir, &probes, None);
    assert_eq!(
        read[5].as_ref().map(Notes::tag_names),
        Some(vec!["trip".to_owned()])
    );
    assert!(read[..5].iter().all(Option::is_none));
    assert!(is_sidecar(OsStr::new("Été.XMP")) && !is_sidecar(OsStr::new("abcèdef")));
    assert_eq!(
        XmpCompanion::default()
            .owner(OsStr::new("è.jpg.xmp"))
            .as_deref(),
        Some(OsStr::new("è.jpg"))
    );
    assert_eq!(XmpCompanion::default().owner(OsStr::new("abcèdef")), None);
}

/// A sidecar it cannot read as text (UTF-16, which XMP allows) is left
/// alone by an edit, the other stores kept: never written, nor kept for
/// an undo that could not read it either.
#[test]
fn a_sidecar_it_cannot_read_is_left_alone() {
    let tmp = home_tempdir();
    let dir = tmp.path().join("it's photos");
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("ü a.jpg");
    std::fs::write(&file, b"x").unwrap();
    let utf16: Vec<u8> = std::iter::once(0xfeff_u16)
        .chain(SIDECAR.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    std::fs::write(dir.join("ü a.jpg.xmp"), &utf16).unwrap();
    let store = XmpStore::default();
    let probe = Probe {
        path: &file,
        name: file.file_name().unwrap(),
        attributes: &[],
        folder: false,
    };
    assert!(store.keys(&probe, true).is_empty());
    let notes = Notes {
        tags: vec![Tag::named("trip")],
        ..Notes::default()
    };
    assert!(matches!(
        store.write(&probe, &notes, true),
        Ok(Wrote::NotHere)
    ));
    assert_eq!(std::fs::read(dir.join("ü a.jpg.xmp")).unwrap(), utf16);
}

/// Adobe's `x.xmp` is a file's only while no other file shares its stem,
/// told from the folder's stems read once while it is unchanged: a file
/// sharing the stem made since is seen.
#[test]
fn adobe_s_sidecar_is_a_file_s_while_its_stem_is_its_alone() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    std::fs::write(dir.join("it's a.raw"), b"").unwrap();
    std::fs::write(dir.join("it's a.xmp"), b"").unwrap();
    std::fs::write(dir.join("it's a.raw.xmp"), b"").unwrap();
    let rule = XmpCompanion::default();
    let raw = dir.join("it's a.raw");
    assert!(rule.follows(&raw, 1), "its stem is its alone");
    assert!(rule.claims(OsStr::new("it's a.xmp")) && rule.claims(OsStr::new("it's a.raw.xmp")));
    assert!(!rule.claims(OsStr::new("it's a.raw")));
    std::fs::write(dir.join("it's a.jpg"), b"").unwrap();
    // Asked anew: a rule trusts a folder's names a moment while its time
    // is unchanged, and a coarse clock (Windows', some 15 ms) gives the
    // picture the tick the folder was read in.
    let rule = XmpCompanion::default();
    assert!(!rule.follows(&raw, 1), "the picture shares its stem");
    assert!(rule.follows(&raw, 0), "`x.raw.xmp` says its file");
}
