//! Removable drives (ADR-150, 18): skwird 0.2 indexes the file names on a
//! removable drive once its user said yes for that drive, by the identity
//! the engine spells (`SeenVolume::id`; Skwir never derives one), and keeps
//! it for this client across runs. How Skwir asks is the user's choice
//! (2026-11-25):
//!
//! - **Once a drive, as it is plugged in.** A drive mounted while Skwir runs
//!   (`reach::follow`: skwird sees it at a mount point made since the check
//!   before), or mounted before and found at the first look of a window
//!   (`Plugin::on_looked_at`), is offered where an engine already runs and
//!   says `volumes`, the drive has an identity, this client keeps it not and
//!   its user was never asked about it: a message that stays
//!   (`App::ask_quietly`), Yes or No. Never an engine started to ask, and
//!   never a drive skwird came to see otherwise (an engine started since,
//!   another mount made): its menu offers it. Its identity is counted asked
//!   as it is asked, so a question closed unanswered is a No. One question
//!   stands at a time: the next waits for its answer, as does a drive the
//!   same plug-in finds a moment later (the other volume of its disk). A
//!   drive plugged in later takes its place, the one it replaces counted
//!   asked: a question closed is never told, so a drive waiting behind one
//!   would wait for the rest of the run, and every drive after it. The
//!   question waits for a window of the user's own (ADR-141, 8), and asks
//!   only of what skwird said last: none while no engine answers, a drive
//!   gone from the mount table then let go of.
//! - **A drive's menu in the sidebar**, Index Its Names, checked while it is
//!   kept: from memory, for a mount point skwird's last answer saw with an
//!   identity.
//! - **The Index page lists the drives kept**, each with Forget, which takes
//!   it from what is kept and has skwird remove its index.
//!
//! An encrypted volume Skwir keeps private (ADR-172, 2) is none of them: an
//! index on this computer would name its files while it is locked. It is
//! neither asked about nor offered, and refused where a command asks; one
//! kept before can be forgotten.
//!
//! A drive kept or forgotten by any way (its question, its menu, the Index
//! page, a command) is decided: counted asked, waiting no more, its
//! question taken back. What is counted asked, what waits and the question
//! the window shows change in one place alone (`Volumes::settle`), under one
//! lock held until the window is told, so none of them is left behind and no
//! two askers come between each other.
//!
//! What Skwir keeps of it is state (ADR-056, `skwird.volumes`): the
//! identities asked, each kept drive's label, which a drive away has not in
//! skwird's answer, and when each label was taken or let go of, so that of
//! two skwirs on one state file the later word on a drive stands
//! (`Memory::merge`). Nothing of it goes to skwird but keep and forget,
//! each a command (`skwird.keep_volume`, the user's alone, and
//! `skwird.forget_volume`), which start an engine where none runs as a
//! search does (`skwird.start`): the user asked. skwird is asked what it
//! sees (`volumes` with nothing to keep or forget) as mounts change, at the
//! first look, and as the list or a drive's menu is shown (at most every
//! few seconds), never starting one; what it said last is what the menu and
//! the list answer from, of two answers the one asked later.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant, SystemTime};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use skwir_core::app::{App, NotifyAction, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Effect, Invocation, NoArgs, Outcome, Topic};
use skwir_core::location::Location;
use skwir_core::os_path::PathArg;
use skwir_core::registry::{MenuItem, MenuSource};
use skwir_core::scheduler::Priority;
use skwir_core::settings::{RecordField, RecordSource, SettingSpec, page, section};
use skwir_core::words::{Moment, Name, Shape, Words};
use skwird_client::{Client, protocol};

use crate::{Engines, ID};

/// What Skwir keeps of the drives, in the state file.
pub(crate) const STATE: &str = "skwird.volumes";
/// The list on the Index page, which this plugin keeps.
pub(crate) const LIST: &str = "skwird.volumes_kept";

/// How long a drive's question waits for an engine that sees a mount a
/// moment after the system makes it (macOS': `DiskArbitration` describes a
/// volume a while after it is mounted) before it is asked once more.
const AGAIN: Duration = Duration::from_secs(2);

/// How often a listing of the page or a drive's menu asks skwird again.
const LISTED_EVERY: Duration = Duration::from_secs(5);

/// How long skwird may take to answer `volumes`: it keeps, forgets and
/// says what it sees at once, its reads of a drive coming after.
const VOLUMES_SILENCE: Duration = Duration::from_secs(8);

/// Where filesystems of files kept are mounted now: a test's table, which
/// the test changes and tells each change of itself
/// (`Volumes::mounts_changed`). The system's ([`table`]) is no `Mounted`
/// given (`register`): it alone is followed (`reach::follow`).
pub(crate) type Mounted = Arc<dyn Fn() -> HashSet<PathBuf> + Send + Sync>;

/// The mount points of filesystems of files kept, from the table in memory
/// (`reach::points`): no network's, no kernel's, no automount point.
pub(crate) fn table() -> HashSet<PathBuf> {
    skwir_core::fs::reach::points()
        .into_iter()
        .filter(|m| !m.remote && !m.kernel && !m.on_demand)
        .map(|m| m.point)
        .collect()
}

/// What Skwir keeps from one run to the next: the drives asked about, by
/// their identity, and each kept drive's label. Another skwir's, on the
/// same state file, is merged in before a save (`Memory::merge`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Remembered {
    pub asked: BTreeSet<String>,
    pub labels: BTreeMap<String, String>,
    /// When each drive's label was last taken or let go of (kept, or
    /// forgotten), in milliseconds since 1970: of two skwirs' words on a
    /// drive, the later stands, a drive forgotten in one never brought
    /// back by the label another still holds.
    pub since: BTreeMap<String, i64>,
    /// Skwir's own word on each drive, by identity: kept or forgotten here
    /// (its question, its menu, the Index page, a command), and when.
    /// Never changed by what skwird answers, whose list may lack a drive it
    /// keeps (its saved list unread, a request failed): what Skwir's
    /// indexes of a drive go by (`kept_ids`). Of two skwirs' words on a
    /// drive, the later stands. Empty in a state file written before it:
    /// the labels then stand for it, once (`register`).
    pub words: BTreeMap<String, Word>,
    /// What a later skwir keeps that this one does not know, kept as it is.
    #[serde(flatten)]
    pub later: toml::Table,
}

/// Skwir's word on a drive ([`Remembered::words`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Word {
    /// Kept, or forgotten.
    pub kept: bool,
    /// When, in milliseconds since 1970 (as [`Remembered::since`]).
    pub at: i64,
}

impl Remembered {
    fn of(value: toml::Value) -> Option<Remembered> {
        value.try_into().ok()
    }
}

/// Now, as [`Remembered::since`] counts it.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// A drive to ask about, as skwird last saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Offer {
    id: String,
    label: String,
    /// Where it was mounted then: a point the table lists no more, it went.
    at: PathBuf,
}

/// An ask of skwird's, as it was made: its ticket, its moment (as
/// [`Remembered::since`]) and the mounts then (each point and what tells
/// its mount from another made there since).
struct AskedAs {
    ticket: u64,
    when: i64,
    mounts: Vec<(PathBuf, u64)>,
}

/// The drives waiting to be asked about and the one asked: changed only in
/// [`Volumes::settle`], under its lock.
#[derive(Default)]
struct Questions {
    /// The drives to ask about, in the order found, none counted asked.
    waiting: VecDeque<Offer>,
    /// The drive whose question stands, as far as this run knows: no
    /// answer heard for it (a question closed is never told). The window's
    /// question is always its.
    up: Option<Offer>,
}

impl Questions {
    /// The user decided of `id`: kept or forgotten, by its question, its
    /// menu, the Index page or a command. Counted asked, so never asked
    /// again nor left waiting; its question, standing, taken back.
    fn decided(&mut self, asked: &mut BTreeSet<String>, id: &str) {
        asked.insert(id.to_owned());
        self.up.take_if(|up| up.id == id);
    }

    /// Only the drives `still` holds stay, waiting or asked: the others
    /// went, or are kept since.
    fn moot(&mut self, still: impl Fn(&Offer) -> bool) {
        self.waiting.retain(&still);
        self.up.take_if(|up| !still(up));
    }

    /// The drives it holds, waiting or asked.
    fn held(&self) -> HashSet<String> {
        self.waiting
            .iter()
            .chain(&self.up)
            .map(|offer| offer.id.clone())
            .collect()
    }
}

#[derive(Default)]
struct Memory {
    /// What a running engine that says `volumes` last answered; none where
    /// none did.
    said: Option<protocol::Volumes>,
    /// The ticket of the ask `said` answers (`Volumes::asks`): an answer to
    /// one asked before it is let go of, whenever it comes.
    said_at: u64,
    /// When `said` was taken (as [`Remembered::since`]): a drive Skwir's
    /// word forgot after it is read no more from it (another Skwir's
    /// forget, merged since).
    said_when: i64,
    /// The mounts as `said` was asked: each point, and what tells its
    /// mount from another made there since.
    said_mounts: Vec<(PathBuf, u64)>,
    remembered: Remembered,
    /// The mount points last seen, each a filesystem of files kept.
    points: Option<HashSet<PathBuf>>,
}

impl Memory {
    /// Take in what `theirs` keeps (another skwir's): what it asked, and of
    /// each drive's label the one taken or let go of later, theirs where
    /// they said so later than this one did.
    fn merge(&mut self, theirs: &Remembered) {
        let ours = &mut self.remembered;
        ours.asked.extend(theirs.asked.iter().cloned());
        for (id, &at) in &theirs.since {
            if ours.since.get(id).is_some_and(|&ours_at| ours_at >= at) {
                continue;
            }
            ours.since.insert(id.clone(), at);
            match theirs.labels.get(id) {
                Some(label) => ours.labels.insert(id.clone(), label.clone()),
                None => ours.labels.remove(id),
            };
        }
        // A label written with no time (a build before them): taken where
        // nothing is known of its drive here.
        for (id, label) in &theirs.labels {
            if !theirs.since.contains_key(id) && !ours.since.contains_key(id) {
                ours.labels
                    .entry(id.clone())
                    .or_insert_with(|| label.clone());
            }
        }
        for (id, word) in &theirs.words {
            if ours.words.get(id).is_none_or(|ours| ours.at < word.at) {
                ours.words.insert(id.clone(), *word);
            }
        }
        for (key, value) in &theirs.later {
            if !ours.later.contains_key(key) {
                ours.later.insert(key.clone(), value.clone());
            }
        }
    }

    /// Remember `label` for the drive `id`, kept: whether it changed.
    fn labelled(&mut self, id: &str, label: String) -> bool {
        let ours = &mut self.remembered;
        if ours.labels.get(id) == Some(&label) {
            return false;
        }
        ours.labels.insert(id.to_owned(), label);
        ours.since.insert(id.to_owned(), now());
        true
    }

    /// `id` forgotten here: its label let go of, and the word kept that it
    /// was then, which another skwir's older label does not undo.
    fn forgot(&mut self, id: &str) {
        let ours = &mut self.remembered;
        ours.labels.remove(id);
        let at = now();
        ours.since.insert(id.to_owned(), at);
        ours.words.insert(id.to_owned(), Word { kept: false, at });
    }

    /// `id` kept here, by the user's word.
    fn kept_here(&mut self, id: &str) {
        self.remembered.words.insert(
            id.to_owned(),
            Word {
                kept: true,
                at: now(),
            },
        );
    }

    /// What `id` is called: its label as mounted now, else as remembered,
    /// else its identity.
    fn label(&self, id: &str) -> String {
        self.said
            .as_ref()
            .and_then(|said| said.seen.iter().find(|s| s.id.as_deref() == Some(id)))
            .map(label_of)
            .or_else(|| self.remembered.labels.get(id).cloned())
            .unwrap_or_else(|| id.to_owned())
    }
}

/// What asks skwird: whether it is the first look of this run, and whether
/// a mount was made or let go of.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Asking {
    first_look: bool,
    mounts: bool,
}

impl Asking {
    fn with(self, other: Asking) -> Asking {
        Asking {
            first_look: self.first_look || other.first_look,
            mounts: self.mounts || other.mounts,
        }
    }
}

/// Which drives a check finds to ask about (ADR-150, 19).
enum Finds {
    /// None: a listing's check.
    Nothing,
    /// Every one skwird sees: at the first look, for the drives mounted
    /// before, or at a mount before any point was seen.
    Every,
    /// Those skwird sees at these points, mounted since the check before:
    /// plugged in, each asked at once.
    At(HashSet<PathBuf>),
}

impl Finds {
    fn finds(&self, at: &Path) -> bool {
        match self {
            Finds::Nothing => false,
            Finds::Every => true,
            Finds::At(points) => points.contains(at),
        }
    }

    fn plugs(&self, at: &Path) -> bool {
        matches!(self, Finds::At(points) if points.contains(at))
    }
}

/// Whether a filesystem just mounted at `point` may be a drive skwird sees:
/// where the system mounts what the user plugs in (udisks', a Mac's
/// `/Volumes`), or on a drive that can be unplugged. A FUSE program's, a
/// container's layers, a loop or bind mount elsewhere, are not waited for.
fn may_be_drive(point: &Path) -> bool {
    skwir_core::fs::volume::user_mounted(point) || skwir_core::fs::volume::is_removable(point)
}

/// Whether an encrypted volume Skwir keeps private is mounted at `point`.
/// From memory.
fn is_private(app: &App, point: &Path) -> bool {
    let private = app.cache.keeper().private_mounts();
    private.iter().any(|(at, _)| at == point)
}

/// Whether a check runs, and what was asked while it did.
#[derive(Default)]
struct Checking {
    running: bool,
    again: Option<Asking>,
    /// When a listing (the page, a drive's menu) last asked one.
    listed: Option<Instant>,
}

/// skwird did not answer as asked.
enum Unanswered {
    /// No engine that indexes drives answered.
    NoEngine,
    /// The engine refused, saying why, in its own words.
    Refused(String),
}

/// What a check's answer did.
struct Took {
    /// Taken: no answer to a later ask stood already.
    applied: bool,
    /// The labels changed, for the caller to save.
    relabelled: bool,
}

/// The drives' keeper for one run of the plugin.
pub(crate) struct Volumes {
    pub(crate) source: RecordSource,
    app: Weak<App>,
    engines: Engines,
    /// Where filesystems are mounted now.
    mounted: Mounted,
    /// This run's: cancelled once the plugin is turned off.
    lifetime: CancelToken,
    memory: Mutex<Memory>,
    /// Taken before memory, held until the window is told: see `settle`.
    questions: Mutex<Questions>,
    /// One saves at a time, what it writes read under it.
    saving: Mutex<()>,
    checking: Mutex<Checking>,
    /// The tickets of skwird's asks, one taken just before each.
    asks: AtomicU64,
    /// Each ask's moment and the mounts then, by ticket, taken just before
    /// it is asked: what its answer is no fresher than.
    asked_as: Mutex<Vec<AskedAs>>,
    /// Whether a window was looked at this run.
    looked: AtomicBool,
    /// How many looks were told: what a test waits on, with `idle`.
    pub(crate) looks: AtomicU64,
    /// The jobs given and not ended.
    working: AtomicUsize,
    /// Whether the state file's value could not be read (a later Skwir's,
    /// damaged): Skwir's word on the drives is not known, so the harvest is
    /// told nothing of what is kept, and nothing is saved over it.
    unreadable: bool,
}

/// Counts a job down whether it runs or is skipped, cancelled.
struct Working(Arc<Volumes>);

impl Drop for Working {
    fn drop(&mut self) {
        self.0.working.fetch_sub(1, Ordering::AcqRel);
    }
}

impl Volumes {
    /// Let go of what this run follows and does.
    pub(crate) fn stop(&self) {
        self.lifetime.cancel();
    }

    /// Whether no job of it is under way: what a test waits on (its
    /// tests run where the fake engine's Unix socket does).
    #[cfg(all(test, unix))]
    pub(crate) fn idle(&self) -> bool {
        self.working.load(Ordering::Acquire) == 0
    }

    /// `job` on a worker of this run.
    fn spawn(
        self: &Arc<Self>,
        priority: Priority,
        label: &'static str,
        job: impl FnOnce(&Arc<Volumes>, &App) + Send + 'static,
    ) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        self.working.fetch_add(1, Ordering::AcqRel);
        let working = Working(Arc::clone(self));
        app.scheduler
            .spawn(priority, label, self.lifetime.child(), move || {
                let this = Arc::clone(&working.0);
                if let Some(app) = this.app.upgrade() {
                    job(&this, &app);
                }
                drop(working);
            });
    }

    /// A window came to the front: at the first look of this run, skwird
    /// is asked what it sees, which is offered; at a later one, a drive
    /// found while no window of the user's own was looked at is asked.
    pub(crate) fn looked_at(self: &Arc<Self>) {
        if self.looked.swap(true, Ordering::AcqRel) {
            self.spawn(Priority::Background, "skwird.volumes_look", |this, app| {
                this.ask_next(app, &[], None);
            });
        } else {
            self.request(Asking {
                first_look: true,
                mounts: false,
            });
        }
        self.looks.fetch_add(1, Ordering::AcqRel);
    }

    /// A mount was made or let go of, by any program (`reach::follow`).
    pub(crate) fn mounts_changed(self: &Arc<Self>) {
        self.request(Asking {
            first_look: false,
            mounts: true,
        });
    }

    /// [`request`](Self::request) for a listing: once every
    /// `LISTED_EVERY` at most.
    fn refresh_listed(self: &Arc<Self>) {
        {
            let mut checking = self.checking.lock();
            if checking
                .listed
                .is_some_and(|at| at.elapsed() < LISTED_EVERY)
            {
                return;
            }
            checking.listed = Some(Instant::now());
        }
        self.request(Asking::default());
    }

    /// Ask skwird what it sees, on a worker, one at a time: one asked while
    /// another runs makes it go once more, as both asked.
    fn request(self: &Arc<Self>, asking: Asking) {
        {
            let mut checking = self.checking.lock();
            if checking.running {
                checking.again = Some(checking.again.unwrap_or_default().with(asking));
                return;
            }
            checking.running = true;
        }
        self.spawn(Priority::Background, "skwird.volumes", move |this, app| {
            let mut asking = asking;
            loop {
                this.check(app, asking);
                let mut checking = this.checking.lock();
                match checking.again.take() {
                    Some(next) if !this.lifetime.is_cancelled() => asking = next,
                    _ => {
                        checking.running = false;
                        return;
                    }
                }
            }
        });
    }

    /// What skwird sees, its drives found as `asking` says; asked once more
    /// a moment later where a mount just made, which may be a drive, is one
    /// skwird does not see yet. Both are one plug-in: a drive the second
    /// finds waits behind the question the first asked (`ask_next`), as a
    /// disk of two volumes is described one volume at a time.
    fn check(self: &Arc<Self>, app: &App, asking: Asking) {
        let finds = if asking.first_look || asking.mounts {
            match self.points_since() {
                Some(fresh) if !asking.first_look => Finds::At(fresh),
                _ => Finds::Every,
            }
        } else {
            Finds::Nothing
        };
        let mut asked_here = HashSet::new();
        let answer = self.check_once(app, &finds, &mut asked_here);
        let late = match (&finds, &answer) {
            (Finds::At(fresh), Some(answer)) => {
                let seen: HashSet<PathBuf> = answer.seen.iter().map(|s| s.at.to_path()).collect();
                fresh
                    .iter()
                    .any(|point| !seen.contains(point) && may_be_drive(point))
            }
            _ => false,
        };
        if late
            && self
                .lifetime
                .subscribe()
                .receiver()
                .recv_timeout(AGAIN)
                .is_err()
        {
            self.check_once(app, &finds, &mut asked_here);
        }
    }

    /// One ask of a check, the drives it finds offered; `asked_here`, the
    /// drives the check asked about, grown by the one it asks.
    fn check_once(
        self: &Arc<Self>,
        app: &App,
        finds: &Finds,
        asked_here: &mut HashSet<String>,
    ) -> Option<protocol::Volumes> {
        let (ticket, answer) = self.with_engine(false, |client| client.volumes(&[], &[], &[]));
        let answer = answer.ok();
        let took = self.took(app, ticket, answer.clone());
        if took.relabelled {
            self.save(app);
        }
        if !took.applied {
            return answer;
        }
        if let Some(answer) = &answer {
            if !matches!(finds, Finds::Nothing) {
                let plugged = self.offers(app, answer, finds);
                self.ask_next(app, &plugged, Some(asked_here));
            }
        } else {
            // No engine to say which drives went: the table says it.
            let mounted = (self.mounted)();
            self.settle(app, |questions, _| {
                questions.moot(|offer| mounted.contains(&offer.at));
            });
        }
        answer
    }

    /// The mount points of files kept made since the last look at them:
    /// none where none was seen before.
    fn points_since(&self) -> Option<HashSet<PathBuf>> {
        let now = (self.mounted)();
        let mut memory = self.memory.lock();
        let fresh = memory
            .points
            .as_ref()
            .map(|before| now.difference(before).cloned().collect());
        memory.points = Some(now);
        fresh
    }

    /// `ask` of an engine that says `volumes`, started where none runs if
    /// `start` and the Index page's switch allows it; given up on once this
    /// run is. With the ticket taken just before it asked (`took`).
    fn with_engine<T>(
        &self,
        start: bool,
        ask: impl FnOnce(&mut Client) -> Result<T, skwird_client::Error>,
    ) -> (u64, Result<T, Unanswered>) {
        let ticket = || self.asks.fetch_add(1, Ordering::AcqRel) + 1;
        let start = start
            && self
                .app
                .upgrade()
                .is_none_or(|app| app.settings.get::<bool>(crate::kept::START).unwrap_or(true));
        let Some(mut find) = crate::find(&self.engines, start) else {
            return (ticket(), Err(Unanswered::NoEngine));
        };
        find.silence = Some(VOLUMES_SILENCE);
        if self.lifetime.is_cancelled() {
            return (ticket(), Err(Unanswered::NoEngine));
        }
        let (mut client, _stop) = match crate::connect(&find, &self.lifetime, crate::HELLO) {
            Ok(connected) => connected,
            Err(error) => {
                crate::said("connect", &error);
                return (ticket(), Err(Unanswered::NoEngine));
            }
        };
        if !says_volumes(&client) {
            return (ticket(), Err(Unanswered::NoEngine));
        }
        let asked = ticket();
        {
            let mounts = skwir_core::fs::reach::points()
                .into_iter()
                .map(|mount| (mount.point, mount.id))
                .collect();
            let mut asked_as = self.asked_as.lock();
            // Those whose answers never came.
            asked_as.retain(|was| asked.saturating_sub(was.ticket) < 16);
            asked_as.push(AskedAs {
                ticket: asked,
                when: now(),
                mounts,
            });
        }
        let answer = ask(&mut client).map_err(|error| {
            crate::said("volumes", &error);
            match error {
                skwird_client::Error::Engine(failure) => Unanswered::Refused(failure.message),
                _ => Unanswered::NoEngine,
            }
        });
        (asked, answer)
    }

    /// Keep what skwird said, asked with `ticket`, unless an answer to a
    /// later ask stands already; the labels of the drives it keeps with it
    /// (as mounted now, else as remembered), and say so where it changed.
    fn took(&self, app: &App, ticket: u64, answer: Option<protocol::Volumes>) -> Took {
        let (changed, relabelled) = {
            let mut memory = self.memory.lock();
            // Of two answers, the one asked later stands, whichever came
            // last.
            if ticket < memory.said_at {
                return Took {
                    applied: false,
                    relabelled: false,
                };
            }
            memory.said_at = ticket;
            let mut relabelled = false;
            if let Some(answer) = &answer {
                let seen: HashMap<&str, &protocol::SeenVolume> = answer
                    .seen
                    .iter()
                    .filter_map(|s| Some((s.id.as_deref()?, s)))
                    .collect();
                let kept: HashSet<&str> = answer.kept.iter().map(|k| k.id.as_str()).collect();
                // A drive the answer lacks keeps its label: its absence says
                // "not kept now" (an engine that could not read its list),
                // never that the user forgot it; a label goes with Skwir's
                // forget alone.
                for id in &kept {
                    if let Some(seen) = seen.get(id) {
                        relabelled |= memory.labelled(id, label_of(seen));
                    }
                }
            }
            let changed = memory.said != answer;
            let answered = answer.is_some();
            memory.said = answer;
            if answered {
                // As it was asked: no answer is fresher than its ask.
                let asked_as = {
                    let mut all = self.asked_as.lock();
                    let found = all.iter().position(|was| was.ticket == ticket);
                    let found = found.map(|at| all.remove(at));
                    all.retain(|was| was.ticket > ticket);
                    found
                };
                let asked_as = asked_as.unwrap_or_else(|| AskedAs {
                    ticket,
                    when: now(),
                    mounts: skwir_core::fs::reach::points()
                        .into_iter()
                        .map(|mount| (mount.point, mount.id))
                        .collect(),
                });
                memory.said_when = asked_as.when;
                memory.said_mounts = asked_as.mounts;
                hand(app, &memory);
            }
            (changed, relabelled)
        };
        if changed || relabelled {
            self.source.changed();
            app.wake();
        }
        Took {
            applied: true,
            relabelled,
        }
    }

    /// The one way what is counted asked, the drives waiting and the
    /// question change: `change` edits them, under `questions` held until
    /// the window is told, so no other asker comes between. Whatever it did,
    /// after it the drive up is counted asked, no drive counted asked
    /// waits, and the window's question is the one up: asked where another
    /// is up, taken back where none is. Saved where what is counted asked
    /// changed. On a worker: it may write the state file.
    fn settle<T>(&self, app: &App, change: impl FnOnce(&mut Questions, &mut Memory) -> T) -> T {
        let mut questions = self.questions.lock();
        let before = questions.up.as_ref().map(|up| up.id.clone());
        let (out, counted) = {
            let mut memory = self.memory.lock();
            let counted = memory.remembered.asked.clone();
            questions
                .waiting
                .retain(|offer| !memory.remembered.asked.contains(&offer.id));
            let out = change(&mut questions, &mut memory);
            let asked = &mut memory.remembered.asked;
            if let Some(up) = &questions.up {
                asked.insert(up.id.clone());
            }
            questions.waiting.retain(|offer| !asked.contains(&offer.id));
            (out, counted)
        };
        if questions.up.as_ref().map(|up| &up.id) != before.as_ref() {
            match &questions.up {
                Some(offer) => {
                    app.ask_quietly(ID, question(&offer.label), answers(&offer.id));
                    // Refused (the plugin turned off meanwhile): not asked.
                    if self.lifetime.is_cancelled() || !app.registry.gate().is_open(ID) {
                        let offer = questions.up.take().map(|offer| offer.id);
                        let mut memory = self.memory.lock();
                        if let Some(id) = offer.filter(|id| !counted.contains(id)) {
                            memory.remembered.asked.remove(&id);
                        }
                    }
                }
                None => app.take_back_question(ID),
            }
        }
        drop(questions);
        let grew = self.memory.lock().remembered.asked != counted;
        if grew {
            self.save(app);
        }
        out
    }

    /// Note the drives `answer` offers to ask about, those `finds` finds
    /// (each seen with an identity, not kept, never asked), letting go of
    /// those it no longer offers, and take back a question about a drive
    /// gone or kept since: the drives found plugged in, which are asked
    /// first.
    fn offers(&self, app: &App, answer: &protocol::Volumes, finds: &Finds) -> Vec<String> {
        let kept: HashSet<&str> = answer.kept.iter().map(|k| k.id.as_str()).collect();
        let seen: HashMap<&str, &protocol::SeenVolume> = answer
            .seen
            .iter()
            .filter_map(|s| Some((s.id.as_deref().filter(|id| !id.is_empty())?, s)))
            .collect();
        self.settle(app, |questions, memory| {
            questions.moot(|offer| {
                seen.contains_key(offer.id.as_str()) && !kept.contains(offer.id.as_str())
            });
            // Where each is mounted now.
            for offer in questions.waiting.iter_mut().chain(questions.up.iter_mut()) {
                if let Some(seen) = seen.get(offer.id.as_str()) {
                    offer.at = seen.at.to_path();
                }
            }
            let held = questions.held();
            let asked = &memory.remembered.asked;
            let mut plugged = Vec::new();
            for volume in &answer.seen {
                let Some(id) = volume.id.as_deref().filter(|id| !id.is_empty()) else {
                    continue;
                };
                let at = volume.at.to_path();
                if kept.contains(id)
                    || asked.contains(id)
                    || held.contains(id)
                    || !finds.finds(&at)
                    || is_private(app, &at)
                {
                    continue;
                }
                if finds.plugs(&at) {
                    plugged.push(id.to_owned());
                }
                questions.waiting.push_back(Offer {
                    id: id.to_owned(),
                    label: label_of(volume),
                    at,
                });
            }
            plugged
        })
    }

    /// Ask about the next drive waiting, where a window of the user's own is
    /// looked at and skwird's last answer still offers it: one of `plugged`
    /// first, taking the place of a question up that an earlier plug-in
    /// asked, else the first found while none is up. A check's (`asked_here`,
    /// the drives it asked about, its ask a moment later included) never
    /// takes the place of its own: the drive found with it waits behind it,
    /// for its answer, as drives found together do; a question is never
    /// taken away a moment after it was asked. Counted asked as it is asked,
    /// and kept so. None while no engine answers. On a worker: it reads and
    /// writes the state file.
    fn ask_next(&self, app: &App, plugged: &[String], asked_here: Option<&mut HashSet<String>>) {
        if self.lifetime.is_cancelled()
            || !app.looked_at_own()
            || self.questions.lock().waiting.is_empty()
        {
            return;
        }
        // Another skwir may have asked meanwhile; its words on the drives
        // taken in, the harvest told again.
        if let Ok(Some(theirs)) = on_disk(app) {
            let mut memory = self.memory.lock();
            memory.merge(&theirs);
            hand(app, &memory);
        }
        let plugged: HashSet<&str> = plugged.iter().map(String::as_str).collect();
        self.settle(app, |questions, memory| {
            let Some(said) = &memory.said else {
                return;
            };
            let seen: HashSet<&str> = said.seen.iter().filter_map(|s| s.id.as_deref()).collect();
            let kept: HashSet<&str> = said.kept.iter().map(|k| k.id.as_str()).collect();
            questions.waiting.retain(|offer| {
                seen.contains(offer.id.as_str()) && !kept.contains(offer.id.as_str())
            });
            let own = |up: &Offer| {
                asked_here
                    .as_ref()
                    .is_some_and(|here| here.contains(&up.id))
            };
            let at = (!questions.up.as_ref().is_some_and(own))
                .then(|| {
                    questions
                        .waiting
                        .iter()
                        .position(|offer| plugged.contains(offer.id.as_str()))
                })
                .flatten()
                .or_else(|| (questions.up.is_none() && !questions.waiting.is_empty()).then_some(0));
            if let Some(offer) = at.and_then(|at| questions.waiting.remove(at)) {
                if let Some(here) = asked_here {
                    here.insert(offer.id.clone());
                }
                questions.up = Some(offer);
            }
        });
    }

    /// The answer to a drive's question (its buttons): kept if Yes, then
    /// the next drive waiting asked.
    fn answer(&self, app: &App, id: &str, keep: bool) -> anyhow::Result<()> {
        let kept = if keep {
            self.keep(app, id)
        } else {
            self.settle(app, |questions, memory| {
                questions.decided(&mut memory.remembered.asked, id);
            });
            Ok(())
        };
        self.ask_next(app, &[], None);
        kept
    }

    /// Have skwird index the drive `id`, its label remembered: decided,
    /// whatever skwird answers.
    fn keep(&self, app: &App, id: &str) -> anyhow::Result<()> {
        let (label, at) = {
            let memory = self.memory.lock();
            let seen = memory.said.iter().flat_map(|said| &said.seen);
            let at = seen
                .filter(|seen| seen.id.as_deref() == Some(id))
                .map(|seen| seen.at.to_path())
                .next();
            (memory.label(id), at)
        };
        if at.is_some_and(|at| is_private(app, &at)) {
            anyhow::bail!(skwir_core::words!(
                skwird_volume_encrypted = "The names on { $name } are not indexed: it is encrypted, and the index would name its files here while it is locked.",
                name = Name(label),
                note = "An error, where indexing the names on an encrypted drive was asked: name is the drive's label. Here: on this computer."
            ));
        }
        self.settle(app, |questions, memory| {
            questions.decided(&mut memory.remembered.asked, id);
        });
        let (ticket, answer) = self.with_engine(true, |client| client.volumes(&[id], &[], &[]));
        let answer = match answer {
            Ok(answer) => answer,
            Err(Unanswered::NoEngine) => anyhow::bail!(skwir_core::words!(
                skwird_volume_not_kept = "The names on { $name } are not indexed: no engine of skwird's that indexes drives answered.",
                name = Name(label),
                note = "An error, once the user said yes to indexing a drive's names: name is the drive's label. skwird is a program's name, as written."
            )),
            Err(Unanswered::Refused(why)) => {
                return Err(anyhow::Error::msg(why).context(skwir_core::words!(
                    skwird_volume_keep_refused = "skwird refused to index the names on { $name }",
                    name = Name(label),
                    note = "An error, once the user said yes to indexing a drive's names, followed by what skwird said, as it said it: name is the drive's label. skwird is a program's name, as written."
                )));
            }
        };
        let taken = answer.kept.iter().any(|kept| kept.id == id);
        if taken {
            let mut memory = self.memory.lock();
            memory.labelled(id, label.clone());
            memory.kept_here(id);
            drop(memory);
        }
        self.took(app, ticket, Some(answer));
        self.save(app);
        if !taken {
            anyhow::bail!(skwir_core::words!(
                skwird_volume_not_taken =
                    "The names on { $name } are not indexed: skwird did not take the drive.",
                name = Name(label),
                note = "An error, once the user said yes to indexing a drive's names, where skwird answered without keeping it (the drive gone meanwhile): name is the drive's label. skwird is a program's name, as written."
            ));
        }
        Ok(())
    }

    /// Have skwird index the drive `id` no more and remove its index:
    /// decided, whatever skwird answers.
    fn forget(&self, app: &App, id: &str) -> anyhow::Result<()> {
        let label = self.memory.lock().label(id);
        self.settle(app, |questions, memory| {
            questions.decided(&mut memory.remembered.asked, id);
        });
        let (ticket, answer) = self.with_engine(true, |client| client.volumes(&[], &[id], &[]));
        let answer = match answer {
            Ok(answer) => answer,
            Err(Unanswered::NoEngine) => anyhow::bail!(skwir_core::words!(
                skwird_volume_not_forgotten = "The index of { $name } is not removed: no engine of skwird's that indexes drives answered.",
                name = Name(label),
                note = "An error, once the user asked to forget a drive's index: name is the drive's label. skwird is a program's name, as written."
            )),
            Err(Unanswered::Refused(why)) => {
                return Err(anyhow::Error::msg(why).context(skwir_core::words!(
                    skwird_volume_forget_refused = "skwird refused to remove the index of { $name }",
                    name = Name(label),
                    note = "An error, once the user asked to forget a drive's index, followed by what skwird said, as it said it: name is the drive's label. skwird is a program's name, as written."
                )));
            }
        };
        let still = answer.kept.iter().any(|kept| kept.id == id);
        if !still {
            self.memory.lock().forgot(id);
        }
        // Taken first, so that no answer asked before it puts the drive
        // back once it is forgotten.
        self.took(app, ticket, Some(answer));
        if !still {
            // skwird keeps it no more: what Skwir's indexes keep for it goes
            // too, under any key, mounted or not (only this word lets go of
            // a drive's).
            app.harvest.forget_asked(ID, id);
        }
        self.save(app);
        if still {
            anyhow::bail!(skwir_core::words!(
                skwird_volume_still_kept =
                    "The index of { $name } is not removed: skwird still keeps the drive.",
                name = Name(label),
                note = "An error, once the user asked to forget a drive's index, where skwird answered still keeping it: name is the drive's label. skwird is a program's name, as written."
            ));
        }
        Ok(())
    }

    /// Write what is kept into the state file, another skwir's merged in
    /// first. Reads and writes the disk: on a worker.
    fn save(&self, app: &App) {
        if self.lifetime.is_cancelled() {
            return;
        }
        // Never over a value that could not be read: a later Skwir's.
        if self.unreadable {
            return;
        }
        let _saving = self.saving.lock();
        let Ok(theirs) = on_disk(app) else {
            tracing::warn!(
                "what skwird's plugin keeps of drives is not saved: the state file's value could not be read"
            );
            return;
        };
        let value = {
            let mut memory = self.memory.lock();
            if let Some(theirs) = theirs {
                memory.merge(&theirs);
            }
            // Other Skwirs' words, taken in: the harvest told again.
            hand(app, &memory);
            toml::Value::try_from(&memory.remembered)
        };
        match value {
            Ok(value) => {
                app.settings.set(STATE, value);
                if let Err(error) = app.settings.save() {
                    tracing::warn!("what skwird's plugin keeps of drives is not saved: {error:#}");
                }
            }
            Err(error) => {
                tracing::warn!(%error, "what skwird's plugin keeps of drives is not written");
            }
        }
    }

    /// The list as the Index page draws it (`RecordSource`): from memory,
    /// skwird asked again for the next listing.
    fn list(self: &Arc<Self>) -> serde_json::Value {
        self.refresh_listed();
        let memory = self.memory.lock();
        serde_json::json!({ "records": records(&memory) })
    }

    /// A drive's entry in its place's menu: from memory, for a mount point
    /// skwird's last answer saw with an identity, checked while it is kept.
    fn menu(self: &Arc<Self>, location: &PathArg) -> serde_json::Value {
        self.refresh_listed();
        let point = Location::parse_os(location.as_os_str()).path();
        let item = point.and_then(|point| {
            let memory = self.memory.lock();
            let said = memory.said.as_ref()?;
            let id = said
                .seen
                .iter()
                .find(|s| s.at.to_path() == point)?
                .id
                .clone()
                .filter(|id| !id.is_empty())?;
            let kept = said.kept.iter().any(|k| k.id == id);
            // One kept before can be forgotten.
            if !kept && self.app.upgrade().is_none_or(|app| is_private(&app, &point)) {
                return None;
            }
            let command = if kept {
                "skwird.forget_volume"
            } else {
                "skwird.keep_volume"
            };
            Some(
                MenuItem::new(
                    "place",
                    skwir_core::words!(
                        skwird_volume_item = "Index Its Names",
                        note = "An entry of a drive's menu in the sidebar: skwird indexes the names of the files on it, so that searches find them at once. Checked while it does."
                    ),
                    "search",
                    165,
                    Invocation::new(command).with("id", &id),
                )
                .checked(kept),
            )
        });
        let items: Vec<MenuItem> = item.into_iter().collect();
        skwir_core::registry::menu_answer(&items)
    }
}

/// What the state file holds of the drives now: another skwir's writes
/// too. Reads the disk: on a worker.
/// The state as the file holds it now (another Skwir's): `Ok(None)` where
/// it holds none, `Err` where its value cannot be read.
fn on_disk(app: &App) -> Result<Option<Remembered>, ()> {
    match app.settings.kept_on_disk(STATE) {
        None => Ok(None),
        Some(value) => Remembered::of(value).map(Some).ok_or(()),
    }
}

/// Whether the engine `client` talks to said, in this connection's hello,
/// that it indexes removable drives (`protocol::VOLUMES`).
fn says_volumes(client: &Client) -> bool {
    client
        .welcome()
        .features
        .iter()
        .any(|word| word == protocol::VOLUMES)
}

/// What a drive is called: its label, else its mount point's name.
fn label_of(volume: &protocol::SeenVolume) -> String {
    volume
        .label
        .clone()
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| Name::of(&volume.at.to_path()).0)
}

/// The question about the drive `label`.
fn question(label: &str) -> Words {
    skwir_core::words!(
        skwird_volume_ask_contents = "Index { $label } so searches find its files at once, and what they hold where indexing runs in the background? The index stays on this computer, never on the drive.",
        label = Name(label.to_owned()),
        note = "Asked once, in a message that stays, as a removable drive (a USB stick, a card) is plugged in: whether skwird indexes the names of its files, and Skwir what they hold when the Index page's Index in the background is on. label: the drive's label, else the name of the folder it is mounted on."
    )
}

/// The question's buttons.
fn answers(id: &str) -> Vec<NotifyAction> {
    let answer = |keep: bool| {
        Invocation::with_args(
            "skwird.volume_answer",
            &serde_json::json!({ "id": id, "keep": keep }),
        )
    };
    vec![
        NotifyAction {
            label: skwir_core::words!(
                skwird_volume_yes = "Yes",
                note = "The button saying yes to indexing the names on a drive just plugged in."
            ),
            command: answer(true),
            answers: true,
        },
        NotifyAction {
            label: skwir_core::words!(
                skwird_volume_no = "No",
                note = "The button saying no to indexing the names on a drive just plugged in."
            ),
            command: answer(false),
            answers: true,
        },
    ]
}

/// Where a kept drive stands, as a row of the list says it.
fn standing(kept: &protocol::KeptVolume) -> Words {
    let indexed = || {
        skwir_core::words!(
            skwird_volume_indexed = "Indexed",
            note = "Under a drive's name in the list of drives indexed: plugged in, a root of skwird's index."
        )
    };
    let when = |at: protocol::Instant| Moment::of(crate::time_of(at), Shape::DateTime);
    match kept.standing {
        protocol::Standing::Away => skwir_core::words!(
            skwird_volume_away = "Not plugged in",
            note = "Under a drive's name in the list of drives indexed: not mounted now; its index is kept."
        ),
        protocol::Standing::Released => skwir_core::words!(
            skwird_volume_released = "Let go of for an eject",
            note = "Under a drive's name in the list of drives indexed: skwird closed all it held on it before it was ejected, and reads nothing there until it is plugged in again."
        ),
        protocol::Standing::Twin => skwir_core::words!(
            skwird_volume_twin = "Refused: another drive of the same identity is indexed",
            note = "Under a drive's name in the list of drives indexed: a copy of a drive, or two drives whose serial numbers are alike; the one indexed first is kept."
        ),
        protocol::Standing::Indexed => match kept.coverage.as_ref().map(|c| c.names) {
            Some(protocol::Proof::Checked(at)) => when(at).map_or_else(indexed, |when| {
                skwir_core::words!(
                    skwird_volume_checked = "Indexed, checked { $when }",
                    when = when,
                    note = "Under a drive's name in the list of drives indexed: its index was compared with its folders then. when: the date and time."
                )
            }),
            Some(protocol::Proof::Live(since)) => when(since).map_or_else(indexed, |when| {
                skwir_core::words!(
                    skwird_volume_live = "Indexed, live since { $when }",
                    when = when,
                    note = "Under a drive's name in the list of drives indexed: every change on it heard as it comes since then. when: the date and time."
                )
            }),
            Some(protocol::Proof::AsOf(at)) => when(at).map_or_else(indexed, |when| {
                skwir_core::words!(
                    skwird_volume_as_of = "Indexed as of { $when }, being checked",
                    when = when,
                    note = "Under a drive's name in the list of drives indexed: its index was read back as it was then, and is being compared with its folders. when: the date and time."
                )
            }),
            Some(protocol::Proof::NotCovered(_)) => skwir_core::words!(
                skwird_volume_reading = "Indexed, being read",
                note = "Under a drive's name in the list of drives indexed: plugged in, skwird reads its names for the first time or checks them."
            ),
            None => indexed(),
        },
    }
}

#[derive(Deserialize, schemars::JsonSchema)]
struct VolumeArgs {
    /// A removable drive, by the identity skwird spells (`id` in
    /// `skwird.volumes_list`).
    id: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct AnswerArgs {
    /// The drive asked about, by the identity skwird spells.
    id: String,
    /// Whether to index its names.
    keep: bool,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct PlaceArgs {
    /// The place's location, as the sidebar has it.
    location: PathArg,
    /// The pane the menu opens in, which a menu gives every source.
    #[serde(default, rename = "pane")]
    _pane: Option<skwir_core::workspace::PaneId>,
}

/// Run `job` for a command: on a worker when asked from the window, what
/// fails said there; where asked otherwise (an agent's call, a script's),
/// there, what fails its error.
fn carried(
    volumes: &Arc<Volumes>,
    label: &'static str,
    job: impl FnOnce(&Volumes, &App) -> anyhow::Result<()> + Send + 'static,
    app: &App,
) -> anyhow::Result<Outcome> {
    if skwir_core::scheduler::on_window_thread() {
        volumes.spawn(Priority::Normal, label, move |this, app| {
            if let Err(error) = job(this.as_ref(), app) {
                app.notify_from(ID, NotifyLevel::Error, Words::of_error(error), Vec::new());
            }
        });
    } else {
        job(volumes.as_ref(), app)?;
    }
    Ok(Outcome::Done)
}

/// The lines of the list of drives indexed, from memory: each drive
/// skwird's answer keeps, with its standing; each Skwir keeps that the
/// answer lacks (its saved list lost, the drive forgotten elsewhere), not
/// indexed by skwird, to keep again or forget; while no engine answers,
/// each remembered, labelled.
fn records(memory: &Memory) -> Vec<serde_json::Value> {
    let forget = |id: &str| {
        serde_json::json!({
            "label": skwir_core::words!(
                skwird_volume_forget = "Forget",
                note = "A button on a drive's line in Settings › Index: skwird indexes its names no more and removes its index."
            ).to_data(),
            "command": "skwird.forget_volume",
            "args": { "id": id },
        })
    };
    let record = |id: &str, label: &str, state: Words, actions: Vec<serde_json::Value>| {
        serde_json::json!({
            "id": id,
            "name": Words::name_alone(label).to_data(),
            "state": state.to_data(),
            "actions": actions,
        })
    };
    let Some(said) = &memory.said else {
        return memory
            .remembered
            .labels
            .iter()
            .map(|(id, label)| {
                record(
                    id,
                    label,
                    skwir_core::words!(
                        skwird_volume_unknown = "Indexed when skwird runs",
                        note = "Under a drive's name in the list of drives indexed, while no engine of skwird's answers. skwird is a program's name, as written."
                    ),
                    vec![forget(id)],
                )
            })
            .collect();
    };
    let mut records: Vec<serde_json::Value> = said
        .kept
        .iter()
        .map(|kept| {
            record(
                &kept.id,
                &memory.label(&kept.id),
                standing(kept),
                vec![forget(&kept.id)],
            )
        })
        .collect();
    let answered: HashSet<&str> = said.kept.iter().map(|kept| kept.id.as_str()).collect();
    for id in kept_ids(memory, None) {
        if answered.contains(id.as_str()) {
            continue;
        }
        let keep = serde_json::json!({
            "label": skwir_core::words!(
                skwird_volume_keep_again = "Keep Again",
                note = "A button on a drive's line in Settings › Index, where Skwir keeps a drive skwird no longer indexes (skwird lost its list, or the drive was forgotten elsewhere): skwird indexes its names again."
            ).to_data(),
            "command": "skwird.keep_volume",
            "args": { "id": id },
        });
        records.push(record(
            &id,
            &memory.label(&id),
            skwir_core::words!(
                skwird_volume_unkept = "Not indexed by skwird",
                note = "Under a drive's name in the list of drives indexed: Skwir keeps the drive, but skwird's answer does not (skwird lost its list, or the drive was forgotten elsewhere). skwird is a program's name, as written."
            ),
            vec![keep, forget(&id)],
        ));
    }
    records
}

/// The drives Skwir's own word forgot (by identity), that no later keep or
/// label (a keep since, seen by skwird) and no answer of skwird's keeps:
/// what alone lets a drive's index go. An absence never does: from an
/// answer, a state that could not be read, a view not merged yet.
fn forgotten_ids(memory: &Memory, answer: Option<&protocol::Volumes>) -> Vec<String> {
    let remembered = &memory.remembered;
    let kept_now: HashSet<&str> = answer
        .map(|answer| answer.kept.iter().map(|kept| kept.id.as_str()).collect())
        .unwrap_or_default();
    remembered
        .words
        .iter()
        .filter(|(id, word)| {
            // A label taken after the word: kept since, seen by skwird.
            let labelled_since = remembered.labels.contains_key(*id)
                && remembered
                    .since
                    .get(*id)
                    .is_some_and(|since| *since > word.at);
            !word.kept && !kept_now.contains(id.as_str()) && !labelled_since
        })
        .map(|(id, _)| id.clone())
        .collect()
}

/// Tell the harvest what Skwir's word forgot, and, where skwird answered,
/// what to read: the drives its answer indexes and mounts, but one Skwir's
/// word forgot after that answer (another Skwir's forget, merged since).
fn hand(app: &App, memory: &Memory) {
    let forgotten = forgotten_ids(memory, memory.said.as_ref());
    let Some(said) = &memory.said else {
        app.harvest.forgets(ID, forgotten);
        return;
    };
    let words = &memory.remembered.words;
    // One answer covers a drive's contents too (ADR-092, 1): the drives
    // indexed and mounted are the harvest's to read, each with its
    // identity, which keys its index; never one away, let go of before an
    // eject, or a twin (a path on it is in no root).
    let read: Vec<(PathBuf, String)> = said
        .kept
        .iter()
        .filter(|kept| kept.standing == protocol::Standing::Indexed)
        .filter(|kept| {
            !words
                .get(&kept.id)
                .is_some_and(|word| !word.kept && word.at > memory.said_when)
        })
        .filter_map(|kept| Some((kept.at.as_ref()?.to_path(), kept.id.clone())))
        .collect();
    // The mount each was at as skwird was asked: another there since, or
    // none, and the harvest reads it no more until skwird says again.
    let mounts: Vec<(PathBuf, u64)> = read
        .iter()
        .filter_map(|(path, _)| {
            memory
                .said_mounts
                .iter()
                .find(|(point, _)| point == path)
                .cloned()
        })
        .collect();
    app.harvest.ask_roots(ID, read, mounts, forgotten);
}

/// Every drive kept, mounted or not, by identity: those Skwir's word
/// keeps, those Skwir said nothing of that their label holds, and those
/// skwird's answer keeps (where they disagree, kept): what the indexes of a
/// drive in none go by.
fn kept_ids(memory: &Memory, answer: Option<&protocol::Volumes>) -> Vec<String> {
    let words = &memory.remembered.words;
    // Skwir's word that it is kept; a drive Skwir said nothing of that its
    // labels hold; any skwird's answer keeps: where they disagree, kept.
    let mut ids: BTreeSet<String> = words
        .iter()
        .filter(|(_, word)| word.kept)
        .map(|(id, _)| id.clone())
        .collect();
    ids.extend(
        memory
            .remembered
            .labels
            .keys()
            .filter(|id| !words.contains_key(*id))
            .cloned(),
    );
    if let Some(answer) = answer {
        ids.extend(answer.kept.iter().map(|kept| kept.id.clone()));
    }
    ids.into_iter().collect()
}

/// Declare what Skwir keeps of the drives, the list, the commands and the
/// menu's entry, and follow the mounts where an engine may be asked: the
/// drives' keeper of this run, reading where filesystems are mounted from
/// the system's table, which it follows, or from a test's `mounted`, whose
/// changes the test tells (a test never meets the machine's mounts: another
/// test's FUSE folder, made meanwhile, would be a check it did not start).
pub(crate) fn register(app: &App, engines: &Engines, mounted: Option<Mounted>) -> Arc<Volumes> {
    let follows_system = mounted.is_none();
    let mounted = mounted.unwrap_or_else(|| Arc::new(table));
    app.settings.declare(SettingSpec::state(
        STATE,
        skwir_core::words!(
            skwird_volumes_state_description = "What skwird's plugin keeps of removable drives: those asked about once, and the labels of those indexed."
        ),
        toml::Value::Table(toml::Table::new()),
    ));
    let read = app.settings.get::<toml::Value>(STATE).map(Remembered::of);
    let unreadable = matches!(read, Some(None));
    if unreadable {
        tracing::warn!(
            "what skwird's plugin keeps of drives could not be read: nothing of it is told, nor saved over"
        );
    }
    let mut remembered = read.flatten().unwrap_or_default();
    // A state file written before Skwir kept its own word: the drives its
    // labels hold stand for those kept, once (any later word stands).
    if remembered.words.is_empty() {
        let labelled: Vec<String> = remembered.labels.keys().cloned().collect();
        for id in labelled {
            remembered.words.insert(id, Word { kept: true, at: 0 });
        }
    }
    let volumes = Arc::new(Volumes {
        source: RecordSource::new("skwird.volumes_list", "", "", ""),
        app: app.weak(),
        engines: engines.clone(),
        mounted,
        lifetime: app.lifetime().child(),
        memory: Mutex::new(Memory {
            remembered,
            ..Memory::default()
        }),
        questions: Mutex::default(),
        saving: Mutex::default(),
        checking: Mutex::default(),
        asks: AtomicU64::new(0),
        asked_as: Mutex::default(),
        looked: AtomicBool::new(false),
        looks: AtomicU64::new(0),
        working: AtomicUsize::new(0),
        unreadable,
    });
    app.settings.declare(
        SettingSpec::records(
            LIST,
            skwir_core::words!(
                skwird_volumes_title = "Drives indexed",
                note = "A setting's title on the Index page: the removable drives (USB sticks, cards) whose file names skwird indexes."
            ),
            (
                skwir_core::words!(
                    skwird_volumes_description = "The removable drives whose file names skwird indexes, each known by its own identity; their index stays on this computer, never on the drive.",
                    note = "What the list of drives indexed says. skwird is a program's name, as written."
                ),
                skwir_core::words!(
                    skwird_volumes_description_more = "Skwir asks once as a drive is plugged in while skwird runs; a drive's menu in the sidebar also indexes it, or forgets its index.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            Words::default(),
            vec![
                RecordField::text(
                    "name",
                    skwir_core::words!(
                        skwird_volumes_name = "Drive",
                        note = "A field of a line in the list of drives indexed: the drive's label."
                    ),
                    Words::default(),
                    Words::default(),
                ),
                RecordField::text(
                    "state",
                    skwir_core::words!(skwird_kept_state = "State"),
                    Words::default(),
                    Words::default(),
                ),
            ],
        )
        .records_kept_by(volumes.source.clone())
        .page(page::INDEX)
        .section(section::NAMES_INDEX),
    );
    // Before skwird answers here: what Skwir's word forgot (none read: no
    // mount point known).
    hand(app, &volumes.memory.lock());
    // As each run begins: another Skwir's word on the drives read in, a
    // drive it forgot since the answer read no more.
    let weak = Arc::downgrade(&volumes);
    let owner = app.weak();
    app.harvest.before_run(
        ID,
        Arc::new(move || {
            let (Some(volumes), Some(app)) = (weak.upgrade(), owner.upgrade()) else {
                return;
            };
            if volumes.lifetime.is_cancelled() {
                return;
            }
            let Ok(theirs) = on_disk(&app) else {
                // Another Skwir's word that cannot be read (a later
                // Skwir's) may keep again what this one forgot: nothing is
                // said forgotten for this run.
                app.harvest.forgets(ID, Vec::new());
                return;
            };
            let mut memory = volumes.memory.lock();
            if let Some(theirs) = theirs {
                memory.merge(&theirs);
            }
            hand(&app, &memory);
        }),
    );
    register_commands(&volumes, app);
    // Asked as a place's menu opens: from memory.
    app.registry.menu_sources.add(
        ID,
        MenuSource::new(
            "place",
            None,
            Invocation::new("skwird.volume_menu"),
            Vec::new(),
        ),
    );
    if follows_system && !matches!(engines, Engines::None) {
        let weak = Arc::downgrade(&volumes);
        // On the table's own thread: a check is only started there.
        skwir_core::fs::reach::follow(&volumes.lifetime, move || {
            if let Some(volumes) = weak.upgrade() {
                volumes.mounts_changed();
            }
        });
    }
    volumes
}

fn register_commands(volumes: &Arc<Volumes>, app: &App) {
    let v = Arc::clone(volumes);
    app.commands
        .register::<NoArgs, _>(
            ID,
            Topic::Find,
            "skwird.volumes_list",
            skwir_core::words!(skwird_volumes_list = "Drives Indexed"),
            skwir_core::words!(
                skwird_volumes_list_description = "The removable drives whose names skwird indexes, as the Index page lists them: each one's identity, label and standing, from memory"
            ),
            move |_, _| Ok(Outcome::Value(v.list())),
        )
        .data();
    // The user's alone: an agent never has a drive indexed (ADR-150, 18).
    let v = Arc::clone(volumes);
    let keep = app.commands.register::<VolumeArgs, _>(
        ID,
        Topic::Find,
        "skwird.keep_volume",
        skwir_core::words!(skwird_keep_volume = "Index a Drive's Names"),
        skwir_core::words!(
            skwird_keep_volume_description = "Have skwird index the file names on a removable drive, by the identity skwird spells, from now on whenever it is plugged in"
        ),
        move |args, app| {
            carried(
                &v,
                "skwird.keep_volume",
                move |this, app| this.keep(app, &args.id),
                app,
            )
        },
    );
    keep.asked_only();
    keep.effect(Effect::UserOnly);
    // An agent's call asks the user first: an index removed is read again.
    let v = Arc::clone(volumes);
    app.commands
        .register::<VolumeArgs, _>(
            ID,
            Topic::Find,
            "skwird.forget_volume",
            skwir_core::words!(skwird_forget_volume = "Forget a Drive's Index"),
            skwir_core::words!(
                skwird_forget_volume_description = "Have skwird index a removable drive no more, by the identity skwird spells, and remove its index"
            ),
            move |args, app| {
                carried(
                    &v,
                    "skwird.forget_volume",
                    move |this, app| this.forget(app, &args.id),
                    app,
                )
            },
        )
        .asked_only();
    let v = Arc::clone(volumes);
    let answer = app.commands.register::<AnswerArgs, _>(
        ID,
        Topic::Find,
        "skwird.volume_answer",
        skwir_core::words!(skwird_volume_answer = "Answer Whether to Index a Drive"),
        skwir_core::words!(
            skwird_volume_answer_description = "The answer to the question asked once as a removable drive is plugged in: whether skwird indexes its names"
        ),
        move |args, app| {
            carried(
                &v,
                "skwird.volume_answer",
                move |this, app| this.answer(app, &args.id, args.keep),
                app,
            )
        },
    );
    answer.asked_only();
    answer.effect(Effect::UserOnly);
    let v = Arc::clone(volumes);
    app.commands
        .register::<PlaceArgs, _>(
            ID,
            Topic::Find,
            "skwird.volume_menu",
            skwir_core::words!(skwird_volume_menu = "Index Its Names in a Drive's Menu"),
            skwir_core::words!(
                skwird_volume_menu_description = "A sidebar drive's entry indexing its names, or forgetting its index, where skwird last saw it mounted with an identity. Answers from memory"
            ),
            move |args, _| Ok(Outcome::Value(v.menu(&args.location))),
        )
        .data();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remembered(labels: &[(&str, &str)], since: &[(&str, i64)]) -> Remembered {
        Remembered {
            labels: labels
                .iter()
                .map(|(id, label)| ((*id).to_owned(), (*label).to_owned()))
                .collect(),
            since: since
                .iter()
                .map(|(id, at)| ((*id).to_owned(), *at))
                .collect(),
            ..Remembered::default()
        }
    }

    /// Of two skwirs on one state file, the later word on a drive stands: a
    /// drive one forgot is not brought back by the label the other still
    /// holds, kept again later it is; a label written with no time is taken
    /// only where nothing is known of its drive.
    #[test]
    fn of_two_skwirs_the_later_word_on_a_drive_stands() {
        // Forgotten here at 20, kept there at 10.
        let mut ours = Memory {
            remembered: remembered(&[], &[("P", 20)]),
            ..Memory::default()
        };
        ours.merge(&remembered(&[("P", "PHOTOS")], &[("P", 10)]));
        assert!(!ours.remembered.labels.contains_key("P"), "forgotten later");
        // Kept there again at 30.
        ours.merge(&remembered(&[("P", "PHOTOS")], &[("P", 30)]));
        assert_eq!(
            ours.remembered.labels.get("P").map(String::as_str),
            Some("PHOTOS")
        );
        assert_eq!(ours.remembered.since.get("P"), Some(&30));
        // Forgotten there at 40: let go of here too.
        ours.merge(&remembered(&[], &[("P", 40)]));
        assert!(!ours.remembered.labels.contains_key("P"));
        // A label of no time: taken only for a drive unknown here.
        ours.merge(&remembered(&[("P", "OLD"), ("Q", "CARD")], &[]));
        assert!(!ours.remembered.labels.contains_key("P"), "known here");
        assert_eq!(
            ours.remembered.labels.get("Q").map(String::as_str),
            Some("CARD")
        );
    }

    /// Of two answers, the one asked later stands, whichever comes last.
    #[test]
    fn an_answer_asked_before_another_taken_is_let_go_of() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let volumes = register(&app, &Engines::None, Some(Arc::new(HashSet::new)));
        let kept = |ids: &[&str]| protocol::Volumes {
            kept: ids
                .iter()
                .map(|id| protocol::KeptVolume {
                    id: (*id).to_owned(),
                    standing: protocol::Standing::Away,
                    at: None,
                    coverage: None,
                })
                .collect(),
            seen: Vec::new(),
        };
        assert!(volumes.took(&app, 2, Some(kept(&["P"]))).applied);
        assert!(
            !volumes.took(&app, 1, Some(kept(&[]))).applied,
            "asked before"
        );
        assert_eq!(volumes.memory.lock().said, Some(kept(&["P"])));
        assert!(volumes.took(&app, 3, None).applied, "asked later");
        assert_eq!(volumes.memory.lock().said, None);
    }

    /// What the indexes of a drive go by: Skwir's own word, never skwird's
    /// answer lacking it (its saved list unread); where the two disagree,
    /// kept; a drive Skwir said nothing of, by its label.
    #[test]
    fn a_drive_kept_here_stays_kept_whatever_an_answer_lacks() {
        let answer = |ids: &[&str]| protocol::Volumes {
            kept: ids
                .iter()
                .map(|id| protocol::KeptVolume {
                    id: (*id).to_owned(),
                    standing: protocol::Standing::Away,
                    at: None,
                    coverage: None,
                })
                .collect(),
            seen: Vec::new(),
        };
        let mut memory = Memory::default();
        memory.kept_here("KEPT");
        memory.kept_here("GONE");
        memory.forgot("GONE");
        memory.remembered.labels.insert("OLD".into(), "OLD".into());
        // An empty answer (an engine that could not read its list).
        assert_eq!(kept_ids(&memory, Some(&answer(&[]))), ["KEPT", "OLD"]);
        // Forgotten here, still kept there: kept.
        assert_eq!(
            kept_ids(&memory, Some(&answer(&["GONE"]))),
            ["GONE", "KEPT", "OLD"]
        );
        // No answer here: Skwir's word alone.
        assert_eq!(kept_ids(&memory, None), ["KEPT", "OLD"]);
        // Of two skwirs' words, the later stands.
        let mut theirs = Remembered::default();
        theirs.words.insert(
            "KEPT".into(),
            Word {
                kept: false,
                at: i64::MAX,
            },
        );
        theirs
            .words
            .insert("GONE".into(), Word { kept: true, at: 0 });
        memory.merge(&theirs);
        assert_eq!(kept_ids(&memory, None), ["OLD"]);
    }

    /// A state file written before Skwir kept its own word: its labels
    /// stand for the drives kept, once.
    #[test]
    fn a_state_file_of_labels_alone_keeps_its_drives() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        app.settings.set(
            STATE,
            toml::Value::try_from(remembered(&[("P", "PHOTOS")], &[("P", 10)])).unwrap(),
        );
        let volumes = register(&app, &Engines::None, Some(Arc::new(HashSet::new)));
        assert_eq!(
            volumes.memory.lock().remembered.words.get("P"),
            Some(&Word { kept: true, at: 0 })
        );
        assert_eq!(kept_ids(&volumes.memory.lock(), None), ["P"]);
    }

    /// A kept volume as skwird answers it.
    fn volume(id: &str, standing: protocol::Standing, at: Option<&str>) -> protocol::KeptVolume {
        protocol::KeptVolume {
            id: id.to_owned(),
            standing,
            at: at.map(|at| protocol::WirePath::of(std::path::Path::new(at))),
            coverage: None,
        }
    }

    /// An answer keeping `kept`, seeing nothing.
    fn answer(kept: Vec<protocol::KeptVolume>) -> protocol::Volumes {
        protocol::Volumes {
            kept,
            seen: Vec::new(),
        }
    }

    /// Skwir with `state` in its state file, its drives' keeper registered.
    fn with_state(tmp: &std::path::Path, state: Option<toml::Value>) -> (Arc<App>, Arc<Volumes>) {
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp)).unwrap();
        if let Some(state) = state {
            app.settings.set(STATE, state);
        }
        let volumes = register(&app, &Engines::None, Some(Arc::new(HashSet::new)));
        (app, volumes)
    }

    /// The harvest reads a drive only while it is indexed and mounted,
    /// never away, let go of before an eject, or a twin (one sharing the
    /// indexed volume's identity, mounted elsewhere).
    #[test]
    fn only_a_drive_indexed_and_mounted_is_read() {
        let tmp = tempfile::tempdir().unwrap();
        let (app, volumes) = with_state(tmp.path(), None);
        let answer = answer(vec![
            volume("I", protocol::Standing::Indexed, Some("/media/INDEXED")),
            volume("I", protocol::Standing::Twin, Some("/media/TWIN")),
            volume("A", protocol::Standing::Away, None),
            volume("R", protocol::Standing::Released, Some("/media/RELEASED")),
        ]);
        assert!(volumes.took(&app, 1, Some(answer)).applied);
        assert_eq!(
            app.harvest.asked_roots(),
            [std::path::PathBuf::from("/media/INDEXED")]
        );
        assert_eq!(
            app.harvest.key_of(std::path::Path::new("/media/INDEXED")),
            Some(skwir_core::harvest::volume_key("I"))
        );
        // Skwir's word forgot nothing.
        assert!(app.harvest.forgotten_by(ID).is_empty());
    }

    /// What the harvest is told, from the registration on: what Skwir's
    /// word forgot, never what an answer lacks (an engine that could not
    /// read its list); a forget, through its save, says it; a later keep,
    /// or a later label (a keep since, seen by skwird), unsays it; an
    /// answer that keeps it, too.
    #[test]
    fn the_harvest_is_told_what_skwirs_word_forgot() {
        let tmp = tempfile::tempdir().unwrap();
        let mut state = Remembered::default();
        state.words.insert("P".into(), Word { kept: true, at: 5 });
        state.labels.insert("L".into(), "LABELLED".into());
        let (app, volumes) = with_state(tmp.path(), Some(toml::Value::try_from(&state).unwrap()));
        let forgotten = || app.harvest.forgotten_by(ID);
        assert!(forgotten().is_empty());
        assert!(volumes.took(&app, 1, Some(answer(Vec::new()))).applied);
        assert!(forgotten().is_empty());
        assert!(volumes.memory.lock().remembered.labels.contains_key("L"));
        // Forgotten here: said, and saved.
        volumes.memory.lock().forgot("P");
        volumes.save(&app);
        assert_eq!(forgotten(), ["P"]);
        let saved = Remembered::of(app.settings.get::<toml::Value>(STATE).unwrap()).unwrap();
        assert_eq!(saved.words.get("P").map(|word| word.kept), Some(false));
        // skwird keeps it still (another client kept it again): unsaid.
        let kept = answer(vec![volume("P", protocol::Standing::Away, None)]);
        assert!(volumes.took(&app, 2, Some(kept)).applied);
        assert!(forgotten().is_empty());
        // Kept again here: unsaid for good.
        assert!(volumes.took(&app, 3, Some(answer(Vec::new()))).applied);
        assert_eq!(forgotten(), ["P"]);
        volumes.memory.lock().kept_here("P");
        volumes.save(&app);
        assert!(forgotten().is_empty());
    }

    /// The harvest is told the mount each drive was at as skwird was asked:
    /// another there since (a drive put at its point while no engine
    /// answers), or none, and it is no more that drive's.
    #[test]
    fn a_drive_is_asked_with_the_mount_it_was_at() {
        let tmp = tempfile::tempdir().unwrap();
        let (app, _volumes) = with_state(tmp.path(), None);
        let point = tmp.path().join("D");
        std::fs::create_dir(&point).unwrap();
        let memory = Memory {
            said: Some(answer(vec![volume(
                "D",
                protocol::Standing::Indexed,
                point.to_str(),
            )])),
            said_mounts: vec![(point.clone(), 7)],
            ..Memory::default()
        };
        hand(&app, &memory);
        assert_eq!(app.harvest.asked_roots(), std::slice::from_ref(&point));
        assert_ne!(
            app.harvest.key_of(&point),
            Some(skwir_core::harvest::volume_key("D")),
            "no mount 7 there now"
        );
    }

    /// A drive another Skwir forgot after the answer that asked it is read
    /// no more as a run begins (its word merged in), and said forgotten.
    #[test]
    fn a_drive_forgotten_after_its_answer_is_read_no_more() {
        let tmp = tempfile::tempdir().unwrap();
        let (app, _volumes) = with_state(tmp.path(), None);
        let mut memory = Memory {
            said: Some(answer(vec![
                volume("D", protocol::Standing::Indexed, Some("/media/D")),
                volume("E", protocol::Standing::Indexed, Some("/media/E")),
            ])),
            said_when: 10,
            ..Memory::default()
        };
        memory.remembered.words.insert(
            "D".into(),
            Word {
                kept: false,
                at: 20,
            },
        );
        memory
            .remembered
            .words
            .insert("E".into(), Word { kept: false, at: 5 });
        hand(&app, &memory);
        // D forgotten after the answer: not read; E forgotten before an
        // answer that keeps it: read, never said forgotten.
        assert_eq!(app.harvest.asked_roots(), [PathBuf::from("/media/E")]);
        assert!(
            app.harvest.forgotten_by(ID).is_empty(),
            "the answer keeps both"
        );
    }

    /// The list shows a drive Skwir keeps that skwird's answer lacks, not
    /// indexed by skwird, to keep again or forget.
    #[test]
    fn the_list_shows_a_drive_kept_here_that_skwird_lacks() {
        let mut memory = Memory::default();
        memory.kept_here("LOST");
        memory
            .remembered
            .labels
            .insert("LOST".into(), "HOLIDAYS".into());
        memory.said = Some(answer(vec![volume("HERE", protocol::Standing::Away, None)]));
        let records = records(&memory);
        let ids: Vec<&str> = records.iter().filter_map(|r| r["id"].as_str()).collect();
        assert_eq!(ids, ["HERE", "LOST"]);
        let commands: Vec<&str> = records[1]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|action| action["command"].as_str())
            .collect();
        assert_eq!(commands, ["skwird.keep_volume", "skwird.forget_volume"]);
        assert_eq!(records[0]["actions"].as_array().unwrap().len(), 1);
    }

    /// A state file holding nothing forgets nothing; one that cannot be
    /// read (a later Skwir's) forgets nothing either, and is never saved
    /// over.
    #[test]
    fn an_empty_or_unreadable_state_says_nothing_and_is_kept_as_it_is() {
        let tmp = tempfile::tempdir().unwrap();
        let (app, _volumes) = with_state(tmp.path(), None);
        assert!(app.harvest.forgotten_by(ID).is_empty());
        let tmp = tempfile::tempdir().unwrap();
        let later = toml::Value::Table(toml::toml! { asked = 3 });
        let (app, volumes) = with_state(tmp.path(), Some(later.clone()));
        assert!(app.harvest.forgotten_by(ID).is_empty());
        let indexed = answer(vec![volume(
            "P",
            protocol::Standing::Indexed,
            Some("/media/P"),
        )]);
        assert!(volumes.took(&app, 1, Some(indexed)).applied);
        assert!(app.harvest.forgotten_by(ID).is_empty());
        volumes.save(&app);
        assert_eq!(app.settings.get::<toml::Value>(STATE), Some(later));
    }
}
