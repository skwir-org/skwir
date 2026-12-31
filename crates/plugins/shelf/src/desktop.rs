//! One shelf with the desktop's (Linux, ADR-185): where a program serves
//! `sh.mandara.Shelf1` on the session bus (`docs/shelf-service.md`), the
//! files on its shelves are on Skwir's and the other way about.
//!
//! Only a window shares it, and only where there is a shelf to share it
//! with: nothing is asked of the bus until something is on Skwir's shelf or
//! shows it, and then one question, on a worker, over the connection the
//! program has. Where the answer is that nobody serves one, nothing is kept
//! or waited for; it is asked again as a window comes to the front, the
//! shelf is opened or what is on it changes.
//!
//! Once there is one, a thread of the shelf's own listens
//! ([`skwir_platform::bus`]) for the service coming, going and changing, and
//! takes each message at once. What asks it is another thread, there only
//! while something is to be asked, on a connection of its own whose calls
//! time out: a service that hangs holds neither the window nor the bus
//! others share. What is told and taken is decided by what each side held
//! ([`mirror`]), never by who said what, and only of files the desktop may
//! know of ([`told`]).

mod mirror;
mod service;
#[cfg(test)]
mod tests;
mod told;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use parking_lot::Mutex;
use skwir_core::CancelToken;
use skwir_core::app::App;
use skwir_core::entry::Entry;
use skwir_core::fs::stat::stat_path;
use skwir_core::scheduler::Priority;
use skwir_core::settings::{SettingSpec, page, section};
use skwir_core::words;
use skwir_platform::bus;
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;

pub(crate) use self::mirror::Mirror;
use self::mirror::{Asked, Merged};
use self::service::{ADDED, Holds, NAMED, Service, owner, rules};
use crate::{Shelf, ShelfPlugin, State, restat_later};

/// Whether the shelf is one with the desktop's.
pub(crate) const SHARED: &str = "shelf.desktop";

/// How long the desktop may take to answer a call.
const PATIENCE: Duration = Duration::from_secs(5);
/// How long is waited after a call that failed, twice as long each time;
/// after the last, for the desktop's next word or the shelf's next change.
const AGAIN: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(16),
];
/// How many times one wake asks and reads before what differs still is
/// left for later: a desktop that takes a change and never shows it is not
/// asked for ever.
const ROUNDS: usize = 8;

pub(crate) fn setting() -> SettingSpec {
    SettingSpec::toggle(
        SHARED,
        words!(
            shelf_desktop = "Share the shelf with the desktop",
            note = "A setting's title: whether Skwir's shelf and the desktop's own shelf of files (Mandara's floating shelves) hold the same files."
        ),
        words!(
            shelf_desktop_description = "Where your desktop has a shelf of its own, show the same files on both.",
            note = "A setting's description. Shelf is the place in Skwir where files are collected."
        ),
        true,
    )
    .page(page::GENERAL)
    .section(section::SHELF)
}

/// Makes a connection.
type Connect = Arc<dyn Fn() -> zbus::Result<Connection> + Send + Sync>;

/// What shares the shelf with the desktop's, while the setting says so.
pub(crate) struct Desk {
    state: Weak<Shelf>,
    app: Weak<App>,
    /// The connection listened on, the program's own.
    listens: Connect,
    /// The connection the calls are made on.
    connect: Connect,
    stop: CancelToken,
    /// A window was looked at: a program without one (`skwir cmd`, `skwir
    /// index`) shares nothing.
    windowed: AtomicBool,
    joined: Mutex<Joined>,
    turn: Mutex<Turn>,
    /// Wakes the thread that asks from its wait.
    woken: (Sender<()>, Receiver<()>),
    /// Held by the thread that asks alone.
    read: Mutex<LastRead>,
    /// Told as a volume comes, goes or is chosen for (`Keeper::tell_of_mounts`),
    /// for as long as this holds it.
    mounts: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

/// Whether there is a shelf of the desktop's to share.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Joined {
    /// Nobody asked, or nobody served one.
    No,
    /// The bus is being asked.
    Asks,
    /// One was there: it is listened for from then on, gone or not.
    Yes,
}

/// What the thread that asks is to do.
#[derive(Default)]
struct Turn {
    /// It is there.
    runs: bool,
    /// Something changed, here or there, since it last looked.
    wanted: bool,
    /// It waits for a drive, with nothing else to do: any change ends that.
    idles: bool,
    /// The desktop said it changed, or may have: its shelf is read even
    /// where nothing here is to be told.
    said: Option<Said>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Said {
    Revision(u64),
    /// It came, or left, or was not understood.
    Any,
}

/// The desktop's shelf as last read.
#[derive(Default)]
struct LastRead {
    /// Whose, by the bus's own name for that program.
    owner: Option<String>,
    revision: u64,
    /// Nothing failed since.
    whole: bool,
    /// Shelved here and given to the desktop since in calls it never
    /// answered, with their places: one taken off before it was seen there
    /// is taken off there too. Kept until a list asked for after it is
    /// answered: calls are done in the order they come, so that one shows
    /// whatever became of it.
    given: Vec<(PathBuf, u64)>,
}

/// The bus asked instead of the session's: a test's.
#[cfg(test)]
#[derive(Clone)]
pub(crate) struct TestBus {
    pub(crate) address: String,
    /// The connections made to it.
    pub(crate) made: Arc<std::sync::atomic::AtomicUsize>,
}

impl ShelfPlugin {
    /// Share the shelf with the desktop's, or stop, as the setting says.
    /// Never for a test's app, which asks no program of the machine.
    pub(crate) fn share(&self, app: &App) {
        let mut s = self.state.lock();
        if !app.settings.get::<bool>(SHARED).unwrap_or(true) {
            s.unshare();
            return;
        }
        if s.desk.is_some() {
            return;
        }
        #[cfg(test)]
        if let Some(bus) = self.bus.clone() {
            let connect: Connect = Arc::new(move || {
                bus.made.fetch_add(1, Ordering::Relaxed);
                Builder::address(bus.address.as_str()).map(patient)?.build()
            });
            s.desk = Some(Desk::new(&self.state, app, Arc::clone(&connect), connect));
        }
        if app.index_services() {
            s.desk = Some(Desk::new(
                &self.state,
                app,
                Arc::new(bus::session),
                Arc::new(|| Builder::session().map(patient)?.build()),
            ));
        }
        // Turned on in a window: nothing says so again soon.
        if app.looked_at()
            && let Some(desk) = &s.desk
        {
            desk.windowed.store(true, Ordering::Relaxed);
            s.tell_desktop();
        }
    }

    /// A window came to the front: one of Skwir's is there, and the desktop
    /// may have a shelf by now.
    pub(crate) fn looked_at(&self) {
        let s = self.state.lock();
        if let Some(desk) = &s.desk {
            desk.windowed.store(true, Ordering::Relaxed);
            if *desk.joined.lock() != Joined::Yes {
                s.tell_desktop();
            }
        }
    }
}

fn patient(builder: Builder<'_>) -> Builder<'_> {
    builder.method_timeout(PATIENCE)
}

impl State {
    /// Stop sharing with the desktop's shelf: each keeps what it holds.
    /// Waits for nothing, a call under way included.
    pub(crate) fn unshare(&mut self) {
        if let Some(desk) = self.desk.take() {
            desk.stop.cancel();
        }
        self.let_go();
    }
}

impl Desk {
    /// Costs nothing until there is a shelf to share.
    fn new(state: &Arc<Shelf>, app: &App, listens: Connect, connect: Connect) -> Arc<Desk> {
        Arc::new(Desk {
            state: Arc::downgrade(state),
            app: app.weak(),
            listens,
            connect,
            stop: app.lifetime().child(),
            windowed: AtomicBool::new(false),
            joined: Mutex::new(Joined::No),
            turn: Mutex::default(),
            woken: crossbeam_channel::bounded(1),
            read: Mutex::default(),
            mounts: Mutex::default(),
        })
    }

    /// The shelf changed here, or may be looked at anew. Under the shelf's
    /// lock: nothing is waited for. `uses` says whether something is on it
    /// or shows it: else nobody is asked for a shelf of the desktop's.
    pub(crate) fn tell(self: &Arc<Self>, uses: bool) {
        if !self.windowed.load(Ordering::Relaxed) || self.stop.is_cancelled() {
            return;
        }
        {
            let mut joined = self.joined.lock();
            match *joined {
                Joined::Yes => {}
                Joined::No if uses => *joined = Joined::Asks,
                Joined::No | Joined::Asks => return,
            }
            if *joined == Joined::Asks {
                let Some(app) = self.app.upgrade() else {
                    return;
                };
                let desk = Arc::clone(self);
                app.scheduler.spawn(
                    Priority::Normal,
                    "shelf.join",
                    self.stop.child(),
                    move || desk.join(),
                );
                return;
            }
        }
        self.wake(None);
    }

    /// Follow the desktop's shelf from now on, if somebody serves one.
    /// Worker-only: this asks the bus, which answers by itself.
    fn join(self: &Arc<Self>) {
        let served = (self.listens)().and_then(|bus| owner(&bus));
        if let Err(error) = &served {
            tracing::debug!("no shelf of the desktop's: {error}");
        }
        let served = matches!(served, Ok(Some(_)));
        if served {
            self.follow_mounts();
        }
        let mut joined = self.joined.lock();
        *joined = Joined::No;
        if !served || self.stop.is_cancelled() {
            return;
        }
        let desk = Arc::clone(self);
        let started = std::thread::Builder::new()
            .name("skwir-shelf-bus".into())
            .spawn(move || {
                desk.listen();
                // The bus could not be joined after all.
                *desk.joined.lock() = Joined::No;
            });
        match started {
            Ok(_) => *joined = Joined::Yes,
            Err(error) => tracing::debug!("the desktop's shelf is not followed: {error}"),
        }
    }

    /// What may be told changes as a drive is unlocked, locked or chosen
    /// for.
    fn follow_mounts(self: &Arc<Self>) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let weak = Arc::downgrade(self);
        let told: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let Some(desk) = weak.upgrade() else { return };
            let Some(state) = desk.state.upgrade() else {
                return;
            };
            let mut s = state.lock();
            if !desk.stop.is_cancelled() {
                s.mirror.told.again();
                s.tell_desktop();
            }
        });
        app.cache.keeper().tell_of_mounts(&told);
        *self.mounts.lock() = Some(told);
    }

    /// Follow the service on the bus until stopped, on this thread.
    fn listen(self: &Arc<Self>) {
        bus::keep(
            || (self.listens)(),
            &self.stop,
            |bus| {
                let rules = match rules() {
                    Ok(rules) => rules,
                    Err(error) => {
                        tracing::debug!("the desktop's shelf is not followed: {error}");
                        return;
                    }
                };
                bus::listen(
                    bus,
                    rules,
                    &self.stop,
                    || self.wake(Some(Said::Any)),
                    |message| {
                        let revision = message
                            .header()
                            .member()
                            .is_some_and(|member| member.as_str() == "Changed")
                            .then(|| message.body().deserialize::<u64>().ok())
                            .flatten();
                        self.wake(Some(revision.map_or(Said::Any, Said::Revision)));
                    },
                );
            },
        );
    }

    fn wake(self: &Arc<Self>, said: Option<Said>) {
        let mut turn = self.turn.lock();
        turn.wanted = true;
        turn.said = turn.said.max(said);
        if turn.runs {
            // What the desktop said ends a wait for it; a change here is
            // told once the wait is over, or at once where only a drive is
            // waited for.
            if said.is_some() || turn.idles {
                let _ = self.woken.0.try_send(());
            }
            return;
        }
        let desk = Arc::clone(self);
        let started = std::thread::Builder::new()
            .name("skwir-shelf-sync".into())
            .spawn(move || desk.run());
        match started {
            Ok(_) => turn.runs = true,
            Err(error) => tracing::debug!("the desktop's shelf is not asked: {error}"),
        }
    }

    /// Ask and read until nothing is left to, then end.
    fn run(self: &Arc<Self>) {
        let mut waits = AGAIN.iter();
        // What waits for a drive the desktop had no answer from is asked
        // again as long after, whatever else is told meanwhile.
        let mut drives = AGAIN.iter();
        let mut drive_at: Option<Instant> = None;
        let mut bus = None;
        self.ask_late();
        loop {
            let said = {
                let mut turn = self.turn.lock();
                turn.idles = false;
                if self.stop.is_cancelled() || !turn.wanted && drive_at.is_none() {
                    turn.runs = false;
                    return;
                }
                if turn.wanted {
                    turn.wanted = false;
                    Ok(turn.said.take())
                } else {
                    turn.idles = true;
                    Err(drive_at)
                }
            };
            let said = match said {
                Ok(said) => said,
                Err(at) => {
                    let left = at.map(|at| at.saturating_duration_since(Instant::now()));
                    self.wait(left.unwrap_or_default());
                    if at.is_some_and(|at| at <= Instant::now()) {
                        drive_at = None;
                        self.ask_late();
                        self.turn.lock().wanted = true;
                    }
                    continue;
                }
            };
            match self.settle(&mut bus, said) {
                Ok(true) => {
                    waits = AGAIN.iter();
                    if drive_at.is_none() {
                        // After the last wait, left until something changes.
                        drive_at = drives.next().map(|wait| Instant::now() + *wait);
                    }
                }
                Ok(false) => {
                    waits = AGAIN.iter();
                    drives = AGAIN.iter();
                    drive_at = None;
                }
                Err(error) => {
                    tracing::debug!("the desktop's shelf did not answer: {error:#}");
                    bus = None;
                    self.read.lock().whole = false;
                    let Some(wait) = waits.next() else {
                        // Asked again once something changes, here or there.
                        waits = AGAIN.iter();
                        continue;
                    };
                    self.turn.lock().wanted = true;
                    self.wait(*wait);
                }
            }
        }
    }

    /// Wait for `time`, stopped or woken sooner.
    fn wait(&self, time: Duration) {
        let stopped = self.stop.subscribe();
        crossbeam_channel::select! {
            recv(stopped.receiver()) -> _ => {}
            recv(self.woken.1) -> _ => {}
            default(time) => {}
        }
    }

    fn ask_late(&self) {
        if let Some(state) = self.state.upgrade() {
            state.lock().ask_late();
        }
    }

    /// Tell the desktop what it was not told and read what it holds, until
    /// the two are one, but for what a drive that does not answer holds:
    /// whether there is such. Its errors name no file: they are logged.
    fn settle(
        self: &Arc<Self>,
        held: &mut Option<Connection>,
        said: Option<Said>,
    ) -> anyhow::Result<bool> {
        let bus = match held {
            Some(bus) if !bus.inner().is_closed() => bus,
            _ => held.insert((self.connect)()?),
        };
        let mut read = self.read.lock();
        let Some(owner) = owner(bus)? else {
            // Gone: what is here stays, and is joined with the next one's.
            *read = LastRead::default();
            return Ok(false);
        };
        if read.owner.as_ref() != Some(&owner) {
            *read = LastRead::default();
        }
        let service = Service {
            bus,
            owner: &owner,
            stop: &self.stop,
        };
        let mut due = match said {
            _ if !read.whole => true,
            Some(Said::Any) => true,
            Some(Said::Revision(revision)) => revision > read.revision,
            None => false,
        };
        for _ in 0..ROUNDS {
            // Another program's shelf is read before it is told anything,
            // as one is whose last answer was lost: what was told may
            // have been done, and told again would be done to another file.
            let known = read.owner.is_some();
            if known && read.whole {
                let (asked, late) = self.asked()?;
                if asked.is_empty() && !due {
                    return Ok(late);
                }
                self.tell_all(&service, &asked, &mut read.given)?;
            }
            let holds = service.list()?;
            let revision = holds.revision;
            self.merge(holds, &read.given, known)?;
            // Every call before that list has ended.
            read.given.clear();
            read.owner = Some(owner.clone());
            read.revision = revision;
            read.whole = true;
            due = false;
        }
        anyhow::bail!("it does not keep what it is told")
    }

    /// Tell what is `asked`, and take what became of each file. `given`
    /// keeps what was given in a call that was not answered.
    fn tell_all(
        &self,
        service: &Service<'_>,
        asked: &Asked,
        given: &mut Vec<(PathBuf, u64)>,
    ) -> anyhow::Result<()> {
        // What goes first: it looks at no file and names items by their
        // ids, so it waits for no drive and is right in any order. Where
        // the others went next, so what is shelved under a name another had
        // is not taken for it.
        for off in asked.off.chunks(NAMED) {
            self.with(|s| s.taking_off(off))?;
            service.remove(off)?;
            self.with(|s| s.taken_off(off))?;
        }
        for moved in asked.moved.chunks(NAMED) {
            let became = service.moved(moved)?;
            self.with(|s| s.followed(moved, &became))?;
        }
        for added in asked.added.chunks(ADDED) {
            let answered = given.len();
            given.extend_from_slice(added);
            let became = service.add(added)?;
            given.truncate(answered);
            given.extend(self.with(|s| s.given(added, &became))?);
        }
        Ok(())
    }

    /// Do `change` to the shelf, unless stopped.
    fn with<R>(&self, change: impl FnOnce(&mut State) -> R) -> anyhow::Result<R> {
        let state = self.state.upgrade().ok_or_else(ended)?;
        let mut s = state.lock();
        anyhow::ensure!(!self.stop.is_cancelled(), "stopped");
        Ok(change(&mut s))
    }

    /// What the desktop is to be told now, and whether more waits for a
    /// drive. What nobody looked at is, and told once that is done.
    fn asked(self: &Arc<Self>) -> anyhow::Result<(Asked, bool)> {
        let app = self.app.upgrade().ok_or_else(ended)?;
        let (round, unlooked) = self.with(State::unlooked)?;
        self.look_who_may(round, unlooked, &app);
        self.with(|s| (s.asked(), s.is_late()))
    }

    fn merge(
        self: &Arc<Self>,
        holds: Holds,
        given: &[(PathBuf, u64)],
        known: bool,
    ) -> anyhow::Result<()> {
        let app = self.app.upgrade().ok_or_else(ended)?;
        let state = self.state.upgrade().ok_or_else(ended)?;
        let Merged { read, moved } = self.with(|s| s.merge(holds, given, known, &state.tickets))?;
        self.look(read, &app);
        restat_later(&state, moved, &app);
        Ok(())
    }

    /// Look at `items` of the desktop's, each drive's apart, and shelve what
    /// is there.
    pub(crate) fn look(self: &Arc<Self>, items: Vec<(u64, PathBuf)>, app: &App) {
        self.by_drive(
            app,
            "shelf.desktop",
            items,
            |(_, path)| path.as_path(),
            |desk, items| {
                let looked: Vec<(u64, PathBuf, Option<Entry>)> = items
                    .into_iter()
                    .map(|(id, path)| {
                        let entry = stat_path(&path);
                        (id, path, entry)
                    })
                    .collect();
                let Some(state) = desk.state.upgrade() else {
                    return;
                };
                let mut s = state.lock();
                if !desk.stop.is_cancelled() {
                    s.found(looked, &state.tickets);
                }
            },
        );
    }

    /// The shelf is shown, or read again as it is shown: what the desktop
    /// holds and was not there may be back.
    pub(crate) fn look_again(self: &Arc<Self>) {
        if let Some((state, app)) = self.state.upgrade().zip(self.app.upgrade()) {
            let missing = state.lock().missing();
            self.look(missing, &app);
            self.tell(true);
        }
    }
}

fn ended() -> anyhow::Error {
    anyhow::anyhow!("the shelf is put away")
}
