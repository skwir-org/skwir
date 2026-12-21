use std::os::unix::fs::PermissionsExt;

use super::*;

/// What a test's tarball holds: a path below the top folder, and a folder
/// (`None`), a link (`Some(Err(target))`) or a file and its mode.
type Item<'a> = (
    &'a str,
    Option<std::result::Result<(u32, Vec<u8>), &'a str>>,
);

fn tar_gz(top: &str, items: &[Item]) -> Vec<u8> {
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    let mut put = |path: &str, kind: tar::EntryType, mode: u32, data: &[u8], link: Option<&str>| {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(kind);
        header.set_mode(mode);
        header.set_size(data.len() as u64);
        header.set_mtime(0);
        if let Some(link) = link {
            header.set_link_name(link).unwrap();
        }
        header.set_cksum();
        builder.append_data(&mut header, path, data).unwrap();
    };
    put(
        &format!("{top}/"),
        tar::EntryType::Directory,
        0o755,
        &[],
        None,
    );
    for (path, item) in items {
        let path = format!("{top}/{path}");
        match item {
            None => put(&path, tar::EntryType::Directory, 0o755, &[], None),
            Some(Err(target)) => put(&path, tar::EntryType::Symlink, 0o777, &[], Some(target)),
            Some(Ok((mode, data))) => put(&path, tar::EntryType::Regular, *mode, data, None),
        }
    }
    builder.into_inner().unwrap().finish().unwrap()
}

fn tree(top: &str, items: &[Item]) -> Tree {
    Tree::read_tar(flate2::read::GzDecoder::new(Cursor::new(tar_gz(
        top, items,
    ))))
    .unwrap()
}

/// Bytes that compress poorly, so that a patch of a few changed is
/// smaller than the file whole.
fn noise(len: usize, mut seed: u64) -> Vec<u8> {
    (0..len)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed.to_le_bytes()[0]
        })
        .collect()
}

// The items' shape: a folder is `None`, a file or a link `Some`.
#[allow(clippy::unnecessary_wraps)]
fn file(mode: u32, data: &[u8]) -> Option<std::result::Result<(u32, Vec<u8>), &'static str>> {
    Some(Ok((mode, data.to_vec())))
}

fn releases() -> (Tree, Tree) {
    let program = noise(300_000, 7);
    let mut program_after = program.clone();
    program_after[1000..1010].copy_from_slice(b"0123456789");
    program_after.extend_from_slice(b"a few more bytes");
    let old = tree(
        "skwir-0.9.3-linux-x86_64",
        &[
            ("skwir", Some(Err("usr/bin/skwir"))),
            ("usr", None),
            ("usr/bin", None),
            ("usr/bin/skwir", file(0o755, &program)),
            ("usr/lib", None),
            ("usr/lib/libsame.so.1", file(0o644, b"the same library")),
            ("usr/lib/libold.so.1", file(0o644, b"a library left out")),
            ("usr/lib/libmoved.so.1", file(0o644, b"a library renamed")),
            ("usr/share", None),
            ("usr/share/skwir", None),
            ("usr/share/skwir/channel", file(0o644, b"tarball\n")),
        ],
    );
    let new = tree(
        "skwir-0.9.4-linux-x86_64",
        &[
            ("skwir", Some(Err("usr/bin/skwir"))),
            ("skw", Some(Err("usr/bin/skwir"))),
            ("usr", None),
            ("usr/bin", None),
            ("usr/bin/skwir", file(0o755, &program_after)),
            ("usr/lib", None),
            ("usr/lib/libsame.so.1", file(0o644, b"the same library")),
            ("usr/lib/libmoved.so.2", file(0o644, b"a library renamed")),
            ("usr/lib/libnew.so.1", file(0o755, b"a library new")),
            ("usr/share", None),
            ("usr/share/skwir", None),
            ("usr/share/skwir/channel", file(0o644, b"tarball\n")),
        ],
    );
    (old, new)
}

fn source<'a>(set: &'a Set, path: &str) -> &'a Source {
    set.doc
        .entries
        .iter()
        .find_map(|entry| match entry {
            Entry::File {
                path: p, source, ..
            } if p == path => Some(source),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{path}: no file"))
}

#[test]
fn a_set_makes_the_new_release_of_the_old_one() {
    let (old, new) = releases();
    assert_eq!(
        (old.version.as_str(), new.version.as_str()),
        ("0.9.3", "0.9.4")
    );
    let set = make_set(&old, &new).unwrap();
    assert_eq!(
        set.file_name(),
        "skwir-0.9.3-to-0.9.4-linux-x86_64.patch.tar"
    );
    assert_eq!(apply_set(&old, &set.bytes).unwrap(), new);

    assert!(
        matches!(source(&set, "usr/bin/skwir"), Source::Patch { from, .. } if from == "usr/bin/skwir")
    );
    assert!(matches!(
        source(&set, "usr/lib/libsame.so.1"),
        Source::Same { .. }
    ));
    assert!(
        matches!(source(&set, "usr/lib/libmoved.so.2"), Source::Same { from, .. } if from == "usr/lib/libmoved.so.1"),
        "a file renamed is taken where it was"
    );
    assert!(matches!(
        source(&set, "usr/lib/libnew.so.1"),
        Source::Whole { .. }
    ));
    assert!(
        matches!(
            source(&set, "usr/share/skwir/channel"),
            Source::Whole { .. }
        ),
        "an installer may have removed it"
    );
    let paths: Vec<&str> = set
        .doc
        .entries
        .iter()
        .map(|entry| match entry {
            Entry::Dir { path, .. } | Entry::Link { path, .. } | Entry::File { path, .. } => {
                path.as_str()
            }
        })
        .collect();
    assert!(
        !paths.contains(&"usr/lib/libold.so.1"),
        "what the release left out is not made"
    );
    let mut sorted = paths.clone();
    sorted.sort_unstable();
    assert_eq!(paths, sorted, "a folder before what it holds");
    let patch_size = set.bytes.len();
    assert!(
        patch_size < 20_000,
        "a few bytes changed make a small set: {patch_size}"
    );
}

#[test]
fn a_set_applies_to_a_folder_an_installer_changed_as_one_may() {
    let (old, new) = releases();
    let set = make_set(&old, &new).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().join("installed");
    write_tree(&old, &installed).unwrap();
    // As Mandara's updater does (ADR-142): no channel in its copy.
    std::fs::remove_file(installed.join("usr/share/skwir/channel")).unwrap();
    assert_eq!(apply_set(&Folder(&installed), &set.bytes).unwrap(), new);

    // Written, the folder made is the new release's.
    let made = dir.path().join("made");
    write_tree(&apply_set(&Folder(&installed), &set.bytes).unwrap(), &made).unwrap();
    assert_eq!(
        std::fs::read_link(made.join("skw")).unwrap(),
        Path::new("usr/bin/skwir")
    );
    let permissions = std::fs::metadata(made.join("usr/lib/libnew.so.1"))
        .unwrap()
        .permissions();
    assert_eq!(permissions.mode() & 0o777, 0o755);

    // A file of the copy that is not the release's: the set is refused,
    // and the installer downloads the tarball.
    std::fs::write(installed.join("usr/lib/libsame.so.1"), b"changed here").unwrap();
    let refused = apply_set(&Folder(&installed), &set.bytes).unwrap_err();
    assert!(refused.to_string().contains("another file"), "{refused}");
    std::fs::remove_file(installed.join("usr/bin/skwir")).unwrap();
    assert!(
        apply_set(&Folder(&installed), &set.bytes).is_err(),
        "a file gone"
    );
}

#[test]
fn a_set_changed_on_its_way_is_refused() {
    let (old, new) = releases();
    let set = make_set(&old, &new).unwrap();
    // Every byte of a whole file's member flipped in turn, its frame
    // included: a refusal, never another folder.
    let mut members = tar::Archive::new(Cursor::new(&set.bytes));
    let start = members
        .entries_with_seek()
        .unwrap()
        .map(Result::unwrap)
        .find(|member| {
            member
                .path()
                .unwrap()
                .extension()
                .is_some_and(|e| e == "zst")
        })
        .map(|member| member.raw_file_position())
        .unwrap();
    for at in start..start + 16 {
        let mut changed = set.bytes.clone();
        changed[usize::try_from(at).unwrap()] ^= 0x55;
        if let Ok(made) = apply_set(&old, &changed) {
            assert_eq!(made, new, "byte {at}");
        }
    }
}

#[test]
fn what_no_release_holds_is_refused() {
    let two_tops = {
        let mut builder = tar::Builder::new(Vec::new());
        for path in ["skwir-0.9.4-linux-x86_64/a", "other/b"] {
            let mut header = tar::Header::new_gnu();
            header.set_size(1);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, path, &b"x"[..]).unwrap();
        }
        builder.into_inner().unwrap()
    };
    assert!(Tree::read_tar(Cursor::new(two_tops)).is_err());
    let hard_link = {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Link);
        header.set_size(0);
        header.set_link_name("a").unwrap();
        header.set_cksum();
        builder
            .append_data(&mut header, "skwir-0.9.4-linux-x86_64/b", &[][..])
            .unwrap();
        builder.into_inner().unwrap()
    };
    assert!(Tree::read_tar(Cursor::new(hard_link)).is_err());
    let unnamed = tar_gz("skwir-linux-x86_64", &[("a", file(0o644, b"x"))]);
    assert!(Tree::read_tar(flate2::read::GzDecoder::new(Cursor::new(unnamed))).is_err());
}

#[test]
fn a_release_writes_its_sets_and_update_json() {
    let dir = tempfile::tempdir().unwrap();
    let (old_items, new_items) = {
        let program = noise(50_000, 3);
        let mut after = program.clone();
        after[10] = !after[10];
        (program, after)
    };
    let write = |name: &str, bytes: &[u8]| {
        let path = dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let release = |version: &str, program: &[u8]| {
        tar_gz(
            &format!("skwir-{version}-{TARGET}"),
            &[
                ("usr", None),
                ("usr/bin", None),
                ("usr/bin/skwir", file(0o755, program)),
            ],
        )
    };
    let older = write(
        "skwir-0.9.2-linux-x86_64.tar.gz",
        &release("0.9.2", &old_items),
    );
    let old = write(
        "skwir-0.9.3-linux-x86_64.tar.gz",
        &release("0.9.3", &old_items),
    );
    let new = write(
        "skwir-0.9.4-linux-x86_64.tar.gz",
        &release("0.9.4", &new_items),
    );
    let zst = write("skwir-0.9.4-linux-x86_64.tar.zst", b"smaller");
    let out = dir.path().join("out");
    std::fs::create_dir(&out).unwrap();

    let manifest = super::release(&new, &[&new, &zst], &[&old, &older], &out).unwrap();
    let json: Manifest =
        serde_json::from_slice(&std::fs::read(out.join("update.json")).unwrap()).unwrap();
    assert_eq!(json, manifest);
    assert_eq!(
        (json.schema, json.name.as_str(), json.version.as_str()),
        (1, "skwir", "0.9.4")
    );
    let target = &json.targets[TARGET];
    assert_eq!(target.archive.file, "skwir-0.9.4-linux-x86_64.tar.gz");
    assert_eq!(
        target.archives[0].file, "skwir-0.9.4-linux-x86_64.tar.zst",
        "the smallest first"
    );
    assert_eq!(target.binary.sha256, hex(&sha256(&new_items)));
    let froms: Vec<&str> = target.patches.iter().map(|p| p.from.as_str()).collect();
    assert_eq!(froms, ["0.9.3", "0.9.2"]);
    for patch in &target.patches {
        assert_eq!(patch.kind, "tree");
        assert_eq!(patch.from_sha256, hex(&sha256(&old_items)));
        let bytes = std::fs::read(out.join(&patch.file)).unwrap();
        assert_eq!(
            (patch.sha256.clone(), patch.size),
            (hex(&sha256(&bytes)), bytes.len() as u64)
        );
    }
    // A release made again into the same folder writes over nothing.
    assert!(super::release(&new, &[&new], &[&old], &out).is_err());
    // Nor is a release patched from itself.
    let again = dir.path().join("again");
    std::fs::create_dir(&again).unwrap();
    assert!(super::release(&new, &[&new], &[&new], &again).is_err());
}

/// A set made by hand of `entries`, its one member `data/0.zst` the
/// byte `x` compressed.
fn set_of(entries: Vec<Entry>) -> Vec<u8> {
    let doc = SetDoc {
        schema: SCHEMA,
        name: "skwir".into(),
        target: TARGET.into(),
        from: "0.1.0".into(),
        to: "0.1.1".into(),
        entries,
    };
    let mut builder = tar::Builder::new(Vec::new());
    append(&mut builder, "set.json", &serde_json::to_vec(&doc).unwrap()).unwrap();
    append(&mut builder, "data/0.zst", &compress(b"x").unwrap()).unwrap();
    builder.into_inner().unwrap()
}

fn dir_entry(path: &str) -> Entry {
    Entry::Dir {
        path: path.into(),
        mode: "755".into(),
    }
}

fn link_entry(path: &str, target: &str) -> Entry {
    Entry::Link {
        path: path.into(),
        target: target.into(),
    }
}

fn whole_entry(path: &str) -> Entry {
    Entry::File {
        path: path.into(),
        mode: "644".into(),
        size: 1,
        sha256: hex(&sha256(b"x")),
        source: Source::Whole {
            data: "data/0.zst".into(),
        },
    }
}

/// A set naming a path out of the folder, a file below a link, a link
/// leading out of the folder (or able to, through another link), an old
/// file out of the folder, or a member twice, is refused, as an installer
/// would refuse it; a plain one applies.
#[test]
fn a_set_naming_what_is_out_of_the_folder_is_refused() {
    let (old, _) = releases();
    let refused = |entries: Vec<Entry>, why: &str| {
        let error = apply_set(&old, &set_of(entries)).expect_err("refused");
        assert!(format!("{error:#}").contains(why), "{error:#}");
    };
    let applied = apply_set(
        &old,
        &set_of(vec![
            dir_entry("usr"),
            whole_entry("usr/x"),
            link_entry("usr/l", "../usr/x"),
        ]),
    )
    .unwrap();
    assert_eq!(applied.nodes.len(), 3);
    refused(vec![whole_entry("../x")], "not a plain path");
    refused(vec![whole_entry("/etc/x")], "not a plain path");
    refused(
        vec![dir_entry("usr"), whole_entry("usr/./x")],
        "not a plain path",
    );
    refused(vec![whole_entry("usr/x")], "not below a folder");
    refused(
        vec![
            dir_entry("bin"),
            link_entry("usr", "bin"),
            whole_entry("usr/x"),
        ],
        "not below a folder",
    );
    refused(vec![link_entry("usr", "/home")], "leading out");
    refused(vec![link_entry("l", "../x")], "leading out");
    refused(
        vec![
            dir_entry("d"),
            link_entry("d/y", "../d"),
            link_entry("d/x", "y/../.."),
        ],
        "leading out",
    );
    let same_from = |from: &str| Entry::File {
        path: "x".into(),
        mode: "644".into(),
        size: 1,
        sha256: hex(&sha256(b"x")),
        source: Source::Same {
            from: from.into(),
            from_sha256: hex(&sha256(b"x")),
        },
    };
    refused(vec![same_from("/etc/passwd")], "not a plain path");
    refused(vec![same_from("../x")], "not a plain path");
    let mut twice = tar::Builder::new(Vec::new());
    let doc = serde_json::to_vec(&SetDoc {
        schema: SCHEMA,
        name: "skwir".into(),
        target: TARGET.into(),
        from: "0.1.0".into(),
        to: "0.1.1".into(),
        entries: Vec::new(),
    })
    .unwrap();
    append(&mut twice, "set.json", &doc).unwrap();
    append(&mut twice, "set.json", &doc).unwrap();
    let error = apply_set(&old, &twice.into_inner().unwrap()).expect_err("refused");
    assert!(
        format!("{error:#}").contains("twice in the set"),
        "{error:#}"
    );
}

/// An old file is read from the folder only through folders: one reached
/// through a link of the folder's is not held.
#[test]
fn a_folder_is_read_through_no_link() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("real")).unwrap();
    std::fs::write(root.path().join("real/f"), b"x").unwrap();
    std::os::unix::fs::symlink("real", root.path().join("usr")).unwrap();
    let folder = Folder(root.path());
    assert_eq!(folder.file("real/f").unwrap().as_deref(), Some(&b"x"[..]));
    assert_eq!(folder.file("usr/f").unwrap(), None);
    assert!(folder.file("/etc/passwd").is_err());
}

/// A folder of 555 is written with what it holds, given its mode after;
/// a tree that cannot be written leaves no folder.
#[test]
fn a_read_only_folder_is_written_whole() {
    let root = tempfile::tempdir().unwrap();
    let mut tree = Tree::default();
    tree.nodes.insert("ro".into(), Node::Dir { mode: 0o555 });
    tree.nodes.insert(
        "ro/f".into(),
        Node::File {
            mode: 0o644,
            data: b"x".to_vec(),
        },
    );
    let out = root.path().join("new");
    write_tree(&tree, &out).unwrap();
    let mode = std::fs::metadata(out.join("ro"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o555);
    assert_eq!(std::fs::read(out.join("ro/f")).unwrap(), b"x");
    // Writable again, for the temporary folder to go.
    std::fs::set_permissions(out.join("ro"), std::fs::Permissions::from_mode(0o755)).unwrap();
    tree.nodes.insert(
        "l/f".into(),
        Node::File {
            mode: 0o644,
            data: b"x".to_vec(),
        },
    );
    let failed = root.path().join("failed");
    assert!(write_tree(&tree, &failed).is_err());
    assert!(!failed.exists(), "a folder partly written is removed");
}

/// arm64's tarball (ADR-171) is read for its platform, its sets are
/// named and said for it, and no set is made from another platform's.
#[test]
fn each_platform_has_its_own_sets() {
    let items = |data: &[u8]| {
        vec![
            ("usr", None),
            ("usr/bin", None),
            ("usr/bin/skwir", file(0o755, data)),
        ]
    };
    let old = tree("skwir-0.10.0-linux-aarch64", &items(b"before"));
    let new = tree("skwir-0.11.0-linux-aarch64", &items(b"after"));
    assert_eq!(
        (old.version.as_str(), old.target.as_str()),
        ("0.10.0", "linux-aarch64")
    );
    let set = make_set(&old, &new).unwrap();
    assert_eq!(
        set.file_name(),
        "skwir-0.10.0-to-0.11.0-linux-aarch64.patch.tar"
    );
    assert_eq!(set.doc.target, "linux-aarch64");
    assert_eq!(apply_set(&old, &set.bytes).unwrap(), new);
    let other = tree("skwir-0.10.0-linux-x86_64", &items(b"before"));
    assert!(make_set(&other, &new).is_err());
    let unknown = tar_gz("skwir-0.11.0-linux-riscv64", &[("a", file(0o644, b"x"))]);
    assert!(Tree::read_tar(flate2::read::GzDecoder::new(Cursor::new(unknown))).is_err());
}
