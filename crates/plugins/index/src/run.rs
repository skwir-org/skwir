//! The harvest's settings, its runs and its commands (ADR-089, ADR-092).
//!
//! The roots are the user's folders by default (`index.roots`); what the
//! exclusions keep from the index is left out (ADR-125). Indexing in the
//! background is off by default (`index.background`): with it on, a run
//! starts a while after the window opens and again every quarter of an
//! hour while it stays open, on a thread of its own, reading only while
//! the user leaves the window alone, the machine is not busy, not on
//! battery (unless Always) and not short of memory. `index.build` reads
//! now, whatever the setting.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::{NoArgs, Outcome, Topic};
use skwir_core::coverage::Proof;
use skwir_core::entry::keys;
use skwir_core::harvest::{Always, Pace, Paused, Run, Scope, Status, Summary};
use skwir_core::settings::{SettingSpec, page, section};
use skwir_core::words;

use crate::ID;

pub(crate) const BACKGROUND: &str = "index.background";
pub(crate) const ROOTS: &str = "index.roots";
pub(crate) const MAX_MB: &str = "index.max_mb";
pub(crate) const ROOM_MB: &str = "index.mb";

/// How long after the window opens a background run starts: nothing is
/// read while the window comes up (ADR-128).
const FIRST_AFTER: Duration = Duration::from_secs(60);
/// How long between two background runs while the window stays open.
const EVERY: Duration = Duration::from_mins(15);
/// No input for this long before a batch is read.
const QUIET: Duration = Duration::from_secs(2);

/// The runs of this program, and what the user paused.
#[derive(Default)]
pub(crate) struct Runner {
    /// The Index page's list, told when what a run found changed.
    pub(crate) folders: Arc<crate::folders::Folders>,
    /// Held while a window of Skwir's runs: a run without a window that
    /// finds it held leaves the harvest to the window (ADR-089, 4).
    window: Mutex<Option<std::fs::File>>,
    /// Every run's token (the background's, Index Now's): cancelled when
    /// the plugin is turned off (`stop`).
    runs: Mutex<Option<CancelToken>>,
    /// The background runs' token, a child of `runs`: cancelled when the
    /// setting changes, or Index Now takes their place.
    background: Mutex<Option<CancelToken>>,
    /// Paused by the user (`index.pause`): no batch is read until resumed.
    paused: Arc<AtomicBool>,
}

impl Runner {
    /// Start or stop the background runs as the setting says now; the
    /// record of each root read back first, on the runs' thread.
    pub(crate) fn follow_settings(self: &Arc<Self>, app: &App) {
        let room = room_bytes(app);
        app.fields.set_room(keys::TEXT, room);
        // A check proves its root until the next run's ends, give or take.
        app.harvest.proves_for(EVERY * 2);
        if let Some(before) = self.background.lock().take() {
            before.cancel();
        }
        let mode = background(app);
        let cancel = self.runs(app).child();
        *self.background.lock() = Some(cancel.clone());
        let weak = app.weak();
        let runner = Arc::clone(self);
        let spawned = std::thread::Builder::new()
            .name("skwir-harvest".into())
            .spawn(move || runner.background_runs(&weak, mode, &cancel));
        if let Err(error) = spawned {
            tracing::warn!(%error, "the harvest's thread did not start");
        }
    }

    fn background_runs(&self, weak: &Weak<App>, mode: Mode, cancel: &CancelToken) {
        skwir_core::harvest::lower_this_thread();
        // What each root's record says, as of when it was made.
        {
            let Some(app) = weak.upgrade() else {
                return;
            };
            app.harvest.settings_roots(settings_roots(&app));
            app.harvest.read_back(&roots(&app), &slot(&app));
            self.folders.source.changed();
            app.wake();
        }
        if mode == Mode::Off {
            return;
        }
        let mut wait = FIRST_AFTER;
        loop {
            // Released meanwhile where asked: what an index built here and
            // let go of later stays with this thread until it releases.
            if skwir_core::scheduler::wait_releasing(cancel, wait) {
                return;
            }
            let Some(app) = weak.upgrade() else {
                return;
            };
            // A window of this program runs (its run's thread is the
            // window's): held, if a window was not looked at yet.
            self.hold_window(&app);
            let pace = WindowPace {
                app: weak.clone(),
                always: mode == Mode::Always,
                paused: Arc::clone(&self.paused),
            };
            run_now(&app, &pace, cancel);
            self.folders.source.changed();
            drop(app);
            wait = EVERY;
        }
    }

    /// Hold the lock that says a window of Skwir runs, where it is free:
    /// taken when a window of this program is looked at, and before each
    /// background run, tried again each time. A program without a window
    /// (`skwir index`, which registers the plugin too) never takes it, so a
    /// window starting meanwhile is never kept from it (ADR-089, 4).
    pub(crate) fn hold_window(&self, app: &App) {
        let mut window = self.window.lock();
        if window.is_none() {
            *window = window_lock(app).filter(|file| file.try_lock().is_ok());
        }
    }

    /// Every run's token: the one runs share until the plugin is turned
    /// off.
    fn runs(&self, app: &App) -> CancelToken {
        self.runs
            .lock()
            .get_or_insert_with(|| app.lifetime().child())
            .clone()
    }

    /// Stop every run of this program (the background's, Index Now's):
    /// the plugin is turned off, or `skwir index` runs alone.
    pub(crate) fn stop(&self) {
        if let Some(runs) = self.runs.lock().take() {
            runs.cancel();
        }
        self.background.lock().take();
        self.window.lock().take();
    }

    /// Read the indexed folders now, or `only` among them, whatever the
    /// background setting says, on a thread of its own: in place of a
    /// background run under way, which gives way to it and starts again
    /// after.
    ///
    /// # Errors
    /// `only` is not among the folders indexed, or no thread could start.
    fn build_now(self: &Arc<Self>, app: &App, only: Option<&Path>) -> anyhow::Result<()> {
        // The whole scope, even for one folder: what the indexes keep for
        // the others stays theirs (`Indexer::roots`).
        let scope = scope(app);
        app.harvest.settings_roots(settings_roots(app));
        if let Some(only) = only {
            anyhow::ensure!(
                scope.roots.iter().any(|root| root == only),
                words!(
                    index_build_not_indexed = "{ $folder } is not among the folders indexed",
                    folder = only.display().to_string(),
                    note = "Said to an agent or a script that asked to index one folder now. folder: the folder as it was given."
                )
            );
        }
        let only = only.map(Path::to_path_buf);
        if let Some(background) = self.background.lock().take() {
            background.cancel();
        }
        let cancel = self.runs(app).child();
        let weak = app.weak();
        let runner = Arc::clone(self);
        std::thread::Builder::new()
            .name("skwir-index-now".into())
            .spawn(move || {
                skwir_core::harvest::lower_this_thread();
                let Some(app) = weak.upgrade() else {
                    return;
                };
                let slot = slot(&app);
                app.harvest.run(&Run {
                    scope: &scope,
                    fields: &app.fields,
                    slot: &slot,
                    pace: &Always,
                    cancel: &cancel,
                    names: Some(&app.names),
                    only: only.as_deref(),
                });
                runner.folders.source.changed();
                app.wake();
                // The background runs again as the setting says, unless
                // the plugin was turned off meanwhile.
                if !cancel.is_cancelled() {
                    runner.follow_settings(&app);
                }
            })?;
        Ok(())
    }

    /// Run as `skwir index` does, without a window: let go of what says a
    /// window runs, stop the background runs, read every root as the
    /// session's idle signal allows, and say what was done.
    pub(crate) fn windowless(&self, app: &App) -> Summary {
        self.stop();
        skwir_core::harvest::lower_this_thread();
        app.harvest.settings_roots(settings_roots(app));
        app.harvest.read_back(&roots(app), &slot(app));
        let away = skwir_platform::idle::Away::watch(AWAY);
        let source = away.as_ref().map(skwir_platform::idle::Away::source);
        tracing::info!(?source, "the session's idle signal (none: nothing is read)");
        let pace = WindowlessPace {
            window: window_lock(app),
            session: Mutex::new(away.map(|away| Box::new(away) as Box<dyn Session>)),
            waited: Mutex::new(None),
            patience: WINDOWLESS_WAIT,
            machine,
        };
        let summary = run_now(app, &pace, &app.lifetime().child());
        self.folders.source.changed();
        summary
    }
}

/// The file whose lock a window holds while it runs.
fn window_lock(app: &App) -> Option<std::fs::File> {
    let folder = slot(app).folder("harvest");
    std::fs::create_dir_all(&folder).ok()?;
    std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join("window.lock"))
        .ok()
}

/// How long a run without a window waits for the user to leave the
/// session alone before it gives up until its next start.
const WINDOWLESS_WAIT: Duration = Duration::from_mins(10);

/// How long without input the session counts as left alone, for a run
/// without a window: the compositor's notice is asked for it; X11's,
/// macOS's and Windows' time since the last input are compared with it;
/// logind's hint keeps the desktop's own delay.
const AWAY: Duration = Duration::from_mins(1);

/// Whether the user is away from the session, as a run without a window
/// asks it (`skwir_platform::idle`, a stand-in in tests).
trait Session: Send {
    /// `None` once the signal went (the session ended).
    fn away(&mut self) -> Option<bool>;
}

impl Session for skwir_platform::idle::Away {
    fn away(&mut self) -> Option<bool> {
        self.is_away()
    }
}

/// The pace without a window (ADR-089, 4): the session's idle signal is
/// the only sign of the user; where none can be read, nothing is read.
/// A window that opens takes the harvest over.
struct WindowlessPace {
    window: Option<std::fs::File>,
    /// The session's idle signal: `None` where none answers, or once it
    /// went.
    session: Mutex<Option<Box<dyn Session>>>,
    /// Since when it waits for the session to be idle.
    waited: Mutex<Option<std::time::Instant>>,
    /// How long it waits so before the run ends.
    patience: Duration,
    /// What the machine says of reading now ([`machine`]).
    machine: fn(bool) -> Result<(), Paused>,
}

impl Pace for WindowlessPace {
    fn may_read(&self) -> Result<(), Paused> {
        // A window holds the lock: the window's harvest goes on.
        if let Some(window) = &self.window {
            if window.try_lock().is_err() {
                return Err(Paused::Off);
            }
            let _ = window.unlock();
        }
        let away = {
            let mut session = self.session.lock();
            let away = session.as_mut().and_then(|session| session.away());
            if away.is_none() {
                // Gone for good: nothing more is asked of it.
                *session = None;
            }
            away
        };
        match away {
            None => Err(Paused::NoIdleSignal),
            Some(false) => {
                let mut waited = self.waited.lock();
                let since = *waited.get_or_insert_with(std::time::Instant::now);
                if since.elapsed() > self.patience {
                    Err(Paused::Off)
                } else {
                    Err(Paused::Input)
                }
            }
            Some(true) => {
                self.waited.lock().take();
                (self.machine)(false)
            }
        }
    }
}

/// Read every root now, as `pace` allows: the run's summary.
pub(crate) fn run_now(app: &App, pace: &dyn Pace, cancel: &CancelToken) -> Summary {
    let scope = scope(app);
    app.harvest.settings_roots(settings_roots(app));
    let slot = slot(app);
    let summary = app.harvest.run(&Run {
        scope: &scope,
        fields: &app.fields,
        slot: &slot,
        pace,
        cancel,
        names: Some(&app.names),
        only: None,
    });
    app.wake();
    summary
}

/// What the background setting says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Off,
    WhileIdle,
    Always,
}

fn background(app: &App) -> Mode {
    match app.settings.get::<String>(BACKGROUND).as_deref() {
        Some("idle") => Mode::WhileIdle,
        Some("always") => Mode::Always,
        _ => Mode::Off,
    }
}

/// Where the harvest keeps each root's record.
pub(crate) fn slot(app: &App) -> skwir_core::cache::CacheSlot {
    app.cache.namespace(ID)
}

/// The room a document's text may take on disk, from its setting.
fn room_bytes(app: &App) -> u64 {
    let mb = app.settings.get::<i64>(ROOM_MB).unwrap_or(512).max(16);
    u64::try_from(mb).unwrap_or(512) << 20
}

/// The roots: the setting's, else the user's folders; then the drives
/// the user said yes to (`Harvest::asked_roots`), each but one under a
/// root already read.
pub(crate) fn roots(app: &App) -> Vec<PathBuf> {
    let mut roots = settings_roots(app);
    for asked in app.harvest.asked_roots() {
        if !roots.iter().any(|root| asked.starts_with(root)) {
            roots.push(asked);
        }
    }
    roots
}

/// The roots the settings name: the setting's, else the user's folders.
pub(crate) fn settings_roots(app: &App) -> Vec<PathBuf> {
    match app.settings.get::<Vec<String>>(ROOTS) {
        Some(roots) if !roots.is_empty() => roots.into_iter().map(PathBuf::from).collect(),
        _ => default_roots(),
    }
}

/// The user's own folders a person searches by what they hold: never the
/// home folder itself (ADR-092, 1).
fn default_roots() -> Vec<PathBuf> {
    const KINDS: [&str; 6] = [
        "documents",
        "pictures",
        "videos",
        "music",
        "desktop",
        "download",
    ];
    skwir_platform::places::user_dirs()
        .into_iter()
        .filter(|dir| KINDS.contains(&dir.kind.as_str()))
        .map(|dir| dir.path)
        .collect()
}

/// The harvest's scope as the settings say now.
pub(crate) fn scope(app: &App) -> Scope {
    let mb = app.settings.get::<i64>(MAX_MB).unwrap_or(16).max(1);
    Scope {
        roots: roots(app),
        hidden: false,
        max_bytes: u64::try_from(mb).unwrap_or(16) << 20,
        left_out: app.left_out_of_index(),
        privacy: app.privacy(),
    }
}

/// The pace while a window is open (ADR-092, 2).
struct WindowPace {
    app: Weak<App>,
    always: bool,
    paused: Arc<AtomicBool>,
}

impl Pace for WindowPace {
    fn may_read(&self) -> Result<(), Paused> {
        let Some(app) = self.app.upgrade() else {
            return Err(Paused::Off);
        };
        if self.paused.load(Ordering::Relaxed) {
            return Err(Paused::User);
        }
        if app.since_input().is_some_and(|since| since < QUIET) {
            return Err(Paused::Input);
        }
        machine(self.always)
    }
}

/// What the machine says of reading now: busy, on battery (unless
/// `always`), short of memory.
pub(crate) fn machine(always: bool) -> Result<(), Paused> {
    if signals::busy() {
        return Err(Paused::Busy);
    }
    if !always && signals::on_battery() {
        return Err(Paused::Battery);
    }
    if signals::memory_pressed() {
        return Err(Paused::Memory);
    }
    Ok(())
}

/// The machine's signals. Linux's from `/proc` and `/sys`; macOS and
/// Windows say none yet (`docs/PORTING.md`): there the harvest reads
/// whenever the user leaves the window alone.
mod signals {
    /// The last minute's load above the cores the program may use.
    #[cfg(target_os = "linux")]
    pub(super) fn busy() -> bool {
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        std::fs::read_to_string("/proc/loadavg")
            .ok()
            .and_then(|text| text.split_whitespace().next()?.parse::<f64>().ok())
            .is_some_and(|load| load >= cores as f64)
    }

    /// A battery that discharges.
    #[cfg(target_os = "linux")]
    pub(super) fn on_battery() -> bool {
        let Ok(supplies) = std::fs::read_dir("/sys/class/power_supply") else {
            return false;
        };
        supplies.flatten().any(|supply| {
            let read =
                |name: &str| std::fs::read_to_string(supply.path().join(name)).unwrap_or_default();
            read("type").trim() == "Battery" && read("status").trim() == "Discharging"
        })
    }

    /// Some task stalled on memory a tenth of the last ten seconds.
    #[cfg(target_os = "linux")]
    pub(super) fn memory_pressed() -> bool {
        std::fs::read_to_string("/proc/pressure/memory")
            .ok()
            .and_then(|text| {
                let some = text.lines().find(|line| line.starts_with("some"))?;
                let avg = some
                    .split_whitespace()
                    .find_map(|part| part.strip_prefix("avg10="))?;
                avg.parse::<f64>().ok()
            })
            .is_some_and(|share| share >= 10.0)
    }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn busy() -> bool {
        false
    }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn on_battery() -> bool {
        false
    }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn memory_pressed() -> bool {
        false
    }
}

/// The settings, on the Index page.
pub(crate) fn declare(app: &App) {
    let on_page = |spec: SettingSpec| spec.page(page::INDEX).section(section::CONTENTS_INDEX);
    app.settings.declare(on_page(SettingSpec::choice_words(
        BACKGROUND,
        words!(
            index_background = "Index in the background",
            note = "A setting's title on the Index page: whether Skwir reads the files of the indexed folders by itself, so searches by content answer at once."
        ),
        (
            words!(
                index_background_description = "Reads the indexed folders while you leave Skwir alone, so a search by content answers from the index.",
                note = "What the setting indexing in the background says."
            ),
            words!(
                index_background_description_more = "Off, files are read only when a search asks, or when you ask to index now.",
                note = "What a setting's description says after its first sentence, in its tooltip."
            ),
        ),
        "off",
        vec![
            ("off", words!(index_background_off = "Off")),
            (
                "idle",
                words!(
                    index_background_idle = "While idle",
                    note = "A choice: read files only while the user leaves the window alone, the machine is not busy and not on battery."
                ),
            ),
            (
                "always",
                words!(
                    index_background_always = "Always while open",
                    note = "A choice: read files while Skwir is open, on battery too, still pausing while the user works."
                ),
            ),
        ],
    )));
    app.settings.declare(on_page(SettingSpec::integer(
        MAX_MB,
        words!(
            index_max_mb = "Largest file read",
            note = "A setting's title: files larger than this many megabytes are not read for the index."
        ),
        (
            words!(index_max_mb_description_first = "In megabytes."),
            words!(
                index_max_mb_description_more = "A larger file is not read for the index; a search reads it when it looks.",
                note = "What a setting's description says after its first sentence, in its tooltip."
            ),
        ),
        16,
        // As far as a search reads a file (`CONTENT_LIMIT`, the query's).
        (1, i64::try_from(skwir_core::preview::WHOLE_FULL >> 20).unwrap_or(128)),
    )));
    app.settings.declare(on_page(SettingSpec::integer(
        ROOM_MB,
        words!(
            index_room_mb = "Room for what is read",
            note = "A setting's title: how many megabytes the text read of documents may take in the cache."
        ),
        (
            words!(index_room_mb_description_first = "In megabytes, in the cache."),
            words!(
                index_room_mb_description_more = "Past it, the oldest text read is let go of, and read again when needed.",
                note = "What a setting's description says after its first sentence, in its tooltip."
            ),
        ),
        512,
        (16, 65_536),
    )));
    app.settings.declare(on_page(SettingSpec::data(
        ROOTS,
        words!(
            index_roots_data = "The folders indexed: { $shape }",
            shape = "a list of folders' paths; empty, the user's own folders",
            note = "Describes a setting kept as data, for agents and scripts. { $shape } says what it holds."
        ),
        toml::Value::Array(Vec::new()),
    )));
}

/// A root's state, as `index.status` says it.
#[derive(Serialize, JsonSchema)]
struct RootStatus {
    #[schemars(with = "String")]
    root: PathBuf,
    /// "live", "checked", "as of" or "not covered".
    proof: &'static str,
    /// When it was checked, or as of when, in seconds since 1970.
    at: Option<u64>,
    read: u64,
    unread: u64,
    /// The folders left out below it.
    left_out: usize,
    running: bool,
    /// Why it waits, while it does.
    paused: Option<String>,
    /// Whether the index stopped learning, full: what it did not read then
    /// is counted in `unread`.
    full: bool,
}

fn said(root: PathBuf, status: &Status) -> RootStatus {
    let (proof, at) = match status.proof {
        Proof::Live { since } => ("live", Some(since)),
        Proof::Checked { at } => ("checked", Some(at)),
        Proof::AsOf { at } => ("as of", at),
        Proof::NotCovered(_) => ("not covered", None),
    };
    RootStatus {
        root,
        proof,
        at: at
            .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs()),
        read: status.read,
        unread: status.unread,
        left_out: status.holes.len(),
        running: status.running,
        paused: status.paused.map(|p| format!("{p:?}").to_lowercase()),
        full: status.full,
    }
}

/// A root, or every root when none is named.
#[derive(Deserialize, JsonSchema)]
struct RootArg {
    /// A folder indexed; every one when left out.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    root: Option<PathBuf>,
}

/// The commands: what each root holds, read now, pause, resume, forget.
pub(crate) fn commands(runner: &Arc<Runner>, app: &App) {
    app.commands
        .register::<NoArgs, _>(
            ID,
            Topic::Find,
            "index.status",
            words!(index_status = "Index Status"),
            words!(
                index_status_description = "Each folder indexed: whether its index is checked or as of when, the files read and not read, the folders left out, and whether it is being read"
            ),
            |_, app| {
                let roots = roots(app);
                let said: Vec<RootStatus> = roots
                    .into_iter()
                    .map(|root| {
                        let status = app.harvest.status(&root);
                        said(root, &status)
                    })
                    .collect();
                Ok(Outcome::Value(serde_json::to_value(said)?))
            },
        )
        .data();
    let r = Arc::clone(runner);
    app.commands.register::<RootArg, _>(
        ID,
        Topic::Find,
        "index.build",
        words!(index_build = "Index Now"),
        words!(
            index_build_description = "Read the indexed folders now, or the one named, whatever the background setting says; in the background, ending when done"
        ),
        move |arg, app| {
            r.build_now(app, arg.root.as_deref())?;
            Ok(Outcome::Done)
        },
    );
    let r = Arc::clone(runner);
    app.commands.register::<NoArgs, _>(
        ID,
        Topic::Find,
        "index.pause",
        words!(index_pause = "Pause Indexing"),
        words!(
            index_pause_description =
                "Read no more files for the index in the background until resumed"
        ),
        move |_, _| {
            r.paused.store(true, Ordering::Relaxed);
            Ok(Outcome::Done)
        },
    );
    let r = Arc::clone(runner);
    app.commands.register::<NoArgs, _>(
        ID,
        Topic::Find,
        "index.resume",
        words!(index_resume = "Resume Indexing"),
        words!(
            index_resume_description =
                "Read files for the index in the background again, as its setting says"
        ),
        move |_, _| {
            r.paused.store(false, Ordering::Relaxed);
            Ok(Outcome::Done)
        },
    );
    app.commands
        .register::<RootArg, _>(
            ID,
            Topic::Find,
            "index.forget",
            words!(index_forget = "Forget the Index"),
            words!(
                index_forget_description = "Let go of what was read of the indexed folders, or of the one named: read again at the next run"
            ),
            {
                let folders = Arc::clone(&runner.folders);
                move |arg, app| {
                    let roots = match arg.root {
                        Some(root) => vec![root],
                        None => roots(app),
                    };
                    forget(app, roots, &folders);
                    Ok(Outcome::Done)
                }
            },
        );
}

/// Let go of what was read of `roots`, on a worker: a forget reads and
/// writes files and waits for the indexes (`Harvest::forget_root`), and a
/// run of them under way keeps nothing it read.
pub(crate) fn forget(app: &App, roots: Vec<PathBuf>, folders: &Arc<crate::folders::Folders>) {
    let weak = app.weak();
    let folders = Arc::clone(folders);
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Background,
        "index.forget",
        app.lifetime().child(),
        move || {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let slot = slot(&app);
            for root in roots {
                app.harvest.forget_root(&root, &slot);
            }
            folders.source.changed();
            app.wake();
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A session that says what it is told, then goes.
    struct Told(Arc<Mutex<Vec<Option<bool>>>>);

    impl Session for Told {
        fn away(&mut self) -> Option<bool> {
            let mut told = self.0.lock();
            if told.is_empty() {
                None
            } else {
                told.remove(0)
            }
        }
    }

    fn pace(told: Option<&[Option<bool>]>, patience: Duration) -> WindowlessPace {
        WindowlessPace {
            window: None,
            session: Mutex::new(told.map(|told| {
                Box::new(Told(Arc::new(Mutex::new(told.to_vec())))) as Box<dyn Session>
            })),
            waited: Mutex::new(None),
            patience,
            machine: |_| Ok(()),
        }
    }

    #[test]
    fn without_a_signal_a_run_without_a_window_reads_nothing() {
        let pace = pace(None, WINDOWLESS_WAIT);
        assert_eq!(pace.may_read(), Err(Paused::NoIdleSignal));
        assert!(Paused::NoIdleSignal.ends());
    }

    #[test]
    fn it_reads_while_the_session_is_away_and_waits_while_it_is_used() {
        let pace = pace(
            Some(&[Some(false), Some(true), Some(false), Some(true)]),
            WINDOWLESS_WAIT,
        );
        assert_eq!(pace.may_read(), Err(Paused::Input));
        assert_eq!(pace.may_read(), Ok(()));
        assert_eq!(pace.may_read(), Err(Paused::Input), "the user came back");
        assert_eq!(pace.may_read(), Ok(()));
        // The signal went (the session ended): the run ends, and nothing
        // more is asked of it.
        assert_eq!(pace.may_read(), Err(Paused::NoIdleSignal));
        assert!(pace.session.lock().is_none());
    }

    #[test]
    fn a_session_used_past_its_patience_ends_the_run_until_its_next_start() {
        let pace = pace(Some(&[Some(false), Some(false)]), Duration::from_millis(20));
        assert_eq!(pace.may_read(), Err(Paused::Input));
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!(pace.may_read(), Err(Paused::Off));
    }

    #[test]
    fn the_machine_still_has_its_say_while_the_session_is_away() {
        let mut pace = pace(Some(&[Some(true)]), WINDOWLESS_WAIT);
        pace.machine = |_| Err(Paused::Busy);
        assert_eq!(pace.may_read(), Err(Paused::Busy));
    }
}
