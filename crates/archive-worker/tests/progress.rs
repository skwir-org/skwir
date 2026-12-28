//! Extraction progress (`--extract`): an archive whose directory lives at
//! its end (7z) seeks there to open, then back to its data stream. When
//! leading directories or empty files trigger a progress report before any
//! file data is read, reported bytes must stay near the header size rather
//! than jumping to the archive's full length.
//!
//! The archive is written here, not by `--create 7z`: libarchive's writer
//! lists the files with data first, then the empty ones, then the folders
//! (`archive_write_set_format_7zip.c`, `_7z_close`), so no folder it
//! writes comes before the data.

// Tests run from a console: no console window to keep away.
#![allow(clippy::disallowed_methods)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const WORKER: &str = env!("CARGO_BIN_EXE_skwir-archive-worker");

/// A folder of its own under `~/.cache/skwir-tests`, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let home = std::env::home_dir().expect("a home folder");
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = Path::new(&home).join(".cache/skwir-tests").join(format!(
            "archive-worker-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

/// 7z variable-length unsigned integer encoding (UINT64).
fn push_vint(out: &mut Vec<u8>, value: u64) {
    let mut mask = 0x80u8;
    let mut first = 0u8;
    for extra in 0..8u32 {
        if value < (1u64 << (7 * (extra + 1))) {
            first |= (value >> (8 * extra)) as u8;
            out.push(first);
            out.extend_from_slice(&value.to_le_bytes()[..extra as usize]);
            return;
        }
        first |= mask;
        mask >>= 1;
    }
    out.push(0xff);
    out.extend_from_slice(&value.to_le_bytes());
}

/// Write a valid uncompressed (Copy coder) 7z archive whose `FilesInfo`
/// lists `dirs` leading directories followed by a single large file of
/// `payload_len` bytes, with the header at the end of the file as 7-Zip
/// writes it.
fn write_7z_with_leading_dirs(path: &Path, dirs: usize, payload_len: usize) {
    const K_END: u8 = 0x00;
    const K_HEADER: u8 = 0x01;
    const K_MAIN_STREAMS_INFO: u8 = 0x04;
    const K_FILES_INFO: u8 = 0x05;
    const K_PACK_INFO: u8 = 0x06;
    const K_UNPACK_INFO: u8 = 0x07;
    const K_SUB_STREAMS_INFO: u8 = 0x08;
    const K_SIZE: u8 = 0x09;
    const K_CRC: u8 = 0x0a;
    const K_FOLDER: u8 = 0x0b;
    const K_CODERS_UNPACK_SIZE: u8 = 0x0c;
    const K_EMPTY_STREAM: u8 = 0x0e;
    const K_NAME: u8 = 0x11;

    let payload = vec![0x5au8; payload_len];
    let len = payload.len() as u64;
    let payload_crc = crc32(&payload);

    let mut header = Vec::new();
    header.push(K_HEADER);

    // MainStreamsInfo: one Copy-coded stream holding the single file.
    header.push(K_MAIN_STREAMS_INFO);
    header.push(K_PACK_INFO);
    push_vint(&mut header, 0); // packPos
    push_vint(&mut header, 1); // numPackStreams
    header.push(K_SIZE);
    push_vint(&mut header, len);
    header.push(K_END);

    header.push(K_UNPACK_INFO);
    header.push(K_FOLDER);
    push_vint(&mut header, 1); // numFolders
    header.push(0); // external = 0
    push_vint(&mut header, 1); // numCoders
    header.push(0x01); // coder flags: id size = 1, simple
    header.push(0x00); // Copy coder id
    header.push(K_CODERS_UNPACK_SIZE);
    push_vint(&mut header, len);
    header.push(K_END); // end UnpackInfo

    header.push(K_SUB_STREAMS_INFO);
    header.push(K_CRC);
    header.push(1); // allAreDefined
    header.extend_from_slice(&payload_crc.to_le_bytes());
    header.push(K_END); // end SubStreamsInfo

    header.push(K_END); // end MainStreamsInfo

    // FilesInfo: `dirs` directories first, then 1 regular file.
    let total_files = dirs + 1;
    header.push(K_FILES_INFO);
    push_vint(&mut header, total_files as u64);

    // kEmptyStream bitfield (MSB-first): 1 for the leading dirs, 0 for the file.
    let bit_bytes = total_files.div_ceil(8);
    let mut empty_bits = vec![0u8; bit_bytes];
    for i in 0..dirs {
        empty_bits[i / 8] |= 1u8 << (7 - (i % 8));
    }
    header.push(K_EMPTY_STREAM);
    push_vint(&mut header, empty_bits.len() as u64);
    header.extend_from_slice(&empty_bits);

    // kName: external = 0, then NUL-terminated UTF-16LE names.
    let mut names = vec![0u8];
    for i in 0..dirs {
        for u in format!("tree/folder {i:02}").encode_utf16() {
            names.extend_from_slice(&u.to_le_bytes());
        }
        names.extend_from_slice(&0u16.to_le_bytes());
    }
    for u in "tree/payload.bin".encode_utf16() {
        names.extend_from_slice(&u.to_le_bytes());
    }
    names.extend_from_slice(&0u16.to_le_bytes());
    header.push(K_NAME);
    push_vint(&mut header, names.len() as u64);
    header.extend_from_slice(&names);

    header.push(K_END); // end FilesInfo
    header.push(K_END); // end Header

    let next_header_offset = len;
    let next_header_size = header.len() as u64;
    let next_header_crc = crc32(&header);

    let mut start_header = Vec::with_capacity(20);
    start_header.extend_from_slice(&next_header_offset.to_le_bytes());
    start_header.extend_from_slice(&next_header_size.to_le_bytes());
    start_header.extend_from_slice(&next_header_crc.to_le_bytes());
    let start_header_crc = crc32(&start_header);

    let mut file = std::fs::File::create(path).unwrap();
    file.write_all(&[0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c, 0x00, 0x04])
        .unwrap();
    file.write_all(&start_header_crc.to_le_bytes()).unwrap();
    file.write_all(&start_header).unwrap();
    file.write_all(&payload).unwrap();
    file.write_all(&header).unwrap();
}

#[test]
fn sevenz_progress_does_not_jump_to_archive_end_while_reading_headers() {
    let scratch = Scratch::new("progress");
    let archive = scratch.0.join("nested.7z");
    // 12 leading folders ensure REPORT_EVERY (8) fires before the file's
    // data stream is read, while libarchive's 7z reader still sits at the
    // end-of-archive NextHeader offset.
    let payload_len = 8 * (1 << 20);
    write_7z_with_leading_dirs(&archive, 12, payload_len);
    let archive_len = std::fs::metadata(&archive).unwrap().len();

    let out = scratch.0.join("out");
    std::fs::create_dir(&out).unwrap();
    let mut child = Command::new(WORKER)
        .arg(&archive)
        .arg("--extract")
        .current_dir(&out)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&vec![1u8; 4096])
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        std::fs::metadata(out.join("tree/payload.bin"))
            .unwrap()
            .len(),
        payload_len as u64,
    );

    let reads: Vec<u64> = String::from_utf8_lossy(&result.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|v| v.get("read")?.as_u64())
        .collect();
    assert!(
        reads.len() >= 3,
        "expected multiple progress reports, got {reads:?}"
    );
    assert!(
        reads[0] < archive_len / 10,
        "first report jumped to {} of {} bytes (reports: {reads:?})",
        reads[0],
        archive_len,
    );
    assert!(
        reads.windows(2).all(|w| w[0] <= w[1]),
        "progress went backwards: {reads:?}",
    );
    assert!(
        *reads.last().unwrap() >= payload_len as u64,
        "final report did not advance across archive ({} of {}): {reads:?}",
        reads.last().unwrap(),
        archive_len,
    );
}
