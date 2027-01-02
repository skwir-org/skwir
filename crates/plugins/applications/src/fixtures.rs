//! Applications made up for the tests: `AppImage`s and archives that hold
//! nothing of anyone's, and a stand-in for the program Flatpak is.

use std::io::Write as _;
use std::path::PathBuf;

/// The libarchive helper the readers run: `SKWIR_ARCHIVE_WORKER`, else
/// the one built into the target folder this test runs from (its binary
/// sits in `deps`). Without it a test says so and passes, unless
/// `SKWIR_REQUIRE_WORKERS` says the workers are built.
#[must_use]
pub fn archive_helper() -> bool {
    let worker = std::env::var_os("SKWIR_ARCHIVE_WORKER")
        .map(PathBuf::from)
        .or_else(|| {
            let exe = std::env::current_exe().ok()?;
            let built = exe.parent()?.parent()?.join(format!(
                "skwir-archive-worker{}",
                std::env::consts::EXE_SUFFIX
            ));
            built.is_file().then_some(built)
        });
    let Some(worker) = worker else {
        assert!(
            std::env::var_os("SKWIR_REQUIRE_WORKERS").is_none(),
            "skwir-archive-worker is not built"
        );
        eprintln!("skipped: skwir-archive-worker is not built");
        return false;
    };
    // nextest runs each test in a process of its own.
    // SAFETY: no other thread of this test process reads the environment.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("SKWIR_ARCHIVE_WORKER", &worker);
    }
    true
}

/// A picture of `side` pixels: its head is all that is read here, its
/// pixels a real decoder's.
pub fn png(side: u32) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
        out.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
        let mut crc = flate2::Crc::new();
        crc.update(&kind);
        crc.update(data);
        out.extend(kind);
        out.extend(data);
        out.extend(crc.sum().to_be_bytes());
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = Vec::new();
    head.extend(side.to_be_bytes());
    head.extend(side.to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, *b"IHDR", &head);
    let row: Vec<u8> = std::iter::once(0)
        .chain([0x2f, 0x9e, 0x78].repeat(side as usize))
        .collect();
    chunk(&mut out, *b"IDAT", &zlib(&row.repeat(side as usize)));
    chunk(&mut out, *b"IEND", &[]);
    out
}

fn zlib(bytes: &[u8]) -> Vec<u8> {
    let mut out = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    out.write_all(bytes).unwrap();
    out.finish().unwrap()
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    out.write_all(bytes).unwrap();
    out.finish().unwrap()
}

/// The start of a program for this computer: a header, no code.
pub fn elf() -> Vec<u8> {
    let mut head = vec![0u8; 64];
    head[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    let machine: u16 = if cfg!(target_arch = "aarch64") {
        183
    } else {
        62
    };
    head[16] = 2;
    head[18..20].copy_from_slice(&machine.to_le_bytes());
    // Its sections: one entry of no bytes, right after the header.
    head[40..48].copy_from_slice(&64u64.to_le_bytes());
    head
}

/// The desktop entry of an application named `name`.
pub fn entry(name: &str, version: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={name}\nName[ar]=حديقة\n\
         Exec=AppRun %U\nIcon=garden\nCategories=Graphics;\nX-AppImage-Version={version}\n"
    )
}

/// An AppImage: the header of a program, then an image with an entry, an
/// icon, and `.DirIcon`, a link to it.
pub fn appimage(name: &str, version: &str) -> Vec<u8> {
    appimage_with(entry(name, version))
}

/// As [`appimage`], with `entry` for its desktop entry.
pub fn appimage_with(entry: String) -> Vec<u8> {
    appimage_as("garden.desktop", entry)
}

/// As [`appimage_with`], its entry in a file called `file`.
pub fn appimage_as(file: &'static str, entry: String) -> Vec<u8> {
    let mut out = elf();
    out[8..11].copy_from_slice(b"AI\x02");
    out.extend(squashfs(vec![
        (".DirIcon", Node::Link("garden.png".to_owned())),
        (file, Node::File(entry.into_bytes())),
        ("garden.png", Node::File(png(64))),
    ]));
    out
}

/// An AppImage whose `AppStream` says it is `id`.
pub fn appimage_of(id: &str) -> Vec<u8> {
    let said = format!(
        "<?xml version=\"1.0\"?>\n<component type=\"desktop-application\">\n  <id>{id}</id>\n</component>"
    );
    let folder = |name, node| Node::Folder(vec![(name, node)]);
    let info = folder("garden.metainfo.xml", Node::File(said.into_bytes()));
    let mut out = elf();
    out[8..11].copy_from_slice(b"AI\x02");
    out.extend(squashfs(vec![
        (
            "garden.desktop",
            Node::File(entry("Garden", "1").into_bytes()),
        ),
        ("usr", folder("share", folder("metainfo", info))),
    ]));
    out
}

/// An AppImage whose top holds itself (`a`), and an icon that is a link
/// through it as long as a link may be, to another.
pub fn endless() -> Vec<u8> {
    let long = |end: &str| format!("{}{end}", "a/".repeat(1250));
    let mut out = elf();
    out[8..11].copy_from_slice(b"AI\x02");
    // As many folders beside it as fit: each step lists them all.
    let mut names: Vec<(&'static str, Node)> = vec![
        (".DirIcon", Node::Link(long("b"))),
        ("a", Node::Top),
        ("b", Node::Link(long("c"))),
        ("c", Node::Link(long("b"))),
    ];
    names.extend((0..240).map(|n| {
        let name: &'static str = Box::leak(format!("d{n:0>240}").into_boxed_str());
        (name, Node::Top)
    }));
    out.extend(squashfs(names));
    out
}

enum Node {
    File(Vec<u8>),
    Link(String),
    Folder(Vec<(&'static str, Node)>),
    /// The image's top again.
    Top,
}

/// A SquashFS image squeezed with gzip: its files whole in blocks of their
/// own, no fragments, its tables of one block each. `names` in their
/// order.
fn squashfs(names: Vec<(&'static str, Node)>) -> Vec<u8> {
    const BLOCK: usize = 128 * 1024;
    struct Tables {
        data: Vec<u8>,
        inodes: Vec<u8>,
        listing: Vec<u8>,
        /// Where the listing names the top, not known until it is written.
        tops: Vec<usize>,
    }
    fn common(kind: u16) -> Vec<u8> {
        let mut node = kind.to_le_bytes().to_vec();
        node.extend(0o755u16.to_le_bytes());
        node.extend([0u8; 8]);
        node.extend(1u32.to_le_bytes());
        node
    }
    /// Write the folder of `names`: its inode's place.
    fn folder(out: &mut Tables, names: Vec<(&'static str, Node)>) -> u16 {
        let mut mine = u32::try_from(names.len() - 1)
            .unwrap()
            .to_le_bytes()
            .to_vec();
        mine.extend(0u32.to_le_bytes());
        mine.extend(1u32.to_le_bytes());
        let mut tops = Vec::new();
        for (name, node) in names {
            let mut at = u16::try_from(out.inodes.len()).unwrap();
            let kind: u16 = match node {
                Node::File(bytes) => {
                    let start = u32::try_from(out.data.len()).unwrap();
                    let mut sizes = Vec::new();
                    for block in bytes.chunks(BLOCK) {
                        let packed = zlib(block);
                        sizes.extend(u32::try_from(packed.len()).unwrap().to_le_bytes());
                        out.data.extend(packed);
                    }
                    out.inodes.extend(common(2));
                    out.inodes.extend(start.to_le_bytes());
                    out.inodes.extend(u32::MAX.to_le_bytes());
                    out.inodes.extend(0u32.to_le_bytes());
                    out.inodes
                        .extend(u32::try_from(bytes.len()).unwrap().to_le_bytes());
                    out.inodes.extend(sizes);
                    2
                }
                Node::Link(to) => {
                    out.inodes.extend(common(3));
                    out.inodes.extend(1u32.to_le_bytes());
                    out.inodes
                        .extend(u32::try_from(to.len()).unwrap().to_le_bytes());
                    out.inodes.extend(to.as_bytes());
                    3
                }
                Node::Folder(names) => {
                    at = folder(out, names);
                    1
                }
                Node::Top => {
                    tops.push(mine.len());
                    1
                }
            };
            mine.extend(at.to_le_bytes());
            mine.extend(0i16.to_le_bytes());
            mine.extend(kind.to_le_bytes());
            mine.extend(u16::try_from(name.len() - 1).unwrap().to_le_bytes());
            mine.extend(name.as_bytes());
        }
        let listed = out.listing.len();
        out.tops.extend(tops.into_iter().map(|top| listed + top));
        let at = u16::try_from(out.inodes.len()).unwrap();
        out.inodes.extend(common(1));
        out.inodes.extend(0u32.to_le_bytes());
        out.inodes.extend(2u32.to_le_bytes());
        out.inodes
            .extend(u16::try_from(mine.len() + 3).unwrap().to_le_bytes());
        out.inodes
            .extend(u16::try_from(listed).unwrap().to_le_bytes());
        out.inodes.extend(100u32.to_le_bytes());
        out.listing.extend(mine);
        at
    }
    let mut tables = Tables {
        data: vec![0u8; 96],
        inodes: Vec::new(),
        listing: Vec::new(),
        tops: Vec::new(),
    };
    let top = folder(&mut tables, names);
    let Tables {
        data: mut out,
        inodes,
        mut listing,
        tops,
    } = tables;
    for at in tops {
        listing[at..at + 2].copy_from_slice(&top.to_le_bytes());
    }
    let root = u64::from(top);
    // Of more than one block, each whole but the last.
    let metadata = |out: &mut Vec<u8>, bytes: &[u8]| {
        let at = out.len() as u64;
        for block in bytes.chunks(8192) {
            let packed = zlib(block);
            out.extend(u16::try_from(packed.len()).unwrap().to_le_bytes());
            out.extend(packed);
        }
        at
    };
    let inode_table = metadata(&mut out, &inodes);
    let folder_table = metadata(&mut out, &listing);
    let end = out.len() as u64;
    out[..4].copy_from_slice(b"hsqs");
    out[12..16].copy_from_slice(&u32::try_from(BLOCK).unwrap().to_le_bytes());
    out[20..22].copy_from_slice(&1u16.to_le_bytes());
    out[28..30].copy_from_slice(&4u16.to_le_bytes());
    out[32..40].copy_from_slice(&root.to_le_bytes());
    out[40..48].copy_from_slice(&end.to_le_bytes());
    out[64..72].copy_from_slice(&inode_table.to_le_bytes());
    out[72..80].copy_from_slice(&folder_table.to_le_bytes());
    out[80..88].copy_from_slice(&end.to_le_bytes());
    out
}

/// A tar of `files`, `(path, bytes, mode)`, squeezed with gzip.
pub fn tar_gz(files: &[(&str, &[u8], u32)]) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for (path, bytes, mode) in files {
        let mut head = tar::Header::new_ustar();
        head.set_size(bytes.len() as u64);
        head.set_mode(*mode);
        // Written as it is: a path that climbs out is one to refuse.
        head.as_mut_bytes()[..path.len()].copy_from_slice(path.as_bytes());
        head.set_cksum();
        tar.append(&head, *bytes).unwrap();
    }
    gzip(&tar.into_inner().unwrap())
}

/// A tar of one link `at` saying `to`, and a file through it.
pub fn tar_through_link(at: &str, to: &str) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    let mut head = tar::Header::new_ustar();
    head.set_entry_type(tar::EntryType::Symlink);
    head.set_size(0);
    tar.append_link(&mut head, at, to).unwrap();
    let mut head = tar::Header::new_ustar();
    head.set_size(64);
    head.set_mode(0o755);
    tar.append_data(&mut head, format!("{at}/garden"), elf().as_slice())
        .unwrap();
    gzip(&tar.into_inner().unwrap())
}

/// An archive of an application: a program, its entry, its icon, a
/// library.
pub fn application(program: &str, name: &str) -> Vec<u8> {
    let top = format!("{program}-1.0");
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName={name}\nExec=/opt/{program}/{program} %F\nIcon={program}\n"
    );
    tar_gz(&[
        (&format!("{top}/{program}"), &elf(), 0o755),
        (&format!("{top}/lib/libthings.so"), &[1; 3000], 0o644),
        (
            &format!("{top}/share/{program}.desktop"),
            entry.as_bytes(),
            0o644,
        ),
        (&format!("{top}/share/{program}.png"), &png(48), 0o644),
    ])
}

/// A zip of `files`.
pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o755);
    for (path, bytes) in files {
        zip.start_file(*path, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A Debian package of `members`: an `ar` archive.
pub fn ar(members: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    for (member, bytes) in members {
        out.extend(
            format!(
                "{member:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
                0,
                0,
                0,
                100_644,
                bytes.len()
            )
            .bytes(),
        );
        out.extend(bytes);
        if bytes.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    out
}

/// A Debian package whose record is `control`.
pub fn deb(control: &str) -> Vec<u8> {
    ar(&[
        ("debian-binary", b"2.0\n".to_vec()),
        (
            "control.tar.gz",
            tar_gz(&[("./control", control.as_bytes(), 0o644)]),
        ),
        ("data.tar.gz", tar_gz(&[("./usr/bin/x", &elf(), 0o755)])),
    ])
}

/// pacman's, whose record is `info`, holding `files` too.
pub fn pacman(info: &str, files: &[(&str, &[u8], u32)]) -> Vec<u8> {
    let mut all = vec![(".PKGINFO", info.as_bytes(), 0o644)];
    all.extend_from_slice(files);
    tar_gz(&all)
}

/// The record pacman's `name` of `version` has.
pub fn pkginfo(name: &str, version: &str) -> String {
    format!(
        "# made up\npkgname = {name}\npkgver = {version}\narch = x86_64\ndepend = a\ndepend = b\n"
    )
}

/// An RPM whose signatures' header has `signatures` and whose own `tags`,
/// holding `files`: its reader takes a tar for its cpio.
pub fn rpm(
    signatures: &[(u32, &str)],
    tags: &[(u32, &str)],
    files: &[(&str, &[u8], u32)],
) -> Vec<u8> {
    let header = |tags: &[(u32, &str)]| {
        let (mut index, mut store) = (Vec::new(), Vec::new());
        for (tag, value) in tags {
            index.extend(tag.to_be_bytes());
            index.extend(6u32.to_be_bytes());
            index.extend(u32::try_from(store.len()).unwrap().to_be_bytes());
            index.extend(1u32.to_be_bytes());
            store.extend(value.as_bytes());
            store.push(0);
        }
        let mut out = vec![0x8e, 0xad, 0xe8, 1, 0, 0, 0, 0];
        out.extend(u32::try_from(tags.len()).unwrap().to_be_bytes());
        out.extend(u32::try_from(store.len()).unwrap().to_be_bytes());
        out.extend(index);
        out.extend(store);
        out
    };
    let mut out = vec![0u8; 96];
    out[..5].copy_from_slice(&[0xed, 0xab, 0xee, 0xdb, 3]);
    out.extend(header(signatures));
    while !out.len().is_multiple_of(8) {
        out.push(0);
    }
    out.extend(header(tags));
    out.extend(tar_gz(files));
    out
}

/// What a stand-in begins with to run `cat`, `grep` and the like: asked as
/// a manager is, it has the system's folders alone for its `PATH`, and
/// `NixOS` keeps no such program in them. It is the `PATH` the test was
/// started with, whatever the test has set since.
pub fn own_path() -> String {
    let started = std::fs::read("/proc/self/environ").unwrap();
    let path = started
        .split(|byte| *byte == 0)
        .find_map(|one| one.strip_prefix(b"PATH="))
        .unwrap();
    format!("PATH='{}'\n", String::from_utf8_lossy(path))
}

/// A program named `name` in `dir` that runs `script` under `sh`: what
/// stands in for `flatpak`.
pub fn stand_in(dir: &std::path::Path, name: &str, script: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}
