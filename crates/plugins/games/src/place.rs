//! The place the games are listed in (`games:`, `games:/steam` for one
//! launcher's): read as it opens, each library on the disk it is on, and
//! again when the launchers write their own files, watched while the place
//! is shown and only then.
//!
//! **A drive that does not answer** keeps back what is on it and nothing
//! else: each launcher's folder and each folder of games is looked at by a
//! job of its own ([`Part`]), what others found is shown meanwhile, and
//! what was known of it stands. However often the place is read again, a
//! folder has one look at a time ([`State::begin`]): a second would wait
//! where the first does, and hold another thread.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use parking_lot::Mutex;
use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::command::Invocation;
use skwir_core::entry::{Entry, EntryId};
use skwir_core::fs::Settled;
use skwir_core::fs::reach::{Met, Reads, volume_of};
use skwir_core::games::{self, Art};
use skwir_core::location::{
    Criterion, Crumb, EmptyState, EventSink, ListingError, ListingEvent, Location,
    LocationProvider, OpenContext, OpenLocation, SortKey, SortSpec, Toggle, Trail, Verbs,
};
use skwir_core::orders::Order;
use skwir_core::scheduler::{Lane, Priority, Scheduler};
use skwir_core::words;
use skwir_core::words::Words;

use crate::launcher::{Game, Key, Kind, Launcher, Part, Picture, Read, Run};
use crate::machine::{Machine, Source};

/// How long the first reading may take before what was found is said to be
/// all there is for now: a drive that does not answer brings its games when
/// it does.
const ANSWERS_WITHIN: Duration = Duration::from_secs(10);

/// How long a launcher's library waits for the folders before its own to
/// answer: one found by two names is read by the first.
const IN_ORDER: Duration = Duration::from_secs(1);

/// How long a launcher's files are let settle once one changed.
const SETTLE: Duration = Duration::from_millis(500);

/// The least time between two readings: a launcher downloading a game
/// writes its file again and again.
const APART: Duration = Duration::from_secs(5);

/// What the plugin knows, shared by its place, its commands and the
/// sidebar.
pub struct State {
    /// How long the first reading may take: a test's own.
    pub(crate) answers_within: Duration,
    /// The computer looked at: a test's, else this one.
    machine: Option<Machine>,
    app: Mutex<Weak<App>>,
    found: Mutex<Found>,
    /// The looks not over, each with who waits for its end.
    looks: Mutex<HashMap<Key, HashMap<u64, Waiting>>>,
    /// Who asks for looks: each open place, by a number of its own.
    askers: AtomicU64,
    /// The games whose files are being looked for before they start.
    starting: Mutex<HashSet<EntryId>>,
    /// The games of each place open, by their rows.
    shown: Mutex<Vec<Weak<Table>>>,
}

/// The launchers with a library here, as last looked for.
#[derive(Default)]
struct Found {
    /// Each place a library is in, by its rank.
    there: BTreeMap<usize, Launcher>,
    /// Those launchers, each once, in their order.
    launchers: Vec<Launcher>,
    /// The sidebar has them: refused while the plugin is off, they are
    /// said again once it is on.
    said: bool,
}

/// What is done once a look ends: a message sent and no more, as it may be
/// the scheduler that lets go of the look.
type Waiting = Box<dyn FnOnce() + Send>;

/// The sidebar's number among those who ask for looks.
const SIDEBAR: u64 = 0;

/// A look at a part, until it is dropped: its job ended, or never ran.
struct Look {
    state: Arc<State>,
    key: Key,
}

impl Drop for Look {
    fn drop(&mut self) {
        let waiting = self.state.looks.lock().remove(&self.key);
        for again in waiting.into_iter().flat_map(HashMap::into_values) {
            again();
        }
    }
}

/// A game's files being looked for, until it is dropped.
pub struct Starting {
    state: Arc<State>,
    game: EntryId,
}

impl Drop for Starting {
    fn drop(&mut self) {
        self.state.starting.lock().remove(&self.game);
    }
}

/// The games listed by a place open.
type Table = Mutex<HashMap<EntryId, Arc<Game>>>;

impl Default for State {
    fn default() -> Self {
        State {
            answers_within: ANSWERS_WITHIN,
            machine: None,
            app: Mutex::default(),
            found: Mutex::default(),
            looks: Mutex::default(),
            askers: AtomicU64::new(SIDEBAR + 1),
            starting: Mutex::default(),
            shown: Mutex::default(),
        }
    }
}

impl State {
    pub fn on(machine: Machine) -> State {
        State {
            machine: Some(machine),
            ..State::default()
        }
    }

    pub fn attach(&self, app: Weak<App>) {
        *self.app.lock() = app;
    }

    pub(crate) fn machine(&self) -> Option<Machine> {
        self.machine.clone().or_else(Machine::here)
    }

    /// The launchers found, in their order.
    pub fn launchers(&self) -> Vec<Launcher> {
        self.found.lock().launchers.clone()
    }

    /// The game a row stands for, in whichever place lists it.
    pub fn game(&self, id: EntryId) -> Option<Arc<Game>> {
        self.shown
            .lock()
            .iter()
            .filter_map(Weak::upgrade)
            .find_map(|table| table.lock().get(&id).cloned())
    }

    fn table(&self) -> Arc<Table> {
        let table = Arc::default();
        let mut shown = self.shown.lock();
        shown.retain(|one| one.strong_count() > 0);
        shown.push(Arc::downgrade(&table));
        table
    }

    /// `source` has a library, or has none (any more): the sidebar shows
    /// the place while one has, and it says which.
    fn heard(&self, source: &Source, there: bool) {
        // Let go of after the lock, as it may be the last to hold it.
        let app = self.app.lock().upgrade();
        let mut found = self.found.lock();
        if there {
            found.there.insert(source.rank, source.launcher);
        } else {
            found.there.remove(&source.rank);
        }
        let mut launchers: Vec<Launcher> = found.there.values().copied().collect();
        launchers.sort_unstable();
        launchers.dedup();
        let same = found.launchers == launchers;
        if same && (found.said || launchers.is_empty()) {
            return;
        }
        let place = (!launchers.is_empty()).then(crate::sidebar_place);
        found.launchers = launchers;
        // Under the lock, so that the last heard is the last said.
        found.said = app
            .as_ref()
            .is_some_and(|app| app.registry.places.replace_owner(crate::ID, place));
    }

    /// Look for the launchers, on workers.
    pub fn look(self: &Arc<Self>, app: &App) {
        let Some(machine) = self.machine() else {
            return;
        };
        for source in machine.known() {
            // One being looked at already says what it finds.
            self.look_at(
                &app.scheduler,
                Priority::Background,
                Part::Launcher(Arc::new(source)),
                app.lifetime().child(),
                (SIDEBAR, || {}),
                |_, _| {},
            );
        }
    }

    /// Nothing found: the plugin is off.
    pub fn forget(&self) {
        *self.found.lock() = Found::default();
    }

    /// Begin a look at the part `key`, unless one is not over yet: `again`
    /// is then called at its end, once, however often `who` asked.
    fn begin(
        self: &Arc<Self>,
        key: &Key,
        (who, again): (u64, impl FnOnce() + Send + 'static),
    ) -> Option<Look> {
        let mut looks = self.looks.lock();
        if let Some(waiting) = looks.get_mut(key) {
            waiting.insert(who, Box::new(again));
            return None;
        }
        looks.insert(key.clone(), HashMap::new());
        Some(Look {
            state: Arc::clone(self),
            key: key.clone(),
        })
    }

    /// Have `part` read on a worker, and `tell` told what it found; if it
    /// is being read already, `again` is called once that ended.
    fn look_at(
        self: &Arc<Self>,
        scheduler: &Scheduler,
        priority: Priority,
        part: Part,
        cancel: CancelToken,
        again: (u64, impl FnOnce() + Send + 'static),
        tell: impl FnOnce(Key, Read) + Send + 'static,
    ) {
        let key = part.key();
        let Some(look) = self.begin(&key, again) else {
            return;
        };
        let (state, token) = (Arc::clone(self), cancel.clone());
        let on = part.reads().to_path_buf();
        let job = move || {
            let read = part.read(&token);
            if let Part::Launcher(source) = &part {
                state.heard(source, read.there.is_some());
            }
            if !token.is_cancelled() {
                tell(key, read);
            }
            // Over once told: who waits then asks anew.
            drop(look);
        };
        self.spawn_at(scheduler, &on, priority, "games-library", cancel, job);
    }

    /// Run `job`, which reads at `path`, in the lane of what holds it. The
    /// lane is named on a worker where memory does not tell it, whatever
    /// thread asks: naming it follows the links on the way, onto a drive
    /// that does not answer maybe, and neither the thread that keeps an
    /// open place nor an agent's waits for that.
    pub fn spawn_at(
        &self,
        scheduler: &Scheduler,
        path: &Path,
        priority: Priority,
        label: &'static str,
        cancel: CancelToken,
        job: impl FnOnce() + Send + 'static,
    ) {
        let (reads, here) = (Reads::path(path), self.lane(path));
        let or_here = move |lane: Lane| if lane.is_shared() { here } else { lane };
        if let Some(lane) = reads.known() {
            scheduler.spawn_in(or_here(lane), priority, label, cancel, job);
            return;
        }
        let (again, token) = (scheduler.clone(), cancel.clone());
        scheduler.spawn_in(here, priority, label, cancel, move || {
            match reads.lane_in(&Met::default()) {
                lane if lane.is_shared() => job(),
                lane => again.spawn_in(lane, priority, label, token, job),
            }
        });
    }

    /// The lane of what is read at `path`: a drive other than the home's
    /// has one of its own, so that one that does not answer holds a worker
    /// or two, not one for each folder on it.
    fn lane(&self, path: &Path) -> Lane {
        let drive = volume_of(path);
        let home = self.machine().and_then(|machine| volume_of(&machine.home));
        match drive {
            Some(drive) if Some(&drive) != home.as_ref() => {
                let key = std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default();
                Lane::keyed(key.hash_one(("games", drive)))
            }
            _ => Lane::SHARED,
        }
    }

    /// `game`'s files are looked for before it starts; none while they
    /// already are: pressed again, a game on a drive that does not answer
    /// waits once.
    pub fn starting(self: &Arc<Self>, game: EntryId) -> Option<Starting> {
        self.starting.lock().insert(game).then(|| Starting {
            state: Arc::clone(self),
            game,
        })
    }
}

/// The games' place's provider.
pub struct Provider(pub Arc<State>);

/// The launcher `location` lists alone; none for every one's.
fn only(location: &Location) -> Option<&str> {
    let one = location.rest.trim_matches('/');
    (!one.is_empty()).then_some(one)
}

pub fn everywhere() -> Location {
    Location::new(games::SCHEME, "")
}

impl LocationProvider for Provider {
    fn scheme(&self) -> &str {
        games::SCHEME
    }

    fn open(&self, location: &Location, ctx: OpenContext) -> anyhow::Result<Arc<dyn OpenLocation>> {
        let launcher = match only(location) {
            None => None,
            Some(id) => Some(Launcher::parse(id).ok_or_else(|| {
                words!(
                    games_no_launcher = "No launcher here is called { $name }",
                    name = id,
                    note = "Why a games:/ address opens nothing. name: what was typed after games:/, where steam or heroic is expected."
                )
            })?),
        };
        Ok(Open::start(location.clone(), launcher, &self.0, &ctx))
    }

    fn title(&self, location: &Location) -> Option<Words> {
        let one = only(location).and_then(Launcher::parse);
        Some(one.map_or_else(crate::title, |one| Words::as_written(one.name())))
    }

    fn trail(&self, location: &Location) -> Option<Trail> {
        let shown = only(location).and_then(Launcher::parse);
        let mut crumbs = vec![Crumb::new(crate::title(), everywhere())];
        crumbs.extend(shown.map(crumb));
        let found = self.0.launchers();
        // Where there is one launcher, there is nothing to tell apart.
        let toggles = if found.len() > 1 {
            found.iter().map(|one| toggle(*one, shown)).collect()
        } else {
            Vec::new()
        };
        Some(Trail {
            crumbs,
            toggles,
            holds_places: shown.is_none() && found.len() > 1,
            one_folder: true,
            ..Trail::default()
        })
    }

    fn icon(&self, _location: &Location) -> Option<&'static str> {
        Some("games")
    }

    /// Shown as each library is read: one on a slow drive does not hold
    /// back the others.
    fn streams(&self, _location: &Location) -> bool {
        true
    }

    fn order(&self, _location: &Location) -> Option<Order> {
        Some(Order::sorted(SortSpec {
            key: SortKey::Name,
            ascending: true,
            ..SortSpec::default()
        }))
    }

    fn view(&self, _location: &Location) -> Option<&'static str> {
        Some(games::VIEW)
    }

    fn criteria(&self, _location: &Location) -> Option<Vec<Criterion>> {
        Some(vec![
            Criterion::new(
                SortKey::Name,
                words!(
                    games_by_name = "Name",
                    note = "What the games are sorted by, in a menu under “Sort by”."
                ),
            ),
            Criterion::new(
                SortKey::Accessed,
                words!(
                    games_by_played = "Last played",
                    note = "What the games are sorted by, in a menu under “Sort by”: when each was last played."
                ),
            ),
            Criterion::new(
                SortKey::Duration,
                words!(
                    games_by_time = "Play time",
                    note = "What the games are sorted by, in a menu under “Sort by”: how long each was played in all."
                ),
            ),
            Criterion::new(
                SortKey::Size,
                words!(
                    games_by_size = "Size",
                    note = "What the games are sorted by, in a menu under “Sort by”: the disk space each takes."
                ),
            ),
        ])
    }

    /// A game is no file another program could be handed.
    fn gives_files(&self, _location: &Location) -> bool {
        false
    }

    fn places(&self, location: &Location) -> Vec<Crumb> {
        if only(location).is_some() {
            return Vec::new();
        }
        self.0.launchers().into_iter().map(crumb).collect()
    }

    fn empty_state(&self, _location: &Location) -> Option<EmptyState> {
        Some(EmptyState::new(
            words!(
                games_empty = "No games installed",
                note = "What the place of the games says when no launcher has one installed."
            ),
            words!(
                games_empty_detail =
                    "Games you install with Steam, Heroic, Lutris or another launcher appear here.",
                note = "Under “No games installed”: how the place fills."
            ),
        ))
    }

    fn verbs(&self, _location: &Location) -> Verbs {
        Verbs {
            open: Some(Invocation::new("games.play")),
            ..Verbs::default()
        }
    }
}

fn crumb(one: Launcher) -> Crumb {
    Crumb::new(Words::as_written(one.name()), one.location())
}

/// One launcher's games alone, or every one's again.
fn toggle(one: Launcher, shown: Option<Launcher>) -> Toggle {
    let on = shown == Some(one);
    Toggle {
        label: Words::as_written(one.name()),
        on,
        location: if on { everywhere() } else { one.location() },
    }
}

/// The place, open: its libraries are read, then followed until it closes.
struct Open {
    location: Location,
    events: Receiver<ListingEvent>,
    cancel: CancelToken,
    games: Arc<Table>,
    told: Sender<Told>,
}

/// What the thread that keeps an open place hears.
enum Told {
    /// What reading a part found, for reading number `.0`.
    Read(u64, Key, Read),
    /// A look at a part that another waited for is over.
    Again(Key),
    /// A launcher wrote one of its files.
    Changed,
    /// Read all again, now.
    Refresh,
}

/// A part as it was last read.
#[derive(Default)]
struct Held {
    games: Vec<Arc<Game>>,
    follow: Vec<PathBuf>,
    more: Vec<Part>,
    pictures: Vec<(EntryId, Picture, Art)>,
}

/// What was last said of the listing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    /// Nothing yet: the first reading is not over.
    Reading,
    Whole,
    Failed,
}

impl Open {
    fn start(
        location: Location,
        only: Option<Launcher>,
        state: &Arc<State>,
        ctx: &OpenContext,
    ) -> Arc<Self> {
        let (sink, events) = ctx.channel();
        let (told, hears) = crossbeam_channel::unbounded();
        let games = state.table();
        let open = Arc::new(Open {
            location,
            events,
            cancel: ctx.cancel.child(),
            games: Arc::clone(&games),
            told: told.clone(),
        });
        let mut keeper = Keeper {
            state: Arc::clone(state),
            only,
            scheduler: ctx.scheduler.clone(),
            cancel: open.cancel.clone(),
            sink,
            games,
            told,
            who: state.askers.fetch_add(1, Ordering::Relaxed),
            round: 0,
            sources: Vec::new(),
            there: HashMap::new(),
            roots: HashSet::new(),
            waited: false,
            left: HashMap::new(),
            overdue: false,
            asked: HashSet::new(),
            parts: BTreeMap::new(),
            rows: HashMap::new(),
            lost: HashSet::new(),
            followed: HashSet::new(),
            watcher: None,
            end: End::Reading,
            failed: BTreeMap::new(),
            told_of: HashSet::new(),
        };
        let started = std::thread::Builder::new()
            .name("skwir-games".into())
            .spawn(move || keeper.run(&hears));
        if let Err(error) = started {
            tracing::warn!("no thread to list the games: {error}");
        }
        open
    }
}

impl OpenLocation for Open {
    fn location(&self) -> &Location {
        &self.location
    }

    fn events(&self) -> &Receiver<ListingEvent> {
        &self.events
    }

    /// A row says all it has as it is listed.
    fn hydrate(&self, _ids: &[EntryId], _priority: Priority) {}

    /// A game is no file of its own: nothing done to files reaches it.
    fn path_of(&self, _id: EntryId) -> Option<PathBuf> {
        None
    }

    /// The folder it is installed in.
    fn location_of(&self, id: EntryId) -> Option<Location> {
        let folder = self.games.lock().get(&id)?.folder.clone()?;
        Some(Location::from_path(&folder))
    }

    fn refresh(&self) {
        let _ = self.told.send(Told::Refresh);
    }

    fn close(&self) {
        self.cancel.cancel();
    }
}

/// Let go of, it reads and follows no more.
impl Drop for Open {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// Keeps an open place current, on a thread of its own that reads nothing
/// itself: it waits for what the workers read.
struct Keeper {
    state: Arc<State>,
    only: Option<Launcher>,
    scheduler: Scheduler,
    cancel: CancelToken,
    sink: EventSink,
    games: Arc<Table>,
    told: Sender<Told>,
    /// Its number among those who ask for looks.
    who: u64,
    /// Which reading this is.
    round: u64,
    /// The places a library may be in, and what each that answered in this
    /// reading says: where its library is, or that it has none.
    sources: Vec<Arc<Source>>,
    there: HashMap<usize, Option<PathBuf>>,
    /// The libraries this reading asked for, links followed.
    roots: HashSet<(Launcher, PathBuf)>,
    /// A library waits no more for the places before its own.
    waited: bool,
    /// The parts of this reading not answered yet, and all it asked.
    left: HashMap<Key, Part>,
    asked: HashSet<Key>,
    /// What has not answered is not waited for any more.
    overdue: bool,
    /// Each part, as last read.
    parts: BTreeMap<Key, Held>,
    /// The rows listed.
    rows: HashMap<EntryId, Entry>,
    /// The folders of libraries that went, one of which may only be
    /// written anew: followed until the place is read again by hand.
    lost: HashSet<PathBuf>,
    followed: HashSet<PathBuf>,
    watcher: Option<Settled>,
    end: End,
    /// Why each part that could not be read last could not, and those the
    /// user was told of.
    failed: BTreeMap<Key, Words>,
    told_of: HashSet<Key>,
}

impl Keeper {
    fn run(&mut self, hears: &Receiver<Told>) {
        let signal = self.cancel.subscribe();
        let mut began = Instant::now();
        let (mut in_order, mut answers_by) = self.begin();
        // When a change heard is read, while one waits.
        let mut again = crossbeam_channel::never();
        loop {
            crossbeam_channel::select! {
                recv(signal.receiver()) -> _ => return,
                recv(in_order) -> _ => {
                    self.waited = true;
                    self.libraries();
                }
                recv(answers_by) -> _ => self.late(),
                recv(again) -> _ => {
                    again = crossbeam_channel::never();
                    began = Instant::now();
                    (in_order, answers_by) = self.begin();
                }
                recv(hears) -> told => match told {
                    Err(_) => return,
                    Ok(Told::Read(round, key, read)) => self.answered(round, &key, read),
                    Ok(Told::Again(key)) => {
                        if let Some(part) = self.left.get(&key).cloned() {
                            self.look_at(part);
                        }
                    }
                    Ok(Told::Changed) => {
                        let wait = APART.saturating_sub(began.elapsed());
                        again = crossbeam_channel::after(wait);
                    }
                    Ok(Told::Refresh) => {
                        again = crossbeam_channel::never();
                        began = Instant::now();
                        self.end = End::Reading;
                        self.told_of.clear();
                        self.lost.clear();
                        (in_order, answers_by) = self.begin();
                    }
                },
            }
        }
    }

    /// Read everything, as a reading of its own. Answers when a library
    /// waits no more for those before it, and when what has not answered
    /// is late.
    fn begin(&mut self) -> (Receiver<Instant>, Receiver<Instant>) {
        self.round += 1;
        self.left.clear();
        self.asked.clear();
        self.there.clear();
        self.roots.clear();
        (self.waited, self.overdue) = (false, false);
        let known = self.state.machine().map(|machine| machine.known());
        self.sources = known
            .into_iter()
            .flatten()
            .filter(|source| self.only.is_none_or(|only| only == source.launcher))
            .map(Arc::new)
            .collect();
        for source in self.sources.clone() {
            self.ask(Part::Launcher(source));
        }
        self.settled();
        (
            crossbeam_channel::after(IN_ORDER),
            crossbeam_channel::after(self.state.answers_within),
        )
    }

    /// Ask for the libraries found: each once the places its launcher is
    /// looked for in before its own answered, or were waited for, so that
    /// one found by two names is read by the first, each time.
    fn libraries(&mut self) {
        let mut waits = HashSet::new();
        for source in self.sources.clone() {
            match self.there.get(&source.rank) {
                None if !self.waited => {
                    waits.insert(source.launcher);
                }
                Some(Some(root))
                    if !waits.contains(&source.launcher)
                        && self.roots.insert((source.launcher, root.clone())) =>
                {
                    self.ask(Part::Library(source));
                }
                _ => {}
            }
        }
    }

    /// Have `part` read in this reading.
    fn ask(&mut self, part: Part) {
        let key = part.key();
        if self.asked.insert(key.clone()) {
            self.left.insert(key, part.clone());
            self.look_at(part);
        }
    }

    fn look_at(&self, part: Part) {
        let (told, round) = (self.told.clone(), self.round);
        let (over, key) = (self.told.clone(), part.key());
        // What says whether a launcher is there is the sidebar's too: this
        // place closed, it is still said.
        let cancel = match part {
            Part::Launcher(_) => CancelToken::new(),
            _ => self.cancel.clone(),
        };
        let again = move || {
            let _ = over.send(Told::Again(key));
        };
        self.state.look_at(
            &self.scheduler,
            Priority::Visible,
            part,
            cancel,
            (self.who, again),
            move |key, read| {
                let _ = told.send(Told::Read(round, key, read));
            },
        );
    }

    /// A part asked for in the reading `round` answered.
    fn answered(&mut self, round: u64, key: &Key, read: Read) {
        let now = round == self.round;
        if key.kind == Kind::Launcher {
            if now {
                self.left.remove(key);
                self.there.insert(key.rank, read.there);
                self.libraries();
                self.settled();
            }
            return;
        }
        if now {
            self.left.remove(key);
        } else if !self.left.contains_key(key) {
            return;
        }
        // What an earlier reading asked for is shown until this one's own
        // answer, asked for since: what it leads to waits for that.
        self.read(key, read);
        if now && let Some(held) = self.parts.get(key) {
            let mut more = held.more.clone();
            more.extend(Part::pictures(key, &held.games));
            for part in more {
                self.ask(part);
            }
        }
        self.show();
        self.settled();
    }

    /// Hold what reading the part `key` found.
    fn read(&mut self, key: &Key, read: Read) {
        let before = self.parts.remove(key);
        let games = read.games.into_iter().map(Arc::new).collect();
        let mut held = Held {
            games,
            follow: read.follow,
            more: read.more,
            pictures: read.pictures,
        };
        if let Some(error) = read.failed {
            tracing::warn!(
                "{} in {}: {error:#}",
                key.launcher.name(),
                key.path.display()
            );
            self.failed.insert(key.clone(), Words::of_error(error));
            // Its launcher may be writing it now: what was read of it
            // before stands, what it led to is read and followed as before,
            // and its end is heard.
            if let Some(before) = before {
                held.games = before.games;
                held.more = before.more;
                held.follow.extend(before.follow);
                held.follow.sort_unstable();
                held.follow.dedup();
            }
        } else {
            self.failed.remove(key);
            self.told_of.remove(key);
            if let Some(before) = before {
                if read.partly {
                    let known: HashMap<EntryId, Arc<Game>> = before
                        .games
                        .iter()
                        .map(|game| (game.id(), Arc::clone(game)))
                        .collect();
                    for game in &mut held.games {
                        if let Some(known) = known.get(&game.id()) {
                            *game = Arc::clone(known);
                        }
                    }
                }
                let stays = |game: &Arc<Game>| {
                    let mut unread = read.unread.iter();
                    unread.any(|one| *one == game.key || Some(one) == game.file.as_ref())
                };
                held.games.extend(before.games.into_iter().filter(stays));
            }
        }
        self.parts.insert(key.clone(), held);
    }

    /// Bring the rows to what the parts hold.
    fn show(&mut self) {
        let mut games: HashMap<EntryId, Arc<Game>> = HashMap::new();
        for game in self.parts.values().flat_map(|part| &part.games) {
            let shown = games.entry(game.id()).or_insert_with(|| Arc::clone(game));
            // In two playlists, the one that says what plays it.
            if shown.run == Run::NoCore && game.run != Run::NoCore {
                *shown = Arc::clone(game);
            }
        }
        for (id, picture, art) in self.parts.values().flat_map(|part| &part.pictures) {
            if let Some(game) = games.get_mut(id)
                && let wanted = (*picture, art.path.clone())
                && game.elsewhere.contains(&wanted)
            {
                Arc::make_mut(game).show_as(*picture, Some(art.clone()));
            }
        }
        let gone: Vec<EntryId> = self
            .rows
            .keys()
            .filter(|id| !games.contains_key(id))
            .copied()
            .collect();
        for id in &gone {
            self.rows.remove(id);
        }
        let known = self.games.lock().clone();
        let mut added = Vec::new();
        for (id, game) in &games {
            // The same as it was read before: its row stands.
            if self.rows.contains_key(id) && known.get(id).is_some_and(|was| was == game) {
                continue;
            }
            let entry = game.entry();
            self.rows.insert(*id, entry.clone());
            added.push(entry);
        }
        // Known before it is listed: a row pressed at once is a game's.
        *self.games.lock() = games;
        if !gone.is_empty() {
            self.sink.send(ListingEvent::Removed(gone));
        }
        if !added.is_empty() {
            self.sink.send(ListingEvent::Added(added));
        }
    }

    /// Once every part answered, or is waited for no more: what no part
    /// holds any more is taken out, the folders are followed, and the
    /// listing is whole. What is behind a part that did not answer stands
    /// as it was. Pictures are not waited for.
    fn settled(&mut self) {
        let waits = |key: &Key| key.kind != Kind::Pictures;
        if !self.overdue && self.left.keys().any(waits) {
            return;
        }
        let (asked, left, lost) = (&self.asked, &self.left, &mut self.lost);
        let stays =
            |key: &Key| asked.contains(key) || left.keys().any(|behind| behind.leads_to(key));
        let before = self.parts.len();
        self.parts.retain(|key, part| {
            let stays = stays(key);
            if !stays && key.kind == Kind::Library {
                lost.extend(part.follow.drain(..));
            }
            stays
        });
        self.failed.retain(|key, _| stays(key));
        if self.parts.len() != before {
            self.show();
        }
        self.watch();
        self.whole();
    }

    /// Say how the listing stands, where it does not stand so already: it
    /// is whole, or a library could not be read, once each.
    fn whole(&mut self) {
        let first = self
            .failed
            .iter()
            .next()
            .map(|(key, why)| (key.launcher, why.clone()));
        if self.rows.is_empty()
            && let Some((launcher, why)) = first
        {
            // An end of its own: whole once a later reading finds it so.
            self.end = End::Failed;
            let said = unread(launcher, &why);
            self.sink.send(ListingEvent::Error(ListingError::new(said)));
            return;
        }
        for (key, why) in &self.failed {
            if self.told_of.insert(key.clone()) {
                self.notify(NotifyLevel::Warning, unread(key.launcher, why));
            }
        }
        if self.end != End::Whole {
            self.end = End::Whole;
            self.sink.send(ListingEvent::Complete);
        }
    }

    /// Some part has not answered yet: the others are shown as they are,
    /// which is said where the user waits for them.
    fn late(&mut self) {
        self.waited = true;
        self.libraries();
        let waits = self.left.keys().filter(|key| key.kind != Kind::Pictures);
        if self.end == End::Reading
            && let Some(waits) = waits.min().map(|key| key.path.display().to_string())
        {
            self.notify(
                NotifyLevel::Info,
                words!(
                    games_drive_waits =
                        "{ $folder } does not answer yet: its games appear once it does",
                    folder = waits,
                    note =
                        "folder: a folder of games on a drive or a server that is slow to answer."
                ),
            );
        }
        self.overdue = true;
        self.settled();
    }

    fn notify(&self, level: NotifyLevel, said: Words) {
        // Not under the lock, which what is told may ask for.
        let app = self.state.app.lock().upgrade();
        if let Some(app) = app {
            app.notify(level, said);
        }
    }

    /// Follow the folders the libraries were read from, and no other. One
    /// not followed yet is followed only where its part just answered: on
    /// a drive that does not, that would wait for it here.
    fn watch(&mut self) {
        let mut follow = self.lost.clone();
        for (key, part) in &self.parts {
            let answered = self.asked.contains(key) && !self.left.contains_key(key);
            let followed = |folder: &&PathBuf| answered || self.followed.contains(*folder);
            follow.extend(part.follow.iter().filter(followed).cloned());
        }
        if self.watcher.is_none() && !follow.is_empty() {
            let told = self.told.clone();
            self.watcher = Settled::start(
                "skwir-games-watch",
                SETTLE,
                Launcher::any_reads,
                move || told.send(Told::Changed).is_ok(),
            );
        }
        let Some(watcher) = &mut self.watcher else {
            return;
        };
        self.followed.retain(|folder| {
            let stays = follow.contains(folder);
            if !stays {
                watcher.unwatch(folder);
            }
            stays
        });
        for folder in follow {
            if !self.followed.contains(&folder) && watcher.watch(&folder) {
                self.followed.insert(folder);
            }
        }
    }
}

fn unread(launcher: Launcher, why: &Words) -> Words {
    words!(
        games_library_failed = "The games of { $launcher } could not be read: { $error }",
        launcher = launcher.name(),
        error = why.clone(),
        note = "launcher: the program that installed them (Steam, Lutris); error: why its library could not be read."
    )
}
