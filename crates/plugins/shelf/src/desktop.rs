//! One shelf with the desktop's (Linux, ADR-185): where a program serves
//! `org.mandara.Shelf1` on the session bus (`docs/shelf-service.md`), the
//! files on its shelves are on Skwir's and the other way about.
//!
//! A thread of the shelf's own listens ([`skwir_platform::bus`]) for the
//! service coming, going and changing, and takes each message at once.
//! What asks it is another thread, there only while something is to be
//! asked, on a connection of its own whose calls time out: a service that
//! hangs holds neither the window nor the bus others share. What is told
//! and taken is decided by what each side held ([`mirror`]), never by who
//! said what.

mod mirror;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender};
use parking_lot::Mutex;
use skwir_core::CancelToken;
use skwir_core::app::App;
use skwir_core::entry::Entry;
use skwir_core::fs::stat::stat_path;
use skwir_core::scheduler::Priority;
use skwir_core::settings::{SettingSpec, page, section};
use skwir_core::words;
use skwir_platform::{bus, uri};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;

use self::mirror::Asked;
pub(crate) use self::mirror::Mirror;
use crate::{Shelf, ShelfPlugin, State, restat_later};

/// Whether the shelf is one with the desktop's.
pub(crate) const SHARED: &str = "shelf.desktop";

/// The service's name, and its interface's.
const NAME: &str = "org.mandara.Shelf1";
const PATH: &str = "/org/mandara/Shelf1";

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
/// How many files one call adds at most (the interface's own bound), and
/// how many one names to take off or to follow.
const ADDED: usize = 500;
const NAMED: usize = 5_000;
/// The most files taken from a desktop: past it the shelf stays Skwir's.
const LISTED: usize = 50_000;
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

/// Makes the connection the calls are made on.
type Connect = Arc<dyn Fn() -> zbus::Result<Connection> + Send + Sync>;

/// What shares the shelf with the desktop's, while it does.
pub(crate) struct Desk {
    state: Weak<Shelf>,
    app: Weak<App>,
    connect: Connect,
    stop: CancelToken,
    turn: Mutex<Turn>,
    /// Wakes the thread that asks from its wait after a failure.
    woken: (Sender<()>, Receiver<()>),
    /// Held by the thread that asks alone.
    read: Mutex<LastRead>,
}

/// What the thread that asks is to do.
#[derive(Default)]
struct Turn {
    /// It is there.
    runs: bool,
    /// Something changed, here or there, since it last looked.
    wanted: bool,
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
    /// Shelved here and given to the desktop since, with their places: one
    /// taken off before it was seen there is taken off there too. Kept past
    /// a call whose answer never came, which may still be done, until a list
    /// asked for after it is answered: calls are done in the order they
    /// come, so that one shows whatever became of it.
    given: Vec<(PathBuf, u64)>,
}

/// The items the service lists: a revision, then each shelf's id, whether
/// it is minimized, and its files (id, URI, whether a folder).
type Listed = (u64, Vec<(u64, bool, Vec<(u64, String, bool)>)>);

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
        if let Some(address) = &self.bus {
            let (listens, asks) = (address.clone(), address.clone());
            let build = |address: &str| Builder::address(address).map(patient)?.build();
            s.desk = Desk::start(
                &self.state,
                app,
                move || build(&listens),
                Arc::new(move || build(&asks)),
            );
            return;
        }
        if app.index_services() {
            s.desk = Desk::start(
                &self.state,
                app,
                bus::session,
                Arc::new(|| Builder::session().map(patient)?.build()),
            );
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
    fn start(
        state: &Arc<Shelf>,
        app: &App,
        listens: impl FnMut() -> zbus::Result<Connection> + Send + 'static,
        connect: Connect,
    ) -> Option<Arc<Desk>> {
        let desk = Arc::new(Desk {
            state: Arc::downgrade(state),
            app: app.weak(),
            connect,
            stop: app.lifetime().child(),
            turn: Mutex::default(),
            woken: crossbeam_channel::bounded(1),
            read: Mutex::default(),
        });
        let listening = Arc::clone(&desk);
        let started = std::thread::Builder::new()
            .name("skwir-shelf-bus".into())
            .spawn(move || listening.listen(listens));
        match started {
            Ok(_) => Some(desk),
            Err(error) => {
                tracing::debug!("the desktop's shelf is not followed: {error}");
                None
            }
        }
    }

    /// Follow the service on the bus until stopped, on this thread.
    fn listen(self: &Arc<Self>, connect: impl FnMut() -> zbus::Result<Connection>) {
        bus::keep(connect, &self.stop, |bus| {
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
        });
    }

    /// The shelf changed here. Under the shelf's lock: nothing is waited
    /// for.
    pub(crate) fn tell(self: &Arc<Self>) {
        self.wake(None);
    }

    fn wake(self: &Arc<Self>, said: Option<Said>) {
        let mut turn = self.turn.lock();
        turn.wanted = true;
        turn.said = turn.said.max(said);
        if turn.runs {
            // What the desktop said ends a wait for it; a change here is
            // told once the wait is over.
            if said.is_some() {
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
        let stopped = self.stop.subscribe();
        let mut waits = AGAIN.iter();
        let mut bus = None;
        loop {
            let said = {
                let mut turn = self.turn.lock();
                if !turn.wanted || self.stop.is_cancelled() {
                    turn.runs = false;
                    return;
                }
                turn.wanted = false;
                turn.said.take()
            };
            let Err(error) = self.settle(&mut bus, said) else {
                waits = AGAIN.iter();
                continue;
            };
            tracing::debug!("the desktop's shelf did not answer: {error:#}");
            bus = None;
            self.read.lock().whole = false;
            let Some(wait) = waits.next() else {
                // Asked again once something changes, here or there.
                waits = AGAIN.iter();
                continue;
            };
            self.turn.lock().wanted = true;
            crossbeam_channel::select! {
                recv(stopped.receiver()) -> _ => {}
                recv(self.woken.1) -> _ => {}
                default(*wait) => {}
            }
        }
    }

    /// Tell the desktop what it was not told and read what it holds, until
    /// the two are one. Its errors name no file: they are logged.
    fn settle(
        self: &Arc<Self>,
        held: &mut Option<Connection>,
        said: Option<Said>,
    ) -> anyhow::Result<()> {
        let bus = match held {
            Some(bus) if !bus.inner().is_closed() => bus,
            _ => held.insert((self.connect)()?),
        };
        let mut read = self.read.lock();
        let Some(owner) = owner(bus)? else {
            // Gone: what is here stays, and is joined with the next one's.
            *read = LastRead::default();
            return Ok(());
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
            let mut asked = Asked::default();
            // Another program's shelf is read before it is told anything,
            // as one is whose last answer was lost: what was told may
            // have been done, and told again would be done to another file.
            let known = read.owner.is_some();
            if known && read.whole {
                asked = self.asked()?;
                if asked.is_empty() && !due {
                    return Ok(());
                }
                read.given.extend(asked.added.iter().cloned());
                service.tell(&asked)?;
                asked.answered = true;
            }
            let (revision, said) = service.list()?;
            asked.added.clone_from(&read.given);
            self.merge(said, &asked, known)?;
            // Every call before that list has ended.
            read.given.clear();
            read.owner = Some(owner.clone());
            read.revision = revision;
            read.whole = true;
            due = false;
        }
        anyhow::bail!("it does not keep what it is told")
    }

    /// What the desktop is to be told, unless stopped.
    fn asked(&self) -> anyhow::Result<Asked> {
        let state = self.state.upgrade().ok_or_else(ended)?;
        let s = state.lock();
        anyhow::ensure!(!self.stop.is_cancelled(), "stopped");
        Ok(s.asked())
    }

    fn merge(
        self: &Arc<Self>,
        said: Vec<(u64, PathBuf)>,
        asked: &Asked,
        known: bool,
    ) -> anyhow::Result<()> {
        let (state, app) = (self.state.upgrade(), self.app.upgrade());
        let (state, app) = state.zip(app).ok_or_else(ended)?;
        let merged = {
            let mut s = state.lock();
            anyhow::ensure!(!self.stop.is_cancelled(), "stopped");
            s.merge(said, asked, known, &state.tickets)
        };
        self.look(merged.read, &app);
        restat_later(&state, merged.moved, &app);
        Ok(())
    }

    /// Look at `items` of the desktop's, each remote's in its lane, and
    /// shelve what is there.
    pub(crate) fn look(self: &Arc<Self>, items: Vec<(u64, PathBuf)>, app: &App) {
        if items.is_empty() {
            return;
        }
        let (desk, scheduler) = (Arc::clone(self), app.scheduler.clone());
        app.scheduler.split_reading(
            items,
            |(_, path)| (path.as_path(), None),
            self.stop.child(),
            move |lane, items| {
                let desk = Arc::clone(&desk);
                let stop = desk.stop.child();
                scheduler.spawn_in(lane, Priority::Normal, "shelf.desktop", stop, move || {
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
                });
            },
        );
    }

    /// The shelf is shown, or read again as it is shown: what the desktop
    /// holds and was not there may be back.
    pub(crate) fn look_again(self: &Arc<Self>) {
        if let Some((state, app)) = self.state.upgrade().zip(self.app.upgrade()) {
            let missing = state.lock().missing();
            self.look(missing, &app);
        }
    }
}

fn ended() -> anyhow::Error {
    anyhow::anyhow!("the shelf is put away")
}

/// The service coming and going, and its word that it changed.
fn rules() -> zbus::Result<Vec<zbus::MatchRule<'static>>> {
    let signal = || zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal);
    Ok(vec![
        signal()
            .sender("org.freedesktop.DBus")?
            .interface("org.freedesktop.DBus")?
            .member("NameOwnerChanged")?
            .arg(0, NAME)?
            .build(),
        signal()
            .sender(NAME)?
            .path(PATH)?
            .interface(NAME)?
            .member("Changed")?
            .build(),
    ])
}

/// Who serves the desktop's shelf now. Asked of the bus, so a program that
/// is only installed is never started for it.
fn owner(bus: &Connection) -> zbus::Result<Option<String>> {
    let name = zbus::names::BusName::try_from(NAME)?;
    match zbus::blocking::fdo::DBusProxy::new(bus)?.get_name_owner(name) {
        Ok(owner) => Ok(Some(owner.to_string())),
        Err(zbus::fdo::Error::NameHasNoOwner(_)) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// The desktop's shelf, as the program `owner` serves it.
struct Service<'a> {
    bus: &'a Connection,
    owner: &'a str,
    stop: &'a CancelToken,
}

impl Service<'_> {
    /// One call, none once stopped: what was to be told in several is left
    /// at those made.
    fn call<B>(&self, method: &str, body: &B) -> anyhow::Result<zbus::Message>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
    {
        anyhow::ensure!(!self.stop.is_cancelled(), "stopped");
        Ok(self
            .bus
            .call_method(Some(self.owner), PATH, Some(NAME), method, body)?)
    }

    /// [`call`](Self::call), and whether it was taken: `false` where it
    /// was refused for what it named.
    fn takes<B>(&self, method: &str, body: &B) -> anyhow::Result<bool>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
    {
        match self.call(method, body) {
            Ok(_) => Ok(true),
            Err(error) if refuses(&error) => {
                tracing::debug!("the desktop's shelf refuses {method}: {error:#}");
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    /// What is on its shelves, one after another: each item's id and its
    /// path, those of files on this computer.
    fn list(&self) -> anyhow::Result<(u64, Vec<(u64, PathBuf)>)> {
        let answer = self.call("List", &())?;
        let (revision, shelves): Listed = answer.body().deserialize()?;
        let count: usize = shelves.iter().map(|(_, _, items)| items.len()).sum();
        anyhow::ensure!(count <= LISTED, "it holds {count} files");
        let items = shelves
            .into_iter()
            .flat_map(|(_, _, items)| items)
            .filter_map(|(id, uri, _)| Some((id, uri::local_path_of(&uri)?)))
            .collect();
        Ok((revision, items))
    }

    fn tell(&self, asked: &Asked) -> anyhow::Result<()> {
        // Where they went first, so what is shelved under a name another
        // had is not taken for it.
        let moved: Vec<(String, String)> = asked
            .moved
            .iter()
            .map(|(_, from, to)| (uri::file_uri(from), uri::file_uri(to)))
            .collect();
        for moved in moved.chunks(NAMED) {
            // Refused, none is told alone: two that changed places are
            // followed at once or not at all. As where a service follows
            // none, the old names are taken off and the new ones added.
            self.takes("Moved", &(moved,))?;
        }
        for off in asked.off.chunks(NAMED) {
            self.call("Remove", &(off,))?;
        }
        for added in asked.added.chunks(ADDED) {
            let uris: Vec<String> = added.iter().map(|(path, _)| uri::file_uri(path)).collect();
            if self.takes("Add", &(0u64, &uris))? || uris.len() == 1 {
                continue;
            }
            // One it refuses keeps none of the others back.
            for uri in uris.chunks(1) {
                self.takes("Add", &(0u64, uri))?;
            }
        }
        Ok(())
    }
}

/// Whether the service refused what a call named, rather than failed.
fn refuses(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref(),
        Some(zbus::Error::MethodError(name, _, _))
            if name.as_str() == "org.freedesktop.DBus.Error.InvalidArgs"
    )
}
