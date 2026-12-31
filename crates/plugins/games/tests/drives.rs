//! Drives that do not answer: what is on one waits for it, and nothing
//! else does. A real one, its folder served by the test itself (FUSE),
//! which leaves every question about it unanswered until it is told to.
//! Every game in them is made up.
#![cfg(target_os = "linux")]

mod common;

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use common::{Computer, home, install, library_folders, played, shortcuts_pictured, write};
use fuser::{
    Errno, FileAttr, FileHandle, FileType, FopenFlags, Generation, INodeNo, LockOwner, MountOption,
    OpenFlags, ReplyAttr, ReplyData, ReplyDirectory, ReplyEntry, ReplyOpen, Request,
};
use parking_lot::{Condvar, Mutex};
use skwir_core::command::Invocation;
use skwir_plugin_games::machine::System;

/// Long enough for what does not wait for the drive to be there.
const LATE: Duration = Duration::from_millis(1500);

/// What the drive holds: `/`-separated paths, a file's bytes or none for a
/// folder.
struct Files {
    entries: Vec<(PathBuf, Option<Vec<u8>>)>,
    gate: Arc<Gate>,
}

/// Whether the drive answers.
#[derive(Default)]
struct Gate {
    answers: Mutex<bool>,
    told: Condvar,
}

impl Gate {
    fn set(&self, answers: bool) {
        *self.answers.lock() = answers;
        self.told.notify_all();
    }

    fn wait(&self) {
        let mut answers = self.answers.lock();
        while !*answers {
            self.told.wait(&mut answers);
        }
    }
}

impl Files {
    fn attr(&self, at: usize) -> FileAttr {
        let bytes = self.entries[at].1.as_ref();
        FileAttr {
            ino: INodeNo(at as u64 + 1),
            size: bytes.map_or(0, Vec::len) as u64,
            blocks: 1,
            atime: SystemTime::UNIX_EPOCH,
            mtime: SystemTime::UNIX_EPOCH,
            ctime: SystemTime::UNIX_EPOCH,
            crtime: SystemTime::UNIX_EPOCH,
            kind: if bytes.is_some() {
                FileType::RegularFile
            } else {
                FileType::Directory
            },
            perm: 0o755,
            nlink: 1,
            uid: rustix::process::getuid().as_raw(),
            gid: rustix::process::getgid().as_raw(),
            rdev: 0,
            blksize: 4096,
            flags: 0,
        }
    }

    fn at(number: INodeNo) -> usize {
        usize::try_from(number.0).unwrap() - 1
    }
}

impl fuser::Filesystem for Files {
    fn lookup(&self, _: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEntry) {
        self.gate.wait();
        let path = self.entries[Files::at(parent)].0.join(name);
        match self.entries.iter().position(|(one, _)| *one == path) {
            Some(at) => reply.entry(&Duration::ZERO, &self.attr(at), Generation(0)),
            None => reply.error(Errno::ENOENT),
        }
    }

    fn getattr(&self, _: &Request, number: INodeNo, _: Option<FileHandle>, reply: ReplyAttr) {
        self.gate.wait();
        reply.attr(&Duration::ZERO, &self.attr(Files::at(number)));
    }

    fn open(&self, _: &Request, _: INodeNo, _: OpenFlags, _: bool, reply: ReplyOpen) {
        self.gate.wait();
        reply.opened(FileHandle(0), FopenFlags::empty());
    }

    fn read(
        &self,
        _: &Request,
        number: INodeNo,
        _: FileHandle,
        offset: u64,
        size: u32,
        _: OpenFlags,
        _: Option<LockOwner>,
        reply: ReplyData,
    ) {
        self.gate.wait();
        let bytes = self.entries[Files::at(number)].1.as_deref();
        let from = bytes.unwrap_or_default().iter().copied();
        let from = from.skip(usize::try_from(offset).unwrap());
        reply.data(&from.take(size as usize).collect::<Vec<_>>());
    }

    fn readdir(
        &self,
        _: &Request,
        number: INodeNo,
        _: FileHandle,
        offset: u64,
        mut reply: ReplyDirectory,
    ) {
        self.gate.wait();
        let folder = &self.entries[Files::at(number)].0;
        let inside = |(_, (path, _)): &(usize, &(PathBuf, _))| path.parent() == Some(folder);
        let entries = self.entries.iter().enumerate().filter(inside);
        for (n, (at, (path, _))) in entries.enumerate().skip(usize::try_from(offset).unwrap()) {
            let attr = self.attr(at);
            if reply.add(attr.ino, n as u64 + 1, attr.kind, path.file_name().unwrap()) {
                break;
            }
        }
        reply.ok();
    }
}

/// A drive at `point`, which answers nothing until it is told to.
struct Drive {
    point: PathBuf,
    gate: Arc<Gate>,
    _served: fuser::BackgroundSession,
    /// Where it is mounted: a folder of its own, removed once it is not.
    _tmp: tempfile::TempDir,
}

impl Drive {
    /// One holding `files` (their paths, `/`-separated); none where this
    /// system mounts none (a container without `/dev/fuse`).
    fn holding(files: &[(String, Vec<u8>)]) -> Option<Drive> {
        let tmp = tempfile::tempdir().unwrap();
        let point = tmp.path().join("drive");
        let mut entries = BTreeMap::from([(PathBuf::new(), None)]);
        for (path, bytes) in files {
            for folder in Path::new(path).ancestors().skip(1) {
                entries.insert(folder.to_path_buf(), None);
            }
            entries.insert(PathBuf::from(path), Some(bytes.clone()));
        }
        std::fs::create_dir_all(&point).unwrap();
        let gate = Arc::new(Gate::default());
        let files = Files {
            // The top is first: its number is 1, as FUSE has it.
            entries: entries.into_iter().collect(),
            gate: Arc::clone(&gate),
        };
        let mut config = fuser::Config::default();
        config.mount_options = vec![MountOption::RO, MountOption::FSName("skwir-test".into())];
        match fuser::spawn_mount(files, &point, &config) {
            Ok(served) => Some(Drive {
                point,
                gate,
                _served: served,
                _tmp: tmp,
            }),
            Err(error) => {
                eprintln!("skipped: no FUSE here ({error})");
                None
            }
        }
    }

    fn answers(&self) {
        self.gate.set(true);
    }

    /// How many of this program's threads wait for a drive's answer; none where
    /// the system does not say what a thread waits in. Its own alone:
    /// whatever else runs here (a file manager, the desktop) may ask about
    /// a new mount too.
    fn waiting() -> Option<usize> {
        let tasks = std::fs::read_dir("/proc/self/task").ok()?;
        let said: Vec<String> = tasks
            .filter_map(|task| std::fs::read_to_string(task.ok()?.path().join("wchan")).ok())
            .filter(|said| !matches!(said.trim(), "" | "0"))
            .collect();
        let asks = |said: &&String| said.contains("request_wait_answer");
        (!said.is_empty()).then(|| said.iter().filter(asks).count())
    }

    /// Asked, and by one question alone, a while after too.
    fn is_asked_once() {
        let Some(_) = Drive::waiting() else {
            return;
        };
        let until = Instant::now() + common::COMES_WITHIN;
        while Drive::waiting() == Some(0) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(LATE);
        assert_eq!(Drive::waiting(), Some(1));
    }
}

/// Everything asked is answered before it is unmounted: nothing of the
/// test's is left waiting.
impl Drop for Drive {
    fn drop(&mut self) {
        self.answers();
    }
}

/// A folder of Steam's games, to be put on a drive.
fn games(list: &[(u32, &str)]) -> Vec<(String, Vec<u8>)> {
    let made = tempfile::tempdir().unwrap();
    for (id, name) in list {
        install(made.path(), *id, name);
    }
    list.iter()
        .map(|(id, _)| {
            let file = format!("steamapps/appmanifest_{id}.acf");
            let bytes = std::fs::read(made.path().join(&file)).unwrap();
            (file, bytes)
        })
        .collect()
}

/// Shown by `computer` before the drive answers: `names`, soon.
#[track_caller]
fn shows_soon(computer: &Computer, location: &str, names: &[&str]) {
    let began = Instant::now();
    computer.go(location);
    let there = computer.comes(|| computer.names() == names);
    assert!(there, "{:?} are listed", computer.names());
    assert!(began.elapsed() < Duration::from_secs(5), "they waited");
}

/// A folder of games on a drive that does not answer hides its own alone:
/// the others are listed, and followed, and its own come once it answers.
#[test]
fn a_drive_that_does_not_answer_hides_its_own_games_alone() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    let Some(drive) = Drive::holding(&games(&[(9_000_002, "Far")])) else {
        return;
    };
    library_folders(&steam, &[&steam, &drive.point]);
    install(&steam, 9_000_001, "Near");
    let computer = Computer::waiting(System::Linux, tmp, home, LATE);
    shows_soon(&computer, "games:", &["Near"]);
    computer.hears("does not answer yet");
    // Whole without it, and followed: a game installed meanwhile comes.
    computer.until(|| computer.is_whole());
    install(&steam, 9_000_003, "New");
    computer.until(|| computer.names() == ["Near", "New"]);
    drive.answers();
    computer.until(|| computer.names() == ["Far", "Near", "New"]);
}

/// Read again and again, by two panes, a drive that does not answer is
/// asked once: each question left would hold a thread for good.
#[test]
fn a_drive_that_does_not_answer_is_asked_once() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    let Some(drive) = Drive::holding(&games(&[(9_000_002, "Far")])) else {
        return;
    };
    library_folders(&steam, &[&steam, &drive.point]);
    install(&steam, 9_000_001, "Near");
    let computer = Computer::waiting(System::Linux, tmp, home, LATE);
    shows_soon(&computer, "games:", &["Near"]);
    for _ in 0..12 {
        computer.app.dispatch(&Invocation::new("refresh")).unwrap();
        computer.go("games:/steam");
        computer.until(|| computer.names() == ["Near"]);
        computer.go("games:");
        computer.until(|| computer.names() == ["Near"]);
    }
    Drive::is_asked_once();
    drive.answers();
    computer.until(|| computer.names() == ["Far", "Near"]);
}

/// Games known before their drive stopped answering stay listed.
#[test]
fn games_known_stay_while_their_drive_does_not_answer() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    let Some(drive) = Drive::holding(&games(&[(9_000_002, "Far")])) else {
        return;
    };
    drive.answers();
    library_folders(&steam, &[&steam, &drive.point]);
    install(&steam, 9_000_001, "Near");
    let computer = Computer::waiting(System::Linux, tmp, home, LATE);
    computer.show("games:");
    assert_eq!(computer.names(), ["Far", "Near"]);
    drive.gate.set(false);
    std::fs::remove_file(steam.join("steamapps/appmanifest_9000001.acf")).unwrap();
    computer.until(|| computer.names() == ["Far"]);
    // Past the end of the wait for it, too.
    std::thread::sleep(LATE * 2);
    computer.app.pump();
    assert_eq!(computer.names(), ["Far"]);
}

/// A launcher whose own folder is on a drive that does not answer holds
/// back no other, in the place nor in the sidebar.
#[test]
fn a_launcher_on_a_drive_that_does_not_answer_holds_back_no_other() {
    let (tmp, home) = home();
    let Some(drive) = Drive::holding(&[]) else {
        return;
    };
    // Heroic's own folder, and one of Steam's names.
    std::fs::create_dir_all(home.join(".config")).unwrap();
    symlink(drive.point.join("heroic"), home.join(".config/heroic")).unwrap();
    std::fs::create_dir_all(home.join(".steam")).unwrap();
    symlink(drive.point.join("steam"), home.join(".steam/steam")).unwrap();
    let steam = home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
    library_folders(&steam, &[&steam]);
    install(&steam, 9_000_001, "Boxed");
    let computer = Computer::waiting(System::Linux, tmp, home, Duration::from_secs(10));
    computer.until(|| computer.offered());
    shows_soon(&computer, "games:", &["Boxed"]);
    computer.go("games:/steam");
    computer.until(|| computer.names() == ["Boxed"]);
}

/// A picture the user chose from a drive that does not answer: its game is
/// listed without it, with every other, and shows it once it is there.
#[test]
fn a_picture_on_a_drive_that_does_not_answer_holds_back_no_game() {
    let (tmp, home) = home();
    let picture = [("icon.png".to_owned(), b"x".to_vec())];
    let Some(drive) = Drive::holding(&picture) else {
        return;
    };
    let icon = drive.point.join("icon.png");
    let steam = home.join(".local/share/Steam");
    library_folders(&steam, &[&steam]);
    install(&steam, 9_000_001, "Near");
    let account = steam.join("userdata/77");
    played(&account, &[]);
    shortcuts_pictured(
        &account,
        &[(0x9000_0001, "Lantern", false, icon.to_str().unwrap())],
    );
    let heroic = home.join(".config/heroic");
    write(
        heroic.join("sideload_apps/library.json"),
        format!(
            "{{\"games\": [{{\"app_name\": \"made\", \"title\": \"Own\", \"runner\": \"sideload\", \
             \"is_installed\": true, \"art_square\": \"file://{}\", \"install\": {{}}}}]}}",
            icon.display()
        ),
    );
    let bottles = home.join(".local/share/bottles");
    write(
        bottles.join("library.yml"),
        format!(
            "one:\n  bottle: {{name: Deck, path: Deck}}\n  icon: {}\n  id: '1'\n  name: Bottled\n",
            icon.display()
        ),
    );
    let computer = Computer::waiting(System::Linux, tmp, home, Duration::from_secs(10));
    let names = ["Bottled", "Lantern", "Near", "Own"];
    shows_soon(&computer, "games:", &names);
    // Whole without the pictures: nobody waits for one.
    computer.until(|| computer.is_whole());
    assert!(computer.said().is_empty());
    assert_eq!(computer.game("Lantern").1.icon, None);
    drive.answers();
    computer.until(|| computer.game("Lantern").1.icon == Some(icon.clone()));
    computer.until(|| computer.game("Bottled").1.icon == Some(icon.clone()));
    computer.until(|| computer.game("Own").1.cover.map(|art| art.path) == Some(icon.clone()));
}

/// Pressed again and again, a game on a drive that does not answer is
/// looked for once, and starts once when it answers.
#[test]
fn a_game_on_a_drive_that_does_not_answer_is_looked_for_once() {
    let (tmp, home) = home();
    let steam = home.join(".local/share/Steam");
    let mut held = games(&[(9_000_002, "Far")]);
    held.push(("steamapps/common/game 9000002/run".to_owned(), vec![1]));
    let Some(drive) = Drive::holding(&held) else {
        return;
    };
    drive.answers();
    library_folders(&steam, &[&steam, &drive.point]);
    let computer = Computer::waiting(System::Linux, tmp, home, LATE);
    computer.show("games:");
    assert!(computer.app.scheduler.wait_idle(common::COMES_WITHIN));
    drive.gate.set(false);
    for _ in 0..8 {
        computer.run("games.play", "Far").unwrap();
    }
    Drive::is_asked_once();
    drive.answers();
    assert!(computer.app.scheduler.wait_idle(common::COMES_WITHIN));
    assert_eq!(computer.started.lock().len(), 1);
}

/// Turned off while it looks for the launchers, then on again: what it
/// finds then is in the sidebar.
#[test]
fn turned_off_while_it_looks_the_place_is_offered_once_on_again() {
    let (tmp, home) = home();
    let steam = games(&[(9_000_001, "Near")]);
    let mut held = steam;
    held.push(("steamapps/libraryfolders.vdf".to_owned(), Vec::new()));
    let Some(drive) = Drive::holding(&held) else {
        return;
    };
    std::fs::create_dir_all(home.join(".local/share")).unwrap();
    symlink(&drive.point, home.join(".local/share/Steam")).unwrap();
    let computer = Computer::waiting(System::Linux, tmp, home, LATE);
    let plugins = &computer.app.plugins;
    Drive::is_asked_once();
    plugins.set_enabled("games", false, &computer.app);
    // It finds the launcher while it is off.
    drive.answers();
    assert!(computer.app.scheduler.wait_idle(common::COMES_WITHIN));
    assert!(!computer.offered());
    plugins.set_enabled("games", true, &computer.app);
    computer.until(|| computer.offered());
}
