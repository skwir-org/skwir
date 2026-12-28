//! rclone's connector against a server on this machine (`rclone serve
//! webdav`, a folder of the test's), mounted for real through FUSE: an
//! address connects, the folder lists, a copy is on the server once done,
//! and it is let go of. Skipped, saying why, where rclone or FUSE is
//! missing.

// Tests run from a console: no console window to keep away.
#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::cancel::CancelToken;
use skwir_core::testing::free_port;
use skwir_core::words::Words;
use skwir_plugin_remote::address::Address;
use skwir_plugin_remote::connector::{Ask, Connector, Secret};
use skwir_plugin_remote::rclone::Rclone;

/// Answers nothing: what is tested asks nothing.
struct NoOne;

impl Ask for NoOne {
    fn secret(&self, _: &Words, _: &Words, _: &CancelToken) -> Option<Secret> {
        None
    }
    fn confirm(&self, _: &Words, _: &Words, _: &CancelToken) -> bool {
        false
    }
}

/// A WebDAV server serving `root` on a port of its own, stopped when
/// dropped.
struct Served {
    child: Child,
    port: u16,
}

impl Served {
    fn start(root: &Path) -> Served {
        let port = free_port();
        let child = Command::new("rclone")
            .args(["serve", "webdav"])
            .arg(root)
            .args(["--addr", &format!("127.0.0.1:{port}")])
            .arg("--config")
            .arg(root.with_extension("conf"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start rclone serve");
        let deadline = Instant::now() + Duration::from_secs(10);
        while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
            assert!(Instant::now() < deadline, "the server never listened");
            std::thread::sleep(Duration::from_millis(50));
        }
        Served { child, port }
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What lets go of a FUSE mount here: the system's setuid wrapper where
/// it has one (NixOS: the store's `fusermount3` may not unmount), else
/// the one on the `PATH`.
fn fusermount() -> PathBuf {
    let wrapper = Path::new("/run/wrappers/bin/fusermount3");
    if wrapper.exists() {
        wrapper.to_path_buf()
    } else {
        PathBuf::from("fusermount3")
    }
}

/// Whether the mount table names a mount at `point`, its spaces as the
/// table writes them.
fn mounted_at(point: &Path) -> bool {
    let written = point.to_string_lossy().replace(' ', "\\040");
    std::fs::read_to_string("/proc/self/mountinfo").is_ok_and(|table| {
        table
            .lines()
            .any(|line| line.split(' ').nth(4) == Some(written.as_str()))
    })
}

/// A mount the test made at `point`: let go of when dropped, whether the
/// test ended or failed midway (a mount whose program is gone holds
/// whatever looks into it, the next tests included), the `rclone mount`
/// the test started there (`child`) stopped after.
struct Mounted {
    child: Option<Child>,
    point: PathBuf,
}

impl Drop for Mounted {
    fn drop(&mut self) {
        if mounted_at(&self.point) {
            let _ = Command::new(fusermount())
                .arg("-uz")
                .arg(&self.point)
                .status();
        }
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// A folder of the test's on the home's file system, never `/tmp`.
fn fixture(name: &str) -> PathBuf {
    let base = dirs::home_dir()
        .unwrap()
        .join(".cache/skwir-tests/remote")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

#[test]
fn an_address_rclone_opens_is_a_folder_and_a_copy_is_on_the_server_once_done() {
    if let Some(why) = Rclone::default().unavailable() {
        eprintln!("skipped: {why}");
        return;
    }
    let base = fixture("rclone");
    let served_root = base.join("served");
    std::fs::create_dir_all(served_root.join("sub folder")).unwrap();
    std::fs::write(served_root.join("hello.txt"), "hello").unwrap();
    let served = Served::start(&served_root);
    // The server's root: a WebDAV share is mounted where its address says.
    let address = Address::parse(&format!("dav://127.0.0.1:{}/", served.port)).unwrap();
    let ask: Arc<dyn Ask> = Arc::new(NoOne);
    let cancel = CancelToken::new();
    let connected = Rclone::default()
        .connect(&address, &ask, &cancel)
        .expect("connect");
    let point = connected.point.clone();
    let left = Mounted {
        child: None,
        point: point.clone(),
    };
    let remote = skwir_core::fs::reach::of(&point).expect("a network mount");
    assert_eq!(remote.point, point);
    assert_eq!(remote.fstype, "fuse.rclone");
    assert!(!remote.by_kernel());
    let recognised = Rclone::default().recognises(&remote).expect("its own");
    assert!(recognised.ours);
    assert_eq!(recognised.address.as_ref(), Some(&address.top()));

    // The folder lists what the server holds.
    let mut names: Vec<String> = std::fs::read_dir(&point)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["hello.txt", "sub folder"]);

    // A file written alone is on the server once closed.
    let written = point.join("sub folder").join("written.bin");
    std::fs::write(&written, vec![7u8; 1 << 20]).unwrap();
    let on_server = served_root.join("sub folder").join("written.bin");
    assert_eq!(
        std::fs::metadata(&on_server).map(|m| m.len()).ok(),
        Some(1 << 20),
        "on the server as soon as written"
    );

    Rclone::default()
        .disconnect(&remote, &recognised, &cancel)
        .expect("disconnect");
    assert!(skwir_core::fs::reach::of(&point).is_none_or(|r| r.point != point));
    assert!(!point.exists(), "its mount point goes with it");
    drop(left);
    drop(served);
    std::fs::remove_dir_all(&base).unwrap();
}

/// `served`'s folder mounted at `base/mounted` with rclone's `full` cache,
/// its remote control on the loopback behind a login of its own, on the
/// port it chooses and says, as Windows' mounts serve theirs: what is
/// written kept until sent now, never sent by itself while the test looks
/// (`--vfs-write-back`).
#[cfg(target_os = "linux")]
fn mounted_full(base: &Path, served: &Served) -> (skwir_plugin_remote::rc::At, Mounted) {
    use skwir_plugin_remote::rc::{Login, served_port};
    let point = base.join("mounted");
    std::fs::create_dir_all(&point).unwrap();
    let made = Login::made().unwrap();
    let (serving, login) = made.serving();
    let log = base.join("mount.log");
    let child = Command::new("rclone")
        .arg("mount")
        .arg(format!(":webdav,url='http://127.0.0.1:{}/':", served.port))
        .arg(&point)
        .args(["--vfs-cache-mode", "full", "--cache-dir"])
        .arg(base.join("cache"))
        .args(["--vfs-write-back", "10m"])
        .arg("--config")
        .arg(base.join("rclone.conf"))
        .args(["--log-level", "NOTICE", "--log-file"])
        .arg(&log)
        .arg("--rc")
        .args(serving)
        .envs(login)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start rclone mount");
    let mount = Mounted {
        child: Some(child),
        point: point.clone(),
    };
    let deadline = Instant::now() + Duration::from_secs(60);
    let at = loop {
        let said = std::fs::read_to_string(&log).unwrap_or_default();
        if let Some(port) = served_port(said.lines().map(str::to_owned)) {
            let at = made.at(port);
            if at.answers() && mounted_at(&point) {
                break at;
            }
        }
        assert!(Instant::now() < deadline, "never mounted");
        std::thread::sleep(Duration::from_millis(50));
    };
    (at, mount)
}

/// What a mount keeps and sends after a file is closed (`full`) is sent now
/// and waited for through its remote control on the loopback, behind a
/// login of its own, as Windows' mounts serve theirs (ADR-102): the calls
/// a socket takes on Unix, checked here on a mount of this machine.
#[cfg(target_os = "linux")]
#[test]
fn what_a_mount_sends_later_is_sent_through_a_control_on_the_loopback() {
    use skwir_plugin_remote::uploads;
    if let Some(why) = Rclone::default().unavailable() {
        eprintln!("skipped: {why}");
        return;
    }
    let base = fixture("sends-loopback");
    let served_root = base.join("served");
    std::fs::create_dir_all(&served_root).unwrap();
    let served = Served::start(&served_root);
    let (at, mount) = mounted_full(&base, &served);
    let point = mount.point.clone();
    let cancel = CancelToken::new();
    assert_eq!(uploads::cache_mode(&at, &cancel).unwrap(), "full");

    // Kept on this disk, sent after its close: waiting, until sent now.
    // Queued once rclone has the file's release, which the kernel sends
    // after `close` returns, on its own time.
    std::fs::write(point.join("l'été — a note.txt"), "sent").unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while uploads::waiting(&at, &cancel).unwrap() == 0 {
        assert!(Instant::now() < deadline, "never waiting to be sent");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(uploads::waiting(&at, &cancel).unwrap(), 1);
    assert!(
        !served_root.join("l'été — a note.txt").exists(),
        "not sent by itself"
    );
    let mut told = Vec::new();
    uploads::send_now(&at, &cancel, &|| {}, &mut |left| told.push(left)).unwrap();
    // Told by files and bytes, down to none.
    let told: Vec<(usize, Option<u64>)> = told.iter().map(|l| (l.files, l.bytes)).collect();
    assert_eq!(
        std::fs::read_to_string(served_root.join("l'été — a note.txt")).unwrap(),
        "sent",
        "on the server once sent"
    );
    assert_eq!(
        told.last(),
        Some(&(0, Some(0))),
        "said as it went: {told:?}"
    );
    assert!(
        told.iter()
            .any(|&(files, bytes)| files == 1 && bytes == Some(4)),
        "its 4 bytes, left to send: {told:?}"
    );
    assert_eq!(uploads::waiting(&at, &cancel).unwrap(), 0);

    drop(mount);
    assert!(!mounted_at(&point), "let go of");
    drop(served);
    std::fs::remove_dir_all(&base).unwrap();
}

/// What a plan wrote is waited for, not what waits when asked (ADR-102): a
/// file whose release has not reached rclone is in no queue yet (held open
/// here, as the kernel holds a release it has not sent), and the wait ends
/// only once the server has it too, with the others: a file, a folder's.
#[cfg(target_os = "linux")]
#[test]
fn what_was_written_is_sent_though_rclone_had_not_queued_it() {
    use skwir_plugin_remote::uploads;
    use std::io::Write;
    if let Some(why) = Rclone::default().unavailable() {
        eprintln!("skipped: {why}");
        return;
    }
    let base = fixture("sends-written");
    let served_root = base.join("served");
    std::fs::create_dir_all(&served_root).unwrap();
    let served = Served::start(&served_root);
    let (at, mount) = mounted_full(&base, &served);
    let point = mount.point.clone();
    std::fs::write(point.join("l'été — one.txt"), "one").unwrap();
    std::fs::create_dir_all(point.join("a \"folder\"/inner")).unwrap();
    std::fs::write(point.join("a \"folder\"/inner/two.txt"), "two").unwrap();
    let mut held = std::fs::File::create(point.join("held open.txt")).unwrap();
    held.write_all(b"held").unwrap();
    held.flush().unwrap();
    let written = vec![
        point.join("l'été — one.txt"),
        point.join("a \"folder\""),
        point.join("held open.txt"),
    ];
    let (told, heard) = std::sync::mpsc::channel();
    let sending = {
        let (at, point) = (at.clone(), point.clone());
        std::thread::spawn(move || {
            uploads::send_written(
                &at,
                &point,
                &written,
                &CancelToken::new(),
                &|| {},
                &mut |left| {
                    let _ = told.send(left.files);
                },
            )
        })
    };
    // The others sent, the one held open waits, unsent, not queued.
    loop {
        let left = heard
            .recv_timeout(Duration::from_secs(60))
            .expect("the wait ended with a file written still unsent");
        if left == 1 {
            break;
        }
    }
    assert!(!sending.is_finished(), "waiting for the file held open");
    assert!(!served_root.join("held open.txt").exists());
    assert_eq!(
        std::fs::read_to_string(served_root.join("a \"folder\"/inner/two.txt")).unwrap(),
        "two"
    );
    // Closed: its release reaches rclone, which queues it, and it is sent.
    drop(held);
    sending.join().unwrap().unwrap();
    assert_eq!(heard.try_iter().last(), Some(0), "said as it went");
    for (name, text) in [
        ("l'été — one.txt", "one"),
        ("a \"folder\"/inner/two.txt", "two"),
        ("held open.txt", "held"),
    ] {
        assert_eq!(
            std::fs::read_to_string(served_root.join(name))
                .ok()
                .as_deref(),
            Some(text),
            "{name} on the server once the wait ended"
        );
    }
    assert_eq!(uploads::waiting(&at, &CancelToken::new()).unwrap(), 0);
    drop(mount);
    assert!(!mounted_at(&point), "let go of");
    drop(served);
    std::fs::remove_dir_all(&base).unwrap();
}

/// A name that is not UTF-8 (Latin-1's `é` from an old archive, two such
/// names that differ only there, a sequence cut short, a folder's) is
/// named in rclone's queue as Go's JSON writes it, each byte that is not
/// UTF-8 one U+FFFD: matched by that name, each file written is hurried and
/// on the server within the wait, never said to be missing from the queue.
#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_utf8_is_sent_as_rclone_queues_it() {
    use skwir_core::os_path::from_bytes;
    use skwir_plugin_remote::uploads;
    if let Some(why) = Rclone::default().unavailable() {
        eprintln!("skipped: {why}");
        return;
    }
    let base = fixture("sends-bytes");
    let served_root = base.join("served");
    std::fs::create_dir_all(&served_root).unwrap();
    let served = Served::start(&served_root);
    let (at, mount) = mounted_full(&base, &served);
    let point = mount.point.clone();
    let name = |bytes: &[u8]| PathBuf::from(from_bytes(bytes.to_vec()));
    let files = [
        name(b"latin-1 \xe9.txt"),
        name(b"latin-1 \xe8.txt"),
        name(b"cut \xe9\x80 short.txt"),
        name(b"a folder \xff").join(name(b"inner \xc3 \xf0\x9f\x98.txt")),
    ];
    std::fs::create_dir_all(point.join(name(b"a folder \xff"))).unwrap();
    for file in &files {
        std::fs::write(point.join(file), file.as_os_str().as_encoded_bytes()).unwrap();
    }
    let written: Vec<PathBuf> = files[..3]
        .iter()
        .map(|file| point.join(file))
        .chain([point.join(name(b"a folder \xff"))])
        .collect();
    let (done, finished) = std::sync::mpsc::channel();
    {
        let (at, point) = (at.clone(), point.clone());
        std::thread::spawn(move || {
            let sent = uploads::send_written(
                &at,
                &point,
                &written,
                &CancelToken::new(),
                &|| {},
                &mut |_| {},
            );
            let _ = done.send(sent);
        });
    }
    finished
        .recv_timeout(Duration::from_secs(180))
        .expect("the wait never ended")
        .expect("each found in rclone's queue by its name there, and sent");
    for file in &files {
        assert_eq!(
            std::fs::read(served_root.join(file)).ok().as_deref(),
            Some(file.as_os_str().as_encoded_bytes()),
            "{} on the server once the wait ended",
            file.display()
        );
    }
    assert_eq!(uploads::waiting(&at, &CancelToken::new()).unwrap(), 0);
    drop(mount);
    assert!(!mounted_at(&point), "let go of");
    drop(served);
    std::fs::remove_dir_all(&base).unwrap();
}
