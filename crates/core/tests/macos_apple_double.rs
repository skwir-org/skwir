//! A Mac's own `._` files (issue #19), and the ones another system left
//! on the Mac's own disk. On a volume that keeps no
//! attributes of its own (FAT here: a disk image `hdiutil` makes and
//! mounts, which needs no root, on GitHub's runners too), macOS keeps a
//! file's attributes in its `._x`, renamed and removed with it, and read
//! and written as the file's attributes. A copy there, a rename, a copy
//! back and a deletion leave that file to the system: Skwir moving it
//! after its file met it gone. macOS only; elsewhere nothing but Skwir
//! keeps a `._x` (`ops.rs`).
#![cfg(target_os = "macos")]
// Tests run from a console: no console window to keep away.
#![allow(clippy::disallowed_methods)]

mod common;

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

use common::*;
use skwir_core::op::{Copy, Delete, EntryRef, Operation, Plan, Rename};
use skwir_core::words::Words;

/// `._x` beside `x`, holding its attributes: the rule the tags plugin
/// registers for a Mac's `._` files.
struct Aside;

impl skwir_core::companions::Companion for Aside {
    fn id(&self) -> &'static str {
        "aside"
    }
    fn of(&self, name: &OsStr) -> Vec<PathBuf> {
        let mut aside = OsString::from("._");
        aside.push(name);
        vec![aside.into()]
    }
    fn owner(&self, name: &OsStr) -> Option<OsString> {
        let s = name.to_str()?.strip_prefix("._")?;
        (!s.is_empty()).then(|| s.into())
    }
    fn holds_attributes(&self) -> bool {
        true
    }
    /// What Skwir would take in from a `._x` it read itself: never asked
    /// of the system's own.
    fn attributes(&self, _: &Path) -> Option<Vec<(String, Vec<u8>)>> {
        Some(vec![(
            "user.read.beside".to_owned(),
            b"read twice".to_vec(),
        )])
    }
}

/// A FAT volume of its own, detached when dropped.
struct Fat {
    point: PathBuf,
}

impl Fat {
    fn new(dir: &Path) -> Fat {
        let image = dir.join("fat.dmg");
        let point = dir.join("fat");
        std::fs::create_dir(&point).unwrap();
        let made = Command::new("hdiutil")
            .args(["create", "-quiet", "-size", "16m", "-fs", "MS-DOS"])
            .args(["-volname", "SKWIRFAT"])
            .arg(&image)
            .status()
            .unwrap();
        assert!(made.success(), "hdiutil create");
        let attached = Command::new("hdiutil")
            .args(["attach", "-quiet", "-nobrowse", "-mountpoint"])
            .arg(&point)
            .arg(&image)
            .status()
            .unwrap();
        assert!(attached.success(), "hdiutil attach");
        Fat { point }
    }
}

impl Drop for Fat {
    fn drop(&mut self) {
        let _ = Command::new("hdiutil")
            .args(["detach", "-quiet", "-force"])
            .arg(&self.point)
            .status();
    }
}

fn run(app: &skwir_core::app::App, what: &'static str, step: Box<dyn Operation>) {
    let mut plan = Plan::new(Words::as_written(what));
    plan.steps.push(step);
    let r = app.executor.execute_blocking(&plan, app.lifetime());
    assert!(r.error.is_none(), "{what}: {:?}", r.error);
}

fn attribute(path: &Path, name: &str) -> Option<Vec<u8>> {
    skwir_core::fs::xattr::get(path, name).unwrap()
}

fn aside(path: &Path) -> PathBuf {
    let mut name = OsString::from("._");
    name.push(path.file_name().unwrap());
    path.with_file_name(name)
}

fn none_staged(dir: &Path) -> bool {
    std::fs::read_dir(dir).unwrap().all(|e| {
        !e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".skwir-copy-")
    })
}

#[test]
fn a_macs_own_attribute_files_are_left_to_it_on_fat() {
    let tmp = home_tempdir();
    let root = tmp.path();
    let fat = Fat::new(root);
    // What the test stands on: macOS keeps attributes there, in a `._`
    // beside their file, which goes with it, the volume keeping none of
    // its own; the Mac's own disk keeps its own.
    assert!(skwir_core::fs::xattr::kept_in(&fat.point));
    assert_eq!(skwir_core::fs::xattr::native_in(&fat.point), Some(false));
    assert_eq!(skwir_core::fs::xattr::native_in(root), Some(true));
    let probe = fat.point.join("probe");
    std::fs::write(&probe, b"").unwrap();
    skwir_core::fs::xattr::set(&probe, "org.skwir.probe", b"1").unwrap();
    assert!(aside(&probe).exists(), "the system's `._` beside its file");
    std::fs::remove_file(&probe).unwrap();
    assert!(!aside(&probe).exists(), "removed with its file");
    let app = app(root);
    app.companions.register("test", std::sync::Arc::new(Aside));

    // Copied onto the volume with its attributes: the system writes them
    // in a `._` beside the staged copy and moves it as the copy is placed.
    let src = root.join("it's a.png");
    std::fs::write(&src, b"not a picture").unwrap();
    skwir_core::fs::xattr::set(&src, "org.skwir.test", b"kept").unwrap();
    let into = fat.point.join("into");
    std::fs::create_dir(&into).unwrap();
    run(
        &app,
        "copy",
        Box::new(Copy {
            entry: EntryRef::from_path(&src).unwrap(),
            dest_dir: into.clone(),
            new_name: None,
            preserve_attributes: true,
        }),
    );
    let copy = into.join("it's a.png");
    assert_eq!(
        attribute(&copy, "org.skwir.test").as_deref(),
        Some(&b"kept"[..])
    );
    assert!(none_staged(&into), "the staging folder went");

    // Renamed there: its attributes go with it, the old `._` with them.
    run(
        &app,
        "rename",
        Box::new(Rename {
            entry: EntryRef::from_path(&copy).unwrap(),
            new_name: "b's.png".into(),
        }),
    );
    let renamed = into.join("b's.png");
    assert_eq!(
        attribute(&renamed, "org.skwir.test").as_deref(),
        Some(&b"kept"[..])
    );
    assert!(std::fs::symlink_metadata(&copy).is_err());
    assert!(std::fs::symlink_metadata(aside(&copy)).is_err());

    // Copied back, the file and its folder: the attributes come once,
    // through the system, and no `._` is copied as a file of its own.
    let back = root.join("back");
    std::fs::create_dir(&back).unwrap();
    for entry in [&renamed, &into] {
        run(
            &app,
            "copy back",
            Box::new(Copy {
                entry: EntryRef::from_path(entry).unwrap(),
                dest_dir: back.clone(),
                new_name: None,
                preserve_attributes: true,
            }),
        );
    }
    for copied in [back.join("b's.png"), back.join("into/b's.png")] {
        assert_eq!(
            attribute(&copied, "org.skwir.test").as_deref(),
            Some(&b"kept"[..])
        );
        assert_eq!(attribute(&copied, "user.read.beside"), None, "read twice");
        assert!(std::fs::symlink_metadata(aside(&copied)).is_err());
    }

    // Deleted there: its `._` goes with it.
    run(
        &app,
        "delete",
        Box::new(Delete {
            entry: EntryRef::from_path(&renamed).unwrap(),
        }),
    );
    assert!(std::fs::symlink_metadata(&renamed).is_err());
    assert!(std::fs::symlink_metadata(aside(&renamed)).is_err());
}

/// On the Mac's own disk, which keeps attributes of its own (APFS), a
/// `._x` is a file another system left (a folder unpacked from a tarball
/// made elsewhere): Skwir's, as on Linux. A copy of its folder takes its
/// attributes in rather than copying it, so a move to another volume
/// loses nothing; a rename carries it.
#[test]
fn a_stray_attribute_file_on_the_macs_own_disk_is_skwirs() {
    let tmp = home_tempdir();
    let root = tmp.path();
    assert_eq!(skwir_core::fs::xattr::native_in(root), Some(true));
    let app = app(root);
    app.companions.register("test", std::sync::Arc::new(Aside));
    let folder = root.join("unpacked");
    std::fs::create_dir(&folder).unwrap();
    let file = folder.join("it's a.jpg");
    std::fs::write(&file, b"not a picture").unwrap();
    std::fs::write(aside(&file), b"left by another system").unwrap();

    let into = root.join("into");
    std::fs::create_dir(&into).unwrap();
    run(
        &app,
        "copy",
        Box::new(Copy {
            entry: EntryRef::from_path(&folder).unwrap(),
            dest_dir: into.clone(),
            new_name: None,
            preserve_attributes: true,
        }),
    );
    let copy = into.join("unpacked").join("it's a.jpg");
    assert_eq!(
        attribute(&copy, "user.read.beside").as_deref(),
        Some(&b"read twice"[..]),
        "its `._` taken in"
    );
    assert!(
        std::fs::symlink_metadata(aside(&copy)).is_err(),
        "not copied as a file"
    );

    run(
        &app,
        "rename",
        Box::new(Rename {
            entry: EntryRef::from_path(&file).unwrap(),
            new_name: "b's.jpg".into(),
        }),
    );
    let renamed = folder.join("b's.jpg");
    assert!(aside(&renamed).exists(), "carried with its file");
    assert!(std::fs::symlink_metadata(aside(&file)).is_err());
}
