//! The shelf shared with a desktop's: against a service of the test's own
//! on a bus of its own, and the merge alone where only an order of events
//! no bus would give shows it.

use std::collections::HashMap;
use std::io::BufRead;
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use skwir_core::app::AppConfig;
use skwir_core::command::Invocation;
use skwir_core::entry::{EntryId, EntryKind};
use skwir_core::location::Location;
use skwir_core::op::{EntryRef, Follow, Move, Plan, Rename, Trash};
use skwir_platform::uri;
use zbus::zvariant::OwnedValue;

use super::service::{Became, Listed, NAME, PATH};
use super::told::Looked;
use super::*;
use crate::{ShelfItem, TALLY};

/// A bus of the test's own.
struct Bus {
    daemon: Child,
    address: String,
    _runtime: tempfile::TempDir,
}

impl Bus {
    /// `None` without `dbus-daemon`.
    fn new() -> Option<Bus> {
        let runtime = tempfile::Builder::new().prefix("s").tempdir().unwrap();
        let config = runtime.path().join("bus.conf");
        std::fs::write(
            &config,
            format!(
                r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:dir={}</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>"#,
                runtime.path().display()
            ),
        )
        .unwrap();
        let started = skwir_platform::process::command("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut daemon) = started else {
            eprintln!("skipped: dbus-daemon is not installed");
            return None;
        };
        let mut address = String::new();
        std::io::BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        Some(Bus {
            daemon,
            address: address.trim().to_owned(),
            _runtime: runtime,
        })
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

/// What a desktop's shelf holds, and what it was asked.
#[derive(Default)]
struct Held {
    revision: u64,
    next: u64,
    items: Vec<(u64, String)>,
    /// Every change asked, in words.
    asked: Vec<String>,
    lists: usize,
}

impl Held {
    fn put(&mut self, path: &Path) -> u64 {
        self.next += 1;
        self.items.push((self.next, uri::file_uri(path)));
        self.next
    }
}

/// A desktop's shelf, as `docs/shelf-service.md` says it.
#[derive(Clone, Default)]
struct Fake {
    held: Arc<Mutex<Held>>,
    /// Calls hang until told otherwise.
    hangs: Arc<AtomicBool>,
    /// The calls that came, those that hang too.
    came: Arc<AtomicUsize>,
    /// It takes no file named so.
    refuses: Option<&'static str>,
    /// A drive that holds files named so does not answer.
    unreachable: Arc<Mutex<Option<&'static str>>>,
    /// The most it lists.
    lists: Option<usize>,
    /// It never follows a file that moved, as a poor service.
    ignores_moves: Arc<AtomicBool>,
    /// The most it holds.
    room: Option<usize>,
}

impl Fake {
    fn wait(&self) {
        self.came.fetch_add(1, Ordering::Relaxed);
        while self.hangs.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn asked(&self, what: String) -> parking_lot::MutexGuard<'_, Held> {
        self.wait();
        let mut held = self.held.lock();
        held.asked.push(what);
        held
    }

    /// Why it does not take `uri`, if it does not.
    fn not(&self, uri: &str) -> Option<&'static str> {
        let named = |name: &str| uri.rsplit('/').next().is_some_and(|n| n.contains(name));
        if self.unreachable.lock().is_some_and(named) {
            return Some("unreachable");
        }
        self.refuses.is_some_and(named).then_some("missing")
    }
}

#[zbus::interface(name = "sh.mandara.Shelf1")]
impl Fake {
    fn list(&self) -> (u64, bool, Vec<Listed>) {
        self.wait();
        let mut held = self.held.lock();
        held.lists += 1;
        let listed = self.lists.unwrap_or(usize::MAX).min(held.items.len());
        let (items, cut) = (&held.items[..listed], listed < held.items.len());
        // Said besides, by a later one: passed over.
        let more = || HashMap::from([("colour".to_owned(), OwnedValue::from(7u32))]);
        // On two shelves, one of them minimized.
        let half = items.len() / 2;
        let files = |items: &[(u64, String)]| {
            items
                .iter()
                .map(|(id, uri)| (*id, uri.clone(), false, more()))
                .collect()
        };
        (
            held.revision,
            cut,
            vec![
                (900, true, more(), files(&items[..half])),
                (901, false, more(), files(&items[half..])),
            ],
        )
    }

    async fn add(
        &self,
        #[zbus(signal_emitter)] emitter: zbus::object_server::SignalEmitter<'_>,
        on: u64,
        uris: Vec<String>,
    ) -> zbus::fdo::Result<(u64, Vec<(String, u64, u64)>)> {
        if on != 0 {
            return Err(zbus::fdo::Error::InvalidArgs("no such shelf".into()));
        }
        if uris.len() > ADDED {
            return Err(zbus::fdo::Error::LimitsExceeded("too many".into()));
        }
        let (revision, files) = {
            let mut held = self.asked(format!("add {}", uris.len()));
            let there: HashMap<String, u64> = held
                .items
                .iter()
                .map(|(id, uri)| (uri.clone(), *id))
                .collect();
            let mut files = Vec::new();
            for uri in uris {
                let full = self.room.is_some_and(|room| held.items.len() >= room);
                files.push(if let Some(id) = there.get(&uri) {
                    ("held".to_owned(), 901, *id)
                } else if let Some(not) = self.not(&uri) {
                    (not.to_owned(), 0, 0)
                } else if full {
                    ("full".to_owned(), 0, 0)
                } else {
                    held.next += 1;
                    let id = held.next;
                    held.items.push((id, uri));
                    ("added".to_owned(), 901, id)
                });
            }
            held.revision += 1;
            (held.revision, files)
        };
        Self::changed(&emitter, revision).await?;
        Ok((revision, files))
    }

    async fn remove(
        &self,
        #[zbus(signal_emitter)] emitter: zbus::object_server::SignalEmitter<'_>,
        items: Vec<u64>,
    ) -> zbus::fdo::Result<u64> {
        let revision = {
            let mut held = self.asked(format!("remove {}", items.len()));
            held.items.retain(|(id, _)| !items.contains(id));
            held.revision += 1;
            held.revision
        };
        Self::changed(&emitter, revision).await?;
        Ok(revision)
    }

    async fn moved(
        &self,
        #[zbus(signal_emitter)] emitter: zbus::object_server::SignalEmitter<'_>,
        files: Vec<(String, String)>,
    ) -> zbus::fdo::Result<(u64, Vec<String>)> {
        let (revision, became) = {
            let mut held = self.asked(format!("moved {}", files.len()));
            let ignores = self.ignores_moves.load(Ordering::Relaxed);
            let became: Vec<&str> = files
                .iter()
                .map(|(from, to)| match self.not(to) {
                    _ if ignores => "missing",
                    Some(not) => not,
                    None if held.items.iter().any(|(_, uri)| uri == from) => "moved",
                    None => "unheld",
                })
                .collect();
            for (_, uri) in &mut held.items {
                let to = files.iter().zip(&became).find_map(|((from, to), became)| {
                    (*became == "moved" && from == uri).then_some(to)
                });
                if let Some(to) = to {
                    uri.clone_from(to);
                }
            }
            held.revision += 1;
            (
                held.revision,
                became.into_iter().map(str::to_owned).collect(),
            )
        };
        Self::changed(&emitter, revision).await?;
        Ok((revision, became))
    }

    #[zbus(signal)]
    async fn changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        revision: u64,
    ) -> zbus::Result<()>;
}

/// The desktop, its shelf served until dropped.
struct Desktop {
    fake: Fake,
    bus: Connection,
}

impl Desktop {
    fn serve(address: &str, fake: Fake) -> Desktop {
        let bus = Builder::address(address)
            .unwrap()
            .serve_at(PATH, fake.clone())
            .unwrap()
            .name(NAME)
            .unwrap()
            .build()
            .unwrap();
        Desktop { fake, bus }
    }

    /// The user changes the desktop's shelf there.
    fn change(&self, change: impl FnOnce(&mut Held)) {
        let revision = {
            let mut held = self.fake.held.lock();
            change(&mut held);
            held.revision += 1;
            held.revision
        };
        self.bus
            .emit_signal(None::<&str>, PATH, NAME, "Changed", &(revision,))
            .unwrap();
    }

    fn paths(&self) -> Vec<PathBuf> {
        let held = self.fake.held.lock();
        let mut paths: Vec<PathBuf> = held
            .items
            .iter()
            .filter_map(|(_, uri)| uri::local_path_of(uri))
            .collect();
        paths.sort();
        paths
    }

    fn asked(&self) -> Vec<String> {
        self.fake.held.lock().asked.clone()
    }
}

/// A Skwir with its shelf, sharing it on the bus at `address`.
struct Skwir {
    app: Arc<App>,
    shelf: Arc<Shelf>,
    /// The connections it made.
    made: Arc<AtomicUsize>,
    /// Its files, where a trash works.
    files: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Skwir {
    /// With a window in front.
    fn start(address: &str) -> Skwir {
        let skwir = Skwir::without_window(address);
        skwir.look();
        skwir
    }

    /// As `skwir cmd` and `skwir index` run.
    fn without_window(address: &str) -> Skwir {
        let base = std::env::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let files = tmp.path().join("it's the files");
        std::fs::create_dir(&files).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
        let made = Arc::new(AtomicUsize::new(0));
        let plugin = ShelfPlugin {
            bus: Some(TestBus {
                address: address.to_owned(),
                made: Arc::clone(&made),
            }),
            ..ShelfPlugin::default()
        };
        let shelf = Arc::clone(&plugin.state);
        app.plugins.add(Arc::new(plugin), &app);
        Skwir {
            app,
            shelf,
            made,
            files,
            _tmp: tmp,
        }
    }

    /// Its window comes to the front, and the plugins were told.
    fn look(&self) {
        let window = self.app.workspace.read().active_window_id();
        self.app.set_window_focused(window, true);
        let windowed = || {
            let s = self.shelf.lock();
            let desk = s.desk.as_ref();
            desk.is_none_or(|desk| desk.windowed.load(Ordering::Relaxed))
        };
        until("looked at", windowed);
    }

    /// Nothing of the shelf's is there for the desktop's but what says so:
    /// no thread, no job, no connection kept.
    fn costs_nothing(&self) -> bool {
        let s = self.shelf.lock();
        let desk = s.desk.as_ref().unwrap();
        *desk.joined.lock() == Joined::No && Arc::strong_count(desk) == 1
    }

    /// A listing shows its shelf.
    fn open(&self) -> Arc<dyn skwir_core::location::OpenLocation> {
        self.app.open_location(&Location::parse("shelf:")).unwrap()
    }

    fn move_to(&self, from: &Path, folder: &Path) -> PathBuf {
        self.run(&Plan::with_steps(
            words::Words::as_written("move"),
            vec![Box::new(Move {
                entry: EntryRef::from_path(from).unwrap(),
                dest_dir: folder.to_owned(),
                new_name: None,
            })],
        ));
        folder.join(from.file_name().unwrap())
    }

    fn file(&self, name: &str) -> PathBuf {
        let path = self.files.join(name);
        std::fs::write(&path, name).unwrap();
        path
    }

    fn shelve(&self, paths: &[&Path]) {
        let entries: Vec<EntryRef> = paths
            .iter()
            .map(|path| EntryRef::from_path(path).unwrap())
            .collect();
        self.app
            .dispatch(&Invocation::with_args(
                "shelf.add",
                &serde_json::json!({ "entries": entries }),
            ))
            .unwrap();
    }

    fn take_off(&self, path: &Path) {
        let id = self
            .shelf
            .lock()
            .items
            .iter()
            .find(|item| item.path == path)
            .map(|item| item.id)
            .expect("on the shelf");
        self.app
            .dispatch(&Invocation::with_args(
                "shelf.remove",
                &serde_json::json!({ "ids": [id] }),
            ))
            .unwrap();
    }

    fn run(&self, plan: &Plan) {
        let done = self
            .app
            .executor
            .execute_blocking(plan, self.app.lifetime());
        assert!(done.error.is_none(), "{:?}", done.error);
    }

    fn rename(&self, from: &Path, name: &str) -> PathBuf {
        self.run(&Plan::with_steps(
            words::Words::as_written("rename"),
            vec![Box::new(Rename {
                entry: EntryRef::from_path(from).unwrap(),
                new_name: name.into(),
            })],
        ));
        from.with_file_name(name)
    }

    fn share(&self, on: bool) {
        self.app.settings.set(SHARED, toml::Value::Boolean(on));
        // As the program tells its plugins, on a worker.
        self.app
            .plugins
            .settings_changed(&[SHARED.to_owned()], &self.app);
    }

    fn paths(&self) -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = self
            .shelf
            .lock()
            .items
            .iter()
            .map(|item| item.path.clone())
            .collect();
        paths.sort();
        paths
    }

    /// Nothing is being asked, and nothing is left to be.
    fn settled(&self) -> bool {
        let s = self.shelf.lock();
        let busy = s.desk.as_ref().is_some_and(|desk| {
            *desk.joined.lock() == Joined::Asks || {
                let turn = desk.turn.lock();
                turn.runs && !turn.idles
            }
        });
        !busy && !s.mirror.told.looks() && s.asked().is_empty()
    }
}

fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Both hold `paths`, and neither has more to say.
fn one(skwir: &Skwir, desktop: &Desktop, paths: &[&Path]) {
    let mut paths: Vec<PathBuf> = paths.iter().map(|path| path.to_path_buf()).collect();
    paths.sort();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if skwir.paths() == paths && desktop.paths() == paths && skwir.settled() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "wanted {paths:#?}\nskwir {:#?}\ndesktop {:#?}\nasked {:?}",
            skwir.paths(),
            desktop.paths(),
            desktop.asked()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        skwir.app.tallies.get(TALLY),
        Some(paths.len() as u64),
        "the count is right"
    );
}

/// Files shelved on either side are on both, those taken off gone from
/// both, those Skwir renames or trashes followed; and a change taken from
/// the desktop is never told back to it.
#[test]
fn what_either_side_shelves_or_takes_off_is_so_on_both() {
    let Some(bus) = Bus::new() else { return };
    let desktop = Desktop::serve(&bus.address, Fake::default());
    let skwir = Skwir::start(&bus.address);
    let (a, b, c) = (
        skwir.file("a 100% é.txt"),
        skwir.file("b.txt"),
        skwir.file("قائمة.txt"),
    );
    skwir.shelve(&[&a]);
    one(&skwir, &desktop, &[&a]);
    assert_eq!(desktop.asked(), ["add 1"]);

    desktop.change(|held| {
        held.put(&b);
        held.put(&c);
    });
    one(&skwir, &desktop, &[&a, &b, &c]);
    assert_eq!(desktop.asked(), ["add 1"], "no echo of what it said");

    let first = desktop.fake.held.lock().items[0].0;
    desktop.change(|held| held.items.retain(|(id, _)| *id != first));
    one(&skwir, &desktop, &[&b, &c]);
    assert_eq!(desktop.asked(), ["add 1"]);

    skwir.take_off(&b);
    one(&skwir, &desktop, &[&c]);
    let renamed = skwir.rename(&c, "it's d.txt");
    one(&skwir, &desktop, &[&renamed]);
    assert_eq!(desktop.asked(), ["add 1", "remove 1", "moved 1"]);
    let kept = skwir.shelf.lock().items.iter().next().unwrap().name.clone();
    assert_eq!(kept, "it's d.txt");

    skwir.run(&Plan::with_steps(
        words::Words::as_written("trash"),
        vec![Box::new(Trash {
            entry: EntryRef::from_path(&renamed).unwrap(),
        })],
    ));
    one(&skwir, &desktop, &[]);
    assert_eq!(desktop.asked().last().unwrap(), "remove 1");
}

/// What a plan trashed off the shelf is on it again, here and there, once
/// that is undone; what was taken off by hand meanwhile isn't.
#[test]
fn a_trash_undone_shelves_its_files_again() {
    let Some(bus) = Bus::new() else { return };
    let desktop = Desktop::serve(&bus.address, Fake::default());
    let skwir = Skwir::start(&bus.address);
    let folder = skwir.files.join("folder");
    std::fs::create_dir(&folder).unwrap();
    let [a, b, c] = ["a", "folder/b", "c"].map(|name| skwir.file(name));
    skwir.shelve(&[&a, &b, &c]);
    one(&skwir, &desktop, &[&a, &b, &c]);
    let step = |path: &Path| -> Box<dyn skwir_core::op::Operation> {
        Box::new(Trash {
            entry: EntryRef::from_path(path).unwrap(),
        })
    };
    skwir.run(&Plan::with_steps(
        words::Words::as_written("trash"),
        vec![step(&a), step(&folder)],
    ));
    one(&skwir, &desktop, &[&c]);
    skwir.take_off(&c);
    one(&skwir, &desktop, &[]);
    let undone = skwir.app.executor.undo_blocking(skwir.app.lifetime());
    assert!(undone.is_some_and(|undone| undone.error.is_none()));
    one(&skwir, &desktop, &[&a, &b]);
    assert!(skwir.shelf.lock().trashed.is_empty());
}

/// An answer that never came is of a call that may still be done. One such
/// takes a file that was taken off meanwhile: it stays off.
#[test]
fn a_file_taken_off_stays_off_when_the_desktop_takes_it_late() {
    let Some(bus) = Bus::new() else { return };
    let fake = Fake::default();
    let desktop = Desktop::serve(&bus.address, fake.clone());
    let skwir = Skwir::start(&bus.address);
    let (a, b) = (skwir.file("a"), skwir.file("b"));
    skwir.shelve(&[&a]);
    one(&skwir, &desktop, &[&a]);
    fake.hangs.store(true, Ordering::Relaxed);
    let came = fake.came.load(Ordering::Relaxed);
    skwir.shelve(&[&b]);
    until("given", || fake.came.load(Ordering::Relaxed) > came);
    skwir.take_off(&b);
    std::thread::sleep(PATIENCE + Duration::from_millis(500));
    fake.hangs.store(false, Ordering::Relaxed);
    until("taken late", || desktop.asked().len() > 1);
    one(&skwir, &desktop, &[&a]);
    assert_eq!(desktop.asked(), ["add 1", "add 1", "remove 1"]);
}

/// Sharing turned off while much is being told: told no further.
#[test]
fn no_more_is_told_once_sharing_stops() {
    let Some(bus) = Bus::new() else { return };
    let fake = Fake::default();
    let desktop = Desktop::serve(&bus.address, fake.clone());
    let skwir = Skwir::start(&bus.address);
    let first = skwir.file("first");
    skwir.shelve(&[&first]);
    one(&skwir, &desktop, &[&first]);
    let many: Vec<PathBuf> = (0..=ADDED * 2)
        .map(|n| skwir.file(&n.to_string()))
        .collect();
    fake.hangs.store(true, Ordering::Relaxed);
    let came = fake.came.load(Ordering::Relaxed);
    skwir.shelve(&many.iter().map(PathBuf::as_path).collect::<Vec<_>>());
    until("given", || fake.came.load(Ordering::Relaxed) > came);
    skwir.share(false);
    fake.hangs.store(false, Ordering::Relaxed);
    until("the first are taken", || desktop.paths().len() > 1);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(desktop.asked(), ["add 1", &format!("add {ADDED}")]);
}

/// A file the desktop does not take keeps none of the others back.
#[test]
fn a_refused_file_holds_no_other_back() {
    let Some(bus) = Bus::new() else { return };
    let fake = Fake {
        refuses: Some("odd"),
        ..Fake::default()
    };
    let desktop = Desktop::serve(&bus.address, fake);
    let skwir = Skwir::start(&bus.address);
    let [a, odd, c] = ["a", "odd", "c"].map(|name| skwir.file(name));
    skwir.shelve(&[&a, &odd, &c]);
    until("the others are taken", || {
        desktop.paths() == [a.clone(), c.clone()] && skwir.settled()
    });
    assert_eq!(skwir.paths(), [a.clone(), c.clone(), odd.clone()]);
    // Under a name it takes, it is told again; and one it takes, given a
    // name it doesn't, is off its shelf.
    let even = skwir.rename(&odd, "even");
    one(&skwir, &desktop, &[&a, &even, &c]);
    let odder = skwir.rename(&a, "odder");
    until("off there", || {
        desktop.paths() == [c.clone(), even.clone()] && skwir.settled()
    });
    assert_eq!(skwir.paths(), [c, even, odder]);
}

/// The desktop's shelf there first, later, gone and back: joined, a file
/// on both once, nothing lost of either, and what was done meanwhile told.
#[test]
fn a_shelf_that_comes_later_is_joined_and_one_that_goes_loses_nothing() {
    let Some(bus) = Bus::new() else { return };
    let skwir = Skwir::start(&bus.address);
    let [a, b, c, d, e] = ["a", "b", "c", "d", "e"].map(|name| skwir.file(name));
    skwir.shelve(&[&a, &b]);
    let fake = Fake::default();
    {
        let mut held = fake.held.lock();
        held.put(&b);
        held.put(&c);
    }
    until("nobody serves one", || skwir.costs_nothing());
    let desktop = Desktop::serve(&bus.address, fake.clone());
    // Seen as the window comes to the front.
    skwir.look();
    one(&skwir, &desktop, &[&a, &b, &c]);

    // Gone: Skwir keeps them all, and goes on by itself.
    drop(desktop);
    until("seen gone", || {
        let s = skwir.shelf.lock();
        let desk = s.desk.as_ref().unwrap();
        !desk.turn.lock().runs && desk.read.lock().owner.is_none()
    });
    assert_eq!(skwir.paths(), [a.clone(), b.clone(), c.clone()]);
    skwir.take_off(&a);
    let moved = skwir.rename(&c, "c2");
    skwir.shelve(&[&d]);

    // Back with what it held, one more, and one taken off there since:
    // of two shelves joined, no file is lost.
    {
        let mut held = fake.held.lock();
        held.put(&e);
        let b = uri::file_uri(&b);
        held.items.retain(|(_, uri)| *uri != b);
        held.asked.clear();
    }
    let desktop = Desktop::serve(&bus.address, fake.clone());
    one(&skwir, &desktop, &[&b, &moved, &d, &e]);

    // Started again with other ids for the same files.
    drop(desktop);
    let other = Fake::default();
    {
        let mut held = other.held.lock();
        held.next = 1;
        held.put(&e);
        held.put(&d);
    }
    let desktop = Desktop::serve(&bus.address, other);
    one(&skwir, &desktop, &[&b, &moved, &d, &e]);
    assert_eq!(desktop.asked(), ["add 2"]);
}

/// A service that hangs holds nothing of Skwir's, and is asked again once
/// it is well.
#[test]
fn a_desktop_that_hangs_holds_nothing_up() {
    let Some(bus) = Bus::new() else { return };
    let fake = Fake::default();
    fake.hangs.store(true, Ordering::Relaxed);
    let desktop = Desktop::serve(&bus.address, fake.clone());
    let skwir = Skwir::start(&bus.address);
    let (a, b) = (skwir.file("a"), skwir.file("b"));
    let begun = Instant::now();
    skwir.shelve(&[&a, &b]);
    skwir.take_off(&a);
    assert!(
        begun.elapsed() < Duration::from_secs(2),
        "the window never waits: {:?}",
        begun.elapsed()
    );
    until("a call gave up", || {
        begun.elapsed() > PATIENCE + Duration::from_millis(500)
    });
    fake.hangs.store(false, Ordering::Relaxed);
    one(&skwir, &desktop, &[&b]);

    // Put away while it hangs: at once, and nothing is taken off there.
    fake.hangs.store(true, Ordering::Relaxed);
    skwir.shelve(&[&a]);
    let begun = Instant::now();
    assert!(skwir.app.plugins.set_enabled("shelf", false, &skwir.app));
    assert!(begun.elapsed() < Duration::from_secs(2));
    fake.hangs.store(false, Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(200));
    assert!(desktop.paths().contains(&b));

    // Turned on again it shows what the desktop holds, once it is shown.
    assert!(skwir.app.plugins.set_enabled("shelf", true, &skwir.app));
    let _shown = skwir.open();
    until("shown again", || skwir.paths().contains(&b));
}

/// The setting: off, each shelf is its own from there on; on again, they
/// are joined.
#[test]
fn the_setting_keeps_the_shelf_skwir_s_own() {
    let Some(bus) = Bus::new() else { return };
    let desktop = Desktop::serve(&bus.address, Fake::default());
    let skwir = Skwir::start(&bus.address);
    let [a, b, c] = ["a", "b", "c"].map(|name| skwir.file(name));
    skwir.shelve(&[&a]);
    one(&skwir, &desktop, &[&a]);
    skwir.share(false);
    until("no longer shared", || skwir.shelf.lock().desk.is_none());
    skwir.shelve(&[&b]);
    desktop.change(|held| {
        held.put(&c);
    });
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(skwir.paths(), [a.clone(), b.clone()]);
    assert_eq!(desktop.paths(), [a.clone(), c.clone()]);
    skwir.share(true);
    one(&skwir, &desktop, &[&a, &b, &c]);
}

/// Two Skwirs and the desktop, all changing at once: one shelf in the end,
/// and quiet.
#[test]
fn two_skwirs_and_the_desktop_come_to_one_shelf() {
    let Some(bus) = Bus::new() else { return };
    let desktop = Desktop::serve(&bus.address, Fake::default());
    let (one_, two) = (Skwir::start(&bus.address), Skwir::start(&bus.address));
    let both = one_.file("both");
    let mine: Vec<PathBuf> = (0..40).map(|n| one_.file(&format!("one {n}"))).collect();
    let theirs: Vec<PathBuf> = (0..40).map(|n| two.file(&format!("two {n}"))).collect();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            one_.shelve(&[&both]);
            for path in &mine {
                one_.shelve(&[path]);
            }
            for path in &mine[..20] {
                one_.take_off(path);
            }
        });
        scope.spawn(|| {
            two.shelve(&[&both]);
            for path in &theirs {
                two.shelve(&[path]);
            }
        });
        let there = one_.file("there");
        desktop.change(|held| {
            held.put(&there);
        });
    });
    let renamed = one_.rename(&mine[30], "renamed");
    let there = one_.files.join("there");
    let mut paths: Vec<&Path> = vec![&both, &renamed, &there];
    paths.extend(
        mine[20..]
            .iter()
            .filter(|path| **path != mine[30])
            .map(PathBuf::as_path),
    );
    paths.extend(theirs.iter().map(PathBuf::as_path));
    one(&one_, &desktop, &paths);
    one(&two, &desktop, &paths);
    let asked = desktop.asked().len();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(desktop.asked().len(), asked, "nobody answers anybody");
}

/// Five thousand files, from either side.
#[test]
fn five_thousand_files_are_shared_in_a_few_calls() {
    const N: usize = 5_000;
    let Some(bus) = Bus::new() else { return };
    let fake = Fake::default();
    let skwir = Skwir::start(&bus.address);
    let paths: Vec<PathBuf> = (0..N).map(|n| skwir.file(&format!("{n:04}"))).collect();
    {
        let mut held = fake.held.lock();
        for path in &paths[N / 2..] {
            held.put(path);
        }
    }
    let half: Vec<&Path> = paths[..N / 2].iter().map(PathBuf::as_path).collect();
    let desktop = Desktop::serve(&bus.address, fake);
    skwir.shelve(&half);
    let all: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    one(&skwir, &desktop, &all);
    assert_eq!(desktop.asked().len(), (N / 2).div_ceil(ADDED));
    skwir.app.dispatch(&Invocation::new("shelf.clear")).unwrap();
    one(&skwir, &desktop, &[]);
    assert_eq!(desktop.asked().last().unwrap(), &format!("remove {N}"));
    assert!(
        desktop.fake.held.lock().lists < 20,
        "each change is not read apart"
    );
}

/// What is not there is not shown, and is left on the desktop: its drive
/// may come back, and it is looked for as the shelf is shown.
#[test]
fn a_file_that_is_away_stays_on_the_desktop() {
    let Some(bus) = Bus::new() else { return };
    let desktop = Desktop::serve(&bus.address, Fake::default());
    let skwir = Skwir::start(&bus.address);
    let (away, here) = (skwir.files.join("away"), skwir.file("here"));
    let shown = skwir.open();
    desktop.change(|held| {
        held.put(&away);
        held.put(&here);
        held.items.push((77, "https://example.org/a".into()));
        held.items.push((78, "file://elsewhere/tmp/a".into()));
    });
    until("what is here is shown", || {
        skwir.paths() == [here.clone()] && skwir.settled()
    });
    assert!(desktop.asked().is_empty());

    drop(shown);
    std::fs::write(&away, "back").unwrap();
    let shown = skwir.open();
    until("looked for again", || skwir.paths().len() == 2);

    // Found gone as it is read: off Skwir's shelf, not off the desktop's.
    std::fs::remove_file(&here).unwrap();
    let id = skwir
        .shelf
        .lock()
        .items
        .iter()
        .find(|item| item.path == here)
        .unwrap()
        .id;
    shown.hydrate(&[id], Priority::Visible);
    until("off the shelf", || skwir.paths() == [away.clone()]);
    until("nothing to tell", || skwir.settled());
    assert!(desktop.asked().is_empty());
    assert!(desktop.paths().contains(&here));
}

/// A service that does not follow a file: its old name off, its new one
/// on. One that is full: the rest stays Skwir's, not asked for ever.
#[test]
fn a_file_not_shown_is_followed_and_one_reached_two_ways_is_one_row() {
    let Some(bus) = Bus::new() else { return };
    let desktop = Desktop::serve(&bus.address, Fake::default());
    let skwir = Skwir::start(&bus.address);
    let (away, here) = (skwir.files.join("away"), skwir.file("here"));
    std::os::unix::fs::symlink(&skwir.files, skwir.files.join("link")).unwrap();
    let twin = skwir.files.join("link/here");
    let _shown = skwir.open();
    desktop.change(|held| {
        held.put(&here);
    });
    until("what is here is shown", || {
        skwir.paths() == [here.clone()] && skwir.settled()
    });
    desktop.change(|held| {
        held.put(&away);
        held.put(&twin);
    });
    until("looked at", || {
        skwir.settled() && skwir.shelf.lock().mirror.looked() == Some(3)
    });
    // One row, and neither of its paths is told as the other.
    assert_eq!(skwir.paths(), std::slice::from_ref(&here));
    assert!(desktop.asked().is_empty());

    // Back, and renamed before the shelf was opened again.
    std::fs::write(&away, "back").unwrap();
    let renamed = skwir.rename(&away, "renamed");
    until("followed there", || desktop.paths().contains(&renamed));
    until("shown", || skwir.paths().contains(&renamed));
    until("nothing to tell", || skwir.settled());
    assert!(desktop.paths().contains(&twin));
    assert_eq!(desktop.asked().len(), 1);
}

#[test]
fn what_has_no_uri_keeps_nothing_else_back() {
    let mut state = State::default();
    let odd = shelved(&mut state, 1, "/x/../odd");
    let fine = shelved(&mut state, 2, "/x/fine");
    shelved(&mut state, 3, "/");
    assert!(state.items.at_place(odd).is_some());
    assert_eq!(told(&mut state).added, [(PathBuf::from("/x/fine"), fine)]);
}

#[test]
fn a_desktop_that_takes_less_is_not_asked_for_ever() {
    let Some(bus) = Bus::new() else { return };
    let fake = Fake {
        room: Some(2),
        ..Fake::default()
    };
    fake.ignores_moves.store(true, Ordering::Relaxed);
    let desktop = Desktop::serve(&bus.address, fake);
    let skwir = Skwir::start(&bus.address);
    let [a, b, c] = ["a", "b", "c"].map(|name| skwir.file(name));
    skwir.shelve(&[&a, &b]);
    one(&skwir, &desktop, &[&a, &b]);
    let moved = skwir.rename(&a, "a2");
    one(&skwir, &desktop, &[&moved, &b]);
    skwir.shelve(&[&c]);
    until("asked once", || skwir.settled());
    let asked = desktop.asked().len();
    skwir.take_off(&b);
    until("told", || {
        desktop.paths() == [moved.clone()] && skwir.settled()
    });
    assert_eq!(skwir.paths(), [moved.clone(), c.clone()]);
    assert_eq!(desktop.asked().len(), asked + 1);
}

fn shelved(state: &mut State, n: u64, path: &str) -> u64 {
    let path = PathBuf::from(path);
    let item = ShelfItem {
        id: EntryId::at_path(skwir_core::FileId::new(1, n), &path),
        name: path.file_name().unwrap_or_default().to_owned(),
        path,
        kind: EntryKind::File,
    };
    state.items.push(item, true).unwrap()
}

/// What is to be told, once each path was looked at and is anyone's.
fn told(state: &mut State) -> Asked {
    let (round, paths) = state.unlooked();
    let anyones = |path| (path, Looked::Anyones);
    let found = paths.into_iter().map(anyones).collect();
    state.mirror.told.found(round, found);
    state.asked()
}

/// What a desktop holds, all of it listed.
fn holds(items: Vec<(u64, &str)>) -> Holds {
    Holds {
        revision: 0,
        cut: false,
        items: items
            .into_iter()
            .map(|(id, path)| (id, path.into()))
            .collect(),
    }
}

fn paths(state: &State) -> Vec<String> {
    state
        .items
        .iter()
        .map(|item| item.path.display().to_string())
        .collect()
}

/// Taken off here while the desktop was being given it: what it then says
/// it holds is taken off there, not shelved here again.
#[test]
fn a_file_taken_off_while_it_was_being_told_stays_off() {
    let shelf = Shelf::default();
    let mut s = shelf.lock();
    let place = shelved(&mut s, 1, "/f/a");
    let asked = told(&mut s);
    assert_eq!(asked.added, [(PathBuf::from("/f/a"), place)]);
    let id = s.items.iter().next().unwrap().id;
    s.forget(&[id]);
    let there = holds(vec![(5, "/f/a")]);
    let merged = s.merge(there, &asked.added, true, &shelf.tickets);
    assert!(merged.read.is_empty());
    assert_eq!(told(&mut s).off, [5]);
    // And renamed meanwhile: it is that row's still.
    let place = shelved(&mut s, 2, "/f/b");
    let asked = told(&mut s);
    s.items.at_place_mut(place).unwrap().put(Path::new("/f/c"));
    let there = holds(vec![(6, "/f/b")]);
    s.merge(there, &asked.added, true, &shelf.tickets);
    assert_eq!(
        told(&mut s).moved,
        [(6, PathBuf::from("/f/b"), PathBuf::from("/f/c"))]
    );
    assert_eq!(paths(&s), ["/f/c"]);
}

/// Moved where the desktop may not be told of, and the answer to taking it
/// off there lost: it stays on Skwir's shelf.
#[test]
fn a_file_moved_into_an_encrypted_drive_outlives_a_lost_answer() {
    let shelf = Shelf::default();
    let mut s = shelf.lock();
    let place = shelved(&mut s, 1, "/f/a");
    s.merge(holds(vec![(5, "/f/a")]), &[], true, &shelf.tickets);
    s.items
        .at_place_mut(place)
        .unwrap()
        .put(Path::new("/vault/a"));
    let (round, unlooked) = s.unlooked();
    let private = |path| (path, Looked::Private);
    s.mirror
        .told
        .found(round, unlooked.into_iter().map(private).collect());
    let asked = s.asked();
    assert_eq!((asked.off.as_slice(), asked.moved.len()), (&[5][..], 0));
    s.taking_off(&asked.off);
    // Not done yet, it is asked again; done, only the answer never came.
    s.merge(holds(vec![(5, "/f/a")]), &[], true, &shelf.tickets);
    assert_eq!(s.asked(), asked);
    s.taking_off(&asked.off);
    s.merge(holds(Vec::new()), &[], true, &shelf.tickets);
    assert_eq!(paths(&s), ["/vault/a"]);
    assert!(s.asked().is_empty());
}

/// Renamed here while it is still looked at: the desktop is told, and it is
/// looked at under its new name, or under the old once that is back.
#[test]
fn a_file_renamed_while_it_is_looked_at_is_followed() {
    let shelf = Shelf::default();
    let mut s = shelf.lock();
    let rename = |from: &str, to: &str| {
        [skwir_core::op::Change::Rename {
            from: from.into(),
            to: to.into(),
        }]
    };
    let merged = s.merge(holds(vec![(5, "/f/a")]), &[], false, &shelf.tickets);
    assert_eq!(merged.read, [(5, "/f/a".into())]);
    let there = rename("/f/a", "/f/b");
    assert!(s.follow_missing(&Follow::new(&there)).back.is_empty());
    // What was found at the old name says nothing of it.
    s.found(vec![(5, "/f/a".into(), None)], &shelf.tickets);
    let back = rename("/f/b", "/f/a");
    let back = s.follow_missing(&Follow::new(&back));
    assert_eq!(back.back, [(5, "/f/a".into())]);
    assert!(told(&mut s).is_empty());

    s.follow_missing(&Follow::new(&there));
    let asked = told(&mut s);
    assert_eq!(asked.moved, [(5, "/f/a".into(), "/f/b".into())]);
    s.followed(&asked.moved, &[Became::Held(5)]);
    let merged = s.merge(holds(vec![(5, "/f/b")]), &[], true, &shelf.tickets);
    assert_eq!(merged.read, [(5, "/f/b".into())]);
    assert!(told(&mut s).is_empty());
}

/// Moved on the desktop, the row follows; moved on both at once, it stays
/// where it is here and the desktop is told.
#[test]
fn a_move_there_is_followed_and_one_here_stands() {
    let shelf = Shelf::default();
    let mut s = shelf.lock();
    let (a, b) = (shelved(&mut s, 1, "/f/a"), shelved(&mut s, 2, "/f/b"));
    let asked = told(&mut s);
    let there = holds(vec![(1, "/f/a"), (2, "/f/b")]);
    s.merge(there, &asked.added, true, &shelf.tickets);
    assert!(told(&mut s).is_empty());
    s.items.at_place_mut(b).unwrap().put(Path::new("/here/b"));
    let there = holds(vec![(1, "/there/a"), (2, "/there/b")]);
    let merged = s.merge(there, &[], true, &shelf.tickets);
    assert_eq!(merged.moved.len(), 1);
    assert_eq!(
        s.items.at_place(a).unwrap().item.path,
        Path::new("/there/a")
    );
    assert_eq!(
        told(&mut s).moved,
        [(2, PathBuf::from("/there/b"), PathBuf::from("/here/b"))]
    );
}

/// A file the desktop holds twice is one item here, off once both are.
#[test]
fn a_file_the_desktop_holds_twice_is_one() {
    let shelf = Shelf::default();
    let mut s = shelf.lock();
    let place = shelved(&mut s, 1, "/f/a");
    let twice = holds(vec![(1, "/f/a"), (2, "/f/a")]);
    s.merge(twice, &[], false, &shelf.tickets);
    assert!(told(&mut s).is_empty());
    s.merge(holds(vec![(2, "/f/a")]), &[], true, &shelf.tickets);
    assert!(s.items.at_place(place).is_some());
    s.merge(holds(Vec::new()), &[], true, &shelf.tickets);
    assert!(paths(&s).is_empty());
}

/// Any order of changes on either side, with answers lost on the way,
/// comes to one shelf in a few rounds.
#[test]
fn any_order_of_changes_comes_to_one_shelf() {
    static NODES: AtomicUsize = AtomicUsize::new(1);
    // A small generator of its own: the same runs each time.
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut any = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    for _ in 0..400 {
        let shelf = Shelf::default();
        let mut s = shelf.lock();
        let mut there: Vec<(u64, PathBuf)> = Vec::new();
        let (mut next, mut known) = (0, false);
        let mut read_first = false;
        let mut given: Vec<(PathBuf, u64)> = Vec::new();
        // A desktop some of whose drives do not answer now and then.
        let apply = |there: &mut Vec<(u64, PathBuf)>, next: &mut u64, asked: &Asked, deaf: u64| {
            let hears = |id: u64| deaf == 0 || !id.is_multiple_of(deaf);
            there.retain(|(id, _)| !asked.off.contains(id));
            let mut moved = Vec::new();
            for (id, from, to) in &asked.moved {
                let held = there.iter_mut().find(|(_, path)| path == from);
                moved.push(match held {
                    _ if !hears(*id) => Became::Unreachable,
                    Some((_, path)) => {
                        path.clone_from(to);
                        Became::Held(*id)
                    }
                    None => Became::Unheld,
                });
            }
            let mut added = Vec::new();
            for (path, place) in &asked.added {
                let held = there.iter().find(|(_, held)| held == path);
                added.push(match held {
                    Some((id, _)) => Became::Held(*id),
                    None if !hears(*place) => Became::Unreachable,
                    None => {
                        *next += 1;
                        there.push((*next, path.clone()));
                        Became::Held(*next)
                    }
                });
            }
            (moved, added)
        };
        let sync = |s: &mut State,
                    there: &mut Vec<(u64, PathBuf)>,
                    next: &mut u64,
                    known: &mut bool,
                    read_first: &mut bool,
                    given: &mut Vec<(PathBuf, u64)>,
                    lost: bool,
                    deaf: u64| {
            if *known && !*read_first {
                let asked = told(s);
                let (moved, added) = apply(there, next, &asked, deaf);
                if lost {
                    // As a failed call: what is there is read first.
                    given.extend(asked.added);
                    *read_first = true;
                    return;
                }
                s.taken_off(&asked.off);
                s.followed(&asked.moved, &moved);
                assert!(s.given(&asked.added, &added).is_empty());
            }
            let holds = Holds {
                items: there.clone(),
                ..Holds::default()
            };
            let merged = s.merge(holds, given, *known, &shelf.tickets);
            given.clear();
            (*known, *read_first) = (true, false);
            let looked = merged
                .read
                .into_iter()
                .map(|(id, path)| {
                    let node = NODES.fetch_add(1, Ordering::Relaxed) as u64;
                    let entry = Entry::new(
                        EntryId::at_path(skwir_core::FileId::new(2, node), &path),
                        path.file_name().unwrap(),
                        EntryKind::File,
                    );
                    (id, path, Some(entry))
                })
                .collect();
            s.found(looked, &shelf.tickets);
        };
        for _ in 0..30 {
            let path = PathBuf::from(format!("/f/{}", any(8)));
            match any(7) {
                0 | 1 => {
                    if !s.items.iter().any(|item| item.path == path) {
                        let node = NODES.fetch_add(1, Ordering::Relaxed) as u64;
                        shelved(&mut s, node, &path.display().to_string());
                    }
                }
                2 => {
                    let id = s.items.iter().next().map(|item| item.id);
                    s.forget(&id.into_iter().collect::<Vec<_>>());
                }
                3 => {
                    // Renamed to a name nothing had.
                    let to = PathBuf::from(format!("/m/{}", any(1 << 40)));
                    let place = s.items.places().last().map(|(place, _)| place);
                    if let Some(place) = place {
                        s.items.at_place_mut(place).unwrap().put(&to);
                    }
                }
                4 => {
                    if !there.iter().any(|(_, held)| *held == path) {
                        next += 1;
                        there.push((next, path));
                    }
                }
                5 => {
                    there.pop();
                }
                _ => {
                    let (lost, deaf) = (any(3) == 0, any(4));
                    sync(
                        &mut s,
                        &mut there,
                        &mut next,
                        &mut known,
                        &mut read_first,
                        &mut given,
                        lost,
                        deaf,
                    );
                }
            }
        }
        let mut rounds = 0;
        // Every drive answers in the end.
        s.ask_late();
        loop {
            sync(
                &mut s,
                &mut there,
                &mut next,
                &mut known,
                &mut read_first,
                &mut given,
                false,
                0,
            );
            if told(&mut s).is_empty() {
                break;
            }
            rounds += 1;
            assert!(rounds < ROUNDS, "it settles");
        }
        let mut here = paths(&s);
        let mut held: Vec<String> = there
            .iter()
            .map(|(_, path)| path.display().to_string())
            .collect();
        here.sort();
        held.sort();
        assert_eq!(here, held);
    }
}

/// A list cut short takes nothing off: what is not on it may still be
/// there.
#[test]
fn a_list_cut_short_takes_nothing_off() {
    let shelf = Shelf::default();
    let mut s = shelf.lock();
    let place = shelved(&mut s, 1, "/f/a");
    shelved(&mut s, 2, "/f/b");
    let all = holds(vec![(1, "/f/a"), (2, "/f/b")]);
    s.merge(all, &[], false, &shelf.tickets);
    let cut = |items| Holds {
        cut: true,
        ..holds(items)
    };
    s.merge(cut(vec![(1, "/f/a")]), &[], true, &shelf.tickets);
    assert_eq!(paths(&s), ["/f/a", "/f/b"]);
    assert!(told(&mut s).is_empty(), "nor is it told again");
    // What the user does with one not listed is told all the same.
    let id = s.items.iter().nth(1).unwrap().id;
    s.forget(&[id]);
    assert_eq!(told(&mut s).off, [2]);
    s.taken_off(&[2]);
    assert!(told(&mut s).is_empty());
    // Whole, it says what is off.
    s.merge(holds(Vec::new()), &[], true, &shelf.tickets);
    assert!(paths(&s).is_empty() && s.items.at_place(place).is_none());
}

/// More on the desktop's shelf than it lists: what falls off the end of
/// the list stays on Skwir's.
#[test]
fn a_shelf_past_what_is_listed_loses_nothing() {
    let Some(bus) = Bus::new() else { return };
    let fake = Fake {
        lists: Some(3),
        ..Fake::default()
    };
    let desktop = Desktop::serve(&bus.address, fake);
    let skwir = Skwir::start(&bus.address);
    let [a, b, c, d] = ["a", "b", "c", "d"].map(|name| skwir.file(name));
    skwir.shelve(&[&a, &b, &c]);
    one(&skwir, &desktop, &[&a, &b, &c]);
    // Dropped there first of all, it pushes one off the list.
    let lists = desktop.fake.held.lock().lists;
    desktop.change(|held| {
        held.put(&d);
        held.items.rotate_right(1);
    });
    one(&skwir, &desktop, &[&a, &b, &c, &d]);
    assert!(desktop.fake.held.lock().lists > lists);
    assert_eq!(desktop.asked(), ["add 3"]);
    skwir.take_off(&c);
    one(&skwir, &desktop, &[&a, &b, &d]);
}

/// A file on an encrypted drive is never told to the desktop, and one
/// moved into such a drive is taken off its shelf (ADR-172).
#[test]
fn files_on_an_encrypted_drive_stay_skwir_s_own() {
    let Some(bus) = Bus::new() else { return };
    let desktop = Desktop::serve(&bus.address, Fake::default());
    let skwir = Skwir::start(&bus.address);
    let vault = skwir.files.join("vault");
    std::fs::create_dir(&vault).unwrap();
    skwir
        .app
        .cache
        .keeper()
        .stand_in_at([(vault.clone(), "drive".to_owned())]);
    let [a, b, secret] = ["a", "b", "vault/diary"].map(|name| skwir.file(name));
    skwir.shelve(&[&a, &secret, &b]);
    let holds = |here: &[&Path], there: &[&Path]| {
        until("as told", || {
            skwir.settled() && skwir.paths() == here && desktop.paths() == there
        });
    };
    holds(&[&a, &b, &secret], &[&a, &b]);

    let moved = skwir.move_to(&a, &vault);
    holds(&[&b, &moved, &secret], &[&b]);
    assert_eq!(desktop.asked(), ["add 2", "remove 1"]);
    let renamed = skwir.rename(&secret, "diary 2");
    holds(&[&b, &moved, &renamed], &[&b]);
    assert_eq!(desktop.asked().len(), 2, "nor by its new name");
    // Out of it, it is a file as any other.
    let out = skwir.move_to(&moved, &skwir.files);
    holds(&[&out, &b, &renamed], &[&out, &b]);

    // The drive is locked and unlocked: looked at anew, and still private.
    skwir.app.cache.keeper().mounts_changed();
    std::thread::sleep(Duration::from_millis(200));
    holds(&[&out, &b, &renamed], &[&out, &b]);
    // One the user keeps as any other's (as told by who asks).
    skwir.app.cache.keeper().stand_in_at([]);
    skwir.app.cache.keeper().mounts_changed();
    one(&skwir, &desktop, &[&out, &b, &renamed]);
}

/// A file on a drive that does not answer the desktop holds back no other
/// change, and is told once the drive answers.
#[test]
fn a_drive_that_does_not_answer_holds_no_other_file_back() {
    let Some(bus) = Bus::new() else { return };
    let fake = Fake::default();
    let desktop = Desktop::serve(&bus.address, fake.clone());
    let skwir = Skwir::start(&bus.address);
    let [a, b, c, far] = ["a", "b", "c", "far"].map(|name| skwir.file(name));
    skwir.shelve(&[&a, &b]);
    one(&skwir, &desktop, &[&a, &b]);
    *fake.unreachable.lock() = Some("far");
    // Added, renamed to and taken off, all at once.
    let b2 = skwir.rename(&b, "far b");
    skwir.shelve(&[&far, &c]);
    skwir.take_off(&a);
    until("the others are told", || {
        desktop.paths() == [b.clone(), c.clone()]
    });
    // While it is waited for, a change is told at once.
    let d = skwir.file("d");
    let begun = Instant::now();
    skwir.shelve(&[&d]);
    until("told", || desktop.paths().contains(&d));
    skwir.take_off(&c);
    until("taken off", || !desktop.paths().contains(&c));
    assert!(begun.elapsed() < PATIENCE, "{:?}", begun.elapsed());
    assert_eq!(skwir.paths(), [d.clone(), far.clone(), b2.clone()]);

    // Nor is the drive asked at every turn meanwhile, only now and then.
    std::thread::sleep(Duration::from_millis(300));
    let asked = desktop.asked();
    assert!(asked.len() < 10, "{asked:?}");

    *fake.unreachable.lock() = None;
    one(&skwir, &desktop, &[&b2, &far, &d]);
}

/// Without a shelf of the desktop's, nothing is kept or waited for; with
/// nothing on Skwir's, nobody is even asked.
#[test]
fn no_shelf_of_the_desktop_s_costs_nothing() {
    let Some(bus) = Bus::new() else { return };
    let skwir = Skwir::start(&bus.address);
    let made = || skwir.made.load(Ordering::Relaxed);
    skwir.look();
    // A plan that touches nothing shelved is no reason to ask.
    let a = skwir.file("a");
    let a = skwir.rename(&a, "a2");
    std::thread::sleep(Duration::from_millis(200));
    assert!(skwir.costs_nothing());
    assert_eq!(made(), 0, "an empty shelf asks nobody");

    skwir.shelve(&[&a]);
    until("asked once", || made() == 1 && skwir.costs_nothing());
    skwir.look();
    until("asked again", || made() == 2 && skwir.costs_nothing());

    // Emptied, it asks no more, but for a listing that shows it.
    skwir.take_off(&a);
    until("nothing is left", || skwir.costs_nothing());
    let before = made();
    skwir.look();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(made(), before);
    let b = skwir.file("b");
    let fake = Fake::default();
    fake.held.lock().put(&b);
    let desktop = Desktop::serve(&bus.address, fake);
    let shown = skwir.open();
    one(&skwir, &desktop, &[&b]);
    drop(shown);
}

/// `skwir cmd` and `skwir index` have no window: whatever they do with the
/// shelf is told to nobody.
#[test]
fn a_skwir_without_a_window_shares_nothing() {
    let Some(bus) = Bus::new() else { return };
    let fake = Fake::default();
    let skwir = Skwir::without_window(&bus.address);
    let [a, b] = ["a", "b"].map(|name| skwir.file(name));
    fake.held.lock().put(&b);
    let desktop = Desktop::serve(&bus.address, fake.clone());
    skwir.shelve(&[&a]);
    let shown = skwir.open();
    skwir.rename(&a, "a2");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(skwir.made.load(Ordering::Relaxed), 0);
    assert_eq!(fake.came.load(Ordering::Relaxed), 0);
    assert_eq!(desktop.paths(), [b]);
    assert!(skwir.costs_nothing());
    drop(shown);
}
