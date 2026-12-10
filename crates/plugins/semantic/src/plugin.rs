//! The plugin (ADR-094): an index of meaning per root of the harvest and
//! per model, fed by it with the files' names alone (`harvest::Indexer`,
//! an index of names: no file is opened for it), asked by searches by
//! meaning through the hints of `meaning` (`hints::MEANING`), with the
//! harvest's proof where it holds all that the harvest read.
//!
//! The model is its pack's (`pack::OFFERED`), looked for as the plugin is
//! turned on, and again when a window comes to the front while none is
//! found: none found, no index is fed and nothing is read for it, and a
//! search by meaning says no index covers its folder. Found, its indexes
//! are kept as the harvest keeps every plugin's index of a root
//! (`harvest::Rooted`), in a folder of the plugin's corner of the cache
//! for that model (its fingerprint, `vectors::Shape`); another model (a
//! pack made otherwise, chunks made otherwise) starts on a folder of its
//! own, every file handed to it again, and the folders of the models
//! before are removed as the next run begins. The model itself is read
//! when a run or a search first needs it and let go of after minutes
//! unused (`model::IDLE`).
//!
//! Not found, it is fetched when the user asks (`semantic.fetch`, the
//! Index page's Fetch, or the question asked once a start while none is
//! there): the one download (`fetch`, ADR-093 as amended).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

use parking_lot::{Mutex, RwLock};
use skwir_core::app::{App, NotifyAction, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, NoArgs, Outcome, Topic};
use skwir_core::coverage::{Coverage, Proof, Why};
use skwir_core::entry::{Value, keys};
use skwir_core::fields::Fields;
use skwir_core::harvest::{Harvest, Harvested, InScope, Indexer, RootIndex, Rooted, Status};
use skwir_core::hints::{HintProvider, LIKE, MEANING};
use skwir_core::plugin::{Group, Plugin};
use skwir_core::registry::{MenuItem, submenus};
use skwir_core::scheduler::Priority;
use skwir_core::settings::{RecordId, RecordSource, SettingSpec, page};
use skwir_core::words;
use skwir_core::words::Words;

use crate::chunk;
use crate::fetch::{self, Fetcher, Fetching};
use crate::model::{Embed, IDLE, Model, Shared, Unread, vector_of};
use crate::vectors::{Tier, Vectors};

/// The plugin's id.
pub const ID: &str = "semantic";
const ROOM_MB: &str = "semantic.mb";
/// The settings' section of the index of meaning, on the Index page.
const SECTION: &str = "meaning_index";
/// What a folder being removed is named first, beside the models'.
const GONE: &str = ".gone-";
/// The switch of the index of what files' texts say, their passages
/// (ADR-094, 2, as amended 2026-12-09): off until the user turns it on.
const CONTENTS: &str = "semantic.contents";
/// How much of each file's text that index reads, in KiB: one of
/// [`CONTENTS_CAPS`].
const CONTENTS_KIB: &str = "semantic.contents_kib";
/// What [`CONTENTS_KIB`] offers; the last, the whole text field
/// (`fields::TEXT_MAX`).
const CONTENTS_CAPS: [u32; 5] = [16, 64, 256, 1024, 2048];
const CONTENTS_DEFAULT_KIB: u32 = 64;
/// The id of the indexer of files' passages, beside [`ID`] (their names').
pub const CONTENTS_ID: &str = "semantic.contents";

/// The indexes of the roots the harvest reads, for one model.
type Indexes = Rooted<Vectors>;

/// The plugin: the model in use and its indexes, opened as needed.
pub struct SemanticPlugin {
    state: Arc<State>,
}

impl Default for SemanticPlugin {
    /// Its pack looked for in the platform's folders, fetched into the
    /// user's.
    fn default() -> Self {
        SemanticPlugin {
            state: Arc::new(State::new(
                Finding::Packs(None),
                Arc::new(|source, cancel, progress| {
                    let own = skwir_platform::packs::own_folder().ok_or_else(no_data_folder)?;
                    fetch::from_servers(&own, source, cancel, progress).map(drop)
                }),
            )),
        }
    }
}

impl SemanticPlugin {
    /// The plugin, its packs looked for in `folders` alone, fetched into
    /// the first: a test's own, never the user's.
    pub fn with_packs(folders: Vec<PathBuf>) -> Self {
        let own = folders.first().cloned();
        SemanticPlugin {
            state: Arc::new(State::new(
                Finding::Packs(Some(folders)),
                Arc::new(move |source, cancel, progress| {
                    let own = own.as_deref().ok_or_else(no_data_folder)?;
                    fetch::from_servers(own, source, cancel, progress).map(drop)
                }),
            )),
        }
    }

    /// The plugin, its model what `model` makes each time it is looked
    /// for: a stand-in, in tests. Nothing is fetched: see
    /// [`SemanticPlugin::fetching_with`].
    pub fn with_model(model: impl Fn() -> Option<Model> + Send + Sync + 'static) -> Self {
        SemanticPlugin {
            state: Arc::new(State::new(
                Finding::Given(Box::new(model)),
                Arc::new(|_, _, _| anyhow::bail!("nothing to fetch here")),
            )),
        }
    }

    /// The same, fetching with `fetcher`: a stand-in, in tests.
    #[must_use]
    pub fn fetching_with(
        self,
        fetcher: impl Fn(
            skwir_platform::packs::Source,
            &CancelToken,
            &(dyn Fn(&skwir_platform::packs::Fetched) + Send + Sync),
        ) -> anyhow::Result<()>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        *self.state.fetcher.lock() = Arc::new(fetcher);
        self
    }

    /// The model in use and its indexes, where one is: tests.
    pub fn in_use(&self) -> Option<Arc<InUse>> {
        self.state.in_use()
    }

    /// Why no model is in use, where none is.
    pub fn why_none(&self) -> Option<Words> {
        self.state.why.lock().clone()
    }
}

/// Where the model is looked for.
enum Finding {
    /// A pack: in the platform's folders (`packs::folders`), or in those
    /// given.
    Packs(Option<Vec<PathBuf>>),
    /// What a test makes.
    Given(Box<dyn Fn() -> Option<Model> + Send + Sync>),
}

/// What the plugin keeps while it is on.
struct State {
    finding: Finding,
    /// Held while the model in use changes, and what the harvest is
    /// handed with it: one change at a time, none once turned off.
    installing: Mutex<()>,
    /// Held while the packs are looked for and what was found is taken,
    /// and by a removal from before it lets go of the model until it has
    /// looked again: a look never adopts a pack being removed, nor says
    /// one there that is gone. Taken before `installing`.
    looking: Mutex<()>,
    /// A removal runs: no Fetch offered, a fetch asked refused.
    removing: AtomicBool,
    in_use: RwLock<Option<Arc<InUse>>>,
    /// The plugin's while it is on: cancelled when it is turned off.
    lifetime: Mutex<CancelToken>,
    /// Where the indexes are: the plugin's corner of the cache, a folder a
    /// model in it.
    corner: Mutex<Option<PathBuf>>,
    harvest: Mutex<Weak<Harvest>>,
    /// What the indexes may take on disk, all together.
    room: Mutex<u64>,
    /// Why no model is in use: none found, or the one found could not be
    /// read.
    why: Mutex<Option<Words>>,
    /// The model that could not be read, by its fingerprint: not used
    /// again until the plugin is turned on again or a pack is fetched.
    failed: Mutex<Option<String>>,
    /// How the pack is fetched, and the fetch under way.
    fetcher: Mutex<Arc<Fetcher>>,
    fetching: Fetching,
    /// The Index page's list of the plugin's models: told when how the
    /// model stands changes.
    models: RecordSource,
    /// Its line on the AI page, told with `models` and when the pack found
    /// changes.
    packs: RecordSource,
    /// The pack found when last looked for: its folder, whose it is and
    /// what it takes, which the AI page says.
    found: Mutex<Option<skwir_platform::packs::Pack>>,
    /// Whether this start asked to fetch the model (`ask_quietly`).
    asked: AtomicBool,
    /// How much of each file's text its passages are made of, in KiB,
    /// where the user turned them on (`semantic.contents`).
    contents: Mutex<Option<u32>>,
    /// The fields' readers, which say what has a text (`keys::TEXT`).
    fields: Mutex<Option<Arc<Fields>>>,
    /// The app, whose settings say whether the indexes are past their room.
    app: Mutex<Weak<App>>,
    /// What the room's setting says now (`SettingSpec::warning`): whether
    /// the indexes are past their room; `None` until said.
    room_full: Mutex<Option<bool>>,
    /// Run by a removal once the model is let go of, before the pack is
    /// put aside: what a test does meanwhile.
    #[cfg(test)]
    between: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

/// The model in use and the indexes of its vectors.
pub struct InUse {
    pub model: Arc<Model>,
    /// The indexes of files' names.
    pub indexes: Arc<Indexes>,
    /// Those of files' passages, while the switch is on.
    pub passages: RwLock<Option<Arc<Passages>>>,
    /// The folder of the models' indexes, this one's among them.
    corner: PathBuf,
}

/// The indexes of files' passages, of their texts' first `kib` KiB.
pub struct Passages {
    pub indexes: Arc<Indexes>,
    pub kib: u32,
}

impl InUse {
    /// The passages' indexes, while the switch is on.
    pub fn passages(&self) -> Option<Arc<Passages>> {
        self.passages.read().clone()
    }

    /// The folders its indexes are kept in, by their prints: the others in
    /// the corner are let go of.
    fn prints(&self) -> Vec<String> {
        let mut prints = vec![self.model.shape.print.clone()];
        if let Some(passages) = self.passages() {
            prints.push(self.model.shape.passages(passages.kib).print);
        }
        prints
    }

    /// Let go of: its indexes, nothing more handed to them, and the
    /// model.
    fn stop(&self) {
        self.indexes.stop();
        if let Some(passages) = self.passages.write().take() {
            passages.indexes.stop();
        }
        self.model.let_go();
    }

    /// What its indexes may still take of `room`, names and passages
    /// together: each is given the whole, and takes what the other does
    /// not.
    fn room_left(&self, room: u64) -> u64 {
        let taken = self
            .passages()
            .map_or(0, |passages| passages.indexes.bytes());
        room.saturating_sub(self.indexes.bytes().saturating_add(taken))
    }
}

impl State {
    fn new(finding: Finding, fetcher: Arc<Fetcher>) -> State {
        State {
            finding,
            installing: Mutex::default(),
            looking: Mutex::default(),
            removing: AtomicBool::new(false),
            in_use: RwLock::default(),
            lifetime: Mutex::default(),
            corner: Mutex::default(),
            harvest: Mutex::new(Weak::new()),
            room: Mutex::new(u64::MAX),
            why: Mutex::default(),
            failed: Mutex::default(),
            fetcher: Mutex::new(fetcher),
            fetching: Fetching::default(),
            models: RecordSource::new(fetch::MODELS, "", "", ""),
            packs: RecordSource::new(fetch::PACKS, "", "", fetch::REMOVE),
            found: Mutex::default(),
            asked: AtomicBool::new(false),
            contents: Mutex::default(),
            fields: Mutex::default(),
            app: Mutex::new(Weak::new()),
            room_full: Mutex::default(),
            #[cfg(test)]
            between: Mutex::default(),
        }
    }

    fn in_use(&self) -> Option<Arc<InUse>> {
        self.in_use.read().clone()
    }

    /// How the model stands changed: the lists that say it are told.
    fn changed(&self) {
        self.models.changed();
        self.packs.changed();
    }

    /// Look for the model and use it where found: reads the folders of
    /// packs, on a worker; one look at a time, never while a removal runs.
    fn look(self: &Arc<Self>, lifetime: &CancelToken) {
        let _looking = self.looking.lock();
        self.look_held(lifetime);
    }

    /// [`State::look`], `looking` held.
    fn look_held(self: &Arc<Self>, lifetime: &CancelToken) {
        let model = match &self.finding {
            Finding::Given(model) => model(),
            Finding::Packs(folders) => {
                let id = crate::pack::OFFERED;
                // The first of a test's folders is its user's own.
                let pack = match folders {
                    Some(folders) => skwir_platform::packs::find_in(
                        folders,
                        folders.first().map(PathBuf::as_path),
                        id,
                    ),
                    None => skwir_platform::packs::find(id),
                };
                let model = pack.as_ref().and_then(Model::of_pack);
                let moved = {
                    let mut found = self.found.lock();
                    let moved = *found != pack;
                    *found = pack;
                    moved
                };
                if moved {
                    self.packs.changed();
                }
                model
            }
        };
        let Some(model) = model else {
            if !lifetime.is_cancelled() && self.why.lock().replace(no_model()).is_none() {
                self.changed();
            }
            return;
        };
        if self.failed.lock().as_deref() == Some(model.shape.print.as_str()) {
            return;
        }
        self.use_model(model, lifetime);
    }

    /// `model` in use, its indexes started and fed by the harvest in place
    /// of the one before, whose indexes are let go of: what a run of the
    /// one before still hands is refused, read again by the next run for
    /// this one. Nothing once the plugin is turned off.
    fn use_model(self: &Arc<Self>, model: Model, lifetime: &CancelToken) {
        let _installing = self.installing.lock();
        if lifetime.is_cancelled() {
            return;
        }
        if self
            .in_use()
            .is_some_and(|now| now.model.shape == model.shape)
        {
            return;
        }
        let (Some(corner), Some(harvest)) =
            (self.corner.lock().clone(), self.harvest.lock().upgrade())
        else {
            return;
        };
        let indexes: Arc<Indexes> = Arc::new(Rooted::new(ID, IDLE));
        indexes.set_room(*self.room.lock());
        indexes.start(
            corner.join(&model.shape.print),
            model.shape.clone(),
            Arc::downgrade(&harvest),
            lifetime.child(),
        );
        let new = Arc::new(InUse {
            model: Arc::new(model),
            indexes,
            passages: RwLock::default(),
            corner,
        });
        let before = self.in_use.write().replace(Arc::clone(&new));
        if let Some(before) = before {
            before.stop();
        }
        *self.why.lock() = None;
        self.changed();
        self.install_passages(&new, &harvest, lifetime);
        // Whether its indexes are full, said of it rather than of the one
        // before, once read.
        self.say_room_later();
    }

    /// The passages' indexes of `in_use` as the switch says: started for
    /// its length where on (in place of those of another, let go of; the
    /// folder of theirs removed as the next run begins), stopped where
    /// off; and the harvest handed the indexers feeding them, a file's
    /// text read for them as the next run reads it (`Indexer::index`;
    /// every file once, as an index that came catches up). Under
    /// `installing`.
    fn install_passages(
        self: &Arc<Self>,
        in_use: &Arc<InUse>,
        harvest: &Arc<Harvest>,
        lifetime: &CancelToken,
    ) {
        let wanted = *self.contents.lock();
        {
            let mut held = in_use.passages.write();
            if held.as_ref().map(|passages| passages.kib) != wanted {
                if let Some(before) = held.take() {
                    before.indexes.stop();
                }
                if let Some(kib) = wanted {
                    let shape = in_use.model.shape.passages(kib);
                    let indexes: Arc<Indexes> = Arc::new(Rooted::new(CONTENTS_ID, IDLE));
                    indexes.set_room(*self.room.lock());
                    indexes.start(
                        in_use.corner.join(&shape.print),
                        shape,
                        Arc::downgrade(harvest),
                        lifetime.child(),
                    );
                    *held = Some(Arc::new(Passages { indexes, kib }));
                }
            }
        }
        harvest.unregister_owner(ID);
        harvest.register(ID, Arc::new(Feeder::names(in_use, Arc::downgrade(self))));
        if let (Some(passages), Some(fields)) = (in_use.passages(), self.fields.lock().clone()) {
            harvest.register(
                ID,
                Arc::new(Feeder::passages(
                    in_use,
                    &passages,
                    fields,
                    Arc::downgrade(self),
                )),
            );
        }
    }

    /// The switch, or the length read, changed to `contents`: the
    /// passages' indexes made so.
    fn set_contents(self: &Arc<Self>, contents: Option<u32>) {
        let _installing = self.installing.lock();
        if std::mem::replace(&mut *self.contents.lock(), contents) == contents {
            return;
        }
        let lifetime = self.lifetime.lock().clone();
        if lifetime.is_cancelled() {
            return;
        }
        let (Some(in_use), Some(harvest)) = (self.in_use(), self.harvest.lock().upgrade()) else {
            return;
        };
        self.install_passages(&in_use, &harvest, &lifetime);
        // What the passages took counts no more, or another length's starts
        // empty: room made, said once read.
        self.say_room_later();
    }

    /// The model of `in_use` could not be read: no longer used, its
    /// indexes let go of and nothing more handed to them, and why said,
    /// `error` link by link in the reader's language.
    fn failed(&self, in_use: &Arc<InUse>, error: &Arc<anyhow::Error>) {
        let _installing = self.installing.lock();
        {
            let mut now = self.in_use.write();
            if !now.as_ref().is_some_and(|now| Arc::ptr_eq(now, in_use)) {
                return;
            }
            now.take();
        }
        tracing::warn!(error = %format!("{error:#}"), model = %in_use.model.id, "the model of the index of meaning could not be read");
        // What failed, link by link; the model's rows unread said as the
        // sentence says it, by what failed reading them.
        let from = usize::from(
            error
                .chain()
                .next()
                .is_some_and(<dyn std::error::Error>::is::<Unread>),
        );
        in_use.stop();
        *self.failed.lock() = Some(in_use.model.shape.print.clone());
        *self.why.lock() = Some(words!(
            semantic_model_unread = "The model could not be read: { $error }",
            error = Words::of_error_from(error, from),
            note = "Why searches by meaning find nothing: the model that makes the index of meaning is there but could not be read (damaged). error: what failed."
        ));
        self.changed();
        if let Some(harvest) = self.harvest.lock().upgrade() {
            harvest.unregister_owner(ID);
        }
        // Nothing is handed to the indexes now: none is full.
        self.note_room(false);
    }

    /// Off: nothing more looked for nor handed, the indexes let go of.
    fn stop(&self) {
        let _installing = self.installing.lock();
        self.lifetime.lock().cancel();
        self.fetching.cancel();
        self.asked.store(false, Ordering::Relaxed);
        let before = self.in_use.write().take();
        if let Some(before) = before {
            before.stop();
        }
        self.failed.lock().take();
    }

    /// Whether a look begun with `lifetime`, which found no model, asks to
    /// fetch it: once a start, where the window is the user's own and
    /// nothing failed nor is fetched. Never once that start ended: told
    /// under the lock `stop` takes, so a look ending after a quick off and
    /// on never counts as the next start's question.
    fn asks(&self, lifetime: &CancelToken, looked_at: bool) -> bool {
        let _installing = self.installing.lock();
        !lifetime.is_cancelled()
            && self.failed.lock().is_none()
            && !self.fetching.is_under_way()
            && looked_at
            && !self.asked.swap(true, Ordering::Relaxed)
    }

    fn set_room(&self, bytes: u64) {
        *self.room.lock() = bytes;
        if let Some(in_use) = self.in_use() {
            in_use.indexes.set_room(bytes);
            if let Some(passages) = in_use.passages() {
                passages.indexes.set_room(bytes);
            }
        }
    }

    /// Whether the indexes of the model in use are past their room, said
    /// beside the room's setting: reads what they take on the disk, off
    /// the window's thread. Not full where no model is in use, as nothing
    /// is handed to them then.
    fn say_room(&self) {
        let room = *self.room.lock();
        let full = self
            .in_use()
            .is_some_and(|in_use| in_use.room_left(room) == 0);
        self.note_room(full);
    }

    /// [`State::say_room`] on a worker, while the plugin is on.
    fn say_room_later(self: &Arc<Self>) {
        let Some(app) = self.app.lock().upgrade() else {
            return;
        };
        let state = Arc::clone(self);
        app.scheduler.spawn(
            Priority::Background,
            "semantic-room",
            self.lifetime.lock().clone(),
            move || state.say_room(),
        );
    }

    /// The room's setting declared again where whether the indexes are
    /// full changed (`SettingSpec::warning`): one index full among others
    /// is handed nothing more and its searches look through the folders,
    /// which the Index page says of no index while another has room.
    /// Nothing once the plugin is off (its settings are not declared then).
    fn note_room(&self, full: bool) {
        let mut said = self.room_full.lock();
        if *said == Some(full) {
            return;
        }
        let Some(app) = self.app.lock().upgrade() else {
            return;
        };
        *said = Some(full);
        app.settings.declare(room_spec(full));
        app.wake();
    }

    /// Fetch the model, as the user asked: from the window, on a thread
    /// of its own (a fetch may take minutes, which a worker held would
    /// take from every folder and preview), what came of it said there;
    /// elsewhere (an agent's call the user allowed, a script's), where it
    /// is asked, what failed its error. One at a time; stopped by
    /// Activity's Cancel and when the plugin is turned off.
    fn fetch_asked(self: &Arc<Self>, app: &App) -> anyhow::Result<Outcome> {
        anyhow::ensure!(
            !self.removing.load(Ordering::SeqCst),
            words!(
                semantic_fetch_removing = "The model of searches by meaning is being removed: fetch it once its removal has ended",
                note = "Said where fetching the model of searches by meaning is asked while it is being removed from the user's folder."
            )
        );
        let lifetime = self.lifetime.lock().clone();
        let Some(begun) = self.fetching.begin(&lifetime) else {
            anyhow::bail!(words!(
                semantic_fetching_already =
                    "The model of searches by meaning is being fetched already",
                note = "Said where fetching the model of searches by meaning is asked again while it is under way."
            ));
        };
        self.changed();
        let source = fetch::source_of(app);
        if !(skwir_core::scheduler::on_window_thread() || skwir_core::app::asking_pane().is_some())
        {
            self.fetch_now(app, source, &begun)?;
            return Ok(Outcome::Done);
        }
        let weak = app.weak();
        let state = Arc::clone(self);
        let ours = begun.clone();
        let spawned = std::thread::Builder::new()
            .name("semantic-fetch".into())
            .spawn(move || {
                let Some(app) = weak.upgrade() else {
                    state.fetching.end(&begun);
                    return;
                };
                if let Err(error) = state.fetch_now(&app, source, &begun)
                    && !begun.cancel.is_cancelled()
                {
                    app.notify_from(ID, NotifyLevel::Error, Words::of_error(error), Vec::new());
                }
            });
        if let Err(error) = spawned {
            self.fetching.end(&ours);
            self.changed();
            return Err(error.into());
        }
        Ok(Outcome::Done)
    }

    /// Fetch the pack now, shown in Activity, then use it: the question
    /// asked taken back, the model that failed tried again (a pack fetched
    /// anew), and a notice offering to read the folders indexed now.
    fn fetch_now(
        self: &Arc<Self>,
        app: &App,
        source: skwir_platform::packs::Source,
        begun: &fetch::Begun,
    ) -> anyhow::Result<()> {
        let cancel = &begun.cancel;
        let put_in_place = Arc::clone(&*self.fetcher.lock());
        // Under way until it ends, stopped or not: what ends it, a panic
        // included.
        let ending = self.fetching.ending(begun);
        let fetched = {
            let shown = fetch::Shown::new(app, cancel.clone());
            put_in_place(source, cancel, &|told| shown.tell(told))
        };
        drop(ending);
        self.changed();
        if cancel.is_cancelled() {
            anyhow::bail!(words!(
                semantic_fetch_stopped = "Fetching the model of searches by meaning was stopped",
                note = "Said where fetching the model of searches by meaning was cancelled."
            ));
        }
        fetched?;
        app.take_back_question(ID);
        self.failed.lock().take();
        let lifetime = self.lifetime.lock().clone();
        self.look(&lifetime);
        self.say_room();
        if self.in_use().is_none() {
            anyhow::bail!(self.why.lock().clone().unwrap_or_else(no_model));
        }
        app.notify_from(
            ID,
            NotifyLevel::Info,
            words!(
                semantic_fetched = "The model is in place: searches by meaning answer once the folders indexed are read",
                note = "Said once the model of searches by meaning was fetched. The folders indexed are those of Settings › Index."
            ),
            vec![NotifyAction {
                label: words!(
                    semantic_read_now = "Read Them Now",
                    note = "A button of the notice saying the model of searches by meaning is in place: read the folders indexed now."
                ),
                command: Invocation::new("index.build"),
                answers: true,
            }],
        );
        Ok(())
    }

    /// The Index page's list of the plugin's models, from memory: the
    /// model offered, how it stands, Fetch where it is not in use.
    fn list(&self, app: &App) -> serde_json::Value {
        let fetching = self.fetching.is_under_way();
        let (state, fetch) = if self.removing.load(Ordering::SeqCst) {
            (being_removed(), false)
        } else if fetching {
            (being_fetched(), false)
        } else if self.in_use().is_some() {
            (in_place(), false)
        } else {
            match self.why.lock().clone() {
                Some(why) if self.failed.lock().is_some() => (why, true),
                Some(_) => (fetch::absent(fetch::source_of(app)), true),
                // Not looked for yet: said once it is.
                None => (Words::default(), false),
            }
        };
        serde_json::json!({ "records": [fetch::record(&state, fetch)] })
    }

    /// The AI page's line of the model, from memory: its name, then where
    /// it is found what it does, what it takes and whose folder it is in;
    /// elsewhere how it stands, Fetch where it is not there. Remove where
    /// it is in the user's own folder, unless it is being fetched.
    fn line(&self, app: &App) -> serde_json::Value {
        let found = self.found.lock().clone();
        let why = self.why.lock().clone();
        let failed = self.failed.lock().is_some();
        let fetching = self.fetching.is_under_way();
        let removing = self.removing.load(Ordering::SeqCst);
        let (state, fetch) = if removing {
            (being_removed(), false)
        } else if fetching {
            (being_fetched(), false)
        } else if let (Some(why), true) = (why.clone(), failed) {
            (why, true)
        } else if let Some(pack) = &found {
            (pack.line(), false)
        } else if self.in_use().is_some() {
            (in_place(), false)
        } else if why.is_some() {
            (fetch::absent(fetch::source_of(app)), true)
        } else {
            // Not looked for yet: said once it is.
            (Words::default(), false)
        };
        let mut record = fetch::record(&state, fetch);
        if let Some(pack) = &found {
            record["name"] = Words::name_alone(pack.manifest.title.clone()).to_data();
            record["place"] = pack.place.as_str().into();
            record["size"] = pack.size().into();
            let fixed = fetching || removing || !pack.is_own();
            record["fixed"] = fixed.into();
            // What its Remove does, said before it is done.
            if !fixed {
                record["asks"] = words!(
                    semantic_remove_asks = "Removing { $model } frees { $size } in your data folder: searches by meaning find nothing until it is fetched again.",
                    model = words::Named(Words::name_alone(pack.manifest.title.clone())),
                    size = skwir_core::words::Size(pack.size()),
                    note = "Under the model's line in Settings › AI once its Remove was clicked, which asks to be clicked again: what removing it does. model: the model's name, as its makers wrote it, quoted as a name is; size: what it takes on disk (63 MB)."
                )
                .to_data();
            }
        }
        serde_json::json!({ "records": [record] })
    }

    /// The user's own folder of packs, where a fetch puts one: the first
    /// of a test's folders.
    fn own_folder(&self) -> Option<PathBuf> {
        match &self.finding {
            Finding::Packs(Some(folders)) => folders.first().cloned(),
            Finding::Packs(None) => skwir_platform::packs::own_folder(),
            Finding::Given(_) => None,
        }
    }

    /// Remove the pack `id` from the user's folder, as the user asked: the
    /// model let go of first (its indexes stopped, nothing more handed to
    /// them, what is read of it let go of), the fetch's hold held from
    /// before, then the pack removed and looked for again (one the system
    /// put there used in its place). No look meanwhile (`looking`): a
    /// window come to the front never adopts the pack being removed. Its
    /// vectors stay, kept by its fingerprint: fetched again, they are used
    /// again. Never one being fetched, nor one the user did not put there;
    /// not asked to fetch it again this start, and no fetch begins while it
    /// runs.
    fn remove(self: &Arc<Self>, id: &str) -> anyhow::Result<()> {
        let _looking = self.looking.lock();
        let pack = self
            .found
            .lock()
            .clone()
            .filter(|pack| pack.manifest.id == id);
        let (Some(pack), Some(own)) = (pack, self.own_folder()) else {
            anyhow::bail!(words!(
                semantic_remove_unknown = "{ $id } is not the model searches by meaning found",
                id = id.to_owned(),
                note = "Why a model was not removed: the model named is not the one searches by meaning found on this computer. id: the model's id, as written (asked by an agent or a script)."
            ));
        };
        let lifetime = self.lifetime.lock().clone();
        let removal = {
            let _installing = self.installing.lock();
            anyhow::ensure!(
                !self.fetching.is_under_way(),
                words!(
                    semantic_remove_fetching = "The model of searches by meaning is being fetched: remove it once its fetch has ended",
                    note = "Why the model of searches by meaning was not removed: it is being downloaded now."
                )
            );
            let removal = skwir_platform::packs::begin_removal(&pack, &own)?;
            self.removing.store(true, Ordering::SeqCst);
            if let Some(before) = self.in_use.write().take() {
                before.stop();
                if let Some(harvest) = self.harvest.lock().upgrade() {
                    harvest.unregister_owner(ID);
                }
            }
            self.failed.lock().take();
            self.asked.store(true, Ordering::Relaxed);
            removal
        };
        // Its lines say it is being removed, and offer nothing meanwhile.
        self.changed();
        #[cfg(test)]
        if let Some(between) = &*self.between.lock() {
            between();
        }
        let removed = removal.remove();
        if let Err(error) = &removed {
            tracing::warn!(error = %format!("{error:#}"), "the model of the index of meaning was not removed");
        }
        // Whatever came of it, looked for again: the model kept where it
        // was not removed, another used where one is.
        self.look_held(&lifetime);
        self.removing.store(false, Ordering::SeqCst);
        self.say_room();
        self.changed();
        removed
    }
}

/// How the model stands while it is removed.
fn being_removed() -> Words {
    words!(
        semantic_model_removing = "Being removed",
        note = "How the model of searches by meaning stands, on its line in Settings › Index and › AI: it is being deleted from the user's folder now."
    )
}

/// How the model stands while it is fetched.
fn being_fetched() -> Words {
    words!(
        semantic_model_fetching = "Being fetched: Activity shows how far",
        note = "How the model of searches by meaning stands, on its line in Settings › Index and › AI: it is being downloaded, which Activity shows."
    )
}

/// How the model stands while it is in use.
fn in_place() -> Words {
    words!(
        semantic_model_in_place = "On this computer",
        note = "How the model of searches by meaning stands, on its line in Settings › Index: it is there and in use."
    )
}

/// The question's button fetching the model.
fn fetch_button() -> NotifyAction {
    NotifyAction {
        label: words!(
            semantic_fetch_now = "Fetch",
            note = "A button of the question asking whether to download the model of searches by meaning."
        ),
        command: Invocation::new(fetch::FETCH),
        answers: true,
    }
}

/// Why no model is in use while none is found.
fn no_model() -> Words {
    words!(
        semantic_no_model = "No model to find files by meaning: fetch it",
        note = "Why searches by meaning find nothing: the model that makes the index of meaning is not on this computer yet. Fetching it is the plugin's command."
    )
}

/// Why a fetch of the model did not begin: no folder to put it in.
fn no_data_folder() -> anyhow::Error {
    anyhow::anyhow!(words!(
        semantic_no_data_folder = "There is no data folder to put the model in",
        note = "Why fetching the model of searches by meaning failed: Skwir found no folder of its own data on this computer (its data home is not set and has no default)."
    ))
}

impl Plugin for SemanticPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> Words {
        words!(semantic_plugin_title = "Index of Meaning")
    }

    fn description(&self) -> Words {
        words!(
            semantic_plugin_description = "Searches by meaning (about:) find files by what their names say, in any of many languages: an index of their names' meaning, made by a model fetched once"
        )
    }

    fn group(&self) -> Option<Group> {
        Some(Group::Finding)
    }

    /// Off until the user turns it on (ADR-153 as amended 2026-12-01): it
    /// needs a model fetched.
    fn enabled_by_default(&self) -> bool {
        false
    }

    /// It fetches its model when the user asks (ADR-093).
    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::{Capabilities, Capability};
        Capabilities::of(&[Capability::Network])
    }

    fn register(&self, app: &App) {
        fetch::declare(app, &self.state.models, (SECTION, section_title()));
        fetch::declare_line(app, &self.state.packs);
        self.register_commands(app);
        *self.state.app.lock() = app.weak();
        self.state.room_full.lock().take();
        app.settings.declare(room_spec(false));
        declare_contents(app);
        app.registry.menus.add(
            ID,
            MenuItem::new(
                "context",
                words!(
                    semantic_similar_meaning = "By Meaning",
                    note = "An item of the context menu's Find Similar: files whose names (and texts, where they are kept) mean what the selected file's do."
                ),
                "search",
                334,
                Invocation::with_args("query.similar", &serde_json::json!({ "by": "meaning" })),
            )
            .when("single !place")
            .submenu(submenus::find_similar()),
        );
        *self.state.fields.lock() = Some(Arc::clone(&app.fields));
        let lifetime = app.lifetime().child();
        *self.state.lifetime.lock() = lifetime.clone();
        *self.state.corner.lock() = Some(app.cache.namespace(ID).folder("models"));
        *self.state.harvest.lock() = Arc::downgrade(&app.harvest);
        self.follow_room(app);
        *self.state.contents.lock() = contents_of(app);
        app.hints.register(
            ID,
            Arc::new(Meaning {
                state: Arc::clone(&self.state),
                harvest: Arc::clone(&app.harvest),
            }),
        );
        self.look(app, &lifetime);
    }

    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys.iter().any(|key| key == ROOM_MB) {
            self.follow_room(app);
        }
        // What fetching reads, which the list of models says.
        if keys.iter().any(|key| key == fetch::SOURCE) {
            self.state.changed();
        }
        if keys
            .iter()
            .any(|key| key == CONTENTS || key == CONTENTS_KIB)
        {
            self.state.set_contents(contents_of(app));
        }
    }

    /// Looked for again while none is in use: one a package put since, or
    /// another Skwir fetched; still none, the user is asked once a start
    /// whether to fetch it.
    fn on_looked_at(&self, app: &App) {
        if self.state.in_use().is_none() {
            let lifetime = self.state.lifetime.lock().clone();
            if !lifetime.is_cancelled() {
                self.look(app, &lifetime);
            }
        }
    }

    fn on_disable(&self, _app: &App) {
        // Nothing more looked for nor opened, what the harvest hands it
        // refused, a merge under way let go of, the indexes let go of
        // unwritten, and the model let go of.
        self.state.stop();
        // Nothing said beside a setting withdrawn.
        *self.state.app.lock() = Weak::new();
    }
}

/// The switch of the passages of files' texts and how much of each is
/// read, on the Index page under the index of meaning.
fn declare_contents(app: &App) {
    app.settings.declare(
        SettingSpec::toggle(
            CONTENTS,
            words!(
                semantic_contents = "Also index what texts say",
                note = "A setting's title on the Index page, under the index of meaning: whether searches by meaning (about:) also find files by what their text says, not only by their names."
            ),
            (
                words!(
                    semantic_contents_description_first = "Searches by meaning also find documents by what their text says.",
                    note = "What the Index page says of the switch of the index of what texts say."
                ),
                words!(
                    semantic_contents_description_more = "Turning it on reads every document again. What each says is kept in the cache, within the room the index of meaning may take.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .page(page::INDEX)
        .section_of(SECTION, section_title()),
    );
    let choices = CONTENTS_CAPS
        .iter()
        .map(|&kib| {
            let size = skwir_core::words::Size(u64::from(kib) << 10);
            let label = if usize::try_from(kib).is_ok_and(|kib| kib << 10 >= skwir_core::fields::TEXT_MAX) {
                words!(
                    semantic_contents_all = "All of it, up to { $size }",
                    size = size,
                    note = "A choice of how much of each document's text the index of meaning reads: all that Skwir keeps of a text. size: that most, as a size (2 MiB)."
                )
            } else {
                words!(
                    semantic_contents_first = "The first { $size }",
                    size = size,
                    note = "A choice of how much of each document's text the index of meaning reads: its beginning. size: how much, as a size (64 KiB)."
                )
            };
            (kib.to_string(), label)
        })
        .collect::<Vec<_>>();
    app.settings.declare(
        SettingSpec::choice_words(
            CONTENTS_KIB,
            words!(
                semantic_contents_kib = "Text read of each document",
                note = "A setting's title on the Index page, under the index of meaning: how much of each document's text is read to find it by what it says."
            ),
            (
                words!(
                    semantic_contents_kib_description_first = "How much of each document's text searches by meaning read.",
                    note = "What the Index page says of the length of text the index of meaning reads."
                ),
                words!(
                    semantic_contents_kib_description_more = "More finds what a long document says further in, and takes more room. A change reads every document again.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            &CONTENTS_DEFAULT_KIB.to_string(),
            choices
                .iter()
                .map(|(value, label)| (value.as_str(), label.clone()))
                .collect(),
        )
        .page(page::INDEX)
        .section_of(SECTION, section_title()),
    );
}

/// How much of each file's text its passages are made of, in KiB, where
/// the switch is on: the setting's value where it is one offered, else the
/// default.
fn contents_of(app: &App) -> Option<u32> {
    if !app.settings.get::<bool>(CONTENTS).unwrap_or(false) {
        return None;
    }
    let kib = app
        .settings
        .get::<String>(CONTENTS_KIB)
        .and_then(|kib| kib.parse::<u32>().ok())
        .filter(|kib| CONTENTS_CAPS.contains(kib))
        .unwrap_or(CONTENTS_DEFAULT_KIB);
    Some(kib)
}

/// The room the indexes may take, saying whether they are past it.
fn room_spec(full: bool) -> SettingSpec {
    let spec = SettingSpec::integer(
        ROOM_MB,
        words!(
            semantic_room_mb = "Room for the index of meaning",
            note = "A setting's title on the Index page: how many megabytes the index of what files' names mean may take in the cache."
        ),
        (
            words!(semantic_room_mb_description_first = "In megabytes, in the cache."),
            words!(
                semantic_room_mb_description_more = "Past it, nothing more is read for it until room is made.",
                note = "What a setting's description says after its first sentence, in its tooltip."
            ),
        ),
        256,
        (16, 65_536),
    )
    .page(page::INDEX)
    .section_of(SECTION, section_title());
    if full {
        spec.warning(words!(
            semantic_room_full = "Full: files not indexed yet are left out, and searches by meaning look through their folders; raise the room to index them.",
            note = "Under the setting of the room for the index of meaning, on the Index page, while its indexes have taken all of it: the files they have not been handed yet are not added to them."
        ))
    } else {
        spec
    }
}

/// The heading of the plugin's settings on the Index page.
fn section_title() -> Words {
    words!(
        semantic_section = "Index of meaning",
        note = "A heading of a section of the settings, on the Index page: the index of what files' names mean, which searches by meaning (about:) ask."
    )
}

impl SemanticPlugin {
    /// The room as the setting says, and whether the indexes are past it
    /// said once known, on a worker.
    fn follow_room(&self, app: &App) {
        let mb = app.settings.get::<i64>(ROOM_MB).unwrap_or(256).max(16);
        self.state.set_room(u64::try_from(mb).unwrap_or(256) << 20);
        self.state.say_room_later();
    }

    /// Look for the model on a worker (reading the folders of packs may
    /// wait on a disk); none there, ask once a start whether to fetch it,
    /// at a look of the user's own window (`App::looked_at_own`).
    fn look(&self, app: &App, lifetime: &CancelToken) {
        let state = Arc::clone(&self.state);
        let token = lifetime.clone();
        let weak = app.weak();
        app.scheduler.spawn(
            Priority::Background,
            "semantic-model",
            lifetime.clone(),
            move || {
                state.look(&token);
                // The model found: what its indexes take, said.
                state.say_room();
                let Some(app) = weak.upgrade() else { return };
                if state.in_use().is_some() {
                    // Found since it was asked (a package put it there).
                    if state.asked.load(Ordering::Relaxed) {
                        app.take_back_question(ID);
                    }
                } else if state.asks(&token, app.looked_at_own()) {
                    let source = fetch::source_of(&app);
                    app.ask_quietly(ID, fetch::question(source), vec![fetch_button()]);
                }
            },
        );
    }

    fn register_commands(&self, app: &App) {
        let state = Arc::clone(&self.state);
        app.commands
            .register::<NoArgs, _>(
                ID,
                Topic::Find,
                fetch::MODELS,
                words!(
                    semantic_models_list = "Model of Searches by Meaning",
                    note = "An action's title, in F1's list of actions and for agents: what the Index page lists of the model that searches by meaning (about:) need, and how it stands."
                ),
                words!(
                    semantic_models_list_description = "The model searches by meaning (about:) need, as the Index page lists it: its id, name, how it stands (on this computer, being fetched, not there, or why it could not be read) and whether Fetch is offered, from memory",
                    note = "Read by agents and in F1's list of actions. about: is written as is (the search's word); Fetch: the button's name, as the Index page shows it."
                ),
                move |_, app| Ok(Outcome::Value(state.list(app))),
            )
            .data();
        let state = Arc::clone(&self.state);
        app.commands
            .register::<NoArgs, _>(
                ID,
                Topic::Find,
                fetch::PACKS,
                words!(
                    semantic_packs_list = "Model of Searches by Meaning on This Computer",
                    note = "An action's title, for agents: what Settings › AI lists of the model that searches by meaning (about:) need."
                ),
                words!(
                    semantic_packs_list_description = "The model searches by meaning (about:) need, as Settings › AI lists it, from memory: its id and name; where it is on this computer, what it does, its size in bytes and whose folder it is in (`place`: own, system or package); elsewhere how it stands, and whether Fetch is offered",
                    note = "Read by agents. about:, place, own, system and package are written as is; Fetch: the button's name, as Settings shows it."
                ),
                move |_, app| Ok(Outcome::Value(state.line(app))),
            )
            .data();
        let state = Arc::clone(&self.state);
        let offer = crate::pack::offered();
        let original = offer
            .made
            .as_ref()
            .map_or_else(String::new, |made| fetch::server_of(&made.from));
        // An agent's call asks the user first (`Effect::Acts`, the
        // default): the network is used only as the user chose.
        app.commands.register::<NoArgs, _>(
            ID,
            Topic::Find,
            fetch::FETCH,
            words!(
                semantic_fetch = "Fetch the Model of Searches by Meaning",
                note = "An action's name in F1's list and for agents: download the model that searches by meaning (about:) need."
            ),
            words!(
                semantic_fetch_description = "Download the model searches by meaning (about:) need into Skwir's data folder, from the server `semantic.source` names: Skwir's copy at { $offered } (`skwir`, the default; its original at { $original } where it cannot be had), or the original alone, made smaller here (`original`). Each file is checked against its pinned size and hash; nothing else is sent or fetched. Shown in Activity, with Cancel, until the model is in place; searches by meaning answer from the next time the folders indexed are read (`index.build` reads them now).",
                offered = fetch::server_of(&offer),
                original = original,
                note = "Read by agents and in F1's list of actions. semantic.source, skwir, original, about: and index.build are written as is; offered and original: websites, as written (github.com, huggingface.co)."
            ),
            move |_, app| state.fetch_asked(app),
        );
        let state = Arc::clone(&self.state);
        // An agent's call asks the user first (`Effect::Acts`, the
        // default).
        app.commands.register::<RecordId, _>(
            ID,
            Topic::Find,
            fetch::REMOVE,
            words!(
                semantic_remove = "Remove the Model of Searches by Meaning",
                note = "An action's name, for agents and on Settings › AI as its line's Remove: delete the model that searches by meaning (about:) need from Skwir's data folder."
            ),
            words!(
                semantic_remove_description = "Delete the model searches by meaning (about:) need from Skwir's data folder, by its id as `semantic.packs` lists it: it is let go of first, and searches by meaning find nothing until it is fetched again (`semantic.fetch`). The vectors made with it stay in the cache, kept for it: used again, and counted in the room of the index of meaning (`semantic.mb`), once it is fetched again; the first run of another model removes them. Never a model the system or a package installed, nor one being fetched",
                note = "Read by agents. about:, semantic.packs, semantic.fetch and semantic.mb are written as is."
            ),
            move |args: RecordId, app| {
                if !skwir_core::scheduler::on_window_thread() {
                    state.remove(&args.id)?;
                    return Ok(Outcome::Done);
                }
                // From the window: let go of and removed on a worker, what
                // failed said there.
                let state = Arc::clone(&state);
                let weak = app.weak();
                let lifetime = state.lifetime.lock().clone();
                app.scheduler.spawn(Priority::Normal, "semantic-remove", lifetime, move || {
                    if let Err(error) = state.remove(&args.id)
                        && let Some(app) = weak.upgrade()
                    {
                        app.notify_from(ID, NotifyLevel::Error, Words::of_error(error), Vec::new());
                    }
                });
                Ok(Outcome::Done)
            },
        );
    }
}

/// The harvest's side: what a file says made vectors and kept in its
/// root's index for the model they were made with: its name
/// ([`Feeder::names`]), or its text's passages ([`Feeder::passages`]).
struct Feeder {
    in_use: Arc<InUse>,
    /// The indexes it feeds: `in_use`'s of names, or of passages.
    indexes: Arc<Indexes>,
    what: Fed,
    state: Weak<State>,
}

/// What a [`Feeder`] makes vectors of.
enum Fed {
    /// Each file's name after its folders' (`chunk::of_file`).
    Names,
    /// The passages of each file's text, its first `kib` KiB
    /// (`chunk::passages`); `fields` says which files have a text.
    Passages { kib: u32, fields: Arc<Fields> },
}

impl Feeder {
    fn names(in_use: &Arc<InUse>, state: Weak<State>) -> Feeder {
        Feeder {
            in_use: Arc::clone(in_use),
            indexes: Arc::clone(&in_use.indexes),
            what: Fed::Names,
            state,
        }
    }

    fn passages(
        in_use: &Arc<InUse>,
        passages: &Passages,
        fields: Arc<Fields>,
        state: Weak<State>,
    ) -> Feeder {
        Feeder {
            in_use: Arc::clone(in_use),
            indexes: Arc::clone(&passages.indexes),
            what: Fed::Passages {
                kib: passages.kib,
                fields,
            },
            state,
        }
    }

    /// The renames told `index` of `root` made with `model`, under its
    /// lock: where they cannot be, it is unmarked, damaged until built
    /// again. The model's error where its file could not be read.
    fn follow(&self, root: &Path, index: &mut Vectors, model: &dyn Embed) -> anyhow::Result<()> {
        match index.apply(model) {
            Ok(()) => Ok(()),
            Err(error) => {
                tracing::info!(error = %format!("{error:#}"), root = %root.display(), "renames not followed in an index of meaning: to be built again");
                self.indexes.unmark(root);
                if error.is::<Unread>() {
                    Err(error)
                } else {
                    Ok(())
                }
            }
        }
    }

    /// [`Feeder::follow`] for `root`'s index where renames wait.
    fn follow_now(&self, root: &Path) {
        let Some(index) = self.indexes.existing(root) else {
            return;
        };
        if !index.read().has_pending() {
            return;
        }
        let model = match self.in_use.model.embedder() {
            Ok(model) => model,
            Err(error) => {
                self.failed(error);
                return;
            }
        };
        let mut held = index.write();
        held.reopen_if_changed();
        let followed = self.follow(root, &mut held, &*model);
        drop(held);
        if let Err(error) = followed {
            self.failed(error);
        }
    }

    /// The model could not be read: said, none in use; the same error
    /// handed on to the harvest, which logs it.
    fn failed(&self, error: anyhow::Error) -> anyhow::Error {
        let error = Arc::new(error);
        if let Some(state) = self.state.upgrade() {
            state.failed(&self.in_use, &error);
        }
        anyhow::Error::new(Shared(error))
    }

    /// The vectors of `batch`'s files under `root`, made before the index
    /// is held (a search waits for none of it): their names' rows, and
    /// the files whose names the model knows nothing of; or each file's
    /// passages (none: what was kept of it goes).
    fn made(
        &self,
        root: &Path,
        batch: &[Harvested],
        model: &dyn Embed,
        cancel: &CancelToken,
    ) -> anyhow::Result<Made> {
        match &self.what {
            Fed::Names => {
                let mut rows = Vec::with_capacity(batch.len());
                let mut nothing = Vec::new();
                for file in batch {
                    let Ok(rel) = file.path.strip_prefix(root) else {
                        continue;
                    };
                    match vector_of(model, &chunk::of_file(root, &file.path), &file.path)? {
                        Some(vector) => rows.push((rel.to_owned(), vector)),
                        // Nothing the model knows, or a name it fails on:
                        // what was kept at its path goes, the batch's other
                        // files kept.
                        None => nothing.push(file.path.clone()),
                    }
                }
                Ok(Made::Names { rows, nothing })
            }
            Fed::Passages { kib, .. } => {
                let cap = usize::try_from(*kib)
                    .unwrap_or(usize::MAX)
                    .saturating_mul(1024);
                let mut files = Vec::with_capacity(batch.len());
                for file in batch {
                    // A file's passages take a while: a run stopped is not
                    // kept waiting, and reads the batch again.
                    if cancel.is_cancelled() {
                        anyhow::bail!("stopped");
                    }
                    let Ok(rel) = file.path.strip_prefix(root) else {
                        continue;
                    };
                    let text = file.get(keys::TEXT).and_then(Value::as_str).unwrap_or("");
                    let mut rows = Vec::new();
                    for (range, passage) in chunk::passages(text, cap) {
                        if let Some(vector) = vector_of(model, passage, &file.path)? {
                            rows.push((range, vector));
                        }
                    }
                    files.push((rel.to_owned(), rows));
                }
                Ok(Made::Passages(files))
            }
        }
    }
}

/// What a batch was made into ([`Feeder::made`]).
enum Made {
    Names {
        rows: Vec<(PathBuf, Vec<f32>)>,
        nothing: Vec<PathBuf>,
    },
    Passages(Vec<(PathBuf, Vec<(std::ops::Range<u32>, Vec<f32>)>)>),
}

impl Indexer for Feeder {
    fn id(&self) -> &'static str {
        match self.what {
            Fed::Names => ID,
            Fed::Passages { .. } => CONTENTS_ID,
        }
    }

    /// What it keeps of a file and how is in its folders' name (the model's
    /// fingerprint, how chunks or passages are made, how much of a text is
    /// read): another, and its indexes start empty, every file handed to
    /// them again.
    fn version(&self) -> u32 {
        1
    }

    /// Names: none, it reads no file. Passages: the file's text.
    fn keys(&self) -> &'static [&'static str] {
        match self.what {
            Fed::Names => &[],
            Fed::Passages { .. } => &[keys::TEXT],
        }
    }

    /// Names: every file, each name says something. Passages: what reads
    /// as text, as the index of contents takes it: a document a reader
    /// gives the text of, a text file by its type, a file whose name says
    /// nothing (its bytes tell). An empty one too: a text emptied is
    /// handed, and what was kept of it goes (`Feeder::made`), where a file
    /// no longer wanted keeps it (the harvest tells an indexer only of a
    /// file gone, and the names' index wants every file).
    fn wants(&self, name: &OsStr, _size: u64) -> bool {
        match &self.what {
            Fed::Names => true,
            Fed::Passages { fields, .. } => {
                if fields.read_by_reader(keys::TEXT, name) {
                    return true;
                }
                match skwir_platform::mime::by_name(name) {
                    None => true,
                    Some(mime) => {
                        skwir_platform::mime::is_kind(&mime, skwir_platform::mime::Kind::Text)
                    }
                }
            }
        }
    }

    /// Refused while the plugin is off, its model changed or the passages
    /// turned off: the harvest reads them again.
    fn index(&self, root: &Path, batch: &[Harvested], cancel: &CancelToken) -> anyhow::Result<()> {
        let index = self.indexes.of_in_run(root).ok_or_else(|| {
            if self.indexes.is_on() {
                anyhow::anyhow!("no folder for the index of meaning of {}", root.display())
            } else {
                anyhow::anyhow!("the index of meaning is turned off")
            }
        })?;
        let model = match self.in_use.model.embedder() {
            Ok(model) => model,
            Err(error) => return Err(self.failed(error)),
        };
        let made = match self.made(root, batch, &*model, cancel) {
            Ok(made) => made,
            Err(error) if error.is::<Unread>() => return Err(self.failed(error)),
            Err(error) => return Err(error),
        };
        let mut index = index.write();
        index.reopen_if_changed();
        let followed = self.follow(root, &mut index, &*model);
        match made {
            Made::Names { rows, nothing } => {
                index.add(&rows)?;
                index.forget(root, &nothing)?;
            }
            Made::Passages(files) => index.add_files(&files)?,
        }
        drop(index);
        followed.map_err(|error| self.failed(error))
    }

    /// What it was handed, written, the renames told it made first: the
    /// harvest's record says next that those files were read, and that
    /// those renamed are at their new paths.
    fn checkpoint(&self, root: &Path) -> anyhow::Result<()> {
        self.follow_now(root);
        Ok(self.indexes.checkpoint(root)?)
    }

    /// The whole root forgotten (`Harvest::forget_root`): its index let go
    /// of unwritten, unmarked and removed.
    fn forget(&self, root: &Path, paths: &[PathBuf]) {
        if paths.iter().any(|path| root.starts_with(path)) {
            self.indexes.forget_root(root);
            return;
        }
        let Some(index) = self.indexes.existing(root) else {
            return;
        };
        let mut index = index.write();
        index.reopen_if_changed();
        if let Err(error) = index.forget(root, paths) {
            tracing::debug!(%error, "the index of meaning did not let go of files gone");
        }
    }

    /// Noted, made once the model is at hand (`Vectors::apply`): a name's
    /// vector is of the file's path, made again of the new one, a
    /// passage's carried as it is; without a read, so the harvest's record
    /// follows the rename and no index reads the file again.
    fn rename(&self, root: &Path, from: &Path, to: &Path) {
        if let Some(index) = self.indexes.existing(root) {
            index.write().rename(root, from, to);
        }
    }

    fn follows_renames(&self) -> bool {
        true
    }

    /// Every root's index counts, open or not, names and passages
    /// together; past it, said beside the room's setting while its model
    /// is the one in use. A run begun before the model was let go of
    /// (removed, another found) asks the indexers it began with until it
    /// ends: what they hold is said of no model in use.
    fn room_left(&self) -> u64 {
        let Some(state) = self.state.upgrade() else {
            return self.in_use.room_left(u64::MAX);
        };
        let room = *state.room.lock();
        let left = self.in_use.room_left(room);
        if state
            .in_use()
            .is_some_and(|now| Arc::ptr_eq(&now, &self.in_use))
        {
            state.note_room(left == 0);
        }
        left
    }

    /// The renames told it made, saved, marked as holding what was read,
    /// and merged where due.
    fn ended(&self, root: &Path, _status: &Status) {
        self.follow_now(root);
        self.indexes.ended(root);
    }

    /// The roots this run's indexes say they are of; the folders of roots
    /// no longer indexed, and those of the models (and the lengths of
    /// texts read) before, removed under the user's lock the run holds.
    fn roots(&self, scope: &InScope) {
        self.indexes.roots(scope);
        if matches!(self.what, Fed::Names) && scope.sweeps() && self.indexes.is_on() {
            remove_other_models(&self.in_use.corner, &self.in_use.prints());
        }
    }

    fn forget_asked(&self, owner: &str, volume: &str, named: &[PathBuf]) {
        self.indexes.forget_asked(owner, volume, named);
    }

    fn let_go(&self, root: &Path) {
        self.indexes.let_go(root);
    }

    /// Asked as a run starts, under the user's lock: what another Skwir
    /// wrote since is read first (`Rooted::holds_as_run_begins`).
    fn holds(&self, root: &Path) -> bool {
        self.indexes.holds_as_run_begins(root)
    }
}

/// The folders of the models' indexes in `corner` but those of `prints`:
/// renamed aside (`.gone-…`), then removed, with what an earlier removal
/// left.
fn remove_other_models(corner: &Path, prints: &[String]) {
    let Ok(entries) = std::fs::read_dir(corner) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if prints.contains(&name) || (name.starts_with('.') && !name.starts_with(GONE)) {
            continue;
        }
        let gone = if name.starts_with(GONE) {
            entry.path()
        } else {
            let aside = corner.join(format!("{GONE}{name}-{}", std::process::id()));
            if let Err(error) = std::fs::rename(entry.path(), &aside) {
                tracing::debug!(%error, "the index of a model before not removed");
                continue;
            }
            aside
        };
        if let Err(error) = std::fs::remove_dir_all(&gone)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::debug!(%error, "the index of a model before not removed");
        }
    }
}

/// The searches' side: the files nearest a meaning, and how far that can
/// be trusted.
struct Meaning {
    state: Arc<State>,
    harvest: Arc<Harvest>,
}

impl HintProvider for Meaning {
    fn id(&self) -> &'static str {
        ID
    }

    /// None: a meaning ranks files ([`HintProvider::scored`]), it names no
    /// set.
    fn candidates(
        &self,
        _key: &str,
        _value: &str,
        _root: &Path,
        _cancel: &CancelToken,
    ) -> Option<Vec<PathBuf>> {
        None
    }

    /// The harvest's proof of the root holding `root`, where its index for
    /// the model in use holds what the harvest read; its holes below
    /// `root`. Inside a folder indexed that it cannot answer for yet, why:
    /// not read (no model, one that could not be read, the model changed
    /// or its index catching up or found damaged), or the reason the
    /// harvest gives for the root or the hole `root` is in. `None` outside
    /// every folder indexed alone: only there is a search outside them.
    /// While passages are kept too, the weaker of the two indexes': a
    /// search by meaning asks both.
    fn coverage(&self, key: &str, root: &Path) -> Option<Coverage> {
        if key != MEANING {
            return None;
        }
        let names = self.coverage_of(ID, |in_use| Some(Arc::clone(&in_use.indexes)), root)?;
        let Some(passages) = self.state.in_use().and_then(|in_use| in_use.passages()) else {
            return Some(names);
        };
        let texts = self
            .coverage_of(CONTENTS_ID, |_| Some(Arc::clone(&passages.indexes)), root)
            .unwrap_or_else(|| Coverage::not_covered(Why::Unread));
        Some(weaker(names, texts))
    }

    /// The `limit` files under `root` nearest `value` in meaning, best
    /// first: for `about:` (`MEANING`), the text asked; for `like:`
    /// (`LIKE`), the file at that path, never among them. Every index of a
    /// root holding `root` or under it asked, whatever it holds so far
    /// (its coverage says how far it can be trusted): the names', and the
    /// passages' while they are kept, a file at its best score among
    /// them. Nothing inside a folder indexed it cannot answer for yet (no
    /// model, one that could not be read, an index not built for it or
    /// found damaged), as its coverage says why: the search says that,
    /// never fails. `None` where no index of meaning is there: no folder
    /// indexed holds `root`, and none below it answers.
    fn scored(
        &self,
        key: &str,
        value: &str,
        root: &Path,
        limit: usize,
        cancel: &CancelToken,
    ) -> Option<Vec<(PathBuf, f32)>> {
        let like = match key {
            MEANING => None,
            LIKE => Some(Path::new(value)),
            _ => return None,
        };
        let Some(in_use) = self.state.in_use() else {
            return self.nothing_ranked(root);
        };
        let mut tiers = vec![(Tier::Names, Arc::clone(&in_use.indexes))];
        if let Some(passages) = in_use.passages() {
            tiers.push((Tier::Passages, Arc::clone(&passages.indexes)));
        }
        let roots = self.roots_meeting(root);
        let mut model: Option<Arc<dyn Embed>> = None;
        let mut said = false;
        // Each file at its best score.
        let mut best: std::collections::HashMap<PathBuf, f32> = std::collections::HashMap::new();
        for (tier, indexes) in &tiers {
            // The tier's query, made once: `None` until made, then the
            // vector or nothing to search with.
            let mut query: Option<Option<Vec<f32>>> = None;
            for index_root in &roots {
                if cancel.is_cancelled() {
                    return None;
                }
                let Some(shared) = indexes.existing(index_root) else {
                    continue;
                };
                if shared.read().changed_on_disk() {
                    shared.write().reopen_if_changed();
                }
                if shared.read().is_damaged() {
                    continue;
                }
                // The model, read once an index is there to ask.
                if model.is_none() {
                    match in_use.model.embedder() {
                        Ok(read) => model = Some(read),
                        Err(error) => {
                            self.state.failed(&in_use, &Arc::new(error));
                            return self.nothing_ranked(root);
                        }
                    }
                }
                let embed = model.as_deref()?;
                // What plans told it made first, under its lock.
                if shared.read().has_pending() {
                    let mut index = shared.write();
                    index.reopen_if_changed();
                    if let Err(error) = index.apply(embed) {
                        tracing::info!(error = %format!("{error:#}"), root = %index_root.display(), "renames not followed in an index of meaning: to be built again");
                        indexes.unmark(index_root);
                        drop(index);
                        if error.is::<Unread>() {
                            self.state.failed(&in_use, &Arc::new(error));
                            return self.nothing_ranked(root);
                        }
                        continue;
                    }
                }
                if query.is_none() {
                    match self.query(*tier, like, value, embed, indexes) {
                        Ok(made) => query = Some(made),
                        Err(error) => {
                            self.state.failed(&in_use, &Arc::new(error));
                            return self.nothing_ranked(root);
                        }
                    }
                }
                // Nothing in it the model knows: nothing is near it.
                let Some(Some(query)) = &query else {
                    said = true;
                    break;
                };
                let below = root.strip_prefix(index_root).unwrap_or(Path::new(""));
                // One more than asked where the file liked may be among
                // them: it is left out.
                let asked = limit + usize::from(like.is_some());
                let mut answer = shared.read().search_below(query, asked, below, cancel);
                if answer.is_err() && !cancel.is_cancelled() {
                    // A segment merged away by another Skwir: its list read
                    // again, and asked once more.
                    shared.write().reopen_if_changed();
                    answer = shared.read().search_below(query, asked, below, cancel);
                }
                if cancel.is_cancelled() {
                    return None;
                }
                match answer {
                    Ok(hits) if !shared.read().is_damaged() => {
                        said = true;
                        for (rel, score) in hits {
                            let path = index_root.join(rel);
                            let held = best.entry(path).or_insert(score);
                            *held = held.max(score);
                        }
                    }
                    answer => {
                        // A segment lost or found damaged as it was read: no
                        // answer of it, and unmarked under its lock, so that
                        // no search rests on what it no longer holds and the
                        // next run builds it again.
                        if let Err(error) = answer {
                            tracing::debug!(error = %format!("{error:#}"), root = %index_root.display(), "an index of meaning not searched: to be built again");
                        }
                        let _held = shared.write();
                        indexes.unmark(index_root);
                    }
                }
            }
        }
        if !said {
            return self.nothing_ranked(root);
        }
        if let Some(liked) = like {
            best.remove(liked);
        }
        let mut found: Vec<(PathBuf, f32)> = best.into_iter().collect();
        found.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        found.truncate(limit);
        Some(found)
    }
}

impl Meaning {
    /// Nothing ranked in `root`: none inside a folder indexed (its
    /// coverage says why), `None` outside every one.
    fn nothing_ranked(&self, root: &Path) -> Option<Vec<(PathBuf, f32)>> {
        self.harvest.covering(ID, root).map(|_| Vec::new())
    }

    /// The roots the harvest knows that hold `root` or lie under it,
    /// whether their index is open now or not.
    fn roots_meeting(&self, root: &Path) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if let Some((holding, _)) = self.harvest.covering(ID, root) {
            roots.push(holding);
        }
        for index_root in self.harvest.roots() {
            if index_root.starts_with(root) && !roots.contains(&index_root) {
                roots.push(index_root);
            }
        }
        roots
    }

    /// The coverage of `root` by the indexer `id` and the indexes `of`
    /// gives of the model in use (see [`HintProvider::coverage`]).
    fn coverage_of(
        &self,
        id: &str,
        of: impl Fn(&InUse) -> Option<Arc<Indexes>>,
        root: &Path,
    ) -> Option<Coverage> {
        let (index_root, status) = self.harvest.covering(id, root)?;
        let not_read = Coverage::not_covered(Why::Unread);
        let Some(indexes) = self.state.in_use().and_then(|in_use| of(&in_use)) else {
            return Some(not_read);
        };
        if !indexes.holds(&index_root) {
            return Some(not_read);
        }
        let proof = match status.proof {
            // A folder indexed is never outside them.
            Proof::NotCovered(Why::Outside) => return Some(not_read),
            Proof::NotCovered(why) => return Some(Coverage::not_covered(why)),
            proof => proof,
        };
        // A search inside a folder the harvest left out: why it did.
        if let Some(hole) = status
            .holes
            .iter()
            .find(|hole| root.starts_with(&hole.path))
        {
            return Some(Coverage::not_covered(hole.why));
        }
        Some(Coverage {
            names: proof,
            attrs: proof,
            holes: status
                .holes
                .into_iter()
                .filter(|hole| hole.path.starts_with(root))
                .collect(),
        })
    }

    /// What `tier` is searched with: for `about:` (`like` none), `value`'s
    /// vector; for `like:`, the file's: its name's (after its folders',
    /// below the folder indexed holding it, as its row was made), or its
    /// passages' mean (as they were kept; none kept of it, nothing). `None`
    /// where there is nothing to search with.
    ///
    /// # Errors
    /// The model's file could not be read ([`Unread`]).
    fn query(
        &self,
        tier: Tier,
        like: Option<&Path>,
        value: &str,
        model: &dyn Embed,
        indexes: &Arc<Indexes>,
    ) -> anyhow::Result<Option<Vec<f32>>> {
        let Some(file) = like else {
            return vector_of(model, value, Path::new(""));
        };
        let holding = self.harvest.covering(ID, file).map(|(root, _)| root);
        match tier {
            Tier::Names => {
                let chunk = match &holding {
                    Some(root) => chunk::of_file(root, file),
                    None => chunk::of_path(file),
                };
                vector_of(model, &chunk, file)
            }
            Tier::Passages => {
                let Some(root) = holding else {
                    return Ok(None);
                };
                let Some(index) = indexes.existing(&root) else {
                    return Ok(None);
                };
                let rel = file.strip_prefix(&root).unwrap_or(file);
                let rows = index.read().rows_of(rel).unwrap_or_default();
                Ok(mean(rows.iter().map(|(_, vector)| vector.as_slice())))
            }
        }
    }
}

/// What an answer resting on two coverages proves (a search by meaning
/// asks the names' index and the passages'): for each kind of fact, the
/// weaker proof ([`weaker_proof`]), and the holes of both, each once;
/// nothing covered, why, and no hole.
fn weaker(a: Coverage, b: Coverage) -> Coverage {
    let names = weaker_proof(a.names, b.names);
    let attrs = weaker_proof(a.attrs, b.attrs);
    if let Proof::NotCovered(why) = names {
        return Coverage::not_covered(why);
    }
    let mut seen: std::collections::HashSet<(PathBuf, Why)> = a
        .holes
        .iter()
        .map(|hole| (hole.path.clone(), hole.why))
        .collect();
    let mut holes = a.holes;
    for hole in b.holes {
        if seen.insert((hole.path.clone(), hole.why)) {
            holes.push(hole);
        }
    }
    Coverage {
        names,
        attrs,
        holes,
    }
}

/// The weaker of two proofs: the kind that proves less, said as of the
/// older moment either speaks of. What was checked at a time, or is as of
/// it, is known as of then (one whose time cannot be told, as of no time
/// known); a live index is current, so speaks of no older moment, and of
/// two live, the one live for less time.
fn weaker_proof(a: Proof, b: Proof) -> Proof {
    // `at`, or the older moment the facts of `a` or `b` are known as of:
    // `None` where one cannot be told.
    let older = |at: Option<std::time::SystemTime>| {
        [a, b].into_iter().fold(at, |at, proof| match proof {
            Proof::Checked { at: other } => at.map(|at| at.min(other)),
            Proof::AsOf { at: other } => at.zip(other).map(|(x, y)| x.min(y)),
            Proof::Live { .. } | Proof::NotCovered(_) => at,
        })
    };
    let weaker = if b.strength() < a.strength() { b } else { a };
    match (weaker, a, b) {
        (Proof::Live { .. }, Proof::Live { since: x }, Proof::Live { since: y }) => {
            Proof::Live { since: x.max(y) }
        }
        (Proof::Checked { at }, ..) => Proof::Checked {
            at: older(Some(at)).unwrap_or(at),
        },
        (Proof::AsOf { at }, ..) => Proof::AsOf { at: older(at) },
        (Proof::NotCovered(_) | Proof::Live { .. }, ..) => weaker,
    }
}

/// The mean of `vectors` made of unit length again, as the model makes
/// every vector: `None` for none, or one of no length.
fn mean<'a>(vectors: impl Iterator<Item = &'a [f32]>) -> Option<Vec<f32>> {
    let mut sum: Vec<f32> = Vec::new();
    for vector in vectors {
        if sum.is_empty() {
            sum = vec![0.0; vector.len()];
        }
        for (s, x) in sum.iter_mut().zip(vector) {
            *s += x;
        }
    }
    let norm = sum.iter().map(|x| x * x).sum::<f32>().sqrt();
    (norm > 0.0 && norm.is_finite()).then(|| sum.iter().map(|x| x / norm).collect())
}

#[cfg(test)]
mod tests;
