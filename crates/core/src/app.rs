//! The app object: owns the registries, the scheduler, the executor, the
//! workspace, and hosts the built-in commands. Toolkit-agnostic; the UI
//! calls `pump` to apply pending events and `dispatch` for everything else.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use parking_lot::RwLock;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::cache::Cache;
use crate::cancel::CancelToken;
use crate::command::{
    CommandRegistry, DialogRule, Form, InDialogs, Invocation, NoArgs, Outcome, Topic,
};
use crate::entry::{Entry, EntryId};
use crate::fs::PathProvider;
use crate::location::{Location, LocationProvider, OpenContext, OpenLocation, Waker};
use crate::op::{self, EntryRef, Executor, OpRegistry, Plan, PlanData};
use crate::os_path::PathArg;
use crate::plugin::PluginHost;
use crate::registry::Registry;
use crate::scheduler::{Priority, Scheduler};
use crate::settings::Settings;
use crate::words;
use crate::words::Words;
use crate::workspace::{Pane, PaneId, Selection, StepFilter, WindowId, Workspace};

/// Folders being looked into for a lens (`App::find_where_folders_lead`),
/// by a few workers taking the next one each.
struct LookingBelow {
    asked: crate::workspace::LeadsAsked,
    leads: crate::registry::LeadsBelow,
    context: OpenContext,
    wake: crate::location::Waker,
    next: AtomicUsize,
    /// A wake is on its way: what is found meanwhile goes with it.
    telling: AtomicBool,
    /// The folders named on the way to those asked: a remote's that memory
    /// could not tell is not walked unasked (ADR-077), it stands.
    met: crate::fs::reach::Met,
}

impl LookingBelow {
    /// How long what was found waits to be told: folders arrive together
    /// rather than each moving the rows.
    const TOLD_AFTER: std::time::Duration = std::time::Duration::from_millis(150);

    /// Answer the folders no one has taken yet. One that cannot be told
    /// about shows: nothing proved it leads nowhere.
    fn run(self: &Arc<Self>) {
        let cancel = &self.context.cancel;
        while let Some((id, path)) = self
            .asked
            .folders
            .get(self.next.fetch_add(1, Ordering::Relaxed))
        {
            if cancel.is_cancelled() {
                return;
            }
            let found = crate::fs::reach::remote_named(path, Some(id.file), &self.met).is_some()
                || (self.leads)(&self.asked.words, path, &self.context).unwrap_or(true);
            if cancel.is_cancelled() {
                return;
            }
            self.asked.answers.lock().push((*id, self.asked.ask, found));
            if found {
                self.tell_soon();
            }
        }
        (self.wake)();
    }

    /// See that what was found is told, one wake for what comes meanwhile,
    /// even while every worker looks into a folder that takes long.
    fn tell_soon(self: &Arc<Self>) {
        if self.telling.swap(true, Ordering::AcqRel) {
            return;
        }
        let this = Arc::clone(self);
        Self::after_waiting(move || {
            if this.slept(Self::TOLD_AFTER) {
                this.telling.store(false, Ordering::Release);
                (this.wake)();
            }
        });
    }

    /// Run `then` on a thread of its own: what it waits for holds none of
    /// the workers looking (ADR-126, "one worker left free"). The last
    /// answer's wake still tells what it found, if no thread can be had.
    fn after_waiting(then: impl FnOnce() + Send + 'static) {
        if let Err(error) = std::thread::Builder::new()
            .name("skwir-looks-waits".into())
            .spawn(then)
        {
            tracing::warn!("a look at folders waits on no thread: {error}");
        }
    }

    /// Wait `time`: false when the work was cancelled meanwhile.
    fn slept(&self, time: std::time::Duration) -> bool {
        time.is_zero()
            || matches!(
                self.context
                    .cancel
                    .subscribe()
                    .receiver()
                    .recv_timeout(time),
                Err(crossbeam_channel::RecvTimeoutError::Timeout)
            )
    }
}

/// What the wakes since the UI last took them are for (`App::take_woken`,
/// ADR-122): every window, or the windows and panes named. A source that
/// says nothing (`App::wake`, `waker_handle`) is for every window, so
/// nothing a window shows waits for a draw it was not given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Woken {
    pub all: bool,
    pub windows: std::collections::HashSet<WindowId>,
    pub panes: std::collections::HashSet<PaneId>,
}

/// Severity of a [`Notification`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotifyLevel {
    /// Something to know (a translation still a draft, what a plugin
    /// answered).
    Info,
    /// Something done, said with its way back where it has one (a tab
    /// closed and its Undo).
    Done,
    Warning,
    Error,
}

/// A question for the user, yes or no (`App::ask`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub id: u64,
    /// What is asked, in a line: "An agent asks to run “Undo”".
    pub title: Words,
    /// What it would do, in full: the command and its arguments.
    pub detail: Words,
    /// Who waits for the answer: what the answers say.
    pub asker: Asker,
}

/// Who waits for a question's answer, which says how it is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// An agent asking to run a command (ADR-044): Refuse or Allow.
    Agent,
    /// A plan short of room where it writes (ADR-049): Cancel, or copy
    /// anyway.
    Room,
    /// A connection to a server Skwir cannot vouch for (a host key never
    /// seen, a certificate not trusted), or one an agent asked for
    /// (ADR-077): Cancel, or connect.
    Connection,
    /// Forgetting a password Skwir keeps in the keyring, which it cannot
    /// bring back (`remembered::ask_to_forget`): Cancel, or forget.
    Forget,
}

/// The names a plan found taken where it copies or moves (ADR-054), asked
/// all at once (`App::take_clash_questions`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClashQuestion {
    pub id: u64,
    /// The plan's title: "copy 3 items to folder".
    pub title: crate::words::Words,
    pub clashes: Vec<op::clash::Clash>,
}

/// What a step asks the user that only they know (an archive's password,
/// ADR-059), until the window takes it (`App::take_secret_questions`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretQuestion {
    pub id: u64,
    /// The question: "Password for “photos.zip”".
    pub title: Words,
    /// The verb on its button: "Extract".
    pub accept: Words,
    /// What the empty field says is asked: "Password", "Passphrase".
    pub placeholder: Words,
    /// What keeping the answer means, said under Remember while it is on
    /// (a volume's passphrase, ADR-088).
    pub keeping: Option<Words>,
    /// Whether the window offers to keep the answer in the desktop's
    /// keyring (a server's password, ADR-082; a volume's passphrase,
    /// ADR-088): the asker keeps it.
    pub remember: bool,
}

/// What the user answered a [`SecretQuestion`]. No `Debug`: it holds the
/// secret, on a sealed page from the field on (ADR-176).
pub struct SecretAnswer {
    pub text: crate::secrets::Phrase,
    /// The user asked for it to be kept (offered alone).
    pub remember: bool,
}

/// How long what shows a file on a volume about to be let go of lets go
/// of it (`App::release`): past it, where the volume stayed (its unmount
/// refused), it is shown again.
pub const LETTING_GO: std::time::Duration = std::time::Duration::from_secs(10);

/// An answer not to be kept: what a script or a test answers.
impl From<String> for SecretAnswer {
    fn from(text: String) -> Self {
        SecretAnswer {
            text: text.into(),
            remember: false,
        }
    }
}

impl From<&str> for SecretAnswer {
    fn from(text: &str) -> Self {
        SecretAnswer::from(text.to_owned())
    }
}

/// A message from background work for the UI.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Notification {
    pub level: NotifyLevel,
    /// What it says: in the window's language where the window shows it,
    /// in English where an agent or a log reads it (ADR-139, 7).
    pub text: Words,
    /// Key of the setting that resolves this message, if one does; the UI
    /// offers to open it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
    /// Its buttons, in their order: Undo for what a command did outside
    /// the journal (a bookmark), Redo after that undo; a question's
    /// answers (`App::ask_quietly`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<NotifyAction>,
    /// Whether it stays until it is answered or closed, untimed: a
    /// question that may wait for the user (`App::ask_quietly`), never a
    /// dialog.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stays: bool,
    /// The plugin that said or asked it (`App::notify_from`,
    /// `App::ask_quietly`): turned off, what it said or asked goes with it
    /// (`App::unregister_owner`), and the window takes down one it shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Which of its owner's questions it is, for one that stays
    /// (`App::ask_quietly`): the window takes it down once it no longer
    /// stands (`App::question_stands`: taken back, asked again, or its
    /// owner off), and runs none of its buttons pressed meanwhile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<u64>,
}

/// A button on a [`Notification`]: its label, the command it runs, and
/// whether pressing it answers the notification.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct NotifyAction {
    /// Its button's label, said where it is drawn.
    pub label: Words,
    pub command: Invocation,
    /// Whether pressing it answers its notification, which then goes (an
    /// Undo, a question's Yes): a link that answers nothing (a page to
    /// read before answering, ADR-142 5) leaves it up.
    #[serde(default = "answers")]
    pub answers: bool,
}

/// What a [`NotifyAction`] does unless it says otherwise: it answers.
fn answers() -> bool {
    true
}

/// The questions that stay, one a plugin: the last each asked, while it
/// stands (`App::ask_quietly`).
#[derive(Default)]
struct AskedQuietly {
    /// Counts the questions asked, which a [`Notification::question`]
    /// names.
    asked: u64,
    /// By owner: which question stands.
    standing: HashMap<String, u64>,
    /// By owner: what its standing question does once a window first
    /// draws it (`App::ask_quietly_counted`, `App::question_drawn`).
    counted: HashMap<String, (u64, Counted)>,
}

/// What a question asked once does as a window first draws it: it counts
/// it asked (ADR-153, 5).
type Counted = Box<dyn FnOnce(&App) + Send>;

/// Construction options.
pub struct AppConfig {
    pub cache_root: PathBuf,
    /// `None` keeps settings in memory (tests).
    pub settings_path: Option<PathBuf>,
    /// Where the window's state is kept apart from the settings (ADR-056);
    /// `None` keeps it with them.
    pub state_path: Option<PathBuf>,
    /// Where what the user made in skwir (saved searches, pinned tags,
    /// tags' colours) is kept apart from the settings (ADR-057); `None`
    /// keeps it with them.
    pub data_path: Option<PathBuf>,
    /// Scheduler threads; 0 picks a default.
    pub workers: usize,
    /// Whether a worker a job holds past `scheduler::STUCK` is stood in
    /// for: always, but in a test that holds its workers to prove work
    /// waits (`Scheduler::without_stand_ins`).
    pub stand_ins: bool,
    /// Whether the machine's index services are asked (skwird's system
    /// service and a user's engine, ADR-150): always, but in a headless
    /// test, which must find what a walk finds whatever this machine runs,
    /// and start no engine (`App::index_services`).
    pub index_services: bool,
    /// Entries per `Added` event.
    pub batch_size: usize,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            cache_root: Cache::default_root(),
            settings_path: Some(Settings::default_path()),
            state_path: Settings::default_state_path(),
            data_path: Settings::default_data_path(),
            workers: 0,
            stand_ins: true,
            index_services: true,
            batch_size: 1024,
        }
    }
}

impl AppConfig {
    /// Everything in memory or under a temp dir: for tests and benches.
    pub fn ephemeral(root: impl Into<PathBuf>) -> Self {
        AppConfig {
            cache_root: root.into().join("cache"),
            settings_path: None,
            state_path: None,
            data_path: None,
            workers: 0,
            stand_ins: true,
            index_services: false,
            batch_size: 1024,
        }
    }
}

/// What a command the window asked for acts on, as it stood at the key
/// (`App::asked`): the pane, its selection and cursor, the location it
/// showed. A plan the window makes on a worker runs under it
/// (`as_asked`): what the user did since (an arrow, a click, another tab)
/// changes nothing of what the key asked, and every command reads it
/// through one seam (`chosen`, `asked_or_active` and the accessors built
/// on them: `pane_or_active`, `selected_refs`, `targets`, `pane_dir`…).
#[derive(Clone, Debug)]
pub struct Asked {
    pub pane: PaneId,
    selection: Arc<Selection>,
    location: Option<Location>,
    /// The folder it works in (`Pane::works_in`, `App::works_in`): the one
    /// shown, the Folders pane's under its cursor (ADR-154, 7).
    works_in: Option<Location>,
}

thread_local! {
    /// What the command running on this thread was asked about.
    static ASKED: std::cell::RefCell<Option<Asked>> = const { std::cell::RefCell::new(None) };
}

/// Run `f` as asked (`Asked`): the command it dispatches reads the pane,
/// selection and location as they stood at the key, whatever they are
/// now. Only the window's worker that makes a plan runs so; a command
/// that hands its work to another thread reads them live there.
pub fn as_asked<T>(asked: Asked, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Asked>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let previous = self.0.take();
            ASKED.with(|now| *now.borrow_mut() = previous);
        }
    }
    let _restore = Restore(ASKED.with(|now| now.borrow_mut().replace(asked)));
    f()
}

/// What the command running on this thread was asked about, if it runs
/// as asked.
fn asked_now() -> Option<Asked> {
    ASKED.with(|now| now.borrow().clone())
}

thread_local! {
    /// The pane whose window asked what runs on this thread (`asking_in`).
    static ASKING: std::cell::Cell<Option<PaneId>> = const { std::cell::Cell::new(None) };
}

/// What runs on this thread, until the guard goes, was asked in `pane`'s
/// window: the user's action there, a command its keys or a click ran, a
/// worker's job it spawned (the scheduler hands it on), a plan it applied
/// (the executor does), a connection a location opened there makes
/// (`asking_pane`, taken where its thread starts). What that work asks the
/// user (a server's password, a volume's passphrase, names a paste found
/// taken) is asked in that window, another program's dialog's too
/// (`App::take_questions_to`, ADR-144, 1); `None`, what no window asked.
#[must_use = "what runs is asked in the pane only while the guard lives"]
pub fn asking_in(pane: Option<PaneId>) -> AskingIn {
    AskingIn(ASKING.with(|now| now.replace(pane)))
}

/// What `asking_in` set, put back as it goes.
pub struct AskingIn(Option<PaneId>);

impl Drop for AskingIn {
    fn drop(&mut self) {
        let before = self.0;
        ASKING.with(|now| now.set(before));
    }
}

/// The pane whose window asked what runs on this thread (`asking_in`), else
/// the one a plan made for the window was asked of (`as_asked`); `None` for
/// what no window asked: an agent's or a script's call, work of its own.
pub fn asking_pane() -> Option<PaneId> {
    ASKING
        .with(std::cell::Cell::get)
        .or_else(|| asked_now().map(|asked| asked.pane))
}

/// A queue of what asks the user an answer, each with the pane whose
/// window asked it (`asking_pane`).
pub(crate) type AskedIn<T> = Vec<(Option<PaneId>, T)>;

/// What `queue` holds, without where it was asked.
fn untagged<T>(queue: AskedIn<T>) -> Vec<T> {
    queue.into_iter().map(|(_, asked)| asked).collect()
}

/// What `queue` holds that `to` finds a window for, each with it; the rest
/// stays, in its order.
pub(crate) fn take_to<T, W>(
    queue: &parking_lot::Mutex<AskedIn<T>>,
    to: impl Fn(Option<PaneId>) -> Option<W>,
) -> Vec<(W, T)> {
    let mut queue = queue.lock();
    let mut taken = Vec::new();
    let mut left = Vec::new();
    for (pane, asked) in queue.drain(..) {
        match to(pane) {
            Some(window) => taken.push((window, asked)),
            None => left.push((pane, asked)),
        }
    }
    *queue = left;
    taken
}

/// The selection a command acts on in `p`: the one asked when it was asked
/// of `p` (`as_asked`), else `p`'s own. The one way a command reads a
/// pane's selection, under the workspace's guard too.
pub fn chosen(p: &Pane) -> Chosen<'_> {
    match asked_now().filter(|asked| asked.pane == p.id) {
        Some(asked) => Chosen::Asked(asked.selection),
        None => Chosen::Live(&p.selection),
    }
}

/// The pane a command names none of acts on: the one it was asked of
/// (`as_asked`), else the active one. For a caller holding the
/// workspace's guard; others ask `App::pane_or_active`.
pub fn asked_or_active(ws: &Workspace) -> PaneId {
    asked_now().map_or_else(|| ws.active_id(), |asked| asked.pane)
}

/// A pane's selection as a command reads it (`chosen`).
pub enum Chosen<'a> {
    Live(&'a Selection),
    Asked(Arc<Selection>),
}

impl std::ops::Deref for Chosen<'_> {
    type Target = Selection;
    fn deref(&self) -> &Selection {
        match self {
            Chosen::Live(selection) => selection,
            Chosen::Asked(selection) => selection,
        }
    }
}

/// The app.
pub struct App {
    pub scheduler: Scheduler,
    pub commands: CommandRegistry,
    pub ops: OpRegistry,
    pub registry: Registry,
    pub plugins: PluginHost,
    pub executor: Arc<Executor>,
    pub settings: Settings,
    pub cache: Cache,
    pub workspace: RwLock<Workspace>,
    /// Entries waiting for a paste, published by the clipboard's owner.
    pub pending: crate::pending::PendingTransfer,
    /// What is playing, published by the player, and what is asked of it.
    pub player: crate::playing::Player,
    /// Counts plugins publish for others to show (`shelf.items`).
    pub tallies: crate::tally::Tallies,
    /// Who runs terminals (the terminal plugin), for the UI's panel.
    pub terminals: crate::terminal::Terminals,
    pub thumbnails: Arc<crate::thumbs::Thumbnails>,
    pub metadata: Arc<crate::metadata::MetadataProviders>,
    /// Fields read when asked, not at hydration (ADR-023).
    pub fields: Arc<crate::fields::Fields>,
    /// What a version control says of a folder's files (ADR-134).
    pub vcs: Arc<crate::vcs::StatesProviders>,
    /// Indexes a search asks where files may be first (ADR-026).
    pub hints: Arc<crate::hints::Hints>,
    /// Indexes of names a search asks whether they cover its root, and
    /// how far (ADR-150): skwird's, plocate's.
    pub names: Arc<crate::names::NameIndexes>,
    /// The indexes of what files hold, fed by the harvest, and what each
    /// root's runs found (ADR-089).
    pub harvest: Arc<crate::harvest::Harvest>,
    /// When the user last pressed a key or a button in a window, in
    /// milliseconds from the program's start; 0 before any:
    /// the harvest's pace reads it (ADR-092, 2).
    last_input: std::sync::atomic::AtomicU64,
    /// Where those milliseconds count from.
    started: std::time::Instant,
    /// Where files' notes are kept, and how each place is read and
    /// written (ADR-027).
    pub notes: Arc<crate::notes::NoteStores>,
    /// Files beside a file, which go where it goes (ADR-028).
    pub companions: Arc<crate::companions::Companions>,
    /// What copies to and from a remote in batches, plugins' (ADR-078).
    pub transfers: Arc<crate::op::transfer::Transfers>,
    /// Work under way that is no plan, shown while it runs (a print).
    pub tasks: Arc<crate::task::Tasks>,
    pub previews: Arc<crate::preview::Previews>,
    /// Where map backgrounds come from (the map-tiles plugin, ADR-020).
    pub tiles: Arc<crate::tiles::Tiles>,
    /// The files a pane's Map view places (the geo plugin).
    pub maps: Arc<crate::map_points::MapSources>,
    /// Plans proposed for review (by plugins whose work finishes later, or by
    /// agents). The UI drains them with `take_proposals`.
    proposals: parking_lot::Mutex<Vec<Plan>>,
    /// Questions for the user (`ask`), until the window takes them, and
    /// who waits for each answer.
    questions: parking_lot::Mutex<AskedIn<Question>>,
    answers: parking_lot::Mutex<HashMap<u64, crossbeam_channel::Sender<bool>>>,
    /// The names plans found taken (ADR-054), until the window takes them,
    /// and who waits for each answer.
    clashes: parking_lot::Mutex<AskedIn<ClashQuestion>>,
    settled: parking_lot::Mutex<HashMap<u64, crossbeam_channel::Sender<Option<op::clash::Answer>>>>,
    /// What steps ask that only the user knows, until the window takes
    /// them, and who waits for each answer.
    secrets: parking_lot::Mutex<AskedIn<SecretQuestion>>,
    secret_replies:
        parking_lot::Mutex<HashMap<u64, crossbeam_channel::Sender<Option<SecretAnswer>>>>,
    /// The forms plugins ask the user to fill (ADR-086), until the window
    /// takes them, and who waits for each answer.
    pub(crate) forms: crate::form::Forms,
    /// Messages from background work for the UI to show, each with the
    /// pane whose window's action said it (`asking_pane`).
    notifications: parking_lot::Mutex<AskedIn<Notification>>,
    /// The question that stays each plugin asked last (`ask_quietly`),
    /// while it stands: taken after the queue's lock where both are.
    asked_quietly: parking_lot::Mutex<AskedQuietly>,
    /// Commands the window carries out (`ui.*`), dispatched from elsewhere
    /// (an agent, a script): they wait for it, which takes them when it
    /// next wakes (`take_front_requests`).
    front: parking_lot::Mutex<Vec<Invocation>>,
    /// Whether the window is up and has shown what it starts on
    /// (`window_shown`), with what waits for it.
    shown: (parking_lot::Mutex<bool>, parking_lot::Condvar),
    /// The window that has the keyboard, if one has (`looked_at`).
    focused: parking_lot::Mutex<Option<WindowId>>,
    /// The mounts as last seen, against which the next change of them is
    /// told (`volumes_changed`, ADR-149).
    pub(crate) volumes: crate::volumes::Seen,
    /// The volumes about to be let go of, each until when, and what moves
    /// as one is announced or ends (`release`, `letting_go`).
    letting: parking_lot::Mutex<(Vec<(PathBuf, std::time::Instant)>, u64)>,
    /// The tabs closed last, to reopen (`tab.reopen`).
    pub(crate) closed_tabs: parking_lot::Mutex<crate::tabs::Closed>,
    /// Self reference so background work can keep a `Weak<App>`.
    weak: std::sync::Weak<App>,
    /// The one waiter reading the panes' filters again when the first of
    /// them reads otherwise (`roll_filters_over`): when, and its token.
    filter_rollover: parking_lot::Mutex<Option<(std::time::SystemTime, CancelToken)>>,
    /// The one waiter making the panes' sort keys again when the first of
    /// them answers otherwise (`roll_keys_over`: the date groups at
    /// midnight): when, and its token.
    keys_rollover: parking_lot::Mutex<Option<(std::time::SystemTime, CancelToken)>>,
    /// The one waiter waking the panes whose asking of their version
    /// control the pace held back, once it is due (`pace_states`).
    states_pace: parking_lot::Mutex<Option<(std::time::SystemTime, CancelToken)>>,
    /// What was read on demand for the panes' orders (ADR-131, 4), each
    /// batch for a pane's listing, taken by the next pump.
    field_answers: Arc<parking_lot::Mutex<Vec<FieldAnswers>>>,
    /// What the version control said of the panes' folders (ADR-134), taken
    /// by the next pump.
    state_answers: Arc<parking_lot::Mutex<Vec<StateAnswer>>>,
    /// What walks leave out (`left_out`), as read at a revision of the
    /// settings.
    /// The rules as the settings and the environment said them when last
    /// made (`left_out`, `privacy`): made again once either changed.
    left_out: parking_lot::Mutex<Option<(Ruled, Arc<crate::walks::LeftOut>)>>,
    private: parking_lot::Mutex<Option<(Ruled, crate::permissions::Privacy)>>,
    providers: RwLock<HashMap<Arc<str>, (Arc<str>, Arc<dyn LocationProvider>)>>,
    /// Shared with every `waker_handle`, so a handle taken before the UI
    /// installs its hook still reaches it.
    waker: Arc<RwLock<Option<Waker>>>,
    /// What the wakes since the UI last took them are for (`take_woken`).
    woken: Arc<parking_lot::Mutex<Woken>>,
    batch_size: usize,
    /// Whether the machine's index services are asked
    /// (`AppConfig::index_services`).
    index_services: bool,
    /// Cancelled on drop: stops every background task started by this app.
    lifetime: CancelToken,
    /// The windows' roots open now (ADR-154), told when the places they
    /// show change.
    roots: Arc<crate::roots::Live>,
    /// What the roots were last told of: the places' revision, the names
    /// the user gave them, and what is said (a language), each of which
    /// changes a root's row.
    roots_seen: parking_lot::Mutex<Option<(u64, u64, u64)>>,
    /// The places on encrypted volumes this run keeps sealed.
    pub(crate) locked: crate::locked::Kept,
}

/// What the rules were made from: the settings' revision and what the
/// login shell said (`environment::generation`).
type Ruled = (u64, u64);

impl App {
    pub fn new(config: AppConfig) -> anyhow::Result<Arc<Self>> {
        let scheduler = if config.stand_ins {
            Scheduler::new(config.workers)
        } else {
            Scheduler::without_stand_ins(config.workers)
        };
        let lifetime = CancelToken::new();
        let settings = match config.settings_path {
            Some(path) => {
                let mut settings = Settings::load(path);
                if let Some(state) = config.state_path {
                    settings = settings.with_state(state);
                }
                if let Some(data) = config.data_path {
                    settings = settings.with_data(data);
                }
                settings
            }
            None => Settings::in_memory(),
        };
        let cache = Cache::open(config.cache_root);
        crate::op::mac_trash::remember_in(cache.namespace("mac-trash"), lifetime.child());
        let fields = Arc::new(crate::fields::Fields::new(cache.namespace("fields")));
        // One gate for every store a plugin publishes in: a disabled
        // plugin's worker publishing late is refused everywhere.
        let registry = Registry::default();
        let gate = registry.gate();
        // Declarations refused too: a plugin turned off declares nothing.
        let settings = settings.gated(Arc::clone(&gate));
        let app = Arc::new_cyclic(|weak| App {
            weak: weak.clone(),
            filter_rollover: parking_lot::Mutex::new(None),
            keys_rollover: parking_lot::Mutex::new(None),
            states_pace: parking_lot::Mutex::new(None),
            field_answers: Arc::default(),
            state_answers: Arc::default(),
            left_out: parking_lot::Mutex::new(None),
            private: parking_lot::Mutex::new(None),
            notifications: parking_lot::Mutex::new(Vec::new()),
            asked_quietly: parking_lot::Mutex::default(),
            closed_tabs: parking_lot::Mutex::default(),
            executor: Executor::new(scheduler.clone()),
            thumbnails: crate::thumbs::Thumbnails::with_lifetime(
                scheduler.clone(),
                lifetime.child(),
            ),
            metadata: Arc::new(crate::metadata::MetadataProviders::gated(Arc::clone(&gate))),
            fields,
            vcs: Arc::new(crate::vcs::StatesProviders::gated(Arc::clone(&gate))),
            hints: Arc::new(crate::hints::Hints::gated(Arc::clone(&gate))),
            names: Arc::new(crate::names::NameIndexes::gated(Arc::clone(&gate))),
            harvest: Arc::new(crate::harvest::Harvest::gated(Arc::clone(&gate))),
            last_input: std::sync::atomic::AtomicU64::new(0),
            started: std::time::Instant::now(),
            notes: Arc::new(crate::notes::NoteStores::default()),
            companions: Arc::new(crate::companions::Companions::gated(Arc::clone(&gate))),
            transfers: Arc::default(),
            tasks: Arc::default(),
            previews: Arc::new(crate::preview::Previews::default()),
            tiles: Arc::new(crate::tiles::Tiles::default()),
            maps: Arc::new(crate::map_points::MapSources::default()),
            proposals: parking_lot::Mutex::new(Vec::new()),
            questions: parking_lot::Mutex::new(Vec::new()),
            answers: parking_lot::Mutex::new(HashMap::new()),
            clashes: parking_lot::Mutex::new(Vec::new()),
            settled: parking_lot::Mutex::new(HashMap::new()),
            secrets: parking_lot::Mutex::new(Vec::new()),
            secret_replies: parking_lot::Mutex::new(HashMap::new()),
            forms: crate::form::Forms::default(),
            front: parking_lot::Mutex::new(Vec::new()),
            shown: (parking_lot::Mutex::new(false), parking_lot::Condvar::new()),
            focused: parking_lot::Mutex::new(None),
            volumes: crate::volumes::Seen::default(),
            letting: parking_lot::Mutex::new((Vec::new(), 0)),
            scheduler,
            commands: CommandRegistry::default(),
            ops: OpRegistry::default(),
            registry,
            plugins: PluginHost::default(),
            settings,
            cache,
            workspace: RwLock::new(Workspace::default()),
            pending: crate::pending::PendingTransfer::gated(Arc::clone(&gate)),
            player: crate::playing::Player::gated(Arc::clone(&gate)),
            tallies: crate::tally::Tallies::gated(gate),
            terminals: crate::terminal::Terminals::default(),
            providers: RwLock::new(HashMap::new()),
            waker: Arc::default(),
            woken: Arc::default(),
            batch_size: config.batch_size,
            index_services: config.index_services,
            lifetime,
            roots: Arc::default(),
            roots_seen: parking_lot::Mutex::new(None),
            locked: crate::locked::Kept::default(),
        });
        app.seal_by_choice();
        app.register_provider("core", Arc::new(PathProvider));
        app.register_provider(
            "core",
            Arc::new(crate::locked::Provider::new(Arc::downgrade(&app))),
        );
        // A folder listed follows what Skwir's own plans move, it or a
        // folder above it, where no watch tells.
        crate::fs::follow_plans_of(&app.executor);
        app.register_provider(
            "core",
            Arc::new(crate::roots::Provider::new(
                Arc::downgrade(&app),
                Arc::clone(&app.roots),
            )),
        );
        // What is beside a file, read with its metadata wherever it is.
        app.metadata.register(
            "core",
            Arc::new(crate::companions::BesideProvider::new(Arc::clone(
                &app.companions,
            ))),
        );
        op::register_builtin(&app.ops);
        {
            let notes = Arc::clone(&app.notes);
            app.ops
                .register_with("core", crate::notes::SetNotes::KIND, move |v| {
                    let edit: crate::notes::SetNotes = serde_json::from_value(v)?;
                    Ok(Box::new(edit.with_stores(Arc::clone(&notes))))
                });
            let notes = Arc::clone(&app.notes);
            app.ops
                .register_with("core", crate::notes::RestoreNotes::KIND, move |v| {
                    let undo: crate::notes::RestoreNotes = serde_json::from_value(v)?;
                    Ok(Box::new(undo.with_stores(Arc::clone(&notes))))
                });
            app.notes.keep_snapshots(app.cache.namespace("notes"));
            app.executor.set_companions(Arc::clone(&app.companions));
            app.executor.set_transfers(Arc::clone(&app.transfers));
            // What plans bring into folders, read as a listing reads its
            // entries: its notes too (ADR-135).
            let metadata = Arc::clone(&app.metadata);
            app.executor.set_reader(Some(Arc::new(move |path: &Path| {
                crate::fs::hydrate_path(path, &metadata)
            })));
            // What a plan's transfers changed beside a mount (a tool's
            // copies onto a server), the folders showing it read again.
            let told = Arc::downgrade(&app);
            app.executor
                .set_changed_beside(Some(Arc::new(move |folders: &[PathBuf]| {
                    if let Some(app) = told.upgrade() {
                        app.refresh_showing(folders);
                    }
                })));
            // What a plan changed may be what a lens's folders lead to.
            let told = Arc::downgrade(&app);
            app.executor.observe(
                "core",
                Arc::new(move |changes: &[crate::op::Change]| {
                    if changes.is_empty() {
                        return;
                    }
                    if let Some(app) = told.upgrade() {
                        let above = crate::workspace::FoldersAbove::of(changes);
                        let asked: Vec<PaneId> = {
                            let mut ws = app.workspace.write();
                            ws.panes_mut()
                                .filter_map(|p| p.ask_again_above(&above).then_some(p.id))
                                .collect()
                        };
                        for pane in asked {
                            (app.pane_waker(pane))();
                        }
                    }
                }),
            );
            // A plan short of room asks the user whether to go on anyway;
            // with no window to ask it, no one is asked, and nothing is copied.
            let asking = Arc::downgrade(&app);
            app.executor.set_room_asker(Some(Arc::new(
                move |title: &crate::words::Words, short: &op::room::Short| match asking.upgrade() {
                    Some(app) if app.can_ask() => {
                        let detail = words!(
                            app_room_detail = "{ $title }: a drive, a network share above all, may say it has less room than it has. Copy anyway, or cancel and make room.",
                            title = title.clone(),
                            note = "The question asked when a drive says it has too little room for an operation: its title first, in lower case (copy 3 items to Docs)."
                        );
                        app.ask_as(Asker::Room, short.said(), detail).1
                    }
                    // Gone, or no window: no one answers, so nothing is
                    // copied.
                    _ => crossbeam_channel::bounded(0).1,
                },
            )));
            // A plan that finds names taken asks the window what becomes
            // of them; with no window to ask it, no one is asked.
            let asking = Arc::downgrade(&app);
            app.executor.set_clash_asker(Some(Arc::new(
                move |title: &crate::words::Words, clashes: &[op::clash::Clash]| {
                    let app = asking.upgrade()?;
                    app.can_ask()
                        .then(|| app.ask_clashes(title.clone(), clashes.to_vec()))
                },
            )));
            // A step that needs what only the user knows (an archive's
            // password) asks the window and waits; with no window to ask it, no
            // one is asked, and the step says so.
            let asking = Arc::downgrade(&app);
            app.executor.set_secret_asker(Some(Arc::new(
                move |title: &Words, accept: &Words, cancel: &crate::CancelToken| {
                    use crossbeam_channel::RecvTimeoutError;
                    let (id, answer) = {
                        let app = asking.upgrade().ok_or(op::Unanswered::NoOne)?;
                        if !app.can_ask() {
                            return Err(op::Unanswered::NoOne);
                        }
                        app.ask_secret(title.clone(), accept.clone())
                    };
                    loop {
                        match answer.recv_timeout(std::time::Duration::from_millis(100)) {
                            Ok(said) => {
                                return said.map(|a| a.text).ok_or(op::Unanswered::Declined);
                            }
                            Err(RecvTimeoutError::Disconnected) => {
                                return Err(op::Unanswered::Declined);
                            }
                            Err(RecvTimeoutError::Timeout) if cancel.is_cancelled() => {
                                if let Some(app) = asking.upgrade() {
                                    app.withdraw_secret(id);
                                }
                                return Err(op::Unanswered::Declined);
                            }
                            Err(RecvTimeoutError::Timeout) => {}
                        }
                    }
                },
            )));
            // What a run that ended mid-copy left is swept as this one
            // starts, out of its way.
            let under_way =
                op::staging::UnderWay::new(app.cache.namespace("staging").folder("under-way"));
            app.executor.set_under_way(under_way.clone());
            app.scheduler.spawn(
                Priority::Background,
                "staging.sweep",
                app.lifetime.child(),
                move || under_way.sweep_left(),
            );
        }
        // Where the home trash's links lead, which telling a trashed item
        // asks: looked up here, never on the window's thread.
        app.scheduler.spawn(
            Priority::Background,
            "trash.home",
            app.lifetime.child(),
            op::records::resolve_home_trash,
        );
        builtin::register(&app);
        crate::notes::commands::register(&app);
        // General's own settings before the tabs': a page shows its
        // settings in the order they are declared.
        crate::settings::register(&app);
        crate::sealed_choice::register(&app);
        crate::orders::register(&app);
        crate::tabs::register(&app);
        crate::keymap::declare(&app.settings, app.weak());
        crate::exclusions::declare(&app.settings);
        if crate::exclusions::holds_changes(&app.settings) {
            let told = Arc::downgrade(&app);
            app.scheduler.spawn(
                Priority::Background,
                "exclusions-problems",
                app.lifetime.child(),
                move || {
                    if let Some(app) = told.upgrade() {
                        crate::exclusions::tell_problems(&app);
                    }
                },
            );
        }
        crate::plugin::register(&app);
        crate::playing::register(&app);
        // What the panes show comes and goes with its volume (ADR-149).
        crate::volumes::follow(&app);
        if let Some(problem) = app.settings.take_problem() {
            app.notify(NotifyLevel::Warning, problem);
        }
        // What changes in the settings file while skwir runs (another
        // window, a hand edit, Home Manager) is taken in as it changes.
        if app.settings.path().is_some() {
            let following = Arc::downgrade(&app);
            app.scheduler.spawn(
                Priority::Background,
                "settings-follow",
                app.lifetime.child(),
                move || {
                    if let Some(app) = following.upgrade() {
                        crate::settings::follow(&app);
                    }
                },
            );
        }
        Ok(app)
    }

    /// Register a place notes are kept (ADR-027) and its settings on the
    /// Tags and notes page: whether it is read, and how it is written.
    pub fn register_notes_store(&self, owner: &str, store: Arc<dyn crate::notes::NotesStore>) {
        use crate::notes::{Kept, Write};
        let (id, title) = (store.id(), store.title());
        let holds = store.holds();
        // First what sets it apart: the line of its table says it.
        let merged = words!(
            app_notes_read_merged =
                "Read, what it keeps is shown merged with the other places' notes.",
            note =
                "In the tooltip of the Read switch of a place notes are kept, after what it holds."
        );
        let read_said = match holds.limits {
            None => (
                words!(
                    app_notes_read_all = "It holds all of a file's notes.",
                    note = "Under the Read switch of a place notes are kept (a file's attributes, a file beside it, its name)."
                ),
                merged,
            ),
            Some(limits) => (
                words!(
                    app_notes_read_limits = "What it cannot hold: { $limits }.",
                    limits = limits,
                    note = "Under the Read switch of a place notes are kept: what it cannot hold that the others can, a phrase the place gives (a comma in a tag)."
                ),
                merged,
            ),
        };
        let read = crate::notes::read_key(id);
        self.settings.declare(
            crate::settings::SettingSpec::toggle(
                &read,
                words!(
                    app_notes_read = "Read",
                    note = "A switch of a place notes are kept: whether Skwir reads the notes kept there."
                ),
                read_said,
                store.default_read(),
            )
            .section_of(format!("notes.{id}"), title.clone())
            .essential(),
        );
        self.notes.declared(owner, read);
        let mut choices: Vec<(&str, Words)> = vec![
            ("off", Write::Off.words()),
            ("update", Write::Update.words()),
        ];
        // A name is written by a rename of its own, where it holds tags
        // already: never started.
        let said = if store.kept() == Kept::Name {
            words!(
                app_notes_write_renames = "Never; or, where a file's name already holds tags, rename the file as an edit changes them.",
                note = "Under the Write choice of the notes kept in a file's name: its choices, Off and Update existing, in order."
            )
        } else if store.kept() == Kept::Beside {
            choices.push(("fallback", Write::Fallback.words()));
            choices.push(("create", Write::Create.words()));
            // What travels with a file to another machine is said where it
            // is chosen (ADR-181, 1).
            words!(
                app_notes_write_when = "Never; only where a file already has notes here; also where its volume keeps no attributes; or beside every file edited, in a file sync tools carry along.",
                note = "Under the Write choice of a place notes are kept in files beside each file (a sidecar): its choices (Off, Update existing, Where attributes are missing, Create), in order."
            )
        } else {
            choices.push(("create", Write::Create.words()));
            words!(
                app_notes_write_attributes =
                    "Never; only where a file already has notes here; or for every file edited.",
                note = "Under the Write choice of a place notes are kept in a file's attributes: its choices (Off, Update existing, Create), in order."
            )
        };
        let default = match store.default_write() {
            Write::Off => "off",
            Write::Update => "update",
            Write::Fallback => "fallback",
            Write::Create => "create",
        };
        let write = crate::notes::write_key(id);
        self.settings.declare(
            crate::settings::SettingSpec::choice_words(
                &write,
                words!(
                    app_notes_write = "Write",
                    note = "A choice of a place notes are kept: when Skwir writes notes there."
                ),
                said,
                default,
                choices,
            )
            .section_of(format!("notes.{id}"), title)
            .essential(),
        );
        self.notes.declared(owner, write);
        self.notes.register(owner, store);
        self.apply_notes_settings();
    }

    /// Keep what the cache keeps of encrypted drives' files as the user
    /// chose, and say it the first time a key is written on one, which may
    /// not be theirs (ADR-172, 3).
    fn seal_by_choice(&self) {
        use crate::sealed::Keeping;
        use crate::settings::ENCRYPTED_PREVIEWS;
        let keeper = self.cache.keeper();
        let weak = self.weak();
        keeper.choose_by(move |id| {
            let Some(app) = weak.upgrade() else {
                // Going: nothing more is written anywhere.
                return Keeping::Memory;
            };
            crate::sealed_choice::chosen(&app, id)
        });
        let weak = self.weak();
        keeper.on_written(move |volume| {
            let (Some(app), Some(point)) = (weak.upgrade(), volume.points.first()) else {
                return;
            };
            let name = point.file_name().unwrap_or(point.as_os_str());
            app.notify_about_setting(
                NotifyLevel::Info,
                words!(
                    app_cache_key_written = "Skwir wrote a small hidden file on { $drive }: the key that protects the previews it keeps of it",
                    drive = crate::words::Folder(name.to_string_lossy().into_owned()),
                    note = "A message the first time Skwir keeps previews of an encrypted drive, with a button opening the setting that chooses otherwise. drive: the drive's name."
                ),
                ENCRYPTED_PREVIEWS,
            );
        });
    }

    /// Bring the stores' policy in line with the Tags and notes page.
    pub fn apply_notes_settings(&self) {
        use crate::notes::{Policy, Write};
        let mut policy = Policy::default();
        for id in self.notes.ids() {
            let default = self.notes.get(id).is_none_or(|s| s.default_read());
            if self
                .settings
                .get::<bool>(&crate::notes::read_key(id))
                .unwrap_or(default)
            {
                policy.read.push(id.to_owned());
            }
            let write = self
                .settings
                .get::<String>(&crate::notes::write_key(id))
                .and_then(|w| serde_json::from_value::<Write>(serde_json::json!(w)).ok());
            if let Some(write) = write {
                policy.write.push((id.to_owned(), write));
            }
        }
        self.notes.choose(Some(policy));
    }

    /// A token that fires when the app is dropped.
    pub fn lifetime(&self) -> &CancelToken {
        &self.lifetime
    }

    /// Whether the machine's index services may be asked (skwird's system
    /// service, a user's engine, ADR-150): never by a headless test's app
    /// (`AppConfig::ephemeral`), which finds what a walk finds whatever the
    /// machine runs, and starts no engine.
    pub fn index_services(&self) -> bool {
        self.index_services
    }

    /// Install the UI wake hook: called (from any thread) whenever listing or
    /// executor events are queued, so the UI can `pump` instead of polling.
    /// The queue, the tasks and the thumbnails wake every window (theirs
    /// mark what they are for, `waker_handle`); a thumbnail asked for one
    /// wakes that one (`Thumbnails::wake_asker_with`).
    pub fn set_waker(&self, waker: Option<Waker>) {
        let any = waker.is_some();
        *self.waker.write() = waker;
        let marked = any.then(|| self.waker_handle());
        self.executor.set_waker(marked.clone());
        self.thumbnails.set_waker(marked.clone());
        self.tasks.set_waker(marked);
    }

    /// A callable wake hook for background work that outlives the borrow of
    /// `App`. It calls the hook installed when it is called, not when it was
    /// taken: plugins take theirs at registration, before the UI installs
    /// one (a no-op while none is). What it wakes is for every window.
    pub fn waker_handle(&self) -> Waker {
        self.marking_waker(|woken| woken.all = true)
    }

    /// A wake hook for what one window shows alone (its preview, its
    /// player, its terminal): it draws, the others do not (ADR-122).
    pub fn window_waker(&self, window: WindowId) -> Waker {
        self.marking_waker(move |woken| {
            woken.windows.insert(window);
        })
    }

    /// A wake hook for what one pane shows (its listing): the window it is
    /// in when the wake is taken draws, wherever its tab went since.
    pub fn pane_waker(&self, pane: PaneId) -> Waker {
        self.marking_waker(move |woken| {
            woken.panes.insert(pane);
        })
    }

    /// A wake hook that marks what it is for, then calls the hook installed
    /// then.
    fn marking_waker(&self, mark: impl Fn(&mut Woken) + Send + Sync + 'static) -> Waker {
        let (waker, woken) = (Arc::clone(&self.waker), Arc::clone(&self.woken));
        Arc::new(move || {
            mark(&mut woken.lock());
            let hook = waker.read().clone();
            if let Some(hook) = hook {
                hook();
            }
        })
    }

    /// Invoke the wake hook, if any, with no lock held (as
    /// [`Self::waker_handle`]): a hook may set the waker or wake again.
    /// What it wakes is for every window.
    pub fn wake(&self) {
        self.woken.lock().all = true;
        let hook = self.waker.read().clone();
        if let Some(hook) = hook {
            hook();
        }
    }

    /// What the wakes since the last call were for, and from now nothing:
    /// the UI draws the windows they concern (ADR-122).
    pub fn take_woken(&self) -> Woken {
        std::mem::take(&mut *self.woken.lock())
    }

    // ------------------------------------------------------------ providers

    pub fn register_provider(&self, owner: &str, provider: Arc<dyn LocationProvider>) {
        self.providers
            .write()
            .insert(provider.scheme().into(), (owner.into(), provider));
    }

    pub fn provider(&self, scheme: &str) -> Option<Arc<dyn LocationProvider>> {
        self.providers
            .read()
            .get(scheme)
            .map(|(_, p)| Arc::clone(p))
    }

    /// The schemes a provider opens, the plain paths' among them, sorted.
    pub fn schemes(&self) -> Vec<Arc<str>> {
        let mut schemes: Vec<Arc<str>> = self.providers.read().keys().cloned().collect();
        schemes.sort();
        schemes
    }

    /// Withdraw everything a plugin contributed.
    pub fn unregister_owner(&self, owner: &str) {
        // What it asked and no window took yet goes unasked.
        {
            let mut queued = self.notifications.lock();
            queued.retain(|(_, n)| n.owner.as_deref() != Some(owner));
            let mut asked = self.asked_quietly.lock();
            asked.standing.remove(owner);
            asked.counted.remove(owner);
        }
        self.commands.unregister_owner(owner);
        crate::words::withdraw(owner);
        self.ops.unregister_owner(owner);
        self.executor.remove_observers(owner);
        self.thumbnails.unregister_owner(owner);
        self.metadata.unregister_owner(owner);
        self.fields.unregister_owner(owner);
        self.vcs.unregister_owner(owner);
        self.hints.unregister_owner(owner);
        self.names.unregister_owner(owner);
        self.harvest.unregister_owner(owner);
        self.notes.unregister_owner(owner);
        for key in self.notes.take_declared(owner) {
            self.settings.undeclare(&key);
        }
        self.companions.unregister_owner(owner);
        self.transfers.unregister_owner(owner);
        self.previews.unregister_owner(owner);
        self.pending.unregister_owner(owner);
        self.player.unregister_owner(owner);
        self.tallies.unregister_owner(owner);
        self.terminals.unregister_owner(owner);
        self.tiles.unregister_owner(owner);
        self.maps.unregister_owner(owner);
        let views = || -> crate::hashing::Set<Arc<str>> {
            self.registry
                .views
                .all()
                .into_iter()
                .map(|view| view.id)
                .collect()
        };
        let views_before = views();
        self.registry.remove_owner(owner);
        let views_now = views();
        self.let_go_of_lent_by(&views_before, &views_now);
        let withdrawn: Vec<Arc<str>> = {
            let mut providers = self.providers.write();
            let withdrawn = providers
                .iter()
                .filter(|(_, (o, _))| &**o == owner)
                .map(|(scheme, _)| Arc::clone(scheme))
                .collect();
            providers.retain(|_, (o, _)| &**o != owner);
            withdrawn
        };
        if !withdrawn.is_empty() {
            self.let_go_of_schemes(&withdrawn);
        }
        for spec in self.settings.schema() {
            if spec.owner() == owner {
                self.settings.undeclare(&spec.key);
            }
        }
    }

    /// Panes let go of what a view withdrawn (in `before`, not in `now`)
    /// lent them (`Pane::lend`, ADR-116): its plugin turned off, it draws
    /// it no more.
    fn let_go_of_lent_by(
        &self,
        before: &crate::hashing::Set<Arc<str>>,
        now: &crate::hashing::Set<Arc<str>>,
    ) {
        let gone: Vec<&Arc<str>> = before.iter().filter(|id| !now.contains(*id)).collect();
        if gone.is_empty() {
            return;
        }
        let mut ws = self.workspace.write();
        for p in ws.panes_mut() {
            for view in &gone {
                p.let_go_of_lent(view);
            }
        }
    }

    /// Read every pane's filter again with the filter reader there is now
    /// (`Registry::filter_readers`), its text kept: a plugin that reads
    /// filters turned off leaves nothing of its reading in a pane, its
    /// lens gone (ADR-107) and names filtered instead, and turned on reads
    /// them (`PluginHost`).
    pub(crate) fn read_filters_again(&self) {
        let filters: Vec<(PaneId, Option<Arc<str>>)> = self
            .workspace
            .read()
            .panes()
            .iter()
            .filter(|p| p.filter().is_some() || p.lens().is_some())
            .map(|p| (p.id, p.filter().map(Arc::from)))
            .collect();
        if filters.is_empty() {
            self.roll_filters_over();
            return;
        }
        // Read before the workspace's lock: the reader is a plugin's.
        let reader = self.registry.filter_readers.all().into_iter().next();
        let read: Vec<ReadAgain> = filters
            .into_iter()
            .map(|(pane, text)| {
                let read = text
                    .as_deref()
                    .zip(reader.as_ref())
                    .and_then(|(text, reader)| (reader.read)(text));
                (pane, text, read)
            })
            .collect();
        let mut ws = self.workspace.write();
        for (pane, text, read) in read {
            if let Some(p) = ws.pane_mut(pane)
                && p.filter() == text.as_deref()
                && (text.is_some() || reader.is_none())
            {
                p.read_filter_again(read);
            }
        }
        drop(ws);
        self.roll_filters_over();
        self.wake();
    }

    /// Read the panes' filters again when the first of them reads
    /// otherwise (`ReadFilter::next_change`: `modified:today` at midnight,
    /// in a folder kept open as in one the lens is carried to): one waiter,
    /// for the earliest change any pane's filter says, set again whenever a
    /// filter is set and after each reading, and gone with the app. A
    /// search holds its own (the query plugin lists it again).
    fn roll_filters_over(&self) {
        let when = self
            .workspace
            .read()
            .panes()
            .iter()
            .filter_map(|p| p.read_filter().and_then(|r| r.next_change))
            .min();
        self.wait_until(
            |app| &app.filter_rollover,
            when,
            "skwir-filter-rollover",
            App::read_filters_again,
        );
    }

    /// Make the panes' sort keys again with the sorter there is now
    /// (`Registry::sorters`, ADR-130), `pane`'s alone when given: for a pane
    /// whose sort needs keys (`SortSpec::needs_keys`), what the sorter makes
    /// for its criteria; for one that needs none, none. A sorter turned off
    /// leaves nothing of its keys in a pane, whose groups go and whose sort
    /// by a criterion only it read is by name; turned on, it makes them
    /// (`PluginHost`). Every listing the pane shows is sorted anew with
    /// them, on a worker (ADR-121).
    /// Remember `view` as the one the place `pane` shows is shown in
    /// (ADR-132), where that place remembers its order: the shell asks it
    /// when a view a folder may remember is chosen there. Whether that
    /// changed what it remembers.
    pub fn remember_view(&self, pane: PaneId, view: &str) -> bool {
        if !self.remembered_view(view) {
            return false;
        }
        let changed = {
            let mut ws = self.workspace.write();
            let Some(at) = ws
                .pane(pane)
                .filter(|p| p.keeps_order())
                .and_then(|p| p.location().cloned())
            else {
                return false;
            };
            ws.remember_view(pane, &at, Some(view.into()))
        };
        if changed {
            crate::orders::save(self);
        }
        changed
    }

    /// Whether `view` is one a folder may remember (`ViewSpec::remembered`).
    pub fn remembered_view(&self, view: &str) -> bool {
        self.registry
            .views
            .find(|spec| &*spec.id == view)
            .is_some_and(|spec| spec.remembered)
    }

    pub(crate) fn make_keys_again(&self, pane: Option<PaneId>) {
        if self.make_keys(|p, _| pane.is_none_or(|id| p.id == id)) {
            self.wake();
        }
    }

    /// Make the keys of the panes whose keys are not those their sort wants
    /// (`Pane::keys_wanted`): a sort or a group changed by any path, a tab
    /// opened with another's sort, a sorter turned on or off, the words
    /// their headings are said in changed (ADR-139). Asked by every pump,
    /// before the listings' jobs, so an order asked anew is made with them.
    fn make_wanted_keys(&self) {
        self.make_keys(crate::workspace::Pane::keys_wanted);
    }

    /// Make the keys of the panes `which` picks: whether it picked any.
    fn make_keys(
        &self,
        which: impl Fn(&crate::workspace::Pane, crate::workspace::KeysMadeAt) -> bool,
    ) -> bool {
        // Each pane's, and those of the columns beside it whose order is
        // not the pane's (ADR-132): theirs as they want them, every one
        // with the pane's where the pane's are made again.
        type Asked = (PaneId, Option<Location>, Option<crate::workspace::KeysFor>);
        let revision = (self.registry.sorters.revision(), crate::words::revision());
        let asked: Vec<Asked> = self
            .workspace
            .read()
            .panes()
            .iter()
            .flat_map(|p| {
                let again = which(p, revision);
                let own = again.then(|| (p.id, None, p.keys_wanted_for(revision)));
                let id = p.id;
                own.into_iter().chain(
                    p.column_keys_wanted(revision, again)
                        .into_iter()
                        .map(move |(at, made_for)| (id, Some(at), Some(made_for))),
                )
            })
            .collect();
        // Nothing made, nothing to wait for anew: the pump asks this of
        // every pane each time, and leaves the waiter alone.
        if asked.is_empty() {
            return false;
        }
        // Made before the workspace's lock: the sorter is a plugin's.
        let sorter = self.registry.sorters.all().into_iter().next();
        let made: Vec<_> = asked
            .into_iter()
            .map(|(id, at, made_for)| {
                let keys = made_for
                    .zip(sorter.as_ref())
                    .and_then(|((sort, group, _), sorter)| (sorter.keys)(sort, group));
                (id, at, made_for, keys)
            })
            .collect();
        let mut ws = self.workspace.write();
        for (id, at, made_for, keys) in made {
            let Some(p) = ws.pane_mut(id) else { continue };
            match (at, made_for) {
                (Some(at), Some(made_for)) => p.set_column_keys(&at, keys, made_for),
                (None, _) if p.keys_wanted_for(revision) == made_for => {
                    p.set_keys(keys, made_for);
                }
                _ => {}
            }
        }
        drop(ws);
        self.roll_keys_over();
        true
    }

    /// Make the panes' keys again when the first of them answers otherwise
    /// (`Keys::next_change`: the date groups at midnight): one waiter, as
    /// for the filters.
    fn roll_keys_over(&self) {
        let when = self
            .workspace
            .read()
            .panes()
            .iter()
            .filter_map(crate::workspace::Pane::keys_next_change)
            .min();
        self.wait_until(
            |app| &app.keys_rollover,
            when,
            "skwir-keys-rollover",
            |app| app.make_keys_again(None),
        );
    }

    /// Call `then` once `when` has come: one waiter per `slot`, for the
    /// earliest time asked, set again whenever it is asked and gone with
    /// the app; none when `when` is.
    fn wait_until(
        &self,
        slot: fn(&App) -> &parking_lot::Mutex<Option<(std::time::SystemTime, CancelToken)>>,
        when: Option<std::time::SystemTime>,
        name: &str,
        then: fn(&App),
    ) {
        /// How often the waiter looks at the clock: one set forward or back
        /// meanwhile moves the change.
        const CHECK: std::time::Duration = std::time::Duration::from_secs(600);
        let mut waiting = slot(self).lock();
        if waiting.as_ref().map(|(at, _)| *at) == when {
            return;
        }
        if let Some((_, cancel)) = waiting.take() {
            cancel.cancel();
        }
        let Some(when) = when else {
            return;
        };
        let cancel = self.lifetime.child();
        *waiting = Some((when, cancel.clone()));
        drop(waiting);
        let app = self.weak.clone();
        let spawned = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let signal = cancel.subscribe();
                while let Ok(left) = when.duration_since(std::time::SystemTime::now()) {
                    match signal.receiver().recv_timeout(left.min(CHECK)) {
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                        _ => return,
                    }
                }
                if let Some(app) = app.upgrade()
                    && !cancel.is_cancelled()
                {
                    slot(&app).lock().take();
                    then(&app);
                }
            });
        if let Err(error) = spawned {
            tracing::warn!("{name}: {error}");
        }
    }

    /// Let go of what panes show and keep of `schemes`, which nothing opens
    /// any more (their plugin turned off): a pane showing one goes home, as
    /// one whose volume went does, and what one keeps beside it or opened in
    /// place of one closes, the plugin's work with it. A dormant pane keeps
    /// its history: shown again, it says why it cannot be opened.
    fn let_go_of_schemes(&self, schemes: &[Arc<str>]) {
        let gone = |location: &Location| schemes.iter().any(|s| **s == *location.scheme);
        let showing: Vec<PaneId> = self
            .workspace
            .read()
            .panes()
            .iter()
            .filter(|p| p.location().is_some_and(gone))
            .map(|p| p.id)
            .collect();
        let home = Location::from_path(
            crate::os_path::home().unwrap_or_else(|| PathBuf::from(std::path::MAIN_SEPARATOR_STR)),
        );
        for pane in showing {
            if let Err(error) = self.navigate(pane, &home) {
                tracing::warn!("cannot leave a location no plugin opens: {error:#}");
            }
        }
        for p in self.workspace.write().panes_mut() {
            p.release_where(gone);
        }
        self.wake();
    }

    // ------------------------------------------------------------ locations

    /// The folders opening `location` reads under: a folder itself, else
    /// what its provider says (`LocationProvider::folders_read`).
    pub fn folders_read(&self, location: &Location) -> Vec<PathBuf> {
        match location.path() {
            Some(path) => vec![path],
            None => self
                .provider(&location.scheme)
                .map(|provider| provider.folders_read(location))
                .unwrap_or_default(),
        }
    }

    /// An agent's call running on this thread (`permissions::as_agent`)
    /// opens no location whose folders are private or would reach another
    /// machine, as they resolve: a relative path read in the pane's folder,
    /// `path:` text, a search's `in:` (ADR-044). Anyone else's opens.
    fn agent_may_open(&self, location: &Location) -> anyhow::Result<()> {
        let Some(privacy) = crate::permissions::agent_call() else {
            return Ok(());
        };
        let mut check = privacy.checker();
        self.folders_read(location)
            .iter()
            .try_for_each(|folder| check.admits(folder))
    }

    /// Open a location without attaching it to a pane.
    pub fn open_location(&self, location: &Location) -> anyhow::Result<Arc<dyn OpenLocation>> {
        self.agent_may_open(location)?;
        self.open_admitted(location)
    }

    /// `open_location`, what an agent's call may open checked already.
    fn open_admitted(&self, location: &Location) -> anyhow::Result<Arc<dyn OpenLocation>> {
        self.open_waking(location, self.waker_handle())
    }

    /// `location` opened for `pane`, what an agent's call may open checked:
    /// what it sends wakes the pane's window alone (ADR-122).
    fn open_for(&self, pane: PaneId, location: &Location) -> anyhow::Result<Arc<dyn OpenLocation>> {
        self.agent_may_open(location)?;
        let (reads, folders_only) = self
            .workspace
            .read()
            .pane(pane)
            .map(|p| (p.sort.needs(), p.is_folders()))
            .unwrap_or_default();
        self.open_waking_with(location, self.pane_waker(pane), false, reads, folders_only)
    }

    /// `location` opened, what it sends waking with `waker`.
    fn open_waking(
        &self,
        location: &Location,
        waker: Waker,
    ) -> anyhow::Result<Arc<dyn OpenLocation>> {
        self.open_waking_with(
            location,
            waker,
            false,
            crate::location::Needs::Nothing,
            false,
        )
    }

    /// `location` opened for a pane showing hidden files or not, whose
    /// order reads so much of its entries (`OpenContext::reads`), listing
    /// folders alone or not (`OpenContext::folders_only`).
    fn open_waking_with(
        &self,
        location: &Location,
        waker: Waker,
        hidden_shown: bool,
        reads: crate::location::Needs,
        folders_only: bool,
    ) -> anyhow::Result<Arc<dyn OpenLocation>> {
        let provider = self
            .provider(&location.scheme)
            .ok_or_else(|| {
                words!(
                    app_no_provider = "no provider for scheme `{ $scheme }`",
                    scheme = &*location.scheme,
                    note = "An error: nothing Skwir has opens the address's scheme (sftp, tag…), which is as written."
                )
            })?;
        provider.open(
            location,
            OpenContext {
                scheduler: self.scheduler.clone(),
                cancel: self.lifetime.child(),
                batch_size: self.batch_size,
                waker: Some(waker),
                metadata: Arc::clone(&self.metadata),
                fields: Arc::clone(&self.fields),
                hints: Arc::clone(&self.hints),
                names: Arc::clone(&self.names),
                companions: Arc::clone(&self.companions),
                hidden_shown,
                reads,
                folders_only,
            },
        )
    }

    /// `location` as a trail of places (`LocationProvider::trail`),
    /// answered from its text. A location that is no folder reads as one
    /// place, named as its tab is (`location_title`), when its provider
    /// gives no trail: the address draws it as a place, never as text.
    pub fn trail(&self, location: &Location) -> Option<crate::location::Trail> {
        if location.is_path() {
            return None;
        }
        let provider = self.provider(&location.scheme)?;
        provider.trail(location).or_else(|| {
            Some(crate::location::Trail {
                crumbs: vec![crate::location::Crumb::new(
                    self.location_title(location),
                    location.clone(),
                )],
                ..crate::location::Trail::default()
            })
        })
    }

    /// The bundled glyph that stands for `location`
    /// (`LocationProvider::icon`): `None` for a folder, and for a location
    /// whose provider names none.
    pub fn location_icon(&self, location: &Location) -> Option<&'static str> {
        self.provider(&location.scheme)?.icon(location)
    }

    /// A listing for `location`, opened now (ADR-120): a folder is filled
    /// and sorted on a worker and appears whole; what streams (a search's
    /// results, what is gathered from several sources) shows as it comes.
    fn new_listing(&self, location: &Location) -> crate::Listing {
        let mut listing = crate::Listing::with_companions(Arc::clone(&self.companions));
        if self
            .provider(&location.scheme)
            .is_some_and(|provider| provider.shows_hidden(location))
        {
            listing = listing.showing_hidden();
        }
        if self.streams(location) {
            listing
        } else {
            listing.filled_elsewhere()
        }
    }

    /// Whether what `location` lists is shown as it comes
    /// (`LocationProvider::streams`).
    pub fn streams(&self, location: &Location) -> bool {
        self.provider(&location.scheme)
            .is_some_and(|provider| provider.streams(location))
    }

    /// Whether `location` is a search (`LocationProvider::searches`).
    pub fn is_search(&self, location: &Location) -> bool {
        self.provider(&location.scheme)
            .is_some_and(|provider| provider.searches(location))
    }

    /// Whether words typed in the address field can search in `location`,
    /// as their scope (`LocationProvider::searchable`): `false` for a
    /// scheme no provider opens.
    pub fn searchable(&self, location: &Location) -> bool {
        self.provider(&location.scheme)
            .is_some_and(|provider| provider.searchable(location))
    }

    /// How a window answering another program's Open or Save dialog takes
    /// `name` run with `args` (ADR-144, 1; [`InDialogs`]): as the command
    /// says where it is registered, else as its topic and effect say
    /// (`CommandSpec::in_dialogs_by_default`), and only where what it leads
    /// to is offered there too (`Declared::leads_to`: a picker is about
    /// what its choices do). The one answer every way to run a command in
    /// that window asks (`Shell::in_window`); `InDialogs::Not` for a command
    /// not registered.
    pub fn in_dialogs(&self, name: &str, args: &serde_json::Value) -> InDialogs {
        // A picker of prompts of pickers is as deep as anything goes.
        self.offered_within(Apart::Dialog, name, args, 4)
    }

    /// How a viewer's window takes `name` run with `args` (ADR-151, 5;
    /// [`InDialogs`]): as the command says where it is registered
    /// (`Declared::in_viewer`, `not_in_viewer`), else as its topic and
    /// effect say (`CommandSpec::in_viewer_by_default`: what shows the file
    /// and plays in it, the window's own parts, never what changes files),
    /// and only where what it leads to is offered there too
    /// (`Declared::leads_to`: an item of the preview's menu is what it
    /// runs). The one answer every way to run a command in that window
    /// asks (`Shell::in_window`); `InDialogs::Not` for a command not
    /// registered. It views.
    pub fn in_viewer(&self, name: &str, args: &serde_json::Value) -> InDialogs {
        self.offered_within(Apart::Viewer, name, args, 4)
    }

    fn offered_within(
        &self,
        apart: Apart,
        name: &str,
        args: &serde_json::Value,
        depth: usize,
    ) -> InDialogs {
        // Copied out: a rule may read the app's other registries (a view's
        // role), never under the commands' lock.
        let Some(terms) = self.commands.offer_terms(name) else {
            return InDialogs::Not;
        };
        let leads = terms.leads_to.is_none_or(|leads_to| {
            depth > 0
                && leads_to(args).iter().all(|then| {
                    self.offered_within(apart, &then.name, &then.args, depth - 1)
                        .offered()
                })
        });
        if !leads {
            return InDialogs::Not;
        }
        let said = match apart {
            Apart::Dialog => match terms.said {
                Some(DialogRule::By(rule)) => rule(self, args),
                Some(DialogRule::Offered) => InDialogs::Offered,
                None if terms.by_default => InDialogs::Offered,
                Some(DialogRule::Not) | None => InDialogs::Not,
            },
            Apart::Viewer => match terms.viewer_said {
                Some(true) => InDialogs::Offered,
                None if terms.viewer_by_default => InDialogs::Offered,
                Some(false) | None => InDialogs::Not,
            },
        };
        if said == InDialogs::Not && terms.asked {
            InDialogs::Asked
        } else {
            said
        }
    }

    /// The places a window offers (ADR-144, 3): every place, but in one
    /// answering another program's dialog (`chooses`), none whose files are
    /// not files to give (the Trash: `gives_files`), wherever it would be
    /// offered. The one answer the sidebar, its headings' menus and the
    /// address field's places ask.
    pub fn places_offered(&self, chooses: bool) -> Vec<crate::registry::Place> {
        let places = self.registry.places.all();
        if !chooses {
            return places;
        }
        places
            .into_iter()
            .filter(|place| self.offers_location(chooses, &place.location))
            .collect()
    }

    /// Whether a window offers going to `location` (ADR-144, 3): every
    /// window, but one answering another program's dialog (`chooses`)
    /// none whose files are not to give (`gives_files`). What
    /// `places_offered` asks of each place, and the address field of a
    /// place's address it offers (`trash:` for "tras").
    pub fn offers_location(&self, chooses: bool, location: &Location) -> bool {
        !chooses || self.gives_files(location)
    }

    /// The pane of another program's dialog's window whose action runs on
    /// this thread (`asking_pane`): its Undo, Redo and Retry take back what
    /// that window did alone (ADR-144, 1), never what the user did in a
    /// window of their own. `None` elsewhere.
    pub fn dialog_asking(&self) -> Option<PaneId> {
        asking_pane().filter(|pane| self.chooses_in(*pane))
    }

    /// Whether the window `pane` is in answers another program's dialog
    /// (`Workspace::is_dialogs`): not for a pane in no window.
    pub fn chooses_in(&self, pane: PaneId) -> bool {
        self.workspace.read().is_dialogs(pane)
    }

    /// Whether what `location` lists may be handed to another program as
    /// the files a person chose (`LocationProvider::gives_files`, ADR-144):
    /// true but where its provider says not.
    pub fn gives_files(&self, location: &Location) -> bool {
        self.provider(&location.scheme)
            .is_none_or(|provider| provider.gives_files(location))
    }

    /// Whether `location` lists the files used lately
    /// (`LocationProvider::lists_recent`, ADR-144, 7).
    pub fn lists_recent(&self, location: &Location) -> bool {
        self.provider(&location.scheme)
            .is_some_and(|provider| provider.lists_recent(location))
    }

    /// How deep words look in `location`, a place that is no folder
    /// (`LocationProvider::depths`, ADR-108): `None` for a folder.
    pub fn depths(&self, location: &Location) -> Option<crate::location::Depths> {
        self.provider(&location.scheme)?.depths(location)
    }

    /// What a pane showing `location` says when it lists nothing
    /// (`LocationProvider::empty_state`).
    pub fn empty_state(&self, location: &Location) -> Option<crate::location::EmptyState> {
        self.provider(&location.scheme)?.empty_state(location)
    }

    /// The tags every entry `location` lists has because it lists them
    /// (`LocationProvider::tags_shown`).
    pub fn tags_shown(&self, location: &Location) -> Vec<String> {
        self.provider(&location.scheme)
            .map(|provider| provider.tags_shown(location))
            .unwrap_or_default()
    }

    /// Where Up goes from `location`: a folder's parent, else the place
    /// before it in its trail. `None` at the top.
    pub fn parent(&self, location: &Location) -> Option<Location> {
        match location.path() {
            Some(path) => path.parent().map(Location::from_path),
            None => self.trail(location)?.parent(),
        }
    }

    /// What `location` is called among the entries of its `parent`: a
    /// folder's name, or a place's entry name in the place before it in
    /// its trail (`Crumb::name`, as the columns view marks the way down).
    /// `None` when its parent is no place it is listed in (the folder a
    /// tag's trail starts from, the place a search looks in).
    pub fn name_in_parent(&self, location: &Location) -> Option<std::ffi::OsString> {
        if let Some(path) = location.path() {
            return path.file_name().map(ToOwned::to_owned);
        }
        let trail = self.trail(location)?;
        let [.., _, last] = trail.crumbs.as_slice() else {
            return None;
        };
        last.name.clone().map(Into::into)
    }

    /// The entry of `above` that the way down to `location` goes
    /// through: the folder left, going up from `location` to a folder or
    /// a place above it (its child on the path, or what the next place in
    /// its trail is called there, `name_in_parent`). `None` when `above` is
    /// not above `location`, or the way down is no entry of it (a search
    /// goes up to the folder it looks in). Read from the locations' text.
    pub fn way_down(&self, above: &Location, location: &Location) -> Option<std::ffi::OsString> {
        // A trail ends at a folder, a folder at its root: deeper than any
        // path can be, it is a provider's trail going round.
        const DEEPEST: usize = 4096;
        let above_path = above.path();
        let mut at = location.clone();
        for _ in 0..DEEPEST {
            if let (Some(above), Some(path)) = (&above_path, at.path()) {
                let below = path.strip_prefix(above).ok()?;
                return match below.components().next()? {
                    std::path::Component::Normal(name) => Some(name.to_owned()),
                    _ => None,
                };
            }
            let parent = self.parent(&at)?;
            if parent.same_place(above) {
                return self.name_in_parent(&at);
            }
            at = parent;
        }
        None
    }

    /// Going to `to` in `pane`, which showed `from`: when `to` is above
    /// it (Up, a trail's place, the sidebar's, the columns view's), the
    /// way back down is selected once listed, as every file manager does
    /// (Nautilus and Dolphin whatever led there). Quietly: only where it is
    /// shown (`Pane::reveal_way_down`), never a hidden folder turning
    /// hidden files on; its group opened where it is folded (ADR-131, 2),
    /// so the columns view keeps the column of the folder left.
    fn select_way_down(&self, pane: PaneId, from: Option<&Location>, to: &Location) {
        let Some(name) = from.and_then(|from| self.way_down(to, from)) else {
            return;
        };
        if let Some(p) = self.workspace.write().pane_mut(pane) {
            p.reveal_way_down(name);
        }
        self.wake();
    }

    /// Select the entry of `pane` called `name` as soon as its listing has
    /// it (`Pane::reveal`): right after navigating there.
    pub fn reveal(&self, pane: PaneId, name: std::ffi::OsString) {
        if let Some(p) = self.workspace.write().pane_mut(pane) {
            p.reveal(name);
        }
        self.wake();
    }

    /// Select the entries of `pane` called `names` as soon as its listing
    /// has them all, or those it has once complete (`Pane::reveal_names`):
    /// right after navigating there.
    pub fn reveal_names(&self, pane: PaneId, names: Vec<std::ffi::OsString>) {
        if names.is_empty() {
            return;
        }
        if let Some(p) = self.workspace.write().pane_mut(pane) {
            p.reveal_names(names);
        }
        self.wake();
    }

    /// What gestures mean in `location` (`LocationProvider::verbs`): a
    /// folder's meanings when its provider says nothing.
    pub fn verbs(&self, location: &Location) -> crate::location::Verbs {
        self.provider(&location.scheme)
            .map(|provider| provider.verbs(location))
            .unwrap_or_default()
    }

    /// What opening entries of `pane` runs where that is not showing where
    /// they lead (`Verbs::open`), as its location says; none where they open
    /// as anywhere.
    pub fn opens_with(&self, pane: PaneId) -> Option<Invocation> {
        let shown = self.pane_location(pane)?;
        self.verbs(&shown).open
    }

    /// What `location`'s entries are sorted by, in its own words
    /// (`LocationProvider::criteria`).
    pub fn criteria(&self, location: &Location) -> Option<Vec<crate::location::Criterion>> {
        self.provider(&location.scheme)?.criteria(location)
    }

    /// What is inside `location`, for the trail's menus: a folder's
    /// folders (hidden ones with `hidden`), after the places the
    /// providers keep of it (`LocationProvider::places_of`: its tags, as
    /// the trail shown has them when it goes on into them, `along`), else
    /// the places its provider says. One answer for both,
    /// so the menus list them one way. Reads: on a worker.
    ///
    /// # Errors
    /// When a folder cannot be read.
    pub fn places_in(
        &self,
        location: &Location,
        along: Option<&Location>,
        hidden: bool,
    ) -> std::io::Result<Vec<crate::location::Crumb>> {
        if let Some(dir) = location.path() {
            let folders = crate::fs::subfolders(&dir, hidden)?;
            // Asked with the lock let go, in the order of their schemes.
            let mut providers: Vec<(Arc<str>, Arc<dyn LocationProvider>)> = self
                .providers
                .read()
                .iter()
                .map(|(scheme, (_, p))| (Arc::clone(scheme), Arc::clone(p)))
                .collect();
            providers.sort_by(|a, b| a.0.cmp(&b.0));
            let mut places: Vec<crate::location::Crumb> = providers
                .iter()
                .flat_map(|(_, provider)| provider.places_of(&dir, along))
                .collect();
            places.extend(folders.into_iter().map(|dir| {
                let name = dir
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                crate::location::Crumb::entry(name, Location::from_path(dir))
            }));
            return Ok(places);
        }
        Ok(self
            .provider(&location.scheme)
            .map(|provider| provider.places(location))
            .unwrap_or_default())
    }

    /// Open a location in a pane, replacing what it showed, the pane's lens
    /// brought in (ADR-107). Returns immediately; entries arrive through
    /// `pump`.
    pub fn navigate(&self, pane: PaneId, location: &Location) -> anyhow::Result<()> {
        let location = &self.reached_in(pane, location)?;
        let left = self.cursor_of(pane);
        let from = self.pane_location(pane);
        self.show(pane, location, |p, shown| p.go_on(shown.clone(), left))?;
        self.select_way_down(pane, from.as_ref(), location);
        Ok(())
    }

    /// Show `location` in `pane` as its own terms say its lens, the pane's
    /// not brought in (ADR-107): a search whose text says the whole lens
    /// (typed in the address field, a pill's choice), anything else with
    /// none (the folder a search's last term taken off leaves). In place
    /// of the step shown with `in_place`, as `navigate_in_place`. A
    /// location the pane shows already is left as it is (ADR-098).
    pub fn navigate_as_is(
        &self,
        pane: PaneId,
        location: &Location,
        in_place: bool,
    ) -> anyhow::Result<()> {
        let location = &self.reached_in(pane, location)?;
        if self.shows_as(pane, location, Lensing::AsIs) {
            return Ok(());
        }
        let as_is = Opening::lensing(Lensing::AsIs);
        if in_place {
            return self.open_in(pane, location, as_is, |p, shown| {
                p.replace_here(shown.clone());
            });
        }
        let left = self.cursor_of(pane);
        let from = self.pane_location(pane);
        self.open_in(pane, location, as_is, |p, shown| {
            p.go_on(shown.clone(), left);
        })?;
        self.select_way_down(pane, from.as_ref(), location);
        Ok(())
    }

    /// Show `location` in `pane` in place of the step it shows, with no
    /// step of its own: Back goes where the step before led (a search
    /// shown as its words are typed, ADR-098). A location the pane shows
    /// already, as it would show it, is left as it is.
    pub fn navigate_in_place(&self, pane: PaneId, location: &Location) -> anyhow::Result<()> {
        let location = &self.reached_in(pane, location)?;
        if self.shows(pane, location) {
            return Ok(());
        }
        self.show(pane, location, |p, shown| p.replace_here(shown.clone()))
    }

    /// Work asked now of `pane` that will show a location there once it
    /// is ready, the newest asked alone (`Pane::going`): resolved when the
    /// work starts, for `navigate_going`. `None` where the pane is gone.
    pub fn going_in(&self, pane: PaneId) -> Option<CancelToken> {
        self.workspace.write().pane_mut(pane).map(Pane::going)
    }

    /// As `navigate`, in place of the step shown with `in_place` (as
    /// `navigate_in_place`), for work that was asked earlier (`going_in`):
    /// only while `going` stands, asked where the pane's location changes,
    /// so whatever the pane was asked since wins. Whether it showed it: a
    /// pane closed since shows nothing, which is no error.
    pub fn navigate_going(
        &self,
        pane: PaneId,
        location: &Location,
        in_place: bool,
        going: &CancelToken,
    ) -> anyhow::Result<bool> {
        if going.is_cancelled() {
            return Ok(false);
        }
        // A pane that waited for this volume shows its place in it.
        let waited = self.waited_for(self.pane_location(pane), location);
        let in_place = in_place || waited.is_some();
        let location = waited.as_ref().unwrap_or(location);
        let location = &self.reached_in(pane, location)?;
        let opening = Opening {
            going: Some(going),
            ..Opening::default()
        };
        let (left, from) = (self.cursor_of(pane), self.pane_location(pane));
        let mut shown = false;
        self.open_in(pane, location, opening, |p, here| {
            shown = true;
            if in_place {
                p.replace_here(here.clone());
            } else {
                p.go_on(here.clone(), left);
            }
        })?;
        if shown && !in_place {
            self.select_way_down(pane, from.as_ref(), location);
        }
        Ok(shown)
    }

    /// Whether `pane` shows `location` already, as it would show it with
    /// its lens brought in (ADR-107): what a search asked again is
    /// compared with, so one shown is left as it is.
    pub fn shows(&self, pane: PaneId, location: &Location) -> bool {
        self.shows_as(pane, location, Lensing::Brought)
    }

    /// Whether `pane` shows `location` already, as `lensing` shows it.
    fn shows_as(&self, pane: PaneId, location: &Location, lensing: Lensing) -> bool {
        let (shown, _) = self.lensed_in(pane, location, lensing);
        self.pane_location(pane).as_ref() == Some(&shown)
    }

    /// Take back the step `pane` shows, as if it had never been gone to:
    /// the step before is shown again, and the one taken back and those
    /// ahead of it go (Escape in the address field after a search shown as
    /// it was typed), as it was (ADR-109): a search as its text says,
    /// anything else filtered as when the pane left it. Nothing at the
    /// first step.
    pub fn take_step_back(&self, pane: PaneId) -> anyhow::Result<()> {
        let (from, before) = {
            let ws = self.workspace.read();
            let p = ws.pane(pane).ok_or_else(no_pane)?;
            let before = p.history_pos.checked_sub(1).and_then(|pos| {
                let location = p.history.get(pos).cloned()?;
                Some((location, p.filter_at(pos)))
            });
            (p.history_pos, before)
        };
        let Some((location, filter)) = before else {
            return Ok(());
        };
        let left = self.cursor_of(pane);
        let as_it_was = Opening::lensing(Lensing::AsLeft(filter.as_ref()));
        self.open_in(pane, &location, as_it_was, |p, _| {
            p.take_step_back(from, &location, left);
        })
    }

    /// `location` as `pane` reaches it: a relative path (`./`, `../`) is
    /// the folder shown's, never the process's (shell.md), `..` read as
    /// the trail reads it; refused where the pane shows no folder (a
    /// search, a tag).
    fn reached_in(&self, pane: PaneId, location: &Location) -> anyhow::Result<Location> {
        let Some(relative) = location.path().filter(|path| path.is_relative()) else {
            return Ok(location.clone());
        };
        let here = self.pane_dir(pane).map_err(|_| {
            words!(
                app_relative_nowhere = "{ $path } is relative, and no folder is shown for it to be in",
                path = relative.display().to_string(),
                note = "An error: a path given as ./a or ../b where the pane shows a search or a tag, not a folder."
            )
        })?;
        let mut path = here;
        for part in relative.components() {
            match part {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    path.pop();
                }
                part => path.push(part),
            }
        }
        Ok(Location::from_path(path))
    }

    /// Add a step to `pane`'s history for the location it shows, its
    /// listing kept as it is: a link followed to a file beside the one shown
    /// selects it there, and Back comes back to the entry the cursor is on.
    pub fn step_here(&self, pane: PaneId) -> anyhow::Result<()> {
        let left = self.cursor_of(pane);
        let mut ws = self.workspace.write();
        let p = ws.pane_mut(pane).ok_or_else(no_pane)?;
        let here = p.location().cloned().ok_or_else(shows_nothing)?;
        // The step left keeps what filters it, as Back shows it (ADR-109).
        p.leave_step();
        p.go_on(here, left);
        Ok(())
    }

    /// The entry `pane`'s cursor is on, which its history keeps.
    fn cursor_of(&self, pane: PaneId) -> Option<crate::EntryId> {
        chosen(self.workspace.read().pane(pane)?).cursor
    }

    /// Show `location` in `pane`, the pane's lens brought in (ADR-107),
    /// then let `then` update its history with the location shown. A
    /// location the pane keeps (a column of its view, the folder it just
    /// left) is adopted with its listing as it stands, kept current by its
    /// watcher, instead of listing it anew.
    pub(crate) fn show(
        &self,
        pane: PaneId,
        location: &Location,
        then: impl FnOnce(&mut crate::workspace::Pane, &Location),
    ) -> anyhow::Result<()> {
        self.open_in(pane, location, Opening::default(), then)
    }

    /// Open again what a dormant pane showed (its tab shown again): as
    /// `show`, but what the pane kept while it slept stays, the folders
    /// opened in place (opened again) and its filter.
    pub(crate) fn wake_pane(
        &self,
        pane: PaneId,
        location: &Location,
        then: impl FnOnce(&mut crate::workspace::Pane, &Location),
    ) -> anyhow::Result<()> {
        let waking = Opening {
            waking: true,
            ..Opening::default()
        };
        self.open_in(pane, location, waking, then)?;
        self.open_expanded(pane);
        Ok(())
    }

    /// Show a step of `pane`'s history again (Back, Forward) as it was
    /// last shown (ADR-109): a search as its terms say, anything else
    /// filtered by `filter`, what filtered it when the pane left it; then
    /// let `then` update its history with the location shown.
    pub(crate) fn show_again(
        &self,
        pane: PaneId,
        location: &Location,
        filter: Option<&StepFilter>,
        then: impl FnOnce(&mut crate::workspace::Pane, &Location),
    ) -> anyhow::Result<()> {
        self.open_in(
            pane,
            location,
            Opening::lensing(Lensing::AsLeft(filter)),
            then,
        )
    }

    /// Show `location` in `pane` as it was kept (ADR-109: a saved place,
    /// a saved search), a step of its own: a search as its terms say,
    /// anything else filtered by `filter` alone, the pane's lens left out.
    ///
    /// # Errors
    /// As `navigate`.
    pub fn navigate_as_kept(
        &self,
        pane: PaneId,
        location: &Location,
        filter: Option<&str>,
    ) -> anyhow::Result<()> {
        let location = &self.reached_in(pane, location)?;
        let filter = self.kept_filter(filter);
        let left = self.cursor_of(pane);
        let from = self.pane_location(pane);
        let as_kept = Opening::lensing(Lensing::AsLeft(filter.as_ref()));
        self.open_in(pane, location, as_kept, |p, shown| {
            p.go_on(shown.clone(), left);
        })?;
        self.select_way_down(pane, from.as_ref(), location);
        Ok(())
    }

    /// A kept place's filter as a step's (`StepFilter`), asked of the
    /// filter reader: whether it holds a lens.
    pub(crate) fn kept_filter(&self, filter: Option<&str>) -> Option<StepFilter> {
        let text = filter.map(str::trim).filter(|t| !t.is_empty())?;
        let reader = self.registry.filter_readers.all().into_iter().next();
        let lens = reader
            .and_then(|reader| (reader.read)(text))
            .is_some_and(|read| read.lens.is_some());
        Some(StepFilter {
            text: Arc::from(text),
            lens,
        })
    }

    /// `filter`, a step's as it was left, as the filter reader there is
    /// now reads it, read as of now (a date says today); with no reader, a
    /// filter that held a lens goes with it, one of names stays one
    /// (ADR-107 rule 9).
    pub(crate) fn read_as_left(
        &self,
        filter: &StepFilter,
    ) -> Option<(Arc<str>, Option<crate::workspace::ReadFilter>)> {
        match self.registry.filter_readers.all().into_iter().next() {
            Some(reader) => Some((Arc::clone(&filter.text), (reader.read)(&filter.text))),
            None if filter.lens => None,
            None => Some((Arc::clone(&filter.text), None)),
        }
    }

    /// `location` as it takes `pane`'s lens (ADR-107, `LocationProvider::
    /// lensed`), as `lensing` says: a search holding it in its terms, or
    /// the pane filtered by it, read again. Asked of its provider and the
    /// filter reader with no lock held.
    fn lensed_in(
        &self,
        pane: PaneId,
        location: &Location,
        lensing: Lensing,
    ) -> (Location, crate::workspace::Lensed) {
        use crate::workspace::{Bring, Lensed};
        let carried = self
            .workspace
            .read()
            .pane(pane)
            .and_then(|p| p.lens().cloned());
        let bring = match lensing {
            Lensing::Brought => Bring::Added,
            Lensing::AsIs | Lensing::AsLeft(_) => Bring::Nothing,
        };
        if let Some((shown, own)) = self
            .provider(&location.scheme)
            .and_then(|provider| provider.lensed(location, carried.as_ref(), bring))
        {
            return (shown, Lensed::Holds(own));
        }
        // Its text says it has none; as it was left, what filtered it
        // then; else the pane's. Each read as of now (a date says today),
        // and gone with its reader.
        let lens = match lensing {
            Lensing::AsIs => None,
            Lensing::AsLeft(filter) => {
                let filter = filter.and_then(|filter| self.read_as_left(filter));
                return (location.clone(), Lensed::AsLeft(filter));
            }
            Lensing::Brought => carried.and_then(|lens| {
                let reader = self.registry.filter_readers.all().into_iter().next()?;
                (reader.read)(&lens.words)?.lens
            }),
        };
        (location.clone(), Lensed::Filters(lens))
    }

    /// Open `location` in `pane`, as `how` says, then let `then` update its
    /// history with the location shown.
    fn open_in(
        &self,
        pane: PaneId,
        location: &Location,
        how: Opening<'_>,
        then: impl FnOnce(&mut crate::workspace::Pane, &Location),
    ) -> anyhow::Result<()> {
        // The Folders pane shows its window's roots and nothing else
        // (ADR-154): what goes somewhere from it goes in the files.
        let folders = self
            .workspace
            .read()
            .pane(pane)
            .is_some_and(crate::workspace::Pane::is_folders);
        anyhow::ensure!(
            !folders || &*location.scheme == crate::roots::SCHEME,
            words!(
                app_folders_shows_roots = "the Folders pane shows its roots alone",
                note = "An error: something asked the Folders pane (the tree of folders under the sidebar's places, ADR-154) to show another location, which only the files do."
            )
        );
        let (location, lensed) = self.lensed_in(pane, location, how.lensing);
        // A location kept open beside the pane is shown without opening it.
        self.agent_may_open(&location)?;
        let follows_hidden = self
            .provider(&location.scheme)
            .is_some_and(|provider| provider.follows_hidden(&location));
        // What its tab keeps while it sleeps (ADR-166, 4, amended).
        let searching = self.is_search(&location);
        // The order it asks where nothing remembers one (a search by
        // meaning's), asked of its provider with no lock held.
        let provider = self.provider(&location.scheme);
        let asked = |at: &Location| provider.as_ref().and_then(|provider| provider.order(at));
        let located = asked(&location);
        let located_folded = provider
            .as_ref()
            .and_then(|provider| provider.folded(&location));
        // Between two parts of one place that ask the same order (every
        // launcher's games, then one's), the order chosen meanwhile stays.
        // Not between searches: each new one is by its own ranking.
        let left = located.filter(|_| !searching).and_then(|located| {
            let ws = self.workspace.read();
            let pane = ws.pane(pane).filter(|p| p.shows_located())?;
            let shown = pane.location().filter(|at| at.scheme == location.scheme)?;
            Some((
                shown.clone(),
                crate::orders::Order::sorted(pane.sort),
                located,
            ))
        });
        let located = match left {
            Some((shown, chosen, order)) if asked(&shown) == Some(order) => Some(chosen),
            _ => located,
        };
        let asked_view = self
            .provider(&location.scheme)
            .and_then(|provider| provider.view(&location));
        let (kept, hidden_shown, reads, folders_only, kept_folded, remembers_order) = {
            let mut ws = self.workspace.write();
            // Sorted as the place remembers, else as it asks, else as the
            // pane does (ADR-132), from the first listing on.
            let remembered_order = ws.order_of(pane, &location);
            let kept_folded = if remembered_order.is_some() {
                ws.folded_of(pane, &location)
            } else {
                located_folded.clone()
            };
            let order = remembered_order.or(located);
            let p = ws.pane_mut(pane).ok_or_else(no_pane)?;
            if !how.stands(p) {
                return Ok(());
            }
            // A search left shown again (ADR-166), else a location kept.
            let kept = match p.take_search_left(&location) {
                Some(kept) => Some((kept, true)),
                None => p.take_kept(&location).map(|kept| (kept, false)),
            };
            (
                kept,
                p.sort.show_hidden,
                p.sort_with(order).needs(),
                p.is_folders(),
                kept_folded,
                remembered_order.is_some(),
            )
        };
        let again = kept.as_ref().is_some_and(|(_, again)| *again);
        let (open, listing) = match kept {
            Some((kept, _)) => kept,
            None => (
                self.open_waking_with(
                    &location,
                    self.pane_waker(pane),
                    hidden_shown,
                    reads,
                    folders_only,
                )?,
                self.new_listing(&location),
            ),
        };
        let mut ws = self.workspace.write();
        let (order, view) = (ws.order_of(pane, &location), ws.view_of(pane, &location));
        let p = ws.pane_mut(pane).ok_or_else(no_pane)?;
        if !how.stands(p) {
            drop(ws);
            open.close();
            return Ok(());
        }
        // What filtered the step left, for Back to show it with (ADR-109).
        p.leave_step();
        let shown_again = again.then(|| Arc::clone(&open));
        if how.waking {
            p.reopen(open, listing, lensed);
        } else {
            p.replace_open(open, listing, lensed);
        }
        p.set_shows_search(searching);
        match (order, located) {
            // Never remembered: a sort chosen there goes with it.
            (None, Some(located)) => p.show_located(located),
            _ => p.show_order(order, view),
        }
        p.show_folds(kept_folded, remembers_order);
        p.ask_view(asked_view);
        p.set_listed_hidden(follows_hidden.then_some(hidden_shown));
        then(p, &location);
        drop(ws);
        // Found again in place, with no lock held: shown as it stands.
        if let Some(open) = shown_again {
            open.shown_again();
        }
        self.roll_filters_over();
        self.wake();
        Ok(())
    }

    /// The window draws `listing` (`Listing::id`) as `pane`'s files
    /// (ADR-163): it stays drawable (`Pane::drawn_entry`) whatever the pane
    /// goes to, until the window draws another; what it drew before goes.
    pub fn drawn(&self, pane: PaneId, listing: u64) {
        if let Some(p) = self.workspace.write().pane_mut(pane) {
            p.drawn(listing);
        }
    }

    /// Keep `wanted` open beside what `pane` shows, listed and current, and
    /// nothing else: what the pane's view shows aside (the columns of the
    /// folders above). The location just left stays if wanted. Opening only
    /// enqueues, like `open_location`.
    pub fn keep_locations(&self, pane: PaneId, wanted: &[Location]) {
        let history = {
            let ws = self.workspace.read();
            let Some(p) = ws.pane(pane) else { return };
            if wanted.is_empty() && !p.keeps_any() {
                return;
            }
            (p.history.clone(), p.history_pos)
        };
        let searches = self.searches_to_keep(&history.0, history.1);
        let missing = {
            let mut ws = self.workspace.write();
            let Some(p) = ws.pane_mut(pane) else { return };
            // Stepped since: what it keeps is asked again at the next sync.
            if (&p.history, p.history_pos) != (&history.0, history.1) {
                return;
            }
            let missing = p.keep_only(wanted, &searches);
            ws.bound_searches_left();
            missing
        };
        for location in missing {
            match self.open_for(pane, &location) {
                Ok(open) => {
                    let listing = self.new_listing(&location);
                    let mut ws = self.workspace.write();
                    // A column in its own folder's order (ADR-132).
                    let order = ws.order_of(pane, &location);
                    if let Some(p) = ws.pane_mut(pane) {
                        p.add_kept(open, listing, order);
                    }
                }
                Err(error) => tracing::warn!(%location, "cannot keep: {error:#}"),
            }
        }
    }

    /// The searches a pane at step `pos` of `history` keeps when it leaves
    /// them (ADR-166): the nearest step on each side that is a search,
    /// asked of their providers with no lock held.
    fn searches_to_keep(&self, history: &[Location], pos: usize) -> Vec<Location> {
        let before = history
            .get(..pos)
            .into_iter()
            .flatten()
            .rev()
            .find(|step| self.is_search(step));
        let after = history
            .get(pos + 1..)
            .into_iter()
            .flatten()
            .find(|step| self.is_search(step));
        before.into_iter().chain(after).cloned().collect()
    }

    /// Apply pending listing events on every pane. Returns the number applied.
    /// The UI calls this once per frame or on wake-up.
    pub fn pump(&self) -> usize {
        self.pump_report().applied
    }

    /// Like `pump`, and says which panes changed. A pane whose location
    /// said it is reached at another (an address connected, ADR-077)
    /// shows that one in its place.
    pub fn pump_report(&self) -> crate::workspace::PumpReport {
        // What the panes are sorted and grouped by, made before their
        // listings ask for an order (ADR-130).
        self.make_wanted_keys();
        let mut report = self.workspace.write().pump_report();
        if report.orders_moved {
            crate::orders::save(self);
        }
        // What was read on demand, and what is to be read now (ADR-131).
        self.take_field_answers(&mut report);
        self.read_wanted_fields();
        // What the version control says of the folders shown (ADR-134).
        self.take_state_answers(&mut report);
        self.read_wanted_states();
        self.pace_states();
        // A remote's folder that failed: is its server there still?
        self.ask_failed_remotes(&report.panes_changed);
        // A folder is filled on a worker, an order asked anew made there,
        // and each taken by the pump its wake brings (ADR-120, ADR-121).
        // Never cancelled: a job for a folder left stops or is dropped, and
        // one kept (a column gone to) still waits for it.
        for (pane, job) in std::mem::take(&mut report.jobs) {
            let wake = self.pane_waker(pane);
            self.scheduler.spawn(
                Priority::Visible,
                job.label(),
                CancelToken::new(),
                move || {
                    job.run();
                    wake();
                },
            );
        }
        for asked in std::mem::take(&mut report.leads) {
            self.find_where_folders_lead(asked);
        }
        for asked in std::mem::take(&mut report.found) {
            let wake = self.pane_waker(asked.pane);
            let (reads, cancel) = (
                crate::fs::reach::Reads::path(&asked.root),
                asked.cancel.clone(),
            );
            self.scheduler.spawn_reading(
                reads,
                Priority::Normal,
                "search.tree",
                cancel,
                move || {
                    if asked.run() {
                        wake();
                    }
                },
            );
        }
        // A search that follows the pane's switch, which moved.
        for (pane, location) in &report.hidden_moved {
            if let Err(error) = self.search_again(*pane, location) {
                tracing::warn!("cannot search again: {error:#}");
            }
        }
        for redirect in &report.redirects {
            let to = &redirect.to;
            if let Err(error) = self.follow_redirect(redirect.pane, &redirect.from, to) {
                tracing::warn!(%to, "cannot show where a location leads: {error:#}");
            }
        }
        self.follow_roots();
        report
    }

    /// The Folders panes (ADR-154): their roots told of places published
    /// since, and their walks taken as far as their listings have their
    /// folders, what they open in place opened.
    fn follow_roots(&self) {
        // A place come or gone, a place renamed by the user, another
        // language: a root's row changes (ADR-154, 3).
        let now = (
            self.registry.places.revision(),
            self.registry.place_titles_revision(),
            crate::words::revision(),
        );
        let seen = self.roots_seen.lock().replace(now);
        if seen != Some(now) {
            self.roots.changed(self);
        }
        let opened: Vec<PaneId> = self
            .workspace
            .write()
            .panes_mut()
            .filter(|p| p.is_folders())
            .filter_map(|p| p.advance_walks().then_some(p.id))
            .collect();
        for pane in opened {
            self.open_expanded(pane);
            self.wake_window_of(pane);
        }
    }

    /// Wake the window `pane` is in, for what it shows.
    fn wake_window_of(&self, pane: PaneId) {
        (self.pane_waker(pane))();
    }

    /// The roots the Folders panes show changed (a choice, the root added
    /// while none holds the folder shown): tell them (ADR-154).
    pub fn roots_changed(&self) {
        self.roots.changed(self);
        self.wake();
    }

    /// Show `folder` in the Folders pane of `window` (ADR-154, 8): each
    /// folder on the way opened in place under a root as `under` says, the
    /// folder selected; in a section, the root holding it added while no
    /// root chosen does. `None` (a location that is no folder) selects
    /// nothing. Folds nothing.
    pub fn reveal_in_folders(
        &self,
        window: WindowId,
        folder: Option<&Path>,
        under: crate::workspace::Under,
    ) {
        let offered = crate::roots::offered(self);
        let added = {
            let ws = self.workspace.read();
            let Some(w) = ws.window(window) else { return };
            if w.folders().is_none() {
                return;
            }
            let choice = w.folders_choice();
            // Under the places, none is added (ADR-155, 2).
            if choice.given.is_some() {
                None
            } else {
                let chosen: Vec<(crate::registry::Place, PathBuf)> = offered
                    .iter()
                    .filter(|(place, _)| choice.shows(place))
                    .cloned()
                    .collect();
                folder.and_then(|folder| {
                    crate::roots::holding(&chosen, folder)
                        .is_none()
                        .then(|| crate::roots::holding(&offered, folder).map(|(p, _)| p.key()))
                        .flatten()
                })
            }
        };
        let changed = {
            let mut ws = self.workspace.write();
            let changed = ws.folders_choice_mut(window).is_some_and(|choice| {
                let changed = choice.added != added;
                choice.added = added;
                changed
            });
            let pane = ws
                .window(window)
                .and_then(crate::workspace::WindowTabs::folders);
            if let Some(p) = pane.and_then(|pane| ws.pane_mut(pane)) {
                match folder {
                    Some(folder) => p.walk_to(folder.to_path_buf(), true, under),
                    None => p.selection.clear(),
                }
            }
            changed
        };
        if changed {
            self.roots.changed(self);
        }
        self.follow_roots();
        self.wake();
    }

    /// The places whose folders unfold under them in `window`'s sidebar, by
    /// key in its order (ADR-155, 2), or `None` while its folders are in a
    /// section of their own: the roots its Folders pane shows.
    pub fn give_roots(&self, window: WindowId, given: Option<Vec<String>>) {
        let gave = self
            .workspace
            .write()
            .folders_choice_mut(window)
            .map(|choice| {
                let changed = choice.given != given;
                choice.given = given;
                changed
            });
        if gave == Some(true) {
            self.roots_changed();
        }
    }

    /// Unfold the place of `key` in `window`'s sidebar, or fold it
    /// (ADR-155, 2): its root opened or closed in place, the Folders pane
    /// made and woken first.
    pub fn unfold_place(&self, window: WindowId, key: &str, open: bool) -> anyhow::Result<()> {
        let pane = self.show_folders(window, true)?;
        let root = crate::roots::row_id(key);
        let folder = self
            .registry
            .places
            .all()
            .into_iter()
            .find(|place| place.key() == key)
            .and_then(|place| crate::roots::unfolds(&place))
            .ok_or_else(|| anyhow::anyhow!("no folder to unfold: {key}"))?;
        {
            let mut ws = self.workspace.write();
            let Some(p) = ws.pane_mut(pane) else {
                return Ok(());
            };
            if open {
                p.walk_to(folder, false, crate::workspace::Under::Root(root));
            } else {
                p.close_root(root);
            }
        }
        self.follow_roots();
        self.wake();
        Ok(())
    }

    /// The roots the Folders pane of `window` shows or hides where the user
    /// chose, by place key, as its window remembered them (ADR-154, 10).
    pub fn choose_roots(&self, window: WindowId, shown: std::collections::BTreeMap<String, bool>) {
        let chose = self
            .workspace
            .write()
            .folders_choice_mut(window)
            .map(|choice| {
                let changed = choice.shown != shown;
                choice.shown = shown;
                changed
            });
        if chose == Some(true) {
            self.roots_changed();
        }
    }

    /// Show hidden files in `pane` or not, as `toggle_hidden` toggles
    /// them: the Folders pane following its window's files (ADR-154, 5).
    pub fn set_hidden_shown(&self, pane: PaneId, shown: bool) {
        let changed = self
            .workspace
            .write()
            .pane_mut(pane)
            .filter(|p| p.sort.show_hidden != shown)
            .map(|p| p.set_show_hidden(shown))
            .is_some();
        if changed {
            self.wake();
        }
    }

    /// Show or hide root `key` in the Folders pane of `window` (ADR-154, 4).
    pub fn choose_root(&self, window: WindowId, key: &str, shown: bool) {
        let chose = self
            .workspace
            .write()
            .folders_choice_mut(window)
            .map(|choice| choice.shown.insert(key.to_owned(), shown) != Some(shown));
        if chose == Some(true) {
            self.roots_changed();
        }
    }

    /// The roots the Folders pane of `window` shows, chosen or not, as its
    /// heading's checklist lists them (ADR-154, 4): every root offered,
    /// whether it shows, and its title.
    pub fn roots_offered(&self, window: WindowId) -> Vec<(crate::registry::Place, bool)> {
        let choice = self
            .workspace
            .read()
            .window(window)
            .map(|w| w.folders_choice().clone())
            .unwrap_or_default();
        crate::roots::offered(self)
            .into_iter()
            .map(|(place, _)| {
                let shown = choice.shows(&place);
                (place, shown)
            })
            .collect()
    }

    /// What the Folders pane of `window` has open, or is on its way to,
    /// or waits to open, and the roots open: what the window remembers
    /// (ADR-154, 10; ADR-155, 8).
    pub fn folders_open(&self, window: WindowId) -> crate::roots::Unfolded {
        // The pane's own, asleep or awake: what it holds, not its listing.
        let mut ws = self.workspace.write();
        let Some(p) = ws
            .window(window)
            .and_then(crate::workspace::WindowTabs::folders)
            .and_then(|pane| ws.pane_mut(pane))
        else {
            return crate::roots::Unfolded::default();
        };
        let (folders, open) = (p.folders_open(), p.roots_open());
        // Each root by its place's key: as the places name it now (a place
        // hidden still is one), else as the pane last knew it (a drive
        // unplugged, ADR-149), remembered for when its place is gone.
        let wanted: std::collections::HashSet<EntryId> = folders
            .iter()
            .filter_map(|(_, root)| *root)
            .chain(open.iter().copied())
            .collect();
        for place in self.registry.places.all() {
            let key = place.key();
            let id = crate::roots::row_id(&key);
            if wanted.contains(&id) {
                p.root_keys.insert(id, key);
            }
        }
        let key = |id: &EntryId| p.root_keys.get(id).cloned();
        crate::roots::Unfolded {
            folders: folders
                .iter()
                .filter_map(|(folder, root)| Some((folder.clone(), key(&(*root)?)?)))
                .collect(),
            roots: open.iter().filter_map(key).collect(),
        }
    }

    /// Open again what the Folders pane of `window` had open (ADR-154,
    /// 10): the roots open, each folder under the root it was under, where
    /// that root shows now (ADR-155, 8); now what is on the mounts holding
    /// `home` and `shown` (what a start reads anyway), or on any mount when
    /// `everywhere`. The rest waits for the user to open, under its root, a
    /// folder above it; a folder whose root shows nowhere now (a place
    /// hidden, the folders shown another way, a drive not plugged in)
    /// waits for it, never opened under another root. Which mount holds a
    /// path is asked of the table in memory, nothing read.
    pub fn restore_folders(
        &self,
        window: WindowId,
        unfolded: crate::roots::Unfolded,
        home: Option<&Path>,
        shown: Option<&Path>,
        everywhere: bool,
    ) {
        use crate::fs::reach;
        use crate::workspace::Under;
        let crate::roots::Unfolded { folders, roots } = unfolded;
        let read_anyway: Vec<PathBuf> = [home, shown]
            .into_iter()
            .flatten()
            .filter_map(reach::volume_of)
            .collect();
        let now_here = |folder: &Path| {
            everywhere || reach::volume_of(folder).is_some_and(|v| read_anyway.contains(&v))
        };
        // The roots shown in the window as it is now, by row.
        let shown_now: HashMap<EntryId, PathBuf> = crate::roots::shown(self, window)
            .into_iter()
            .map(|r| (r.id, r.folder))
            .collect();
        let reopened: std::collections::HashSet<EntryId> =
            roots.iter().map(|key| crate::roots::row_id(key)).collect();
        {
            let mut ws = self.workspace.write();
            let pane = ws
                .window(window)
                .and_then(crate::workspace::WindowTabs::folders);
            let Some(p) = pane.and_then(|pane| ws.pane_mut(pane)) else {
                return;
            };
            // The roots open now: those it had open, shown, on a mount read
            // anyway, and those open already.
            let mut open: HashMap<EntryId, PathBuf> = HashMap::new();
            for (root, folder) in &shown_now {
                if reopened.contains(root) && now_here(folder) {
                    p.walk_to(folder.clone(), false, Under::Root(*root));
                    open.insert(*root, folder.clone());
                }
            }
            for root in p.roots_open() {
                if let Some(folder) = shown_now.get(&root) {
                    open.insert(root, folder.clone());
                }
            }
            let mut later = Vec::new();
            for (folder, key) in folders {
                let root = crate::roots::row_id(&key);
                // Its root shows and leads elsewhere now (its place's
                // folder changed): nothing to open, nor to wait for, under
                // it, which no opening there would release.
                if shown_now
                    .get(&root)
                    .is_some_and(|at| !folder.starts_with(at))
                {
                    continue;
                }
                if open.contains_key(&root) && now_here(&folder) {
                    p.walk_to(folder, false, Under::Root(root));
                } else {
                    later.push((folder, Some(root)));
                }
                p.root_keys.insert(root, key);
            }
            p.wait_for(later);
        }
        self.follow_roots();
        self.wake();
    }

    /// Take what was read on demand for the panes' orders into their
    /// listings, each still the one it was read for: the panes changed.
    fn take_field_answers(&self, report: &mut crate::workspace::PumpReport) {
        let answers = std::mem::take(&mut *self.field_answers.lock());
        if answers.is_empty() {
            return;
        }
        let mut ws = self.workspace.write();
        for FieldAnswers {
            pane,
            listing,
            values,
        } in answers
        {
            if let Some(p) = ws.pane_mut(pane)
                && p.take_fields(listing, values)
                && !report.panes_changed.contains(&pane)
            {
                report.panes_changed.push(pane);
            }
        }
    }

    /// Take what the version control said of the panes' folders into their
    /// listings, each still the one it was asked for and the latest asked:
    /// the panes changed.
    ///
    /// An answer a pane kept while a sort held a listing it writes is taken
    /// once the order is back (`Pane::take_held_states`).
    fn take_state_answers(&self, report: &mut crate::workspace::PumpReport) {
        let answers = std::mem::take(&mut *self.state_answers.lock());
        let mut ws = self.workspace.write();
        let mut changed = Vec::new();
        for StateAnswer {
            pane,
            listing,
            asking,
            said,
        } in answers
        {
            if let Some(p) = ws.pane_mut(pane)
                && p.take_states(listing, asking, said)
            {
                changed.push(pane);
            }
        }
        let ids: Vec<PaneId> = ws.panes().iter().map(|p| p.id).collect();
        for pane in ids {
            if ws
                .pane_mut(pane)
                .is_some_and(crate::workspace::Pane::take_held_states)
            {
                changed.push(pane);
            }
        }
        for pane in changed {
            if !report.panes_changed.contains(&pane) {
                report.panes_changed.push(pane);
            }
        }
    }

    /// Wake the panes whose asking of their version control the pace held
    /// back (`Pane::states_due`) once the first is due, so a file written
    /// again within it is told without anything else coming: one waiter,
    /// for the earliest, none while nothing waits.
    fn pace_states(&self) {
        let when = self
            .workspace
            .read()
            .panes()
            .iter()
            .filter_map(crate::workspace::Pane::states_due)
            .min();
        self.wait_until(
            |app| &app.states_pace,
            when,
            "skwir-states-pace",
            App::states_paced,
        );
    }

    /// The pace is over for the panes whose asking is due: each is woken,
    /// its pump asking (`Pane::states_to_read`).
    fn states_paced(&self) {
        let now = std::time::SystemTime::now();
        let due: Vec<PaneId> = self
            .workspace
            .read()
            .panes()
            .iter()
            .filter(|pane| pane.states_due().is_some_and(|at| at <= now))
            .map(|pane| pane.id)
            .collect();
        for pane in due {
            (self.pane_waker(pane))();
        }
    }

    /// Ask the version control what the panes' folders hold
    /// (`Pane::states_to_read`, ADR-134), a job a folder in its lane, its
    /// answer made ready to take there (`vcs::States`) and taken by the
    /// pump its wake brings. One that fails says nothing; one cancelled
    /// (the pane asked anew, or left) is dropped.
    fn read_wanted_states(&self) {
        let asked: Vec<crate::workspace::StatesAsked> = {
            let mut ws = self.workspace.write();
            let ids: Vec<PaneId> = ws.panes().iter().map(|p| p.id).collect();
            ids.into_iter()
                .filter_map(|id| ws.pane_mut(id)?.states_to_read(&self.vcs))
                .collect()
        };
        for crate::workspace::StatesAsked {
            pane,
            listing,
            asking,
            folder,
            above,
            opened,
            cancel,
        } in asked
        {
            let wake = self.pane_waker(pane);
            let vcs = Arc::clone(&self.vcs);
            let answers = Arc::clone(&self.state_answers);
            let reads = crate::fs::reach::Reads::path(&folder);
            let cancel_read = cancel.clone();
            self.scheduler.spawn_reading(
                reads,
                Priority::Background,
                "vcs.states",
                cancel,
                move || {
                    let cancel = cancel_read;
                    let said = match vcs.states(&folder, &above, &opened, &cancel) {
                        Ok(said) => said.map(|(id, answer)| (id, crate::vcs::States::new(answer))),
                        Err(error) => {
                            tracing::debug!(folder = %folder.display(), "no state said: {error:#}");
                            None
                        }
                    };
                    if cancel.is_cancelled() {
                        return;
                    }
                    answers.lock().push(StateAnswer {
                        pane,
                        listing,
                        asking,
                        said,
                    });
                    wake();
                },
            );
        }
    }

    /// Read what the panes' sorts read on demand and their entries lack
    /// (ADR-131, 4: `Pane::fields_to_read`), on workers in each file's
    /// lane (ADR-077), a job a batch, each taken by the pump its wake
    /// brings; what no provider answers is none at once, unread. Cancelled
    /// with the visit, and when the pane asks anew.
    fn read_wanted_fields(&self) {
        /// What is read before the pane takes it.
        const BATCH: usize = 64;
        let revision = self.fields.revision();
        let asked: Vec<crate::workspace::FieldsAsked> = {
            let mut ws = self.workspace.write();
            let ids: Vec<PaneId> = ws.panes().iter().map(|p| p.id).collect();
            ids.into_iter()
                .filter_map(|id| ws.pane_mut(id).map(|p| p.fields_to_read(revision)))
                .flatten()
                .collect()
        };
        for asked in asked {
            let crate::workspace::FieldsAsked {
                pane,
                listing,
                cancel,
                mut entries,
            } = asked;
            // What no provider answers is not asked: unknown, it is asked
            // again once one comes (the revision moves).
            entries.retain_mut(|(.., lacks)| {
                lacks.retain(|key| self.fields.knows(key));
                !lacks.is_empty()
            });
            let wake = self.pane_waker(pane);
            let (scheduler, fields) = (self.scheduler.clone(), Arc::clone(&self.fields));
            let answers = Arc::clone(&self.field_answers);
            // Each remote's in its lane, so a server that stopped answering
            // holds its own files alone, a link on the way followed; a job a
            // batch, so the pool reads this machine's at once, and a remote's
            // lane two at a time. Told by its file where it is a file stat-ed
            // (`identity_of_entry`), never a link's own identity: a link is
            // named on a worker, followed.
            self.scheduler.split_reading(
                entries,
                |(_, path, known, _)| (path.as_path(), known.as_ref().map(|(file, ..)| *file)),
                cancel.clone(),
                move |lane, entries| {
                    let mut entries = entries.into_iter();
                    loop {
                        let batch: Vec<_> = entries.by_ref().take(BATCH).collect();
                        if batch.is_empty() {
                            break;
                        }
                        let fields = Arc::clone(&fields);
                        let answers = Arc::clone(&answers);
                        let wake = Arc::clone(&wake);
                        let cancel_read = cancel.clone();
                        scheduler.spawn_in(
                            lane,
                            Priority::Normal,
                            "fields.read",
                            cancel.clone(),
                            move || {
                                let cancel = cancel_read;
                                let mut values = Vec::new();
                                for (id, path, known, keys) in &batch {
                                    if cancel.is_cancelled() {
                                        return;
                                    }
                                    // An answer is the entry's, a value or
                                    // none the file says (`Bool(false)`);
                                    // none given (no provider, a read that
                                    // failed) leaves it unknown, asked again
                                    // once the providers change.
                                    let read = fields.answer_all(keys, path, *known, &cancel);
                                    values.extend(keys.iter().zip(read).filter_map(
                                        |(key, said)| {
                                            let said = said?;
                                            Some((
                                                *id,
                                                *key,
                                                *known,
                                                said.unwrap_or(crate::entry::Value::Bool(false)),
                                            ))
                                        },
                                    ));
                                }
                                // Cancelled while it read: what it read may
                                // be a half answer. What was read whole is
                                // kept by `fields`, for the ask that replaced
                                // this one.
                                if cancel.is_cancelled() || values.is_empty() {
                                    return;
                                }
                                answers.lock().push(FieldAnswers {
                                    pane,
                                    listing,
                                    values,
                                });
                                wake();
                            },
                        );
                    }
                },
            );
        }
    }

    /// Ask of each folder `asked` names whether it leads to what the
    /// pane's lens keeps, a few at once at background priority, one that
    /// takes long holding back none of the others' answers, and the pane
    /// takes the answers at its next pump. Woken for a folder found, at
    /// most this often while they come, and once when they are done. A
    /// reader that cannot tell answers for every folder: nothing proved
    /// it leads nowhere.
    fn find_where_folders_lead(&self, asked: crate::workspace::LeadsAsked) {
        /// Folders looked into at once: one that takes long holds back
        /// none of the others' answers.
        const LOOKS_AT_ONCE: usize = 4;
        let leads = self
            .registry
            .filter_readers
            .all()
            .into_iter()
            .next()
            .and_then(|reader| reader.leads);
        let Some(leads) = leads else {
            let ask = asked.ask;
            asked
                .answers
                .lock()
                .extend(asked.folders.iter().map(|(id, _)| (*id, ask, true)));
            (self.pane_waker(asked.pane))();
            return;
        };
        // After a change or F5, what changed is looked at, not an index's
        // memory of it (`HintProvider::covers`, whose news is on its way).
        let hints = if asked.fresh {
            Arc::default()
        } else {
            Arc::clone(&self.hints)
        };
        let context = OpenContext {
            scheduler: self.scheduler.clone(),
            cancel: asked.cancel.clone(),
            batch_size: 1,
            waker: None,
            metadata: Arc::clone(&self.metadata),
            fields: Arc::clone(&self.fields),
            hints,
            // A lens finds no names (`lens::is_lens`): no names index
            // answers what it asks.
            names: Arc::default(),
            companions: Arc::clone(&self.companions),
            hidden_shown: asked.show_hidden,
            reads: crate::location::Needs::Nothing,
            folders_only: false,
        };
        // A worker stays free of it, for what the window asks meanwhile.
        let looks = self
            .scheduler
            .workers()
            .saturating_sub(1)
            .clamp(1, LOOKS_AT_ONCE)
            .min(asked.folders.len());
        let waits = !asked.wait.is_zero() || asked.keeps_view;
        let looking = Arc::new(LookingBelow {
            telling: AtomicBool::new(asked.keeps_view),
            next: AtomicUsize::new(0),
            met: crate::fs::reach::Met::default(),
            wake: self.pane_waker(asked.pane),
            asked,
            leads,
            context,
        });
        let begin = move || {
            let context = &looking.context;
            if !looking.slept(looking.asked.wait) {
                return;
            }
            for _ in 0..looks {
                let look = Arc::clone(&looking);
                context.scheduler.spawn(
                    Priority::Background,
                    "filter.leads.look",
                    context.cancel.clone(),
                    move || look.run(),
                );
            }
            if looking.asked.keeps_view && looking.slept(crate::workspace::VIEW_KEPT) {
                looking.telling.store(false, Ordering::Release);
                (looking.wake)();
            }
        };
        if waits {
            LookingBelow::after_waiting(begin);
        } else {
            begin();
        }
    }

    /// Open `location` again in `pane`, while it still shows it, the step
    /// and its filter as they are: the pane's hidden-files switch moved.
    fn search_again(&self, pane: PaneId, location: &Location) -> anyhow::Result<()> {
        let filter = self
            .workspace
            .read()
            .pane(pane)
            .and_then(|p| p.filter_at(p.history_pos));
        let again = Opening {
            from: Some(location),
            lensing: Lensing::AsLeft(filter.as_ref()),
            ..Opening::default()
        };
        self.open_in(pane, location, again, |_, _| {})
    }

    /// Show `to` in `pane` in place of `from`, which said it is reached
    /// there (ADR-077), while the pane still shows `from`: the step as it
    /// is, filtered as it is now (ADR-109). A place opened as kept or as
    /// it was left keeps its words with its lens.
    fn follow_redirect(&self, pane: PaneId, from: &Location, to: &Location) -> anyhow::Result<()> {
        let filter = self
            .workspace
            .read()
            .pane(pane)
            .and_then(|p| p.filter_at(p.history_pos));
        let redirected = Opening {
            from: Some(from),
            lensing: Lensing::AsLeft(filter.as_ref()),
            ..Opening::default()
        };
        self.open_in(pane, to, redirected, |p, shown| {
            p.replace_here(shown.clone());
        })?;
        // What redirected is spent: never kept, nor taken again by a step
        // that names it (an address connected again finds it done).
        let spent = self
            .workspace
            .write()
            .pane_mut(pane)
            .and_then(|p| p.take_left(from));
        if let Some(spent) = spent {
            spent.close();
        }
        Ok(())
    }

    /// What keeps `location` shown filtered by `filter` (`keep`, ADR-109),
    /// and whether it keeps the filter: the keeper of a place shown so,
    /// else, with none that keeps a filter (the query plugin off, ADR-109
    /// rule 7), the location's own keeper, which keeps it plain.
    pub fn keeper_of(
        &self,
        location: &Location,
        filter: Option<&str>,
    ) -> Option<(crate::registry::Keeper, bool)> {
        let keepers = &self.registry.keepers;
        if let Some(keeper) = keepers.find(|k| k.keeps(location, filter)) {
            return Some((keeper, true));
        }
        filter?;
        keepers
            .find(|k| k.keeps(location, None))
            .map(|keeper| (keeper, false))
    }

    /// `location` as the sidebar keeps it: a remote folder by its address
    /// (ADR-077), which connects again once its mount is gone; anything
    /// else as it is. What a saved place keeps and is compared by.
    pub fn kept_location(&self, location: &Location) -> Location {
        self.address_of(location)
            .unwrap_or_else(|| location.clone())
    }

    /// The place the user kept of `location` shown filtered by `filter`
    /// (`Place::is_kept_as`, ADR-109): by the location itself, or by its
    /// address for a remote folder (`kept_location`).
    pub fn kept_place(
        &self,
        location: &Location,
        filter: Option<&str>,
    ) -> Option<crate::registry::Place> {
        let kept = self.kept_location(location);
        self.registry
            .places
            .find(|p| p.is_kept_as(location, filter) || p.is_kept_as(&kept, filter))
    }

    /// Wait until `pane`'s listing is complete or failed, at most
    /// [`LISTED_WITHIN`], off the window's thread: what a script or an
    /// agent reads right after showing a location is what it holds.
    /// Without a window nothing else applies what the listing sends, so
    /// this does.
    fn await_listing(&self, pane: PaneId) {
        if crate::scheduler::on_window_thread() {
            return;
        }
        let deadline = std::time::Instant::now() + LISTED_WITHIN;
        loop {
            if !crate::scheduler::has_window() {
                self.pump();
            }
            {
                let ws = self.workspace.read();
                match ws.pane(pane) {
                    Some(p)
                        if !p.is_dormant()
                            && !p.listing.is_complete()
                            && p.listing.error().is_none() => {}
                    _ => return,
                }
            }
            if std::time::Instant::now() > deadline {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// What `location` lists, read without showing it (`entries` with a
    /// `location`): a script's or an agent's look at a folder, which
    /// leaves the window as the user left it. Its entries by name, the
    /// sizes and times of the page answered, without the private ones
    /// for an agent's call. It waits: never on the window's thread.
    fn listed_elsewhere(
        &self,
        location: &Location,
        hidden: bool,
        offset: usize,
        limit: usize,
        info: impl Fn(EntryId, &crate::entry::Entry, Option<PathBuf>, bool) -> EntryInfo,
    ) -> anyhow::Result<Outcome> {
        use crate::location::{Listing, SortKey, SortSpec};
        anyhow::ensure!(
            !crate::scheduler::on_window_thread(),
            "a location is listed without showing it for a script or an agent, never in the window"
        );
        let mut open = self.open_location(location)?;
        let deadline = std::time::Instant::now() + 3 * LISTED_WITHIN;
        let mut listing = Listing::default();
        while !listing.is_complete() && listing.error().is_none() {
            let Ok(event) = open.events().recv_deadline(deadline) else {
                break;
            };
            listing.apply(event);
            // An address connected lists the folder it is (ADR-077).
            if let Some(to) = listing.take_redirect() {
                open.close();
                open = self.open_location(&to)?;
                listing = Listing::default();
            }
        }
        if let Some(error) = listing.error() {
            let error = error.to_owned();
            open.close();
            anyhow::bail!("{error}");
        }
        let privacy = crate::permissions::agent_call();
        let mut check = privacy.as_ref().map(crate::permissions::Privacy::checker);
        // Folders where the user's panes put them.
        let arranged = self.workspace.read().arranged();
        let order: Vec<EntryId> = listing
            .sorted(arranged.on(SortSpec {
                key: SortKey::Name,
                ascending: true,
                show_hidden: hidden,
                ..SortSpec::default()
            }))
            .iter()
            .copied()
            .filter(|&id| match &mut check {
                Some(check) => !open.path_of(id).is_some_and(|path| check.holds(&path)),
                None => true,
            })
            .collect();
        let page: Vec<EntryId> = order.iter().skip(offset).take(limit).copied().collect();
        // Sizes and times are read when asked for: those of the page.
        open.hydrate(&page, Priority::Normal);
        let hydrated_by = std::time::Instant::now() + LISTED_WITHIN;
        while page
            .iter()
            .any(|&id| listing.get(id).is_some_and(|e| !e.metadata.is_filled()))
        {
            let Ok(event) = open.events().recv_deadline(hydrated_by) else {
                break;
            };
            listing.apply(event);
        }
        let entries: Vec<EntryInfo> = page
            .iter()
            .filter_map(|&id| Some(info(id, listing.get(id)?, open.path_of(id), false)))
            .collect();
        let complete = listing.is_complete();
        open.close();
        let mut answer = serde_json::json!({
            "location": location,
            "complete": complete,
            "total": order.len(),
            "entries": entries,
        });
        say_rests_on(&mut answer, listing.rests_on());
        say_left_out(&mut answer, listing.left_out());
        Ok(Outcome::Value(answer))
    }

    /// Block until the active pane's listing is complete (tests and CLI only).
    pub fn pump_until_complete(&self, pane: PaneId, timeout: std::time::Duration) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            self.pump();
            let ws = self.workspace.read();
            let Some(p) = ws.pane(pane) else { return false };
            // Whole and shown, or failed and what came shown (ADR-120).
            if !p.listing.is_held() && (p.listing.is_complete() || p.listing.error().is_some()) {
                return p.listing.is_complete();
            }
            drop(ws);
            if std::time::Instant::now() > deadline {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    // ------------------------------------------------------------ commands

    pub fn dispatch(&self, inv: &Invocation) -> anyhow::Result<Outcome> {
        self.commands.dispatch(inv, self)
    }

    /// [`App::dispatch`] with typed arguments, which a command registered
    /// with their type takes as they are (`CommandRegistry::dispatch_args`):
    /// what the window's views send by the thousand (`HydrateArgs`,
    /// `SelectArgs`).
    ///
    /// # Errors
    /// As [`App::dispatch`].
    pub fn dispatch_args<A: Serialize + Send + 'static>(
        &self,
        name: &str,
        args: A,
    ) -> anyhow::Result<Outcome> {
        self.commands.dispatch_args(name, args, self)
    }

    /// Execute a plan in the background.
    pub fn apply(&self, plan: Plan) {
        self.executor.execute(plan, self.lifetime.child());
    }

    /// Apply `plan` only if none of its steps conflicts, checked when its
    /// turn comes (see [`Executor::execute_whole`]): what a user's single
    /// action and a reviewed proposal need. Never blocks the caller.
    pub fn apply_whole(&self, plan: Plan) {
        self.executor.execute_whole(plan, self.lifetime.child());
    }

    /// Leave a command the window carries out (`ui.*`) for it, and wake
    /// it: how one dispatched from elsewhere reaches the window.
    pub fn request_front(&self, inv: Invocation) {
        self.front.lock().push(inv);
        self.wake();
    }

    /// The window's commands asked for since the last call, oldest first.
    pub fn take_front_requests(&self) -> Vec<Invocation> {
        std::mem::take(&mut *self.front.lock())
    }

    /// The window is up and shows what it starts on (the location it was
    /// given, the tabs it had): what a script or an agent asks of it from
    /// now on comes after, never undone by the window's own start.
    pub fn set_window_shown(&self) {
        *self.shown.0.lock() = true;
        self.shown.1.notify_all();
    }

    /// Whether the window is up (`set_window_shown`): someone can be
    /// asked.
    pub fn window_shown(&self) -> bool {
        *self.shown.0.lock()
    }

    /// Whether what runs on this thread can ask the user: a window asked
    /// it (`asking_pane`: another program's dialog's too, which a skwir the
    /// bus started for it shows alone), or one is up (`window_shown`).
    pub fn can_ask(&self) -> bool {
        asking_pane().is_some() || self.window_shown()
    }

    /// Window `window` has the keyboard, or no longer: the UI says so as
    /// the desktop tells it, and as the window goes. Coming to the front
    /// reads remote folders again (`refresh_remote`) and tells the plugins
    /// (`Plugin::on_looked_at`, on a worker). Going from one window to
    /// another may be told in either order: one losing the keyboard after
    /// another took it changes nothing.
    pub fn set_window_focused(&self, window: WindowId, focused: bool) {
        {
            let mut has = self.focused.lock();
            if focused {
                *has = Some(window);
            } else if *has == Some(window) {
                *has = None;
            }
        }
        if !focused {
            return;
        }
        self.refresh_remote();
        // No table tells a drive mounted there (ADR-149).
        #[cfg(windows)]
        self.reopen_missing();
        let weak = self.weak();
        self.scheduler.spawn(
            Priority::Normal,
            "looked-at",
            self.lifetime().child(),
            move || {
                if let Some(app) = weak.upgrade() {
                    app.plugins.looked_at(&app);
                    app.plugins.ask_how_much(&app);
                    app.plugins.suggest(&app);
                }
            },
        );
    }

    /// Whether one of the windows has the keyboard: someone is looking
    /// (`set_window_focused`). What is asked again only while someone
    /// looks stops once nobody does.
    pub fn looked_at(&self) -> bool {
        self.focused.lock().is_some()
    }

    /// Whether a window of the user's own has the keyboard, not one
    /// answering another program's dialog (ADR-141): the user looks at
    /// Skwir itself. What asks the user unasked (a question that stays,
    /// `ask_quietly`) asks only then: a look at a dialog's window would
    /// spend it unseen.
    pub fn looked_at_own(&self) -> bool {
        let Some(window) = *self.focused.lock() else {
            return false;
        };
        self.workspace
            .read()
            .window(window)
            .is_some_and(crate::workspace::WindowTabs::is_own)
    }

    /// Wait at most `timeout` for the window to be shown
    /// (`set_window_shown`); whether it is.
    pub fn wait_window_shown(&self, timeout: std::time::Duration) -> bool {
        let mut shown = self.shown.0.lock();
        if !*shown {
            self.shown.1.wait_for(&mut shown, timeout);
        }
        *shown
    }

    /// Offer a plan for the user to review. Never applies anything; wakes the UI.
    /// Each of its steps keeps what is seen now of the files it acts on,
    /// unless its maker saw them as it read them (`op::seen`): applied
    /// later, a step whose files changed since is left out. Seen where it
    /// is proposed, when that may read the plan's files (a thread of its
    /// own, a script's or an agent's, or a worker of their lane), else on
    /// a worker of that lane, then offered: never on the window's thread.
    pub fn propose(&self, plan: Plan) {
        if !op::seen::unseen(&plan) {
            self.offer(plan);
            return;
        }
        // In the lane of what its first step names, a link on the way
        // followed (`~/tablet`): a proposal's steps lie together, as its
        // review's dry run reads them.
        let first = crate::fs::reach::Reads::first(
            plan.steps
                .first()
                .and_then(|step| step.describe().paths().next().map(Path::to_path_buf)),
        );
        // Here where that may read its files: a thread of its own, or a
        // worker of that lane (named here, on a worker).
        let here = !crate::scheduler::on_window_thread()
            && crate::scheduler::running_lane()
                .is_none_or(|running| running == first.lane_in(&crate::fs::reach::Met::default()));
        if here {
            let plan = op::seen::see(plan, &self.lifetime);
            self.offer(plan);
            return;
        }
        let weak = self.weak();
        let cancel = self.lifetime.child();
        let seeing = cancel.clone();
        self.scheduler.spawn_reading(
            first,
            Priority::Normal,
            "proposal-seen",
            cancel,
            move || {
                let Some(app) = weak.upgrade() else { return };
                let plan = op::seen::see(plan, &seeing);
                app.offer(plan);
            },
        );
    }

    /// Offer a plan seen already for review, and wake the UI.
    fn offer(&self, plan: Plan) {
        self.proposals.lock().push(plan);
        self.wake();
    }

    /// Offer `plan` for review, and learn what the user made of it: how it
    /// applied, or that it was dismissed (`Verdict`). An agent's plan,
    /// whose tool answers once the user has (ADR-043). The receiver ends
    /// unanswered if the window closes first.
    pub fn propose_awaiting(&self, plan: Plan) -> crossbeam_channel::Receiver<crate::op::Verdict> {
        let (reply, verdict) = crossbeam_channel::bounded(1);
        self.executor.watch(plan.id, reply);
        self.propose(plan);
        verdict
    }

    /// The user dismissed the proposal `id` (the review's Cancel): the one
    /// waiting for it, if any, hears so.
    pub fn dismissed(&self, id: crate::op::PlanId) {
        self.executor.dismiss(id);
    }

    /// Ask the user something the window shows like a proposal, Allow or
    /// Deny: an agent's call of a command that acts without a plan
    /// (ADR-044). The receiver hears the answer; it ends unanswered if
    /// the window closes, and whoever stops waiting `withdraw`s it.
    pub fn ask(
        &self,
        title: impl Into<Words>,
        detail: impl Into<Words>,
    ) -> (u64, crossbeam_channel::Receiver<bool>) {
        self.ask_as(Asker::Agent, title, detail)
    }

    /// [`App::ask`], for `asker`.
    pub fn ask_as(
        &self,
        asker: Asker,
        title: impl Into<Words>,
        detail: impl Into<Words>,
    ) -> (u64, crossbeam_channel::Receiver<bool>) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (reply, answer) = crossbeam_channel::bounded(1);
        self.answers.lock().insert(id, reply);
        self.questions.lock().push((
            asking_pane(),
            Question {
                id,
                title: title.into(),
                detail: detail.into(),
                asker,
            },
        ));
        self.wake();
        (id, answer)
    }

    /// Ask the window what becomes of the names the plan titled so found
    /// taken: the receiver hears the answer, `None` for Cancel; it ends
    /// unanswered if the window closes.
    pub fn ask_clashes(
        &self,
        title: impl Into<crate::words::Words>,
        clashes: Vec<op::clash::Clash>,
    ) -> crossbeam_channel::Receiver<Option<op::clash::Answer>> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (reply, answer) = crossbeam_channel::bounded(1);
        self.settled.lock().insert(id, reply);
        self.clashes.lock().push((
            asking_pane(),
            ClashQuestion {
                id,
                title: title.into(),
                clashes,
            },
        ));
        self.wake();
        answer
    }

    /// The names found taken since the last call, oldest first.
    pub fn take_clash_questions(&self) -> Vec<ClashQuestion> {
        untagged(std::mem::take(&mut *self.clashes.lock()))
    }

    /// The names found taken since the last call that `to` finds a window
    /// for, oldest first, each with it (see `take_questions_to`).
    pub fn take_clash_questions_to<W>(
        &self,
        to: impl Fn(Option<PaneId>) -> Option<W>,
    ) -> Vec<(W, ClashQuestion)> {
        take_to(&self.clashes, to)
    }

    /// The user answered the clashes `id`, `None` for Cancel: whether the
    /// plan still waited.
    pub fn answer_clashes(&self, id: u64, answer: Option<op::clash::Answer>) -> bool {
        let reply = self.settled.lock().remove(&id);
        reply.is_some_and(|reply| reply.send(answer).is_ok())
    }

    /// Ask the window for what only the user knows (an archive's
    /// password): `title` the question, `accept` its button's verb. The
    /// receiver hears the answer, `None` for Cancel; it ends unanswered if
    /// the window closes, and whoever stops waiting `withdraw_secret`s it.
    pub fn ask_secret(
        &self,
        title: impl Into<Words>,
        accept: impl Into<Words>,
    ) -> (u64, crossbeam_channel::Receiver<Option<SecretAnswer>>) {
        self.ask_secret_as(SecretQuestion {
            id: 0,
            title: title.into(),
            accept: accept.into(),
            placeholder: password(),
            keeping: None,
            remember: false,
        })
    }

    /// [`App::ask_secret`] for a server's password, which the window offers
    /// to keep in the desktop's keyring (ADR-082): the answer says whether
    /// the user asked for it, and the asker keeps it once it served.
    pub fn ask_password(
        &self,
        title: impl Into<Words>,
        accept: impl Into<Words>,
    ) -> (u64, crossbeam_channel::Receiver<Option<SecretAnswer>>) {
        self.ask_secret_as(SecretQuestion {
            id: 0,
            title: title.into(),
            accept: accept.into(),
            placeholder: password(),
            keeping: None,
            remember: true,
        })
    }

    /// [`App::ask_secret`] for an encrypted volume's passphrase, which the
    /// window offers to keep in the desktop's keyring (ADR-088) where
    /// `keeping` says what keeping it means (under Remember, while it is
    /// on): the answer says whether the user asked for it, and the asker
    /// keeps it once it unlocked the volume.
    pub fn ask_passphrase(
        &self,
        title: impl Into<Words>,
        accept: impl Into<Words>,
        keeping: Option<Words>,
    ) -> (u64, crossbeam_channel::Receiver<Option<SecretAnswer>>) {
        self.ask_secret_as(SecretQuestion {
            id: 0,
            title: title.into(),
            accept: accept.into(),
            placeholder: words!(
                app_passphrase = "Passphrase",
                note = "What the empty field asking for an encrypted volume's passphrase says."
            ),
            remember: keeping.is_some(),
            keeping,
        })
    }

    /// Ask `question`, numbered here.
    fn ask_secret_as(
        &self,
        question: SecretQuestion,
    ) -> (u64, crossbeam_channel::Receiver<Option<SecretAnswer>>) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (reply, answer) = crossbeam_channel::bounded(1);
        self.secret_replies.lock().insert(id, reply);
        self.secrets
            .lock()
            .push((asking_pane(), SecretQuestion { id, ..question }));
        self.wake();
        (id, answer)
    }

    /// What steps asked of the user since the last call, oldest first.
    pub fn take_secret_questions(&self) -> Vec<SecretQuestion> {
        untagged(std::mem::take(&mut *self.secrets.lock()))
    }

    /// What was asked of the user that only they know since the last call
    /// that `to` finds a window for, oldest first, each with it (see
    /// `take_questions_to`).
    pub fn take_secret_questions_to<W>(
        &self,
        to: impl Fn(Option<PaneId>) -> Option<W>,
    ) -> Vec<(W, SecretQuestion)> {
        take_to(&self.secrets, to)
    }

    /// The user answered the question `id`, `None` for Cancel: whether
    /// the step still waited.
    pub fn answer_secret(&self, id: u64, answer: Option<SecretAnswer>) -> bool {
        let reply = self.secret_replies.lock().remove(&id);
        reply.is_some_and(|reply| reply.send(answer).is_ok())
    }

    /// Whether the step that asked `id` still waits for its answer: one
    /// cancelled meanwhile withdrew it.
    pub fn secret_waits(&self, id: u64) -> bool {
        self.secret_replies.lock().contains_key(&id)
    }

    /// The step that asked `id` stopped waiting (its plan cancelled): an
    /// answer goes nowhere, and a question not taken yet is not shown.
    pub fn withdraw_secret(&self, id: u64) {
        self.secret_replies.lock().remove(&id);
        self.secrets.lock().retain(|(_, q)| q.id != id);
        // The window closes its prompt if it shows it already.
        self.wake();
    }

    /// Questions asked since the last call, oldest first.
    pub fn take_questions(&self) -> Vec<Question> {
        untagged(std::mem::take(&mut *self.questions.lock()))
    }

    /// The questions asked since the last call that `to` finds a window
    /// for, oldest first, each with it: `to` is handed the pane whose
    /// window asked each (`asking_in`), `None` for what no window asked
    /// (an agent's call, a script's, work of its own), and a question it
    /// finds none for waits for the next call. A question goes to the
    /// window whose action asked it, another program's dialog's too: the
    /// user's answer to what the user did there (ADR-144, 1).
    pub fn take_questions_to<W>(
        &self,
        to: impl Fn(Option<PaneId>) -> Option<W>,
    ) -> Vec<(W, Question)> {
        take_to(&self.questions, to)
    }

    /// The user answered the question `id`: whether anyone still waited.
    pub fn answer(&self, id: u64, allowed: bool) -> bool {
        let reply = self.answers.lock().remove(&id);
        reply.is_some_and(|reply| reply.send(allowed).is_ok())
    }

    /// Whoever asked `id` stopped waiting: an answer goes nowhere, and a
    /// question the window has not taken yet is not shown.
    pub fn withdraw(&self, id: u64) {
        self.answers.lock().remove(&id);
        self.questions.lock().retain(|(_, q)| q.id != id);
        // The window lets go of one it shows already.
        self.wake();
    }

    /// Whether anyone still waits for the answer to `id`.
    pub fn awaited(&self, id: u64) -> bool {
        self.answers.lock().contains_key(&id)
    }

    /// The user pressed a key or a button in a window: one store, from
    /// the window's handler, nothing else (ADR-092, 2).
    pub fn note_input(&self) {
        let now = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.last_input
            .store(now.max(1), std::sync::atomic::Ordering::Relaxed);
    }

    /// How long since the user last used a window of this program; `None`
    /// before they did.
    pub fn since_input(&self) -> Option<std::time::Duration> {
        let at = self.last_input.load(std::sync::atomic::Ordering::Relaxed);
        (at != 0).then(|| {
            let now = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
            std::time::Duration::from_millis(now.saturating_sub(at))
        })
    }

    /// What the exclusions keep from the index (`exclusions::Role::Index`,
    /// ADR-125), with what a walk always leaves out: what the harvest's
    /// scope reads, taken when a run starts.
    pub fn left_out_of_index(&self) -> Arc<crate::walks::LeftOut> {
        Arc::new(crate::walks::LeftOut::ruled(
            self.catalog().rule(crate::exclusions::Role::Index),
        ))
    }

    /// The folders whose files never leave this machine, as the settings
    /// say now (`permissions::Privacy`), and the encrypted volumes open; a
    /// path on a remote looked at in its lane.
    pub fn privacy(&self) -> crate::permissions::Privacy {
        let now = self.ruled();
        let privacy = {
            let mut kept = self.private.lock();
            match kept.as_ref() {
                Some((at, privacy)) if *at == now => privacy.clone(),
                _ => {
                    let privacy = crate::permissions::Privacy::ruled(
                        self.catalog().rule(crate::exclusions::Role::Agents),
                    );
                    *kept = Some((now, privacy.clone()));
                    privacy
                }
            }
        };
        privacy
            .looked_at_by(self.scheduler.clone())
            .with_volumes(Arc::clone(self.cache.keeper()))
    }

    /// What the rules are made from now.
    fn ruled(&self) -> Ruled {
        (self.settings.revision(), crate::environment::generation())
    }

    /// The exclusions as the settings say them now, the variables their
    /// paths start from asked of the login shell where they were not.
    fn catalog(&self) -> crate::exclusions::Catalog {
        let catalog = crate::exclusions::Catalog::of(&self.settings);
        crate::environment::want(&catalog.variables());
        catalog
    }

    /// What a walk below a folder leaves out (`walks`, ADR-125), as the
    /// settings say now: taken when a walk starts, read again only once
    /// the settings changed. A plugin is not told when a `core` setting
    /// changes, so what it made of a walk keys on the answer's
    /// [`fingerprint`](crate::walks::LeftOut::fingerprint).
    pub fn left_out(&self) -> Arc<crate::walks::LeftOut> {
        let now = self.ruled();
        let mut kept = self.left_out.lock();
        if let Some((at, rule)) = kept.as_ref()
            && *at == now
        {
            return Arc::clone(rule);
        }
        let rule = Arc::new(crate::walks::LeftOut::ruled(
            self.catalog().rule(crate::exclusions::Role::Searches),
        ));
        *kept = Some((now, Arc::clone(&rule)));
        rule
    }

    /// The entries of `pane` an agent's call must not count (ADR-044):
    /// while one runs on this thread (`permissions::as_agent`), those the
    /// pane lists, shows or holds selected that are in a private folder; none
    /// otherwise, at no cost. A command that answers what it counted or
    /// gathered of a pane's entries (how many, their tags, their dates)
    /// leaves these out. A file whose path the pane cannot say is left
    /// out too: what cannot be checked is never counted public. A place (a
    /// tag) is no file and is counted. It reads markers from the disk,
    /// outside the workspace's lock: ask before taking it.
    pub fn withheld(&self, pane: PaneId) -> std::collections::HashSet<EntryId> {
        let Some(privacy) = crate::permissions::agent_call() else {
            return std::collections::HashSet::new();
        };
        let paths: Vec<(EntryId, Option<PathBuf>)> = {
            let ws = self.workspace.read();
            let Some(p) = ws.pane(pane) else {
                return std::collections::HashSet::new();
            };
            p.order()
                .iter()
                .copied()
                .chain(p.listing.ids())
                .chain(p.selection.iter())
                .collect::<std::collections::HashSet<_>>()
                .into_iter()
                .filter(|id| !id.is_place())
                .map(|id| (id, p.path_of(id)))
                .collect()
        };
        let mut check = privacy.checker();
        paths
            .into_iter()
            .filter(|(_, path)| path.as_ref().is_none_or(|path| check.holds(path)))
            .map(|(id, _)| id)
            .collect()
    }

    /// Plans proposed since the last call, oldest first.
    pub fn take_proposals(&self) -> Vec<Plan> {
        std::mem::take(&mut *self.proposals.lock())
    }

    /// Number of plans waiting for review.
    pub fn pending_proposals(&self) -> usize {
        self.proposals.lock().len()
    }

    /// Whether something waits for the window to ask the user, untaken: a
    /// question, names taken, a password, a form, a proposal. While no
    /// window is up (ADR-115) they wait for the next one.
    pub fn waits_for_answer(&self) -> bool {
        !self.questions.lock().is_empty()
            || !self.clashes.lock().is_empty()
            || !self.secrets.lock().is_empty()
            || self.forms.waiting()
            || !self.proposals.lock().is_empty()
    }

    /// A weak handle for background work that outlives a command handler's
    /// `&App` (upgrade before use; `None` once the app is gone).
    pub fn weak(&self) -> std::sync::Weak<App> {
        self.weak.clone()
    }

    /// Queue a message for the UI (errors from background work, results
    /// worth a status line) and wake it.
    pub fn notify(&self, level: NotifyLevel, text: impl Into<Words>) {
        self.queue_notice(level, text.into(), None, Vec::new());
    }

    /// Like [`App::notify`], with a button that runs `command`.
    pub fn notify_with_action(
        &self,
        level: NotifyLevel,
        text: impl Into<Words>,
        label: impl Into<Words>,
        command: Invocation,
    ) {
        self.queue_notice(
            level,
            text.into(),
            None,
            vec![NotifyAction {
                label: label.into(),
                command,
                answers: true,
            }],
        );
    }

    /// Like [`App::notify`], with `actions` as its buttons, said for the
    /// plugin `owner` (ADR-142 4: off, a plugin says nothing): refused while
    /// it is off, and gone with it when it is turned off, queued or shown,
    /// its words no longer said nor its buttons run.
    pub fn notify_from(
        &self,
        owner: &str,
        level: NotifyLevel,
        text: impl Into<Words>,
        actions: Vec<NotifyAction>,
    ) {
        self.queue_notice(level, text.into(), Some(owner), actions);
    }

    /// Queue a notice that is timed, `owner`'s where one says it, and wake
    /// the UI. It is said in the window whose action said it
    /// (`asking_pane`, `take_notifications_to`). An owner's gate is read
    /// under the queue's lock, which the withdrawal takes after closing it.
    fn queue_notice(
        &self,
        level: NotifyLevel,
        text: Words,
        owner: Option<&str>,
        actions: Vec<NotifyAction>,
    ) {
        {
            let mut queued = self.notifications.lock();
            if owner.is_some_and(|owner| !self.registry.gate().is_open(owner)) {
                return;
            }
            queued.push((
                asking_pane(),
                Notification {
                    level,
                    text,
                    setting: None,
                    actions,
                    stays: false,
                    owner: owner.map(str::to_owned),
                    question: None,
                },
            ));
        }
        self.wake();
    }

    /// Ask something that may wait for the user (ADR-142: whether to be
    /// told of new versions) in a toast that stays until one of `buttons`
    /// that answers is pressed (a link, `NotifyAction::answers` false,
    /// leaves it up) or it is closed: never a dialog, nothing timed. What
    /// is said meanwhile is drawn over it, and it comes back once that
    /// goes. Closed unanswered, nothing ran: its owner may ask again
    /// another time.
    ///
    /// `owner` is the plugin asking, one question at a time: asked again,
    /// the question replaces the one it asked before, queued or shown.
    /// Turned off, it asks nothing, and what it asked goes. Its gate is
    /// read under the queue's lock, which the withdrawal takes after
    /// closing it. Answered or made moot elsewhere, its owner takes it
    /// back (`App::take_back_question`).
    ///
    /// The question waits for a window of the user's own (ADR-141, 8): ask
    /// it, and count it asked, only at a look of one (`looked_at_own`),
    /// never at a look of another program's dialog, where it would wait
    /// unseen and go with a skwir started for that dialog.
    pub fn ask_quietly(&self, owner: &str, text: impl Into<Words>, buttons: Vec<NotifyAction>) {
        self.ask_standing(owner, text.into(), buttons, None);
    }

    /// [`App::ask_quietly`], and `counted` once a window first draws the
    /// question, on a worker: a question asked once counts itself asked
    /// then (ADR-153, 5), not as it is queued, where it may wait behind
    /// another's, or beneath what is said, and go unseen with its window.
    /// Never, where it is taken back, asked again or its owner turned off
    /// before it is drawn.
    pub fn ask_quietly_counted(
        &self,
        owner: &str,
        text: impl Into<Words>,
        buttons: Vec<NotifyAction>,
        counted: impl FnOnce(&App) + Send + 'static,
    ) {
        self.ask_standing(owner, text.into(), buttons, Some(Box::new(counted)));
    }

    /// A window drew `owner`'s `question` (`Notification::question`) for
    /// the first time: what its asker does then (`ask_quietly_counted`)
    /// runs, once, on a worker. Nothing for a question that no longer
    /// stands or does nothing then.
    pub fn question_drawn(&self, owner: &str, question: u64) {
        let counted = {
            let mut asked = self.asked_quietly.lock();
            match asked.counted.remove(owner) {
                Some((id, counted)) if id == question => Some(counted),
                Some(other) => {
                    asked.counted.insert(owner.to_owned(), other);
                    None
                }
                None => None,
            }
        };
        let Some(counted) = counted else { return };
        let weak = self.weak();
        self.scheduler.spawn(
            Priority::Normal,
            "question-drawn",
            self.lifetime().child(),
            move || {
                if let Some(app) = weak.upgrade() {
                    counted(&app);
                }
            },
        );
    }

    fn ask_standing(
        &self,
        owner: &str,
        text: Words,
        buttons: Vec<NotifyAction>,
        counted: Option<Counted>,
    ) {
        {
            let mut queued = self.notifications.lock();
            if !self.registry.gate().is_open(owner) {
                return;
            }
            let mut asked = self.asked_quietly.lock();
            asked.asked += 1;
            let question = asked.asked;
            asked.standing.insert(owner.to_owned(), question);
            match counted {
                Some(counted) => {
                    asked.counted.insert(owner.to_owned(), (question, counted));
                }
                None => {
                    asked.counted.remove(owner);
                }
            }
            // The one it asked before, not yet taken by a window, goes; one
            // a window shows goes at its next sync (`question_stands`).
            queued.retain(|(_, n)| !(n.stays && n.owner.as_deref() == Some(owner)));
            queued.push((
                asking_pane(),
                Notification {
                    level: NotifyLevel::Info,
                    text,
                    setting: None,
                    actions: buttons,
                    stays: true,
                    owner: Some(owner.to_owned()),
                    question: Some(question),
                },
            ));
        }
        self.wake();
    }

    /// `owner` takes back what it asked (`ask_quietly`), answered or made
    /// moot elsewhere (a setting chosen, a copy its system now updates): it
    /// goes from the queue at once, and from the window that shows it at
    /// its next sync, which this wakes; its buttons, pressed meanwhile, run
    /// nothing. Nothing where it asked nothing.
    pub fn take_back_question(&self, owner: &str) {
        {
            let mut queued = self.notifications.lock();
            queued.retain(|(_, n)| !(n.stays && n.owner.as_deref() == Some(owner)));
            let mut asked = self.asked_quietly.lock();
            asked.counted.remove(owner);
            if asked.standing.remove(owner).is_none() {
                return;
            }
        }
        self.wake();
    }

    /// Whether `owner`'s `question` (`Notification::question`) still
    /// stands: its owner on, and neither taken back nor asked again since.
    /// The window asks it at each sync, and before running a button of it.
    pub fn question_stands(&self, owner: &str, question: u64) -> bool {
        self.registry.gate().is_open(owner)
            && self
                .asked_quietly
                .lock()
                .standing
                .get(owner)
                .is_some_and(|standing| *standing == question)
    }

    /// Say what a user's edit did, with `inverse` as its Undo, or its Redo
    /// when the edit was itself an undo (`undo`): how an edit made outside a
    /// plan answers (a bookmark, a saved search, a pinned tag, a default
    /// application), `inverse` carrying `!undo` for the next turn.
    pub fn notify_undoable(&self, text: impl Into<Words>, undo: bool, inverse: Invocation) {
        self.notify_with_action(
            NotifyLevel::Done,
            text,
            if undo {
                words!(
                    app_toast_redo = "Redo",
                    note = "A button on a message saying what an edit did: does it again."
                )
            } else {
                words!(
                    app_toast_undo = "Undo",
                    note = "A button on a message saying what an edit did: takes it back."
                )
            },
            inverse,
        );
    }

    /// Like [`App::notify`], pointing at the setting that fixes the problem.
    pub fn notify_about_setting(&self, level: NotifyLevel, text: impl Into<Words>, key: &str) {
        self.notifications.lock().push((
            asking_pane(),
            Notification {
                level,
                text: text.into(),
                setting: Some(key.into()),
                actions: Vec::new(),
                stays: false,
                owner: None,
                question: None,
            },
        ));
        self.wake();
    }

    /// Messages queued since the last call, oldest first.
    pub fn take_notifications(&self) -> Vec<Notification> {
        untagged(std::mem::take(&mut *self.notifications.lock()))
    }

    /// The messages queued since the last call that `to` finds a window
    /// for, oldest first, each with it: `to` is handed the pane whose
    /// window's action said each (`asking_in`), `None` for what no window
    /// said (an agent's call, a script's, work of its own), and whether it
    /// stays (`Notification::stays`). What the user did in a window is said
    /// there, another program's dialog's too, where its Undo runs (ADR-144,
    /// 2); a question that stays waits for a window of the user's own
    /// (ADR-141, 8). One it finds none for waits for the next call, in its
    /// order.
    pub fn take_notifications_to<W>(
        &self,
        to: impl Fn(Option<PaneId>, bool) -> Option<W>,
    ) -> Vec<(W, Notification)> {
        let mut queued = self.notifications.lock();
        let mut taken = Vec::new();
        let mut left = Vec::new();
        for (pane, said) in queued.drain(..) {
            match to(pane, said.stays) {
                Some(window) => taken.push((window, said)),
                None => left.push((pane, said)),
            }
        }
        *queued = left;
        taken
    }

    /// What a command acts on: the entries it names (a surface acting on
    /// what it showed: Properties, the tag editor; a script or an agent, which
    /// names files rather than select them, ADR-043), else the selection
    /// of `pane`, the active one when `None`. Every command that acts on
    /// entries asks this, so each can be given them. None at all is
    /// [`NothingSelected`](crate::command::NothingSelected), which a
    /// surface answers as the hint it is.
    ///
    /// # Errors
    /// Nothing named or selected, or an entry named by a relative path or
    /// one that leads nowhere (`EntryArg::into_ref`).
    pub fn targets(
        &self,
        pane: Option<PaneId>,
        entries: Vec<op::EntryArg>,
    ) -> anyhow::Result<Vec<EntryRef>> {
        let entries = if entries.is_empty() {
            self.selected_refs(self.pane_or_active(pane))
        } else {
            op::EntryArg::refs(entries)?
        };
        if entries.is_empty() {
            Err(crate::command::NothingSelected.into())
        } else {
            Ok(entries)
        }
    }

    /// [`App::targets`], each with how its type is told, as
    /// [`App::selected_typed`] gives the selection's: an entry the pane
    /// lists is typed from memory, any other stat-ed as a listing would
    /// (`fs::stat_path`, which reads: one named by a script or an agent,
    /// on its thread), one gone by its name.
    ///
    /// # Errors
    /// As [`App::targets`].
    pub fn targets_typed(
        &self,
        pane: Option<PaneId>,
        entries: Vec<op::EntryArg>,
    ) -> anyhow::Result<Vec<(EntryRef, crate::Typed)>> {
        let pane = self.pane_or_active(pane);
        if entries.is_empty() {
            let typed = self.selected_typed(pane);
            if typed.is_empty() {
                return Err(crate::command::NothingSelected.into());
            }
            return Ok(typed);
        }
        let refs = op::EntryArg::refs(entries)?;
        let listed: Vec<Option<crate::Typed>> = {
            let ws = self.workspace.read();
            let p = ws.pane(pane);
            refs.iter()
                .map(|r| Some(p?.entry_at(r.id, &r.path)?.typed()))
                .collect()
        };
        Ok(refs
            .into_iter()
            .zip(listed)
            .map(|(r, listed)| {
                let typed = listed.unwrap_or_else(|| crate::fs::typed_path(&r.path));
                (r, typed)
            })
            .collect())
    }

    /// What deleting the selection of `pane` would leave on the disk,
    /// its files having names elsewhere (`entry::kept_by_other_names`),
    /// from what its listings know: `None` while one is not stat-ed.
    pub fn selection_kept(&self, pane: PaneId) -> Option<crate::entry::Kept> {
        let ws = self.workspace.read();
        let p = ws.pane(pane)?;
        crate::entry::kept_by_other_names(chosen(p).iter().filter_map(|id| p.entry(id)))
    }

    /// Entry references for the current selection of a pane, in selection order.
    pub fn selected_refs(&self, pane: PaneId) -> Vec<EntryRef> {
        let refs = {
            let ws = self.workspace.read();
            let Some(p) = ws.pane(pane) else {
                return Vec::new();
            };
            chosen(p)
                .iter()
                .filter_map(|id| {
                    let only = p.entry(id).is_some_and(Entry::is_only_name);
                    Some(EntryRef::new(id.file, p.path_of(id)?).with_only_name(only))
                })
                .collect()
        };
        Self::unwithheld(refs, |r| &r.path)
    }

    /// `items` without those in a private folder while an agent's call
    /// runs on this thread (`permissions::as_agent`): what the selection
    /// hands a command is what an agent may name. As is, at no cost,
    /// otherwise. Reads markers: never under the workspace's lock.
    fn unwithheld<T>(mut items: Vec<T>, path: impl Fn(&T) -> &Path) -> Vec<T> {
        if let Some(privacy) = crate::permissions::agent_call() {
            let mut check = privacy.checker();
            items.retain(|item| !check.holds(path(item)));
        }
        items
    }

    /// `selected_refs`, each with how its type is told (`Entry::typed`: a
    /// link by what it leads to, a folder or a pipe whatever its name, a
    /// package as one), as the listings know it: for a caller that may
    /// not touch the disk. One the pane no longer lists is typed by its
    /// name. A worker holding only a path asks `fs::typed_path`.
    pub fn selected_typed(&self, pane: PaneId) -> Vec<(EntryRef, crate::Typed)> {
        let typed = {
            let ws = self.workspace.read();
            let Some(p) = ws.pane(pane) else {
                return Vec::new();
            };
            chosen(p)
                .iter()
                .filter_map(|id| {
                    let path = p.path_of(id)?;
                    let entry = p.entry(id);
                    let typed = match entry {
                        Some(e) => e.typed(),
                        None => crate::fs::typed_by_name(&path),
                    };
                    let only = entry.is_some_and(Entry::is_only_name);
                    Some((EntryRef::new(id.file, path).with_only_name(only), typed))
                })
                .collect()
        };
        Self::unwithheld(typed, |(r, _)| &r.path)
    }

    /// Read the entries a view lent `pane` (`Pane::lend`, ADR-116) as a
    /// listing reads its own, by their paths, a job for each lane (a
    /// server that stopped answering holds its own alone), and give the
    /// pane what was read, as of the version `asked` (`Pane::lent_paths`):
    /// a loan lent again since, seen otherwise, is not taken for it. Lent
    /// entries are no location's, so the pane is their listing; ended
    /// with the pane's location.
    fn read_lent(
        &self,
        pane: PaneId,
        (items, asked): (Vec<(EntryId, PathBuf)>, u64),
        priority: Priority,
    ) {
        if items.is_empty() {
            return;
        }
        let Some(cancel) = self
            .workspace
            .read()
            .pane(pane)
            .map(crate::workspace::Pane::location_lifetime)
        else {
            return;
        };
        let (weak, metadata, scheduler) = (
            self.weak(),
            Arc::clone(&self.metadata),
            self.scheduler.clone(),
        );
        let lanes = cancel.clone();
        // By their paths, links on the way followed: an id is the entry's
        // own, a link's itself, never what reading it reaches.
        self.scheduler.split_reading(
            items,
            |(_, path)| (path.as_path(), None),
            lanes,
            move |lane, items| {
                let app = weak.clone();
                let metadata = Arc::clone(&metadata);
                let token = cancel.clone();
                scheduler.spawn_in(lane, priority, "read-lent", cancel.clone(), move || {
                    let mut answered = crate::hashing::Set::default();
                    let mut found_all = Vec::new();
                    let mut gone_all = Vec::new();
                    let read = crate::fs::read_paths(&items, &metadata, &token, |found, gone| {
                        answered.extend(found.iter().map(|e| e.id).chain(gone.iter().copied()));
                        found_all.extend(found);
                        gone_all.extend(gone);
                    });
                    let Some(app) = app.upgrade() else { return };
                    if !read || token.is_cancelled() {
                        return;
                    }
                    let unread: Vec<EntryId> = items
                        .iter()
                        .map(|(id, _)| *id)
                        .filter(|id| !answered.contains(id))
                        .collect();
                    let changed = app
                        .workspace
                        .write()
                        .pane_mut(pane)
                        .is_some_and(|p| p.lent_read(found_all, &gone_all, &unread, asked));
                    if changed {
                        app.wake();
                    }
                });
            },
        );
    }

    /// Open the listings of the folders `pane` opened in place that are not
    /// open yet. Opening only enqueues, like `open_location`.
    pub fn open_expanded(&self, pane: PaneId) {
        let missing = match self.workspace.write().pane_mut(pane) {
            Some(p) => p.take_unopened(),
            None => return,
        };
        for (location, asker) in missing {
            // Opened for an agent's call (a walk of the Folders pane goes on
            // after it): opened as that call, which checks what it opens.
            let agents = asker.is_some();
            let opened = match asker {
                Some(asker) => {
                    crate::permissions::as_agent(asker, || self.open_for(pane, &location))
                }
                None => self.open_for(pane, &location),
            };
            match opened {
                Ok(open) => {
                    let listing = self.new_listing(&location);
                    let mut ws = self.workspace.write();
                    // A column in its own folder's order (ADR-132).
                    let order = ws.order_of(pane, &location);
                    if let Some(p) = ws.pane_mut(pane) {
                        p.add_kept(open, listing, order);
                    }
                }
                Err(error) => {
                    tracing::warn!(%location, "cannot open in place: {error:#}");
                    // Refused to an agent: closed, not opened later as the
                    // user's.
                    if agents && let Some(p) = self.workspace.write().pane_mut(pane) {
                        p.refused_in_place(&location);
                    }
                }
            }
        }
    }

    /// Let go of everything under `path` before its volume is unmounted
    /// (ADR-149, amended), by Skwir or by another program that announced
    /// it: an open listing holds its directory, and the kernel refuses to
    /// unmount a volume anything holds. What a pane holds there that can
    /// be read by its path from now on (a folder's listing,
    /// `OpenLocation::hold_nothing`) stays shown, saying so once the volume
    /// goes and coming back with it; what cannot goes: a pane showing it to
    /// `to`, a folder kept beside the one shown or opened in place closes,
    /// and so does a search left there, whose walk goes on (ADR-166).
    /// The windows let go of what shows a file there (a document's or an
    /// archive's helper, what plays, the terminal's shell) for a while
    /// (`letting_go`). The listings let go of their directories on a
    /// worker, a moment later; a dormant pane holds nothing but the
    /// searches it left and what still measures what it showed (Usage),
    /// which end there.
    pub fn release(&self, path: &Path, to: &Location) -> anyhow::Result<()> {
        let under = |open: &Arc<dyn crate::location::OpenLocation>| {
            open.holds()
                .or_else(|| open.location().path())
                .is_some_and(|held| held.starts_with(path))
        };
        // Whatever its scheme: a trashed folder there is listed by the
        // folder's own listing (`OpenLocation::holds`).
        let (shown, kept): (Vec<_>, Vec<_>) = {
            let ws = self.workspace.read();
            let shown = ws
                .panes()
                .iter()
                .filter_map(|p| Some((p.id, p.open.clone()?)))
                .filter(|(_, open)| under(open))
                .collect();
            let kept = ws
                .panes()
                .iter()
                .flat_map(|p| {
                    p.held_open()
                        .into_iter()
                        .filter(|open| {
                            under(open) && p.open.as_ref().is_none_or(|o| !Arc::ptr_eq(o, open))
                        })
                        .map(move |open| (p.id, open))
                })
                .collect();
            (shown, kept)
        };
        // Outside the lock: a location's own code.
        for (pane, open) in shown {
            if !open.hold_nothing() {
                self.navigate(pane, to)?;
            }
        }
        let closing: Vec<(PaneId, Location)> = kept
            .into_iter()
            .filter(|(_, open)| !open.hold_nothing())
            .map(|(pane, open)| (pane, open.location().clone()))
            .collect();
        {
            let mut ws = self.workspace.write();
            for p in ws.panes_mut() {
                let gone: Vec<&Location> = closing
                    .iter()
                    .filter(|(pane, _)| *pane == p.id)
                    .map(|(_, location)| location)
                    .collect();
                p.release_left_under(path, |location| gone.contains(&location));
            }
        }
        self.announce_letting_go(path);
        // What was asked unasked there (thumbnails) stops reading it.
        self.thumbnails.cancel_under(path);
        // A stopped plan's partial kept for Retry holds the volume busy.
        self.executor.let_go_under(path);
        self.wake();
        Ok(())
    }

    /// Say that the volume at `point` is about to be let go of: for
    /// [`LETTING_GO`], what shows a file there lets go of it (`letting_go`),
    /// and the windows are woken then, to show again what they let go of
    /// where the volume stayed (its unmount refused).
    fn announce_letting_go(&self, point: &Path) {
        let until = std::time::Instant::now() + LETTING_GO;
        {
            let mut letting = self.letting.lock();
            letting
                .0
                .retain(|(at, ends)| at != point && *ends > std::time::Instant::now());
            letting.0.push((point.to_path_buf(), until));
            letting.1 += 1;
        }
        let weak = self.weak();
        let _ = std::thread::Builder::new()
            .name("skwir-letting-go".into())
            .spawn(move || {
                std::thread::sleep(LETTING_GO);
                if let Some(app) = weak.upgrade() {
                    app.letting.lock().1 += 1;
                    app.wake();
                }
            });
    }

    /// Whether `path` is on a volume about to be let go of (`release`):
    /// nothing of it is read to be shown meanwhile.
    pub fn letting_go(&self, path: &Path) -> bool {
        let now = std::time::Instant::now();
        self.letting
            .lock()
            .0
            .iter()
            .any(|(point, until)| *until > now && path.starts_with(point))
    }

    /// The volumes about to be let go of (`release`), and what moves as
    /// one is announced or ends: what the windows compare.
    pub fn letting_go_now(&self) -> (Vec<PathBuf>, u64) {
        let now = std::time::Instant::now();
        let letting = self.letting.lock();
        (
            letting
                .0
                .iter()
                .filter(|(_, until)| *until > now)
                .map(|(point, _)| point.clone())
                .collect(),
            letting.1,
        )
    }

    /// Open or close folders of the tree of what a search found, when
    /// the pane shows one: nothing is listed for it.
    fn fold_found_tree(&self, pane: PaneId, a: &ExpandArgs) -> bool {
        let mut ws = self.workspace.write();
        let Some(p) = ws.pane_mut(pane).filter(|p| p.is_found_tree()) else {
            return false;
        };
        let ids: Vec<EntryId> = if a.ids.is_empty() {
            p.selection.iter().collect()
        } else {
            a.ids.clone()
        };
        let mut moved = false;
        for id in ids {
            let open = p.is_open_at(id);
            moved |= match a.mode {
                ExpandMode::Expand => p.fold(id, false),
                ExpandMode::Toggle => p.fold(id, open),
                ExpandMode::Collapse => p.fold(id, true),
                ExpandMode::CollapseAll => false,
            };
        }
        if moved {
            p.end_folding();
        }
        true
    }

    /// Whether `pane`'s view draws its groups' headings (ADR-131, 2): only
    /// then does a folded group's heading stand for its entries, which
    /// leave the order (`Pane::set_folds_drawn`); under any other view,
    /// every file is shown.
    pub fn set_folds_drawn(&self, pane: PaneId, drawn: bool) {
        let moved = self
            .workspace
            .write()
            .pane_mut(pane)
            .is_some_and(|p| p.set_folds_drawn(drawn));
        if moved {
            self.wake();
        }
    }

    /// Show a search in `pane` as the tree of its folders, or as it comes.
    pub fn set_found_as_tree(&self, pane: PaneId, wanted: bool) {
        let moved = self
            .workspace
            .write()
            .pane_mut(pane)
            .is_some_and(|p| p.set_found_as_tree(wanted));
        if moved {
            self.wake();
        }
    }

    /// What `pane`'s view shows that is read on demand (ADR-131): read for
    /// its files as what its sort reads (`Pane::show_fields`), from the
    /// next pump on.
    pub fn show_fields(&self, pane: PaneId, fields: &[&'static str]) {
        let moved = self
            .workspace
            .write()
            .pane_mut(pane)
            .is_some_and(|p| p.show_fields(fields));
        if moved {
            self.wake();
        }
    }

    /// Close every folder `pane` opened in place: what a view that does not
    /// draw them asks (only the tree does).
    pub fn collapse_all(&self, pane: PaneId) {
        let changed = self
            .workspace
            .write()
            .pane_mut(pane)
            .is_some_and(crate::workspace::Pane::collapse_all);
        if changed {
            self.wake();
        }
    }

    /// `pane`, or the active pane when `None`: what a command's optional
    /// `pane` argument means. It reads the workspace: under a guard of it
    /// already, ask the guard's `active_id` instead (a second read waits
    /// behind any writer queued between the two, forever).
    pub fn pane_or_active(&self, pane: Option<PaneId>) -> PaneId {
        pane.or_else(|| asked_now().map(|asked| asked.pane))
            .unwrap_or_else(|| self.workspace.read().active_id())
    }

    /// The location a pane shows, if it shows one: the one it showed when
    /// a command running as asked (`as_asked`) was asked of it.
    pub fn pane_location(&self, pane: PaneId) -> Option<Location> {
        if let Some(asked) = asked_now().filter(|asked| asked.pane == pane) {
            return asked.location;
        }
        self.workspace.read().pane(pane)?.location().cloned()
    }

    /// The directory a pane shows (as `pane_location` reads it), or an
    /// error a command can return as is.
    pub fn pane_dir(&self, pane: PaneId) -> anyhow::Result<PathBuf> {
        if let Some(asked) = asked_now().filter(|asked| asked.pane == pane) {
            return asked
                .location
                .as_ref()
                .and_then(Location::path)
                .ok_or_else(|| no_directory().into());
        }
        let ws = self.workspace.read();
        let p = ws.pane(pane).ok_or_else(no_pane)?;
        p.location()
            .and_then(Location::path)
            .ok_or_else(|| no_directory().into())
    }

    /// The directory what is made or put in a pane's folder goes in
    /// (ADR-154, 7: a paste, a new folder or file, a terminal here, a
    /// custom action of the folder's background): the one it shows, and
    /// the Folders pane's under its cursor (`Pane::works_in`), as it stood
    /// when a command running as asked was asked of it. Whatever else asks
    /// a pane's folder asks `pane_dir`: in the Folders pane, none.
    pub fn works_in(&self, pane: PaneId) -> anyhow::Result<PathBuf> {
        if let Some(asked) = asked_now().filter(|asked| asked.pane == pane) {
            return asked
                .works_in
                .as_ref()
                .and_then(Location::path)
                .ok_or_else(|| no_directory().into());
        }
        let ws = self.workspace.read();
        let p = ws.pane(pane).ok_or_else(no_pane)?;
        p.works_in()
            .as_ref()
            .and_then(Location::path)
            .ok_or_else(|| no_directory().into())
    }

    /// What a command asked of `pane` (else the active pane) acts on, as it
    /// stands now: its selection and cursor, the location it shows. Taken
    /// on the window's thread at the key, a copy of the selection's ids
    /// and no more, for the plan made on a worker (`as_asked`).
    pub fn asked(&self, pane: Option<PaneId>) -> Asked {
        let ws = self.workspace.read();
        let pane = pane.unwrap_or_else(|| ws.active_id());
        let p = ws.pane(pane);
        Asked {
            pane,
            selection: Arc::new(p.map(|p| p.selection.clone()).unwrap_or_default()),
            location: p.and_then(|p| p.location().cloned()),
            works_in: p.and_then(crate::workspace::Pane::works_in),
        }
    }

    /// The folder work on `pane` happens in (a terminal, a command): the
    /// one it shows, else, for a search, the shelf or the Folders pane,
    /// the one holding the selected entries (the nearest folder they
    /// share). An error a command can return as is when there is neither.
    pub fn work_dir(&self, pane: PaneId) -> anyhow::Result<PathBuf> {
        if let Ok(dir) = self.pane_dir(pane) {
            return Ok(dir);
        }
        common_parent(self.selected_refs(pane).iter().map(|r| r.path.as_path()))
            .ok_or_else(|| {
                words!(
                    app_no_work_dir = "select something, or open a folder",
                    note = "An error: an action that works in a folder (a terminal, a command) asked where the pane shows no folder and nothing is selected."
                )
                .into()
            })
    }

    /// What work reading what `pane` shows reads (ADR-077): its folder's
    /// lane as its listing found it opening it (`OpenLocation::lane`, a
    /// link on the way followed); before that, its folder, or the one
    /// holding its selection (`work_dir`), named where the work is queued;
    /// nothing where it shows neither.
    pub fn pane_reads(&self, pane: PaneId) -> crate::fs::reach::Reads {
        if let Some(lane) = self
            .with_open(pane, |_| ())
            .and_then(|(open, ())| open.lane())
        {
            return crate::fs::reach::Reads::Lane(lane);
        }
        self.work_dir(pane).map_or(
            crate::fs::reach::Reads::Nothing,
            crate::fs::reach::Reads::Path,
        )
    }

    /// A pane's open location and a snapshot taken with it, for what is
    /// asked of it without the workspace lock (`refresh`, `hydrate`: see
    /// `OpenLocation`).
    fn with_open<T>(
        &self,
        pane: PaneId,
        snapshot: impl FnOnce(&crate::workspace::Pane) -> T,
    ) -> Option<(Arc<dyn OpenLocation>, T)> {
        let ws = self.workspace.read();
        let p = ws.pane(pane)?;
        Some((Arc::clone(p.open.as_ref()?), snapshot(p)))
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.lifetime.cancel();
    }
}

// ================================================================ built-in commands

/// The nearest folder holding every one of `paths`; `None` for none.
pub fn common_parent<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Option<PathBuf> {
    let mut common: Option<PathBuf> = None;
    for path in paths {
        let parent = path.parent()?;
        common = Some(match common {
            None => parent.to_path_buf(),
            Some(so_far) => so_far
                .components()
                .zip(parent.components())
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| a)
                .collect(),
        });
    }
    common.filter(|c| !c.as_os_str().is_empty())
}

/// Arguments shared by commands that act on a pane.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct PaneArg {
    /// The pane to act on; the active pane when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<PaneId>,
}

/// `cancel_in`: the folder whose actions are cancelled.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct CancelInArgs {
    /// A folder: the actions that touch it or what it holds are cancelled.
    pub folder: crate::os_path::PathArg,
}

/// `filter`: what the names shown must hold.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct FilterArgs {
    /// The pane to act on; the active pane when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<PaneId>,
    /// Part of a name; empty or omitted shows every entry again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// `back` and `forward`: how far through the pane's history.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct HistoryArgs {
    /// The pane to act on; the active pane when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<PaneId>,
    /// How many locations to go through at once; one when omitted (a
    /// history menu jumps several).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<usize>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NavigateArgs {
    /// A path or `scheme:rest`; a path that is not UTF-8 as `{"bytes": [..]}`.
    pub location: PathArg,
    #[serde(default)]
    pub pane: Option<PaneId>,
    /// An entry of it to select once listed, by its name: what was clicked
    /// in the column of the folder it is in.
    #[serde(default, with = "crate::os_path::opt")]
    #[schemars(with = "Option<PathArg>")]
    pub select: Option<std::ffi::OsString>,
    /// Put it in place of the step the pane shows, with no step of its
    /// own: Back goes where the step before led. A location already shown
    /// is then left as it is.
    #[serde(default)]
    pub in_place: bool,
    /// Show it as it was kept (ADR-109: a saved place, a saved search):
    /// a search as its terms say, anything else filtered by `filter`
    /// alone; the pane's lens is not brought in.
    #[serde(default)]
    pub as_kept: bool,
    /// With `as_kept`: what filters it, as the `filter` command's `text`.
    #[serde(default)]
    pub filter: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SelectMode {
    #[default]
    Replace,
    Add,
    Toggle,
    /// Replace the selection with the range from the anchor to the given id,
    /// in the pane's current sort order (shift-click).
    RangeTo,
    /// Add the range from the anchor to the given id to the selection
    /// (ctrl+shift-click).
    AddRange,
    /// Move the cursor to the given id and leave the selection as it is
    /// (ctrl+arrows), so the keyboard can pick items that are not adjacent.
    Cursor,
    /// Move the cursor to the given id: a selection that follows the
    /// cursor moves with it, a picked one stays, a sweep covers up to it
    /// (a key scheme's moves, ADR-024).
    Follow,
    /// Pick the given ids, or unpick those picked (yazi's mark): a
    /// selection that followed the cursor is not a pick.
    Pick,
    /// Add the given ids and take out those in `removed`, leaving the rest
    /// as it is: what changed of a selection being drawn (a rubber band),
    /// rather than all of it again.
    Change,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SortArgs {
    #[serde(default)]
    pub key: Option<crate::location::SortKey>,
    #[serde(default)]
    pub ascending: Option<bool>,
    #[serde(default)]
    pub show_hidden: Option<bool>,
    /// Folders before files (true) or sorted with them: what the folder
    /// shown remembers where it remembers its order (ADR-132); else in a
    /// dialog's pane, the dialogs' own; elsewhere the user's setting, in
    /// all of their windows (ADR-145).
    #[serde(default)]
    pub folders_first: Option<bool>,
    /// Where hidden entries stand among the others (`among`, `first`,
    /// `last`): kept as `folders_first` is.
    #[serde(default)]
    pub hidden_place: Option<crate::location::HiddenPlace>,
    #[serde(default)]
    pub pane: Option<PaneId>,
}

/// What the place `pane` shows remembers, made the order it shows now,
/// where it remembers one (ADR-132): whether that changed it. Under the
/// caller's lock, so no other change comes between.
fn remembered_anew(ws: &mut crate::workspace::Workspace, pane: PaneId) -> bool {
    let Some(p) = ws.pane(pane).filter(|p| p.keeps_order()) else {
        return false;
    };
    let Some(at) = p.location().cloned() else {
        return false;
    };
    let order = crate::orders::Order::of(p.sort);
    ws.remember_order(pane, &at, Some(order))
}

/// `pane`'s own order, as `start_order_anew` compares it: read before a
/// command changes the pane's order.
fn own_order(ws: &crate::workspace::Workspace, pane: PaneId) -> Option<crate::location::SortSpec> {
    ws.pane(pane).map(crate::workspace::Pane::own_sort)
}

/// `pane`'s own order as it is now taken as the one the next window of
/// its kind starts with, where the command changed it (`before`, read
/// with `own_order`): the next dialog where it is a dialog's (ADR-145),
/// the user's next window where it is one of theirs (ADR-130, 11,
/// amended). A change a place that remembers its order, or that asks its
/// own (a search by meaning), took leaves the pane's own as it was, set
/// aside: nothing is noted then. Nor is the Folders pane's (ADR-154),
/// which lists no window's files. Whether that changed one. Under the
/// caller's lock.
fn start_order_anew(
    ws: &mut crate::workspace::Workspace,
    pane: PaneId,
    before: Option<crate::location::SortSpec>,
) -> bool {
    let Some(sort) = ws
        .pane(pane)
        .filter(|p| !p.is_folders())
        .map(crate::workspace::Pane::own_sort)
    else {
        return false;
    };
    if before == Some(sort) {
        return false;
    }
    if ws.is_dialogs(pane) {
        ws.set_dialog_order(sort)
    } else if ws.in_own_window(pane) {
        ws.set_window_order(sort)
    } else {
        false
    }
}

/// `remember_order`: whether the place a pane shows remembers its order.
#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
pub struct RememberOrderArgs {
    /// Remember (true) or forget (false); toggled when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    /// The view it is shown in, remembered with its order when one a
    /// folder may remember (`list`, `grid`); the shell gives the one shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<PaneId>,
}

/// `group`: what a pane's entries are grouped by, and which way.
#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
pub struct GroupArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<crate::grouping::GroupBy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascending: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<PaneId>,
}

/// What was read on demand for a listing of a pane's order
/// (`App::read_wanted_fields`): each entry's field, the identity of the
/// file read, and what it said.
struct FieldAnswers {
    pane: PaneId,
    listing: u64,
    values: Vec<crate::workspace::FieldRead>,
}

/// What the version control said of a pane's folder
/// (`App::read_wanted_states`): who, and what, ready to take; nothing
/// where none knows it. For the pane's asking `asking` of `listing`.
struct StateAnswer {
    pane: PaneId,
    listing: u64,
    asking: u64,
    said: Option<(&'static str, crate::vcs::States)>,
}

/// `group_fold`: which of a pane's groups to fold or open, and how.
#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
pub struct GroupFoldArgs {
    /// The group, counted from the first heading from 0, as the pane shows
    /// them; the cursor's when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<usize>,
    #[serde(default)]
    pub mode: crate::workspace::FoldMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<PaneId>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EntriesArgs {
    /// The first entry to answer, counted in the pane's order.
    #[serde(default)]
    pub offset: usize,
    /// How many entries to answer at most; 200 when not given.
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub pane: Option<PaneId>,
    /// A folder or a location to list without showing it: an absolute
    /// path or `scheme:rest`. The window stays as it is.
    #[serde(default)]
    pub location: Option<PathArg>,
    /// With `location`: list hidden entries too (names starting with a dot).
    #[serde(default)]
    pub hidden: bool,
}

/// How long a listing is waited for: a script or an agent reading what a
/// pane shows right after showing it reads what it holds, not its first
/// batch; one that takes longer answers `complete: false`.
const LISTED_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);

/// How `App::open_in` shows a location.
#[derive(Clone, Copy, Default)]
struct Opening<'a> {
    /// A dormant pane woken: what it kept while it slept stays.
    waking: bool,
    /// Only while the pane still shows this (a redirect, which a
    /// navigation meanwhile overrides).
    from: Option<&'a Location>,
    /// Only while this stands: work asked earlier that shows it once
    /// ready (`Pane::going`), which a navigation meanwhile ends.
    going: Option<&'a CancelToken>,
    /// What of the pane's lens it is shown with (ADR-107).
    lensing: Lensing<'a>,
}

impl<'a> Opening<'a> {
    /// Whether `p` is still to show it: it shows `from`, `going` stands.
    /// Asked under the workspace's lock, where what the pane shows changes.
    fn stands(&self, p: &Pane) -> bool {
        self.from.is_none_or(|from| p.location() == Some(from))
            && self.going.is_none_or(|going| !going.is_cancelled())
    }

    fn lensing(lensing: Lensing<'a>) -> Self {
        Opening {
            lensing,
            ..Opening::default()
        }
    }
}

/// A window that is not the user's own, which offers only some commands
/// (`App::in_dialogs`, `App::in_viewer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Apart {
    /// One answering another program's Open or Save dialog (ADR-144, 1).
    Dialog,
    /// One viewing files (ADR-151, 5).
    Viewer,
}

/// What of the pane's lens a location is shown with (ADR-107,
/// `App::lensed_in`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Lensing<'a> {
    /// Brought in: a search adds it to its terms, anything else is
    /// filtered by it.
    #[default]
    Brought,
    /// Its text says its lens whole: a search's terms, anything else none.
    AsIs,
    /// As it was left or kept (ADR-109): a search as its terms say,
    /// anything else filtered by this alone (a step of the history shown
    /// again, a saved place), the pane's lens left out.
    AsLeft(Option<&'a StepFilter>),
}

/// A pane's filter text, and what the filter reader there is now reads in
/// it (`App::read_filters_again`).
type ReadAgain = (
    PaneId,
    Option<Arc<str>>,
    Option<crate::workspace::ReadFilter>,
);

/// What an undo or a redo did, for a script or an agent: the plan's
/// title under `what`, and how its steps went.
/// Where `id` is in `order`: at `at` when the caller said so rightly (a
/// view, by its row), else searched for.
fn at_in(order: &[EntryId], id: EntryId, at: Option<usize>) -> Option<usize> {
    at.filter(|&at| order.get(at) == Some(&id))
        .or_else(|| order.iter().position(|x| *x == id))
}

/// A pane named that is not there: an error for whoever named it.
fn no_pane() -> Words {
    words!(
        app_no_pane = "no such pane",
        note =
            "An error answered to a script or an agent that named a pane the window does not have."
    )
}

/// What a command asked of a pane that shows nothing.
fn shows_nothing() -> Words {
    words!(
        app_shows_nothing = "the pane shows nothing",
        note = "An error: an action asked something of a pane that shows no folder or place yet."
    )
}

/// What a command that needs a folder asked of a pane that shows none.
fn no_directory() -> Words {
    words!(
        app_no_directory = "pane is not showing a directory",
        note = "An error: an action that needs a folder asked of a pane that shows a search, a tag or another place."
    )
}

/// Undo asked with nothing to take back.
fn nothing_to_undo() -> Words {
    words!(app_nothing_to_undo = "nothing to undo")
}

/// Redo asked with nothing to apply again.
fn nothing_to_redo() -> Words {
    words!(app_nothing_to_redo = "nothing to redo")
}

/// Retry asked with no action stopped by an error.
fn nothing_to_retry() -> Words {
    words!(
        app_nothing_to_retry = "nothing to retry",
        note = "An error: Retry asked where no operation was stopped by an error."
    )
}

/// What the empty field asking for a password says.
fn password() -> Words {
    words!(
        app_password = "Password",
        note = "What the empty field asking for a password (an archive's, a server's) says."
    )
}

fn replayed(what: &str, title: impl Serialize, result: &op::ExecResult) -> Outcome {
    Outcome::Value(serde_json::json!({
        what: title,
        "applied": result.applied,
        "skipped": result.skipped,
        "error": result.error,
    }))
}

/// One entry as `entries` answers it.
#[derive(Serialize)]
struct EntryInfo {
    id: EntryId,
    name: PathArg,
    /// None for a place, which is no file (ADR-032).
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<PathArg>,
    kind: crate::entry::EntryKind,
    /// Opens as a folder: a folder, a link to one, or a place.
    folder: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<u64>,
    /// Seconds since 1970, UTC.
    #[serde(skip_serializing_if = "Option::is_none")]
    modified: Option<u64>,
    selected: bool,
}

/// An `entries` answer of a walk that left folders out says how many
/// (`Listing::left_out`, ADR-125); one that left none out says nothing.
fn say_left_out(answer: &mut serde_json::Value, left_out: usize) {
    if let (true, Some(answer)) = (left_out > 0, answer.as_object_mut()) {
        answer.insert("excluded".into(), serde_json::json!(left_out));
    }
}

/// An `entries` answer an index gave says so (`Listing::rests_on`):
/// `index`, which and how far it is proven (`proof`: `live`, `checked` or
/// `as_of`; `at` in seconds since 1970; `not_covered` for a search by
/// meaning under a folder its index has not read all of, with `why`,
/// `coverage::Why::word`: `unread`, `outside`, or why it leaves the folder
/// out; `nearest` for a search by meaning that asked its index no deeper
/// while it may rank more, `RestsOn::nearest`, with `gone` where its index
/// went away), and `as_of` as it always
/// said, for a snapshot; one a walk gave says nothing (ADR-150, 1).
fn say_rests_on(answer: &mut serde_json::Value, rests_on: Option<&crate::location::RestsOn>) {
    use crate::coverage::Proof;
    let (Some(rests_on), Some(answer)) = (rests_on, answer.as_object_mut()) else {
        return;
    };
    let seconds = |t: std::time::SystemTime| {
        t.duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs())
    };
    let proof = match rests_on.proof {
        Proof::Live { .. } => "live",
        Proof::Checked { .. } => "checked",
        Proof::AsOf { .. } => "as_of",
        // A search by meaning under a root its index has not read all of
        // (ADR-094, 5): what it ranks, no walk answering the rest.
        Proof::NotCovered(_) => "not_covered",
    };
    let at = rests_on.proof.at().and_then(seconds);
    let mut index = serde_json::json!({ "by": rests_on.by, "proof": proof, "at": at });
    // Why it has not read all of the folder: none of it yet, only folders
    // below it, or a reason it leaves the folder out.
    if let Proof::NotCovered(why) = rests_on.proof {
        index["why"] = why.word().into();
    }
    // The files it could not read, which the answer did not look into.
    if rests_on.unread > 0 {
        index["unread"] = rests_on.unread.into();
    }
    // A search by meaning that looked at the files its index ranks
    // nearest, this many, and asked no deeper: more may pass past them.
    // Its index gone, what finds them is the index answering again.
    if let Some(nearest) = rests_on.nearest {
        index["nearest"] = nearest.count.into();
        if nearest.gone {
            index["gone"] = true.into();
        }
    }
    answer.insert("index".into(), index);
    if proof == "as_of" {
        answer.insert(
            "as_of".into(),
            serde_json::json!({ "by": rests_on.by, "updated": at }),
        );
    }
}

#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
pub struct SelectArgs {
    #[serde(default)]
    pub ids: Vec<EntryId>,
    /// Select by name instead of (or in addition to) ids.
    #[serde(default)]
    pub names: Vec<PathArg>,
    #[serde(default)]
    pub mode: SelectMode,
    #[serde(default)]
    pub pane: Option<PaneId>,
    /// With `change`: the ids taken out of the selection.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<EntryId>,
    /// Where the last of `ids` is in the pane's order, when the caller
    /// knows it (a view, by its row): spares a search of the order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<usize>,
    /// With `replace` or `change`: where the cursor goes, selected or not,
    /// in place of the last of `ids` (a rubber band's last entry, which it
    /// may have taken out). One the pane does not show is passed over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<EntryId>,
}

/// What `expand` does to the folders it is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExpandMode {
    /// Open the closed ones and close the open ones.
    #[default]
    Toggle,
    Expand,
    Collapse,
    /// Close every folder opened in place; `ids` are ignored.
    CollapseAll,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExpandArgs {
    /// Folders the pane shows; the selected ones when empty.
    #[serde(default)]
    pub ids: Vec<EntryId>,
    #[serde(default)]
    pub mode: ExpandMode,
    #[serde(default)]
    pub pane: Option<PaneId>,
}

/// A root of the Folders pane shown or hidden (ADR-154).
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChooseRootArgs {
    /// The root's place, by its key (`roots_offered`).
    pub key: String,
    /// Whether the Folders pane shows it.
    pub shown: bool,
    /// The window; the active one when omitted.
    #[serde(default)]
    pub window: Option<WindowId>,
}

/// A folder shown in the Folders pane (ADR-154).
#[derive(Debug, Deserialize, JsonSchema)]
pub struct RevealFolderArgs {
    /// The folder; none selects nothing.
    #[serde(default)]
    pub folder: Option<PathArg>,
    /// The window; the active one when omitted.
    #[serde(default)]
    pub window: Option<WindowId>,
}

#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
pub struct SweepArgs {
    /// Deselect what the range covers instead of selecting it.
    #[serde(default)]
    pub unset: bool,
    #[serde(default)]
    pub pane: Option<PaneId>,
    /// Where the cursor is in the pane's order, when the caller knows it
    /// (a view, by its row): spares a search of the order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<usize>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RenameArgs {
    pub new_name: PathArg,
    /// The entry to rename, by absolute path; the pane's selection when
    /// omitted.
    #[serde(default)]
    pub entries: Vec<op::EntryArg>,
    #[serde(default)]
    pub pane: Option<PaneId>,
}

/// Where a copy, a move or a link goes, what it takes, and what becomes of
/// a name taken there.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct TransferArgs {
    /// Destination directory, an absolute path.
    pub dest: PathArg,
    /// The entries to act on, by absolute path; the pane's selection when
    /// omitted.
    #[serde(default)]
    pub entries: Vec<op::EntryArg>,
    #[serde(default)]
    pub pane: Option<PaneId>,
    /// What becomes of a name already taken in the destination (ADR-054):
    /// `files` `keep_both` (named "name (copy).ext", a link "name
    /// (link).ext"), `replace` (what was there to the Trash),
    /// `replace_if_newer` or `skip`; `folders` `merge`, `keep_both` or
    /// `skip` (a link takes the files' choice). Omitted, the window asks
    /// when the plan is applied; with no window, nothing is applied.
    #[serde(default)]
    pub on_conflict: Option<op::clash::Policy>,
}

/// What a command acts on: entries it is given, else a pane's selection
/// (`App::targets`).
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct TargetsArgs {
    /// The entries to act on, by absolute path; the pane's selection when
    /// omitted.
    #[serde(default)]
    pub entries: Vec<op::EntryArg>,
    /// The pane whose selection, the active pane's when omitted.
    #[serde(default)]
    pub pane: Option<PaneId>,
}

/// What `set_access.describe` says the words of.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct AccessSaidArgs {
    /// The mode, as chmod takes it (`644`, `u+x`, `go-w`, `a=rX`).
    pub mode: String,
    /// The mode the items share now, when they share one: the words say
    /// what it comes to; else what each clause does to each item.
    #[serde(default)]
    pub current: Option<u32>,
    /// Every item is a folder: its bits read as listing, changing and
    /// opening it.
    #[serde(default)]
    pub folders: bool,
    /// Every item is a file. Neither said: files and folders, each said
    /// where they come to different bits (`X`, a folder's set-ID bits).
    #[serde(default)]
    pub files: bool,
}

/// `set_access`: who may use the entries.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct AccessArgs {
    /// The mode, as chmod takes it: `644`, `u+x`, `go-w`, `a=rX` (`X`:
    /// folders, and what someone may run already). A class left out is
    /// everyone but what the umask leaves out, as chmod; where the system
    /// does not say its umask (macOS), such a clause that gives something
    /// is refused.
    #[serde(default)]
    pub mode: Option<String>,
    /// The group to give them, by number (as Properties and `ls -n` show
    /// it): one of the user's.
    #[serde(default)]
    pub group: Option<u32>,
    /// What the folders hold too, never through a link nor onto another
    /// drive mounted inside, nor into a trash.
    #[serde(default)]
    pub inside: bool,
    #[serde(flatten)]
    pub targets: TargetsArgs,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MkdirArgs {
    pub name: PathArg,
    /// The folder to make it in, an absolute path; the folder the pane
    /// shows when omitted.
    #[serde(default, rename = "in")]
    pub folder: Option<PathArg>,
    #[serde(default)]
    pub pane: Option<PaneId>,
}

impl MkdirArgs {
    /// The folder it is made in: the one named, else the one the pane
    /// works in (`App::works_in`: the Folders pane's under its cursor).
    fn folder(&self, app: &App) -> anyhow::Result<PathBuf> {
        match &self.folder {
            Some(folder) => Ok(crate::os_path::absolute(folder)?.to_owned()),
            None => app.works_in(app.pane_or_active(self.pane)),
        }
    }
}

/// `arriving`'s arguments: the folder asked of.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ArrivingArgs {
    /// The folder, an absolute path; the folder the pane shows when
    /// omitted.
    #[serde(default)]
    pub folder: Option<PathArg>,
    #[serde(default)]
    pub pane: Option<PaneId>,
}

/// What `arriving` answers of `arriving`: each item's name, the plan that
/// brings it, how far it has come, and what it will be (ADR-135).
fn arriving_said(arriving: &[op::arriving::Arriving]) -> serde_json::Value {
    use op::arriving::Arrives;
    serde_json::Value::Array(
        arriving
            .iter()
            .map(|a| {
                let (state, fraction) = match a.state {
                    Arrives::Waiting => ("waiting", None),
                    Arrives::Starting => ("starting", None),
                    Arrives::Copying(f) => ("copying", Some(f)),
                    Arrives::Moving(f) => ("moving", Some(f)),
                    Arrives::Landed => ("landed", None),
                };
                let like = &a.arrival.like;
                serde_json::json!({
                    "name": PathArg::from(std::path::Path::new(&a.arrival.name)),
                    "plan": a.arrival.plan,
                    "state": state,
                    "fraction": fraction,
                    "paused": a.paused,
                    "from": a.arrival.from.as_deref().map(PathArg::from),
                    "kind": if like.is_dir() { "folder" } else { "file" },
                    "size": like.metadata.value(crate::entry::keys::SIZE).and_then(crate::Value::as_u64),
                })
            })
            .collect(),
    )
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct HydrateArgs {
    pub ids: Vec<EntryId>,
    #[serde(default)]
    pub pane: Option<PaneId>,
    /// Entries not on screen (a sort by size reads every entry's): asked
    /// after what is drawn.
    #[serde(default)]
    pub off_screen: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ApplyPlanArgs {
    pub plan: PlanData,
}

/// The plan `data` says. An agent's is held to what the user lets agents
/// ask (`op::OpRegistry::for_agents_where`), as the commands that make such
/// steps are: refused while it is off, whatever the plan is called; on,
/// always reviewed, under what allowing it means, not the agent's words.
/// Some steps are, whoever wrote them (`op::OpRegistry::always_reviewed`).
fn plan_given(app: &App, data: &crate::op::PlanData) -> anyhow::Result<Plan> {
    let mut plan = Plan::from_data(data, &app.ops)?;
    if let Some(note) = app.ops.review_of(data) {
        plan = plan.with_note(note).asking_review();
    }
    if crate::permissions::agent_call().is_none() {
        return Ok(plan);
    }
    let mut note: Option<Words> = None;
    for (kind, rule, steps) in app.ops.agents_where(data) {
        let setting = app.settings.spec(rule.setting);
        anyhow::ensure!(
            setting.is_some() && app.settings.get::<bool>(rule.setting) == Some(true),
            words!(
                app_plan_agents_off = "a `{ $kind }` step is the user's alone: they can let agents ask for it with { $setting }, in Skwir's Settings",
                kind = kind,
                setting = words::Named(
                    setting
                        .map_or_else(|| Words::as_written(rule.setting), |setting| setting.title)
                ),
                note = "Read by agents: why the plan they wrote is refused. The identifier of a kind of step, as typed, and the title of the setting, off, that would let agents ask for it."
            )
        );
        note.get_or_insert_with(|| (rule.note)(steps));
    }
    if let Some(note) = note {
        plan = plan.with_note(note).asking_review();
    }
    Ok(plan)
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PlanDiffArgs {
    pub plan: PlanData,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UndoArgs {
    /// The plan to take back, as its progress named it (a toast's Undo,
    /// of the action it reports): taken back alone when nothing asked
    /// after it touched what it did, else refused, saying what did. The
    /// last plan asked when neither it nor `entry` is given.
    #[serde(default)]
    pub plan: Option<op::PlanId>,
    /// The entry of the history to take back, by its place as `history`
    /// lists it: alone when nothing asked after it touched what it did,
    /// else refused, saying what did, unless `with_after`.
    #[serde(default)]
    pub entry: Option<u64>,
    /// With `entry` (an error without it, or with `plan`): take back
    /// with it the entries after it that touched what it did, followed
    /// through, newest first (`history`'s `with`), the first that does not
    /// go stopping the rest; answered with the titles of those taken back.
    #[serde(default)]
    pub with_after: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RedoArgs {
    /// The undone entry of the history to apply again, by its place as
    /// `history` lists it: alone when nothing undone after it touched what
    /// it did, else refused, saying what did. The last undone when
    /// omitted.
    #[serde(default)]
    pub entry: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RetryArgs {
    /// The plan a step's error stopped, as its progress named it; the
    /// last one stopped when omitted.
    #[serde(default)]
    pub plan: Option<op::PlanId>,
}

mod builtin {
    use super::*;

    /// A plan of one step per entry the command acts on (`App::targets`).
    fn targets_plan(
        app: &App,
        pane: Option<PaneId>,
        entries: Vec<op::EntryArg>,
        title: impl FnOnce(&[&Path]) -> Words,
        f: impl Fn(EntryRef) -> Box<dyn op::Operation>,
    ) -> anyhow::Result<Outcome> {
        let refs = app.targets(pane, entries)?;
        let taken: Vec<&Path> = refs.iter().map(|r| r.path.as_path()).collect();
        let title = title(&taken);
        Ok(Outcome::Plan(Plan::with_steps(
            title,
            refs.into_iter().map(f).collect(),
        )))
    }

    /// Where each of `refs` is, and the remote holding its name, if one
    /// does: what deleting it reaches. Its folder named through its links,
    /// each folder once (`fs::reach::Met`), reading this machine's folders
    /// on the way and nothing on a remote beyond the mount table, its own
    /// name as itself (a link is its folder's, whatever it leads to); and
    /// the device its stat named says a link inside a remote leading back
    /// here, where the table names each mount's (Linux). The one rule a
    /// `Trash` step's check asks (`Met::holding_name`,
    /// `StepContext::keeps_no_trash_for`): the plan never makes a step its
    /// own check refuses, whoever names the entry (a pane's selection, a
    /// search's hit, an agent's path). Never on the window's thread: the
    /// window makes its plans on a worker, in its pane's lane
    /// (`shell/planning.rs`); an agent or a script waits where it asked.
    fn where_each_is(refs: &[EntryRef]) -> Vec<(PathBuf, Option<Arc<crate::fs::reach::Remote>>)> {
        let met = crate::fs::reach::Met::default();
        refs.iter()
            .map(|e| (met.listed_entry(&e.path), met.holding_name(&e.path, e.id)))
            .collect()
    }

    /// A copy's, a move's or a link's plan, settling the names it finds
    /// taken as `policy` says (ADR-054).
    fn transfer_plan(outcome: Outcome, policy: Option<op::clash::Policy>) -> Outcome {
        match outcome {
            Outcome::Plan(plan) => Outcome::Plan(plan.on_conflict(policy)),
            other => other,
        }
    }

    /// The title of a plan that makes the folder `name`: the name unquoted,
    /// as the title has always said it, its controls shown (a `Folder`'s
    /// way).
    fn new_folder_title(name: &str) -> Words {
        words!(
            app_new_folder_title = "new folder { $name }",
            name = words::Folder(name.to_owned()),
            note = "An action's title: the new folder's name. Begins in lower case: said inside other words too."
        )
    }

    /// The title of a plan that deletes for good.
    fn delete_title() -> Words {
        words!(
            app_delete_title = "delete permanently",
            note = "An action's title: deleting files without the trash. Begins in lower case: said inside other words too."
        )
    }

    /// The folder a move or a copy goes to: a path, whole (it may come
    /// from another process than the window, ADR-043).
    fn destination(dest: &Path) -> anyhow::Result<PathBuf> {
        let dest = Location::parse_os(dest.as_os_str()).path().ok_or_else(|| {
            words!(
                app_destination_path = "destination must be a path",
                note = "An error answered to a script or an agent that gave a move or a copy an address that is no folder's path."
            )
        })?;
        crate::os_path::absolute(&dest)?;
        Ok(dest)
    }

    pub fn register(app: &App) {
        let c = &app.commands;

        c.register::<NavigateArgs, _>(
            "core", Topic::Go,
            "navigate",
            words!(
                app_navigate = "Go to location",
                note = "An action's name: go to a folder or place by its path or address."
            ),
            words!(
                app_navigate_description = "Open a path or location in a pane, an entry of it selected once listed when `select` names one, else, gone up to it, the one the way back down goes through; `in_place` puts it in place of the step the pane shows, with no step of its own; `as_kept` shows it as a saved place is kept, filtered by `filter` alone, the pane's lens left out (ADR-109)",
                note = "What the action does, read by agents and in F1's list of actions."
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let location = Location::parse_os(a.location.as_os_str());
                if a.as_kept {
                    app.navigate_as_kept(pane, &location, a.filter.as_deref())?;
                } else if a.in_place {
                    app.navigate_in_place(pane, &location)?;
                } else {
                    app.navigate(pane, &location)?;
                }
                if let Some(name) = a.select {
                    app.reveal(pane, name);
                }
                Ok(Outcome::Done)
            },
        )
        .shows();

        c.register::<PaneArg, _>(
            "core", Topic::Places,
            "keep",
            words!(
                app_keep = "Add to sidebar",
                note = "An action's name: keep what the pane shows as a place in the sidebar."
            ),
            words!(
                app_keep_description = "Keep what the pane shows in the sidebar, as it shows it (ADR-109): a folder as a bookmark, a search as a saved search, anything shown filtered as a saved place with its filter"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let (location, filter) = {
                    let ws = app.workspace.read();
                    let p = ws.pane(pane);
                    let location = p
                        .and_then(|p| p.location().cloned())
                        .ok_or_else(|| {
                            words!(
                                app_keep_nothing = "the pane shows nothing to keep",
                                note = "An error: Add to sidebar asked of a pane that shows nothing."
                            )
                        })?;
                    (location, p.and_then(|p| p.filter().map(str::to_owned)))
                };
                let (keeper, keeps_filter) = app
                    .keeper_of(&location, filter.as_deref())
                    .ok_or_else(|| {
                        words!(app_keep_cannot = "this location cannot be kept in the sidebar")
                    })?;
                let mut save = keeper.save;
                if !save.args.is_object() {
                    save.args = serde_json::json!({});
                }
                save.args["pane"] = serde_json::json!(pane);
                // Kept plain: its keeper's toast says the filter was not.
                if let Some(filter) = filter.filter(|_| !keeps_filter) {
                    save.args["unkept"] = serde_json::json!(filter);
                }
                app.dispatch(&save)
            },
        );

        c.register::<PaneArg, _>(
            "core",
            Topic::Go,
            "refresh",
            words!(
                app_refresh = "Refresh",
                note = "An action's name: list the folder shown again."
            ),
            words!(app_refresh_description = "Re-list the pane's location"),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                if let Some(p) = app.workspace.write().pane_mut(pane) {
                    p.ask_about_folders_again();
                }
                // The folders opened in place are shown too.
                if let Some((open, opened)) =
                    app.with_open(pane, crate::workspace::Pane::opened_locations)
                {
                    app.read_again(&open);
                    for open in opened {
                        app.read_again(&open);
                    }
                }
                Ok(Outcome::Done)
            },
        )
        .shows();

        for (name, title, description, forward) in [
            (
                "back",
                words!(
                    app_back = "Back",
                    note = "An action's name: go to the folder or place shown before."
                ),
                words!(app_back_description = "Go to the previous location"),
                false,
            ),
            (
                "forward",
                words!(
                    app_forward = "Forward",
                    note = "An action's name: go again where Back came from."
                ),
                words!(app_forward_description = "Return to the location Back came from"),
                true,
            ),
        ] {
            let step = c.register::<HistoryArgs, _>(
                "core",
                Topic::Go,
                name,
                title,
                description,
                move |a, app| {
                    let pane = app.pane_or_active(a.pane);
                    let steps = a.steps.unwrap_or(1).max(1);
                    let target = {
                        let ws = app.workspace.read();
                        let p = ws.pane(pane).ok_or_else(no_pane)?;
                        let pos = if forward {
                            p.history_pos.checked_add(steps)
                        } else {
                            p.history_pos.checked_sub(steps)
                        };
                        pos.and_then(|pos| {
                            let location = p.history.get(pos)?.clone();
                            Some((pos, location, p.filter_at(pos), p.selection.cursor))
                        })
                    };
                    if let Some((pos, loc, filter, left)) = target {
                        app.show_again(pane, &loc, filter.as_ref(), |p, shown| {
                            p.go_to(pos, &loc, left);
                            // The step as shown, written as its provider
                            // writes it.
                            p.replace_here(shown.clone());
                        })?;
                    }
                    Ok(Outcome::Done)
                },
            );
            // Steps through the history: a key held down goes on.
            step.repeats(crate::command::always);
            // The one way a viewer's window goes places (ADR-151, 5,
            // issue #31): back to the file a document's link was followed
            // from, its pane's history holding the files it showed so.
            step.in_viewer().shows();
        }

        let up = c.register::<PaneArg, _>(
            "core", Topic::Go,
            "up",
            words!(
                app_up = "Parent directory",
                note = "An action's name: go up to the folder holding the one shown."
            ),
            words!(
                app_up_description = "Go to the folder holding the one shown, or to the place before it in its trail (a tag's category, the folder a search looks in), and select there the one just left"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let shown = app
                    .pane_location(pane)
                    .ok_or_else(shows_nothing)?;
                // The way back down selected there, as wherever a pane
                // goes up (`App::way_down`).
                if let Some(parent) = app.parent(&shown) {
                    app.navigate(pane, &parent)?;
                }
                Ok(Outcome::Done)
            },
        );
        up.repeats(crate::command::always);
        up.shows();

        c.register::<TargetsArgs, _>(
            "core", Topic::Go,
            "show_in_folder",
            words!(
                app_show_in_folder = "Show in folder",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_show_in_folder_description = "Open the folder the selected file is in, the file selected: from a search, a tag, the shelf, where files from many folders are listed"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let refs = app.targets(Some(pane), a.entries)?;
                let [one] = refs.as_slice() else {
                    anyhow::bail!(words!(
                        app_show_in_folder_one = "select one file to show in its folder",
                        note = "An error: Show in folder asked with none, or several, selected."
                    ));
                };
                let (Some(parent), Some(name)) = (one.path.parent(), one.path.file_name()) else {
                    anyhow::bail!(words!(
                        app_in_no_folder = "{ $path } is in no folder",
                        path = one.path.display().to_string(),
                        note = "An error: Show in folder asked of a path that is a drive's top."
                    ));
                };
                app.navigate(pane, &Location::from_path(parent))?;
                app.reveal(pane, name.to_owned());
                Ok(Outcome::Done)
            },
        )
        .shows();

        c.register::<PaneArg, _>(
            "core", Topic::Files,
            "take_out",
            words!(
                app_take_out = "Take out of here",
                note = "An action's name: take files out of a tag's or the shelf's list, the files left where they are."
            ),
            words!(
                app_take_out_description = "Take the selection out of a location that lists files kept elsewhere, as it says (a tag's takes its tag off them, the shelf's unshelves them): the files stay where they are. What the Delete key does there"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let shown = app
                    .pane_location(pane)
                    .ok_or_else(shows_nothing)?;
                let Some(remove) = app.verbs(&shown).remove else {
                    anyhow::bail!(words!(
                        app_nothing_taken_out = "nothing is taken out of here: Move to Trash deletes",
                        note = "An error: Take out of here asked in a folder, where files are not listed from elsewhere. Move to Trash is the action of that name."
                    ));
                };
                let mut invocation = remove.command;
                if !invocation.args.is_object() {
                    invocation.args = serde_json::json!({});
                }
                invocation.args["pane"] = serde_json::json!(pane);
                // Offered in a dialog's window for what it leads to, which
                // no `LeadsTo` can name (the location's verb): a verb that
                // window does not run is not run behind its Delete key
                // (ADR-144, 1).
                if app.chooses_in(pane)
                    && !app.in_dialogs(&invocation.name, &invocation.args).runs()
                {
                    anyhow::bail!(words!(
                        app_take_out_not_in_dialogs = "{ $action } is not done in a window answering another program's dialog",
                        action = crate::words::Named(remove.title),
                        note = "An error: the Delete key, in a list of files kept elsewhere (a tag's), would run an action that a window answering another program's Open or Save dialog does not offer. action: that action's name, as its menu item says it (Remove from “France”)."
                    ));
                }
                app.dispatch(&invocation)
            },
        )
        .in_dialogs();

        c.register::<SelectArgs, _>(
            "core",
            Topic::Select,
            "select",
            words!(
                app_select = "Select",
                note = "An action's name: select entries named."
            ),
            words!(
                app_select_description = "Select entries by id or name"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let mut ws = app.workspace.write();
                let p = ws
                    .pane_mut(pane)
                    .ok_or_else(no_pane)?;
                let mut ids = a.ids;
                // Each name looked up by the listing's index of names.
                if !a.names.is_empty() {
                    for n in &a.names {
                        match p.listing.find_by_name(n.as_os_str()).map(|e| e.id) {
                            // Nothing acts on what cannot be seen: a dot
                            // file while hidden files are off, a name the
                            // filter leaves out (`Pane::select_revealed`
                            // shows it first). One in a folded group is
                            // shown once its group opens, below.
                            Some(id) if !p.is_shown(id) && !p.is_folded_away(id) => anyhow::bail!(words!(
                                app_select_not_shown = "`{ $name }` is not shown: hidden, or left out by the filter",
                                name = n.display().to_string(),
                                note = "An error answered to a script or an agent: the name as it gave it."
                            )),
                            Some(id) => ids.push(id),
                            None => anyhow::bail!(words!(
                                app_select_no_entry = "no entry named `{ $name }`",
                                name = n.display().to_string(),
                                note = "An error answered to a script or an agent: the name as it gave it."
                            )),
                        }
                    }
                }
                // A selection asked of a folded group's files opens it
                // first (ADR-131, 2), as a name hidden is shown first: a
                // heading pressed in a column beside the pane's, a band
                // let go there (the columns view), a script's ids.
                p.open_folds_among(&ids);
                match a.mode {
                    SelectMode::Replace => p.selection.set(ids),
                    SelectMode::Add => ids.into_iter().for_each(|id| p.selection.add(id)),
                    SelectMode::Toggle => p.selection.toggle_all(&ids),
                    mode @ (SelectMode::RangeTo | SelectMode::AddRange) => {
                        let Some(&target) = ids.last() else {
                            anyhow::bail!(words!(
                                app_select_range_target = "a range needs a target id",
                                note = "An error answered to a script or an agent that asked to select a range and gave no entry it ends at."
                            ))
                        };
                        let order = p.order();
                        let anchor = p.selection.anchor.or(p.selection.cursor).unwrap_or(target);
                        let pos = |id: EntryId| order.iter().position(|x| *x == id);
                        match (pos(anchor), at_in(&order, target, a.at)) {
                            (Some(a), Some(b)) => {
                                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                                let range = p.covered(order[lo..=hi].iter().copied(), Some(target));
                                if matches!(mode, SelectMode::AddRange) {
                                    for id in range {
                                        p.selection.add(id);
                                    }
                                } else {
                                    p.selection.set(range);
                                }
                                p.selection.anchor = Some(anchor);
                                p.selection.cursor = Some(target);
                            }
                            _ => p.selection.add(target),
                        }
                    }
                    SelectMode::Cursor => {
                        if let Some(&target) = ids.last() {
                            p.selection.cursor = Some(target);
                        }
                    }
                    SelectMode::Follow => {
                        if let Some(&target) = ids.last() {
                            let order = p.order();
                            let (selection, ways) = p.selecting();
                            match at_in(&order, target, a.at) {
                                Some(at) => selection.follow_at(target, at, &order, ways),
                                None => selection.follow(target, &order, ways),
                            }
                        }
                    }
                    SelectMode::Pick => ids.into_iter().for_each(|id| p.selection.pick(id)),
                    SelectMode::Change => {
                        // Only what it added may be an id the pane no
                        // longer shows: the rest was selected, and shown,
                        // already.
                        p.change_selection(&ids, &a.removed);
                        if let Some(cursor) = a.cursor.filter(|id| p.is_shown(*id)) {
                            p.selection.cursor = Some(cursor);
                        }
                        return Ok(Outcome::Done);
                    }
                }
                // An id the pane no longer shows (a row drawn a moment
                // ago) is not selected.
                p.retain_shown();
                if matches!(a.mode, SelectMode::Replace)
                    && let Some(cursor) = a.cursor.filter(|id| p.is_shown(*id))
                {
                    p.selection.cursor = Some(cursor);
                }
                Ok(Outcome::Done)
            },
        )
        // A viewer's own steps through its folder, on the whole screen, in
        // a slideshow, from one track to the next move what its pane,
        // never drawn, shows (ADR-151, 4): no key of a pane's reaches it.
        .in_viewer()
        .shows();

        let sort = c.register::<SortArgs, _>(
            "core",
            Topic::View,
            "sort",
            words!(
                app_sort = "Sort",
                note = "An action's name, a verb: set the order of a pane's files."
            ),
            words!(
                app_sort_description =
                    "Set the sort key, direction, and hidden-file visibility of a pane, whether folders come first (`folders_first`) and where hidden entries stand (`hidden_place`: among the others, first or last, within folders and within files while folders come first). Those two are what the folder shown remembers where it remembers its order (ADR-132); else a dialog's own in a window answering another program's dialog, else the user's settings in all of their windows, which an agent's call asks the user for first"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let mut ws = app.workspace.write();
                let own = own_order(&ws, pane);
                let dialogs = ws.is_dialogs(pane);
                let p = ws.pane_mut(pane).ok_or_else(no_pane)?;
                let before = p.sort;
                if let Some(k) = a.key {
                    // The same key again flips the direction unless one was
                    // given; another starts where people look first
                    // (ADR-130, 3): words A to Z, the largest, the newest,
                    // the best rated first.
                    p.sort.ascending = a.ascending.unwrap_or(if p.sort.key == k {
                        !p.sort.ascending
                    } else {
                        k.starts_ascending()
                    });
                    p.sort.key = k;
                } else if let Some(asc) = a.ascending {
                    p.sort.ascending = asc;
                }
                if let Some(h) = a.show_hidden {
                    p.set_show_hidden(h);
                }
                let keyed = p.sort.key != before.key;
                // Folders first and where hidden entries stand: what the
                // folder shown remembers where it remembers its order
                // (ADR-132, amended 2026-12-16), else a dialog's own
                // (ADR-145), else the user's settings, in all of their
                // windows.
                let mut settings = serde_json::Map::new();
                if a.folders_first.is_some() || a.hidden_place.is_some() {
                    let mut arranged = if p.keeps_order() {
                        crate::location::Arranged::of(p.sort)
                    } else {
                        p.arranged()
                    };
                    arranged.folders_first = a.folders_first.unwrap_or(arranged.folders_first);
                    arranged.hidden_place = a.hidden_place.unwrap_or(arranged.hidden_place);
                    if p.keeps_order() {
                        p.sort = arranged.on(p.sort);
                    } else if dialogs {
                        p.set_arranged(arranged);
                    } else {
                        if let Some(first) = a.folders_first {
                            settings.insert(
                                crate::location::FOLDERS_FIRST.into(),
                                first.to_string().into(),
                            );
                        }
                        if let Some(place) = a.hidden_place {
                            settings.insert(
                                crate::location::HIDDEN_PLACE.into(),
                                place.as_str().into(),
                            );
                        }
                    }
                }
                let remembered = remembered_anew(&mut ws, pane);
                let started = start_order_anew(&mut ws, pane, own);
                drop(ws);
                if remembered {
                    crate::orders::save(app);
                }
                if started {
                    crate::orders::save_start_orders(app);
                }
                if !settings.is_empty() {
                    // As Settings changes them, saved, said where it cannot be.
                    app.dispatch(&Invocation::with_args(
                        "settings.apply",
                        &serde_json::json!({ "changes": settings }),
                    ))?;
                }
                if keyed {
                    app.make_keys_again(Some(pane));
                }
                Ok(Outcome::Done)
            },
        );
        sort.forms(sort_forms());
        sort.effect_by(sort_effect);
        sort.shows();

        let group = c.register::<GroupArgs, _>(
            "core",
            Topic::View,
            "group",
            words!(
                app_group = "Group",
                note = "An action's name, a verb: show a pane's files under headings."
            ),
            words!(
                app_group_description = "Group a pane's entries under headings (ADR-130): by `by` (none, same_as_sort: by the sort's key in its direction, or a key as `sort` takes: name, kind, type, extension, size, modified, created, accessed, deleted, rating, tags, owner, folder; taken, dimensions, duration, read from the files on demand), in direction `ascending` (a key starts in its own: words A to Z, the largest, the newest, the best rated first; the same key again flips it). Within each group, folders come first while they do everywhere, then the sort decides"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let mut ws = app.workspace.write();
                let own = own_order(&ws, pane);
                let p = ws
                    .pane_mut(pane)
                    .ok_or_else(no_pane)?;
                let before = p.sort;
                if let Some(by) = a.by {
                    p.sort.group_ascending = match (a.ascending, by) {
                        (Some(ascending), _) => ascending,
                        (None, crate::grouping::GroupBy::Key(_)) if by == p.sort.group => {
                            !p.sort.group_ascending
                        }
                        (None, crate::grouping::GroupBy::Key(k)) => k.starts_ascending(),
                        (None, _) => true,
                    };
                    p.sort.group = by;
                } else if let Some(ascending) = a.ascending {
                    p.sort.group_ascending = ascending;
                }
                let regrouped = p.sort.group_key() != before.group_key();
                let remembered = remembered_anew(&mut ws, pane);
                let started = start_order_anew(&mut ws, pane, own);
                drop(ws);
                if remembered {
                    crate::orders::save(app);
                }
                if started {
                    crate::orders::save_start_orders(app);
                }
                if regrouped {
                    app.make_keys_again(Some(pane));
                }
                app.wake();
                Ok(Outcome::Done)
            },
        );
        group.forms(group_forms());
        group.shows();

        c.register::<RememberOrderArgs, _>(
            "core",
            Topic::View,
            "remember_order",
            words!(
                app_remember_order = "Remember this folder's order",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_remember_order_description = "Remember how the folder a pane shows is sorted, grouped and arranged (folders first, where hidden files go; ADR-132), and the view it is shown in (`view`: list or grid), or forget it (`on`; toggled when omitted): a folder that remembers is shown so in every pane of the user's windows (remembered in a window answering another program's dialog, it is shown so in every pane of such windows: what the dialogs remember is kept apart, ADR-145), a change of its sort, groups, arrangement or view made there changing what it remembers, the pane's own order and view set aside while it shows it and back once it shows another; forgotten, the pane's own come back. Its view is shown only while the pane shows a view a folder may remember, never in place of the columns or the tree; each column of the columns is in its own folder's order. Any place but a search, whose terms are what it is (the trash, a tag's place); whether hidden files are shown stays the pane's; a folder remembered before it kept its arrangement takes the user's settings (the dialogs' own in theirs)"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let (at, on) = {
                    let ws = app.workspace.read();
                    let p = ws
                        .pane(pane)
                        .ok_or_else(no_pane)?;
                    let at = p
                        .location()
                        .cloned()
                        .ok_or_else(shows_nothing)?;
                    let dialogs = ws.is_dialogs(pane);
                    anyhow::ensure!(
                        !ws.orders(dialogs).is_unreadable(),
                        words!(
                            app_orders_unreadable = "{ $key } in the data file holds no list: mend it, or take it out, to remember an order",
                            key = crate::orders::key(dialogs),
                            note = "An error: the folders' remembered orders, kept under a key of the data file (as written), cannot be read."
                        )
                    );
                    (at, a.on.unwrap_or(!p.keeps_order()))
                };
                // Asked of its provider with no lock held.
                anyhow::ensure!(
                    !(on && app.is_search(&at)),
                    words!(
                        app_search_order = "a search's order is not remembered: its terms are what it is",
                        note = "An error: Remember this folder's order asked of a search."
                    )
                );
                let view: Option<Arc<str>> = a
                    .view
                    .as_deref()
                    .filter(|view| app.remembered_view(view))
                    .map(Arc::from);
                let mut ws = app.workspace.write();
                // Remembered as the pane shows it now, still there.
                let (order, folded) = ws
                    .pane(pane)
                    .filter(|p| p.location() == Some(&at))
                    .map(|p| (crate::orders::Order::of(p.sort), p.folded_groups()))
                    .ok_or_else(|| {
                        words!(
                            app_pane_went_elsewhere = "the pane went elsewhere",
                            note = "An error: the pane showed another place before its folder's order could be remembered."
                        )
                    })?;
                let mut changed = ws.remember_order(pane, &at, on.then_some(order));
                if on && view.is_some() {
                    changed |= ws.remember_view(pane, &at, view);
                }
                if on && folded.is_some() {
                    changed |= ws.remember_folded(pane, &at, folded);
                }
                drop(ws);
                if changed {
                    crate::orders::save(app);
                    app.wake();
                }
                Ok(Outcome::Done)
            },
        );

        let fold = c.register::<GroupFoldArgs, _>(
            "core",
            Topic::View,
            "group_fold",
            words!(
                app_group_fold = "Fold the group",
                note = "An action's name: fold a group of files under its heading."
            ),
            words!(
                app_group_fold_description = "Fold or open a pane's groups (ADR-131): group `group` (counted from the first heading from 0; the cursor's when omitted) as `mode` says: toggle, fold, unfold, fold_others (every group but it), unfold_all. A folded group's entries leave what the pane shows (not drawn, passed over by the keys, out of Select All and of what commands act on), its heading kept with its count; folds are kept while the pane groups by the same criterion, and take effect only under a view that draws the groups' headings (the list, the tree, the grid): under any other, every file stays shown"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let (changed, saved_order) = {
                    let mut ws = app.workspace.write();
                    let p = ws.pane_mut(pane).ok_or_else(no_pane)?;
                    let changed = p.fold_groups(a.group, a.mode);
                    let remembered = (changed && p.keeps_order())
                        .then(|| p.location().cloned().zip(Some(p.folded_groups())))
                        .flatten();
                    let saved = if let Some((at, folded)) = remembered {
                        ws.remember_folded(pane, &at, folded)
                    } else {
                        false
                    };
                    (changed, saved)
                };
                if saved_order {
                    crate::orders::save(app);
                }
                if changed {
                    app.wake();
                }
                Ok(Outcome::Done)
            },
        );
        fold.forms([
            Form::new(
                serde_json::json!({ "mode": "toggle" }),
                words!(
                    app_group_fold_toggle = "Fold or unfold the group",
                    note = "An action's name: fold the group of files the cursor is in under its heading, or open it."
                ),
            ),
            Form::new(
                serde_json::json!({ "mode": "fold_others" }),
                words!(app_group_fold_others = "Fold the other groups"),
            ),
            Form::new(
                serde_json::json!({ "mode": "unfold_all" }),
                words!(app_group_unfold_all = "Unfold all groups"),
            ),
        ]);
        fold.shows();

        c.register::<FilterArgs, _>(
            "core", Topic::Find,
            "filter",
            words!(
                app_filter = "Filter",
                note = "An action's name, a verb: show only the files that match."
            ),
            words!(
                app_filter_description = "Show only the entries `text` keeps: as the filter's reader reads it (the query plugin: words find names, terms the listing can decide such as kind:image, ext:pdf or size>1M hold for files, a folder showing once a search of it finds one), else those whose name holds it (case ignored unless it has a capital); without `text`, all of them. Its terms that hold for files are the pane's lens, kept as it shows other locations until taken off; its words go with the location"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let text = a.text.as_deref().map(str::trim).filter(|t| !t.is_empty());
                // Read before the workspace's lock: the reader is a plugin's.
                let reader = app.registry.filter_readers.all().into_iter().next();
                let read = text.zip(reader).and_then(|(text, reader)| (reader.read)(text));
                if let Some(p) = app.workspace.write().pane_mut(pane) {
                    p.set_filter(text, read);
                }
                app.roll_filters_over();
                app.wake();
                Ok(Outcome::Done)
            },
        )
        .shows();

        c.register::<PaneArg, _>(
            "core",
            Topic::View,
            "toggle_hidden",
            words!(
                app_toggle_hidden = "Toggle hidden files",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(app_toggle_hidden_description = "Show or hide dot-prefixed entries"),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let mut ws = app.workspace.write();
                let own = own_order(&ws, pane);
                if let Some(p) = ws.pane_mut(pane) {
                    p.set_show_hidden(!p.sort.show_hidden);
                }
                let started = start_order_anew(&mut ws, pane, own);
                drop(ws);
                if started {
                    crate::orders::save_start_orders(app);
                }
                Ok(Outcome::Done)
            },
        )
        .shows();

        // Companions show only with hidden files (ADR-028): one way to see
        // a folder that holds nothing else, which either alone leaves
        // empty. Their setting is the user's, in every folder: it acts.
        c.register::<PaneArg, _>(
            "core",
            Topic::View,
            "show_companions",
            words!(
                app_show_companions = "Show hidden and companion files",
                note = "An action's name: companion files keep another file's notes beside it."
            ),
            words!(
                app_show_companions_description = "Show hidden files in the pane, and turn on Show companion files (`core.show_companions`): the files that keep another file's notes beside it, in every folder"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let mut ws = app.workspace.write();
                let own = own_order(&ws, pane);
                if let Some(p) = ws.pane_mut(pane)
                    && !p.sort.show_hidden
                {
                    p.set_show_hidden(true);
                }
                // In a dialog, its hidden files the next dialog's, as
                // `toggle_hidden` keeps them (ADR-145); the companions'
                // setting stays the user's one, in every window.
                let started = start_order_anew(&mut ws, pane, own);
                drop(ws);
                if started {
                    crate::orders::save_start_orders(app);
                }
                if !app.companions.shown() {
                    app.dispatch(&Invocation::with_args(
                        "settings.apply",
                        &serde_json::json!({
                            "changes": { crate::companions::SHOW: "true" }
                        }),
                    ))?;
                }
                Ok(Outcome::Done)
            },
        );

        c.register::<PaneArg, _>(
            "core",
            Topic::Select,
            "select_all",
            words!(
                app_select_all = "Select all",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(app_select_all_description = "Select every entry"),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let mut ws = app.workspace.write();
                let p = ws.pane_mut(pane).ok_or_else(no_pane)?;
                // What the pane shows: hidden files it does not show are
                // not selected, or a Delete would take them unseen.
                let ids = p.order();
                let cursor = p.selection.cursor;
                let ids = p.covered(ids.iter().copied(), None);
                p.selection.set(ids);
                p.selection.cursor = cursor.or(p.selection.cursor);
                Ok(Outcome::Done)
            },
        )
        .shows();

        c.register::<PaneArg, _>(
            "core",
            Topic::Select,
            "select_invert",
            words!(
                app_select_invert = "Invert selection",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_select_invert_description =
                    "Select what is shown and not selected, and deselect the rest"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let mut ws = app.workspace.write();
                let p = ws.pane_mut(pane).ok_or_else(no_pane)?;
                let order = p.order();
                let inverted = p.covered(
                    order
                        .iter()
                        .copied()
                        .filter(|id| !p.selection.contains(*id)),
                    None,
                );
                let cursor = p.selection.cursor;
                p.selection.set(inverted);
                p.selection.cursor = cursor.or(p.selection.cursor);
                Ok(Outcome::Done)
            },
        )
        .shows();

        c.register::<PaneArg, _>(
            "core",
            Topic::Select,
            "select_none",
            words!(
                app_select_none = "Clear selection",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(app_select_none_description = "Deselect everything"),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                if let Some(p) = app.workspace.write().pane_mut(pane) {
                    p.selection.clear();
                }
                Ok(Outcome::Done)
            },
        )
        .shows();

        let sweep = c.register::<SweepArgs, _>(
            "core", Topic::Select,
            "select_sweep",
            words!(
                app_select_sweep = "Select as the cursor moves",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_select_sweep_description = "Hold a range from the cursor: moving selects, or with `unset` deselects, what lies between"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let mut ws = app.workspace.write();
                let p = ws
                    .pane_mut(pane)
                    .ok_or_else(no_pane)?;
                let order = p.order();
                let (selection, ways) = p.selecting();
                match selection.cursor.and_then(|cursor| at_in(&order, cursor, a.at)) {
                    Some(at) => selection.sweep_start_at(a.unset, at, &order, ways),
                    None => selection.sweep_start(a.unset, &order, ways),
                }
                Ok(Outcome::Done)
            },
        );
        sweep.forms([Form::new(
            serde_json::json!({ "unset": true }),
            words!(app_select_sweep_unset = "Deselect as the cursor moves"),
        )]);
        sweep.shows();

        c.register::<PaneArg, _>(
            "core",
            Topic::Select,
            "select_sweep_end",
            words!(
                app_select_sweep_end = "Stop selecting as the cursor moves",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_select_sweep_end_description =
                    "End the range held from the cursor, keeping what it covers"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                if let Some(p) = app.workspace.write().pane_mut(pane) {
                    p.selection.sweep_end();
                }
                Ok(Outcome::Done)
            },
        )
        .shows();

        c.register::<ExpandArgs, _>(
            "core",
            Topic::View,
            "expand",
            words!(
                app_expand = "Expand folder",
                note = "An action's name: open a folder in place, under the one shown, as a tree does."
            ),
            words!(
                app_expand_description = "Open folders in place under the one shown, as the tree view draws them, or close them"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                if a.mode == ExpandMode::CollapseAll {
                    app.collapse_all(pane);
                    return Ok(Outcome::Done);
                }
                if app.fold_found_tree(pane, &a) {
                    app.wake();
                    return Ok(Outcome::Done);
                }
                // Which of them are folders or places, and where they lead.
                let leads: Vec<(EntryId, Location)> = {
                    let ws = app.workspace.read();
                    let p = ws
                        .pane(pane)
                        .filter(|p| p.open.is_some())
                        .ok_or_else(shows_nothing)?;
                    let ids: Vec<EntryId> = if a.ids.is_empty() {
                        p.selection.iter().collect()
                    } else {
                        a.ids.clone()
                    };
                    ids.into_iter()
                        .filter_map(|id| Some((id, p.leads_to(id)?)))
                        .collect()
                };
                if leads.is_empty() {
                    return Err(crate::command::NothingSelected.into());
                }
                {
                    let mut ws = app.workspace.write();
                    let p = ws
                        .pane_mut(pane)
                        .ok_or_else(no_pane)?;
                    for (at, location) in leads {
                        // Open at this row: one open at another (the same
                        // folder under another root) moves here when
                        // opened, and stays where it is when this closes.
                        let open = p.is_open_at(at);
                        match a.mode {
                            ExpandMode::Expand | ExpandMode::Toggle if !open => {
                                p.expand(location, at);
                            }
                            ExpandMode::Collapse | ExpandMode::Toggle if open => {
                                p.collapse(&location);
                            }
                            _ => {}
                        }
                    }
                }
                app.open_expanded(pane);
                app.wake();
                Ok(Outcome::Done)
            },
        )
        .shows();

        c.register::<ChooseRootArgs, _>(
            "core",
            Topic::View,
            "folders.choose",
            words!(
                app_folders_choose = "Show in Folders",
                note = "An action's name: show or hide one of the Folders pane's roots (Home, a drive, a server), as its heading's checklist does (ADR-154)."
            ),
            words!(
                app_folders_choose_description = "Show or hide a root of the Folders pane: Home, a drive or a server"
            ),
            |a, app| {
                let window = a
                    .window
                    .unwrap_or_else(|| app.workspace.read().active_window_id());
                app.choose_root(window, &a.key, a.shown);
                Ok(Outcome::Done)
            },
        )
        .shows();

        c.register::<PaneArg, _>(
            "core",
            Topic::View,
            "folders.hide",
            words!(
                app_folders_hide = "Hide from Folders",
                note = "An action's name: stop showing the roots selected in the Folders pane (Home, a drive, a server), as its heading's checklist does (ADR-154)."
            ),
            words!(
                app_folders_hide_description = "Stop showing the roots selected in the Folders pane"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let (window, chosen) = {
                    let ws = app.workspace.read();
                    let p = ws.pane(pane).filter(|p| p.is_folders()).ok_or_else(no_pane)?;
                    let chosen: std::collections::HashSet<EntryId> =
                        p.selection.iter().filter(|id| id.is_place()).collect();
                    (ws.window_of(pane).ok_or_else(no_pane)?, chosen)
                };
                for (place, _) in crate::roots::offered(app) {
                    let key = place.key();
                    if chosen.contains(&crate::roots::row_id(&key)) {
                        app.choose_root(window, &key, false);
                    }
                }
                Ok(Outcome::Done)
            },
        )
        .shows();

        c.register::<RevealFolderArgs, _>(
            "core",
            Topic::View,
            "folders.reveal",
            words!(
                app_folders_reveal = "Show in the Folders pane",
                note = "An action's name: open the Folders pane's tree down to a folder and select it, as it does for the folder the files show (ADR-154)."
            ),
            words!(
                app_folders_reveal_description = "Open the Folders pane's tree down to a folder and select it"
            ),
            |a, app| {
                let window = a
                    .window
                    .unwrap_or_else(|| app.workspace.read().active_window_id());
                // An agent's walk goes on at the pumps after its call,
                // opening each folder on the way as that call
                // (`Pane::walk_to`, `App::open_expanded`).
                app.reveal_in_folders(
                    window,
                    a.folder.as_ref().map(|f| f.0.as_path()),
                    crate::workspace::Under::Any,
                );
                Ok(Outcome::Done)
            },
        )
        .shows();

        c.register::<HydrateArgs, _>(
            "core",
            Topic::Files,
            "hydrate",
            words!(
                app_hydrate = "Load metadata",
                note = "An action's name, for scripts and agents: read the files' sizes, dates and notes."
            ),
            words!(
                app_hydrate_description = "Request metadata for entries (views call this for visible rows)"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let (groups, lent) = app
                    .workspace
                    .read()
                    .pane(pane)
                    .map(|p| (p.by_location(&a.ids), p.lent_paths(&a.ids)))
                    .unwrap_or_default();
                let priority = if a.off_screen {
                    Priority::Normal
                } else {
                    Priority::Visible
                };
                for (open, ids) in groups {
                    open.hydrate(&ids, priority);
                }
                app.read_lent(pane, lent, priority);
                Ok(Outcome::Done)
            },
        )
        .shows();

        c.register::<EntriesArgs, _>(
            "core", Topic::Files,
            "entries",
            words!(
                app_entries = "List entries",
                note = "An action's name, for scripts and agents."
            ),
            words!(
                app_entries_description = "What a pane shows, in its order (sorted, filtered, with the folders opened in place), or with `location` what a folder holds, listed without showing it: each entry's id, name, path, kind, size and modification time (seconds since 1970), and whether it is selected; from `offset`, at most `limit`. `complete: false`: the listing was still arriving, ask again. `index`, when present: an index gave the answer (`by` says which; `proof` how far it is proven: `live`, the files as they are, `checked`, compared with its folders at `at`, or `as_of`, as of `at`, so a file made, renamed or removed since is not in it; `at` in seconds since 1970; `nearest`, when present: a search by meaning looked only at that many of the files its index ranks nearest, and more may match past them, which a search of a smaller folder or with other words finds; with `gone: true`, its index went away while it was asked for more (turned off, or the folder no longer indexed), and a search finds them once it answers again). `as_of`, when present: the answer is an index's as of its last update (`by` says which, `updated` when, in seconds since 1970). `excluded`, when present: how many files and folders below the root the search walked past (the folders left out in Settings › Exclusions, caches, trash, network folders); `excluded:yes` in the search walks those folders too",
                note = "kind: whether an entry is a file, a folder or a link, the field's name in the answer."
            ),
            |a, app| {
                use crate::entry::keys;
                let info = |id: EntryId, e: &crate::entry::Entry, path: Option<PathBuf>, selected: bool| EntryInfo {
                    id,
                    name: PathArg(e.name.clone().into()),
                    path: path.map(PathArg),
                    kind: e.kind,
                    folder: e.is_dir() || id.is_place(),
                    size: e.metadata.value(keys::SIZE).and_then(crate::Value::as_u64),
                    modified: e
                        .metadata
                        .value(keys::MODIFIED)
                        .and_then(crate::Value::as_time)
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs()),
                    selected,
                };
                let limit = a.limit.unwrap_or(200);
                if let Some(location) = &a.location {
                    let location = Location::parse_os(location.as_os_str());
                    return app.listed_elsewhere(&location, a.hidden, a.offset, limit, info);
                }
                let pane = app.pane_or_active(a.pane);
                app.await_listing(pane);
                let withheld = app.withheld(pane);
                let ws = app.workspace.read();
                let p = ws
                    .pane(pane)
                    .ok_or_else(|| {
                        words!(
                            app_no_pane_numbered = "no pane { $pane }",
                            pane = format!("{pane:?}"),
                            note = "An error answered to a script or an agent: the pane it named, by its number (as written)."
                        )
                    })?;
                let order: Vec<EntryId> = p
                    .order()
                    .iter()
                    .copied()
                    .filter(|id| !withheld.contains(id))
                    .collect();
                let entries: Vec<EntryInfo> = order
                    .iter()
                    .skip(a.offset)
                    .take(limit)
                    .filter_map(|&id| {
                        Some(info(id, p.entry(id)?, p.path_of(id), p.selection.contains(id)))
                    })
                    .collect();
                let mut answer = serde_json::json!({
                    "pane": pane,
                    "location": p.shown(),
                    "complete": p.listing.is_complete(),
                    "total": order.len(),
                    "selected": p.selection.iter().filter(|id| !withheld.contains(id)).count(),
                    "entries": entries,
                });
                say_rests_on(&mut answer, p.listing.rests_on());
                say_left_out(&mut answer, p.listing.left_out());
                Ok(Outcome::Value(answer))
            },
        )
        .data();

        c.register::<RenameArgs, _>(
            "core",
            Topic::Files,
            "rename",
            words!(
                app_rename = "Rename",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_rename_description = "Rename the selected entry, or the one given (plan)"
            ),
            |a, app| {
                // What its place opens in its own way (`Verbs::open`) keeps
                // the name its place gives it, though a file may stand
                // behind it.
                let pane = app.pane_or_active(a.pane);
                if a.entries.is_empty() && app.opens_with(pane).is_some() {
                    let name = {
                        let ws = app.workspace.read();
                        ws.pane(pane).and_then(|p| {
                            let id = chosen(p).iter().next()?;
                            Some(p.entry(id)?.name_str().into_owned())
                        })
                    };
                    if let Some(name) = name {
                        anyhow::bail!(words!(
                            app_rename_fixed = "{ $name } cannot be renamed",
                            name = words::Name(name),
                            note = "An error: Rename asked of what is listed but is no file, and whose name no one here may change (an application). name: its name."
                        ))
                    }
                }
                let refs = app.targets(a.pane, a.entries)?;
                let [r] = refs.as_slice() else {
                    anyhow::bail!(words!(
                        app_rename_one = "rename needs exactly one entry",
                        note = "An error: Rename asked with none, or several, selected."
                    ))
                };
                let new_name = a.new_name.into_inner().into_os_string();
                op::valid_file_name(&new_name)?;
                Ok(Outcome::Plan(Plan::with_steps(
                    // The name unquoted, as the title has always said it,
                    // its controls shown (a `Folder`'s way).
                    words!(
                        app_rename_title = "rename to { $name }",
                        name = words::Folder(new_name.display().to_string()),
                        note = "An action's title: the file's new name. Begins in lower case: said inside other words too."
                    ),
                    vec![Box::new(op::Rename {
                        entry: r.clone(),
                        new_name,
                    })],
                )))
            },
        )
        .in_dialogs()
        .plans();

        c.register::<TransferArgs, _>(
            "core", Topic::Files,
            "move",
            words!(
                app_move = "Move to…",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_move_description = "Move the selection, or the entries given, to a directory (plan); on_conflict says what becomes of a name taken there"
            ),
            |a, app| {
                let dest = destination(&a.dest)?;
                Ok(transfer_plan(
                    targets_plan(
                        app,
                        a.pane,
                        a.entries,
                        |taken| op::transfer_words(op::Carried::Move, taken, &dest),
                        |e| Box::new(op::Move::new(e, dest.clone())),
                    )?,
                    a.on_conflict,
                ))
            },
        )
        .plans();

        c.register::<TransferArgs, _>(
            "core", Topic::Files,
            "copy",
            words!(
                app_copy = "Copy to…",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_copy_description = "Copy the selection, or the entries given, to a directory (plan); on_conflict says what becomes of a name taken there"
            ),
            |a, app| {
                let dest = destination(&a.dest)?;
                Ok(transfer_plan(
                    targets_plan(
                        app,
                        a.pane,
                        a.entries,
                        |taken| op::transfer_words(op::Carried::Copy, taken, &dest),
                        |e| Box::new(op::Copy::from_settings(e, dest.clone(), &app.settings)),
                    )?,
                    a.on_conflict,
                ))
            },
        )
        .plans();

        c.register::<TransferArgs, _>(
            "core", Topic::Files,
            "link",
            words!(
                app_link = "Link to…",
                note = "An action's name: make links to the files in another folder."
            ),
            words!(
                app_link_description = "Make a link in a directory to each of the selection, or the entries given, under its name (plan); on_conflict says what becomes of a name taken there"
            ),
            |a, app| {
                let dest = destination(&a.dest)?;
                Ok(transfer_plan(
                    targets_plan(
                        app,
                        a.pane,
                        a.entries,
                        |taken| op::transfer_words(op::Carried::Link, taken, &dest),
                        |e| Box::new(op::Link::new(e, dest.clone())),
                    )?,
                    a.on_conflict,
                ))
            },
        )
        .plans();

        c.register::<AccessArgs, _>(
            "core", Topic::Files,
            "set_access",
            words!(
                app_set_access = "Change access",
                note = "An action's name: change who may read, write and run files."
            ),
            words!(
                app_set_access_description = "Change who may read, write and run the selection, or the entries given: `mode` as chmod takes it, `group` by number, `inside` for what folders hold (plan). What a link leads to changes; the owner never does"
            ),
            |a, app| {
                anyhow::ensure!(
                    a.mode.is_some() || a.group.is_some(),
                    words!(
                        app_access_nothing = "say a mode, a group or both",
                        note = "An error answered to a script or an agent that asked to change access and gave neither a mode (as chmod takes it) nor a group."
                    )
                );
                if let Some(mode) = &a.mode {
                    op::access::Mode::parse(mode)?;
                }
                let title = match (&a.mode, a.group) {
                    (Some(mode), None) => words!(
                        app_access_title = "change access ({ $mode })",
                        mode = mode.as_str(),
                        note = "An action's title: the mode as chmod takes it (644, u+x), as written. Begins in lower case: said inside other words too."
                    ),
                    (None, Some(group)) => words!(
                        app_group_title = "change group ({ $group })",
                        group = group.to_string(),
                        note = "An action's title: the group by its number. Begins in lower case: said inside other words too."
                    ),
                    _ => words!(
                        app_access_group_title = "change access and group",
                        note = "An action's title. Begins in lower case: said inside other words too."
                    ),
                };
                targets_plan(app, a.targets.pane, a.targets.entries, |_| title, |e| {
                    Box::new(op::access::SetAccess {
                        entry: e,
                        mode: a.mode.clone(),
                        group: a.group,
                        inside: a.inside,
                    })
                })
            },
        )
        .plans();

        c.register::<AccessSaidArgs, _>(
            "core",
            Topic::Files,
            "set_access.describe",
            words!(
                app_set_access_describe = "Say what a mode does",
                note = "An action's name, for scripts and agents: say in words what a mode as chmod takes it does."
            ),
            words!(
                app_set_access_describe_description = "Say in words what `mode` (as chmod takes it) makes of items whose mode is `current` (all sharing it, a number; else what each clause does to each), `folders` or `files` when they all are one (else both, said apart where they differ); an error for what is no mode, as `set_access` refuses it"
            ),
            |a, _| {
                let kinds = op::access::Kinds::of(a.folders, a.files);
                // As data: the window's field asks it (`ui.ask`'s
                // `describe`) and says it in its language.
                let says = op::access::said_words(&a.mode, a.current, kinds)?;
                Ok(Outcome::Value(serde_json::json!({ "says": says.to_data() })))
            },
        )
        .data();

        c.register::<TargetsArgs, _>(
            "core",
            Topic::Files,
            "trash",
            words!(
                app_trash = "Move to trash",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_trash_description = "Trash the selection, or the entries given (plan)"
            ),
            |a, app| {
                // A folder a program mounts across a network (sshfs, rclone,
                // GVfs) keeps no trash: what is there is deleted for good,
                // asked first as any deletion is (ADR-077).
                // A mount point itself stays a trash step, which refuses
                // it in words (`Trash`'s check): never a deletion that would
                // reach into the server.
                // Each entry is told where its folder is, a link on the way
                // followed (ADR-083 amended): one reached through a link
                // into a remote (`~/tablet`) is the remote's, whoever names
                // it (a pane's selection, a search's hit, an agent's path;
                // `where_each_is`).
                let refs = app.targets(a.pane, a.entries)?;
                let listed = where_each_is(&refs);
                // Where each is, and the remote whose program keeps no
                // trash holding it there (never its own mount point).
                let without: Vec<Option<(PathBuf, Arc<crate::fs::reach::Remote>)>> = listed
                    .into_iter()
                    .map(|(at, remote)| {
                        remote
                            .filter(|remote| remote.keeps_no_trash_at(&at))
                            .map(|remote| (at, remote))
                    })
                    .collect();
                let deleted = without.iter().flatten().count();
                // A server that keeps what is deleted in a trash of its own
                // (a cloud's, ADR-086) is said by the question itself.
                let for_good = without
                    .iter()
                    .flatten()
                    .filter(|(_, remote)| app.trash_of(remote).is_none())
                    .count();
                let kept_in = app.kept_in(without.iter().flatten().map(|(_, remote)| Some(&**remote)));
                let steps: Vec<Box<dyn op::Operation>> = refs
                    .into_iter()
                    .zip(&without)
                    .map(|(e, without)| -> Box<dyn op::Operation> {
                        if without.is_some() {
                            Box::new(op::Delete { entry: e })
                        } else {
                            Box::new(op::Trash { entry: e })
                        }
                    })
                    .collect();
                let all = steps.len();
                let mut plan = Plan::with_steps(
                    if deleted == all && all > 0 {
                        delete_title()
                    } else {
                        words!(
                            app_trash_title = "move to trash",
                            note = "An action's title: moving files to the trash. Begins in lower case: said inside other words too."
                        )
                    },
                    steps,
                );
                plan = plan.kept_in(kept_in);
                // Said after the question, which counts what is deleted
                // (`deleting.rs`): where they are, and what goes to the
                // trash beside them.
                let kept = all - deleted;
                Ok(Outcome::Plan(match (for_good, kept) {
                    (0, _) => plan,
                    (_, 0) => plan.with_note(
                        words!(
                            app_trash_none_kept = "{ $count ->
                                [1] It is in a network folder, which keeps no trash
                               *[other] They are in network folders, which keep no trash
                            }",
                            count = for_good,
                            note = "Said under the question asking to delete files for good, of those in network folders, which keep no trash: how many they are."
                        ),
                    ),
                    (_, kept) => plan.with_note(
                        words!(
                            app_trash_others_kept = "{ $count ->
                                [1] It is in a network folder, which keeps no trash
                               *[other] They are in network folders, which keep no trash
                            }; { $kept ->
                                [1] the other item goes to the trash
                               *[other] the other { $kept } items go to the trash
                            }",
                            count = for_good,
                            kept = kept,
                            note = "Said under the question asking to delete files for good, of those in network folders, which keep no trash (count), and the others, which go to the trash (kept)."
                        ),
                    ),
                }))
            },
        )
        .in_dialogs()
        .plans();

        c.register::<TargetsArgs, _>(
            "core",
            Topic::Files,
            "delete",
            words!(
                app_delete = "Delete permanently",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_delete_description = "Delete the selection, or the entries given, without trash (plan, irreversible)"
            ),
            |a, app| {
                // What stays on the disk, said where the listing knows it:
                // of the selection, whose rows it holds.
                let pane = app.pane_or_active(a.pane);
                let kept = a
                    .entries
                    .is_empty()
                    .then(|| app.selection_kept(pane))
                    .flatten();
                let refs = app.targets(a.pane, a.entries)?;
                // A server's trash keeping them all (a cloud's, ADR-086),
                // each told where it is, a link on the way followed: what
                // its question and its toast say they go to. Worked out
                // only where a server known keeps one.
                let kept_in = if app.servers_keep_trash() {
                    let listed = where_each_is(&refs);
                    app.kept_in(listed.iter().map(|(_, remote)| remote.as_deref()))
                } else {
                    None
                };
                let steps = refs
                    .into_iter()
                    .map(|e| -> Box<dyn op::Operation> { Box::new(op::Delete { entry: e }) })
                    .collect();
                let plan = Outcome::Plan(Plan::with_steps(delete_title(), steps).kept_in(kept_in));
                // Asked for good: its question may be turned off
                // (`core.delete_asks`), where `trash`'s deletions in a
                // network folder always ask.
                Ok(match (plan, kept.and_then(|k| k.words())) {
                    (Outcome::Plan(plan), Some(note)) => {
                        Outcome::Plan(plan.with_note(note).for_good())
                    }
                    (Outcome::Plan(plan), None) => Outcome::Plan(plan.for_good()),
                    (plan, _) => plan,
                })
            },
        )
        .plans();

        c.register::<MkdirArgs, _>(
            "core",
            Topic::Files,
            "mkdir",
            words!(
                app_mkdir = "New folder",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_mkdir_description =
                    "Create a folder in the folder given in `in`, or the one the pane shows (plan)"
            ),
            |a, app| {
                let dir = a.folder(app)?;
                let name = a.name.into_inner().into_os_string();
                op::valid_file_name(&name)?;
                Ok(Outcome::Plan(Plan::with_steps(
                    new_folder_title(&name.display().to_string()),
                    vec![Box::new(op::Mkdir {
                        path: dir.join(name),
                    })],
                )))
            },
        )
        .in_dialogs()
        .plans();

        c.register::<MkdirArgs, _>(
            "core", Topic::Files,
            "new_file",
            words!(
                app_new_file = "New file",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_new_file_description = "Create an empty file in the folder given in `in`, or the one the pane shows (plan); a name ending in / makes a folder"
            ),
            |a, app| {
                let dir = a.folder(app)?;
                let name = a.name.into_inner().into_os_string();
                // A name ending in `/` is a folder, as yazi makes one.
                if let Some(folder) = name.to_str().and_then(|n| n.strip_suffix('/')) {
                    op::valid_file_name(std::ffi::OsStr::new(folder))?;
                    return Ok(Outcome::Plan(Plan::with_steps(
                        new_folder_title(folder),
                        vec![Box::new(op::Mkdir {
                            path: dir.join(folder),
                        })],
                    )));
                }
                op::valid_file_name(&name)?;
                Ok(Outcome::Plan(Plan::with_steps(
                    // The name unquoted, as the title has always said it,
                    // its controls shown (a `Folder`'s way).
                    words!(
                        app_new_file_title = "new file { $name }",
                        name = words::Folder(name.display().to_string()),
                        note = "An action's title: the new file's name. Begins in lower case: said inside other words too."
                    ),
                    vec![Box::new(op::NewFile {
                        path: dir.join(name),
                    })],
                )))
            },
        )
        .plans();

        c.register::<PlanDiffArgs, _>(
            "core",
            Topic::Files,
            "plan_diff",
            words!(
                app_plan_diff = "Preview plan",
                note = "An action's name, for scripts and agents: say what each step of a plan would do, doing nothing."
            ),
            words!(
                app_plan_diff_description = "Dry-run a plan and return what each step would do"
            ),
            |a, app| {
                let plan = plan_given(app, &a.plan)?;
                Ok(Outcome::Value(serde_json::to_value(
                    plan.diff(&app.companions),
                )?))
            },
        )
        .data();

        c.register::<ApplyPlanArgs, _>(
            "core", Topic::Files,
            "apply_plan",
            words!(
                app_apply_plan = "Apply plan",
                note = "An action's name, for scripts and agents."
            ),
            words!(
                app_apply_plan_description = "Apply a plan given as data (plan): as any command's, the caller applies it, at once for the user's own gesture, after review for an agent"
            ),
            |a, app| Ok(Outcome::Plan(plan_given(app, &a.plan)?)),
        )
        .plans();

        c.register::<CancelInArgs, _>(
            "core",
            Topic::Files,
            "cancel_in",
            words!(
                app_cancel_in = "Cancel what runs in a folder",
                note = "An action's name: cancel the copies, moves and other operations that touch a folder (a drive about to be unmounted)."
            ),
            words!(
                app_cancel_in_description = "Cancel the operations running or waiting that touch a folder or what it holds; what they did stays done, and can be undone"
            ),
            |a, app| {
                app.executor.cancel_under(&a.folder);
                Ok(Outcome::Done)
            },
        );

        c.register::<UndoArgs, _>(
            "core", Topic::Files,
            "undo",
            words!(
                app_undo = "Undo",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_undo_description = "Undo the most recent plan, or the plan or history entry named when nothing asked after it touched what it did (with_after, with an entry: with the entries after it that did, newest first); asked from outside the window, says what it took back, by the titles of the history's entries; from the window, it answers the ids its runs go by (runs), for the window to follow its own runs alone"
            ),
            |a, app| {
                anyhow::ensure!(
                    !(a.plan.is_some() && a.entry.is_some()),
                    words!(
                        app_undo_plan_or_entry = "name a plan or an entry, not both",
                        note = "An error answered to a script or an agent that asked Undo for both a plan and an entry of the history."
                    )
                );
                anyhow::ensure!(
                    !a.with_after || a.entry.is_some(),
                    words!(
                        app_undo_with_after = "with_after takes back an entry with what came after it: name the entry",
                        note = "An error answered to a script or an agent: with_after and entry are the arguments' names, as written."
                    )
                );
                if crate::scheduler::on_window_thread() {
                    let cancel = app.lifetime().child();
                    // Its run says what it did, or why it could not; the
                    // window follows it by the id it goes by.
                    let runs = match (a.plan, a.entry) {
                        (Some(plan), _) => vec![app.executor.undo_of(plan, cancel)],
                        (None, Some(entry)) if a.with_after => {
                            app.executor.undo_with_after(entry, &cancel)
                        }
                        (None, Some(entry)) => vec![app.executor.undo_entry(entry, cancel)],
                        (None, None) => vec![
                            match app.dialog_asking() {
                                Some(pane) => app.executor.undo_in(pane, cancel),
                                None => app.executor.undo(cancel),
                            }
                            .ok_or_else(nothing_to_undo)?,
                        ],
                    };
                    return Ok(Outcome::Value(serde_json::json!({ "runs": runs })));
                }
                // A script or an agent waits, and is told what it took back:
                // the entries its runs took back, by their titles.
                let cancel = app.lifetime().child();
                if let (Some(entry), true) = (a.entry, a.with_after) {
                    // Newest first, each once the one before ended; the
                    // first that does not go stops the rest.
                    let mut all: Option<op::ExecResult> = None;
                    let mut undone = Vec::new();
                    for seq in app.executor.with_after(entry) {
                        let Some(r) = app.executor.undo_entry_blocking(seq, &cancel) else {
                            break;
                        };
                        let stop = r.error.is_some() || r.cancelled;
                        if !stop {
                            undone.extend(r.entry_title.clone());
                        }
                        all = Some(match all {
                            None => r,
                            Some(sum) => op::ExecResult {
                                applied: sum.applied + r.applied,
                                skipped: sum.skipped + r.skipped,
                                left_out: sum.left_out + r.left_out,
                                error: sum.error.or(r.error),
                                cancelled: sum.cancelled || r.cancelled,
                                undoable: sum.undoable || r.undoable,
                                complete: sum.complete && r.complete,
                                entry_title: r.entry_title,
                            },
                        });
                        if stop {
                            break;
                        }
                    }
                    let result = all.ok_or_else(nothing_to_undo)?;
                    return Ok(replayed("undone", undone, &result));
                }
                let result = match (a.plan, a.entry) {
                    (Some(plan), _) => app.executor.undo_of_blocking(plan, &cancel),
                    (None, Some(entry)) => app.executor.undo_entry_blocking(entry, &cancel),
                    (None, None) => app.executor.undo_blocking(&cancel),
                }
                .ok_or_else(nothing_to_undo)?;
                Ok(replayed("undone", &result.entry_title, &result))
            },
        )
        .in_dialogs();

        c.register::<RedoArgs, _>(
            "core", Topic::Files,
            "redo",
            words!(
                app_redo = "Redo",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_redo_description = "Redo the most recently undone plan, or the undone history entry named when nothing undone after it touched what it did; asked from outside the window, says what it applied again; from the window, it answers the id its run goes by (runs), as Undo does"
            ),
            |a, app| {
                if crate::scheduler::on_window_thread() {
                    let cancel = app.lifetime().child();
                    let run = match a.entry {
                        Some(entry) => app.executor.redo_entry(entry, cancel),
                        None => match app.dialog_asking() {
                            Some(pane) => app.executor.redo_in(pane, cancel),
                            None => app.executor.redo(cancel),
                        }
                        .ok_or_else(nothing_to_redo)?,
                    };
                    return Ok(Outcome::Value(serde_json::json!({ "runs": [run] })));
                }
                let cancel = app.lifetime().child();
                let result = match a.entry {
                    Some(entry) => app.executor.redo_entry_blocking(entry, &cancel),
                    None => app.executor.redo_blocking(&cancel),
                }
                .ok_or_else(nothing_to_redo)?;
                Ok(replayed("redone", &result.entry_title, &result))
            },
        )
        .in_dialogs();

        c.register::<NoArgs, _>(
            "core", Topic::Files,
            "history",
            words!(
                app_history = "Undo history",
                note = "The name of an action, in the palette, menus and F1's list."
            ),
            words!(
                app_history_description = "Return the actions Undo can take back, newest first (ADR-079, 13). Each gives its `entry` (what undo and redo are given as `entry`), its `title`, `at`: when it applied (seconds since 1970, UTC), its `state` (running, waiting, done or undone), `can`: what its Undo, or an undone action's Redo, can do now (`now`; `once_ended`, while it runs or waits; `after`, once the action it names is undone or redone first; `going`, while it is being undone or redone; `never`), and `with`: the entries an undo given `with_after` takes back with it"
            ),
            |_, app| Ok(Outcome::Value(serde_json::to_value(app.executor.history())?)),
        )
        .data();

        c.register::<RetryArgs, _>(
            "core", Topic::Files,
            "retry",
            words!(
                app_retry = "Retry",
                note = "An action's name: run again what an operation stopped by an error had left."
            ),
            words!(
                app_retry_description = "Run again what a plan stopped by an error had left, the last one stopped unless told which; what it applies is undone with that plan; asked from outside the window, says what it applied"
            ),
            |a, app| {
                let plan = a
                    .plan
                    .or_else(|| app.executor.last_stopped_of(app.dialog_asking()))
                    .ok_or_else(nothing_to_retry)?;
                if crate::scheduler::on_window_thread() {
                    anyhow::ensure!(
                        app.executor.retry(plan, app.lifetime().child()),
                        nothing_to_retry()
                    );
                    return Ok(Outcome::Done);
                }
                let title = app.executor.stopped_title(plan);
                let result = app
                    .executor
                    .retry_blocking(plan, &app.lifetime().child())
                    .ok_or_else(nothing_to_retry)?;
                Ok(replayed("retried", &title, &result))
            },
        )
        .in_dialogs();

        c.register::<NoArgs, _>(
            "core", Topic::Files,
            "running",
            words!(
                app_running = "Running operations",
                note = "An action's name, for scripts and agents."
            ),
            words!(
                app_running_description = "Return the operations running, in the order they started: each one's title, steps ended, bytes done and in all when known (planned), speed in bytes a second and time left in seconds while they can be told, and the files a server still takes (ADR-113)"
            ),
            |_, app| Ok(Outcome::Value(serde_json::to_value(app.executor.running())?)),
        )
        .data();

        c.register::<ArrivingArgs, _>(
            "core", Topic::Files,
            "arriving",
            words!(
                app_arriving = "Arriving in a folder",
                note = "An action's name, for scripts and agents: what operations still bring into a folder."
            ),
            words!(
                app_arriving_description = "Return what the operations waiting and running bring into a folder (the pane's when none is given) and has not landed (ADR-135): each item's name there, the plan that brings it, its state (waiting, starting, copying with others at the batch's fraction, moving at its own fraction from 0 to 1, landed: in place while its operation goes on), whether its operation is paused, what it is copied or moved from, and whether it is a folder or a file of what size"
            ),
            |a, app| {
                let folder = match &a.folder {
                    Some(folder) => crate::os_path::absolute(folder)?.to_owned(),
                    None => app.pane_dir(app.pane_or_active(a.pane))?,
                };
                Ok(Outcome::Value(arriving_said(&app.executor.arriving_in(&folder))))
            },
        )
        .data();

        c.register::<NoArgs, _>(
            "core",
            Topic::Skwir,
            "commands",
            words!(
                app_commands = "List commands",
                note = "An action's name, for scripts and agents."
            ),
            words!(
                app_commands_description =
                    "Return every registered command with its argument schema"
            ),
            |_, app| Ok(Outcome::Value(serde_json::to_value(app.commands.list())?)),
        )
        .data();
    }
}

/// What `sort`'s `args` make it do beyond showing (ADR-044): given
/// `folders_first` or `hidden_place`, it keeps the user's preference, in
/// all of their windows (ADR-145, 3), or what a folder remembers
/// (ADR-132), which an agent's call asks the user for first, as one of
/// `settings.apply` does. The dialogs' own, which it sets in a dialog's
/// pane, no call from elsewhere reaches (ADR-141, 8).
fn sort_effect(args: &serde_json::Value) -> Option<crate::command::Effect> {
    ["folders_first", "hidden_place"]
        .iter()
        .any(|key| args.get(key).is_some_and(|value| !value.is_null()))
        .then_some(crate::command::Effect::Keeps)
}

/// `sort`'s forms: each key, each way, in words (ADR-024).
fn sort_forms() -> Vec<Form> {
    let mut forms = vec![
        Form::new(
            serde_json::json!({ "ascending": true }),
            words!(app_sort_ascending = "Sort ascending"),
        ),
        Form::new(
            serde_json::json!({ "ascending": false }),
            words!(app_sort_descending = "Sort descending"),
        ),
    ];
    for key in crate::location::SortKey::ALL {
        let named = key.phrase_words();
        let [(_, up), (_, down)] = key.direction_words();
        let way = |way: Words| {
            words!(
                app_sort_by_way = "Sort by { $key }, { $way }",
                key = named.clone(),
                way = way,
                note = "An action's name in the palette: what the files are sorted by (date modified), then its direction (oldest first, A to Z)."
            )
        };
        forms.push(Form::new(
            serde_json::json!({ "key": key }),
            words!(
                app_sort_by = "Sort by { $key }",
                key = named.clone(),
                note = "An action's name in the palette: what the files are sorted by (name, date modified)."
            ),
        ));
        forms.push(Form::new(
            serde_json::json!({ "key": key, "ascending": true }),
            way(up),
        ));
        forms.push(Form::new(
            serde_json::json!({ "key": key, "ascending": false }),
            way(down),
        ));
    }
    forms
}

/// The palette's forms of `group`: by each key, and its directions.
fn group_forms() -> Vec<Form> {
    let mut forms = vec![
        Form::new(
            serde_json::json!({ "by": "none" }),
            words!(app_group_none = "Do not group"),
        ),
        Form::new(
            serde_json::json!({ "by": "same_as_sort" }),
            words!(
                app_group_as_sorted = "Group the same as the sort",
                note = "An action's name: group the files by what they are sorted by, in its direction."
            ),
        ),
    ];
    for key in crate::location::SortKey::ALL {
        let named = key.phrase_words();
        let [(_, up), (_, down)] = key.direction_words();
        let way = |way: Words| {
            words!(
                app_group_by_way = "Group by { $key }, { $way }",
                key = named.clone(),
                way = way,
                note = "An action's name in the palette: what the files are grouped by (date modified), then the groups' direction (oldest first, A to Z)."
            )
        };
        forms.push(Form::new(
            serde_json::json!({ "by": key }),
            words!(
                app_group_by = "Group by { $key }",
                key = named.clone(),
                note = "An action's name in the palette: what the files are grouped by (name, date modified)."
            ),
        ));
        forms.push(Form::new(
            serde_json::json!({ "by": key, "ascending": true }),
            way(up),
        ));
        forms.push(Form::new(
            serde_json::json!({ "by": key, "ascending": false }),
            way(down),
        ));
    }
    forms
}

#[cfg(test)]
mod tests {
    use super::common_parent;
    use std::path::{Path, PathBuf};

    /// A search by meaning that looked at only the files its index ranks
    /// nearest tells agents how many, and, where its index went away while
    /// it was asked for more, that it went (`gone`): what finds more there
    /// is the index answering again, not a smaller folder (review r5, R5-3).
    #[test]
    fn a_search_by_meaning_tells_agents_how_far_it_looked_and_why() {
        use crate::coverage::{Proof, Why};
        use crate::location::{Nearest, RestsOn};
        let said = |gone: bool| {
            let rests_on = RestsOn {
                by: crate::words::Words::as_written("the index of meaning"),
                proof: Proof::NotCovered(Why::Outside),
                unread: 0,
                nearest: Some(Nearest { count: 800, gone }),
            };
            let mut answer = serde_json::json!({});
            super::say_rests_on(&mut answer, Some(&rests_on));
            answer["index"].clone()
        };
        let index = said(true);
        assert_eq!(index["nearest"], 800);
        assert_eq!(index["gone"], true);
        let index = said(false);
        assert_eq!(index["nearest"], 800);
        assert!(index.get("gone").is_none());
    }

    #[test]
    fn the_common_parent_is_the_nearest_folder_they_share() {
        let parent = |paths: &[&str]| common_parent(paths.iter().map(Path::new));
        assert_eq!(parent(&[]), None);
        assert_eq!(parent(&["/a/b/c.txt"]), Some(PathBuf::from("/a/b")));
        assert_eq!(
            parent(&["/a/b/c.txt", "/a/b/d e/f.txt", "/a/b/g"]),
            Some(PathBuf::from("/a/b"))
        );
        // By whole components, never a shared prefix of a name.
        assert_eq!(
            parent(&["/data/ab/x", "/data/ac/y"]),
            Some(PathBuf::from("/data"))
        );
        assert_eq!(parent(&["/x/1", "/y/2"]), Some(PathBuf::from("/")));
    }

    /// A question that stays belongs to the plugin that asked it: asked
    /// while that is off, it is not; queued when it is turned off, it goes,
    /// and what others said stays. What the plugin said goes with it too.
    #[test]
    fn a_question_goes_with_the_plugin_that_asked_it() {
        use super::NotifyLevel;
        let tmp = tempfile::tempdir().unwrap();
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let texts = |app: &super::App| -> Vec<String> {
            app.take_notifications()
                .iter()
                .map(|n| n.text.english())
                .collect()
        };
        let said = |text: &str| crate::words::Words::as_written(text.to_owned());
        app.ask_quietly("asker", said("Asked?"), Vec::new());
        app.notify(NotifyLevel::Info, said("Said"));
        let asked = app.take_notifications();
        assert_eq!(asked[0].owner.as_deref(), Some("asker"));
        assert!(asked[0].question.is_some());
        assert_eq!(asked[1].owner, None);
        assert_eq!(asked[1].question, None);
        let question = asked[0].question.unwrap();
        assert!(app.question_stands("asker", question));
        app.ask_quietly("asker", said("Asked?"), Vec::new());
        app.notify_from("asker", NotifyLevel::Info, said("Its notice"), Vec::new());
        app.notify(NotifyLevel::Info, said("Said"));
        app.registry.set_owner_enabled("asker", false);
        app.unregister_owner("asker");
        assert_eq!(
            texts(&app),
            ["Said"],
            "what it asked and said goes, not what others said"
        );
        assert!(!app.question_stands("asker", question), "shown, it goes");
        app.ask_quietly("asker", said("Asked?"), Vec::new());
        app.notify_from("asker", NotifyLevel::Info, said("Its notice"), Vec::new());
        assert!(
            texts(&app).is_empty(),
            "turned off, it asks and says nothing"
        );
    }

    /// One question a plugin: asked again, it replaces the one before,
    /// queued or shown; taken back, it goes from the queue and no longer
    /// stands where it is shown. Another's stays.
    #[test]
    fn a_question_asked_again_or_taken_back_replaces_or_goes() {
        use crate::words::Words;
        let tmp = tempfile::tempdir().unwrap();
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let said = |text: &str| Words::as_written(text.to_owned());
        app.ask_quietly("asker", said("First?"), Vec::new());
        app.ask_quietly("other", said("Other's?"), Vec::new());
        app.ask_quietly("asker", said("Again?"), Vec::new());
        let taken = app.take_notifications();
        let texts: Vec<String> = taken.iter().map(|n| n.text.english()).collect();
        assert_eq!(texts, ["Other's?", "Again?"], "the one before is replaced");
        let shown = taken[1].question.unwrap();
        app.ask_quietly("asker", said("Third?"), Vec::new());
        assert!(
            !app.question_stands("asker", shown),
            "the one shown no longer stands once asked again"
        );
        app.take_back_question("asker");
        assert!(app.take_notifications().is_empty(), "taken back, unshown");
        assert!(!app.question_stands("asker", shown));
        let other = taken[0].question.unwrap();
        assert!(app.question_stands("other", other), "another's stands");
        app.take_back_question("other");
        assert!(!app.question_stands("other", other), "taken back, shown");
    }

    /// What another program's dialog is given is what is said, never a
    /// question that stays: that waits for a window of the user's own, in
    /// its order.
    #[test]
    fn a_question_that_stays_waits_for_a_window_of_the_users_own() {
        use super::NotifyLevel;
        use crate::words::Words;
        let tmp = tempfile::tempdir().unwrap();
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let texts = |said: Vec<super::Notification>| -> Vec<String> {
            said.iter().map(|n| n.text.english()).collect()
        };
        app.notify(
            NotifyLevel::Info,
            Words::as_written("Said first".to_owned()),
        );
        app.ask_quietly("asker", Words::as_written("Asked?".to_owned()), Vec::new());
        app.ask_quietly(
            "other",
            Words::as_written("Asked too?".to_owned()),
            Vec::new(),
        );
        app.notify(NotifyLevel::Info, Words::as_written("Said then".to_owned()));
        // Only another program's dialog is up: a question that stays has no
        // window yet.
        let dialog_alone =
            |_: Option<crate::workspace::PaneId>, stays: bool| (!stays).then_some(());
        let taken = |to: &dyn Fn(Option<crate::workspace::PaneId>, bool) -> Option<()>| {
            texts(
                app.take_notifications_to(to)
                    .into_iter()
                    .map(|((), n)| n)
                    .collect(),
            )
        };
        assert_eq!(taken(&dialog_alone), ["Said first", "Said then"]);
        assert!(taken(&dialog_alone).is_empty());
        assert_eq!(taken(&|_, _| Some(())), ["Asked?", "Asked too?"]);
    }

    /// What a window's action says is said in that window, another program's
    /// dialog's too, where its Undo runs (ADR-144, 2): said by the command
    /// itself or by the work it started on a worker; what no window asked
    /// names none.
    #[test]
    fn what_a_window_s_action_says_is_said_there() {
        use super::NotifyLevel;
        use crate::words::Words;
        use crate::workspace::PaneId;
        let tmp = tempfile::tempdir().unwrap();
        let app =
            std::sync::Arc::new(super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap());
        let dialog = PaneId(7);
        app.notify(
            NotifyLevel::Info,
            Words::as_written("No window's".to_owned()),
        );
        let (done, finished) = std::sync::mpsc::channel();
        {
            let _asking = super::asking_in(Some(dialog));
            app.notify_undoable(
                Words::as_written("Recent Folders cleared".to_owned()),
                false,
                crate::command::Invocation::new("ui.chooser_forget_folders"),
            );
            let worker = std::sync::Arc::clone(&app);
            app.scheduler.spawn(
                crate::scheduler::Priority::Normal,
                "said-from-a-worker",
                app.lifetime().child(),
                move || {
                    worker.notify(NotifyLevel::Done, Words::as_written("Tagged".to_owned()));
                    let _ = done.send(());
                },
            );
        }
        finished
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the worker said it");
        let said: Vec<(Option<PaneId>, String)> = app
            .take_notifications_to(|pane, _| Some(pane))
            .into_iter()
            .map(|(pane, n)| (pane, n.text.english()))
            .collect();
        assert_eq!(
            said,
            [
                (None, "No window's".to_owned()),
                (Some(dialog), "Recent Folders cleared".to_owned()),
                (Some(dialog), "Tagged".to_owned()),
            ]
        );
    }

    /// A plugin takes its handle when it registers, before the UI installs
    /// its hook: the handle still wakes the UI.
    #[test]
    fn a_wake_handle_taken_early_reaches_the_hook_installed_later() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let tmp = tempfile::tempdir().unwrap();
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let early = app.waker_handle();
        early();
        let woken = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&woken);
        app.set_waker(Some(Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        })));
        early();
        assert_eq!(woken.load(Ordering::SeqCst), 1);
        app.set_waker(None);
        early();
        assert_eq!(woken.load(Ordering::SeqCst), 1);
    }

    /// Where a location said it is reached replaces it only while its pane
    /// still shows it: a navigation meanwhile wins (ADR-077).
    #[test]
    fn a_redirect_replaces_only_what_still_shows() {
        use crate::Location;
        let tmp = tempfile::tempdir().unwrap();
        let [a, b, c] = ["a", "b", "c"].map(|name| {
            let dir = tmp.path().join(name);
            std::fs::create_dir(&dir).unwrap();
            Location::from_path(dir)
        });
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let pane = app.workspace.read().active_id();
        let from = |from| super::Opening {
            from: Some(from),
            ..super::Opening::default()
        };
        app.navigate(pane, &a).unwrap();
        app.navigate(pane, &b).unwrap();
        // `a` said it is reached at `c`, as the pane went on to `b`.
        app.open_in(pane, &c, from(&a), |p, _| p.replace_here(c.clone()))
            .unwrap();
        assert_eq!(app.pane_location(pane).as_ref(), Some(&b));
        app.open_in(pane, &c, from(&b), |p, _| p.replace_here(c.clone()))
            .unwrap();
        assert_eq!(app.pane_location(pane).as_ref(), Some(&c));
        let ws = app.workspace.read();
        assert_eq!(ws.pane(pane).unwrap().history.last(), Some(&c));
    }

    /// Where a location leads is shown as the step was (ADR-109): a place
    /// opened as kept keeps its words there, not only its lens.
    #[test]
    fn a_redirect_shows_the_step_filtered_as_it_was() {
        use crate::Location;
        let tmp = tempfile::tempdir().unwrap();
        let [a, b] = ["a", "it's b"].map(|name| {
            let dir = tmp.path().join(name);
            std::fs::create_dir(&dir).unwrap();
            Location::from_path(dir)
        });
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let pane = app.workspace.read().active_id();
        app.navigate_as_kept(pane, &a, Some("dunes été")).unwrap();
        app.follow_redirect(pane, &a, &b).unwrap();
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert_eq!(p.location(), Some(&b));
        assert_eq!(p.filter(), Some("dunes été"));
    }

    /// Delete Permanently is asked for good, so its question may be turned
    /// off (`core.delete_asks`); Move to Trash in a network folder, which
    /// deletes for good since no trash is kept there (ADR-077), is not,
    /// so it asks whatever the setting.
    #[cfg(target_os = "linux")]
    #[test]
    fn only_a_deletion_asked_so_is_for_good() {
        use crate::command::{Invocation, Outcome};
        let tmp = tempfile::tempdir().unwrap();
        let point = tmp.path().join("mount");
        let far = point.join("l'été far.txt");
        std::fs::create_dir_all(&point).unwrap();
        std::fs::write(&far, "x").unwrap();
        crate::fs::reach::pretend_remote(&point);
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let plan = |name: &str| {
            let args = serde_json::json!({ "entries": [far.to_string_lossy()] });
            match app.dispatch(&Invocation::with_args(name, &args)) {
                Ok(Outcome::Plan(plan)) => plan,
                other => panic!("{name}: expected a plan, got {other:?}"),
            }
        };
        let trashed = plan("trash");
        assert!(!trashed.undoable(), "deleted for good: no trash there");
        assert!(!trashed.asked_for_good, "asked for the trash");
        let deleted = plan("delete");
        assert!(!deleted.undoable());
        assert!(deleted.asked_for_good);
    }

    /// Move to Trash in a folder reached through a link into a network
    /// folder (`~/tablet`) deletes for good, asking, as it does named by
    /// the mount's path: the folder listed is told where the system
    /// opened it. The mount point itself, reached through a link too,
    /// stays a trash step, which refuses it; so does the link.
    #[cfg(target_os = "linux")]
    #[test]
    fn move_to_trash_through_a_link_into_a_remote_deletes_for_good() {
        use crate::Location;
        use crate::command::{Invocation, Outcome};
        let tmp = tempfile::tempdir().unwrap();
        let root = crate::os_path::canonical(tmp.path()).unwrap();
        let point = root.join("mount");
        std::fs::create_dir_all(&point).unwrap();
        std::fs::write(point.join("l'été far.txt"), "x").unwrap();
        crate::fs::reach::pretend_remote(&point);
        let (tablet, up) = (root.join("tablet"), root.join("up"));
        std::os::unix::fs::symlink(&point, &tablet).unwrap();
        std::os::unix::fs::symlink(&root, &up).unwrap();
        let app = super::App::new(super::AppConfig::ephemeral(&root)).unwrap();
        let pane = app.workspace.read().active_id();
        let trash = |shown: &Path, entry: &Path| {
            app.navigate(pane, &Location::from_path(shown)).unwrap();
            assert!(app.pump_until_complete(pane, std::time::Duration::from_secs(10)));
            let args = serde_json::json!({ "entries": [entry.to_string_lossy()] });
            match app.dispatch(&Invocation::with_args("trash", &args)) {
                Ok(Outcome::Plan(plan)) => plan,
                other => panic!("expected a plan, got {other:?}"),
            }
        };
        let far = trash(&tablet, &tablet.join("l'été far.txt"));
        assert!(!far.undoable(), "deleted for good: no trash there");
        assert_eq!(far.steps[0].kind(), "delete");
        let top = trash(&up, &up.join("mount"));
        assert_eq!(top.steps[0].kind(), "trash", "the mount point itself");
        // Its check refuses it as a mount point, by the rule its plan
        // asked, never as a name a remote holds.
        match &top.diff(&app.companions).steps[0].1 {
            crate::op::StepStatus::Conflict { reason } => {
                let said = reason.english();
                assert!(said.contains("eject it"), "{said}");
            }
            other => panic!("expected a conflict, got {other:?}"),
        }
        let link = trash(&root, &tablet);
        assert_eq!(link.steps[0].kind(), "trash", "the link is this machine's");
        // An entry of a folder the pane keeps open beside the one it shows
        // (a column, a folder opened in place) is told where that one is.
        app.keep_locations(pane, &[Location::from_path(&tablet)]);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let held = || {
            let opened = (app.workspace.read().pane(pane))
                .map(crate::workspace::Pane::held_open)
                .unwrap_or_default();
            opened.iter().any(|o| o.holds().as_ref() == Some(&point))
        };
        while !held() && std::time::Instant::now() < deadline {
            app.pump();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let args =
            serde_json::json!({ "entries": [tablet.join("l'été far.txt").to_string_lossy()] });
        let Ok(Outcome::Plan(kept)) = app.dispatch(&Invocation::with_args("trash", &args)) else {
            panic!("expected a plan");
        };
        assert_eq!(kept.steps[0].kind(), "delete", "kept beside: the remote's");
        // Any other path (a search's hit, an agent's), in a folder the pane
        // holds nowhere, is told where it is through its links too, its
        // question saying why it goes for good.
        std::fs::create_dir(point.join("deeper")).unwrap();
        std::fs::write(point.join("deeper").join("it's b.txt"), "b").unwrap();
        let up_too = root.join("up too");
        std::os::unix::fs::symlink(&root, &up_too).unwrap();
        let named = |path: &Path| {
            let args = serde_json::json!({ "entries": [path.to_string_lossy()] });
            match app.dispatch(&Invocation::with_args("trash", &args)) {
                Ok(Outcome::Plan(plan)) => plan,
                other => panic!("expected a plan, got {other:?}"),
            }
        };
        let hit = named(&tablet.join("deeper").join("it's b.txt"));
        assert_eq!(hit.steps[0].kind(), "delete", "held nowhere: the remote's");
        let said = (hit.note.as_ref()).map_or_else(String::new, crate::words::Words::english);
        assert!(
            said.contains("network folder, which keeps no trash"),
            "{said}"
        );
        let top = named(&up_too.join("mount"));
        assert_eq!(top.steps[0].kind(), "trash", "the mount point itself");
        let link = named(&up_too.join("tablet"));
        assert_eq!(link.steps[0].kind(), "trash", "the link is this machine's");
    }

    /// What a server keeps in its own trash (a cloud's, ADR-086) is said
    /// kept as the plan's maker found each file, never by its path's
    /// text: through a link into the server, it is kept; through a link
    /// inside the server's folder leading back onto this machine, it is
    /// this machine's, which Move to Trash puts in the trash (its plan's
    /// check taking the step it made) and Delete deletes for good, saying
    /// so. On the home's disk: the file is put in a trash.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_a_servers_trash_keeps_is_told_where_each_file_is() {
        use crate::command::{Invocation, Outcome};
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let root = crate::os_path::canonical(tmp.path()).unwrap();
        let drive = root.join("Drive");
        let here = root.join("here");
        std::fs::create_dir_all(&drive).unwrap();
        std::fs::create_dir_all(&here).unwrap();
        std::fs::write(drive.join("it's kept.txt"), "x").unwrap();
        std::fs::write(here.join("notes.txt"), "x").unwrap();
        let cloud = root.join("cloud");
        std::os::unix::fs::symlink(&drive, &cloud).unwrap();
        std::os::unix::fs::symlink(&here, drive.join("home notes")).unwrap();
        // The server's files on a device of its own, as a FUSE mount's.
        let on_drive = rustix::fs::makedev(0, 91);
        crate::fs::reach::pretend_mount(&drive, "fuse.rclone", Some(on_drive));
        let on_here = crate::fs::stat::id_of(&here).unwrap().dev;
        let app = super::App::new(super::AppConfig::ephemeral(root.join("app"))).unwrap();
        app.registry.remotes.add(
            "test",
            crate::fs::reach::Known {
                point: drive.clone(),
                address: None,
                label: crate::words::Words::as_written("Drive"),
                thumbnails: crate::fs::reach::Thumbnails::default(),
                forget: None,
                trash: Some(crate::words::Words::as_written("Google Drive's trash")),
                looked_at: None,
            },
        );
        let plan = |command: &str, entries: &[(&Path, u64)]| {
            let entries: Vec<_> = entries
                .iter()
                .map(|(path, dev)| {
                    serde_json::json!({ "id": { "dev": dev, "ino": 7 }, "path": path })
                })
                .collect();
            let args = serde_json::json!({ "entries": entries });
            match app.dispatch(&Invocation::with_args(command, &args)) {
                Ok(Outcome::Plan(plan)) => plan,
                other => panic!("expected a plan, got {other:?}"),
            }
        };
        let kept_in =
            |plan: &crate::op::Plan| plan.kept_in.as_deref().map(crate::words::Words::english);
        let kept = Some("Google Drive's trash".to_owned());
        let on_it = drive.join("it's kept.txt");
        let through = cloud.join("it's kept.txt");
        let back_home = drive.join("home notes").join("notes.txt");
        assert_eq!(kept_in(&plan("delete", &[(&on_it, on_drive)])), kept);
        assert_eq!(
            kept_in(&plan("delete", &[(&through, on_drive)])),
            kept,
            "through a link"
        );
        let home = plan("delete", &[(&back_home, on_here)]);
        assert_eq!(kept_in(&home), None, "a link out of it: gone for good");
        let both = plan("delete", &[(&on_it, on_drive), (&back_home, on_here)]);
        assert_eq!(kept_in(&both), None);
        let trashed = plan("trash", &[(&through, on_drive)]);
        assert_eq!(trashed.steps[0].kind(), "delete");
        assert_eq!(kept_in(&trashed), kept);
        let trashed = plan("trash", &[(&back_home, on_here)]);
        assert_eq!(
            trashed.steps[0].kind(),
            "trash",
            "this machine's: its trash"
        );
        assert_eq!(kept_in(&trashed), None);
        // Its check takes the step its plan made, by the same rule, and
        // applying it puts the file in this machine's trash.
        let file = crate::fs::stat::id_of(&here.join("notes.txt")).unwrap();
        let args = serde_json::json!({
            "entries": [{ "id": { "dev": file.dev, "ino": file.ino }, "path": back_home }]
        });
        let Ok(Outcome::Plan(trashed)) = app.dispatch(&Invocation::with_args("trash", &args))
        else {
            panic!("expected a plan");
        };
        assert_eq!(trashed.steps[0].kind(), "trash");
        assert!(
            trashed.is_applicable(&app.companions),
            "its check refuses it: {:?}",
            trashed.diff(&app.companions)
        );
        let done = app.executor.execute_blocking(&trashed, app.lifetime());
        assert_eq!(
            (done.applied, done.error.map(|e| e.english())),
            (1, None),
            "applied"
        );
        assert!(!here.join("notes.txt").exists(), "in the trash");
        assert!(drive.join("it's kept.txt").exists());
    }

    /// What a pane reads on demand (a picture's date, ADR-131) runs in the
    /// lane of what it reads (ADR-077): through a link into a remote, the
    /// remote's, never the shared one the link's own identity would say,
    /// which a server that stopped answering would hold.
    #[cfg(target_os = "linux")]
    #[test]
    fn fields_read_through_a_link_into_a_remote_run_in_its_lane() {
        use crate::scheduler::Lane;
        use std::collections::HashMap;
        use std::sync::Arc;
        use std::time::{Duration, Instant};
        type Read = Vec<(PathBuf, Option<Lane>)>;
        struct Lanes(parking_lot::Mutex<Read>);
        impl crate::fields::FieldProvider for Lanes {
            fn id(&self) -> &'static str {
                "test.lanes"
            }
            fn keys(&self) -> &'static [&'static str] {
                &[crate::entry::keys::TAKEN]
            }
            fn accepts(&self, _key: &str, _name: &std::ffi::OsStr) -> bool {
                true
            }
            fn read(
                &self,
                _key: &str,
                path: &Path,
                _cancel: &crate::cancel::CancelToken,
            ) -> anyhow::Result<Option<crate::entry::Value>> {
                let lane = crate::scheduler::running_lane();
                self.0.lock().push((path.to_path_buf(), lane));
                Ok(None)
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let root = crate::os_path::canonical(tmp.path()).unwrap();
        let (server, here) = (root.join("server"), root.join("here"));
        std::fs::create_dir_all(&server).unwrap();
        std::fs::create_dir_all(&here).unwrap();
        std::fs::write(server.join("l'été far.jpg"), "x").unwrap();
        std::fs::write(here.join("near.jpg"), "x").unwrap();
        let far = here.join("far.jpg");
        std::os::unix::fs::symlink(server.join("l'été far.jpg"), &far).unwrap();
        let on_server = rustix::fs::makedev(0, 92);
        crate::fs::reach::pretend_mount(&server, "fuse.sshfs", Some(on_server));
        let remote = crate::fs::reach::of(&server).unwrap().lane();
        let app = super::App::new(super::AppConfig::ephemeral(root.join("app"))).unwrap();
        let lanes = Arc::new(Lanes(parking_lot::Mutex::default()));
        app.fields.register("test", Arc::clone(&lanes) as _);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &crate::Location::from_path(&here))
            .unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        app.show_fields(pane, &[crate::entry::keys::TAKEN]);
        let deadline = Instant::now() + Duration::from_secs(10);
        while lanes.0.lock().len() < 2 && Instant::now() < deadline {
            app.pump();
            std::thread::sleep(Duration::from_millis(5));
        }
        let read: HashMap<PathBuf, Option<Lane>> = lanes.0.lock().iter().cloned().collect();
        assert_eq!(read.get(&far), Some(&Some(remote)), "{read:?}");
        assert_eq!(
            read.get(&here.join("near.jpg")),
            Some(&Some(Lane::SHARED)),
            "{read:?}"
        );
    }

    /// A remote folder is kept by its address (ADR-077): what the sidebar
    /// keeps of its mount's path names the address, and the place kept
    /// there is found from the path the pane shows (ADR-109).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_remote_folder_is_kept_by_its_address() {
        use crate::Location;
        use crate::registry::{Opens, Place};
        let tmp = tempfile::tempdir().unwrap();
        let point = tmp.path().join("mount");
        let photos = point.join("summer photos");
        std::fs::create_dir_all(&photos).unwrap();
        crate::fs::reach::pretend_remote(&point);
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        app.registry.remotes.add(
            "test",
            crate::fs::reach::Known {
                point: point.clone(),
                address: Some(Location::parse("sftp://me@example.com/")),
                label: crate::words::Words::as_written("me@example.com"),
                thumbnails: crate::fs::reach::Thumbnails::default(),
                forget: None,
                trash: None,
                looked_at: None,
            },
        );
        let shown = Location::from_path(&photos);
        let kept = app.kept_location(&shown);
        assert_eq!(kept.to_string(), "sftp://me@example.com/summer photos");
        let local = Location::from_path(tmp.path());
        assert_eq!(app.kept_location(&local), local, "a local folder as it is");
        app.registry.places.add(
            "test",
            Place {
                forget: Some(super::Invocation::new("test.forget")),
                opens: Opens::AsKept(Some("kind:image".into())),
                ..Place::new(
                    "searches",
                    crate::words::Words::as_written("Summer"),
                    "folder",
                    kept,
                )
            },
        );
        assert!(app.kept_place(&shown, Some("kind:image")).is_some());
        assert!(app.kept_place(&shown, None).is_none(), "filtered so only");
    }

    /// A lens is read again wherever a location is shown (ADR-107): a date
    /// it holds (`modified:today`) says the day it is read on, in a folder
    /// as in a search. Shown as it is, a folder has none.
    #[test]
    fn a_lens_is_read_again_where_a_location_is_shown() {
        use crate::Location;
        use crate::workspace::{Lens, ReadFilter};
        use std::sync::atomic::{AtomicUsize, Ordering};
        let tmp = tempfile::tempdir().unwrap();
        let [a, b, c] = ["a", "b", "c"].map(|name| {
            let dir = tmp.path().join(name);
            std::fs::create_dir(&dir).unwrap();
            Location::from_path(dir)
        });
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let reads = std::sync::Arc::new(AtomicUsize::new(0));
        let counted = std::sync::Arc::clone(&reads);
        let added = app.registry.filter_readers.add(
            "test",
            crate::registry::FilterReader {
                leads: None,
                read: std::sync::Arc::new(move |text: &str| {
                    counted.fetch_add(1, Ordering::Relaxed);
                    let lens = Lens {
                        words: text.into(),
                        set: Vec::new(),
                        keeps: std::sync::Arc::new(|_| true),
                        metadata: false,
                        next_change: None,
                    };
                    Some(ReadFilter {
                        keeps: std::sync::Arc::new(|_| true),
                        waits: Vec::new(),
                        metadata: false,
                        lens: Some(lens),
                        next_change: None,
                    })
                }),
            },
        );
        assert!(added);
        let pane = app.workspace.read().active_id();
        let keeps = || {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            p.lens().map(|l| std::sync::Arc::clone(&l.keeps))
        };
        app.navigate(pane, &a).unwrap();
        app.dispatch(&crate::command::Invocation::with_args(
            "filter",
            &serde_json::json!({ "text": "modified:today" }),
        ))
        .unwrap();
        let first = keeps().expect("a lens");
        assert_eq!(reads.load(Ordering::Relaxed), 1);
        app.navigate(pane, &b).unwrap();
        let again = keeps().expect("kept");
        assert_eq!(reads.load(Ordering::Relaxed), 2, "read again");
        assert!(!std::sync::Arc::ptr_eq(&first, &again), "its test anew");
        app.navigate_as_is(pane, &c, false).unwrap();
        assert!(keeps().is_none(), "shown as it is: none");
    }

    /// A filter whose words read otherwise later (`modified:today` at
    /// midnight) is read again then, in a folder kept open: no location
    /// need be shown again for its day to move on.
    #[test]
    fn a_filter_is_read_again_when_its_words_read_otherwise() {
        use crate::workspace::{Lens, ReadFilter};
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::{Duration, Instant, SystemTime};
        let tmp = tempfile::tempdir().unwrap();
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let reads = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&reads);
        let added = app.registry.filter_readers.add(
            "test",
            crate::registry::FilterReader {
                leads: None,
                read: Arc::new(move |text: &str| {
                    // The first reading reads otherwise soon; the next never.
                    let first = counted.fetch_add(1, Ordering::Relaxed) == 0;
                    let next_change = first.then(|| SystemTime::now() + Duration::from_millis(200));
                    let lens = Lens {
                        words: text.into(),
                        set: Vec::new(),
                        keeps: Arc::new(|_| true),
                        metadata: false,
                        next_change,
                    };
                    Some(ReadFilter {
                        keeps: Arc::new(|_| true),
                        waits: Vec::new(),
                        metadata: false,
                        lens: Some(lens),
                        next_change,
                    })
                }),
            },
        );
        assert!(added);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &crate::Location::from_path(tmp.path()))
            .unwrap();
        app.dispatch(&crate::command::Invocation::with_args(
            "filter",
            &serde_json::json!({ "text": "modified:today" }),
        ))
        .unwrap();
        // The second reading is counted before what it read is in place:
        // wait for what the pane holds, not for the count alone.
        let read_again = || {
            let ws = app.workspace.read();
            ws.pane(pane)
                .and_then(|p| p.read_filter())
                .is_some_and(|r| r.next_change.is_none())
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        while !(reads.load(Ordering::Relaxed) >= 2 && read_again()) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(reads.load(Ordering::Relaxed), 2, "read again, once");
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert_eq!(p.filter(), Some("modified:today"), "its words kept");
        assert_eq!(p.read_filter().and_then(|r| r.next_change), None);
    }

    /// A search shown as it is typed: one step, each change in its place,
    /// and taken back whole (ADR-098).
    #[test]
    fn a_step_shown_in_place_is_one_and_is_taken_back_whole() {
        use crate::Location;
        let tmp = tempfile::tempdir().unwrap();
        let [a, b, c, d] = ["a", "b", "c", "d"].map(|name| {
            let dir = tmp.path().join(name);
            std::fs::create_dir(&dir).unwrap();
            Location::from_path(dir)
        });
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let pane = app.workspace.read().active_id();
        let history = || {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            (p.history.clone(), p.history_pos)
        };
        app.navigate(pane, &a).unwrap();
        app.navigate(pane, &b).unwrap();
        app.step_here(pane).unwrap();
        app.navigate_in_place(pane, &c).unwrap();
        app.navigate_in_place(pane, &d).unwrap();
        assert_eq!(history(), (vec![a.clone(), b.clone(), d.clone()], 2));
        // What is shown already is left as it is.
        app.navigate_in_place(pane, &d).unwrap();
        assert_eq!(history(), (vec![a.clone(), b.clone(), d.clone()], 2));
        app.take_step_back(pane).unwrap();
        assert_eq!(app.pane_location(pane).as_ref(), Some(&b));
        assert_eq!(history(), (vec![a.clone(), b.clone()], 1));
        // The first step is never taken back.
        app.take_step_back(pane).unwrap();
        app.take_step_back(pane).unwrap();
        assert_eq!(app.pane_location(pane).as_ref(), Some(&a));
        assert_eq!(history(), (vec![a.clone()], 0));
        // A navigation from elsewhere lands between reading the step
        // before and taking it back: what is shown is a step of its own.
        app.navigate(pane, &b).unwrap();
        let from = history().1;
        app.navigate(pane, &c).unwrap();
        app.workspace
            .write()
            .pane_mut(pane)
            .unwrap()
            .take_step_back(from, &a, None);
        assert_eq!(history(), (vec![a.clone(), b, c, a], 3));
    }

    /// Work asked of a pane that shows a location once it is ready (a
    /// volume mounted) shows it only while the pane was asked nothing
    /// since: a folder gone to, Back, newer work of the kind or the pane
    /// closed lets it go; its tab's sleep does not.
    #[test]
    fn work_asked_earlier_never_takes_a_pane_from_where_it_went() {
        use crate::Location;
        let tmp = tempfile::tempdir().unwrap();
        let [a, b, volume] = ["it's a", "b", "Ünïcode volume"].map(|name| {
            let dir = tmp.path().join(name);
            std::fs::create_dir(&dir).unwrap();
            Location::from_path(dir)
        });
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let first = app.workspace.read().active_id();
        app.navigate(first, &a).unwrap();
        let going = app.going_in(first).unwrap();
        assert!(app.navigate_going(first, &volume, false, &going).unwrap());
        assert_eq!(app.pane_location(first), Some(volume.clone()));
        // Gone elsewhere meanwhile, or Back: that stands.
        let going = app.going_in(first).unwrap();
        app.navigate(first, &b).unwrap();
        assert!(!app.navigate_going(first, &a, false, &going).unwrap());
        assert_eq!(app.pane_location(first), Some(b.clone()));
        let going = app.going_in(first).unwrap();
        app.dispatch(&super::Invocation::with_args(
            "back",
            &serde_json::json!({ "pane": first }),
        ))
        .unwrap();
        assert!(!app.navigate_going(first, &a, false, &going).unwrap());
        assert_eq!(app.pane_location(first), Some(volume.clone()));
        // Of two asked, the newer alone; in place, no step of its own.
        let (older, newer) = (app.going_in(first).unwrap(), app.going_in(first).unwrap());
        assert!(!app.navigate_going(first, &b, false, &older).unwrap());
        assert!(app.navigate_going(first, &a, true, &newer).unwrap());
        assert_eq!(app.pane_location(first), Some(a.clone()));
        let steps = app.workspace.read().pane(first).unwrap().history.clone();
        assert_eq!(steps, [a.clone(), a, b.clone()]);
        // Its tab asleep behind another, it goes there all the same; a
        // pane closed has nothing shown.
        let going = app.going_in(first).unwrap();
        let (tab, pane) = app.new_tab(Some(first), Some(b.clone()), true).unwrap();
        assert!(app.workspace.read().pane(first).unwrap().open.is_none());
        assert!(app.navigate_going(first, &volume, false, &going).unwrap());
        let going = app.going_in(pane).unwrap();
        app.close_tab(tab).unwrap();
        assert!(!app.navigate_going(pane, &volume, false, &going).unwrap());
    }

    /// Back, Forward and the field's step taken back show a folder filtered
    /// as it was when the pane left it (ADR-109), as does a closed tab
    /// opened again; a place shown as kept is filtered by its filter alone.
    /// With no reader, a filter is of names, and stays one.
    #[test]
    fn each_step_is_shown_with_what_filtered_it() {
        use crate::Location;
        let tmp = tempfile::tempdir().unwrap();
        let [a, b] = ["it's a", "b"].map(|name| {
            let dir = tmp.path().join(name);
            std::fs::create_dir(&dir).unwrap();
            Location::from_path(dir)
        });
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let first = app.workspace.read().active_id();
        let run = |name: &str, args: serde_json::Value| {
            app.dispatch(&super::Invocation::with_args(name, &args))
                .unwrap();
        };
        let shown = |pane: super::PaneId| {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            (p.location().cloned(), p.filter().map(str::to_owned))
        };
        let at = |location: &Location, filter: Option<&str>| {
            (Some(location.clone()), filter.map(str::to_owned))
        };
        app.navigate(first, &a).unwrap();
        run(
            "filter",
            serde_json::json!({ "text": "dunes", "pane": first }),
        );
        app.navigate(first, &b).unwrap();
        assert_eq!(shown(first), at(&b, None), "words go with the location");
        run(
            "filter",
            serde_json::json!({ "text": "été", "pane": first }),
        );
        run("back", serde_json::json!({ "pane": first }));
        assert_eq!(shown(first), at(&a, Some("dunes")));
        run("forward", serde_json::json!({ "pane": first }));
        assert_eq!(shown(first), at(&b, Some("été")));
        // The field's own step, taken back: the folder as it was left.
        app.step_here(first).unwrap();
        app.navigate_in_place(first, &a).unwrap();
        app.take_step_back(first).unwrap();
        assert_eq!(shown(first), at(&b, Some("été")));
        // Shown as kept: its filter alone, a step of its own.
        app.navigate_as_kept(first, &a, Some("kept")).unwrap();
        assert_eq!(shown(first), at(&a, Some("kept")));
        run("back", serde_json::json!({ "pane": first }));
        assert_eq!(shown(first), at(&b, Some("été")));

        // A closed tab opened again: each step as it was left.
        let (tab, pane) = app.new_tab(Some(first), Some(a.clone()), true).unwrap();
        run("filter", serde_json::json!({ "text": "x", "pane": pane }));
        app.navigate(pane, &b).unwrap();
        run("filter", serde_json::json!({ "text": "y", "pane": pane }));
        app.close_tab(tab).unwrap();
        let Some(crate::tabs::Reopened::Tab(tab)) = app.reopen_tab(None).unwrap() else {
            panic!("a tab to reopen");
        };
        let pane = app.workspace.read().tab(tab).unwrap().active;
        assert_eq!(shown(pane), at(&b, Some("y")));
        run("back", serde_json::json!({ "pane": pane }));
        assert_eq!(shown(pane), at(&a, Some("x")));
        // A tab opened as kept: its filter alone.
        let (_, kept) = app
            .new_tab_as_kept(Some(pane), b.clone(), Some("z"), true)
            .unwrap();
        assert_eq!(shown(kept), at(&b, Some("z")));
    }

    /// What an agent's call opens is checked as it resolves, never as its
    /// argument is written: a relative path read in the pane's folder, a
    /// folder's location (`path:`), `..` around an automount point; the
    /// user's own call opens it.
    #[test]
    fn an_agent_opens_no_private_folder_however_it_is_written() {
        use crate::Location;
        use crate::permissions::{Privacy, as_agent};
        let tmp = tempfile::tempdir().unwrap();
        let keys = tmp.path().join("it's keys");
        let open = tmp.path().join("open notes");
        std::fs::create_dir_all(keys.join("old")).unwrap();
        std::fs::create_dir(&open).unwrap();
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&open)).unwrap();
        let privacy = Privacy::folders([keys.clone()]);
        let agent = |location: &str| {
            as_agent(privacy.clone(), || {
                app.navigate(pane, &Location::parse(location))
            })
        };
        let error = agent("../it's keys/old").expect_err("relative");
        assert!(error.to_string().contains("private"), "{error:#}");
        assert!(agent(&format!("path:{}", keys.display())).is_err());
        assert!(
            as_agent(privacy.clone(), || app
                .open_location(&Location::from_path(&keys)))
            .is_err(),
            "listed without showing it"
        );
        assert_eq!(app.pane_dir(pane).unwrap(), open, "the pane stays");
        agent("../open notes").unwrap();
        app.navigate(pane, &Location::parse("../it's keys"))
            .unwrap();
        assert_eq!(app.pane_dir(pane).unwrap(), keys, "the user goes there");
    }

    /// Whether words can search a place is its provider's answer, whatever
    /// its scheme: one the shell has never heard of says yes for a place
    /// and no for its top; a folder is searched; what no provider opens is
    /// not.
    #[test]
    fn a_scope_is_what_its_provider_says() {
        use crate::Location;
        use crate::location::{LocationProvider, OpenContext, OpenLocation};
        use std::sync::Arc;

        struct Shelves;
        impl LocationProvider for Shelves {
            fn scheme(&self) -> &'static str {
                "shelves"
            }
            fn open(&self, _: &Location, _: OpenContext) -> anyhow::Result<Arc<dyn OpenLocation>> {
                anyhow::bail!("never opened here")
            }
            fn searchable(&self, location: &Location) -> bool {
                location.rest != "/"
            }
        }
        struct Bins;
        impl LocationProvider for Bins {
            fn scheme(&self) -> &'static str {
                "bins"
            }
            fn open(&self, _: &Location, _: OpenContext) -> anyhow::Result<Arc<dyn OpenLocation>> {
                anyhow::bail!("never opened here")
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let app = super::App::new(super::AppConfig::ephemeral(tmp.path())).unwrap();
        app.register_provider("test", Arc::new(Shelves));
        app.register_provider("test", Arc::new(Bins));
        assert!(app.searchable(&Location::new("shelves", "/l'été/naïve")));
        assert!(!app.searchable(&Location::new("shelves", "/")), "its top");
        assert!(!app.searchable(&Location::new("bins", "")), "says nothing");
        assert!(!app.searchable(&Location::new("unknown", "/x")));
        assert!(app.searchable(&Location::from_path(tmp.path().join("it's here"))));
    }
}
