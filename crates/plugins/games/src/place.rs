//! The place the games are listed in (`games:`, `games:/steam` for one
//! launcher's): read as it opens, each library on the disk it is on, and
//! again when the launchers write their own files, watched while the place
//! is shown and only then.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use parking_lot::Mutex;
use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::command::Invocation;
use skwir_core::entry::{Entry, EntryId};
use skwir_core::fs::Settled;
use skwir_core::fs::reach::Reads;
use skwir_core::games;
use skwir_core::location::{
    Criterion, Crumb, EmptyState, EventSink, ListingError, ListingEvent, Location,
    LocationProvider, OpenContext, OpenLocation, SortKey, SortSpec, Toggle, Trail, Verbs,
};
use skwir_core::orders::Order;
use skwir_core::scheduler::{Priority, Scheduler};
use skwir_core::words;
use skwir_core::words::Words;

use crate::launcher::{Game, Key, Launcher, Part, Read, Run};
use crate::machine::{Machine, Source};

/// How long the first reading may take before what was found is said to be
/// all there is for now: a drive that does not answer brings its games when
/// it does.
const ANSWERS_WITHIN: Duration = Duration::from_secs(10);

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
    /// The launchers with a library here, as last looked for.
    found: Mutex<Vec<Launcher>>,
    /// The games of each place open, by their rows.
    shown: Mutex<Vec<Weak<Table>>>,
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

    fn machine(&self) -> Option<Machine> {
        self.machine.clone().or_else(Machine::here)
    }

    /// The launchers found, in their order.
    pub fn launchers(&self) -> Vec<Launcher> {
        self.found.lock().clone()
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

    /// The launchers with a library are `sources`': the sidebar shows the
    /// place while there is one, and it says which.
    pub fn found(&self, sources: &[Source]) {
        let mut launchers: Vec<Launcher> = sources.iter().map(|source| source.launcher).collect();
        launchers.sort_unstable();
        launchers.dedup();
        {
            let mut found = self.found.lock();
            if *found == launchers {
                return;
            }
            found.clone_from(&launchers);
        }
        if let Some(app) = self.app.lock().upgrade() {
            let place = (!launchers.is_empty()).then(crate::sidebar_place);
            app.registry.places.replace_owner(crate::ID, place);
        }
    }

    /// Look for the launchers, on a worker.
    pub fn look(self: &Arc<Self>, app: &App) {
        let Some(machine) = self.machine() else {
            return;
        };
        let state = Arc::clone(self);
        app.scheduler.spawn_reading(
            Reads::path(&machine.home),
            Priority::Background,
            "games-look",
            app.lifetime().child(),
            move || state.found(&machine.sources()),
        );
    }

    /// Nothing found: the plugin is off.
    pub fn forget(&self) {
        self.found.lock().clear();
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
    /// The libraries there are, for reading number `.0`.
    Sources(u64, Vec<Source>),
    /// What reading a part found, for reading number `.0`.
    Read(u64, Key, Read),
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
            round: 0,
            left: HashSet::new(),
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
    /// Which reading this is: what an earlier one still finds is left out.
    round: u64,
    /// The parts of this reading not answered yet, and all it asked.
    left: HashSet<Key>,
    asked: HashSet<Key>,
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
        let mut answers_by = crossbeam_channel::after(self.state.answers_within);
        // When a change heard is read, while one waits.
        let mut again = crossbeam_channel::never();
        self.begin();
        loop {
            crossbeam_channel::select! {
                recv(signal.receiver()) -> _ => return,
                recv(answers_by) -> _ => self.late(),
                recv(again) -> _ => {
                    again = crossbeam_channel::never();
                    began = Instant::now();
                    self.begin();
                }
                recv(hears) -> told => match told {
                    Err(_) => return,
                    Ok(Told::Sources(round, sources)) if round == self.round => {
                        self.sources(sources);
                    }
                    Ok(Told::Read(round, key, read)) if round == self.round => {
                        self.read(&key, read);
                    }
                    Ok(Told::Sources(..) | Told::Read(..)) => {}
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
                        answers_by = crossbeam_channel::after(self.state.answers_within);
                        self.begin();
                    }
                },
            }
        }
    }

    /// Read everything, as a reading of its own.
    fn begin(&mut self) {
        self.round += 1;
        self.left.clear();
        self.asked.clear();
        let Some(machine) = self.state.machine() else {
            self.whole();
            return;
        };
        let (told, round) = (self.told.clone(), self.round);
        self.scheduler.spawn_reading(
            Reads::path(&machine.home),
            Priority::Visible,
            "games-launchers",
            self.cancel.clone(),
            move || {
                let _ = told.send(Told::Sources(round, machine.sources()));
            },
        );
    }

    fn sources(&mut self, sources: Vec<Source>) {
        self.state.found(&sources);
        for source in sources {
            if self.only.is_none_or(|only| only == source.launcher) {
                self.ask(Part::Library(Arc::new(source)));
            }
        }
        self.settled();
    }

    /// Have `part` read, in the lane of the disk it is on.
    fn ask(&mut self, part: Part) {
        let key = part.key();
        if !self.asked.insert(key.clone()) {
            return;
        }
        self.left.insert(key.clone());
        let (told, round, cancel) = (self.told.clone(), self.round, self.cancel.clone());
        self.scheduler.spawn_reading(
            Reads::path(&key.3),
            Priority::Visible,
            "games-library",
            self.cancel.clone(),
            move || {
                let read = part.read(&cancel);
                if !cancel.is_cancelled() {
                    let _ = told.send(Told::Read(round, key, read));
                }
            },
        );
    }

    fn read(&mut self, key: &Key, read: Read) {
        self.left.remove(key);
        let before = self.parts.remove(key);
        let games = read.games.into_iter().map(Arc::new).collect();
        let mut held = Held {
            games,
            follow: read.follow,
            more: read.more,
        };
        if let Some(error) = read.failed {
            tracing::warn!("{} in {}: {error:#}", key.0.name(), key.3.display());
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
                let stays = |game: &Arc<Game>| read.unread.contains(&game.key);
                held.games.extend(before.games.into_iter().filter(stays));
            }
        }
        for part in &held.more {
            self.ask(part.clone());
        }
        self.parts.insert(key.clone(), held);
        self.show();
        self.settled();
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

    /// Once every part answered: what no part holds any more is taken
    /// out, the folders are followed, and the listing is whole.
    fn settled(&mut self) {
        if !self.left.is_empty() {
            return;
        }
        let (asked, lost) = (&self.asked, &mut self.lost);
        let before = self.parts.len();
        self.parts.retain(|key, part| {
            let stays = asked.contains(key);
            if !stays && !key.2 {
                lost.extend(part.follow.drain(..));
            }
            stays
        });
        self.failed.retain(|key, _| asked.contains(key));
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
            .map(|(key, why)| (key.0, why.clone()));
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
                self.notify(NotifyLevel::Warning, unread(key.0, why));
            }
        }
        if self.end != End::Whole {
            self.end = End::Whole;
            self.sink.send(ListingEvent::Complete);
        }
    }

    /// Some part has not answered yet: the others are shown as they are.
    fn late(&mut self) {
        if self.end != End::Reading {
            return;
        }
        if let Some(waits) = self
            .left
            .iter()
            .min()
            .map(|key| key.3.display().to_string())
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
        self.whole();
    }

    fn notify(&self, level: NotifyLevel, said: Words) {
        if let Some(app) = self.state.app.lock().upgrade() {
            app.notify(level, said);
        }
    }

    /// Follow the folders the libraries were read from, and no other.
    fn watch(&mut self) {
        let mut follow = self.lost.clone();
        for part in self.parts.values() {
            follow.extend(part.follow.iter().cloned());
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
