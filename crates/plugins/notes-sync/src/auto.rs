//! Syncing by itself (ADR-181, 6), while Skwir is open and the user said
//! so. What is changed in Skwir is told a few seconds after; what the
//! other machines' files say is taken in as they change; and the files
//! other programs changed are found as someone looks at Skwir, by their
//! change times. A thread waits for all three and starts passes, each on a
//! thread of its own, one at a time for a folder: a server that stops
//! answering holds that folder's alone.

use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use parking_lot::Mutex;
use skwir_core::app::{App, NotifyAction};
use skwir_core::cancel::CancelToken;
use skwir_core::command::Invocation;
use skwir_core::fs::watch::Settled;
use skwir_core::op::{Change, Plan, PlanId, Verdict};
use skwir_core::settings::{self, SettingSpec};
use skwir_core::words;
use skwir_core::words::{Moment, Name, Shape, Words};

use crate::place::Stamps;
use crate::step::{Held, Of};
use crate::sync::{self, Ask, Asked};
use crate::turn::{self, Turn};
use crate::walk::These;
use crate::{ID, SYNC, carry, tags};

/// Whether the folders are synced by themselves.
pub(crate) const AUTOMATIC: &str = "notes-sync.automatic";

/// How long nothing changes here before it is told: a few files tagged one
/// after the other are told once.
const QUIET: Duration = Duration::from_secs(3);
/// How often a sync folder no watch follows (a server's) is looked at,
/// someone looking at Skwir or nobody.
const LOOKED: Duration = Duration::from_mins(1);
const UNLOOKED: Duration = Duration::from_mins(5);
/// How long after a look for what other programs changed the next may be:
/// where change times tell, only times are read; elsewhere every file's
/// notes are.
const WALKED: Duration = Duration::from_mins(10);
const WALKED_WHOLE: Duration = Duration::from_hours(1);
/// How soon what files here could not be given is tried again, four times
/// longer each time, and after how many times it is said.
const AGAIN: Duration = Duration::from_secs(5);
const SAID: u32 = 3;
/// How often before it is left to the passes something new asks for.
const TRIED: u32 = 8;
/// How soon after a run of the user's command the next may be, to carry
/// what was written here; and how often it runs to bring what the other
/// machines wrote, someone looking at Skwir or nobody. The tests, which run
/// real tools, wait seconds.
const CARRIED: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 2 * 60 });
const BROUGHT: Duration = Duration::from_secs(if cfg!(test) { 4 } else { 5 * 60 });
const BROUGHT_UNLOOKED: Duration = Duration::from_mins(15);
/// How long a folder another Skwir syncs is left to it.
const TAKEN: Duration = Duration::from_secs(5);

/// What the waiting thread is told.
enum Told {
    /// A plan changed files.
    Changed(PlanId, Vec<Touched>),
    /// The sync folder changed.
    Shared,
    /// A window came to the front.
    Looked,
    /// The settings changed.
    Settings,
    /// A plan is about to run whose changes are no news: a pass's.
    Planned(PlanId),
    /// A pass over the folder ended; `None`: it found the other machines'
    /// files as they were.
    Ended(Of, Option<Box<Passed>>),
    /// The user's command ended, and why badly.
    Carried(Option<Words>),
}

/// A path a plan changed.
struct Touched {
    path: PathBuf,
    how: How,
}

#[derive(Clone, Copy)]
enum How {
    /// Its notes alone.
    Noted,
    /// The entry itself came there, with all it holds.
    Came,
    /// It went from there, with all it holds.
    Left,
}

fn touched(changes: &[Change]) -> Vec<Touched> {
    let one = |path: &PathBuf, how| Touched {
        path: path.clone(),
        how,
    };
    let mut all = Vec::new();
    for change in changes {
        match change {
            Change::Rename { from, to } | Change::Move { from, to } => {
                all.extend([one(from, How::Left), one(to, How::Came)]);
            }
            Change::Copy { to, .. } => all.push(one(to, How::Came)),
            Change::Swap { a, b } => {
                let each = [a, b].into_iter();
                all.extend(each.flat_map(|at| [one(at, How::Left), one(at, How::Came)]));
            }
            Change::Restore { path } => all.push(one(path, How::Came)),
            Change::Metadata { path, .. } => all.push(one(path, How::Noted)),
            _ => {}
        }
    }
    all
}

/// The plugin's end of the waiting thread, while there is one.
#[derive(Clone, Default)]
pub(crate) struct Automatic(Arc<Mutex<Inner>>);

#[derive(Default)]
struct Inner {
    /// Someone looked at Skwir: a process that shows no window (a command
    /// given in a terminal) syncs nothing by itself.
    looked: bool,
    running: Option<(Sender<Told>, CancelToken)>,
}

impl Automatic {
    /// Tell the thread, if there is one, what a plan changed.
    pub(crate) fn changed(&self, plan: PlanId, changes: &[Change]) {
        let inner = self.0.lock();
        if let Some((tell, _)) = &inner.running {
            let touched = touched(changes);
            if !touched.is_empty() {
                let _ = tell.send(Told::Changed(plan, touched));
            }
        }
    }

    pub(crate) fn looked(&self, app: &App, held: &Held, lifetime: &CancelToken) {
        if !app.looked_at_own() {
            return;
        }
        self.0.lock().looked = true;
        if !self.follow(app, held, lifetime) {
            self.tell(Told::Looked);
        }
    }

    pub(crate) fn settings(&self, app: &App, held: &Held, lifetime: &CancelToken) {
        if !self.follow(app, held, lifetime) {
            self.tell(Told::Settings);
        }
    }

    fn tell(&self, told: Told) {
        if let Some((tell, _)) = &self.0.lock().running {
            let _ = tell.send(told);
        }
    }

    pub(crate) fn stop(&self) {
        if let Some((_, cancel)) = self.0.lock().running.take() {
            cancel.cancel();
        }
    }

    /// Start or stop the thread as the setting says. Whether it did.
    fn follow(&self, app: &App, held: &Held, lifetime: &CancelToken) -> bool {
        let on = app.settings.get::<bool>(AUTOMATIC).unwrap_or(false);
        let mut inner = self.0.lock();
        match (&inner.running, on && inner.looked) {
            (None, true) => {
                let (tell, told) = crossbeam_channel::unbounded();
                let cancel = lifetime.child();
                let follower = Follower {
                    app: app.weak(),
                    held: held.clone(),
                    tell: tell.clone(),
                    cancel: cancel.clone(),
                    folders: Vec::new(),
                    carrying: Carrying::default(),
                    place: None,
                    misnamed: None,
                    watch: None,
                    looked_at: None,
                    own: HashSet::new(),
                    asked: HashSet::new(),
                    standing: None,
                    said: None,
                };
                let started = std::thread::Builder::new()
                    .name("notes-sync-wait".into())
                    .spawn(move || follower.run(&told));
                if started.is_ok() {
                    inner.running = Some((tell, cancel));
                }
                true
            }
            (Some((_, cancel)), false) => {
                cancel.cancel();
                inner.running = None;
                drop(inner);
                app.settings.declare(spec(on, &State::default()));
                app.take_back_question(ID);
                true
            }
            _ => false,
        }
    }
}

/// How a folder synced by itself stands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct State {
    /// When it last was, and with how many other machines.
    synced: Option<(i64, usize)>,
    /// Files whose notes went missing here, waiting to be looked over.
    waits: usize,
    /// Folders never synced: the first is looked over.
    first: Vec<String>,
    /// Why one is not synced.
    failed: Option<Words>,
}

/// What a pass over a folder came to.
#[derive(Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is one thing told of a pass, none a state of another"
)]
pub(crate) struct Passed {
    /// Another Skwir is syncing: later.
    pub later: bool,
    /// Never synced: left for the user to look over.
    pub first: bool,
    /// Every file was looked at, whatever failed after.
    pub walked: bool,
    pub waits: usize,
    pub others: usize,
    pub failed: Option<Words>,
    /// Why another machine's file was not read: the folder is synced with
    /// the others all the same.
    pub wrong: Option<Words>,
    /// Why some files here were not given their notes: tried again.
    pub left: Option<Words>,
    /// The other machines' files as they were before it read them.
    pub stamps: Option<Stamps>,
    /// What the settings held of tags once it ended.
    pub tags: Option<tags::Local>,
    /// This machine's files were written.
    pub wrote: bool,
}

/// How what other programs change in a folder is found.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Walks {
    /// By the change times of its files.
    Times,
    /// By reading them all, their change times telling nothing of notes.
    Whole,
    /// Not unasked: it is on a server.
    Never,
}

/// What a pass was asked.
struct Running {
    these: These,
    walk: bool,
}

/// One folder synced by itself.
struct Following {
    of: Of,
    /// Where its path leads, for a plan that names it so.
    leads: PathBuf,
    /// When a pass is due.
    due: Option<Instant>,
    /// The next is for nothing but the other machines' files, where they
    /// changed.
    peek: bool,
    /// The next looks for what other programs changed.
    walk: bool,
    /// The one under way, asked again where it fails.
    running: Option<Running>,
    /// When the last began.
    began: Option<Instant>,
    /// When what could not be given files here is given again, and how
    /// often it was tried.
    again: Option<Instant>,
    tries: u32,
    these: These,
    walked: Option<Instant>,
    /// How what other programs changed is found.
    walks: Walks,
    stamps: Option<Stamps>,
    last: Passed,
    synced: Option<i64>,
}

impl Following {
    fn new(of: Of) -> Self {
        let remote = skwir_core::fs::reach::holding(&of.folder).is_some();
        // Not asked of a server, which may not answer.
        let leads = (!remote).then(|| std::fs::canonicalize(&of.folder).ok());
        let leads = leads.flatten().unwrap_or_else(|| of.folder.clone());
        Following {
            walks: if remote {
                Walks::Never
            } else if skwir_platform::filesystem::change_times_tell(&of.folder) {
                Walks::Times
            } else {
                Walks::Whole
            },
            leads,
            of,
            due: Some(Instant::now()),
            peek: false,
            walk: true,
            running: None,
            began: None,
            again: None,
            tries: 0,
            these: These::default(),
            walked: None,
            stamps: None,
            last: Passed::default(),
            synced: None,
        }
    }

    /// What a pass was asked and did not do is the next one's.
    fn ask_again(&mut self, asked: Running) {
        self.these.take(asked.these);
        self.walk |= asked.walk;
    }

    fn soon(&mut self, wait: Duration) {
        self.due = Some(Instant::now() + wait);
    }

    /// Take what of `touched` lies in it; whether something does.
    fn touch(&mut self, touched: &[Touched]) -> bool {
        let mut any = false;
        let own = self.of.place().own();
        for one in touched {
            // A sync the user looked over.
            any |= one.path == own;
            let key = crate::walk::relative(&self.of.folder, &one.path)
                .or_else(|| crate::walk::relative(&self.leads, &one.path));
            let Some(key) = key.filter(|key| !key.is_empty()) else {
                continue;
            };
            any = true;
            match one.how {
                How::Left => {
                    self.these.left.insert(key);
                    continue;
                }
                How::Came => {
                    self.these.below.insert(key.clone());
                }
                How::Noted => {}
            }
            self.these.keys.insert(key);
        }
        any
    }
}

/// The user's command as it is run by itself.
#[derive(Default)]
struct Carrying {
    due: Option<Instant>,
    ran: Option<Instant>,
    busy: bool,
    failed: Option<Words>,
}

/// The waiting thread.
struct Follower {
    app: std::sync::Weak<App>,
    held: Held,
    tell: Sender<Told>,
    cancel: CancelToken,
    folders: Vec<Following>,
    carrying: Carrying,
    place: Option<PathBuf>,
    /// Why a folder the settings list cannot be synced: its name.
    misnamed: Option<Words>,
    /// The watch of the sync folder, where one can follow it.
    watch: Option<Settled>,
    /// When the sync folder was last looked at.
    looked_at: Option<Instant>,
    /// The plans made here: what they change is no news.
    own: HashSet<PlanId>,
    /// The folders asked about since Skwir started, and what for.
    asked: HashSet<(String, bool)>,
    /// The one of them that stands in the window.
    standing: Option<(String, bool)>,
    /// What the setting says.
    said: Option<State>,
}

impl Follower {
    fn run(mut self, told: &Receiver<Told>) {
        self.read_settings();
        let stopped = self.cancel.subscribe();
        loop {
            self.start_due();
            self.carry();
            self.say();
            let wait = self.wait();
            crossbeam_channel::select! {
                recv(stopped.receiver()) -> _ => return,
                recv(told) -> told => match told {
                    Ok(told) => self.take(told),
                    Err(_) => return,
                },
                default(wait) => {}
            }
            if self.cancel.is_cancelled() || self.app.strong_count() == 0 {
                return;
            }
            if self.looked_at.is_none_or(|at| at.elapsed() >= self.pace()) {
                self.look();
            }
        }
    }

    /// How often the sync folder is looked at: never more than each some
    /// minutes where a watch follows it.
    fn pace(&self) -> Duration {
        let looked = self.app.upgrade().is_some_and(|app| app.looked_at());
        if self.watch.is_none() && looked {
            LOOKED
        } else {
            UNLOOKED
        }
    }

    fn wait(&self) -> Duration {
        let now = Instant::now();
        let look = self.looked_at.map_or(now, |at| at + self.pace());
        let due = self
            .folders
            .iter()
            .filter(|f| f.running.is_none())
            .flat_map(|f| [f.due, f.again])
            .flatten();
        let carry = self.carrying.due.filter(|_| !self.carrying.busy);
        let next = due.chain(carry).chain([look]).min().unwrap_or(look);
        next.saturating_duration_since(now)
            .max(Duration::from_millis(50))
    }

    fn take(&mut self, told: Told) {
        match told {
            Told::Changed(plan, touched) => {
                if self.own.remove(&plan) {
                    return;
                }
                for folder in &mut self.folders {
                    if folder.touch(&touched) {
                        folder.peek = false;
                        folder.soon(QUIET);
                    }
                }
            }
            Told::Shared => self.look(),
            Told::Looked => {
                for folder in &mut self.folders {
                    let every = match folder.walks {
                        Walks::Times => WALKED,
                        _ => WALKED_WHOLE,
                    };
                    let old = folder.walked.is_none_or(|at| at.elapsed() >= every);
                    let since = |wait| folder.began.is_none_or(|at| at.elapsed() >= wait);
                    if old && folder.walks != Walks::Never {
                        folder.walk = true;
                        folder.soon(Duration::ZERO);
                    } else if folder.last.failed.is_some() && since(LOOKED) {
                        // Mounted since, or its disk has room again.
                        folder.peek = false;
                        folder.soon(Duration::ZERO);
                    }
                }
                self.look();
            }
            Told::Settings => self.read_settings(),
            Told::Planned(plan) => {
                self.own.insert(plan);
            }
            Told::Ended(of, passed) => self.ended(&of, passed),
            Told::Carried(failed) => {
                self.carrying.busy = false;
                self.carrying.ran = Some(Instant::now());
                self.carrying.failed = failed;
                self.look();
            }
        }
    }

    /// Follow the folders the settings list now, those followed already as
    /// they stand.
    fn read_settings(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let place = crate::shared(&app).ok();
        let (folders, misnamed) = (place.as_ref())
            .map(|place| crate::every(&app, place))
            .unwrap_or_default();
        self.misnamed = misnamed.map(Words::of_error);
        let mut was = std::mem::take(&mut self.folders);
        for of in folders {
            let kept = was.iter().position(|f| f.of == of);
            self.folders.push(match kept {
                Some(at) => was.swap_remove(at),
                None => Following::new(of),
            });
        }
        if place != self.place {
            self.place = place;
            self.watch = None;
        }
        self.look();
    }

    /// Look at the sync folder: a folder whose other machines' files
    /// changed is due. Its watch is made again where it has none.
    fn look(&mut self) {
        self.looked_at = Some(Instant::now());
        let Some(place) = &self.place else { return };
        if self.watch.is_none() && skwir_core::fs::reach::holding(place).is_none() {
            let tell = self.tell.clone();
            let relevant = |path: &Path| {
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("jsonl"))
            };
            let settled = Settled::start(
                "notes-sync-watch",
                Duration::from_millis(500),
                relevant,
                move || tell.send(Told::Shared).is_ok(),
            );
            self.watch = settled.and_then(|mut settled| settled.watch(place).then_some(settled));
        }
        // Looked at by a pass, on its thread: a server may not answer.
        for folder in &mut self.folders {
            if folder.running.is_none() && folder.due.is_none() {
                folder.peek = true;
                folder.soon(Duration::ZERO);
            }
        }
    }

    /// Start a pass over each folder due.
    fn start_due(&mut self) {
        let now = Instant::now();
        for folder in &mut self.folders {
            if folder.running.is_some() {
                continue;
            }
            if folder.again.is_some_and(|at| at <= now) {
                folder.peek = false;
                folder.due = Some(now);
            }
            if folder.due.is_none_or(|due| due > now) {
                continue;
            }
            folder.due = None;
            folder.began = Some(now);
            // A first sync the user made since is seen by a pass alone.
            let peek = std::mem::take(&mut folder.peek) && !folder.walk && !folder.last.first;
            if !peek {
                folder.again = None;
            }
            let known = peek.then(|| (folder.stamps.clone(), folder.last.tags.clone()));
            let these = std::mem::take(&mut folder.these);
            let walk = std::mem::take(&mut folder.walk);
            folder.running = Some(Running {
                these: these.clone(),
                walk,
            });
            let reading = match (walk, folder.walks) {
                (true, Walks::Times) => Asked::Changed(these),
                (true, Walks::Whole) => Asked::Whole,
                _ => Asked::These(these),
            };
            let of = folder.of.clone();
            let (weak, held) = (self.app.clone(), self.held.clone());
            let (tell, cancel) = (self.tell.clone(), self.cancel.clone());
            let pass = move || {
                let Some(app) = weak.upgrade() else { return };
                if known.is_some_and(|known| {
                    known == (of.place().stamps(), tags::local(&app, &of.place))
                }) {
                    let _ = tell.send(Told::Ended(of.clone(), None));
                    return;
                }
                let passed = pass(&app, &held, &cancel, &of, reading, &|plan| {
                    let _ = tell.send(Told::Planned(plan));
                });
                let _ = tell.send(Told::Ended(of.clone(), Some(Box::new(passed))));
            };
            let started = std::thread::Builder::new()
                .name("notes-sync".into())
                .spawn(pass);
            if let Err(error) = started {
                tracing::warn!(%error, "notes-sync: a pass was not started");
                if let Some(asked) = folder.running.take() {
                    folder.ask_again(asked);
                }
                folder.soon(LOOKED);
            }
        }
    }

    /// Run the user's command where it is due: some time after this
    /// machine's files were written, and from time to time to bring the
    /// others'.
    fn carry(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let runs = !self.folders.is_empty() && carry::line(&app).is_some();
        let Some(place) = self.place.clone().filter(|_| runs) else {
            self.carrying.due = None;
            self.carrying.failed = None;
            return;
        };
        let carrying = &mut self.carrying;
        let every = if app.looked_at() {
            BROUGHT
        } else {
            BROUGHT_UNLOOKED
        };
        let now = Instant::now();
        let bring = carrying.ran.map_or(now, |ran| ran + every);
        let due = carrying.due.map_or(bring, |due| due.min(bring));
        carrying.due = Some(due);
        if carrying.busy || due > now {
            return;
        }
        carrying.due = None;
        carrying.busy = true;
        let (weak, tell, cancel) = (self.app.clone(), self.tell.clone(), self.cancel.clone());
        let run = move || {
            let Some(app) = weak.upgrade() else { return };
            let failed = carry::run(&app, &place, &cancel).err();
            let _ = tell.send(Told::Carried(failed.map(Words::of_error)));
        };
        let started = std::thread::Builder::new()
            .name("notes-sync-carry".into())
            .spawn(run);
        if started.is_err() {
            carrying.busy = false;
            carrying.ran = Some(now);
        }
    }

    fn ended(&mut self, of: &Of, passed: Option<Box<Passed>>) {
        let Some(folder) = self.folders.iter_mut().find(|f| f.of == *of) else {
            return;
        };
        let asked = folder.running.take();
        let Some(passed) = passed else {
            // Nothing new there: what it was asked besides is still due.
            if let Some(asked) = asked.filter(|asked| asked.these != These::default()) {
                folder.ask_again(asked);
                folder.soon(Duration::ZERO);
            }
            return;
        };
        if let Some(asked) = asked
            && (passed.later || passed.failed.is_some())
        {
            let walk = asked.walk && !passed.walked;
            folder.ask_again(Running { walk, ..asked });
        }
        if passed.later {
            folder.soon(TAKEN);
            return;
        }
        if passed.left.is_some() && folder.tries < TRIED {
            // Sooner at first: another program held the file, or the user
            // changed it meanwhile. A disk full or read-only takes longer.
            let wait = AGAIN * 4_u32.saturating_pow(folder.tries.min(8));
            folder.again = Some(Instant::now() + wait.min(WALKED_WHOLE));
            folder.tries += 1;
        } else if passed.left.is_none() {
            folder.tries = 0;
        }
        if passed.walked {
            folder.walked = Some(Instant::now());
        }
        folder.stamps.clone_from(&passed.stamps);
        if passed.wrote {
            let soon = Instant::now() + QUIET;
            let soon = (self.carrying.ran).map_or(soon, |ran| soon.max(ran + CARRIED));
            let due = self.carrying.due;
            self.carrying.due = Some(due.map_or(soon, |due| due.min(soon)));
        }
        if passed.failed.is_none() && !passed.first {
            folder.synced = Some(now_seconds());
        }
        folder.last = *passed;
    }

    /// Say in Settings how the sync stands, and ask once for what waits to
    /// be looked over.
    fn say(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let mut state = State {
            failed: crate::shared(&app).err().map(Words::of_error),
            ..State::default()
        };
        for folder in &self.folders {
            if folder.last.first {
                state.first.push(folder.of.name.clone());
            }
            state.waits += folder.last.waits;
            let last = &folder.last;
            let left = last.left.as_ref().filter(|_| folder.tries >= SAID);
            let failed = last.failed.as_ref().or(last.wrong.as_ref()).or(left);
            state.failed = state.failed.or_else(|| failed.cloned());
            let synced = folder.synced.map(|at| (at, folder.last.others));
            state.synced = state.synced.max(synced);
        }
        state.failed = (state.failed)
            .or_else(|| self.misnamed.clone())
            .or_else(|| self.carrying.failed.clone());
        if self.said.as_ref() != Some(&state) {
            app.settings.declare(spec(true, &state));
            app.wake();
            self.said = Some(state);
        }
        // A question looked over, or moot, goes; the next is asked once it
        // did, and the same again should it come back.
        if let Some(asked) = &self.standing {
            let (id, first) = asked;
            let folder = self.folders.iter().find(|folder| folder.of.id == *id);
            let stands = folder.is_some_and(|folder| {
                let last = &folder.last;
                if *first { last.first } else { last.waits > 0 }
            });
            if stands {
                return;
            }
            app.take_back_question(ID);
            self.asked.remove(asked);
            self.standing = None;
        }
        if !app.looked_at_own() {
            return;
        }
        for folder in &self.folders {
            let (first, waits) = (folder.last.first, folder.last.waits);
            let asking = (folder.of.id.clone(), first);
            if (!first && waits == 0) || self.asked.contains(&asking) {
                continue;
            }
            self.asked.insert(asking.clone());
            self.standing = Some(asking);
            let look = NotifyAction {
                label: words!(
                    notes_sync_look = "Look Over",
                    note = "A button on a question: opens the review of a sync of notes."
                ),
                command: Invocation::with_args(SYNC, &serde_json::json!({ "id": folder.of.id })),
                answers: true,
            };
            app.ask_quietly(ID, question(&folder.of.name, first, waits), vec![look]);
            // One at a time: the next once this one is answered.
            break;
        }
    }
}

fn question(folder: &str, first: bool, waits: usize) -> Words {
    if first {
        words!(
            notes_sync_ask_first =
                "The notes of { $folder } are ready for a first sync with your other machines",
            folder = Name(folder.to_owned()),
            note = "A question that stays, with the button Look Over: a folder set to sync by itself was never synced. folder: its name."
        )
    } else {
        words!(
            notes_sync_ask_waits = "{ $count ->
                [one] A file in { $folder } had its notes lost or replaced outside Skwir. Look it over?
               *[other] { $count } files in { $folder } had their notes lost or replaced outside Skwir. Look them over?
            }",
            count = waits,
            folder = Name(folder.to_owned()),
            note = "A question that stays, with the button Look Over: tags, ratings or comments are gone from files, or an older copy of a file was put back, and Skwir did neither. folder: the synced folder's name."
        )
    }
}

fn now_seconds() -> i64 {
    i64::try_from(crate::walk::now() / 1000).unwrap_or(0)
}

/// Sync the folder `of` once, nobody looking over it. `made` is told the
/// plan's id before it runs.
pub(crate) fn pass(
    app: &App,
    held: &Held,
    cancel: &CancelToken,
    of: &Of,
    reading: Asked,
    made: &dyn Fn(PlanId),
) -> Passed {
    let failed = |error: anyhow::Error| Passed {
        failed: Some(Words::of_error(error)),
        ..Passed::default()
    };
    // Two Skwirs of this machine write one file and keep one base.
    let Some(_turn) = Turn::take(&turn::folder(of)) else {
        return Passed {
            later: true,
            ..Passed::default()
        };
    };
    let stamps = of.place().stamps();
    let had = of.place().own_stamps();
    let walked = Cell::new(false);
    let ask = Ask {
        by_itself: true,
        reading,
        walked: &walked,
    };
    let found = sync::one(app, held, cancel, of, &ask);
    let walked = walked.get();
    let found = match found {
        Ok(found) => found,
        Err(error) => {
            return Passed {
                walked,
                stamps,
                ..failed(error)
            };
        }
    };
    let passed = Passed {
        first: found.first,
        walked,
        waits: found.left.waits,
        others: found.left.others,
        wrong: found.left.wrong.into_iter().next(),
        stamps,
        ..Passed::default()
    };
    if passed.first {
        return passed;
    }
    let mut steps = found.steps;
    // Shared by the folders: another's pass gives them, or this one.
    let _tags = Turn::wait(&turn::tags(&of.place), TAKEN, Some(cancel));
    match tags::one(app, held, &of.place, &of.machine, true) {
        Ok(Some(share)) if share.changes() => steps.push(Box::new(share)),
        Ok(Some(share)) => {
            if let Err(error) = share.tell(held) {
                return Passed {
                    failed: Some(Words::of_error(error)),
                    ..passed
                };
            }
        }
        Ok(None) => {}
        Err(error) => {
            return Passed {
                failed: Some(Words::of_error(error)),
                ..passed
            };
        }
    }
    let (mut failed, mut left) = (None, None);
    if !steps.is_empty() && !cancel.is_cancelled() {
        let plan = Plan::with_steps(crate::title(&of.name), steps).by_itself();
        made(plan.id);
        (failed, left) = given(app, held, cancel, of, &plan, found.gives);
    }
    Passed {
        failed,
        left,
        tags: tags::local(app, &of.place),
        wrote: of.place().own_stamps() != had,
        ..passed
    }
}

/// Apply a pass's `plan`: what stopped it, and why files here were left
/// without what it gives them. That is no refusal of the user's, who looked
/// over nothing (the file was in use, its disk full): what they were
/// offered stands, and is given again: they (of those it `gives` notes) are
/// read at the next pass whatever is said of them.
fn given(
    app: &App,
    held: &Held,
    cancel: &CancelToken,
    of: &Of,
    plan: &Plan,
    gives: Vec<String>,
) -> (Option<Words>, Option<Words>) {
    let refused = held.bases.get(&of.id, &of.folder).refused;
    let (reply, answer) = crossbeam_channel::bounded(1);
    app.executor.watch(plan.id, reply);
    let failed = app.executor.execute_blocking(plan, cancel).error;
    let left = match answer.recv_timeout(Duration::from_secs(1)) {
        Ok(Verdict::Applied { left_out, .. }) => left_out,
        _ => Vec::new(),
    };
    let left: Vec<(String, Words)> = left
        .into_iter()
        .filter_map(|left| Some((crate::walk::relative(&of.folder, &left.path)?, left.reason)))
        .collect();
    // Stopped, it may have given none.
    let again = failed.as_ref().map(|_| gives).unwrap_or_default();
    if !left.is_empty() || !again.is_empty() {
        held.bases.change(&of.id, &of.folder, |base| {
            base.unread.extend(left.iter().map(|(key, _)| key.clone()));
            base.unread.extend(again);
            for (key, _) in &left {
                match refused.get(key) {
                    Some(was) => base.refused.insert(key.clone(), was.clone()),
                    None => base.refused.remove(key),
                };
            }
        });
    }
    (failed, left.into_iter().next().map(|(_, reason)| reason))
}

/// The switch, saying how the sync stands while it is on.
pub(crate) fn declared(on: bool) -> SettingSpec {
    spec(on, &State::default())
}

fn spec(on: bool, state: &State) -> SettingSpec {
    let how = match state.synced {
        Some((at, others)) if on => {
            let at = Moment {
                at,
                shape: Shape::Time,
            };
            words!(
                notes_sync_automatic_synced = "{ $machines ->
                    [0] On. Last synced at { $time }; no other machine has yet.
                    [one] On. Last synced at { $time }, with one other machine.
                   *[other] On. Last synced at { $time }, with { $machines } other machines.
                }",
                time = at,
                machines = others,
                note = "Under the Sync automatically switch, while it is on. time: a time of day; machines: how many others keep a file in the sync folder."
            )
        }
        _ => words!(
            notes_sync_automatic_description =
                "While Skwir is open, notes changed on one machine are changed on the others.",
            note = "Under the Sync automatically switch."
        ),
    };
    let spec = SettingSpec::toggle(
        AUTOMATIC,
        words!(
            notes_sync_automatic = "Sync automatically",
            note = "A setting's title: notes are synced between machines by themselves."
        ),
        (
            how,
            words!(
                notes_sync_automatic_more = "What you change is shared a few seconds later, and what another machine changed is applied as its file arrives, without a review: History lists each sync and can undo it. Two things wait for you to look them over: a folder's first sync, and notes lost or replaced outside Skwir.",
                note = "What a setting's description says after its first sentence, in its tooltip."
            ),
        ),
        false,
    )
    .page(settings::page::NOTES)
    .section_of(ID, crate::section());
    if !on {
        return spec;
    }
    if let Some(failed) = &state.failed {
        return spec.warning(failed.clone());
    }
    if let Some(folder) = state.first.first() {
        return spec.warning(words!(
            notes_sync_waits_first = "{ $folder } waits for its first sync: press Sync Now to look it over.",
            folder = Name(folder.clone()),
            note = "A warning under the Sync automatically switch. folder: a synced folder's name. Sync Now: the button on each folder."
        ));
    }
    if state.waits > 0 {
        return spec.warning(words!(
            notes_sync_waits = "{ $count ->
                [one] One file had its notes lost or replaced outside Skwir: press Sync Now to look it over.
               *[other] { $count } files had their notes lost or replaced outside Skwir: press Sync Now to look them over.
            }",
            count = state.waits,
            note = "A warning under the Sync automatically switch: notes gone from files, or of an older copy put back, which wait for the user to say which stand. Sync Now: the button on each folder."
        ));
    }
    spec
}
