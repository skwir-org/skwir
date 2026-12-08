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
use skwir_core::harvest::{Harvest, Harvested, InScope, Indexer, RootIndex, Rooted, Status};
use skwir_core::hints::{HintProvider, MEANING};
use skwir_core::plugin::{Group, Plugin};
use skwir_core::scheduler::Priority;
use skwir_core::settings::{RecordSource, SettingSpec, page};
use skwir_core::words;
use skwir_core::words::Words;

use crate::chunk;
use crate::fetch::{self, Fetcher, Fetching};
use crate::model::{Embed, IDLE, Model, Unread, vector_of};
use crate::vectors::Vectors;

/// The plugin's id.
pub const ID: &str = "semantic";
const ROOM_MB: &str = "semantic.mb";
/// The settings' section of the index of meaning, on the Index page.
const SECTION: &str = "meaning_index";
/// What a folder being removed is named first, beside the models'.
const GONE: &str = ".gone-";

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
                    let own = skwir_platform::packs::own_folder()
                        .ok_or_else(|| anyhow::anyhow!("no data folder to put the model in"))?;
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
                    let own = own
                        .as_deref()
                        .ok_or_else(|| anyhow::anyhow!("no folder to put the model in"))?;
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
    /// Whether this start asked to fetch the model (`ask_quietly`).
    asked: AtomicBool,
}

/// The model in use and the indexes of its vectors.
pub struct InUse {
    pub model: Arc<Model>,
    pub indexes: Arc<Indexes>,
    /// The folder of the models' indexes, this one's among them.
    corner: PathBuf,
}

impl State {
    fn new(finding: Finding, fetcher: Arc<Fetcher>) -> State {
        State {
            finding,
            installing: Mutex::default(),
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
            asked: AtomicBool::new(false),
        }
    }

    fn in_use(&self) -> Option<Arc<InUse>> {
        self.in_use.read().clone()
    }

    /// Look for the model and use it where found: reads the folders of
    /// packs, on a worker.
    fn look(self: &Arc<Self>, lifetime: &CancelToken) {
        let model = match &self.finding {
            Finding::Given(model) => model(),
            Finding::Packs(folders) => {
                let id = crate::pack::OFFERED;
                let pack = match folders {
                    Some(folders) => skwir_platform::packs::find_in(folders, None, id),
                    None => skwir_platform::packs::find(id),
                };
                pack.as_ref().and_then(Model::of_pack)
            }
        };
        let Some(model) = model else {
            if !lifetime.is_cancelled() && self.why.lock().replace(no_model()).is_none() {
                self.models.changed();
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
            corner,
        });
        let before = self.in_use.write().replace(Arc::clone(&new));
        if let Some(before) = before {
            before.indexes.stop();
            before.model.let_go();
        }
        *self.why.lock() = None;
        self.models.changed();
        harvest.unregister_owner(ID);
        harvest.register(
            ID,
            Arc::new(Names {
                in_use: new,
                state: Arc::downgrade(self),
            }),
        );
    }

    /// The model of `in_use` could not be read: no longer used, its
    /// indexes let go of and nothing more handed to them, and why said.
    fn failed(&self, in_use: &Arc<InUse>, error: &anyhow::Error) {
        let _installing = self.installing.lock();
        {
            let mut now = self.in_use.write();
            if !now.as_ref().is_some_and(|now| Arc::ptr_eq(now, in_use)) {
                return;
            }
            now.take();
        }
        tracing::warn!(error = %format!("{error:#}"), model = %in_use.model.id, "the model of the index of meaning could not be read");
        in_use.indexes.stop();
        in_use.model.let_go();
        *self.failed.lock() = Some(in_use.model.shape.print.clone());
        *self.why.lock() = Some(words!(
            semantic_model_unread = "The model could not be read: { $error }",
            error = Words::of_error(anyhow::anyhow!("{error:#}")),
            note = "Why searches by meaning find nothing: the model that makes the index of meaning is there but could not be read (damaged). error: what failed."
        ));
        self.models.changed();
        if let Some(harvest) = self.harvest.lock().upgrade() {
            harvest.unregister_owner(ID);
        }
    }

    /// Off: nothing more looked for nor handed, the indexes let go of.
    fn stop(&self) {
        let _installing = self.installing.lock();
        self.lifetime.lock().cancel();
        self.fetching.cancel();
        self.asked.store(false, Ordering::Relaxed);
        let before = self.in_use.write().take();
        if let Some(before) = before {
            before.indexes.stop();
            before.model.let_go();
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
        }
    }

    /// Fetch the model, as the user asked: from the window, on a thread
    /// of its own (a fetch may take minutes, which a worker held would
    /// take from every folder and preview), what came of it said there;
    /// elsewhere (an agent's call the user allowed, a script's), where it
    /// is asked, what failed its error. One at a time; stopped by
    /// Activity's Cancel and when the plugin is turned off.
    fn fetch_asked(self: &Arc<Self>, app: &App) -> anyhow::Result<Outcome> {
        let lifetime = self.lifetime.lock().clone();
        let Some(begun) = self.fetching.begin(&lifetime) else {
            anyhow::bail!(words!(
                semantic_fetching_already =
                    "The model of searches by meaning is being fetched already",
                note = "Said where fetching the model of searches by meaning is asked again while it is under way."
            ));
        };
        self.models.changed();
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
            self.models.changed();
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
        let fetched = {
            let shown = fetch::Shown::new(app, cancel.clone());
            put_in_place(source, cancel, &|told| shown.tell(told))
        };
        self.fetching.end(begun);
        self.models.changed();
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
        let (state, fetch) = if fetching {
            (
                words!(
                    semantic_model_fetching = "Being fetched: Activity shows how far",
                    note = "How the model of searches by meaning stands, on its line in Settings › Index: it is being downloaded, which Activity shows."
                ),
                false,
            )
        } else if self.in_use().is_some() {
            (
                words!(
                    semantic_model_in_place = "On this computer",
                    note = "How the model of searches by meaning stands, on its line in Settings › Index: it is there and in use."
                ),
                false,
            )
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
        self.register_commands(app);
        app.settings.declare(
            SettingSpec::integer(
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
            .section_of(SECTION, section_title()),
        );
        let lifetime = app.lifetime().child();
        *self.state.lifetime.lock() = lifetime.clone();
        *self.state.corner.lock() = Some(app.cache.namespace(ID).folder("models"));
        *self.state.harvest.lock() = Arc::downgrade(&app.harvest);
        self.follow_room(app);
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
            self.state.models.changed();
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
    fn follow_room(&self, app: &App) {
        let mb = app.settings.get::<i64>(ROOM_MB).unwrap_or(256).max(16);
        self.state.set_room(u64::try_from(mb).unwrap_or(256) << 20);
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
    }
}

/// The harvest's side: each file's name made a vector and kept in its
/// root's index for the model it was made with.
struct Names {
    in_use: Arc<InUse>,
    state: Weak<State>,
}

impl Names {
    /// The renames told `index` of `root` made with `model`, under its
    /// lock: where they cannot be, it is unmarked, damaged until built
    /// again. The model's error where its file could not be read.
    fn follow(&self, root: &Path, index: &mut Vectors, model: &dyn Embed) -> anyhow::Result<()> {
        match index.apply(model) {
            Ok(()) => Ok(()),
            Err(error) => {
                tracing::info!(error = %format!("{error:#}"), root = %root.display(), "renames not followed in an index of meaning: to be built again");
                self.in_use.indexes.unmark(root);
                if error.is::<Unread>() {
                    Err(error)
                } else {
                    Ok(())
                }
            }
        }
    }

    /// [`Names::follow`] for `root`'s index where renames wait.
    fn follow_now(&self, root: &Path) {
        let Some(index) = self.in_use.indexes.existing(root) else {
            return;
        };
        if !index.read().has_pending() {
            return;
        }
        let model = match self.in_use.model.embedder() {
            Ok(model) => model,
            Err(error) => {
                self.failed(&error);
                return;
            }
        };
        let mut held = index.write();
        held.reopen_if_changed();
        let followed = self.follow(root, &mut held, &*model);
        drop(held);
        if let Err(error) = followed {
            self.failed(&error);
        }
    }

    /// The model could not be read: said, none in use.
    fn failed(&self, error: &anyhow::Error) {
        if let Some(state) = self.state.upgrade() {
            state.failed(&self.in_use, error);
        }
    }
}

impl Indexer for Names {
    fn id(&self) -> &'static str {
        ID
    }

    /// What it keeps of a file and how is in its folders' name (the model's
    /// fingerprint and how chunks are made): another, and its indexes
    /// start empty, every file handed to them again.
    fn version(&self) -> u32 {
        1
    }

    /// None: it reads no file, the name alone.
    fn keys(&self) -> &'static [&'static str] {
        &[]
    }

    /// Every file: each name says something.
    fn wants(&self, _name: &OsStr, _size: u64) -> bool {
        true
    }

    /// Refused while the plugin is off or its model changed: the harvest
    /// reads them again.
    fn index(&self, root: &Path, batch: &[Harvested], _cancel: &CancelToken) -> anyhow::Result<()> {
        let indexes = &self.in_use.indexes;
        let index = indexes.of_in_run(root).ok_or_else(|| {
            if indexes.is_on() {
                anyhow::anyhow!("no folder for the index of meaning of {}", root.display())
            } else {
                anyhow::anyhow!("the index of meaning is turned off")
            }
        })?;
        let model = match self.in_use.model.embedder() {
            Ok(model) => model,
            Err(error) => {
                self.failed(&error);
                return Err(error);
            }
        };
        // Made before the index is held: a search waits for none of it.
        let mut rows = Vec::with_capacity(batch.len());
        let mut nothing = Vec::new();
        for file in batch {
            let Ok(rel) = file.path.strip_prefix(root) else {
                continue;
            };
            let made = vector_of(&*model, &chunk::of_file(root, &file.path), &file.path);
            match made {
                Ok(Some(vector)) => rows.push((rel.to_owned(), vector)),
                // Nothing the model knows, or a name it fails on: what was
                // kept at its path goes, the batch's other files kept.
                Ok(None) => nothing.push(file.path.clone()),
                Err(error) => {
                    self.failed(&error);
                    return Err(error);
                }
            }
        }
        let mut index = index.write();
        index.reopen_if_changed();
        let followed = self.follow(root, &mut index, &*model);
        index.add(&rows)?;
        index.forget(root, &nothing)?;
        drop(index);
        followed.inspect_err(|error| self.failed(error))
    }

    /// What it was handed, written, the renames told it made first: the
    /// harvest's record says next that those files were read, and that
    /// those renamed are at their new paths.
    fn checkpoint(&self, root: &Path) -> anyhow::Result<()> {
        self.follow_now(root);
        Ok(self.in_use.indexes.checkpoint(root)?)
    }

    /// The whole root forgotten (`Harvest::forget_root`): its index let go
    /// of unwritten, unmarked and removed.
    fn forget(&self, root: &Path, paths: &[PathBuf]) {
        let indexes = &self.in_use.indexes;
        if paths.iter().any(|path| root.starts_with(path)) {
            indexes.forget_root(root);
            return;
        }
        let Some(index) = indexes.existing(root) else {
            return;
        };
        let mut index = index.write();
        index.reopen_if_changed();
        if let Err(error) = index.forget(root, paths) {
            tracing::debug!(%error, "the index of meaning did not let go of files gone");
        }
    }

    /// Noted, made once the model is at hand (`Vectors::apply`): its
    /// vectors are of the file's path, made again of the new one without a
    /// read, so the harvest's record follows the rename and no index reads
    /// the file again.
    fn rename(&self, root: &Path, from: &Path, to: &Path) {
        if let Some(index) = self.in_use.indexes.existing(root) {
            index.write().rename(root, from, to);
        }
    }

    fn follows_renames(&self) -> bool {
        true
    }

    /// Every root's index counts, open or not.
    fn room_left(&self) -> u64 {
        self.in_use.indexes.room_left()
    }

    /// The renames told it made, saved, marked as holding what was read,
    /// and merged where due.
    fn ended(&self, root: &Path, _status: &Status) {
        self.follow_now(root);
        self.in_use.indexes.ended(root);
    }

    /// The roots this run's indexes say they are of; the folders of roots
    /// no longer indexed, and those of the models before, removed under
    /// the user's lock the run holds.
    fn roots(&self, scope: &InScope) {
        self.in_use.indexes.roots(scope);
        if scope.sweeps() && self.in_use.indexes.is_on() {
            remove_other_models(&self.in_use.corner, &self.in_use.model.shape.print);
        }
    }

    fn forget_asked(&self, owner: &str, volume: &str, named: &[PathBuf]) {
        self.in_use.indexes.forget_asked(owner, volume, named);
    }

    fn let_go(&self, root: &Path) {
        self.in_use.indexes.let_go(root);
    }

    /// Asked as a run starts, under the user's lock: what another Skwir
    /// wrote since is read first (`Rooted::holds_as_run_begins`).
    fn holds(&self, root: &Path) -> bool {
        self.in_use.indexes.holds_as_run_begins(root)
    }
}

/// The folders of the models' indexes in `corner` but `print`'s: renamed
/// aside (`.gone-…`), then removed, with what an earlier removal left.
fn remove_other_models(corner: &Path, print: &str) {
    let Ok(entries) = std::fs::read_dir(corner) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == print || (name.starts_with('.') && !name.starts_with(GONE)) {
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
    fn coverage(&self, key: &str, root: &Path) -> Option<Coverage> {
        if key != MEANING {
            return None;
        }
        let (index_root, status) = self.harvest.covering(ID, root)?;
        let not_read = Coverage::not_covered(Why::Unread);
        let Some(in_use) = self.state.in_use() else {
            return Some(not_read);
        };
        if !in_use.indexes.holds(&index_root) {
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

    /// The `limit` files under `root` whose names are nearest `value` in
    /// meaning, best first: every index of a root holding `root` or under
    /// it asked, whatever it holds so far (its coverage says how far it
    /// can be trusted), their answers merged by score. Nothing inside a
    /// folder indexed it cannot answer for yet (no model, one that could
    /// not be read, an index not built for it or found damaged), as its
    /// coverage says why: the search says that, never fails. `None` where
    /// no index of meaning is there: no folder indexed holds `root`, and
    /// none below it answers.
    fn scored(
        &self,
        key: &str,
        value: &str,
        root: &Path,
        limit: usize,
        cancel: &CancelToken,
    ) -> Option<Vec<(PathBuf, f32)>> {
        if key != MEANING {
            return None;
        }
        let Some(in_use) = self.state.in_use() else {
            return self.nothing_ranked(root);
        };
        let mut model: Option<Arc<dyn Embed>> = None;
        let mut query: Option<Option<Vec<f32>>> = None;
        let mut said = false;
        let mut found: Vec<(PathBuf, f32)> = Vec::new();
        for index_root in self.roots_meeting(root) {
            if cancel.is_cancelled() {
                return None;
            }
            let Some(shared) = in_use.indexes.existing(&index_root) else {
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
                        self.state.failed(&in_use, &error);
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
                    in_use.indexes.unmark(&index_root);
                    drop(index);
                    if error.is::<Unread>() {
                        self.state.failed(&in_use, &error);
                        return self.nothing_ranked(root);
                    }
                    continue;
                }
            }
            // The query's vector, made once.
            if query.is_none() {
                query = Some(match embed.embed(value) {
                    Ok(Some(made)) if made.iter().all(|x| x.is_finite()) => Some(made),
                    Ok(_) => None,
                    Err(error) if error.is::<Unread>() => {
                        self.state.failed(&in_use, &error);
                        return self.nothing_ranked(root);
                    }
                    Err(error) => {
                        tracing::debug!(error = %format!("{error:#}"), "no vector made of a search by meaning");
                        None
                    }
                });
            }
            // Nothing in it the model knows: nothing is near it.
            let Some(Some(query)) = &query else {
                said = true;
                break;
            };
            let below = root.strip_prefix(&index_root).unwrap_or(Path::new(""));
            let mut answer = shared.read().search_below(query, limit, below, cancel);
            if answer.is_err() && !cancel.is_cancelled() {
                // A segment merged away by another Skwir: its list read
                // again, and asked once more.
                shared.write().reopen_if_changed();
                answer = shared.read().search_below(query, limit, below, cancel);
            }
            if cancel.is_cancelled() {
                return None;
            }
            match answer {
                Ok(hits) if !shared.read().is_damaged() => {
                    said = true;
                    found.extend(
                        hits.into_iter()
                            .map(|(rel, score)| (index_root.join(rel), score)),
                    );
                }
                answer => {
                    // A segment lost or found damaged as it was read: no
                    // answer of it, and unmarked under its lock, so that no
                    // search rests on what it no longer holds and the next
                    // run builds it again.
                    if let Err(error) = answer {
                        tracing::debug!(error = %format!("{error:#}"), root = %index_root.display(), "an index of meaning not searched: to be built again");
                    }
                    let _held = shared.write();
                    in_use.indexes.unmark(&index_root);
                }
            }
        }
        if !said {
            return self.nothing_ranked(root);
        }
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
}

#[cfg(test)]
mod tests;
