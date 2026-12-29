//! The thumbnail service.
//!
//! Providers (registered by the platform crate and plugins) produce decoded
//! RGBA images for an entry: a cache reader, an image decoder, external
//! thumbnailers, and so on. The service tries them in the order of their
//! [`Stage`] on a worker, most-recently-requested first, drops requests the
//! viewport scrolled away from, keeps a byte-budgeted LRU of results, and
//! wakes the UI when one lands. Toolkit-specific GPU upload is the UI's job.
//!
//! A result is about one version of a file: it is keyed by the entry, the
//! size and the modification time the request carries, so an edited file,
//! or one that was still being written when it was first asked for, is a
//! new request rather than the old picture or the old failure.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::SystemTime;

use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};

use crate::cancel::CancelToken;
use crate::entry::FileId;
use crate::location::Waker;
use crate::lru::ByteLru;
use crate::op::EntryRef;
use crate::scheduler::{Lane, Priority, Scheduler};

/// A decoded RGBA8 image, straight rows, no padding.
#[derive(Clone, Debug)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<[u8]>,
}

impl Image {
    pub fn bytes(&self) -> usize {
        self.rgba.len()
    }

    /// Whether its pixels are as many as its size says, four bytes each,
    /// and there are some: what a window can draw.
    pub fn is_whole(&self) -> bool {
        let pixels = u64::from(self.width) * u64::from(self.height);
        pixels > 0 && u64::try_from(self.rgba.len()).is_ok_and(|len| len == pixels * 4)
    }
}

/// Thumbnail sizes, matching the freedesktop spec's directories.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ThumbSize {
    /// Up to 128 px.
    Normal,
    /// Up to 256 px.
    Large,
}

impl ThumbSize {
    pub fn pixels(self) -> u32 {
        match self {
            ThumbSize::Normal => 128,
            ThumbSize::Large => 256,
        }
    }
}

/// Everything a provider needs to find or make a thumbnail.
#[derive(Clone, Debug)]
pub struct ThumbRequest {
    pub entry: EntryRef,
    /// MIME type if known (`image/png`), so providers can skip cheaply.
    pub mime: Option<Arc<str>>,
    /// Modification time, for cache freshness.
    pub mtime: Option<SystemTime>,
    pub size: ThumbSize,
}

/// Where a provider stands in the order they are tried. Providers of one
/// stage keep their registration order; stages do not depend on which plugin
/// registered first, or re-registered after a settings change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Reads what exists (the desktop's cache) and stores what later
    /// providers make (`ThumbnailProvider::store`). Asked of every file:
    /// another application may have left a picture of a type none here
    /// makes (`Thumbnails::only_in_cache`).
    Cache,
    /// Makes a thumbnail: in-process decoders, the desktop's thumbnailers.
    Generate,
    /// Makes one only for what nothing the desktop installed could: our own
    /// renderers, so an installed thumbnailer keeps the look other
    /// applications share.
    Fallback,
    /// A converter of many formats (`ImageMagick`, ADR-031), asked only when
    /// nothing made for the format itself could.
    LastResort,
}

/// A thumbnail source. Tried by [`Stage`], then in registration order.
pub trait ThumbnailProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn stage(&self) -> Stage {
        Stage::Generate
    }
    /// Cheap pre-check so the queue is not filled with hopeless work.
    fn accepts(&self, req: &ThumbRequest) -> bool;
    /// Find or make the thumbnail. `Ok(None)` means "not from me, try the next".
    fn thumbnail(&self, req: &ThumbRequest, cancel: &CancelToken) -> anyhow::Result<Option<Image>>;
    /// Persist a thumbnail another provider produced (cache writers),
    /// called on the worker once it is shown: a cache's file appears a
    /// moment after its thumbnail is `Ready`.
    fn store(&self, _req: &ThumbRequest, _image: &Image) {}
    /// Whether it remembers that no provider could make a thumbnail of
    /// `req`'s file as it is now, with the tools there are now (a cache's
    /// failures, the desktop's `fail/` folder): none is tried again.
    fn failed_before(&self, _req: &ThumbRequest) -> bool {
        false
    }
    /// Remember that no provider could make one of `req`'s file as it is.
    fn store_failure(&self, _req: &ThumbRequest) {}
}

/// What a provider answers, as its error, when it cannot make the
/// thumbnail now without keeping a worker waiting: a program it runs only
/// so many at once (`ImageMagick`), all running. The request is set
/// aside, the worker goes on with others, and it is taken again, from
/// that provider on, once `Busy` says it can run.
pub struct Busy {
    when_free: Mutex<Option<WhenFree>>,
}

/// Given what to call once the provider can run.
type WhenFree = Box<dyn FnOnce(Box<dyn FnOnce() + Send>) + Send>;

impl Busy {
    /// `when_free` is handed what to call once the provider can run: at
    /// once if it can already.
    pub fn new(when_free: impl FnOnce(Box<dyn FnOnce() + Send>) + Send + 'static) -> Self {
        Busy {
            when_free: Mutex::new(Some(Box::new(when_free))),
        }
    }

    fn when_free(&self, then: Box<dyn FnOnce() + Send>) {
        match self.when_free.lock().take() {
            Some(when_free) => when_free(then),
            None => then(),
        }
    }
}

impl std::fmt::Debug for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Busy")
    }
}

impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("waiting for a turn")
    }
}

impl std::error::Error for Busy {}

/// What the providers made of a request, asked one after the other
/// ([`Ran::of`]).
struct Ran {
    /// The picture, and the provider that drew it.
    produced: Option<(usize, Image)>,
    /// The provider that was busy, which the request waits for.
    busy: Option<(usize, Busy)>,
    /// Whether anything that makes thumbnails tried: a file only a cache
    /// takes (a text file) failed nothing worth remembering.
    tried: bool,
}

impl Ran {
    /// `providers` asked for `req` one after the other from the one at
    /// `from` (`tried` already by those before), until one draws it whole,
    /// one is busy or `cancel` stops them; none where the file is
    /// remembered as one nothing could draw (`failed_before`). What a
    /// worker of the service runs (`Thumbnails::work_one`), and a caller
    /// on its own thread (`Thumbnails::made_now`).
    fn of(
        providers: &[Arc<dyn ThumbnailProvider>],
        req: &ThumbRequest,
        cancel: &CancelToken,
        from: usize,
        tried: bool,
        failed_before: bool,
    ) -> Ran {
        let mut ran = Ran {
            produced: None,
            busy: None,
            tried,
        };
        for (i, p) in providers.iter().enumerate().skip(from) {
            if cancel.is_cancelled() || failed_before {
                break;
            }
            if !p.accepts(req) {
                continue;
            }
            match p.thumbnail(req, cancel) {
                Ok(Some(img)) if img.is_whole() => {
                    ran.produced = Some((i, img));
                    break;
                }
                Ok(Some(img)) => {
                    // No picture can be drawn of it: the next one tries.
                    tracing::debug!(
                        provider = p.id(),
                        width = img.width,
                        height = img.height,
                        bytes = img.bytes(),
                        "a thumbnail of the wrong size"
                    );
                }
                Ok(None) => {}
                Err(e) => match e.downcast::<Busy>() {
                    Ok(b) => {
                        ran.busy = Some((i, b));
                        break;
                    }
                    Err(e) => {
                        tracing::debug!(provider = p.id(), path = %req.entry.path.display(), "thumbnail failed: {e:#}");
                    }
                },
            }
            ran.tried |= p.stage() != Stage::Cache;
        }
        ran
    }
}

/// What the UI gets back synchronously.
#[derive(Clone, Debug)]
pub enum ThumbState {
    Ready(Arc<Image>),
    /// Queued or in progress; the waker fires when it lands.
    Pending,
    /// No provider could produce one.
    Unavailable,
}

/// A picture: of a file, as the type it was made for (its MIME type,
/// hashed: two names of one file may say two types, `x.jpg` and its hard
/// link `x.bin`, ADR-049), at one size, as of one modification time.
pub type Key = (FileId, u64, ThumbSize, Option<SystemTime>);

/// The picture of `file` of the MIME type `typed`, at `size`, as of
/// `mtime`: what a request asks for ([`ThumbRequest::key`]), and what a
/// window that keeps pictures keeps them by.
pub fn key(file: FileId, typed: Option<&str>, size: ThumbSize, mtime: Option<SystemTime>) -> Key {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    typed.hash(&mut h);
    (file, h.finish(), size, mtime)
}

impl ThumbRequest {
    /// The picture this asks for ([`key`]).
    pub fn key(&self) -> Key {
        key(self.entry.id, self.mime.as_deref(), self.size, self.mtime)
    }
}

/// A thumbnail worker unwinding: counted out of its lane.
struct Leaving<'a> {
    this: &'a Arc<Thumbnails>,
    lane: Lane,
}

impl Drop for Leaving<'_> {
    fn drop(&mut self) {
        self.this.worker_ended(self.lane);
    }
}

/// A request whose providers unwound: no longer in flight, and unavailable
/// (nothing draws it) until the next ask after a change of providers.
struct Unwound<'a> {
    this: &'a Arc<Thumbnails>,
    key: Key,
}

impl Drop for Unwound<'_> {
    fn drop(&mut self) {
        let mut s = self.this.state.lock();
        s.in_flight.remove(&self.key);
        s.mark_unavailable(self.key);
    }
}

/// A picture the caches were keeping (`State::keeping`), kept or
/// unwound: no longer served from there.
struct Kept<'a> {
    this: &'a Arc<Thumbnails>,
    key: Key,
}

impl Drop for Kept<'_> {
    fn drop(&mut self) {
        self.this.state.lock().keeping.remove(&self.key);
    }
}

/// What waits for a worker: how much it is wanted is its [`Flight`]'s,
/// which a frame asking again updates in place.
struct Queued {
    key: Key,
    req: ThumbRequest,
    seq: u64,
    /// Where its file is read: a remote's lane, or the shared one
    /// (ADR-077). A worker takes requests of its own lane only.
    lane: Lane,
    /// Whether its lane is told: one memory could not tell (a file a link
    /// leads to where a stat's device does not say its remote) waits in
    /// the shared lane, whose worker names it before reading it, and moves
    /// it to its remote's lane where one holds it (`fs::reach::Reads`).
    named: bool,
    /// Where it goes on from once set aside ([`Busy`]): the provider that
    /// was busy, and whether one that makes thumbnails tried before it.
    /// What ran before is not asked again.
    resume: Option<Resume>,
}

/// A request asked for and not answered yet, queued, set aside or
/// running.
struct Flight {
    /// Everyone who asked it (a window, `Asker`), each with the frame of
    /// its own it last asked it in, woken when it lands
    /// (`Thumbnails::wake_for`). Older than a few of an asker's frames, that
    /// asker's viewport has moved on; once every asker's has, it is dropped
    /// before it runs, or stopped while it runs (`Flight::stale`).
    askers: Vec<(Asker, u64)>,
    /// The best priority it was asked with.
    priority: Priority,
    cancel: CancelToken,
    /// A provider that makes thumbnails takes it: else only a cache is
    /// looked in (`Thumbnails::only_in_cache`).
    made: bool,
    /// The file it reads, for what lets go of a volume
    /// (`Thumbnails::cancel_under`).
    path: std::path::PathBuf,
}

impl Flight {
    /// `asker` asks it, in its frame `frame`.
    fn asked_by(&mut self, asker: Asker, frame: u64) {
        match self.askers.iter_mut().find(|(who, _)| *who == asker) {
            Some((_, at)) => *at = frame,
            None => self.askers.push((asker, frame)),
        }
    }

    /// Whether `asker` is among those who asked it.
    fn asked_of(&self, asker: Asker) -> bool {
        self.askers.iter().any(|(who, _)| *who == asker)
    }

    /// Whether no one asking it wants it any more: every asker's frames
    /// went on past it, or none is left. An asker that drew nothing since
    /// still waits for it, and no other window's frames decide for it
    /// (ADR-122): so one dropped has no one waiting to be woken.
    fn stale(&self, frames: &HashMap<Asker, u64>) -> bool {
        self.askers.iter().all(|(who, at)| {
            frames.get(who).copied().unwrap_or(0).saturating_sub(*at) > STALE_FRAMES
        })
    }

    /// Who to wake once it lands.
    fn askers(&self) -> Vec<Asker> {
        self.askers.iter().map(|(asker, _)| *asker).collect()
    }
}

#[derive(Clone, Copy)]
struct Resume {
    provider: usize,
    /// The providers' version it was set aside under: another set starts
    /// over.
    providers: u64,
    tried: bool,
}

struct State {
    lru: ByteLru<Key, Arc<Image>>,
    unavailable: HashSet<Key>,
    /// Pending requests; workers take the best priority, most recent first.
    queue: Vec<Queued>,
    /// Requests set aside while their provider is busy ([`Busy`]), queued
    /// again once it can run.
    parked: Vec<Queued>,
    /// Every request asked for and not answered, by key: a frame asking
    /// again finds it here, never by a walk of the queues.
    in_flight: HashMap<Key, Flight>,
    /// What landed and is being written by the caches tried before the
    /// provider that drew it, which keep it once its askers have it
    /// (`Thumbnails::work_one`): served to whoever asks meanwhile (a
    /// second window, after the first took it out of the LRU; the
    /// preview's cover), who would otherwise miss a cache not written yet
    /// and have it drawn again. One a worker at most, the pixels the
    /// askers hold.
    keeping: HashMap<Key, Arc<Image>>,
    /// Bumped when the providers change: a request that ran against an
    /// older set does not record the file as unavailable.
    providers: u64,
    /// Each asker's frames drawn (`Thumbnails::tick_for`): a window that
    /// draws never makes another's requests stale, nor one that does not.
    frames: HashMap<Asker, u64>,
    seq: u64,
    decoded: u64,
    skipped: u64,
    /// Workers taking requests now (`RUNNING_AT_MOST`).
    running: usize,
    /// Workers taking a remote's requests, by lane: one each, which
    /// leaves the lane's other turn to its listing and previews.
    remote: std::collections::HashMap<Lane, usize>,
    /// The memory the thumbnails shown may take, as set: what the UI
    /// keeps of what it draws. This keeps a quarter of it, what was made
    /// and not taken yet.
    budget: usize,
}

impl State {
    /// Remember that `key` has no picture, forgetting all of them first
    /// once `UNAVAILABLE_KEPT` are: a grid browsed through a million files
    /// would otherwise keep one for each for the session. One forgotten is
    /// asked of the providers again, which say so from its name and type.
    fn mark_unavailable(&mut self, key: Key) {
        if self.unavailable.len() >= UNAVAILABLE_KEPT {
            self.unavailable.clear();
        }
        self.unavailable.insert(key);
    }
}

/// Frames a request may go unasked before it is dropped or cancelled.
const STALE_FRAMES: u64 = 3;

/// Who asks for thumbnails, each drawing frames of its own: a window
/// (ADR-122), or `Asker::ANY` for a caller that draws none of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Asker(pub u64);

impl Asker {
    /// The asker of `get`, `take` and `tick`.
    pub const ANY: Asker = Asker(0);
}

impl State {
    /// `asker`'s frames drawn so far.
    fn frame_of(&self, asker: Asker) -> u64 {
        self.frames.get(&asker).copied().unwrap_or(0)
    }

    /// The picture of `key` made and not asked for since: out of the LRU
    /// for a caller that keeps it (`take`), shared with it for another; or
    /// the one the caches are keeping now (`keeping`), shared whoever asks.
    fn ready(&mut self, key: &Key, take: bool) -> Option<Arc<Image>> {
        let ready = if take {
            self.lru.remove(key)
        } else {
            self.lru.get(key).cloned()
        };
        ready.or_else(|| self.keeping.get(key).cloned())
    }

    /// What `asker` is told of `key` without asking a provider: its
    /// picture, landed (`ready`); that it has none; or that it is on its
    /// way, `asker` joining its flight with `priority`. `None` if it is
    /// none of these. Both of `Thumbnails::ask`'s looks ask it, before and
    /// after the providers' `accepts`: what changed meanwhile is seen.
    fn known(
        &mut self,
        key: &Key,
        asker: Asker,
        priority: Priority,
        take: bool,
    ) -> Option<ThumbState> {
        if let Some(img) = self.ready(key, take) {
            return Some(ThumbState::Ready(img));
        }
        if self.unavailable.contains(key) {
            return Some(ThumbState::Unavailable);
        }
        self.join(key, asker, priority)
            .then_some(ThumbState::Pending)
    }

    /// `asker` asks for `key` in flight, with `priority`: woken when it
    /// lands. False if it is not in flight.
    fn join(&mut self, key: &Key, asker: Asker, priority: Priority) -> bool {
        let frame = self.frame_of(asker);
        let Some(flight) = self.in_flight.get_mut(key) else {
            return false;
        };
        flight.asked_by(asker, frame);
        flight.priority = flight.priority.min(priority);
        true
    }
}

/// How many files without a picture are remembered at most
/// (`State::mark_unavailable`).
const UNAVAILABLE_KEPT: usize = 65_536;

/// The service. One per app, shared with workers.
pub struct Thumbnails {
    /// Owner, stage and provider, sorted by stage.
    providers: RwLock<Vec<(Arc<str>, Stage, Arc<dyn ThumbnailProvider>)>>,
    state: Mutex<State>,
    scheduler: Scheduler,
    waker: Mutex<Option<Waker>>,
    /// What wakes each asker that said how (a window, ADR-122): a picture
    /// it asked for wakes it alone; one asked by another, or by anyone,
    /// wakes everyone (`waker`).
    asker_wakers: Mutex<HashMap<Asker, Waker>>,
    /// Stops every queued and running request when the owner goes away.
    lifetime: CancelToken,
    /// What a folder's picture is asked as ([`Thumbnails::folder_type`]).
    folder_type: RwLock<Arc<str>>,
}

/// A folder's type, what a request for its cover (ADR-177) is typed as,
/// followed by `;covers=` and the version of what covers are made of.
pub const FOLDER: &str = "inode/directory";

/// Whether `req` asks for a folder's picture, its cover (ADR-177): what
/// a provider of covers takes, and every other passes over.
pub fn is_folder(req: &ThumbRequest) -> bool {
    req.mime
        .as_deref()
        .is_some_and(|mime| mime.split(';').next() == Some(FOLDER))
}

impl Thumbnails {
    /// A service whose work lives as long as the returned value is used.
    pub fn new(scheduler: Scheduler) -> Arc<Self> {
        Self::with_lifetime(scheduler, CancelToken::new())
    }

    /// A service whose providers are cancelled when `lifetime` is (the app's).
    pub fn with_lifetime(scheduler: Scheduler, lifetime: CancelToken) -> Arc<Self> {
        Arc::new(Thumbnails {
            providers: RwLock::new(Vec::new()),
            state: Mutex::new(State {
                lru: ByteLru::new(16 << 20),
                unavailable: HashSet::new(),
                queue: Vec::new(),
                parked: Vec::new(),
                in_flight: HashMap::new(),
                keeping: HashMap::new(),
                providers: 0,
                frames: HashMap::new(),
                seq: 0,
                decoded: 0,
                skipped: 0,
                running: 0,
                remote: std::collections::HashMap::new(),
                budget: 64 << 20,
            }),
            scheduler,
            waker: Mutex::new(None),
            asker_wakers: Mutex::new(HashMap::new()),
            lifetime,
            folder_type: RwLock::new(Arc::from(format!("{FOLDER};covers=0"))),
        })
    }

    pub fn set_waker(&self, waker: Option<Waker>) {
        *self.waker.lock() = waker;
    }

    /// What wakes `asker` when a picture it asked for lands, or, `None`,
    /// the waker that wakes everyone.
    pub fn wake_asker_with(&self, asker: Asker, waker: Option<Waker>) {
        let mut wakers = self.asker_wakers.lock();
        match waker {
            Some(waker) => wakers.insert(asker, waker),
            None => wakers.remove(&asker),
        };
    }

    /// Bytes of decoded images the thumbnails shown may take, as the user
    /// set it (64 MiB by default). Whoever draws them keeps them
    /// (`budget`, [`Thumbnails::take`]); this keeps a quarter of it, of
    /// those made and not taken yet, so the same pixels are not held
    /// twice.
    pub fn set_budget(&self, bytes: usize) {
        let evicted = {
            let mut s = self.state.lock();
            s.budget = bytes;
            s.lru.set_budget(bytes / 4)
        };
        drop(evicted);
    }

    /// The memory thumbnails drawn may take, as set (`set_budget`).
    pub fn budget(&self) -> usize {
        self.state.lock().budget
    }

    pub fn register(&self, owner: &str, provider: Arc<dyn ThumbnailProvider>) {
        let stage = provider.stage();
        {
            let mut providers = self.providers.write();
            let at = providers.partition_point(|(_, s, _)| *s <= stage);
            providers.insert(at, (owner.into(), stage, provider));
        }
        self.providers_changed();
    }

    pub fn unregister_owner(&self, owner: &str) {
        self.providers.write().retain(|(o, _, _)| &**o != owner);
    }

    /// What a request for a folder's cover is typed as (ADR-177): its
    /// type, with the version of what covers are made of, so a cover made
    /// before that changed is kept by another key and never drawn again.
    pub fn folder_type(&self) -> Arc<str> {
        Arc::clone(&self.folder_type.read())
    }

    /// What covers are made of changed (their setting, the names of the
    /// files that stand for a folder): a cover is asked anew, and the
    /// window woken to ask. What was made before ages out of memory.
    pub fn covers_changed(&self) {
        {
            let mut folder_type = self.folder_type.write();
            let version = folder_type
                .rsplit_once('=')
                .and_then(|(_, version)| version.parse::<u64>().ok())
                .unwrap_or_default();
            *folder_type = Arc::from(format!("{FOLDER};covers={}", version + 1));
        }
        self.providers_changed();
    }

    /// A provider can now make what it could not (it found its tools, say):
    /// forget which files had no thumbnail, and wake the UI to ask again.
    pub fn providers_changed(&self) {
        {
            let mut s = self.state.lock();
            s.unavailable.clear();
            s.providers += 1;
        }
        self.wake();
    }

    /// Something a provider reads now exists for `id` (the preview converted
    /// it, say): forget that it had no thumbnail, and wake the UI to ask
    /// again if it had none.
    pub fn retry(&self, id: FileId) {
        let forgotten = {
            let mut s = self.state.lock();
            let before = s.unavailable.len();
            s.unavailable.retain(|(entry, ..)| *entry != id);
            s.unavailable.len() != before
        };
        if forgotten {
            self.wake();
        }
    }

    pub fn provider_ids(&self) -> Vec<&'static str> {
        self.providers
            .read()
            .iter()
            .map(|(_, _, p)| p.id())
            .collect()
    }

    /// Call once per rendered frame: requests not asked for in the last few
    /// frames are dropped before they run, and running ones are cancelled,
    /// since the viewport moved on.
    pub fn tick(&self) {
        self.tick_for(Asker::ANY);
    }

    /// Call once per frame `asker` draws: what it asked for and did not
    /// ask for again in its last few frames, and no one else still wants,
    /// is dropped before it runs, or cancelled while it runs, since the
    /// viewport moved on (`Flight::stale`). What another asker still wants
    /// is not.
    pub fn tick_for(&self, asker: Asker) {
        let mut s = self.state.lock();
        *s.frames.entry(asker).or_insert(0) += 1;
        let State {
            in_flight, frames, ..
        } = &*s;
        for flight in in_flight.values().filter(|f| f.asked_of(asker)) {
            if flight.stale(frames) {
                flight.cancel.cancel();
            }
        }
    }

    /// What is asked of files at or below `tree` is dropped before it runs,
    /// or cancelled while it runs: their volume is about to be let go of
    /// (`App::release`, ADR-149 amended). Asked again later, it is made.
    pub fn cancel_under(&self, tree: &std::path::Path) {
        let mut s = self.state.lock();
        let State {
            queue,
            parked,
            in_flight,
            skipped,
            ..
        } = &mut *s;
        let under: HashSet<Key> = in_flight
            .iter()
            .filter(|(_, flight)| flight.path.starts_with(tree))
            .map(|(key, flight)| {
                flight.cancel.cancel();
                *key
            })
            .collect();
        if under.is_empty() {
            return;
        }
        // Not running yet: dropped now, so one asked again where the
        // volume stays is queued anew rather than joining one no worker
        // will run, whose asker would wait for good. One running ends as
        // cancelled, and its askers ask again.
        for waiting in [queue, parked] {
            waiting.retain(|q| {
                let goes = under.contains(&q.key);
                if goes && in_flight.remove(&q.key).is_some() {
                    *skipped += 1;
                }
                !goes
            });
        }
    }

    /// `asker` draws no more (a window closed): it asks for nothing any
    /// more, what no one else asked for is cancelled, and its frames
    /// forgotten.
    pub fn forget_asker(&self, asker: Asker) {
        self.asker_wakers.lock().remove(&asker);
        let mut s = self.state.lock();
        s.frames.remove(&asker);
        for flight in s.in_flight.values_mut() {
            flight.askers.retain(|(who, _)| *who != asker);
            if flight.askers.is_empty() {
                flight.cancel.cancel();
            }
        }
    }

    /// Ask for a thumbnail. Returns immediately.
    pub fn get(self: &Arc<Self>, req: ThumbRequest, priority: Priority) -> ThumbState {
        self.ask(Asker::ANY, req, priority, false)
    }

    /// [`Thumbnails::get`] for `asker`, whose frames keep it asked.
    pub fn get_for(
        self: &Arc<Self>,
        asker: Asker,
        req: ThumbRequest,
        priority: Priority,
    ) -> ThumbState {
        self.ask(asker, req, priority, false)
    }

    /// [`Thumbnails::get`], for a caller that keeps the picture it is
    /// handed (the window's own cache of what it draws): once ready, it is
    /// taken out of these, not kept here beside the caller's copy, and
    /// made again if asked again.
    pub fn take(self: &Arc<Self>, req: ThumbRequest, priority: Priority) -> ThumbState {
        self.ask(Asker::ANY, req, priority, true)
    }

    /// [`Thumbnails::take`] for `asker`, whose frames keep it asked.
    pub fn take_for(
        self: &Arc<Self>,
        asker: Asker,
        req: ThumbRequest,
        priority: Priority,
    ) -> ThumbState {
        self.ask(asker, req, priority, true)
    }

    fn ask(
        self: &Arc<Self>,
        asker: Asker,
        req: ThumbRequest,
        priority: Priority,
        take: bool,
    ) -> ThumbState {
        let key = req.key();
        if let Some(known) = self.state.lock().known(&key, asker, priority, take) {
            return known;
        }
        // Plugin code runs outside the state lock. A cache may hold a
        // picture another application made of a type none here makes.
        let (accepted, made) = {
            let providers = self.providers.read();
            let takes = |cache: bool| {
                providers
                    .iter()
                    .any(|(_, stage, p)| (*stage == Stage::Cache) == cache && p.accepts(&req))
            };
            let made = takes(false);
            (made || takes(true), made)
        };
        let mut s = self.state.lock();
        if !accepted {
            s.mark_unavailable(key);
            return ThumbState::Unavailable;
        }
        // Another caller queued it, it landed, or it was found to have no
        // picture, while we asked.
        if let Some(known) = s.known(&key, asker, priority, take) {
            return known;
        }
        let frame = s.frame_of(asker);
        s.in_flight.insert(
            key,
            Flight {
                askers: vec![(asker, frame)],
                priority,
                cancel: self.lifetime.child(),
                made,
                path: req.entry.path.clone(),
            },
        );
        s.seq += 1;
        let seq = s.seq;
        // Told from memory where it can be; else named by a worker
        // (`Queued::named`), never on the window's thread.
        let known = crate::fs::reach::lane_known(&req.entry.path, Some(req.entry.id));
        let lane = known.unwrap_or(Lane::SHARED);
        s.queue.push(Queued {
            key,
            req,
            seq,
            lane,
            named: known.is_some(),
            resume: None,
        });
        drop(s);
        self.spawn_worker(priority, lane);
        ThumbState::Pending
    }

    /// Whether a provider that makes thumbnails takes `req`: else only a
    /// cache could hold a picture of it, one another application left.
    /// Plugin code, by the request's name and type: asked of a file not
    /// stat-ed yet, whose picture is asked for once it is.
    pub fn makes(&self, req: &ThumbRequest) -> bool {
        self.providers
            .read()
            .iter()
            .any(|(_, stage, p)| *stage != Stage::Cache && p.accepts(req))
    }

    /// Whether the pending request for `entry`'s picture at `size`, as of
    /// `mtime`, is only a look in a cache: no provider that makes thumbnails
    /// takes the file, so a picture comes only if another application left
    /// one there, seldom. A window draws such a file as one without a
    /// picture meanwhile, not as one whose picture is on its way, and shows
    /// the picture if one is found. A look in a cache misses in
    /// microseconds: one that ended since it was asked, finding nothing,
    /// is said so too, or the window would draw a picture on its way for
    /// a frame.
    pub fn only_in_cache(&self, key: Key) -> bool {
        let s = self.state.lock();
        match s.in_flight.get(&key) {
            Some(flight) => !flight.made,
            None => s.unavailable.contains(&key),
        }
    }

    /// `req`'s picture where one is kept already, made by no one: what
    /// the service holds, else what a cache provider ([`Stage::Cache`])
    /// finds. For a stand-in shown while something else is made (a
    /// preview's first picture), so what asks names no cache: the
    /// desktop's on Linux, Skwir's own elsewhere, none while the plugin
    /// that keeps it is off. Read on the caller's thread: a worker's.
    pub fn cached(&self, req: &ThumbRequest, cancel: &CancelToken) -> Option<Arc<Image>> {
        if let Some(img) = self.state.lock().ready(&req.key(), false) {
            return Some(img);
        }
        let caches: Vec<Arc<dyn ThumbnailProvider>> = self
            .providers
            .read()
            .iter()
            .filter(|(_, stage, p)| *stage == Stage::Cache && p.accepts(req))
            .map(|(_, _, p)| Arc::clone(p))
            .collect();
        caches.iter().find_map(|cache| {
            if cancel.is_cancelled() {
                return None;
            }
            cache.thumbnail(req, cancel).ok().flatten().map(Arc::new)
        })
    }

    /// (decoded, skipped as stale, cached bytes)
    pub fn stats(&self) -> (u64, u64, usize) {
        let s = self.state.lock();
        (s.decoded, s.skipped, s.lru.bytes())
    }

    /// One more worker taking requests, unless as many run as may: a
    /// thumbnailer can hold one for seconds (a video, a document), and a
    /// grid of them must leave some to list folders and read previews.
    fn spawn_worker(self: &Arc<Self>, priority: Priority, lane: Lane) {
        {
            let mut s = self.state.lock();
            if lane.is_shared() {
                if s.running >= self.running_at_most() {
                    return;
                }
                s.running += 1;
            } else {
                let running = s.remote.entry(lane).or_default();
                if *running >= 1 {
                    return;
                }
                *running += 1;
            }
        }
        let this = Arc::clone(self);
        self.scheduler
            .spawn_in(lane, priority, "thumb", self.lifetime.child(), move || {
                // Ended by a panic, the worker is counted out all the same:
                // its lane would otherwise never get another.
                let leaving = Leaving { this: &this, lane };
                // Every request of its lane queued meanwhile, one after the
                // other, the folders of those to name named once a run.
                let met = crate::fs::reach::Met::default();
                while this.work_one(lane, &met) {}
                std::mem::forget(leaving);
            });
    }

    /// A worker of `lane` ends: another may start for it.
    fn worker_ended(&self, lane: Lane) {
        Self::count_out(&mut self.state.lock(), lane);
    }

    /// A worker of `lane` counted out of `s`.
    fn count_out(s: &mut State, lane: Lane) {
        if lane.is_shared() {
            s.running = s.running.saturating_sub(1);
        } else if let Some(running) = s.remote.get_mut(&lane) {
            *running = running.saturating_sub(1);
            if *running == 0 {
                s.remote.remove(&lane);
            }
        }
    }

    /// Workers taking requests at most: all but one, at least one.
    fn running_at_most(&self) -> usize {
        self.scheduler.workers().saturating_sub(1).max(1)
    }

    /// Queue again what was set aside for a busy provider, which can run
    /// now, and have workers take it.
    fn unpark(self: &Arc<Self>) {
        let priorities: Vec<(Priority, Lane)> = {
            let mut s = self.state.lock();
            let parked = std::mem::take(&mut s.parked);
            let priorities = parked
                .iter()
                .filter_map(|q| s.in_flight.get(&q.key).map(|f| (f.priority, q.lane)))
                .collect();
            s.queue.extend(parked);
            priorities
        };
        for (priority, lane) in priorities {
            self.spawn_worker(priority, lane);
        }
    }

    /// Take the best live request (visible first, most recent first) and run
    /// the providers on it. False once nothing is queued: the worker stops
    /// taking requests.
    fn work_one(self: &Arc<Self>, lane: Lane, met: &crate::fs::reach::Met) -> bool {
        let (key, req, cancel, generation, seq, resume) = {
            let mut s = self.state.lock();
            // The requests no frame asked for lately, or cancelled, go in
            // one pass: dropped one at a time, each after a look for the
            // best, a fast scroll's hundreds were quadratic under the lock.
            let State {
                queue,
                in_flight,
                skipped,
                frames,
                ..
            } = &mut *s;
            queue.retain(|q| {
                let live = in_flight
                    .get(&q.key)
                    .is_some_and(|f| !f.stale(frames) && !f.cancel.is_cancelled());
                if !live {
                    in_flight.remove(&q.key);
                    *skipped += 1;
                }
                live
            });
            // Every request left in the queue is in flight: the pass above
            // dropped the others.
            let best = queue
                .iter()
                .enumerate()
                .filter(|(_, q)| q.lane == lane)
                .min_by_key(|(_, q)| (in_flight[&q.key].priority, std::cmp::Reverse(q.seq)))
                .map(|(i, _)| i);
            // Counted out under the lock that found nothing: a request
            // queued once it is let go of starts a worker of its own
            // (`spawn_worker`), where a remote's lane has one at most.
            let Some(i) = best else {
                Self::count_out(&mut s, lane);
                return false;
            };
            let q = s.queue.swap_remove(i);
            let Some(cancel) = s.in_flight.get(&q.key).map(|f| f.cancel.clone()) else {
                return true;
            };
            if !q.named {
                // Named off the lock, then queued again in its lane.
                drop(s);
                let named =
                    crate::fs::reach::lane_named(&q.req.entry.path, Some(q.req.entry.id), met);
                if named.is_shared() {
                    let mut s = self.state.lock();
                    s.queue.push(Queued { named: true, ..q });
                    return true;
                }
                let priority = {
                    let mut s = self.state.lock();
                    let priority = s.in_flight.get(&q.key).map(|f| f.priority);
                    s.queue.push(Queued {
                        lane: named,
                        named: true,
                        ..q
                    });
                    priority
                };
                if let Some(priority) = priority {
                    self.spawn_worker(priority, named);
                }
                return true;
            }
            let resume = q.resume.filter(|r| r.providers == s.providers);
            (q.key, q.req, cancel, s.providers, q.seq, resume)
        };
        if !lane.is_shared() {
            // One job makes a remote's thumbnails one after the other: each
            // begun says its server answers (`Scheduler::stalled`).
            crate::scheduler::progress();
        }
        // A provider that panics (a decoder's bug): the request ends as one
        // nothing draws, rather than pending for the session.
        let unwound = Unwound { this: self, key };
        let providers: Vec<Arc<dyn ThumbnailProvider>> = self
            .providers
            .read()
            .iter()
            .map(|(_, _, p)| Arc::clone(p))
            .collect();
        // Remembered as one nothing could draw, as it is and with the tools
        // there are: no provider is run again for it.
        let failed_before = resume.is_none() && providers.iter().any(|p| p.failed_before(&req));
        let Ran {
            produced,
            busy,
            tried,
        } = Ran::of(
            &providers,
            &req,
            &cancel,
            resume.map_or(0, |r| r.provider),
            resume.is_some_and(|r| r.tried),
            failed_before,
        );
        // The providers ran without unwinding.
        std::mem::forget(unwound);
        let cancelled = cancel.is_cancelled();
        if let Some((provider, busy)) = busy
            && !cancelled
        {
            self.state.lock().parked.push(Queued {
                key,
                req,
                seq,
                lane,
                named: true,
                resume: Some(Resume {
                    provider,
                    providers: generation,
                    tried,
                }),
            });
            let this = Arc::downgrade(self);
            busy.when_free(Box::new(move || {
                if let Some(this) = this.upgrade() {
                    this.unpark();
                }
            }));
            return true;
        }
        let produced = produced.map(|(i, img)| (i, Arc::new(img)));
        // The caches tried before the provider that drew it, which keep it
        // once its askers have it.
        let stored = produced
            .as_ref()
            .filter(|(i, _)| *i > 0 && !cancelled)
            .map(|(i, img)| (&providers[..*i], img));
        let mut askers = Vec::new();
        let evicted = {
            let mut s = self.state.lock();
            if let Some(flight) = s.in_flight.remove(&key) {
                askers = flight.askers();
            }
            match &produced {
                Some((_, img)) => {
                    s.decoded += 1;
                    if stored.is_some() {
                        s.keeping.insert(key, Arc::clone(img));
                    }
                    s.lru.insert(key, Arc::clone(img), img.bytes())
                }
                // A cancelled request says nothing about the file: the next
                // ask queues it again.
                None if cancelled => {
                    s.skipped += 1;
                    Vec::new()
                }
                // Providers changed while it ran: the next ask tries the
                // new set.
                None if s.providers != generation => Vec::new(),
                None => {
                    s.mark_unavailable(key);
                    if tried {
                        drop(s);
                        for p in &providers {
                            p.store_failure(&req);
                        }
                    }
                    Vec::new()
                }
            }
        };
        drop(evicted);
        // Whoever asks until it is kept is served it (`State::keeping`),
        // let go of once it is, a waker or a cache unwinding included.
        let kept = stored.is_some().then(|| Kept { this: self, key });
        self.wake_for(&askers);
        // Shown, then kept: the caches keep it once the window has it, so
        // what is written for the next look (a PNG other applications read
        // too) never holds the picture back.
        if let Some((caches, img)) = stored {
            for p in caches {
                p.store(&req, img);
            }
        }
        drop(kept);
        true
    }

    /// `req`'s thumbnail made on the caller's thread, which waits for it:
    /// for a caller that works on a worker of its own and draws nothing (a
    /// field read from a picture's thumbnail, ADR-091), in its own lane (a
    /// remote's, where the service's one worker would wait behind it). The
    /// providers run as a worker runs them ([`Ran::of`]), a busy one waited
    /// for; a picture made is kept by the caches tried before the provider
    /// that drew it, a file without one remembered so, as a worker does.
    /// What the service holds is answered from it, and what is made is
    /// not kept in memory: what the windows were made and have not taken
    /// stays. `Ok(None)` for a file no provider draws.
    ///
    /// # Errors
    /// When `cancel` or the service's lifetime stops it: nothing is
    /// remembered of the file. When a provider panics (a decoder's bug):
    /// the request ends as one nothing draws, as on a worker (`Unwound`),
    /// never an unwind through its caller, which says the file unread.
    pub fn made_now(
        &self,
        req: &ThumbRequest,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Arc<Image>>> {
        let key = req.key();
        let generation = {
            let mut s = self.state.lock();
            if let Some(img) = s.ready(&key, false) {
                return Ok(Some(img));
            }
            if s.unavailable.contains(&key) {
                return Ok(None);
            }
            s.providers
        };
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.make_now(req, key, generation, cancel)
        }))
        .unwrap_or_else(|_| {
            self.state.lock().mark_unavailable(key);
            tracing::error!(path = %req.entry.path.display(), "a thumbnail provider panicked");
            Err(anyhow::anyhow!("a thumbnail provider failed"))
        })
    }

    /// [`Thumbnails::made_now`] once what the service holds was asked:
    /// the providers run, `generation` the set they were asked as.
    fn make_now(
        &self,
        req: &ThumbRequest,
        key: Key,
        generation: u64,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Arc<Image>>> {
        let cancel = cancel.linked(&self.lifetime);
        let providers: Vec<Arc<dyn ThumbnailProvider>> = self
            .providers
            .read()
            .iter()
            .map(|(_, _, p)| Arc::clone(p))
            .collect();
        if crate::scheduler::running_lane().is_some_and(|lane| !lane.is_shared()) {
            // Each begun says its server answers (`Scheduler::stalled`).
            crate::scheduler::progress();
        }
        let mut ran = Ran::of(
            &providers,
            req,
            &cancel,
            0,
            false,
            providers.iter().any(|p| p.failed_before(req)),
        );
        // A busy provider is waited for, and asked again from it on.
        while let Some((from, busy)) = ran.busy.take() {
            let (free, freed) = std::sync::mpsc::channel();
            let stopped = free.clone();
            let _stopped = cancel.on_cancel(move || {
                let _ = stopped.send(());
            });
            busy.when_free(Box::new(move || {
                let _ = free.send(());
            }));
            let _ = freed.recv();
            anyhow::ensure!(!cancel.is_cancelled(), "cancelled");
            ran = Ran::of(&providers, req, &cancel, from, ran.tried, false);
        }
        anyhow::ensure!(!cancel.is_cancelled(), "cancelled");
        if let Some((drew, img)) = ran.produced {
            let img = Arc::new(img);
            self.state.lock().decoded += 1;
            for p in &providers[..drew] {
                p.store(req, &img);
            }
            return Ok(Some(img));
        }
        let mut s = self.state.lock();
        // Providers changed while it ran: the next ask tries the new set.
        if s.providers == generation {
            s.mark_unavailable(key);
            drop(s);
            if ran.tried {
                for p in &providers {
                    p.store_failure(req);
                }
            }
        }
        Ok(None)
    }

    /// Called with no lock held, as the executor's (a waker may call back).
    fn wake(&self) {
        let waker = self.waker.lock().clone();
        if let Some(w) = waker {
            w();
        }
    }

    /// Wake those who asked for a picture that landed: each by its own
    /// waker, everyone when one has none.
    fn wake_for(&self, askers: &[Asker]) {
        let own: Option<Vec<Waker>> = {
            let wakers = self.asker_wakers.lock();
            askers
                .iter()
                .map(|asker| wakers.get(asker).cloned())
                .collect()
        };
        match own {
            Some(own) if !own.is_empty() => own.iter().for_each(|wake| wake()),
            _ => self.wake(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two names of one file that say two types are two pictures; two
    /// that say one are one (ADR-049).
    #[test]
    fn a_picture_is_of_a_file_as_a_type() {
        let file = FileId::new(1, 1);
        let as_type = |mime| key(file, Some(mime), ThumbSize::Normal, None);
        assert_eq!(as_type("image/jpeg"), as_type("image/jpeg"));
        assert_ne!(as_type("image/jpeg"), as_type("application/octet-stream"));
    }
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    struct Fake {
        id: &'static str,
        stage: Stage,
        calls: AtomicUsize,
        produce: AtomicBool,
        stored: AtomicUsize,
        /// Failures it was told to remember (a cache only).
        failures: AtomicUsize,
        /// Called while it runs, before it answers.
        during: Mutex<Option<Box<dyn FnOnce() + Send>>>,
        /// Called while it keeps a picture, before it is kept.
        storing: Mutex<Option<Box<dyn FnOnce() + Send>>>,
        /// Called while it is asked whether it takes a request, before it
        /// answers.
        accepting: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    }

    impl Fake {
        fn new(id: &'static str, stage: Stage, produce: bool) -> Arc<Self> {
            Arc::new(Fake {
                id,
                stage,
                calls: AtomicUsize::new(0),
                produce: AtomicBool::new(produce),
                stored: AtomicUsize::new(0),
                failures: AtomicUsize::new(0),
                during: Mutex::new(None),
                storing: Mutex::new(None),
                accepting: Mutex::new(None),
            })
        }
    }

    /// A provider that tells when a worker runs it (`Held::taken`) and then
    /// holds the request until let go (`Held::release`), ten seconds at
    /// most: a request running, which a stale frame cancels, where one still
    /// queued is dropped before it runs.
    fn holding() -> (Arc<Fake>, Held) {
        let slow = Fake::new("slow", Stage::Generate, true);
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let (taken, started) = std::sync::mpsc::channel::<()>();
        *slow.during.lock() = Some(Box::new(move || {
            let _ = taken.send(());
            let _ = wait.recv_timeout(Duration::from_secs(10));
        }));
        (slow, Held { release, started })
    }

    struct Held {
        release: std::sync::mpsc::Sender<()>,
        started: std::sync::mpsc::Receiver<()>,
    }

    impl Held {
        /// Wait until a worker runs the request: in flight until let go.
        fn taken(&self) {
            self.started
                .recv_timeout(Duration::from_secs(10))
                .expect("a worker takes the request");
        }

        fn release(&self) {
            self.release.send(()).ok();
        }
    }

    impl ThumbnailProvider for Fake {
        fn id(&self) -> &'static str {
            self.id
        }
        fn stage(&self) -> Stage {
            self.stage
        }
        fn accepts(&self, _: &ThumbRequest) -> bool {
            let accepting = self.accepting.lock().take();
            if let Some(accepting) = accepting {
                accepting();
            }
            true
        }
        fn thumbnail(&self, _: &ThumbRequest, _: &CancelToken) -> anyhow::Result<Option<Image>> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            let produce = self.produce.load(Ordering::Relaxed);
            if let Some(during) = self.during.lock().take() {
                during();
            }
            Ok(produce.then(|| Image {
                width: 2,
                height: 2,
                rgba: Arc::from(vec![0u8; 16]),
            }))
        }
        fn store(&self, _: &ThumbRequest, _: &Image) {
            if let Some(storing) = self.storing.lock().take() {
                storing();
            }
            self.stored.fetch_add(1, Ordering::Relaxed);
        }
        // A cache remembers failures, as the desktop's does.
        fn failed_before(&self, _: &ThumbRequest) -> bool {
            self.stage == Stage::Cache && self.failures.load(Ordering::Relaxed) > 0
        }
        fn store_failure(&self, _: &ThumbRequest) {
            if self.stage == Stage::Cache {
                self.failures.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    fn req(ino: u64) -> ThumbRequest {
        ThumbRequest {
            entry: EntryRef::new(FileId::new(1, ino), format!("/x/{ino}")),
            mime: None,
            mtime: None,
            size: ThumbSize::Normal,
        }
    }

    /// How many thumbnails `cache` was given to keep, once it was given
    /// one: the worker stores after the thumbnail is shown.
    fn kept(cache: &Fake) -> usize {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while cache.stored.load(Ordering::Relaxed) == 0 && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        cache.stored.load(Ordering::Relaxed)
    }

    /// What the thumbnail asked comes to, waited for until a deadline (a
    /// panicking provider's backtrace, under a full run's load, may take
    /// over a second), never a count of tries.
    fn wait_ready(t: &Arc<Thumbnails>, r: &ThumbRequest) -> ThumbState {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            match t.get(r.clone(), Priority::Visible) {
                ThumbState::Pending => std::thread::sleep(Duration::from_millis(2)),
                other => return other,
            }
        }
        panic!("thumbnail never resolved");
    }

    /// A picture asked of the caches alone is a cache's, or what the
    /// service holds: nothing is made for it, and nothing is found while
    /// no cache is registered (the plugin that keeps one off).
    #[test]
    fn a_picture_kept_already_is_asked_of_the_caches_alone() {
        let t = Thumbnails::new(Scheduler::new(1));
        let maker = Fake::new("maker", Stage::Generate, true);
        t.register("makes", maker.clone());
        assert!(t.cached(&req(1), &CancelToken::new()).is_none());
        let cache = Fake::new("cache", Stage::Cache, true);
        t.register("keeps", cache.clone());
        let kept = t.cached(&req(1), &CancelToken::new()).expect("the cache's");
        assert_eq!((kept.width, kept.height), (2, 2));
        assert_eq!(maker.calls.load(Ordering::Relaxed), 0, "nothing made");
        assert_eq!(cache.calls.load(Ordering::Relaxed), 1);
        let cancelled = CancelToken::new();
        cancelled.cancel();
        assert!(t.cached(&req(1), &cancelled).is_none());
        // Held by the service: answered from it, the cache not asked.
        cache.produce.store(false, Ordering::Relaxed);
        assert!(matches!(wait_ready(&t, &req(2)), ThumbState::Ready(_)));
        let calls = cache.calls.load(Ordering::Relaxed);
        assert!(t.cached(&req(2), &CancelToken::new()).is_some());
        assert_eq!(cache.calls.load(Ordering::Relaxed), calls);
        assert_eq!(maker.calls.load(Ordering::Relaxed), 1);
    }

    /// A request another window starts while the providers are asked of a
    /// second (`accepts`, outside the lock) is joined by the second: drawn
    /// once, both woken.
    #[test]
    fn a_second_look_joins_a_flight_begun_meanwhile() {
        let t = Thumbnails::new(Scheduler::new(2));
        let slow = Fake::new("slow", Stage::Generate, true);
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let (taken, started) = std::sync::mpsc::channel::<()>();
        *slow.during.lock() = Some(Box::new(move || {
            let _ = taken.send(());
            let _ = wait.recv_timeout(Duration::from_secs(10));
        }));
        let service = Arc::downgrade(&t);
        *slow.accepting.lock() = Some(Box::new(move || {
            let t = service.upgrade().expect("the service");
            std::thread::spawn(move || t.get_for(Asker(1), req(1), Priority::Visible))
                .join()
                .unwrap();
            started
                .recv_timeout(Duration::from_secs(10))
                .expect("a worker takes the first window's request");
        }));
        t.register("core", slow.clone());
        assert!(matches!(
            t.get_for(Asker(2), req(1), Priority::Visible),
            ThumbState::Pending
        ));
        let askers = |t: &Thumbnails| {
            let s = t.state.lock();
            let flight = s.in_flight.get(&req(1).key()).expect("in flight");
            (flight.askers.len(), s.queue.len())
        };
        assert_eq!(askers(&t), (2, 0), "one flight, both its askers");
        release.send(()).unwrap();
        assert!(matches!(wait_ready(&t, &req(1)), ThumbState::Ready(_)));
        assert_eq!(slow.calls.load(Ordering::Relaxed), 1, "drawn once");
    }

    /// A file found to have no picture while the providers are asked of a
    /// second window is not queued again by that window.
    #[test]
    fn a_second_look_sees_a_file_found_meanwhile_to_have_no_picture() {
        let t = Thumbnails::new(Scheduler::new(2));
        let none = Fake::new("none", Stage::Generate, false);
        let service = Arc::downgrade(&t);
        *none.accepting.lock() = Some(Box::new(move || {
            let t = service.upgrade().expect("the service");
            let first = std::thread::spawn(move || wait_ready(&t, &req(1)));
            assert!(matches!(first.join().unwrap(), ThumbState::Unavailable));
        }));
        t.register("core", none.clone());
        assert!(matches!(
            t.get_for(Asker(2), req(1), Priority::Visible),
            ThumbState::Unavailable
        ));
        assert!(t.state.lock().in_flight.is_empty(), "not queued again");
        assert_eq!(none.calls.load(Ordering::Relaxed), 1, "tried once");
    }

    /// A volume about to be let go of (ADR-149, amended): what is asked of
    /// its files stops, running or queued, and what waited is dropped, so
    /// asked again it is made; another volume's goes on.
    #[test]
    fn what_is_asked_on_a_volume_let_go_of_stops() {
        let t = Thumbnails::new(Scheduler::new(1));
        let (slow, held) = holding();
        t.register("core", slow);
        let elsewhere = ThumbRequest {
            entry: EntryRef::new(FileId::new(2, 9), "/y/9"),
            ..req(9)
        };
        for r in [req(1), req(2), elsewhere.clone()] {
            assert!(matches!(t.get(r, Priority::Visible), ThumbState::Pending));
        }
        // One runs, the others wait behind it.
        held.taken();
        t.cancel_under(std::path::Path::new("/x"));
        let cancelled = |r: &ThumbRequest| {
            t.state
                .lock()
                .in_flight
                .get(&r.key())
                .map(|f| f.cancel.is_cancelled())
        };
        // The one running ends as cancelled; those waiting are dropped at
        // once (one worker: at least one of the two waited).
        let states = [cancelled(&req(1)), cancelled(&req(2))];
        assert!(
            states.iter().all(|s| matches!(s, None | Some(true))),
            "{states:?}"
        );
        let dropped = [req(1), req(2)]
            .into_iter()
            .find(|r| cancelled(r).is_none())
            .expect("one waited, dropped at once");
        assert_eq!(cancelled(&elsewhere), Some(false), "another volume's");
        // Asked again (the volume stayed): queued anew, never joining one
        // no worker will run.
        assert!(matches!(
            t.get(dropped.clone(), Priority::Visible),
            ThumbState::Pending
        ));
        assert_eq!(cancelled(&dropped), Some(false));
        for _ in 0..3 {
            held.release();
        }
    }

    /// A request goes stale by the frames of the window that asked it
    /// (ADR-122): another window drawing leaves it asked; its own window
    /// drawing on without it, or closing, stops it.
    #[test]
    fn a_window_drawing_never_makes_another_window_s_request_stale() {
        let t = Thumbnails::new(Scheduler::new(2));
        let (slow, held) = holding();
        t.register("core", slow);
        let (a, b) = (Asker(1), Asker(2));
        assert!(matches!(
            t.get_for(a, req(1), Priority::Visible),
            ThumbState::Pending
        ));
        // Running, so its own window's frames cancel it: still queued, they
        // would have dropped it before it ran.
        held.taken();
        let cancelled = |t: &Thumbnails, ino: u64| {
            t.state
                .lock()
                .in_flight
                .get(&req(ino).key())
                .map(|f| f.cancel.is_cancelled())
        };
        for _ in 0..10 {
            t.tick_for(b);
        }
        assert_eq!(cancelled(&t, 1), Some(false), "another window's frames");
        for _ in 0..=STALE_FRAMES {
            t.tick_for(a);
        }
        assert_eq!(cancelled(&t, 1), Some(true), "its own window moved on");
        held.release();

        // Asked again by the other window, which then closes.
        let (slow, held) = holding();
        let t = Thumbnails::new(Scheduler::new(2));
        t.register("core", slow);
        assert!(matches!(
            t.get_for(b, req(1), Priority::Visible),
            ThumbState::Pending
        ));
        held.taken();
        t.forget_asker(b);
        assert_eq!(cancelled(&t, 1), Some(true), "its window closed");
        held.release();
    }

    /// A picture two windows asked for stays asked while either wants it:
    /// the one that asked last moving on does not take it from the other
    /// (ADR-122), whose frames alone say when it has moved on too.
    #[test]
    fn a_picture_two_windows_asked_for_stays_until_both_moved_on() {
        let t = Thumbnails::new(Scheduler::new(2));
        let (slow, held) = holding();
        t.register("core", slow);
        let (a, b) = (Asker(1), Asker(2));
        // The worker takes the first and holds it; the second stays queued,
        // asked by both, the first asker last.
        let pending = |state: ThumbState| assert!(matches!(state, ThumbState::Pending));
        pending(t.get_for(a, req(1), Priority::Visible));
        held.taken();
        pending(t.get_for(b, req(2), Priority::Visible));
        pending(t.get_for(a, req(2), Priority::Visible));
        let cancelled = |ino: u64| {
            t.state
                .lock()
                .in_flight
                .get(&req(ino).key())
                .map(|f| f.cancel.is_cancelled())
        };
        // Its last asker scrolls on, asking for something else meanwhile:
        // the other, which drew nothing since, still waits for it.
        for frame in 0..=STALE_FRAMES {
            pending(t.get_for(a, req(100 + frame), Priority::Visible));
            t.tick_for(a);
        }
        assert_eq!(cancelled(2), Some(false), "the other window still wants it");
        held.release();
        let landed = (0..1000).any(|_| {
            if matches!(
                t.get_for(b, req(2), Priority::Visible),
                ThumbState::Ready(_)
            ) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
            false
        });
        assert!(landed, "made for the window that still waited");
    }

    /// A window that closes takes back only what it alone asked for.
    #[test]
    fn a_window_closing_leaves_what_another_asked_for_too() {
        let t = Thumbnails::new(Scheduler::new(2));
        let (slow, held) = holding();
        t.register("core", slow);
        let (a, b) = (Asker(1), Asker(2));
        assert!(matches!(
            t.get_for(b, req(1), Priority::Visible),
            ThumbState::Pending
        ));
        held.taken();
        assert!(matches!(
            t.get_for(a, req(1), Priority::Visible),
            ThumbState::Pending
        ));
        let cancelled = || {
            t.state
                .lock()
                .in_flight
                .get(&req(1).key())
                .map(|f| f.cancel.is_cancelled())
        };
        t.forget_asker(a);
        assert_eq!(cancelled(), Some(false), "the other window asked for it");
        t.forget_asker(b);
        assert_eq!(cancelled(), Some(true), "no one asks for it any more");
        held.release();
    }

    /// A picture two windows asked for wakes both, each by its own waker
    /// and nothing else; one asked by a window that said no waker wakes
    /// everyone (ADR-122).
    #[test]
    fn a_picture_wakes_the_windows_that_asked_for_it() {
        let t = Thumbnails::new(Scheduler::new(2));
        let slow = Fake::new("slow", Stage::Generate, true);
        let (release, wait) = std::sync::mpsc::channel::<()>();
        *slow.during.lock() = Some(Box::new(move || {
            let _ = wait.recv_timeout(Duration::from_secs(10));
        }));
        t.register("core", slow);
        let count = || Arc::new(AtomicUsize::new(0));
        let waker = |n: &Arc<AtomicUsize>| -> Waker {
            let n = Arc::clone(n);
            Arc::new(move || {
                n.fetch_add(1, Ordering::Relaxed);
            })
        };
        let (a, b, everyone) = (count(), count(), count());
        t.set_waker(Some(waker(&everyone)));
        t.wake_asker_with(Asker(1), Some(waker(&a)));
        t.wake_asker_with(Asker(2), Some(waker(&b)));
        assert!(matches!(
            t.get_for(Asker(1), req(1), Priority::Visible),
            ThumbState::Pending
        ));
        assert!(matches!(
            t.get_for(Asker(2), req(1), Priority::Visible),
            ThumbState::Pending
        ));
        release.send(()).ok();
        // The next picture is made without waiting.
        drop(release);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while b.load(Ordering::Relaxed) == 0 && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            (
                a.load(Ordering::Relaxed),
                b.load(Ordering::Relaxed),
                everyone.load(Ordering::Relaxed)
            ),
            (1, 1, 0)
        );

        // Asked by a window that said nothing: everyone.
        assert!(matches!(
            t.get_for(Asker(9), req(2), Priority::Visible),
            ThumbState::Pending
        ));
        while everyone.load(Ordering::Relaxed) == 0 && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(everyone.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn providers_run_in_order_and_earlier_ones_store_the_result() {
        let t = Thumbnails::new(Scheduler::new(2));
        let cache = Fake::new("cache", Stage::Generate, false);
        let decoder = Fake::new("decoder", Stage::Generate, true);
        t.register("core", cache.clone());
        t.register("core", decoder.clone());
        assert!(matches!(
            t.get(req(1), Priority::Visible),
            ThumbState::Pending
        ));
        assert!(matches!(wait_ready(&t, &req(1)), ThumbState::Ready(_)));
        assert_eq!(cache.calls.load(Ordering::Relaxed), 1);
        assert_eq!(decoder.calls.load(Ordering::Relaxed), 1);
        assert_eq!(
            kept(&cache),
            1,
            "the cache provider stores what the decoder made"
        );
        assert_eq!(decoder.stored.load(Ordering::Relaxed), 0);
        // Second get is served from the LRU, no provider call.
        assert!(matches!(
            t.get(req(1), Priority::Visible),
            ThumbState::Ready(_)
        ));
        assert_eq!(decoder.calls.load(Ordering::Relaxed), 1);
    }

    /// A picture landed is served to whoever asks until the caches have
    /// kept it: a second window, asking once the first took it out, has
    /// it drawn no second time while the cache's file is being written.
    #[test]
    fn a_picture_being_kept_is_served_to_a_second_asker() {
        let t = Thumbnails::new(Scheduler::new(2));
        let cache = Fake::new("cache", Stage::Cache, false);
        let decoder = Fake::new("decoder", Stage::Generate, true);
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let (storing, started) = std::sync::mpsc::channel::<()>();
        *cache.storing.lock() = Some(Box::new(move || {
            let _ = storing.send(());
            let _ = wait.recv_timeout(Duration::from_secs(10));
        }));
        t.register("desktop", cache.clone());
        t.register("core", decoder.clone());
        let (a, b) = (Asker(1), Asker(2));
        let ready = |state: ThumbState| matches!(state, ThumbState::Ready(_));
        assert!(!ready(t.take_for(a, req(1), Priority::Visible)));
        started
            .recv_timeout(Duration::from_secs(10))
            .expect("the cache is given it to keep");
        assert!(
            ready(t.take_for(a, req(1), Priority::Visible)),
            "the first window takes it"
        );
        assert!(
            ready(t.take_for(b, req(1), Priority::Visible)),
            "the second while it is kept"
        );
        assert!(
            ready(t.get_for(b, req(1), Priority::Visible)),
            "and the preview's cover"
        );
        assert_eq!(decoder.calls.load(Ordering::Relaxed), 1, "drawn once");
        release.send(()).ok();
        assert_eq!(kept(&cache), 1);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !t.state.lock().keeping.is_empty() {
            assert!(std::time::Instant::now() < deadline, "let go of once kept");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            !ready(t.take_for(b, req(1), Priority::Visible)),
            "asked of the cache again"
        );
    }

    /// A provider that panics (a decoder's bug) ends its request as one
    /// nothing draws, and its worker is counted out: the next request is
    /// made, rather than every later one waiting for a worker that never
    /// comes.
    #[test]
    fn a_provider_that_panics_strands_nothing() {
        let t = Thumbnails::new(Scheduler::new(2));
        let decoder = Fake::new("decoder", Stage::Generate, true);
        *decoder.during.lock() = Some(Box::new(|| panic!("a decoder's bug")));
        t.register("core", decoder.clone());
        assert!(matches!(wait_ready(&t, &req(1)), ThumbState::Unavailable));
        assert!(matches!(wait_ready(&t, &req(2)), ThumbState::Ready(_)));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while t.state.lock().running > 0 {
            assert!(
                std::time::Instant::now() < deadline,
                "a worker never counted out"
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// A file no provider that makes thumbnails takes is still looked for
    /// in a cache, where another application may have left a picture of
    /// it; while it is, the request says it is only that look.
    #[test]
    fn a_file_only_a_cache_may_hold_is_looked_for_there() {
        let t = Thumbnails::new(Scheduler::new(2));
        let cache = Fake::new("cache", Stage::Cache, true);
        // Holds the look in the cache until the test has asked.
        let (release, held) = crossbeam_channel::bounded::<()>(0);
        *cache.during.lock() = Some(Box::new(move || {
            let _ = held.recv_timeout(Duration::from_secs(5));
        }));
        t.register("desktop", cache.clone());
        let r = req(1);
        assert!(matches!(
            t.get(r.clone(), Priority::Visible),
            ThumbState::Pending
        ));
        assert!(t.only_in_cache(r.key()), "only a look in a cache");
        release.send(()).unwrap();
        assert!(
            matches!(wait_ready(&t, &r), ThumbState::Ready(_)),
            "another application's picture"
        );
        assert_eq!(cache.calls.load(Ordering::Relaxed), 1);
        // One a thumbnailer makes is not only that.
        t.register("core", Fake::new("decoder", Stage::Generate, true));
        let other = req(2);
        assert!(matches!(
            t.get(other.clone(), Priority::Visible),
            ThumbState::Pending | ThumbState::Ready(_)
        ));
        assert!(!t.only_in_cache(other.key()));
    }

    /// A caller that keeps what it draws takes the picture out: it is not
    /// kept twice, and is made again if asked again. A picture of the
    /// wrong size is no picture.
    #[test]
    fn a_picture_taken_is_kept_by_its_taker_alone() {
        let t = Thumbnails::new(Scheduler::new(2));
        let decoder = Fake::new("decoder", Stage::Generate, true);
        t.register("core", decoder.clone());
        assert!(matches!(wait_ready(&t, &req(1)), ThumbState::Ready(_)));
        assert!(matches!(
            t.take(req(1), Priority::Visible),
            ThumbState::Ready(_)
        ));
        assert_eq!(t.state.lock().lru.bytes(), 0, "not kept beside the taker's");
        assert!(matches!(wait_ready(&t, &req(1)), ThumbState::Ready(_)));
        assert_eq!(decoder.calls.load(Ordering::Relaxed), 2, "made again");
        assert!(
            !Image {
                width: 2,
                height: 2,
                rgba: Arc::from(vec![0u8; 15])
            }
            .is_whole()
        );
        assert!(
            !Image {
                width: 0,
                height: 2,
                rgba: Arc::from(vec![])
            }
            .is_whole()
        );
    }

    /// Draws only with a turn, of which there is none until the test
    /// frees it, but file 2, which needs none.
    struct Turned {
        free: AtomicBool,
        calls: AtomicUsize,
        waiting: Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>,
    }

    impl ThumbnailProvider for Turned {
        fn id(&self) -> &'static str {
            "turned"
        }
        fn stage(&self) -> Stage {
            Stage::LastResort
        }
        fn accepts(&self, _: &ThumbRequest) -> bool {
            true
        }
        fn thumbnail(&self, req: &ThumbRequest, _: &CancelToken) -> anyhow::Result<Option<Image>> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            if req.entry.id.ino != 2 && !self.free.load(Ordering::Relaxed) {
                let waiting = Arc::clone(&self.waiting);
                return Err(Busy::new(move |then| waiting.lock().push(then)).into());
            }
            Ok(Some(Image {
                width: 2,
                height: 2,
                rgba: Arc::from(vec![0u8; 16]),
            }))
        }
    }

    /// A thumbnail made now is made on its caller's thread, by the
    /// providers in order, the cache before the one that drew it keeping
    /// it, and not kept in memory (what the windows were made stays); a
    /// file no provider draws is remembered so and not asked again.
    #[test]
    fn a_thumbnail_made_now_is_made_on_its_caller_s_thread() {
        let t = Thumbnails::new(Scheduler::new(2));
        let cache = Fake::new("cache", Stage::Generate, false);
        let decoder = Fake::new("decoder", Stage::Generate, true);
        t.register("core", cache.clone());
        t.register("core", decoder.clone());
        let (on, drew) = std::sync::mpsc::channel();
        *decoder.during.lock() = Some(Box::new(move || {
            let _ = on.send(std::thread::current().id());
        }));
        let cancel = CancelToken::new();
        let img = t.made_now(&req(1), &cancel).unwrap().expect("drawn");
        assert_eq!((img.width, img.height), (2, 2));
        assert_eq!(drew.try_recv(), Ok(std::thread::current().id()));
        assert_eq!(cache.stored.load(Ordering::Relaxed), 1, "kept by the cache");
        assert_eq!(t.stats().2, 0, "nothing kept in memory");
        // Nothing draws another: remembered, asked of no provider again.
        decoder.produce.store(false, Ordering::Relaxed);
        assert!(t.made_now(&req(2), &cancel).unwrap().is_none());
        let calls = decoder.calls.load(Ordering::Relaxed);
        assert!(t.made_now(&req(2), &cancel).unwrap().is_none());
        assert_eq!(decoder.calls.load(Ordering::Relaxed), calls);
        assert!(matches!(
            t.get(req(2), Priority::Visible),
            ThumbState::Unavailable
        ));
    }

    /// A thumbnail made now stops when it is cancelled, while its provider
    /// runs or while a busy one is waited for, and nothing is remembered
    /// of the file: asked again, it is made. A busy provider freed is asked
    /// again from it on.
    #[test]
    fn a_thumbnail_made_now_stops_when_cancelled_and_waits_for_a_busy_provider() {
        let t = Thumbnails::new(Scheduler::new(2));
        let (slow, held) = holding();
        t.register("core", slow.clone());
        let cancel = CancelToken::new();
        let making = {
            let (t, cancel) = (Arc::clone(&t), cancel.clone());
            std::thread::spawn(move || t.made_now(&req(1), &cancel).map(|img| img.is_some()))
        };
        held.taken();
        cancel.cancel();
        held.release();
        assert!(making.join().unwrap().is_err(), "cancelled: an error");
        let again = CancelToken::new();
        assert!(t.made_now(&req(1), &again).unwrap().is_some(), "made");
        // A busy provider: waited for, until free or cancelled.
        let t = Thumbnails::new(Scheduler::new(2));
        let earlier = Fake::new("earlier", Stage::Generate, false);
        let turned = Arc::new(Turned {
            free: AtomicBool::new(false),
            calls: AtomicUsize::new(0),
            waiting: Arc::default(),
        });
        t.register("core", earlier.clone());
        t.register("core", turned.clone());
        let wait_for_turn = || {
            for _ in 0..2500 {
                if !turned.waiting.lock().is_empty() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            panic!("never waited");
        };
        let cancel = CancelToken::new();
        let making = {
            let (t, cancel) = (Arc::clone(&t), cancel.clone());
            std::thread::spawn(move || t.made_now(&req(1), &cancel).map(|img| img.is_some()))
        };
        wait_for_turn();
        cancel.cancel();
        assert!(making.join().unwrap().is_err(), "cancelled while waiting");
        turned.waiting.lock().clear();
        let making = {
            let t = Arc::clone(&t);
            std::thread::spawn(move || t.made_now(&req(3), &CancelToken::new()))
        };
        wait_for_turn();
        turned.free.store(true, Ordering::Relaxed);
        let waiting = std::mem::take(&mut *turned.waiting.lock());
        for then in waiting {
            then();
        }
        assert!(making.join().unwrap().unwrap().is_some(), "made once free");
        assert_eq!(
            earlier.calls.load(Ordering::Relaxed),
            2,
            "once a request, not again once free"
        );
    }

    /// A provider that panics (a decoder's bug) while a thumbnail is made
    /// now ends that request as a worker ends it: an error to its caller,
    /// never an unwind through it (a cleaner's whole walk), the file
    /// remembered as one nothing draws and not asked of the provider
    /// again; the next file is made.
    #[test]
    fn a_provider_that_panics_while_made_now_ends_that_request() {
        let t = Thumbnails::new(Scheduler::new(2));
        let decoder = Fake::new("decoder", Stage::Generate, true);
        *decoder.during.lock() = Some(Box::new(|| panic!("a decoder's bug")));
        t.register("core", decoder.clone());
        let cancel = CancelToken::new();
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            t.made_now(&req(1), &cancel)
        }))
        .expect("no unwind through its caller");
        assert!(made.is_err(), "an error: the file is said unread");
        assert!(matches!(
            t.get(req(1), Priority::Visible),
            ThumbState::Unavailable
        ));
        let calls = decoder.calls.load(Ordering::Relaxed);
        assert!(t.made_now(&req(1), &cancel).unwrap().is_none());
        assert_eq!(
            decoder.calls.load(Ordering::Relaxed),
            calls,
            "not asked again"
        );
        assert!(
            t.made_now(&req(2), &cancel).unwrap().is_some(),
            "the next made"
        );
    }

    #[test]
    fn a_busy_provider_holds_no_worker_and_is_asked_again_once_free() {
        // One worker takes requests: all but one of two.
        let t = Thumbnails::new(Scheduler::new(2));
        let earlier = Fake::new("earlier", Stage::Generate, false);
        let turned = Arc::new(Turned {
            free: AtomicBool::new(false),
            calls: AtomicUsize::new(0),
            waiting: Arc::default(),
        });
        t.register("core", earlier.clone());
        t.register("core", turned.clone());
        assert!(matches!(
            t.get(req(1), Priority::Visible),
            ThumbState::Pending
        ));
        for _ in 0..500 {
            if !turned.waiting.lock().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(turned.waiting.lock().len(), 1, "set aside, waiting");
        // The worker goes on with another file meanwhile.
        assert!(matches!(wait_ready(&t, &req(2)), ThumbState::Ready(_)));
        assert!(matches!(
            t.get(req(1), Priority::Visible),
            ThumbState::Pending
        ));
        // A turn free: taken again from the provider that was busy.
        turned.free.store(true, Ordering::Relaxed);
        let waiting = std::mem::take(&mut *turned.waiting.lock());
        for then in waiting {
            then();
        }
        assert!(matches!(wait_ready(&t, &req(1)), ThumbState::Ready(_)));
        assert_eq!(
            earlier.calls.load(Ordering::Relaxed),
            2,
            "once for each file, not again for the one set aside"
        );
        assert_eq!(turned.calls.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn a_failure_is_remembered_once_a_thumbnailer_tried() {
        let t = Thumbnails::new(Scheduler::new(2));
        let cache = Fake::new("cache", Stage::Cache, false);
        t.register("core", cache.clone());
        assert!(matches!(wait_ready(&t, &req(1)), ThumbState::Unavailable));
        assert_eq!(
            cache.failures.load(Ordering::Relaxed),
            0,
            "only the cache took it: nothing failed to draw it"
        );
        let maker = Fake::new("maker", Stage::Generate, false);
        t.register("core", maker.clone());
        assert!(matches!(wait_ready(&t, &req(1)), ThumbState::Unavailable));
        assert_eq!(maker.calls.load(Ordering::Relaxed), 1);
        assert_eq!(cache.failures.load(Ordering::Relaxed), 1);
        // Asked again with the failure remembered (a later launch): no
        // provider runs, nothing is written again.
        t.providers_changed();
        assert!(matches!(wait_ready(&t, &req(1)), ThumbState::Unavailable));
        assert_eq!(maker.calls.load(Ordering::Relaxed), 1);
        assert_eq!(cache.failures.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn unavailable_is_remembered_and_lru_respects_its_budget() {
        let t = Thumbnails::new(Scheduler::new(2));
        let none = Fake::new("none", Stage::Generate, false);
        t.register("core", none.clone());
        assert!(matches!(wait_ready(&t, &req(7)), ThumbState::Unavailable));
        assert!(matches!(
            t.get(req(7), Priority::Visible),
            ThumbState::Unavailable
        ));
        assert_eq!(none.calls.load(Ordering::Relaxed), 1);

        let t = Thumbnails::new(Scheduler::new(2));
        t.set_budget(160); // a quarter kept here: two 16-byte images fit, three do not
        t.register("core", Fake::new("d", Stage::Generate, true));
        for i in 1..=3 {
            wait_ready(&t, &req(i));
        }
        let (_, _, bytes) = t.stats();
        assert!(bytes <= 40, "cache holds {bytes} bytes, over budget");
        assert!(
            matches!(t.get(req(1), Priority::Visible), ThumbState::Pending),
            "oldest entry was evicted"
        );
    }

    /// Files without a picture are remembered up to a bound, then
    /// forgotten together: what no provider takes is still said so.
    #[test]
    fn files_without_a_picture_are_remembered_within_a_bound() {
        let t = Thumbnails::new(Scheduler::new(1));
        let asked = UNAVAILABLE_KEPT as u64 + 1000;
        for ino in 0..asked {
            assert!(matches!(
                t.get(req(ino), Priority::Visible),
                ThumbState::Unavailable
            ));
        }
        let kept = t.state.lock().unavailable.len();
        assert!(kept <= UNAVAILABLE_KEPT, "{kept} kept");
        assert_eq!(kept, 1000, "forgotten once full, then kept again");
        assert!(matches!(
            t.get(req(0), Priority::Visible),
            ThumbState::Unavailable
        ));
    }

    #[test]
    fn stages_order_providers_whoever_registers_first() {
        let t = Thumbnails::new(Scheduler::new(1));
        t.register("desktop", Fake::new("converter", Stage::LastResort, false));
        t.register("renderer", Fake::new("fallback", Stage::Fallback, true));
        t.register("desktop", Fake::new("thumbnailer", Stage::Generate, false));
        t.register("desktop", Fake::new("cache", Stage::Cache, false));
        t.register("other", Fake::new("decoder", Stage::Generate, false));
        assert_eq!(
            t.provider_ids(),
            ["cache", "thumbnailer", "decoder", "fallback", "converter"]
        );
        // Registered again (a settings change), the cache still comes first.
        t.unregister_owner("desktop");
        let cache = Fake::new("cache", Stage::Cache, false);
        t.register("desktop", cache.clone());
        assert_eq!(t.provider_ids()[0], "cache");
        assert!(matches!(wait_ready(&t, &req(3)), ThumbState::Ready(_)));
        assert_eq!(kept(&cache), 1, "the cache stores what the fallback made");
    }

    #[test]
    fn a_new_modification_time_is_a_new_request() {
        let t = Thumbnails::new(Scheduler::new(1));
        let maker = Fake::new("maker", Stage::Generate, false);
        t.register("core", maker.clone());
        let at = |secs| ThumbRequest {
            mtime: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)),
            ..req(5)
        };
        // Asked while it was still being written: nothing to show.
        assert!(matches!(wait_ready(&t, &at(10)), ThumbState::Unavailable));
        // Written: the failure is not remembered for the finished file.
        maker.produce.store(true, Ordering::Relaxed);
        let ThumbState::Ready(first) = wait_ready(&t, &at(20)) else {
            panic!("the finished file has a thumbnail");
        };
        // Edited: a new picture, not the one of the earlier version.
        let ThumbState::Ready(second) = wait_ready(&t, &at(30)) else {
            panic!("the edited file has a thumbnail");
        };
        assert!(!Arc::ptr_eq(&first, &second));
        assert_eq!(maker.calls.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn providers_that_change_during_a_request_are_asked_again() {
        let t = Thumbnails::new(Scheduler::new(1));
        let finder = Fake::new("finder", Stage::Generate, false);
        t.register("core", finder.clone());
        let woken = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&woken);
        t.set_waker(Some(Arc::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
        })));
        // It finds its tools while the first request runs without them.
        let service = Arc::clone(&t);
        let found = Arc::clone(&finder);
        *finder.during.lock() = Some(Box::new(move || {
            found.produce.store(true, Ordering::Relaxed);
            service.providers_changed();
        }));
        assert!(
            matches!(wait_ready(&t, &req(9)), ThumbState::Ready(_)),
            "a miss against the old providers is not remembered"
        );
        assert_eq!(finder.calls.load(Ordering::Relaxed), 2);

        // Found after the miss was remembered: forgotten, and the UI woken.
        let late = Fake::new("late", Stage::Generate, false);
        let t = Thumbnails::new(Scheduler::new(1));
        t.register("core", late.clone());
        assert!(matches!(wait_ready(&t, &req(4)), ThumbState::Unavailable));
        late.produce.store(true, Ordering::Relaxed);
        let before = woken.load(Ordering::Relaxed);
        t.set_waker(Some(Arc::new({
            let woken = Arc::clone(&woken);
            move || {
                woken.fetch_add(1, Ordering::Relaxed);
            }
        })));
        t.providers_changed();
        assert!(woken.load(Ordering::Relaxed) > before);
        assert!(matches!(wait_ready(&t, &req(4)), ThumbState::Ready(_)));
    }

    #[test]
    fn retry_forgets_one_entry_only() {
        let t = Thumbnails::new(Scheduler::new(1));
        let maker = Fake::new("maker", Stage::Generate, false);
        t.register("core", maker.clone());
        for ino in [1, 2] {
            assert!(matches!(wait_ready(&t, &req(ino)), ThumbState::Unavailable));
        }
        maker.produce.store(true, Ordering::Relaxed);
        t.retry(FileId::new(1, 1));
        assert!(matches!(wait_ready(&t, &req(1)), ThumbState::Ready(_)));
        assert!(matches!(
            t.get(req(2), Priority::Visible),
            ThumbState::Unavailable
        ));
    }
}
